//! DeskBot on the phone: at rest a small head that looks in over the edge of
//! the screen, within reach of the thumb. Touched or talking it comes out as a
//! wide face; what is said stands in a bubble beside it.
//!
//! The eyes are the MORPH engine's (src/morph_engine.rs, used as it is): it
//! runs at its own size and its pieces are moved here and made small. New are
//! the body, what the feelings (feel.rs) do to the eyes, the small things
//! beside them and the bubble. Units are dp of the screen; nothing in this
//! file knows Android.
use crate::luck::{self, Day};
use crate::feel::{self, Look, Mark, Pose, FEELS};
use crate::morph_engine::{Engine, Input, Layer, Piece};
use crate::sigil::Sigil;
use std::f32::consts::{PI, TAU};

/// the size the engine runs at, and its eyes' width there
const RUN: f32 = 432.0;
const EW: f32 = RUN * 0.2;
const EYE_X: f32 = EW * 0.86;
const EYE_Y: f32 = RUN * 0.44;

const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const WHITE: [f32; 4] = [1.0; 4];
const BLUE: [f32; 4] = [0.42, 0.75, 1.0, 1.0];
const PINK: [f32; 4] = [1.0, 0.38, 0.54, 1.0];
const GREY: [f32; 4] = [0.6, 0.65, 0.72, 1.0];
const GOLD: [f32; 4] = [1.0, 0.82, 0.34, 1.0];
/// the edge of the black, so that it is seen on a dark ground too
pub const RIM: f32 = 0.16;
pub const RIM_W: f32 = 0.8;

/// How the eyes show that they hear
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hears {
    /// two round drops that quiver with your voice
    Drops,
    /// blue, and brighter with your voice
    Blue,
    /// round, and larger with your voice
    Moons,
    /// the head tilts, one eye is larger: all ears
    Tilt,
    /// it leans to you, nods with your words, changes sides (Ear)
    Keen,
    /// it bobs from one eye to the other with your rhythm (Ear)
    Bounce,
    /// calm: half shut, slow (Ear)
    Soft,
    /// it sulks: hears you, but looks somewhere else (Ear)
    Sulk,
    /// half asleep (Ear)
    Drowsy,
}

/// How a living listener moves: opens, waits, follows your words, nods
#[derive(Clone, Copy)]
struct Manner {
    /// degrees; how hard a word pushes the head; how much an eye swells and
    /// is squashed; how far the lids are down while you talk; seconds of talk
    /// before it leans to the other side (0: with each word)
    lean: f32,
    kick: f32,
    swell: f32,
    lids: f32,
    turn: f32,
    /// where it looks (eye widths, to the edge of the screen and down), how far
    /// the lids are down always
    gaze: (f32, f32),
    rest: f32,
}
impl Hears {
    fn manner(self) -> Option<Manner> {
        Some(match self {
            Hears::Keen => Manner { lean: 8.0, kick: 58.0, swell: 0.17, lids: 0.0, turn: 2.4, gaze: (0.0, 0.0), rest: 0.0 },
            Hears::Bounce => Manner { lean: 5.5, kick: 88.0, swell: 0.24, lids: 0.0, turn: 0.0, gaze: (0.0, 0.0), rest: 0.0 },
            Hears::Soft => Manner { lean: 5.0, kick: 26.0, swell: 0.10, lids: 0.24, turn: 4.0, gaze: (0.0, 0.0), rest: 0.0 },
            Hears::Sulk => Manner { lean: 7.0, kick: 30.0, swell: 0.10, lids: 0.0, turn: 60.0, gaze: (0.25, -0.05), rest: 0.32 },
            Hears::Drowsy => Manner { lean: 4.5, kick: 20.0, swell: 0.11, lids: 0.1, turn: 5.0, gaze: (0.0, 0.07), rest: 0.4 },
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Default)]
struct Ear {
    on: bool,
    /// seconds; since the last word began; until it looks elsewhere
    t: f32,
    beat: f32,
    look_in: f32,
    /// it hears you now; which side it leans to; the voice's slow mean
    talks: bool,
    side: f32,
    turned: f32,
    mean: f32,
    dice: u32,
    /// how far the eyes are open, the lean, the head up and down, the head to
    /// the middle of the screen, where it looks, the lids, each eye's push
    open: Spring,
    lean: Spring,
    bob: Spring,
    lead: Spring,
    at: [Spring; 2],
    at_to: (f32, f32),
    lids: Spring,
    push: [Spring; 2],
    /// what it does meanwhile (1 nod, 2 a brow, 3 yawn, 4 a glance), since when,
    /// until the next; how long you talk already
    act: u8,
    act_t: f32,
    act_in: f32,
    long: f32,
    brow: Spring,
    yawn: f32,
    /// it wakes: a glare for so long, one eye shut until then
    glares: f32,
    glare: Spring,
    peep: [Spring; 2],
}

impl Ear {
    fn rand(&mut self) -> f32 {
        self.dice = self.dice.wrapping_mul(1103515245).wrapping_add(12345);
        (self.dice >> 16 & 1023) as f32 / 1023.0
    }
}

/// and that they talk
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Talks {
    /// they stretch with each syllable
    Stretch,
    /// each becomes three bars
    Bars,
    /// they open and shut like mouths
    Mouths,
}

/// (the numbers are those the user chose from: hears 1 to 9, talks 1 to 4)
/// How much of the live layer is there for the system, pixels on it. Android
/// gives other apps no touches under a layer of ours ("untrusted touch"), also
/// where nothing is drawn on it: so it is no larger than what is drawn. It grows
/// at once and with some room, for what sways a little; it gives back only what
/// is surely not in use, when nothing flows any more.
/// `now`: as it is; `need`: what is drawn; left, top, right, bottom each
pub fn clip(now: [i32; 4], need: [i32; 4], calm: bool, room: i32, size: (i32, i32)) -> [i32; 4] {
    let over = [now[0] - need[0], now[1] - need[1], need[2] - now[2], need[3] - now[3]];
    if over.iter().all(|o| *o <= 0) && !(calm && over.iter().any(|o| *o < -4 * room)) {
        return now;
    }
    let mut c = [need[0] - room, need[1] - room, need[2] + room, need[3] + room];
    if !calm {
        c = [c[0].min(now[0]), c[1].min(now[1]), c[2].max(now[2]), c[3].max(now[3])];
    }
    [c[0].clamp(0, size.0), c[1].clamp(0, size.1), c[2].clamp(0, size.0), c[3].clamp(0, size.1)]
}

pub fn style(hears: f32, talks: f32) -> (Hears, Talks) {
    (
        match hears as i32 {
            1 => Hears::Drops,
            2 => Hears::Blue,
            3 => Hears::Moons,
            4 => Hears::Tilt,
            6 => Hears::Bounce,
            7 => Hears::Soft,
            8 => Hears::Sulk,
            9 => Hears::Drowsy,
            _ => Hears::Keen,
        },
        match talks as i32 {
            3 => Talks::Bars,
            4 => Talks::Mouths,
            _ => Talks::Stretch,
        },
    )
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Mood {
    #[default]
    Idle,
    Connect,
    Listen,
    Think,
    Speak,
    /// out, with a face, and says nothing
    Show,
    Error,
}

/// The screen, and where on it DeskBot lives
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub w: f32,
    pub h: f32,
    /// free of the bars from here to there
    pub top: f32,
    pub bottom: f32,
    /// at the right edge or the left one; how far down its middle is
    pub right: bool,
    pub y: f32,
    /// 1 = normal
    pub size: f32,
    /// the screen's pixels per dp
    pub px: f32,
}

impl Default for Place {
    fn default() -> Self {
        // OnePlus Ace 6, upright
        Place { w: 360.0, h: 792.0, top: 40.0, bottom: 792.0, right: true, y: 460.0, size: 1.0, px: 3.0 }
    }
}

impl Place {
    /// away from the middle of the screen: 1 to the right, -1 to the left
    fn out(&self) -> f32 {
        if self.right { 1.0 } else { -1.0 }
    }
    fn edge(&self) -> f32 {
        if self.right { self.w } else { 0.0 }
    }
    /// something this high near `y`, clear of the bars
    pub fn fit(&self, y: f32, h: f32) -> f32 {
        let (a, b) = (self.top + h / 2.0 + 6.0, self.bottom - h / 2.0 - 10.0);
        y.clamp(a, b.max(a))
    }
    /// let go here: to the nearer edge
    pub fn dock(&mut self, x: f32, y: f32) {
        self.right = x > self.w / 2.0;
        self.y = self.fit(y, 38.0 * self.size);
    }
}

/// A spring: the exact solution, so a slow frame lands where two quick ones would
#[derive(Clone, Copy, Default, Debug)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
}

impl Spring {
    pub fn at(x: f32) -> Self {
        Spring { x, v: 0.0 }
    }
    /// w: speed (1/s), z: 1 = no overshoot. True while it moves
    pub fn to(&mut self, dt: f32, to: f32, w: f32, z: f32, eps: f32) -> bool {
        let d = self.x - to;
        if d.abs() < eps && self.v.abs() < eps * w {
            let was = d != 0.0 || self.v != 0.0;
            *self = Spring::at(to);
            return was;
        }
        if z >= 0.999 {
            let c = self.v + w * d;
            let k = (-w * dt).exp();
            self.x = to + (d + c * dt) * k;
            self.v = (self.v - c * w * dt) * k;
        } else {
            let wd = w * (1.0 - z * z).sqrt();
            let b = (self.v + z * w * d) / wd;
            let k = (-z * w * dt).exp();
            let (s, c) = (wd * dt).sin_cos();
            self.x = to + k * (d * c + b * s);
            self.v = k * (self.v * c - (d * wd + z * w * b) * s);
        }
        true
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// up and down again within 0..1
fn bump(t: f32) -> f32 {
    if (0.0..=1.0).contains(&t) { (PI * t).sin() } else { 0.0 }
}

/// Two drops while it thinks: where the one of `side` is, how large
fn drops(way: u8, turn: f32, side: f32) -> (f32, f32, f32) {
    let (s, c) = turn.sin_cos();
    match way {
        // an eight, through each other
        1 => (side * 1.35 * c, 0.75 * (2.0 * turn).sin(), 1.0),
        // one swings, hits the other, that one swings
        2 => {
            let out = (side * s).max(0.0);
            (side * (0.46 + 0.95 * out), -0.75 * out * out + 0.25, 1.0)
        }
        // they hop in turn
        3 => (side * 0.8, 0.6 - 1.25 * (0.75 * PI * 0.5 + turn + if side > 0.0 { PI * 0.5 } else { 0.0 }).sin().abs(), 1.0),
        // into one and apart
        4 => (side * (0.62 + 0.58 * c), 0.0, 1.12 - 0.14 * c),
        // round each other
        _ => (side * c, side * s, 1.0),
    }
}

/// The body (middle, size, corner) and the face on it: the eyes' width, how
/// far each is from the face's middle, and that one from the body's
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
    pub eye: f32,
    pub ax: f32,
    pub fx: f32,
    pub fy: f32,
}

/// from the edge of the screen when it is out, and from the face to the bubble
const GAP: f32 = 8.0;
const APART: f32 = 6.0;
/// around the words
pub const PAD: (f32, f32) = (14.0, 11.0);
/// the face when it listens and talks: how wide
const WIDE: f32 = 126.0;

impl Shape {
    fn all(&self) -> [f32; 9] {
        [self.x, self.y, self.w, self.h, self.r, self.eye, self.ax, self.fx, self.fy]
    }
    /// how much of the resting head is seen: across
    pub fn seen(p: &Place) -> f32 {
        36.0 * p.size
    }
    pub fn rest(p: &Place) -> Shape {
        let k = p.size;
        // on whole pixels: the edges are sharp, and both eyes are the same picture
        let px = |v: f32| (v * p.px).round() / p.px;
        let (seen, w, h) = (px(Self::seen(p)), px(48.0 * k), px(19.5 * k) * 2.0);
        let x = p.edge() - p.out() * (seen - w / 2.0);
        // the eyes in the middle of what is seen
        let mid = px(p.edge() - p.out() * seen * 0.5);
        Shape { x, y: px(p.fit(p.y, h)), w, h, r: 17.5 * k, eye: px(4.3 * k) * 2.0, ax: px(7.7 * k), fx: mid - x, fy: 0.0 }
    }
    fn of(m: Mood, held: bool, p: &Place) -> Shape {
        let rest = Shape::rest(p);
        let out = |w: f32, h: f32, r: f32| Shape { x: p.edge() - p.out() * (GAP + w / 2.0), y: p.fit(p.y, h), w, h, r, eye: 22.0, ax: 25.0, fx: 0.0, fy: 0.0 };
        match m {
            // it hears with large round eyes, it talks with small ones
            Mood::Listen => Shape { eye: 34.5, ax: 27.0, ..out(WIDE, 80.0, 37.0) },
            Mood::Speak | Mood::Show => out(WIDE, 80.0, 37.0),
            // two drops go round each other
            Mood::Think => Shape { eye: 9.0, ax: 10.0, ..out(62.0, 62.0, 31.0) },
            Mood::Connect => Shape { eye: 12.0, ax: 14.5, ..out(82.0, 54.0, 26.0) },
            Mood::Error => Shape { eye: 20.0, ..out(WIDE, 70.0, 33.0) },
            // a finger on it: it comes out a little
            Mood::Idle if held => Shape { x: rest.x - p.out() * 7.0, w: rest.w + 3.0, h: rest.h + 6.0, r: rest.r + 3.0, eye: rest.eye * 1.14, ax: rest.ax * 1.14, ..rest },
            Mood::Idle => rest,
        }
    }
    /// carried around: a whole head
    fn carried(x: f32, y: f32, k: f32) -> Shape {
        Shape { x, y, w: 58.0 * k, h: 54.0 * k, r: 26.0 * k, eye: 11.6 * k, ax: 11.0 * k, fx: 0.0, fy: 0.0 }
    }
}

pub struct Island {
    pub place: Place,
    pub mood: Mood,
    pub held: bool,
    /// carried around: where the finger is, and what it has hold of
    finger: Option<(f32, f32)>,
    grip: [Spring; 2],
    /// let go, on the way to the edge
    flying: bool,
    /// what it feels (an index of FEELS), and where the eyes look (engine's pixels)
    pub feel: usize,
    pub look: (f32, f32),
    /// the feelings move (at rest the pictures do that, not the engine)
    pub moves: bool,
    /// the size of the words in the bubble; None: no bubble
    pub words: Option<(f32, f32)>,
    e: Engine,
    body: [Spring; 9],
    bubble: [Spring; 3],
    orbit: Spring,
    turn: f32,
    pub style: (Hears, Talks),
    /// how it wakes the next time it listens (luck.rs), how its drops go while it
    /// thinks, whether it does things while you talk
    pub wakes: u8,
    pub spin: u8,
    pub lively: bool,
    /// famous eyes for a moment as it wakes: which (sigil::WAYS + 1), how long
    pub flash: (u8, f32),
    /// today's eyes, where no feeling says how they are
    day: Day,
    lurking: usize,
    /// how much it does: its far eye goes behind the edge with it
    hide: Spring,
    /// how much it listens, how much it talks
    hear: Spring,
    ear: Ear,
    talk: Spring,
    hop: Spring,
    phase: f32,
    /// the voice, for the left eye and the right one (that one is a moment
    /// behind); what was heard last, how long ago
    level: [f32; 2],
    level_to: f32,
    heard: f32,
    /// somebody talks to it, for so long; quiet since; its nod, 0..1
    told: f32,
    quiet: f32,
    nod: f32,
    since: f32,
    // the feeling's own: how the eyes are held, how they move
    hold: [Spring; feel::N],
    now: usize,
    age: f32,
    was: Pose,
    pose: Pose,
    mark: (Mark, Spring, f32),
    /// what is in the eyes; their colour
    sigil: Sigil,
    tint: [Spring; 3],
    /// the liquid: each eye drags behind where it goes, is shaken by a change;
    /// the last thread to the edge of the screen
    lag: [[Spring; 2]; 2],
    jolt: Spring,
    neck: Spring,
    listening: usize,
    connecting: usize,
    sorry: usize,
}

impl Island {
    pub fn new(place: Place) -> Self {
        let name = |n| feel::find(n).unwrap_or(0);
        Island {
            place,
            mood: Mood::Idle,
            held: false,
            finger: None,
            grip: [Spring::default(); 2],
            flying: false,
            feel: 0,
            look: (0.0, 0.0),
            moves: true,
            words: None,
            e: Engine::default(),
            body: Shape::rest(&place).all().map(Spring::at),
            bubble: [Spring::default(); 3],
            orbit: Spring::default(),
            turn: 0.0,
            style: style(0.0, 0.0),
            wakes: 0,
            spin: 0,
            lively: false,
            flash: (0, 0.0),
            day: luck::USUAL,
            lurking: name("lurking"),
            hide: Spring::default(),
            hear: Spring::default(),
            ear: Ear { dice: 7, side: -1.0, ..Default::default() },
            talk: Spring::default(),
            hop: Spring::default(),
            phase: 0.0,
            level: [0.0; 2],
            level_to: 0.0,
            heard: 0.0,
            told: 0.0,
            quiet: 0.0,
            nod: 0.0,
            since: 0.0,
            hold: feel::PLAIN.all().map(Spring::at),
            now: 0,
            age: 0.0,
            was: feel::REST,
            pose: feel::REST,
            mark: (Mark::No, Spring::default(), 0.0),
            sigil: Sigil::default(),
            tint: [Spring::at(1.0); 3],
            lag: Default::default(),
            jolt: Spring::default(),
            neck: Spring::default(),
            listening: name("listening"),
            connecting: name("connecting"),
            sorry: name("sorry"),
        }
    }

