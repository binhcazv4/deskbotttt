//! Little shows in the eyes: games, machines, the weather, food. One round of
//! each, then the two drops again (scenes.rs says how they are drawn).
use crate::feel::{Go::*, Mark::*};
use crate::scenes::*;

const fn s(name: &'static str, vi: &'static str, fits: &'static str, secs: f32, draw: fn(&mut Sheet, f32, &Cue)) -> Scene {
    Scene::new(name, vi, fits, secs, draw)
}

/// the pips of a die, `u` as wide as it is
fn pips(s: &mut Sheet, n: i32, x: f32, y: f32, u: f32, turn: f32) {
    let d = dir(turn);
    let mut at = |a: f32, b: f32| {
        let (a, b) = (a * u, b * u);
        s.dot(x + a * d.0 - b * d.1, y + a * d.1 + b * d.0, 0.2 * u);
    };
    if n % 2 == 1 {
        at(0.0, 0.0);
    }
    if n > 1 {
        at(-0.5, -0.5);
        at(0.5, 0.5);
    }
    if n > 3 {
        at(0.5, -0.5);
        at(-0.5, 0.5);
    }
    if n == 6 {
        at(-0.5, 0.0);
        at(0.5, 0.0);
    }
}
/// rays from one place: they fly out and fade
fn burst(s: &mut Sheet, x: f32, y: f32, u: f32, r: f32, n: usize, c: Rgb) {
    if !(0.0..1.0).contains(&u) {
        return;
    }
    let (from, to) = (r * go(u, 0.12, 1.0), r * go(u, 0.0, 0.55));
    s.ink(c, 1.0 - go(u, 0.6, 1.0));
    for k in 0..n {
        let d = dir(360.0 * k as f32 / n as f32 + 14.0);
        s.line((x + from * d.0, y + from * d.1 + 0.2 * u * u), (x + to * d.0, y + to * d.1 + 0.2 * u * u), 0.07 * (1.0 - 0.5 * u));
    }
}
/// the eyes become content ones, at this height, `k` of the way
fn arches(s: &mut Sheet, y: f32, k: f32) {
    s.into(k, |p, _| {
        p.arc((0.0, 0.2), 0.46, 0.48, 192.0, 348.0, 8, T);
        p.shift(0.0, y);
    });
}

