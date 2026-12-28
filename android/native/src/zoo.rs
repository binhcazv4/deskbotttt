//! More of what it turns into: animals, plants, little spirits. Black as it
//! always is, with its own white eyes; what hangs on it tells who it is. (The
//! first ones are in skins.rs, and the rules for all of them.)
use crate::morph_engine::Piece;
use crate::skins::{ball, flow, ink, line, now_and_then, pill, smile, thin, tip, Dress, Head, Rgb, Skin};
use std::f32::consts::{PI, TAU};

const INK: Rgb = [0.0; 3];
const DARK: Rgb = [0.09, 0.08, 0.12];
const SNOW: Rgb = [1.0; 3];
const CREAM: Rgb = [1.0, 0.91, 0.76];
const PINK: Rgb = [1.0, 0.56, 0.66];
const BLUSH: Rgb = [0.9, 0.36, 0.5];
const RED: Rgb = [0.92, 0.2, 0.2];
const MAW: Rgb = [0.55, 0.08, 0.15];
const ORANGE: Rgb = [1.0, 0.56, 0.16];
const GOLD: Rgb = [1.0, 0.8, 0.28];
const AMBER: Rgb = [0.86, 0.54, 0.18];
const RUST: Rgb = [0.62, 0.32, 0.12];
const GREEN: Rgb = [0.42, 0.82, 0.36];
const TEAL: Rgb = [0.36, 0.88, 0.76];
const SKY: Rgb = [0.5, 0.78, 1.0];
const LILAC: Rgb = [0.7, 0.5, 0.96];
const GREY: Rgb = [0.56, 0.6, 0.68];
const BOTH: [f32; 2] = [-1.0, 1.0];

/// a ring, flat as it is
fn hoop(x: f32, y: f32, w: f32, h: f32, t: f32) -> Piece {
    Piece { line: t, ..pill(x, y, w, h, 0.0) }
}
/// thinner and thinner from one place to the next
fn taper(p: &[(f32, f32)], from: f32, to: f32) -> Vec<Piece> {
    let n = p.len() - 1;
    (0..n).map(|k| line(p[k], p[k + 1], from + (to - from) * k as f32 / (n.max(2) - 1) as f32)).collect()
}

/// out of the body and to a point, bent as the places say
fn spike(p: [(f32, f32); 3], r: f32, k: f32) -> [Piece; 2] {
    [flow(k, line(p[0], p[1], r)), flow(k, line(p[1], p[2], r * 0.46))]
}

