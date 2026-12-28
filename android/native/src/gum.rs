//! What it is made of: rubber, one piece. A sheet of triangles that remembers
//! its form: pulled it becomes long and thin and never tears, let go it snaps
//! back and wobbles, thrown at something it is flat for a moment and bounces.
//!
//! The material is the one rubber is reckoned with (neo-Hookean), as two
//! constraints for each triangle: one minds being stretched, the other minds
//! being made smaller (Macklin, Müller 2021), worked out in small steps (XPBD).
//!
//! It is seen from the middle of its form, and goes where that goes: what it
//! feels of the way is only how the speed changes, and no more than it can bear.
//! So the fastest hand there is does not crumple it.
use crate::four::Four;
use crate::goo::{Form, Wall, V};

/// How it behaves
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    /// how fast a push runs through it (pixels/s): soft .. taut
    pub firm: f32,
    /// how fast a wobble dies away, by what rubs inside (1/s)
    pub damp: f32,
    /// how hard all of it is drawn to its place (1/s, as a spring), and how much
    /// of that swinging is left out (1: all of it)
    pub pull: f32,
    pub calm: f32,
    /// the air: it takes from every movement (1/s)
    pub air: f32,
    /// and this is how it trails behind a hand (1/s)
    pub trail: f32,
    /// pixels/s2, downwards
    pub fall: f32,
    /// how it sticks to what is hard, 0..1
    pub grip: f32,
}
pub const RUBBER: Kind = Kind { firm: 330.0, damp: 2.6, pull: 13.0, calm: 0.1, air: 1.2, trail: 11.0, fall: 0.0, grip: 0.3 };

/// what has hold of it
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Hold {
    /// nothing: it is drawn to its place
    #[default]
    Place,
    /// a hand has its middle
    Hand,
    /// it lies, falls, bounces; only what is up stays up
    Free,
}

/// a step
const STEP: f32 = 1.0 / 120.0;
/// nothing in it is faster (pixels/s); no push from outside makes it faster than
const FAST: f32 = 2600.0;
const PUSH: f32 = 640.0;
/// nor is the air stronger (pixels/s2)
const WIND: f32 = 10000.0;
/// so many times as long, not more: there it is taut. (Only what holds on to
/// something becomes really long)
const TAUT: f32 = 2.5;
const LONG: f32 = 4.6;
/// it minds being made smaller so much more than being stretched
const SAME: f32 = 12.0;
/// how hard a hand has its middle (1/s)
const HAND: f32 = 85.0;

/// four triangles that have no corner in common
struct Quad {
    n: [[usize; 4]; 3],
    /// from the sides as they are to how far they are from what they were
    m: [[f32; 4]; 4],
    /// how large each is, as a part of all of it, times how many points there are
    a: [f32; 4],
}

pub struct Gum {
    /// where each point is, seen from the middle of the form, and how fast
    pub x: Vec<V>,
    pub v: Vec<V>,
    pub kind: Kind,
    pub form: Form,
    pub hold: Hold,
    pub walls: Vec<Wall>,
    /// a step is made of so many small ones
    pub small: usize,
    /// how fast the form is, smoothly
    with: V,
    rings: usize,
    /// where each would be in the plain form
    rest: Vec<V>,
    /// how much of it a hand has
    mid: Vec<f32>,
    quads: Vec<Quad>,
    /// it is stuck there (on the screen) until it is pulled off, so far
    stuck: Vec<Option<V>>,
    holds: f32,
    /// from where to where it was stuck
    patch: V,
    laid: Form,
    left: f32,
    was: Vec<V>,
    turn: bool,
}

