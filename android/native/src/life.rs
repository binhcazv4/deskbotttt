//! A little life of its own while nothing is asked: when to blink, look
//! aside, make a face. Times in nanoseconds of the frames' clock.
const S: i64 = 1_000_000_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Blink,
    /// where to, -1..1
    Look(f32, f32),
    /// a small expression: a number to choose with
    Feel(u32),
    /// it plays something, small as it is: a number to choose with
    Show(u32),
}

pub struct Life {
    seed: u32,
    /// 0 still, 1 calm, 2 lively
    pub lively: u8,
    pub on: bool,
    at: [i64; 4],
}

impl Life {
    pub fn new(now: i64, seed: u32) -> Life {
        let mut l = Life { seed: seed | 1, lively: 1, on: true, at: [0; 4] };
        l.restart(now);
        l
    }
    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed % 10000) as f32 / 10000.0
    }
    fn after(&mut self, now: i64, k: usize) -> i64 {
        // seconds: at least, and up to so much more
        let (least, more) = match (k, self.lively) {
            (0, 2..) => (2.6, 3.4),
            (0, _) => (3.5, 5.0),
            (1, 2..) => (3.0, 4.0),
            (1, _) => (7.0, 9.0),
            (2, 2..) => (7.0, 7.0),
            (2, _) => (16.0, 20.0),
            // (sometimes soon, sometimes a long time nothing)
            (_, 2..) => (16.0, 50.0),
            _ => (36.0, 110.0),
        };
        now + ((least + more * self.rand()) * S as f32) as i64
    }
    /// everything from now on: after a talk, or when the screen comes on
    pub fn restart(&mut self, now: i64) {
        for k in 0..4 {
            self.at[k] = self.after(now, k);
        }
    }
    /// the same life again, for a fair comparison
    pub fn reseed(&mut self, now: i64, seed: u32) {
        self.seed = seed | 1;
        self.restart(now);
    }
    pub fn due(&self) -> i64 {
        if self.on && self.lively > 0 { self.at.into_iter().min().unwrap_or(i64::MAX) } else { i64::MAX }
    }
    pub fn next(&mut self, now: i64) -> Option<Event> {
        if now < self.due() || !self.on || self.lively == 0 {
            return None;
        }
        let k = (0..4).min_by_key(|k| self.at[*k])?;
        self.at[k] = self.after(now, k);
        // never two at once
        for n in 0..4 {
            if n != k {
                self.at[n] = self.at[n].max(now + S / 2);
            }
        }
        Some(match k {
            0 => Event::Blink,
            1 if self.rand() < 0.4 => Event::Look(0.0, 0.0),
            1 => Event::Look(self.rand() * 2.0 - 1.0, self.rand() * 2.0 - 1.0),
            3 => Event::Show((self.rand() * 10000.0) as u32),
            _ => {
                self.at[0] = self.at[0].max(now + 4 * S);
                self.at[1] = self.at[1].max(now + 4 * S);
                Event::Feel((self.rand() * 10000.0) as u32)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calm_life() {
        for (lively, most) in [(0, 0), (1, 24), (2, 48)] {
            let mut l = Life::new(0, 7);
            l.lively = lively;
            let (mut n, mut feels) = (0, 0);
            for ms in 0..60_000i64 {
                if let Some(e) = l.next(ms * 1_000_000) {
                    n += 1;
                    feels += matches!(e, Event::Feel(_)) as i32;
                }
            }
            assert!(n <= most, "{n} in a minute");
            assert!(lively == 0 || (n > 8 && feels > 0), "{n}, {feels}");
            // it comes out now and then, not all the time
            let mut l = Life::new(0, 9);
            l.lively = lively;
            let shows = (0..18_000i64).filter(|t| matches!(l.next(t * 100_000_000), Some(Event::Show(_)))).count();
            assert!([0..=0, 14..=28, 35..=70][lively as usize].contains(&shows), "{shows} in half an hour");
        }
    }
}
