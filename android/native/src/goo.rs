//! What it is made of: slime, as particles that push and hold each other.
//!
//! Double density relaxation (Clavet, Beaudoin, Poulin 2005): each particle is
//! kept at a distance from its neighbours by the density around it, and pulled
//! to them where there are too few. So it gives way and springs back, bulges
//! where it is pressed, draws threads, tears, and drops flow together again. A
//! gentle pull to a form makes it a head and not a puddle.
//!
//! What moves the same way each time is not computed while it runs: it was
//! simulated once with many particles (`films`, below) and is played from
//! goo.bin. Only what a hand does is computed live.
//!
//! Either way the outcome is a field over the body: how much nearer or further
//! the skin is than that of the plain shape. Nothing here knows the screen.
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

/// Four numbers at once. Spelled out, because what is built small does not find
/// it by itself; this is where nearly all of the time goes
#[derive(Clone, Copy)]
struct Four(four::T);
#[cfg(target_arch = "aarch64")]
mod four {
    pub use std::arch::aarch64::*;
    pub type T = float32x4_t;
    macro_rules! two {
        ($($name:ident $f:ident),*) => { $(#[inline(always)] pub fn $name(a: T, b: T) -> T { unsafe { $f(a, b) } })* };
    }
    two!(add vaddq_f32, sub vsubq_f32, mul vmulq_f32, div vdivq_f32, max vmaxq_f32, min vminq_f32);
    #[inline(always)]
    pub fn all(v: f32) -> T {
        unsafe { vdupq_n_f32(v) }
    }
    #[inline(always)]
    pub fn root(a: T) -> T {
        unsafe { vsqrtq_f32(a) }
    }
    #[inline(always)]
    pub fn get(a: &[f32; 4]) -> T {
        unsafe { vld1q_f32(a.as_ptr()) }
    }
    #[inline(always)]
    pub fn put(a: T, to: &mut [f32; 4]) {
        unsafe { vst1q_f32(to.as_mut_ptr(), a) }
    }
    #[inline(always)]
    pub fn bytes(a: T) -> [u8; 4] {
        unsafe {
            let n = vqmovn_u32(vcvtq_u32_f32(a));
            vget_lane_u32::<0>(vreinterpret_u32_u8(vqmovn_u16(vcombine_u16(n, n)))).to_le_bytes()
        }
    }
}
#[cfg(target_arch = "x86_64")]
mod four {
    pub use std::arch::x86_64::*;
    pub type T = __m128;
    macro_rules! two {
        ($($name:ident $f:ident),*) => { $(#[inline(always)] pub fn $name(a: T, b: T) -> T { unsafe { $f(a, b) } })* };
    }
    two!(add _mm_add_ps, sub _mm_sub_ps, mul _mm_mul_ps, div _mm_div_ps, max _mm_max_ps, min _mm_min_ps);
    #[inline(always)]
    pub fn all(v: f32) -> T {
        unsafe { _mm_set1_ps(v) }
    }
    #[inline(always)]
    pub fn root(a: T) -> T {
        unsafe { _mm_sqrt_ps(a) }
    }
    #[inline(always)]
    pub fn get(a: &[f32; 4]) -> T {
        unsafe { _mm_loadu_ps(a.as_ptr()) }
    }
    #[inline(always)]
    pub fn put(a: T, to: &mut [f32; 4]) {
        unsafe { _mm_storeu_ps(to.as_mut_ptr(), a) }
    }
    #[inline(always)]
    pub fn bytes(a: T) -> [u8; 4] {
        unsafe {
            let n = _mm_cvttps_epi32(a);
            let n = _mm_packs_epi32(n, n);
            _mm_cvtsi128_si32(_mm_packus_epi16(n, n)).to_le_bytes()
        }
    }
}
#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod four {
    pub type T = [f32; 4];
    macro_rules! two {
        ($($name:ident $f:expr),*) => { $(#[inline(always)] pub fn $name(a: T, b: T) -> T { let f: fn(f32, f32) -> f32 = $f; [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2]), f(a[3], b[3])] })* };
    }
    two!(add |a, b| a + b, sub |a, b| a - b, mul |a, b| a * b, div |a, b| a / b, max f32::max, min f32::min);
    pub fn all(v: f32) -> T {
        [v; 4]
    }
    pub fn root(a: T) -> T {
        a.map(f32::sqrt)
    }
    pub fn get(a: &[f32; 4]) -> T {
        *a
    }
    pub fn put(a: T, to: &mut [f32; 4]) {
        *to = a;
    }
    pub fn bytes(a: T) -> [u8; 4] {
        a.map(|v| v as u8)
    }
}
macro_rules! sums {
    ($($op:ident $f:ident),*) => { $(impl std::ops::$op for Four {
        type Output = Four;
        #[inline(always)]
        fn $f(self, o: Four) -> Four { Four(four::$f(self.0, o.0)) }
    })* };
}
sums!(Add add, Sub sub, Mul mul, Div div);
impl Four {
    #[inline(always)]
    fn all(v: f32) -> Four {
        Four(four::all(v))
    }
    #[inline(always)]
    fn at(l: &[f32], n: usize) -> Four {
        Four(four::get(l[n..n + 4].try_into().unwrap()))
    }
    #[inline(always)]
    fn to(self, l: &mut [f32], n: usize) {
        four::put(self.0, (&mut l[n..n + 4]).try_into().unwrap())
    }
    #[inline(always)]
    fn max(self, o: Four) -> Four {
        Four(four::max(self.0, o.0))
    }
    #[inline(always)]
    fn min(self, o: Four) -> Four {
        Four(four::min(self.0, o.0))
    }
    #[inline(always)]
    fn abs(self) -> Four {
        self.max(Four::all(0.0) - self)
    }
    #[inline(always)]
    fn root(self) -> Four {
        Four(four::root(self.0))
    }
    #[inline(always)]
    fn sum(self) -> f32 {
        let mut l = [0.0; 4];
        four::put(self.0, &mut l);
        (l[0] + l[1]) + (l[2] + l[3])
    }
}
/// as many as four at once need
fn padded(n: usize) -> usize {
    n.div_ceil(4) * 4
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
    pub fn area(&self) -> f32 {
        let r = self.r.min(self.b.0).min(self.b.1);
        4.0 * self.b.0 * self.b.1 - (4.0 - std::f32::consts::PI) * r * r
    }
}

/// How it behaves: 0 is thin and lively, 1 thick as honey
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    /// neighbours drag each other along, 0..1 per step
    pub thick: f32,
    /// how hard it is pulled to its form (1/s, as a spring)
    pub pull: f32,
    /// no further than so many pixels count
    pub reach: f32,
    /// how it goes along with what it is a part of (1/s)
    pub drag: f32,
    /// how it resists being pressed; what gives, springs back
    pub stiff: f32,
    /// how it holds together: threads, and a round skin
    pub hold: f32,
    pub fall: f32,
}
pub const SLIME: Kind = Kind { thick: 0.3, pull: 14.0, reach: 44.0, drag: 2.8, stiff: 0.09, hold: 0.12, fall: 0.0 };

/// Something hard: nothing flows into it
#[derive(Clone, Copy, Debug)]
pub enum Wall {
    /// behind this line, the way (nx, ny) shows
    Line(V, V),
    Box(Form),
    /// what holds it: nothing flows out
    In(Form),
    /// a finger, and how fast it moves
    Ball(V, f32, V),
}

const STEP: f32 = 1.0 / 120.0;
/// nothing is faster (pixels/s)
const FAST: f32 = 3600.0;

pub struct Sim {
    pub x: Vec<V>,
    pub v: Vec<V>,
    /// the distance they keep
    pub d: f32,
    pub kind: Kind,
    pub form: Form,
    /// how fast the form itself moves
    pub with: V,
    pub walls: Vec<Wall>,
    left: f32,
    was: Vec<V>,
    near: Near,
}
/// Who is near whom. All of them once more, in rows as high as they reach, each
/// row from left to right: what is near one (further on in its row, and in the row
/// below) lies in two pieces in memory, and is worked through four at a time.
/// Those that do not touch come along; they count nothing (q = 0).
/// (kept, so that no step has to ask for memory)
#[derive(Default)]
struct Near {
    /// the distance at which they touch no more
    h: f32,
    /// row, place in it, and who: sorted (from step to step hardly anything moves)
    keys: Vec<u64>,
    who: Vec<u16>,
    /// for each: to where the first piece goes (it begins after it), the second
    ends: Vec<(u16, u16, u16)>,
    x: Vec<f32>,
    y: Vec<f32>,
    /// two numbers for each, for what is worked out
    a: Vec<f32>,
    b: Vec<f32>,
    c: Vec<f32>,
    d: Vec<f32>,
}
impl Near {
    fn sort(&mut self, x: &[V], d: f32, [left, top, ..]: [f32; 4]) {
        self.h = d * 2.0;
        let (n, h, k) = (x.len(), self.h, 0.5 / d);
        let key = |i: usize| (((x[i].1 - top) * k) as u64) << 40 | ((((x[i].0 - left) * 256.0) as u64).min(0xff_ffff)) << 16 | i as u64;
        if self.keys.len() == n {
            // (each goes back to its place; that is not far)
            for l in 0..n {
                let v = key((self.keys[l] & 0xffff) as usize);
                let mut to = l;
                while to > 0 && self.keys[to - 1] > v {
                    self.keys[to] = self.keys[to - 1];
                    to -= 1;
                }
                self.keys[to] = v;
            }
        } else {
            self.keys.clear();
            self.keys.extend((0..n).map(key));
            self.keys.sort_unstable();
        }
        for l in [&mut self.x, &mut self.y, &mut self.a, &mut self.b, &mut self.c, &mut self.d] {
            l.resize(n + 4, 0.0);
        }
        self.who.clear();
        self.who.extend(self.keys.iter().map(|k| *k as u16));
        for (l, i) in self.who.iter().enumerate() {
            // (two at the same place would never part)
            let i = *i as usize;
            (self.x[l], self.y[l]) = (x[i].0 + (i % 13) as f32 * 2e-4, x[i].1 + (i % 7) as f32 * 3e-4);
        }
        // three marks that only ever go on: how far one reaches in its own row, and
        // from where to where in the next
        let row = |l: usize| self.keys.get(l).map_or(u64::MAX, |k| k >> 40);
        self.ends.clear();
        let (mut right, mut from, mut to, mut at) = (0, 0, 0, u64::MAX);
        for l in 0..n {
            let (me, x) = (row(l), self.x[l]);
            if me != at {
                at = me;
                right = l;
                from = from.max(l);
                while row(from) <= me {
                    from += 1;
                }
                to = from;
            }
            while right < n && self.x[right] < x + h && row(right) == me {
                right += 1;
            }
            while from < n && self.x[from] <= x - h && row(from) == me + 1 {
                from += 1;
            }
            to = to.max(from);
            while to < n && self.x[to] < x + h && row(to) == me + 1 {
                to += 1;
            }
            self.ends.push((right as u16, from as u16, to as u16));
        }
    }
    /// For each, with all it is near: `f` gets how far they are apart and how near
    /// (0..1), four at a time, the first of them, and what it adds up for this one
    #[inline(always)]
    fn each<const N: usize>(&mut self, mut f: impl FnMut(&mut Near, usize, usize, [Four; 4], &mut [Four; N]), mut done: impl FnMut(&mut Near, usize, [f32; N])) {
        const SOME: [[f32; 4]; 4] = [[1.0; 4], [1.0, 0.0, 0.0, 0.0], [1.0, 1.0, 0.0, 0.0], [1.0, 1.0, 1.0, 0.0]];
        let (one, o, k) = (Four::all(1.0), Four::all(0.0), Four::all(1.0 / self.h));
        for i in 0..self.ends.len() {
            let (right, from, to) = self.ends[i];
            let (x, y) = (Four::all(self.x[i]), Four::all(self.y[i]));
            let mut sum = [o; N];
            for (from, to) in [(i + 1, right as usize), (from as usize, to as usize)] {
                let mut j = from;
                while j < to {
                    let (dx, dy) = (Four::at(&self.x, j) - x, Four::at(&self.y, j) - y);
                    let l = (dx * dx + dy * dy).root();
                    let some = if to - j >= 4 { one } else { Four(four::get(&SOME[to - j])) };
                    let q = (one - l * k).max(o) * some;
                    f(self, i, j, [dx, dy, l, q], &mut sum);
                    j += 4;
                }
            }
            done(self, i, sum.map(Four::sum));
        }
    }
}

/// so many particles of this distance fill an area (measured: `they_fill_it`)
const PACK: f32 = 0.735;

impl Sim {
    /// the form, full of `n` of them
    pub fn new(form: Form, n: usize, kind: Kind) -> Sim {
        let mut s = Sim { x: Vec::with_capacity(n), v: vec![(0.0, 0.0); n], d: 1.0, kind, form, with: (0.0, 0.0), walls: Vec::new(), left: 0.0, was: Vec::new(), near: Near::default() };
        s.sized(form.area(), n);
        // rows like bricks, shrunk until there are enough inside
        let mut k = 1.1;
        loop {
            s.x.clear();
            let (dx, dy) = (s.d * k, s.d * k * 0.866);
            let rows = (form.b.1 / dy) as i32 + 1;
            let cols = (form.b.0 / dx) as i32 + 2;
            for j in -rows..=rows {
                for i in -cols..=cols {
                    let p = (form.c.0 + (i as f32 + if j % 2 == 0 { 0.0 } else { 0.5 }) * dx, form.c.1 + j as f32 * dy);
                    if form.far(p).0 < -0.3 * s.d {
                        s.x.push(p);
                    }
                }
            }
            if s.x.len() >= n {
                break;
            }
            k *= 0.985;
        }
        // (the outermost of too many)
        s.x.sort_by(|a, b| form.far(*a).0.total_cmp(&form.far(*b).0));
        s.x.truncate(n);
        s
    }
    fn sized(&mut self, area: f32, n: usize) {
        self.d = (area / (n.max(1) as f32 * PACK)).sqrt();
    }
    /// it becomes larger or smaller: the same particles, further apart
    pub fn fill(&mut self, area: f32) {
        let (n, was) = (self.x.len(), self.d);
        self.sized(area, n);
        self.d = mix(was, self.d, 0.06);
    }
    pub fn push(&mut self, at: V, r: f32, by: V) {
        for (x, v) in self.x.iter().zip(&mut self.v) {
            let k = 1.0 - (long(x.0 - at.0, x.1 - at.1) / r).min(1.0);
            *v = (v.0 + by.0 * k, v.1 + by.1 * k);
        }
    }
    /// nothing in it moves fast any more, seen from the form
    pub fn calm(&self) -> bool {
        let n = self.x.len().max(1) as f32;
        let e: f32 = self.v.iter().map(|v| (v.0 - self.with.0).powi(2) + (v.1 - self.with.1).powi(2)).sum();
        (e / n).sqrt() < 7.0 && self.x.iter().all(|x| self.form.far(*x).0 < self.d * 1.2)
    }
    /// from there to the middle of what is around it, and again: where it is thick
    pub fn deep(&self, at: V, r: f32) -> Option<V> {
        let mut c = self.heart(at, r).or_else(|| self.heart(at, 1e5))?;
        for _ in 0..2 {
            c = self.heart(c, r)?;
        }
        Some(c)
    }
    /// the middle of what is within `r` of there
    pub fn heart(&self, at: V, r: f32) -> Option<V> {
        let (mut n, mut m) = (0.0f32, (0.0, 0.0));
        for x in &self.x {
            let (dx, dy) = (x.0 - at.0, x.1 - at.1);
            if dx * dx + dy * dy < r * r {
                (n, m) = (n + 1.0, (m.0 + x.0, m.1 + x.1));
            }
        }
        (n > 0.0).then(|| (m.0 / n, m.1 / n))
    }
    /// left, top, right, bottom of all of it
    pub fn around(&self) -> [f32; 4] {
        self.x.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)])
    }

    /// on by dt, in steps that are always the same. `force`: more that pulls at
    /// a particle (where, how fast it is): pixels/s2
    pub fn run(&mut self, dt: f32, mut force: impl FnMut(usize, V, V) -> V) {
        self.left += dt;
        let mut most = 7;
        while self.left >= STEP && most > 0 {
            self.left -= STEP;
            most -= 1;
            self.step(&mut force);
        }
        self.left = self.left.min(STEP);
    }

    /// all of it by this much
    pub fn shift(&mut self, by: V) {
        self.x.iter_mut().for_each(|x| *x = (x.0 + by.0, x.1 + by.1));
    }
    /// how far it has come since the last whole step (a screen that is faster
    /// than the steps would see it stand still now and then)
    pub fn ahead(&self) -> V {
        let n = self.v.len().max(1) as f32;
        let v = self.v.iter().fold((0.0, 0.0), |m, v| (m.0 + v.0, m.1 + v.1));
        (v.0 / n * self.left, v.1 / n * self.left)
    }

    fn step(&mut self, force: &mut impl FnMut(usize, V, V) -> V) {
        let (n, k, h) = (self.x.len(), self.kind, self.d * 2.0);
        // what pulls at it
        for i in 0..n {
            let (x, v) = (self.x[i], self.v[i]);
            let (f, out) = self.form.far(x);
            // (the particles' own size: the skin is on the form, not they)
            let over = (f + self.d * 0.5).clamp(0.0, k.reach);
            let a = force(i, x, v);
            let back = k.pull * k.pull * over;
            // what is outside comes in without swinging through
            let slow = if over > 0.0 { k.pull * 0.5 } else { 0.0 } + k.drag;
            let s = 1.0 / (1.0 + slow * STEP);
            self.v[i] = (
                self.with.0 + (v.0 - self.with.0) * s + (a.0 - out.0 * back) * STEP,
                self.with.1 + (v.1 - self.with.1) * s + (a.1 - out.1 * back + k.fall) * STEP,
            );
        }
        // neighbours go the same way (those that were near when last we looked)
        let mut near = std::mem::take(&mut self.near);
        if k.thick > 0.0 && near.who.len() == n {
            for (l, i) in near.who.iter().enumerate() {
                (near.a[l], near.b[l]) = self.v[*i as usize];
            }
            let thick = Four::all(k.thick);
            near.each(
                |s, i, j, [.., q], _: &mut [Four; 0]| {
                    let c = thick * q;
                    let (x, y) = (Four::at(&s.a, j), Four::at(&s.b, j));
                    let (dx, dy) = ((x - Four::all(s.a[i])) * c, (y - Four::all(s.b[i])) * c);
                    (x - dx).to(&mut s.a, j);
                    (y - dy).to(&mut s.b, j);
                    s.a[i] += dx.sum();
                    s.b[i] += dy.sum();
                },
                |_, _, _| (),
            );
            for (l, i) in near.who.iter().enumerate() {
                self.v[*i as usize] = (near.a[l], near.b[l]);
            }
        }
        self.was.clone_from(&self.x);
        for (x, v) in self.x.iter_mut().zip(&mut self.v) {
            let l = v.0 * v.0 + v.1 * v.1;
            if l > FAST * FAST {
                let g = FAST / l.sqrt();
                *v = (v.0 * g, v.1 * g);
            }
            *x = (x.0 + v.0 * STEP, x.1 + v.1 * STEP);
        }
        // density: too much pushes away, too little pulls together
        near.sort(&self.x, self.d, self.around());
        for l in [&mut near.a, &mut near.b, &mut near.c, &mut near.d] {
            l.fill(0.0);
        }
        near.each(
            |s, _, j, [.., q], sum: &mut [Four; 2]| {
                let q2 = q * q;
                let q3 = q2 * q;
                *sum = [sum[0] + q2, sum[1] + q3];
                (Four::at(&s.a, j) + q2).to(&mut s.a, j);
                (Four::at(&s.b, j) + q3).to(&mut s.b, j);
            },
            |s, i, [q2, q3]| (s.a[i], s.b[i]) = (s.a[i] + q2, s.b[i] + q3),
        );
        // what each of the two brings: how it presses, how it keeps its distance
        const REST: f32 = 1.9;
        for (a, b) in near.a.iter_mut().zip(&mut near.b) {
            (*a, *b) = (k.stiff * 0.5 * (*a - REST).max(-1.2), k.stiff * 1.35 * 0.5 * *b);
        }
        let (one, hold, half) = (Four::all(1.0), Four::all(k.hold), Four::all(h * 0.25));
        let (least, most) = (Four::all(-0.1 * self.d), Four::all(0.15 * self.d));
        near.each(
            |s, i, j, [dx, dy, l, q], sum: &mut [Four; 2]| {
                let press = Four::all(s.a[i]) + Four::at(&s.a, j);
                let close = Four::all(s.b[i]) + Four::at(&s.b, j);
                // (most of what holds is between those that are nearly apart)
                let away = one - q;
                let m = (half * q * (press + close * q - hold * away * away)).max(least).min(most) / l.max(Four::all(1e-5));
                let (fx, fy) = (dx * m, dy * m);
                *sum = [sum[0] + fx, sum[1] + fy];
                (Four::at(&s.c, j) + fx).to(&mut s.c, j);
                (Four::at(&s.d, j) + fy).to(&mut s.d, j);
            },
            |s, i, [fx, fy]| (s.c[i], s.d[i]) = (s.c[i] - fx, s.d[i] - fy),
        );
        for (l, i) in near.who.iter().enumerate() {
            let x = &mut self.x[*i as usize];
            *x = (x.0 + near.c[l], x.1 + near.d[l]);
        }
        self.near = near;
        // what is hard stays hard; it sticks a little
        for w in &self.walls {
            for (i, x) in self.x.iter_mut().enumerate() {
                let (deep, out, by) = match w {
                    Wall::Line(p, n) => ((x.0 - p.0) * n.0 + (x.1 - p.1) * n.1, *n, (0.0, 0.0)),
                    Wall::Box(f) => {
                        let (d, n) = f.far(*x);
                        (d, n, (0.0, 0.0))
                    }
                    Wall::In(f) => {
                        let (d, n) = f.far(*x);
                        (-d, (-n.0, -n.1), (0.0, 0.0))
                    }
                    Wall::Ball(c, r, v) => {
                        let (dx, dy) = (x.0 - c.0, x.1 - c.1);
                        let l = long(dx, dy).max(1e-3);
                        (l - r, (dx / l, dy / l), *v)
                    }
                };
                let deep = deep - self.d * 0.5;
                if deep < 0.0 {
                    *x = (x.0 - out.0 * deep, x.1 - out.1 * deep);
                    let (tx, ty) = (x.0 - self.was[i].0 - by.0 * STEP, x.1 - self.was[i].1 - by.1 * STEP);
                    let along = tx * -out.1 + ty * out.0;
                    *x = (x.0 + out.1 * along * 0.12, x.1 - out.0 * along * 0.12);
                }
            }
        }
        for i in 0..n {
            self.v[i] = ((self.x[i].0 - self.was[i].0) / STEP, (self.x[i].1 - self.was[i].1) / STEP);
        }
    }

    /// The skin: how far each of w x h points is from it, `step` apart from
    /// `at` on; no more than `most` either way (Zhu, Bridson 2005)
    pub fn skin(&self, at: V, step: V, (w, h): (usize, usize), most: f32, out: &mut Vec<f32>) {
        let reach = self.d * 2.3;
        let r = self.d * 0.72;
        // for each point: how much is near it, and where that is (seen from `at`).
        // Four at once: a row is as long as that needs
        let row = padded(w) + 4;
        let mut sum = vec![0f32; 3 * row * h];
        let (much, rest) = sum.split_at_mut(row * h);
        let (sx, sy) = rest.split_at_mut(row * h);
        let less = 1.0 / (reach * reach);
        let mut wide: Vec<f32> = Vec::with_capacity(64);
        let one = Four::all(1.0);
        for p in &self.x {
            let (x, y) = (p.0 - at.0, p.1 - at.1);
            let (px, py) = (x / step.0, y / step.1);
            let (rx, ry) = (reach / step.0, reach / step.1);
            if px + rx < 0.0 || py + ry < 0.0 {
                continue;
            }
            // (the first point inside, the last; `as` cuts off, and calls nothing)
            let up = |v: f32| v as usize + ((v as usize as f32) < v) as usize;
            let (x0, x1) = (up(px - rx), ((px + rx) as usize).min(w - 1));
            let (y0, y1) = (up(py - ry), ((py + ry) as usize).min(h - 1));
            if x1 < x0 || y1 < y0 {
                continue;
            }
            let many = padded(x1 + 1 - x0);
            wide.clear();
            wide.extend((0..many).map(|n| {
                let d = x - (x0 + n) as f32 * step.0;
                1.0 - d * d * less
            }));
            let (qx, qy, o) = (Four::all(x), Four::all(y), Four::all(0.0));
            for line in y0..=y1 {
                let d = y - line as f32 * step.1;
                let off = Four::all(d * d * less);
                let c = line * row + x0;
                let to = much[c..c + many].chunks_exact_mut(4).zip(sx[c..c + many].chunks_exact_mut(4)).zip(sy[c..c + many].chunks_exact_mut(4));
                for (((m, x), y), w) in to.zip(wide.chunks_exact(4)) {
                    let s = (Four::at(w, 0) - off).max(o);
                    let k = s * s * s;
                    (Four::at(m, 0) + k).to(m, 0);
                    (Four::at(x, 0) + k * qx).to(x, 0);
                    (Four::at(y, 0) + k * qy).to(y, 0);
                }
            }
        }
        out.clear();
        out.resize(w * h, most);
        let (top, low, o) = (Four::all(most), Four::all(-most), Four::all(0.0));
        for (y, line) in out.chunks_exact_mut(w).enumerate() {
            let gy = Four::all(y as f32 * step.1);
            for x in (0..w).step_by(4) {
                // (the last four of a line: some of them again)
                let x = x.min(w.saturating_sub(4));
                let c = y * row + x;
                let k = Four::at(much, c);
                let gx = Four(four::get(&[0, 1, 2, 3].map(|n| (x + n) as f32 * step.0)));
                let by = one / k.max(Four::all(1e-9));
                let (dx, dy) = (Four::at(sx, c) * by - gx, Four::at(sy, c) * by - gy);
                // (where there is nothing: as far as can be)
                let none = (Four::all(1e-5) - k).max(o) * Four::all(1e12);
                ((dx * dx + dy * dy).root() - Four::all(r) + none).min(top).max(low).to(line, x);
            }
        }
    }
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
fn byte(v: f32, most: f32) -> u8 {
    (128.5 + v / (2.0 * most) * 127.0).clamp(1.0, 255.0) as u8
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

/// Particles as a field over this form. `room`: no further than that; `lay`: how
/// much of it counts, 0..1; `fine`: how far apart its points should be
/// (`on`: it clings to these, however thin it is there)
pub fn field(s: &Sim, form: &Form, on: &[Form], room: [f32; 4], lay: f32, fine: f32) -> Field {
    let a = on.iter().fold(s.around(), |a, f| [a[0].min(f.c.0 - f.b.0), a[1].min(f.c.1 - f.b.1), a[2].max(f.c.0 + f.b.0), a[3].max(f.c.1 + f.b.1)]);
    let out = s.d * 2.5;
    let b = [a[0].min(form.c.0 - form.b.0) - out, a[1].min(form.c.1 - form.b.1) - out, a[2].max(form.c.0 + form.b.0) + out, a[3].max(form.c.1 + form.b.1) + out];
    let b = [b[0].max(room[0]), b[1].max(room[1]), b[2].min(room[2]), b[3].min(room[3])];
    let (bw, bh) = ((b[2] - b[0]).max(8.0), (b[3] - b[1]).max(8.0));
    let step = fine.max(bw / 254.0).max(bh / 254.0);
    let (w, h) = ((bw / step).ceil() as usize + 1, (bh / step).ceil() as usize + 1);
    let at = (b[0], b[1]);
    let most = 12.0;
    let mut f = Vec::new();
    s.skin(at, (step, step), (w, h), most, &mut f);
    let mut d = vec![0u8; w * h];
    let (top, low, o) = (Four::all(most), Four::all(-most), Four::all(0.0));
    let gain = Four::all(lay / (2.0 * most) * 127.0);
    let (k, less) = (Four::all(7.0), Four::all(1.0 / 7.0));
    for (y, (line, d)) in f.chunks_exact(w).zip(d.chunks_exact_mut(w)).enumerate() {
        let py = Four::all(at.1 + y as f32 * step);
        for x in (0..w).step_by(4) {
            // (the last four of a line: some of them again)
            let from = x.min(w.saturating_sub(4));
            let px = Four(four::get(&[0, 1, 2, 3].map(|n| at.0 + (from + n) as f32 * step)));
            let mut v = Four::at(line, from);
            for f in on {
                let e = f.off(px, py);
                let h = (k - (v - e).abs()).max(o) * less;
                v = v.min(e) - h * h * Four::all(7.0 * 0.25);
            }
            let v = (v.max(low) - form.off(px, py).max(low).min(top)) * gain + Four::all(128.5);
            d[from..from + 4].copy_from_slice(&four::bytes(v.max(Four::all(1.0)).min(Four::all(255.0)).0));
        }
    }
    let used = [a[0] - s.d, a[1] - s.d, a[2] + s.d, a[3] + s.d];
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
    /// it runs out and gets up again
    Melt,
    /// it flows into a bubble: from the middle of its side, from its lower end
    Pour,
    PourLow,
    /// a drop comes out below, hangs, and is pulled up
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
            let k = dt / 0.35;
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
    let mut sum = vec![0f32; w * h];
    for p in all.iter().filter(|p| p.film.grid() == (w, h)) {
        let many = p.film.frames();
        let u = (p.t * p.film.fps()).clamp(0.0, if p.film.round() { many as f32 } else { many as f32 - 1.0 });
        let (n, k) = (u as usize % many, u.fract());
        let next = if p.film.round() { (n + 1) % many } else { (n + 1).min(many - 1) };
        let (a, c) = (&p.d[n * w * h..][..w * h], &p.d[next * w * h..][..w * h]);
        let amp = p.amp * smooth(p.on);
        for y in 0..h {
            let row = if p.flip.1 { h - 1 - y } else { y } * w;
            for x in 0..w {
                let i = row + if p.flip.0 { w - 1 - x } else { x };
                sum[y * w + x] += (mix(a[i] as f32, c[i] as f32, k) - 128.0) * amp;
            }
        }
    }
    // from the film's own size to that of the body
    let k = (form.b.0 / b.0, form.b.1 / b.1);
    let size = ((b.0 + m.0) * k.0, (b.1 + m.1) * k.1);
    let at = (form.c.0 - size.0, form.c.1 - size.1);
    let step = (2.0 * size.0 / (w as f32 - 1.0), 2.0 * size.1 / (h as f32 - 1.0));
    let most = BAND * k.1;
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
mod lanes {
    use super::*;

    /// each two that touch are met once, whoever they are and however they lie
    #[test]
    fn who_is_near() {
        let mut seed = 5u32;
        let mut any = |most: f32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / 16_777_216.0 * most
        };
        for (n, w, h, d) in [(420usize, 70.0f32, 58.0f32, 3.0f32), (240, 60.0, 50.0, 4.0), (300, 1900.0, 1060.0, 3.0), (200, 900.0, 0.0, 3.0), (90, 0.5, 300.0, 3.0), (3, 5.0, 5.0, 3.0), (1, 5.0, 5.0, 3.0)] {
            let mut x: Vec<V> = (0..n).map(|_| (300.0 + any(w), -40.0 + any(h))).collect();
            let mut near = Near::default();
            for turn in 0..12 {
                let a = x.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
                near.sort(&x, d, a);
                let mut seen = std::collections::HashSet::new();
                near.each(
                    |s, i, j, [.., q], _: &mut [Four; 0]| {
                        let mut l = [0.0; 4];
                        q.to(&mut l, 0);
                        for (k, _) in l.iter().enumerate().filter(|q| *q.1 > 0.004) {
                            let (a, b) = (s.who[i], s.who[j + k]);
                            assert!(seen.insert((a.min(b), a.max(b))), "{a} {b} twice");
                        }
                    },
                    |_, _, _| (),
                );
                for i in 0..n {
                    for j in i + 1..n {
                        let q = 1.0 - long(x[i].0 - x[j].0, x[i].1 - x[j].1) / (2.0 * d);
                        assert!(q < 0.01 || seen.contains(&(i as u16, j as u16)), "{n} {turn}: {i} {j} {q}");
                    }
                }
                for p in &mut x {
                    *p = (p.0 + any(6.0) - 3.0, p.1 + any(6.0) - 3.0);
                }
            }
        }
    }
    /// what is worked out four at a time is what it is for one
    #[test]
    fn four_are_one() {
        let f = Form { c: (3.0, -2.0), b: (34.0, 20.0), r: 12.0 };
        for n in 0..400 {
            let (x, y) = ([0, 1, 2, 3].map(|k| (n % 40) as f32 * 2.3 - 45.0 + k as f32 * 0.7), (n / 40) as f32 * 7.1 - 34.0);
            let mut l = [0.0; 4];
            f.off(Four(four::get(&x)), Four::all(y)).to(&mut l, 0);
            for (x, v) in x.iter().zip(l) {
                assert!((f.far((*x, y)).0 - v).abs() < 1e-3, "{x} {y}: {v}");
            }
        }
        assert_eq!(four::bytes(four::get(&[1.0, 128.5, 254.99, 255.0])), [1, 128, 254, 255]);
        assert_eq!(Four(four::get(&[1.0, 2.0, 3.0, 4.5])).sum(), 10.5);
        assert!((0..9).all(|n| padded(n) >= n && padded(n) % 4 == 0 && padded(n) < n + 4));
    }
}

#[cfg(test)]
#[path = "goo_films.rs"]
mod films;
