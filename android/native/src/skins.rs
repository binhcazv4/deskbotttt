//! What it turns into: ears, a tail, a mouth, another colour. Everything hangs
//! on the same head and the same eyes (island.rs), so that it blinks, listens
//! and talks as always. Whatever moves here comes back after one `beat`: at
//! rest a round of it is a row of pictures (book.rs).
use crate::morph_engine::{Layer, Piece};
use std::f32::consts::{FRAC_PI_4, PI, TAU};

pub type Rgb = [f32; 3];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Skin {
    #[default]
    No,
    Cat,
    Dog,
    Venom,
    Crew,
    Boo,
    Slime,
    Fox,
    Rabbit,
    Frog,
    Owl,
    Octopus,
    Dragon,
    NoFace,
    Kirby,
    // zoo.rs
    Penguin,
    Bear,
    Pig,
    Monkey,
    Lion,
    Deer,
    Unicorn,
    Bee,
    Shark,
    Spider,
    Bat,
    Hedgehog,
    Imp,
    Angel,
    Robot,
    Alien,
    Wizard,
    Ninja,
    Cactus,
    Pumpkin,
    Duck,
    Mushroom,
    Snail,
    Flame,
    Cloud,
    Rooster,
    Cow,
    Sprout,
}

/// How the head changes with it
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub skin: Skin,
    /// for settings, for people
    pub name: &'static str,
    pub vi: &'static str,
    pub body: Rgb,
    /// the eyes' colour (None: as always), what is behind them if not the body
    pub eye: Option<Rgb>,
    pub behind: Option<Rgb>,
    /// the eyes: how large, how far up (of half the head), lids down, aslant
    pub scale: f32,
    pub lift: f32,
    pub up: f32,
    pub slant: f32,
}

const INK: Rgb = [0.0; 3];
const DARK: Rgb = [0.07, 0.06, 0.1];
const PINK: Rgb = [1.0, 0.5, 0.62];
const CREAM: Rgb = [1.0, 0.93, 0.8];
const RED: Rgb = [0.86, 0.16, 0.2];
const MAW: Rgb = [0.55, 0.07, 0.14];
const SNOW: Rgb = [1.0; 3];
const BLUSH: Rgb = [0.92, 0.36, 0.5];
const TEAL: Rgb = [0.36, 0.88, 0.76];
const LILAC: Rgb = [0.68, 0.4, 0.86];

const fn s(skin: Skin, name: &'static str, vi: &'static str, body: Rgb, eye: Option<Rgb>, scale: f32, lift: f32) -> Spec {
    Spec { skin, name, vi, body, eye, behind: None, scale, lift, up: 0.0, slant: 0.0 }
}
pub const NONE: Spec = s(Skin::No, "none", "bình thường", INK, None, 1.0, 0.0);
/// All of them are black, as it always is, and have its white eyes: ears, tails
/// and mouths tell who it is, with a little colour here and there
pub const ALL: [Spec; 42] = [
    s(Skin::Cat, "cat", "mèo", INK, None, 0.86, -0.14),
    s(Skin::Dog, "dog", "chó", INK, None, 0.76, -0.2),
    Spec { up: 0.12, slant: 17.0, ..s(Skin::Venom, "venom", "Venom", INK, None, 0.98, -0.26) },
    Spec { behind: Some([0.6, 0.86, 0.94]), ..s(Skin::Crew, "amongus", "Among Us", INK, Some([0.05, 0.13, 0.2]), 0.72, -0.18) },
    s(Skin::Boo, "boo", "ma Boo", INK, None, 0.78, -0.2),
    s(Skin::Slime, "slime", "slime", INK, None, 0.82, -0.06),
    Spec { slant: 7.0, ..s(Skin::Fox, "fox", "cáo chín đuôi", INK, None, 0.76, -0.12) },
    s(Skin::Rabbit, "rabbit", "thỏ", INK, None, 0.78, -0.12),
    s(Skin::Frog, "frog", "ếch", INK, None, 0.74, -0.66),
    s(Skin::Owl, "owl", "cú", INK, None, 0.74, -0.14),
    s(Skin::Octopus, "octopus", "bạch tuộc", INK, None, 0.8, -0.2),
    s(Skin::Dragon, "dragon", "rồng con", INK, None, 0.8, -0.16),
    Spec { behind: Some([0.95, 0.94, 0.92]), ..s(Skin::NoFace, "noface", "Vô Diện", INK, Some(DARK), 0.66, -0.1) },
    s(Skin::Kirby, "kirby", "Kirby", INK, None, 0.8, -0.14),
    s(Skin::Penguin, "penguin", "chim cánh cụt", INK, None, 0.78, -0.16),
    s(Skin::Bear, "bear", "gấu", INK, None, 0.76, -0.18),
    s(Skin::Pig, "pig", "heo", INK, None, 0.76, -0.2),
    s(Skin::Monkey, "monkey", "khỉ", INK, None, 0.76, -0.2),
    s(Skin::Lion, "lion", "sư tử", INK, None, 0.74, -0.18),
    s(Skin::Deer, "deer", "tuần lộc", INK, None, 0.74, -0.18),
    s(Skin::Unicorn, "unicorn", "kỳ lân", INK, None, 0.82, -0.12),
    s(Skin::Bee, "bee", "ong", INK, None, 0.72, -0.16),
    Spec { up: 0.12, slant: 12.0, ..s(Skin::Shark, "shark", "cá mập", INK, None, 0.76, -0.22) },
    s(Skin::Spider, "spider", "nhện", INK, None, 0.7, -0.06),
    s(Skin::Bat, "bat", "dơi", INK, None, 0.8, -0.14),
    s(Skin::Hedgehog, "hedgehog", "nhím", INK, None, 0.72, -0.2),
    Spec { up: 0.1, slant: 13.0, ..s(Skin::Imp, "imp", "quỷ con", INK, None, 0.82, -0.14) },
    s(Skin::Angel, "angel", "thiên thần", INK, None, 0.86, -0.1),
    s(Skin::Robot, "machine", "người máy", INK, None, 0.72, -0.2),
    Spec { slant: -12.0, ..s(Skin::Alien, "alien", "người ngoài hành tinh", INK, Some([0.8, 1.0, 0.74]), 0.86, -0.02) },
    s(Skin::Wizard, "wizard", "phù thuỷ", INK, None, 0.7, -0.08),
    Spec { up: 0.2, slant: 12.0, ..s(Skin::Ninja, "ninja", "ninja", INK, None, 0.8, -0.08) },
    s(Skin::Cactus, "cactus", "xương rồng", INK, None, 0.76, -0.1),
    Spec { up: 0.1, slant: 12.0, ..s(Skin::Pumpkin, "pumpkin", "bí ngô", INK, Some([1.0, 0.72, 0.28]), 0.74, -0.24) },
    s(Skin::Duck, "duck", "vịt", INK, None, 0.72, -0.22),
    s(Skin::Mushroom, "mushroom", "nấm", INK, None, 0.72, 0.04),
    s(Skin::Snail, "snail", "ốc sên", INK, None, 0.8, -0.1),
    s(Skin::Flame, "flame", "đốm lửa", INK, Some([1.0, 0.9, 0.62]), 0.82, -0.06),
    s(Skin::Cloud, "cloud", "đám mây", INK, None, 0.84, -0.06),
    s(Skin::Rooster, "rooster", "gà trống", INK, None, 0.74, -0.2),
    s(Skin::Cow, "cow", "bò sữa", INK, None, 0.7, -0.2),
    s(Skin::Sprout, "sprout", "mầm cây", INK, None, 0.86, -0.08),
];