    pub fn day(&self) -> Day {
        self.day
    }
    /// today's eyes
    pub fn dress(&mut self, d: Day) {
        self.day = d;
        if self.feeling() == 0 {
            self.tint = d.tint.map(Spring::at);
            self.hold = d.look.all().map(Spring::at);
        }
    }
    pub fn blink(&mut self) {
        self.e.blink();
    }
    /// something touched it: its skin shakes
    pub fn poke(&mut self, hard: f32) {
        self.jolt.v += 26.0 * hard;
    }
    pub fn wake(&mut self) {
        self.e.wake();
    }
    /// how loud the voice is now, 0..1
    pub fn voice(&mut self, v: f32) {
        self.level_to = v.clamp(0.0, 1.0);
        self.heard = 0.0;
    }
    pub fn set(&mut self, m: Mood) {
        if m != self.mood {
            if self.mood == Mood::Idle && !self.carried() {
                self.neck = Spring::at(1.0);
            }
            self.mood = m;
            self.since = 0.0;
        }
    }
    /// a finger carries it, and is here now
    pub fn carry(&mut self, x: f32, y: f32) {
        if self.finger.is_none() {
            self.grip = [Spring::at(self.body[0].x - x), Spring::at(self.body[1].x - y)];
            self.flying = false;
        }
        self.finger = Some((x, y));
    }
    /// let go while carried, with this speed (dp/s): to the nearer edge
    pub fn drop(&mut self, v: (f32, f32)) {
        if let Some((x, y)) = self.finger.take() {
            // (where the finger left, not where the last frame had it)
            let (x, y) = (x + self.grip[0].x, y + self.grip[1].x);
            (self.body[0].x, self.body[1].x) = (x, y);
            // a throw goes on for a moment before the edge is chosen
            self.place.dock(x + v.0 * 0.12, y + v.1 * 0.08);
            self.body[0].v = v.0.clamp(-2600.0, 2600.0);
            self.body[1].v = v.1.clamp(-2600.0, 2600.0);
            self.flying = true;
        }
    }
    /// under a finger, or on the way to the edge
    pub fn carried(&self) -> bool {
        self.finger.is_some() || self.flying
    }
    /// nothing large moves: not the body, not the bubble
    pub fn calm(&self) -> bool {
        self.finger.is_none() && self.body.iter().take(4).chain(&self.bubble).all(|s| s.v.abs() < 5.0) && self.bubble[0].v.abs() < 0.1
    }
    pub fn middle(&self) -> (f32, f32) {
        (self.body[0].x, self.body[1].x)
    }
    /// what it does now: nothing else as long as it is carried
    fn acting(&self) -> Mood {
        if self.carried() { Mood::Idle } else { self.mood }
    }
    fn shape(&self) -> Shape {
        match self.finger {
            Some((x, y)) => Shape::carried(x + self.grip[0].x, y + self.grip[1].x, self.place.size),
            None => {
                let mut s = Shape::of(self.acting(), self.held && !self.flying, &self.place);
                if self.mood == Mood::Show && self.feeling() == self.lurking && !self.flying {
                    // half behind the edge of the screen, a little out, back again
                    let t = self.age % 6.4;
                    s.x += self.place.out() * s.w * if (3.2..4.4).contains(&t) { 0.18 } else { 0.5 };
                }
                s
            }
        }
    }

    fn feeling(&self) -> usize {
        match self.acting() {
            Mood::Listen => self.listening,
            Mood::Connect => self.connecting,
            Mood::Error if self.feel == 0 => self.sorry,
            Mood::Think => 0,
            _ => self.feel.min(FEELS.len() - 1),
        }
    }

    fn input(&self) -> Input {
        // the engine never talks or thinks itself: that is done here
        Input { w: RUN, h: RUN, expr: feel::base(self.feeling()), look: self.look, ..Default::default() }
    }

    /// Moves on by dt seconds. False: the next frame would be the same as this one
    pub fn step(&mut self, dt: f32) -> bool {
        let dt = dt.clamp(0.0, 0.05);
        self.since += dt;
        let i = self.input();
        let mut on = self.e.step(dt, &i);
        if self.finger.is_some() {
            // the finger stays where it took hold of the head, if that is the head
            for g in &mut self.grip {
                let to = g.x.clamp(-15.0, 15.0);
                on |= g.to(dt, to, 22.0, 1.0, 0.05);
            }
        }
        let to = self.shape().all();
        for (n, s) in self.body.iter_mut().enumerate() {
            if self.finger.is_some() && n < 2 {
                // under the finger, not behind it
                on |= s.x != to[n];
                *s = Spring { x: to[n], v: 0.0 };
                continue;
            }
            // it opens lively and closes calmly, like a drop that is let go
            let z = if n < 5 { 0.76 } else { 0.84 };
            on |= s.to(dt, to[n], 19.0, z, 0.01);
        }
        if self.flying && (0..2).all(|n| (self.body[n].x - to[n]).abs() < 4.0 && self.body[n].v.abs() < 160.0) {
            self.flying = false;
            on = true;
        }
        let mood = self.acting();
        // the bubble: it comes out of the face and goes back into it
        let open = self.words.is_some() && mood != Mood::Idle;
        on |= self.bubble[0].to(dt, if open { 1.0 } else { 0.0 }, if open { 17.0 } else { 24.0 }, if open { 0.8 } else { 1.0 }, 0.002);
        if let (Some((w, h)), true) = (self.words, open) {
            let to = (w + 2.0 * PAD.0, (h + 2.0 * PAD.1).max(40.0));
            let shut = self.bubble[0].x < 0.02;
            for (s, to) in self.bubble[1..].iter_mut().zip([to.0, to.1]) {
                if shut {
                    *s = Spring::at(to);
                }
                on |= s.to(dt, to, 21.0, 0.86, 0.05);
            }
        }
        on |= self.feels(dt);
        let think = mood == Mood::Think;
        on |= self.orbit.to(dt, if think { 1.0 } else { 0.0 }, 13.0, 1.0, 0.003);
        if think {
            self.turn = (self.turn + dt * 4.8) % TAU;
            on = true;
        } else if self.turn != 0.0 {
            // on to the end of the round, so each eye comes home
            self.turn += dt * 9.0;
            if self.turn >= TAU || self.orbit.x < 0.01 {
                self.turn = 0.0;
            }
            on = true;
        }
        // the voice: up at once, down a little slower
        self.heard += dt;
        if self.heard > 0.15 {
            self.level_to = 0.0;
        }
        let mut to = self.level_to;
        for (x, up, down) in [(0, 38.0, 15.0), (1, 24.0, 20.0)] {
            let x = &mut self.level[x];
            *x += (to - *x) * (1.0 - (-dt * if to > *x { up } else { down }).exp());
            if to == 0.0 && *x < 0.004 {
                *x = 0.0;
            }
            on |= *x > 0.0;
            to = *x;
        }
        on |= self.hear.to(dt, if mood == Mood::Listen { 1.0 } else { 0.0 }, 16.0, 1.0, 0.003);
        on |= self.talk.to(dt, if mood == Mood::Speak { 1.0 } else { 0.0 }, 16.0, 1.0, 0.003);
        on |= self.listens(dt);
        on |= self.liquid(dt);
        // where you pause it nods, with its eyes
        if mood != Mood::Listen {
            (self.told, self.quiet) = (0.0, 0.0);
        } else if self.level[0] > 0.1 {
            (self.told, self.quiet) = (self.told + dt, 0.0);
        } else if self.told > 0.0 {
            self.quiet += dt;
            if self.quiet > 0.3 {
                if self.told > 0.6 {
                    self.nod = 0.01;
                    // (the head goes down with it)
                    if self.style.0.manner().is_some() {
                        self.ear.bob.v += 75.0;
                    }
                }
                self.told = 0.0;
            }
            on = true;
        }
        if self.nod > 0.0 {
            self.nod += dt / 0.5;
            if self.nod >= 1.0 {
                self.nod = 0.0;
            }
            on = true;
        }
        // no answer for a while: they wait without moving (and without frames)
        let hop = mood == Mood::Connect && self.since < 12.0;
        on |= self.hop.to(dt, if hop { 1.0 } else { 0.0 }, 9.0, 1.0, 0.003) | hop;
        if hop || self.hop.x > 0.0 || self.level[1] > 0.0 {
            self.phase = (self.phase + dt) % 600.0;
        }
        on
    }

