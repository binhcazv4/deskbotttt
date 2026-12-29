//! The face's own thread: what is on the screen, and what draws it.
//!
//! At rest the head is the pad (the small window that is touched, it shows the
//! black) and two small layers cut out of one sheet (book.rs): a blink is sent
//! ahead as a whole, each frame with the time it is shown, so this thread wakes
//! once per blink and nothing is drawn. When it talks, is touched or carried,
//! the GPU draws it live, a frame only while something moves; a while later the
//! GPU's context is gone again.
use crate::book::{self, Book, Eyes};
use crate::feel::{self, long, Go, FEELS};
use crate::gpu::{Gl, Paper};
use crate::island::{style, Crop, Hears, Island, Mood, Place, Talks, Trick};
use crate::life::{Event, Life};
use crate::luck::{self, Luck, Mind};
use crate::pet::{self, Deed, Pet};
use crate::react::{self, React, Wish};
use crate::skins::{self, Skin};
use crate::voice::Ev;
use crate::{conf, device, java, own, sys::*, tools, wits};
use jni::objects::GlobalRef;
use std::cell::Cell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Mutex;

const MS: i64 = 1_000_000;
const FRAME: i64 = 16_666_667;
const NEVER: i64 = i64::MAX;
/// the GPU's context stays this long after the last thing it drew
const LINGER: i64 = 10_000 * MS;
/// a small feeling at rest lasts so long
/// how a line of the news begins that one touch may take
const OFFER: char = '\u{2}';
const WHILE: i64 = 2_000 * MS;
/// the resting pictures are made anew, with other feelings, after so long
const STALE: i64 = 600_000 * MS;
/// a finger that goes so far (dp) carries
const FAR: f32 = 9.0;
/// lines in the bubble, the size of the letters (dp)
const LINES: i32 = 4;
const LETTERS: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    /// pictures at rest, the GPU when awake
    Auto,
    /// the GPU always (to compare)
    Gpu,
    Off,
}

pub enum Cmd {
    /// the window's layer, and the screen it is on
    Attach(Plane, GlobalRef, Place),
    Detach,
    Line(String),
    /// 0 down, 1 move, 2 up, 3 cancel; pixels
    Touch(i32, f32, f32),
    /// the pad shows the black of the resting head
    Inked,
    Screen(bool),
    Way(Way),
    Life(u8, u32),
    /// a setting was changed
    Conf,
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

/// A place for live layers. It is there before they are: what is sent to the
/// screen waits in line, and a layer that had to be placed first could be seen
/// elsewhere while a blink is still going on
struct Spot {
    plane: Plane,
    java: java::Held,
    at: (i32, i32),
    size: (i32, i32),
    crop: Crop,
}

impl Spot {
    fn new(root: &GlobalRef, z: i32, at: (i32, i32), size: (i32, i32)) -> Option<Spot> {
        let (plane, java) = java::spot(root)?;
        let c = Change::new();
        c.place(&plane, at.0, at.1);
        c.z(&plane, z);
        c.go();
        Some(Spot { plane, java, at, size, crop: Crop::new(size) })
    }
    fn clip(&mut self, need: [i32; 4], calm: bool, room: i32) {
        if self.crop.draws(need, calm, room, now()) {
            let c = Change::new();
            c.crop(&self.plane, self.crop.now);
            c.go();
        }
    }
    fn go(&mut self, at: (i32, i32)) {
        if at != self.at {
            let c = Change::new();
            c.place(&self.plane, at.0, at.1);
            c.go();
            self.at = at;
        }
    }
}

struct Root {
    plane: Plane,
    /// at its edge, and carried around
    stage: Spot,
    head: Spot,
}

/// the resting head's pictures
struct Shown {
    book: Book,
    _sheet: Sheet,
    eyes: [Plane; 2],
    now: Eyes,
    /// where each eye is, away from its place
    shift: [(i32, i32); 2],
    /// which feeling, and how much of its movement was sent (seconds)
    feel: Option<(usize, f32)>,
    /// dressed up: how many frames its tail wags already, and shall
    wag: Option<(usize, usize)>,
    /// the last frame sent ahead is shown then
    until: i64,
    made: i64,
}

/// Are the pictures on the screen? They and the live head are both there for a
/// moment whenever one takes over from the other.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Pics {
    Off,
    /// waiting for the pad to show the black
    Coming,
    On,
    /// the live head is above them, they go a moment later
    Going,
}

/// the live head
struct View {
    paper: Paper,
    head: bool,
    _plane: Plane,
    _java: [java::Held; 2],
}

