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
            let l = ax.hypot(ay).max(1e-4);
            (l - r, (sx * ax / l, sy * ay / l))
        } else if ax > ay {
            (ax - r, (sx, 0.0))
        } else {
            (ay - r, (0.0, sy))
        }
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
    /// (cell, particle), sorted; the first of each cell
    grid: Vec<(u32, u32)>,
    pairs: Vec<(u32, u32, f32, V)>,
}

/// so many particles of this distance fill an area (measured: `they_fill_it`)
const PACK: f32 = 0.735;

impl Sim {
    /// the form, full of `n` of them
    pub fn new(form: Form, n: usize, kind: Kind) -> Sim {
        let mut s = Sim { x: Vec::with_capacity(n), v: vec![(0.0, 0.0); n], d: 1.0, kind, form, with: (0.0, 0.0), walls: Vec::new(), left: 0.0, was: Vec::new(), grid: Vec::new(), pairs: Vec::new() };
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
            let k = 1.0 - ((x.0 - at.0).hypot(x.1 - at.1) / r).min(1.0);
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
            if (x.0 - at.0).hypot(x.1 - at.1) < r {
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

    fn neighbours(&mut self) {
        let h = self.d * 2.0;
        let cell = |p: V| ((p.0 / h).floor() as i32, (p.1 / h).floor() as i32);
        const SIZE: u32 = 4096;
        let key = |c: (i32, i32)| (c.0 as u32).wrapping_mul(73_856_093).wrapping_add((c.1 as u32).wrapping_mul(19_349_663)) % SIZE;
        self.grid.clear();
        self.grid.extend(self.x.iter().enumerate().map(|(n, p)| (key(cell(*p)), n as u32)));
        self.grid.sort_unstable();
        let mut first = [u32::MAX; SIZE as usize];
        for (n, g) in self.grid.iter().enumerate().rev() {
            first[g.0 as usize] = n as u32;
        }
        self.pairs.clear();
        for (i, p) in self.x.iter().enumerate() {
            let c = cell(*p);
            for (ox, oy) in [(0, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let k = key((c.0 + ox, c.1 + oy));
                let mut n = first[k as usize] as usize;
                while let Some((_, j)) = self.grid.get(n).filter(|g| g.0 == k) {
                    n += 1;
                    let j = *j as usize;
                    let q = self.x[j];
                    // (another cell with the same key)
                    if cell(q) != (c.0 + ox, c.1 + oy) || (ox, oy) == (0, 0) && j <= i {
                        continue;
                    }
                    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
                    let l = dx.hypot(dy);
                    if l < h {
                        let way = if l > 1e-4 { (dx / l, dy / l) } else { (((i * 7) as f32).sin(), ((i * 7) as f32).cos()) };
                        self.pairs.push((i as u32, j as u32, 1.0 - l / h, way));
                    }
                }
            }
        }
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
        // neighbours go the same way
        self.neighbours();
        if k.thick > 0.0 {
            for &(i, j, q, _) in &self.pairs {
                let (i, j) = (i as usize, j as usize);
                let c = k.thick * q;
                let (dx, dy) = ((self.v[j].0 - self.v[i].0) * c, (self.v[j].1 - self.v[i].1) * c);
                self.v[i] = (self.v[i].0 + dx, self.v[i].1 + dy);
                self.v[j] = (self.v[j].0 - dx, self.v[j].1 - dy);
            }
        }
        self.was.clone_from(&self.x);
        for (x, v) in self.x.iter_mut().zip(&mut self.v) {
            let l = v.0.hypot(v.1);
            if l > FAST {
                *v = (v.0 * FAST / l, v.1 * FAST / l);
            }
            *x = (x.0 + v.0 * STEP, x.1 + v.1 * STEP);
        }
        // density: too much pushes away, too little pulls together
        let mut rho = vec![(0f32, 0f32); n];
        for p in &mut self.pairs {
            let (a, b) = (self.x[p.0 as usize], self.x[p.1 as usize]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l = dx.hypot(dy);
            p.2 = (1.0 - l / h).max(0.0);
            if l > 1e-4 {
                p.3 = (dx / l, dy / l);
            }
            let (q2, q3) = (p.2 * p.2, p.2 * p.2 * p.2);
            for i in [p.0, p.1] {
                let r = &mut rho[i as usize];
                *r = (r.0 + q2, r.1 + q3);
            }
        }
        const REST: f32 = 1.9;
        let mut far = vec![(0f32, 0f32); n];
        for &(i, j, q, way) in &self.pairs {
            let (a, b) = (rho[i as usize], rho[j as usize]);
            let press = k.stiff * 0.5 * ((a.0 - REST).max(-1.2) + (b.0 - REST).max(-1.2));
            let near = k.stiff * 1.35 * (a.1 + b.1) * 0.5;
            // (most of it between those that are nearly apart)
            let hold = k.hold * q * (1.0 - q) * (1.0 - q);
            let m = (h * 0.5 * (press * q + near * q * q - hold)).clamp(-0.2 * self.d, 0.3 * self.d);
            let (fx, fy) = (way.0 * m * 0.5, way.1 * m * 0.5);
            let f = &mut far[i as usize];
            *f = (f.0 - fx, f.1 - fy);
            let f = &mut far[j as usize];
            *f = (f.0 + fx, f.1 + fy);
        }
        for (x, f) in self.x.iter_mut().zip(&far) {
            *x = (x.0 + f.0, x.1 + f.1);
        }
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
                        let l = dx.hypot(dy).max(1e-3);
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
        let mut sum = vec![(0f32, 0f32, 0f32); w * h];
        for p in &self.x {
            let (px, py) = ((p.0 - at.0) / step.0, (p.1 - at.1) / step.1);
            let (rx, ry) = (reach / step.0, reach / step.1);
            let (x0, x1) = ((px - rx).ceil().max(0.0) as usize, (px + rx).floor().min(w as f32 - 1.0));
            let (y0, y1) = ((py - ry).ceil().max(0.0) as usize, (py + ry).floor().min(h as f32 - 1.0));
            if x1 < 0.0 || y1 < 0.0 {
                continue;
            }
            for y in y0..=y1 as usize {
                for x in x0..=x1 as usize {
                    let g = (at.0 + x as f32 * step.0, at.1 + y as f32 * step.1);
                    let s = ((p.0 - g.0).powi(2) + (p.1 - g.1).powi(2)) / (reach * reach);
                    if s < 1.0 {
                        let k = (1.0 - s).powi(3);
                        let a = &mut sum[y * w + x];
                        *a = (a.0 + k, a.1 + k * p.0, a.2 + k * p.1);
                    }
                }
            }
        }
        out.clear();
        out.extend(sum.iter().enumerate().map(|(n, s)| {
            if s.0 < 1e-5 {
                return most;
            }
            let g = (at.0 + (n % w) as f32 * step.0, at.1 + (n / w) as f32 * step.1);
            (((s.1 / s.0 - g.0).hypot(s.2 / s.0 - g.1)) - r).clamp(-most, most)
        }));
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
    let d = f.iter().enumerate().map(|(n, v)| {
        let p = (at.0 + (n % w) as f32 * step, at.1 + (n / w) as f32 * step);
        let v = on.iter().fold(*v, |v, f| {
            let (o, k) = (f.far(p).0, 7.0);
            let h = (k - (v - o).abs()).max(0.0) / k;
            v.min(o) - h * h * k * 0.25
        });
        byte((v.max(-most) - form.far(p).0.clamp(-most, most)) * lay, most)
    });
    let d = d.collect();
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
#[path = "goo_films.rs"]
mod films;
