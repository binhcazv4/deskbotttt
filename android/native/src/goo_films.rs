//! How the films were made: the same rubber, finer, on a stage of its own.
//! Written once, kept in goo.bin:
//! cargo test --release goo_films -- --ignored --nocapture [PREVIEW=directory]
use super::*;
use crate::gum::{Gum, Hold, Kind, RUBBER};
use std::f32::consts::{PI, TAU};

/// a height as the films keep it
fn byte(v: f32, most: f32) -> u8 {
    (128.5 + v / (2.0 * most) * 127.0).clamp(1.0, 255.0) as u8
}

/// one unit of a film (half the body's height) in the pixels it is made with
const K: f32 = 40.0;
/// so fine
const RINGS: usize = 14;
const HI: f32 = 1.0 / 120.0;
/// as it is on the screen, where half its height is about 27
const STUFF: Kind = Kind { firm: RUBBER.firm * K / 27.0, trail: 0.0, ..RUBBER };

fn bump(t: f32) -> f32 {
    if (0.0..=1.0).contains(&t) { (PI * t).sin() } else { 0.0 }
}

/// the stage: what is there, what the pictures are compared with, and what each
/// point does there
struct Set {
    sim: Gum,
    plain: Form,
    some: Vec<Option<V>>,
}

/// a bell over it, this wide in points
fn soft(d: &mut [f32], (w, h): (usize, usize), wide: V) {
    for (wide, n, lines, on, over) in [(wide.0, w, h, 1usize, w), (wide.1, h, w, w, 1usize)] {
        let far = (wide * 2.5).ceil() as i32;
        let k: Vec<f32> = (-far..=far).map(|i| (-0.5 * (i as f32 / wide).powi(2)).exp()).collect();
        let sum: f32 = k.iter().sum();
        let mut line = vec![0.0; n];
        for l in 0..lines {
            for (i, v) in line.iter_mut().enumerate() {
                *v = d[l * over + i * on];
            }
            for i in 0..n {
                d[l * over + i * on] = k.iter().enumerate().map(|(j, k)| k * line[(i as i32 + j as i32 - far).clamp(0, n as i32 - 1) as usize]).sum::<f32>() / sum;
            }
        }
    }
}

fn picture(s: &Set, f: Film, d: &mut Vec<f32>) {
    let (b, m) = f.stage();
    let (w, h) = f.grid();
    let step = (2.0 * (b.0 + m.0) * K / (w as f32 - 1.0), 2.0 * (b.1 + m.1) * K / (h as f32 - 1.0));
    let at = (-(b.0 + m.0) * K, -(b.1 + m.1) * K);
    let most = BAND * K;
    skin(&s.sim.rim(), at, step, (w, h), most * 1.5, d);
    if matches!(f, Film::Pour | Film::PourLow) {
        // (where the neck meets the bubble it would have thorns)
        soft(d, (w, h), (0.1 * K / step.0, 0.1 * K / step.1));
    }
    for (n, v) in d.iter_mut().enumerate() {
        let (x, y) = (n % w, n / w);
        let e = s.plain.far((at.0 + x as f32 * step.0, at.1 + y as f32 * step.1)).0.clamp(-most, most);
        *v = v.clamp(-most, most) - e;
        // nothing at the very edge: there the picture ends
        if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
            *v = v.max(0.0);
        }
    }
}

