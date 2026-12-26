//! What it has with it while it listens: ears that grow, popcorn, a magnifying
//! glass, a notepad, headphones.
use crate::island::Hears;
use crate::morph_engine::{Layer, Piece};
use crate::skins::{ball, pill, tip, Dress, Head, Rgb};
use std::f32::consts::PI;

/// how it goes with your words
#[derive(Clone, Copy, Default, Debug)]
pub struct Told {
    /// seconds: since it began, how long you talked, how long it is quiet
    pub t: f32,
    pub long: f32,
    pub talks: bool,
    /// each side's push with a word
    pub push: [f32; 2],
}

fn ink(c: Rgb, p: Vec<Piece>) -> Layer {
    Layer { col: [c[0], c[1], c[2], 1.0], p }
}
fn slab(x: f32, y: f32, w: f32, h: f32, r: f32) -> Piece {
    Piece { r, ..pill(x, y, w, h, 0.0) }
}

/// the eyes make room: how large they are, how far up (of half the head)
pub fn room(h: Hears) -> (f32, f32) {
    match h {
        Hears::Corn => (0.62, -0.3),
        Hears::Note => (0.64, -0.3),
        Hears::Spy => (0.86, 0.0),
        _ => (1.0, 0.0),
    }
}

/// `eyes`: where they are and how large
pub fn prop(way: Hears, h: &Head, a: &Told, eyes: Option<[((f32, f32), f32); 2]>) -> Dress {
    let mut d = Dress::default();
    let ((mx, _), (bx, by), (hw, hh)) = (h.m, h.b, h.half);
    let s = hh / 20.0;
    match way {
        Hears::Perk => {
            let e = (6.3 + 1.2 * h.hears) * s;
            let ears = [0usize, 1].map(|n| {
                let q = n as f32 * 2.0 - 1.0;
                (mx + q * h.ax * 1.42, by - hh + 0.1 * e, q * 0.16 + (a.push[n] * 0.5).clamp(-0.35, 0.35))
            });
            d.with.extend(ears.map(|(x, y, r)| Piece { k: 2.0 * s, ..tip(x, y, e, r) }));
            d.on.push(ink([1.0, 0.5, 0.62], ears.map(|(x, y, r)| tip(x, y + 0.6 * s, e * 0.5, r)).to_vec()));
        }
        Hears::Ripple => d.wave = 3.4 * h.hears * (a.t * 19.0).sin(),
        Hears::Corn => {
            let (y, mouth, w) = (by + 0.76 * hh, by + 0.22 * hh, 8.0 * s);
            // it forgets to chew when it gets exciting
            let wow = h.hears > 0.72;
            let chew = if wow { 1.0 } else { 0.35 + 0.35 * (a.t * 11.0).sin() };
            d.on.push(ink([0.55, 0.12, 0.18], vec![pill(mx, mouth, (2.4 - 0.5 * chew) * s, (0.5 + 1.5 * chew) * s, 0.0)]));
            let corn = |x: f32, y: f32, r: f32| [ball(x, y, r), ball(x + r * 0.8, y + r * 0.3, r * 0.7)];
            let mut p: Vec<Piece> = [-0.72f32, -0.25, 0.22, 0.68].iter().enumerate().flat_map(|(i, x)| corn(mx + x * w, y - 0.24 * hh - 0.5 * s * (i % 2) as f32, 1.6 * s)).collect();
            if !wow {
                for i in 0..2 {
                    // one after another, in a curve
                    let u = (a.t / 0.9 + i as f32 * 0.5) % 1.0;
                    let from = mx + (i as f32 - 0.5) * w * 1.2;
                    p.extend(corn(from + (mx - from) * u, y - 0.3 * hh + (mouth - y + 0.3 * hh) * u - 5.0 * s * (PI * u).sin(), 1.3 * s * (1.0 - 0.4 * u)));
                }
            }
            d.on.push(ink([1.0, 0.93, 0.68], p));
            d.on.push(ink([0.97, 0.97, 0.97], vec![slab(mx, y + 0.1 * hh, w, 0.3 * hh, 1.0 * s)]));
            d.on.push(ink([0.88, 0.16, 0.2], [-0.66f32, 0.0, 0.66].map(|x| slab(mx + x * w, y + 0.1 * hh, 0.17 * w, 0.3 * hh, 0.2)).to_vec()));
        }
        Hears::Spy => {
            let Some(e) = eyes else { return d };
            let n = usize::from(h.inn > 0.0);
            let ((x, y), r) = e[n];
            let r = r + 2.6;
            let q = if n == 0 { -1.0 } else { 1.0 };
            let l = 0.42 * hh;
            let (cx, cy) = (x - q * (r + l) * 0.6, y + (r + l) * 0.8);
            d.over.push(ink([0.74, 0.55, 0.3], vec![pill(cx, cy, 1.5 * s, l, q * 0.64)]));
            d.over.push(ink([0.8, 0.83, 0.9], vec![Piece { line: 1.3 * s, ..ball(x, y, r) }]));
        }
        Hears::Note => {
            let (w, tall, y) = (10.5 * s, 0.36 * hh, by + 0.56 * hh);
            d.on.push(ink([0.98, 0.97, 0.9], vec![slab(mx, y, w, tall, 1.0 * s)]));
            d.on.push(ink([0.86, 0.3, 0.3], vec![slab(mx, y - tall + 0.9 * s, w, 0.9 * s, 0.4)]));
            // line by line, a new page when it is full
            let at = a.long * 0.85 % 3.0;
            let line = |i: f32| y - tall * 0.42 + i * tall * 0.52;
            let mut p = Vec::new();
            for i in 0..3 {
                let part = (at - i as f32).clamp(0.0, 1.0);
                if part > 0.03 {
                    let l = 0.8 * w * part;
                    p.push(pill(mx - 0.8 * w + l, line(i as f32), l, 0.36 * s, 0.0));
                }
            }
            if !p.is_empty() {
                d.on.push(ink([0.35, 0.38, 0.5], p));
            }
            let (x, y) = (mx - 0.8 * w + 1.6 * w * at.fract(), line(at.floor()));
            let shake = if a.talks { 0.7 * s * (a.t * 31.0).sin() } else { 0.0 };
            d.on.push(ink([1.0, 0.76, 0.2], vec![pill(x + 2.6 * s, y - 3.6 * s + shake, 0.85 * s, 4.4 * s, 0.62)]));
        }
        Hears::Phones => {
            const C: Rgb = [0.24, 0.55, 1.0];
            // a band over the top, along the head's corners
            let r = (hh * 0.92).min(hw);
            let out = 1.5 * s;
            let at = |u: f32| {
                let a = PI * (1.0 + u);
                let (y, x) = a.sin_cos();
                (bx + x.signum() * (hw - r) * (x.abs() * 3.0).min(1.0) + (r + out) * x, by - (hh - r) + (r + out) * y)
            };
            let n = 9;
            let band = (0..n).map(|i| {
                let (a, b) = (at(i as f32 / n as f32), at((i + 1) as f32 / n as f32));
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                pill((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0, dx.hypot(dy) / 2.0 + 1.0 * s, 1.0 * s, dy.atan2(dx))
            });
            d.behind.push(([0.75, 0.78, 0.86], band.collect()));
            let beat = 1.0 + 0.12 * h.hears;
            d.front.push((C, [-1.0f32, 1.0].map(|q| pill(bx + q * (hw - 0.2 * s), by - 0.02 * hh, 2.9 * s * beat, 0.36 * hh * beat, 0.0)).to_vec()));
        }
        _ => {}
    }
    d
}
