//! Its skin: how much nearer or further it is than that of the plain form, as a
//! field over the body. Nothing here knows the screen.
//!
//! What moves the same way each time is not computed while it runs: it was
//! simulated once, finer (goo_films.rs), and is played from goo.bin. Only what a
//! hand does with it is computed live (gum.rs: what it is made of).
use crate::four::Four;
use crate::gum::skin;
use std::sync::Arc;

pub type V = (f32, f32);

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// (hypot is careful with numbers that do not occur here, and slow)
#[inline(always)]
fn long(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

/// A box with round corners: the forms it is pulled to
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Form {
    pub c: V,
    pub b: V,
    pub r: f32,
}
impl Form {
    /// how far outside of it (inside: negative), and which way is out
    pub fn far(&self, p: V) -> (f32, V) {
        let (x, y) = (p.0 - self.c.0, p.1 - self.c.1);
        let r = self.r.min(self.b.0).min(self.b.1);
        let (ax, ay) = (x.abs() - self.b.0 + r, y.abs() - self.b.1 + r);
        let (sx, sy) = (x.signum(), y.signum());
        if ax > 0.0 && ay > 0.0 {
            let l = long(ax, ay).max(1e-4);
            (l - r, (sx * ax / l, sy * ay / l))
        } else if ax > ay {
            (ax - r, (sx, 0.0))
        } else {
            (ay - r, (0.0, sy))
        }
    }
    /// only how far: for four places in a line
    #[inline(always)]
    fn off(&self, x: Four, y: Four) -> Four {
        let r = self.r.min(self.b.0).min(self.b.1);
        let (ax, ay) = ((x - Four::all(self.c.0)).abs() - Four::all(self.b.0 - r), (y - Four::all(self.c.1)).abs() - Four::all(self.b.1 - r));
        let o = Four::all(0.0);
        let (px, py) = (ax.max(o), ay.max(o));
        (px * px + py * py).root() + ax.max(ay).min(o) - Four::all(r)
    }
    /// a point on its line, seen from its middle: so much of the way around
    /// (0..1), from the right on, by below
    pub fn rim(&self, a: f32) -> V {
        let r = self.r.min(self.b.0).min(self.b.1).max(0.0);
        let (x, y) = (self.b.0 - r, self.b.1 - r);
        let turn = std::f32::consts::FRAC_PI_2 * r;
        let mut l = a.rem_euclid(1.0) * (4.0 * (x + y) + 4.0 * turn);
        // half a side, a corner, a side, ..
        let arc = |l: f32, cx: f32, cy: f32, from: f32| {
            let (s, c) = (from + if r > 0.0 { l / r } else { 0.0 }).sin_cos();
            (cx + r * c, cy + r * s)
        };
        if l < y {
            return (self.b.0, l);
        }
        l -= y;
        for (cx, cy, from, side, dx, dy) in [(x, y, 0.0, 2.0 * x, -1.0, 0.0), (-x, y, 0.25, 2.0 * y, 0.0, -1.0), (-x, -y, 0.5, 2.0 * x, 1.0, 0.0), (x, -y, 0.75, y, 0.0, 1.0)] {
            let from = from * std::f32::consts::TAU;
            if l < turn {
                return arc(l, cx, cy, from);
            }
            l -= turn;
            if l < side {
                let p = arc(turn, cx, cy, from);
                return (p.0 + dx * l, p.1 + dy * l);
            }
            l -= side;
        }
        (self.b.0, 0.0)
    }
    pub fn area(&self) -> f32 {
        let r = self.r.min(self.b.0).min(self.b.1);
        4.0 * self.b.0 * self.b.1 - (4.0 - std::f32::consts::PI) * r * r
    }
}

/// Something hard: it stays outside of it
#[derive(Clone, Copy, Debug)]
pub enum Wall {
    /// behind this line, the way (nx, ny) shows
    Line(V, V),
    Box(Form),
    /// what holds it: it stays in there
    In(Form),
    /// a finger, and how fast it moves
    Ball(V, f32, V),
}

// ---- the field ----------------------------------------------------------------

/// Over a body, a grid: how much further out its skin is there than that of the
/// plain form (128: as it is; 1..255: twice `most` nearer .. further)
#[derive(Clone, Debug, Default)]
pub struct Field {
    pub at: V,
    pub step: V,
    pub w: usize,
    pub h: usize,
    /// distances count up to here
    pub most: f32,
    pub d: Vec<u8>,
    /// another one each time it changes
    pub id: u64,
    /// where there is something: left, top, right, bottom
    pub used: [f32; 4],
}
impl Field {
    /// at a place, smoothly
    pub fn more(&self, p: V) -> f32 {
        let (x, y) = (((p.0 - self.at.0) / self.step.0).clamp(0.0, self.w as f32 - 1.001), ((p.1 - self.at.1) / self.step.1).clamp(0.0, self.h as f32 - 1.001));
        let (a, b) = (x as usize, y as usize);
        let (u, v) = (x - a as f32, y - b as f32);
        let g = |i: usize, j: usize| self.d[(b + j) * self.w + a + i] as f32;
        (mix(mix(g(0, 0), g(1, 0), u), mix(g(0, 1), g(1, 1), u), v) - 128.0) / 127.0 * 2.0 * self.most
    }
    pub fn moved(&mut self, x: f32) {
        self.at.0 += x;
        self.used[0] += x;
        self.used[2] += x;
    }
}
fn number() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(1);
    N.fetch_add(1, Ordering::Relaxed)
}

