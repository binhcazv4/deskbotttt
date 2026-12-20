// Coordinates in the 300-unit reference circle, positive Y down.
use super::{Anim, Canvas, Mood};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Pose {
    Open,
    Wink,
    Laugh,
    Curious,
    Sleep,
    Squeeze,
    Spiral,
    Sad,
    Wide,
    Focus,
    Heart,
    Bounce,
    Closed,
    Lean,
    Nod,
    Beam,
}

pub(super) fn emotion(s: &str) -> Pose {
    use Pose::*;
    match s {
        "happy" | "laughing" | "funny" | "joy" => Laugh,
        "loving" | "love" | "kissy" => Heart,
        "surprised" | "shocked" => Wide,
        "angry" | "confident" => Focus,
        "sad" | "crying" | "embarrassed" => Sad,
        "confused" | "thinking" => Curious,
        "sleepy" | "relaxed" => Sleep,
        "silly" | "winking" => Wink,
        "dizzy" => Spiral,
        "delicious" | "excited" => Squeeze,
        _ => Open,
    }
}
impl Anim {
    pub(super) fn transition(&self) -> bool {
        self.closing.is_some()
            || self.t < 0.64
            || self
                .volume
                .is_some_and(|(start, _, _)| self.t - start < 0.86)
    }

    fn pose(&self) -> Pose {
        if self.transition() {
            return Pose::Open;
        }
        use Pose::*;
        let t = self.t - self.since;
        if self.mood == Mood::Ready {
            if self.down {
                return Closed;
            }
            if let Some((pose, until)) = self.reaction {
                if self.t < until {
                    return pose;
                }
            }
            if self.low && t % 6.0 < 3.0 {
                return Sleep;
            }
        }
        match self.mood {
            Mood::Ready => {
                const IDLE: [Pose; 10] = [
                    Wink, Laugh, Curious, Sleep, Heart, Wide, Squeeze, Spiral, Focus, Sad,
                ];
                if t % 4.6 < 3.45 {
                    Open
                } else {
                    IDLE[(t / 4.6) as usize % IDLE.len()]
                }
            }
            Mood::Listen => {
                if t % 5.6 > 4.3 {
                    Lean
                } else if self.lvl > 0.22 && t % 3.0 > 2.2 {
                    Nod
                } else if self.lvl > 0.55 {
                    Wide
                } else if t % 3.8 < 1.0 {
                    Curious
                } else {
                    Open
                }
            }
            Mood::Think => {
                if t % 3.6 > 2.4 {
                    Spiral
                } else {
                    Curious
                }
            }
            Mood::Speak => {
                if self.expression != Open {
                    self.expression
                } else if t % 6.4 > 4.7 {
                    Beam
                } else if self.lvl > 0.35 && t % 3.2 > 1.5 {
                    Nod
                } else if t % 3.2 < 0.75 {
                    Laugh
                } else if t % 3.2 > 2.6 {
                    Wink
                } else {
                    Bounce
                }
            }
            Mood::Error => {
                if t % 3.0 < 0.55 {
                    Squeeze
                } else {
                    Sad
                }
            }
            Mood::Connect => Bounce,
        }
    }

