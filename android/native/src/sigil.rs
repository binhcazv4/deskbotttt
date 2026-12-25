//! Eyes with something in them: the famous ones. The only eyes here that have
//! a pupil. A form is a list of numbers, each on a spring, so any of them flows
//! into any other: one comma parts into two and three, those stretch into
//! blades, the blades sink into the pupil and rings come out of it.
use crate::island::Spring;
use crate::morph_engine::{Layer, Piece};

pub type Rgb = [f32; 3];
pub const N: usize = 36;

/// Sizes are parts of the eye's half size, angles are degrees
#[derive(Clone, Copy)]
pub struct Form {
    iris: Rgb,
    /// the arms' colour
    ink: Rgb,
    /// size, width of it, colour
    pupil: f32,
    slit: f32,
    core: Rgb,
    /// three arms: how far apart; how large the third is; the second one the
    /// other way round (0..1)
    step: f32,
    third: f32,
    mirror: f32,
    /// an arm: four balls that flow into each other: how far out, how far
    /// round, how large
    arm: [[f32; 3]; 4],
    /// how much they flow
    flow: f32,
    /// three rings: how thick; their colour
    rings: [f32; 3],
    ring: Rgb,
    /// degrees per second; where the first arm is while nothing turns
    spin: f32,
    base: f32,
    /// the light on it
    shine: f32,
}

const NIGHT: Rgb = [0.015, 0.0, 0.01];
const RED: Rgb = [0.87, 0.03, 0.07];
const TOMOE: [[f32; 3]; 4] = [[0.57, 0.0, 0.17], [0.65, 19.0, 0.115], [0.73, 34.0, 0.07], [0.775, 46.0, 0.032]];
const GONE: [[f32; 3]; 4] = [[0.0, 0.0, 0.05]; 4];

const ONE: Form = Form { iris: RED, ink: NIGHT, pupil: 0.2, slit: 1.0, core: NIGHT, step: 0.0, third: 1.0, mirror: 0.0, arm: TOMOE, flow: 0.12, rings: [0.0, 0.035, 0.0], ring: [0.35, 0.0, 0.02], spin: 40.0, base: -90.0, shine: 0.75 };
const TWO: Form = Form { step: 180.0, spin: 60.0, ..ONE };
const THREE: Form = Form { step: 120.0, spin: 80.0, ..ONE };
/// a pinwheel
const MANGEKYO: Form = Form { step: 120.0, pupil: 0.17, arm: [[0.2, 0.0, 0.21], [0.43, 17.0, 0.2], [0.65, 42.0, 0.145], [0.84, 74.0, 0.05]], flow: 0.2, rings: [0.0; 3], spin: 50.0, ..ONE };
/// blades with a hook, red in the middle
const ETERNAL: Form = Form { pupil: 0.13, core: [0.95, 0.06, 0.1], arm: [[0.24, 0.0, 0.16], [0.47, -12.0, 0.15], [0.68, 4.0, 0.15], [0.84, 34.0, 0.07]], rings: [0.0, 0.05, 0.0], ring: NIGHT, spin: 34.0, ..MANGEKYO };
const RINNEGAN: Form = Form { iris: [0.67, 0.59, 0.84], pupil: 0.13, core: NIGHT, step: 120.0, arm: GONE, flow: 0.05, rings: [0.045; 3], ring: [0.16, 0.1, 0.24], spin: 0.0, ..ONE };
const RINNETOMOE: Form = Form { arm: [[0.6, 0.0, 0.12], [0.655, 14.0, 0.08], [0.71, 25.0, 0.05], [0.74, 34.0, 0.025]], flow: 0.08, spin: 26.0, ..RINNEGAN };
/// red, with rings and commas
const RINNESHARINGAN: Form = Form { iris: [0.8, 0.02, 0.06], ring: NIGHT, spin: 60.0, ..RINNETOMOE };
const BYAKUGAN: Form = Form { iris: [0.9, 0.89, 0.98], ink: [0.78, 0.76, 0.92], pupil: 0.36, core: [0.8, 0.78, 0.94], arm: GONE, rings: [0.0, 0.05, 0.03], ring: [0.68, 0.66, 0.86], spin: 0.0, shine: 0.3, ..ONE };
const SIXEYES: Form = Form { iris: [0.16, 0.62, 1.0], ink: [0.9, 0.99, 1.0], pupil: 0.21, core: [0.01, 0.07, 0.3], step: 120.0, arm: [[0.5, 0.0, 0.07], [0.6, 7.0, 0.05], [0.7, 14.0, 0.04], [0.8, 21.0, 0.025]], flow: 0.08, rings: [0.1, 0.0, 0.07], ring: [0.62, 0.92, 1.0], spin: 22.0, shine: 1.0, ..ONE };
/// a bird that spreads its wings
const GEASS: Form = Form { iris: [0.4, 0.1, 0.62], ink: [1.0, 0.16, 0.3], pupil: 0.3, slit: 0.5, core: [1.0, 0.16, 0.3], step: 74.0, third: 0.0, mirror: 1.0, arm: [[0.12, 0.0, 0.13], [0.36, 0.0, 0.14], [0.6, -20.0, 0.12], [0.84, -42.0, 0.05]], flow: 0.24, rings: [0.0; 3], spin: 0.0, base: -127.0, ..ONE };
const SHINIGAMI: Form = Form { iris: [0.66, 0.01, 0.02], pupil: 0.24, core: [0.12, 0.0, 0.0], arm: GONE, rings: [0.04, 0.07, 0.05], ring: [1.0, 0.42, 0.12], spin: 0.0, ..ONE };
/// black where it should be white
const GHOUL: Form = Form { iris: [0.22, 0.0, 0.03], ink: [0.75, 0.0, 0.04], pupil: 0.15, core: NIGHT, step: 120.0, arm: [[0.3, 0.0, 0.17], [0.34, 40.0, 0.17], [0.34, 80.0, 0.17], [0.86, 60.0, 0.03]], flow: 0.14, rings: [0.0, 0.03, 0.0], ring: [0.95, 0.1, 0.1], spin: 10.0, ..ONE };