/// all pictures of one film, as differences from the plain form
fn make(f: Film) -> Vec<Vec<f32>> {
    let (b, _) = f.stage();
    let body = Form { c: (0.0, 0.0), b: (b.0 * K, b.1 * K), r: 0.92 * K };
    let mut s = Set { sim: Gum::new(body, RINGS, STUFF), plain: body, some: Vec::new() };
    s.sim.small = 14;
    let state = s.sim.x.clone();
    let fps = f.fps();
    let n = f.frames();
    let mut out: Vec<Vec<f32>> = Vec::new();
    // (round ones are taken from the second round on, the end laid over the start)
    let over = if f.round() { n / 4 } else { 0 };
    let lead = if f.round() { f.secs() } else { 0.0 };
    let still = {
        let mut d = Vec::new();
        picture(&s, f, &mut d);
        d
    };
    let mut t = 0.0f32;
    let steps = ((lead + (n + over) as f32 / fps) / HI).ceil() as usize + 2;
    let mut next = lead;
    for k in 0..steps {
        if k == 0 {
            act(f, t, &mut s, body, &state);
        }
        if t >= next - 1e-4 && out.len() < n + over {
            let mut d = Vec::new();
            picture(&s, f, &mut d);
            out.push(d);
            next += 1.0 / fps;
        }
        t += HI;
        act(f, t, &mut s, body, &state);
        // (what the eyes go along with: island.rs, LEAP)
        if f == Film::Melt && (k + 1) % 6 == 0 && t > 0.74 {
            println!("{:.2} ", (s.sim.drift().1 + s.sim.form.c.1) / body.b.1 / 0.56);
        }
    }
    // it is seen against how it looks at rest, not against a perfect box
    if !matches!(f, Film::Pour | Film::PourLow) {
        for d in &mut out {
            for (v, q) in d.iter_mut().zip(&still) {
                // (only where both are the skin at rest)
                let near = 1.0 - (v.abs() / (0.12 * K)).min(1.0);
                *v -= q * near;
            }
        }
    }
    if f.round() {
        for k in 0..over {
            let u = smooth((k as f32 + 0.5) / over as f32);
            let end = out[n + k].clone();
            for (v, e) in out[k].iter_mut().zip(end) {
                *v = mix(e, *v, u);
            }
        }
        out.truncate(n);
    } else {
        // the first and the last ones are the form itself
        let ends = if matches!(f, Film::Pour | Film::PourLow) { (0, 6) } else { (2, 7) };
        for k in 0..ends.0 {
            out[k].iter_mut().for_each(|v| *v *= k as f32 / ends.0 as f32);
        }
        for k in 0..ends.1 {
            out[n - 1 - k].iter_mut().for_each(|v| *v *= smooth(k as f32 / ends.1 as f32));
        }
    }
    out
}

/// as a spring that hard would pull it there
fn to(x: V, v: V, at: V, w: f32) -> V {
    ((at.0 - x.0) * w * w - v.0 * 1.4 * w, (at.1 - x.1) * w * w - v.1 * 1.4 * w)
}