pub static ALL: [Scene; 107] = [
    // ---- machines
    s("loading", "xoay xoay chờ", "wait thinking confused", 4.4, |s, t, _| {
        s.both(|p, _| {
            for k in 0..8 {
                let d = dir(45.0 * k as f32);
                let lag = (t * 1.15 - k as f32 / 8.0).rem_euclid(1.0);
                p.dot((0.48 * d.0, 0.48 * d.1), 0.06 + 0.12 * (1.0 - lag).powi(2) * go(lag, 0.0, 0.1));
            }
            p.flow = 0.02;
        });
    }),
    s("hourglass", "đồng hồ cát", "wait thinking sleepy", 4.6, |s, t, c| {
        let (u, turn) = (go(t, 0.3, 3.5), 180.0 * go(t, 3.7, 4.4));
        s.both(|p, _| {
            p.path(&[(-0.4, -0.6), (0.4, -0.6), (-0.4, 0.6), (0.4, 0.6), (-0.4, -0.6)], 0.075);
            p.turn(turn);
            p.flow = 0.02;
        });
        if turn == 0.0 {
            s.ink(GOLD, 1.0);
            for q in [-c.a, c.a] {
                s.oval(q, -0.4 + 0.12 * u, 0.24 * (1.0 - u), 0.11 * (1.0 - u), 0.0).oval(q, 0.5 - 0.1 * u, 0.26 * u, 0.12 * u, 0.0);
                if u > 0.02 && u < 0.97 {
                    s.line((q, -0.2), (q, 0.44), 0.035);
                }
            }
        }
    }),
    s("clockwatch", "canh giờ", "wait bad thinking", 4.4, |s, t, _| {
        let a = 1080.0 * go(t, 0.2, 2.6);
        let shake = 0.05 * osc(t, 13.0) * win(t, 2.8, 3.7, 0.1);
        s.both(|p, _| {
            for k in 0..4 {
                let d = dir(90.0 * k as f32);
                p.dot((0.58 * d.0, 0.58 * d.1), 0.075);
            }
            let (m, h) = (dir(a - 90.0), dir(a / 12.0 + 30.0));
            p.line((0.0, 0.0), (0.44 * m.0, 0.44 * m.1), 0.075);
            p.line((0.0, 0.0), (0.27 * h.0, 0.27 * h.1), 0.1);
            p.shift(shake, 0.0);
            p.flow = 0.02;
        });
    }),
    s("countdown", "đếm ngược", "surprised new wait party", 4.4, |s, t, c| {
        let k = (t / 0.8) as u8;
        if k < 3 {
            let u = t % 0.8;
            let z = 1.5 * (1.0 + 0.4 * (-9.0 * u).exp()) * (1.0 - 0.9 * go(u, 0.68, 0.8));
            s.bare();
            s.ink(WHITE, 1.0).cell(DIGIT + 3 - k, -c.a, 0.0, z, 0.0).cell(DIGIT + 3 - k, c.a, 0.0, z, 0.0);
        } else {
            let u = (t - 2.4) / 1.1;
            s.kicks(c, t, 2.42, 1.0);
            s.watch(0.0, 0.0, go(u, 0.0, 0.3) * (1.0 + 0.3 * ring(u, 1.6, 4.0)));
            burst(s, -c.a, 0.0, u, 1.3, 9, GOLD);
            burst(s, c.a, 0.0, u, 1.3, 9, PINK);
        }
    }),
    s("jackpot", "quay hũ", "money surprised happy game ok", 5.0, |s, t, c| {
        s.bare();
        let win_ = t > 2.7;
        s.ink(if win_ { GOLD } else { WHITE }, 1.0);
        for (k, stop) in [(0, 1.3), (1, 1.95), (2, 2.6f32)] {
            let x = (k as f32 - 1.0) * c.a * 1.12;
            // (it runs out slowly, and ends on a seven)
            let left = (stop - t).max(0.0);
            let v = left * (3.0 + 4.0 * left);
            let (n, f) = (v.floor(), v.fract());
            for (d, y) in [(n, -f), (n + 1.0, 1.0 - f)] {
                let far = 1.0 - (y.abs() * 1.05).min(1.0).powi(2);
                s.cell(DIGIT + ((7.0 + 3.0 * d) as i32).rem_euclid(10) as u8, x, y * 1.05, 1.15 * far, 0.0);
            }
        }
        if win_ {
            let u = t - 2.7;
            s.pose.tilt = 3.0 * osc(u, 3.0) * (1.0 - go(u, 1.2, 1.8));
            s.ink(GOLD, 1.0 - go(u, 1.6, 2.1));
            for k in 0..9 {
                let f = k as f32;
                let v = u * 1.1 - 0.08 * f;
                s.dot(2.4 * dice(f + 1.0) * if k % 2 == 0 { 1.0 } else { -1.0 }, -1.5 + 2.6 * v.max(0.0) * v.max(0.0), 0.13);
            }
        }
        s.kicks(c, t, 2.7, 0.8);
    }),
    s("dicing", "đổ xúc xắc", "game thinking play silly", 4.6, |s, t, c| {
        s.bare();
        let left = (1.7 - t).max(0.0);
        for (k, q) in [(0.0, -c.a), (1.0, c.a)] {
            let y = 0.12 - 0.9 * hop((t * 1.18 + 0.12 * k) % 1.0) * go(left, 0.0, 0.5);
            let a = 420.0 * left * left * if k > 0.0 { -1.0 } else { 1.0 };
            let n = if left > 0.0 { 1 + (dice((left * 7.0).floor() + 9.0 * k) * 5.99) as i32 } else { 6 - k as i32 };
            s.ink(WHITE, 1.0).slab(q, y, 0.6, 0.6, 0.16, a).ink(BLACK, 1.0);
            pips(s, n, q, y, 0.6, a);
        }
        s.kicks(c, t, 1.7, 0.7);
    }),
    s("radar", "quét radar", "thinking wait new", 4.8, |s, t, c| {
        s.tint(GREEN);
        let a = t * 200.0;
        s.both(|p, _| {
            for k in 0..4 {
                let d = dir(a - 13.0 * k as f32);
                p.line((0.0, 0.0), (0.62 * d.0, 0.62 * d.1), 0.085 - 0.018 * k as f32);
            }
            p.dot((0.0, 0.0), 0.11);
        });
        // what it finds lights up as the hand goes over it
        for (k, (x, y)) in [(-c.a + 0.3, -0.34), (c.a - 0.24, 0.4), (c.a + 0.34, -0.22f32)].into_iter().enumerate() {
            let q = if k == 0 { -c.a } else { c.a };
            let at = y.atan2(x - q).to_degrees();
            let ago = (a - at).rem_euclid(360.0) / 200.0;
            s.ink(GREEN, (1.0 - ago / 1.4).max(0.0) * go(t, 0.8 + k as f32 * 0.8, 1.0 + k as f32 * 0.8)).dot(x, y, 0.1);
        }
    }),
    s("compass", "la bàn", "confused thinking wait", 4.4, |s, t, c| {
        let to = if c.inn > 0.0 { -30.0 } else { 210.0 };
        let a = to + 230.0 * ring(t, 0.62, 0.95);
        for (n, q) in [(0, -c.a), (1, c.a)] {
            let d = dir(a);
            s.eye[n].line((0.0, 0.0), (-0.58 * d.0, -0.58 * d.1), 0.12);
            s.ink(RED, 1.0).line((q, 0.0), (q + 0.58 * d.0, 0.58 * d.1), 0.12);
            s.ink(BLACK, 1.0).dot(q, 0.0, 0.055);
        }
    }),
    s("lockon", "khoá mục tiêu", "angry confident thinking new", 4.2, |s, t, c| {
        let k = 1.0 - go(t, 0.4, 1.7);
        let hit = t > 1.8;
        let (w, h) = (c.a + 0.62 + 0.7 * k, 0.72 + 0.6 * k);
        s.look(0.5 * osc(t, 1.1) * k, 0.0);
        s.both(|p, _| p.pill((0.0, 0.0), 0.5, mix(0.69, 0.2, go(t, 1.7, 1.9))));
        let on = if hit { 0.45 + 0.55 * (osc(t, 4.0) * 3.0).clamp(0.0, 1.0) } else { 1.0 };
        s.ink(if hit { RED } else { WHITE }, on);
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)] {
            s.line((x * w, y * h), (x * (w - 0.34), y * h), 0.065).line((x * w, y * h), (x * w, y * (h - 0.34)), 0.065);
        }
        s.hits(c, t, 1.8, 0.4);
    }),
    s("snapshot", "chụp hình", "happy ok new winking party", 4.0, |s, t, c| {
        let shut = win(t, 1.3, 1.46, 0.06);
        s.both(|p, _| p.pill((0.0, 0.0), 0.5, mix(0.69, 0.06, shut).max(0.06)));
        arches(s, -0.05 * osc(t, 1.4) * go(t, 1.8, 2.2), go(t, 1.5, 1.8));
        s.ink(WHITE, 0.9 * (1.0 - go(t, 1.2, 1.3)));
        let (w, h) = (c.a + 0.95, 1.06);
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)] {
            s.line((x * w, y * h), (x * (w - 0.28), y * h), 0.05).line((x * w, y * h), (x * w, y * (h - 0.28)), 0.05);
        }
        s.ink(RED, win(t % 0.8, 0.0, 0.45, 0.08) * (1.0 - go(t, 1.2, 1.3))).dot(-w + 0.3, -h + 0.3, 0.1);
        s.ink(WHITE, win(t, 1.38, 1.9, 0.07) * (1.0 - go(t, 1.5, 1.9))).slab(0.0, 0.0, 4.0, 3.0, 0.1, 0.0);
    }),
    s("tvoff", "tắt tivi", "sleepy bad wait night", 4.6, |s, t, c| {
        // into a line, into a point, nothing; and on again
        let k = if t < 2.4 { go(t, 0.2, 0.42) } else { 1.0 - go(t, 2.75, 3.0) };
        let far = if t < 2.4 { go(t, 0.5, 0.8) } else { 1.0 - go(t, 2.45, 2.7) };
        s.both(|p, q| {
            let w = mix(0.5, 0.62, k) * (1.0 - far) + 0.09 * far;
            let h = mix(0.69, 0.07, k);
            p.pill((-q * c.a * far, 0.0), w.max(h.min(0.09)), h.min(mix(0.69, 0.09, far)));
            p.thick(1.0 - win(t, 0.86, 2.4, 0.08));
        });
        s.ink(WHITE, win(t, 3.0, 3.5, 0.08) * 0.35 * (0.5 + 0.5 * osc(t, 11.0)));
        s.slab(0.0, 0.0, c.a + 0.7, 0.05, 0.05, 0.0).slab(0.0, 0.5, c.a + 0.5, 0.04, 0.04, 0.0);
    }),
    s("staticky", "nhiễu sóng", "confused shocked bad silly", 3.6, |s, t, _| {
        let f = (t * 15.0).floor();
        let k = win(t, 0.2, 3.2, 0.2);
        s.both(|p, q| {
            for n in 0..7 {
                let y = -0.6 + 0.2 * n as f32;
                let j = (dice(f * 7.0 + n as f32 + q) - 0.5) * 0.7 * k;
                let w = (0.25 - y * y * 0.4).max(0.0).sqrt() * (1.0 - 0.5 * k * dice(f + n as f32 * 3.0));
                p.line((-w + j, y), (w + j, y), 0.075);
            }
            p.flow = 0.02;
        });
    }),
    s("digitfall", "mưa số", "thinking work cool night", 5.0, |s, t, c| {
        // numbers come down like leaves
        s.look(0.0, -0.1 + 0.1 * osc(t, 0.4));
        let on = win(t, 0.1, 4.8, 0.4);
        for k in 0..10 {
            let f = k as f32;
            let u = (t * (0.2 + 0.16 * dice(f + 3.0)) + dice(f)) % 1.0;
            let x = (2.0 * dice(f + 11.0) - 1.0) * (c.a + 0.8) + 0.18 * osc(t + f, 0.5);
            s.ink([SKY, PINK, GOLD, PURPLE, MINT][k % 5], on * 0.9 * win(u, 0.0, 1.0, 0.1)).cell(DIGIT + k as u8, x, -1.6 + 3.2 * u, 0.52, 40.0 * osc(t + 0.3 * f, 0.45));
        }
    }).wide(),
    s("binary", "nhị phân", "thinking work silly cool", 4.0, |s, t, c| {
        s.bare();
        s.ink(MINT, 1.0);
        for (k, q) in [(0.0, -c.a), (5.0, c.a)] {
            let f = (t * 3.2 + 0.1 * k).floor();
            let u = (t * 3.2 + 0.1 * k).fract();
            s.cell(DIGIT + (dice(f + k) * 1.99) as u8, q, 0.0, 1.45 * (1.0 - 0.7 * (1.0 - go(u, 0.0, 0.25))), 0.0);
        }
    }),
    s("composing", "đang gõ", "wait thinking neutral", 4.2, |s, t, c| {
        let y = |k: f32| -0.42 * hop(((t * 1.1 - 0.16 * k) % 1.0) / 0.5) * go(t, 0.3, 0.6);
        s.eye[0].dot((0.0, y(0.0)), 0.27);
        s.eye[1].dot((0.0, y(2.0)), 0.27);
        s.ink(WHITE, win(t, 0.1, 4.0, 0.2)).dot(0.0, y(1.0), 0.27);
        let _ = c;
    }),
    s("almostdone", "kẹt 99%", "wait bad work funny", 5.6, |s, t, c| {
        let w = c.a + 0.5;
        let u = 0.88 * go(t, 0.3, 1.1) + 0.1 * go(t, 1.4, 2.1);
        let bored = go(t, 2.6, 3.2);
        s.watch(0.12 * osc(t, 0.4) * bored, -0.34, 0.66);
        s.pose.lid = [0.5 * bored; 2];
        s.ink(WHITE, 1.0).frame(0.0, 0.74, w, 0.24, 0.22, 0.07);
        s.ink(if t > 4.6 { RED } else { MINT }, 1.0).line((-w + 0.24, 0.74), (-w + 0.24 + (2.0 * w - 0.48) * u * (1.0 - go(t, 4.8, 5.2)), 0.74), 0.13);
        s.look(0.05 * osc(t, 9.0) * win(t, 4.6, 5.3, 0.1), 0.0);
    }),
    s("charged", "sạc đầy", "ok happy work", 4.4, |s, t, c| {
        s.bare();
        let n = ((t - 0.3) / 0.6).clamp(0.0, 3.0);
        s.ink(WHITE, 1.0);
        for q in [-c.a, c.a] {
            s.frame(q, 0.08, 0.44, 0.62, 0.14, 0.1).slab(q, -0.62, 0.18, 0.07, 0.04, 0.0);
        }
        s.ink(GREEN, 1.0);
        for q in [-c.a, c.a] {
            for k in 0..3 {
                let u = go(n - k as f32, 0.0, 0.6);
                s.slab(q, 0.46 - 0.38 * k as f32, 0.27 * u, 0.14 * u, 0.05, 0.0);
            }
        }
        let k = 1.0 + 0.1 * ring(t - 2.1, 2.4, 5.0);
        s.pose.bs = 1.0 + 0.3 * (k - 1.0);
    }),
    s("drained", "cạn pin", "sleepy bad sad", 4.4, |s, t, c| {
        s.bare();
        let on = win(t % 1.1, 0.0, 0.62, 0.1);
        s.ink(GREY, 1.0 - 0.6 * go(t, 3.2, 4.1));
        for q in [-c.a, c.a] {
            s.frame(q, 0.08, 0.44, 0.62, 0.14, 0.1).slab(q, -0.62, 0.18, 0.07, 0.04, 0.0);
        }
        s.ink(RED, on);
        for q in [-c.a, c.a] {
            s.slab(q, 0.46, 0.27, 0.14, 0.05, 0.0);
        }
        s.look(0.0, 0.18 * go(t, 0.4, 3.4));
    }).go(Sigh, 0.6),
    s("signal", "dò sóng", "wait confused bad", 4.2, |s, t, _| {
        let k = (t * 2.6) % 4.0;
        s.both(|p, _| {
            p.dot((0.0, 0.48), 0.12);
            for n in 0..3 {
                let r = 0.3 + 0.27 * n as f32;
                p.arc((0.0, 0.48), r, r, 225.0, 315.0, 3, 0.085 * go(k, n as f32, n as f32 + 0.4) * (1.0 - go(k, 3.6, 4.0)));
            }
            p.flow = 0.02;
        });
    }),
    s("gearing", "bánh răng", "thinking work wait", 4.6, |s, t, _| {
        let a = t * 70.0;
        s.both(|p, q| {
            p.dot((0.0, 0.0), 0.4);
            for k in 0..7 {
                let d = dir(-q * a + 360.0 / 7.0 * k as f32);
                p.line((0.3 * d.0, 0.3 * d.1), (0.6 * d.0, 0.6 * d.1), 0.105);
            }
            p.flow = 0.05;
        });
        s.ink(BLACK, 1.0);
        let c_ = c_of(s);
        s.dot(-c_, 0.0, 0.14).dot(c_, 0.0, 0.14);
    }),
    s("metronome", "gõ nhịp", "music wait bored", 4.0, |s, t, c| {
        let a = 32.0 * osc(t, 0.75);
        let d = dir(a - 90.0);
        s.ink(GREY, 1.0).line((0.0, 0.95), (1.7 * d.0, 0.95 + 1.7 * d.1), 0.06);
        s.ink(GOLD, 1.0).dot(1.15 * d.0, 0.95 + 1.15 * d.1, 0.17);
        s.look(0.2 * a / 32.0, 0.0);
        s.pose.tilt = 0.1 * a;
        s.watch(0.0, 0.0, mix(0.8, 0.9, c.big));
    }),
    s("morse", "mã Morse", "night work bad confused", 5.2, |s, t, _| {
        // S O S
        const AT: [(f32, f32); 9] = [(0.2, 0.12), (0.5, 0.12), (0.8, 0.12), (1.3, 0.36), (1.85, 0.36), (2.4, 0.36), (3.1, 0.12), (3.4, 0.12), (3.7, 0.12)];
        let on = AT.iter().map(|(a, l)| win(t, *a, a + l + 0.08, 0.05)).fold(0.0f32, f32::max);
        let long = AT.iter().any(|(a, l)| *l > 0.2 && t > a - 0.1 && t < a + l + 0.1);
        s.both(|p, _| {
            let (w, h) = if long { (0.6, 0.2) } else { (0.26, 0.26) };
            p.pill((0.0, 0.0), mix(0.4, w, on), mix(0.045, h, on));
        });
    }),
    s("facescan", "quét mặt", "new ok thinking", 4.4, |s, t, c| {
        let (w, h) = (c.a + 0.8, 1.02);
        let ok = t > 2.6;
        s.ink(if ok { GREEN } else { WHITE }, 1.0);
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)] {
            s.path(&[(x * (w - 0.36), y * h), (x * (w - 0.1), y * h), (x * w, y * (h - 0.1)), (x * w, y * (h - 0.36))], 0.06);
        }
        s.ink(SKY, win(t, 0.3, 2.5, 0.2)).line((-w + 0.2, 0.8 * osc(t, 0.7)), (w - 0.2, 0.8 * osc(t, 0.7)), 0.045);
        if ok {
            let (a, b) = (go(t, 2.6, 2.75), go(t, 2.75, 2.95));
            s.tint(GREEN);
            s.into(go(t, 2.6, 2.72), |p, _| {
                p.line((-0.4, 0.0), (mix(-0.4, -0.1, a), 0.32 * a), 0.13);
                p.line((-0.1, 0.32), (mix(-0.1, 0.46, b), mix(0.32, -0.36, b)), 0.13 * go(t, 2.7, 2.8));
            });
        }
    }),
    s("password", "gõ mật khẩu", "confused new thinking work", 5.0, |s, t, c| {
        s.bare();
        let w = 0.44;
        let second = t > 2.6;
        let u = if second { t - 2.6 } else { t };
        let bad = !second && t > 1.7;
        s.ink(if bad { RED } else if second && u > 1.4 { GREEN } else { WHITE }, 1.0);
        for k in 0..6 {
            let on = go(u, 0.1 + 0.2 * k as f32, 0.22 + 0.2 * k as f32) * if bad { 1.0 - go(t, 2.3, 2.55) } else { 1.0 };
            s.dot((k as f32 - 2.5) * w, 0.0, 0.17 * on);
        }
        if bad {
            s.move_all(0.16 * osc(t, 5.0) * (1.0 - go(t, 2.0, 2.4)), 0.0);
        }
        let _ = c;
    }),
    // ---- games
    s("pingpong", "đánh bóng bàn", "sport game play wait", 6.3, |s, t, c| {
        // over the net, once on the table, and back
        let beat = 0.9;
        let k = (t / beat).floor();
        let u = t / beat - k;
        let way = if k as i32 % 2 == 0 { 1.0 } else { -1.0 };
        let far = c.a - 0.36;
        let y = if u < 0.72 { mix(0.1, 0.72, u / 0.72) - 1.05 * hop(u / 0.72) } else { mix(0.72, 0.1, (u - 0.72) / 0.28) - 0.12 * hop((u - 0.72) / 0.28) };
        for (n, q) in [(0, -1.0), (1, 1.0f32)] {
            // whoever has it swings
            let swing = if way * q < 0.0 { 1.0 - go(u, 0.0, 0.3) } else { go(u, 0.86, 1.0) };
            s.eye[n].pill((0.0, 0.0), 0.36, 0.52);
            s.eye[n].turn(-q * 20.0 * swing);
            s.eye[n].shift(-q * 0.16 * swing + q * 0.1, -0.12);
        }
        s.ink(SKY, 1.0).line((-c.a - 0.7, 0.92), (c.a + 0.7, 0.92), 0.06).ink(WHITE, 0.8).line((0.0, 0.9), (0.0, 0.56), 0.03);
        s.ink(ORANGE, win(t, 0.05, 6.1, 0.15)).dot(way * mix(-far, far, u), y, 0.12);
    }),
    s("clams", "trai đớp ngọc", "game play hungry delicious", 5.4, |s, t, c| {
        // each eye is a shell with an appetite, and it rains pearls
        s.bare();
        for (n, q) in [(0, -c.a), (1, c.a)] {
            let at = [[0.9, 2.9], [1.9, 3.9f32]][n];
            let mut open = 7.0 + 3.0 * osc(t, 0.7);
            for a in at {
                open += 40.0 * win(t, a - 0.8, a + 0.1, 0.12) + 12.0 * win(t, a + 0.2, a + 0.95, 0.1) * (0.5 + 0.5 * osc(t, 3.6));
                let u = ((t - a + 0.8) / 0.8).clamp(0.0, 1.0);
                if u > 0.0 && t < a + 0.12 {
                    s.ink(CREAM, 1.0).dot(q, mix(-1.7, 0.12, u * u), 0.17);
                }
            }
            // (its hinge is on the outer side)
            let out = if n == 0 { -1.0 } else { 1.0 };
            let (hx, y) = (q + out * 0.52, 0.12);
            for half in [-1.0, 1.0f32] {
                let d = dir(-out * half * open);
                let at = |x: f32, v: f32| (hx + (x - hx) * d.0 - v * d.1, y + (x - hx) * d.1 + v * d.0);
                s.ink(if n == 0 { MINT } else { PURPLE }, 1.0);
                for k in 0..4 {
                    let v = (k as f32 + 0.35) / 4.1;
                    let w = 0.54 * (1.0 - v * v).sqrt();
                    s.line(at(q - w, half * 0.5 * v), at(q + w, half * 0.5 * v), 0.085);
                }
                s.flow(0.05);
                // its ridges
                s.ink(BLACK, 0.28);
                for r in [-0.5, 0.0, 0.5f32] {
                    s.line(at(q - out * 0.1, half * 0.1), at(q - out * 0.1 + 0.62 * r, half * (0.44 - 0.14 * r * r)), 0.025);
                }
            }
        }
        for a in [0.98, 1.98, 2.98, 3.98] {
            s.kicks(c, t, a, 0.3);
        }
    }),
    s("caterpillar", "sâu ăn lá", "hungry play morning bored", 6.0, |s, t, c| {
        // it comes by, and there is less and less of the leaf
        let w = c.a + 0.5;
        let on = go(t, 0.1, 2.6);
        let x = mix(-w - 0.9, w - 0.75, on);
        s.watch(0.18 * (x / w), -0.34 + 0.1 * win(t, 2.7, 4.4, 0.2), 0.74);
        let fat = 1.0 + 0.3 * go(t, 4.2, 4.8);
        let moves = win(t, 0.1, 2.6, 0.3);
        let bite = win(t, 2.7, 4.3, 0.1) * (0.5 + 0.5 * osc(t, 3.0));
        s.ink(GREEN, 1.0 - go(t, 4.2, 4.4)).cell(24, w - 0.22, 0.74, 1.0, -34.0);
        s.ink(BLACK, 1.0);
        for (k, p) in [(-0.34, 0.1), (-0.2, -0.06), (-0.04, 0.12), (0.12, -0.08)].into_iter().enumerate() {
            s.dot(w - 0.22 + p.0, 0.74 + p.1, 0.24 * go(t, 2.8 + 0.36 * k as f32, 2.9 + 0.36 * k as f32));
        }
        for odd in 0..2 {
            s.ink(if odd == 0 { MINT } else { GOLD }, 1.0);
            for k in 0..3 {
                let n = (k * 2 + odd + 1) as f32;
                s.dot(x - 0.2 * n * fat, 0.86 - 0.12 * moves * (0.5 + 0.5 * (t * 9.0 - n * 1.3).sin()), 0.15 * fat);
            }
        }
        let y = 0.76 - 0.06 * bite;
        s.ink(ORANGE, 1.0).dot(x, y, 0.19).line((x - 0.06, y - 0.14), (x - 0.14, y - 0.36), 0.025).line((x + 0.06, y - 0.14), (x + 0.12, y - 0.36), 0.025);
        s.ink(BLACK, 1.0).dot(x + 0.03, y - 0.03, 0.035).dot(x + 0.13, y - 0.03, 0.035);
    }).wide(),
    s("stacking", "xếp tháp", "game work play thinking", 5.6, |s, t, c| {
        // one on the other, and it gets shaky
        const N: [(f32, f32, Rgb); 4] = [(0.62, 0.3, SKY), (0.5, 1.1, ORANGE), (0.38, 1.9, PURPLE), (0.27, 2.7, GREEN)];
        s.look(0.0, 0.2 * (1.0 - go(t, 0.4, 3.2)) - 0.1);
        s.both(|p, q| {
            p.pill((0.0, 0.0), 0.34, 0.5);
            p.shift(q * 0.16, 0.0);
        });
        let on = 1.0 - go(t, 5.1, 5.5);
        let sway = 0.05 * osc(t, 0.7) * go(t, 1.2, 3.0) * (1.0 - go(t, 3.4, 3.8));
        for (k, (w, at, col)) in N.into_iter().enumerate() {
            let f = k as f32;
            let u = ((t - at) / 0.55).clamp(0.0, 1.0);
            s.ink(col, if t > at { on } else { 0.0 }).slab(sway * f, mix(-1.9, 1.06 - 0.36 * f, u * u), w, 0.17, 0.07, 90.0 * sway * f * 0.4);
            s.kicks(c, t, at + 0.55, 0.3);
        }
        s.ink(GOLD, on * go(t, 3.4, 3.6)).cell(STAR, 0.0, -0.42 - 0.12 * hop((t - 3.5) / 0.5), 0.62, 14.0 * osc(t, 0.8));
        s.into(win(t, 3.5, 5.4, 0.22), |p, q| {
            p.arc((0.0, 0.2), 0.4, 0.42, 192.0, 348.0, 8, 0.12);
            p.shift(q * 0.16, 0.0);
        });
    }).wide(),
    s("cradle", "lắc Newton", "thinking wait bored relaxed", 4.8, |s, t, c| {
        let a = 38.0 * (std::f32::consts::TAU * 0.62 * t).cos() * go(t, 0.1, 0.4);
        let l = 1.25;
        let r = 0.27;
        s.ink(GREY, 0.7);
        for (k, a) in [(0.0, a.min(0.0)), (1.0, 0.0), (2.0, 0.0), (3.0, a.max(0.0))] {
            let x0 = (k - 1.5) * 2.0 * r;
            let d = dir(90.0 - a);
            let p = (x0 + l * d.0, -0.86 + l * d.1);
            s.line((x0, -0.86), p, 0.028);
            match k as i32 {
                0 => s.eye[0].dot((p.0 + c.a, p.1), r),
                3 => s.eye[1].dot((p.0 - c.a, p.1), r),
                _ => {}
            }
        }
        s.line((-1.0, -0.88), (1.0, -0.88), 0.05);
        s.ink(WHITE, win(t, 0.05, 4.6, 0.2)).dot(-r, 0.39, r).dot(r, 0.39, r);
    }),
    s("juggling", "tung hứng", "game play happy silly party", 5.0, |s, t, c| {
        let w = c.a * 0.95;
        let at = |k: f32| {
            let u = (t * 0.95 + k / 3.0) % 1.0;
            if u < 0.62 {
                let v = u / 0.62;
                (mix(-w, w, v), 0.6 - 1.5 * hop(v))
            } else {
                let v = (u - 0.62) / 0.38;
                (mix(w, -w, v), 0.6 + 0.2 * hop(v))
            }
        };
        let (a, b, m) = (at(0.0), at(1.0), at(2.0));
        s.eye[0].dot((a.0 + c.a, a.1), 0.3);
        s.eye[1].dot((b.0 - c.a, b.1), 0.3);
        s.ink(ORANGE, win(t, 0.1, 4.8, 0.2)).dot(m.0, m.1, 0.3);
    }),
    s("shellgame", "tráo cốc", "game winking confused play", 4.6, |s, t, c| {
        // they change places, faster and faster: which is which?
        let mut a = 0.0;
        for (k, at) in [0.4, 0.95, 1.4, 1.75, 2.05, 2.3].into_iter().enumerate() {
            let l = [0.5, 0.42, 0.33, 0.28, 0.24, 0.3][k];
            a += 180.0 * go(t, at, at + l) * if k % 3 == 1 { -1.0 } else { 1.0 };
        }
        let d = dir(a);
        let (x, y) = (c.a * (1.0 - d.0), 0.62 * d.1);
        s.pose.d = [(x, -y), (-x, y)];
        s.shut(0.35);
        s.pose.tilt = 7.0 * ring(t - 2.9, 1.6, 2.6);
    }),
    s("jumprope", "nhảy dây", "game play happy sport", 4.8, |s, t, c| {
        let u = t * 1.35;
        let a = std::f32::consts::TAU * u;
        let on = go(t, 0.1, 0.4);
        let (y, front) = (1.25 * a.cos(), a.sin() > 0.0);
        s.up(0.75 * hop((u + 0.24).rem_euclid(1.0) / 0.5) * on);
        let w = c.a + 1.2;
        let rope: Vec<At> = (0..=10).map(|k| { let f = k as f32 / 5.0 - 1.0; (w * f, y * (1.0 - f * f) + 0.1) }).collect();
        s.ink(if front { ORANGE } else { [0.6, 0.34, 0.12] }, on).path(&rope, 0.06);
        s.both(|p, _| p.pill((0.0, 0.0), 0.44, 0.6));
        s.ink(BLACK, 0.0);
    }),
    s("rps", "oẳn tù tì", "game play thinking winking", 5.0, |s, t, c| {
        let k = t % 5.0;
        let y = 0.34 * hop((k % 0.6) / 0.6) * f32::from(u8::from(k < 1.8));
        let g = go(k, 1.8, 2.0);
        let won = go(k, 2.7, 3.1) * (1.0 - go(k, 4.5, 4.9));
        // a fist and scissors, the fist wins
        s.both(|p, _| p.pill((0.0, y), 0.44, 0.44));
        s.eye[0].scale(1.0 + 0.34 * won, 1.0 + 0.3 * won);
        let mut two = Pen::default();
        two.dot((0.0, 0.3), 0.32);
        for q in [-1.0, 1.0f32] {
            let w = 0.27 * (1.0 - 0.7 * won);
            two.line((q * 0.12, 0.2), (q * w, -0.6), 0.125);
        }
        two.turn(30.0 * won);
        two.shift(0.1 * won, 0.14 * won);
        let one = s.eye[1];
        s.eye[1] = two.from(&one, g);
        s.pose.d[0].0 += 0.5 * won * (1.0 - go(k, 3.5, 3.9));
        s.hits(c, k, 3.0, 0.5);
    }),
    s("dominoes", "đô mi nô", "game play wait", 4.8, |s, t, c| {
        let fall = |k: f32| 66.0 * go(t, 0.5 + 0.17 * k, 0.86 + 0.17 * k) * (1.0 - go(t, 3.0 + 0.1 * k, 3.4 + 0.1 * k));
        let w = c.a;
        let mut at = |k: usize, x: f32| {
            let d = dir(-90.0 + fall(k as f32));
            let (a, b) = ((x, 0.62), (x + 1.24 * d.0, 0.62 + 1.24 * d.1));
            match k {
                0 => s.eye[0].line((a.0 + w, a.1), (b.0 + w, b.1), 0.15),
                4 => s.eye[1].line((a.0 - w, a.1), (b.0 - w, b.1), 0.15),
                _ => {
                    s.ink(WHITE, win(t, 0.05, 4.6, 0.2)).line(a, b, 0.15);
                }
            }
        };
        for k in 0..5 {
            at(k, (k as f32 - 2.0) * w / 2.0 - 0.1);
        }
    }),
    s("ricochet", "nảy bốn góc", "wait bored play cool", 7.0, |s, t, c| {
        let (w, h) = (mix(0.42, 1.2, c.big), mix(0.9, 0.62, c.big));
        let (u, v) = (t * 0.31 + 0.25, t * 0.47 + 0.1);
        s.look(w * zig(u) * 1.0, h * zig(v));
        let n = ((u * 2.0 + 0.5).floor() + (v * 2.0 + 0.5).floor()) as usize;
        s.tint([WHITE, MINT, PINK, GOLD, SKY, PURPLE][n % 6]);
        s.both(|p, q| {
            p.pill((0.0, 0.0), 0.36, 0.5);
            p.shift(-q * (c.a - 0.55), 0.0);
        });
    }),
    s("hurdling", "chạy vượt rào", "sport game bad play", 5.6, |s, t, c| {
        let w = c.a + 1.0;
        s.ink(ORANGE, 0.8);
        for k in 0..5 {
            let x = ((k as f32 / 5.0 - t * 0.42).rem_euclid(1.0) * 2.6 - 1.3) * w;
            s.line((x, 1.0), (x + 0.36, 1.0), 0.035);
        }
        let mut jump = [0.0f32; 2];
        for k in 0..3 {
            let x = w + 0.4 - 1.75 * (t - 0.5 - 1.6 * k as f32);
            // the last one does not stay up
            let d = dir(if k == 2 { -78.0 * go(-c.a - x, -0.1, 0.35) } else { 0.0 });
            let at = |u: f32, v: f32| (x + u * d.0 - v * d.1, 0.92 + u * d.1 + v * d.0);
            s.ink(GREY, 1.0).line(at(-0.2, 0.0), at(-0.2, -0.44), 0.035).line(at(0.2, 0.0), at(0.2, -0.44), 0.035);
            s.ink(WHITE, 1.0).line(at(-0.24, -0.46), at(0.24, -0.46), 0.07).ink(RED, 1.0).line(at(-0.18, -0.46), at(-0.1, -0.46), 0.07).line(at(0.1, -0.46), at(0.18, -0.46), 0.07);
            for (n, q) in [(0, -c.a), (1, c.a)] {
                jump[n] = jump[n].max(hop(((q - x) + 0.75) / 1.5));
            }
        }
        let hurt = win(t, 5.0, 5.7, 0.1);
        for (n, j) in jump.into_iter().enumerate() {
            s.eye[n].pill((0.0, 0.0), 0.38, 0.5);
            s.eye[n].turn(9.0 - 16.0 * j + if n == 0 { 24.0 * hurt } else { 0.0 });
            s.eye[n].shift(0.0, 0.3 - 1.0 * j);
        }
    }),
    s("firehoop", "nhảy vòng lửa", "play cool confident party", 5.0, |s, t, c| {
        // one through the burning ring, the other rolls under it; and back
        let (u, v) = ((t - 0.8) / 1.0, (t - 2.9) / 1.0);
        let x = go(u, 0.0, 1.0) - go(v, 0.0, 1.0);
        let ys = [(-1.02 * hop(u), 0.62 * win(v, 0.0, 1.0, 0.3)), (-1.02 * hop(v), 0.62 * win(u, 0.0, 1.0, 0.3))];
        for (n, q) in [(0, 1.0), (1, -1.0f32)] {
            let (up, low) = ys[n];
            let near = 1.0 - 0.3 * hop(x);
            s.eye[n].pill((0.0, 0.0), 0.36 * near, 0.48 * near);
            // (nose first)
            s.eye[n].turn(q * 180.0 * (go(low, 0.0, 0.62) * x) + q * 40.0 * (win(u, 0.0, 1.0, 0.4) - win(v, 0.0, 1.0, 0.4)) * f32::from(u8::from(up < 0.0)));
            s.eye[n].shift(q * 2.0 * c.a * x, 0.34 + up + low);
        }
        let on = win(t, 0.1, 4.7, 0.25);
        s.ink(GREY, on).line((0.0, 0.5), (0.0, 1.3), 0.05).ink(ORANGE, on).arc(0.0, -0.18, 0.2, 0.66, 0.0, 360.0, 12, 0.06);
        for (k, col) in [(0, RED), (1, GOLD)] {
            s.ink(col, on);
            for n in 0..4 {
                let a = 360.0 * (n as f32 + 0.5 * k as f32) / 4.0 + 20.0;
                let d = dir(a);
                s.cell(19, 0.26 * d.0, -0.18 + 0.74 * d.1 - 0.06, 0.34 + 0.1 * osc(t + 0.17 * (n + 4 * k) as f32, 2.6), 0.0);
            }
        }
    }).wide(),
    s("ducking", "né búa", "game angry play silly", 5.2, |s, t, c| {
        // up they come; the hammer is too slow, but for the last
        let k = t % 5.2;
        let up = [win(k, 0.3, 1.0, 0.15) + win(k, 2.0, 2.7, 0.15) + go(k, 4.6, 4.95), win(k, 1.1, 1.85, 0.15) + win(k, 3.0, 3.75, 0.12) + go(k, 4.6, 4.95)];
        let hit = [1.02, 1.88, 2.72, 3.5f32];
        for (n, up) in up.into_iter().enumerate() {
            let q = if n == 0 { -c.a } else { c.a };
            let y = 0.66 - 0.72 * up;
            let flat = if n == 1 { win(k, 3.52, 4.0, 0.06) } else { 0.0 };
            s.eye[n].pill((0.0, y + 0.3 * flat), 0.42 + 0.2 * flat, 0.52 - 0.4 * flat);
            s.ink(BLACK, 1.0).slab(q, 1.62, 0.8, 0.8, 0.1, 0.0);
            s.ink(GREY, 1.0).line((q - 0.62, 0.84), (q + 0.62, 0.84), 0.05);
        }
        let n = hit.iter().position(|h| k < h + 0.25).unwrap_or(3);
        let q = if n % 2 == 0 { -c.a } else { c.a };
        let u = go(k, hit[n] - 0.16, hit[n]) * (1.0 - go(k, hit[n] + 0.1, hit[n] + 0.25));
        if k < 3.9 {
            let a = mix(-64.0, 0.0, u);
            let d = dir(a);
            let p = (q + 1.0, 0.3);
            s.ink(ORANGE, win(k, hit[n] - 0.5, hit[n] + 0.25, 0.1));
            s.line(p, (p.0 - 1.0 * d.0, p.1 - 1.0 * d.1), 0.055).slab(p.0 - 1.0 * d.0, p.1 - 1.0 * d.1, 0.18, 0.3, 0.06, a);
        }
        s.kicks(c, k, 3.5, 0.7);
    }).wide(),
    s("hoops", "ném rổ", "sport game ok play", 4.8, |s, t, c| {
        let u = ((t - 0.7) / 1.1).clamp(0.0, 1.0);
        let x = c.a + 0.1;
        let (bx, by) = (mix(-c.a, x, u), if t < 1.8 { 0.3 * win(t, 0.1, 0.7, 0.3) - 1.25 * hop(u) } else { 1.8 * (t - 1.8) });
        s.eye[0].dot((bx + c.a, by), 0.3);
        s.col[0] = ORANGE;
        s.hide(1);
        s.ink(RED, win(t, 0.1, 2.9, 0.25)).oval(x, 0.02, 0.52, 0.1, 0.0);
        s.ink(WHITE, win(t, 0.1, 2.9, 0.25)).line((x + 0.62, -0.75), (x + 0.62, 0.05), 0.05);
        let sway = 0.1 * ring(t - 1.9, 2.0, 2.0);
        for k in 0..4 {
            let f = k as f32 / 1.5 - 1.0;
            s.line((x + 0.42 * f, 0.1), (x + (0.26 * f) + sway, 0.62), 0.035);
        }
        if t > 2.6 {
            let g = go(t, 2.6, 3.0);
            s.col[0] = [0, 1, 2].map(|k| mix(ORANGE[k], 1.0, g));
            s.eye[0] = Pen { flow: 0.1, ..Default::default() };
            s.eye[1] = Pen { flow: 0.1, ..Default::default() };
            s.both(|p, _| p.arc((0.0, 0.2), 0.46 * g, 0.48 * g, 192.0, 348.0, 8, T * g));
        }
    }).wide(),
    s("tennis", "xem tennis", "sport wait bored thinking", 5.0, |s, t, c| {
        let u = t * 0.62;
        let x = (c.a + 0.75) * zig(u);
        let y = -0.94 + 0.34 * (1.0 - hop((u * 2.0 + 0.5).fract()));
        s.ink([0.8, 1.0, 0.3], win(t, 0.1, 4.8, 0.2)).dot(x, y - 0.1, 0.13);
        s.look(0.2 * x, -0.02);
        s.watch(0.0, 0.18, 0.86);
        s.pose.tilt = 2.4 * x;
    }),
    // ---- the weather, the sky
    s("seawave", "sóng biển", "relaxed cool play", 5.6, |s, t, c| {
        let w = |x: f32| 0.13 * (x * 2.2 + t * 2.6).sin();
        s.pose.d = [(0.0, 0.8 * w(-c.a)), (0.0, 0.8 * w(c.a))];
        s.pose.tilt = 6.0 * (t * 2.6 + 0.6).cos();
        s.watch(0.0, -0.12, 0.86);
        s.ink(BLUE, 0.92);
        for k in 0..9 {
            let x = (k as f32 / 4.0 - 1.0) * (c.a + 1.6);
            s.dot(x, 1.42 + w(x), 0.62);
        }
        s.ink(SKY, 0.95);
        for k in 0..9 {
            let x = (k as f32 / 4.0 - 1.0) * (c.a + 1.6);
            s.dot(x, 1.68 - 0.8 * w(x * 1.2 + 1.0), 0.6);
        }
    }),
    s("raining", "mưa rơi", "sad rain relaxed", 5.0, |s, t, c| {
        s.ink(SKY, 0.85 * win(t, 0.1, 4.8, 0.4));
        for k in 0..12 {
            let f = k as f32;
            let u = (t * 1.35 + dice(f)) % 1.0;
            let x = (dice(f + 20.0) * 2.0 - 1.0) * (c.a + 1.3) - 0.14 * u;
            s.line((x, -1.5 + 3.0 * u), (x - 0.045, -1.2 + 3.0 * u), 0.042);
        }
        s.pose.lid = [0.3; 2];
        s.look(0.0, -0.1);
    }).go(Sigh, 0.4),
    s("snowing", "tuyết rơi", "cold relaxed happy", 5.6, |s, t, c| {
        s.ink(WHITE, 0.95 * win(t, 0.1, 5.4, 0.4));
        for k in 0..9 {
            let f = k as f32;
            let u = (t * 0.33 + dice(f)) % 1.0;
            let x = (dice(f + 11.0) * 2.0 - 1.0) * (c.a + 1.2) + 0.12 * (t * 1.6 + f).sin();
            if k % 3 == 0 { s.cell(26, x, -1.4 + 2.8 * u, 0.4, 60.0 * u) } else { s.dot(x, -1.4 + 2.8 * u, 0.075 + 0.02 * (k % 2) as f32) };
        }
        s.look(0.12 * osc(t, 0.25), -0.12);
        s.watch(0.0, 0.0, 0.9);
    }),
    s("lightning", "sét đánh", "shocked angry bad rain", 4.4, |s, t, c| {
        let hit = win(t, 1.4, 1.75, 0.04) * (0.6 + 0.4 * osc(t, 9.0));
        s.ink(GREY, win(t, 0.1, 3.4, 0.3)).cell(17, 0.0, -1.0, 1.5, 0.0);
        s.ink(GOLD, hit).cell(18, 0.0, 0.1, 1.6, 8.0);
        s.ink(WHITE, 0.55 * win(t, 1.4, 1.56, 0.03)).slab(0.0, 0.0, 4.0, 3.0, 0.1, 0.0);
        s.hits(c, t, 1.42, 1.2);
        s.into(win(t, 1.4, 3.7, 0.1), |p, q| {
            p.line((-0.42 * q, -0.42), (0.42 * q, 0.42), T);
            p.line((0.42 * q, -0.42), (-0.42 * q, 0.42), T);
        });
        s.look(0.05 * osc(t, 14.0) * win(t, 1.4, 2.3, 0.1), -0.12 * (1.0 - go(t, 1.36, 1.44)));
    }),
    s("fireworks", "pháo hoa", "happy party ok surprised money", 5.4, |s, t, c| {
        s.look(0.1 * osc(t, 0.6), 0.14 - 0.14 * go(t, 0.1, 0.5));
        s.watch(0.0, 0.34, 0.8);
        let w = c.a;
        for (k, (x, y, at, col)) in [(-w, -0.72, 0.2, PINK), (w, -0.6, 1.0, SKY), (0.0, -0.9, 1.9, GOLD), (-w * 1.2, -0.6, 2.7, MINT), (w * 1.1, -0.8, 3.3, PURPLE)].into_iter().enumerate() {
            let u = t - at;
            if (0.0..0.55).contains(&u) {
                let v = u / 0.55;
                s.ink(CREAM, 1.0).line((x, mix(1.5, y, v)), (x, mix(1.5, y, (v - 0.2).max(0.0))), 0.05);
            }
            burst(s, x, y, (u - 0.55) / 1.0, 0.9, 9, col);
            s.kicks(c, t, at + 0.55, 0.25 + 0.05 * k as f32);
        }
    }),
    s("sunrise", "bình minh", "morning happy relaxed new", 5.2, |s, t, c| {
        let y = 0.98 - 1.1 * go(t, 0.2, 2.2);
        s.tint([0, 1, 2].map(|k| mix(ORANGE[k], GOLD[k], go(t, 0.8, 2.2))));
        s.both(|p, q| {
            p.dot((0.0, y), 0.42);
            for k in 0..8 {
                let d = dir(45.0 * k as f32 + 26.0 * t * q);
                let v = go(t, 1.6, 2.3) * (0.95 + 0.05 * osc(t, 1.0));
                p.line((0.56 * d.0, y + 0.56 * d.1), ((0.56 + 0.16 * v) * d.0, y + (0.56 + 0.16 * v) * d.1), 0.065 * v);
            }
            p.flow = 0.02;
        });
        let on = 1.0 - go(t, 3.6, 4.2);
        s.ink(BLACK, on).slab(0.0, 1.5, c.a + 2.0, 0.84, 0.02, 0.0);
        s.ink(ORANGE, on).line((-c.a - 0.9, 0.66), (c.a + 0.9, 0.66), 0.045);
    }),
    s("moonphase", "trăng khuyết", "night sleepy relaxed", 5.4, |s, t, c| {
        let k = go(t, 0.3, 2.2) - go(t, 3.2, 4.8);
        s.both(|p, _| p.dot((0.0, 0.0), 0.56));
        s.tint([0, 1, 2].map(|n| mix(1.0, CREAM[n], go(t, 0.1, 0.5))));
        s.ink(BLACK, 1.0);
        for q in [-c.a, c.a] {
            s.dot(q + 1.24 - 0.94 * k, -0.12 * k, 0.52 * go(k, 0.0, 0.2));
        }
        for (n, (x, y)) in [(0.05, -0.7), (-0.2, 0.6), (0.24, 0.2)].into_iter().enumerate() {
            s.ink(WHITE, k * (0.5 + 0.5 * osc(t + 0.4 * n as f32, 0.7)));
            s.cell(SPARK, x, y, 0.3, 0.0);
        }
    }),
    s("eclipse", "nhật thực", "surprised cool shocked", 5.0, |s, t, c| {
        let x = 1.25 * (1.0 - 2.0 * (t - 0.4).clamp(0.0, 4.2) / 4.2);
        s.both(|p, _| p.dot((0.0, 0.0), 0.54));
        s.tint([0, 1, 2].map(|k| mix(1.0, GOLD[k], win(t, 0.2, 4.6, 0.4))));
        let dark = 1.0 - (x.abs() / 0.35).min(1.0);
        s.ink(ORANGE, 0.75 * dark);
        for q in [-c.a, c.a] {
            for k in 0..7 {
                let d = dir(360.0 / 7.0 * k as f32 + 20.0 * t);
                s.line((q + 0.5 * d.0, 0.5 * d.1), (q + 0.78 * d.0, 0.78 * d.1), 0.05);
            }
        }
        s.ink(BLACK, 1.0);
        for q in [-c.a, c.a] {
            s.dot(q + x, 0.06 * x, 0.5 * win(t, 0.3, 4.7, 0.1));
        }
    }),
    s("shootingstar", "sao băng", "happy night loving surprised", 5.0, |s, t, c| {
        let u = (t - 0.5) / 1.0;
        let w = c.a + 1.6;
        let p = (mix(-w, w, u) * -c.inn, mix(-1.2, 0.1, u));
        if (0.0..1.2).contains(&u) {
            s.ink(GOLD, 1.0 - go(u, 0.95, 1.2)).cell(STAR, p.0, p.1, 0.5, 200.0 * u);
            s.ink(CREAM, 0.6).line((p.0 + 0.9 * c.inn, p.1 - 0.35), (p.0 + 0.2 * c.inn, p.1 - 0.08), 0.05);
        }
        s.look(0.2 * (p.0 / w).clamp(-1.0, 1.0) * win(t, 0.3, 1.9, 0.2), -0.12 * win(t, 0.3, 1.8, 0.2));
        // a wish
        s.into(win(t, 1.9, 4.9, 0.25), |p, _| p.arc((0.0, -0.1), 0.44, 0.32, 10.0, 170.0, 8, T));
        s.ink(GOLD, win(t, 2.3, 4.6, 0.3));
        for (k, (x, y)) in [(-1.0, -0.8), (0.0, -0.9), (1.0, -0.75)].into_iter().enumerate() {
            s.cell(SPARK, x * c.a * 1.1, y, 0.5 * (0.6 + 0.4 * osc(t + 0.3 * k as f32, 1.0)), 0.0);
        }
    }),
    s("tornado", "lốc xoáy", "confused angry shocked bad", 4.6, |s, t, _| {
        let k = win(t, 0.1, 4.3, 0.4);
        s.both(|p, q| {
            for n in 0..7 {
                let f = n as f32;
                let w = (0.6 - 0.082 * f) * k + 0.02;
                let x = 0.13 * k * (t * 9.0 * q - f * 0.8).sin();
                p.line((x - w, -0.58 + 0.19 * f), (x + w, -0.58 + 0.19 * f), 0.07);
            }
            p.flow = 0.02;
        });
        s.pose.tilt = 6.0 * osc(t, 0.5) * k;
        s.look(0.2 * osc(t, 0.37) * k, 0.0);
    }),
    s("rainbow", "cầu vồng", "happy relaxed ok loving", 4.8, |s, t, c| {
        // it stands under it
        s.both(|p, q| {
            p.arc((0.0, 0.2), 0.36, 0.38, 192.0, 348.0, 8, 0.11);
            p.shift(-q * (c.a - 0.52), 0.42);
        });
        for (k, col) in [RED, ORANGE, GOLD, GREEN, SKY, PURPLE].into_iter().enumerate() {
            let r = 1.68 - 0.12 * k as f32;
            let to = mix(190.0, 350.0, go(t, 0.2 + 0.07 * k as f32, 1.4 + 0.07 * k as f32));
            s.ink(col, 1.0 - go(t, 4.0, 4.6)).arc(0.0, 0.86, r, r * 1.08, 190.0, to, 10, 0.066);
        }
    }).wide(),
    s("flooded", "ngập nước", "rain bad surprised silly", 6.0, |s, t, c| {
        let up = go(t, 0.3, 2.2) * (1.0 - go(t, 4.4, 5.2));
        let y = 1.5 - 2.3 * up;
        let float = go(up, 0.45, 1.0);
        s.look(0.1 * osc(t, 0.4) * float, -0.5 * float + 0.09 * osc(t, 0.6) * float);
        s.pose.tilt = 8.0 * osc(t, 0.33) * float;
        s.watch(0.0, 0.1, 0.8);
        s.ink(SKY, 0.42);
        s.slab(0.0, y + 2.4, c.a + 2.4, 2.0, 0.02, 0.0);
        for k in 0..9 {
            let x = (k as f32 / 4.0 - 1.0) * (c.a + 1.7);
            s.oval(x, y + 0.42 + 0.06 * (x * 2.0 + t * 3.0).sin(), 0.62, 0.44, 0.0);
        }
        s.ink(WHITE, 0.7 * up);
        for k in 0..4 {
            let u = (t * 0.6 + 0.25 * k as f32) % 1.0;
            s.dot((dice(k as f32) * 2.0 - 1.0) * c.a * 1.3, mix(1.3, y, u), 0.07 * win(u, 0.0, 1.0, 0.2));
        }
    }),
    // ---- things that happen
    s("blowout", "thổi nến", "party sleepy funny play", 5.0, |s, t, c| {
        let blow = win(t, 1.9, 2.5, 0.12);
        let lit = if t < 2.4 { 1.0 - go(t, 2.2, 2.4) } else { go(t, 4.0, 4.2) };
        s.both(|p, _| p.line((0.0, 0.06), (0.0, 0.62), 0.17));
        let w = -c.inn * 0.34 * blow + 0.03 * osc(t, 3.0);
        for q in [-c.a, c.a] {
            s.ink(ORANGE, lit).cell(DROP, q + 0.6 * w, -0.4, 0.62 * lit.max(0.01) * (1.0 + 0.06 * osc(t, 6.0)), 60.0 * w);
            s.ink(GOLD, lit).cell(DROP, q + 0.4 * w, -0.32, 0.32 * lit.max(0.01), 60.0 * w);
            for k in 0..3 {
                let u = (t - 2.4 - 0.2 * k as f32) / 1.3;
                s.ink(GREY, 0.8 * win(u, 0.0, 1.0, 0.25)).dot(q + 0.1 * (u * 8.0).sin(), -0.2 - 0.9 * u, 0.07 + 0.09 * u);
            }
        }
        s.pose.bs = 1.0 + 0.05 * win(t, 1.0, 2.0, 0.3);
    }),
    s("ablaze", "bốc hoả", "angry hot", 4.2, |s, t, c| {
        s.tint(ORANGE);
        s.both(|p, q| {
            p.dot((0.0, 0.26), 0.42);
            for k in 1..6 {
                let f = k as f32;
                p.dot((0.045 * f * (t * 8.0 + f * 1.1 + q).sin(), 0.26 - 0.19 * f), 0.4 - 0.068 * f);
            }
            p.dot((-0.3, -0.06 + 0.12 * osc(t, 2.7)), 0.13);
            p.dot((0.3, 0.02 - 0.12 * osc(t, 2.3)), 0.12);
            p.flow = 0.2;
        });
        s.ink(GOLD, 1.0);
        for q in [-c.a, c.a] {
            s.dot(q, 0.34, 0.24).dot(q + 0.05 * osc(t, 2.0), 0.08, 0.15).flow(0.2);
        }
        s.pose.bs = 1.0 + 0.012 * osc(t, 5.0);
    }).go(Shiver, 0.8).mark(Steam),
    s("volcano", "núi lửa", "angry bad hot", 5.0, |s, t, c| {
        let shake = win(t, 0.4, 1.8, 0.4);
        s.look(0.06 * osc(t, 11.0) * shake, -0.12 * go(t, 1.7, 1.9));
        s.watch(0.0, -0.36, 0.62);
        let g = go(t, 0.1, 0.5) * (1.0 - go(t, 4.4, 4.8));
        s.ink([0.5, 0.36, 0.3], g);
        for k in 0..7 {
            let f = k as f32 / 3.0 - 1.0;
            s.line((0.24 * f, 0.36), (1.02 * f, 1.5), 0.19);
        }
        // (what ran down before)
        s.ink(ORANGE, g).line((-0.2, 0.2), (0.2, 0.2), 0.09 + 0.04 * shake);
        let l = go(t, 1.9, 3.4);
        s.line((-0.14, 0.24), (-0.26, 0.24 + 0.6 * l), 0.06).line((0.12, 0.24), (0.3, 0.24 + 0.42 * l), 0.06);
        for k in 0..9 {
            let f = k as f32;
            let u = t - 1.8 - 0.2 * f;
            if u > 0.0 && u < 1.0 && t < 4.4 {
                s.dot((dice(f) - 0.5) * 2.4 * u, 0.2 - 2.6 * u + 3.2 * u * u, 0.14 - 0.05 * u);
            }
        }
        s.kicks(c, t, 1.8, 1.0);
    }).wide(),
    s("bloom", "hoa nở", "loving happy relaxed embarrassed ok", 4.8, |s, t, c| {
        let k = go(t, 0.2, 1.5) * (1.0 - go(t, 4.0, 4.6));
        s.tint([0, 1, 2].map(|n| mix(1.0, [1.0, 0.72, 0.82][n], k)));
        s.both(|p, q| {
            for n in 0..6 {
                let d = dir(60.0 * n as f32 + 24.0 * t * q);
                p.line((0.1 * d.0, 0.1 * d.1), ((0.1 + 0.32 * k) * d.0, (0.1 + 0.32 * k) * d.1), mix(0.42, 0.19, k));
            }
            p.flow = 0.03;
        });
        s.ink(GOLD, k).dot(-c.a, 0.0, 0.17).dot(c.a, 0.0, 0.17);
    }).go(Sway, 0.4),
    s("butterfly", "bươm bướm", "happy relaxed play loving", 5.0, |s, t, c| {
        let f = 0.3 + 0.7 * (0.5 + 0.5 * osc(t, 1.9)).powf(0.8);
        s.tint([0.75, 0.85, 1.0]);
        s.both(|p, q| {
            p.line((q * 0.1 * f, -0.3), (q * 0.34 * f, -0.42), 0.3);
            p.line((q * 0.05 * f, 0.3), (q * 0.2 * f, 0.4), 0.21);
            p.scale(1.0, 1.0);
            p.s[0].r *= 0.5 + 0.5 * f;
            p.s[1].r *= 0.5 + 0.5 * f;
            p.shift(-q * (c.a - 0.3 - 0.22 * f), 0.0);
            p.flow = 0.3;
        });
        let (x, y) = (0.5 * osc(t, 0.2), 0.2 * osc(t, 0.5) - 0.12 * f);
        s.look(x, y);
        s.ink(GREY, 1.0).line((x, y - 0.36), (x, y + 0.42), 0.08).line((x, y - 0.4), (x - 0.2, y - 0.76), 0.03).line((x, y - 0.4), (x + 0.2, y - 0.76), 0.03);
    }),
    s("birds", "chim bay", "relaxed happy morning play", 5.2, |s, t, _| {
        let fly = go(t, 0.5, 2.3) - go(t, 3.0, 4.6);
        s.both(|p, q| {
            let f = 0.3 * osc(t + 0.12 * q, 2.4);
            p.path(&[(-0.62, -0.12 - f), (-0.28, -0.14 + 0.3 * f), (0.0, 0.1), (0.28, -0.14 + 0.3 * f), (0.62, -0.12 - f)], 0.1);
            p.shift(0.3 * fly * q, -0.4 * fly + 0.1 * osc(t + 0.3 * q, 0.7));
            let k = 1.0 - 0.4 * fly;
            p.scale(k, k);
        });
    }),
    s("goldfish", "cá bơi", "relaxed play silly delicious", 5.4, |s, t, c| {
        s.tint(ORANGE);
        let w = 0.24;
        for n in 0..2 {
            let q = if n == 0 { -1.0 } else { 1.0 };
            let a = t * 1.5 + if n == 0 { 0.0 } else { 0.7 };
            let way = if a.cos() > 0.0 { 1.0 } else { -1.0 };
            let tail = 0.12 * osc(t, 3.2);
            let p = &mut s.eye[n];
            p.pill((0.0, 0.0), 0.4, w);
            p.line((-0.3, 0.0), (-0.62, -0.22 + tail), 0.09);
            p.line((-0.3, 0.0), (-0.62, 0.22 + tail), 0.09);
            p.scale(way * (a.cos().abs() * 4.0).min(1.0), 1.0);
            p.shift(0.36 * a.sin(), 0.3 * q * (t * 0.9).cos() + 0.05 * osc(t, 1.1));
        }
        s.ink(SKY, 0.8);
        for k in 0..4 {
            let u = (t * 0.5 + 0.25 * k as f32) % 1.0;
            s.dot((k as f32 / 1.5 - 1.0) * c.a * 1.2 + 0.05 * osc(t + k as f32, 1.0), 1.1 - 2.2 * u, 0.08 * win(u, 0.0, 1.0, 0.15));
        }
    }),
    s("ghosts", "hồn ma", "shocked night funny play", 5.0, |s, t, c| {
        s.both(|p, q| {
            p.line((0.0, -0.16), (0.0, 0.24), 0.46);
            for k in 0..3 {
                p.dot((0.31 * (k as f32 - 1.0), 0.6 + 0.07 * osc(t + 0.25 * k as f32 + 0.2 * q, 1.4)), 0.17);
            }
            p.flow = 0.16;
        });
        s.pose.d = [(0.08 * osc(t, 0.5), 0.12 * osc(t, 0.7)), (-0.08 * osc(t, 0.45), 0.12 * osc(t + 0.6, 0.7))];
        let d = s.pose.d;
        s.ink(BLACK, 1.0);
        for (q, d) in [(-c.a, d[0]), (c.a, d[1])] {
            s.oval(q + d.0 - 0.17, d.1 - 0.16, 0.09, 0.14, 0.0).oval(q + d.0 + 0.17, d.1 - 0.16, 0.09, 0.14, 0.0).dot(q + d.0, d.1 + 0.18, 0.09 + 0.05 * win(t % 2.4, 1.0, 1.8, 0.2));
        }
        s.col = [[0.92, 0.94, 1.0]; 2];
    }),
    s("abducted", "đĩa bay", "surprised shocked silly night", 5.8, |s, t, c| {
        let come = go(t, 0.2, 1.0) * (1.0 - go(t, 4.0, 4.7));
        let x = c.a * c.inn;
        let y = -2.0 + 0.95 * come;
        let up = go(t, 1.3, 2.4) * (1.0 - go(t, 3.2, 3.5));
        let n = usize::from(c.inn > 0.0);
        s.ink([0.7, 1.0, 0.6], 0.3 * win(t, 1.1, 3.6, 0.15));
        for k in 0..7 {
            let f = k as f32 / 3.0 - 1.0;
            s.line((x + 0.2 * f, y + 0.2), (x + 0.52 * f, 0.96), 0.1);
        }
        let k = 1.0 - 0.9 * up;
        s.eye[n].pill((0.0, -0.85 * up + 0.04 * osc(t, 5.0) * win(t, 1.2, 1.5, 0.1)), 0.5 * k, 0.69 * k);
        s.eye[n].turn(14.0 * osc(t, 0.9) * up);
        // the other one looks after it
        s.eye[1 - n].plain();
        s.eye[1 - n].shift(0.16 * c.inn * win(t, 0.9, 4.2, 0.2), -0.12 * win(t, 0.9, 4.2, 0.2));
        s.ink(GREY, 1.0).oval(x, y, 0.7, 0.17, 0.0).ink(MINT, 1.0).oval(x, y - 0.16, 0.3, 0.2, 0.0);
        s.ink(GOLD, 1.0);
        for k in 0..3 {
            s.dot(x + 0.36 * (k as f32 - 1.0), y + 0.04, 0.06 + 0.02 * osc(t + 0.2 * k as f32, 2.0));
        }
        s.kicks(c, t, 3.5, 0.6);
    }),
    s("liftoff", "tên lửa", "confident happy ok surprised work", 5.2, |s, t, c| {
        let n = usize::from(c.inn > 0.0);
        let x = c.a * c.inn;
        let g = go(t, 0.1, 0.5);
        let y = -3.2 * ((t - 1.4).max(0.0) / 1.0).powi(2).min(1.0);
        let back = go(t, 3.4, 4.1);
        let y = if t > 3.2 { mix(2.2, 0.0, back) } else { y };
        let shake = 0.04 * osc(t, 12.0) * win(t, 0.8, 1.7, 0.2);
        let r = if t > 3.2 { 1.0 - go(t, 4.1, 4.5) } else { g };
        let p = &mut s.eye[n];
        p.pill((0.0, 0.0), mix(0.5, 0.3, r), mix(0.69, 0.62, r));
        p.line((0.0, -0.5 * r), (0.0, -0.78 * r), 0.14 * r + 0.02);
        for q in [-1.0, 1.0f32] {
            p.line((0.2 * q * r, 0.3 * r), (0.44 * q * r, 0.6 * r), 0.1);
        }
        p.shift(shake, y);
        s.ink(RED, r).dot(x + shake, y - 0.12, 0.13);
        let f = win(t, 0.7, 3.0, 0.2) * (1.0 + 0.16 * osc(t, 9.0));
        s.ink(ORANGE, 1.0).cell(DROP, x + shake, y + 0.98, 0.7 * f.max(0.01), 180.0);
        s.ink(GOLD, 1.0).cell(DROP, x + shake, y + 0.86, 0.38 * f.max(0.01), 180.0);
        s.eye[1 - n].plain();
        s.eye[1 - n].shift(0.1 * c.inn * win(t, 0.8, 4.0, 0.3), -0.22 * win(t, 1.6, 3.2, 0.3));
        s.kicks(c, t, 1.4, 0.7);
    }),
    s("paperplane", "máy bay giấy", "play bored wait ok", 5.0, |s, t, c| {
        let u = (t - 0.4) / 3.8;
        let a = std::f32::consts::TAU * u * 1.5;
        let w = c.a + 0.5;
        let (x, y) = (-w + 2.0 * w * u, -0.55 - 0.42 * a.sin());
        let turn = -38.0 * a.cos();
        s.look(0.14 * (x / w).clamp(-1.0, 1.0), -0.04 + 0.12 * y);
        s.watch(0.0, 0.36, 0.7);
        if (0.0..1.05).contains(&u) {
            let d = dir(turn);
            let at = |a: f32, b: f32| (x + a * d.0 - b * d.1, y + a * d.1 + b * d.0);
            s.ink(WHITE, win(u, 0.0, 1.05, 0.06)).path(&[at(0.42, 0.0), at(-0.36, -0.24), at(-0.16, 0.02), at(-0.36, 0.2), at(0.42, 0.0)], 0.055);
            s.ink(GREY, 0.5);
            for k in 1..5 {
                let v = u - 0.035 * k as f32;
                let b = std::f32::consts::TAU * v * 1.5;
                s.dot(-w + 2.0 * w * v, -0.55 - 0.42 * b.sin(), 0.035);
            }
        }
    }),
    s("yoyo", "yô yô", "play bored game happy", 5.0, |s, t, c| {
        for (n, q) in [(0, -c.a), (1, c.a)] {
            let u = (t * 0.8 + 0.5 * n as f32).fract();
            let y = -0.62 + 1.25 * hop(u);
            s.eye[n].dot((0.0, y), 0.36);
            s.ink(GREY, 1.0).line((q, -1.6), (q, y - 0.3), 0.03);
            let d = dir(900.0 * t);
            s.ink(BLACK, 1.0).line((q - 0.17 * d.0, y - 0.17 * d.1), (q + 0.17 * d.0, y + 0.17 * d.1), 0.05);
        }
        s.look(0.0, 0.0);
    }),
    s("swinging", "xích đu", "happy relaxed play", 5.0, |s, t, c| {
        let a = 24.0 * osc(t, 0.42) * go(t, 0.0, 0.6);
        let l = 2.1;
        let d = dir(90.0 + a);
        let (x, y) = (l * d.0, l * d.1 - l);
        s.look(x, y + 0.12);
        s.pose.tilt = a * 0.8;
        s.watch(0.0, 0.0, 0.86);
        s.ink(GREY, 0.8 * win(t, 0.1, 4.7, 0.2)).line((-c.a, -2.2), (-c.a + x, y - 0.4), 0.035).line((c.a, -2.2), (c.a + x, y - 0.4), 0.035);
        s.step(-0.12 * a / 24.0);
    }),
    s("seesaw", "bập bênh", "play game happy", 5.0, |s, t, c| {
        let a = 15.0 * osc(t, 0.5);
        let d = dir(a);
        let hopl = 0.5 * hop(((t * 0.5 + 0.02) % 1.0 - 0.75) / 0.3 + 0.5);
        let hopr = 0.5 * hop(((t * 0.5 + 0.02) % 1.0 - 0.25) / 0.3 + 0.5);
        for (n, h) in [(0, hopl), (1, hopr)] {
            let q = if n == 0 { -1.0 } else { 1.0 };
            s.eye[n].pill((0.0, 0.02 + q * c.a * d.1 - h), 0.38, 0.46);
        }
        let on = win(t, 0.05, 4.8, 0.2);
        s.ink(ORANGE, on).line((-(c.a + 0.5) * d.0, 0.66 - (c.a + 0.5) * d.1), ((c.a + 0.5) * d.0, 0.66 + (c.a + 0.5) * d.1), 0.07);
        s.ink(GREY, on).cell(25, 0.0, 0.98, 0.52, 0.0);
    }),
    s("elevator", "thang máy", "work wait bored", 5.4, |s, t, c| {
        // out at the top, in from below, floor after floor
        let mut y = 0.0;
        for (at, w) in [(0.5, 1.0), (1.9, 1.0), (3.3, 1.0f32)] {
            y += w * go(t, at, at + 0.9);
        }
        let f = y.fract();
        let y = if f < 0.5 { -4.8 * f } else { 4.8 * (1.0 - f) };
        s.look(0.0, y);
        s.ink(GREY, 0.9);
        let mark = |k: f32| ((k - f + 0.5).rem_euclid(1.0) - 0.5) * 4.8;
        s.line((-c.a - 1.4, 1.1 - mark(0.0)), (c.a + 1.4, 1.1 - mark(0.0)), 0.04);
        for at in [1.4, 2.8, 4.2] {
            s.kicks(c, t, at, 0.3);
        }
    }),
    s("twofaced", "lật mặt", "angry winking funny confused play", 5.0, |s, t, _| {
        // sweet on one side, sour on the other
        let a = 180.0 * (go(t, 0.7, 1.2) + go(t, 2.0, 2.5) + go(t, 3.3, 3.8));
        let k = dir(a).0;
        let sour = go(-k, -0.2, 0.2);
        s.tint([1.0, mix(1.0, 0.4, sour), mix(1.0, 0.34, sour)]);
        arches(s, 0.0, 1.0);
        s.into(sour, |p, q| p.line((q * 0.46, -0.3), (-q * 0.36, 0.24), B));
        s.both(|p, _| p.scale(k.abs().max(0.06), 1.0));
        // (they go round with the head)
        s.pose.bq = -0.1 * (1.0 - k.abs());
    }),
    s("cointoss", "tung xu", "money game thinking play", 4.6, |s, t, c| {
        s.bare();
        let u = ((t - 0.3) / 1.5).clamp(0.0, 1.0);
        let k = dir(1800.0 * u * (2.0 - u)).0.abs().max(0.12);
        let y = 0.14 - 1.0 * hop(u);
        for q in [-c.a, c.a] {
            s.ink(GOLD, 1.0).oval(q, y, 0.54, 0.54 * k, 0.0);
            if k > 0.5 {
                s.ink([0.62, 0.42, 0.1], go(k, 0.5, 0.7)).frame(q, y, 0.4, 0.4 * k, 0.4, 0.05);
                s.cell(if u >= 1.0 && q > 0.0 { STAR } else { DIGIT + 1 }, q, y, 0.46 * k, 0.0);
            }
        }
        s.kicks(c, t, 1.8, 0.5);
    }),
    s("helix", "xoắn ADN", "thinking work cool", 5.0, |s, t, c| {
        s.bare();
        let on = win(t, 0.05, 4.8, 0.3);
        let w = c.a + 0.6;
        for (col, ph) in [(MINT, 0.0), (PINK, std::f32::consts::PI)] {
            s.ink(col, on);
            for k in 0..9 {
                let x = (k as f32 / 4.0 - 1.0) * w;
                let a = x * 2.1 + t * 2.6 + ph;
                s.dot(x, 0.56 * a.sin(), 0.13 + 0.05 * a.cos());
            }
        }
        s.ink(GREY, 0.5 * on);
        for k in 0..9 {
            let x = (k as f32 / 4.0 - 1.0) * w;
            let y = 0.5 * (x * 2.1 + t * 2.6).sin();
            s.line((x, -y), (x, y), 0.022);
        }
    }),
    s("sheepcount", "đếm cừu", "sleepy night bored", 6.0, |s, t, c| {
        s.watch(0.0, -0.38, 0.68);
        s.pose.lid = [0.35 + 0.4 * go(t, 0.5, 5.0); 2];
        let w = c.a + 1.3;
        s.ink([0.72, 0.5, 0.3], 1.0).line((-0.15, 0.66), (-0.15, 1.2), 0.045).line((0.15, 0.66), (0.15, 1.2), 0.045).line((-0.3, 0.8), (0.3, 0.8), 0.04).line((-0.3, 1.0), (0.3, 1.0), 0.04);
        for k in 0..3 {
            let u = (t - 1.7 * k as f32) / 2.2;
            if (0.0..1.0).contains(&u) {
                let x = mix(-w, w, u);
                let y = 0.86 - 0.52 * hop((u - 0.3) / 0.4);
                s.ink(WHITE, 1.0).dot(x - 0.16, y, 0.17).dot(x + 0.14, y, 0.17).dot(x, y - 0.12, 0.17).dot(x, y + 0.08, 0.16);
                s.ink(GREY, 1.0).dot(x + 0.34, y - 0.08, 0.11).line((x - 0.12, y + 0.2), (x - 0.12, y + 0.32), 0.035).line((x + 0.12, y + 0.2), (x + 0.12, y + 0.32), 0.035);
            }
        }
    }).wide(),
    s("bubblegum", "thổi bong bóng", "bored cool play silly", 5.0, |s, t, c| {
        let r = 0.98 * go(t, 0.3, 2.5) * (1.0 + 0.03 * osc(t, 2.0));
        let pop = t > 2.7;
        s.look(0.0, 0.1 * go(t, 0.5, 1.5));
        if pop {
            s.shut(0.9 * win(t, 2.7, 3.3, 0.06));
            let u = go(t, 2.7, 2.85);
            s.ink(PINK, 1.0 - go(t, 3.9, 4.6));
            for k in 0..7 {
                let d = dir(51.0 * k as f32 + 20.0);
                let far = (0.7 + 0.5 * dice(k as f32)) * u;
                s.dot(1.5 * far * d.0, 0.4 + far * d.1 + 0.3 * go(t, 3.0, 4.6), 0.2 - 0.02 * k as f32);
            }
        } else {
            s.ink(PINK, 0.96).dot(0.0, 0.98 - 0.42 * r, r);
            s.ink(WHITE, 0.8).oval(-0.36 * r, 0.98 - 0.86 * r, 0.16 * r, 0.09 * r, -35.0);
        }
        s.hits(c, t, 2.7, 0.8);
    }),
    s("dividing", "phân bào", "confused thinking silly work", 5.0, |s, t, _| {
        let (a, b) = (go(t, 0.3, 0.9) - go(t, 3.9, 4.5), go(t, 1.4, 2.0) - go(t, 3.0, 3.6));
        s.both(|p, q| {
            for x in [-1.0, 1.0f32] {
                for y in [-1.0, 1.0f32] {
                    p.dot((0.27 * a * x + 0.04 * b * osc(t + x * 0.3, 1.1), (0.2 + 0.1 * b) * y * b.max(0.6 * (1.0 - a)) + 0.03 * osc(t + q * y, 0.9) * b), mix(mix(0.5, 0.33, a), 0.22, b));
                }
            }
            p.flow = 0.14;
        });
    }),
    s("siren", "còi hụ", "bad angry shocked new", 4.0, |s, t, c| {
        let k = 0.5 + 0.5 * (osc(t, 1.5) * 4.0).clamp(-1.0, 1.0);
        let dim = |c: Rgb, v: f32| c.map(|x| x * (0.25 + 0.75 * v));
        s.col = [dim(RED, k), dim(BLUE, 1.0 - k)];
        for (q, col, v) in [(-c.a, RED, k), (c.a, BLUE, 1.0 - k)] {
            s.ink(col, 0.22 * v).dot(q, 0.0, 1.25);
        }
        s.both(|p, _| p.pill((0.0, 0.0), 0.5, 0.5));
        s.pose.tilt = 3.0 * (k - 0.5);
    }),
    s("trafficlight", "đèn giao thông", "wait work", 5.0, |s, t, c| {
        let n = if t < 1.7 { 0 } else if t < 2.7 { 1 } else { 2 };
        let lit = |k: usize, c: Rgb| if n == k { c } else { c.map(|v| v * 0.22) };
        s.both(|p, _| p.dot((0.0, 0.0), 0.42));
        s.col = [lit(0, RED), lit(2, GREEN)];
        s.ink(lit(1, GOLD), win(t, 0.05, 4.8, 0.2)).dot(0.0, 0.0, 0.42);
        let k = 1.0 + 0.1 * ring(t - 2.7, 2.6, 5.0);
        s.pose.bs = k.clamp(0.95, 1.06);
        let _ = c;
    }),
    s("disco", "đèn vũ trường", "music party happy", 5.2, |s, t, c| {
        let col = |n: f32| {
            let v = n.rem_euclid(5.0);
            let l = [PINK, SKY, GOLD, MINT, PURPLE];
            let (a, b, f) = (l[v as usize], l[(v as usize + 1) % 5], go(v.fract(), 0.6, 1.0));
            [0, 1, 2].map(|k| mix(a[k], b[k], f))
        };
        s.col = [col(t * 1.9), col(t * 1.9 + 2.0)];
        for k in 0..6 {
            let f = k as f32;
            let a = t * 1.3 + f * 1.05;
            s.ink(col(f + t), 0.5 * win(t, 0.1, 5.0, 0.3)).dot((c.a + 1.0) * a.sin(), 0.86 * (a * 1.7 + f).cos(), 0.16);
        }
        s.both(|p, _| p.pill((0.0, 0.0), 0.44, 0.6));
    }).go(Sway, 1.2).mark(Note),
    s("laser", "mắt laser", "angry confident cool", 4.4, |s, t, c| {
        let load = go(t, 0.2, 1.2);
        let on = win(t, 1.35, 2.7, 0.06);
        s.tint([0, 1, 2].map(|k| mix(1.0, RED[k], load * (1.0 - go(t, 3.0, 3.6)))));
        s.both(|p, _| p.pill((0.0, 0.0), mix(0.5, 0.44, load), mix(0.69, 0.3, win(t, 0.3, 3.1, 0.3))));
        let j = 0.04 * osc(t, 14.0) * on;
        for (col, w) in [(RED, 0.27), ([1.0, 0.78, 0.74], 0.13)] {
            s.ink(col, on);
            for q in [-c.a, c.a] {
                s.line((q, j), (q + 5.0 * c.inn, 0.5 + j), w * on * (1.0 + 0.1 * osc(t, 17.0)));
            }
        }
        s.look(0.03 * osc(t, 13.0) * win(t, 0.4, 2.7, 0.3), 0.0);
        s.step(-0.3 * on);
        s.hits(c, t, 1.36, 0.8);
    }),
    s("seeingstars", "sao bay quanh đầu", "confused shocked bad silly", 4.8, |s, t, c| {
        s.eye[0].pill((0.0, 0.0), 0.5, 0.52);
        s.eye[1].pill((0.0, 0.0), 0.3, 0.32);
        s.look(0.1 * osc(t, 0.7), 0.24);
        s.pose.tilt = 7.0 * osc(t, 0.5);
        for k in 0..4 {
            let a = t * 3.1 + 1.571 * k as f32;
            let back = a.sin() < 0.0;
            s.ink(GOLD, if back { 0.45 } else { 1.0 }).cell(STAR, (c.a + 0.45) * a.cos(), -0.78 + 0.17 * a.sin(), if back { 0.36 } else { 0.5 }, 70.0 * t);
        }
    }),
    s("brightidea", "nảy ý", "thinking ok surprised confident", 4.6, |s, t, c| {
        let on = go(t, 1.1, 1.16) * (1.0 - 0.7 * win(t, 1.2, 1.3, 0.03));
        s.look(0.0, 0.28 - 0.12 * go(t, 0.3, 0.7));
        s.watch(0.0, 0.0, mix(0.7, 0.86, on));
        let col = [0, 1, 2].map(|k| mix(DARK[k], GOLD[k], on));
        s.ink(GOLD, on * (0.8 + 0.2 * osc(t, 2.0)));
        for k in 0..7 {
            let d = dir(180.0 + 30.0 * k as f32);
            s.line((0.52 * d.0, -0.86 + 0.52 * d.1), (0.72 * d.0, -0.86 + 0.72 * d.1), 0.05);
        }
        s.ink(col, go(t, 0.2, 0.5)).dot(0.0, -0.86, 0.36).slab(0.0, -0.52, 0.16, 0.16, 0.05, 0.0);
        s.ink(GREY, go(t, 0.2, 0.5)).slab(0.0, -0.36, 0.17, 0.07, 0.03, 0.0);
        s.kicks(c, t, 1.12, 0.5);
    }),
    s("drumming", "gõ trống", "music party play", 4.8, |s, t, c| {
        let u = t * 2.2;
        let hit = |k: f32| { let v = (u + k).rem_euclid(1.0); (1.0 - go(v, 0.0, 0.28) + go(v, 0.84, 1.0)) * go(t, 0.2, 0.4) };
        for (n, k) in [(0, hit(0.0)), (1, hit(0.5))] {
            let q = if n == 0 { -1.0 } else { 1.0 };
            s.eye[n].pill((0.0, 0.2 + 0.1 * k), 0.5 + 0.08 * k, 0.42 - 0.14 * k);
            let a = -46.0 + 40.0 * k;
            let d = dir(a);
            let p = (q * (c.a + 0.95), -0.9);
            let e = (p.0 - q * 0.95 * d.0, p.1 - 0.95 * d.1);
            let _ = e;
            let e = (q * (c.a + 0.1), -0.86 + 0.6 * k);
            s.ink(ORANGE, 1.0).line((q * (c.a + 0.9), -1.2 + 0.2 * k), e, 0.05).dot(e.0, e.1, 0.1);
        }
        let v = u.fract();
        if t > 0.3 && v < 2.2 * c.dt {
            s.kick = 0.35;
        }
    }),
    s("keyboardist", "phím đàn", "music happy party", 5.0, |s, t, c| {
        s.watch(0.1 * osc(t, 0.4), -0.5, 0.56);
        let f = (t * 3.4) as usize;
        const TUNE: [usize; 8] = [0, 2, 4, 5, 4, 2, 3, 1];
        let k0 = TUNE[f % 8];
        let u = (t * 3.4).fract();
        let w = (c.a + 0.85) / 3.5;
        s.ink(WHITE, win(t, 0.05, 4.8, 0.2));
        for k in 0..7 {
            let d = if k == k0 { 0.1 * (1.0 - go(u, 0.5, 1.0)) } else { 0.0 };
            s.slab((k as f32 - 3.0) * w, 0.78 + d, w * 0.44, 0.44, 0.07, 0.0);
        }
        s.ink(BLACK, 1.0);
        for k in [0, 1, 3, 4, 5] {
            s.slab((k as f32 - 2.5) * w, 0.56, w * 0.24, 0.24, 0.04, 0.0);
        }
        s.ink([PINK, GOLD, SKY, MINT][f % 4], 1.0 - u).cell(NOTE, (k0 as f32 - 3.0) * w, 0.16 - 0.5 * u, 0.44, 12.0 * osc(t, 1.0));
    }).wide(),
    s("equalizer", "cột nhạc", "music party cool play", 4.8, |s, t, _| {
        s.tint(MINT);
        s.both(|p, q| {
            for k in 0..3 {
                let f = k as f32 + if q > 0.0 { 3.0 } else { 0.0 };
                let v = 0.5 + 0.5 * (t * (6.0 + 1.3 * f) + f * 2.1).sin() * (0.6 + 0.4 * (t * 3.1 + f).sin());
                let h = 0.06 + 0.52 * v;
                let x = 0.37 * (k as f32 - 1.0);
                p.line((x, 0.56 - 2.0 * h + 0.13), (x, 0.56), 0.135);
            }
            p.flow = 0.02;
        });
    }),
    s("loveshot", "bắn tim", "loving kissy winking happy ok", 4.2, |s, t, c| {
        let n = usize::from(c.inn > 0.0);
        let k = t % 2.1;
        let wink = win(k, 0.45, 1.2, 0.12);
        s.both(|p, _| p.pill((0.0, 0.0), 0.5, 0.66));
        let mut shut = Pen::default();
        shut.arc((0.0, 0.2), 0.46, 0.42, 192.0, 348.0, 8, T);
        let open = s.eye[n];
        s.eye[n] = shut.from(&open, wink);
        s.pose.tilt = 6.0 * c.inn * wink;
        let u = (k - 0.6) / 1.2;
        s.ink(PINK, win(u, 0.0, 1.0, 0.14)).cell(HEART, c.inn * (c.a + 0.3 + 0.8 * u), -0.1 - 0.9 * u, (0.4 + 0.6 * u).max(0.01), 16.0 * osc(u, 1.3));
        s.step(0.12 * wink);
    }),
    s("cupid", "trúng tiếng sét", "loving kissy embarrassed surprised", 4.8, |s, t, c| {
        let g = go(t, 1.1, 1.35) * (1.0 - go(t, 4.4, 4.7));
        s.both(|p, _| p.pill((0.0, 0.0), 0.5 * (1.0 - g), 0.69 * (1.0 - g)));
        s.look(0.16 * c.inn * win(t, 0.4, 1.0, 0.12), 0.0);
        let beat = 1.0 + 0.14 * (win(t % 0.9, 0.0, 0.2, 0.09) + 0.6 * win(t % 0.9, 0.22, 0.42, 0.09));
        s.ink(PINK, g).cell(HEART, -c.a, 0.02, (1.3 * g * beat).max(0.01), 0.0).cell(HEART, c.a, 0.02, (1.3 * g * beat).max(0.01), 0.0);
        // an arrow, from the middle of the screen into it
        let x = c.inn * mix(4.6, 0.2, go(t, 0.75, 1.1)) + 0.05 * wob(t - 1.1, 7.0, 4.0);
        s.ink(CREAM, win(t, 0.7, 3.9, 0.1)).line((x - 0.4 * c.inn, 0.0), (x + 0.6 * c.inn, -0.2), 0.045);
        for v in [0.36, 0.5, 0.64f32] {
            s.line((x + v * c.inn, -0.03 - 0.2 * v), (x + (v + 0.12) * c.inn, -0.2 - 0.2 * v), 0.035).line((x + v * c.inn, -0.03 - 0.2 * v), (x + (v + 0.16) * c.inn, 0.08 - 0.2 * v), 0.035);
        }
        s.hits(c, t, 1.1, 0.8);
    }),
    s("smooching", "hôn gió", "kissy loving happy winking", 4.4, |s, t, c| {
        let k = t % 2.2;
        let puck = win(k, 0.4, 1.0, 0.14);
        s.both(|p, _| p.arc((0.0, -0.1), 0.44, 0.3, 10.0, 170.0, 8, T));
        s.look(0.0, -0.18);
        // lips
        let r = mix(0.9, 1.25, puck);
        s.ink(RED, 1.0).oval(-0.13, 0.56, 0.2 * r, 0.11 * r, 16.0).oval(0.13, 0.56, 0.2 * r, 0.11 * r, -16.0).oval(0.0, 0.68, 0.2 * r, 0.1 * r, 0.0).flow(0.04);
        s.ink(BLACK, 1.0).line((-0.2 * (1.0 - 0.6 * puck), 0.61), (0.2 * (1.0 - 0.6 * puck), 0.61), 0.02 + 0.03 * puck);
        let u = (k - 0.86) / 1.25;
        s.ink(PINK, win(u, 0.0, 1.0, 0.16)).cell(HEART, c.inn * 1.5 * u + 0.12 * osc(u, 1.5), 0.5 - 1.5 * u, (0.34 + 0.4 * u).max(0.01), 12.0 * osc(u, 1.2));
        s.pose.bs = 1.0 + 0.03 * puck;
    }),
    s("heartline", "nhịp tim", "loving embarrassed surprised work", 5.0, |s, t, c| {
        s.tint(GREEN);
        beat_line(s, t, c, |u| u);
    }),
    s("flatline", "đứng tim", "shocked bad sad", 5.2, |s, t, c| {
        let dead = t > 1.5 && t < 3.2;
        s.tint(if dead { RED } else { GREEN });
        let k = 1.0 - win(t, 1.2, 3.2, 0.12);
        beat_line(s, t, c, |u| u * k);
        s.hits(c, t, 3.2, 1.0);
        s.up(0.5 * hop((t - 3.2) / 0.4));
        s.ink(GOLD, win(t, 3.14, 3.4, 0.05)).cell(18, -c.a * 1.1, -0.7, 0.5, 10.0).cell(18, c.a * 1.1, -0.7, 0.5, 10.0);
    }),
    s("wipers", "cần gạt nước", "rain sad work", 5.0, |s, t, c| {
        let a = 62.0 * (std::f32::consts::TAU * 0.6 * t).cos();
        s.pose.lid = [0.15; 2];
        s.ink(SKY, 0.9 * win(t, 0.1, 4.8, 0.3));
        for k in 0..10 {
            let f = k as f32;
            let (x, y) = ((dice(f) * 2.0 - 1.0) * (c.a + 0.7), dice(f + 40.0) * 1.7 - 0.95);
            // (wiped off as the blade goes by, and a new one after a while)
            let q = if x < 0.0 { -c.a } else { c.a };
            let at = ((x - q) / (1.15 - y)).atan().to_degrees();
            let ph = (at / 62.0).clamp(-1.0, 1.0).acos() / std::f32::consts::TAU;
            let since = [ph, 1.0 - ph].into_iter().map(|p| (0.6 * t - p).rem_euclid(1.0)).fold(1.0f32, f32::min);
            s.dot(x, y + 0.1 * since, 0.1 * go(since, 0.1, 0.5));
        }
        s.ink(GREY, 1.0);
        for q in [-c.a, c.a] {
            let d = dir(a - 90.0);
            s.line((q, 1.2), (q + 1.9 * d.0, 1.2 + 1.9 * d.1), 0.05);
        }
    }),
    s("curtains", "kéo rèm", "new night party funny", 5.0, |s, t, c| {
        let k = go(t, 0.2, 1.0) * (1.0 - go(t, 2.2, 3.0));
        let w = c.a + 1.7;
        for q in [-1.0, 1.0f32] {
            for n in 0..7 {
                let f = n as f32;
                let x = q * (w - w * k * (1.0 - f / 6.0) + 0.1 + 0.4 * (1.0 - k) * (f / 6.0));
                s.ink(if n % 2 == 0 { [0.72, 0.1, 0.15] } else { [0.52, 0.05, 0.1] }, 1.0).slab(x, 0.0, mix(0.1, w / 10.0, k), 2.0, 0.08, 1.4 * osc(t, 0.6) * q);
            }
        }
        if t > 2.2 {
            s.size(1.0 + 0.12 * ring(t - 3.0, 1.8, 4.0), 1.0 + 0.12 * ring(t - 3.0, 1.8, 4.0));
        }
    }),
    s("blinds", "kéo mành", "sleepy winking night bored", 4.4, |s, t, _| {
        let k = win(t, 0.4, 1.8, 0.35) + win(t, 2.4, 3.9, 0.35);
        s.both(|p, _| {
            for n in 0..6 {
                let y = -0.55 + 0.22 * n as f32;
                let w = (1.0 - (y / 0.72) * (y / 0.72)).max(0.0).sqrt() * 0.44;
                p.line((-w, y), (w, y), mix(0.15, 0.035, k));
            }
            p.flow = 0.04;
        });
    }),
    s("pondering", "gợn nước", "relaxed thinking sad rain", 5.0, |s, t, c| {
        let _ = c;
        for (n, at) in [0.2, 1.7, 3.0].into_iter().enumerate() {
            let x = [0.0, -0.7, 0.8][n];
            let u = t - at;
            if (0.0..0.4).contains(&u) {
                s.ink(SKY, 1.0).cell(DROP, x, -1.4 + 1.5 * (u / 0.4).powi(2), 0.3, 0.0);
            }
            for k in 0..3 {
                let v = (u - 0.4 - 0.2 * k as f32) / 1.3;
                if (0.0..1.0).contains(&v) {
                    s.ink(SKY, 0.8 * (1.0 - v)).frame(x, 0.12, 1.7 * v, 0.95 * v, 3.0, 0.06);
                }
            }
        }
        s.look(0.0, 0.06 * osc(t, 0.5));
        s.pose.lid = [0.22; 2];
    }),
    s("spidey", "nhện đu tơ", "shocked play silly night", 5.4, |s, t, c| {
        let n = usize::from(c.inn > 0.0);
        let q = c.a * c.inn;
        let y = 0.5 * go(t, 0.3, 1.2) - 0.7 * go(t, 2.0, 2.6) + 0.5 * go(t, 3.0, 3.6) - 0.3 * go(t, 4.4, 5.0) + 0.05 * osc(t, 1.7);
        let g = win(t, 0.1, 5.2, 0.3);
        s.eye[n].pill((0.0, y), mix(0.5, 0.36, g), mix(0.69, 0.4, g));
        s.eye[1 - n].plain();
        s.eye[1 - n].shift(0.16 * c.inn, 0.2 * y);
        s.ink(GREY, g).line((q, -2.0), (q, y - 0.36), 0.025);
        s.ink(WHITE, g);
        for k in 0..6 {
            let r = if k < 3 { -1.0 } else { 1.0 };
            let v = 0.5 * ((k % 3) as f32 - 1.0) + 0.1 * (t * 9.0 + k as f32).sin();
            s.line((q + r * 0.3, y + 0.3 * v), (q + r * 0.62, y + v - 0.16), 0.04).line((q + r * 0.62, y + v - 0.16), (q + r * 0.78, y + v + 0.14), 0.035);
        }
    }),
    s("crabby", "cua kẹp", "angry play silly delicious", 5.0, |s, t, c| {
        s.tint([1.0, 0.72, 0.56]);
        let side = (t * 1.1).sin();
        s.step(0.4 * side);
        let k = 0.1 * osc(t, 1.7);
        s.both(|p, q| {
            p.dot((0.0, -0.3 + k * q), 0.36);
            p.line((0.0, -0.1), (-0.1 * q, 0.7), 0.075);
        });
        let snap = 22.0 * (0.5 + 0.5 * osc(t, 2.3));
        s.ink(ORANGE, 1.0);
        for q in [-1.0, 1.0f32] {
            let x = q * (c.a + 0.72);
            s.oval(x, 0.44, 0.24, 0.2, 0.0).line((x, 0.5), (x - q * 0.34, 0.98), 0.09);
            // a jaw on each side, bent to the other one
            for v in [-1.0, 1.0f32] {
                let (d, e) = (dir(-90.0 + v * (30.0 + snap)), dir(-90.0 + v * (snap - 22.0)));
                let m = (x + 0.36 * d.0, 0.4 + 0.36 * d.1);
                s.line((x, 0.4), m, 0.12).line(m, (m.0 + 0.3 * e.0, m.1 + 0.3 * e.1), 0.085);
            }
        }
    }),
    s("snaileyes", "ốc sên", "embarrassed confused play", 5.0, |s, t, _| {
        let up = go(t, 0.2, 1.1) * (1.0 - win(t, 2.4, 3.3, 0.12)) * (1.0 - go(t, 4.4, 4.9));
        s.both(|p, q| {
            let (x, y) = (q * 0.22 * up + 0.12 * up * osc(t + 0.2 * q, 0.5), 0.42 - 0.85 * up);
            p.pill((x, y), mix(0.5, 0.3, up.max(0.4)), mix(0.4, 0.34, up));
            p.line((x, y + 0.2), (-q * 0.12, 0.95), mix(0.3, 0.09, up));
            p.flow = 0.2;
        });
    }),
    // ---- food
    s("noodles", "húp mì", "food delicious hungry play", 5.0, |s, t, _| {
        let pull = t * 2.4;
        s.look(0.0, -0.3);
        s.both(|p, _| p.path(&[(-0.4, 0.06), (0.0, -0.22), (0.4, 0.06)], 0.12));
        s.ink(CREAM, 1.0);
        for k in 0..3 {
            let x = 0.2 * (k as f32 - 1.0);
            let p: Vec<At> = (0..=4).map(|n| { let y = 0.95 - 0.24 * n as f32; (x * (1.0 - 0.16 * n as f32) + 0.06 * (y * 7.0 + pull * 3.0 + k as f32).sin(), y) }).collect();
            s.path(&p, 0.05);
        }
        s.ink(RED, 1.0).slab(0.0, 1.16, 0.78, 0.22, 0.2, 0.0).ink(GOLD, 1.0).line((-0.7, 1.0), (0.7, 1.0), 0.035);
        for k in 0..3 {
            let u = (t * 0.6 + k as f32 / 3.0) % 1.0;
            s.ink(GREY, 0.5 * win(u, 0.0, 1.0, 0.3)).dot(0.62 * (k as f32 - 1.0) + 0.06 * (u * 8.0).sin(), 0.8 - 0.9 * u, 0.08);
        }
    }).go(Hop, 0.25),
    s("bobatea", "trà sữa", "food delicious happy play hungry", 5.2, |s, t, c| {
        s.watch(0.0, -0.36, 0.66);
        s.pose.shut = [0.55 * win(t, 0.8, 4.4, 0.3); 2];
        let on = win(t, 0.05, 5.0, 0.2);
        let y = 0.98;
        s.ink([0.8, 0.6, 0.44], on).slab(0.0, y + 0.1, 0.5, 0.46 - 0.12 * go(t, 0.8, 4.4), 0.1, 0.0);
        s.ink(WHITE, on).frame(0.0, y, 0.58, 0.6, 0.14, 0.06);
        s.ink(PINK, on).line((0.12, y + 0.3), (0.02, -0.02), 0.1);
        s.ink([0.24, 0.13, 0.1], on);
        for k in 0..4 {
            let u = (t * 1.25 + 0.25 * k as f32) % 1.0;
            if t > 0.8 && t < 4.4 {
                s.dot(mix(0.12, 0.03, u), mix(y + 0.3, 0.02, u), 0.072);
            }
        }
        for k in 0..5 {
            s.dot(-0.36 + 0.18 * k as f32, y + 0.42 - 0.05 * (k % 2) as f32, 0.09);
        }
        let _ = c;
    }),
    s("icecream", "kem chảy", "food delicious hot happy hungry", 5.2, |s, t, c| {
        let m = go(t, 0.8, 4.0);
        s.col = [[1.0, 0.72, 0.8], [0.72, 1.0, 0.86]];
        s.both(|p, q| {
            p.dot((0.0, -0.2 + 0.1 * m), 0.44 - 0.07 * m);
            for (k, x) in [-0.3, 0.04, 0.32].into_iter().enumerate() {
                let r = 0.12 - 0.01 * k as f32;
                let l = 0.4 * go(m, 0.1 * k as f32, 1.0) * (0.7 + 0.3 * dice(k as f32 + q));
                p.line((x, 0.08), (x, 0.12 + l), r);
            }
            p.flow = 0.12;
        });
        for q in [-c.a, c.a] {
            s.ink([0.9, 0.62, 0.3], win(t, 0.05, 5.0, 0.2)).path(&[(q - 0.3, 0.2), (q, 0.92), (q + 0.3, 0.2)], 0.075).line((q, 0.24), (q, 0.72), 0.12);
        }
    }),
    s("birthday", "sinh nhật", "party happy food loving", 5.6, |s, t, c| {
        let out = go(t, 3.0, 3.2);
        s.watch(0.0, -0.5 + 0.06 * win(t, 2.2, 3.0, 0.3), 0.6);
        arches(s, -0.5, go(t, 3.2, 3.45));
        let on = go(t, 0.1, 0.5);
        s.ink(PINK, on).slab(0.0, 0.98, 0.78, 0.22, 0.1, 0.0);
        s.ink(WHITE, on).line((-0.7, 0.8), (0.7, 0.8), 0.09);
        for (k, x) in [-0.4, 0.0, 0.4].into_iter().enumerate() {
            s.ink([SKY, GOLD, MINT][k], on).line((x, 0.44), (x, 0.7), 0.05);
            s.ink(ORANGE, on * (1.0 - out)).cell(DROP, x - 0.1 * c.inn * win(t, 2.8, 3.2, 0.1), 0.28, 0.26 * (1.0 + 0.1 * osc(t + 0.2 * k as f32, 5.0)), 0.0);
        }
        s.pose.bs = 1.0 + 0.05 * win(t, 2.0, 2.9, 0.3);
        burst(s, -c.a * 1.1, -0.3, (t - 3.3) / 1.2, 1.0, 9, GOLD);
        burst(s, c.a * 1.1, -0.3, (t - 3.5) / 1.2, 1.0, 9, PINK);
    }).wide(),
    s("coffee", "uống cà phê", "morning food work sleepy", 5.0, |s, t, c| {
        let sip = win(t, 1.4, 2.6, 0.3);
        let awake = go(t, 2.7, 2.85);
        s.pose.lid = [0.62 * (1.0 - awake); 2];
        let k = 0.72 * (1.0 + 0.3 * awake + 0.16 * ring(t - 2.85, 2.2, 3.0) * awake);
        s.watch(0.0, -0.34, k);
        let y = 0.86 - 0.42 * sip;
        s.ink(WHITE, win(t, 0.05, 4.8, 0.2)).slab(0.0, y, 0.42, 0.32, 0.12, -9.0 * sip * c.inn).frame(0.5 * c.inn, y, 0.2, 0.18, 0.18, 0.08);
        for n in 0..3 {
            let u = (t * 0.7 + n as f32 / 3.0) % 1.0;
            s.ink(GREY, 0.7 * win(u, 0.0, 1.0, 0.3) * (1.0 - sip)).dot(0.24 * (n as f32 - 1.0) + 0.06 * (u * 7.0).sin(), y - 0.4 - 0.6 * u, 0.06 + 0.03 * u);
        }
        s.kicks(c, t, 2.8, 0.8);
    }),
    s("panflip", "xóc chảo", "food play delicious silly", 4.8, |s, t, c| {
        let u = (t % 1.6 - 0.35) / 1.0;
        let y = -1.15 * hop(u);
        let a = 180.0 * go(u, 0.05, 0.95);
        s.both(|p, _| {
            p.pill((0.0, 0.0), 0.5, 0.22);
            p.turn(a);
            p.shift(0.0, 0.42 + y);
        });
        s.tint(CREAM);
        let dip = 0.1 * win(t % 1.6, 0.18, 0.5, 0.12);
        s.ink([0.42, 0.44, 0.5], 1.0).line((-c.a - 0.6, 0.86 + dip), (c.a + 0.6, 0.86 + dip), 0.12).line((c.inn * (c.a + 0.6), 0.86 + dip), (c.inn * (c.a + 1.6), 0.6 + dip), 0.08);
        s.up(-0.1 * win(t % 1.6, 0.2, 0.45, 0.1));
    }),
    // ---- presents and feasts
    s("unboxing", "mở quà", "surprised happy party new loving", 5.0, |s, t, c| {
        let open = go(t, 1.7, 1.95);
        let sh = 3.0 * osc(t, 6.0) * win(t, 0.8, 1.7, 0.2);
        s.watch(0.0, -0.44, 0.6 + 0.16 * open);
        let on = win(t, 0.05, 4.8, 0.2);
        s.ink(RED, on).slab(0.0, 0.94, 0.52, 0.34, 0.05, sh).ink(GOLD, on).slab(0.0, 0.94, 0.09, 0.34, 0.02, sh);
        let l = (0.5 * open * c.inn, 0.54 - 0.3 * hop(open * 0.9) + 0.32 * go(t, 2.0, 2.4) * open);
        s.ink([0.86, 0.14, 0.14], on).slab(l.0 * 1.7, l.1, 0.6, 0.11, 0.04, sh + 40.0 * open * c.inn);
        let y = 0.7 - 0.8 * go(t, 1.8, 2.4);
        s.ink(PINK, open).cell(HEART, 0.0, y, 0.66 * open * (1.0 + 0.08 * osc(t, 1.6)), 0.0);
        s.kicks(c, t, 1.72, 0.7);
    }),
    s("balloons", "bóng bay", "party happy play loving", 5.4, |s, t, c| {
        s.col = [RED, SKY];
        let pop = t > 3.0 && t < 4.4;
        for (n, q) in [(0, -c.a), (1, c.a)] {
            let y = -0.24 * go(t, 0.3, 2.4) + 0.06 * osc(t + 0.4 * n as f32, 0.6);
            let x = 0.08 * osc(t + 0.5 * n as f32, 0.4);
            if n == usize::from(c.inn > 0.0) && pop {
                s.hide(n);
                burst(s, q, y, (t - 3.0) / 0.7, 0.8, 9, s.col[n]);
                continue;
            }
            s.eye[n].pill((x, y - 0.06), 0.46, 0.58);
            s.eye[n].line((x, y + 0.52), (x, y + 0.6), 0.07);
            s.ink(GREY, 0.8 * win(t, 0.1, 5.2, 0.2)).path(&[(q + x, y + 0.64), (q + 0.07, y + 1.0), (q - 0.05, y + 1.5)], 0.025);
            s.ink(WHITE, 0.6 * win(t, 0.1, 5.2, 0.2)).oval(q + x - 0.18, y - 0.3, 0.07, 0.13, 24.0);
        }
        s.hits(c, t, 3.0, 0.7);
    }),
    s("umbrella", "che ô", "rain relaxed confident sad", 5.2, |s, t, c| {
        let g = go(t, 0.5, 0.9);
        let w = (c.a + 0.6) * g;
        let on = win(t, 0.3, 5.0, 0.15);
        s.ink(SKY, 0.9 * win(t, 0.05, 5.0, 0.3));
        for k in 0..12 {
            let f = k as f32;
            let u = (t * 1.5 + dice(f)) % 1.0;
            let x = (dice(f + 7.0) * 2.0 - 1.0) * (c.a + 1.5);
            // (under it stays dry)
            let end = if x.abs() < w { -1.0 } else { 1.5 };
            let y = -1.7 + 3.2 * u;
            if y < end {
                s.line((x, y), (x, y + 0.24), 0.04);
            }
        }
        s.ink(RED, on);
        for k in 0..8 {
            let v = k as f32 / 7.4;
            s.line((-w * (1.0 - v * v).sqrt(), -0.5 - 0.7 * g * v), (w * (1.0 - v * v).sqrt(), -0.5 - 0.7 * g * v), 0.075 * g);
        }
        s.flow(0.07);
        s.ink([0.76, 0.14, 0.14], on).arc(0.0, -0.46, w * 0.42, 0.72 * g, 200.0, 340.0, 6, 0.03).ink(GREY, on).line((0.0, -1.2 * g), (0.0, 0.9 * g), 0.045);
        s.watch(0.0, 0.26, 0.72);
        s.look(0.0, 0.03 * osc(t, 0.6));
    }),
    s("lanterns", "đèn lồng", "party night happy", 5.0, |s, t, c| {
        for (n, q) in [(0, -c.a), (1, c.a)] {
            let a = 9.0 * osc(t + 0.3 * n as f32, 0.4);
            let d = dir(90.0 + a);
            let (x, y) = (1.5 * d.0, 1.5 * d.1 - 1.5);
            s.col[n] = [1.0, 0.3 + 0.05 * osc(t + n as f32, 2.6), 0.2];
            s.eye[n].pill((x, y), 0.54, 0.46);
            s.ink(GOLD, 1.0).line((q + x - 0.24, y - 0.5), (q + x + 0.24, y - 0.5), 0.06).line((q + x - 0.24, y + 0.5), (q + x + 0.24, y + 0.5), 0.06).line((q, -2.0), (q + x, y - 0.54), 0.025).line((q + x, y + 0.56), (q + x * 1.3, y + 0.9), 0.045);
            s.ink([1.0, 0.62, 0.3], 0.55).oval(q + x, y, 0.22, 0.42, a);
        }
    }),
    s("luckymoney", "lì xì", "money party happy ok loving", 5.0, |s, t, c| {
        let g = go(t, 0.1, 0.45);
        for (n, q) in [(0, -c.a), (1, c.a)] {
            let u = go(t, 1.2 + 0.4 * n as f32, 1.7 + 0.4 * n as f32) * (1.0 - go(t, 4.2, 4.6));
            s.hide(n);
            s.ink(GREEN, u).slab(q, -0.18 - 0.52 * u, 0.32, 0.4, 0.04, 3.0 * osc(t, 0.8));
            s.ink(RED, g).slab(q, 0.12, 0.46, 0.62, 0.07, 0.0);
            s.ink([0.78, 0.1, 0.12], g).line((q - 0.36, -0.36), (q, -0.14), 0.05).line((q + 0.36, -0.36), (q, -0.14), 0.05);
            s.ink(GOLD, g).dot(q, 0.16, 0.18);
        }
        s.up(0.16 * hop((t % 1.25) / 0.4));
    }),
    s("xmastree", "cây thông", "party cold happy night", 5.2, |s, t, c| {
        s.tint([0.2, 0.72, 0.36]);
        let g = go(t, 0.05, 0.5);
        s.both(|p, _| {
            for (y, w) in [(-0.42, 0.2), (-0.08, 0.34), (0.28, 0.46)] {
                p.path(&[(-w * g, y + 0.24), (0.0, y - 0.2 * g), (w * g, y + 0.24), (-w * g, y + 0.24)], 0.09);
            }
            p.flow = 0.06;
        });
        for q in [-c.a, c.a] {
            s.ink([0.55, 0.36, 0.2], g).line((q, 0.66), (q, 0.86), 0.09);
            s.ink(GOLD, g).cell(STAR, q, -0.86, 0.42 * (1.0 + 0.1 * osc(t, 1.3)), 0.0);
        }
        for (k, (x, y)) in [(-0.1, -0.24), (0.14, 0.08), (-0.22, 0.18), (0.26, 0.42), (-0.06, 0.46)].into_iter().enumerate() {
            let on = 0.35 + 0.65 * (osc(t + 0.25 * k as f32, 1.1) * 3.0).clamp(0.0, 1.0);
            s.ink([RED, GOLD, SKY, PINK, WHITE][k], g * on).dot(-c.a + x, y, 0.06).dot(c.a - x, y, 0.06);
        }
    }),
    s("snowman", "người tuyết", "cold party happy play", 5.0, |s, t, c| {
        s.both(|p, _| {
            p.dot((0.0, 0.34), 0.44);
            p.dot((0.0, -0.3), 0.3);
            p.flow = 0.04;
        });
        let a = 0.08 * osc(t, 1.0);
        for q in [-c.a, c.a] {
            s.ink([0.3, 0.32, 0.38], 1.0).slab(q, -0.62, 0.34, 0.045, 0.04, 0.0).slab(q, -0.78, 0.2, 0.17, 0.04, 0.0);
            s.ink(BLACK, 1.0).dot(q - 0.1, -0.36, 0.045).dot(q + 0.1, -0.36, 0.045).dot(q, 0.2, 0.05).dot(q, 0.42, 0.05);
            s.ink(ORANGE, 1.0).line((q, -0.25), (q + 0.17 * c.inn, -0.23), 0.045);
            s.ink([0.55, 0.36, 0.2], 1.0).line((q - 0.36, 0.2), (q - 0.66, 0.02 + a), 0.03).line((q + 0.36, 0.2), (q + 0.66, 0.02 - a), 0.03);
        }
    }).go(Hop, 0.25),
];

/// the middle of the eyes of what is played now
fn c_of(s: &Sheet) -> f32 {
    s.apart()
}

/// a line through both eyes, with the heart's jumps running along it
fn beat_line(s: &mut Sheet, t: f32, c: &Cue, amp: impl Fn(f32) -> f32) {
    let w = c.a + 0.75;
    let y = |x: f32| {
        // three jumps, one after the other
        let u = (x + 6.0 - t * 1.9).rem_euclid(1.9);
        let v = if u < 0.12 { -0.2 * u / 0.12 } else if u < 0.26 { mix(-0.2, 0.86, (u - 0.12) / 0.14) } else if u < 0.44 { mix(0.86, -0.5, (u - 0.26) / 0.18) } else if u < 0.58 { mix(-0.5, 0.0, (u - 0.44) / 0.14) } else { 0.0 };
        -amp(v)
    };
    for n in 0..2 {
        let q = if n == 0 { -c.a } else { c.a };
        let from = if n == 0 { -w } else { 0.0 };
        let p: Vec<At> = (0..=12).map(|k| { let x = from + w * k as f32 / 12.0; (x - q, y(x)) }).collect();
        s.eye[n].path(&p, 0.075);
    }
}
