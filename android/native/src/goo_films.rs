//! How the films were made: the same slime with far more of it, on a stage of
//! its own. Written once, kept in goo.bin:
//! cargo test --release goo_films -- --ignored --nocapture [PREVIEW=directory]
use super::*;
use std::f32::consts::{PI, TAU};

/// a height as the films keep it
fn byte(v: f32, most: f32) -> u8 {
    (128.5 + v / (2.0 * most) * 127.0).clamp(1.0, 255.0) as u8
}

/// one unit of a film (half the body's height) in the pixels it is made with
const K: f32 = 40.0;
const MANY: usize = 1500;
const HI: f32 = 1.0 / 120.0;

fn bump(t: f32) -> f32 {
    if (0.0..=1.0).contains(&t) { (PI * t).sin() } else { 0.0 }
}

/// distances from the skin on, everywhere: only what is near it is known well
fn spread(f: &mut [f32], (w, h): (usize, usize), step: V, most: f32) {
    let known: Vec<bool> = (0..w * h).map(|n| {
        let (x, y) = (n % w, n / w);
        let s = f[n] < 0.0;
        [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| {
            let (i, j) = (x as isize + a, y as isize + b);
            i >= 0 && j >= 0 && (i as usize) < w && (j as usize) < h && (f[j as usize * w + i as usize] < 0.0) != s
        })
    }).collect();
    let sign: Vec<f32> = f.iter().map(|v| if *v < 0.0 { -1.0 } else { 1.0 }).collect();
    let mut d: Vec<f32> = f.iter().zip(&known).map(|(v, k)| if *k { v.abs() } else { most }).collect();
    let (a, b) = (step.0, step.1);
    for turn in 0..8 {
        for i in 0..w * h {
            let (x, y) = (if turn & 1 == 0 { i % w } else { w - 1 - i % w }, if turn & 2 == 0 { i / w } else { h - 1 - i / w });
            let n = y * w + x;
            if known[n] {
                continue;
            }
            let u = f32::min(if x > 0 { d[n - 1] } else { most }, if x + 1 < w { d[n + 1] } else { most });
            let v = f32::min(if y > 0 { d[n - w] } else { most }, if y + 1 < h { d[n + w] } else { most });
            // (|grad| = 1 with steps that differ)
            let one = (u + a).min(v + b);
            let (p, q) = (1.0 / (a * a), 1.0 / (b * b));
            let (m, c) = (p * u + q * v, p * u * u + q * v * v - 1.0);
            let s = m * m - (p + q) * c;
            let two = if s >= 0.0 { (m + s.sqrt()) / (p + q) } else { f32::MAX };
            let new = if two >= u.max(v) { two.min(one) } else { one };
            d[n] = d[n].min(new);
        }
    }
    for n in 0..w * h {
        f[n] = (sign[n] * d[n]).clamp(-most, most);
    }
}

