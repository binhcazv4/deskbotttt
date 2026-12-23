//! The feelings: 130 of them. The first 65 are the MORPH engine's, in its
//! order; the other 65 are made here from the same eyes with what robots'
//! eyes can do besides changing their shape: lids that cut into them, pupils,
//! a head that tilts around the lens. Each has its own way to move and may
//! drop something (a tear, hearts, a note) into the room beside the eyes.
use crate::morph_engine::EXPR;
use std::f32::consts::{PI, TAU};

/// How the eyes are held, on top of the engine's expression
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// upper lids: how far down (0..1 of the eye), and their slant (degrees,
    /// + = the inner end lower: anger); left, right
    pub up: [f32; 2],
    pub slant: [f32; 2],
    /// lower lids, round like a cheek: how far up
    pub low: [f32; 2],
    /// pupils: their size (0 = none, of the eye's width), where they look (-1..1)
    pub pupil: f32,
    pub at: [f32; 2],
    /// the light in them
    pub shine: f32,
    pub w: f32,
    pub h: f32,
    /// the left eye larger than the right one
    pub odd: f32,
    /// both turned around the lens, degrees
    pub tilt: f32,
    /// both moved, eye widths
    pub x: f32,
    pub y: f32,
}

pub const N: usize = 16;
impl Look {
    pub fn all(&self) -> [f32; N] {
        let l = self;
        [l.up[0], l.up[1], l.slant[0], l.slant[1], l.low[0], l.low[1], l.pupil, l.at[0], l.at[1], l.shine, l.w, l.h, l.odd, l.tilt, l.x, l.y]
    }
    pub fn from(v: [f32; N]) -> Look {
        Look { up: [v[0], v[1]], slant: [v[2], v[3]], low: [v[4], v[5]], pupil: v[6], at: [v[7], v[8]], shine: v[9], w: v[10], h: v[11], odd: v[12], tilt: v[13], x: v[14], y: v[15] }
    }
}
pub const PLAIN: Look = Look { up: [0.0; 2], slant: [0.0; 2], low: [0.0; 2], pupil: 0.0, at: [0.0; 2], shine: 0.0, w: 1.0, h: 1.0, odd: 0.0, tilt: 0.0, x: 0.0, y: 0.0 };

/// what appears beside the eyes
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mark {
    No,
    Tear,
    Stream,
    Sweat,
    Zzz,
    Bang,
    Ask,
    Spark,
    Heart,
    Note,
    Steam,
    Blush,
    Dots,
}

/// how the eyes move
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Go {
    Still,
    Nod,
    Refuse,
    Shiver,
    Hop,
    Sway,
    Roll,
    Beat,
    Scan,
    Drowse,
    Pop,
    Laugh,
    Sob,
    Wink,
    Swap,
    Spin,
    Peek,
    Breathe,
    Zoom,
    Dart,
    Twitch,
    Bow,
    Wave,
    Sigh,
    Puff,
    Yawn,
    Glitch,
    Tap,
    Wander,
    Seek,
}

#[derive(Clone, Copy, Debug)]
pub struct Feel {
    pub name: &'static str,
    /// the engine's expression under it
    pub base: &'static str,
    pub look: Look,
    pub mark: Mark,
    pub go: Go,
    pub amp: f32,
    /// good at the small resting size too
    pub small: bool,
}

const fn f(name: &'static str, base: &'static str, look: Look, mark: Mark, go: Go, amp: f32, small: u8) -> Feel {
    Feel { name, base, look, mark, go, amp, small: small == 1 }
}
/// one of the engine's own
const fn e(name: &'static str, mark: Mark, go: Go, amp: f32, small: u8) -> Feel {
    f(name, name, PLAIN, mark, go, amp, small)
}

use Go::*;
use Mark::*;
const P: Look = PLAIN;
const NE: &str = "neutral";