/// what a feeling shows (Feel::form), one after the other: seconds each. The
/// last one stays
pub const WAYS: [(&str, &str, &[(f32, &Form)]); 12] = [
    ("sharingan", "Sharingan", &[(0.9, &ONE), (0.9, &TWO), (0.0, &THREE)]),
    ("mangekyou", "Mangekyō Sharingan", &[(0.7, &THREE), (0.0, &MANGEKYO)]),
    ("eternal", "Mangekyō vĩnh cửu", &[(0.8, &MANGEKYO), (0.0, &ETERNAL)]),
    ("rinnegan", "Rinnegan", &[(0.8, &THREE), (0.0, &RINNEGAN)]),
    ("rinnetomoe", "Rinnegan sáu phẩy", &[(0.9, &RINNEGAN), (0.0, &RINNETOMOE)]),
    ("rinnesharingan", "Rinne Sharingan", &[(0.7, &RINNEGAN), (0.0, &RINNESHARINGAN)]),
    ("byakugan", "Byakugan", &[(0.0, &BYAKUGAN)]),
    ("sixeyes", "Lục Nhãn", &[(0.0, &SIXEYES)]),
    ("geass", "Geass", &[(0.0, &GEASS)]),
    ("shinigami", "mắt Tử thần", &[(0.0, &SHINIGAMI)]),
    ("ghoul", "một mắt ghoul", &[(0.0, &GHOUL)]),
    // all of it
    ("awakening", "tiến hoá", &[(1.0, &ONE), (1.0, &TWO), (1.1, &THREE), (1.5, &MANGEKYO), (1.5, &ETERNAL), (1.4, &RINNEGAN), (1.4, &RINNETOMOE), (0.0, &RINNESHARINGAN)]),
];

impl Form {
    fn all(&self) -> [f32; N] {
        let mut v = [0.0; N];
        let a = self.arm;
        let parts: [&[f32]; 13] = [&self.iris, &self.ink, &[self.pupil, self.slit], &self.core, &[self.step, self.third, self.mirror], &a[0], &a[1], &a[2], &a[3], &[self.flow], &self.rings, &self.ring, &[self.base, self.shine, self.spin]];
        for (to, x) in v.iter_mut().zip(parts.into_iter().flatten()) {
            *to = *x;
        }
        v
    }
    fn from(v: &[f32; N]) -> Form {
        let t = |n: usize| [v[n], v[n + 1], v[n + 2]];
        Form { iris: t(0), ink: t(3), pupil: v[6], slit: v[7], core: t(8), step: v[11], third: v[12], mirror: v[13], arm: [t(14), t(17), t(20), t(23)], flow: v[26], rings: t(27), ring: t(30), base: v[33], shine: v[34], spin: v[35] }
    }
}

/// The form now, on its way to another
pub struct Sigil {
    v: [Spring; N],
    /// how much of it is in each eye
    pub on: [Spring; 2],
    turn: f32,
    /// a new form turns fast for a moment
    rush: f32,
    now: Option<(u8, usize)>,
    t: f32,
}

impl Default for Sigil {
    fn default() -> Self {
        Sigil { v: ONE.all().map(Spring::at), on: Default::default(), turn: 0.0, rush: 0.0, now: None, t: 0.0 }
    }
}