    /// what drags behind, shakes and lets go
    fn liquid(&mut self, dt: f32) -> bool {
        let mut on = self.jolt.to(dt, 0.0, 24.0, 0.28, 0.004);
        on |= self.neck.to(dt, 0.0, 6.5, 1.0, 0.01);
        let f = &FEELS[self.feeling()];
        for (s, to) in self.tint.iter_mut().zip(if f.tint == 0 { self.day.tint } else { feel::TINTS[f.tint as usize] }) {
            on |= s.to(dt, to, 10.0, 1.0, 0.003);
        }
        let lurks = self.mood == Mood::Show && self.feeling() == self.lurking && !self.flying;
        on |= self.hide.to(dt, f32::from(u8::from(lurks)), 9.0, 1.0, 0.003);
        let mut form = if self.moves && self.acting() != Mood::Idle { f.form } else { 0 };
        if self.flash.1 > 0.0 {
            self.flash.1 -= dt;
            if self.acting() == Mood::Listen {
                form = self.flash.0;
            }
        }
        on |= self.sigil.step(dt, form, self.level[0]);
        for n in 0..2 {
            let to = self.goes(n);
            for (s, to) in self.lag[n].iter_mut().zip([to.0, to.1]) {
                on |= s.to(dt, to, 26.0, 0.9, 0.004);
            }
        }
        on
    }
    /// where the feeling has an eye, away from its place (eye widths)
    fn goes(&self, n: usize) -> (f32, f32) {
        let (d, a) = (self.pose.d[n], &self.ear.at);
        (self.hold[10].x + d.0 + a[0].x, self.hold[11].x + d.1 + a[1].x)
    }

    /// A living listener: it opens with a start, breathes and looks around
    /// while it waits, goes along with each word
    fn listens(&mut self, dt: f32) -> bool {
        let way = self.style.0.manner();
        let (on, out, l) = (way.is_some() && self.acting() == Mood::Listen, self.place.out(), self.level[0]);
        let m = way.unwrap_or(Manner { lean: 0.0, kick: 0.0, swell: 0.0, lids: 0.0, turn: 0.0, gaze: (0.0, 0.0), rest: 0.0 });
        let (wakes, lively) = (std::mem::take(&mut self.wakes), self.lively);
        if !on {
            self.wakes = wakes;
        }
        let (quiet, mut blink) = (self.quiet, false);
        let a = &mut self.ear;
        if on && !a.on {
            *a = Ear { on, dice: a.dice, side: -out, look_in: 1.5, open: Spring { x: 0.25, v: 6.0 }, bob: Spring { x: a.bob.x, v: -m.kick }, lean: a.lean, lead: a.lead, ..Default::default() };
            a.act_in = 2.4 + 2.0 * a.rand();
            match wakes {
                luck::STARTLED => {
                    a.open = Spring { x: 0.1, v: 13.0 };
                    a.bob.v = -120.0;
                    a.push = [Spring { x: 0.0, v: -7.0 }; 2];
                }
                luck::ONE_EYE => a.peep[usize::from(a.rand() > 0.5)] = Spring::at(1.0),
                luck::GLARE => {
                    a.glares = 1.1;
                    a.glare = Spring::at(1.0);
                }
                _ => {}
            }
        }
        a.on = on;
        if !on {
            a.at_to = (0.0, 0.0);
            a.talks = false;
            (a.act, a.yawn) = (0, 0.0);
        } else {
            a.t += dt;
            a.beat += dt;
            // a word begins: well above what was before it
            a.mean += (l - a.mean) * (1.0 - (-dt * 5.0).exp());
            if l > 0.12 && l > a.mean * 1.18 + 0.03 && a.beat > 0.2 {
                a.beat = 0.0;
                let hard = 0.55 + 0.45 * l;
                a.bob.v += m.kick * hard;
                if m.turn == 0.0 {
                    a.side = -a.side;
                }
                // the eye it leans on gives way, the other one opens
                let n = usize::from(a.side > 0.0);
                a.push[n].v += 16.0 * hard;
                a.push[1 - n].v -= 9.0 * hard;
            }
            a.talks = l > 0.1 || (a.talks && quiet < 0.45);
            if a.talks {
                a.turned += dt;
                a.at_to = (0.0, -0.03);
                a.look_in = 1.3;
                a.long += dt;
                a.act_in -= dt;
                if lively && a.act_in < 0.0 && a.act == 0 {
                    // the longer you talk, the less it can hide what it thinks of that
                    let n = (a.rand() * 4.99) as usize;
                    a.act = if a.long > 9.0 { [3, 3, 2, 4, 1] } else { [1, 1, 2, 2, 4] }[n];
                    a.act_t = 0.0;
                    a.act_in = 3.4 + 4.0 * a.rand();
                }
                if m.turn > 0.0 && a.turned > m.turn && a.beat == 0.0 {
                    a.turned = 0.0;
                    a.side = -a.side;
                    blink = true;
                }
            } else {
                a.look_in -= dt;
                if a.look_in < 0.0 {
                    // away for a moment, then back to you
                    let away = a.at_to.0.abs() < 0.05;
                    let (x, y, t) = (a.rand(), a.rand(), a.rand());
                    a.at_to = if away { ((0.13 + 0.09 * x) * if y > 0.5 { 1.0 } else { -1.0 }, 0.16 * y - 0.1) } else { (0.0, 0.0) };
                    a.look_in = if away { 0.5 + 0.4 * t } else { 1.4 + 1.6 * t };
                }
            }
        }
        let mut gaze = (m.gaze.0 * out, m.gaze.1);
        if a.act > 0 {
            let was = a.act_t;
            a.act_t += dt;
            let over = match a.act {
                1 => {
                    if was == 0.0 || was < 0.34 && a.act_t >= 0.34 {
                        a.bob.v += 80.0;
                    }
                    0.7
                }
                2 => 1.2,
                3 => {
                    a.yawn = bump(a.act_t / 1.7);
                    1.7
                }
                _ => {
                    // to you if it looks away, or else to the ceiling
                    gaze = if m.gaze.0 > 0.1 { (0.0, 0.0) } else { (-0.22 * out, -0.2) };
                    0.8
                }
            };
            if a.act_t >= over {
                (a.act, a.yawn) = (0, 0.0);
            }
        }
        let k = if a.talks { 1.0 } else { 0.55 };
        let to = if on { a.side * m.lean * (k + 0.3 * l) } else { 0.0 };
        let mut go = on;
        go |= a.open.to(dt, 1.0, 17.0, 0.5, 0.003);
        go |= a.lean.to(dt, to, 9.0, 0.72, 0.02);
        go |= a.bob.to(dt, 0.0, 15.0, 0.5, 0.02);
        go |= a.lead.to(dt, if on { 3.0 + 3.0 * f32::from(u8::from(a.talks)) } else { 0.0 }, 9.0, 0.7, 0.02);
        let lids = if on { m.rest + if a.talks { m.lids } else { 0.0 } } else { 0.0 };
        go |= a.lids.to(dt, lids, 8.0, 1.0, 0.003);
        go |= a.brow.to(dt, if a.act == 2 { 1.0 } else { 0.0 }, 15.0, 0.7, 0.003);
        go |= a.glare.to(dt, if on && a.t < a.glares { 1.0 } else { 0.0 }, 9.0, 1.0, 0.003);
        for s in &mut a.peep {
            let to = if on && a.t < 0.55 && s.x > 0.9 { 1.0 } else { 0.0 };
            go |= s.to(dt, to, 13.0, 0.9, 0.003);
        }
        let at = a.at_to;
        for (s, to) in a.at.iter_mut().zip(if on { [at.0 + gaze.0, at.1 + gaze.1] } else { [0.0; 2] }) {
            go |= s.to(dt, to, 21.0, 0.9, 0.002);
        }
        for s in &mut a.push {
            go |= s.to(dt, 0.0, 17.0, 0.42, 0.003);
        }
        if blink {
            self.e.blink();
        }
        go
    }

    /// the feeling: lids, movement, the things beside the eyes
    fn feels(&mut self, dt: f32) -> bool {
        let n = self.feeling();
        let f = &FEELS[n];
        if n != self.now {
            self.was = self.pose;
            self.age = 0.0;
            self.now = n;
            // (it flows into the new one)
            if self.moves {
                self.jolt.v += 13.0;
            }
        }
        self.age = (self.age + dt).min(3600.0);
        let mut on = false;
        let look = if n == 0 { self.day.look } else { f.look };
        for (s, to) in self.hold.iter_mut().zip(look.all()) {
            on |= s.to(dt, to, 15.0, 0.84, 0.002);
        }
        // (a second and more: the new movement takes over from the old one)
        let k = smooth(self.age / 0.24);
        if self.moves {
            let to = f.go.pose(self.age, f.amp);
            self.pose = if k < 1.0 { Pose::mix(&self.was, &to, k) } else { to };
            on |= f.go.runs(self.age);
        } else {
            self.pose = Pose::mix(&self.was, &feel::REST, k);
        }
        on |= k < 1.0 && (self.was != feel::REST || self.moves);
        // there is room for them beside the wide face only
        let wide = matches!(self.acting(), Mood::Speak | Mood::Show | Mood::Error) && self.body[2].x > 104.0;
        let want = if wide && self.moves { f.mark } else { Mark::No };
        let m = &mut self.mark;
        if m.0 != want && m.1.x < 0.02 {
            *m = (want, Spring::default(), 0.0);
        }
        let shown = m.0 == want && want != Mark::No;
        on |= m.1.to(dt, if shown { 1.0 } else { 0.0 }, if shown { 16.0 } else { 26.0 }, if shown { 0.7 } else { 1.0 }, 0.004) || m.0 != want;
        if m.0 != Mark::No {
            m.2 += dt;
            on |= m.0 != Mark::Blush;
        }
        on
    }

    /// how loud, as the eye would have it: 0..1
    fn loud(&self, n: usize) -> f32 {
        self.level[n].powf(0.7).min(1.0)
    }

    /// The body as it is now: middle, half size, corner
    pub fn body(&self) -> Piece {
        let [x, y, w, h, r, ..] = self.body.map(|s| s.x);
        // the head goes a little with what the eyes say
        let l = self.talk.x * self.loud(0);
        let b = ((w / 2.0 * self.pose.bs * (1.0 - 0.015 * l)).max(1.0), (h / 2.0 * self.pose.bs * (1.0 + 0.03 * l)).max(1.0));
        // and with the one it listens to
        let (a, k) = (&self.ear, self.hear.x.clamp(0.0, 1.0));
        let (dx, dy) = (-self.place.out() * a.lead.x * k, a.bob.x.clamp(-5.0, 6.0) * k);
        Piece { c: (x + dx, y + self.pose.by - 1.2 * l + dy), b, r: r.min(b.0).min(b.1), ..Default::default() }
    }

    /// It came out of the edge like a drop: a thread holds it for a moment
    fn thread(&self) -> Option<Piece> {
        let n = self.neck.x;
        if n < 0.02 || self.carried() {
            return None;
        }
        let b = self.body();
        let h = (b.b.1 * 0.62 * n).max(0.5);
        Some(Piece { c: (self.place.edge() + self.place.out() * (6.0 - 5.0 * n), b.c.1), b: (6.0, h), r: h.min(6.0), k: 26.0 * n, ..Default::default() })
    }

    /// the bubble: the piece, and how far it is open (0..1)
    fn bubble(&self) -> Option<(Piece, f32)> {
        let o = self.bubble[0].x;
        if o < 0.01 {
            return None;
        }
        let f = self.body();
        let s = 0.35 + 0.65 * o.min(1.0);
        let (w, h) = (self.bubble[1].x * s, self.bubble[2].x * s);
        let there = f.c.0 - self.place.out() * (f.b.0 + APART + w / 2.0);
        let c = (mix(f.c.0, there, o), mix(f.c.1, self.place.fit(f.c.1, h), o));
        let b = ((w / 2.0).max(1.0), (h / 2.0).max(1.0));
        // while it leaves they are one drop
        let k = 26.0 * (1.0 - o).max(0.0);
        Some((Piece { c, b, r: b.0.min(b.1).min(18.0), k, ..Default::default() }, o))
    }