pub const FEELS: [Feel; 130] = [
    // ---- the engine's, in its order
    e("neutral", No, Still, 0.0, 0),
    e("happy", No, Hop, 0.35, 1),
    e("laughing", No, Laugh, 1.0, 1),
    e("funny", No, Swap, 0.5, 1),
    e("loving", Heart, Beat, 0.8, 1),
    e("kissy", Heart, Pop, 0.8, 0),
    e("winking", No, Still, 0.0, 1),
    e("silly", No, Swap, 1.0, 0),
    e("surprised", Bang, Pop, 1.0, 0),
    e("shocked", Sweat, Shiver, 0.6, 0),
    e("sad", No, Sigh, 0.6, 0),
    e("crying", Tear, Sob, 0.7, 0),
    e("angry", No, Shiver, 0.5, 0),
    e("furious", Steam, Shiver, 1.0, 0),
    e("embarrassed", Blush, Still, 0.0, 0),
    e("thinking", Ask, Wander, 0.5, 0),
    e("confused", Ask, Still, 0.0, 0),
    e("cool", No, Nod, 0.35, 1),
    e("relaxed", No, Breathe, 1.0, 1),
    e("delicious", No, Hop, 0.4, 1),
    e("confident", No, Still, 0.0, 1),
    e("sleepy", Zzz, Drowse, 0.6, 0),
    e("asleep", Zzz, Breathe, 1.0, 0),
    e("dizzy", No, Roll, 0.7, 0),
    e("dead", No, Still, 0.0, 0),
    e("starstruck", Spark, Beat, 0.6, 1),
    e("scared", Sweat, Shiver, 0.8, 0),
    e("bored", Dots, Sigh, 0.5, 1),
    e("suspicious", No, Still, 0.0, 1),
    e("skeptical", No, Still, 0.0, 1),
    e("proud", Spark, Puff, 0.6, 1),
    e("relieved", Sweat, Sigh, 0.8, 0),
    e("determined", No, Nod, 0.5, 1),
    e("shy", Blush, Peek, 0.5, 0),
    e("mischievous", No, Seek, 0.5, 1),
    e("grateful", Blush, Bow, 0.6, 1),
    e("playful", No, Wave, 0.6, 1),
    e("nervous", Sweat, Dart, 0.4, 0),
    e("annoyed", No, Twitch, 1.0, 0),
    e("hopeful", Spark, Breathe, 1.0, 1),
    e("lonely", No, Sigh, 0.7, 0),
    e("focused", No, Still, 0.0, 1),
    e("connecting", No, Still, 0.0, 0),
    e("listening", No, Still, 0.0, 0),
    e("charging", No, Breathe, 0.6, 0),
    e("night", Zzz, Breathe, 0.8, 1),
    e("tears", No, Sob, 0.5, 0),
    e("rich", Spark, Hop, 0.5, 1),
    e("magic", Spark, Swap, 0.6, 1),
    e("spring", No, Sway, 0.8, 1),
    e("daydream", No, Sway, 0.5, 1),
    e("electric", No, Shiver, 0.7, 1),
    e("hot", Sweat, Breathe, 1.0, 0),
    e("healing", Spark, Beat, 0.5, 0),
    e("hypnotized", No, Roll, 0.8, 0),
    e("hungry", No, Hop, 0.3, 1),
    e("cat", No, Still, 0.0, 1),
    e("sly", No, Seek, 0.5, 1),
    e("robot", No, Scan, 0.5, 1),
    e("cold", No, Shiver, 1.0, 1),
    e("queasy", Sweat, Sway, 1.0, 0),
    e("singing", Note, Sway, 1.0, 1),
    e("paw", No, Wave, 0.7, 1),
    e("heartbroken", Tear, Sigh, 0.6, 0),
    e("sulky", No, Still, 0.0, 1),
    // ---- joy
    f("smiling", NE, Look { low: [0.42; 2], w: 1.06, ..P }, No, Still, 0.0, 1),
    f("cheerful", NE, Look { low: [0.5; 2], w: 1.14, ..P }, No, Hop, 0.8, 1),
    f("beaming", NE, Look { low: [0.4; 2], w: 1.22, h: 1.12, ..P }, Spark, Zoom, 0.6, 1),
    f("giggling", "happy", Look { w: 1.1, h: 1.1, ..P }, No, Laugh, 0.6, 1),
    f("rofl", "laughing", Look { tilt: 11.0, w: 1.15, h: 1.15, ..P }, Stream, Laugh, 1.6, 0),
    f("overjoyed", "happy", Look { w: 1.25, h: 1.3, ..P }, Spark, Hop, 1.4, 1),
    f("celebrating", "starstruck", Look { w: 1.1, h: 1.1, ..P }, Spark, Spin, 1.0, 0),
    f("dancing", "happy", P, Note, Sway, 1.6, 1),
    f("thrilled", NE, Look { pupil: 0.62, shine: 1.0, w: 1.2, h: 1.08, ..P }, Spark, Hop, 1.2, 0),
    f("content", NE, Look { low: [0.3; 2], up: [0.22; 2], ..P }, No, Breathe, 1.0, 1),
    // ---- love
    f("adoring", NE, Look { pupil: 0.7, shine: 1.0, w: 1.25, h: 1.06, low: [0.12; 2], ..P }, Heart, Zoom, 0.7, 0),
    f("heartbeat", "loving", Look { w: 1.12, h: 1.12, ..P }, Heart, Beat, 1.6, 1),
    f("cuddly", "relaxed", Look { w: 1.1, h: 1.1, ..P }, Blush, Sway, 0.8, 1),
    f("puppy", NE, Look { pupil: 0.74, at: [0.0, -0.25], shine: 1.2, up: [0.16; 2], slant: [-14.0; 2], w: 1.22, h: 1.0, ..P }, No, Breathe, 0.6, 0),
    f("flirty", NE, Look { up: [0.44; 2], low: [0.1; 2], w: 1.08, ..P }, Heart, Wink, 1.0, 1),
    f("blushing", NE, Look { low: [0.34; 2], up: [0.24; 2], x: -0.18, y: 0.12, ..P }, Blush, Peek, 0.4, 0),
    // ---- sorrow
    f("sobbing", "laughing", Look { h: 0.92, y: 0.1, ..P }, Stream, Sob, 1.4, 0),
    f("disappointed", NE, Look { up: [0.5; 2], slant: [-13.0; 2], y: 0.12, ..P }, No, Sigh, 1.1, 0),
    f("gloomy", NE, Look { up: [0.6; 2], slant: [-5.0; 2], w: 0.95, y: 0.14, ..P }, Dots, Breathe, 0.7, 0),
    f("teary", NE, Look { pupil: 0.7, at: [0.0, -0.1], shine: 1.5, up: [0.1; 2], slant: [-14.0; 2], w: 1.15, ..P }, Tear, Shiver, 0.25, 0),
    f("sorry", NE, Look { up: [0.4; 2], slant: [-20.0; 2], y: 0.1, ..P }, No, Bow, 1.0, 0),
    f("pitying", NE, Look { up: [0.27; 2], slant: [-17.0; 2], tilt: 8.0, ..P }, No, Breathe, 0.6, 0),
    f("moved", NE, Look { low: [0.32; 2], pupil: 0.64, shine: 1.4, w: 1.15, ..P }, Tear, Breathe, 1.0, 0),
    // ---- anger
    f("grumpy", NE, Look { up: [0.42; 2], slant: [15.0; 2], x: 0.1, h: 0.95, ..P }, No, Puff, 0.5, 0),
    f("raging", NE, Look { up: [0.4; 2], slant: [25.0; 2], w: 1.2, ..P }, Steam, Shiver, 1.6, 0),
    f("glaring", NE, Look { up: [0.52; 2], slant: [12.0; 2], low: [0.12; 2], w: 1.12, ..P }, No, Zoom, 1.0, 0),
    f("irritated", NE, Look { up: [0.34, 0.24], slant: [10.0, 6.0], ..P }, No, Twitch, 1.5, 0),
    f("disgusted", NE, Look { up: [0.46, 0.3], slant: [12.0, -6.0], low: [0.3, 0.2], x: -0.15, ..P }, Sweat, Sigh, 0.4, 0),
    f("pouting", NE, Look { up: [0.3; 2], slant: [13.0; 2], w: 0.92, h: 0.8, y: 0.12, ..P }, Steam, Puff, 1.0, 0),
    // ---- surprise and fear
    f("startled", "surprised", Look { pupil: 0.3, w: 1.06, h: 0.95, ..P }, Bang, Pop, 1.6, 0),
    f("amazed", NE, Look { pupil: 0.5, shine: 1.0, w: 1.36, h: 1.06, ..P }, Spark, Zoom, 1.2, 0),
    f("speechless", NE, Look { h: 0.16, w: 1.1, ..P }, Dots, Still, 0.0, 1),
    f("panicked", NE, Look { pupil: 0.28, w: 1.25, h: 1.04, ..P }, Sweat, Dart, 1.1, 0),
    f("terrified", NE, Look { pupil: 0.2, w: 1.12, h: 1.14, up: [0.06; 2], slant: [-12.0; 2], ..P }, Sweat, Shiver, 1.6, 0),
    f("mindblown", "hypnotized", Look { w: 1.12, h: 1.12, ..P }, Bang, Pop, 1.5, 0),
    // ---- thought
    f("curious", NE, Look { odd: 0.22, tilt: 9.0, ..P }, Ask, Still, 0.0, 1),
    f("wondering", NE, Look { up: [0.16; 2], ..P }, Ask, Wander, 1.0, 1),
    f("calculating", NE, Look { up: [0.3; 2], low: [0.26; 2], ..P }, Dots, Dart, 0.7, 1),
    f("reading", NE, Look { up: [0.34; 2], low: [0.08; 2], ..P }, No, Scan, 1.0, 1),
    f("searching", NE, Look { up: [0.28; 2], low: [0.2; 2], w: 1.12, ..P }, No, Seek, 1.2, 1),
    f("inspired", NE, Look { pupil: 0.5, shine: 1.0, w: 1.22, h: 1.06, at: [0.0, -0.2], ..P }, Bang, Pop, 1.2, 0),
    f("attentive", NE, Look { w: 1.08, h: 1.06, ..P }, No, Nod, 0.5, 1),
    f("observing", NE, Look { up: [0.18, 0.5], low: [0.08, 0.28], ..P }, No, Seek, 0.6, 1),
    f("puzzled", NE, Look { up: [0.0, 0.46], slant: [0.0, -9.0], tilt: -8.0, odd: 0.14, ..P }, Ask, Still, 0.0, 1),
    f("waiting", NE, Look { up: [0.2; 2], x: 0.2, ..P }, Dots, Tap, 1.0, 1),
    // ---- talk
    f("agreeing", NE, Look { low: [0.38; 2], ..P }, No, Nod, 1.0, 0),
    f("refusing", NE, Look { up: [0.36; 2], ..P }, No, Refuse, 1.0, 0),
    f("greeting", "happy", Look { w: 1.12, h: 1.12, ..P }, No, Wave, 1.0, 1),
    f("farewell", NE, Look { low: [0.34; 2], up: [0.22; 2], slant: [-8.0; 2], ..P }, No, Wave, 0.6, 0),
    f("thankful", "relaxed", P, Heart, Bow, 1.0, 0),
    f("encouraging", NE, Look { up: [0.2; 2], slant: [10.0; 2], low: [0.32; 2], w: 1.08, ..P }, Spark, Nod, 0.9, 0),
    f("pleading", NE, Look { pupil: 0.78, shine: 1.4, at: [0.0, -0.15], up: [0.14; 2], slant: [-20.0; 2], w: 1.28, h: 1.04, ..P }, No, Shiver, 0.25, 0),
    // ---- airs
    f("smug", NE, Look { up: [0.52; 2], low: [0.16; 2], x: 0.12, w: 1.06, ..P }, No, Sway, 0.4, 1),
    f("eyeroll", NE, Look { pupil: 0.48, up: [0.26; 2], w: 1.12, ..P }, No, Roll, 1.0, 0),
    f("teasing", "winking", Look { tilt: 8.0, w: 1.05, h: 1.05, ..P }, No, Wave, 0.5, 1),
    f("scheming", NE, Look { up: [0.44; 2], slant: [12.0; 2], low: [0.28; 2], w: 1.1, ..P }, No, Tap, 0.8, 1),
    f("whatever", NE, Look { up: [0.54; 2], w: 1.05, ..P }, Dots, Sigh, 0.7, 1),
    f("innocent", NE, Look { pupil: 0.62, at: [0.0, -0.45], shine: 1.0, w: 1.18, ..P }, Spark, Breathe, 0.5, 0),
    // ---- the body
    f("yawning", NE, Look { up: [0.28; 2], ..P }, Zzz, Yawn, 1.0, 0),
    f("exhausted", NE, Look { up: [0.62; 2], slant: [-10.0; 2], y: 0.12, ..P }, Sweat, Sigh, 1.0, 0),
    f("dozing", NE, Look { up: [0.44; 2], ..P }, Zzz, Drowse, 1.0, 0),
    f("tipsy", NE, Look { up: [0.5, 0.26], slant: [-6.0, 8.0], ..P }, Blush, Sway, 1.3, 0),
    f("zen", "relaxed", Look { h: 0.9, ..P }, No, Breathe, 1.8, 1),
    f("working", NE, Look { up: [0.36; 2], low: [0.3; 2], w: 1.18, ..P }, No, Scan, 1.5, 0),
    f("glitching", NE, Look { h: 0.8, ..P }, No, Glitch, 1.0, 0),
];

