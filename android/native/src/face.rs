//! The face's own thread: what is on the screen, and what draws it.
//!
//! At rest the island is the pad (the small window that is touched, it shows
//! the black) and two small layers cut out of one sheet (book.rs): a blink is
//! sent ahead as a whole, each frame with the time it is shown, so this thread
//! wakes once per blink and nothing is drawn. When it talks, is touched or
//! shows something, the GPU draws it live, a frame only while something moves;
//! a while later the GPU's context is gone again.
use crate::book::{self, Book, Eyes};
use crate::gpu::{Gl, Paper};
use crate::island::{Island, Mood, Place};
use crate::life::{Event, Life};
use crate::morph_engine::emotion;
use crate::{java, sys::*};
use jni::objects::GlobalRef;
use std::cell::Cell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Mutex;

const MS: i64 = 1_000_000;
const FRAME: i64 = 16_666_667;
/// the GPU's context stays this long after the last thing it drew
const LINGER: i64 = 10_000 * MS;
/// the part of the screen for talking, dp: around the hole, from the top
const STAGE: (f32, f32) = (184.0, 92.0);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    /// pictures at rest, the GPU when awake
    Auto,
    /// the GPU always (to compare)
    Gpu,
    Off,
}

pub enum Cmd {
    Attach(Plane, GlobalRef, i32, i32),
    Detach,
    Line(String),
    /// 0 down, 1 move, 2 up, 3 cancel; pixels
    Touch(i32, f32, f32),
    /// the pad shows the black of the resting island
    Inked,
    Screen(bool),
    Way(Way),
    Life(u8, u32),
    Stat(Sender<String>),
}

static CMDS: Mutex<VecDeque<Cmd>> = Mutex::new(VecDeque::new());
static LOOPER: AtomicPtr<ALooper> = AtomicPtr::new(std::ptr::null_mut());

pub fn send(c: Cmd) {
    CMDS.lock().unwrap().push_back(c);
    let l = LOOPER.load(Ordering::Acquire);
    if !l.is_null() {
        unsafe { ALooper_wake(l) };
    }
}

pub fn start() {
    let _ = std::thread::Builder::new().name("face".into()).stack_size(512 << 10).spawn(run);
}

thread_local! { static TICK: Cell<i64> = const { Cell::new(0) }; }
extern "C" fn tick(t: i64, _: *mut c_void) {
    TICK.set(t);
}

struct Root {
    plane: Plane,
    /// where the live island goes: its layers are made under it, already in place
    _stage: Plane,
    java_stage: java::Held,
    stage_px: (i32, i32, i32, i32),
}

/// the resting island's pictures
struct Shown {
    book: Book,
    _sheet: Sheet,
    eyes: [Plane; 2],
    now: Eyes,
    shift: (i32, i32),
    feel: Option<i32>,
    /// the last frame sent ahead is shown then
    until: i64,
}

/// Are the pictures on the screen? They and the live island are both there for
/// a moment whenever one takes over from the other.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Pics {
    Off,
    /// waiting for the pad to show the black
    Coming,
    On,
    /// the live island is above them, they go a moment later
    Going,
}

/// the live island
struct View {
    paper: Paper,
    _plane: Plane,
    _java: [java::Held; 2],
}

#[derive(Default)]
struct Stat {
    frames: u64,
    changes: u64,
    plays: u64,
    gl_ms: f32,
    first_ms: f32,
    book_ms: f32,
}

struct Face {
    root: Option<Root>,
    place: Place,
    shown: Option<Shown>,
    pics: Pics,
    // (the view goes before the context it belongs to)
    view: Option<View>,
    gl: Option<Gl>,
    island: Island,
    life: Life,
    way: Way,
    lit: bool,
    ticking: bool,
    last: i64,
    // what is due later; i64::MAX: nothing
    hide_book: i64,
    drop_view: i64,
    drop_gl: i64,
    calm_at: i64,
    feel_end: i64,
    /// a show of all states, until the voice is there: which one, when the next
    demo: (u8, i64),
    stat: Stat,
}