    /// Where the middle of the words is now, and how clearly they may be seen
    /// (0..1): not before the bubble is large enough for them
    pub fn text(&self) -> Option<(f32, f32, f32)> {
        let (w, h) = self.words?;
        let (b, o) = self.bubble()?;
        let free = (b.b.0 - w / 2.0 - PAD.0).min(b.b.1 - h / 2.0 - PAD.1) + 7.0;
        Some((b.c.0, b.c.1, smooth((o - 0.55) / 0.35) * smooth(free / 5.0)))
    }
    /// the part of the screen in which all of it stays while it is awake at
    /// its edge: left, top, width, height
    pub fn stage(p: &Place) -> (f32, f32, f32, f32) {
        let h = 140.0;
        (0.0, p.fit(p.y, 98.0) - h / 2.0, p.w, h)
    }
    /// and around its middle while it is carried
    pub const HEAD: (f32, f32) = (150.0, 104.0);
    /// how wide the words may be
    pub fn room(p: &Place) -> f32 {
        p.w - 2.0 * GAP - WIDE - APART - 2.0 * PAD.0
    }

    /// what a touch may land on: where it is all going, left top right bottom
    pub fn target(&self) -> (f32, f32, f32, f32) {
        let s = Shape::of(self.mood, false, &self.place);
        let mut b = (s.x - s.w / 2.0, s.y - s.h / 2.0, s.x + s.w / 2.0, s.y + s.h / 2.0);
        if let (Some((w, h)), true) = (self.words, self.mood != Mood::Idle) {
            let (w, h) = (w + 2.0 * PAD.0, (h + 2.0 * PAD.1).max(40.0));
            let x = s.x - self.place.out() * (s.w / 2.0 + APART + w / 2.0);
            let y = self.place.fit(s.y, h);
            b = (b.0.min(x - w / 2.0), b.1.min(y - h / 2.0), b.2.max(x + w / 2.0), b.3.max(y + h / 2.0));
        }
        // (it leans to the one it listens to, and the bubble with it)
        if self.mood == Mood::Listen && self.style.0.manner().is_some() {
            if self.place.right { b.0 -= 7.5 } else { b.2 += 7.5 }
        }
        (b.0.max(0.0), b.1.max(0.0), b.2.min(self.place.w), b.3.min(self.place.h))
    }

    /// Where anything is drawn now or will be, as `target`. (What is in the head
    /// and in the bubble never leaves them.)
    pub fn extent(&self) -> (f32, f32, f32, f32) {
        std::iter::once(self.body()).chain(self.thread()).chain(self.bubble().map(|b| b.0)).fold(self.target(), |b, q| {
            (b.0.min(q.c.0 - q.b.0), b.1.min(q.c.1 - q.b.1), b.2.max(q.c.0 + q.b.0), b.3.max(q.c.1 + q.b.1))
        })
    }

    /// the face's middle now, the eyes' width there, their distance from it
    fn face(&self) -> ((f32, f32), f32, f32) {
        let [x, y, _, _, _, eye, ax, fx, fy] = self.body.map(|s| s.x);
        // (the eyes go a little further than the head)
        let (a, k) = (&self.ear, self.hear.x.clamp(0.0, 1.0));
        let (dx, dy) = (-self.place.out() * a.lead.x * k, 1.35 * a.bob.x.clamp(-5.0, 6.0) * k);
        ((x + fx + dx, y + fy + self.pose.by + dy), eye.max(1.0), ax)
    }

    /// Each eye with what lies on it, from below: the white, the lids. (They are
    /// black on a black body.)
    pub fn eyes(&self) -> [Vec<Layer>; 2] {
        let l = self.e.layers(&self.input());
        let mut out = [Vec::with_capacity(4), Vec::with_capacity(4)];
        let Some(first) = l.first() else { return out };
        // an eye, and maybe its tail (it flows into the eye: k > 0)
        let mut parts = [Vec::with_capacity(2), Vec::with_capacity(2)];
        let mut n = 0usize;
        for (k, q) in first.p.iter().enumerate() {
            if k > 0 && q.k == 0.0 {
                n += 1;
            }
            parts[n.min(1)].push(*q);
        }
        for (n, parts) in parts.iter().enumerate() {
            if !parts.is_empty() {
                self.eye(n, parts, &mut out[n]);
            }
        }
        // close enough they are one drop
        if let (Some(l), Some(r)) = (out[0].first().map(|l| l.p[0]), out[1].first().map(|l| l.p[0])) {
            let gap = (r.c.0 - l.c.0).hypot(r.c.1 - l.c.1) - l.b.0 - r.b.0;
            let near = 0.4 * self.body[5].x;
            // (or thinking, where one swallows the other for a moment)
            if self.orbit.x > 0.9 && self.spin > 0 && gap < 5.0 {
                out[0][0].p.push(Piece { k: (5.0 - gap).min(9.0), ..r });
            } else if self.moves && self.orbit.x < 0.05 && self.pose.orbit < 0.05 && self.sigil.on[1].x < 0.05 && gap < near && self.acting() != Mood::Idle {
                out[0][0].p.push(Piece { k: (near - gap).min(near * 1.6) * 1.5, ..r });
            }
        }
        out
    }