/// a feeling by its name (the engine's other names for some of them too)
pub fn find(name: &str) -> Option<usize> {
    let n = name.trim().to_lowercase();
    let n = match n.as_str() {
        "joy" => "happy",
        "love" => "loving",
        "excited" => "thrilled",
        "yes" => "agreeing",
        "no" => "refusing",
        n => n,
    };
    FEELS.iter().position(|x| x.name == n)
}

/// where the engine has it
pub fn base(i: usize) -> i32 {
    EXPR.iter().position(|x| x.name == FEELS[i.min(FEELS.len() - 1)].base).unwrap_or(0) as i32
}

// ---- how they move ----------------------------------------------------------

/// What a movement does to the eyes at a moment
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// each eye: moved (eye widths), scaled, shut (0..1)
    pub d: [(f32, f32); 2],
    pub s: [(f32, f32); 2],
    pub shut: [f32; 2],
    /// both turned around the lens, degrees
    pub tilt: f32,
    /// on the orbit around the lens (0..1), and where on it
    pub orbit: f32,
    pub turn: f32,
    /// the pupils' look
    pub at: (f32, f32),
    /// the body: moved down (dp), scaled
    pub by: f32,
    pub bs: f32,
}

pub const REST: Pose = Pose { d: [(0.0, 0.0); 2], s: [(1.0, 1.0); 2], shut: [0.0; 2], tilt: 0.0, orbit: 0.0, turn: 0.0, at: (0.0, 0.0), by: 0.0, bs: 1.0 };

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// 0 outside of (a, b), 1 inside, soft for `e` seconds at both ends
fn window(t: f32, a: f32, b: f32, e: f32) -> f32 {
    smooth((t - a) / e) * smooth((b - t) / e)
}

