//! The phone's microphone and loudspeaker (AAudio), each open only while it is
//! used, each in a thread of its own.
use crate::ears::{parts, Parts};
use crate::sys::log;
use crate::voice::{level, Ev, Flow, Out, Take, FRAME};
use std::collections::VecDeque;
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

enum AAudioStream {}
enum AAudioStreamBuilder {}

#[link(name = "aaudio")]
extern "C" {
    fn AAudio_createStreamBuilder(b: *mut *mut AAudioStreamBuilder) -> i32;
    fn AAudio_convertResultToText(r: i32) -> *const c_char;
    fn AAudioStreamBuilder_setDirection(b: *mut AAudioStreamBuilder, v: i32);
    fn AAudioStreamBuilder_setFormat(b: *mut AAudioStreamBuilder, v: i32);
    fn AAudioStreamBuilder_setSampleRate(b: *mut AAudioStreamBuilder, v: i32);
    fn AAudioStreamBuilder_setChannelCount(b: *mut AAudioStreamBuilder, v: i32);
    fn AAudioStreamBuilder_setInputPreset(b: *mut AAudioStreamBuilder, v: i32);
    fn AAudioStreamBuilder_setDeviceId(b: *mut AAudioStreamBuilder, v: i32);
    fn AAudioStreamBuilder_setUsage(b: *mut AAudioStreamBuilder, v: i32);
    fn AAudioStreamBuilder_setContentType(b: *mut AAudioStreamBuilder, v: i32);
    fn AAudioStreamBuilder_openStream(b: *mut AAudioStreamBuilder, s: *mut *mut AAudioStream) -> i32;
    fn AAudioStreamBuilder_delete(b: *mut AAudioStreamBuilder) -> i32;
    fn AAudioStream_requestStart(s: *mut AAudioStream) -> i32;
    fn AAudioStream_requestPause(s: *mut AAudioStream) -> i32;
    fn AAudioStream_requestStop(s: *mut AAudioStream) -> i32;
    fn AAudioStream_close(s: *mut AAudioStream) -> i32;
    fn AAudioStream_read(s: *mut AAudioStream, to: *mut c_void, frames: i32, ns: i64) -> i32;
    fn AAudioStream_write(s: *mut AAudioStream, from: *const c_void, frames: i32, ns: i64) -> i32;
    fn AAudioStream_getFramesRead(s: *mut AAudioStream) -> i64;
}

/// it went away: a headset was put in or taken out
const DISCONNECTED: i32 = -899;