impl Skin {
    pub fn spec(self) -> &'static Spec {
        ALL.iter().find(|s| s.skin == self).unwrap_or(&NONE)
    }
    pub fn named(name: &str) -> Option<Skin> {
        if name == NONE.name { Some(Skin::No) } else { ALL.iter().find(|s| s.name == name).map(|s| s.skin) }
    }
    /// it has ears, so none grow for listening
    pub fn ears(self) -> bool {
        !matches!(self, Skin::No | Skin::Venom | Skin::Crew | Skin::Boo | Skin::Slime | Skin::Frog | Skin::Octopus | Skin::Dragon | Skin::NoFace | Skin::Kirby)
    }
}

/// The head it hangs on, now
#[derive(Clone, Copy, Debug)]
pub struct Head {
    /// the face's middle, the body's, its half size (dp)
    pub m: (f32, f32),
    pub b: (f32, f32),
    pub half: (f32, f32),
    /// to the middle of the screen: -1 or 1
    pub inn: f32,
    pub eye: f32,
    pub ax: f32,
    /// 0..1 round and round; seconds; 1 = the wide face, 0 = the small one
    pub beat: f32,
    pub long: f32,
    pub big: f32,
    /// its own voice, the one it hears
    pub says: f32,
    pub hears: f32,
    /// Boo hides behind its hands
    pub shy: f32,
}

/// Pieces and where they go. Only `behind`, `with` and `front` may leave the body
#[derive(Default, Debug)]
pub struct Dress {
    /// under the body, over the body: their own colours
    pub behind: Vec<(Rgb, Vec<Piece>)>,
    pub front: Vec<(Rgb, Vec<Piece>)>,
    /// flows into the body, in its colour
    pub with: Vec<Piece>,
    /// on the body, under the eyes; over the eyes
    pub on: Vec<Layer>,
    pub over: Vec<Layer>,
    /// how much the body's skin ripples
    pub wave: f32,
}

