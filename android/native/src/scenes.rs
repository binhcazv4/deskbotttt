//! Eyes that are drawn: the drop of each eye flows out into strokes, and those
//! into a sign, a game, a little story, and back into a drop. Here are the pen
//! and the paper; what is drawn is in signs.rs, shows.rs and acts.rs.
//!
//! All sizes are in widths of an eye (the plain eye is 1 wide and 1.38 high), so
//! that a scene is the same on the small head and on the wide face. x goes to
//! the right, y down. Strokes are counted from their own eye, everything else
//! from the middle of the face.
use crate::feel::{smooth, Go, Mark, Pose, REST};
use crate::morph_engine::{Layer, Piece};
use crate::{acts, shows, signs};
use std::f32::consts::TAU;

pub type Rgb = [f32; 3];
pub type At = (f32, f32);
/// strokes of one eye: the GPU takes 16 pieces, one is the drop itself
pub const MOST: usize = 12;
/// a line, a bold one
pub const T: f32 = 0.13;
pub const B: f32 = 0.19;

pub const WHITE: Rgb = [1.0; 3];
pub const BLACK: Rgb = [0.0; 3];
pub const RED: Rgb = [1.0, 0.25, 0.22];
pub const ORANGE: Rgb = [1.0, 0.55, 0.16];
pub const GOLD: Rgb = [1.0, 0.82, 0.34];
pub const GREEN: Rgb = [0.4, 0.95, 0.5];
pub const MINT: Rgb = [0.42, 1.0, 0.78];
pub const SKY: Rgb = [0.42, 0.75, 1.0];
pub const BLUE: Rgb = [0.3, 0.5, 1.0];
pub const PURPLE: Rgb = [0.74, 0.52, 1.0];
pub const PINK: Rgb = [1.0, 0.45, 0.6];
pub const GREY: Rgb = [0.56, 0.59, 0.65];
pub const DARK: Rgb = [0.2, 0.21, 0.25];
pub const CREAM: Rgb = [1.0, 0.88, 0.7];

/// shapes of the engine's atlas
pub const HEART: u8 = 3;
pub const STAR: u8 = 5;
pub const DROP: u8 = 13;
pub const SPARK: u8 = 15;
pub const NOTE: u8 = 28;
pub const DIGIT: u8 = 31;
pub const ASK: u8 = 41;
pub const BANG: u8 = 42;
pub const ZED: u8 = 43;

/// from one place to another, half this thick
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Stroke {
    pub a: At,
    pub b: At,
    pub r: f32,
}

