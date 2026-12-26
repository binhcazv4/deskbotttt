//! The small drops it leaves behind: when it changes, is thrown, is pulled off
//! the edge. For a moment they are on their own, then they run after it and
//! flow back into it.
use crate::morph_engine::Piece;

/// as many as a layer has room for beside the rest of it
pub const MOST: usize = 4;

#[derive(Clone, Copy, Debug)]
struct Drip {
    at: (f32, f32),
    v: (f32, f32),
    r: f32,
    wait: f32,
    t: f32,
}

#[derive(Default)]
pub struct Drips {
    all: Vec<Drip>,
}

impl Drips {
    /// one is left here, moves on with `v` for `wait` seconds, then comes home
    pub fn shed(&mut self, at: (f32, f32), v: (f32, f32), r: f32, wait: f32) {
        if self.all.len() < MOST {
            self.all.push(Drip { at, v, r, wait, t: 0.0 });
        }
    }
    pub fn any(&self) -> bool {
        !self.all.is_empty()
    }
    /// `far`: no further from the body than that; `free`: from there to there, down
    /// the screen. How much came home (its size)
    pub fn step(&mut self, dt: f32, body: &Piece, far: (f32, f32), free: (f32, f32)) -> f32 {
        let mut home = 0.0;
        let (c, b) = (body.c, body.b);
        self.all.retain_mut(|d| {
            d.t += dt;
            if d.t < d.wait {
                let k = (-4.0 * dt).exp();
                d.v = (d.v.0 * k, d.v.1 * k);
            } else {
                // to the nearest place inside of it, faster and faster
                let near = |x: f32, c: f32, b: f32| x.clamp(c - b * 0.45, c + b * 0.45);
                let w = 8.0 + 9.0 * (d.t - d.wait);
                let to = (near(d.at.0, c.0, b.0), near(d.at.1, c.1, b.1));
                d.v.0 += (w * w * (to.0 - d.at.0) - 1.3 * w * d.v.0) * dt;
                d.v.1 += (w * w * (to.1 - d.at.1) - 1.3 * w * d.v.1) * dt;
            }
            d.at = (d.at.0 + d.v.0 * dt, d.at.1 + d.v.1 * dt);
            d.at.0 = d.at.0.clamp(c.0 - far.0 + d.r * 1.6, c.0 + far.0 - d.r * 1.6);
            d.at.1 = d.at.1.clamp(c.1 - far.1 + d.r * 1.6, c.1 + far.1 - d.r * 1.6).clamp(free.0 + d.r * 1.6, (free.1 - d.r * 1.6).max(free.0 + d.r * 1.6));
            let inside = (d.at.0 - c.0).abs() < b.0 - d.r * 0.5 && (d.at.1 - c.1).abs() < b.1 - d.r * 0.5;
            if d.t > d.wait && inside {
                home += d.r;
                return false;
            }
            // (one that never arrives dries up)
            if d.t > 2.0 {
                d.r -= 9.0 * dt;
            }
            d.r > 0.4
        });
        home
    }
    /// longer the faster it is
    pub fn pieces(&self) -> impl Iterator<Item = Piece> + '_ {
        self.all.iter().map(|d| {
            let s = 1.0 + (d.v.0.hypot(d.v.1) / 700.0).min(0.5);
            let b = (d.r * s, d.r / s);
            Piece { c: d.at, b, r: b.1, rot: d.v.1.atan2(d.v.0), k: 9.0, ..Default::default() }
        })
    }
}