    fn eye(&self, n: usize, parts: &[Piece], out: &mut Vec<Layer>) {
        let side = if n == 0 { -1.0 } else { 1.0 };
        let ((mx, my), eye, ax) = self.face();
        let (mut hold, pose) = (Look::from(self.hold.map(|s| s.x)), &self.pose);
        let cross = self.ear.glare.x * self.hear.x.clamp(0.0, 1.0);
        if cross > 0.0 {
            hold.up[n] += 0.42 * cross;
            hold.slant[n] += 15.0 * cross;
        }
        let f = eye / EW;
        // the small eyes at rest do not swell as much as the large ones
        let big = ((eye - 9.5) / 6.0).clamp(0.0, 1.0);
        let soft = |v: f32| mix(1.0 + (v - 1.0) * 0.55, v, big);
        // it talks with its eyes: round between the syllables, tall with each.
        // It hears with them too: they open
        let (talk, hear) = (self.talk.x.clamp(0.0, 1.0), self.hear.x.clamp(0.0, 1.0));
        let (say, told) = (self.loud(n), hear * self.loud(n));
        let nod = bump(self.nod) * hear;
        let odd = 1.0 - side * hold.odd * 0.5;
        // drawn eyes (hearts, stars) stay what they are
        let drawn = (parts[0].s[0].1 + parts[0].s[1].1).clamp(0.0, 1.0);
        let (tw, th) = if self.style.1 == Talks::Mouths {
            let least = mix(0.13, 0.55, drawn);
            (1.16 - 0.16 * say, least + (1.2 - least) * say)
        } else {
            (1.08 - 0.13 * say, 0.74 + 0.62 * say)
        };
        let (mut hw, mut hh) = (1.0 + 0.2 * told, 1.0 + 0.2 * told);
        let (mut lean, mut quiver, mut gaze, mut lids) = (0.0, 0.0, (0.0, 0.0), 0.0f32);
        let mut white = WHITE;
        match self.style.0 {
            Hears::Drops => {
                let (a, b) = ((self.phase * 27.0 + n as f32 * 1.1).sin(), (self.phase * 41.0 + n as f32 * 2.0).sin());
                (hw, hh) = (1.0 + told * (0.06 + 0.11 * a), 1.0 + told * (0.06 - 0.11 * a));
                quiver = 0.9 * told * b;
            }
            Hears::Blue => {
                let k = 0.62 + 0.38 * told;
                white = [mix(1.0, 0.25 * k, hear), mix(1.0, 0.72 * k, hear), mix(1.0, k, hear), 1.0];
            }
            Hears::Moons => {}
            Hears::Tilt => {
                lean = -self.place.out() * hear * (9.0 + 3.0 * told);
                let k = 1.0 + side * self.place.out() * 0.13;
                (hw, hh) = (k * (1.0 + 0.12 * told), k * (1.0 + 0.12 * told));
            }
            _ => {
                let (a, m) = (&self.ear, self.style.0.manner().map_or(0.0, |m| m.swell));
                lean = a.lean.x * hear;
                // larger on the side that is up
                let k = 1.0 - side * a.lean.x * 0.012;
                let breath = 0.022 * (a.t * 1.9 + 0.35 * n as f32).sin();
                let p = (a.push[n].x * m * 3.2).clamp(-0.3, 0.3);
                (hw, hh) = (k * (1.0 + 0.5 * m * told + 0.7 * p - breath), k * (1.0 + m * told - p + breath));
                hh *= a.open.x.max(0.12);
                gaze = (a.at[0].x * hear, a.at[1].x * hear);
                // one brow up, the other down; a yawn; an eye that is not awake yet
                let brow = a.brow.x * if (a.side > 0.0) == (n == 0) { 1.0 } else { -1.0 };
                (hw, hh) = (hw * (1.0 + 0.05 * brow + 0.12 * a.yawn), hh * (1.0 + 0.16 * brow));
                lids = a.lids.x.max(0.42 * (-brow).max(0.0)).max(0.84 * a.yawn).max(0.94 * a.peep[n].x) * hear;
            }
        }
        let sw = soft(hold.w * odd * pose.s[n].0) * mix(1.0, tw, talk) * mix(1.0, hw, hear);
        let shut = pose.shut[n].max(nod * 0.86).max(lids).clamp(0.0, 1.0);
        // an eye with something in it is a disc: lids shut it, it is not pressed flat
        let disc = smooth(self.sigil.on[n].x);
        let was_shut = shut.max(1.0 - parts[0].b.1 / (1.38 * parts[0].b.0).max(0.01)).clamp(0.0, 1.0);
        let shut = shut * (1.0 - disc);
        let j = self.jolt.x.clamp(-1.0, 1.0);

        let sh = soft(hold.h * odd * pose.s[n].1) * mix(1.0, th, talk) * mix(1.0, hh, hear) * (1.0 - 0.9 * shut);
        let (sw, sh) = (sw * (1.0 + 0.2 * j), sh * (1.0 - 0.2 * j));
        // round the face's middle: thinking, or for joy
        let (o, turn, r, d, spin) = if self.orbit.x >= pose.orbit {
            (self.orbit.x.clamp(0.0, 1.0), self.turn, 10.6, 4.7, self.spin)
        } else {
            (pose.orbit.clamp(0.0, 1.0), pose.turn, eye * 0.74, eye * 0.33, 0)
        };
        let (px, py, pk) = drops(spin, turn, side);
        let d = d * pk;
        let q0 = parts[0];
        let a = (hold.tilt + pose.tilt + lean).to_radians() * (1.0 - o);
        let (sn, cs) = a.sin_cos();
        // (wide eyes need more room between them)
        let ax = ax * (1.0 + 0.4 * (sw - 1.0).max(0.0));
        let ox = side * ax + (q0.c.0 - RUN / 2.0 - side * EYE_X) * f + (hold.x + pose.d[n].0 + gaze.0) * eye;
        let mut oy = (q0.c.1 - EYE_Y) * f + (hold.y + pose.d[n].1 + 0.1 * nod - 0.17 * talk * say + gaze.1) * eye;
        if self.hop.x > 0.0 {
            oy += self.hop.x * eye * 0.24 * (self.phase * 6.2 + if n == 0 { 0.0 } else { 1.9 }).sin();
        }
        let mut c = (mx + ox * cs - oy * sn, my + ox * sn + oy * cs);
        // the eye's half size, a drawn shape's or the plain one's
        let m = (q0.s[0].1 + q0.s[1].1).clamp(0.0, 1.0);
        let half = (mix(q0.b.0, q0.g.0, m) * f * sw, mix(q0.b.1, q0.g.1, m) * f * sh);
        let burst = pose.burst.clamp(0.0, 1.0) * (1.0 - disc);
        let half = (half.0 * (1.0 - 0.52 * burst), half.1 * (1.0 - 0.6 * burst));
        let round = (eye * 0.84).min(19.0 * self.place.size) * (1.0 + 0.06 * talk * say + 0.05 * told);
        let half = (mix(half.0, round * pose.s[n].0.clamp(0.8, 1.15) * (1.0 + 0.08 * j), disc), mix(half.1, round * pose.s[n].1.clamp(0.8, 1.15) * (1.0 - 0.08 * j), disc));
        // never over the edge of the body
        let (bx, by, bw, bh) = {
            let b = self.body();
            let (l, r) = ((b.c.0 - b.b.0 + 2.5).max(2.5), (b.c.0 + b.b.0 - 2.5).min(self.place.w - 2.5));
            let away = self.hide.x.max(0.0) * b.b.0 * 2.0;
            let (l, r) = ((l - away).max(b.c.0 - b.b.0 + 2.5), (r + away).min(b.c.0 + b.b.0 - 2.5));
            // (carried beyond the edge of the screen: only the body counts)
            let (l, r) = if r - l > 24.0 { (l, r) } else { (b.c.0 - b.b.0 + 2.5, b.c.0 + b.b.0 - 2.5) };
            ((l + r) / 2.0, b.c.1, (r - l) / 2.0, b.b.1 - 2.5)
        };
        let rot = q0.rot + a;
        let (rs, rc) = (rot.sin().abs(), rot.cos().abs());
        let ext = (half.0 * rc + half.1 * rs, half.0 * rs + half.1 * rc);
        c.0 = c.0.clamp(bx - (bw - ext.0).max(0.0), bx + (bw - ext.0).max(0.0));
        c.1 = c.1.clamp(by - (bh - ext.1).max(0.0), by + (bh - ext.1).max(0.0));
        if o > 0.0 {
            c = (mix(c.0, mx + r * px, o), mix(c.1, my + r * py, o));
        }
        let mut skin = Vec::with_capacity(parts.len() + 2);
        for q in parts {
            let mut p = *q;
            p.c = (c.0 + (q.c.0 - q0.c.0) * f * sw, c.1 + (q.c.1 - q0.c.1) * f * sh);
            p.b = (q.b.0 * f * sw, q.b.1 * f * sh);
            // all round: a pill, not a box
            p.r = p.b.0.min(p.b.1);
            p.g = (q.g.0 * f * sw, q.g.1 * f * sh);
            p.k = q.k * f;
            p.wave = q.wave * f + quiver + 1.5 * j * (1.0 - disc);
            p.rot = q.rot + a;
            if skin.is_empty() && burst > 0.0 {
                p.b = (p.b.0 * (1.0 - 0.52 * burst), p.b.1 * (1.0 - 0.6 * burst));
                p.g = (p.g.0 * (1.0 - 0.52 * burst), p.g.1 * (1.0 - 0.6 * burst));
                p.r = p.b.0.min(p.b.1);
            }
            if disc > 0.0 {
                p.b = (mix(p.b.0, half.0, disc), mix(p.b.1, half.1, disc));
                p.r = p.b.0.min(p.b.1);
                p.s = p.s.map(|s| (s.0, s.1 * (1.0 - disc)));
                p.wave *= 1.0 - disc;
            }
            if o > 0.0 {
                let d = d * if spin == 0 { 1.0 + 0.1 * side * turn.sin() } else { 1.0 };
                p.b = (mix(p.b.0, d, o), mix(p.b.1, d, o));
                p.r = mix(p.r, d, o);
                p.rot *= 1.0 - o;
                p.s = p.s.map(|s| (s.0, s.1 * (1.0 - o)));
                p.wave *= 1.0 - o;
            }
            skin.push(p);
        }
        // the liquid: a tail where it comes from, what runs down, what flies off
        let least = half.0.min(half.1);
        if self.moves && o < 0.05 && disc < 0.5 && drawn < 0.5 && self.acting() != Mood::Idle {
            let g = self.goes(n);
            let (dx, dy) = ((self.lag[n][0].x - g.0) * eye, (self.lag[n][1].x - g.1) * eye);
            let far = dx.hypot(dy);
            if far > 0.06 * eye && shut < 0.6 {
                let r = least * (0.8 - 0.35 * (far / eye).min(1.0));
                let (dx, dy) = (dx * 1.25, dy * 1.25);
                let c = ((c.0 + dx).clamp(bx - bw + r, bx + bw - r), (c.1 + dy).clamp(by - bh + r, by + bh - r));
                skin.push(Piece { c, b: (r, r), r, k: eye * 0.5, ..Default::default() });
            }
        }
        let t = self.age;
        if pose.melt > 0.02 && o < 0.05 && disc < 0.5 {
            for (k, (x, late)) in [(-0.55f32, 0.0f32), (0.1, 0.22), (0.62, 0.1)].into_iter().enumerate() {
                let run = smooth((pose.melt - late) / (1.0 - late)) * (0.8 + 0.2 * (t * 2.1 + k as f32 * 1.7 + n as f32).sin());
                let r = eye * (0.13 + 0.05 * (k % 2) as f32) * run.max(0.05);
                let y = (c.1 + half.1 + eye * 0.42 * run - r * 0.4).min(by + bh - r);
                skin.push(Piece { c: (c.0 + x * half.0, y), b: (r, r * (1.0 + 0.7 * run)), r, k: eye * 0.42, ..Default::default() });
            }
        }
        if burst > 0.02 {
            for k in 0..6 {
                let u = k as f32 / 6.0 * TAU + 0.5 + n as f32 * 0.4 + 0.25 * t;
                let away = eye * (0.62 + 0.34 * ((k * 5 + n * 3) % 4) as f32 / 3.0) * burst;
                let r = eye * (0.1 + 0.05 * ((k * 7 + n) % 3) as f32) * (0.4 + 0.6 * burst);
                let (y, x) = u.sin_cos();
                let at = ((c.0 + x * away * 1.15).clamp(bx - bw + r, bx + bw - r), (c.1 + y * away).clamp(by - bh + r, by + bh - r));
                skin.push(Piece { c: at, b: (r, r), r, k: eye * 0.34, ..Default::default() });
            }
        }
        let split = if self.style.1 == Talks::Bars { talk * (1.0 - o) * (1.0 - drawn) } else { 0.0 };
        if split > 0.02 {
            // three bars where the eye was; they part as it begins to talk
            let e = skin[0];
            let w = mix(e.b.0, eye * 0.155, smooth(split));
            let (sn, cs) = e.rot.sin_cos();
            skin.clear();
            for k in [-1.0, 0.0, 1.0] {
                let t = self.phase * 15.0 + k * 2.1 + n as f32 * 1.4;
                let l = say * (0.58 + 0.42 * t.sin()) * if k == 0.0 { 1.15 } else { 0.9 };
                let h = mix(e.b.1, (w + eye * 0.86 * l).min(eye), smooth(split));
                let x = k * eye * 0.5 * smooth(split);
                skin.push(Piece { c: (c.0 + x * cs, c.1 + x * sn), b: (w, h), r: w.min(h), k: if k > -1.0 { 9.0 * (1.0 - split) } else { 0.0 }, ..e });
            }
        }
        let iris = self.sigil.iris();
        for k in 0..3 {
            white[k] = mix(white[k] * self.tint[k].x.clamp(0.0, 1.0), iris[k], disc);
        }
        out.push(Layer { col: white, p: skin });
        if disc > 0.02 {
            self.sigil.layers(n, c, half.0.min(half.1), a, out);
        }
        if o > 0.6 || split > 0.3 {
            return;
        }
        let (bw, bh) = half;
        // from the eye's own frame to the screen
        let (sn, cs) = rot.sin_cos();
        let at = |x: f32, y: f32| (c.0 + x * cs - y * sn, c.1 + x * sn + y * cs);
        if self.mark.0 == Mark::Swear {
            self.swear(n, c, half, rot, out);
        }
        let lids = was_shut * disc;
        let up = (hold.up[n] + pose.lid[n]).max(0.0);
        // (an eye that is shut or in pieces needs none; something of it is
        // always seen)
        let free = (1.0 - 1.5 * shut).max(0.0) * (1.0 - 1.6 * burst).max(0.0);
        let (up, low) = (up * free, hold.low[n].max(0.0) * free);
        let k = (0.8 / (up + low).max(0.8)).min(1.0);
        let (up, low) = (up * k, low * k);
        let (up, low) = (up + (0.74 - up).max(0.0) * lids, low + (0.46 - low).max(0.0) * lids);
        if up > 0.004 || low > 0.004 {
            // black beside the eye too: where a lid meets the eye's side the
            // corner becomes round (they flow into each other)
            let (s, k) = (bw * 0.5, bw * mix(1.35 * ((1.0 - up - low) / 0.42).clamp(0.1, 1.0), 0.02, disc));
            let mut p = Vec::with_capacity(4);
            for x in [-1.0, 1.0].into_iter().filter(|_| disc < 0.5) {
                p.push(Piece { c: at(x * (bw + s + 0.12), 0.0), b: (s, bh + 1.0), r: 0.0, rot, ..Default::default() });
            }
            if up > 0.004 {
                let t = (-side * hold.slant[n]).to_radians();
                let (ts, tc) = t.sin_cos();
                let over = bw * (ts / tc).abs();
                let y = -bh + 2.0 * bh * up - (1.0 - (up / 0.06).min(1.0)) * over;
                // (a disc is large: no more black than it needs, or it lies on
                // the body's edge)
                let hh = mix(bh * up + over + 2.0, (bh + y * tc).max(0.0) / 2.0 + 0.5, disc);
                let w = mix(bw * 1.35 + 2.0, bw + (y * ts).abs() + 0.5, disc);
                p.push(Piece { c: at(hh * ts, y - hh * tc), b: (w, hh), r: 0.5, rot: rot + t, k, ..Default::default() });
            }
            if low > 0.004 {
                let r = 1.75 * bw;
                let hh = mix(r, bh * low + 0.5, disc);
                p.push(Piece { c: at(0.0, bh - 2.0 * bh * low + hh), b: (mix(r, bw + 0.5, disc), hh), r: mix(r, 0.5, disc).min(hh), rot: rot * disc, k, ..Default::default() });
            }
            out.push(Layer { col: BLACK, p });
        }
    }

    /// What may not be said runs through the eyes, black: it is seen only
    /// where they are
    fn swear(&self, n: usize, c: (f32, f32), half: (f32, f32), rot: f32, out: &mut Vec<Layer>) {
        let on = self.mark.1.x.clamp(0.0, 1.0);
        let (sn, cs) = rot.sin_cos();
        let g = (half.1 * 1.25).min(half.0 * 0.9) * on;
        let (step, many) = (g * 1.12, 6);
        let run = self.mark.2 * 2.6 + n as f32 * 2.0;
        for k in -1..=1 {
            let at = run.floor() + k as f32;
            let x = (k as f32 + 0.5 - run.fract()) * step;
            if x.abs() > half.0 + g * 0.2 {
                continue;
            }
            let y = 0.06 * g * (at * 2.3).sin();
            let to = |dx: f32, dy: f32| (c.0 + (x + dx) * cs - (y + dy) * sn, c.1 + (x + dx) * sn + (y + dy) * cs);
            let drawn = |cell: u8, s: f32| vec![Piece { c: to(0.0, 0.0), b: (g * s * 0.5, g * s * 0.5), s: [(cell, 1.0), (0, 0.0)], g: (g * s, g * s), rot, ..Default::default() }];
            let bar = |dx: f32, dy: f32, l: f32, w: f32, turn: f32| Piece { c: to(dx * g, dy * g), b: (w * g, l * g), r: w * g, rot: rot + turn, ..Default::default() };
            let p = match (at as i64).rem_euclid(many) {
                // # @ ! % * x
                0 => vec![bar(-0.13, 0.0, 0.36, 0.05, 0.18), bar(0.13, 0.0, 0.36, 0.05, 0.18), bar(0.0, -0.13, 0.34, 0.05, PI / 2.0), bar(0.0, 0.13, 0.34, 0.05, PI / 2.0)],
                1 => drawn(8, 0.46),
                2 => drawn(42, 0.5),
                3 => vec![bar(0.0, 0.0, 0.36, 0.045, 0.6), bar(-0.2, -0.17, 0.1, 0.1, 0.0), bar(0.2, 0.17, 0.1, 0.1, 0.0)],
                4 => drawn(5, 0.44),
                _ => drawn(4, 0.4),
            };
            out.push(Layer { col: BLACK, p });
        }
    }