/// What one eye is drawn with. No stroke: it stays the drop it is
#[derive(Clone, Copy, Default, Debug)]
pub struct Pen {
    pub s: [Stroke; MOST],
    pub n: usize,
    /// how much its strokes flow into each other
    pub flow: f32,
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// 0 until `a`, 1 from `b` on
pub fn go(t: f32, a: f32, b: f32) -> f32 {
    smooth((t - a) / (b - a))
}
/// 1 from `a` to `b`, `e` seconds up and down
pub fn win(t: f32, a: f32, b: f32, e: f32) -> f32 {
    smooth((t - a) / e) * smooth((b - t) / e)
}
/// a throw: 0 at 0 and 1, 1 in the middle, nothing outside
pub fn hop(u: f32) -> f32 {
    if (0.0..=1.0).contains(&u) { 4.0 * u * (1.0 - u) } else { 0.0 }
}
/// so many times a second
pub fn osc(t: f32, f: f32) -> f32 {
    (TAU * f * t).sin()
}
/// back and forth, -1..1, straight
pub fn zig(u: f32) -> f32 {
    4.0 * ((u + 0.75).rem_euclid(1.0) - 0.5).abs() - 1.0
}
/// it swings out: 1 at 0, then around 0
pub fn ring(t: f32, f: f32, k: f32) -> f32 {
    if t < 0.0 { 0.0 } else { (-k * t).exp() * (TAU * f * t).cos() }
}
/// it is struck: 0 at 0, swings out and comes to rest
pub fn wob(t: f32, f: f32, k: f32) -> f32 {
    if t < 0.0 { 0.0 } else { (-k * t).exp() * (TAU * f * t).sin() }
}
/// always the same number for the same number, 0..1
pub fn dice(n: f32) -> f32 {
    ((n * 12.9898).sin() * 43758.547).fract().abs()
}
/// degrees
pub fn dir(a: f32) -> At {
    let (s, c) = a.to_radians().sin_cos();
    (c, s)
}

impl Pen {
    pub fn line(&mut self, a: At, b: At, r: f32) {
        if self.n < MOST {
            self.s[self.n] = Stroke { a, b, r };
            self.n += 1;
        }
    }
    pub fn dot(&mut self, c: At, r: f32) {
        self.line(c, c, r);
    }
    /// like an eye: half this wide and high
    pub fn pill(&mut self, c: At, w: f32, h: f32) {
        if h >= w { self.line((c.0, c.1 - h + w), (c.0, c.1 + h - w), w) } else { self.line((c.0 - w + h, c.1), (c.0 + w - h, c.1), h) }
    }
    pub fn path(&mut self, p: &[At], r: f32) {
        for w in p.windows(2) {
            self.line(w[0], w[1], r);
        }
    }
    /// degrees, 0 to the right, 90 down
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, c: At, w: f32, h: f32, from: f32, to: f32, n: usize, r: f32) {
        let at = |k: usize| {
            let d = dir(mix(from, to, k as f32 / n as f32));
            (c.0 + w * d.0, c.1 + h * d.1)
        };
        for k in 0..n {
            self.line(at(k), at(k + 1), r);
        }
    }
    /// what is there so far: turned (degrees), scaled, moved
    pub fn turn(&mut self, a: f32) {
        let (c, s) = dir(a);
        self.each(|p| (p.0 * c - p.1 * s, p.0 * s + p.1 * c));
    }
    pub fn scale(&mut self, x: f32, y: f32) {
        self.each(|p| (p.0 * x, p.1 * y));
    }
    pub fn shift(&mut self, x: f32, y: f32) {
        self.each(|p| (p.0 + x, p.1 + y));
    }
    pub fn thick(&mut self, k: f32) {
        self.s[..self.n].iter_mut().for_each(|s| s.r *= k);
    }
    fn each(&mut self, f: impl Fn(At) -> At) {
        for s in &mut self.s[..self.n] {
            (s.a, s.b) = (f(s.a), f(s.b));
        }
    }
    /// the drop it is by itself
    pub fn plain(&mut self) {
        self.pill((0.0, 0.0), 0.5, 0.69);
    }
    /// all strokes: those not used are points at the last one's end
    fn full(&self) -> [Stroke; MOST] {
        let mut s = self.s;
        let last = if self.n == 0 { Stroke { a: (0.0, -0.19), b: (0.0, 0.19), r: 0.5 } } else { s[self.n - 1] };
        let end = if self.n == 0 { last } else { Stroke { a: last.b, ..last } };
        s[self.n..].fill(end);
        s
    }
    /// on the way from another drawing to this one
    pub fn from(&self, was: &Pen, k: f32) -> Pen {
        if k >= 1.0 || self.n + was.n == 0 {
            return *self;
        }
        let (a, b) = (was.full(), self.full());
        let p = |a: At, b: At| (mix(a.0, b.0, k), mix(a.1, b.1, k));
        let mut s = b;
        for (s, a) in s.iter_mut().zip(a) {
            *s = Stroke { a: p(a.a, s.a), b: p(a.b, s.b), r: mix(a.r, s.r, k) };
        }
        Pen { s, n: MOST, flow: mix(was.flow, self.flow, k) }
    }
}