fn act(f: Film, t: f32, s: &mut Set, body: Form, state: &[V]) {
    let sim = &mut s.sim;
    sim.walls.clear();
    match f {
        Film::Poke | Film::Top => {
            // a round finger, in and out quickly; then it wobbles
            let u = bump(t / 0.17);
            let r = 0.8 * K;
            let deep = 0.46 * K * u;
            let c = if f == Film::Poke { (-body.b.0 - r + deep, -0.05 * K) } else { (-0.1 * K, -body.b.1 - r + deep) };
            sim.kind = Kind { pull: 17.0, calm: 0.14, damp: 2.2, ..STUFF };
            if t < 0.17 {
                sim.walls.push(Wall::Ball(c, r, (0.0, 0.0)));
            }
            sim.run(HI, |_, _, _| (0.0, 0.0));
        }
        Film::Melt => {
            // pressed flat, as low as the eyes go (island.rs: flat, SINK), and it
            // jumps up as something else
            let m = t / 1.25;
            let q = smooth(m / 0.36) * (1.0 - smooth((m - 0.6) / 0.16));
            let low = body.b.1 * 0.56 * q;
            sim.kind = Kind { firm: 0.85 * STUFF.firm, pull: 21.0, calm: 0.1, damp: 2.2, ..STUFF };
            sim.walls.push(Wall::Line((0.0, body.b.1 + 1.0), (0.0, -1.0)));
            sim.seen_from(Form { c: (0.0, low), b: (body.b.0 * (1.0 + 0.3 * q), body.b.1 - low), r: body.r });
            let up = if (0.6..0.7).contains(&m) { -9500.0 } else { 0.0 };
            sim.run(HI, |_, x, _| (0.0, up * (1.0 - (x.0 / body.b.0).powi(2)).max(0.0)));
        }
        Film::Pour | Film::PourLow => {
            // drawn out of the head like gum: first a neck, then it is off, and
            // swings into its form
            let y = if f == Film::Pour { 0.0 } else { 0.66 * K };
            let head = body.b.0 + 1.25 * K;
            if s.some.is_empty() {
                // all of it is in the head still
                sim.form = Form { c: (head, y), b: (0.5 * K, 0.42 * K), r: 0.42 * K };
                sim.x = state.iter().map(|p| (p.0 / body.b.0 * 0.5 * K, p.1 / body.b.1 * 0.42 * K)).collect();
                // (what comes last holds on to it)
                s.some = state.iter().map(|p| (p.0 > body.b.0 * 0.86).then_some((head + 0.2 * K, y + p.1 / body.b.1 * 0.3 * K))).collect();
            }
            let u = smooth(t / 0.42);
            let (w, h) = (body.b.0 * mix(0.17, 1.0, u), body.b.1 * mix(0.42, 1.0, smooth((t - 0.05) / 0.4)));
            // (its far end is ahead of all)
            let c = (mix(head, 0.0, smooth(t / 0.46)), mix(y, 0.0, smooth((t - 0.1) / 0.4)));
            let c = (c.0.max(-body.b.0 + w), c.1.clamp(-body.b.1 + h, body.b.1 - h));
            sim.kind = Kind { pull: 22.0, calm: 0.17, damp: 2.6, air: 1.6, ..STUFF };
            sim.seen_from(Form { c, b: (w, h), r: body.r });
            let (on, thin) = (1.0 - smooth((t - 0.36) / 0.05), 1.0 - 0.75 * smooth(t / 0.34));
            let some = &s.some;
            sim.run(HI, |i, x, v| match some[i] {
                Some(at) if on > 0.0 => { let a = to(x, v, (at.0, y + (at.1 - y) * thin), 95.0); (a.0 * on, a.1 * on) }
                _ => (0.0, 0.0),
            });
        }
        Film::Drip => {
            // something of it hangs down, longer and longer, swings, snaps back
            let l = 0.84 * K * smooth((t - 0.1) / 1.5);
            let x0 = -0.6 * K;
            sim.kind = Kind { firm: 0.62 * STUFF.firm, pull: if t < 2.05 { 26.0 } else { 16.0 }, calm: 0.12, ..STUFF };
            if s.some.is_empty() {
                s.some = state.iter().map(|p| {
                    let d = (p.0 - x0, p.1 - (body.b.1 - 0.26 * K));
                    (d.0.hypot(d.1) < 0.3 * K).then_some(d)
                }).collect();
            }
            let on = smooth(t / 0.15) * if t < 2.05 { 1.0 } else { 0.0 };
            let sway = 0.07 * K * (t * 5.0).sin() * smooth((t - 1.0) / 0.5);
            let some = &s.some;
            sim.run(HI, |i, x, v| {
                let Some(d) = some[i] else { return (0.0, 0.0) };
                let a = to(x, v, (x0 + sway + d.0 * 0.82, body.b.1 - 0.26 * K + l + d.1 * 0.82), 110.0);
                (a.0 * on, a.1 * on)
            });
        }
        Film::Boil => {
            // something in it wants out, here and there
            let of = f.secs();
            sim.kind = Kind { pull: 20.0, calm: 0.2, damp: 3.0, ..STUFF };
            sim.run(HI, |i, _, _| {
                let (p, mut a) = (state[i], (0.0, 0.0));
                for k in 0..11 {
                    let u = (t / of * 2.0 + k as f32 * 0.37) % 1.0;
                    let w = k as f32 / 11.0 * TAU + 0.4;
                    let c = (w.cos() * body.b.0 * 0.95, w.sin() * body.b.1 * 0.92);
                    let g = bump(u / 0.42) * smooth(1.0 - (p.0 - c.0).hypot(p.1 - c.1) / (0.45 * K)) * 26000.0;
                    a = (a.0 + w.cos() * g, a.1 + w.sin() * g);
                }
                a
            });
        }
        Film::Sag => {
            // heavy, and never quite up again
            let of = f.secs();
            let u = 0.5 - 0.5 * (t / of * TAU).cos();
            sim.kind = Kind { firm: 0.7 * STUFF.firm, damp: 5.0, pull: 6.0, air: 5.0, ..STUFF };
            sim.hold = Hold::Hand;
            sim.run(HI, |i, _, _| {
                let p = state[i];
                let k = (1.0 - ((p.0 + 0.5 * K) / (0.8 * K)).powi(2)).max(0.0) * (p.1 / body.b.1).max(0.0);
                (0.0, 900.0 + 1500.0 * u + k * 8200.0 * u)
            });
        }
        Film::Venom => {
            // feelers: out of the skin, feel around, and back
            sim.kind = Kind { firm: 0.6 * STUFF.firm, damp: 4.0, pull: 24.0, calm: 0.3, air: 3.0, ..STUFF };
            let of = f.secs();
            let mut at = Vec::new();
            for k in 0..7 {
                let u = (t / of + k as f32 * 0.29) % 1.0;
                let w = [3.35f32, 3.95, 4.6, 5.3, 2.7, 1.9, 1.2][k];
                let sway = 0.2 * (t / of * TAU * 2.0 + k as f32).sin();
                let long = 0.8 * K * smooth(u / 0.45) * (1.0 - smooth((u - 0.6) / 0.14));
                // where the skin is in this direction
                let mut l = 0.0;
                while body.far((w.cos() * l, w.sin() * l)).0 < 0.0 {
                    l += 1.0;
                }
                let tip = (w.cos() * l + (w + sway).cos() * long, w.sin() * l + (w + sway).sin() * long);
                at.push(((w.cos() * l, w.sin() * l), tip, smooth(long / (0.1 * K))));
            }
            sim.run(HI, |i, x, v| {
                let p = state[i];
                let Some((from, tip, on)) = at.iter().find(|a| (p.0 - a.0.0).hypot(p.1 - a.0.1) < 0.24 * K) else { return (0.0, 0.0) };
                let a = to(x, v, (tip.0 + (p.0 - from.0) * 0.62, tip.1 + (p.1 - from.1) * 0.62), 110.0);
                (a.0 * on, a.1 * on)
            });
        }
        Film::Steam => {
            // (little puffs rise and are gone: `steam` lays them on)
            sim.kind = Kind { pull: 18.0, calm: 0.15, ..STUFF };
            let of = f.secs();
            sim.run(HI, |i, _, _| {
                let (p, mut a) = (state[i], 0.0);
                for (k, c) in PLACES.iter().enumerate() {
                    let u = (t / of + k as f32 * 0.21) % 1.0;
                    let l = (p.0 - c * K).hypot(p.1 + body.b.1 * 0.9);
                    a -= bump(u / 0.2) * (1.0 - l / (0.45 * K)).max(0.0) * 24000.0;
                }
                (0.0, a)
            });
        }
    }
}
const PLACES: [f32; 5] = [-0.95, 0.1, 0.8, -0.35, 0.45];
/// puffs that leave it above, smaller and smaller
fn steam(all: &mut [Vec<f32>]) {
    let f = Film::Steam;
    let ((w, h), (b, m)) = (f.grid(), f.stage());
    let n = all.len() as f32;
    let body = Form { c: (0.0, 0.0), b: (b.0 * K, b.1 * K), r: 0.92 * K };
    let most = BAND * K;
    for (i, d) in all.iter_mut().enumerate() {
        for (k, x0) in PLACES.iter().enumerate() {
            let u = (i as f32 / n + k as f32 * 0.21) % 1.0;
            let v = (u - 0.13) / 0.6;
            if !(0.0..1.0).contains(&v) {
                continue;
            }
            let c = ((x0 + 0.1 * (v * 7.0 + k as f32).sin()) * K, -(0.95 + 0.8 * v) * K);
            let r = 0.15 * K * smooth(v / 0.15) * (1.0 - v).powf(0.6);
            for (q, v) in d.iter_mut().enumerate() {
                let p = (((q % w) as f32 / (w as f32 - 1.0) * 2.0 - 1.0) * (b.0 + m.0) * K, ((q / w) as f32 / (h as f32 - 1.0) * 2.0 - 1.0) * (b.1 + m.1) * K);
                let e = body.far(p).0.clamp(-most, most);
                let drop = ((p.0 - c.0).hypot(p.1 - c.1) - r).clamp(-most, most);
                // (they flow into each other)
                let (a, k) = (*v + e, 0.12 * K);
                let q = (k - (a - drop).abs()).max(0.0) / k;
                *v = (a.min(drop) - q * q * q * k / 6.0) - e;
            }
        }
    }
}