impl Pose {
    pub fn mix(a: &Pose, b: &Pose, t: f32) -> Pose {
        let p = |a: (f32, f32), b: (f32, f32)| (mix(a.0, b.0, t), mix(a.1, b.1, t));
        Pose {
            d: [p(a.d[0], b.d[0]), p(a.d[1], b.d[1])],
            s: [p(a.s[0], b.s[0]), p(a.s[1], b.s[1])],
            shut: [mix(a.shut[0], b.shut[0], t), mix(a.shut[1], b.shut[1], t)],
            tilt: mix(a.tilt, b.tilt, t),
            orbit: mix(a.orbit, b.orbit, t),
            turn: if t < 0.5 { a.turn } else { b.turn },
            at: p(a.at, b.at),
            by: mix(a.by, b.by, t),
            bs: mix(a.bs, b.bs, t),
        }
    }
    fn both(mut self, x: f32, y: f32) -> Pose {
        for d in &mut self.d {
            d.0 += x;
            d.1 += y;
        }
        self
    }
    fn scale(mut self, w: f32, h: f32) -> Pose {
        for s in &mut self.s {
            s.0 *= w;
            s.1 *= h;
        }
        self
    }
    fn lids(mut self, v: f32) -> Pose {
        self.shut = [v; 2];
        self
    }
    fn body(mut self, by: f32, bs: f32) -> Pose {
        self.by = by;
        self.bs = bs;
        self
    }
}