/// What a scene may know: how far each eye is from the middle, 1 on the wide
/// face and 0 on the small head, where the middle of the screen is (-1 or 1),
/// the last frame's seconds
#[derive(Clone, Copy, Debug)]
pub struct Cue {
    pub a: f32,
    pub big: f32,
    pub inn: f32,
    pub dt: f32,
}

/// The paper: both eyes, their colours, what is around them, how it all moves
#[derive(Clone, Debug)]
pub struct Sheet {
    pub eye: [Pen; 2],
    pub col: [Rgb; 2],
    pub more: Vec<Layer>,
    pub pose: Pose,
    /// the body is struck, this hard; from below
    pub hit: f32,
    pub kick: f32,
    /// how far a jump goes, dp; how far each eye is from the middle
    high: f32,
    a: f32,
}

impl Default for Sheet {
    fn default() -> Self {
        Sheet { eye: Default::default(), col: [WHITE; 2], more: Vec::new(), pose: REST, hit: 0.0, kick: 0.0, high: 16.0, a: 1.0 }
    }
}

impl Sheet {
    /// both eyes, one the mirror of the other: -1 for the left one, 1 for the
    /// right one
    pub fn both(&mut self, f: impl Fn(&mut Pen, f32)) {
        f(&mut self.eye[0], -1.0);
        f(&mut self.eye[1], 1.0);
    }
    /// what is drawn so far becomes what `f` draws, this far (0..1)
    pub fn into(&mut self, k: f32, f: impl Fn(&mut Pen, f32)) {
        if k <= 0.0 {
            return;
        }
        for (n, q) in [(0, -1.0), (1, 1.0)] {
            let mut p = Pen { flow: self.eye[n].flow, ..Default::default() };
            f(&mut p, q);
            self.eye[n] = p.from(&self.eye[n], k);
        }
    }
    pub fn tint(&mut self, c: Rgb) {
        self.col = [c; 2];
    }
    /// how far each eye is from the middle
    pub fn apart(&self) -> f32 {
        self.a
    }
    /// this eye is not there
    pub fn hide(&mut self, n: usize) {
        self.eye[n] = Pen { n: 1, ..Default::default() };
    }
    pub fn bare(&mut self) {
        self.hide(0);
        self.hide(1);
    }
    /// smaller drops, moved: for eyes that watch what happens
    pub fn watch(&mut self, x: f32, y: f32, k: f32) {
        self.both(|p, _| {
            p.pill((0.0, 0.0), 0.5 * k, 0.69 * k);
            p.shift(x, y);
        });
    }

