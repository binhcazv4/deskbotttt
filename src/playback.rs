// Stream mono PCM in 20 ms blocks. Keep ALSA fed during network stalls.
use super::*;
use std::collections::VecDeque;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::thread::JoinHandle;
const BLOCK: usize = 640;
static VOLUME: AtomicU32 = AtomicU32::new(8);

pub fn init() {
    if let Ok(s) = std::fs::read_to_string("volume") {
        if let Ok(v) = s.trim().parse::<u32>() {
            VOLUME.store(v.min(10), Ordering::Relaxed);
        }
    }
}
pub fn level() -> u32 { VOLUME.load(Ordering::Relaxed) }

pub fn set(v: u32) -> u32 {
    let v = v.min(10);
    VOLUME.store(v, Ordering::Relaxed);
    if std::fs::write("volume.tmp", v.to_string()).is_ok() {
        let _ = std::fs::rename("volume.tmp", "volume");
    }
    log(&format!("volume {v}/10"));
    v
}

pub fn adjust(up: bool) -> u32 {
    let v = VOLUME.load(Ordering::Relaxed);
    let next = if up {
        (v + 1).min(10)
    } else {
        v.saturating_sub(1)
    };
    if v != next {
        VOLUME.store(next, Ordering::Relaxed);
        if std::fs::write("volume.tmp", next.to_string()).is_ok() {
            let _ = std::fs::rename("volume.tmp", "volume");
        }
    }
    log(&format!("volume {next}/10"));
    next
}

#[derive(Default)]
struct Filter {
    gain: f32,
    x: f32,
    y: f32,
}
impl Filter {
    fn process(&mut self, pcm: &mut [u8], level: u32) {
        // Smooth changes over 10 ms, high-pass at ~105 Hz for the tiny speaker.
        let target = (level.min(10) as f32 / 10.).powf(1.35);
        for b in pcm.chunks_exact_mut(2) {
            let x = i16::from_le_bytes([b[0], b[1]]) as f32;
            self.y = 0.96 * (self.y + x - self.x);
            self.x = x;
            self.gain += (target - self.gain).clamp(-1. / 160., 1. / 160.);
            let v = self.y * self.gain;
            let excess = (v.abs() - 21000.).max(0.);
            let soft = v.signum() * (v.abs().min(21000.) + excess / (1. + excess / 8500.));
            b.copy_from_slice(&(soft as i16).to_le_bytes());
        }
    }
}

pub struct Speaker {
    child: Child,
    tx: Option<SyncSender<Vec<u8>>>,
    worker: Option<JoinHandle<()>>,
}
impl Speaker {
    pub fn open() -> std::io::Result<Self> {
        let mut child = audio("aplay", OUT_RATE)?;
        let mut sink = child.stdin.take().unwrap();
        let (tx, rx) = sync_channel::<Vec<u8>>(8);
        let worker = std::thread::spawn(move || {
            let mut f = Filter::default();
            let mut queue = VecDeque::new();
            // Silence while j2mix enables the amp. Also prebuffer incoming voice.
            if sink.write_all(&[0; BLOCK * 8]).is_err() {
                return;
            }
            // Jitter buffer: start (and restart after running dry) only with ~240 ms queued,
            // then write as soon as data comes; aplay's pipe blocks when ALSA is full.
            // Writing silence for late packets used to cut words apart (stutter).
            const START: usize = BLOCK * 12;
            let mut eof = false;
            let mut primed = false;
            loop {
                let need = if primed { 1 } else { START };
                let wait_until = Instant::now() + Duration::from_millis(if primed { 400 } else { 300 });
                while !eof && queue.len() < need {
                    match rx.recv_timeout(wait_until.saturating_duration_since(Instant::now())) {
                        Ok(data) => queue.extend(data),
                        Err(RecvTimeoutError::Disconnected) => eof = true,
                        Err(RecvTimeoutError::Timeout) => break,
                    }
                }
                while let Ok(data) = rx.try_recv() { queue.extend(data); }
                if queue.is_empty() {
                    if eof {
                        let mut tail = [0; BLOCK];
                        f.process(&mut tail, 0);
                        let _ = sink.write_all(&tail);
                        break;
                    }
                    primed = false; // ran dry: buffer again before going on
                    continue;
                }
                primed = true;
                let n = queue.len() & !1;
                let mut block: Vec<u8> = queue.drain(..n).collect();
                f.process(&mut block, VOLUME.load(Ordering::Relaxed));
                if sink.write_all(&block).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            tx: Some(tx),
            worker: Some(worker),
        })
    }
    pub fn push(&self, b: &[u8]) -> std::io::Result<()> {
        self.tx
            .as_ref()
            .unwrap()
            .send(b.to_vec())
            .map_err(|_| std::io::ErrorKind::BrokenPipe.into())
    }
    pub fn drain(mut self) {
        self.tx.take();
        if let Some(t) = self.worker.take() {
            let _ = t.join();
        }
        let _ = self.child.wait();
    }
}
impl Drop for Speaker {
    fn drop(&mut self) {
        self.tx.take();
        if self.worker.is_some() {
            stop_child(&mut self.child);
        }
        if let Some(t) = self.worker.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limiter_mute_and_dc() {
        let mut f = Filter::default();
        let mut pcm: Vec<_> = [i16::MAX, i16::MIN]
            .repeat(800)
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect();
        f.process(&mut pcm, 10);
        assert!((22000..29500).contains(&peak(&pcm)));
        f.process(&mut pcm, 0);
        assert_eq!(peak(&pcm[400..]), 0);
        let mut dc = [12000i16; 800]
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect::<Vec<_>>();
        f.process(&mut dc, 10);
        assert_eq!(peak(&dc[1200..]), 0);
    }
}