/// what stands in the bubble: a picture of its own over it
struct Words {
    plane: Plane,
    _sheet: Sheet,
    size: (i32, i32),
    at: (i32, i32),
    alpha: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hold {
    Press,
    Talk,
    Carry,
}

struct Finger {
    down: (f32, f32),
    at: (f32, f32),
    t: i64,
    /// when it went away from where it came down
    left: i64,
    /// dp per second
    v: (f32, f32),
    what: Hold,
    /// when it last turned round, how often in a row: fast across (a shake),
    /// slowly either way (a stroke)
    turns: (i64, u32, f32),
    rubs: [(i64, u32, f32); 2],
}

/// while it waits for an answer: since when, for what, how many faces it made
struct Wait {
    since: i64,
    what: String,
    turns: u32,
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
    shown: Option<Shown>,
    pics: Pics,
    // (the views go before the context they belong to)
    view: Option<View>,
    going: Vec<(i64, View)>,
    words: Option<Words>,
    gl: Option<Gl>,
    island: Island,
    life: Life,
    way: Way,
    lit: bool,
    ticking: bool,
    last: i64,
    finger: Option<Finger>,
    /// let go before it could be carried: where, how fast
    fling: Option<((f32, f32), (f32, f32))>,
    pad_at: Cell<[i32; 4]>,
    // what is due later
    hide_book: i64,
    drop_gl: i64,
    calm_at: i64,
    /// told to lie still until then; 0: it was not
    still: i64,
    feel_end: i64,
    sway_at: i64,
    hold_at: i64,
    grab_at: i64,
    page_at: i64,
    /// the words that did not fit
    more: String,
    /// news for when somebody looks and nobody talks
    news: VecDeque<String>,
    // what it thinks and how it is
    react: React,
    pet: Pet,
    dice: u32,
    /// chance: whether it has a say, what it chose last; the day its eyes are of
    random: bool,
    luck: Luck,
    day: i64,
    /// on its way back to sleep, until then
    bye: i64,
    /// it was flicked away: until then, what still comes of that talk is not shown
    told_off: i64,
    wait: Option<Wait>,
    wait_at: i64,
    /// the rest of the sentence's faces
    beats: VecDeque<(i64, usize)>,
    /// somebody asked for a face: until then no other
    pinned: i64,
    /// it comes out with this then, for so many seconds
    later: Option<(i64, usize, f32)>,
    /// the next small trick, soon after another: this one, or any
    soon: Option<(i64, Option<Trick>)>,
    /// and so many more after that
    acts: u8,
    /// told not to turn into anything; or by itself, until then
    told: Option<Skin>,
    undress: i64,
    /// when it was tapped; twice quickly: it is typed to, then
    taps: VecDeque<i64>,
    type_at: i64,
    /// what the bubble offers (wits.rs), since when: a tap takes it
    offer: Option<(u64, i64)>,
    /// it thinks about what was typed (orders.rs), nobody talks
    typed: bool,
    /// since when somebody looks
    lit_at: i64,
    stat: Stat,
}

fn run() {
    let looper = unsafe { ALooper_prepare(0) };
    unsafe { ALooper_acquire(looper) };
    LOOPER.store(looper, Ordering::Release);
    let t = now();
    let mut f = Face {
        root: None,
        shown: None,
        pics: Pics::Off,
        view: None,
        going: Vec::new(),
        words: None,
        gl: None,
        island: Island::new(Place::default()),
        life: Life::new(t, (t / 1000) as u32),
        way: Way::Auto,
        lit: true,
        ticking: false,
        last: 0,
        finger: None,
        fling: None,
        pad_at: Cell::new([0; 4]),
        hide_book: NEVER,
        drop_gl: NEVER,
        calm_at: NEVER,
        still: 0,
        feel_end: NEVER,
        sway_at: NEVER,
        hold_at: NEVER,
        grab_at: NEVER,
        page_at: NEVER,
        more: String::new(),
        news: VecDeque::new(),
        react: React::new((t / 777) as u32),
        pet: Pet::load(own::now()),
        dice: (t / 1000) as u32,
        random: luck::on(),
        luck: Luck::new((t / 333) as u32),
        day: -1,
        bye: 0,
        told_off: 0,
        wait: None,
        wait_at: NEVER,
        beats: VecDeque::new(),
        pinned: 0,
        later: None,
        soon: None,
        acts: 0,
        told: told(),
        undress: NEVER,
        taps: VecDeque::new(),
        type_at: NEVER,
        offer: None,
        typed: false,
        lit_at: t,
        stat: Stat::default(),
    };
    f.life.lively = own::num("lively") as u8;
    f.react.sass = own::num("sass") as u8;
    f.react.rare = f.random;
    f.island.wear(f.told.unwrap_or_default());
    loop {
        let wait = f.due().saturating_sub(now());
        // (up, so that it does not wake a hair early and sleep again)
        let ms = if wait > 3_600_000 * MS { -1 } else { ((wait + MS - 1) / MS).max(0) as i32 };
        unsafe { ALooper_pollOnce(ms, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
        // first what the finger did, then the frame that shows it
        loop {
            let Some(c) = CMDS.lock().unwrap().pop_front() else { break };
            f.cmd(c);
        }
        let t = TICK.replace(0);
        if t != 0 {
            f.ticking = false;
            f.frame(t);
        }
        f.timers(now());
    }
}

impl Face {
    fn living(&self) -> bool {
        self.lit && self.root.is_some() && self.way != Way::Off && self.finger.is_none() && !self.island.carried()
    }

    fn due(&self) -> i64 {
        let life = if self.living() { self.life.due().max(self.still) } else { NEVER };
        let going = self.going.iter().map(|g| g.0).min().unwrap_or(NEVER);
        let dressed = if self.finger.is_none() && !self.island.carried() { self.undress } else { NEVER };
        [dressed, self.type_at, self.hide_book, self.drop_gl, self.calm_at, self.feel_end, self.sway_at, self.hold_at, self.grab_at, self.page_at, self.wait_at, self.beats.front().map_or(NEVER, |b| b.0), self.later.map_or(NEVER, |l| l.0), self.small_at(), life, going].into_iter().min().unwrap_or(NEVER)
    }

    /// the next thing it does by itself while it is small
    fn small_at(&self) -> i64 {
        if self.living() && self.at_rest() { self.soon.map_or(NEVER, |s| s.0) } else { NEVER }
    }

    fn cmd(&mut self, c: Cmd) {
        match c {
            Cmd::Attach(plane, java, place) => self.attach(plane, java, place),
            Cmd::Detach => {
                self.detach();
                device::tell(Ev::Cancel);
            }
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
            Cmd::Conf => {
                self.life.lively = own::num("lively") as u8;
                self.react.sass = own::num("sass") as u8;
                self.island.style = eyes();
                self.random = luck::on();
                self.react.rare = self.random;
                self.dawn();
                self.outfit();
                self.tick();
            }
            Cmd::Stat(s) => {
                let _ = s.send(self.state());
            }
        }
    }

    fn state(&self) -> String {
        let p = &self.island.place;
        format!(
            "way {:?}, mood {:?}, feeling {}, as {:?}, hears {:?}, plays {:?}, gpu {}, view {}, pictures {:?}, book {}, frames {}, plays {}, changes {}, gpu ready in {:.1} ms, first frame in {:.1} ms, book in {:.1} ms, at the {} {:.0} of {:.0}, words {}, offers {}, still {}",
            self.way,
            self.island.mood,
            FEELS[self.island.feel].name,
            self.island.skin(),
            self.island.style.0,
            self.island.trick(),
            self.gl.is_some(),
            self.view.is_some(),
            self.pics,
            self.shown.as_ref().map_or("no".into(), |s| format!("{}x{}", s.book.w, s.book.h)),
            self.stat.frames,
            self.stat.plays,
            self.stat.changes,
            self.stat.gl_ms,
            self.stat.first_ms,
            self.stat.book_ms,
            if p.right { "right" } else { "left" },
            p.y,
            p.h,
            self.words.is_some(),
            self.offer.map_or(0, |o| o.0),
            self.still > now(),
        )
    }

    fn attach(&mut self, plane: Plane, java_root: GlobalRef, mut place: Place) {
        self.detach();
        place.size = own::num("size") as f32 / 100.0;
        place.right = conf::get("side").as_deref() != Some("left");
        // (kept as a part of the height: another screen size, the same reach)
        place.y = conf::num("y", 0.58).clamp(0.0, 1.0) * place.h;
        let px = |v: f32| (v * place.px).round() as i32;
        let (l, t, w, h) = Island::stage(&place);
        let (hw, hh) = Island::HEAD;
        let (Some(stage), Some(head)) = (Spot::new(&java_root, 10, (px(l), px(t)), (px(w), px(h))), Spot::new(&java_root, 12, (0, 0), (px(hw), px(hh)))) else { return };
        log(&format!("attached: {:.0} x {:.0} dp, {} px each, bars {:.0} and {:.0}", place.w, place.h, place.px, place.top, place.h - place.bottom));
        let (mood, feel, skin) = (self.island.mood, self.island.feel, self.island.skin());
        self.island = Island::new(place);
        self.island.wear(skin);
        self.island.style = eyes();
        self.island.set(mood);
        self.island.feel = feel;
        self.dawn();
        self.root = Some(Root { plane, stage, head });
        self.settle();
        self.any_news();
    }

    fn detach(&mut self) {
        self.finger = None;
        self.fling = None;
        self.close_words();
        self.view = None;
        self.going.clear();
        self.gl = None;
        self.shown = None;
        self.root = None;
        self.pics = Pics::Off;
        (self.hide_book, self.drop_gl, self.sway_at, self.hold_at, self.grab_at) = (NEVER, NEVER, NEVER, NEVER, NEVER);
        self.pad();
    }

    /// what should be there now, after a change of the way
    fn settle(&mut self) {
        match self.way {
            Way::Off => {
                self.close_words();
                self.view = None;
                self.going.clear();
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
        self.island.mood == Mood::Idle && !self.island.held && !self.island.carried() && !self.island.busy()
    }

    /// the window that is touched: as large as what may be touched soon
    fn pad(&self) {
        if self.root.is_none() || self.way == Way::Off {
            self.pad_at.set([0; 4]);
            return java::pad([0; 4], [0.0; 5]);
        }
        // (while they are going, they stay until the live head is surely there)
        if self.pics == Pics::Going {
            return;
        }
        // (under a finger the window stays where the finger found it)
        if self.finger.is_none() || self.pad_at.get() == [0; 4] {
            let p = &self.island.place;
            let (l, t, r, b) = self.island.target();
            // a little more than what is seen: a thumb is not that exact
            let more = if self.at_rest() { 7.0 } else { 4.0 };
            let q = [(l - more).max(0.0), (t - more).max(0.0), (r + more).min(p.w), (b + more).min(p.h)].map(|v| v * p.px);
            self.pad_at.set([q[0].floor() as i32, q[1].floor() as i32, q[2].ceil() as i32, q[3].ceil() as i32]);
        }
        let black = if self.shown.is_some() && self.pics != Pics::Off { book::head(&self.island.place) } else { [0.0; 5] };
        java::pad(self.pad_at.get(), black);
    }

    // ---- the resting head -----------------------------------------------------

    fn make_book(&mut self) {
        if self.root.is_none() {
            return;
        }
        let t = now();
        let own = self.gl.is_none();
        let gl = match self.gl.take().map_or_else(Gl::new, Ok) {
            Ok(g) => g,
            Err(e) => return log(&format!("gpu: {e}")),
        };
        let (place, skin, day) = (self.island.place, self.island.skin(), self.island.day());
        let book = match skin {
            Skin::No => {
                let mut picks = book::picks((t / 1000) as u32);
                // (a few of them as it feels)
                if self.random {
                    let p = phone();
                    for _ in 0..24 {
                        let n = pet::face(self.pet.plays(own::now(), p, self.luck.dice(9999)));
                        if FEELS[n].small && FEELS[n].go.only_moves() && !picks.contains(&n) {
                            picks.rotate_right(1);
                            picks[0] = n;
                        }
                    }
                }
                Book::new(place, &picks, day)
            }
            s => Book::dressed(place, s, day),
        };
        let Some(root) = &self.root else { return };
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
            c.sheet(p, &sheet, false);
            c.part(p, (e.x, e.y), (e.w, e.h), e.to);
        }
        c.go();
        self.stat.book_ms = (now() - t) as f32 / MS as f32;
        self.shown = Some(Shown { now: book.rest, book, _sheet: sheet, eyes, shift: [(0, 0); 2], feel: None, wag: None, until: 0, made: t });
    }

    /// The pictures take over from the GPU: first the black on the pad, then
    /// (`inked`) the eyes, then the live head goes
    fn rest(&mut self) {
        self.close_words();
        // (nothing moves now: the time to choose other feelings)
        if self.shown.as_ref().is_some_and(|s| s.book.skin != self.island.skin() || self.gl.is_some() && now() - s.made > STALE) {
            self.make_book();
        }
        if self.shown.is_none() {
            return;
        }
        self.hide_book = NEVER;
        self.pics = Pics::Coming;
        self.pad();
        self.drop_gl = if self.gl.is_some() { now() + LINGER } else { NEVER };
    }

    fn inked(&mut self) {
        if self.pics != Pics::Coming {
            return;
        }
        let home = book::home(&self.island.place);
        let Some(s) = &mut self.shown else { return };
        let c = Change::new();
        for (p, e) in s.eyes.iter().zip(s.book.rest) {
            c.part(p, (e.x, e.y), (e.w, e.h), (home.0 + e.to.0, home.1 + e.to.1));
            c.show(p, true);
        }
        c.go();
        let t = now();
        (s.now, s.shift, s.until, s.feel, s.wag) = (s.book.rest, [(0, 0); 2], t, None, None);
        self.sway_at = NEVER;
        self.pics = Pics::On;
        if let Some(v) = self.view.take() {
            self.going.push((t + 50 * MS, v));
        }
    }

    /// the live head is there: away with the pictures
    fn unrest(&mut self) {
        self.hide_book = NEVER;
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
    fn send_frames(&mut self, frames: impl Iterator<Item = (Eyes, [(i32, i32); 2])>) {
        let home = book::home(&self.island.place);
        let Some(s) = &mut self.shown else { return };
        let mut t = (now() + 10 * MS).max(s.until + FRAME);
        for (eyes, shift) in frames {
            if eyes != s.now || shift != s.shift {
                let c = Change::new().at(t);
                for (n, p) in s.eyes.iter().enumerate() {
                    let (e, d) = (eyes[n], shift[n]);
                    c.part(p, (e.x, e.y), (e.w, e.h), (home.0 + e.to.0 + d.0, home.1 + e.to.1 + d.1));
                }
                c.go();
                self.stat.changes += 1;
                (s.now, s.shift) = (eyes, shift);
            }
            s.until = t;
            t += FRAME;
        }
        self.stat.plays += 1;
    }

    fn event(&mut self, e: Event) {
        if let Event::Show(n) = e {
            if self.at_rest() && self.way == Way::Auto {
                self.play(n);
            }
            return;
        }
        let pictures = self.pics == Pics::On && self.shown.is_some();
        if !pictures {
            return self.live_event(e);
        }
        let place = self.island.place;
        let how = if self.random { self.luck.blinks() } else { 0 };
        let s = self.shown.as_mut().unwrap();
        if s.wag.is_some() {
            return;
        }
        let worn = s.book.skin != Skin::No;
        match e {
            Event::Blink => {
                if s.feel.is_none() {
                    let (shift, f, rest) = (s.shift, &s.book.blink, s.now);
                    let frames: Vec<Eyes> = match how {
                        1 => f.iter().copied().chain([rest; 5]).chain(f.iter().copied()).collect(),
                        2 => f.iter().flat_map(|e| [*e; 2]).collect(),
                        // (a dressed head is one picture, both its eyes in it)
                        3 if !worn => f.iter().map(|e| [e[0], rest[1]]).collect(),
                        4 if !worn => f.iter().map(|e| [rest[0], e[1]]).collect(),
                        _ => f.clone(),
                    };
                    self.send_frames(frames.into_iter().map(|e| (e, shift)));
                }
            }
            Event::Look(x, _) if worn => {
                let to = &s.book.looks[usize::from(x > 0.0)];
                // there, a while, and back
                let f = if x == 0.0 || s.now != s.book.rest { vec![s.book.rest] } else { vec![to[0], to[0], to[0], to[1]] };
                self.send_frames(f.into_iter().map(|e| (e, [(0, 0); 2])));
            }
            Event::Feel(n) if worn => {
                s.wag = Some((0, book::WAG * (2 + n as usize % 3)));
                self.sway();
            }
            Event::Look(x, y) => {
                if s.feel.is_none() {
                    // as far as there is room
                    let k = place.size * place.px;
                    let (a, b, eyes) = (s.shift, ((x * k * 2.0).round() as i32, (y * k * 2.2).round() as i32), s.now);
                    self.send_frames((1..=18).map(|n| (eyes, a.map(|a| book::glide(a, b, n as f32 / 18.0)))));
                }
            }
            Event::Feel(n) => {
                if s.book.change.is_empty() || s.feel.is_some() {
                    return;
                }
                let (n, f) = s.book.change[n as usize % s.book.change.len()].clone();
                s.feel = Some((n, 0.0));
                let a = s.shift;
                let k = f.len() as f32;
                // and home from wherever they looked
                self.send_frames(f.into_iter().enumerate().map(|(n, e)| (e, a.map(|a| book::glide(a, (0, 0), (n + 1) as f32 / k)))));
                let t = now();
                self.feel_end = t + WHILE;
                self.sway_at = t + 100 * MS;
            }
            Event::Show(_) => {}
        }
    }

    /// the feeling's movement goes on: the next quarter of a second of it
    fn sway(&mut self) {
        self.sway_at = NEVER;
        let place = self.island.place;
        let Some(s) = &mut self.shown else { return };
        if let (Some((from, all)), Pics::On) = (s.wag, self.pics) {
            let f: Vec<Eyes> = (from..from + 16).map(|n| if n < all { s.book.wag(n) } else { s.book.rest }).collect();
            s.wag = (from + 16 < all).then_some((from + 16, all));
            let more = s.wag.is_some();
            self.send_frames(f.into_iter().map(|e| (e, [(0, 0); 2])));
            if more {
                self.sway_at = self.shown.as_ref().map_or(NEVER, |s| s.until - 70 * MS);
            }
            return;
        }
        let Some((n, from)) = s.feel else { return };
        if self.pics != Pics::On || !FEELS[n].go.runs(from) {
            return;
        }
        let eyes = s.now;
        s.feel = Some((n, from + 15.0 / 60.0));
        self.send_frames((1..=15).map(|k| (eyes, book::sway(n, from + k as f32 / 60.0, &place))));
        self.sway_at = self.shown.as_ref().map_or(NEVER, |s| s.until - 70 * MS);
    }

    fn live_event(&mut self, e: Event) {
        match e {
            Event::Blink => {
                if self.island.mood != Mood::Think && !self.island.busy() {
                    self.island.blink();
                    self.tick();
                }
            }
            // (soon the pictures are there again, or it is busy)
            _ if self.way != Way::Gpu || !self.at_rest() => {}
            Event::Look(x, y) => {
                self.island.look = (x * 13.0, y * 7.0);
                self.tick();
            }
            Event::Feel(n) => {
                let p = book::picks(7);
                self.island.feel = p[n as usize % p.len()];
                self.feel_end = now() + WHILE;
                self.tick();
            }
            Event::Show(_) => {}
        }
    }

    fn rand(&mut self) -> u32 {
        self.dice = (self.dice | 1).wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.dice >> 8
    }

    /// It comes out with this face, says nothing and goes back
    fn show(&mut self, n: usize, secs: f32) {
        let free = self.island.mood == Mood::Idle || self.island.mood == Mood::Show && self.wait.is_none();
        if !free || !self.lit || self.root.is_none() || self.way == Way::Off || self.finger.is_some() || self.island.carried() {
            return;
        }
        self.mood(Mood::Show);
        self.island.feel = n;
        self.calm_at = now() + (secs * 1e9) as i64;
        self.tick();
    }
    /// Nobody asks anything: a trick, a rare pair of eyes, it turns into something.
    /// All of that as small as it is; it comes out only if it was told to talk to
    /// itself
    fn play(&mut self, n: u32) {
        // (not over a game or a film)
        if java::full() {
            return;
        }
        wits::awake((now() - self.lit_at) / 1_000_000_000);
        let (t, p, m) = (own::now(), phone(), self.mind());
        if !own::quiet() && own::num("mutter") == 1 && t - conf::get("mutter_at").and_then(|s| s.parse().ok()).unwrap_or(0) > 16_000 {
            let (words, face) = self.luck.mutters(m, !p.charging && p.battery > 0 && p.battery <= 15, p.hour);
            self.show(pet::face(face), 6.0);
            if self.island.mood == Mood::Show {
                conf::set(&[("mutter_at", Some(t.to_string()))]);
                self.say(words);
            }
            return;
        }
        if !self.random {
            let f = self.little(p, n);
            return self.trick(Trick::Face(f));
        }
        // now and then one thing after the other
        if self.luck.dice(5) < 2 {
            self.soon = Some((now() + (8_500 + i64::from(self.luck.dice(3500))) * MS, None));
        }
        let worn = self.island.skin() != Skin::No;
        let what = match self.luck.trick(worn || self.told.is_some()) {
            1 => {
                let name = luck::rare(self.luck.dice(100));
                luck::met(name);
                Trick::Face(pet::face(name))
            }
            2 => {
                let s = self.luck.skin(m, self.pet.close);
                let secs = 6 + i64::from(self.luck.dice(5));
                return self.become_(s, secs);
            }
            3 => Trick::Dive,
            4 => Trick::Crawl,
            5 => Trick::Drip,
            6 => Trick::Split,
            7 => {
                self.acts = 1 + self.luck.dice(3) as u8;
                return self.acts();
            }
            _ => Trick::Face(self.little(p, n)),
        };
        self.trick(what);
    }
    /// One face, and when it is over the next one, as many as are left
    fn acts(&mut self) {
        let n = self.rand();
        let f = self.little(phone(), n);
        self.trick(Trick::Face(f));
        self.soon = (self.acts > 0).then(|| (now() + (long(f).min(7.5) * 1000.0) as i64 * MS + 700 * MS, None));
    }
    /// a face for now that says something without words and marks
    fn little(&mut self, p: pet::Phone, n: u32) -> usize {
        for k in 0..24 {
            let n = pet::face(self.pet.plays(own::now(), p, n.wrapping_add(k * 7)));
            // (the stories are told by the eyes alone)
            if (FEELS[n].small || matches!(FEELS[n].go, Go::Clip(_))) && self.luck.fresh(n) {
                return n;
            }
        }
        pet::face("sneeze")
    }
    /// the small head does this, and stays small
    fn trick(&mut self, t: Trick) {
        if self.living() && self.at_rest() && self.way == Way::Auto {
            self.island.play(t);
            self.awake();
            self.tick();
        }
    }
    /// It turns into that, for so many seconds: one more way to feel
    fn become_(&mut self, s: Skin, secs: i64) {
        self.undress = if s == Skin::No { NEVER } else { now() + secs * 1000 * MS };
        self.turn(s);
    }
    fn turn(&mut self, s: Skin) {
        if s == self.island.skin() {
            return;
        }
        if self.lit && self.root.is_some() && self.way != Way::Off {
            self.island.turn_into(s);
            self.awake();
            return self.tick();
        }
        // (nobody sees it: the pictures are made when somebody does)
        self.island.wear(s);
        if self.shown.is_some() {
            self.unrest();
            self.shown = None;
        }
    }
    /// what the settings want it to be
    fn outfit(&mut self) {
        let new = told();
        if new != self.told {
            self.told = new;
            self.become_(new.unwrap_or_default(), 0);
            self.undress = NEVER;
        }
    }
    /// Rare eyes came by themselves: it remembers which; the first time it says so
    fn met(&mut self, n: usize) {
        if FEELS[n].form == 0 {
            return;
        }
        let name = FEELS[n].name;
        if let (Some(many), Mood::Show) = (luck::met(name), self.island.mood) {
            let odds = luck::RARE.iter().find(|r| r.0 == name).map_or(0, |r| r.1);
            if self.wait.is_none() && !own::quiet() && !java::full() {
                self.say(&format!("Mắt hiếm: {} ({odds}%)\nM gặp {many}/{} con rồi.", luck::called(name), luck::RARE.len()));
            }
        }
    }

    fn mind(&mut self) -> Mind {
        let h = own::hour();
        Mind { mood: self.pet.now(own::now()), sleepy: !(6..23).contains(&h) }
    }
    fn today(&self) -> luck::Day {
        if !self.random {
            return luck::USUAL;
        }
        let p = phone();
        luck::by_hour(luck::day(self.day), p.hour, p.battery, p.charging)
    }
    /// Another day, or late, or hungry: then its eyes are others too
    fn dawn(&mut self) {
        self.day = luck::today();
        let was = self.island.day();
        self.island.dress(self.today());
        if was != self.island.day() && self.shown.is_some() && self.at_rest() && self.lit {
            self.unrest();
            self.shown = None;
            self.settle();
        }
    }

    /// something was done to it
    fn deed(&mut self, d: Deed) -> usize {
        let n = if d == Deed::Poke && !self.random { 0 } else { self.rand() };
        let f = self.pet.did(d, own::now(), n);
        self.pet.keep();
        pet::face(f)
    }

    /// While there is no answer: now two drops that go round, now a face
    fn waits(&mut self, t: i64) {
        self.wait_at = NEVER;
        let Some(w) = &mut self.wait else { return };
        if !matches!(self.island.mood, Mood::Think | Mood::Show) {
            self.wait = None;
            return;
        }
        w.turns += 1;
        // one face after another, or drops between them; for as long as it likes
        let (again, more) = if self.random { (self.luck.dice(5) < 2, i64::from(self.luck.dice(1400))) } else { (false, 700) };
        // (on a tool's card, or in a tool, there is more to look at than drops)
        if self.island.mood == Mood::Think || again || !w.what.is_empty() {
            let (what, secs) = (w.what.clone(), (t - w.since) as f32 / 1e9);
            let n = self.react.waits(&what, secs);
            self.face_waits(n, 1900 + more);
        } else {
            self.mood(Mood::Think);
            self.wait_at = t + (800 + more) * MS;
        }
    }
    fn face_waits(&mut self, n: usize, ms: i64) {
        self.mood(Mood::Show);
        self.island.feel = n;
        self.wait_at = now() + ms * MS;
        self.tick();
    }

    fn feel_over(&mut self) {
        self.feel_end = NEVER;
        self.sway_at = NEVER;
        self.island.feel = 0;
        self.island.look = (0.0, 0.0);
        if self.view.is_some() {
            return self.tick();
        }
        let Some(s) = &mut self.shown else { return };
        if let Some(f) = s.feel.take().and_then(|e| s.book.change(e.0).cloned()) {
            // the same way back
            let (rest, a, k) = (s.book.rest, s.shift, f.len() as f32);
            self.send_frames(f.into_iter().rev().skip(1).chain([rest]).enumerate().map(|(n, e)| (e, a.map(|a| book::glide(a, (0, 0), (n + 1) as f32 / k)))));
        }
    }

    // ---- the live head ----------------------------------------------------------

    /// the GPU shows it from now on
    fn awake(&mut self) {
        let (Some(root), true, false) = (&mut self.root, self.lit, self.way == Way::Off) else { return };
        self.drop_gl = NEVER;
        let head = self.island.carried();
        if self.view.as_ref().is_some_and(|v| v.head == head || v.head && self.island.mood == Mood::Idle) {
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
        let spot = if head {
            root.head.go(head_at(&self.island));
            &root.head
        } else {
            &root.stage
        };
        let (w, h) = spot.size;
        let Some((plane, win, java)) = java::canvas(&spot.java.0, w, h) else { return };
        let paper = match gl.paper(win, w, h) {
            Ok(p) => p,
            Err(e) => return log(&format!("view: {e}")),
        };
        // the other one stays until this one is surely there
        if let Some(v) = self.view.replace(View { paper, head, _plane: plane, _java: java }) {
            self.going.push((t + 32 * MS, v));
        }
        self.last = 0;
        self.draw();
        self.stat.first_ms = (now() - t) as f32 / MS as f32;
        self.leave();
        self.tick();
    }

    /// the same picture is there twice now: the pictures may go
    fn leave(&mut self) {
        if matches!(self.pics, Pics::On | Pics::Coming) {
            self.pics = Pics::Going;
            self.hide_book = now() + 50 * MS;
            self.sway_at = NEVER;
        }
    }

    fn tick(&mut self) {
        if !self.ticking && self.view.is_some() {
            self.ticking = true;
            unsafe { AChoreographer_postFrameCallback64(AChoreographer_getInstance(), tick, std::ptr::null_mut()) };
        }
    }

    fn draw(&mut self) {
        let (Some(gl), Some(v), Some(root)) = (&self.gl, &self.view, &mut self.root) else { return };
        let s = self.island.place.px;
        let at = if v.head {
            root.head.go(head_at(&self.island));
            let (m, h) = (self.island.middle(), Island::HEAD);
            (m.0 - h.0 / 2.0, m.1 - h.1 / 2.0)
        } else {
            let (at, b) = (root.stage.at, self.island.extent());
            let (low, up) = (|v: f32, o: i32| (v * s).floor() as i32 - o, |v: f32, o: i32| (v * s).ceil() as i32 - o);
            root.stage.clip([low(b.0, at.0), low(b.1, at.1), up(b.2, at.0), up(b.3, at.1)], self.island.calm(), (3.0 * s) as i32);
            (at.0 as f32 / s, at.1 as f32 / s)
        };
        let (ground, mut layers, skins) = self.island.painted();
        gl.island(&v.paper, (ground, &mut layers, &skins), at, s);
        self.stat.frames += 1;
        self.place_words();
    }

    fn frame(&mut self, t: i64) {
        if self.view.is_none() || !self.lit {
            return;
        }
        // only the voice and small movements: every second frame of 120 will do
        if self.last != 0 && t - self.last < 12 * MS && self.island.calm() {
            return self.tick();
        }
        let dt = if self.last == 0 { 1.0 / 120.0 } else { (t - self.last) as f32 / 1e9 };
        self.last = t;
        let carried = self.island.carried();
        let moving = self.island.step(dt);
        if carried && !self.island.carried() && self.island.mood != Mood::Idle {
            // at the edge again: the face opens there
            self.awake();
            self.pad();
        } else {
            self.draw();
        }
        if moving {
            self.tick();
        } else {
            self.last = 0;
            if self.way == Way::Auto && self.at_rest() && self.feel_end == NEVER && self.island.look == (0.0, 0.0) && self.undress == NEVER {
                // (no pictures of a costume: it is off again in a moment)
                self.rest();
            }
        }
    }

    // ---- the words in the bubble --------------------------------------------------

    fn say(&mut self, text: &str) {
        self.offer = None;
        self.page_at = NEVER;
        self.more.clear();
        let text = text.trim();
        if text.is_empty() {
            return self.close_words();
        }
        // (in the dark nobody reads)
        let (Some(root), true) = (&self.root, self.lit) else { return self.close_words() };
        let s = self.island.place.px;
        let room = (Island::room(&self.island.place) * s) as i32;
        let Some((sheet, w, h, used)) = java::words(text, room, LETTERS * s, LINES) else { return };
        let plane = Plane::under(&root.plane, c"words");
        let c = Change::new();
        c.show(&plane, false);
        c.z(&plane, 20);
        c.sheet(&plane, &sheet, false);
        c.go();
        self.words = Some(Words { plane, _sheet: sheet, size: (w, h), at: (0, 0), alpha: 0.0 });
        self.island.words = Some((w as f32 / s, h as f32 / s));
        let (first, rest) = cut(text, used);
        if !rest.trim().is_empty() {
            // as long as it takes to say what is there
            self.page_at = now() + (first.chars().count() as i64 * 62).max(1200) * MS;
            self.more = rest.trim().to_string();
        }
        if self.finger.is_none() {
            self.pad();
        }
        self.tick();
    }

    fn close_words(&mut self) {
        self.page_at = NEVER;
        self.words = None;
        self.island.words = None;
    }

    /// they are where the bubble is
    fn place_words(&mut self) {
        let Some(w) = &mut self.words else { return };
        let s = self.island.place.px;
        let (x, y, a) = self.island.text().unwrap_or_default();
        let (at, a) = (((x * s).round() as i32 - w.size.0 / 2, (y * s).round() as i32 - w.size.1 / 2), (a * 24.0).round() / 24.0);
        if a == w.alpha && (a == 0.0 || at == w.at) {
            return;
        }
        let c = Change::new();
        if a > 0.0 {
            c.part(&w.plane, (0, 0), w.size, at);
            c.alpha(&w.plane, a);
        }
        c.show(&w.plane, a > 0.0);
        c.go();
        (w.at, w.alpha) = (at, a);
    }

    // ---- what happens ----------------------------------------------------------

    fn timers(&mut self, t: i64) {
        if t >= self.hide_book {
            self.unrest();
        }
        if self.going.iter().any(|g| t >= g.0) {
            if self.view.is_none() {
                if let Some(gl) = &self.gl {
                    gl.off();
                }
            }
            self.going.retain(|g| t < g.0);
        }
        if t >= self.drop_gl {
            self.drop_gl = NEVER;
            self.view = None;
            self.going.clear();
            self.gl = None;
        }
        if t >= self.type_at {
            self.type_at = NEVER;
            device::tell(Ev::Cancel);
            let _ = std::thread::Builder::new().name("write".into()).spawn(crate::orders::write);
        }
        if t >= self.calm_at {
            self.calm_at = NEVER;
            if let Some((n, _)) = self.offer.take() {
                // (it was there long enough, and nobody wanted it)
                let _ = std::thread::Builder::new().name("wits".into()).spawn(move || wits::passed(n));
            }
            self.mood(Mood::Idle);
            if self.lit && self.root.is_some() {
                if let Some(n) = self.news.pop_front() {
                    self.news_now(&n);
                }
            }
        }
        if t >= self.feel_end {
            self.feel_over();
        }
        if t >= self.sway_at {
            self.sway();
        }
        if t >= self.hold_at {
            self.hold_at = NEVER;
            if let Some(f) = self.finger.as_mut().filter(|f| f.what == Hold::Press) {
                f.what = Hold::Talk;
                java::buzz();
                device::tell(Ev::Hold);
            }
        }
        if t >= self.grab_at {
            self.grab_at = NEVER;
            self.grab();
        }
        if t >= self.wait_at {
            self.waits(t);
        }
        if self.beats.front().is_some_and(|b| t >= b.0) {
            let n = self.beats.pop_front().unwrap().1;
            if self.island.mood == Mood::Speak && t > self.pinned {
                self.island.feel = n;
                self.met(n);
                self.tick();
            }
        }
        if let Some((_, n, secs)) = self.later.filter(|l| t >= l.0) {
            self.later = None;
            self.show(n, secs);
        }
        // (also in the middle of a talk: it is a feeling, not what it is from now on)
        if t >= self.undress && self.finger.is_none() && !self.island.carried() {
            self.become_(Skin::No, 0);
        }
        if t >= self.small_at() {
            if let Some((_, what)) = self.soon.take() {
                match what {
                    Some(w) => self.trick(w),
                    None if self.acts > 0 => {
                        self.acts -= 1;
                        self.acts();
                    }
                    None => {
                        let n = self.rand();
                        self.play(n);
                    }
                }
            }
        }
        if t >= self.page_at {
            let (more, offer) = (std::mem::take(&mut self.more), self.offer);
            self.say(&more);
            self.offer = offer;
        }
        if self.living() && t >= self.still {
            if std::mem::take(&mut self.still) > 0 {
                self.life.restart(t);
            }
            if let Some(e) = self.life.next(t) {
                self.event(e);
            }
        }
    }

    fn mood(&mut self, m: Mood) {
        if m == self.island.mood {
            return;
        }
        self.chance(m);
        self.island.set(m);
        self.island.look = (0.0, 0.0);
        (self.feel_end, self.sway_at) = (NEVER, NEVER);
        if matches!(m, Mood::Idle | Mood::Listen) {
            self.island.feel = 0;
        }
        if m == Mood::Idle {
            // (the words go at once, the bubble flows back)
            self.close_words();
            self.life.restart(now());
            self.any_news();
        }
        if m == Mood::Listen {
            self.close_words();
        }
        if let Some(s) = &mut self.shown {
            (s.feel, s.wag) = (None, None);
        }
        self.soon = None;
        self.acts = 0;
        self.awake();
        self.pad();
    }

    /// how it does that this time
    fn chance(&mut self, m: Mood) {
        self.island.lively = self.random;
        let mind = self.mind();
        match m {
            Mood::Listen => {
                self.island.others.clear();
                if own::num("hears") == 0 && self.random {
                    let worn = self.island.skin() != Skin::No;
                    let [a, b, c] = self.luck.hears(mind, worn).map(|h| style(f32::from(h), 1.0).0);
                    self.island.style.0 = a;
                    self.island.others = vec![b, c];
                }
                let slept = self.island.mood == Mood::Idle || self.island.mood == Mood::Show && self.wait.is_none();
                self.island.wakes = if self.random && slept { self.luck.wakes(mind) } else { luck::PLAINLY };
                if self.island.wakes == luck::FLASH {
                    let n = pet::face(luck::rare(self.luck.dice(100)));
                    self.island.flash = (FEELS[n].form, 1.3);
                    luck::met(FEELS[n].name);
                }
            }
            Mood::Speak if own::num("talks") == 0 && self.random => self.island.style.1 = style(5.0, f32::from(self.luck.talks())).1,
            Mood::Think => self.island.spin = if self.random { self.luck.spin() } else { 0 },
            _ => {}
        }
    }

    /// a line of DeskBot's face protocol
    fn line(&mut self, s: &str) {
        let arg = |p: &str| s.strip_prefix(p).map(str::trim);
        // (it was told to stop, and this was on its way already)
        if now() < self.told_off && (!s.starts_with('@') || ["@TXT", "@LVL", "@EMO", "@SAID", "@BUSY"].iter().any(|p| s.starts_with(p))) {
            if s == "READY" {
                self.told_off = 0;
            }
            return;
        }
        if let Some(l) = arg("@LVL ") {
            self.island.voice(l.parse::<f32>().unwrap_or(0.0) / 100.0);
            self.tick();
        } else if let Some(n) = arg("@EMO ") {
            let n = feel::find(n).unwrap_or(0);
            self.beats.clear();
            if self.wait.is_some() {
                // (the answer is about to come: this is how it is meant)
                if now() > self.pinned {
                    self.face_waits(n, 2600);
                }
            } else if now() > self.pinned {
                self.island.feel = n;
                self.met(n);
                self.tick();
            }
        } else if let Some((ms, n)) = arg("@EMO+ ").and_then(|a| a.split_once(' ')) {
            if let (Ok(ms), Some(n)) = (ms.parse::<i64>(), feel::find(n)) {
                self.beats.push_back((now() + ms * MS, n));
            }
        } else if let Some(n) = arg("@EMO! ") {
            // asked for: it is seen, whatever else goes on
            self.asked(feel::find(n).unwrap_or(0));
        } else if let Some(n) = arg("@SHOW ") {
            // (only if it has nothing else to do)
            let n = feel::find(n).unwrap_or(0);
            self.show(n, long(n));
        } else if let Some(n) = arg("@DOZE ").and_then(|n| n.parse::<i64>().ok()) {
            // (a nap that is seen for a moment, then nothing moves: until it is touched, or so many seconds)
            let n0 = feel::find("asleep").unwrap_or(0);
            self.show(n0, long(n0));
            self.still = now() + n * 1000 * MS;
        } else if let Some(t) = arg("@SAID ") {
            let d = React::deed(t);
            self.deed(d);
            if let Some(s) = skins::wanted(t) {
                // (long enough to be seen while it answers)
                self.become_(s, 12);
            } else if let Some(w) = react::wanted(t) {
                let n = match w {
                    Wish::Face(n) => n,
                    Wish::Any => {
                        let name = luck::rare(self.luck.dice(100));
                        luck::met(name);
                        pet::face(name)
                    }
                    Wish::Play => {
                        // (large: any of them)
                        let l: Vec<usize> = crate::scenes::with("play").map(|k| feel::DRAWN + k).collect();
                        let n = self.luck.dice(l.len() as u32) as usize;
                        l[n..].iter().chain(&l).copied().find(|n| self.luck.fresh(*n)).unwrap_or(l[n])
                    }
                };
                self.asked(n);
            } else if let (Some(n), true) = (self.react.heard(t), self.wait.is_some()) {
                self.face_waits(n, 1900);
            }
        } else if let Some(w) = s.strip_prefix("@BUSY") {
            if let Some(x) = &mut self.wait {
                x.what = w.trim().into();
                self.wait_at = now();
            }
        } else if let Some(t) = arg("@TXT") {
            self.say(t);
        } else if s == "@THINK" {
            if self.lit && matches!(self.island.mood, Mood::Idle | Mood::Show) {
                self.line("DANG NGHI");
                self.typed = true;
            }
        } else if let Some(t) = arg("@THOUGHT") {
            // (a talk that began meanwhile goes on: the answer comes after it)
            if std::mem::take(&mut self.typed) && self.wait.is_some() {
                (self.wait, self.wait_at) = (None, NEVER);
                if t.is_empty() {
                    self.mood(Mood::Idle);
                } else {
                    self.news_now(t);
                    // (it has a face for what it says itself)
                    self.island.feel = self.react.sentence(t);
                }
            } else if !t.is_empty() {
                self.line(&format!("@NOTE {t}"));
            }
        } else if s == "@CALL" {
            self.told_off = 0;
            device::tell(Ev::Tap);
        } else if s == "@STOP" {
            // (a call, another app that talks)
            device::tell(Ev::Cancel);
        } else if let Some(t) = arg("@NOTE ").map(String::from).or_else(|| arg("@OFFER ").map(|t| format!("{OFFER}{t}"))) {
            // news, said without a voice; in the dark it waits
            let t = t.as_str();
            if !self.lit || self.root.is_none() || t.starts_with(OFFER) && java::full() {
                self.news.push_back(t.into());
                self.news.truncate(6);
            } else if self.island.mood == Mood::Idle || self.calm_at != NEVER {
                self.news_now(t);
            } else {
                self.news.push_back(t.into());
            }
        } else if let Some(code) = arg("MA ") {
            self.calm_at = NEVER;
            self.mood(Mood::Speak);
            self.island.feel = feel::find("attentive").unwrap_or(0);
            self.say(&format!("Mã của t: {code}\nMở xiaozhi.me, thêm thiết bị rồi gõ mã này vào."));
        } else if !s.starts_with('@') {
            let sleeps = !["LISTENING", "SPEAKING", "DANG NGHI", "DANG KET NOI", "KHONG NGHE RO"].contains(&s) && !s.starts_with("ERROR");
            if sleeps && now() < self.bye && self.island.mood == Mood::Show {
                // (it is on its way already)
                return;
            }
            self.calm_at = NEVER;
            self.typed = false;
            (self.later, self.wait, self.wait_at) = (None, None, NEVER);
            self.beats.clear();
            let was = self.island.feel;
            if s == "DANG NGHI" {
                let t = now();
                self.wait = Some(Wait { since: t, what: String::new(), turns: 0 });
                self.wait_at = t + if self.random { 900 + i64::from(self.luck.dice(1300)) } else { 1700 } * MS;
            }
            if s == "LISTENING" && !self.lit {
                // (nobody sees that it listens again)
                java::buzz();
            }
            if sleeps && self.random && self.lit && self.root.is_some() && self.finger.is_none() && self.pinned < now() && self.news.is_empty() && matches!(self.island.mood, Mood::Listen | Mood::Speak) {
                let m = self.mind();
                if let Some((name, secs)) = self.luck.bye(m) {
                    self.close_words();
                    self.mood(Mood::Show);
                    self.island.feel = pet::face(name);
                    self.bye = now() + (secs * 1e9) as i64;
                    self.calm_at = self.bye;
                    return self.tick();
                }
            }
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
            // the talk is over before the face that was asked for was seen
            let left = (self.pinned - now()) as f32 / 1e9;
            if self.island.mood == Mood::Idle && left > 0.5 {
                self.show(was, left.max(3.0));
            }
        }
    }

    /// a face that was asked for
    fn asked(&mut self, n: usize) {
        self.pinned = now() + (long(n) * 1e9) as i64 + 2500 * MS;
        if self.wait.is_some() {
            self.face_waits(n, 6000);
        } else if self.island.mood == Mood::Idle {
            self.show(n, long(n));
        } else {
            self.island.feel = n;
            self.tick();
        }
    }

    /// they come in a moment, if nobody begins to talk
    fn any_news(&mut self) {
        if !self.news.is_empty() && self.island.mood == Mood::Idle {
            self.calm_at = now() + 900 * MS;
        }
    }

    fn news_now(&mut self, t: &str) {
        let offer = t.strip_prefix(OFFER).and_then(|t| t.split_once(' ')).and_then(|(n, t)| Some((n.parse().ok()?, t)));
        // (it waited too long for somebody to look)
        if offer.is_some_and(|o| !wits::fresh(o.0)) {
            return self.any_news();
        }
        let t = offer.map_or(t, |o| o.1);
        self.mood(Mood::Speak);
        self.island.feel = feel::find(if offer.is_some() { "curious" } else { "attentive" }).unwrap_or(0);
        self.say(t);
        self.offer = offer.map(|o| (o.0, now()));
        // (what may be touched stays a little longer)
        self.calm_at = now() + ((t.chars().count() as i64 * 75).clamp(4000, 40_000) + if offer.is_some() { 3500 } else { 0 }) * own::num("stay") as i64 * MS;
    }

    // ---- the finger ----------------------------------------------------------------

    fn touch(&mut self, what: i32, x: f32, y: f32) {
        let s = self.island.place.px;
        let (p, t) = ((x / s, y / s), now());
        if what == 0 {
            self.finger = Some(Finger { down: p, at: p, t, left: t, v: (0.0, 0.0), what: Hold::Press, turns: (0, 0, 0.0), rubs: [(0, 0, 0.0); 2] });
            self.island.stop();
            self.soon = None;
            self.island.poke(0.5);
            self.hold_at = t + own::num("hold") as i64 * MS;
            self.fling = None;
            self.told_off = 0;
            self.island.held = true;
            return self.awake();
        }
        let Some(f) = &mut self.finger else { return };
        let far = (p.0 - f.down.0).hypot(p.1 - f.down.1);
        let step = (p.0 - f.at.0).hypot(p.1 - f.at.1);
        // (a finger may leave from a place it was not seen at before)
        if what == 1 || what == 2 && step > 2.0 {
            let dt = ((t - f.t) as f32 / 1e9).max(0.001);
            let k = (dt / 0.035).min(1.0);
            let v = ((p.0 - f.at.0) / dt, (p.1 - f.at.1) / dt);
            f.v = (f.v.0 + (v.0 - f.v.0) * k, f.v.1 + (v.1 - f.v.1) * k);
            // (until now it was still there)
            if (f.at.0 - f.down.0).hypot(f.at.1 - f.down.1) <= FAR {
                f.left = t;
            }
            (f.at, f.t) = (p, t);
            match f.what {
                Hold::Carry => self.carry(t),
                // (a thumb that talks is not that still)
                Hold::Press if far > FAR => self.grab(),
                Hold::Talk if far > FAR * 3.0 => self.grab(),
                // (what it does not pull away, it strokes)
                _ => self.island.rub(p, v),
            }
        }
        if what == 1 {
            return;
        }
        // up, or taken away
        let f = self.finger.take().unwrap();
        (self.hold_at, self.grab_at) = (NEVER, NEVER);
        self.island.held = false;
        // (one that rested before it let go does not throw)
        let v = if t - f.t > 70 * MS || what == 3 { (0.0, 0.0) } else { f.v };
        // (shaken, it goes to and fro; and who holds it to talk may slip)
        if f.what != Hold::Talk && f.turns.1 < 2 && self.island.mood != Mood::Idle && self.island.place.flicked(f.down, f.at, (f.t - f.left) as f32 / 1e9) {
            return self.away(v);
        }
        match f.what {
            Hold::Carry => {
                self.island.drop(v);
                self.moved();
                if v.0.hypot(v.1) > 2200.0 {
                    let n = self.deed(Deed::Throw);
                    self.later = Some((t + 650 * MS, n, long(n)));
                }
            }
            Hold::Talk => device::tell(if what == 2 { Ev::Release } else { Ev::Cancel }),
            Hold::Press if far > FAR => {
                self.fling = Some((p, v));
                self.grab();
            }
            Hold::Press if what == 2 => self.tap(t),
            Hold::Press => {}
        }
        self.pad();
        self.tick();
    }

    /// Flicked out over its edge while it listens, thinks, talks or shows
    /// something: enough. It is quiet at once, the microphone is closed, and it is
    /// gone behind the edge for a moment
    fn away(&mut self, v: (f32, f32)) {
        if let Some((n, _)) = self.offer.take() {
            let _ = std::thread::Builder::new().name("wits".into()).spawn(move || wits::passed(n));
        }
        device::tell(Ev::Cancel);
        self.told_off = now() + 1500 * MS;
        (self.later, self.wait, self.wait_at) = (None, None, NEVER);
        (self.typed, self.pinned, self.calm_at, self.type_at) = (false, 0, NEVER, NEVER);
        self.taps.clear();
        self.beats.clear();
        self.mood(Mood::Idle);
        if self.calm_at != NEVER {
            // (news that waited: not into the face of whoever wants it quiet)
            self.calm_at = now() + 6000 * MS;
        }
        self.island.dive(v);
        self.awake();
        self.pad();
    }

    /// a tap: a talk begins or ends. Tap after tap: it is being poked
    fn tap(&mut self, t: i64) {
        self.still = 0;
        // (what it offers, once it could be read)
        if let Some((n, _)) = self.offer.filter(|o| self.words.is_some() && t - o.1 > 700 * MS) {
            self.offer = None;
            self.taps.clear();
            java::buzz();
            self.close_words();
            self.calm_at = NEVER;
            self.mood(Mood::Idle);
            self.show(feel::find("proud").unwrap_or(0), 1.6);
            let _ = std::thread::Builder::new().name("wits".into()).spawn(move || wits::take(n));
            return;
        }
        self.taps.push_back(t);
        self.taps.retain(|x| t - x < 1900 * MS);
        self.type_at = if self.taps.len() == 2 && t - self.taps[0] < 380 * MS { t + 400 * MS } else { NEVER };
        if self.taps.len() < 4 {
            return device::tell(Ev::Tap);
        }
        // (one more makes it worse)
        device::tell(Ev::Cancel);
        let n = self.deed(Deed::Poke);
        if self.random && self.told.is_none() && self.pet.poked == 5 {
            self.become_(Skin::Venom, 7);
        }
        self.later = Some((t + 260 * MS, n, long(n)));
    }

    /// The finger went away with it. (Frames that were sent ahead are shown
    /// first; a layer cannot be moved before that.)
    fn grab(&mut self) {
        let t = now();
        let until = self.shown.as_ref().map_or(0, |s| s.until) + FRAME;
        if until > t {
            self.grab_at = until;
            return;
        }
        if let Some((p, v)) = self.fling.take() {
            self.island.carry(p.0, p.1);
            self.island.drop(v);
            self.moved();
            return self.awake();
        }
        let Some(f) = &mut self.finger else { return };
        let was = std::mem::replace(&mut f.what, Hold::Carry);
        let at = f.at;
        self.hold_at = NEVER;
        if was == Hold::Talk {
            device::tell(Ev::Cancel);
        }
        self.island.carry(at.0, at.1);
        self.awake();
    }

    fn carry(&mut self, t: i64) {
        let Some(f) = &mut self.finger else { return };
        self.island.carry(f.at.0, f.at.1);
        // it looks where it goes
        self.island.look = ((f.v.0 / 34.0).clamp(-24.0, 24.0), (f.v.1 / 50.0).clamp(-15.0, 15.0));
        // to and fro, to and fro
        if f.v.0.abs() > 420.0 && f.v.0.signum() != f.turns.2 {
            let row = if t - f.turns.0 < 420 * MS { f.turns.1 + 1 } else { 0 };
            f.turns = (t, row, f.v.0.signum());
            if row == 5 {
                self.island.feel = self.deed(Deed::Shake);
                self.feel_end = t + 2600 * MS;
                return self.tick();
            }
        }
        // the same slowly, any way: it is stroked
        let Some(f) = &mut self.finger else { return };
        let mut stroked = false;
        for (v, r) in [f.v.0, f.v.1].into_iter().zip(&mut f.rubs) {
            if (45.0..420.0).contains(&v.abs()) && v.signum() != r.2 {
                let row = if t - r.0 < 900 * MS { r.1 + 1 } else { 0 };
                *r = (t, row, v.signum());
                // (and goes on being stroked)
                stroked |= row >= 3 && row % 3 == 0;
            }
        }
        if stroked && self.feel_end < t + 900 * MS || stroked && self.feel_end == NEVER {
            self.island.feel = self.deed(Deed::Stroke);
            self.feel_end = t + 3000 * MS;
            java::buzz();
        }
        self.tick();
    }

    /// it has a new place
    fn moved(&mut self) {
        let p = self.island.place;
        self.island.look = (0.0, 0.0);
        conf::set(&[("side", Some(if p.right { "right" } else { "left" }.into())), ("y", Some(format!("{:.4}", p.y / p.h)))]);
        if let Some(root) = &mut self.root {
            let (l, t, ..) = Island::stage(&p);
            root.stage.go(((l * p.px).round() as i32, (t * p.px).round() as i32));
        }
    }

    // ---- the screen ------------------------------------------------------------------

    fn screen(&mut self, on: bool) {
        if on == self.lit {
            return;
        }
        self.lit = on;
        self.type_at = NEVER;
        if on {
            self.lit_at = now();
            self.dawn();
            self.life.restart(now());
            if self.pics != Pics::On {
                self.settle();
            }
            self.any_news();
            let n = self.rand();
            if let Some(f) = self.pet.back(own::now(), n) {
                self.pet.keep();
                self.soon = Some((now() + 900 * MS, Some(Trick::Face(pet::face(f)))));
            }
        } else {
            // nobody sees it: no context, no timers. The talk may go on
            if self.island.mood == Mood::Show && self.wait.is_none() {
                self.calm_at = NEVER;
                self.mood(Mood::Idle);
            } else if self.island.mood != Mood::Idle && own::num("dark_talk") == 0 {
                device::tell(Ev::Cancel);
            }
            self.close_words();
            (self.later, self.soon) = (None, None);
            self.island.stop();
            if self.pics == Pics::Going {
                self.unrest();
            }
            self.view = None;
            self.going.clear();
            self.gl = None;
            self.drop_gl = NEVER;
        }
    }
}

fn phone() -> pet::Phone {
    let b = tools::HANDS.get().and_then(|h| h.battery()).unwrap_or((0, false));
    pet::Phone { hour: own::hour(), battery: b.0, charging: b.1 }
}

/// "none": never by itself. (Once a name could stand here, and it stayed that.)
fn told() -> Option<Skin> {
    (own::text("skin") == "none").then_some(Skin::No)
}

/// how they hear and talk
fn eyes() -> (Hears, Talks) {
    style(own::num("hears") as f32, own::num("talks") as f32)
}

/// where the carried head's layer is, so that the head is in its middle
fn head_at(i: &Island) -> (i32, i32) {
    let (m, h, s) = (i.middle(), Island::HEAD, i.place.px);
    (((m.0 - h.0 / 2.0) * s).round() as i32, ((m.1 - h.1 / 2.0) * s).round() as i32)
}

/// `n`: how many of Java's characters (UTF-16)
fn cut(s: &str, n: usize) -> (&str, &str) {
    let mut left = n;
    for (at, c) in s.char_indices() {
        if left < c.len_utf16() {
            return s.split_at(at);
        }
        left -= c.len_utf16();
    }
    (s, "")
}