    // ---- around the eyes: a new colour is a new layer
    pub fn ink(&mut self, c: Rgb, a: f32) -> &mut Self {
        self.more.push(Layer { col: [c[0], c[1], c[2], a.clamp(0.0, 1.0)], p: Vec::with_capacity(8) });
        self
    }
    fn put(&mut self, p: Piece) -> &mut Self {
        if self.more.last().is_none_or(|l| l.p.len() >= 15) {
            let c = self.more.last().map_or([1.0; 4], |l| l.col);
            self.more.push(Layer { col: c, p: Vec::with_capacity(8) });
        }
        if let Some(l) = self.more.last_mut() {
            l.p.push(p);
        }
        self
    }
    pub fn dot(&mut self, x: f32, y: f32, r: f32) -> &mut Self {
        self.oval(x, y, r, r, 0.0)
    }
    pub fn oval(&mut self, x: f32, y: f32, w: f32, h: f32, turn: f32) -> &mut Self {
        let (w, h) = (w.max(0.0), h.max(0.0));
        self.put(Piece { c: (x, y), b: (w, h), r: w.min(h), rot: turn.to_radians(), ..Default::default() })
    }
    /// a box with round corners
    pub fn slab(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, turn: f32) -> &mut Self {
        let (w, h) = (w.max(0.0), h.max(0.0));
        self.put(Piece { c: (x, y), b: (w, h), r: r.min(w).min(h), rot: turn.to_radians(), ..Default::default() })
    }
    /// only its edge, this thick
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, line: f32) -> &mut Self {
        self.put(Piece { c: (x, y), b: (w.max(0.0), h.max(0.0)), r: r.min(w).min(h).max(0.0), line, ..Default::default() })
    }
    pub fn line(&mut self, a: At, b: At, r: f32) -> &mut Self {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        self.put(Piece { c: ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), b: (dx.hypot(dy) / 2.0 + r, r), r, rot: dy.atan2(dx), ..Default::default() })
    }
    pub fn path(&mut self, p: &[At], r: f32) -> &mut Self {
        for w in p.windows(2) {
            self.line(w[0], w[1], r);
        }
        self
    }
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, x: f32, y: f32, w: f32, h: f32, from: f32, to: f32, n: usize, r: f32) -> &mut Self {
        for k in 0..n {
            let (a, b) = (dir(mix(from, to, k as f32 / n as f32)), dir(mix(from, to, (k + 1) as f32 / n as f32)));
            self.line((x + w * a.0, y + h * a.1), (x + w * b.0, y + h * b.1), r);
        }
        self
    }
    /// a shape of the atlas, this high
    pub fn cell(&mut self, c: u8, x: f32, y: f32, size: f32, turn: f32) -> &mut Self {
        // (g is half of it)
        let g = (size * 0.48).max(0.001);
        self.put(Piece { c: (x, y), b: (g * 0.5, g * 0.5), r: g * 0.5, s: [(c, 1.0), (0, 0.0)], g: (g, g), rot: turn.to_radians(), ..Default::default() })
    }
    /// what was drawn with this colour flows together
    pub fn flow(&mut self, k: f32) -> &mut Self {
        if let Some(l) = self.more.last_mut() {
            l.p.iter_mut().for_each(|p| p.k = k);
        }
        self
    }
    /// all of it around the eyes, moved
    pub fn move_all(&mut self, x: f32, y: f32) {
        self.more.iter_mut().flat_map(|l| &mut l.p).for_each(|p| p.c = (p.c.0 + x, p.c.1 + y));
    }

    // ---- the body
    /// it jumps so high (1: as high as it likes), and lands on its feet
    pub fn up(&mut self, v: f32) {
        self.pose.by -= v * self.high;
    }
    /// flat (> 0) or tall (< 0), with its feet on the ground
    pub fn flat(&mut self, q: f32) {
        self.pose.bq += q;
    }
    /// towards the middle of the screen
    pub fn step(&mut self, v: f32) {
        self.pose.bx += v * self.high;
    }
    pub fn look(&mut self, x: f32, y: f32) {
        for d in &mut self.pose.d {
            *d = (d.0 + x, d.1 + y);
        }
    }
    pub fn size(&mut self, w: f32, h: f32) {
        for s in &mut self.pose.s {
            *s = (s.0 * w, s.1 * h);
        }
    }
    pub fn shut(&mut self, v: f32) {
        self.pose.shut = [v; 2];
    }
    /// struck at that moment; from below
    pub fn hits(&mut self, c: &Cue, t: f32, at: f32, hard: f32) {
        if t >= at && t - c.dt < at {
            self.hit = hard;
        }
    }
    pub fn kicks(&mut self, c: &Cue, t: f32, at: f32, hard: f32) {
        if t >= at && t - c.dt < at {
            self.kick = hard;
        }
    }
}

pub struct Scene {
    pub name: &'static str,
    /// as the user calls it
    pub vi: &'static str,
    /// what it goes with: the server's feelings and a few more words (`with`)
    pub fits: &'static str,
    pub go: Go,
    pub amp: f32,
    pub mark: Mark,
    /// one round of it, seconds; 0: a face that stays
    pub secs: f32,
    /// good on the small head too
    pub small: bool,
    pub draw: fn(&mut Sheet, f32, &Cue),
}