fn run() {
    let looper = unsafe { ALooper_prepare(0) };
    unsafe { ALooper_acquire(looper) };
    LOOPER.store(looper, Ordering::Release);
    let t = now();
    let mut f = Face {
        root: None,
        place: Place::default(),
        shown: None,
        pics: Pics::Off,
        view: None,
        gl: None,
        island: Island::new(Place::default()),
        life: Life::new(t, (t / 1000) as u32),
        way: Way::Auto,
        lit: true,
        ticking: false,
        last: 0,
        hide_book: i64::MAX,
        drop_view: i64::MAX,
        drop_gl: i64::MAX,
        calm_at: i64::MAX,
        feel_end: i64::MAX,
        demo: (0, i64::MAX),
        stat: Stat::default(),
    };
    loop {
        let wait = f.due().saturating_sub(now());
        // (up, so that it does not wake a hair early and sleep again)
        let ms = if wait > 3_600_000 * MS { -1 } else { ((wait + MS - 1) / MS).max(0) as i32 };
        unsafe { ALooper_pollOnce(ms, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
        let t = TICK.replace(0);
        if t != 0 {
            f.ticking = false;
            f.frame(t);
        }
        loop {
            let Some(c) = CMDS.lock().unwrap().pop_front() else { break };
            f.cmd(c);
        }
        f.timers(now());
    }
}

impl Face {
    fn due(&self) -> i64 {
        let life = if self.lit && self.root.is_some() && self.way != Way::Off { self.life.due() } else { i64::MAX };
        [self.hide_book, self.drop_view, self.drop_gl, self.calm_at, self.feel_end, self.demo.1, life].into_iter().min().unwrap_or(i64::MAX)
    }

    fn cmd(&mut self, c: Cmd) {
        match c {
            Cmd::Attach(plane, java, w, wide) => self.attach(plane, java, w, wide),
            Cmd::Detach => self.detach(),
            Cmd::Line(s) => self.line(&s),
            Cmd::Touch(a, x, y) => self.touch(a, x, y),
            Cmd::Inked => self.inked(),
            Cmd::Screen(on) => self.screen(on),
            Cmd::Way(w) => {
                self.way = w;
                self.settle();
            }
            Cmd::Life(lively, seed) => {
                self.life.lively = lively;
                self.stat = Stat { gl_ms: self.stat.gl_ms, first_ms: self.stat.first_ms, book_ms: self.stat.book_ms, ..Default::default() };
                self.life.reseed(now(), seed);
            }
            Cmd::Stat(s) => {
                let _ = s.send(format!(
                    "way {:?}, mood {:?}, gpu {}, view {}, pictures {:?}, book {}, frames {}, plays {}, changes {}, gpu ready in {:.1} ms, first frame in {:.1} ms, book in {:.1} ms",
                    self.way,
                    self.island.mood,
                    self.gl.is_some(),
                    self.view.is_some(),
                    self.pics,
                    self.shown.as_ref().map_or("no".into(), |s| format!("{}x{}", s.book.w, s.book.h)),
                    self.stat.frames,
                    self.stat.plays,
                    self.stat.changes,
                    self.stat.gl_ms,
                    self.stat.first_ms,
                    self.stat.book_ms
                ));
            }
        }
    }

    /// `w`: the screen's width now, `wide`: the panel's own (the hole is given in its pixels)
    fn attach(&mut self, plane: Plane, java_root: GlobalRef, w: i32, wide: i32) {
        self.detach();
        let px = w as f32 / 360.0;
        let mut place = Place { px, size: self.place.size, ..Default::default() };
        if let Some((x0, y0, x1, y1)) = hole(&prop(c"ro.oplus.display.screenhole.positon")) {
            let k = 360.0 / wide.max(1) as f32;
            place.hole = (((x0 + x1) / 2.0 * k * px).round() / px, (y0 + y1) / 2.0 * k);
            place.hole_r = (x1 - x0) / 2.0 * k;
        }
        log(&format!("attached: {w} px wide, the lens at {:?}, {:.1} dp", place.hole, place.hole_r));
        let (sw, sh) = ((STAGE.0 * px) as i32 / 2 * 2, (STAGE.1 * px) as i32 / 2 * 2);
        let at = ((place.hole.0 * px) as i32 - sw / 2, 0);
        // one place for all live layers, set once
        let Some((stage, java_stage)) = java::with(|env, c| {
            let o = env.call_static_method(c, "layer", "(Landroid/view/SurfaceControl;II)Landroid/view/SurfaceControl;", &[jni::objects::JValue::Object(java_root.as_obj()), 0.into(), 0.into()])?.l()?;
            let p = Plane(unsafe { ASurfaceControl_fromJava(env.get_raw().cast(), o.as_raw().cast()) });
            Ok((p, java::Held(env.new_global_ref(o)?)))
        }) else { return };
        let c = Change::new();
        c.place(&stage, at.0, at.1);
        c.z(&stage, 10);
        c.go();
        if self.place != place {
            self.island = Island::new(place);
            self.place = place;
        }
        self.root = Some(Root { plane, _stage: stage, java_stage, stage_px: (at.0, at.1, sw, sh) });
        self.settle();
    }

    fn detach(&mut self) {
        self.view = None;
        self.gl = None;
        self.shown = None;
        self.root = None;
        self.pics = Pics::Off;
        (self.hide_book, self.drop_view, self.drop_gl) = (i64::MAX, i64::MAX, i64::MAX);
        self.pad();
    }

    /// what should be there now, after a change of the way
    fn settle(&mut self) {
        match self.way {
            Way::Off => {
                self.view = None;
                self.gl = None;
                self.shown = None;
                self.pics = Pics::Off;
                self.pad();
            }
            Way::Gpu => {
                self.awake();
                self.shown = None;
                self.pics = Pics::Off;
                self.pad();
            }
            Way::Auto => {
                if self.shown.is_none() {
                    self.make_book();
                }
                if self.at_rest() && self.shown.is_some() {
                    self.rest();
                } else {
                    self.awake();
                    self.pad();
                }
            }
        }
    }

    fn at_rest(&self) -> bool {
        self.island.mood == Mood::Idle && !self.island.held
    }

    /// the window that is touched: as large as the island is going to be
    fn pad(&self) {
        if self.root.is_none() || self.way == Way::Off {
            return java::pad([0; 4], [0.0; 5]);
        }
        // (while they are going, they stay until the live island is surely there)
        if self.pics == Pics::Going {
            return;
        }
        let (x, y, w, h) = self.island.target();
        let s = self.place.px;
        let at = [((x - 3.0) * s).floor() as i32, 0, ((x + w + 3.0) * s).ceil() as i32, ((y + h + 3.0) * s).ceil() as i32];
        let black = match &self.shown {
            Some(b) if self.pics != Pics::Off => b.book.body,
            _ => [0.0; 5],
        };
        java::pad(at, black);
    }

    // ---- the resting island -------------------------------------------------

    fn make_book(&mut self) {
        let Some(root) = &self.root else { return };
        let t = now();
        let own = self.gl.is_none();
        let gl = match self.gl.take().map_or_else(Gl::new, Ok) {
            Ok(g) => g,
            Err(e) => return log(&format!("gpu: {e}")),
        };
        let book = Book::new(self.place);
        let sheet = java::sheet(book.w, book.h, |win| match gl.paper(win, book.w, book.h) {
            Ok(p) => {
                let ok = gl.book(&p, &book);
                gl.off();
                ok
            }
            Err(e) => {
                log(&format!("book: {e}"));
                false
            }
        });
        if !own {
            self.gl = Some(gl);
        }
        let Some(sheet) = sheet else { return log("no book") };
        let eyes = [Plane::under(&root.plane, c"eye left"), Plane::under(&root.plane, c"eye right")];
        let c = Change::new();
        for (p, e) in eyes.iter().zip(book.rest) {
            c.show(p, false);
            c.z(p, 2);
            c.sheet(p, &sheet, true);
            c.part(p, (e.x, e.y), (e.w, e.h), e.to);
        }
        c.go();
        self.stat.book_ms = (now() - t) as f32 / MS as f32;
        self.shown = Some(Shown { now: book.rest, book, _sheet: sheet, eyes, shift: (0, 0), feel: None, until: 0 });
    }

    /// The pictures take over from the GPU: first the black on the pad, then
    /// (`inked`) the eyes, then the live island goes
    fn rest(&mut self) {
        if self.shown.is_none() {
            return;
        }
        self.hide_book = i64::MAX;
        self.pics = Pics::Coming;
        self.pad();
        self.drop_gl = if self.gl.is_some() { now() + LINGER } else { i64::MAX };
    }

    fn inked(&mut self) {
        if self.pics != Pics::Coming {
            return;
        }
        let Some(s) = &mut self.shown else { return };
        let c = Change::new();
        for (p, e) in s.eyes.iter().zip(s.book.rest) {
            c.part(p, (e.x, e.y), (e.w, e.h), e.to);
            c.show(p, true);
        }
        c.go();
        let t = now();
        (s.now, s.shift, s.until) = (s.book.rest, (0, 0), t);
        self.pics = Pics::On;
        if self.view.is_some() {
            self.drop_view = t + 50 * MS;
        }
    }

    /// the live island is there: away with the pictures
    fn unrest(&mut self) {
        self.hide_book = i64::MAX;
        if let Some(s) = &self.shown {
            let c = Change::new();
            for p in &s.eyes {
                c.show(p, false);
            }
            c.go();
        }
        self.pics = Pics::Off;
        self.pad();
    }

    /// Frames of the resting eyes, all at once, each with its time
    fn send_frames(&mut self, frames: impl Iterator<Item = (Eyes, (i32, i32))>) {
        let Some(s) = &mut self.shown else { return };
        let mut t = (now() + 10 * MS).max(s.until + FRAME);
        for (eyes, shift) in frames {
            if eyes != s.now || shift != s.shift {
                let c = Change::new().at(t);
                for (p, e) in s.eyes.iter().zip(eyes) {
                    c.part(p, (e.x, e.y), (e.w, e.h), (e.to.0 + shift.0, e.to.1 + shift.1));
                }
                c.go();
                self.stat.changes += 1;
                (s.now, s.shift, s.until) = (eyes, shift, t);
            }
            t += FRAME;
        }
        self.stat.plays += 1;
    }

    fn event(&mut self, e: Event) {
        let live = self.view.is_some() || self.shown.is_none();
        let ew = self.place.size * 10.0;
        match e {
            Event::Blink if live => {
                if self.island.mood != Mood::Think {
                    self.island.blink();
                    self.tick();
                }
            }
            Event::Look(x, y) if live => {
                self.island.look = (x * 13.0, y * 7.0);
                self.tick();
            }
            Event::Feel(n) if live => {
                if self.at_rest() {
                    self.island.expr = emotion(book::IDLE[n as usize % book::IDLE.len()]);
                    self.feel_end = now() + 2400 * MS;
                    self.tick();
                }
            }
            Event::Blink => {
                let s = self.shown.as_ref().unwrap();
                if s.feel.is_none() {
                    let (shift, f) = (s.shift, s.book.blink.clone());
                    self.send_frames(f.into_iter().map(|e| (e, shift)));
                }
            }
            Event::Look(x, y) => {
                let s = self.shown.as_ref().unwrap();
                // as far as the engine's own look goes at this size
                let k = ew * self.place.px * 0.17;
                let (a, b, eyes) = (s.shift, ((x * k).round() as i32, (y * k * 0.8).round() as i32), s.now);
                self.send_frames((1..=18).map(|n| (eyes, book::glide(a, b, n as f32 / 18.0))));
            }
            Event::Feel(n) => {
                let s = self.shown.as_mut().unwrap();
                let e = emotion(book::IDLE[n as usize % book::IDLE.len()]);
                if let Some(f) = s.book.change(e).cloned() {
                    s.feel = Some(e);
                    let a = s.shift;
                    // and home from wherever they looked
                    self.send_frames(f.into_iter().enumerate().map(|(n, e)| (e, book::glide(a, (0, 0), (n + 1) as f32 / 12.0))));
                    self.feel_end = now() + 2400 * MS;
                }
            }
        }
    }

    fn feel_over(&mut self) {
        self.feel_end = i64::MAX;
        self.island.expr = 0;
        if self.view.is_some() {
            return self.tick();
        }
        let Some(s) = &mut self.shown else { return };
        if let Some(f) = s.feel.take().and_then(|e| s.book.change(e).cloned()) {
            // the same way back
            let rest = s.book.rest;
            self.send_frames(f.into_iter().rev().skip(1).chain([rest]).map(|e| (e, (0, 0))));
        }
    }

    // ---- the live island ------------------------------------------------------

    /// the GPU shows it from now on
    fn awake(&mut self) {
        let (Some(root), true, false) = (&self.root, self.lit, self.way == Way::Off) else { return };
        self.drop_view = i64::MAX;
        self.drop_gl = i64::MAX;
        if self.view.is_some() {
            self.leave();
            return self.tick();
        }
        let t = now();
        if self.gl.is_none() {
            match Gl::new() {
                Ok(g) => self.gl = Some(g),
                Err(e) => return log(&format!("gpu: {e}")),
            }
            self.stat.gl_ms = (now() - t) as f32 / MS as f32;
        }
        let gl = self.gl.as_ref().unwrap();
        let (_, _, w, h) = root.stage_px;
        let Some((plane, win, java)) = java::canvas(&root.java_stage.0, w, h) else { return };
        match gl.paper(win, w, h) {
            Ok(paper) => self.view = Some(View { paper, _plane: plane, _java: java }),
            Err(e) => return log(&format!("view: {e}")),
        }
        self.last = 0;
        self.draw();
        self.stat.first_ms = (now() - t) as f32 / MS as f32;
        self.leave();
        self.tick();
    }

    /// the same picture is there twice now: the pictures may go
    fn leave(&mut self) {
        if self.pics != Pics::Off {
            self.pics = Pics::Going;
            self.hide_book = now() + 50 * MS;
        }
    }

    fn tick(&mut self) {
        if !self.ticking && self.view.is_some() {
            self.ticking = true;
            unsafe { AChoreographer_postFrameCallback64(AChoreographer_getInstance(), tick, std::ptr::null_mut()) };
        }
    }

    fn draw(&mut self) {
        let (Some(gl), Some(v), Some(root)) = (&self.gl, &self.view, &self.root) else { return };
        let s = self.place.px;
        let at = (root.stage_px.0 as f32 / s, root.stage_px.1 as f32 / s);
        gl.island(&v.paper, &mut self.island.layers(), at, s);
        self.stat.frames += 1;
    }

    fn frame(&mut self, t: i64) {
        if self.view.is_none() || !self.lit {
            return;
        }
        let dt = if self.last == 0 { 1.0 / 120.0 } else { (t - self.last) as f32 / 1e9 };
        self.last = t;
        if self.demo.0 != 0 && self.demo.1 != i64::MAX && matches!(self.island.mood, Mood::Listen | Mood::Speak) {
            let s = t as f32 / 1e9;
            self.island.voice((0.35 + 0.35 * (s * 9.0).sin() * (s * 2.3).sin()).max(0.0));
        }
        let moving = self.island.step(dt);
        self.draw();
        if moving {
            self.tick();
        } else {
            self.last = 0;
            if self.way == Way::Auto && self.at_rest() && self.feel_end == i64::MAX && self.island.look == (0.0, 0.0) {
                self.rest();
            }
        }
    }

    // ---- what happens ----------------------------------------------------------

    fn timers(&mut self, t: i64) {
        if t >= self.hide_book {
            self.unrest();
        }
        if t >= self.drop_view {
            self.drop_view = i64::MAX;
            if let Some(gl) = &self.gl {
                gl.off();
            }
            self.view = None;
        }
        if t >= self.drop_gl {
            self.drop_gl = i64::MAX;
            self.view = None;
            self.gl = None;
        }
        if t >= self.calm_at {
            self.calm_at = i64::MAX;
            self.mood(Mood::Idle);
        }
        if t >= self.feel_end {
            self.feel_over();
        }
        if t >= self.demo.1 {
            self.demo_next(t);
        }
        if self.lit && self.root.is_some() && self.way != Way::Off {
            if let Some(e) = self.life.next(t) {
                self.event(e);
            }
        }
    }

    fn mood(&mut self, m: Mood) {
        if m == self.island.mood {
            return;
        }
        self.island.set(m);
        self.island.look = (0.0, 0.0);
        self.feel_end = i64::MAX;
        if m == Mood::Idle {
            self.island.expr = 0;
            self.life.restart(now());
        }
        if let Some(s) = &mut self.shown {
            s.feel = None;
        }
        self.awake();
        self.pad();
    }

    /// a line of DeskBot's face protocol
    fn line(&mut self, s: &str) {
        let arg = |p: &str| s.strip_prefix(p).map(str::trim);
        if let Some(l) = arg("@LVL ") {
            self.island.voice(l.parse::<f32>().unwrap_or(0.0) / 100.0);
            self.tick();
        } else if let Some(n) = arg("@EMO ") {
            self.island.expr = emotion(n);
            self.tick();
        } else if !s.starts_with('@') {
            self.calm_at = i64::MAX;
            self.mood(match s {
                "LISTENING" => Mood::Listen,
                "SPEAKING" => Mood::Speak,
                "DANG NGHI" => Mood::Think,
                "DANG KET NOI" => Mood::Connect,
                "KHONG NGHE RO" => Mood::Error,
                _ if s.starts_with("ERROR") => Mood::Error,
                _ => Mood::Idle,
            });
            if self.island.mood == Mood::Error {
                self.calm_at = now() + 2500 * MS;
            }
        }
    }

    fn demo_next(&mut self, t: i64) {
        const S: i64 = 1000 * MS;
        let (n, _) = self.demo;
        self.demo = match n {
            1 => (2, t + 2 * S),
            2 => (3, t + 4 * S),
            _ => (0, i64::MAX),
        };
        match n {
            1 => self.mood(Mood::Think),
            2 => {
                const E: [&str; 8] = ["happy", "loving", "starstruck", "laughing", "cool", "surprised", "cat", "singing"];
                self.island.expr = emotion(E[(t / MS) as usize % E.len()]);
                self.mood(Mood::Speak);
            }
            _ => self.mood(Mood::Idle),
        }
    }

    fn touch(&mut self, what: i32, _x: f32, _y: f32) {
        let held = what == 0 || (what == 1 && self.island.held);
        if held != self.island.held {
            self.island.held = held;
            self.awake();
            self.pad();
            if what == 2 {
                if self.island.mood == Mood::Idle {
                    self.demo = (1, now() + 3000 * MS);
                    self.mood(Mood::Listen);
                } else {
                    self.demo = (0, i64::MAX);
                    self.mood(Mood::Idle);
                }
            }
        }
    }

    fn screen(&mut self, on: bool) {
        self.lit = on;
        if on {
            self.life.restart(now());
            if self.pics != Pics::On {
                self.settle();
            }
        } else {
            // nobody sees it: no context, no timers
            if self.pics == Pics::Going {
                self.unrest();
            }
            self.view = None;
            self.gl = None;
            (self.drop_view, self.drop_gl) = (i64::MAX, i64::MAX);
        }
    }
}

/// "599,45:673,119" - left, top, right, bottom
fn hole(s: &str) -> Option<(f32, f32, f32, f32)> {
    let v: Vec<f32> = s.split([',', ':']).filter_map(|v| v.trim().parse().ok()).collect();
    match v[..] {
        [a, b, c, d] if c > a && d > b => Some((a, b, c, d)),
        _ => None,
    }
}