pub fn dress(skin: Skin, h: &Head) -> Dress {
    let mut d = Dress::default();
    let ((mx, my), (bx, by), (hw, hh), inn, eye, ax) = (h.m, h.b, h.half, h.inn, h.eye, h.ax);
    let s = hh / 20.0;
    let turn = |k: f32, at: f32| (TAU * (h.beat * k + at)).sin();
    let (w, w2) = (turn(1.0, 0.0), turn(2.0, 0.0));
    let (top, side, ex, y) = (by - hh, bx + inn * hw, ax * 1.5, by + 0.55 * hh);
    let open = h.says.max(0.5 * h.hears * h.big);
    let twitch = 0.16 * h.hears + 0.05 * w;
    let r = (hh * 0.92).min(hw);
    let rim = |v: f32| {
        let y = ((v * hh).abs() - (hh - r)).clamp(0.0, r);
        side - inn * (r - (r * r - y * y).sqrt())
    };
    // on the body's edge, this far round it (degrees, 0 = where the screen's middle is)
    let round = |a: f32, out: f32| {
        let (sn, cs) = a.to_radians().sin_cos();
        (bx + inn * (hw + out) * cs, by - (hh + out) * sn)
    };
    // a petal, a quill: from the body's edge outwards
    let out = |a: f32, at: f32, l: f32, w: f32| {
        let (x, y) = round(a, at);
        pill(x, y, l, w, (-a.to_radians().sin()).atan2(inn * a.to_radians().cos()))
    };
    let cheeks = |c: Rgb| ink(c, BOTH.map(|q| pill(mx + q * (ax + eye * 0.36), y - 1.6 * s, 2.2 * s, 1.2 * s, 0.0)).to_vec());
    let mouth = |c: Rgb, x: f32, y: f32, w: f32| ink(c, if open > 0.05 { vec![pill(x, y, w * 0.9, (0.5 + 2.4 * open) * s, 0.0)] } else { smile(x, y, w, 0.5 * s) });
    match skin {
        Skin::Penguin => {
            d.behind.push((ORANGE, BOTH.map(|q| pill(mx + q * ex * 0.62, by + hh + 0.5 * s, 4.4 * s, 1.9 * s, q * 0.1)).to_vec()));
            d.with.extend(BOTH.map(|q| flow(1.5 * s, pill(bx + q * (hw + 0.4 * s), by + 0.22 * hh, 2.2 * s, 0.52 * hh, -q * (0.34 + 0.2 * w2)))));
            d.on.push(ink(CREAM, vec![pill(mx, by + 0.72 * hh, ax * 1.4, 0.27 * hh, 0.0)]));
            d.on.push(cheeks(BLUSH));
            d.over.push(ink(ORANGE, vec![tip(mx, y - (2.6 - 0.8 * open) * s, (2.2 + 0.6 * open) * s, 0.0)]));
        }
        Skin::Bear => {
            let ears = BOTH.map(|q| (mx + q * ex * 1.04, top + (1.4 - 1.2 * twitch * q * inn) * s));
            d.with.extend(ears.map(|(x, y)| flow(1.2 * s, ball(x, y, 4.8 * s))));
            d.on.push(ink([0.6, 0.36, 0.24], ears.map(|(x, y)| ball(x, y + 0.4 * s, 2.5 * s)).to_vec()));
            d.with.push(flow(2.0 * s, ball(rim(0.62) + inn * 0.8 * s, by + 0.62 * hh, 3.0 * s)));
            d.on.push(ink([0.8, 0.62, 0.44], vec![pill(mx, y + 0.8 * s, 5.4 * s, 4.0 * s, 0.0)]));
            d.over.push(ink(DARK, vec![pill(mx, y - 1.5 * s, 2.0 * s, 1.35 * s, 0.0)]));
            d.over.push(mouth(if open > 0.05 { MAW } else { DARK }, mx, y + 1.9 * s, 2.0 * s));
        }
        Skin::Pig => {
            let ears = BOTH.map(|q| (mx + q * ex * 0.92, top + 3.0 * s, q * (0.26 + twitch)));
            d.with.extend(ears.map(|(x, y, r)| flow(1.4 * s, tip(x, y, 6.2 * s, r))));
            d.on.push(ink(PINK, ears.map(|(x, y, r)| tip(x, y - 0.4 * s, 3.2 * s, r)).to_vec()));
            // (a curl for a tail)
            let x = rim(0.4) + inn * 2.3 * s;
            d.front.push((INK, vec![hoop(x, by + 0.4 * hh + 0.5 * s * w, 2.7 * s, 2.7 * s, 1.0 * s), line((x, by + 0.4 * hh - (2.2 - 0.5 * w) * s), (x + inn * 3.2 * s, by + 0.4 * hh - (3.4 - 0.5 * w) * s), 1.0 * s)]));
            d.on.push(cheeks(BLUSH));
            let snout = y - 0.4 * s - 0.3 * s * w2.max(0.0);
            d.over.push(ink(PINK, vec![pill(mx, snout, 4.8 * s, 3.3 * s, 0.0)]));
            d.over.push(ink([0.6, 0.2, 0.3], BOTH.map(|q| pill(mx + q * 1.6 * s, snout, 0.75 * s, 1.35 * s, 0.0)).to_vec()));
            if open > 0.05 {
                d.on.push(ink(MAW, vec![pill(mx, snout + 4.6 * s, 2.4 * s, 1.8 * open * s, 0.0)]));
            }
        }
        Skin::Monkey => {
            let ears = BOTH.map(|q| (bx + q * (hw + 0.8 * s), my - 0.5 * s * twitch));
            d.with.extend(ears.map(|(x, y)| flow(1.0 * s, ball(x, y, 5.0 * s))));
            d.front.push(([0.76, 0.54, 0.4], ears.map(|(x, y)| ball(x, y, 2.7 * s)).to_vec()));
            d.with.extend([-0.5f32, 0.0, 0.5].map(|a| flow(1.0 * s, pill(mx + 5.0 * a * s, top - 0.8 * s, 0.9 * s, 2.6 * s, a + 0.12 * w))));
            d.on.push(ink([0.76, 0.54, 0.4], vec![pill(mx, y + 0.6 * s, 7.4 * s, 4.4 * s, 0.0)]));
            d.over.push(ink([0.3, 0.17, 0.1], BOTH.map(|q| pill(mx + q * 1.1 * s, y - 1.9 * s, 0.6 * s, 0.4 * s, 0.0)).to_vec()));
            d.over.push(mouth([0.42, 0.14, 0.12], mx, y + 1.4 * s, 4.4 * s));
            // the tail ends in a hook
            let (x, y0) = (rim(0.7), by + 0.7 * hh);
            let a = 0.5 * w * s;
            d.front.push((INK, taper(&[(x - inn * 2.0 * s, y0), (x + inn * 4.4 * s, y0 + 0.4 * s), (x + inn * 7.6 * s + a, y0 - 4.0 * s), (x + inn * 5.6 * s + a, y0 - 7.6 * s), (x + inn * 3.4 * s + a, y0 - 5.6 * s)], 1.6 * s, 1.0 * s).into_iter().map(|p| flow(1.6 * s, p)).collect()));
        }
        Skin::Lion => {
            for (c, from, far, l) in [(RUST, 0.0, 3.0, 5.6), (AMBER, 13.0, 0.9, 4.6)] {
                d.behind.push((c, (0..9).map(|k| out(-70.0 + from + 26.0 * k as f32, (far + 0.6 * turn(1.0, 0.13 * k as f32)) * s, l * s, 3.7 * s)).collect()));
            }
            let ears = BOTH.map(|q| (mx + q * ex * 0.98, top + 1.8 * s));
            d.with.extend(ears.map(|(x, y)| flow(1.0 * s, ball(x, y, 3.9 * s))));
            d.on.push(ink(AMBER, ears.map(|(x, y)| ball(x, y + 0.3 * s, 2.0 * s)).to_vec()));
            d.on.push(ink(CREAM, BOTH.map(|q| pill(mx + q * 1.9 * s, y + 0.5 * s, 2.5 * s, 2.0 * s, 0.0)).to_vec()));
            if open > 0.05 {
                d.on.push(ink(MAW, vec![pill(mx, y + (2.6 + open) * s, 2.5 * s, 2.8 * open * s, 0.0)]));
            }
            d.over.push(ink([0.5, 0.2, 0.14], vec![pill(mx, y - 1.6 * s, 2.0 * s, 1.2 * s, 0.0)]));
        }
        Skin::Deer => {
            let antler = |q: f32| {
                let a = 0.04 * w;
                let at = |x: f32, y: f32| (mx + q * (ex * 0.62 + (x - a * y) * s), top + (1.0 - y) * s);
                [line(at(0.0, 0.0), at(2.4, 5.0), 0.95 * s), line(at(2.4, 5.0), at(1.8, 9.6), 0.8 * s), line(at(2.2, 4.6), at(5.6, 6.8), 0.75 * s), line(at(2.2, 7.0), at(-0.4, 8.6), 0.65 * s)]
            };
            d.front.push(([0.64, 0.44, 0.28], BOTH.iter().flat_map(|q| antler(*q)).map(|p| flow(0.6 * s, p)).collect()));
            d.with.extend([32.0f32, 148.0].map(|a| flow(1.4 * s, out(a, (1.6 + 3.0 * twitch) * s, 4.4 * s, 2.0 * s))));
            // lights on them, one after the other
            for (n, (c, x, y)) in [(GOLD, 2.3, 5.2), (TEAL, 5.8, 7.0), (PINK, 1.8, 10.0)].into_iter().enumerate() {
                let on = 0.7 + 0.3 * turn(1.0, n as f32 / 3.0);
                d.front.push((c.map(|v| v * on), BOTH.map(|q| ball(mx + q * (ex * 0.62 + (x - 0.04 * w * y) * s), top + (1.0 - y) * s, 1.05 * s)).to_vec()));
            }
            d.on.push(ink(CREAM, vec![ball(mx - 2.6 * s, top + 3.4 * s, 0.8 * s), ball(mx + 0.4 * s, top + 2.4 * s, 0.7 * s), ball(mx + 3.0 * s, top + 3.8 * s, 0.75 * s)]));
            d.on.push(ink([0.72, 0.52, 0.36], vec![pill(mx, y + 0.6 * s, 4.8 * s, 3.4 * s, 0.0)]));
            d.over.push(ink(DARK, vec![pill(mx, y - 1.0 * s, 1.9 * s, 1.3 * s, 0.0)]));
            if open > 0.05 {
                d.on.push(ink(MAW, vec![pill(mx, y + 2.2 * s, 1.8 * s, 1.5 * open * s, 0.0)]));
            }
        }
        Skin::Unicorn => {
            // a mane of four colours, blown towards the middle
            for (k, c) in [PINK, LILAC, SKY, TEAL].into_iter().enumerate() {
                let f = k as f32;
                let (a, b, e) = (round(72.0 - 22.0 * f, -2.0 * s), round(54.0 - 24.0 * f, (2.2 + 0.5 * turn(1.0, 0.16 * f)) * s), round(34.0 - 25.0 * f, (3.6 + 0.8 * turn(1.0, 0.16 * f + 0.1)) * s));
                d.behind.push((c, vec![flow(2.0 * s, line(a, b, 3.5 * s)), flow(2.0 * s, line(b, e, 2.2 * s))]));
            }
            d.with.extend(BOTH.map(|q| flow(1.2 * s, tip(mx + q * ex * 1.0, top + 2.4 * s, 5.4 * s, q * (0.14 + twitch)))));
            let at = |v: f32| (mx + inn * 1.6 * v * s, top + (1.6 - 9.4 * v) * s);
            d.front.push((GOLD, spike([at(0.0), at(0.5), at(1.0)], 1.9 * s, 1.6 * s).to_vec()));
            d.front.push(([0.8, 0.52, 0.12], [0.16f32, 0.42, 0.68].map(|v| pill(at(v).0, at(v).1, (1.8 - 1.4 * v) * s, 0.34 * s, 0.4)).to_vec()));
            d.on.push(cheeks(PINK));
            d.on.push(mouth(PINK, mx, y + 0.6 * s, 2.6 * s));
        }
        Skin::Bee => {
            let f = 0.34 * turn(3.0, 0.0);
            d.behind.push(([0.74, 0.88, 0.98], [(0.0, 7.0), (0.5, 5.2)].map(|(k, l)| {
                let a = -inn * (0.62 + f - k * 1.2);
                pill(rim(0.4) + inn * (l * 0.6) * s, by - (0.52 - 0.4 * k) * hh - (l * 0.35) * s, l * s, 3.0 * s, a)
            }).to_vec()));
            for q in BOTH {
                let (a, b) = ((mx + q * ex * 0.42, top + 1.0 * s), (mx + q * (ex * 0.66 + 1.0 * twitch * s), top - 5.2 * s));
                d.with.extend([flow(0.6 * s, line(a, b, 0.65 * s)), flow(0.6 * s, ball(b.0, b.1, 1.5 * s))]);
            }
            d.with.push(flow(1.0 * s, pill(rim(0.73) + inn * 1.4 * s, by + 0.73 * hh, 3.0 * s, 0.8 * s, 0.0)));
            d.on.push(ink(GOLD, vec![pill(bx, by + 0.48 * hh, hw * 1.1, 2.0 * s, 0.0), pill(bx, by + 0.96 * hh, hw * 1.1, 1.7 * s, 0.0)]));
            d.on.push(ink(GOLD, vec![pill(bx, top + 2.4 * s, hw * 1.1, 1.3 * s, 0.0)]));
            d.over.push(mouth(INK, mx, by + 0.46 * hh, 2.4 * s));
        }
        Skin::Shark => {
            d.with.extend(spike([(mx + inn * 2.0 * s, top + 2.0 * s), (mx - inn * 0.6 * s, top - 3.6 * s), (mx - inn * 4.4 * s, top - 7.4 * s)], 4.6 * s, 3.4 * s));
            let a = 0.34 * w;
            let x = rim(0.25) + inn * 3.2 * s;
            d.with.extend([flow(2.0 * s, pill(x, by + 0.25 * hh, 3.6 * s, 1.7 * s, a * 0.5)), flow(1.4 * s, pill(x + inn * 3.8 * s, by + 0.25 * hh - (2.6 - 3.0 * a) * s, 4.0 * s, 1.4 * s, -inn * 0.9 + a)), flow(1.4 * s, pill(x + inn * 3.2 * s, by + 0.25 * hh + (2.4 + 3.0 * a) * s, 3.0 * s, 1.3 * s, inn * 0.9 + a))]);
            d.on.push(ink([0.42, 0.52, 0.62], vec![pill(mx, by + 1.06 * hh, ax * 1.7, 0.4 * hh, 0.0)]));
            d.on.push(ink([0.42, 0.52, 0.62], [0.0f32, 1.0, 2.0].map(|k| pill(rim(0.0) - inn * (2.4 + 1.5 * k) * s, my + 1.0 * s, 0.38 * s, (3.4 - 0.5 * k) * s, inn * 0.2)).to_vec()));
            let (wide, tall) = (ax * 0.95, (1.7 + 2.4 * open) * s);
            d.over.push(ink(MAW, vec![pill(mx, y, wide, tall, 0.0)]));
            let step = 1.72 * wide / 6.0;
            d.over.push(ink(SNOW, (0..6).map(|i| { let x = (i as f32 - 2.5) * step; tip(mx + x, y - tall + (x / wide).powi(2) * tall * 0.7, step * 0.56, 0.0) }).collect()));
            d.over.push(ink(SNOW, (0..5).map(|i| { let x = (i as f32 - 2.0) * step; tip(mx + x, y + tall - (x / wide).powi(2) * tall * 0.7, step * 0.44, 0.0) }).collect()));
        }
        Skin::Spider => {
            // two knees and a foot, one leg after the other
            for q in BOTH {
                d.behind.push((INK, (0..4).flat_map(|k| {
                    let f = k as f32;
                    let up = 1.4 * turn(1.0, 0.25 * f + if q > 0.0 { 0.12 } else { 0.0 });
                    let a = (bx + q * hw * 0.82, by + (-0.5 + 0.36 * f) * hh);
                    let b = (bx + q * (hw + (4.6 - 0.4 * f) * s), by + (-0.92 + 0.42 * f) * hh - up * s);
                    let c = (bx + q * (hw + (7.6 - 0.8 * f) * s), by + (-0.3 + 0.5 * f) * hh);
                    [line(a, b, 1.05 * s), line(b, c, 0.8 * s)]
                }).collect()));
            }
            d.on.push(ink(SNOW, vec![ball(mx - 4.2 * s, top + 4.0 * s, 1.1 * s), ball(mx - 1.4 * s, top + 3.0 * s, 1.3 * s), ball(mx + 1.4 * s, top + 3.0 * s, 1.3 * s), ball(mx + 4.2 * s, top + 4.0 * s, 1.1 * s)]));
            d.on.push(ink(LILAC, vec![tip(mx, by + 0.92 * hh, 1.9 * s, 0.0), tip(mx, by + 0.92 * hh - 2.6 * s, 1.4 * s, 0.0)]));
            let n = (0.3 + open) * s;
            d.on.push(ink(SNOW, BOTH.map(|q| tip(mx + q * (1.5 * s + 0.4 * n), y - 1.0 * s + n, 1.25 * s, 0.0)).to_vec()));
        }
        Skin::Bat => {
            let flap = 0.24 * w2;
            for q in BOTH {
                // three fingers and the skin between them
                let a = (bx + q * hw * 0.7, by - 0.16 * hh);
                d.behind.push((INK, [(-0.74f32, 10.6, 1.2), (-0.5, 8.0, 2.6), (-0.24, 10.4, 1.3), (0.0, 7.4, 2.6), (0.24, 8.8, 1.3)].map(|(r, l, t)| {
                    let r = r - flap;
                    let b = (a.0 + q * (l * s + 0.3 * hw) * r.cos(), a.1 + (l * s + 0.2 * hw) * r.sin());
                    flow(2.0 * s, line(a, b, t * s))
                }).to_vec()));
            }
            let ears = BOTH.map(|q| (mx + q * ex * 0.9, top + 1.8 * s, q * (0.06 + twitch)));
            d.with.extend(ears.map(|(x, y, r)| flow(1.4 * s, tip(x, y, 7.6 * s, r))));
            d.on.push(ink(LILAC, ears.map(|(x, y, r)| tip(x, y - 0.6 * s, 4.2 * s, r)).to_vec()));
            d.on.push(cheeks([0.5, 0.3, 0.66]));
            d.on.push(mouth(if open > 0.05 { MAW } else { GREY }, mx, y - 0.2 * s, 3.0 * s));
            d.over.push(ink(SNOW, BOTH.map(|q| tip(mx + q * 1.9 * s, y + (0.4 + 0.6 * open) * s, 1.15 * s, 0.0)).to_vec()));
        }
        Skin::Hedgehog => {
            for (c, from, far, l, wide) in [(CREAM, 0.0, 4.4, 1.6, 0.75), (CREAM, 11.0, 3.4, 1.6, 0.75), (INK, 0.0, 1.0, 4.0, 1.2), (INK, 11.0, 0.2, 3.8, 1.2)] {
                d.behind.push((c, (0..9).map(|k| out(-24.0 + from + 23.0 * k as f32, (far + 0.9 * h.hears + 0.3 * turn(1.0, 0.11 * k as f32)) * s, l * s, wide * s)).collect()));
            }
            d.on.push(ink(CREAM, vec![pill(mx, by + 0.86 * hh, ax * 1.5, 0.42 * hh, 0.0)]));
            d.over.push(ink(DARK, vec![ball(mx, y - 1.4 * s + 0.3 * s * w2, 1.7 * s)]));
            d.over.push(mouth(if open > 0.05 { MAW } else { RUST }, mx, y + 2.0 * s, 2.2 * s));
            // somebody dropped an apple on it
            let (x, y) = (mx - inn * 1.0 * s, top - 3.4 * s);
            d.front.push((RED, vec![flow(0.8 * s, ball(x - 1.1 * s, y, 2.2 * s)), flow(0.8 * s, ball(x + 1.1 * s, y, 2.2 * s))]));
            d.front.push((GREEN, vec![pill(x + 1.4 * s, y - 2.8 * s, 1.5 * s, 0.7 * s, -0.5)]));
        }
        Skin::Imp => {
            d.behind.push((INK, BOTH.iter().flat_map(|q| {
                let a = (bx + q * hw * 0.8, by - 0.1 * hh);
                [(-0.62f32, 7.4, 1.2), (-0.34, 5.2, 2.2), (-0.06, 6.4, 1.2)].map(|(r, l, t)| { let r = r - 0.2 * w; flow(1.8 * s, line(a, (a.0 + q * (l * s + 0.2 * hw) * r.cos(), a.1 + (l * s + 0.2 * hw) * r.sin()), t * s)) })
            }).collect()));
            for q in BOTH {
                let x = mx + q * ex * 0.9;
                d.front.push((RED, taper(&[(x, top + 1.6 * s), (x + q * 2.0 * s, top - 2.6 * s), (x + q * 1.0 * s, top - 6.6 * s)], 1.9 * s, 0.9 * s).into_iter().map(|p| flow(1.0 * s, p)).collect()));
            }
            let (x, y0) = (rim(0.6), by + 0.6 * hh);
            let e = (x + inn * 7.4 * s, y0 - (3.0 - 1.2 * w) * s);
            d.with.extend([flow(1.0 * s, line((x - inn * 1.0 * s, y0), (x + inn * 4.6 * s, y0 + 1.2 * s), 0.95 * s)), flow(1.0 * s, line((x + inn * 4.6 * s, y0 + 1.2 * s), e, 0.8 * s))]);
            d.front.push((RED, vec![tip(e.0, e.1 - 0.8 * s, 2.2 * s, 0.0)]));
            d.on.push(mouth(if open > 0.05 { MAW } else { RED }, mx, y + 0.2 * s, 3.8 * s));
            d.over.push(ink(SNOW, vec![tip(mx + inn * 2.4 * s, y + 0.2 * s, 1.2 * s, 0.0)]));
        }
        Skin::Angel => {
            for q in BOTH {
                let a = (bx + q * hw * 0.78, by + 0.06 * hh);
                d.behind.push((SNOW, [(-0.66f32, 8.6), (-0.22, 7.8), (0.2, 6.2)].map(|(r, l)| {
                    let r = r - 0.16 * w;
                    flow(1.2 * s, line(a, (a.0 + q * (l * s + 0.24 * hw) * r.cos(), a.1 + (l * s + 0.2 * hw) * r.sin()), 2.0 * s))
                }).to_vec()));
            }
            d.front.push((GOLD, vec![hoop(mx, top - (4.6 - 0.5 * w) * s, 8.2 * s, 2.5 * s, 1.1 * s)]));
            d.on.push(cheeks(BLUSH));
            d.on.push(mouth(SNOW, mx, y - 0.2 * s, 2.8 * s));
        }
        Skin::Robot => {
            d.front.push((GREY, vec![line((mx, top + 0.6 * s), (mx, top - 5.4 * s), 0.7 * s), pill(mx, top + 0.4 * s, 2.6 * s, 1.0 * s, 0.0), pill(side + inn * 1.4 * s, my, 1.7 * s, 4.4 * s, 0.0), pill(side + inn * 3.4 * s, my, 0.9 * s, 2.4 * s, 0.0)]));
            let on = 0.5 + 0.5 * w;
            d.front.push(([0.5 + 0.5 * on, 0.16 + 0.1 * on, 0.18], vec![ball(mx, top - 6.6 * s, (1.8 + 0.25 * on) * s)]));
            d.on.push(ink(GREY, BOTH.iter().flat_map(|q| [ball(mx + q * (ex + 2.6 * s), top + 4.4 * s, 0.75 * s), ball(mx + q * (ex + 2.6 * s), by + hh - 4.4 * s, 0.75 * s)]).collect()));
            d.on.push(ink([0.24, 0.27, 0.33], vec![pill(mx, y + 0.8 * s, 6.6 * s, 2.7 * s, 0.0)]));
            // what it says in bars
            d.on.push(ink(TEAL, (0..5).map(|k| pill(mx + (k as f32 - 2.0) * 2.3 * s, y + 0.8 * s, 0.7 * s, (0.5 + 1.5 * (open * (0.55 + 0.45 * turn(3.0, 0.23 * k as f32))).clamp(0.0, 1.0)) * s, 0.0)).collect()));
        }
        Skin::Alien => {
            for q in BOTH {
                let (a, b) = ((mx + q * ex * 0.5, top + 1.0 * s), (mx + q * (ex * 0.9 + 1.2 * s * turn(1.0, 0.1 * q)), top - 6.0 * s));
                d.with.push(flow(1.0 * s, line(a, b, 0.75 * s)));
                d.front.push((GREEN, vec![ball(b.0, b.1, (2.0 + 0.3 * turn(2.0, 0.2 * q)) * s)]));
            }
            // one more to see with
            d.on.push(ink(GREEN, vec![pill(mx, top + 4.4 * s, 1.7 * s, 1.7 * s * (1.0 - now_and_then(h.long + 1.0, 0.24, 2.6)).max(0.12), 0.0)]));
            d.on.push(ink([0.2, 0.42, 0.2], vec![ball(mx - ex - 1.4 * s, y - 1.0 * s, 1.1 * s), ball(mx - ex + 0.8 * s, y + 1.6 * s, 0.8 * s), ball(mx + ex + 0.6 * s, y + 0.6 * s, 1.0 * s)]));
            d.on.push(ink(GREEN, vec![pill(mx, y + 0.8 * s, (1.1 + 0.6 * open) * s, (0.8 + 1.8 * open) * s, 0.0)]));
        }
        Skin::Wizard => {
            const CLOTH: Rgb = [0.3, 0.22, 0.62];
            let bend = inn * (3.4 + 0.8 * w) * s;
            let hat = [(mx, top + 0.6 * s, 6.6), (mx + inn * 0.6 * s, top - 3.2 * s, 4.6), (mx + bend * 0.7, top - 6.8 * s, 2.7), (mx + bend * 1.7, top - 8.8 * s, 1.3)];
            d.front.push((CLOTH, hat.map(|(x, y, r)| flow(3.6 * s, ball(x, y, r * s))).to_vec()));
            d.front.push((CLOTH, vec![pill(mx, top + 3.4 * s, ex + 4.4 * s, 1.7 * s, 0.0)]));
            d.front.push((GOLD, vec![pill(mx, top + 1.4 * s, 6.9 * s, 0.9 * s, 0.0), tip(mx - 1.8 * s, top - 2.4 * s, 1.2 * s, 0.4), tip(mx + 2.0 * s, top - 4.6 * s, 0.9 * s, 0.1), tip(mx + bend * 1.9, top - 9.4 * s, (1.4 + 0.4 * w2) * s, 0.0)]));
            // its beard
            d.out(SNOW, vec![flow(1.6 * s, pill(mx, y + 2.0 * s, 6.6 * s, 2.6 * s, 0.0)), flow(1.6 * s, pill(mx, y + 5.0 * s, 4.6 * s, 2.8 * s, 0.0)), flow(1.6 * s, ball(mx + 0.4 * s * w, y + 8.4 * s, 2.0 * s))]);
            d.over.push(ink([0.86, 0.88, 0.94], BOTH.map(|q| pill(mx + q * 2.6 * s, y - 0.6 * s, 2.9 * s, 0.95 * s, q * 0.3)).to_vec()));
            if open > 0.05 {
                d.over.push(ink(MAW, vec![pill(mx, y + 1.5 * s, 1.9 * s, 1.7 * open * s, 0.0)]));
            }
        }
        Skin::Ninja => {
            // a sword on its back
            let (a, b) = ((bx - inn * 0.2 * hw, by + 0.4 * hh), (rim(0.8) + inn * 3.6 * s, top - 5.0 * s));
            d.behind.push((GREY, vec![line(a, b, 0.9 * s)]));
            let u = ((b.0 - a.0) / (b.0 - a.0).hypot(b.1 - a.1), (b.1 - a.1) / (b.0 - a.0).hypot(b.1 - a.1));
            d.front.push((RED, vec![line((b.0 - u.0 * 3.4 * s, b.1 - u.1 * 3.4 * s), b, 1.2 * s)]));
            let y1 = top + 4.0 * s;
            d.on.push(ink([0.16, 0.18, 0.26], vec![pill(bx, by + 0.9 * hh, hw * 1.1, 0.5 * hh, 0.0)]));
            d.on.push(ink(RED, vec![pill(bx, y1, hw * 1.1, 1.8 * s, 0.0)]));
            d.on.push(ink(SNOW, vec![ball(mx, y1, 1.0 * s)]));
            let k = (rim(-0.8) + inn * 0.4 * s, y1);
            d.front.push((RED, (0..2).map(|n| { let f = n as f32; line(k, (k.0 + inn * (6.4 - 1.2 * f) * s, k.1 + (1.6 + 3.0 * f + 1.1 * turn(1.0, 0.2 * f)) * s), 1.1 * s) }).collect()));
        }
        Skin::Cactus => {
            for (q, v, l) in [(inn, 0.16, 5.2), (-inn, 0.36, 4.2)] {
                let (x, y) = (bx + q * (hw + 3.2 * s), by + v * hh);
                d.with.extend([flow(2.2 * s, line((bx + q * (hw - 2.0 * s), y), (x, y), 2.2 * s)), flow(2.2 * s, line((x, y), (x + q * 0.4 * s * w, y - l * s), 2.2 * s))]);
            }
            d.on.push(ink(GREEN, (0..12).map(|k| { let f = k as f32; pill(mx + (f * 0.618 % 1.0 - 0.5) * 2.5 * ex, if k % 2 == 0 { top + (2.6 + 0.4 * f) * s } else { by + (0.58 + 0.026 * f) * hh }, 0.32 * s, 0.95 * s, 0.5 * (f * 1.7).sin()) }).collect()));
            let (x, y1) = (mx + 1.6 * s, top - 1.4 * s);
            d.front.push((PINK, (0..5).map(|k| { let a = TAU * k as f32 / 5.0 + 0.12 * w; ball(x + 2.1 * s * a.cos(), y1 + 2.1 * s * a.sin(), 1.6 * s) }).collect()));
            d.front.push((GOLD, vec![ball(x, y1, 1.3 * s)]));
            d.on.push(mouth(GREEN, mx, y - 0.4 * s, 2.8 * s));
            d.on.push(cheeks(BLUSH));
        }
        Skin::Pumpkin => {
            const PEEL: Rgb = [0.96, 0.5, 0.12];
            d.behind.push((PEEL, vec![pill(bx, by, hw + 1.1 * s, hh + 1.1 * s, 0.0), pill(bx - 0.45 * hw, by, 0.62 * hw, hh + 1.9 * s, 0.0), pill(bx + 0.45 * hw, by, 0.62 * hw, hh + 1.9 * s, 0.0)]));
            d.front.push((GREEN, vec![flow(0.8 * s, line((mx, top + 0.6 * s), (mx + 0.4 * s, top - 3.4 * s), 1.5 * s)), flow(0.8 * s, line((mx + 0.4 * s, top - 3.4 * s), (mx + inn * 2.6 * s, top - 5.0 * s), 1.1 * s)), pill(mx - inn * 3.6 * s, top - 1.6 * s, 3.0 * s, 1.3 * s, inn * (0.35 + 0.1 * w))]));
            // a light in it
            let glow = 0.84 + 0.16 * turn(3.0, 0.1) * turn(2.0, 0.0);
            let c = [glow, 0.62 * glow, 0.16 * glow];
            d.over.push(ink(c, vec![tip(mx, y - 3.0 * s, 1.5 * s, 0.0)]));
            let (wide, tall) = (ax * 1.05, (1.9 + 1.6 * open) * s);
            d.over.push(ink(c, vec![pill(mx, y + 0.9 * s, wide, tall, 0.0)]));
            d.over.push(ink(INK, vec![tip(mx - wide * 0.42, y + 0.9 * s - tall, 1.7 * s, 0.0), tip(mx + wide * 0.42, y + 0.9 * s - tall, 1.7 * s, 0.0), tip(mx, y + 0.9 * s + tall, 1.7 * s, 0.0)]));
        }
        Skin::Duck => {
            d.behind.push((ORANGE, BOTH.map(|q| pill(mx + q * ex * 0.6 + 0.3 * s * w, by + hh + 0.6 * s, 4.0 * s, 1.7 * s, 0.0)).to_vec()));
            d.with.extend([(-0.5f32, 2.4), (0.05, 3.4), (0.6, 2.6)].map(|(a, l)| flow(1.2 * s, pill(mx + 3.2 * a * s, top - 0.7 * l * s, 1.0 * s, l * s, a + 0.16 * w))));
            let (x, y0) = (rim(0.4), by + 0.4 * hh);
            d.with.extend(spike([(x - inn * 2.0 * s, y0), (x + inn * 2.6 * s, y0 - (1.4 + 0.5 * w2) * s), (x + inn * 5.0 * s, y0 - (4.4 + 1.0 * w2) * s)], 3.4 * s, 2.0 * s));
            
            let gap = 2.6 * open * s;
            d.over.push(ink([0.8, 0.36, 0.08], vec![pill(mx, y - 0.7 * s + gap, 4.4 * s, 1.5 * s, 0.0)]));
            d.over.push(ink(ORANGE, vec![pill(mx, y - 1.2 * s, 5.8 * s, 1.7 * s, 0.0), flow(1.4 * s, pill(mx, y - 2.2 * s, 2.8 * s, 1.5 * s, 0.0))]));
            d.over.push(ink([0.6, 0.26, 0.06], BOTH.map(|q| ball(mx + q * 1.2 * s, y - 2.3 * s, 0.4 * s)).to_vec()));
        }
        Skin::Mushroom => {
            const CAP: Rgb = [0.46, 0.34, 0.78];
            let up = 0.5 * s * w;
            d.front.push((CAP, vec![flow(5.0 * s, pill(mx, top + 1.2 * s - up, ex + 7.2 * s, 4.2 * s, 0.0)), flow(5.0 * s, pill(mx, top - 2.6 * s - up, ex + 1.4 * s, 5.4 * s, 0.0))]));
            d.front.push((TEAL, vec![ball(mx - 0.8 * s, top - 4.4 * s - up, 1.9 * s), ball(mx - ex * 0.85, top - 0.6 * s - up, 1.5 * s), ball(mx + ex * 0.72, top - 0.4 * s - up, 1.7 * s), ball(mx + ex * 0.2, top + 1.8 * s - up, 1.0 * s), ball(mx - ex * 0.36, top + 1.6 * s - up, 0.9 * s)]));
            d.on.push(cheeks(BLUSH));
            d.on.push(mouth(CREAM, mx, y - 0.4 * s, 2.4 * s));
            // what falls out of it
            d.on.push(thin(TEAL, 0.7, (0..4).map(|i| { let u = (h.beat + i as f32 * 0.25) % 1.0; ball(mx + ex * 1.2 * ((i * 5 % 4) as f32 / 1.5 - 1.0), top + 8.0 * s + 1.5 * hh * u, 0.55 * s * (PI * u).sin()) }).collect()));
        }
        Skin::Snail => {
            const SHELL: Rgb = [0.84, 0.5, 0.3];
            let (x, y1) = (rim(0.0) + inn * 1.4 * s, by - 0.12 * hh);
            d.behind.push((SHELL, vec![ball(x, y1, 9.0 * s)]));
            d.behind.push(([0.98, 0.76, 0.5], vec![hoop(x + inn * 0.6 * s, y1, 6.4 * s, 6.4 * s, 1.0 * s), hoop(x + inn * 1.6 * s, y1 + 0.5 * s, 3.4 * s, 3.4 * s, 1.0 * s)]));
            d.with.push(flow(4.0 * s, pill(bx + inn * 4.0 * s, by + hh - 1.8 * s, hw + (3.0 + 1.2 * w) * s, 2.0 * s, 0.0)));
            for q in BOTH {
                let (a, b) = ((mx + q * ex * 0.4, top + 1.0 * s), (mx + q * (ex * 0.56 + 0.8 * s * turn(1.0, 0.2 * q)), top - (5.0 + 0.8 * turn(1.0, 0.3 * q)) * s));
                d.with.extend([flow(1.0 * s, line(a, b, 0.85 * s)), flow(1.0 * s, ball(b.0, b.1, 1.7 * s))]);
            }
            d.on.push(cheeks(BLUSH));
            d.on.push(mouth([0.98, 0.76, 0.5], mx, y, 2.8 * s));
        }
        Skin::Flame => {
            d.wave = 0.6 * s * w2;
            let tongue = |k: usize, n: f32, long: f32, wide: f32| {
                let f = k as f32 / (n - 1.0) * 2.0 - 1.0;
                let l = (long * (1.0 - 0.42 * f * f) + 1.6 * turn(2.0, 0.23 * k as f32)) * s;
                let a = (mx + f * ex * 1.05, top + (2.6 + 3.4 * f * f) * s);
                let b = 1.5 * s * turn(1.0, 0.27 * k as f32) + f * 1.2 * s;
                spike([a, (a.0 + 0.4 * b, a.1 - 0.55 * l), (a.0 + 1.3 * b, a.1 - l)], wide * s, 3.0 * s)
            };
            d.behind.push(([1.0, 0.36, 0.1], (0..4).flat_map(|k| tongue(k, 4.0, 13.0, 4.4)).collect()));
            d.behind.push((GOLD, (0..3).flat_map(|k| tongue(k, 3.0, 9.0, 2.6)).map(|p| Piece { c: (mx + (p.c.0 - mx) * 0.62, p.c.1), ..p }).collect()));
            d.on.push(ink([0.4, 0.12, 0.03], vec![pill(mx, by + 1.0 * hh, ax * 1.6, 0.3 * hh, 0.0)]));
            d.on.push(ink(ORANGE, (0..4).map(|i| { let u = (h.beat + i as f32 * 0.25) % 1.0; ball(mx + ex * 1.2 * ((i * 5 % 4) as f32 / 1.5 - 1.0), by + hh * (0.9 - 1.7 * u), 0.7 * s * (PI * u).sin()) }).collect()));
            d.on.push(mouth(ORANGE, mx, y, 2.8 * s));
        }
        Skin::Cloud => {
            d.with.extend([(158.0f32, 0.0, 5.6), (122.0, 0.4, 7.4), (84.0, 0.6, 8.4), (46.0, 0.2, 7.2), (12.0, 0.4, 6.4), (-28.0, 0.2, 5.4)].map(|(a, out, r)| {
                let (x, y) = round(a, (out - 3.4 + 0.7 * turn(1.0, a / 360.0)) * s);
                flow(1.8 * s, ball(x, y, r * s))
            }));
            // it rains out of it, and now and then there is more
            d.front.push((SKY, (0..5).map(|i| { let u = (h.beat * 2.0 + i as f32 * 0.21) % 1.0; pill(mx + (i as f32 - 2.0) * ex * 0.62, by + hh + (1.4 + 7.0 * u) * s, 0.55 * s, 1.5 * s * (PI * u).sin().max(0.05), 0.0) }).collect()));
            let flash = h.big * now_and_then(h.long, 0.3, 4.3);
            if flash > 0.05 {
                let (x, y) = (mx + inn * ex * 0.4, by + hh);
                d.front.push((GOLD, taper(&[(x, y - 1.0 * s), (x - 1.8 * s, y + 3.4 * s), (x + 1.4 * s, y + 3.2 * s), (x - 0.8 * s, y + 8.0 * s)], 0.9 * flash * s, 0.6 * flash * s)));
            }
            d.on.push(cheeks([0.4, 0.56, 0.86]));
            d.on.push(mouth(SKY, mx, y - 0.2 * s, 2.6 * s));
        }
        Skin::Rooster => {
            d.front.push((RED, [(-1.0f32, 2.3), (0.0, 3.0), (1.0, 2.2)].map(|(k, r)| flow(1.0 * s, ball(mx + (k * 3.4 - 0.4 * w * inn) * s, top - (0.8 + 0.6 * (1.0 - k * k)) * s, r * s))).to_vec()));
            for (k, c) in [TEAL, ORANGE, RED].into_iter().enumerate() {
                let f = k as f32;
                let r = 0.95 - 0.5 * f + 0.08 * turn(1.0, 0.12 * f);
                let a = (rim(0.1) - inn * 2.0 * s, by + 0.1 * hh);
                d.behind.push((c, vec![line(a, (a.0 + inn * (10.0 - 0.6 * f) * s * r.cos(), a.1 - (10.0 - 0.6 * f) * s * r.sin()), 2.1 * s)]));
            }
            d.behind.push((ORANGE, BOTH.map(|q| pill(mx + q * ex * 0.5, by + hh + 0.8 * s, 2.8 * s, 1.1 * s, 0.0)).to_vec()));
            d.over.push(ink(RED, BOTH.map(|q| pill(mx + q * 1.3 * s, y + (2.4 + 0.5 * open) * s, 1.4 * s, 2.3 * s, q * (0.12 + 0.05 * w2))).to_vec()));
            d.over.push(ink(GOLD, vec![tip(mx, y - 1.4 * s + 0.5 * open * s, (2.4 + 0.9 * open) * s, 0.0)]));
        }
        Skin::Cow => {
            for q in BOTH {
                let x = mx + q * ex * 0.72;
                d.front.push((CREAM, taper(&[(x, top + 1.4 * s), (x + q * 2.8 * s, top - 1.6 * s), (x + q * 2.4 * s, top - 5.0 * s)], 1.6 * s, 0.9 * s).into_iter().map(|p| flow(0.8 * s, p)).collect()));
            }
            d.with.extend([24.0f32, 156.0].map(|a| flow(1.2 * s, out(a, (1.8 + 3.0 * twitch) * s, 4.2 * s, 2.4 * s))));
            d.on.push(ink(SNOW, vec![flow(2.0 * s, pill(mx - 1.8 * s, top + 1.2 * s, 4.0 * s, 2.0 * s, 0.12)), flow(2.0 * s, ball(mx + 1.6 * s, top + 2.6 * s, 1.9 * s))]));
            d.on.push(ink(SNOW, vec![flow(2.0 * s, pill(rim(0.5) - inn * 0.6 * s, by + 0.52 * hh, 2.6 * s, 3.8 * s, 0.2)), flow(2.0 * s, ball(rim(0.74) - inn * 2.6 * s, by + 0.78 * hh, 2.3 * s))]));
            d.over.push(ink([1.0, 0.72, 0.74], vec![pill(mx, y + 0.8 * s, 6.4 * s, 3.5 * s, 0.0)]));
            d.over.push(ink([0.62, 0.28, 0.34], BOTH.map(|q| pill(mx + q * 2.7 * s, y - 0.1 * s, 0.85 * s, 1.1 * s, q * 0.3)).to_vec()));
            // it chews all day
            d.over.push(mouth([0.62, 0.28, 0.34], mx + 0.9 * s * w2, y + 2.3 * s, 2.0 * s));
            d.front.push((GOLD, vec![pill(mx, by + hh + 1.2 * s, 2.2 * s, 2.3 * s, 0.1 * w)]));
            d.front.push(([0.5, 0.34, 0.08], vec![ball(mx + 0.4 * s * w, by + hh + 2.8 * s, 0.7 * s)]));
        }
        Skin::Sprout => {
            let a = 0.1 * w;
            let at = |v: f32| (mx + 9.0 * v * a * s, top + (1.0 - 7.0 * v) * s);
            d.front.push((GREEN, vec![line(at(0.0), at(0.5), 0.8 * s), line(at(0.5), at(1.0), 0.75 * s)]));
            let t = at(1.0);
            d.front.push((GREEN, BOTH.map(|q| flow(0.6 * s, pill(t.0 + q * 3.7 * s, t.1 - (1.5 + 0.6 * w * q) * s, 4.2 * s, 2.0 * s, -q * (0.4 + 0.12 * w * q)))).to_vec()));
            d.front.push(([0.26, 0.6, 0.24], BOTH.map(|q| pill(t.0 + q * 3.5 * s, t.1 - (1.4 + 0.6 * w * q) * s, 2.8 * s, 0.3 * s, -q * (0.4 + 0.12 * w * q))).to_vec()));
            // earth on its head
            d.on.push(ink([0.44, 0.28, 0.17], vec![pill(mx, top + 0.4 * s, 6.4 * s, 2.0 * s, 0.0)]));
            d.on.push(cheeks(BLUSH));
            d.on.push(mouth(GREEN, mx, y - 0.2 * s, 2.6 * s));
        }
        _ => {}
    }
    d
}