impl Scene {
    pub const fn new(name: &'static str, vi: &'static str, fits: &'static str, secs: f32, draw: fn(&mut Sheet, f32, &Cue)) -> Scene {
        Scene { name, vi, fits, go: Go::Still, amp: 1.0, mark: Mark::No, secs, small: true, draw }
    }
    pub const fn go(self, go: Go, amp: f32) -> Scene {
        Scene { go, amp, ..self }
    }
    pub const fn mark(self, mark: Mark) -> Scene {
        Scene { mark, ..self }
    }
    /// too fine for the small head
    pub const fn wide(self) -> Scene {
        Scene { small: false, ..self }
    }
}

pub const N: usize = signs::ALL.len() + shows::ALL.len() + acts::ALL.len();

/// signs, shows, acts, one after the other
pub const fn scene(n: usize) -> &'static Scene {
    let (a, b) = (signs::ALL.len(), shows::ALL.len());
    if n < a {
        &signs::ALL[n]
    } else if n < a + b {
        &shows::ALL[n - a]
    } else {
        &acts::ALL[n - a - b]
    }
}
pub fn all() -> impl Iterator<Item = &'static Scene> {
    (0..N).map(scene)
}
/// the scenes that go with that: their numbers
pub fn with(what: &str) -> impl Iterator<Item = usize> + '_ {
    (0..N).filter(move |n| scene(*n).fits.split(' ').any(|w| w == what))
}

/// The scene `t` seconds after it began, on `s`
pub fn play(s: &mut Sheet, n: usize, t: f32, c: &Cue) {
    let x = scene(n);
    s.eye = Default::default();
    s.more.clear();
    (s.col, s.hit, s.kick, s.high, s.a) = ([WHITE; 2], 0.0, 0.0, mix(6.5, 16.0, c.big), c.a);
    s.pose = x.go.pose(t, x.amp);
    for p in &mut s.eye {
        p.flow = 0.015;
    }
    (x.draw)(s, t, c);
}

/// How far the eyes are drawn, on their way from one drawing to the next
#[derive(Default)]
pub struct Easel {
    /// 0: the plain eyes, 1: all strokes
    pub on: crate::island::Spring,
    now: Option<usize>,
    sheet: Sheet,
    /// what was there before, and how far it is this one (0..1)
    was: ([Pen; 2], [Rgb; 2], Pose),
    old: Vec<Layer>,
    k: f32,
    t: f32,
}