const ALL: [Film; FILMS] = [Film::Poke, Film::Top, Film::Melt, Film::Pour, Film::PourLow, Film::Drip, Film::Boil, Film::Sag, Film::Venom, Film::Steam];

#[test]
#[ignore]
fn goo_films() {
    let only = std::env::var("ONLY").ok();
    let made: Vec<Vec<u8>> = std::thread::scope(|s| {
        ALL.map(|f| {
            let only = only.clone();
            s.spawn(move || {
                if only.is_some_and(|o| !o.split(',').any(|o| format!("{f:?}") == o)) {
                    return Vec::new();
                }
                let mut l = make(f);
                if f == Film::Steam {
                    steam(&mut l);
                }
                let most = BAND * K;
                l.iter().flatten().map(|v| byte(*v, most)).collect()
            })
        })
        .into_iter()
        .map(|t| t.join().unwrap())
        .collect()
    });
    // packed: see `reel`
    let mut data = Vec::new();
    let mut at = vec![(FILMS as u32 + 1) * 4];
    for (f, l) in ALL.iter().zip(&made) {
        let size = f.grid().0 * f.grid().1;
        let mut none = 0usize;
        let end = |none: &mut usize, data: &mut Vec<u8>| {
            while *none > 0 {
                let k = (*none).min(256);
                data.extend([0, (k - 1) as u8]);
                *none -= k;
            }
        };
        // (what differs by one from what is shown already is left as it is)
        let mut shown = vec![128u8; size];
        let last = l.len() / size.max(1);
        for (n, v) in l.iter().enumerate() {
            let was = &mut shown[n % size];
            let d = v.wrapping_sub(*was);
            let still = *v == *was || (v.abs_diff(*was) == 1 && *v != 128 && n / size + 1 < last);
            if still {
                none += 1;
            } else {
                end(&mut none, &mut data);
                data.push(d);
                *was = *v;
            }
        }
        end(&mut none, &mut data);
        println!("{f:?}: {} pictures, {} KB", l.len() / size, (data.len() + at[0] as usize - *at.last().unwrap() as usize) / 1024);
        at.push(at[0] + data.len() as u32);
    }
    let mut all: Vec<u8> = at.iter().flat_map(|v| v.to_le_bytes()).collect();
    all.extend(&data);
    if only.is_none() {
        let to = std::env::var("GOO_BIN").unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/src/goo.bin").into());
        std::fs::write(to, &all).unwrap();
    }
    println!("all: {} KB", all.len() / 1024);
    if let Ok(dir) = std::env::var("PREVIEW") {
        for (f, l) in ALL.iter().zip(&made).filter(|f| !f.1.is_empty()) {
            sheet(&dir, *f, l);
        }
    }
}