    /// The things beside the eyes
    fn marks(&self, out: &mut Vec<Layer>) {
        let (m, on, t) = (self.mark.0, self.mark.1.x.max(0.0), self.mark.2);
        if m == Mark::No || on < 0.02 {
            return;
        }
        let ((mx, my), eye, ax) = self.face();
        let half = eye * 0.5;
        let drawn = |x: f32, y: f32, cell: u8, g: f32, rot: f32| Piece { c: (mx + x, my + y), b: (g * 0.5, g * 0.5), r: g * 0.5, s: [(cell, 1.0), (0, 0.0)], g: (g, g), rot, ..Default::default() };
        let ball = |x: f32, y: f32, w: f32, h: f32| Piece { c: (mx + x, my + y), b: (w, h), r: w.min(h), ..Default::default() };
        const DROP: u8 = 13;
        const HEART: u8 = 3;
        const STAR: u8 = 15;
        const NOTE: u8 = 28;
        const ASK: u8 = 41;
        const BANG: u8 = 42;
        const ZED: u8 = 43;
        // towards the middle of the screen, where nobody's thumb is
        let s = -self.place.out();
        let mut p = Vec::with_capacity(6);
        let col = match m {
            Mark::No | Mark::Swear => return,
            Mark::Boil => {
                for k in 0..6 {
                    let u = (t / 0.95 + k as f32 / 6.0) % 1.0;
                    let side = if k % 2 == 0 { -1.0 } else { 1.0 };
                    let r = (1.4 + (k % 3) as f32 * 0.8) * smooth(u / 0.25) * (1.0 - smooth((u - 0.8) / 0.2));
                    let x = side * ax + half * 0.8 * ((k * 5 % 7) as f32 / 3.0 - 1.0) + 1.4 * (u * 9.0 + k as f32).sin();
                    p.push(ball(x, -half * 0.8 - 17.0 * u, (r * on).max(0.01), (r * on).max(0.01)));
                }
                [1.0, 0.5, 0.16, 1.0]
            }
            Mark::Soul => {
                // out of the left eye, up and to and fro, and back
                let u = 0.5 - 0.5 * (t * 1.5).cos();
                let (x, y) = (3.0 * (t * 3.1).sin(), 2.0 - 25.0 * u);
                let r = 6.5 * smooth(u / 0.3) * on;
                p.push(ball(x, y, r.max(0.01), (r * 1.15).max(0.01)));
                for (k, q) in [(1, 0.7f32), (2, 0.45), (3, 0.25)] {
                    let f = k as f32;
                    p.push(Piece { k: 5.0, ..ball(x * (1.0 - 0.3 * f) + 1.8 * (t * 4.0 - f).sin(), y + 6.0 * f * u, (r * q).max(0.01), (r * q).max(0.01)) });
                }
                [0.75, 0.86, 1.0, 0.85]
            }
            Mark::Vein => {
                for side in [-1.0f32, 1.0] {
                    for (k, a) in [(-0.5f32, 7.0f32), (0.05, 9.0), (0.55, 6.5)] {
                        let l = a * on * (0.9 + 0.1 * (t * 5.0 + k * 4.0).sin());
                        let (y, x) = (k * 0.8).sin_cos();
                        let from = (eye * 0.84).min(19.0) + 1.0;
                        p.push(Piece { rot: side * k * 0.8, b: ((l * 0.5).max(0.01), 1.0 * on.max(0.01)), r: on.max(0.01), ..ball(side * (ax + (from + l * 0.5) * x), (from + l * 0.5) * y, (l * 0.5).max(0.01), 0.01) });
                    }
                }
                [0.78, 0.77, 0.92, 0.9]
            }
            Mark::Fly => {
                // where both eyes look; it is not there after they clapped
                let k = self.age % 6.4;
                let live = smooth(k / 0.2) * (1.0 - smooth((k - 4.34) / 0.1));
                let d = self.pose.d;
                let (x, y) = ((d[0].0 + d[1].0) / 2.0 / 0.46 * 47.0 + 1.5 * (t * 23.0).sin(), (d[0].1 + d[1].1) / 2.0 / 0.36 * 29.0 + 1.5 * (t * 31.0).cos());
                let r = (2.1 * on * live).max(0.01);
                let wing = r * (0.75 + 0.35 * (t * 60.0).sin());
                p.push(ball(x, y, r, r));
                p.push(Piece { rot: 0.6, ..ball(x - 1.7 * live, y - 1.9 * live, wing * 1.2, wing * 0.6) });
                p.push(Piece { rot: -0.6, ..ball(x + 1.7 * live, y - 1.9 * live, wing * 1.2, wing * 0.6) });
                GREY
            }
            Mark::Tear => {
                let (n, u) = ((t / 1.35) as i32, t / 1.35 % 1.0);
                let side = if n % 2 == 0 { -1.0 } else { 1.0 };
                let g = 4.4 * smooth(u / 0.22) * (1.0 - smooth((u - 0.8) / 0.2));
                let fall = ((u - 0.2) / 0.8).max(0.0).powi(2);
                p.push(drawn(side * (ax + half + 3.0), 9.0 + 26.0 * fall, DROP, g * on, 0.0));
                BLUE
            }
            Mark::Stream => {
                for side in [-1.0, 1.0] {
                    for k in 0..2 {
                        let u = (t / 0.85 + k as f32 * 0.5 + if side > 0.0 { 0.23 } else { 0.0 }) % 1.0;
                        let g = 4.2 * smooth(u / 0.2) * (1.0 - smooth((u - 0.8) / 0.2));
                        p.push(drawn(side * (ax + half + 3.0 + 3.0 * u), 6.0 + 30.0 * u * u, DROP, g * on, 0.0));
                    }
                }
                BLUE
            }
            Mark::Sweat => {
                let u = t / 2.3 % 1.0;
                let g = 5.2 * smooth(u / 0.18) * (1.0 - smooth((u - 0.82) / 0.18));
                p.push(drawn(s * (ax + half + 11.0), -13.0 + 13.0 * smooth(u), DROP, g * on, 0.0));
                BLUE
            }
            Mark::Zzz => {
                for k in 0..3 {
                    let u = (t / 3.0 + k as f32 / 3.0) % 1.0;
                    let g = (2.6 + 3.6 * u) * smooth(u / 0.15) * (1.0 - smooth((u - 0.82) / 0.18));
                    p.push(drawn(s * (ax + half + 5.0 + 13.0 * u + 1.5 * (u * 9.0).sin()), 8.0 - 28.0 * u, ZED, g * on, 0.16 * (u * 7.0).sin()));
                }
                GREY
            }
            Mark::Bang | Mark::Ask => {
                let (cell, w) = if m == Mark::Bang { (BANG, 0.10 * (-1.6 * t).exp() * (t * 26.0).sin()) } else { (ASK, 0.14 * (t * 2.3).sin()) };
                let y = if m == Mark::Ask { 1.4 * (t * 2.9).sin() } else { -2.5 * (-4.0 * t).exp() * (t * 15.0).cos() };
                p.push(drawn(s * (ax + half + 14.0), -1.0 + y, cell, 10.5 * on, w));
                WHITE
            }
            Mark::Spark => {
                for (k, (x, y, g)) in [(-14.0, -13.0, 5.6), (13.0, -16.0, 4.4), (15.0, 9.0, 5.4), (-12.0, 14.0, 4.0)].into_iter().enumerate() {
                    let u = (t / 1.7 + k as f32 * 0.29) % 1.0;
                    let x = x + (ax + half) * f32::signum(x);
                    p.push(drawn(x, y, STAR, (g * bump(u / 0.72) * on).max(0.01), 0.5 * u));
                }
                GOLD
            }
            Mark::Heart | Mark::Note => {
                let cell = if m == Mark::Heart { HEART } else { NOTE };
                for (k, side) in [(0, -1.0), (1, 1.0), (2, -1.0), (3, 1.0)] {
                    let u = (t / 2.1 + k as f32 * 0.25) % 1.0;
                    let g = 5.0 * smooth(u / 0.2) * (1.0 - smooth((u - 0.76) / 0.24));
                    let sway = 2.2 * (u * TAU + k as f32).sin();
                    p.push(drawn(side * (ax + half + 11.0) + sway, 19.0 - 38.0 * u, cell, g * on, 0.22 * (u * TAU + k as f32).cos()));
                }
                if m == Mark::Heart { PINK } else { WHITE }
            }
            Mark::Steam => {
                for (k, side) in [(0, -1.0), (1, 1.0), (2, -1.0), (3, 1.0)] {
                    let u = (t / 1.05 + if k > 1 { 0.5 } else { 0.0 }) % 1.0;
                    let r = (1.5 + 3.6 * u) * (1.0 - smooth((u - 0.55) / 0.45)) * smooth(u / 0.1);
                    p.push(ball(side * (ax + half + 2.0 + 15.0 * u), -10.0 - 10.0 * u.sqrt(), (r * on).max(0.01), (r * on).max(0.01)));
                }
                GREY
            }
            Mark::Blush => {
                for side in [-1.0, 1.0] {
                    p.push(ball(side * (ax + half + 7.5), 14.0, 5.6 * on, 3.4 * on));
                }
                [PINK[0], PINK[1], PINK[2], 0.82]
            }
            Mark::Dots => {
                let u = t / 1.9 % 1.0;
                for k in 0..3 {
                    let r = 2.0 * smooth((u - 0.08 - 0.2 * k as f32) / 0.09) * (1.0 - smooth((u - 0.9) / 0.1));
                    p.push(ball(s * (ax + half + 7.0) + s.signum() * (if s > 0.0 { k } else { 2 - k }) as f32 * 7.0, -12.0, (r * on).max(0.01), (r * on).max(0.01)));
                }
                GREY
            }
        };
        out.push(Layer { col, p });
    }