    pub(super) fn geometry(&self, side: f32) -> ([f32; 4], [f32; 4]) {
        use Pose::*;
        let smooth = |u: f32| {
            let v = u.clamp(0., 1.);
            v * v * (3. - 2. * v)
        };
        let eye = |h: f32, y: f32, width: f32, gap: f32| {
            ([side * gap, y, width, h.max(0.3)], [0., -60., 1., 0.])
        };
        if let Some(start) = self.closing {
            let u = (self.t - start) / 0.38;
            let k = smooth(u);
            let nod = (std::f32::consts::PI * u.min(1.)).sin();
            return eye(
                38.5 * (1. - k) + 2.,
                10. * k + 4. * nod,
                27. * (1. - smooth((u - 0.68) / 0.32)) + 0.3,
                45. - 8. * k,
            );
        }
        if let Some((start, level, direction)) = self.volume {
            let t = self.t - start;
            if t < 0.86 {
                let k = smooth(t / 0.105) * (1. - smooth((t - 0.54) / 0.32));
                let pulse = (std::f32::consts::PI * (t / 0.33).min(1.)).sin();
                let h = if level == 0. { 3. } else { 9. + 36. * level };
                return eye(
                    38.5 + (h - 38.5) * k + direction * 4. * pulse,
                    -direction * (5. * k + 10. * pulse),
                    27. + direction * 3. * pulse,
                    45. + direction * 3. * pulse,
                );
            }
        }
        if self.t < 0.64 {
            let k = smooth((self.t - 0.05) / 0.39);
            let bounce = (std::f32::consts::PI * ((self.t - 0.23) / 0.41).clamp(0., 1.)).sin();
            return eye(
                2. + 36.5 * k + 7. * bounce,
                10. * (1. - k) - 6. * bounce,
                0.5 + 26.5 * smooth(self.t / 0.18),
                37. + 8. * k,
            );
        }
        let t = self.t - self.since;
        let pose = self.pose();
        let voice = if matches!(self.mood, Mood::Speak | Mood::Listen) {
            self.lvl.sqrt()
        } else {
            0.
        };
        let beat = (t * 8.).sin();
        let enter = (t * 5.).min(1.);
        let blink = self.blink * (0.12 + 0.88 * (2. * enter - 1.).abs());

        let mut w = 27.;
        let mut h = 38.5;
        let mut tilt = 0.;
        let mut lift = 0.;
        let mut cut = -50.;
        match pose {
            Lean => {
                let lean = (t * 3.4).sin();
                lift = side * lean * 9.;
                h = 32. + side * lean * 7.;
                tilt = lean * 0.2;
                cut = -25.;
            }
            Nod => {
                let pulse = (t * 10.).sin();
                h = 30. + pulse * 7.;
                lift = 7. - pulse * 8.;
                w = 29. - pulse * 2.;
            }
            Beam => {
                let pulse = (t * 7. + side * 0.65).sin();
                h = 20. + pulse * 4.;
                lift = -6. + side * 3.;
                w = 28. + voice * 4.;
            }
            Closed => {
                h = 3.;
                lift = 8.;
            }
            Wink if side < 0. => h = 5.,
            Curious if side < 0. => {
                h = 23.;
                lift = 6.;
                cut = -11.;
            }
            Curious => {
                lift = -5.;
                w = 29.;
            }
            Sleep => {
                h = 21.;
                cut = 3.;
                lift = 4.;
            }
            Focus => {
                tilt = -0.42 * side;
                cut = -8.;
                h = 29.;
            }
            Sad => {
                tilt = 0.32 * side;
                cut = -5.;
                h = 24.;
                lift = 5.;
            }
            Wide => {
                w = 31.;
                h = 42.;
            }
            Bounce if self.mood == Mood::Connect => {
                h = 15. + 9. * side * beat;
                lift = side * beat * 7.;
            }
            Bounce => {
                h = 29. + side * beat * 5.;
            }
            _ => {}
        }
        let talk = self.mood == Mood::Speak;
        lift += if talk {
            -13. * voice + side * beat * 3.
        } else {
            2. * (self.t * 2.1).sin() - 4. * voice
        };
        if self.mood == Mood::Listen {
            lift += side * 3.;
            w += voice * 3.;
        }
        h += voice * 7.;
        let shape = match pose {
            Laugh => 1.,
            Beam => 5.,
            Squeeze => 2.,
            Spiral => 3.,
            Heart => 4.,
            _ => 0.,
        };
        (
            [side * 45. + self.look.0, lift + self.look.1, w, h],
            [tilt, cut, blink.max(0.065), shape],
        )
    }
    /// sound bars under the eyes: [mode (0 none, 1 listen, 2 speak), level, time, grow]
    pub(super) fn wave(&self) -> [f32; 4] {
        let mode = match self.mood { Mood::Listen => 1., Mood::Speak => 2., _ => 0. };
        if mode == 0. || self.closing.is_some() { return [0.; 4]; }
        let t = self.t - self.since;
        let g = (t / 0.25).min(1.);
        [mode, self.lvl.sqrt(), t, g * g * (3. - 2. * g)]
    }