impl Easel {
    /// `n`: what to draw now, if anything; `runs`: it moves. True while anything
    /// changes
    pub fn step(&mut self, dt: f32, n: Option<usize>, runs: bool, c: &Cue) -> bool {
        let mut go = false;
        // (a story that is over begins again)
        let again = n.is_some() && n == self.now && scene(n.unwrap_or(0)).secs > 0.0 && self.t >= scene(n.unwrap_or(0)).secs;
        if n.is_some() && n != self.now || again {
            // from what is there now, wherever that is
            if self.on.x > 0.02 && self.now.is_some() {
                self.was = ([self.pen(0), self.pen(1)], [self.tint(0), self.tint(1)], self.pose());
                self.old = std::mem::take(&mut self.sheet.more);
                self.k = 0.0;
            } else {
                self.k = 1.0;
            }
            (self.now, self.t) = (n, 0.0);
        }
        go |= self.on.to(dt, if n.is_some() { 1.0 } else { 0.0 }, 15.0, 1.0, 0.004);
        if n.is_none() && self.on.x < 0.01 {
            if self.now.take().is_some() {
                self.sheet = Sheet::default();
                self.old = Vec::new();
            }
            return go;
        }
        if self.k < 1.0 {
            self.k = (self.k + dt / 0.26).min(1.0);
            if self.k >= 1.0 {
                self.old = Vec::new();
            }
            go = true;
        }
        if let Some(x) = self.now {
            // (one that stays needs no more frames once it stands)
            let moves = runs && n.is_some();
            if moves || self.t == 0.0 {
                play(&mut self.sheet, x, self.t, &Cue { dt, ..*c });
                self.t += if moves { dt } else { 0.0 };
                go |= moves;
            } else {
                (self.sheet.hit, self.sheet.kick) = (0.0, 0.0);
            }
        }
        go
    }
    /// nothing is drawn at all
    pub fn idle(&self) -> bool {
        self.now.is_none()
    }
    /// struck: from the side, from below
    pub fn struck(&self) -> (f32, f32) {
        (self.sheet.hit, self.sheet.kick)
    }
    pub fn pose(&self) -> Pose {
        if self.k >= 1.0 { self.sheet.pose } else { Pose::mix(&self.was.2, &self.sheet.pose, smooth(self.k)) }
    }
    pub fn pen(&self, n: usize) -> Pen {
        self.sheet.eye[n].from(&self.was.0[n], smooth(self.k))
    }
    pub fn tint(&self, n: usize) -> Rgb {
        let k = smooth(self.k);
        [0, 1, 2].map(|c| mix(self.was.1[n][c], self.sheet.col[n][c], k))
    }
    /// what is around the eyes, on the screen: the face's middle, an eye's width
    pub fn layers(&self, m: At, eye: f32, out: &mut Vec<Layer>) {
        let on = smooth(self.on.x);
        for (l, a) in self.old.iter().map(|l| (l, 1.0 - smooth(self.k * 1.4))).chain(self.sheet.more.iter().map(|l| (l, smooth(self.k)))) {
            let a = l.col[3] * a * on;
            if a < 0.01 || l.p.is_empty() {
                continue;
            }
            let p = l.p.iter().filter(|p| p.b.0 > 0.004 && p.b.1 > 0.004 || p.s[0].1 > 0.0 && p.g.0 > 0.01).map(|p| Piece {
                c: (m.0 + p.c.0 * eye, m.1 + p.c.1 * eye),
                b: (p.b.0 * eye, p.b.1 * eye),
                r: p.r * eye,
                g: (p.g.0 * eye, p.g.1 * eye),
                k: p.k * eye,
                line: p.line * eye,
                ..*p
            }).collect::<Vec<_>>();
            if !p.is_empty() {
                out.push(Layer { col: [l.col[0], l.col[1], l.col[2], a], p });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    /// the server's feelings, and what else the app asks for
    const WORDS: [&str; 41] = [
        "neutral", "happy", "laughing", "funny", "sad", "angry", "crying", "loving", "embarrassed", "surprised", "shocked", "thinking", "winking", "cool", "relaxed", "delicious", "kissy", "confident", "sleepy", "silly", "confused", //
        "play", "wait", "ok", "bad", "night", "morning", "music", "food", "money", "cold", "hot", "rain", "work", "game", "party", "sport", "new", "bored", "hungry", "love",
    ];

    #[test]
    fn many_and_all_different() {
        assert!(N >= 200, "{N}");
        let (names, vi): (HashSet<_>, HashSet<_>) = all().map(|s| (s.name, s.vi.to_lowercase())).unzip();
        assert!(names.len() == N && vi.len() == N, "{} names, {} words", names.len(), vi.len());
        for s in all() {
            assert!(s.fits.split(' ').all(|w| WORDS.contains(&w)), "{}: {}", s.name, s.fits);
            assert!(s.secs == 0.0 || (2.5..=7.5).contains(&s.secs), "{} takes {}", s.name, s.secs);
        }
        let mut many: HashMap<&str, usize> = HashMap::new();
        all().flat_map(|s| s.fits.split(' ')).for_each(|w| *many.entry(w).or_default() += 1);
        for w in &WORDS[..40] {
            assert!(many.get(w).is_some_and(|n| *n >= 3), "{w}: {:?}", many.get(w));
        }
        assert!(all().filter(|s| s.small).count() >= 180 && with("play").count() >= 40);
    }

    /// Nothing jumps but what is meant to, and the GPU can draw all of it
    #[test]
    fn strokes_flow() {
        // (digits, noise, a flash, something that is cut or gone at once)
        // (or where nobody sees it; or one becomes the next one)
        const JUMPS: [&str; 10] = ["staticky", "disco", "whirling", "warping", "ninja", "liftoff", "elevator", "panflip", "forward", "rubberband"];
        let mut bad = Vec::new();
        for n in 0..N {
            let x = scene(n);
            for c in [Cue { a: 0.9, big: 0.0, inn: -1.0, dt: 1.0 / 240.0 }, Cue { a: 1.14, big: 1.0, inn: 1.0, dt: 1.0 / 240.0 }] {
                let mut s = Sheet::default();
                let mut was: Option<([[Stroke; MOST]; 2], Pose)> = None;
                let mut worst = (0.0f32, 0.0, "");
                let secs = if x.secs > 0.0 { x.secs } else { 6.0 };
                for k in 0..(secs * 240.0) as usize {
                    let t = k as f32 / 240.0;
                    play(&mut s, n, t, &c);
                    for l in &s.more {
                        assert!(l.p.len() <= 15 && l.col.iter().all(|v| (0.0..=1.0).contains(v)), "{}: {:?}", x.name, l.col);
                        assert!(l.p.iter().all(|p| [p.c.0, p.c.1, p.b.0, p.b.1, p.r, p.rot, p.g.0].iter().all(|v| v.is_finite() && v.abs() < 60.0)), "{} at {t}: {:?}", x.name, l.p);
                    }
                    let now = ([s.eye[0].full(), s.eye[1].full()], s.pose);
                    assert!(now.0.iter().flatten().all(|s| [s.a.0, s.a.1, s.b.0, s.b.1, s.r].iter().all(|v| v.is_finite() && v.abs() < 12.0)), "{} at {t}", x.name);
                    if let Some((e, p)) = &was {
                        for (a, b) in e.iter().flatten().zip(now.0.iter().flatten()) {
                            let d = |a: At, b: At| (a.0 - b.0).hypot(a.1 - b.1);
                            // (what is not seen may go where it likes)
                            let much = if a.r.min(b.r) < 0.012 { 0.0 } else { d(a.a, b.a).max(d(a.b, b.b)).max((a.r - b.r).abs() * 2.0) };
                            if much > worst.0 {
                                worst = (much, t, "a stroke");
                            }
                        }
                        for k in 0..2 {
                            let d = (p.d[k].0 - now.1.d[k].0).hypot(p.d[k].1 - now.1.d[k].1).max((p.s[k].1 - now.1.s[k].1).abs()).max((p.shut[k] - now.1.shut[k]).abs() * 0.8).max((p.bq - now.1.bq).abs() * 2.0).max((p.bs - now.1.bs).abs() * 2.0);
                            // (a whole turn is none)
                            let turn = (p.tilt - now.1.tilt + 180.0).rem_euclid(360.0) - 180.0;
                            let d = d.max(turn.abs() / 45.0).max((p.by - now.1.by).abs() / 16.0).max((p.bx - now.1.bx).abs() / 16.0);
                            if d > worst.0 {
                                worst = (d, t, "the pose");
                            }
                        }
                    }
                    was = Some(now);
                }
                if worst.0 > 0.17 && !JUMPS.contains(&x.name) {
                    bad.push(format!("{} (big {}): {} by {:.2} at {:.2}", x.name, c.big, worst.2, worst.0, worst.1));
                }
            }
        }
        assert!(bad.is_empty(), "{} jump:\n{}", bad.len(), bad.join("\n"));
    }
}