impl Sigil {
    /// `form`: 0 none, else WAYS + 1; `loud`: the voice. True while it moves
    pub fn step(&mut self, dt: f32, form: u8, loud: f32) -> bool {
        let way = (form as usize).checked_sub(1).and_then(|n| WAYS.get(n));
        let there = self.on.iter().any(|s| s.x > 0.02);
        if let Some(w) = way {
            if self.now.map(|n| n.0) != Some(form) {
                self.t = 0.0;
                // (from a form further on it does not go back to the first)
                if there && self.now.is_some() && w.0 != "awakening" {
                    self.t = w.2[..w.2.len() - 1].iter().map(|s| s.0).sum();
                }
            }
            let (mut n, mut t) = (0, self.t);
            while n + 1 < w.2.len() && t >= w.2[n].0 {
                t -= w.2[n].0;
                n += 1;
            }
            if self.now != Some((form, n)) {
                self.now = Some((form, n));
                self.rush = 620.0;
                if !there {
                    self.v = w.2[n].1.all().map(Spring::at);
                }
            }
            let to = w.2[n].1.all();
            for (s, to) in self.v.iter_mut().zip(to) {
                s.to(dt, to, 11.0, 0.74, 0.0005);
            }
            self.t += dt;
        } else {
            self.now = None;
        }
        let ghoul = way.is_some_and(|w| w.0 == "ghoul");
        let mut go = way.is_some();
        for (n, s) in self.on.iter_mut().enumerate() {
            let to = if way.is_some() && !(ghoul && n == 0) { 1.0 } else { 0.0 };
            go |= s.to(dt, to, 13.0, 1.0, 0.003);
        }
        self.rush *= (-dt * 3.4).exp();
        self.turn = (self.turn + dt * (self.v[35].x * (1.0 + 2.0 * loud) + self.rush * f32::from(u8::from(self.v[35].x > 1.0)))) % 360.0;
        // what does not turn comes to stand as it should
        if way.is_some() && self.v[35].x < 1.0 {
            let d = if self.turn > 180.0 { self.turn - 360.0 } else { self.turn };
            self.turn = (d * (-dt * 9.0).exp()).rem_euclid(360.0);
        }
        go
    }

    pub fn iris(&self) -> Rgb {
        [0, 1, 2].map(|n| self.v[n].x.clamp(0.0, 1.0))
    }

    /// What lies on the iris of eye `n`: middle, half size, the eye's turn
    pub fn layers(&self, n: usize, c: (f32, f32), r: f32, rot: f32, out: &mut Vec<Layer>) {
        let g = self.on[n].x.clamp(0.0, 1.0);
        if g < 0.02 {
            return;
        }
        let f = Form::from(&self.v.map(|s| s.x));
        let col = |c: Rgb, a: f32| [c[0].clamp(0.0, 1.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0), a];
        let ball = |x: f32, y: f32, b: f32, k: f32| Piece { c: (c.0 + x * r * g, c.1 + y * r * g), b: (b * r * g, b * r * g), r: b * r * g, k: k * r * g, ..Default::default() };
        let ring = |at: f32, w: f32| Piece { line: w * r * g, ..ball(0.0, 0.0, at, 0.0) };
        // darker at its edge
        out.push(Layer { col: col(f.iris.map(|v| v * 0.5), 1.0), p: vec![ring(1.0, 0.1)] });
        let rings: Vec<Piece> = [0.36, 0.6, 0.83].iter().zip(f.rings).filter(|(_, w)| *w > 0.006).map(|(at, w)| ring(*at, w)).collect();
        for p in rings {
            out.push(Layer { col: col(f.ring, 1.0), p: vec![p] });
        }
        let mut arms = Vec::with_capacity(12);
        for a in 0..3 {
            let size = if a == 2 { f.third } else { 1.0 };
            let way = if a == 1 { 1.0 - 2.0 * f.mirror } else { 1.0 };
            let at = f.base + self.turn + f.step * a as f32;
            for b in f.arm {
                let s = b[2] * size;
                if s < 0.012 || b[0] < 0.02 {
                    continue;
                }
                let (y, x) = ((at + b[1] * way).to_radians() + rot).sin_cos();
                arms.push(ball(x * b[0], y * b[0], s, if arms.is_empty() { 0.0 } else { f.flow }));
            }
        }
        if !arms.is_empty() {
            out.push(Layer { col: col(f.ink, 1.0), p: arms });
        }
        if f.pupil > 0.01 {
            let mut p = ball(0.0, 0.0, f.pupil, 0.0);
            p.b.0 *= f.slit;
            p.r = p.b.0.min(p.b.1);
            out.push(Layer { col: col(f.core, 1.0), p: vec![p] });
        }
        if f.shine > 0.02 {
            out.push(Layer { col: [1.0, 1.0, 1.0, 0.85 * f.shine.min(1.0)], p: vec![ball(-0.36, -0.42, 0.1, 0.0)] });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_form_and_back() {
        for (_, _, w) in WAYS {
            for (_, f) in w {
                let v = f.all();
                assert_eq!(Form::from(&v).all(), v);
            }
        }
    }

    /// from any into any other: nothing leaves the iris, not too many pieces
    #[test]
    fn they_flow_into_each_other() {
        for a in 1..=WAYS.len() as u8 {
            for b in 0..=WAYS.len() as u8 {
                let mut s = Sigil::default();
                for t in 0..160 {
                    s.step(1.0 / 60.0, if t < 70 { a } else { b }, 0.5);
                    let mut l = Vec::new();
                    s.layers(1, (0.0, 0.0), 18.0, 0.0, &mut l);
                    for q in &l {
                        assert!(q.p.len() <= 16);
                        for p in &q.p {
                            assert!(p.c.0.hypot(p.c.1) + p.b.0 <= 18.6, "{a} to {b} at {t}: out of the eye");
                        }
                    }
                }
                assert!(b > 0 || s.on[1].x < 0.01, "{a} stays");
            }
        }
    }
}
