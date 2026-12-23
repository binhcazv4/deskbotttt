//! The island: a black body around the camera hole with one eye on each side.
//!
//! The eyes are the MORPH engine's (src/morph_engine.rs, used as it is): it
//! runs at its own size and its pieces are moved to the sides of the hole and
//! made small. What is new here is the body, the orbit around the lens and the
//! sound bars under it. Units are dp; nothing in this file knows Android.
use crate::morph_engine::{emotion, Engine, Input, Layer, Piece};

/// the size the engine runs at, and its eyes' width there
const RUN: f32 = 432.0;
const EW: f32 = RUN * 0.2;
const EYE_X: f32 = EW * 0.86;
const EYE_Y: f32 = RUN * 0.44;

/// the engine rounds a corner by 0.34 of the eye, here it is all of its half
const ROUND: f32 = 0.5 / 0.34;

const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const WHITE: [f32; 4] = [1.0; 4];

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Mood {
    #[default]
    Idle,
    Connect,
    Listen,
    Think,
    Speak,
    Error,
}

/// where the camera is, how large the resting island is (1 = normal), and the
/// screen's pixels per dp
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub hole: (f32, f32),
    pub hole_r: f32,
    pub size: f32,
    pub px: f32,
}

impl Default for Place {
    fn default() -> Self {
        // OnePlus Ace 6: ro.oplus.display.screenhole.positon on a 360 dp wide screen
        Place { hole: (180.0, 23.2), hole_r: 10.5, size: 1.0, px: 3.0 }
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

/// The body and the eyes on it: top edge, width, height, corner, eye width,
/// eyes from the hole (beside, below)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub top: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
    pub eye: f32,
    pub ax: f32,
    pub ay: f32,
}

impl Shape {
    fn all(&self) -> [f32; 7] {
        [self.top, self.w, self.h, self.r, self.eye, self.ax, self.ay]
    }
    pub fn rest(p: &Place) -> Shape {
        let k = p.size;
        let h = 35.0 * k;
        // on whole pixels: the edges are sharp, and both eyes are the same picture
        let px = |v: f32| (v * p.px).round() / p.px;
        Shape { top: p.hole.1 - h / 2.0, w: 2.0 * (p.hole_r + 32.5 * k), h, r: h / 2.0, eye: px(5.1 * k) * 2.0, ax: px(p.hole_r + 13.6 * k), ay: 0.0 }
    }
    fn of(m: Mood, held: bool, p: &Place) -> Shape {
        let rest = Shape::rest(p);
        match m {
            Mood::Listen | Mood::Speak => Shape { top: 3.5, w: 166.0, h: 79.0, r: 36.0, eye: 17.5, ax: 39.0, ay: 8.5 },
            // just enough for two drops around the lens
            Mood::Think => {
                let r = p.hole_r + 12.0;
                Shape { top: p.hole.1 - r, w: 2.0 * r, h: 2.0 * r, r, eye: 7.0, ax: rest.ax, ay: 0.0 }
            }
            // a finger on it: it swells
            _ if held => Shape { top: rest.top - 1.5, w: rest.w + 9.0, h: rest.h + 4.0, r: rest.r + 2.0, eye: rest.eye * 1.12, ax: rest.ax + 1.8, ay: 0.5 },
            _ => rest,
        }
    }
}

pub struct Island {
    pub place: Place,
    pub mood: Mood,
    pub held: bool,
    /// expression (an index of EXPR) and where the eyes look, in the engine's pixels
    pub expr: i32,
    pub look: (f32, f32),
    e: Engine,
    body: [Spring; 7],
    orbit: Spring,
    turn: f32,
    bars: Spring,
    hop: Spring,
    phase: f32,
    level: f32,
    level_to: f32,
    since: f32,
}

impl Island {
    pub fn new(place: Place) -> Self {
        Island {
            place,
            mood: Mood::Idle,
            held: false,
            expr: 0,
            look: (0.0, 0.0),
            e: Engine::default(),
            body: Shape::rest(&place).all().map(Spring::at),
            orbit: Spring::default(),
            turn: 0.0,
            bars: Spring::default(),
            hop: Spring::default(),
            phase: 0.0,
            level: 0.0,
            level_to: 0.0,
            since: 0.0,
        }
    }

    pub fn blink(&mut self) {
        self.e.blink();
    }
    pub fn wake(&mut self) {
        self.e.wake();
    }
    /// how loud the voice is now, 0..1
    pub fn voice(&mut self, v: f32) {
        self.level_to = self.level_to.max(v.clamp(0.0, 1.0));
    }
    pub fn set(&mut self, m: Mood) {
        if m != self.mood {
            self.mood = m;
            self.since = 0.0;
        }
    }