/// some pictures of it beside each other
fn sheet(dir: &str, f: Film, l: &[u8]) {
    let (w, h) = f.grid();
    let (b, m) = f.stage();
    let k = 24.0;
    let form = Form { c: ((b.0 + m.0) * k, (b.1 + m.1) * k), b: (b.0 * k, b.1 * k), r: 0.9 * k };
    let (pw, ph, px) = ((form.c.0 * 4.0) as usize, (form.c.1 * 4.0) as usize, 2.0);
    let n = f.frames();
    let (cols, shots) = (6, 24.min(n));
    let mut img = vec![255u8; cols * (pw + 4) * shots.div_ceil(cols) * (ph + 4) * 3];
    for s in 0..shots {
        let p = Play { film: f, t: s as f32 * n as f32 / shots as f32 / f.fps(), rate: 1.0, amp: 1.0, on: 1.0, to: 1.0, flip: (false, false), d: Arc::new(l.to_vec()) };
        let _ = (w, h);
        let q = shown(&[p], &form).unwrap();
        for y in 0..ph {
            for x in 0..pw {
                let p = ((x as f32 + 0.5) / px, (y as f32 + 0.5) / px);
                let d = form.far(p).0.clamp(-q.most, q.most) + q.more(p);
                let a = (0.5 - d * px).clamp(0.0, 1.0);
                let to = ((s / cols * (ph + 4) + y) * cols * (pw + 4) + s % cols * (pw + 4) + x) * 3;
                for c in 0..3 {
                    img[to + c] = ([96.0, 140.0, 172.0][c] * (1.0 - a)) as u8;
                }
            }
        }
    }
    let mut o = format!("P6 {} {} 255\n", cols * (pw + 4), shots.div_ceil(cols) * (ph + 4)).into_bytes();
    o.extend(img);
    std::fs::write(format!("{dir}/{f:?}.ppm"), o).unwrap();
}
