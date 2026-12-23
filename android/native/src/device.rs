//! The talk on this phone: its face, its ears and its mouth.
use crate::face::{self, Cmd};
use crate::voice::{Body, Ev, Out, Voice, OTA, TIMES};
use crate::{audio, java, sys};
use serde_json::Value;
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;

static TALK: OnceLock<Sender<Ev>> = OnceLock::new();

/// something for the talk: a touch, an answer that took a while
pub fn tell(e: Ev) {
    if let Some(t) = TALK.get() {
        let _ = t.send(e);
    }
}

pub fn start() {
    let (tx, rx) = channel();
    if TALK.set(tx.clone()).is_err() {
        return;
    }
    let _ = std::thread::Builder::new().name("voice".into()).spawn(move || Voice::new(Phone(tx), rx, OTA, TIMES, sys::now() as u32).run());
}

struct Phone(Sender<Ev>);

impl Body for Phone {
    fn face(&self, line: &str) {
        face::send(Cmd::Line(line.into()));
    }
    fn mic(&self, n: u32) {
        audio::mic(n, self.0.clone());
    }
    fn speaker(&self, rate: u32) -> Result<Box<dyn Out>, String> {
        let s = audio::Speaker::new(rate, |l| face::send(Cmd::Line(format!("@LVL {l}"))))?;
        Ok(Box::new(s))
    }
    fn focus(&self, on: bool) {
        java::focus(on);
    }
    fn mcp(&self, msg: &Value, _session: &str) -> Option<Value> {
        crate::tools::answer(msg, &java::Hands)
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