/// A closed line as a field over this form. `room`: no further than that; `lay`:
/// how much of it counts, 0..1; `fine`: how far apart its points should be
/// (`on`: it covers these, however thin it is there)
pub fn field(rim: &[V], form: &Form, on: &[Form], room: [f32; 4], lay: f32, fine: f32) -> Field {
    let a = rim.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
    let a = on.iter().fold(a, |a, f| [a[0].min(f.c.0 - f.b.0), a[1].min(f.c.1 - f.b.1), a[2].max(f.c.0 + f.b.0), a[3].max(f.c.1 + f.b.1)]);
    let out = 9.0;
    let b = [a[0].min(form.c.0 - form.b.0) - out, a[1].min(form.c.1 - form.b.1) - out, a[2].max(form.c.0 + form.b.0) + out, a[3].max(form.c.1 + form.b.1) + out];
    let b = [b[0].max(room[0]), b[1].max(room[1]), b[2].min(room[2]), b[3].min(room[3])];
    let (bw, bh) = ((b[2] - b[0]).max(8.0), (b[3] - b[1]).max(8.0));
    let step = fine.max(bw / 254.0).max(bh / 254.0);
    let (w, h) = ((bw / step).ceil() as usize + 1, (bh / step).ceil() as usize + 1);
    let at = (b[0], b[1]);
    let most = 12.0;
    let mut f = Vec::new();
    skin(rim, at, (step, step), (w, h), most, &mut f);
    let mut d = vec![0u8; w * h];
    let (top, low, o) = (Four::all(most), Four::all(-most), Four::all(0.0));
    let gain = Four::all(lay / (2.0 * most) * 127.0);
    let (k, less) = (Four::all(7.0), Four::all(1.0 / 7.0));
    for (y, (line, d)) in f.chunks_exact(w).zip(d.chunks_exact_mut(w)).enumerate() {
        let py = Four::all(at.1 + y as f32 * step);
        for x in (0..w).step_by(4) {
            // (the last four of a line: some of them again)
            let from = x.min(w.saturating_sub(4));
            let px = Four::new([0, 1, 2, 3].map(|n| at.0 + (from + n) as f32 * step));
            let mut v = Four::at(line, from);
            for f in on {
                let e = f.off(px, py);
                let h = (k - (v - e).abs()).max(o) * less;
                v = v.min(e) - h * h * Four::all(7.0 * 0.25);
            }
            let v = (v.max(low) - form.off(px, py).max(low).min(top)) * gain + Four::all(128.5);
            d[from..from + 4].copy_from_slice(&v.max(Four::all(1.0)).min(Four::all(255.0)).bytes());
        }
    }
    let used = [a[0] - 2.0, a[1] - 2.0, a[2] + 2.0, a[3] + 2.0];
    Field { at, step: (step, step), w, h, most, d, id: number(), used: [used[0].max(b[0]), used[1].max(b[1]), used[2].min(b[2]), used[3].min(b[3])] }
}

// ---- the films ------------------------------------------------------------------