/// a number from another, always the same (0..1)
fn dice(n: f32) -> f32 {
    ((n * 12.9898).sin() * 43758.547).fract().abs()
}

impl Go {
    /// `t`: seconds since it began, `a`: how much of it (1 = normal)
    pub fn pose(self, t: f32, a: f32) -> Pose {
        let r = REST;
        match self {
            Go::Still => r,
            Go::Nod => {
                let k = t % 1.7;
                let y = 0.36 * a * (TAU * k / 0.52).sin().max(-0.35) * window(k, 0.0, 1.04, 0.1);
                r.both(0.0, y).body(y * 5.0, 1.0)
            }
            Go::Refuse => {
                let k = t % 1.6;
                let x = 0.4 * a * (TAU * k * 2.3).sin() * window(k, 0.0, 1.1, 0.12);
                r.both(x, 0.0)
            }
            Go::Shiver => r.both(0.06 * a * (TAU * 13.0 * t).sin(), 0.03 * a * (TAU * 17.0 * t).sin()),
            Go::Hop => {
                let h = (PI * t * 1.9).sin().abs();
                let q = 1.0 + 0.13 * a.min(1.2) * (h - 0.6);
                r.both(0.0, 0.16 * a - 0.42 * a * h).scale(1.0 / q, q).body(-1.6 * a * h, 1.0)
            }
            Go::Sway => {
                let s = (TAU * 0.55 * t).sin();
                let mut p = r.both(0.2 * a * s, 0.05 * a * (TAU * 1.1 * t).cos() - 0.05 * a);
                p.tilt = 7.0 * a * s;
                p
            }
            Go::Roll => {
                let w = TAU * t / 1.5;
                let k = a * smooth(t / 0.3);
                let mut p = r.both(0.24 * k * w.sin(), -0.2 * k * w.cos());
                p.at = (0.9 * k * w.sin(), -0.9 * k * w.cos());
                p
            }
            Go::Beat => {
                let k = t % 1.0;
                let g = |c: f32| (-((k - c) / 0.07).powi(2)).exp();
                let s = 1.0 + a * (0.17 * g(0.14) + 0.11 * g(0.38));
                r.scale(s, s).body(0.0, 1.0 + 0.02 * a * g(0.14))
            }
            Go::Scan => {
                // three lines, and up again
                let (line, k) = ((t / 0.9) as i32 % 3, t / 0.9 % 1.0);
                let x = if k < 0.82 { mix(-0.42, 0.42, k / 0.82) } else { mix(0.42, -0.42, smooth((k - 0.82) / 0.18)) };
                let y = |l: i32| (l as f32 - 1.0) * 0.12;
                let y = if k < 0.82 { y(line) } else { mix(y(line), y((line + 1) % 3), smooth((k - 0.82) / 0.18)) };
                let mut p = r.both(x * a.min(1.1), y * a.min(1.1));
                p.at = (x, y);
                p
            }
            Go::Drowse => {
                let k = t % 4.2;
                let s = smooth(k / 2.6) * (1.0 - smooth((k - 2.75) / 0.16));
                r.both(0.0, 0.3 * a * s - 0.08 * a * window(k, 2.75, 3.2, 0.1)).lids(0.85 * a.min(1.0) * s).body(1.5 * a * s, 1.0)
            }
            Go::Pop => {
                let s = (-5.5 * t).exp() * (15.0 * t).cos();
                let s = if t > 1.4 { 0.0 } else { s };
                let mut p = r.scale(1.0 - 0.3 * a * s, 1.0 - 0.34 * a * s).body(-2.0 * a * (-4.0 * t).exp() * (12.0 * t).sin().max(0.0), 1.0 + 0.05 * a * (-4.0 * t).exp() * (12.0 * t).sin());
                if t > 1.4 {
                    p = r;
                }
                p
            }
            Go::Laugh => {
                let k = t % 1.7;
                let w = window(k, 0.0, 1.25, 0.12);
                let y = 0.13 * a * (TAU * 4.6 * k).sin() * w;
                let mut p = r.both(0.0, y - 0.05 * a * w).scale(1.0 + 0.04 * a * w, 1.0).body(y * 7.0, 1.0);
                p.tilt = 2.5 * a * (TAU * 0.6 * t).sin();
                p
            }
            Go::Sob => {
                let k = t % 1.8;
                let w = window(k, 0.0, 0.9, 0.1);
                r.both(0.0, 0.08 * a * (TAU * 5.0 * k).sin() * w + 0.06 * a * smooth((k - 0.9) / 0.4) * (1.0 - smooth((k - 1.5) / 0.3))).body(0.6 * a * (TAU * 5.0 * k).sin() * w, 1.0)
            }
            Go::Wink => {
                let mut p = r;
                p.shut[1] = window(t % 2.4, 0.35, 0.85, 0.12);
                p.tilt = 5.0 * a * p.shut[1];
                p
            }
            Go::Swap => {
                let s = 0.17 * a * (TAU * 1.2 * t).sin();
                let mut p = r;
                p.s = [(1.0 + s, 1.0 + s), (1.0 - s, 1.0 - s)];
                p
            }
            Go::Spin => {
                let k = t % 2.6;
                let mut p = r;
                p.orbit = window(k, 0.1, 1.3, 0.28);
                p.turn = PI + TAU * 1.5 * smooth((k - 0.1) / 1.2);
                p.by = -1.5 * p.orbit;
                p
            }
            Go::Peek => {
                let k = t % 3.4;
                let s = window(k, 0.2, 1.7, 0.25);
                r.both(-0.08 * a * s, 0.34 * a * s).lids(0.7 * a.min(1.0) * s)
            }
            Go::Breathe => {
                let s = (TAU * 0.24 * t).sin();
                r.both(0.0, -0.05 * a * s).scale(1.0 + 0.035 * a * s, 1.0 + 0.035 * a * s)
            }
            Go::Zoom => {
                let s = 0.12 * a * smooth(t / 1.1) + 0.015 * a * (TAU * 0.5 * t).sin();
                r.scale(1.0 + s, 1.0 + s)
            }
            Go::Dart => {
                const X: [f32; 6] = [-0.42, 0.36, -0.14, 0.44, -0.36, 0.2];
                let (n, k) = ((t / 0.34) as usize, t / 0.34 % 1.0);
                let x = mix(if n == 0 { 0.0 } else { X[(n - 1) % 6] }, X[n % 6], smooth(k / 0.35)) * a;
                let mut p = r.both(x, 0.04 * a * (n as f32 * 2.1).sin());
                p.at = (x * 1.8, 0.0);
                p
            }
            Go::Twitch => {
                let k = t % 1.5;
                let v = 0.4 * a.min(1.4) * (window(k, 0.2, 0.36, 0.05) + window(k, 0.42, 0.58, 0.05) + 0.7 * window(k, 1.0, 1.14, 0.05));
                let mut p = r;
                p.shut[0] = v.min(0.8);
                p.d[0].1 = 0.05 * v;
                p
            }
            Go::Bow => {
                let k = t % 2.8;
                let s = window(k, 0.05, 1.5, 0.4);
                r.both(0.0, 0.36 * a * s).lids(0.45 * a.min(1.0) * s).body(2.6 * a * s, 1.0)
            }
            Go::Wave => {
                let k = t % 2.2;
                let w = window(k, 0.0, 1.5, 0.15);
                let mut p = r.both(0.0, -0.06 * a * w);
                p.tilt = 13.0 * a * (TAU * 1.5 * k).sin() * w;
                p
            }
            Go::Sigh => {
                let k = t % 3.6;
                let (u, d) = (window(k, 0.0, 1.0, 0.45), window(k, 0.95, 3.0, 0.6));
                r.both(0.0, -0.12 * a * u + 0.24 * a * d).lids(0.22 * a.min(1.2) * d).body(1.2 * a * d - 0.8 * a * u, 1.0)
            }
            Go::Puff => {
                let k = t % 2.4;
                let s = smooth(k / 1.3) * (1.0 - smooth((k - 1.45) / 0.18));
                r.scale(1.0 + 0.12 * a * s, 1.0 - 0.04 * a * s).body(0.0, 1.0 + 0.035 * a * s)
            }
            Go::Yawn => {
                let k = t % 4.6;
                let s = window(k, 0.2, 2.6, 0.7);
                r.both(0.0, -0.14 * a * s).scale(1.0 + 0.14 * s, 1.0).lids(0.88 * a.min(1.0) * s).body(-0.8 * s, 1.0 + 0.05 * s)
            }
            Go::Glitch => {
                let n = (t * 11.0).floor();
                let hit = dice(n) > 0.55;
                let mut p = r;
                if hit {
                    let j = |k: f32| (dice(n + k) - 0.5) * 2.0 * a;
                    p.d = [(0.3 * j(1.0), 0.16 * j(2.0)), (0.3 * j(3.0), 0.16 * j(4.0))];
                    p.s = [(1.0 + 0.22 * j(5.0), 1.0 + 0.25 * j(6.0)), (1.0 + 0.22 * j(7.0), 1.0 + 0.25 * j(8.0))];
                }
                p
            }
            Go::Tap => {
                let mut p = r;
                for (n, d) in p.d.iter_mut().enumerate() {
                    let k = (t + n as f32 * 0.45) % 0.9;
                    d.1 = -0.2 * a * window(k, 0.0, 0.3, 0.14);
                }
                p
            }
            Go::Wander => {
                // up on one side, a while, then on the other
                let k = t % 4.4;
                let l = window(k, 0.1, 2.0, 0.4);
                let q = window(k, 2.2, 4.2, 0.4);
                let mut p = r.both(0.32 * a * (q - l), -0.24 * a * (l + q));
                p.at = (0.6 * (q - l), -0.6 * (l + q));
                p
            }
            Go::Seek => {
                let s = (TAU * 0.32 * t).sin();
                let s = s.signum() * s.abs().sqrt() * smooth(t / 0.4);
                let mut p = r.both(0.36 * a * s, 0.0);
                p.at = (0.8 * s, 0.0);
                p
            }
        }
    }
    /// pictures of the eyes can do it: nothing changes but their places
    pub fn only_moves(self) -> bool {
        !matches!(self, Go::Beat | Go::Drowse | Go::Pop | Go::Wink | Go::Swap | Go::Spin | Go::Peek | Go::Zoom | Go::Twitch | Go::Puff | Go::Yawn | Go::Glitch | Go::Sigh)
    }
    /// it goes on by itself; false: at rest after its beginning
    pub fn runs(self, t: f32) -> bool {
        match self {
            Go::Still => false,
            Go::Pop => t < 1.4,
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn a_hundred_and_thirty_different_ones() {
        let names: HashSet<_> = FEELS.iter().map(|f| f.name).collect();
        assert_eq!(names.len(), 130);
        // the engine's own come first, in its order
        for (f, x) in FEELS.iter().zip(EXPR.iter()) {
            assert_eq!((f.name, f.base), (x.name, x.name));
        }
        for f in &FEELS[65..] {
            assert!(EXPR.iter().any(|x| x.name == f.base), "{}: no {}", f.name, f.base);
            assert!(!EXPR.iter().any(|x| x.name == f.name), "{} is there twice", f.name);
        }
        // no two that look and move the same
        for (n, a) in FEELS.iter().enumerate() {
            for b in &FEELS[..n] {
                assert!(a.base != b.base || a.look != b.look || a.go != b.go, "{} is {}", a.name, b.name);
            }
        }
        assert!(FEELS.iter().filter(|f| f.small).count() >= 40);
    }

    /// they start from rest and never jump
    #[test]
    fn movements_are_smooth() {
        for g in [Nod, Refuse, Shiver, Hop, Sway, Roll, Beat, Scan, Drowse, Pop, Laugh, Sob, Wink, Swap, Spin, Peek, Breathe, Zoom, Dart, Twitch, Bow, Wave, Sigh, Puff, Yawn, Tap, Wander, Seek] {
            let mut was = g.pose(0.0, 1.0);
            for n in 1..2400 {
                let p = g.pose(n as f32 / 240.0, 1.0);
                for k in 0..2 {
                    let d = (p.d[k].0 - was.d[k].0).hypot(p.d[k].1 - was.d[k].1);
                    assert!(d < 0.09, "{g:?} jumps {d} at {:.2}", n as f32 / 240.0);
                    assert!((p.s[k].0 - was.s[k].0).abs() < 0.06 && (p.s[k].1 - was.s[k].1).abs() < 0.06, "{g:?} swells at once at {:.2}", n as f32 / 240.0);
                    assert!((p.shut[k] - was.shut[k]).abs() < 0.09, "{g:?} shuts at once");
                }
                assert!((p.tilt - was.tilt).abs() < 1.5, "{g:?} turns at once");
                assert!((p.by - was.by).abs() < 0.3 && (p.bs - was.bs).abs() < 0.02, "{g:?}: the body jumps");
                was = p;
            }
        }
    }
}