    /// The pieces of this frame
    pub fn layers(&self) -> Vec<Layer> {
        let mut out = Vec::with_capacity(12);
        // All of it in the colour of its edge, and the black on it, a line's
        // width smaller: so the edge is right where one flows into another too
        let mut all = vec![self.body()];
        all.extend(self.thread());
        all.extend(self.bubble().map(|b| b.0));
        let ink = all.iter().map(|p| Piece { b: ((p.b.0 - RIM_W).max(0.01), (p.b.1 - RIM_W).max(0.01)), r: (p.r - RIM_W).max(0.0), ..*p }).collect();
        out.push(Layer { col: [RIM, RIM, RIM, 1.0], p: all });
        out.push(Layer { col: BLACK, p: ink });
        let [l, r] = self.eyes();
        out.extend(l);
        out.extend(r);
        self.marks(&mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rest(i: &mut Island, dt: f32) -> usize {
        for n in 0..2400 {
            if !i.step(dt) {
                return n;
            }
        }
        panic!("never at rest: {:?}", i.mood);
    }

    /// a piece's half size as it is turned
    fn half(q: &Piece) -> (f32, f32) {
        let g = (q.s[0].1 + q.s[1].1).min(1.0);
        let (w, h) = (mix(q.b.0, q.g.0, g), mix(q.b.1, q.g.1, g));
        let (s, c) = (q.rot.sin().abs(), q.rot.cos().abs());
        // (what is round does not grow when it turns)
        if (w - h).abs() < 0.2 { (w, h) } else { (w * c + h * s, w * s + h * c) }
    }

    /// the white of the eyes is on the body, and on the screen
    fn clear(i: &Island, what: &str) {
        let b = i.body();
        for l in i.eyes() {
            let q = &l[0].p[0];
            let (w, h) = half(q);
            assert!(q.c.0 - w >= b.c.0 - b.b.0 && q.c.0 + w <= b.c.0 + b.b.0, "{what}: out at the side");
            assert!(q.c.1 - h >= b.c.1 - b.b.1 && q.c.1 + h <= b.c.1 + b.b.1, "{what}: out above or below");
            assert!(q.c.0 - w >= 0.0 && q.c.0 + w <= i.place.w, "{what}: off the screen");
        }
    }

    /// The live layer is never cut where something is drawn, and leaves the
    /// touches beside the head to other apps
    #[test]
    fn only_what_is_drawn() {
        let px = 3.0;
        for (right, y) in [(true, 460.0), (false, 90.0), (true, 760.0)] {
            let mut i = Island::new(Place { right, y, px, ..Default::default() });
            let (l, t, w, h) = Island::stage(&i.place);
            let size = ((w * px) as i32, (h * px) as i32);
            let at = |b: (f32, f32, f32, f32)| [((b.0 - l) * px).floor() as i32, ((b.1 - t) * px).floor() as i32, ((b.2 - l) * px).ceil() as i32, ((b.3 - t) * px).ceil() as i32];
            let (mut now, mut sent) = ([0, 0, size.0, size.1], 0);
            for (m, words, secs) in [
                (Mood::Listen, None, 3.0),
                (Mood::Think, None, 1.0),
                (Mood::Speak, Some((180.0, 40.0)), 3.0),
                // (another sentence while the bubble still opens)
                (Mood::Speak, Some((90.0, 20.0)), 0.1),
                (Mood::Speak, Some((210.0, 60.0)), 2.0),
                (Mood::Listen, None, 2.0),
                (Mood::Idle, None, 2.0),
            ] {
                i.set(m);
                i.words = words;
                let steps = (secs * 120.0) as i32;
                for n in 0..steps {
                    i.voice(if n / 20 % 2 == 0 { 0.9 } else { 0.1 });
                    i.step(1.0 / 120.0);
                    let c = clip(now, at(i.extent()), i.calm(), 9, size);
                    sent += (c != now) as i32;
                    now = c;
                    for q in &i.layers()[0].p {
                        let d = at((q.c.0 - q.b.0, q.c.1 - q.b.1, q.c.0 + q.b.0, q.c.1 + q.b.1));
                        let (dx, dy) = (|v: i32| v.clamp(0, size.0), |v: i32| v.clamp(0, size.1));
                        assert!(now[0] <= dx(d[0]) && now[1] <= dy(d[1]) && now[2] >= dx(d[2]) && now[3] >= dy(d[3]), "{m:?} at {n}: {d:?} is cut by {now:?}");
                    }
                }
                if secs >= 1.0 {
                    let t = at(i.target());
                    let far = [t[0] - now[0], t[1] - now[1], now[2] - t[2], now[3] - t[3]];
                    assert!(far.iter().all(|f| *f <= 4 * 9 + 3), "{m:?}: {far:?} more than its place");
                }
            }
            assert!(sent < 120, "{sent} changes");
        }
    }

    #[test]
    fn every_mood_comes_to_rest() {
        for right in [true, false] {
            for (m, s) in [Mood::Idle, Mood::Listen, Mood::Speak, Mood::Error].into_iter().flat_map(|m| (1..=4).map(move |s| (m, s as f32))) {
                let mut i = Island::new(Place { right, ..Default::default() });
                i.style = style(s, s);
                i.set(m);
                // (it bows as long as it is sorry)
                i.moves = m != Mood::Error;
                assert!(rest(&mut i, 1.0 / 120.0) < 400, "{m:?} takes too long");
                clear(&i, &format!("{m:?}"));
            }
        }
    }

    #[test]
    fn all_feelings_stay_on_the_face() {
        for (n, f) in FEELS.iter().enumerate() {
            for m in [Mood::Idle, Mood::Speak] {
                let mut i = Island::new(Place::default());
                i.set(m);
                for _ in 0..60 {
                    i.step(1.0 / 60.0);
                }
                i.feel = n;
                for k in 0..200 {
                    // (silent, then louder and louder, each way to talk)
                    i.style = style(1.0, 1.0 + (n % 3 + (n % 3 > 0) as usize) as f32);
                    i.voice(((k as f32 - 60.0) / 100.0).max(0.0) * (k as f32 * 0.5).sin().abs());
                    i.step(1.0 / 60.0);
                    clear(&i, &format!("{m:?} {} after {k} frames", f.name));
                }
            }
        }
    }

    /// what appears beside the eyes is on the body and not on the eyes
    #[test]
    fn marks_have_room() {
        for right in [true, false] {
            for (n, f) in FEELS.iter().enumerate().filter(|f| f.1.mark != Mark::No) {
                let mut i = Island::new(Place { right, ..Default::default() });
                i.set(Mood::Speak);
                i.feel = n;
                for k in 0..260 {
                    i.step(1.0 / 60.0);
                    let mut l = Vec::new();
                    i.marks(&mut l);
                    let b = i.body();
                    for q in l.iter().flat_map(|l| &l.p).filter(|_| k > 60) {
                        let (w, h) = half(q);
                        let d = (q.c.0 - b.c.0).abs() + w - b.b.0;
                        assert!(d <= 0.0 && (q.c.1 - b.c.1).abs() + h <= b.b.1 + 0.5, "{}: {:?} is out, {d}", f.name, f.mark);
                    }
                }
            }
        }
    }

    #[test]
    fn thinking_never_stops_and_comes_home() {
        for spin in 0..luck::SPINS {
            let mut i = Island::new(Place::default());
            i.spin = spin;
            i.set(Mood::Think);
            for _ in 0..480 {
                assert!(i.step(1.0 / 120.0));
                clear(&i, &format!("thinking {spin}"));
            }
            i.set(Mood::Idle);
            rest(&mut i, 1.0 / 120.0);
            clear(&i, "back");
        }
    }

    /// today's eyes: on the face, and still at rest; one that lurks is half away
    #[test]
    fn days_and_lurking() {
        for d in luck::DAYS {
            for m in [Mood::Idle, Mood::Listen, Mood::Speak, Mood::Show] {
                let mut i = Island::new(Place::default());
                i.dress(d);
                i.set(m);
                for _ in 0..90 {
                    i.voice(0.8);
                    i.step(1.0 / 60.0);
                    clear(&i, d.vi);
                }
                i.set(Mood::Idle);
                rest(&mut i, 1.0 / 120.0);
                assert!((0..3).all(|k| (i.eyes()[0][0].col[k] - d.tint[k]).abs() < 0.02), "{}", d.vi);
            }
        }
        for right in [true, false] {
            let mut i = Island::new(Place { right, ..Default::default() });
            i.feel = i.lurking;
            i.set(Mood::Show);
            for k in 0..400 {
                i.step(1.0 / 60.0);
                if (90..150).contains(&k) {
                    // one eye is seen, whole
                    let (b, near) = (i.body(), usize::from(!right));
                    let q = i.eyes()[near][0].p[0];
                    assert!(q.c.0 - half(&q).0 > 0.0 && q.c.0 + half(&q).0 < i.place.w, "nothing peeks out");
                    assert!(if right { b.c.0 + b.b.0 > i.place.w + 30.0 } else { b.c.0 - b.b.0 < -30.0 }, "it does not hide");
                }
            }
        }
    }

    #[test]
    fn at_rest_nothing_is_drawn() {
        let mut i = Island::new(Place::default());
        rest(&mut i, 1.0 / 120.0);
        i.blink();
        let n = rest(&mut i, 1.0 / 120.0);
        assert!(n > 10 && n < 200, "a blink took {n} frames");
        assert!(!i.step(1.0 / 120.0));
    }

    /// the body and the bubble stay on the screen wherever it lives
    #[test]
    fn it_fits_everywhere() {
        for right in [true, false] {
            for y in [0.0, 60.0, 300.0, 700.0, 900.0] {
                let mut i = Island::new(Place { right, y, ..Default::default() });
                for m in [Mood::Listen, Mood::Think, Mood::Speak, Mood::Show, Mood::Error, Mood::Connect] {
                    i.set(m);
                    i.words = Some((Island::room(&i.place), 76.0));
                    for _ in 0..240 {
                        i.step(1.0 / 120.0);
                    }
                    let (b, w) = (i.body(), i.bubble().unwrap().0);
                    for q in [&b, &w] {
                        assert!(q.c.0 - q.b.0 >= 0.0 && q.c.0 + q.b.0 <= i.place.w, "{m:?} at {y}: off the side");
                        assert!(q.c.1 - q.b.1 >= i.place.top && q.c.1 + q.b.1 <= i.place.bottom, "{m:?} at {y}: under a bar");
                    }
                    assert!((b.c.0 - w.c.0).abs() >= b.b.0 + w.b.0 + 3.0, "{m:?}: the bubble is on the face");
                    let (x, y, a) = i.text().unwrap();
                    assert!((x, y) == w.c && a > 0.99, "{m:?}: the words are not in the bubble: {a}");
                    let t = i.target();
                    assert!(t.0 >= 0.0 && t.2 <= i.place.w && t.0 <= w.c.0 - w.b.0 + 0.5);
                }
            }
        }
    }

    #[test]
    fn carried_and_thrown() {
        for talk in [false, true] {
            let mut i = Island::new(Place::default());
            i.held = true;
            i.step(0.01);
            if talk {
                i.set(Mood::Speak);
                i.words = Some((150.0, 38.0));
            }
            // from the edge to the middle, as a finger goes
            for k in 0..=60 {
                i.carry(340.0 - 140.0 * k as f32 / 60.0, 450.0 - 150.0 * k as f32 / 60.0);
                i.step(1.0 / 120.0);
                clear(&i, "under the finger");
                let (m, b) = (i.middle(), i.body());
                assert!(b.b.0 <= Island::HEAD.0 / 2.0 && b.b.1 <= Island::HEAD.1 / 2.0 && b.c.0 == m.0, "more than the head");
            }
            let m = i.middle();
            assert!((m.0 - 200.0).abs() < 16.0 && (m.1 - 300.0).abs() < 16.0, "{m:?} is not under the finger");
            i.held = false;
            // to the left, but not half way yet; a last step no frame has shown
            i.carry(195.0, 302.0);
            i.drop((-900.0, 0.0));
            assert!(i.middle().0 < m.0 - 3.0, "the last step was lost");
            assert!(!i.place.right && i.place.y > 270.0 && i.place.y < 330.0);
            let mut n = 0;
            while i.carried() {
                i.step(1.0 / 120.0);
                n += 1;
                assert!(n < 120, "it flies too long");
            }
            for _ in 0..240 {
                i.step(1.0 / 120.0);
            }
            clear(&i, "at the left edge");
            assert!(i.middle().0 < if talk { 80.0 } else { 20.0 } && i.text().is_some() == talk);
        }
    }

    /// each way to hear: on the face, on the screen, and still when it is over
    #[test]
    fn all_ways_to_hear() {
        for h in 1..=9 {
            for (right, y) in [(true, 460.0), (false, 0.0), (true, 900.0)] {
                let mut i = Island::new(Place { right, y, ..Default::default() });
                i.style = style(h as f32, 1.0);
                // (each way to wake, and what it does meanwhile)
                (i.wakes, i.lively, i.flash) = (h % 5, true, (h, if h % 5 == 4 { 1.2 } else { 0.0 }));
                i.set(Mood::Listen);
                let (mut low, mut high) = (f32::MAX, f32::MIN);
                for k in 0..900 {
                    let t = k as f32 / 60.0;
                    // waits, talks for long, waits
                    let v = if (3.0..11.0).contains(&t) { (t * 13.0).sin().max(0.0) * (0.6 + 0.4 * (t * 1.7).sin()) } else { 0.0 };
                    i.voice(v);
                    i.step(1.0 / 60.0);
                    clear(&i, &format!("hears {h} at {t}"));
                    let b = i.body();
                    assert!(t < 0.6 || b.c.0 - b.b.0 >= 0.0 && b.c.0 + b.b.0 <= i.place.w && b.c.1 - b.b.1 >= i.place.top && b.c.1 + b.b.1 <= i.place.bottom, "hears {h}: off the screen at {t}");
                    if t > 1.0 && t < 3.0 {
                        let e = &i.eyes()[0][0].p[0];
                        (low, high) = (low.min(e.b.1), high.max(e.b.1));
                    }
                }
                assert!(h < 5 || high - low > 0.3, "hears {h}: dead while it waits, {low}..{high}");
                i.set(Mood::Idle);
                rest(&mut i, 1.0 / 120.0);
                clear(&i, "over");
            }
        }
    }

    /// what is drawn for it while it is awake is large enough, always
    #[test]
    fn it_stays_on_its_stage() {
        for (right, y) in [(true, 460.0), (false, 0.0), (true, 900.0)] {
            for (n, f) in FEELS.iter().enumerate() {
                let mut i = Island::new(Place { right, y, ..Default::default() });
                // (it is as wide as the screen)
                let (_, t, _, h) = Island::stage(&i.place);
                i.feel = n;
                for (m, words) in [(Mood::Listen, None), (Mood::Think, Some((90.0, 19.0))), (Mood::Speak, Some((Island::room(&i.place), 76.0))), (Mood::Speak, Some((60.0, 19.0))), (Mood::Idle, None)] {
                    i.set(m);
                    i.words = words;
                    for _ in 0..50 {
                        i.voice(1.0);
                        i.step(1.0 / 60.0);
                        for (q, (_, qh)) in i.layers()[0].p.iter().map(|q| (q, half(q))) {
                            assert!(q.c.1 - qh >= t && q.c.1 + qh <= t + h, "{} {m:?} at {y}: {} .. {} of {t} .. {}", f.name, q.c.1 - qh, q.c.1 + qh, t + h);
                        }
                    }
                }
            }
        }
    }

    /// The new faces as films, raw RGB, 3 s each at 30 a second:
    /// PREVIEW=directory cargo test films -- --ignored
    #[test]
    #[ignore]
    fn films() {
        let dir = std::env::var("PREVIEW").expect("PREVIEW=directory");
        let one = |name: &str, feel: usize, hears: usize, secs: f32| {
            let (s, at) = (3.0, (222.0, 408.0, 138.0, 104.0));
            let (w, h) = ((at.2 * s) as usize, (at.3 * s) as usize);
            let mut i = Island::new(Place::default());
            i.style = style((hears % 10).max(5) as f32, 1.0);
            (i.spin, i.wakes, i.lively) = ((hears / 100) as u8 % 10, (hears / 10 % 10) as u8, hears > 0);
            i.flash = (1, if hears / 10 == 4 { 1.2 } else { 0.0 });
            i.set(if hears >= 1000 { Mood::Think } else if hears > 0 { Mood::Listen } else { Mood::Show });
            let mut out = Vec::new();
            for k in 0..(secs * 30.0) as usize {
                let t = k as f32 / 30.0;
                if t > 0.5 && hears == 0 {
                    i.feel = feel;
                }
                // listening: it waits, hears two sentences, waits
                let say = hears > 0 && ((1.8..4.2).contains(&t) || (5.0..8.2).contains(&t));
                let v = if say { (t * 15.0).sin().max(0.0) * (0.65 + 0.35 * (t * 2.3).sin()) } else { 0.0 };
                for _ in 0..2 {
                    i.voice(v);
                    i.step(1.0 / 60.0);
                }
                let mut layers = i.layers();
                for q in layers.iter_mut().flat_map(|l| l.p.iter_mut()) {
                    q.c = (q.c.0 - at.0, q.c.1 - at.1);
                }
                // over a red wall: the black of the head is seen
                let mut img = vec![[197.0f32, 18.0, 43.0]; w * h];
                let mut inside = vec![0f32; w * h];
                for (n, l) in layers.iter().enumerate() {
                    let mut buf = Vec::new();
                    let ink = [Layer { col: [1.0; 4], p: l.p.clone() }];
                    let (x0, y0, bw, bh) = crate::morph_engine::raster(&ink, s, w, h, &mut buf);
                    for y in 0..bh {
                        for x in 0..bw {
                            let k = (y + y0) * w + x + x0;
                            let mut a = buf[(y * bw + x) * 4] as f32 / 255.0;
                            if n == 0 { inside[k] = a } else { a *= inside[k] }
                            a *= l.col[3];
                            for c in 0..3 {
                                img[k][c] += (l.col[c] * 255.0 - img[k][c]) * a;
                            }
                        }
                    }
                }
                out.extend(img.iter().flatten().map(|v| *v as u8));
            }
            std::fs::write(format!("{dir}/{name}.{w}x{h}.rgb"), out).unwrap();
        };
        let mut jobs: Vec<(String, usize, usize, f32)> = (130..FEELS.len()).map(|n| (FEELS[n].name.to_string(), n, 0, if FEELS[n].name == "awakening" { 12.0 } else if FEELS[n].form > 0 { 4.5 } else { 5.0 })).collect();
        jobs.extend([5, 6, 7, 8, 9, 15, 25, 35, 45].map(|h| (format!("hear-{h}"), 0, h, if h > 9 { 3.0 } else { 10.0 })));
        jobs.extend([1000, 1100, 1200, 1300, 1400].map(|h| (format!("think-{h}"), 0, h, 3.0)));
        if let Ok(only) = std::env::var("ONLY") {
            jobs.retain(|j| only.split(',').any(|o| j.0.starts_with(o)));
        }
        let jobs = std::sync::Mutex::new(jobs);
        std::thread::scope(|s| {
            for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(2).max(1)) {
                s.spawn(|| loop {
                    let Some((name, n, h, secs)) = jobs.lock().unwrap().pop() else { break };
                    one(&name, n, h, secs);
                });
            }
        });
    }

    /// pictures to look at: PREVIEW=directory cargo test pictures -- --ignored
    #[test]
    #[ignore]
    fn pictures() {
        let dir = std::env::var("PREVIEW").expect("PREVIEW=directory");
        let s = 3.0;
        /// a part of the screen as it looks, over a bright or a dark picture
        fn shot(i: &Island, at: (f32, f32, f32, f32), s: f32, dark: bool) -> (usize, usize, Vec<u8>) {
            let (w, h) = ((at.2 * s) as usize, (at.3 * s) as usize);
            let mut img: Vec<u8> = (0..w * h).flat_map(|n| { let y = (n / w) as f32 / h as f32; if dark { [18, 19, 22] } else { [(170.0 + 40.0 * y) as u8, (196.0 + 20.0 * y) as u8, 226] } }).collect();
            let mut layers = i.layers();
            for q in layers.iter_mut().flat_map(|l| l.p.iter_mut()) {
                q.c = (q.c.0 - at.0, q.c.1 - at.1);
            }
            // each layer alone, over the picture; after the first, inside of it
            let mut inside = vec![0f32; w * h];
            for (n, l) in layers.iter().enumerate() {
                let mut buf = Vec::new();
                let one = [Layer { col: [l.col[3], l.col[3], l.col[3], 1.0], p: l.p.clone() }];
                let (x0, y0, bw, bh) = crate::morph_engine::raster(&one, s, w, h, &mut buf);
                for y in 0..bh {
                    for x in 0..bw {
                        let k = (y + y0) * w + x + x0;
                        let mut a = buf[(y * bw + x) * 4] as f32 / 255.0;
                        if n == 0 {
                            inside[k] = a;
                        } else {
                            a *= inside[k];
                        }
                        for c in 0..3 {
                            let q = &mut img[k * 3 + c];
                            *q = (*q as f32 * (1.0 - a) + l.col[c] * 255.0 * a) as u8;
                        }
                    }
                }
            }
            (w, h, img)
        }
        /// many of them in rows
        fn sheet(name: &str, all: &[(usize, usize, Vec<u8>)], cols: usize) {
            let (w, h) = (all[0].0 + 6, all[0].1 + 6);
            let (sw, sh) = (w * cols, h * all.len().div_ceil(cols));
            let mut img = vec![90u8; sw * sh * 3];
            for (n, (pw, ph, p)) in all.iter().enumerate() {
                let (x0, y0) = (n % cols * w, n / cols * h);
                for y in 0..*ph {
                    let to = ((y0 + y) * sw + x0) * 3;
                    img[to..to + pw * 3].copy_from_slice(&p[y * pw * 3..(y + 1) * pw * 3]);
                }
            }
            let mut f = format!("P6 {sw} {sh} 255\n").into_bytes();
            f.extend(img);
            std::fs::write(name, f).unwrap();
        }
        let p = Place::default();
        // all feelings, talking and at rest
        for (name, from, to) in [("talk-1", 0, 65), ("talk-2", 65, 130)] {
            let mut all = Vec::new();
            for n in from..to {
                let mut i = Island::new(p);
                i.set(Mood::Speak);
                i.feel = n;
                for k in 0..70 {
                    i.voice(0.35 + 0.3 * (k as f32 * 0.7).sin());
                    i.step(1.0 / 60.0);
                }
                all.push(shot(&i, (228.0, 415.0, 132.0, 90.0), 2.0, n % 2 == 1));
            }
            sheet(&format!("{dir}/{name}.ppm"), &all, 9);
        }
        let mut all = Vec::new();
        for (n, _) in FEELS.iter().enumerate().filter(|f| f.1.small) {
            let mut i = Island::new(p);
            i.feel = n;
            for _ in 0..70 {
                i.step(1.0 / 60.0);
            }
            all.push(shot(&i, (310.0, 434.0, 50.0, 52.0), 3.0, n % 2 == 1));
        }
        sheet(&format!("{dir}/rest.ppm"), &all, 12);
        // it hears: louder and louder, then the nod; it talks, some syllables
        let at = (222.0, 408.0, 138.0, 96.0);
        let mut all = Vec::new();
        let mut i = Island::new(p);
        i.set(Mood::Listen);
        for _ in 0..90 {
            i.step(1.0 / 60.0);
        }
        all.push(shot(&i, at, 2.5, false));
        for v in [0.1, 0.35, 0.7, 1.0] {
            for _ in 0..10 {
                i.voice(v);
                i.step(1.0 / 60.0);
            }
            all.push(shot(&i, at, 2.5, false));
        }
        for n in 0..70 {
            i.step(1.0 / 60.0);
            if n > 26 && n % 5 == 0 && all.len() < 10 {
                all.push(shot(&i, at, 2.5, false));
            }
        }
        for f in ["neutral", "happy", "curious"] {
            let mut i = Island::new(p);
            i.set(Mood::Speak);
            i.feel = feel::find(f).unwrap();
            for n in 0..150 {
                let s = n as f32 / 60.0;
                i.voice((0.1 + 0.75 * (s * 14.0).sin()).max(0.0) * if (s * 1.4).sin() > -0.7 { 1.0 } else { 0.0 });
                i.step(1.0 / 60.0);
                if n >= 60 && n % 5 == 0 && all.len() % 10 != 9 || n == 149 {
                    all.push(shot(&i, at, 2.5, f != "neutral"));
                }
            }
        }
        all.truncate(40);
        sheet(&format!("{dir}/voice.ppm"), &all, 5);
        // the four ways to hear and to talk, as films
        for (n, style) in [style(1.0, 1.0), style(2.0, 2.0), style(3.0, 3.0), style(4.0, 4.0), style(5.0, 1.0), style(6.0, 1.0), style(7.0, 1.0)].into_iter().enumerate() {
            for (m, name, feels) in [(Mood::Listen, "nghe", ["neutral", "neutral"]), (Mood::Speak, "noi", ["neutral", "happy"])] {
                let mut i = Island::new(p);
                i.style = style;
                i.set(m);
                // syllables, as they come: when, how loud, how long
                let mut words = Vec::new();
                let (mut t, mut dice) = (0.35f32, 7u32);
                while t < 5.6 {
                    dice = dice.wrapping_mul(1103515245).wrapping_add(12345);
                    let r = (dice >> 16 & 255) as f32 / 255.0;
                    words.push((t, 0.45 + 0.55 * r, 0.07 + 0.04 * r));
                    t += 0.17 + 0.09 * r;
                    if words.len() % 8 == 0 {
                        t += 0.75;
                    }
                }
                for _ in 0..60 {
                    i.step(1.0 / 60.0);
                }
                for k in 0..180 {
                    let t = k as f32 / 30.0;
                    i.feel = feel::find(feels[usize::from(t > 3.0)]).unwrap();
                    i.voice(words.iter().map(|w| w.1 * (-((t - w.0) / w.2).powi(2)).exp()).fold(0.0, f32::max));
                    i.step(1.0 / 60.0);
                    i.step(1.0 / 60.0);
                    let (w, h, img) = shot(&i, (226.0, 412.0, 134.0, 92.0), 3.0, true);
                    let mut f = format!("P6 {w} {h} 255\n").into_bytes();
                    f.extend(img);
                    std::fs::write(format!("{dir}/film/{n}-{name}-{k:03}.ppm"), f).unwrap();
                }
            }
        }
        // the way out, and the bubble
        let mut all = Vec::new();
        let mut i = Island::new(p);
        rest(&mut i, 1.0 / 120.0);
        let view = (0.0, 385.0, 360.0, 150.0);
        all.push(shot(&i, view, s * 0.6, false));
        i.set(Mood::Listen);
        for k in 0..24 {
            i.voice(0.6);
            i.step(1.0 / 60.0);
            if matches!(k, 2 | 4 | 7 | 23) {
                all.push(shot(&i, view, s * 0.6, false));
            }
        }
        i.words = Some((120.0, 19.0));
        i.set(Mood::Think);
        for k in 0..50 {
            i.step(1.0 / 60.0);
            if matches!(k, 3 | 6 | 10 | 49) {
                all.push(shot(&i, view, s * 0.6, k == 49));
            }
        }
        i.words = Some((Island::room(&p), 76.0));
        i.feel = feel::find("beaming").unwrap();
        i.set(Mood::Speak);
        for k in 0..50 {
            i.voice(0.7);
            i.step(1.0 / 60.0);
            if matches!(k, 4 | 49) {
                all.push(shot(&i, view, s * 0.6, k == 49));
            }
        }
        i.words = None;
        for k in 0..12 {
            i.step(1.0 / 60.0);
            if matches!(k, 3 | 11) {
                all.push(shot(&i, view, s * 0.6, false));
            }
        }
        i.set(Mood::Idle);
        i.carry(180.0, 460.0);
        for _ in 0..40 {
            i.step(1.0 / 60.0);
        }
        all.push(shot(&i, view, s * 0.6, false));
        i.drop((-500.0, 0.0));
        i.feel = 0;
        for _ in 0..90 {
            i.step(1.0 / 60.0);
        }
        all.push(shot(&i, view, s * 0.6, false));
        sheet(&format!("{dir}/way.ppm"), &all, 3);
    }
}