    /// same as the shader
    fn bar(w: [f32; 4], k: f32) -> f32 {
        let (e, t) = (1. - k * k / 25., w[2]);
        let h = if w[0] < 1.5 {
            4. * (0.5 + 0.5 * (t * 3. - k * 0.8).sin()) + 22. * w[1] * (0.6 + 0.4 * (t * 11. + k * 2.3).sin())
        } else {
            26. * w[1] * (0.55 + 0.45 * (t * 9. + k * 1.7).sin()) * (0.7 + 0.3 * (t * 5.3 + k * k).sin())
        };
        (1.5 + h * e) * w[3]
    }

    fn draw_wave(&self, c: &mut Canvas, scale: f32) {
        let w = self.wave();
        if w[0] == 0. { return; }
        let (cx, cy) = (c.w as f32 * 0.5, c.h as f32 * 0.5 + 82. * scale);
        let r = 3.2 * w[3];
        for k in -4..=4 {
            let k = k as f32;
            let h = Self::bar(w, k);
            let bx = cx + k * 13. * scale;
            let (x0, x1) = (((bx - 5. * scale).max(0.)) as usize, ((bx + 5. * scale) as usize).min(c.w));
            let (y0, y1) = (((cy - (h + 5.) * scale).max(0.)) as usize, ((cy + (h + 5.) * scale) as usize).min(c.h));
            for j in y0..y1 {
                let y = ((j as f32 + 0.5 - cy) / scale).abs() - h;
                for i in x0..x1 {
                    let x = (i as f32 + 0.5 - bx) / scale;
                    let d = x.hypot(y.max(0.)) - r;
                    let ink = (0.5 - d * scale).clamp(0., 1.);
                    let p = &mut c.px[j * c.w + i];
                    let v = ((255. * ink) as u32).max(*p & 0xff);
                    *p = 0xff000000 | v * 0x10101;
                }
            }
        }
    }

    pub(super) fn draw(&self, c: &mut Canvas) {
        use Pose::*;
        let pose = self.pose();
        let t = self.t - self.since;
        let scale = c.w.min(c.h) as f32 / 240.;
        c.px.fill(0xff000000);
        self.draw_wave(c, scale);
        for side in [-1f32, 1.] {
            let ([dx, dy, w, h], [tilt, cut, open, _]) = self.geometry(side);
            let cx = c.w as f32 * 0.5 + dx * scale;
            let cy = c.h as f32 * 0.5 + dy * scale;
            for j in ((cy - 60. * scale) as usize)..((cy + 60. * scale) as usize) {
                let y = (j as f32 + 0.5 - cy) / scale;
                for i in ((cx - 38. * scale) as usize)..((cx + 38. * scale) as usize) {
                    let x = (i as f32 + 0.5 - cx) / scale;
                    let v = y / open;
                    let d = match pose {
                        Beam => ((v + 10. - 0.022 * x * x).abs() - (h * 0.42)).max(x.abs() - w),
                        Laugh => ((v + 14. - 0.026 * x * x).abs() - 5.5).max(x.abs() - 31.),
                        Squeeze => ((side * x + 15. - 1.4 * v.abs()).abs() - 8.).max(v.abs() - 23.),
                        Spiral => {
                            let r = x.hypot(v);
                            let a = v.atan2(x) * side + t * 6.;
                            ((r - a * 2.6 + 8.).rem_euclid(TAU * 2.6) - 8.)
                                .abs()
                                .max(r - 25.)
                                - 4.3
                        }
                        Heart => ((x.abs() - 13.).hypot(v + 10.) - 16.)
                            .min((x.abs() + 0.9 * v - 26.).max(-v - 6.)),
                        _ => {
                            let u = x / w;
                            let z = v / h;
                            let edge = (u * u * (0.65 + 0.35 * u * u)
                                + z * z * (0.65 + 0.35 * z * z)
                                - 1.)
                                * 12.;
                            edge.max(cut + tilt * x - v)
                        }
                    };
                    let ink = (0.5 - d * scale * open).clamp(0., 1.);
                    if ink > 0. {
                        c.px[j * c.w + i] = 0xff000000 | ((255. * ink) as u32) * 0x10101;
                    }
                }
            }
        }
    }
}