/// the stage: what is there at t, and all that acts on it
struct Set {
    sim: Sim,
    /// what the pictures are compared with
    plain: Form,
    /// how many there will be; how far the stream has come; some that do more
    many: usize,
    come: f32,
    some: Vec<Option<f32>>,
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
    s.sim.skin(at, step, (w, h), 60.0, d);
    let most = BAND * K;
    spread(d, (w, h), step, most * 1.5);
    if matches!(f, Film::Pour | Film::PourLow) {
        // (where the neck meets the bubble it would have thorns)
        soft(d, (w, h), (0.17 * K / step.0, 0.17 * K / step.1));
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
    let many = if matches!(f, Film::Pour | Film::PourLow) { 2600 } else { MANY };
    let mut s = Set { sim: Sim::new(body, many, SLIME), plain: body, many, come: 0.0, some: Vec::new() };
    s.sim.kind.reach = 1.2 * K;
    let calm = |s: &mut Set| (0..240).for_each(|_| s.sim.run(HI, |_, _, _| (0.0, 0.0)));
    let fps = f.fps();
    let n = f.frames();
    let mut out: Vec<Vec<f32>> = Vec::new();
    // (round ones are taken from the second round on, the end laid over the start)
    let over = if f.round() { n / 4 } else { 0 };
    let lead = if f.round() { f.secs() } else { 0.0 };
    if !matches!(f, Film::Pour | Film::PourLow) {
        calm(&mut s);
    }
    let still = {
        let mut d = Vec::new();
        picture(&s, f, &mut d);
        d
    };
    let mut t = 0.0f32;
    let steps = ((lead + (n + over) as f32 / fps) / HI).ceil() as usize + 2;
    let mut next = lead;
    let state = s.sim.x.clone();
    if matches!(f, Film::Pour | Film::PourLow) {
        // nothing of it is there yet
        s.sim.x.clear();
        s.sim.v.clear();
    }
    for _ in 0..steps {
        s.sim.v.resize(s.sim.x.len(), (0.0, 0.0));
        if t >= next - 1e-4 && out.len() < n + over {
            let mut d = Vec::new();
            picture(&s, f, &mut d);
            out.push(d);
            next += 1.0 / fps;
        }
        act(f, t, &mut s, body, &state);
        t += HI;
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

fn act(f: Film, t: f32, s: &mut Set, body: Form, state: &[V]) {
    let sim = &mut s.sim;
    sim.walls.clear();
    match f {
        Film::Poke | Film::Top => {
            // a round finger, in and out quickly; each finds its way home, and
            // swings through a few times
            let u = bump(t / 0.15);
            let r = 0.85 * K;
            let deep = 0.42 * K * u;
            let c = if f == Film::Poke { (-body.b.0 - r + deep, -0.05 * K) } else { (-0.1 * K, -body.b.1 - r + deep) };
            sim.kind = Kind { thick: 0.05, pull: 10.0, drag: 0.4, stiff: 0.16, ..SLIME };
            if t < 0.15 {
                sim.walls.push(Wall::Ball(c, r, (0.0, 0.0)));
            }
            const W: f32 = 24.0;
            sim.run(HI, |i, x, v| ((state[i].0 - x.0) * W * W - v.0 * 0.26 * W, (state[i].1 - x.1) * W * W - v.1 * 0.26 * W));
        }
        Film::Melt => {
            // as low as the eyes go (island.rs: puddle, SINK)
            let m = t / 1.25;
            let q = smooth(m / 0.36) * (1.0 - smooth((m - 0.6) / 0.4));
            let low = body.b.1 * 0.56 * q;
            sim.form = Form { c: (0.0, low), b: (body.b.0 * (1.0 + 0.24 * q), body.b.1 - low), r: body.r };
            sim.kind = Kind { thick: 0.22, pull: 15.0, drag: 1.6, fall: 560.0 * q, ..SLIME };
            sim.walls.push(Wall::Line((0.0, body.b.1 + 1.0), (0.0, -1.0)));
            // half way it jumps up as something else
            let up = if (0.58..0.74).contains(&m) { -3300.0 } else { 0.0 };
            sim.run(HI, |_, x, _| (x.0 * if up < 0.0 { -22.0 } else { 0.0 }, up * (1.0 - (x.0 / body.b.0).powi(2)).max(0.0)));
        }
        Film::Pour | Film::PourLow => {
            let y = if f == Film::Pour { 0.0 } else { 0.66 * K };
            // the bubble opens where the stream arrives, and grows from there
            let u = smooth(t / 0.7);
            let (w, h) = (body.b.0 * mix(0.25, 1.0, u), body.b.1 * mix(0.5, 1.0, smooth(t / 0.6)));
            let c = (body.b.0 - w, y * (1.0 - smooth(t / 0.55)));
            let c = (c.0, c.1.clamp(-body.b.1 + h, body.b.1 - h));
            sim.form = Form { c, b: (w, h), r: body.r };
            sim.kind = Kind { thick: 0.3, pull: 17.0, reach: 1.1 * K, drag: 2.2, stiff: 0.2, ..SLIME };
            // rows of it come out of the head, all in a stream
            let speed = 1300.0 * (1.0 - 0.25 * smooth(t / 0.6));
            s.come += speed * HI;
            let (half, x0) = (0.46 * K, body.b.0 + 1.3 * K);
            while s.come > 0.0 && sim.x.len() < s.many * 3 / 2 {
                let n = (2.0 * half / sim.d) as i32;
                for k in 0..=n {
                    let odd = if sim.x.len() / (n as usize + 1) % 2 == 0 { 0.0 } else { 0.5 };
                    sim.x.push((x0 - s.come, y - half + (k as f32 + odd) * sim.d));
                    sim.v.push((-speed, 0.0));
                }
                s.come -= sim.d * 0.92;
            }
            for q in [-1.0, 1.0] {
                sim.walls.push(Wall::Box(Form { c: (body.b.0 + 1.3 * K, y + q * 1.99 * K), b: (1.3 * K, 1.45 * K), r: 0.2 * K }));
            }
            // (open where the stream comes in)
            sim.walls.push(Wall::In(Form { c: (1.5 * K, 0.0), b: (body.b.0 + 1.5 * K, body.b.1), r: body.r }));
            let end = body.b.0;
            sim.run(HI, |_, x, v| if x.0 > end { ((-speed - v.0) * 30.0, (y - x.1) * 40.0) } else { (0.0, 0.0) });
        }
        Film::Drip => {
            // some of it, from the lower end, is let down on a thread
            let l = 0.6 * K * smooth((t - 0.15) / 1.55) * (1.0 - smooth((t - 2.25) / 0.22));
            let x0 = -0.62 * K;
            sim.kind = Kind { thick: 0.3, pull: 16.0, reach: 0.9 * K, drag: 2.6, hold: 0.14, ..SLIME };
            if s.some.is_empty() {
                let mut n: Vec<usize> = (0..sim.x.len()).collect();
                let far = |i: usize| (sim.x[i].0 - x0).hypot((sim.x[i].1 - body.b.1) * 1.3);
                n.sort_by(|a, b| far(*a).total_cmp(&far(*b)));
                n.truncate(150);
                // (the lowest ones become the drop)
                n.sort_by(|a, b| sim.x[*b].1.total_cmp(&sim.x[*a].1));
                s.some = vec![None; sim.x.len()];
                for (k, i) in n.into_iter().enumerate() {
                    s.some[i] = Some(k as f32 / 150.0);
                }
            }
            let some = &s.some;
            let top = body.b.1 * 0.93;
            let on = smooth((t - 0.1) / 0.2) * (1.0 - smooth((t - 2.42) / 0.12));
            let sway = 0.05 * K * (t * 4.0).sin() * l / K;
            sim.run(HI, |i, x, v| {
                let Some(k) = some[i] else { return (0.0, 0.0) };
                // the pull of the body does not count for these
                let free = out_pull(Form { c: (0.0, 0.0), ..body }, x, 16.0, 0.9 * K);
                let (gx, gy, w) = if k < 0.56 { (x0 + sway, top + l, 11.0) } else { (x0 + sway * 0.5, top + l * (1.0 - (k - 0.56) / 0.44), 17.0) };
                let (dx, dy) = (gx - x.0, gy - x.1);
                ((dx * w * w - v.0 * w - free.0) * on, (dy * w * w - v.1 * w - free.1) * on)
            });
        }
        Film::Boil => {
            // bubbles come up under the skin, here and there
            sim.kind = Kind { thick: 0.1, pull: 10.0, drag: 1.0, stiff: 0.14, ..SLIME };
            let of = f.secs();
            const W: f32 = 17.0;
            sim.run(HI, |i, x, v| {
                let mut a = ((state[i].0 - x.0) * W * W - v.0 * 0.5 * W, (state[i].1 - x.1) * W * W - v.1 * 0.5 * W);
                for k in 0..11 {
                    let u = (t / of * 2.0 + k as f32 * 0.37) % 1.0;
                    let w = k as f32 / 11.0 * TAU + 0.4;
                    let c = (w.cos() * body.b.0 * 0.95, w.sin() * body.b.1 * 0.92);
                    let l = (x.0 - c.0).hypot(x.1 - c.1);
                    let g = bump(u / 0.42) * smooth(1.0 - l / (0.42 * K)) * 6200.0;
                    a = (a.0 + w.cos() * g, a.1 + w.sin() * g);
                }
                a
            });
        }
        Film::Sag => {
            // heavy, and never quite up again
            let of = f.secs();
            let u = 0.5 - 0.5 * (t / of * TAU).cos();
            sim.kind = Kind { thick: 0.5, pull: 11.0, drag: 6.0, hold: 0.16, fall: 60.0 + 240.0 * u, ..SLIME };
            sim.run(HI, |_, x, _| {
                let k = (1.0 - ((x.0 + 0.5 * K) / (0.7 * K)).powi(2)).max(0.0) * if x.1 > 0.0 { 1.0 } else { 0.0 };
                (0.0, k * 620.0 * u)
            });
        }
        Film::Venom => {
            // feelers: out of the skin, feel around, and back
            sim.kind = Kind { thick: 0.26, pull: 15.0, reach: 0.9 * K, drag: 3.0, hold: 0.17, ..SLIME };
            let of = f.secs();
            sim.run(HI, |_, x, v| {
                let mut a = (0.0, 0.0);
                for k in 0..7 {
                    let u = (t / of + k as f32 * 0.29) % 1.0;
                    let w = [3.35f32, 3.95, 4.6, 5.3, 2.7, 1.9, 1.2][k] + 0.16 * (t / of * TAU * 2.0 + k as f32).sin();
                    let long = 0.78 * K * smooth(u / 0.45) * (1.0 - smooth((u - 0.55) / 0.2));
                    let on = Form { c: (0.0, 0.0), ..body };
                    // where the skin is in this direction
                    let mut l = 0.0;
                    while on.far((w.cos() * l, w.sin() * l)).0 < 0.0 {
                        l += 1.0;
                    }
                    let tip = (w.cos() * (l + long), w.sin() * (l + long));
                    let (dx, dy) = (x.0 - tip.0, x.1 - tip.1);
                    if long > 2.0 && dx.hypot(dy) < 0.34 * K {
                        a = (a.0 - dx * 420.0 + w.cos() * 2600.0 - v.0 * 9.0, a.1 - dy * 420.0 + w.sin() * 2600.0 - v.1 * 9.0);
                    }
                }
                a
            });
        }
        Film::Steam => {
            // (little drops rise and are gone: `steam` lays them on)
            sim.kind = Kind { thick: 0.12, pull: 13.0, drag: 1.4, fall: 0.0, ..SLIME };
            let of = f.secs();
            sim.run(HI, |_, x, _| {
                let mut a = 0.0;
                for (k, c) in PLACES.iter().enumerate() {
                    let u = (t / of + k as f32 * 0.21) % 1.0;
                    let l = (x.0 - c * K).hypot(x.1 + body.b.1 * 0.9);
                    a -= bump(u / 0.2) * (1.0 - l / (0.4 * K)).max(0.0) * 1700.0;
                }
                (0.0, a)
            });
        }
    }
}
const PLACES: [f32; 5] = [-0.95, 0.1, 0.8, -0.35, 0.45];
/// the pull of the form, taken off again from those that wait
fn out_pull(f: Form, x: V, pull: f32, reach: f32) -> V {
    let (d, n) = f.far(x);
    let k = pull * pull * d.clamp(0.0, reach);
    (-n.0 * k, -n.1 * k)
}
/// drops that leave it above, smaller and smaller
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