/// all triangles of so many rings (6 points in the first, 12 in the second, ..)
fn net(rings: usize) -> Vec<[usize; 3]> {
    let first = |k: usize| if k == 0 { 0 } else { 1 + 3 * k * (k - 1) };
    let at = |k: usize, i: usize| first(k) + if k == 0 { 0 } else { i % (6 * k) };
    let mut l = Vec::with_capacity(6 * rings * rings);
    for k in 0..rings {
        for side in 0..6 {
            for i in 0..=k {
                let (inn, out) = (side * k + i, side * (k + 1) + i);
                l.push([at(k, inn), at(k + 1, out), at(k + 1, out + 1)]);
                if i < k {
                    l.push([at(k, inn), at(k + 1, out + 1), at(k, inn + 1)]);
                }
            }
        }
    }
    l
}
/// four by four, so that none of a four touches another of it
fn fours(all: &[[usize; 3]]) -> Vec<Quad> {
    let mut open: Vec<Vec<[usize; 3]>> = Vec::new();
    for t in all {
        match open.iter_mut().find(|q| q.len() < 4 && q.iter().flatten().all(|n| !t.contains(n))) {
            Some(q) => q.push(*t),
            None => open.push(vec![*t]),
        }
    }
    // (one that has no three others: the same again, that changes nothing)
    let at = |q: &[[usize; 3]], k: usize| [0, 1, 2, 3].map(|n| q[n % q.len()][k]);
    open.iter().map(|q| Quad { n: [at(q, 0), at(q, 1), at(q, 2)], m: [[0.0; 4]; 4], a: [0.0; 4] }).collect()
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// this long at most, and shorter ones hardly less than they are
fn bears(v: V, most: f32) -> V {
    let k = 1.0 / (1.0 + v.0.hypot(v.1) / most);
    (v.0 * k, v.1 * k)
}

impl Gum {
    pub fn new(form: Form, rings: usize, kind: Kind) -> Gum {
        let n = 1 + 3 * rings * (rings + 1);
        let mut mid = vec![1.0];
        for k in 1..=rings {
            let far = k as f32 / rings as f32;
            mid.extend(std::iter::repeat_n((1.0 - far / 0.7).max(0.0), 6 * k));
        }
        let mut g = Gum {
            x: Vec::new(),
            v: vec![(0.0, 0.0); n],
            kind,
            form,
            hold: Hold::Place,
            walls: Vec::new(),
            small: 4,
            with: (0.0, 0.0),
            rings,
            rest: vec![(0.0, 0.0); n],
            mid,
            quads: fours(&net(rings)),
            stuck: vec![None; n],
            holds: 0.0,
            patch: (0.0, 0.0),
            laid: Form::default(),
            left: 0.0,
            was: Vec::new(),
            turn: false,
        };
        g.lay();
        g.x = g.rest.clone();
        g
    }
    /// how each lies in a form like this, and what the triangles are then
    fn lay(&mut self) {
        let f = self.form;
        if (f.b, f.r) == (self.laid.b, self.laid.r) {
            return;
        }
        self.laid = f;
        let mut n = 1;
        for k in 1..=self.rings {
            let s = k as f32 / self.rings as f32;
            for i in 0..6 * k {
                let p = f.rim(i as f32 / (6 * k) as f32);
                self.rest[n] = (p.0 * s, p.1 * s);
                n += 1;
            }
        }
        let by = self.rest.len() as f32 / f.area().max(1e-3) * 0.5;
        for q in &mut self.quads {
            for l in 0..4 {
                let [a, b, c] = q.n.map(|n| self.rest[n[l]]);
                let (p, q2) = ((b.0 - a.0, b.1 - a.1), (c.0 - a.0, c.1 - a.1));
                // (a form without any width has no triangles)
                let det = p.0 * q2.1 - p.1 * q2.0;
                let one = if det.abs() < 1e-3 { 0.0 } else { 1.0 / det };
                for (m, v) in q.m.iter_mut().zip([q2.1 * one, -q2.0 * one, -p.1 * one, p.0 * one]) {
                    m[l] = v;
                }
                q.a[l] = (det.abs() * by).max(1e-3);
            }
        }
    }
    /// Its form is there now, and like that; `dt` since the last time
    pub fn follow(&mut self, form: Form, dt: f32) {
        let was = std::mem::replace(&mut self.form, form);
        if dt > 0.0 {
            // (a finger is not told of each time the screen is drawn)
            let g = 1.0 - (-dt * 45.0).exp();
            let now = ((form.c.0 - was.c.0) / dt, (form.c.1 - was.c.1) / dt);
            let by = ((now.0 - self.with.0) * g, (now.1 - self.with.1) * g);
            self.with = (self.with.0 + by.0, self.with.1 + by.1);
            self.push((-by.0, -by.1));
        }
        // what is larger or smaller is that already
        let g = (form.b.0 / was.b.0.max(1.0), form.b.1 / was.b.1.max(1.0));
        if g != (1.0, 1.0) {
            self.x.iter_mut().for_each(|x| *x = (x.0 * g.0, x.1 * g.1));
        }
    }
    /// Nothing carries it any more: it goes on as fast as it was, by itself
    pub fn loose(&mut self) {
        let by = std::mem::take(&mut self.with);
        self.v.iter_mut().for_each(|v| *v = (v.0 + by.0, v.1 + by.1));
    }
    /// It stays where it is, but this is its form now
    pub fn seen_from(&mut self, form: Form) {
        let by = (self.form.c.0 - form.c.0, self.form.c.1 - form.c.1);
        self.x.iter_mut().for_each(|x| *x = (x.0 + by.0, x.1 + by.1));
        self.form = form;
    }
    /// off it goes, that fast
    pub fn hop(&mut self, v: V) {
        self.v.fill(v);
    }
    /// how much of a pull that way each feels: the side that is ahead, its tip most
    fn side(&self, n: usize, u: V) -> f32 {
        let (p, b) = (self.rest[n], self.form.b);
        let far = (b.0 * u.0).hypot(b.1 * u.1).max(1.0);
        let wide = (b.0 * u.1).hypot(b.1 * u.0).max(1.0);
        let (a, q) = ((p.0 * u.0 + p.1 * u.1) / far, (p.0 * u.1 - p.1 * u.0) / wide);
        smooth((a + 0.12) / 1.12) * (1.0 - 0.45 * q * q)
    }
    /// all of it is faster by that; the side that is ahead feels it
    fn push(&mut self, by: V) {
        let l = by.0.hypot(by.1);
        if l < 0.5 {
            return;
        }
        let u = (by.0 / l, by.1 / l);
        for n in 0..self.v.len() {
            let k = self.side(n, u);
            let v = self.v[n];
            let to = (v.0 + by.0 * k, v.1 + by.1 * k);
            let (was, now) = (v.0.hypot(v.1), to.0.hypot(to.1));
            let g = if now > PUSH { was.max(PUSH).min(now) / now } else { 1.0 };
            self.v[n] = (to.0 * g, to.1 * g);
        }
    }
    /// what lies at this line now stays there until it is pulled off, so far
    pub fn stick(&mut self, x: f32, far: f32) {
        (self.holds, self.patch) = (far, (f32::MAX, f32::MIN));
        for (n, s) in self.stuck.iter_mut().enumerate() {
            let p = (self.form.c.0 + self.x[n].0, self.form.c.1 + self.x[n].1);
            if (p.0 - x).abs() < 3.0 {
                *s = Some(p);
                self.patch = (self.patch.0.min(p.1), self.patch.1.max(p.1));
            }
        }
    }
    pub fn sticks(&self) -> bool {
        self.stuck.iter().any(Option::is_some)
    }
    /// it lies in its form, and hardly moves any more
    pub fn calm(&self) -> bool {
        self.x.iter().zip(&self.v).zip(&self.rest).all(|((x, v), r)| (x.0 - r.0).abs() + (x.1 - r.1).abs() < 0.8 && v.0.abs() + v.1.abs() < 14.0)
    }
    /// how far its inside is from its place, and how fast it goes
    fn heart(&self) -> (V, V) {
        let (mut m, mut w, mut all) = ((0.0, 0.0), (0.0, 0.0), 0.0);
        for (((x, v), r), g) in self.x.iter().zip(&self.v).zip(&self.rest).zip(&self.mid) {
            m = (m.0 + (x.0 - r.0) * g, m.1 + (x.1 - r.1) * g);
            w = (w.0 + v.0 * g, w.1 + v.1 * g);
            all += g;
        }
        ((m.0 / all, m.1 / all), (w.0 / all, w.1 / all))
    }
    /// what is inside of it goes with that
    pub fn drift(&self) -> V {
        self.heart().0
    }
    /// the middle of all of it, on the screen; and how deep down it is
    pub fn middle(&self) -> V {
        let (n, s) = (self.x.len() as f32, self.x.iter().fold((0.0, 0.0), |s, x| (s.0 + x.0, s.1 + x.1)));
        (self.form.c.0 + s.0 / n, self.form.c.1 + s.1 / n)
    }
    pub fn lowest(&self) -> f32 {
        self.form.c.1 + self.x.iter().map(|x| x.1).fold(f32::MIN, f32::max)
    }

    /// on by dt, in steps that are always the same. `force`: more that pulls at
    /// a point (which, where on the screen, how fast): pixels/s2
    pub fn run(&mut self, dt: f32, mut force: impl FnMut(usize, V, V) -> V) {
        self.lay();
        self.left += dt;
        let mut most = 7;
        while self.left >= STEP && most > 0 {
            self.left -= STEP;
            most -= 1;
            self.step(&mut force);
        }
        self.left = self.left.min(STEP);
    }

    fn step(&mut self, force: &mut impl FnMut(usize, V, V) -> V) {
        let (k, n, h) = (self.kind, self.x.len(), STEP / self.small as f32);
        let w = bears((-self.with.0 * k.trail, -self.with.1 * k.trail), WIND);
        let l = w.0.hypot(w.1);
        let u = if l > 1.0 { (w.0 / l, w.1 / l) } else { (0.0, 0.0) };
        // what pulls at it (that changes little from one small step to the next)
        let c = self.form.c;
        let pull: Vec<V> = (0..n)
            .map(|i| {
                let (x, v) = (self.x[i], self.v[i]);
                let f = force(i, (c.0 + x.0, c.1 + x.1), v);
                let g = if l > 1.0 { self.side(i, u) } else { 0.0 };
                (f.0 + w.0 * g, f.1 + w.1 * g + k.fall)
            })
            .collect();
        let give = 1.0 / (k.firm * k.firm * h * h);
        let slow = 1.0 / (1.0 + k.air * h);
        for turn in 1..=self.small {
            self.was.clone_from(&self.x);
            // (how far the form is from where it was then, on the screen)
            let ago = self.left + STEP - turn as f32 * h;
            let c = (c.0 - self.with.0 * ago, c.1 - self.with.1 * ago);
            let (m, w) = self.heart();
            // to its place, all of it alike when nothing else holds it
            let (to, a, hand) = match self.hold {
                Hold::Place => ((0.0, 0.0), k.pull, (0.0, 0.0)),
                Hold::Hand => ((0.0, 0.0), k.pull * 0.45, (-m.0 * HAND * HAND - w.0 * 1.5 * HAND, -m.1 * HAND * HAND - w.1 * 1.5 * HAND)),
                Hold::Free => {
                    let s = self.x.iter().fold((0.0, 0.0), |s, x| (s.0 + x.0, s.1 + x.1));
                    ((s.0 / n as f32, s.1 / n as f32), k.pull, (0.0, 0.0))
                }
            };
            let calm = if self.hold == Hold::Free { 0.0 } else { 2.0 * k.calm * a };
            for i in 0..n {
                let (x, v, r, g) = (self.x[i], self.v[i], self.rest[i], self.mid[i]);
                let ax = (to.0 + r.0 - x.0) * a * a - v.0 * calm + hand.0 * g + pull[i].0;
                let ay = (to.1 + r.1 - x.1) * a * a - v.1 * calm + hand.1 * g + pull[i].1;
                let v = ((v.0 + ax * h) * slow, (v.1 + ay * h) * slow);
                let l = v.0 * v.0 + v.1 * v.1;
                let g = if l > FAST * FAST { FAST / l.sqrt() } else { 1.0 } * h;
                self.x[i] = (x.0 + v.0 * g, x.1 + v.1 * g);
            }
            self.give(give);
            self.hard(c, h);
            for (i, s) in self.stuck.iter_mut().enumerate() {
                let Some(p) = *s else { continue };
                let at = (p.0 - c.0, p.1 - c.1);
                // (they come off one after the other, from the ends to the middle)
                let far = ((p.1 - self.patch.0) / (self.patch.1 - self.patch.0).max(1.0) * 2.0 - 1.0).abs();
                if (self.rest[i].0 - at.0).hypot(self.rest[i].1 - at.1) > self.holds * (1.0 + 0.3 * (1.0 - far)) {
                    *s = None;
                } else {
                    self.x[i] = at;
                }
            }
            let by = 1.0 / h;
            for ((v, x), w) in self.v.iter_mut().zip(&self.x).zip(&self.was) {
                *v = ((x.0 - w.0) * by, (x.1 - w.1) * by);
            }
        }
        self.untie();
        // the inside rubs: what moves against its neighbours, not all of it
        let c = Four::all((k.damp * STEP * 0.12 * (self.rings * self.rings) as f32).min(0.3));
        let third = Four::all(1.0 / 3.0);
        for q in &self.quads {
            let [i, j, k] = q.n;
            let p = [i, j, k].map(|i| pick(&self.v, i));
            let m = ((p[0].0 + p[1].0 + p[2].0) * third, (p[0].1 + p[1].1 + p[2].1) * third);
            for (i, p) in [i, j, k].into_iter().zip(p) {
                lay(&mut self.v, i, (p.0 + (m.0 - p.0) * c, p.1 + (m.1 - p.1) * c));
            }
        }
    }

    /// One that was turned inside out would stay so, held by those around it: its
    /// corners go home, whatever pulls at them
    fn untie(&mut self) {
        let mut mean = None;
        for q in &self.quads {
            let [a, b, c] = q.n.map(|n| pick(&self.x, n));
            let m = [0, 1, 2, 3].map(|k| Four::new(q.m[k]));
            let (p, r) = ((b.0 - a.0, b.1 - a.1), (c.0 - a.0, c.1 - a.1));
            // (how large each still is: once the area by once its own)
            let is = ((p.0 * r.1 - p.1 * r.0) * (m[0] * m[3] - m[1] * m[2])).all_of();
            for (l, _) in is.iter().enumerate().filter(|s| *s.1 < 0.12) {
                let to = *mean.get_or_insert_with(|| {
                    let s = self.x.iter().fold((0.0, 0.0), |s, x| (s.0 + x.0, s.1 + x.1));
                    if self.hold == Hold::Free { (s.0 / self.x.len() as f32, s.1 / self.x.len() as f32) } else { (0.0, 0.0) }
                });
                for n in [q.n[0][l], q.n[1][l], q.n[2][l]] {
                    let (x, r) = (&mut self.x[n], self.rest[n]);
                    *x = (x.0 + (to.0 + r.0 - x.0) * 0.07, x.1 + (to.1 + r.1 - x.1) * 0.07);
                    self.v[n] = (self.v[n].0 * 0.8, self.v[n].1 * 0.8);
                }
            }
        }
    }

    /// each triangle gives way, and pulls back
    fn give(&mut self, give: f32) {
        self.turn = !self.turn;
        let taut = if self.sticks() { LONG } else { TAUT };
        let (x, many) = (&mut self.x, self.quads.len());
        let o = Four::all(0.0);
        let (one, tiny, taut) = (Four::all(1.0), Four::all(1e-8), Four::all(taut));
        let (soft, hard) = (Four::all(give), Four::all(give / SAME));
        let same = Four::all(1.0 + 1.0 / SAME);
        for l in 0..many {
            // (there and back: else it would turn, slowly)
            let t = &self.quads[if self.turn { l } else { many - 1 - l }];
            let [i, j, k] = t.n;
            let m = t.m.map(Four::new);
            let size = one / Four::new(t.a);
            let (mut a, mut b, mut c) = (pick(x, i), pick(x, j), pick(x, k));
            // stretched
            {
                let (p, q) = ((b.0 - a.0, b.1 - a.1), (c.0 - a.0, c.1 - a.1));
                let f = [p.0 * m[0] + q.0 * m[2], p.0 * m[1] + q.0 * m[3], p.1 * m[0] + q.1 * m[2], p.1 * m[1] + q.1 * m[3]];
                let r = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2] + f[3] * f[3]).max(tiny).root();
                let by = one / r;
                let g1 = ((f[0] * m[0] + f[1] * m[1]) * by, (f[2] * m[0] + f[3] * m[1]) * by);
                let g2 = ((f[0] * m[2] + f[1] * m[3]) * by, (f[2] * m[2] + f[3] * m[3]) * by);
                let g0 = (o - g1.0 - g2.0, o - g1.1 - g2.1);
                let w = (g0.0 * g0.0 + g0.1 * g0.1 + g1.0 * g1.0 + g1.1 * g1.1 + g2.0 * g2.0 + g2.1 * g2.1).max(tiny);
                // (taut: it gives no more)
                let d = (r / (w + soft * size)).max((r - taut) / w);
                a = (a.0 - g0.0 * d, a.1 - g0.1 * d);
                b = (b.0 - g1.0 * d, b.1 - g1.1 * d);
                c = (c.0 - g2.0 * d, c.1 - g2.1 * d);
            }
            // made smaller, or turned inside out
            {
                let (p, q) = ((b.0 - a.0, b.1 - a.1), (c.0 - a.0, c.1 - a.1));
                let f = [p.0 * m[0] + q.0 * m[2], p.0 * m[1] + q.0 * m[3], p.1 * m[0] + q.1 * m[2], p.1 * m[1] + q.1 * m[3]];
                let e = f[0] * f[3] - f[1] * f[2] - same;
                let g1 = (f[3] * m[0] - f[2] * m[1], f[0] * m[1] - f[1] * m[0]);
                let g2 = (f[3] * m[2] - f[2] * m[3], f[0] * m[3] - f[1] * m[2]);
                let g0 = (o - g1.0 - g2.0, o - g1.1 - g2.1);
                let w = (g0.0 * g0.0 + g0.1 * g0.1 + g1.0 * g1.0 + g1.1 * g1.1 + g2.0 * g2.0 + g2.1 * g2.1).max(tiny);
                let d = e / (w + hard * size);
                a = (a.0 - g0.0 * d, a.1 - g0.1 * d);
                b = (b.0 - g1.0 * d, b.1 - g1.1 * d);
                c = (c.0 - g2.0 * d, c.1 - g2.1 * d);
            }
            lay(x, i, a);
            lay(x, j, b);
            lay(x, k, c);
        }
    }

    /// what is hard stays hard; it sticks a little. `c`: the form's middle now
    fn hard(&mut self, c: V, h: f32) {
        for w in &self.walls {
            // (what stands still goes the other way, seen from here)
            let back = (-self.with.0 * h, -self.with.1 * h);
            for (x, was) in self.x.iter_mut().zip(&self.was) {
                let p = (c.0 + x.0, c.1 + x.1);
                let (deep, out, by) = match w {
                    Wall::Line(q, n) => ((p.0 - q.0) * n.0 + (p.1 - q.1) * n.1, *n, back),
                    Wall::Box(f) => {
                        let (d, n) = f.far(p);
                        (d, n, back)
                    }
                    Wall::In(f) => {
                        let (d, n) = f.far(p);
                        (-d, (-n.0, -n.1), back)
                    }
                    Wall::Ball(q, r, v) => {
                        let (dx, dy) = (p.0 - q.0, p.1 - q.1);
                        let l = (dx * dx + dy * dy).sqrt().max(1e-3);
                        (l - r, (dx / l, dy / l), (back.0 + v.0 * h, back.1 + v.1 * h))
                    }
                };
                if deep < 0.0 {
                    *x = (x.0 - out.0 * deep, x.1 - out.1 * deep);
                    let (tx, ty) = (x.0 - was.0 - by.0, x.1 - was.1 - by.1);
                    let along = (tx * -out.1 + ty * out.0) * self.kind.grip;
                    *x = (x.0 + out.1 * along, x.1 - out.0 * along);
                }
            }
        }
    }

    /// Its outline on the screen, smooth: two points where there was one
    pub fn rim(&self) -> Vec<V> {
        let l = &self.x[self.x.len() - 6 * self.rings..];
        let (n, c) = (l.len(), self.form.c);
        let mut out = Vec::with_capacity(n * 2);
        for i in 0..n {
            let (a, b, d, e) = (l[(i + n - 1) % n], l[i], l[(i + 1) % n], l[(i + 2) % n]);
            out.push((c.0 + b.0, c.1 + b.1));
            let half = |a: f32, b: f32, d: f32, e: f32| (9.0 * (b + d) - a - e) / 16.0;
            out.push((c.0 + half(a.0, b.0, d.0, e.0), c.1 + half(a.1, b.1, d.1, e.1)));
        }
        out
    }
}
#[inline(always)]
fn pick(l: &[V], n: [usize; 4]) -> (Four, Four) {
    let p = n.map(|n| l[n]);
    (Four::new(p.map(|p| p.0)), Four::new(p.map(|p| p.1)))
}
#[inline(always)]
fn lay(l: &mut [V], n: [usize; 4], v: (Four, Four)) {
    let (x, y) = (v.0.all_of(), v.1.all_of());
    for k in 0..4 {
        l[n[k]] = (x[k], y[k]);
    }
}