/// what was simulated before (`cargo test --release goo_films -- --ignored`)
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Film {
    /// pressed from the middle of the screen; from above
    Poke,
    Top,
    /// it becomes flat and jumps up again
    Melt,
    /// a bubble is drawn out of it: from the middle of its side, from its lower end
    Pour,
    PourLow,
    /// something of it hangs down and snaps back
    Drip,
    // (from here on round and round)
    Boil,
    Sag,
    Venom,
    Steam,
}
pub const FILMS: usize = 10;
impl Film {
    pub fn round(self) -> bool {
        self as u8 >= Film::Boil as u8
    }
    /// (half sizes of what it was made with; how much is seen around it)
    const fn stage(self) -> (V, V) {
        match self {
            Film::Pour | Film::PourLow => ((3.0, 1.0), (1.0, 0.3)),
            _ => ((1.5, 1.0), (0.85, 0.85)),
        }
    }
    const fn grid(self) -> (usize, usize) {
        match self {
            Film::Pour | Film::PourLow => (140, 48),
            _ => (92, 72),
        }
    }
    /// pictures a second
    const fn fps(self) -> f32 {
        match self {
            Film::Poke | Film::Top | Film::Pour | Film::PourLow => 40.0,
            Film::Sag => 14.0,
            Film::Steam | Film::Venom => 20.0,
            _ => 30.0,
        }
    }
    pub const fn secs(self) -> f32 {
        match self {
            Film::Poke | Film::Top => 0.95,
            Film::Melt => 1.6,
            Film::Pour | Film::PourLow => 1.25,
            Film::Drip => 3.1,
            Film::Boil => 1.2,
            Film::Sag => 3.4,
            Film::Venom => 2.6,
            Film::Steam => 2.4,
        }
    }
    fn frames(self) -> usize {
        (self.secs() * self.fps()).round() as usize
    }
}
/// distances in a film count so far (1: half as high as the body)
const BAND: f32 = 0.2;
static REEL: &[u8] = include_bytes!("goo.bin");

