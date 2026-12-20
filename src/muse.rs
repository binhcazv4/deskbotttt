// On-device SDK. Use a private socket pair for PCM, never expose a TCP port.
use super::*;
use std::os::unix::net::UnixStream;

struct Pcm(Child);
impl Drop for Pcm {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            stop_child(&mut self.0);
        }
    }
}

pub fn session(face: &mut Face, rx: &Receiver<Ev>) -> std::io::Result<End> {
    face.show("READY");
    loop {
        if TERM.load(Ordering::Relaxed) {
            return Ok(End::Exit);
        }
        if DARK.load(Ordering::Relaxed) {
            return Ok(End::Lost);
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Ev::Down) => break,
            Ok(Ev::Home) => return Ok(End::Home),
            Ok(Ev::Exit) => return Ok(End::Exit),
            Ok(Ev::Volume(v, up)) => face.volume(v, up),
            Ok(Ev::Power) => face.toggle(),
            Ok(Ev::Act(k)) => face.send(&format!("@ACT {k}")),
            Ok(Ev::Rot(r)) => face.send(&format!("@ROT {r}")),
            _ => {}
        }
    }
    face.show("DANG KET NOI");
    let (mut link, peer) = UnixStream::pair()?;
    let fd: std::os::fd::OwnedFd = peer.into();
    let mut sdk = Command::new("/usr/bin/python");
    sdk.args(["-B", "muse_voice.py"])
        .env_remove("LD_LIBRARY_PATH")
        .env("PYTHONPATH", "muse-sdk")
        .stdin(Stdio::from(fd));
    unsafe {
        use std::os::unix::process::CommandExt;
        sdk.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
    let _sdk = Pcm(sdk.spawn()?);
    drop(sdk);
    link.set_read_timeout(Some(Duration::from_millis(80)))?;
    link.set_write_timeout(Some(Duration::from_millis(500)))?;
    let mut header = [0; 4];
    let mut n = 0;
    let start = Instant::now();
    while n < 4 {
        if TERM.load(Ordering::Relaxed) {
            return Ok(End::Exit);
        }
        while let Ok(ev) = rx.try_recv() {
            match ev {
                Ev::Home => return Ok(End::Home),
                Ev::Exit => return Ok(End::Exit),
                Ev::Down => return Ok(End::Lost),
                Ev::Volume(v, up) => face.volume(v, up),
                Ev::Power => face.toggle(),
                Ev::Act(k) => face.send(&format!("@ACT {k}")),
                Ev::Rot(r) => face.send(&format!("@ROT {r}")),
                _ => {}
            }
        }
        if start.elapsed().as_secs() > 35 {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        match link.read(&mut header[n..]) {
            Ok(0) => return Err(std::io::ErrorKind::UnexpectedEof.into()),
            Ok(k) => n += k,
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                ()
            }
            Err(e) => return Err(e),
        }
    }
    if &header != b"J2OK" {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let mut mic = Pcm(audio("arecord", OUT_RATE)?);
    let mut capture = mic.0.stdout.take().unwrap();
    let (send, frames) = std::sync::mpsc::sync_channel(6);
    std::thread::spawn(move || {
        let mut stereo = [0; 2560];
        let mut skip = 8;
        while capture.read_exact(&mut stereo).is_ok() {
            let mut mono = [0; 1280];
            if skip > 0 {
                skip -= 1
            } else {
                for (to, from) in mono.chunks_exact_mut(2).zip(stereo.chunks_exact(4)) {
                    to.copy_from_slice(&from[..2]);
                }
            }
            if send.send(mono).is_err() {
                break;
            }
        }
    });
    link.set_read_timeout(Some(Duration::from_millis(1)))?;
    let mut speaker: Option<Speaker> = None;
    let mut last = None;
    let mut heard = None;
    let mut buf = [0; 4096];
    let mut carry = 0;
    face.show("LISTENING");
    loop {
        if TERM.load(Ordering::Relaxed) {
            return Ok(End::Exit);
        }
        while let Ok(ev) = rx.try_recv() {
            match ev {
                Ev::Home => return Ok(End::Home),
                Ev::Exit => return Ok(End::Exit),
                Ev::Down => return Ok(End::Lost),
                Ev::Volume(v, up) => face.volume(v, up),
                Ev::Power => face.toggle(),
                Ev::Act(k) => face.send(&format!("@ACT {k}")),
                Ev::Rot(r) => face.send(&format!("@ROT {r}")),
                _ => {}
            }
        }
        match link.read(&mut buf[carry..]) {
            Ok(0) => return Ok(End::Lost),
            Ok(k) => {
                let len = (carry + k) & !1;
                carry = (carry + k) % 2;
                let pcm = &buf[..len];
                let p = peak(pcm);
                if p > 32 {
                    last = Some(Instant::now());
                    heard = None;
                    if face.state != "SPEAKING" {
                        face.show("SPEAKING");
                    }
                }
                if last.is_some() {
                    if speaker.is_none() {
                        speaker = Some(Speaker::open()?);
                    }
                    speaker.as_ref().unwrap().push(pcm)?;
                    face.send(&format!("@LVL {}", (p / 80).min(100)));
                }
                if carry > 0 {
                    buf[0] = buf[len];
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                ()
            }
            Err(e) => return Err(e),
        }
        if last.is_some_and(|t| t.elapsed() > Duration::from_millis(470)) {
            last = None;
            if let Some(child) = speaker.take() {
                child.drain();
            }
            face.show("LISTENING");
        }
        match frames.recv_timeout(Duration::from_millis(12)) {
            Ok(mut pcm) => {
                if last.is_some() {
                    pcm.fill(0)
                } else {
                    let p = peak(&pcm);
                    if p > 900 {
                        heard = Some(Instant::now());
                    }
                    let state = if heard.is_some_and(|t| t.elapsed() > Duration::from_millis(640)) {
                        "DANG NGHI"
                    } else {
                        "LISTENING"
                    };
                    if face.state != state {
                        face.show(state);
                    }
                    face.send(&format!("@LVL {}", (p / 80).min(100)));
                }
                link.write_all(&pcm)?;
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err(std::io::ErrorKind::BrokenPipe.into())
            }
            _ => {}
        }
    }
}