fn text(e: i32) -> String {
    let p = unsafe { AAudio_convertResultToText(e) };
    if p.is_null() { e.to_string() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

struct Stream(*mut AAudioStream);
unsafe impl Send for Stream {}

impl Stream {
    /// one channel of 16 bits, running. `from`: which device; 0: the phone chooses
    fn open(input: bool, rate: u32, from: i32) -> Result<Stream, i32> {
        unsafe {
            let mut b = std::ptr::null_mut();
            let r = AAudio_createStreamBuilder(&mut b);
            if r != 0 {
                return Err(r);
            }
            AAudioStreamBuilder_setDirection(b, input as i32);
            AAudioStreamBuilder_setFormat(b, 1);
            AAudioStreamBuilder_setSampleRate(b, rate as i32);
            AAudioStreamBuilder_setChannelCount(b, 1);
            if from != 0 {
                AAudioStreamBuilder_setDeviceId(b, from);
            }
            if input {
                // As for a call: that is where phones take the noise and their own
                // loudspeaker out of the sound. (For speech recognition, 6, Android
                // wants it as it is: with a fan or a video nearby the server
                // understood something else.)
                AAudioStreamBuilder_setInputPreset(b, if crate::own::text("mic") == "raw" { 6 } else { 7 });
            } else {
                // an assistant that speaks
                AAudioStreamBuilder_setUsage(b, 16);
                AAudioStreamBuilder_setContentType(b, 1);
            }
            let mut s = std::ptr::null_mut();
            let r = AAudioStreamBuilder_openStream(b, &mut s);
            AAudioStreamBuilder_delete(b);
            if r != 0 {
                return Err(r);
            }
            let s = Stream(s);
            match AAudioStream_requestStart(s.0) {
                0 => Ok(s),
                r => Err(r),
            }
        }
    }
    fn read(&self, to: &mut [i16], ms: i64) -> Result<usize, i32> {
        let r = unsafe { AAudioStream_read(self.0, to.as_mut_ptr().cast(), to.len() as i32, ms * 1_000_000) };
        if r < 0 { Err(r) } else { Ok(r as usize) }
    }
    fn write(&self, from: &[i16], ms: i64) -> Result<usize, i32> {
        let r = unsafe { AAudioStream_write(self.0, from.as_ptr().cast(), from.len() as i32, ms * 1_000_000) };
        if r < 0 { Err(r) } else { Ok(r as usize) }
    }
    /// how much of what was written is heard by now
    fn heard(&self) -> i64 {
        unsafe { AAudioStream_getFramesRead(self.0) }
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        unsafe { AAudioStream_close(self.0) };
    }
}

// ---- the microphone ----------------------------------------------------------

/// which opening is wanted now; 0: none
static MIC: AtomicU32 = AtomicU32::new(0);

/// a recording instead of the microphone, for as long as there is one here (a test)
pub static INSTEAD: Mutex<Option<VecDeque<i16>>> = Mutex::new(None);
fn instead(n: u32, to: &Sender<Ev>) -> bool {
    let begun = Instant::now();
    let mut k = 0;
    while MIC.load(Ordering::Acquire) == n {
        let mut g = INSTEAD.lock().unwrap();
        let Some(q) = g.as_mut() else { break };
        // (after it: a quiet room)
        let f: Vec<i16> = (0..FRAME).map(|i| q.pop_front().unwrap_or(((i * 7919 + k * 31) % 23) as i16 - 11)).collect();
        drop(g);
        if to.send(Ev::Mic(n, f)).is_err() {
            break;
        }
        k += 1;
        std::thread::sleep((begun + Duration::from_millis(60 * k as u64)).saturating_duration_since(Instant::now()));
    }
    k > 0
}

/// open it, its frames go to `to` with this number; 0: close it
pub fn mic(n: u32, to: Sender<Ev>) {
    MIC.store(n, Ordering::Release);
    if n == 0 {
        return;
    }
    let _ = std::thread::Builder::new().name("mic".into()).stack_size(256 << 10).spawn(move || {
        if instead(n, &to) {
            return;
        }
        if let Err(e) = hear(n, &to) {
            log(&format!("mic: {e}"));
            let _ = to.send(Ev::Deaf(n, e));
        }
    });
}

/// a microphone of its own was chosen: the phone hears when it is closed
struct Given(bool);
impl Drop for Given {
    fn drop(&mut self) {
        if self.0 {
            crate::java::mic("");
        }
    }
}

fn hear(n: u32, to: &Sender<Ev>) -> Result<(), String> {
    let wanted = || MIC.load(Ordering::Acquire) == n;
    let begun = Instant::now();
    let (mut sent, mut zeros, mut lost) = (0, 0, 0);
    let want = crate::own::text("mic_from");
    let _given = Given(want != "auto");
    while wanted() {
        // (the one the user chose may be unplugged: any is better than none)
        let from = if want == "auto" { 0 } else { crate::java::mic(&want) };
        if from != 0 || want != "auto" {
            log(&format!("mic: {want}, device {from}"));
        }
        let s = Stream::open(true, 16000, from).or_else(|e| if from == 0 { Err(e) } else { Stream::open(true, 16000, 0) }).map_err(|e| {
            log(&format!("mic: {}", text(e)));
            "không mở được micro".to_string()
        })?;
        let mut f = vec![0i16; FRAME];
        let (mut got, mut late) = (0, 0);
        while wanted() {
            match s.read(&mut f[got..], 100) {
                Ok(0) if late >= 20 => return Err("micro không có tiếng".into()),
                Ok(0) => late += 1,
                Ok(k) => {
                    late = 0;
                    got += k;
                }
                Err(DISCONNECTED) if lost < 3 => {
                    lost += 1;
                    break;
                }
                Err(e) => return Err(format!("micro: {}", text(e))),
            }
            if got < FRAME {
                continue;
            }
            got = 0;
            // nothing at all is not silence: the phone's switch for the
            // microphone is off, or a call has it
            zeros = if f.iter().all(|s| *s == 0) { zeros + 1 } else { 0 };
            // (an emulator has no other sound)
            if zeros == 50 && crate::conf::get("zeros").is_none() {
                return Err("micro đang bị chặn".into());
            }
            if sent == 0 {
                log(&format!("mic: heard after {} ms", begun.elapsed().as_millis()));
            }
            sent += 1;
            if to.send(Ev::Mic(n, f.clone())).is_err() {
                return Ok(());
            }
        }
    }
    log(&format!("mic: closed after {} frames", sent));
    Ok(())
}

// ---- the loudspeaker ---------------------------------------------------------

struct Shared {
    flow: Mutex<Flow>,
    news: Condvar,
    /// enough, be quiet at once
    hush: AtomicBool,
    over: AtomicBool,
    /// how loud each part of the sound was since somebody asked, and is now
    out: Mutex<(Parts, Parts)>,
    /// quieter: somebody may be talking
    duck: AtomicBool,
}

pub struct Speaker(Arc<Shared>);

impl Speaker {
    /// `loud`: how loud it is right now, 0..100
    pub fn new(rate: u32, loud: impl Fn(i32) + Send + 'static) -> Result<Speaker, String> {
        let t = Instant::now();
        let s = Stream::open(false, rate, 0).map_err(|e| format!("loa: {}", text(e)))?;
        log(&format!("speaker: open in {} ms", t.elapsed().as_millis()));
        let shared = Arc::new(Shared { flow: Mutex::new(Flow::new(rate)), news: Condvar::new(), hush: AtomicBool::new(false), over: AtomicBool::new(false), out: Mutex::default(), duck: AtomicBool::new(false) });
        let mine = shared.clone();
        std::thread::Builder::new()
            .name("speaker".into())
            .stack_size(256 << 10)
            .spawn(move || {
                play(s, rate, &mine, loud);
                mine.over.store(true, Ordering::Release);
            })
            .map_err(|e| e.to_string())?;
        Ok(Speaker(shared))
    }
}

impl Out for Speaker {
    fn push(&mut self, pcm: &[i16]) {
        self.0.flow.lock().unwrap().push(pcm);
        self.0.news.notify_one();
    }
    fn end(&mut self) {
        self.0.flow.lock().unwrap().end();
        self.0.news.notify_one();
    }
    fn over(&self) -> bool {
        self.0.over.load(Ordering::Acquire)
    }
    fn loud(&self) -> Parts {
        let mut o = self.0.out.lock().unwrap();
        let now = o.1;
        std::mem::replace(&mut o.0, now)
    }
    fn duck(&mut self, on: bool) {
        self.0.duck.store(on, Ordering::Relaxed);
    }
}
impl Drop for Speaker {
    fn drop(&mut self) {
        self.0.hush.store(true, Ordering::Release);
        self.0.flow.lock().unwrap().cut();
        self.0.news.notify_one();
    }
}

fn play(first: Stream, rate: u32, s: &Shared, loud: impl Fn(i32)) {
    // (None: it broke; what comes is swallowed at the speed it would be heard)
    let mut out = Some(first);
    let mut buf = vec![0i16; rate as usize / 25];
    let (mut sent, mut lost) = (0i64, 0);
    // how loud each block is, and where it ends: the eyes move when it is
    // heard, not when it is written
    let mut blocks: VecDeque<(i64, i32, Parts)> = VecDeque::new();
    let mut gain = 1f32;
    let eyes = |out: &Option<Stream>, b: &mut VecDeque<(i64, i32, Parts)>| {
        let at = out.as_ref().map_or(i64::MAX, |o| o.heard());
        let mut o = s.out.lock().unwrap();
        let mut most = |p: &Parts| o.0.iter_mut().zip(p).for_each(|(a, b)| *a = a.max(*b));
        while b.len() > 1 && b[0].0 <= at {
            most(&b[0].2);
            b.pop_front();
        }
        if let Some(b) = b.front() {
            most(&b.2);
            o.1 = if b.0 > at { b.2 } else { Parts::default() };
            drop(o);
            loud(b.1);
        }
    };
    loop {
        let n = {
            let mut f = s.flow.lock().unwrap();
            match f.take(&mut buf) {
                Take::Play(n) => n,
                Take::Over => break,
                Take::Wait => {
                    drop(s.news.wait_timeout(f, Duration::from_millis(20)));
                    0
                }
            }
        };
        // (not from one sample to the next: that would crack)
        let want = if s.duck.load(Ordering::Relaxed) { 0.3 } else { 1.0 };
        if n > 0 && (gain, want) != (1.0, 1.0) {
            let step = (want - gain) / n as f32;
            for x in &mut buf[..n] {
                gain += step;
                *x = (*x as f32 * gain) as i16;
            }
            gain = want;
        }
        let mut at = 0;
        while at < n && !s.hush.load(Ordering::Acquire) {
            let r = match &out {
                Some(o) => o.write(&buf[at..n], 400),
                None => {
                    std::thread::sleep(Duration::from_millis(40));
                    Ok(n - at)
                }
            };
            match r {
                Ok(0) => {
                    log("speaker: stuck");
                    out = None;
                }
                Ok(k) => at += k,
                Err(e) => {
                    log(&format!("speaker: {}", text(e)));
                    lost += 1;
                    out = if e == DISCONNECTED && lost < 4 { Stream::open(false, rate, 0).ok() } else { None };
                    (sent, at) = (0, 0);
                    blocks.clear();
                }
            }
        }
        if n > 0 {
            sent += n as i64;
            blocks.push_back((sent, level(&buf[..n]), parts(&buf[..n], rate)));
        }
        eyes(&out, &mut blocks);
    }
    let Some(o) = &out else { return };
    if s.hush.load(Ordering::Acquire) {
        // (the system fades it)
        unsafe { AAudioStream_requestPause(o.0) };
        return std::thread::sleep(Duration::from_millis(30));
    }
    // the last word is still on its way
    unsafe { AAudioStream_requestStop(o.0) };
    let end = Instant::now() + Duration::from_millis(600);
    while o.heard() < sent && Instant::now() < end && !s.hush.load(Ordering::Acquire) {
        eyes(&out, &mut blocks);
        std::thread::sleep(Duration::from_millis(15));
    }
}