pub fn pill(x: f32, y: f32, w: f32, h: f32, rot: f32) -> Piece {
    let (w, h) = (w.max(0.01), h.max(0.01));
    Piece { c: (x, y), b: (w, h), r: w.min(h), rot, ..Default::default() }
}
pub fn ball(x: f32, y: f32, r: f32) -> Piece {
    pill(x, y, r, r, 0.0)
}
/// from one place to another, this thick
pub fn line(a: (f32, f32), b: (f32, f32), r: f32) -> Piece {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    pill((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0, dx.hypot(dy) / 2.0 + r, r, dy.atan2(dx))
}
/// a corner that points up (and down)
pub fn tip(x: f32, y: f32, e: f32, rot: f32) -> Piece {
    let e = e.max(0.01);
    Piece { c: (x, y), b: (e, e), r: 0.2 * e, rot: FRAC_PI_4 + rot, ..Default::default() }
}
pub fn flow(k: f32, p: Piece) -> Piece {
    Piece { k, ..p }
}
pub fn ink(c: Rgb, p: Vec<Piece>) -> Layer {
    Layer { col: [c[0], c[1], c[2], 1.0], p }
}
pub fn thin(c: Rgb, a: f32, p: Vec<Piece>) -> Layer {
    Layer { col: [c[0], c[1], c[2], a], p }
}
pub fn smile(x: f32, y: f32, w: f32, t: f32) -> Vec<Piece> {
    vec![pill(x - w * 0.62, y - w * 0.16, w * 0.42, t, 0.55), pill(x, y, w * 0.42, t, 0.0), pill(x + w * 0.62, y - w * 0.16, w * 0.42, t, -0.55)]
}
/// up and down in the first `on` seconds of every `of`
pub fn now_and_then(t: f32, on: f32, of: f32) -> f32 {
    let u = t % of / on;
    if u < 1.0 { (PI * u).sin() } else { 0.0 }
}

pub fn dress(skin: Skin, h: &Head) -> Dress {
    let mut d = Dress::default();
    let ((mx, my), (bx, by), (hw, hh), inn, eye, ax) = (h.m, h.b, h.half, h.inn, h.eye, h.ax);
    // 1 for the small head, 2 for the wide one
    let s = hh / 20.0;
    let w = (TAU * h.beat).sin();
    let w2 = (TAU * h.beat * 2.0).sin();
    // the top, the side to the middle of the screen, where ears and a mouth are
    let (top, side, ex, y) = (by - hh, bx + inn * hw, ax * 1.5, by + 0.55 * hh);
    // both open the mouth, the own voice more
    let open = h.says.max(0.5 * h.hears * h.big);
    let twitch = 0.16 * h.hears + 0.05 * w;
    let both = [-1.0f32, 1.0];
    // the body's side this far down (of half its height): its corners are round
    let r = (hh * 0.92).min(hw);
    let rim = |v: f32| {
        let y = ((v * hh).abs() - (hh - r)).clamp(0.0, r);
        side - inn * (r - (r * r - y * y).sqrt())
    };
    match skin {
        Skin::No => {}
        _ if skin as u8 > Skin::Kirby as u8 => return crate::zoo::dress(skin, h),
        Skin::Cat => {
            let e = 6.4 * s;
            let ears = both.map(|q| (mx + q * ex, top + 0.18 * e, q * (twitch * if q == inn { 1.0 } else { 0.3 } - 0.03)));
            d.with.extend(ears.map(|(x, y, r)| flow(1.5 * s, tip(x, y, e, r))));
            d.on.push(ink(PINK, ears.map(|(x, y, r)| tip(x, y + 0.5 * s, e * 0.52, r)).to_vec()));
            // the tail, away from the edge, a wave runs through it
            let from = (rim(0.6) - inn * 1.5 * s, by + 0.6 * hh);
            let at = |f: f32| (from.0 + inn * (f * 4.3 - 0.35 * f * f) * s, from.1 - f * f * 1.15 * s + f * 0.8 * s * (TAU * h.beat - f * 0.5).sin() + f * s);
            for i in 0..4 {
                let (a, b) = (at(i as f32), at(i as f32 + 1.0));
                d.with.push(flow(1.5 * s, line(a, b, (2.1 - 0.22 * i as f32) * s)));
            }
            whiskers(&mut d, mx, y, ax, eye, s, w);
            let nose = y - 1.8 * s;
            d.on.push(ink(PINK, vec![pill(mx, nose, 1.5 * s, 1.0 * s, 0.0)]));
            d.on.push(ink(SNOW, both.map(|q| pill(mx + q * 1.35 * s, nose + 2.1 * s, 1.6 * s, 0.42 * s, q * 0.5)).to_vec()));
            if open > 0.05 {
                d.on.push(ink([0.8, 0.2, 0.3], vec![pill(mx, nose + (3.0 + 1.2 * open) * s, 1.7 * s, 2.0 * open * s, 0.0)]));
            }
            // it licks its lips
            let lick = h.big * now_and_then(h.long, 0.9, 5.3) * (1.0 - open);
            if lick > 0.05 {
                d.over.push(ink(PINK, vec![pill(mx + 2.6 * s * (h.long * 7.0).cos(), nose + 2.4 * s, 1.5 * s, 2.0 * lick * s, 0.3)]));
            }
        }
        Skin::Dog => {
            const EAR: Rgb = [0.4, 0.23, 0.12];
            let ears = both.map(|q| flow(0.0, pill(mx + q * (ex + 3.0 * s), top + 6.6 * s - 2.0 * twitch * s, 3.3 * s, 7.6 * s, -q * (0.2 + 0.5 * twitch.max(0.0)))));
            d.front.push((EAR, ears.to_vec()));
            // the tail beats twice as fast, and when it hears you
            let r = -inn * (0.55 + 0.5 * w2);
            d.with.push(flow(2.5 * s, pill(rim(0.35) + inn * 4.0 * s * r.cos(), by + 0.35 * hh + inn * 4.0 * s * r.sin(), 5.4 * s, 2.0 * s, r)));
            d.on.push(ink(CREAM, vec![pill(mx, y + 0.9 * s, 6.4 * s, 4.4 * s, 0.0)]));
            let pant = (1.4 + 0.5 * w + 2.2 * open) * s;
            d.on.push(ink(MAW, vec![pill(mx, y + 2.0 * s, 2.7 * s, (0.7 + 1.5 * open) * s, 0.0)]));
            d.out(PINK, vec![pill(mx + 0.4 * s, y + 2.0 * s + pant, 1.8 * s, 1.2 * s + pant, 0.0)]);
            d.over.push(ink(DARK, vec![pill(mx, y - 1.9 * s, 2.1 * s, 1.45 * s, 0.0)]));
        }
        Skin::Venom => {
            // threads that feel around
            for (i, (x, y0, r)) in [(-0.75f32, -0.8f32, -0.6f32), (0.1, -1.0, 0.1), (0.8, -0.78, 0.7)].into_iter().enumerate() {
                let a = r + 0.28 * (TAU * h.beat + i as f32 * 2.0).sin();
                let l = 4.6 * s;
                d.with.push(flow(4.0 * s, pill(mx + x * ex * 1.1 + l * a.sin(), by + y0 * hh - l * 0.5 * a.cos(), 1.15 * s, l, a)));
            }
            let a = 0.4 * w;
            d.with.push(flow(4.0 * s, pill(side + inn * 1.2 * s, by + 0.2 * hh, 6.8 * s, 1.2 * s, a)));
            let (wide, tall) = (ex * 1.12, (3.7 + 2.4 * open) * s);
            let y = y + 0.4 * s;
            d.over.push(ink(MAW, vec![pill(mx, y, wide, tall, 0.0)]));
            let n = 7;
            let step = 1.72 * wide / n as f32;
            let teeth = |up: bool, n: i32| (0..n).map(|i| {
                let x = (i as f32 - (n - 1) as f32 / 2.0) * step;
                let bend = (x / wide).powi(2) * tall * 0.75;
                tip(mx + x, if up { y - tall + bend } else { y + tall - bend }, step * 0.5, 0.0)
            }).collect::<Vec<_>>();
            d.over.push(ink(SNOW, teeth(true, n)));
            d.over.push(ink(SNOW, teeth(false, n - 1)));
            // a long tongue, out over the chin
            let at = |f: f32| (mx + inn * f * f * 0.5 * s + 0.4 * f * s * (TAU * h.beat - f * 0.7).sin(), y + (0.4 + f * (2.3 + 0.5 * open)) * s);
            let tongue = (0..4).map(|i| flow(1.0 * s, line(at(i as f32), at(i as f32 + 1.0), (1.8 - 0.25 * i as f32) * s)));
            d.out(RED, tongue.collect());
        }
        Skin::Crew => {
            d.behind.push((INK, vec![pill(side + inn * 1.6 * s, by + 1.5 * s, 4.6 * s, 0.52 * hh, 0.0)]));
            d.with.extend(both.map(|q| flow(1.0 * s, pill(mx + q * ex * 0.72, by + hh + 0.8 * s + 0.5 * s * q * w, 4.3 * s, 4.0 * s, 0.0))));
            let (vx, vw, vh) = (mx + inn * 0.8 * s, ax + eye * 0.92, eye * 0.86);
            d.on.push(ink([0.3, 0.34, 0.4], vec![pill(vx, my, vw + 0.8 * s, vh + 0.8 * s, 0.0)]));
            d.on.push(ink([0.6, 0.86, 0.94], vec![pill(vx, my, vw, vh, 0.0)]));
            d.on.push(ink([0.93, 0.99, 1.0], vec![pill(vx + inn * vw * 0.25, my - vh * 0.62, vw * 0.42, vh * 0.16, 0.0)]));
            if open > 0.04 {
                d.on.push(ink(RED, vec![pill(mx, y + 1.0 * s, 3.0 * s, 1.9 * open * s, 0.0)]));
            }
        }
        Skin::Boo => {
            d.with.push(flow(4.0 * s, tip(rim(0.75) + inn * 1.0 * s, by + 0.75 * hh, 3.2 * s, 0.2 * w)));
            let up = 1.0 - h.shy;
            for q in both {
                d.with.push(flow(3.0 * s, pill(bx + q * (hw + 0.8 * s), by + 0.05 * hh + 0.8 * s * w * q, 3.2 * s, 2.3 * s, -q * 0.5)));
            }
            d.on.push(ink(BLUSH, both.map(|q| pill(mx + q * (ax + eye * 0.35), my + eye * 0.86, 2.4 * s, 1.3 * s, 0.0)).to_vec()));
            let tall = (2.6 + 2.6 * open + 0.3 * w) * s * (0.35 + 0.65 * up);
            d.on.push(ink(MAW, vec![pill(mx, y + 1.0 * s, 4.6 * s, tall, 0.0)]));
            d.on.push(ink(PINK, vec![pill(mx, y + 1.0 * s + tall * 0.55, 2.5 * s, tall * 0.4, 0.0)]));
            d.on.push(ink(SNOW, both.map(|q| tip(mx + q * 2.7 * s, y + 1.0 * s - tall * 0.75, 1.15 * s, 0.0)).to_vec()));
            if h.shy > 0.03 {
                let (r, far) = (eye * 0.62, (1.0 - h.shy) * eye * 1.4);
                let hands = |more: f32| both.map(|q| pill(mx + q * (ax * 0.96 + far), my + far * 0.7, r + more, r * 1.1 + more, 0.0)).to_vec();
                d.over.push(ink([0.42, 0.44, 0.5], hands(0.45 * s)));
                d.over.push(ink([0.06, 0.06, 0.07], hands(0.0)));
            }
        }
        Skin::Slime => {
            d.wave = 0.5 * s * w;
            d.with.push(flow(7.0 * s, pill(bx + inn * (1.5 + 0.8 * w) * s, by + hh - 3.4 * s, hw + 1.6 * s, 3.6 * s, 0.0)));
            d.on.push(thin(TEAL, 0.75, vec![pill(mx - inn * ax * 0.2, top + 4.0 * s, ax * 0.9, 1.5 * s, 0.0)]));
            // bubbles rise in it
            d.on.push(thin(TEAL, 0.6, (0..4).map(|i| {
                let u = (h.beat + i as f32 * 0.25) % 1.0;
                ball(mx + ex * 1.25 * ((i * 5 % 4) as f32 / 1.5 - 1.0), by + hh * (0.8 - 1.4 * u), (0.9 + 0.35 * (i % 3) as f32) * s * (PI * u).sin())
            }).collect()));
            d.on.push(ink(TEAL, if open > 0.05 { vec![pill(mx, y, 2.8 * s, (0.5 + 2.4 * open) * s, 0.0)] } else { smile(mx, y, 3.2 * s, 0.5 * s) }));
        }
        Skin::Fox => {
            const FIRE: Rgb = [1.0, 0.5, 0.14];
            // nine of them, a fan
            let a = (rim(0.45) - inn * 3.0 * s, by + 0.45 * hh);
            let l = 15.5 * s.min(1.9);
            let tails = (0..9).map(|i| {
                let f = i as f32 - 4.0;
                let r = -0.55 + f * 0.235 + 0.075 * (TAU * h.beat + f * 0.6).sin();
                let l = l * (1.0 - 0.018 * f * f);
                (a.0 + inn * l * r.cos(), a.1 + l * r.sin(), inn * r, l)
            }).collect::<Vec<_>>();
            let t2 = 2.2 * s;
            d.behind.push((INK, tails.iter().map(|(x, y, r, l)| pill((a.0 + x) / 2.0, (a.1 + y) / 2.0, l * 0.5 + t2 * 0.6, t2, *r)).collect()));
            d.behind.push((FIRE, tails.iter().map(|(x, y, r, _)| pill(*x, *y, t2 * 1.3, t2 * 0.85, *r)).collect()));
            let e = 6.6 * s;
            let ears = both.map(|q| (mx + q * ex, top + 0.14 * e, q * (twitch - 0.02)));
            d.with.extend(ears.map(|(x, y, r)| flow(1.2 * s, tip(x, y, e, r))));
            d.on.push(ink(FIRE, ears.map(|(x, y, r)| tip(x, y + 0.5 * s, e * 0.5, r)).to_vec()));
            d.on.push(ink(FIRE, both.iter().flat_map(|q| [-1.0f32, 1.0].map(|v| pill(mx + q * (ax + eye * 0.42 + 1.2 * s), y - 1.4 * s + v * 1.2 * s, 2.0 * s, 0.5 * s, q * v * 0.2))).collect()));
            d.over.push(ink(FIRE, vec![pill(mx, y - 1.0 * s, 1.6 * s, 1.1 * s, 0.0)]));
            d.on.push(ink(SNOW, both.map(|q| pill(mx + q * 1.35 * s, y + 1.1 * s, 1.6 * s, 0.4 * s, q * 0.5)).to_vec()));
            if open > 0.05 {
                d.on.push(ink(MAW, vec![pill(mx, y + 2.8 * s, 1.8 * s, 2.0 * open * s, 0.0)]));
            }
        }
        Skin::Rabbit => {
            let (l, up) = ((8.6 * s).min(15.0), (5.6 * s).min(10.0));
            let ears = both.map(|q| {
                let r = q * (0.1 + twitch) + if q == inn { 0.12 * inn * (1.0 + w) } else { 0.0 };
                (mx + q * ax * 0.78 + l * r.sin(), top - up, r)
            });
            d.with.extend(ears.map(|(x, y, r)| flow(1.6 * s, pill(x, y, 2.9 * s, l, r))));
            d.on.push(ink([1.0, 0.7, 0.78], ears.map(|(x, y, r)| pill(x, y, 1.35 * s, l * 0.74, r)).to_vec()));
            d.on.push(ink(BLUSH, both.map(|q| pill(mx + q * (ax + eye * 0.3), y - 1.4 * s, 2.3 * s, 1.3 * s, 0.0)).to_vec()));
            // the nose never stops
            let nose = y - (2.0 + 0.25 * w2) * s;
            d.on.push(ink(PINK, vec![pill(mx, nose, 1.6 * s, 1.1 * s, 0.0)]));
            if open > 0.05 {
                d.on.push(ink(MAW, vec![pill(mx, nose + 3.4 * s, 2.5 * s, 2.4 * open * s, 0.0)]));
            }
            d.on.push(ink([0.35, 0.33, 0.38], vec![pill(mx, nose + 3.4 * s, 1.95 * s, 1.95 * s, 0.0)]));
            d.on.push(ink(SNOW, both.map(|q| pill(mx + q * 0.86 * s, nose + 3.4 * s, 0.7 * s, 1.6 * s, 0.0)).to_vec()));
        }
        Skin::Frog => {
            d.with.extend(both.map(|q| flow(2.0 * s, ball(mx + q * ax, my, eye * 0.52 + 4.4 * s))));
            d.on.push(ink([0.1, 0.24, 0.08], vec![pill(mx, by + 0.98 * hh, ax * 1.3, 0.34 * hh, 0.0)]));
            d.on.push(ink(BLUSH, both.map(|q| pill(mx + q * ex, y - 2.6 * s, 2.0 * s, 1.2 * s, 0.0)).to_vec()));
            let line = y - (1.0 - 0.2 * w) * s;
            d.on.push(ink([0.45, 0.85, 0.35], if open > 0.05 { vec![pill(mx, line, ax * 0.95, (0.5 + 2.8 * open) * s, 0.0)] } else { smile(mx, line, ax * 0.78, 0.55 * s) }));
            // something flew by
            let out = h.big * now_and_then(h.long, 0.42, 4.7);
            if out > 0.03 {
                let l = 34.0 * out;
                d.front.push((PINK, vec![pill(mx + inn * l * 0.5 * 1.9, line, l * 0.95, 1.5 * s, 0.0), flow(2.0 * s, ball(mx + inn * l * 1.9, line, 2.6 * s))]));
            }
        }
        Skin::Owl => {
            let e = 5.4 * s;
            d.with.extend(both.map(|q| flow(1.5 * s, tip(mx + q * (ex + 1.0 * s), top + 0.3 * e, e, q * (0.2 + twitch)))));
            d.behind.push((INK, vec![pill(side + inn * 0.6 * s, by + 0.25 * hh, 4.0 * s, 0.55 * hh, inn * (0.22 + 0.16 * w))]));
            let r = (eye * 0.94).min(ax * 0.98);
            d.on.push(ink([1.0, 0.72, 0.22], both.map(|q| Piece { line: 0.8 * s, ..ball(mx + q * ax, my, r) }).to_vec()));
            d.on.push(ink([0.5, 0.36, 0.16], [-1.0f32, 0.0, 1.0].map(|q| tip(mx + q * 5.0 * s, by + 0.84 * hh, 1.5 * s, 0.0)).to_vec()));
            d.over.push(ink([1.0, 0.62, 0.15], vec![tip(mx, my + eye * 0.62 + 0.6 * open * s, (1.9 + 0.7 * open) * s, 0.0)]));
        }
        Skin::Octopus => {
            for i in 0..5 {
                let f = i as f32 - 2.0;
                let r = 0.3 * (TAU * h.beat + f * 1.15).sin() - 0.12 * f;
                d.with.push(flow(2.4 * s, pill(mx + f * ex * 0.6 - 4.0 * s * r.sin(), by + hh + 1.4 * s, 2.5 * s, 4.8 * s, r)));
            }
            d.with.push(flow(2.4 * s, pill(rim(0.4) + inn * 2.6 * s, by + 0.36 * hh, 5.6 * s, 2.0 * s, -inn * (0.45 + 0.35 * w))));
            d.on.push(ink(LILAC, vec![ball(mx - ex, top + 5.0 * s, 1.7 * s), ball(mx - ex * 0.55, top + 3.0 * s, 1.0 * s), ball(mx + ex * 0.9, top + 4.4 * s, 1.3 * s)]));
            d.on.push(ink(BLUSH, both.map(|q| pill(mx + q * (ax + eye * 0.3), y - 0.6 * s, 2.3 * s, 1.2 * s, 0.0)).to_vec()));
            let r = (1.7 + 1.6 * open + 0.15 * w) * s;
            d.on.push(ink(LILAC, vec![ball(mx, y, r + 0.8 * s)]));
            d.on.push(ink([0.16, 0.05, 0.2], vec![ball(mx, y, r)]));
        }
        Skin::Dragon => {
            // a wing, a tail with a point
            let r = inn * (-0.5 + 0.3 * w);
            d.behind.push((INK, vec![
                pill(side + inn * 3.0 * s, by - 0.3 * hh, 6.4 * s, 2.7 * s, r - inn * 0.4),
                flow(2.0 * s, pill(side + inn * 3.4 * s, by - 0.04 * hh, 5.6 * s, 2.3 * s, r)),
                flow(2.0 * s, pill(side + inn * 2.4 * s, by + 0.18 * hh, 4.6 * s, 2.0 * s, r + inn * 0.4)),
            ]));
            d.with.push(flow(2.5 * s, pill(rim(0.7) + inn * 2.6 * s, by + 0.7 * hh, 6.4 * s, 1.8 * s, -inn * 0.2)));
            d.front.push(([0.95, 0.75, 0.3], vec![tip(rim(0.7) + inn * 9.6 * s, by + 0.7 * hh - 1.8 * s, 2.3 * s, 0.3 * w)]));
            d.front.push((CREAM, both.map(|q| pill(mx + q * ex * 0.92, top - 1.0 * s, 1.5 * s, 3.7 * s, q * 0.42)).to_vec()));
            d.on.push(ink([0.05, 0.26, 0.2], vec![pill(mx, by + 0.98 * hh, ax * 1.2, 0.32 * hh, 0.0)]));
            d.on.push(ink(TEAL, both.map(|q| ball(mx + q * 1.9 * s, y - 2.6 * s, 0.7 * s)).to_vec()));
            d.on.push(ink(TEAL, if open > 0.05 { vec![pill(mx, y + 0.6 * s, 3.6 * s, (0.5 + 2.2 * open) * s, 0.0)] } else { smile(mx, y + 0.6 * s, 3.0 * s, 0.5 * s) }));
            // fire: with every loud word, and now and then for nothing
            let fire = h.big * h.says.max(now_and_then(h.long, 1.1, 6.1)) * if h.says > 0.0 { ((h.says - 0.35) / 0.4).clamp(0.0, 1.0) } else { 1.0 };
            if fire > 0.04 {
                let blaze = |k: f32| (0..5).map(|i| {
                    let f = i as f32;
                    let u = 0.78 + 0.22 * (h.long * 23.0 + f * 1.9).sin();
                    flow(3.0 * s, ball(mx + inn * (3.0 + f * 5.6 * fire) * s, y + 0.8 * s * (h.long * 17.0 + f * 1.3).sin() - 0.25 * f * s, (1.3 + 0.62 * f) * s * fire * u * k))
                }).collect::<Vec<_>>();
                d.out([1.0, 0.42, 0.08], blaze(1.0));
                d.over.push(ink([1.0, 0.86, 0.3], blaze(0.52)));
            }
        }
        Skin::NoFace => {
            // a hand comes out, and offers something
            d.with.push(flow(3.0 * s, pill(rim(0.42) + inn * 2.4 * s, by + (0.42 - 0.06 * w) * hh, 4.6 * s, 1.7 * s, -inn * 0.5)));
            d.front.push(([1.0, 0.8, 0.25], vec![ball(rim(0.42) + inn * 6.8 * s, by + 0.42 * hh - (3.6 + 0.8 * w) * s, 1.3 * s), ball(rim(0.42) + inn * 4.6 * s, by + 0.42 * hh - (4.4 - 0.6 * w) * s, 1.0 * s)]));
            d.on.push(ink([0.95, 0.94, 0.92], vec![Piece { r: 0.56 * hh, ..pill(mx, my + 0.12 * hh, ax + eye * 0.74, 0.82 * hh, 0.0) }]));
            d.on.push(ink([0.55, 0.32, 0.6], both.iter().flat_map(|q| [tip(mx + q * ax, my - eye * 0.72, 1.35 * s, 0.0), pill(mx + q * ax, my + eye * 0.78, 0.8 * s, 2.4 * s, 0.0)]).collect()));
            d.on.push(ink(DARK, vec![pill(mx, y + 1.2 * s, 2.7 * s, (0.6 + 2.0 * open) * s, 0.0)]));
        }
        Skin::Kirby => {
            d.behind.push(([0.86, 0.15, 0.3], both.map(|q| pill(mx + q * ex * 0.8, by + hh + 0.6 * s, 5.4 * s, 3.2 * s, q * 0.12 * (1.0 + w))).to_vec()));
            d.with.push(flow(2.0 * s, pill(side + inn * 1.4 * s, by + 0.12 * hh, 3.9 * s, 2.9 * s, inn * 0.35 * w)));
            d.on.push(ink(BLUSH, both.map(|q| pill(mx + q * (ax + eye * 0.42), my + eye * 0.74, 2.5 * s, 1.35 * s, 0.0)).to_vec()));
            // it takes in whatever it hears
            let r = (0.9 + 2.6 * h.says + 4.4 * h.hears * h.big) * s;
            d.on.push(ink(MAW, vec![pill(mx, y + 0.8 * s, r.max(1.7 * s), r, 0.0)]));
            if r > 2.4 * s {
                d.on.push(ink([0.95, 0.35, 0.45], vec![pill(mx, y + 0.8 * s + r * 0.55, r * 0.62, r * 0.36, 0.0)]));
            }
        }
        _ => {}
    }
    d
}

fn whiskers(d: &mut Dress, mx: f32, y: f32, ax: f32, eye: f32, s: f32, w: f32) {
    let p = [-1.0f32, 1.0].iter().flat_map(|q| [-1.0f32, 1.0].map(|v| pill(mx + q * (ax + eye * 0.24 + 3.4 * s), y - 1.0 * s + v * 1.5 * s, 3.0 * s, 0.34 * s, q * v * 0.16 + 0.05 * w)));
    d.on.push(ink([0.62, 0.62, 0.68], p.collect()));
}

impl Dress {
    /// not all there yet: small, and close to `to`
    pub fn grown(mut self, on: f32, to: (f32, f32)) -> Dress {
        let on = on.clamp(0.0, 1.2);
        if on > 0.995 && on < 1.005 {
            return self;
        }
        let near = |v: f32, m: f32| m + (v - m) * (0.62 + 0.38 * on);
        for q in self.all() {
            q.c = (near(q.c.0, to.0), near(q.c.1, to.1));
            (q.b, q.r) = (((q.b.0 * on).max(0.01), (q.b.1 * on).max(0.01)), q.r * on);
            q.k *= on;
            q.line *= on;
        }
        self.wave *= on;
        self
    }
    pub fn all(&mut self) -> impl Iterator<Item = &mut Piece> {
        let own = self.behind.iter_mut().chain(&mut self.front).flat_map(|l| l.1.iter_mut());
        own.chain(&mut self.with).chain(self.on.iter_mut().chain(&mut self.over).flat_map(|l| l.p.iter_mut()))
    }
    /// over the body, and on past its edge
    pub fn out(&mut self, c: Rgb, p: Vec<Piece>) {
        self.over.push(ink(c, p.clone()));
        self.front.push((c, p));
    }
    pub fn add(&mut self, o: Dress) {
        self.behind.extend(o.behind);
        self.front.extend(o.front);
        self.with.extend(o.with);
        self.on.extend(o.on);
        self.over.extend(o.over);
        self.wave += o.wave;
    }
}

// ---- asked for ----------------------------------------------------------------------

/// "biến thành mèo đi", as the server writes it down; "thôi, về bình thường"
pub fn wanted(text: &str) -> Option<Skin> {
    let t = text.to_lowercase();
    let t = format!(" {} ", t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
    let has = |l: &[&str]| l.iter().any(|w| t.contains(&format!(" {w} ")));
    if has(&["trở lại bình thường", "trở về bình thường", "về bình thường", "về lại bình thường", "về lại như cũ", "biến lại như cũ", "hết biến hình", "thôi biến hình", "thôi làm mèo", "thôi làm chó"]) {
        return Some(Skin::No);
    }
    const TURN: [&str; 14] = ["biến thành", "biến ra", "biến hình thành", "hoá thành", "hóa thành", "hoá thân", "hóa thân", "biến sang", "đổi thành", "giả làm", "làm con", "giả con", "thành con", "đóng vai"];
    let from = TURN.iter().filter_map(|w| t.find(&format!(" {w} ")).map(|a| a + w.len() + 1)).max()?;
    let t = &t[from..];
    const CALLED: [(Skin, &[&str]); 42] = [
        // (names with another's in them first)
        (Skin::Alien, &["người ngoài hành tinh", "alien"]),
        (Skin::Penguin, &["chim cánh cụt", "cánh cụt", "penguin"]),
        (Skin::Robot, &["người máy", "rô bốt", "robot"]),
        (Skin::Imp, &["quỷ con", "quỷ", "ác quỷ", "tiểu quỷ"]),
        (Skin::Angel, &["thiên thần", "thiên sứ"]),
        (Skin::Wizard, &["phù thuỷ", "phù thủy", "pháp sư"]),
        (Skin::Unicorn, &["kỳ lân", "kì lân", "unicorn"]),
        (Skin::Deer, &["tuần lộc", "con hươu", "hươu", "nai"]),
        (Skin::Cactus, &["xương rồng", "cây xương rồng"]),
        (Skin::Sprout, &["mầm cây", "cái cây", "cây con"]),
        (Skin::Snail, &["ốc sên", "ốc"]),
        (Skin::Cloud, &["đám mây", "mây"]),
        (Skin::Flame, &["đốm lửa", "ngọn lửa", "lửa"]),
        (Skin::Hedgehog, &["nhím", "con nhím"]),
        (Skin::Pumpkin, &["bí ngô", "bí đỏ"]),
        (Skin::Mushroom, &["nấm", "cây nấm"]),
        (Skin::Shark, &["cá mập", "shark"]),
        (Skin::Spider, &["nhện", "con nhện"]),
        (Skin::Rooster, &["gà trống", "gà"]),
        (Skin::Cow, &["bò sữa", "bò"]),
        (Skin::Lion, &["sư tử"]),
        (Skin::Monkey, &["khỉ", "con khỉ"]),
        (Skin::Bear, &["gấu", "con gấu"]),
        (Skin::Pig, &["heo", "lợn"]),
        (Skin::Bee, &["ong", "con ong"]),
        (Skin::Bat, &["dơi", "con dơi"]),
        (Skin::Duck, &["vịt", "con vịt"]),
        (Skin::Ninja, &["ninja", "nin ja"]),
        (Skin::Crew, &["among us", "amông ớt", "a mông ớt", "ơ mông ớt", "ờ mông ớt", "a mong us", "among", "phi hành gia", "crewmate", "impostor"]),
        (Skin::Venom, &["venom", "vê nôm", "ve nom", "vơ nơm", "vê nom", "ve nôm", "vờ nơm", "vernom"]),
        (Skin::NoFace, &["vô diện", "vô diệm", "no face", "noface", "kaonashi"]),
        (Skin::Kirby, &["kirby", "kơ bi", "cơ bi", "kờ bi", "ca bi", "kíp bi", "cục hồng"]),
        (Skin::Slime, &["slime", "sờ lai", "xì lai", "si lai", "xờ lai", "sì lai", "thạch"]),
        (Skin::Fox, &["cáo", "hồ ly", "hồ li", "chín đuôi", "cửu vĩ", "kurama"]),
        (Skin::Octopus, &["bạch tuộc", "mực"]),
        (Skin::Dragon, &["rồng", "khủng long"]),
        (Skin::Rabbit, &["thỏ"]),
        (Skin::Frog, &["ếch", "cóc", "nhái"]),
        (Skin::Owl, &["cú", "cú mèo", "chim cú"]),
        (Skin::Boo, &["ma", "con ma", "boo", "bu"]),
        (Skin::Cat, &["mèo", "miu"]),
        (Skin::Dog, &["chó", "cún", "cẩu"]),
    ];
    CALLED.iter().find(|c| c.1.iter().any(|w| t.contains(&format!(" {w} ")))).map(|c| c.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asked_for_by_name() {
        for (t, s) in [
            ("Biến thành mèo đi", Some(Skin::Cat)), ("m biến thành con chó coi", Some(Skin::Dog)), ("hoá thân Venom", Some(Skin::Venom)), ("biến thành Among Us đi", Some(Skin::Crew)),
            ("giả làm con cú mèo", Some(Skin::Owl)), ("Biến ra cáo chín đuôi", Some(Skin::Fox)), ("về bình thường đi", Some(Skin::No)), ("con mèo nhà t dễ thương", None), ("biến đi", None),
            ("biến thành con ma đi", Some(Skin::Boo)), ("mở nhạc đi", None), ("biến thành Vô Diện", Some(Skin::NoFace)),
        ] {
            assert_eq!(wanted(t), s, "{t}");
        }
        assert!(ALL.iter().all(|s| Skin::named(s.name) == Some(s.skin) && s.skin.spec().name == s.name));
        assert!(ALL.iter().all(|s| wanted(&format!("biến thành {}", s.vi)) == Some(s.skin)));
    }

    /// no layer has more than the GPU takes, and a round ends where it began
    #[test]
    fn a_round_and_not_too_much() {
        for sp in ALL {
            for (half, eye, ax, big) in [((24.0, 19.5), 8.6, 7.7, 0.0), ((63.0, 40.0), 34.5, 27.0, 1.0)] {
                let h = |beat: f32, long: f32, v: f32| Head { m: (100.0, 100.0), b: (103.0, 100.0), half, inn: -1.0, eye, ax, beat, long, big, says: v, hears: v, shy: v };
                for k in 0..200 {
                    let d = dress(sp.skin, &h(k as f32 / 40.0 % 1.0, k as f32 * 0.05, (k % 7) as f32 / 6.0));
                    assert!(d.with.len() <= 7, "{}: {} flow into it", sp.name, d.with.len());
                    assert!(d.behind.iter().chain(&d.front).all(|l| l.1.len() <= 9) && d.on.iter().chain(&d.over).all(|l| l.p.len() <= 14), "{}", sp.name);
                    assert!(d.behind.iter().chain(&d.front).flat_map(|l| &l.1).chain(&d.with).all(|p| p.c.0.is_finite() && p.b.0 > 0.0 && p.b.1 > 0.0 && p.r > 0.0));
                }
                let (a, b) = (dress(sp.skin, &h(0.0, 0.0, 0.0)), dress(sp.skin, &h(1.0, 0.0, 0.0)));
                for (p, q) in a.with.iter().zip(&b.with) {
                    assert!((p.c.0 - q.c.0).abs() < 0.01 && (p.c.1 - q.c.1).abs() < 0.01 && (p.rot - q.rot).abs() < 0.01, "{}", sp.name);
                }
            }
        }
    }
}