/// Its pictures, unpacked: each is what changed since the one before it, and
/// that as runs: 0, how many times nothing; else the change
fn reel(f: Film) -> Option<Vec<u8>> {
    let n = f as usize * 4;
    let at = |n: usize| REEL.get(n..n + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let (a, b) = (at(n)?, at(n + 4)?);
    let packed = REEL.get(a..b)?;
    let (w, h) = f.grid();
    let size = w * h;
    let mut out = Vec::with_capacity(size * f.frames());
    let mut i = 0;
    while let Some(c) = packed.get(i) {
        i += 1;
        let many = if *c == 0 {
            i += 1;
            *packed.get(i - 1)? as usize + 1
        } else {
            1
        };
        for _ in 0..many {
            let was: u8 = if out.len() < size { 128 } else { out[out.len() - size] };
            out.push(was.wrapping_add(*c));
        }
    }
    (out.len() == size * f.frames()).then_some(out)
}

/// A film that is shown
pub struct Play {
    pub film: Film,
    /// seconds of the film; how fast, how much of it
    pub t: f32,
    pub rate: f32,
    pub amp: f32,
    /// for a round one: how much there is of it now, and shall be
    pub on: f32,
    pub to: f32,
    /// left is right, below is above
    pub flip: (bool, bool),
    d: Arc<Vec<u8>>,
}
impl Play {
    pub fn new(film: Film, amp: f32, rate: f32, flip: (bool, bool)) -> Option<Play> {
        Some(Play { film, t: 0.0, rate, amp, on: if film.round() { 0.0 } else { 1.0 }, to: 1.0, flip, d: Arc::new(reel(film)?) })
    }
    /// False: it is over
    pub fn step(&mut self, dt: f32) -> bool {
        self.t += dt * self.rate;
        if self.film.round() {
            self.t %= self.film.secs();
            // (feelers are in before it is flat)
            let k = dt / if self.film == Film::Venom && self.to == 0.0 { 0.16 } else { 0.35 };
            self.on += (self.to - self.on).clamp(-k, k);
            return self.on > 0.0 || self.to > 0.0;
        }
        self.t < self.film.secs()
    }
}

/// The films that are shown now, as one field over this form
pub fn shown(all: &[Play], form: &Form) -> Option<Field> {
    let first = all.first()?;
    let (w, h) = first.film.grid();
    let (b, m) = first.film.stage();
    // from the film's own size to that of the body
    let k = (form.b.0 / b.0, form.b.1 / b.1);
    let size = ((b.0 + m.0) * k.0, (b.1 + m.1) * k.1);
    let at = (form.c.0 - size.0, form.c.1 - size.1);
    let step = (2.0 * size.0 / (w as f32 - 1.0), 2.0 * size.1 / (h as f32 - 1.0));
    let most = BAND * k.1;
    let mut sum = vec![0f32; w * h];
    for p in all.iter().filter(|p| p.film.grid() == (w, h)) {
        let many = p.film.frames();
        let u = (p.t * p.film.fps()).clamp(0.0, if p.film.round() { many as f32 } else { many as f32 - 1.0 });
        let (n, k) = (u as usize % many, u.fract());
        let next = if p.film.round() { (n + 1) % many } else { (n + 1).min(many - 1) };
        let (a, c) = (&p.d[n * w * h..][..w * h], &p.d[next * w * h..][..w * h]);
        let amp = p.amp * smooth(p.on);
        // (feelers grow out of it: less of all of them would be only their tips)
        let long = (p.film == Film::Venom && p.on < 1.0).then(|| 1.3 * form.b.1 * smooth(p.on));
        for y in 0..h {
            let row = if p.flip.1 { h - 1 - y } else { y } * w;
            for x in 0..w {
                let i = row + if p.flip.0 { w - 1 - x } else { x };
                let v = mix(a[i] as f32, c[i] as f32, k) - 128.0;
                sum[y * w + x] += match long {
                    Some(l) if v < 0.0 => {
                        let far = form.far((at.0 + x as f32 * step.0, at.1 + y as f32 * step.1)).0;
                        (v * p.amp).max((far - l - far.clamp(-most, most)) / (2.0 * most) * 127.0).min(0.0)
                    }
                    _ => v * amp,
                };
            }
        }
    }
    // a bubble's corners are not those of the film: until it is nearly full the
    // skin itself is taken over, not how far it is from the form
    if matches!(first.film, Film::Pour | Film::PourLow) {
        let own = 1.0 - smooth((first.t / first.film.secs() - 0.8) / 0.2);
        let made = Form { c: form.c, b: form.b, r: 0.92 * k.1 };
        for (n, v) in sum.iter_mut().enumerate() {
            let p = (at.0 + (n % w) as f32 * step.0, at.1 + (n / w) as f32 * step.1);
            let less = made.far(p).0.clamp(-most, most) - form.far(p).0.clamp(-most, most);
            *v += less / (2.0 * most) * 127.0 * own;
        }
    }
    // (what is further out than the form, or was)
    let mut used = [form.c.0 - form.b.0, form.c.1 - form.b.1, form.c.0 + form.b.0, form.c.1 + form.b.1];
    let d: Vec<u8> = sum.iter().map(|v| (128.5 + v).clamp(1.0, 255.0) as u8).collect();
    for y in 0..h {
        for x in 0..w {
            if d[y * w + x] < 126 {
                let p = (at.0 + x as f32 * step.0, at.1 + y as f32 * step.1);
                if form.far(p).0.clamp(-most, most) + (d[y * w + x] as f32 - 128.0) / 127.0 * 2.0 * most < step.0 {
                    used = [used[0].min(p.0 - step.0), used[1].min(p.1 - step.1), used[2].max(p.0 + step.0), used[3].max(p.1 + step.1)];
                }
            }
        }
    }
    Some(Field { at, step, w, h, most, d, id: number(), used })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// what is worked out four at a time is what it is for one
    #[test]
    fn four_are_one() {
        let f = Form { c: (3.0, -2.0), b: (34.0, 20.0), r: 12.0 };
        for n in 0..400 {
            let (x, y) = ([0, 1, 2, 3].map(|k| (n % 40) as f32 * 2.3 - 45.0 + k as f32 * 0.7), (n / 40) as f32 * 7.1 - 34.0);
            let mut l = [0.0; 4];
            f.off(Four::new(x), Four::all(y)).to(&mut l, 0);
            for (x, v) in x.iter().zip(l) {
                assert!((f.far((*x, y)).0 - v).abs() < 1e-3, "{x} {y}: {v}");
            }
        }
        assert_eq!(Four::new([1.0, 128.5, 254.99, 255.0]).bytes(), [1, 128, 254, 255]);
    }
}

#[cfg(test)]
#[path = "goo_films.rs"]
mod films;
