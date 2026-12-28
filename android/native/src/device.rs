//! The talk on this phone: its face, its ears and its mouth.
use crate::face::{self, Cmd};
use crate::place::PC;
use crate::ssh::Next;
use crate::voice::{Body, Ev, Out, Voice, OTA, TIMES};
use crate::{act, audio, claude, eye, java, own, sys, tools};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static TALK: OnceLock<Sender<Ev>> = OnceLock::new();
/// nobody listens or talks
static IDLE: AtomicBool = AtomicBool::new(true);
/// it reads something aloud by itself; enough of that
static READS: AtomicBool = AtomicBool::new(false);
static HUSH: AtomicBool = AtomicBool::new(false);

/// something for the talk: a touch, an answer that took a while
pub fn tell(e: Ev) {
    // (a touch while it reads aloud: be quiet, no more)
    if READS.load(Relaxed) && matches!(e, Ev::Tap | Ev::Hold | Ev::Cancel) {
        return HUSH.store(true, Relaxed);
    }
    // (and while it scrolls by itself: enough of that)
    if matches!(e, Ev::Tap | Ev::Hold | Ev::Cancel) && crate::phone::still() && !matches!(e, Ev::Cancel) {
        return line("@NOTE Dừng lướt rồi nha");
    }
    if let Some(t) = TALK.get() {
        let _ = t.send(e);
    }
}

pub fn start() {
    let (tx, rx) = channel();
    if TALK.set(tx.clone()).is_err() {
        return;
    }
    let _ = act::SCREEN.set(java::card);
    let _ = act::SEEN.set(java::seen);
    let _ = own::CHANGED.set(|| face::send(Cmd::Conf));
    let _ = tools::HANDS.set(Box::new(java::Hands));
    let _ = act::PEN.set(|to| tell(to.map_or(Ev::Cancel, |(to, secs)| Ev::Write(to, secs))));
    let _ = act::TALK.set(|s| tell(Ev::Anew(s.into())));
    let _ = eye::ASK.set(crate::voice::greet);
    let _ = claude::TELL.set(claude::Tell { note: |s| line(&format!("@NOTE {}", s.replace('\n', " "))), aloud });
    let _ = std::thread::Builder::new().name("voice".into()).spawn(move || Voice::new(Phone(tx), rx, OTA, TIMES, sys::now() as u32).run());
}

/// A recording is heard instead of the microphone, and only written down:
/// nothing is played and nothing kept
pub fn trial(file: &str) -> String {
    let b = match std::fs::read(file) {
        Ok(b) => b,
        Err(e) => return format!("{file}: {e}"),
    };
    let pcm: Vec<i16> = b.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
    let secs = pcm.len() / 16000;
    *audio::INSTEAD.lock().unwrap() = Some(pcm.into());
    let (tx, rx) = channel();
    tell(Ev::Write(tx, 8));
    let _ = std::thread::Builder::new().name("trial".into()).spawn(move || {
        let t = Instant::now();
        for s in rx {
            sys::log(&format!("ear: {:.1} {s}", t.elapsed().as_secs_f32()));
        }
        *audio::INSTEAD.lock().unwrap() = None;
        sys::log(&format!("ear: over after {:.1} s", t.elapsed().as_secs_f32()));
    });
    format!("{secs} s; the answer is in the log")
}

fn line(s: &str) {
    face::send(Cmd::Line(s.into()));
}

struct Phone(Sender<Ev>);

impl Body for Phone {
    fn face(&self, s: &str) {
        match s {
            "READY" | "ERROR" => IDLE.store(true, Relaxed),
            "LISTENING" | "SPEAKING" | "DANG NGHI" => IDLE.store(false, Relaxed),
            _ => {}
        }
        line(s);
    }
    fn mic(&self, n: u32) {
        audio::mic(n, self.0.clone());
    }
    fn speaker(&self, rate: u32) -> Result<Box<dyn Out>, String> {
        Ok(Box::new(speaker(rate)?))
    }
    fn way(&self) -> String {
        java::way()
    }
    fn focus(&self, on: bool) {
        java::focus(on);
    }
    fn mcp(&self, msg: &Value, session: &str) -> Option<Value> {
        let (tx, s) = (self.0.clone(), session.to_string());
        tools::handle(msg, move |r| {
            let _ = tx.send(Ev::Reply(s.clone(), r));
        })
    }
    fn rest(&self) {
        // what the talk needed goes back to the phone
        const M_PURGE: i32 = -101;
        unsafe { mallopt(M_PURGE, 0) };
    }
    fn log(&self, s: &str) {
        sys::log(s);
    }
}

extern "C" {
    fn mallopt(what: i32, v: i32) -> i32;
}

fn speaker(rate: u32) -> Result<audio::Speaker, String> {
    audio::Speaker::new(rate, |l| line(&format!("@LVL {l}")))
}

/// Reads text aloud with the voice on the computer (not the voice server's),
/// once nobody talks
fn aloud(text: String) {
    let _ = std::thread::Builder::new().name("aloud".into()).spawn(move || {
        static ONE: Mutex<()> = Mutex::new(());
        let _g = ONE.lock().unwrap();
        let end = Instant::now() + Duration::from_secs(120);
        while !IDLE.load(Relaxed) {
            if Instant::now() > end {
                return;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        if let Err(e) = read(&text) {
            sys::log(&format!("aloud: {e}"));
            line(&format!("@NOTE {}", text.replace('\n', " ")));
        }
    });
}

fn read(text: &str) -> Result<(), String> {
    HUSH.store(false, Relaxed);
    let r = play(text);
    if READS.swap(false, Relaxed) {
        java::focus(false);
        line("READY");
    }
    r
}

/// (the speaker is closed when this is over, before others may sound again)
fn play(text: &str) -> Result<(), String> {
    let (mut i, mut o) = PC.exec("say")?;
    i.write(text.as_bytes())?;
    i.end();
    let (mut out, mut odd) = (None::<audio::Speaker>, Vec::new());
    while !HUSH.load(Relaxed) {
        match o.next(Duration::from_millis(if out.is_some() { 100 } else { 15_000 })) {
            Next::Data(b) => {
                if out.is_none() {
                    READS.store(true, Relaxed);
                    java::focus(true);
                    line("SPEAKING");
                    line(&format!("@TXT {}", text.replace('\n', " ")));
                    out = Some(speaker(16000)?);
                }
                odd.extend(b);
                let n = odd.len() & !1;
                let pcm: Vec<i16> = odd.drain(..n).collect::<Vec<u8>>().chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
                if let Some(s) = &mut out {
                    s.push(&pcm);
                }
            }
            Next::Nothing if out.is_none() => return Err("máy tính không đọc được".into()),
            Next::Nothing => {}
            Next::Over(c) => {
                let Some(s) = &mut out else { return Err(format!("máy tính không đọc được ({c:?})")) };
                s.end();
                while !s.over() && !HUSH.load(Relaxed) {
                    std::thread::sleep(Duration::from_millis(40));
                }
                return Ok(());
            }
        }
    }
    Ok(())
}