/// How far each of w x h points is from a closed line, `step` apart from `at` on;
/// less than nothing inside; no more than `most` either way
pub fn skin(rim: &[V], at: V, step: V, (w, h): (usize, usize), most: f32, out: &mut Vec<f32>) {
    // the nearest piece of the line, squared; each only as far as it counts, and
    // four at a time: there is a little room at the end of each row
    let row = w + 4;
    let mut near = vec![most * most; row * h];
    let mut wind = vec![0i8; (w + 1) * h];
    let n = rim.len();
    let (kx, ky) = (1.0 / step.0, 1.0 / step.1);
    let from = |v: f32| v.ceil().max(0.0) as usize;
    let (o, one) = (Four::all(0.0), Four::all(1.0));
    let next = Four::all(4.0 * step.0);
    let first = Four::new([0.0, step.0, 2.0 * step.0, 3.0 * step.0]);
    for i in 0..n {
        let (a, b) = (rim[i], rim[(i + 1) % n]);
        let (a, b) = ((a.0 - at.0, a.1 - at.1), (b.0 - at.0, b.1 - at.1));
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let by = 1.0 / (dx * dx + dy * dy).max(1e-9);
        let (x0, x1) = (from((a.0.min(b.0) - most) * kx), ((a.0.max(b.0) + most) * kx).min(w as f32 - 1.0));
        let (y0, y1) = (from((a.1.min(b.1) - most) * ky), ((a.1.max(b.1) + most) * ky).min(h as f32 - 1.0));
        if x1 >= x0 as f32 && y1 >= y0 as f32 {
            let (fx, fy) = (Four::all(dx), Four::all(dy));
            let (gx, start) = (Four::all(dx * by), first + Four::all(x0 as f32 * step.0 - a.0));
            for y in y0..=y1 as usize {
                let py = y as f32 * step.1 - a.1;
                let (qy, ty) = (Four::all(py), Four::all(py * dy * by));
                let mut px = start;
                for d in near[y * row + x0..y * row + x0 + (x1 as usize + 4 - x0) / 4 * 4].chunks_exact_mut(4) {
                    let t = (px * gx + ty).max(o).min(one);
                    let (ex, ey) = (px - t * fx, qy - t * fy);
                    Four::at(d, 0).min(ex * ex + ey * ey).to(d, 0);
                    px = px + next;
                }
            }
        }
        // where it crosses a line of points: from there on it is in, or out again
        let (lo, hi, way) = if a.1 < b.1 { (a, b, 1) } else { (b, a, -1) };
        let mut y = from(lo.1 * ky);
        while y < h && (y as f32) * step.1 < hi.1 {
            let x = lo.0 + (hi.0 - lo.0) * ((y as f32 * step.1 - lo.1) / (hi.1 - lo.1));
            wind[y * (w + 1) + from(x * kx).min(w)] += way;
            y += 1;
        }
    }
    out.clear();
    out.reserve(w * h);
    for (line, wind) in near.chunks_exact(row).zip(wind.chunks_exact(w + 1)) {
        let mut inn = 0i8;
        out.extend(line[..w].iter().zip(wind).map(|(d, k)| {
            inn += k;
            if inn != 0 { -d.sqrt() } else { d.sqrt() }
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: Form = Form { c: (100.0, 100.0), b: (29.0, 27.0), r: 24.0 };
    fn run(g: &mut Gum, secs: f32) {
        for _ in 0..(secs * 120.0) as usize {
            g.follow(g.form, 1.0 / 120.0);
            g.run(1.0 / 120.0, |_, _, _| (0.0, 0.0));
        }
    }
    fn area(l: &[V]) -> f32 {
        (0..l.len()).map(|i| { let (a, b) = (l[i], l[(i + 1) % l.len()]); (a.0 * b.1 - a.1 * b.0) / 2.0 }).sum::<f32>()
    }
    fn far(l: &[V]) -> f32 {
        l.iter().map(|p| F.far(*p).0.abs()).fold(0.0, f32::max)
    }
    fn size(l: &[V]) -> V {
        let b = l.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
        (b[2] - b[0], b[3] - b[1])
    }

    /// each side of a triangle is one of another as well, or at the rim; each is
    /// in one four, and no four has a point twice
    #[test]
    fn one_piece() {
        for r in [1, 4, 6, 14] {
            let t = net(r);
            assert_eq!(t.len(), 6 * r * r);
            let mut sides = std::collections::HashMap::new();
            for t in &t {
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    *sides.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                }
            }
            assert_eq!(sides.values().filter(|n| **n == 1).count(), 6 * r);
            assert!(sides.values().all(|n| *n < 3));
            let mut seen = std::collections::HashSet::new();
            let q = fours(&t);
            for q in &q {
                let mut l = std::collections::HashMap::new();
                for k in 0..4 {
                    let t = [q.n[0][k], q.n[1][k], q.n[2][k]];
                    seen.insert(t);
                    t.iter().for_each(|n| assert!(*l.entry(*n).or_insert(t) == t, "{t:?} touches"));
                }
            }
            assert_eq!(seen.len(), t.len());
            assert!(r < 4 || q.len() * 4 < t.len() * 5 / 4, "{r}: {} fours", q.len());
        }
    }

    /// left alone it is its form, and stays there
    #[test]
    fn rests() {
        let mut g = Gum::new(F, 6, RUBBER);
        run(&mut g, 2.0);
        assert!(g.calm());
        let l = g.rim();
        assert!(far(&l) < 0.4, "{}", far(&l));
        assert!((area(&l) / F.area() - 1.0).abs() < 0.02);
    }

    /// pulled it is long and thin, as large as before; let go it is back, swings
    /// through a few times, and is still again
    #[test]
    fn snaps_back() {
        let mut g = Gum::new(F, 6, RUBBER);
        // (the point furthest to the right; a finger has a good piece around it)
        let home = g.x.clone();
        let tip = (0..home.len()).max_by(|a, b| home[*a].0.total_cmp(&home[*b].0)).unwrap();
        for _ in 0..120 {
            g.run(1.0 / 120.0, |i, x, v| {
                let there = (home[i].0 - home[tip].0).hypot(home[i].1 - home[tip].1) < 13.0;
                if there { ((190.0 - x.0) * 2500.0 - v.0 * 90.0, (100.0 - x.1) * 2500.0 - v.1 * 90.0) } else { (0.0, 0.0) }
            });
        }
        let l = g.rim();
        assert!(size(&l).0 > 82.0 && size(&l).1 < 50.0, "{:?}", size(&l));
        assert!((area(&l) / F.area() - 1.0).abs() < 0.2, "{}", area(&l) / F.area());
        // through its place and back, more than once
        let (mut over, mut last, mut still) = (0, 1.0f32, 0.0);
        for k in 0..480 {
            g.run(1.0 / 120.0, |_, _, _| (0.0, 0.0));
            let d = g.x[tip].0 - F.b.0;
            if d.abs() > 0.4 && d.signum() != last.signum() {
                (over, last) = (over + 1, d);
            }
            if d.abs() > 0.7 {
                still = k as f32 / 120.0;
            }
        }
        println!("through {over} times, still after {still:.2} s");
        assert!((3..14).contains(&over), "{over} times");
        assert!((0.3..2.0).contains(&still), "{still} s");
    }

    /// thrown at a wall: flat, then it bounces; and it is never on the other side
    #[test]
    fn bounces() {
        let mut g = Gum::new(F, 6, RUBBER);
        g.walls.push(Wall::Line((140.0, 0.0), (-1.0, 0.0)));
        g.hop((1000.0, 0.0));
        let (mut thin, mut high) = (f32::MAX, 0.0f32);
        for _ in 0..240 {
            g.run(1.0 / 120.0, |_, _, _| (0.0, 0.0));
            let l = g.rim();
            assert!(l.iter().all(|p| p.0 < 141.5), "through the wall");
            (thin, high) = (thin.min(size(&l).0), high.max(size(&l).1));
        }
        assert!(thin < 2.0 * F.b.0 * 0.8 && high > 2.0 * F.b.1 * 1.12, "{thin} {high}");
        run(&mut g, 2.0);
        assert!(g.calm());
    }

    /// whatever a hand does: it is all there, right side out, not crumpled, and
    /// comes back
    #[test]
    fn never_breaks() {
        let mut seed = 9u32;
        let mut any = |most: f32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((seed >> 8) as f32 / 16_777_216.0 - 0.5) * 2.0 * most
        };
        for (turn, wide) in [20.0, 60.0, 200.0, 700.0, 1500.0, 1500.0].into_iter().enumerate() {
            let mut g = Gum::new(F, 6, RUBBER);
            g.hold = Hold::Hand;
            let (mut least, mut worst) = (f32::MAX, 0f32);
            for k in 0..240 {
                if k % 7 < 4 || turn == 5 {
                    let c = (100.0 + any(wide), 100.0 + any(wide * 0.7));
                    g.follow(Form { c, ..F }, 1.0 / 60.0);
                } else {
                    g.follow(g.form, 1.0 / 60.0);
                }
                g.run(1.0 / 60.0, |_, _, _| (0.0, 0.0));
                let l = g.rim();
                least = least.min(area(&l) / F.area());
                worst = worst.max(size(&l).0.max(size(&l).1));
                // (what has its eyes: they are always on it)
                let d = g.drift();
                assert!(d.0.hypot(d.1) < 24.0, "{turn}: its middle is {d:?} away");
            }
            println!("{wide}: never smaller than {least:.2}, never longer than {worst:.0}");
            assert!(least > 0.5 && worst < 240.0, "{wide}: {least} {worst}");
            (g.hold, g.form) = (Hold::Place, F);
            run(&mut g, 3.0);
            assert!(far(&g.rim()) < 0.6, "{turn}: {}", far(&g.rim()));
        }
    }

    /// pulled off: it holds there, becomes long, lets go
    #[test]
    fn like_candy() {
        let mut g = Gum::new(Form { c: (76.0, 100.0), ..F }, 6, RUBBER);
        g.walls.push(Wall::Line((50.0, 0.0), (1.0, 0.0)));
        run(&mut g, 0.5);
        g.stick(50.0, 60.0);
        g.hold = Hold::Hand;
        let (mut long, mut off) = (0f32, None);
        for k in 0..240 {
            let c = (76.0 + 150.0 * smooth(k as f32 / 100.0), 100.0);
            g.follow(Form { c, ..F }, 1.0 / 120.0);
            g.run(1.0 / 120.0, |_, _, _| (0.0, 0.0));
            let l = g.rim();
            if g.sticks() {
                long = long.max(size(&l).0);
                assert!(l.iter().any(|p| p.0 < 53.0), "it hangs in the air");
            } else {
                off = off.or(Some(c.0 - 50.0));
            }
        }
        println!("{long} long, off at {off:?}");
        assert!(long > 105.0 && off.is_some_and(|d| (70.0..115.0).contains(&d)), "{long} {off:?}");
        (g.hold, g.form.c) = (Hold::Place, F.c);
        run(&mut g, 3.0);
        assert!(far(&g.rim()) < 0.6);
    }

    /// how far a point is from the line: as for the form itself
    #[test]
    fn distances() {
        let l: Vec<V> = (0..400).map(|k| { let p = F.rim(k as f32 / 400.0); (F.c.0 + p.0, F.c.1 + p.1) }).collect();
        for w in [59, 60, 61, 62] {
            let mut d = Vec::new();
            skin(&l, (50.0, 55.0), (1.7, 1.3), (w, 72), 12.0, &mut d);
            assert_eq!(d.len(), w * 72);
            for (n, d) in d.iter().enumerate() {
                let p = (50.0 + (n % w) as f32 * 1.7, 55.0 + (n / w) as f32 * 1.3);
                // (inside a corner a box is measured to its sides, a line to itself)
                let e = F.far(p).0.clamp(-12.0, 12.0);
                assert!((d - e).abs() < if e < 0.0 { 1.6 } else { 0.1 }, "{p:?}: {d} {e}");
            }
        }
    }
}