    fn input(&self) -> Input {
        let expr = match self.mood {
            Mood::Listen => emotion("listening"),
            Mood::Connect => emotion("connecting"),
            Mood::Error => emotion("sad"),
            Mood::Think => 0,
            _ => self.expr,
        };
        // the engine never talks or thinks itself: that is done here, around the lens
        Input { w: RUN, h: RUN, expr, look: self.look, ..Default::default() }
    }

    /// Moves on by dt seconds. False: the next frame would be the same as this one
    pub fn step(&mut self, dt: f32) -> bool {
        let dt = dt.clamp(0.0, 0.05);
        self.since += dt;
        let i = self.input();
        let mut on = self.e.step(dt, &i);
        let to = Shape::of(self.mood, self.held, &self.place).all();
        for (n, s) in self.body.iter_mut().enumerate() {
            // it opens lively and closes calmly, like a drop that is let go
            let z = if n < 4 { 0.78 } else { 0.84 };
            on |= s.to(dt, to[n], 19.0, z, 0.01);
        }
        let think = self.mood == Mood::Think;
        on |= self.orbit.to(dt, if think { 1.0 } else { 0.0 }, 13.0, 1.0, 0.003);
        if think {
            self.turn = (self.turn + dt * 4.6) % std::f32::consts::TAU;
            on = true;
        } else if self.turn != 0.0 {
            // on to the end of the round, so each eye comes home
            self.turn += dt * 9.0;
            if self.turn >= std::f32::consts::TAU || self.orbit.x < 0.01 {
                self.turn = 0.0;
            }
            on = true;
        }
        let talk = matches!(self.mood, Mood::Listen | Mood::Speak);
        self.level_to *= (1.0 - dt * 5.0).max(0.0);
        if self.level_to < 0.004 {
            self.level_to = 0.0;
        }
        let up = if self.level_to > self.level { 25.0 } else { 8.0 };
        self.level += (self.level_to - self.level) * (dt * up).min(1.0);
        if self.level < 0.004 && self.level_to == 0.0 {
            self.level = 0.0;
        }
        on |= self.level > 0.0;
        on |= self.bars.to(dt, if talk { 1.0 } else { 0.0 }, 15.0, 0.72, 0.003);
        // no answer for a while: they wait without moving (and without frames)
        let hop = self.mood == Mood::Connect && self.since < 12.0;
        on |= self.hop.to(dt, if hop { 1.0 } else { 0.0 }, 9.0, 1.0, 0.003) | hop;
        if hop || self.hop.x > 0.0 || (self.bars.x > 0.0 && self.level > 0.0) {
            self.phase = (self.phase + dt) % 600.0;
        }
        on
    }

    /// The body as it is now: centre, half size, corner
    pub fn body(&self) -> Piece {
        let [top, w, h, r, ..] = self.body.map(|s| s.x);
        let b = ((w / 2.0).max(1.0), (h / 2.0).max(1.0));
        Piece { c: (self.place.hole.0, top + h / 2.0), b, r: r.min(b.0).min(b.1), ..Default::default() }
    }

    /// what a touch may land on: the body where it is going, x y w h
    pub fn target(&self) -> (f32, f32, f32, f32) {
        let s = Shape::of(self.mood, self.held, &self.place);
        (self.place.hole.0 - s.w / 2.0, s.top, s.w, s.h)
    }

    /// the eyes' own pieces: the left eye's, then the right one's
    pub fn eyes(&self) -> [Vec<Piece>; 2] {
        let mut out = [Vec::with_capacity(2), Vec::with_capacity(2)];
        let l = self.e.layers(&self.input());
        let Some(first) = l.first() else { return out };
        let (eye, ax, ay) = (self.body[4].x, self.body[5].x, self.body[6].x);
        let f = eye / EW;
        let o = self.orbit.x.clamp(0.0, 1.0);
        let loud = self.level.sqrt() * self.bars.x.clamp(0.0, 1.0);
        let mut n = 0usize;
        for (k, q) in first.p.iter().enumerate() {
            // an eye, and maybe its tail (it flows into the eye: k > 0)
            if k > 0 && q.k == 0.0 {
                n += 1;
            }
            let side = if n == 0 { -1.0 } else { 1.0 };
            let (hx, hy) = self.place.hole;
            let mut p = *q;
            p.c = (hx + side * ax + (q.c.0 - RUN / 2.0 - side * EYE_X) * f, hy + ay + (q.c.1 - EYE_Y) * f);
            p.b = (q.b.0 * f * (1.0 + 0.05 * loud), q.b.1 * f * (1.0 + 0.16 * loud));
            // rounder than on the large screens: a pill, not a box
            p.r = (q.r * f * ROUND).min(p.b.0).min(p.b.1);
            p.g = (q.g.0 * f, q.g.1 * f);
            p.k = q.k * f;
            p.wave = q.wave * f;
            if self.hop.x > 0.0 {
                p.c.1 += self.hop.x * 2.6 * (self.phase * 6.2 + if n == 0 { 0.0 } else { 1.9 }).sin();
            }
            if o > 0.0 {
                // two drops around the lens
                let (sn, cs) = self.turn.sin_cos();
                let r = self.place.hole_r + 5.4;
                let d = 3.3 + 0.5 * side * sn;
                p.c = (mix(p.c.0, hx + side * r * cs, o), mix(p.c.1, hy + side * r * sn, o));
                p.b = (mix(p.b.0, d, o), mix(p.b.1, d, o));
                p.r = mix(p.r, d, o);
                p.rot *= 1.0 - o;
                p.s = p.s.map(|s| (s.0, s.1 * (1.0 - o)));
                p.wave *= 1.0 - o;
            }
            out[n.min(1)].push(p);
        }
        out
    }

