//! What it does with all of its body, and what is done to it (scenes.rs says how
//! the eyes are drawn).
use crate::feel::{Go::*, Mark::*};
use crate::scenes::*;

const fn s(name: &'static str, vi: &'static str, fits: &'static str, secs: f32, draw: fn(&mut Sheet, f32, &Cue)) -> Scene {
    Scene::new(name, vi, fits, secs, draw)
}

fn glad(p: &mut Pen, _: f32) {
    p.arc((0.0, 0.2), 0.46, 0.48, 192.0, 348.0, 8, T);
}
fn asleep(p: &mut Pen, _: f32) {
    p.arc((0.0, -0.1), 0.44, 0.32, 10.0, 170.0, 8, T);
}
fn cross(p: &mut Pen, q: f32) {
    p.line((q * 0.46, -0.3), (-q * 0.36, 0.24), B);
}
/// > <
fn squeezed(p: &mut Pen, q: f32) {
    p.path(&[(q * 0.42, -0.42), (-q * 0.36, 0.0), (q * 0.42, 0.42)], T);
}

pub static ALL: [Scene; 61] = [
    // ---- it jumps, it stamps, it stretches
    s("leaping", "nhảy cẫng", "happy laughing party ok play", 3.8, |s, t, c| {
        let k = t % 0.95;
        let air = hop((k - 0.2) / 0.54);
        s.up(1.3 * air);
        s.flat(0.17 * win(k, 0.0, 0.24, 0.11) - 0.11 * air + 0.15 * win(k, 0.72, 0.95, 0.08));
        s.both(glad);
        s.look(0.0, 0.1 - 0.24 * air);
        s.kicks(c, k, 0.22, 0.3);
    }),
    s("stomping", "giậm chân", "angry bad", 2.9, |s, t, c| {
        let k = t % 0.72;
        let up = win(k, 0.0, 0.43, 0.2);
        s.up(0.62 * up);
        s.flat(0.2 * win(k, 0.41, 0.7, 0.06) - 0.06 * up);
        s.both(cross);
        s.look(0.0, 0.16 * win(k, 0.41, 0.7, 0.06) - 0.1 * up);
        s.pose.tilt = if (t / 0.72) as i32 % 2 == 0 { 6.0 } else { -6.0 } * up;
        s.kicks(c, k, 0.43, 0.8);
    }).mark(Steam),
    s("flopping", "nằm ườn", "sleepy relaxed bored hot", 6.0, |s, t, _| {
        let k = go(t, 0.2, 1.0) * (1.0 - go(t, 5.2, 5.8));
        s.flat(k * (0.36 + 0.025 * osc(t, 0.32)));
        s.look(0.0, 0.1 * k);
        s.pose.lid = [0.72 * k, k * (0.72 - 0.5 * win(t, 2.6, 4.0, 0.25))];
        s.pose.s = [(1.0 + 0.2 * k, 1.0); 2];
    }),
    s("stretching", "vươn vai", "morning sleepy relaxed new", 4.4, |s, t, _| {
        let k = go(t, 0.3, 1.5) * (1.0 - go(t, 2.5, 2.75));
        s.flat(-0.24 * k + 0.13 * win(t, 0.0, 0.5, 0.2) + 0.26 * wob(t - 2.6, 2.0, 3.0));
        s.step(0.05 * osc(t, 11.0) * win(t, 1.3, 2.5, 0.2));
        s.pose.shut = [0.85 * win(t, 0.5, 2.8, 0.3); 2];
        s.look(0.0, -0.22 * k);
    }),
    s("shuddering", "rùng mình", "cold shocked night bad", 3.6, |s, t, _| {
        let k = win(t % 1.8, 0.2, 1.1, 0.14) * (1.0 - 0.7 * go(t % 1.8, 0.4, 1.1));
        s.step(0.32 * k * osc(t, 11.0));
        s.look(-0.1 * k * osc(t, 11.0), -0.06 * k);
        s.flat(-0.07 * k);
        s.pose.shut = [0.5 * k; 2];
    }),
    s("puffcheeks", "phồng má", "angry embarrassed silly funny play", 4.0, |s, t, _| {
        let k = go(t, 0.2, 1.1) * (1.0 - go(t, 2.6, 2.75));
        s.pose.bs = 1.0 + 0.15 * k - 0.09 * wob(t - 2.7, 3.0, 4.0);
        s.flat(0.08 * k);
        s.look(0.04 * osc(t, 8.0) * win(t, 1.5, 2.6, 0.3), -0.08 * k);
        s.both(|p, _| p.pill((0.0, 0.0), mix(0.5, 0.26, k), mix(0.69, 0.26, k)));
        s.ink(PINK, 0.5 * k);
        let q = s.apart() + 0.62;
        s.oval(-q, 0.5, 0.36 * k, 0.24 * k, 0.0).oval(q, 0.5, 0.36 * k, 0.24 * k, 0.0);
    }),
    s("deflating", "xì hơi", "sad bad silly bored", 5.0, |s, t, _| {
        // it goes off like a balloon, and is blown up again
        let fly = win(t, 0.9, 2.5, 0.2);
        let out = go(t, 0.9, 2.5) * (1.0 - go(t, 3.3, 4.5));
        s.pose.bs = 1.0 + 0.1 * go(t, 0.1, 0.8) * (1.0 - go(t, 0.9, 1.4)) - 0.2 * out;
        s.step(0.5 * fly * (t * 11.0).sin());
        s.up(0.45 * fly * (1.0 + (t * 8.3).cos()) * 0.5);
        s.pose.tilt = 24.0 * fly * (t * 9.0).sin();
        s.flat(0.3 * win(t, 2.3, 4.2, 0.35));
        s.pose.shut = [0.75 * win(t, 2.2, 4.3, 0.3); 2];
        s.pose.s = [(1.0, 1.0 + 0.2 * fly); 2];
    }),
    s("wiggling", "lắc mông", "happy play silly party music winking", 4.0, |s, t, _| {
        let k = osc(t, 1.5) * win(t, 0.0, 4.0, 0.3);
        s.step(0.4 * k);
        s.look(-0.2 * k, 0.05 * osc(t, 3.0));
        s.pose.tilt = -8.0 * k;
        s.flat(0.06 * k * k);
        s.both(glad);
    }).mark(Note),
    s("pushups", "hít đất", "sport confident work", 5.2, |s, t, c| {
        // the last one is hard
        let k = if t < 3.0 { win(t % 1.0, 0.0, 0.9, 0.4) } else { win(t, 3.0, 4.9, 0.6) };
        let hard = win(t, 3.3, 4.6, 0.3);
        s.flat(0.36 * k);
        s.step(0.05 * osc(t, 12.0) * hard);
        s.both(|p, _| p.pill((0.0, 0.0), 0.5, mix(0.6, 0.3, k)));
        s.into(hard, squeezed);
        s.look(0.0, 0.06 * k);
        let u = ((t - 3.5) / 1.0).clamp(0.0, 1.0);
        s.ink(SKY, 1.0).cell(DROP, c.inn * -(c.a + 0.5), -0.6 + 0.9 * u * u, 0.4 * win(u, 0.0, 1.0, 0.2), 0.0);
    }),
    s("lifting", "nâng tạ", "sport confident work", 5.0, |s, t, c| {
        let up = go(t, 1.0, 1.9) * (1.0 - go(t, 3.4, 3.7));
        let hard = win(t, 1.0, 3.5, 0.2);
        let y = mix(0.98, -0.98, up) + 0.03 * osc(t, 12.0) * hard;
        s.flat(0.14 * win(t, 0.4, 1.4, 0.3) - 0.06 * up + 0.16 * win(t, 3.62, 4.2, 0.1));
        s.both(|p, _| p.pill((0.0, 0.0), 0.44, 0.56));
        s.into(win(t, 0.9, 2.2, 0.15) + win(t, 2.6, 3.6, 0.15), squeezed);
        s.look(0.0, 0.1 - 0.06 * up);
        let w = c.a + 0.5;
        s.ink(GREY, 1.0).line((-w - 0.3, y), (w + 0.3, y), 0.055);
        s.ink(RED, 1.0).slab(-w, y, 0.1, 0.42, 0.07, 0.0).slab(w, y, 0.1, 0.42, 0.07, 0.0);
        s.ink([0.75, 0.16, 0.14], 1.0).slab(-w - 0.2, y, 0.08, 0.3, 0.06, 0.0).slab(w + 0.2, y, 0.08, 0.3, 0.06, 0.0);
        s.kicks(c, t, 3.66, 1.0);
    }),
    s("headbang", "quẩy", "music party cool", 4.2, |s, t, _| {
        let k = t * 2.3 % 1.0;
        let on = win(t, 0.0, 4.2, 0.3);
        let y = (go(k, 0.0, 0.3) - go(k, 0.36, 0.95)) * on;
        s.look(0.0, 0.5 * y - 0.16 * on);
        s.up(-0.18 * y);
        s.flat(0.09 * y);
        s.pose.tilt = 5.0 * osc(t, 0.55) * on;
        s.both(|p, q| {
            p.line((q * 0.42, -0.22), (-q * 0.4, 0.0), T);
            p.line((-q * 0.4, 0.0), (q * 0.42, 0.22), T);
        });
    }).mark(Note),
    s("moonwalk", "moonwalk", "cool music party confident", 4.8, |s, t, c| {
        // it looks one way and glides the other
        let x = go(t, 0.4, 2.0) - go(t, 2.6, 4.4);
        let way = go(t, 0.1, 0.4) - 2.0 * go(t, 2.15, 2.5) + go(t, 4.4, 4.7);
        s.step(1.0 * x);
        s.look(-0.3 * c.inn * way, 0.0);
        s.pose.tilt = -7.0 * c.inn * way;
        s.up(0.1 * osc(t, 2.4).abs() * win(t, 0.3, 4.5, 0.2));
        s.pose.lid = [0.3 * win(t, 0.1, 4.7, 0.3); 2];
    }).mark(Note),
    s("banana", "trượt vỏ chuối", "silly bad shocked funny", 4.8, |s, t, c| {
        let fall = t - 1.0;
        let turn = go(fall, 0.0, 0.5);
        let up = hop(fall / 0.62);
        let down = go(fall, 0.56, 0.7) * (1.0 - go(t, 3.3, 3.9));
        s.look(0.0, 0.12 * osc(t, 2.0) * (1.0 - go(t, 0.7, 1.0)));
        s.step(0.3 * go(t, 0.1, 0.9) + 0.4 * go(fall, 0.0, 0.5) - 0.7 * go(t, 3.3, 4.4));
        s.up(0.95 * up);
        s.pose.tilt = c.inn * (360.0 * turn);
        s.flat(0.36 * down);
        s.both(|p, _| p.pill((0.0, 0.0), 0.5, 0.62));
        s.into(win(t, 1.1, 3.4, 0.14), |p, _| {
            p.line((-0.38, -0.38), (0.38, 0.38), T);
            p.line((0.38, -0.38), (-0.38, 0.38), T);
        });
        s.kicks(c, fall, 0.6, 1.2);
        s.ink(GOLD, win(t, 1.0, 1.9, 0.08));
        let x = -c.inn * (0.3 + 1.6 * go(fall, 0.0, 0.5));
        s.line((x, 0.62), (x + 0.04, 0.46), 0.06).path(&[(x, 0.64), (x - 0.24, 0.72), (x - 0.38, 0.98)], 0.095).path(&[(x, 0.64), (x + 0.24, 0.7), (x + 0.4, 0.96)], 0.095).line((x, 0.66), (x + 0.03, 1.0), 0.1);
        s.ink(GOLD, 1.0);
        for k in 0..3 {
            let a = t * 4.0 + 2.094 * k as f32;
            s.cell(STAR, (c.a + 0.3) * a.cos(), -0.66 + 0.16 * a.sin(), 0.4 * win(t, 1.8, 3.4, 0.2), 60.0 * t);
        }
    }),
    s("boinging", "lò xo", "play silly happy surprised", 3.6, |s, t, c| {
        let k = t % 1.8;
        let q = if k < 0.5 { 0.36 * go(k, 0.0, 0.45) } else { 0.36 * ring(k - 0.5, 2.5, 2.9) * (1.0 - go(k, 1.5, 1.8)) };
        s.flat(q);
        s.look(0.0, -0.3 * q);
        s.pose.s = [(1.0 + 0.5 * q, 1.0 - 0.9 * q); 2];
        s.kicks(c, k, 0.52, 0.4);
    }),
    s("trembling", "run cầm cập", "shocked sad cold bad night", 4.2, |s, t, c| {
        let k = go(t, 0.1, 0.4) * (1.0 - go(t, 3.5, 4.1));
        s.pose.bs = 1.0 - 0.17 * k;
        s.flat(0.13 * k);
        s.step(-0.25 * k + 0.05 * osc(t, 13.0) * k);
        s.both(|p, q| {
            p.pill((0.0, 0.0), mix(0.5, 0.44, k), mix(0.69, 0.5, k));
            p.shift(-q * 0.18 * k, 0.0);
        });
        s.look(0.1 * c.inn * win(t, 1.5, 2.6, 0.12) * k, 0.12 * k);
    }).mark(Sweat),
    s("pouncing", "rình mồi", "play game winking confident", 4.0, |s, t, c| {
        let low = win(t, 0.2, 2.05, 0.4);
        let leap = hop((t - 2.0) / 0.6);
        let there = go(t, 2.0, 2.55) - go(t, 3.0, 3.8);
        s.flat(0.26 * low - 0.13 * leap + 0.17 * win(t, 2.56, 3.0, 0.08));
        s.step(-0.3 * low + 0.12 * osc(t, 3.4) * win(t, 1.1, 1.95, 0.2) + 0.9 * there);
        s.up(0.9 * leap);
        s.pose.lid = [0.42 * low; 2];
        s.look(0.12 * c.inn * low, 0.0);
        s.size(1.0 + 0.16 * leap, 1.0 + 0.16 * leap);
        s.kicks(c, t, 2.56, 0.7);
    }),
    s("bonking", "đâm sầm", "silly bad confused shocked", 4.4, |s, t, c| {
        // into the edge of the screen, flat against it, and down
        let run = go(t, 0.7, 1.05);
        let flat = win(t, 1.02, 1.9, 0.05);
        s.step(0.45 * go(t, 0.1, 0.6) - 1.0 * run + 0.55 * go(t, 3.3, 4.1));
        s.flat(-0.22 * flat + 0.2 * win(t, 1.8, 3.4, 0.3));
        s.look(-0.3 * c.inn * flat, 0.0);
        s.hits(c, t, 1.03, 1.2);
        s.both(|p, _| p.pill((0.0, 0.0), 0.5, 0.62));
        s.into(win(t, 1.02, 2.9, 0.08), |p, _| {
            p.line((-0.38, -0.38), (0.38, 0.38), T);
            p.line((0.38, -0.38), (-0.38, 0.38), T);
        });
        s.pose.tilt = 9.0 * osc(t, 0.8) * win(t, 1.9, 3.2, 0.3);
    }),
    s("whirling", "quay mòng", "confused silly play party", 4.4, |s, t, c| {
        // the eyes run round the head: one after the other goes behind it
        let a = 1080.0 * go(t, 0.3, 3.0);
        let r = c.a / 0.62;
        s.both(|p, q| {
            let (x, z) = (a + 38.3 * q).to_radians().sin_cos();
            let k = (z / 0.785).clamp(0.0, 1.0);
            p.pill((0.0, 0.0), 0.5, 0.69);
            p.scale(k, 1.0);
            p.s[0].r = mix(0.02, 0.5, k) * go(z, -0.08, 0.1);
            p.shift(r * x - q * c.a, 0.0);
        });
        s.pose.tilt = 12.0 * ring(t - 3.0, 1.1, 1.6) * go(t, 2.9, 3.05);
        s.flat(-0.09 * win(t, 0.4, 3.0, 0.3));
    }),
    s("somersault", "lộn nhào", "play happy sport surprised", 4.0, |s, t, c| {
        for at in [0.5, 2.2f32] {
            let u = (t - at) / 0.8;
            let way = if at < 1.0 { c.inn } else { -c.inn };
            s.up(1.1 * hop(u));
            s.pose.tilt += way * 360.0 * go(u, 0.05, 0.95) * f32::from(u8::from(u < 1.0));
            s.step(way * c.inn * 0.5 * go(u, 0.0, 1.0));
            s.flat(0.16 * win(t, at - 0.24, at + 0.08, 0.1) + 0.16 * win(u, 0.96, 1.36, 0.12));
            s.kicks(c, t, at + 0.8, 0.6);
        }
    }),
    s("lullaby", "ru ngủ", "sleepy night relaxed loving", 5.0, |s, t, _| {
        let k = osc(t, 0.4) * win(t, 0.0, 5.0, 0.5);
        s.step(0.36 * k);
        s.pose.tilt = 8.0 * k;
        s.both(asleep);
        s.look(0.0, 0.08 + 0.05 * k * k);
    }).mark(Zzz),
    s("bowing", "quỳ lạy", "sad embarrassed ok bad", 4.8, |s, t, c| {
        let k = win(t % 1.6, 0.1, 1.3, 0.34);
        s.flat(0.26 * k);
        s.look(0.0, 0.42 * k);
        s.pose.lid = [0.75 * k; 2];
        s.step(0.2 * k);
        s.kicks(c, t % 1.6, 0.44, 0.3);
    }).mark(Sweat),
    s("saluting", "nghiêm", "ok confident work new", 3.8, |s, t, c| {
        let up = go(t, 0.35, 0.55) * (1.0 - go(t, 3.0, 3.25));
        s.flat(-0.12 * go(t, 0.1, 0.25) * (1.0 - go(t, 3.2, 3.6)));
        s.both(|p, _| p.pill((0.0, 0.1), 0.46, 0.58));
        // a hand at the brow
        let x = c.a * -c.inn;
        s.ink(CREAM, up);
        s.line((x - 0.1 * c.inn, mix(0.5, -0.66, up)), (x - 0.95 * c.inn, mix(1.3, -0.3, up)), 0.15);
        s.hits(c, t, 0.55, 0.3);
    }),
    s("surfing", "lướt sóng", "cool relaxed hot sport play", 5.4, |s, t, c| {
        let a = 13.0 * (t * 2.1).sin();
        s.watch(0.0, -0.22, 0.8);
        s.pose.tilt = a;
        s.step(0.4 * (t * 1.05).sin() * win(t, 0.0, 5.4, 0.4));
        let d = dir(a);
        s.ink(ORANGE, win(t, 0.05, 5.2, 0.2)).line((-1.5 * d.0, 0.62 - 1.5 * d.1), (1.5 * d.0, 0.62 + 1.5 * d.1), 0.1);
        s.ink(BLUE, 0.9 * win(t, 0.05, 5.2, 0.2));
        for k in 0..8 {
            let x = (k as f32 / 3.5 - 1.0) * (c.a + 1.5);
            s.dot(x, 1.55 + a * 0.016 * x + 0.1 * (x * 2.4 - t * 5.0).sin(), 0.56);
        }
        s.ink(WHITE, 0.8);
        for k in 0..3 {
            let u = (t * 1.1 + k as f32 / 3.0) % 1.0;
            s.dot(-1.2 * a.signum() - 0.5 * u * a.signum(), 0.9 - 0.8 * hop(0.3 + 0.7 * u), 0.07 * win(u, 0.0, 1.0, 0.2) * (a.abs() / 6.0).min(1.0));
        }
    }),
    s("sneaking", "rón rén", "night winking play thinking", 5.4, |s, t, c| {
        // three steps, a look around, and back in a hurry
        let mut x = 0.0;
        for k in 0..3 {
            let at = 0.3 + 0.75 * k as f32;
            x += 0.36 * go(t, at, at + 0.36);
            s.up(0.2 * hop((t - at) / 0.36));
        }
        let back = go(t, 3.9, 4.4);
        s.step(x * (1.0 - back));
        s.flat(0.08 * win(t, 0.1, 4.0, 0.2) + 0.1 * win(t, 4.36, 4.9, 0.1));
        s.look(c.inn * (0.24 * win(t, 0.2, 2.7, 0.2) - 0.3 * win(t, 2.75, 3.4, 0.12) + 0.3 * win(t, 3.4, 3.8, 0.1)), 0.0);
        s.both(|p, _| p.pill((0.0, 0.0), 0.44, 0.4));
        s.size(1.0 + 0.2 * win(t, 3.7, 4.4, 0.12), 1.0 + 0.4 * win(t, 3.7, 4.4, 0.12));
    }),
    s("jellied", "thạch rung", "silly delicious play food", 4.0, |s, t, _| {
        let k = 1.0 - 0.8 * go(t % 2.0, 0.1, 1.9);
        let q = osc(t, 3.0) * k * win(t % 2.0, 0.0, 2.0, 0.1);
        s.flat(0.13 * q);
        s.pose.s = [(1.0 - 0.17 * q, 1.0 + 0.2 * q), (1.0 - 0.17 * q, 1.0 + 0.2 * q)];
        let v = osc(t + 0.09, 3.0) * k * win(t % 2.0, 0.0, 2.0, 0.1);
        s.pose.d = [(-0.1 * v, 0.08 * v), (0.1 * v, 0.08 * v)];
    }),
    s("ballooning", "bay lên", "happy relaxed play silly", 5.4, |s, t, c| {
        let k = go(t, 0.2, 1.8);
        let gone = t - 3.7;
        let up = k * (1.0 - go(gone, 0.0, 0.32));
        s.pose.bs = 1.0 + 0.13 * up - 0.05 * win(gone, 0.0, 0.6, 0.1);
        s.up(1.2 * up + 0.12 * osc(t, 0.6) * up);
        s.pose.tilt = 6.0 * osc(t, 0.5) * up;
        s.flat(0.26 * win(gone, 0.28, 0.8, 0.08));
        s.both(|p, _| p.pill((0.0, 0.0), 0.5, 0.6));
        s.into(win(t, 1.2, 3.72, 0.3), glad);
        s.kicks(c, gone, 0.32, 0.9);
    }),
    s("floating", "lơ lửng", "relaxed night sleepy cool", 6.4, |s, t, _| {
        let on = win(t, 0.0, 6.4, 0.8);
        s.up((0.7 + 0.45 * osc(t, 0.31)) * on);
        s.pose.tilt = 11.0 * osc(t, 0.16) * on;
        s.pose.d = [(0.08 * osc(t, 0.23) * on, 0.1 * osc(t, 0.29) * on), (0.08 * osc(t, 0.19) * on, 0.1 * osc(t + 0.8, 0.29) * on)];
        s.pose.lid = [0.4 * on; 2];
    }).mark(Spark),
    s("peekaboo", "ú oà", "play happy funny party surprised", 4.6, |s, t, c| {
        let k = win(t, 0.2, 1.5, 0.22) + win(t, 2.5, 3.6, 0.2);
        s.both(|p, _| p.pill((0.0, 0.0), 0.5, 0.6));
        s.into(win(t, 1.4, 2.5, 0.1) + go(t, 3.5, 3.6), glad);
        s.ink([0.3, 0.32, 0.38], (k * 6.0).min(1.0));
        for q in [-1.0, 1.0f32] {
            let (x, y) = (q * c.a, mix(1.9, 0.0, k));
            s.oval(x, y + 0.12, 0.66, 0.62, 0.0);
            for f in 0..3 {
                s.line((x + 0.36 * (f as f32 - 1.0), y - 0.2), (x + 0.4 * (f as f32 - 1.0), y - 0.72), 0.17);
            }
        }
        let boo = win(t, 1.4, 1.9, 0.1) + win(t, 3.5, 4.1, 0.1);
        s.size(1.0 + 0.2 * boo, 1.0 + 0.2 * boo);
        s.up(0.4 * boo);
        s.look(0.0, 0.0);
    }),
    // ---- its two eyes play with each other
    s("tugging", "kéo co", "game sport play angry", 5.0, |s, t, c| {
        let x = (0.26 * osc(t, 0.7) + 0.12 * osc(t, 1.9)) * win(t, 0.3, 3.6, 0.3) + 0.5 * win(t, 3.4, 4.6, 0.25);
        s.look(x, 0.0);
        s.step(0.4 * x * c.inn);
        s.pose.tilt = 6.0 * x;
        s.both(|p, q| {
            p.pill((0.0, 0.0), 0.42, 0.5);
            p.turn(12.0 * q);
        });
        s.into(win(t, 0.3, 3.6, 0.3) * 0.999, squeezed);
        s.ink(CREAM, win(t, 0.1, 3.7, 0.15)).line((-c.a + 0.4 + x, 0.16), (c.a - 0.4 + x, 0.16), 0.055);
        s.ink(RED, win(t, 0.1, 3.7, 0.15)).line((x, 0.16), (x, 0.46), 0.08);
        s.kicks(c, t, 3.62, 0.5);
    }),
    s("dodging", "né đạn", "cool game confident shocked", 5.0, |s, t, c| {
        let lean = win(t, 0.8, 1.7, 0.25) - win(t, 2.0, 2.9, 0.25) + win(t, 3.2, 4.2, 0.25);
        s.pose.tilt = -26.0 * lean;
        s.look(-0.5 * lean, 0.2 * lean.abs());
        s.step(-0.4 * lean * c.inn);
        s.flat(0.12 * lean.abs());
        s.ink(GOLD, 1.0);
        for (at, y) in [(1.2, -0.7), (2.4, -0.62), (3.6, -0.76f32)] {
            let u = t - at;
            // (time stands still when it goes past)
            let x = u.signum() * (1.4 * u.abs() + 7.0 * (u.abs() - 0.28).max(0.0));
            if x.abs() < c.a + 2.4 {
                let way = if (2.0..3.0).contains(&at) { -1.0 } else { 1.0 };
                s.oval(way * x, y, 0.17, 0.085, 0.0).line((way * (x - 0.3), y), (way * (x - 0.7), y), 0.022);
            }
        }
    }),
    s("karate", "múa võ", "sport confident angry play", 4.8, |s, t, c| {
        let k = (t / 0.8).floor();
        let u = t - 0.8 * k;
        let way = if k as i32 % 2 == 0 { 1.0 } else { -1.0 };
        let snap = go(u, 0.0, 0.14) * (1.0 - go(u, 0.6, 0.8));
        s.pose.tilt = 7.0 * way * snap;
        s.step(0.42 * way * snap);
        s.both(cross);
        s.look(0.24 * way * c.inn * snap, 0.34);
        let (y, a) = (-0.56, 0.05 * way * snap);
        s.ink(RED, win(t, 0.05, 4.6, 0.15)).line((-c.a - 1.6, y - a), (c.a + 1.6, y + a), 0.14);
        let f = 0.1 * osc(t, 1.7);
        s.line((-c.inn * (c.a + 0.5), y), (-c.inn * (c.a + 0.95), y + 0.5 + f), 0.07).line((-c.inn * (c.a + 0.5), y), (-c.inn * (c.a + 0.7), y + 0.62 - f), 0.07);
        s.ink(WHITE, 1.0).dot(0.0, y, 0.1);
        s.ink(WHITE, 0.8 * win(u, 0.04, 0.3, 0.06));
        for n in 0..3 {
            let v = 0.76 + 0.2 * n as f32;
            s.line((-way * 0.3, v), (way * (c.a + 0.6 - 0.3 * n as f32), v), 0.035);
        }
        s.hits(c, u, 0.12, 0.35);
    }),
    s("upclose", "dí mặt", "thinking funny play surprised new", 4.6, |s, t, c| {
        let k = go(t, 0.2, 0.7) * (1.0 - go(t, 3.7, 4.2));
        s.pose.bs = 1.0 + 0.09 * k;
        s.size(1.0 + 0.44 * k, 1.0 + 0.4 * k);
        s.look(0.24 * c.inn * (win(t, 1.0, 1.9, 0.12) - win(t, 2.0, 2.9, 0.12)), 0.0);
        s.pose.shut = [win(t, 3.0, 3.16, 0.06) + win(t, 3.26, 3.42, 0.06); 2];
        s.hits(c, t, 0.7, 0.3);
    }),
    s("tiptoe", "nhón chân ngó", "wait new thinking play", 5.0, |s, t, c| {
        let k = win(t, 0.3, 4.4, 0.35);
        s.flat(-0.17 * k);
        s.up(0.12 * k * (1.0 + 0.3 * osc(t, 5.0)));
        s.look(c.inn * (0.34 * win(t, 1.0, 2.2, 0.18) - 0.34 * win(t, 2.4, 3.6, 0.18)), -0.3 * k);
        s.ink(GREY, k).line((-c.a - 1.7, 0.66), (c.a + 1.7, 0.66), 0.045);
        s.ink(CREAM, k).slab(-c.a * 0.6, 0.6, 0.17, 0.12, 0.1, 0.0).slab(c.a * 0.6, 0.6, 0.17, 0.12, 0.1, 0.0);
    }),
    s("eyefall", "rớt mắt", "shocked silly funny surprised", 5.0, |s, t, c| {
        let n = usize::from(c.inn > 0.0);
        let u = t - 0.7;
        // down, a jump, a small one, and there it lies; then up on a thread
        let y = if u < 0.0 { 0.0 } else if u < 0.36 { 1.05 * (u / 0.36).powi(2) } else if u < 0.76 { 1.05 - 0.55 * hop((u - 0.36) / 0.4) } else if u < 1.0 { 1.05 - 0.2 * hop((u - 0.76) / 0.24) } else { 1.05 };
        let y = y * (1.0 - go(t, 3.06, 3.36)) - 0.3 * wob(t - 3.28, 2.2, 3.4);
        let lie = win(u, 0.34, 0.5, 0.05) + win(t, 1.8, 3.2, 0.1);
        s.pose.d[n].1 = y + 0.12 * lie;
        s.pose.s[n] = (1.0 + 0.24 * lie, 1.0 - 0.3 * lie);
        s.pose.d[1 - n] = (0.2 * c.inn * win(t, 1.0, 3.2, 0.15), 0.34 * win(t, 1.0, 3.2, 0.15));
        s.pose.s[1 - n] = (1.0 + 0.1 * win(t, 1.0, 3.2, 0.15), 1.0 + 0.1 * win(t, 1.0, 3.2, 0.15));
        s.kicks(c, u, 0.36, 0.6);
        s.kicks(c, t, 3.34, 0.4);
    }),
    s("leapfrog", "đổi chỗ", "play game happy silly", 4.4, |s, t, c| {
        // each jumps over the other, twice
        let mut x = [-1.0, 1.0f32];
        let mut y = [0.0f32; 2];
        for k in 0..4 {
            let n = k % 2;
            let u = (t - 0.4 - 0.85 * k as f32) / 0.62;
            let g = go(u, 0.0, 1.0);
            let to = if k < 2 { 1.0 } else { -1.0 } * if n == 0 { 1.0 } else { -1.0 };
            x[n] = mix(x[n], to, g);
            y[n] -= 0.86 * hop(u);
            y[n] += 0.14 * win(u, 0.98, 1.3, 0.12);
        }
        for n in 0..2 {
            let q = if n == 0 { -1.0 } else { 1.0 };
            s.pose.d[n] = (c.a * (x[n] - q), y[n]);
            let k = -0.3 * y[n];
            s.pose.s[n] = (1.0 - k, 1.0 + k);
        }
        s.shut(0.12);
    }),
    s("chasing", "đuổi bắt", "play game happy sport", 5.0, |s, t, c| {
        let a = 360.0 * 3.0 * go(t, 0.2, 4.6);
        let catch = 34.0 * win(t, 1.0, 4.4, 0.6) * osc(t, 0.45);
        for n in 0..2 {
            let q = if n == 0 { -1.0 } else { 1.0 };
            let d = dir(if n == 0 { 180.0 + a } else { a + catch });
            s.pose.d[n] = (c.a * (d.0 - q), 0.66 * d.1);
            s.pose.s[n] = (0.92 + 0.12 * d.1, 0.92 + 0.12 * d.1);
        }
        s.look(0.0, 0.0);
        s.shut(0.2 * win(t, 0.2, 4.6, 0.2));
    }),
    s("hideseek", "trốn tìm", "play game winking wait", 5.4, |s, t, c| {
        let n = usize::from(c.inn > 0.0);
        let gone = go(t, 0.4, 0.8) * (1.0 - go(t, 3.7, 4.0));
        s.pose.d[n].1 = 2.6 * gone;
        // it peeps out from below, and is not seen
        s.pose.d[n].1 -= 1.5 * win(t, 1.9, 2.5, 0.16) * gone;
        let q = c.inn;
        s.pose.d[1 - n] = (q * (0.5 * win(t, 0.9, 1.7, 0.16) - 0.3 * win(t, 1.8, 2.5, 0.14) + 0.9 * win(t, 2.7, 3.5, 0.2)), -0.24 * win(t, 1.8, 2.5, 0.14) + 0.14 * win(t, 2.7, 3.5, 0.2));
        s.up(0.5 * hop((t - 3.96) / 0.4));
        s.kicks(c, t, 4.0, 0.5);
    }),
    s("shoving", "đẩy nhau", "angry play funny game", 4.6, |s, t, c| {
        let x = 0.62 * (win(t, 0.4, 1.3, 0.16) - win(t, 1.5, 2.4, 0.16) + win(t, 2.6, 3.1, 0.1) - win(t, 3.2, 3.9, 0.1));
        let near = (c.a - 0.52).max(0.0);
        for n in 0..2 {
            let q = if n == 0 { -1.0 } else { 1.0 };
            // they lean on each other
            let on = win(t, 0.2, 4.2, 0.25);
            s.pose.d[n] = (-q * near * on + x * 0.7, 0.0);
            let pressed = (x * q).max(0.0) * on;
            s.pose.s[n] = (1.0 - 0.3 * pressed, 1.0 + 0.2 * pressed);
        }
        s.both(|p, _| p.pill((0.0, 0.0), 0.5, 0.6));
        s.into(win(t, 0.3, 4.1, 0.2) * 0.45, cross);
        s.step(0.3 * x * c.inn);
    }),
    s("stackup", "chồng lên nhau", "silly play game funny", 5.0, |s, t, c| {
        let k = go(t, 0.3, 1.0) * (1.0 - go(t, 3.3, 3.8));
        let w = 0.16 * osc(t, 0.9 + 0.1 * t) * win(t, 1.0, 3.5, 0.8);
        for n in 0..2 {
            let q = if n == 0 { -1.0 } else { 1.0 };
            s.eye[n].pill((-q * c.a * k + if n == 0 { w } else { -0.3 * w }, if n == 0 { -0.52 } else { 0.5 } * k - if n == 0 { 0.8 * hop((t - 0.3) / 0.7) } else { 0.0 }), mix(0.5, 0.52, k), mix(0.69, 0.44, k));
        }
        s.kicks(c, t, 3.6, 0.6);
        s.eye[0].flow = 0.02;
    }),
    s("marbles", "lăn như bi", "play confused silly game", 5.0, |s, t, c| {
        // two balls in a bowl
        let a = 0.9 * (t * 3.2).cos() * (-0.28 * t).exp() * go(t, 0.2, 0.5) * (1.0 - go(t, 4.4, 4.9));
        s.pose.tilt = -9.0 * a;
        for n in 0..2 {
            let q = if n == 0 { -1.0 } else { 1.0 };
            let x = (a * 0.8 + q * 0.1).clamp(-1.0, 1.0);
            s.eye[n].dot((mix(0.0, -q * (c.a - 0.5), win(t, 0.1, 4.8, 0.4)) + x * 0.7, 0.24 * win(t, 0.1, 4.8, 0.4) - 0.3 * x * x), 0.47);
            s.eye[n].flow = 0.02;
        }
        s.step(0.2 * a * c.inn);
    }),
    s("rivalry", "so kè", "angry confident game play", 4.8, |s, t, _| {
        let k = 0.9 * osc(t, 0.6) * win(t, 0.1, 3.5, 0.3);
        s.pose.s = [(1.0 + 0.1 * k, 1.0 + 0.34 * k), (1.0 - 0.1 * k, 1.0 - 0.34 * k)];
        s.pose.d = [(0.0, -0.22 * k), (0.0, 0.22 * k)];
        // (then both at once)
        let b = win(t, 3.5, 4.4, 0.16);
        s.size(1.0 + 0.16 * b, 1.0 + 0.36 * b);
        s.flat(-0.09 * b);
        s.both(|p, q| {
            p.pill((0.0, 0.0), 0.46, 0.62);
            p.turn(-7.0 * q);
        });
    }),
    s("rubberband", "dây thun", "silly play shocked funny", 4.2, |s, t, c| {
        let n = usize::from(c.inn > 0.0);
        let q = c.inn;
        let pull = go(t, 0.3, 1.8) * (1.0 - go(t, 1.88, 1.98));
        let back = 1.3 * wob(t - 1.94, 3.0, 2.8);
        let x = 0.95 * pull * q - 0.42 * back * q;
        s.eye[n].line((0.0, 0.0), (x + 0.02, 0.0), mix(0.52, 0.16, pull));
        s.eye[n].pill((x, 0.0), 0.44, 0.52);
        s.eye[n].pill((0.0, 0.0), mix(0.44, 0.3, pull), mix(0.6, 0.34, pull));
        s.eye[n].flow = 0.26;
        s.eye[1 - n].pill((0.1 * q * pull, 0.0), 0.5, mix(0.69, 0.4, pull));
        s.step(0.5 * pull - 0.4 * back);
        s.hits(c, t, 1.96, 1.0);
    }),
    s("munching", "nhai nhóp nhép", "food delicious relaxed hungry", 4.6, |s, t, _| {
        let k = osc(t, 1.9) * win(t, 0.1, 4.0, 0.3);
        s.flat(0.07 * k);
        s.pose.d = [(-0.05 * k, 0.09 * k), (0.05 * k, -0.09 * osc(t + 0.12, 1.9) * win(t, 0.1, 4.0, 0.3))];
        s.pose.shut = [0.42 + 0.14 * k; 2];
        s.pose.tilt = 3.0 * osc(t, 0.95) * win(t, 0.1, 4.0, 0.3);
        // and swallows
        s.up(-0.25 * hop((t - 4.0) / 0.4));
    }),
    // ---- things that are done to it
    s("magnetized", "nam châm", "surprised shocked silly work", 4.8, |s, t, c| {
        let near = go(t, 0.2, 1.1) * (1.0 - go(t, 3.7, 4.4));
        let pull = go(t, 1.15, 1.45) * (1.0 - go(t, 3.3, 3.6));
        let y = mix(2.6, 1.22, near);
        s.ink(RED, near).path(&[(-0.5, y - 0.2), (-0.5, y + 0.2), (-0.26, y + 0.5), (0.26, y + 0.5), (0.5, y + 0.2), (0.5, y - 0.2)], 0.17);
        s.ink(WHITE, near).slab(-0.5, y - 0.26, 0.18, 0.13, 0.02, 0.0).slab(0.5, y - 0.26, 0.18, 0.13, 0.02, 0.0);
        s.both(|p, q| {
            // (what is near it is drawn to it first)
            let (x, v) = (-q * (c.a - 0.5) * pull, 0.42 * pull);
            p.pill((x, v), 0.46, mix(0.66, 0.42, pull));
            p.dot((x * 0.3, 0.3 * win(t, 0.9, 1.4, 0.2)), 0.3 * (1.0 - pull));
        });
        s.look(0.03 * osc(t, 9.0) * win(t, 0.8, 1.2, 0.1), 0.0);
        s.kicks(c, t, 1.45, 0.7);
        s.ink(GOLD, win(t, 0.6, 1.3, 0.15));
        for k in 0..2 {
            let x = if k == 0 { -0.86 } else { 0.86 };
            s.path(&[(x, 0.98), (x + 0.1, 0.8), (x - 0.08, 0.66), (x + 0.04, 0.46)], 0.035);
        }
    }),
    s("satellites", "vệ tinh", "thinking cool relaxed night", 5.0, |s, t, c| {
        let on = win(t, 0.1, 4.8, 0.4);
        s.both(|p, _| p.dot((0.0, 0.0), 0.36));
        for (n, q) in [(0.0, -c.a), (1.0, c.a)] {
            for (k, col) in [(0.0, SKY), (1.0, PINK)] {
                let a = t * (170.0 - 60.0 * k) + 180.0 * n + 130.0 * k;
                let d = dir(a);
                let (x, y) = (0.72 * d.0, (0.24 + 0.2 * k) * d.1);
                let (x, y) = (x * 0.88 - y * 0.46, x * 0.46 + y * 0.88);
                s.ink(col, on * mix(0.5, 1.0, 0.5 + 0.5 * d.1)).dot(q + x, y, 0.1 + 0.03 * d.1);
            }
        }
    }).go(Sway, 0.3),
    s("trampoline", "bạt nhún", "play sport happy", 5.0, |s, t, c| {
        let on = win(t, 0.05, 4.8, 0.2);
        let mut dip = [0.0f32; 2];
        for n in 0..2 {
            let u = (t * 0.95 + 0.5 * n as f32) % 1.0;
            let y = 0.34 - 1.3 * hop((u - 0.14) / 0.86);
            dip[n] = win(u, 0.0, 0.14, 0.07);
            let k = 0.2 * dip[n];
            s.eye[n].pill((0.0, y + 0.26 * dip[n]), 0.4 * (1.0 + k), 0.46 * (1.0 - k));
        }
        s.ink(SKY, on);
        let w = c.a + 0.8;
        let p: Vec<At> = (0..=8).map(|k| {
            let x = (k as f32 / 4.0 - 1.0) * w;
            let at = |q: f32, d: f32| d * (1.0 - ((x - q) / 0.9).abs()).max(0.0);
            (x, 0.9 + 0.3 * (at(-c.a, dip[0]) + at(c.a, dip[1])))
        }).collect();
        s.path(&p, 0.07);
    }),
    s("snotbubble", "bong bóng mũi", "sleepy night funny bored", 5.6, |s, t, c| {
        let pop = t > 4.0;
        let r = if pop { 0.0 } else { (0.36 + 0.24 * osc(t + 0.8, 0.42)) * go(t, 0.3, 0.9) };
        s.both(asleep);
        s.into(win(t, 4.0, 5.2, 0.08), |p, _| p.dot((0.0, 0.0), 0.44));
        s.look(0.0, -0.1 + 0.08 * osc(t, 0.42) * (1.0 - go(t, 3.9, 4.0)));
        s.flat(0.05 * osc(t, 0.42) * (1.0 - go(t, 3.9, 4.0)));
        if !pop {
            s.ink(SKY, 0.85).dot(0.1 + r * 0.8, 0.36 + r * 0.5, r).ink(WHITE, 0.9).oval(0.1 + r * 0.55, 0.36 + r * 0.2, r * 0.2, r * 0.12, -40.0);
        }
        s.hits(c, t, 4.0, 0.6);
    }).mark(Zzz),
    s("boxing", "đấm bốc", "sport angry confident game", 4.8, |s, t, c| {
        s.watch(0.0, -0.2, 0.72);
        let u = t * 1.5;
        for n in 0..2 {
            let q = if n == 0 { -1.0 } else { 1.0 };
            let k = win((u + 0.5 * n as f32) % 1.0, 0.1, 0.55, 0.14) * win(t, 0.2, 4.4, 0.2);
            let (x, y) = (mix(q * (c.a + 0.3), -q * 0.1, k), mix(0.92, 0.3, k));
            let r = mix(0.36, 0.5, k);
            s.ink(RED, 1.0).dot(x, y, r).dot(x + q * r * 0.62, y + r * 0.36, r * 0.46).flow(0.06);
            s.ink(WHITE, 1.0).slab(x + q * r * 0.2, y + r * 1.06, r * 0.62, r * 0.2, 0.05, 0.0);
        }
        s.look(0.1 * osc(t, 0.75), 0.05 * osc(t, 1.5));
    }),
    s("sliced", "chém đôi", "shocked angry cool game", 4.4, |s, t, c| {
        let cut = go(t, 1.0, 1.02);
        let open = win(t, 1.25, 3.1, 0.4);
        s.both(|p, _| {
            // two halves of the drop
            for v in [-1.0, 1.0f32] {
                p.line((0.0, v * 0.03), (0.0, v * 0.19), 0.5);
            }
            p.flow = 0.04;
        });
        for n in 0..2 {
            s.eye[n].s[0].a.0 -= 0.24 * open;
            s.eye[n].s[0].b.0 -= 0.24 * open;
            s.eye[n].s[1].a.0 += 0.24 * open;
            s.eye[n].s[1].b.0 += 0.24 * open;
        }
        let d = dir(-14.0);
        s.ink(BLACK, cut * (1.0 - go(t, 3.0, 3.3)));
        s.line((-3.0 * d.0, -3.0 * d.1), (3.0 * d.0, 3.0 * d.1), 0.05 + 0.03 * open);
        let u = ((t - 0.86) / 0.2).clamp(0.0, 1.0);
        let (a, b) = (mix(-3.4, 3.4, (u * 1.3 - 0.3).max(0.0)), mix(-3.4, 3.4, (u * 1.3).min(1.0)));
        s.ink(WHITE, win(t, 0.86, 1.3, 0.05)).line((a * d.0, a * d.1), (b * d.0, b * d.1), 0.045);
        s.hits(c, t, 1.02, 0.8);
    }),
    s("ninja", "độn thổ", "cool night game play confident", 5.0, |s, t, c| {
        let gone = win(t, 0.9, 2.2, 0.06) + win(t, 3.2, 3.9, 0.06);
        let there = go(t, 1.4, 1.5) - go(t, 3.5, 3.6);
        s.both(|p, _| {
            p.pill((0.0, 0.0), 0.46, 0.34);
            p.thick(1.0 - gone);
            if gone > 0.99 {
                p.s[0].r = 0.0;
            }
        });
        s.step(1.1 * there);
        s.look(0.12 * c.inn * win(t, 2.4, 3.1, 0.12), 0.0);
        for at in [0.86, 2.16, 3.16, 3.86f32] {
            let u = (t - at) / 0.62;
            if (0.0..1.0).contains(&u) {
                s.ink(GREY, 1.0 - go(u, 0.4, 1.0));
                for k in 0..8 {
                    let d = dir(45.0 * k as f32 + 10.0);
                    let r = go(u, 0.0, 0.7);
                    s.dot(d.0 * (0.5 + 0.8 * r) * c.a, d.1 * 0.7 * r - 0.2 * u, 0.42 * (1.0 - 0.6 * u));
                }
                s.flow(0.12);
            }
        }
        s.hits(c, t, 0.88, 0.4);
        s.hits(c, t, 2.18, 0.4);
    }),
    s("warping", "chui lỗ sâu", "surprised confused cool game", 5.2, |s, t, c| {
        // down into one hole, out of the other, faster and faster
        let on = win(t, 0.1, 4.6, 0.25);
        let turns = if t < 0.8 { 0.0 } else { (0.62 * (t - 0.8).powi(2)).min(5.0) };
        let y = turns.fract();
        let y = if turns >= 5.0 { 0.0 } else if y < 0.5 { 3.4 * y } else { 3.4 * (y - 1.0) };
        let k = 0.24 * go(t, 1.4, 3.0) * (1.0 - go(t, 3.5, 3.7));
        s.both(|p, _| p.pill((0.0, y), 0.44 * (1.0 - k), 0.6 * (1.0 + k)));
        for q in [-c.a, c.a] {
            s.ink(BLACK, 1.0).slab(q, 2.0, 0.8, 0.72, 0.02, 0.0).slab(q, -2.0, 0.8, 0.72, 0.02, 0.0);
            for y in [1.24, -1.24f32] {
                s.ink(PURPLE, on).oval(q, y, 0.66 * on, 0.17, 0.0).ink([0.2, 0.06, 0.34], on).oval(q, y, 0.52 * on, 0.1, 0.0);
                s.ink(MINT, on).dot(q + 0.6 * osc(t, 0.8), y + 0.14 * osc(t + 0.3125, 0.8), 0.045);
            }
        }
        s.kicks(c, t, 3.64, 0.6);
    }),
    s("antigravity", "đảo trọng lực", "confused silly surprised cool", 5.0, |s, t, c| {
        let up = go(t, 0.6, 1.0) - go(t, 3.2, 3.6);
        let b = 0.12 * ring(t - 1.0, 2.2, 3.6) * go(t, 0.98, 1.02) - 0.12 * ring(t - 3.6, 2.2, 3.6) * go(t, 3.58, 3.62);
        s.look(0.0, -0.62 * up + b);
        s.up(0.7 * up);
        s.flat(0.12 * win(t, 1.0, 1.4, 0.08) + 0.14 * win(t, 3.6, 4.0, 0.08));
        s.pose.tilt = c.inn * 180.0 * (go(t, 1.4, 1.9) + go(t, 3.0, 3.5));
        if s.pose.tilt.abs() >= 360.0 {
            s.pose.tilt = 0.0;
        }
        s.kicks(c, t, 3.6, 0.8);
        s.shut(0.3 * win(t, 1.0, 3.2, 0.2));
    }),
    s("cracked", "vỡ kính", "shocked bad angry", 4.6, |s, t, c| {
        let on = go(t, 0.5, 0.56) * (1.0 - go(t, 3.4, 4.2));
        s.ink(BLACK, on);
        let x0 = 0.3 * c.inn;
        for (k, a) in [12.0, 63.0, 128.0, 171.0, 214.0, 262.0, 318.0f32].into_iter().enumerate() {
            let k = k as f32;
            let (d, e) = (dir(a), dir(a + 26.0 * (dice(k) - 0.5) * 2.0));
            let l = 0.42 + 0.3 * dice(k + 3.0);
            let m = (x0 + l * d.0, -0.06 + l * d.1);
            s.line((x0, -0.06), m, 0.035).line(m, (m.0 + 1.4 * e.0, m.1 + 1.1 * e.1), 0.028);
        }
        s.ink(WHITE, 0.6 * win(t, 0.5, 0.66, 0.04)).dot(x0, -0.06, 0.4);
        s.hits(c, t, 0.52, 1.2);
        s.both(|p, _| p.pill((0.0, 0.0), 0.56, 0.72));
        s.look(0.03 * osc(t, 11.0) * win(t, 0.5, 1.2, 0.1), 0.0);
        s.pose.lid = [0.24 * on; 2];
    }),
    s("icebound", "đóng băng", "cold shocked bad", 5.2, |s, t, c| {
        let k = go(t, 0.4, 1.5) * (1.0 - go(t, 3.7, 3.76));
        let blue = [0, 1, 2].map(|n| mix(1.0, [0.62, 0.88, 1.0][n], k));
        s.tint(blue);
        s.both(|p, _| p.pill((0.0, 0.0), 0.5, 0.64));
        s.step(0.07 * osc(t, 14.0) * (win(t, 0.1, 1.3, 0.2) + win(t, 3.1, 3.7, 0.3)));
        s.ink([0.62, 0.88, 1.0], 0.34 * k).slab(0.0, 0.0, c.a + 0.86, 1.0, 0.24, 0.0);
        s.ink(WHITE, 0.95 * k);
        for (x, y, z) in [(-1.0, -0.74, 0.44), (1.0, 0.72, 0.4), (0.1, 0.8, 0.3), (0.84, -0.8, 0.3f32)] {
            s.cell(26, x * (c.a + 0.44), y, z * k.max(0.01), 20.0 * x);
        }
        s.line((-c.a - 0.4, 0.4), (-c.a - 0.1, 0.7), 0.035).line((c.a + 0.1, -0.7), (c.a + 0.4, -0.4), 0.035);
        // and out of it
        let u = (t - 3.72) / 0.9;
        if (0.0..1.0).contains(&u) {
            s.ink([0.62, 0.88, 1.0], 1.0 - u);
            for n in 0..9 {
                let d = dir(40.0 * n as f32 + 8.0);
                let r = 0.5 + 1.9 * go(u, 0.0, 0.9);
                s.slab(d.0 * r, d.1 * r * 0.8 + 0.5 * u * u, 0.13, 0.09, 0.02, 90.0 * u * n as f32);
            }
        }
        s.hits(c, t, 3.72, 1.0);
    }),
    s("zipped", "kéo khoá", "wait bad sleepy silly", 5.0, |s, t, c| {
        let k = go(t, 0.4, 1.7) - go(t, 3.0, 4.2);
        let w = c.a + 0.86;
        let x = mix(-w, w, k);
        // what lies behind the slider is shut
        s.both(|p, q| {
            let shut = go(x - q * c.a, -0.3, 0.42);
            p.pill((0.0, 0.0), 0.5, mix(0.69, 0.09, shut).max(0.09));
            p.thick(mix(1.0, 0.6, shut));
        });
        s.ink(GREY, 1.0);
        for n in 0..13 {
            let v = mix(-w, w, n as f32 / 12.0);
            if v < x {
                s.slab(v, if n % 2 == 0 { -0.07 } else { 0.07 }, 0.045, 0.1, 0.02, 0.0);
            }
        }
        s.ink(GOLD, win(t, 0.2, 4.4, 0.15)).slab(x, 0.0, 0.13, 0.17, 0.05, 0.0).line((x, 0.1), (x + 0.05 * osc(t, 2.0), 0.46), 0.06);
    }),
    s("feverish", "sốt hầm hập", "bad hot sad embarrassed", 5.0, |s, t, c| {
        let k = go(t, 0.4, 2.8) * (1.0 - go(t, 4.0, 4.8));
        s.tint([1.0, mix(1.0, 0.5, k), mix(1.0, 0.42, k)]);
        s.pose.lid = [0.5 * k; 2];
        s.watch(-0.14 * c.inn, 0.0, 0.88);
        s.look(0.05 * osc(t, 0.7) * k, 0.06 * k);
        let x = c.inn * (c.a + 0.72);
        s.ink(WHITE, 0.95).line((x, -0.7), (x, 0.42), 0.15).dot(x, 0.6, 0.25);
        s.ink(RED, 1.0).dot(x, 0.6, 0.17).line((x, 0.56), (x, mix(0.34, -0.64, k)), 0.07);
        for n in 0..3 {
            let u = (t * 0.7 + n as f32 / 3.0) % 1.0;
            s.ink(GREY, 0.6 * k * win(u, 0.0, 1.0, 0.3)).dot((n as f32 - 1.0) * 0.6 + 0.08 * (u * 7.0).sin(), -0.8 - 0.6 * u, 0.09 + 0.05 * u);
        }
    }).go(Sigh, 0.5),
    s("magnifying", "soi lúp", "thinking work new confident", 5.0, |s, t, c| {
        let x = (c.a + 0.1) * (go(t, 0.3, 0.9) * -1.0 + 2.0 * go(t, 1.9, 2.8) - go(t, 3.9, 4.6));
        let on = win(t, 0.15, 4.7, 0.25);
        s.both(|p, q| {
            let near = 1.0 - ((x - q * c.a).abs() / 0.8).min(1.0);
            let k = 1.0 + 0.46 * near * on;
            p.pill((0.0, 0.0), 0.42 * k, 0.5 * k);
        });
        s.ink(SKY, 0.22 * on).dot(x, 0.0, 0.78);
        s.ink(GREY, on).frame(x, 0.0, 0.84, 0.84, 0.84, 0.1).line((x + 0.62, 0.62), (x + 1.1, 1.1), 0.12);
        s.ink(WHITE, 0.7 * on).line((x - 0.52, -0.24), (x - 0.3, -0.5), 0.04);
    }),
    s("hypnotic", "quả lắc", "sleepy confused silly relaxed", 6.0, |s, t, _| {
        let a = 34.0 * osc(t, 0.5) * win(t, 0.1, 5.8, 0.5);
        let d = dir(90.0 - a);
        let (x, y) = (1.7 * d.0, -1.5 + 1.7 * d.1 + 0.5);
        s.look(0.26 * osc(t - 0.06, 0.5) * win(t, 0.1, 5.8, 0.5), 0.0);
        s.pose.lid = [0.7 * go(t, 0.8, 5.0); 2];
        s.watch(0.0, -0.34, 0.76);
        let on = win(t, 0.1, 5.8, 0.25);
        s.ink(GOLD, on).line((0.0, -1.5), (x, y - 0.26), 0.022).dot(x, y, 0.27).ink(WHITE, on).dot(x, y, 0.19);
        s.ink(BLACK, on).line((x, y), (x, y - 0.11), 0.024).line((x, y), (x + 0.08, y), 0.024);
    }),
    s("tictactoe", "cờ ca rô", "game thinking play wait", 6.0, |s, t, c| {
        let on = win(t, 0.05, 5.7, 0.2);
        s.bare();
        let u = 0.62;
        s.ink(GREY, on);
        for v in [-0.5, 0.5] {
            let k = go(t, 0.1, 0.5);
            s.line((v * u, -0.92 * k), (v * u, 0.92 * k), 0.035).line((-0.92 * k, v * u), (0.92 * k, v * u), 0.035);
        }
        const X: [(f32, f32); 3] = [(0.0, 0.0), (-1.0, -1.0), (1.0, 1.0)];
        const O: [(f32, f32); 2] = [(1.0, -1.0), (-1.0, 1.0)];
        for k in 0..3 {
            let g = go(t, 0.7 + 1.3 * k as f32, 0.9 + 1.3 * k as f32) * on;
            let (x, y) = (X[k].0 * u, X[k].1 * u);
            s.ink(SKY, g).line((x - 0.16 * g, y - 0.16 * g), (x + 0.16 * g, y + 0.16 * g), 0.06).line((x + 0.16 * g, y - 0.16 * g), (x - 0.16 * g, y + 0.16 * g), 0.06);
            if k < 2 {
                let g = go(t, 1.35 + 1.3 * k as f32, 1.55 + 1.3 * k as f32) * on;
                s.ink(PINK, g).frame(O[k].0 * u, O[k].1 * u, 0.22 * g, 0.22 * g, 0.22, 0.1);
            }
        }
        let l = 1.0 * go(t, 3.9, 4.2);
        s.ink(GOLD, l * on).line((-l, -l), (l, l), 0.065);
        s.hits(c, t, 4.2, 0.4);
    }),
    s("clawed", "cào", "angry play cool bad", 4.0, |s, t, c| {
        s.both(cross);
        for (at, way) in [(0.5, 1.0), (1.6, -1.0f32)] {
            let u = t - at;
            s.ink(RED, win(u, 0.0, 0.95, 0.05) * (1.0 - go(u, 0.4, 0.95)));
            for k in 0..3 {
                let x = 0.52 * (k as f32 - 1.0);
                let l = go(u, 0.02 * k as f32, 0.14 + 0.02 * k as f32);
                let (a, b) = ((x + 0.5 * way, -1.0), (x - 0.5 * way, 1.0));
                s.line(a, (mix(a.0, b.0, l), mix(a.1, b.1, l)), 0.075);
            }
            s.hits(c, u, 0.06, 0.8);
            s.step(0.24 * way * win(u, 0.0, 0.4, 0.1));
            s.pose.tilt += 6.0 * way * win(u, 0.0, 0.5, 0.1);
        }
    }),
    s("kiting", "thả diều", "relaxed happy play morning", 5.6, |s, t, c| {
        let on = win(t, 0.1, 5.3, 0.4);
        let (x, y) = (0.5 * osc(t, 0.23) * c.a, -0.92 + 0.2 * osc(t, 0.41));
        let a = 24.0 * osc(t, 0.31);
        s.watch(0.16 * x, 0.42, 0.66);
        s.look(0.0, 0.1 * (y + 0.9));
        let d = dir(a);
        let at = |u: f32, v: f32| (x + u * d.0 - v * d.1, y + u * d.1 + v * d.0);
        s.ink(GREY, 0.8 * on).path(&[at(0.0, 0.36), (x * 0.6 + 0.3 * c.inn, 0.1), (0.7 * c.inn, 1.5)], 0.02);
        s.ink(RED, on).path(&[at(0.0, -0.42), at(0.28, -0.06), at(0.0, 0.4), at(-0.28, -0.06), at(0.0, -0.42)], 0.05).line(at(0.0, -0.2), at(0.0, 0.14), 0.15);
        s.ink(GOLD, on);
        for k in 1..4 {
            let f = k as f32;
            let p = at(0.08 * (t * 5.0 - f).sin(), 0.42 + 0.16 * f);
            s.dot(p.0, p.1, 0.055);
        }
    }),
];
