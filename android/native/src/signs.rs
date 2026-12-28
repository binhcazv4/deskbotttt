//! Eyes that become a sign: brows, glasses, brackets, digits. Most of them stay
//! as they are and only breathe (scenes.rs says how they are drawn).
use crate::feel::{Go::*, Mark::*};
use crate::scenes::*;

const fn s(name: &'static str, vi: &'static str, fits: &'static str, draw: fn(&mut Sheet, f32, &Cue)) -> Scene {
    Scene::new(name, vi, fits, 0.0, draw)
}

pub static ALL: [Scene; 55] = [
    // ---- strokes
    s("lashes", "làm duyên", "kissy embarrassed winking play", |s, t, _| {
        let k = 1.0 + 0.16 * win(t % 2.6, 0.4, 0.62, 0.09) + 0.16 * win(t % 2.6, 0.74, 0.96, 0.09);
        s.both(|p, _| {
            p.arc((0.0, -0.16), 0.5, 0.4, 172.0, 8.0, 8, T);
            for a in [40.0, 90.0, 140.0f32] {
                let d = dir(a);
                p.line((0.5 * d.0, -0.16 + 0.4 * d.1), (0.78 * k * d.0, -0.16 + 0.76 * k * d.1), 0.07);
            }
        });
    }).go(Sway, 0.4),
    s("teetee", "khóc chữ T", "crying sad", |s, t, c| {
        s.both(|p, _| {
            p.line((-0.5, -0.46), (0.5, -0.46), T);
            p.line((0.0, -0.46), (0.0, 0.5), T);
        });
        s.ink(SKY, 1.0);
        for k in 0..4 {
            let u = (t * 0.95 + k as f32 * 0.25) % 1.0;
            s.cell(DROP, if k % 2 == 0 { -c.a } else { c.a }, 0.5 + 0.8 * u * u, 0.5 * win(u, 0.0, 1.0, 0.16), 0.0);
        }
    }).go(Sob, 0.6),
    s("equals", "cạn lời", "neutral confused bad", |s, t, _| {
        let gap = 0.2 * (1.0 - 0.95 * win(t % 3.1, 1.4, 1.74, 0.13));
        s.both(|p, _| {
            p.line((-0.46, -gap), (0.46, -gap), 0.11);
            p.line((-0.46, gap), (0.46, gap), 0.11);
        });
    }),
    s("worried", "lo sốt vó", "sad confused embarrassed bad wait", |s, _, _| s.both(|p, q| p.line((q * 0.42, 0.26), (-q * 0.34, -0.28), B))).go(Shiver, 0.35).mark(Sweat),
    s("stern", "lườm cháy", "angry", |s, _, _| s.both(|p, q| p.line((q * 0.46, -0.3), (-q * 0.36, 0.24), B))).go(Zoom, 0.8),
    s("gleeful", "khoái chí", "laughing happy funny ok play", |s, _, _| {
        s.both(|p, q| {
            p.path(&[(q * 0.46, -0.52), (-q * 0.42, -0.1), (q * 0.46, 0.26)], 0.12);
            p.line((-q * 0.42, 0.3), (q * 0.46, 0.66), 0.12);
        });
    }).go(Hop, 0.7),
    s("sidelong", "liếc xéo", "cool confused angry", |s, t, c| {
        let x = 0.1 * c.inn * win(t % 3.4, 0.9, 2.6, 0.3);
        s.both(|p, _| {
            p.path(&[(-c.inn * 0.5, -0.14), (c.inn * 0.46, -0.14), (c.inn * 0.46, 0.24)], T);
            p.shift(x, 0.0);
        });
    }),
    s("eyebrow", "nhướn mày", "winking confident cool funny play", |s, t, _| {
        let up = |a: f32| win(t % 3.0, a, a + 0.9, 0.14) + 0.5 * win(t % 3.0, a + 0.34, a + 0.6, 0.1);
        let k = [up(0.3), up(1.7)];
        s.both(|p, q| {
            let k = k[usize::from(q > 0.0)];
            p.pill((0.0, 0.2), 0.32, 0.38);
            p.line((q * 0.42, -0.36 - 0.12 * k), (-q * 0.4, -0.36 - 0.3 * k), 0.12);
        });
        s.pose.tilt = 5.0 * (k[0] - k[1]);
    }),
    s("frowning", "chau mày", "angry", |s, _, _| {
        s.both(|p, q| {
            p.pill((0.0, 0.24), 0.32, 0.34);
            p.line((q * 0.48, -0.56), (-q * 0.44, -0.22), 0.14);
        });
    }).go(Puff, 0.6).mark(Steam),
    s("whimper", "mếu máo", "sad crying", |s, t, _| {
        let k = 0.03 * osc(t, 7.0) * win(t % 2.4, 0.8, 2.2, 0.3);
        s.both(|p, q| {
            p.pill((k, 0.2), 0.34, 0.38);
            p.line((q * 0.46, -0.3), (-q * 0.38, -0.58 - k), 0.12);
        });
    }).go(Sigh, 0.4).mark(Tear),
    s("sesame", "mắt hạt mè", "neutral silly funny confused play", |s, t, _| {
        let k = 1.0 - 0.85 * win(t % 2.9, 1.9, 2.1, 0.08);
        s.both(|p, _| p.pill((0.0, 0.08), 0.15, 0.15f32.max(0.17 * k)));
    }).go(Seek, 0.45),
    s("pleased", "ưng bụng", "happy relaxed confident ok delicious", |s, _, _| s.both(|p, _| p.path(&[(-0.46, -0.26), (0.0, 0.26), (0.46, -0.26)], T))).go(Nod, 0.8),
    s("glittery", "lấp la lấp lánh", "happy surprised loving money ok", |s, t, _| {
        let k = 0.86 + 0.14 * osc(t, 1.4);
        s.tint(GOLD);
        s.both(|p, q| {
            for n in 0..3 {
                let d = dir(q * 44.0 * t + 60.0 * n as f32);
                p.line((-0.55 * k * d.0, -0.55 * k * d.1), (0.55 * k * d.0, 0.55 * k * d.1), 0.085);
            }
            p.flow = 0.3;
        });
    }).go(Hop, 0.5),
    s("hashes", "cáu tục", "angry bad", |s, _, _| {
        s.tint(RED);
        s.both(|p, _| {
            for v in [-0.19, 0.19] {
                p.line((v + 0.09, -0.5), (v - 0.09, 0.5), 0.085);
                p.line((-0.5, v), (0.5, v), 0.085);
            }
            p.flow = 0.02;
        });
    }).go(Shiver, 1.0).mark(Steam),
    s("percent", "tính lãi", "money thinking confident", |s, t, _| {
        let a = 180.0 * (go(t % 2.8, 0.8, 1.3) + go(t % 2.8, 2.1, 2.6));
        s.tint(GOLD);
        s.both(|p, _| {
            p.line((0.34, -0.5), (-0.34, 0.5), 0.09);
            for k in [0.0, 180.0] {
                let d = dir(225.0 + a + k);
                p.dot((0.47 * d.0, 0.47 * d.1), 0.18);
            }
            p.flow = 0.02;
        });
    }),
    s("fourfold", "bốn mắt", "silly confused thinking play", |s, t, _| {
        let k = go(t, 0.1, 0.5);
        s.both(|p, q| {
            for v in [-1.0, 1.0f32] {
                let x = 0.13 * k * (t * 1.7 + v * 1.4 + q).sin();
                p.dot((x, 0.37 * v * k), 0.26);
            }
            p.flow = 0.26;
        });
    }),
    s("snoring", "ngủ khò", "sleepy night", |s, t, _| {
        let k = 0.92 + 0.17 * osc(t, 0.27);
        s.both(|p, _| {
            p.path(&[(-0.38, -0.4), (0.38, -0.4), (-0.38, 0.4), (0.38, 0.4)], T);
            p.scale(k, k);
            p.flow = 0.02;
        });
    }).go(Breathe, 1.0).mark(Zzz),
    s("cackling", "cười sằng sặc", "laughing funny play", |s, t, _| {
        let k = 0.36 + 0.08 * osc(t, 4.6);
        s.both(|p, _| p.path(&[(-0.56, -k), (-0.28, k), (0.0, -k * 0.6), (0.28, k), (0.56, -k)], 0.115));
    }).go(Laugh, 1.3),
    s("topsyturvy", "lộn tùng phèo", "silly confused funny", |s, t, c| {
        let k = t % 2.6;
        let a = 180.0 * (go(k, 0.7, 1.15) + go(k, 2.0, 2.45));
        s.bare();
        s.ink(WHITE, 1.0).cell(DIGIT + 6, -c.a, 0.0, 1.45, a).cell(DIGIT + 6, c.a, 0.0, 1.45, 180.0 + a);
        s.pose.tilt = 9.0 * (win(k, 0.7, 1.15, 0.15) - win(k, 2.0, 2.45, 0.15));
    }),
    s("recoiling", "dạt ra", "surprised shocked", |s, t, _| {
        let k = ring(t % 2.2, 2.6, 3.4);
        s.both(|p, q| {
            p.path(&[(-q * 0.34, -0.46), (q * 0.42, 0.0), (-q * 0.34, 0.46)], T);
            p.shift(q * 0.16 * k, 0.0);
        });
    }).mark(Bang),
    s("framing", "ngắm nghía", "thinking neutral wait", |s, t, _| {
        let k = 0.16 * win(t % 4.0, 1.2, 3.2, 0.5);
        s.both(|p, q| {
            p.path(&[(-q * 0.24, -0.6), (q * 0.24, -0.6), (q * 0.24, 0.6), (-q * 0.24, 0.6)], 0.1);
            p.shift(-q * k, 0.0);
        });
        s.ink(WHITE, 1.0).dot(0.42 * (t * 1.9).sin() * (1.0 - 3.0 * k), 0.1 * (t * 3.1).cos(), 0.16);
    }),
    s("braces", "dân code", "thinking work confident", |s, t, _| {
        s.both(|p, q| {
            p.path(&[(-q * 0.26, -0.64), (q * 0.04, -0.52), (q * 0.04, -0.14), (q * 0.3, 0.0), (q * 0.04, 0.14), (q * 0.04, 0.52), (-q * 0.26, 0.64)], 0.095);
        });
        s.ink(MINT, win(t % 1.0, 0.0, 0.55, 0.06)).slab(0.0, 0.0, 0.06, 0.42, 0.03, 0.0);
    }),
    s("hacker", "hacker", "cool work confident", |s, t, _| {
        s.tint(GREEN);
        s.eye[0].path(&[(0.3, -0.46), (-0.34, 0.0), (0.3, 0.46)], 0.115);
        s.eye[1].line((-0.5, 0.5), (-0.16, -0.5), 0.1);
        s.eye[1].path(&[(0.08, -0.46), (0.62, 0.0), (0.08, 0.46)], 0.115);
        let k = 0.06 * win(t % 1.7, 0.2, 0.5, 0.1);
        s.eye[0].shift(-k, 0.0);
        s.eye[1].shift(k, 0.0);
    }).go(Scan, 0.25),
    s("pointing", "chỉ đường", "confident neutral new", |s, t, c| {
        let k = 0.2 * win(t % 0.9, 0.05, 0.5, 0.17);
        s.both(|p, _| {
            p.line((-0.5, 0.0), (0.46, 0.0), T);
            p.path(&[(0.1, -0.4), (0.5, 0.0), (0.1, 0.4)], T);
            p.scale(c.inn, 1.0);
            p.shift(k * c.inn, 0.0);
        });
    }),
    s("stonks", "lên đỉnh", "money confident happy ok", |s, t, _| {
        s.tint(GREEN);
        let u = t % 1.2;
        s.both(|p, _| {
            p.line((0.0, 0.55), (0.0, -0.46), T);
            p.path(&[(-0.4, -0.12), (0.0, -0.54), (0.4, -0.12)], T);
        });
        s.look(0.0, 0.16 - 0.34 * go(u, 0.0, 0.3) + 0.34 * go(u, 0.6, 1.1));
        s.up(0.35 * hop(u / 0.6));
    }).mark(Spark),
    s("slumping", "tụt dốc", "sad bad money", |s, t, _| {
        s.tint(RED);
        let u = t % 1.6;
        s.both(|p, _| {
            p.line((0.0, -0.55), (0.0, 0.46), T);
            p.path(&[(-0.4, 0.12), (0.0, 0.54), (0.4, 0.12)], T);
        });
        s.look(0.0, -0.14 + 0.32 * go(u, 0.0, 0.7) - 0.32 * go(u, 0.9, 1.5));
    }).mark(Sweat),
    s("approved", "duyệt", "ok confident happy", |s, t, _| {
        s.tint(GREEN);
        let (a, b) = (go(t, 0.12, 0.3), go(t, 0.28, 0.55));
        s.both(|p, _| {
            p.line((-0.48, 0.0), (mix(-0.48, -0.12, a), 0.38 * a), 0.15);
            p.line((-0.12, 0.38), (mix(-0.12, 0.54, b), mix(0.38, -0.42, b)), if b > 0.0 { 0.15 } else { 0.0 });
        });
        let k = 1.0 + 0.3 * wob(t - 0.5, 2.4, 6.0);
        s.size(k, k);
    }).mark(Spark),
    s("denied", "gạch bỏ", "bad angry", |s, t, _| {
        s.tint(RED);
        let (a, b) = (go(t, 0.1, 0.3), go(t, 0.36, 0.56));
        s.both(|p, _| {
            p.line((-0.46, -0.52), (mix(-0.46, 0.46, a), mix(-0.52, 0.52, a)), 0.11);
            p.line((0.46, -0.52), (mix(0.46, -0.46, b), mix(-0.52, 0.52, b)), if b > 0.0 { 0.11 } else { 0.0 });
            p.flow = 0.02;
        });
        s.look(0.13 * osc(t, 3.2) * win(t, 0.7, 1.7, 0.15), 0.0);
    }),
    s("endless", "vô cực", "thinking wait loving relaxed", |s, t, c| {
        let w = c.a + 0.6;
        let at = |a: f32| {
            let (y, x) = a.to_radians().sin_cos();
            let k = 1.0 + y * y;
            (w * x / k, 1.25 * x * y / k)
        };
        for (n, from) in [(0, 90.0), (1, -90.0f32)] {
            let m = if n == 0 { -c.a } else { c.a };
            let p = (0..=12).map(|k| at(from + 15.0 * k as f32)).map(|p| (p.0 - m, p.1)).collect::<Vec<_>>();
            s.eye[n].path(&p, 0.1);
        }
        s.ink(GOLD, 1.0);
        for k in 0..6 {
            let p = at(t * 150.0 - 8.0 * k as f32);
            s.dot(p.0, p.1, 0.17 - 0.022 * k as f32);
        }
    }),
    s("blushlines", "ngượng chín mặt", "embarrassed loving kissy", |s, t, c| {
        s.both(|p, q| {
            p.path(&[(q * 0.44, -0.44), (-q * 0.34, -0.12), (q * 0.44, 0.14)], T);
        });
        let k = 0.6 + 0.4 * (0.5 - 0.5 * (t * 2.2).cos());
        s.ink(PINK, k);
        for q in [-c.a, c.a] {
            for x in [-0.36, 0.0, 0.36f32] {
                s.line((q + x + 0.08, 0.48), (q + x - 0.08, 0.76), 0.065);
            }
        }
    }).go(Peek, 0.25),
    s("sewn", "mắt cúc áo", "silly cool night", |s, t, c| {
        s.both(|p, _| p.dot((0.0, 0.0), 0.56));
        s.ink(BLACK, 1.0);
        for q in [-c.a, c.a] {
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                s.dot(q + 0.16 * x, 0.16 * y, 0.075);
            }
        }
        s.pose.tilt = 6.0 * osc(t, 0.3);
    }),
    s("plusminus", "cộng trừ", "thinking confused money", |s, t, _| {
        let k = t % 2.4;
        let a = go(k, 0.6, 0.95) - go(k, 1.8, 2.15);
        for (n, u) in [(0, a), (1, 1.0 - a)] {
            // (the line that stands lies down on the other one)
            let d = dir(90.0 * (1.0 - u));
            s.eye[n].line((-0.48, 0.0), (0.48, 0.0), 0.14);
            s.eye[n].line((-0.48 * d.0, -0.48 * d.1), (0.48 * d.0, 0.48 * d.1), 0.14);
        }
    }),
    s("paused", "tạm dừng", "wait neutral sleepy", |s, t, _| {
        let k = 0.55 + 0.45 * win(t % 1.8, 0.0, 1.1, 0.12);
        s.tint([k; 3]);
        s.both(|p, _| {
            for x in [-0.24, 0.24] {
                p.line((x, -0.44), (x, 0.44), 0.14);
            }
            p.flow = 0.02;
        });
    }),
    s("forward", "tua nhanh", "wait work", |s, t, c| {
        let u = t * 1.8 % 1.0;
        s.both(|p, _| {
            for k in 0..3 {
                let x = -0.62 + 0.42 * (k as f32 + u);
                let r = 0.11 * win(k as f32 + u, 0.0, 3.0, 0.8);
                p.path(&[(x - 0.16, -0.4), (x + 0.16, 0.0), (x - 0.16, 0.4)], r);
            }
            p.scale(c.inn, 1.0);
            p.flow = 0.02;
        });
    }),
    s("booting", "khởi động", "morning work new", |s, t, _| {
        let k = go(t, 0.1, 0.8);
        s.tint(MINT);
        s.both(|p, _| {
            p.arc((0.0, 0.06), 0.5, 0.5, -60.0, -60.0 + 300.0 * k, 11, 0.09);
            p.line((0.0, -0.56 * k), (0.0, -0.06), 0.09);
            p.flow = 0.02;
        });
        let v = 1.0 + 0.2 * wob(t - 0.75, 2.2, 5.0);
        s.size(v, v);
    }),
    s("asking", "hỏi chấm", "confused thinking", |s, t, c| {
        s.bare();
        s.ink(WHITE, 1.0);
        for (q, w) in [(-c.a, 0.0), (c.a, 0.6)] {
            s.cell(ASK, q, 0.07 * (t * 3.0 + w).sin(), 1.5, 11.0 * (t * 2.0 + w * 2.0).sin());
        }
    }),
    s("exclaiming", "chấm than", "surprised shocked new", |s, t, c| {
        let k = 1.0 + 0.5 * ring(t % 1.9, 2.8, 5.0);
        s.bare();
        s.ink(WHITE, 1.0).cell(BANG, -c.a, 0.0, 1.5 * k.max(0.6), -5.0).cell(BANG, c.a, 0.0, 1.5 * k.max(0.6), 5.0);
        s.up(0.4 * hop(t % 1.9 / 0.3));
    }),
    // ---- worn
    s("bookworm", "mọt sách", "thinking work confident play", |s, t, c| {
        // they slide down, and are pushed up again
        let k = t % 3.6;
        let y = 0.3 * go(k, 0.4, 2.2) * (1.0 - go(k, 2.3, 2.5));
        s.both(|p, _| p.pill((0.0, 0.0), 0.32, 0.46));
        s.shut(0.45 * win(k, 1.6, 2.4, 0.2));
        s.ink(WHITE, 1.0);
        for q in [-c.a, c.a] {
            s.frame(q, y, 0.74, 0.66, 0.36, 0.1);
        }
        s.line((-c.a + 0.74, y - 0.1), (c.a - 0.74, y - 0.1), 0.05);
        s.ink(SKY, 0.9 * win(k, 2.45, 3.0, 0.12)).line((c.a - 0.36, y + 0.3), (c.a - 0.06, y - 0.36), 0.07);
        s.pose.tilt = -3.0 * win(k, 2.25, 2.6, 0.1);
    }),
    s("shades", "ngầu lòi", "cool confident winking ok play", |s, t, c| {
        let on = go(t, 0.5, 0.75);
        let y = -2.6 * (1.0 - go(t, 0.15, 0.75)) + 0.14 * wob(t - 0.75, 2.0, 5.0) + 0.05 * osc(t, 0.9) * go(t, 1.6, 2.0);
        // (nothing is seen of the eyes behind them)
        s.both(|p, _| p.pill((0.0, 0.06 * on), mix(0.5, 0.44, on), mix(0.69, 0.3, on)));
        s.ink([0.42, 0.45, 0.52], 1.0);
        for q in [-c.a, c.a] {
            s.slab(q, y + 0.06, 0.92, 0.66, 0.36, 0.0);
        }
        s.slab(0.0, y - 0.38, c.a + 0.76, 0.13, 0.08, 0.0);
        s.ink([0.07, 0.08, 0.1], 1.0);
        for q in [-c.a, c.a] {
            s.slab(q, y + 0.06, 0.82, 0.56, 0.3, 0.0);
        }
        let x = mix(-2.0, 2.4, (t % 2.8 - 1.1).clamp(0.0, 0.8) / 0.8);
        for q in [-c.a, c.a] {
            s.ink(WHITE, 0.85 * (1.0 - ((x - q).abs() / 0.6).min(1.0)));
            s.line((x - 0.1, y + 0.36), (x + 0.12, y - 0.26), 0.08).line((x + 0.16, y + 0.3), (x + 0.3, y - 0.1), 0.035);
        }
        s.pose.tilt = 0.0;
    }),
    s("monocle", "quý ông", "confident cool confused", |s, t, c| {
        let n = usize::from(c.inn > 0.0);
        s.eye[1 - n].pill((0.0, 0.1), 0.42, 0.3);
        s.eye[1 - n].line((-0.4, -0.5), (0.4, -0.5), 0.1);
        s.eye[n].pill((0.0, 0.0), 0.36, 0.5);
        let x = c.inn * c.a;
        s.ink(GOLD, 1.0).frame(x, 0.0, 0.74, 0.74, 0.74, 0.11);
        for k in 0..6 {
            let u = k as f32 / 5.0;
            s.dot(x + c.inn * (0.74 - 0.1 * u + 0.05 * (t * 1.6).sin() * u), 0.24 + 0.98 * u, 0.045);
        }
    }).go(Breathe, 1.0),
    s("pirate", "cướp biển", "cool funny confident play", |s, t, c| {
        let n = usize::from(c.inn > 0.0);
        s.hide(n);
        let x = c.a * c.inn;
        s.ink([0.38, 0.39, 0.45], 1.0).line((x + 1.1 * c.inn, 0.5), (-x - 0.9 * c.inn, -1.2), 0.055);
        s.slab(x, 0.08, 0.62, 0.6, 0.34, 0.0);
        s.ink([0.13, 0.13, 0.16], 1.0).slab(x, 0.08, 0.53, 0.51, 0.28, 0.0);
        // (its other eye narrows)
        let k = win(t % 2.7, 1.5, 2.2, 0.15);
        s.eye[1 - n].pill((0.1 * c.inn * osc(t, 0.4), 0.04), 0.48, mix(0.62, 0.3, k));
        s.pose.tilt = -4.0 * c.inn * k;
    }),
    s("burglar", "đạo chích", "winking funny cool night play", |s, t, c| {
        s.bare();
        let y = 0.05 * osc(t, 0.5);
        s.ink([0.27, 0.28, 0.33], 1.0).slab(0.0, 0.0, c.a + 0.82, 0.68, 0.54, 0.0);
        // (the knot's ends)
        s.line((c.a + 0.6, 0.0), (c.a + 1.25, -0.36 + y), 0.13).line((c.a + 0.6, 0.0), (c.a + 1.15, 0.34 + y), 0.13);
        s.ink(BLACK, 1.0);
        for q in [-c.a, c.a] {
            s.oval(q, 0.0, 0.58, 0.56, 0.0);
        }
        // there, there, is anybody coming?
        let k = t % 2.4;
        let x = 0.2 * (go(k, 0.1, 0.24) - 2.0 * go(k, 0.9, 1.04) + go(k, 1.8, 1.94));
        let h = 0.36 * (1.0 - 0.9 * win(k, 2.05, 2.22, 0.06));
        s.ink(WHITE, 1.0).oval(-c.a + x, 0.0, 0.28, h, 0.0).oval(c.a + x, 0.0, 0.28, h, 0.0);
    }),
    s("bandaged", "ăn đòn", "sad bad crying", |s, t, c| {
        let n = usize::from(c.inn > 0.0);
        let q = if n == 1 { 1.0 } else { -1.0 };
        s.hide(n);
        s.eye[1 - n].path(&[(-q * 0.44, -0.42), (q * 0.36, 0.0), (-q * 0.44, 0.42)], T);
        let x = c.a * c.inn;
        s.ink(CREAM, 1.0).slab(x, 0.0, 0.66, 0.2, 0.18, 42.0).slab(x, 0.0, 0.66, 0.2, 0.18, -42.0);
        s.ink([0.86, 0.68, 0.48], 1.0).slab(x, 0.0, 0.17, 0.17, 0.05, 45.0);
        s.look(0.02 * osc(t, 5.0) * win(t % 2.0, 0.6, 1.4, 0.2), 0.0);
    }).go(Sigh, 0.4).mark(Tear),
    s("partyhat", "đội mũ tiệc", "happy party ok funny", |s, t, _| {
        s.both(|p, _| p.arc((0.0, 0.3), 0.48, 0.52, 190.0, 350.0, 8, T));
        s.look(0.0, 0.32);
        let y = -0.62 + 0.1 * osc(t, 1.9).abs();
        s.ink(PINK, 1.0).path(&[(-0.44, y), (0.0, y - 0.8), (0.44, y), (-0.44, y)], 0.12).line((0.0, y - 0.42), (0.0, y - 0.1), 0.24);
        s.ink(GOLD, 1.0).dot(0.0, y - 0.84, 0.16).line((-0.3, y - 0.16), (0.24, y - 0.38), 0.05);
    }).go(Sway, 0.8).mark(Spark),
    s("haloed", "vô tội vạ", "embarrassed winking relaxed", |s, t, c| {
        let y = -1.08 + 0.05 * osc(t, 0.6);
        s.both(|p, _| p.pill((0.0, 0.0), 0.5, 0.56));
        s.ink(GOLD, 1.0).frame(0.0, y, c.a * 0.9, 0.2, 0.2, 0.1);
        s.look(0.0, 0.2 - 0.14 * win(t % 3.4, 1.6, 2.8, 0.3));
    }).go(Breathe, 1.0),
    s("devilish", "quỷ nhỏ", "winking angry funny cool play", |s, t, _| {
        s.tint(RED);
        s.both(|p, q| {
            p.line((q * 0.5, -0.4), (-q * 0.42, 0.12), 0.09);
            p.line((q * 0.34, -0.1), (-q * 0.1, 0.12), 0.24);
            p.line((q * 0.44, 0.14), (-q * 0.3, 0.2), 0.12);
            p.flow = 0.1;
        });
        s.look(0.0, 0.2);
        let k = 0.06 * osc(t, 1.2);
        s.ink(RED, 1.0);
        for q in [-1.0, 1.0f32] {
            s.line((q * 0.56, -0.6), (q * 0.8, -0.9), 0.17).line((q * 0.8, -0.9), (q * (0.78 + k), -1.2), 0.11).line((q * (0.78 + k), -1.2), (q * (0.62 + k), -1.42), 0.05);
        }
        s.flow(0.08);
    }).go(Sway, 0.5),
    s("crowned", "đăng quang", "confident happy ok money", |s, t, _| {
        let y = -0.72 - 1.4 * (1.0 - go(t, 0.1, 0.55)) + 0.06 * osc(t, 0.5);
        s.both(|p, _| p.pill((0.0, 0.0), 0.5, 0.4));
        s.look(0.0, 0.32);
        s.ink(GOLD, 1.0).path(&[(-0.62, y), (-0.7, y - 0.56), (-0.32, y - 0.24), (0.0, y - 0.66), (0.32, y - 0.24), (0.7, y - 0.56), (0.62, y), (-0.62, y)], 0.1);
        s.line((-0.5, y - 0.12), (0.5, y - 0.12), 0.14);
        s.ink(RED, 1.0).dot(0.0, y - 0.1, 0.1);
    }).go(Nod, 0.3).mark(Spark),
    s("nightcap", "mũ ngủ", "sleepy night relaxed", |s, t, c| {
        s.both(|p, _| p.arc((0.0, -0.1), 0.46, 0.34, 10.0, 170.0, 8, T));
        s.look(0.0, 0.26);
        let k = 0.1 * osc(t, 0.35);
        s.ink(BLUE, 1.0).path(&[(-0.7, -0.62), (-0.2, -1.1), (0.5, -1.16), (1.2, -0.8 + k)], 0.17).line((-0.72, -0.62), (0.72, -0.62), 0.16).line((-0.3, -0.86), (0.4, -0.92), 0.24);
        s.flow(0.16);
        s.ink(WHITE, 1.0).dot(1.3, -0.66 + k, 0.2).line((-0.86, -0.52), (0.86, -0.52), 0.1);
        if c.inn < 0.0 {
            s.more.iter_mut().flat_map(|l| &mut l.p).for_each(|p| (p.c.0, p.rot) = (-p.c.0, -p.rot));
        }
    }).go(Breathe, 1.4).mark(Zzz),
    s("chef", "đầu bếp", "delicious food confident hungry", |s, t, _| {
        let k = 0.05 * osc(t, 1.1);
        s.look(0.0, 0.24);
        s.both(|p, _| p.pill((0.0, 0.0), 0.46, 0.5));
        s.ink(WHITE, 1.0).dot(-0.42, -1.12 + k, 0.32).dot(0.42, -1.12 - k, 0.32).dot(0.0, -1.24, 0.36).slab(0.0, -0.86, 0.46, 0.22, 0.06, 0.0);
        s.flow(0.1);
        s.ink(GREY, 0.8).line((-0.44, -0.74), (0.44, -0.74), 0.03);
    }).go(Hop, 0.3),
    s("scuba", "thợ lặn", "relaxed cold play", |s, t, c| {
        s.both(|p, _| p.pill((0.0, 0.0), 0.42, 0.5));
        s.ink(SKY, 0.28).slab(0.0, 0.0, c.a + 0.74, 0.7, 0.42, 0.0);
        s.ink([0.3, 0.62, 0.9], 1.0).frame(0.0, 0.0, c.a + 0.78, 0.74, 0.46, 0.11);
        s.ink(WHITE, 0.85);
        for k in 0..4 {
            let u = (t * 0.55 + k as f32 * 0.25) % 1.0;
            s.dot(c.inn * (c.a + 0.62 + 0.08 * (t * 5.0 + k as f32 * 2.0).sin()), 0.5 - 2.0 * u, 0.1 * win(u, 0.0, 1.0, 0.2) + 0.02 * (k % 2) as f32);
        }
    }).go(Sway, 0.6),
    s("thumbtacked", "dán giấy nhớ", "work wait sleepy funny", |s, t, c| {
        // somebody sticks paper eyes on it, so that it seems awake
        let on = go(t, 0.2, 0.5);
        s.both(|p, _| p.line((-0.4, 0.0), (0.4, 0.0), 0.1));
        s.ink([1.0, 0.93, 0.55], on);
        for (q, a) in [(-c.a, -5.0), (c.a, 6.0f32)] {
            s.slab(q, 0.0, 0.62, 0.62, 0.04, a + 2.0 * osc(t, 0.4));
        }
        s.ink(BLACK, on);
        for q in [-c.a, c.a] {
            s.oval(q, 0.02, 0.17, 0.26, 0.0).line((q - 0.3, -0.38), (q + 0.3, -0.38), 0.035);
        }
        s.look(0.0, 0.12 * go(t % 4.0, 2.0, 3.4) * (1.0 - go(t % 4.0, 3.4, 3.6)));
    }),
    s("nosebleed", "phụt máu mũi", "embarrassed shocked loving", |s, t, _| {
        s.both(|p, _| p.dot((0.0, -0.1), 0.52));
        s.ink(RED, 1.0);
        let u = go(t % 2.6, 0.3, 1.9);
        s.line((-0.09, 0.4), (-0.09, 0.4 + 0.9 * u), 0.07);
        s.dot(-0.09, 0.42 + 0.9 * u, 0.1);
    }).go(Pop, 1.0).mark(Steam),
    s("sweating", "vã mồ hôi", "embarrassed confused hot bad", |s, t, c| {
        s.both(|p, _| p.dot((0.0, 0.0), 0.42));
        s.ink(SKY, 1.0);
        for k in 0..5 {
            let u = (t * 0.7 + k as f32 * 0.21) % 1.0;
            let x = (c.a + 0.66) * [-1.0, 0.94, -0.5, 0.46, 0.0][k];
            s.cell(DROP, x, -0.95 + 1.9 * u * u, 0.46 * win(u, 0.0, 1.0, 0.14), 0.0);
        }
    }).go(Dart, 0.3),
    s("starryeyed", "mắt đầy sao", "surprised happy loving ok", |s, t, c| {
        s.both(|p, _| p.dot((0.0, 0.0), 0.6));
        let k = 0.8 + 0.2 * osc(t, 1.3);
        s.ink(BLACK, 1.0);
        for q in [-c.a, c.a] {
            s.cell(SPARK, q - 0.06, 0.06, 0.94 * k, 0.0).cell(SPARK, q + 0.3, -0.28, 0.42 * (1.6 - k), 0.0);
        }
    }).go(Zoom, 0.8),
    s("piercing", "xuyên thấu", "cool thinking angry", |s, t, c| {
        s.both(|p, q| p.path(&[(q * 0.62, -0.2), (-q * 0.5, 0.12)], 0.12));
        s.ink(WHITE, 0.9 * win(t % 2.8, 0.7, 1.2, 0.14));
        for q in [-c.a, c.a] {
            s.cell(SPARK, q - 0.36 * c.inn, -0.02, 1.3, 20.0 * t);
        }
    }).go(Zoom, 0.6),
];