    /// The pieces of this frame
    pub fn layers(&self) -> Vec<Layer> {
        let mut out = Vec::with_capacity(4);
        out.push(Layer { col: BLACK, p: vec![self.body()] });
        let [l, r] = self.eyes();
        // apart: the lens is between them, they never flow into each other
        out.push(Layer { col: WHITE, p: l });
        out.push(Layer { col: WHITE, p: r });
        let b = self.bars.x;
        if b > 0.01 {
            let (hx, hy) = self.place.hole;
            let lv = self.level.sqrt();
            let mut p = Vec::with_capacity(9);
            for n in 0..9 {
                let k = n as f32 - 4.0;
                let fall = 1.0 - k * k / 25.0;
                let t = self.phase;
                let hh = if self.mood == Mood::Listen {
                    8.5 * lv * (0.6 + 0.4 * (t * 11.0 + k * 2.3).sin())
                } else {
                    9.5 * lv * (0.55 + 0.45 * (t * 9.0 + k * 1.7).sin()) * (0.7 + 0.3 * (t * 5.3 + k * k).sin())
                };
                let r = 1.4 * b.clamp(0.0, 1.1);
                // they drip from under the lens
                let c = (hx + k * 5.4 * b, mix(hy + 8.0, hy + 35.0, b.min(1.05)));
                p.push(Piece { c, b: (r, r + hh * fall * b.clamp(0.0, 1.0)), r, k: 12.0 * (b * (1.0 - b)).max(0.0), ..Default::default() });
            }
            out.push(Layer { col: [1.0, 1.0, 1.0, b.clamp(0.0, 1.0)], p });
        }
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

    /// every piece of white stays on the black body and off the camera
    fn clear(i: &Island, what: &str) {
        let (b, (hx, hy), hr) = (i.body(), i.place.hole, i.place.hole_r);
        for l in i.layers().iter().skip(1) {
            for q in &l.p {
                let g = if q.s[0].1 + q.s[1].1 > 0.0 { 1.0 } else { 0.0 };
                let (w, h) = (q.b.0.max(q.g.0 * g), q.b.1.max(q.g.1 * g));
                assert!(q.c.0 - w >= b.c.0 - b.b.0 && q.c.0 + w <= b.c.0 + b.b.0, "{what}: out at the side");
                assert!(q.c.1 - h >= b.c.1 - b.b.1 && q.c.1 + h <= b.c.1 + b.b.1, "{what}: out above or below");
                let (dx, dy) = (((q.c.0 - hx).abs() - w).max(0.0), ((q.c.1 - hy).abs() - h).max(0.0));
                // (a drop on its orbit is round, not a box)
                let round = q.r >= w.min(h) * 0.99 && (w - h).abs() < 0.3;
                let d = if round { (q.c.0 - hx).hypot(q.c.1 - hy) - w } else { dx.hypot(dy) };
                assert!(d > hr, "{what}: {d:.1} from the lens, it needs {hr}");
            }
        }
    }

    #[test]
    fn every_mood_comes_to_rest_clear_of_the_lens() {
        for m in [Mood::Idle, Mood::Listen, Mood::Speak, Mood::Error] {
            let mut i = Island::new(Place::default());
            i.set(m);
            assert!(rest(&mut i, 1.0 / 120.0) < 400, "{m:?} takes too long");
            clear(&i, &format!("{m:?}"));
        }
    }

    #[test]
    fn small_expressions_fit() {
        for n in 0..crate::morph_engine::EXPR.len() as i32 {
            for m in [Mood::Idle, Mood::Speak] {
                let mut i = Island::new(Place::default());
                i.expr = n;
                i.set(m);
                rest(&mut i, 1.0 / 60.0);
                clear(&i, &format!("{m:?} {}", crate::morph_engine::EXPR[n as usize].name));
            }
        }
    }

    #[test]
    fn the_orbit_clears_the_lens() {
        let mut i = Island::new(Place::default());
        i.set(Mood::Think);
        for _ in 0..240 {
            i.step(1.0 / 120.0);
        }
        for _ in 0..240 {
            assert!(i.step(1.0 / 120.0));
            clear(&i, "orbit");
        }
        i.set(Mood::Idle);
        rest(&mut i, 1.0 / 120.0);
        clear(&i, "back from the orbit");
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

    /// pictures to look at: cargo test pictures -- --ignored (PREVIEW=directory)
    #[test]
    #[ignore]
    fn pictures() {
        let dir = std::env::var("PREVIEW").expect("PREVIEW=directory");
        let s = 3.0;
        let (w, h) = (1080usize, 280usize);
        let shot = |i: &Island, name: &str| {
            // over a bright wallpaper, with the hole as it is on the phone
            let mut img: Vec<u8> = (0..w * h).flat_map(|n| { let y = (n / w) as f32 / h as f32; [(90.0 + 90.0 * y) as u8, (120.0 + 60.0 * y) as u8, 190] }).collect();
            let b = i.body();
            for y in 0..h {
                for x in 0..w {
                    let (px, py) = ((x as f32 + 0.5) / s - b.c.0, (y as f32 + 0.5) / s - b.c.1);
                    let (ax, ay) = (px.abs() - b.b.0 + b.r, py.abs() - b.b.1 + b.r);
                    let d = ax.max(0.0).hypot(ay.max(0.0)) + ax.max(ay).min(0.0) - b.r;
                    let a = (0.5 - d * s).clamp(0.0, 1.0);
                    for c in 0..3 {
                        let q = &mut img[(y * w + x) * 3 + c];
                        *q = (*q as f32 * (1.0 - a)) as u8;
                    }
                }
            }
            let mut buf = Vec::new();
            let (x0, y0, bw, bh) = crate::morph_engine::raster(&i.layers()[1..], s, w, h, &mut buf);
            for y in 0..bh {
                for x in 0..bw {
                    for c in 0..3 {
                        let q = &mut img[((y + y0) * w + x + x0) * 3 + c];
                        *q = (*q).max(buf[(y * bw + x) * 4 + c]);
                    }
                }
            }
            for y in 0..h {
                for x in 0..w {
                    let d = (x as f32 + 0.5 - i.place.hole.0 * s).hypot(y as f32 + 0.5 - i.place.hole.1 * s);
                    if d < i.place.hole_r * s {
                        let v = if d < i.place.hole_r * s * 0.55 { 26 } else { 8 };
                        img[(y * w + x) * 3..(y * w + x) * 3 + 3].copy_from_slice(&[v, v, v + 6]);
                    }
                }
            }
            let mut f = format!("P6 {w} {h} 255\n").into_bytes();
            f.extend(img);
            std::fs::write(format!("{dir}/{name}.ppm"), f).unwrap();
        };
        let mut i = Island::new(Place::default());
        rest(&mut i, 1.0 / 120.0);
        shot(&i, "01-idle");
        for (k, n) in ["happy", "winking", "loving", "starstruck", "sleepy", "suspicious", "relaxed", "bored"].iter().enumerate() {
            i.expr = emotion(n);
            rest(&mut i, 1.0 / 120.0);
            shot(&i, &format!("1{k}-idle-{n}"));
        }
        i.expr = 0;
        rest(&mut i, 1.0 / 120.0);
        i.held = true;
        rest(&mut i, 1.0 / 120.0);
        shot(&i, "20-held");
        i.held = false;
        i.set(Mood::Listen);
        for k in 0..8 {
            for _ in 0..5 {
                i.step(1.0 / 120.0);
            }
            if k < 3 {
                shot(&i, &format!("3{k}-opening"));
            }
        }
        for _ in 0..200 {
            i.voice(0.7);
            i.step(1.0 / 120.0);
        }
        shot(&i, "40-listen");
        i.set(Mood::Think);
        for k in 0..3 {
            for _ in 0..14 {
                i.step(1.0 / 120.0);
            }
            shot(&i, &format!("5{k}-to-think"));
        }
        for _ in 0..60 {
            i.step(1.0 / 120.0);
        }
        shot(&i, "55-think");
        i.set(Mood::Speak);
        for (k, n) in ["happy", "loving", "surprised", "cool", "sad"].iter().enumerate() {
            i.expr = emotion(n);
            for _ in 0..160 {
                i.voice(0.8);
                i.step(1.0 / 120.0);
            }
            shot(&i, &format!("6{k}-speak-{n}"));
        }
    }
}
