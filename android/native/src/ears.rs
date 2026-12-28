//! Somebody talks while it talks. The microphone stays open then, and hears the
//! phone's own loudspeaker too: the phone takes most of that out (audio.rs, as
//! for a call), how much is left is learned here, anew when the loudness or the
//! headset changes. First it becomes quieter, and only when the voice goes on it
//! stops. When it was wrong it is harder to convince the next time.
use std::collections::VecDeque;

/// so many frames of 60 ms are kept: what was said before it was noticed
const KEPT: usize = 15;
/// so many frames of its own voice before it dares to judge
const LEARN: u32 = 18;

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Heard {
    Nobody,
    /// be quieter, and listen on
    Maybe,
    Somebody,
}

pub struct Ears {
    /// how much of the loudspeaker comes back, by loudness
    leak: f32,
    /// how far above that a voice must be
    margin: f32,
    /// the room, when nobody says anything
    floor: f32,
    /// the user's voice, as the microphone heard it when it was understood
    me: f32,
    /// the loudspeaker lately: the sound takes a while through the room
    out: VecDeque<f32>,
    hits: VecDeque<bool>,
    learned: u32,
    kept: VecDeque<Vec<i16>>,
    way: String,
}

/// how loud, without the part that does not move
pub fn rms(f: &[i16]) -> f32 {
    let n = f.len().max(1) as f32;
    let mid = f.iter().map(|s| *s as f32).sum::<f32>() / n;
    (f.iter().map(|s| (*s as f32 - mid).powi(2)).sum::<f32>() / n).sqrt()
}

impl Ears {
    pub fn new(margin: f32) -> Ears {
        Ears { leak: 0.05, margin: margin.clamp(1.8, 20.0), floor: 80.0, me: 0.0, out: VecDeque::new(), hits: VecDeque::new(), learned: 0, kept: VecDeque::new(), way: String::new() }
    }
    pub fn margin(&self) -> f32 {
        self.margin
    }

    /// It begins to talk; `way`: where to and how loud. Another one: learn anew
    pub fn begin(&mut self, way: &str) {
        self.out.clear();
        self.hits.clear();
        self.kept.clear();
        if self.way != way {
            self.way = way.into();
            self.learned = 0;
            self.leak = 0.05;
        }
    }

    /// 60 ms of the microphone while the loudspeaker is so loud (0: silent)
    pub fn hear(&mut self, f: &[i16], out: f32) -> Heard {
        let x = rms(f);
        let push = |q: &mut VecDeque<f32>, v, n| {
            q.push_back(v);
            if q.len() > n {
                q.pop_front();
            }
        };
        push(&mut self.out, out, 6);
        let s = self.out.iter().fold(0f32, |m, v| m.max(*v));
        let loud = s > 250.0;
        if !loud || x < self.floor {
            self.floor += (x - self.floor) * if x < self.floor { 0.3 } else { 0.01 };
        }
        let hit = (!loud || self.learned > LEARN) && x > (self.floor * 3.0).max(170.0).max(self.me * 0.4).max(self.leak * s * self.margin);
        if loud {
            let r = x / s;
            self.leak += (r - self.leak) * if hit { 0.01 } else if r > self.leak { 0.3 } else { 0.03 };
            self.learned = self.learned.saturating_add(1);
        }
        self.kept.push_back(f.to_vec());
        if self.kept.len() > KEPT {
            self.kept.pop_front();
        }
        self.hits.push_back(hit);
        if self.hits.len() > 8 {
            self.hits.pop_front();
        }
        match self.hits.iter().filter(|h| **h).count() {
            6.. => Heard::Somebody,
            3.. => Heard::Maybe,
            _ => Heard::Nobody,
        }
    }

    /// is somebody in the middle of a word right now
    pub fn begun(&self) -> bool {
        self.hits.iter().rev().take(3).filter(|h| **h).count() > 1
    }
    /// what it heard last, to be sent on
    pub fn take(&mut self) -> Vec<Vec<i16>> {
        self.hits.clear();
        self.kept.drain(..).collect()
    }
    /// a sentence was understood that was so loud
    pub fn known(&mut self, loud: f32) {
        self.me = if self.me == 0.0 { loud } else { self.me + (loud - self.me) * 0.3 };
    }
    /// it stopped talking for this: was somebody there
    pub fn judged(&mut self, right: bool) {
        self.margin = (self.margin * if right { 0.95 } else { 1.4 }).clamp(1.8, 20.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a voice of that loudness: syllables, four in a second
    fn voice(n: usize, loud: f32) -> Vec<i16> {
        (0..960).map(|k| ((n * 960 + k) as f32 / 16000.0, k)).map(|(t, _)| ((t * 1400.0).sin() * loud * 1.41 * (0.35 + 0.65 * (t * 12.6).sin().abs())) as i16).collect()
    }
    fn mixed(a: &[i16], b: &[i16]) -> Vec<i16> {
        a.iter().zip(b).map(|(a, b)| a.saturating_add(*b)).collect()
    }
    /// its own voice at the loudspeaker, with pauses between the sentences
    fn own(n: usize) -> f32 {
        if n % 50 > 42 { 0.0 } else { 3500.0 * (0.4 + 0.6 * ((n * 7 % 11) as f32 / 10.0)) }
    }

    #[test]
    fn does_not_hear_itself() {
        // whatever comes back: from a headset nothing, from a loud phone a lot
        for leak in [0.0, 0.02, 0.1, 0.4, 0.9] {
            let mut e = Ears::new(2.4);
            e.begin("loa 50");
            for n in 0..1500usize {
                // (it comes back a little later than it is played)
                let back = own(n.saturating_sub(2)) * leak;
                assert_eq!(e.hear(&mixed(&voice(n, back), &voice(n + 3, 30.0)), own(n)), Heard::Nobody, "leak {leak}, frame {n}");
            }
        }
    }

    #[test]
    fn hears_who_talks_over_it() {
        for (leak, loud) in [(0.0, 700.0), (0.05, 900.0), (0.12, 2500.0)] {
            let mut e = Ears::new(2.4);
            e.known(loud);
            e.begin("loa 50");
            for n in 0..100 {
                e.hear(&mixed(&voice(n, own(n) * leak), &voice(n + 3, 30.0)), own(n));
            }
            let (mut maybe, mut sure) = (0, 0);
            for n in 100..140 {
                match e.hear(&mixed(&voice(n, own(n) * leak), &voice(n + 5, loud)), own(n)) {
                    Heard::Maybe if maybe == 0 => maybe = n - 99,
                    Heard::Somebody if sure == 0 => sure = n - 99,
                    _ => {}
                }
            }
            assert!((1..6).contains(&maybe) && (5..12).contains(&sure), "leak {leak}: quieter after {maybe}, quiet after {sure} frames");
            // all of it is there from the first word on
            assert!(e.take().len() == KEPT && sure < KEPT);
        }
    }

    #[test]
    fn small_things_are_not_a_voice() {
        let mut e = Ears::new(2.4);
        e.known(1500.0);
        e.begin("loa 50");
        for n in 0..600 {
            // a knock now and then, a television far away
            let other = if n % 70 == 5 { 4000.0 } else { 200.0 };
            let h = e.hear(&mixed(&voice(n, own(n) * 0.05), &voice(n + 3, other)), own(n));
            assert_ne!(h, Heard::Somebody, "frame {n}");
        }
    }

    #[test]
    fn learns_from_mistakes() {
        let mut e = Ears::new(2.0);
        for _ in 0..3 {
            e.judged(false);
        }
        assert!(e.margin() > 5.0);
        for _ in 0..60 {
            e.judged(true);
        }
        assert!(e.margin() < 2.0);
        // much louder all at once: it learns first, and does not take that for somebody
        e.begin("loa 20");
        for n in 0..60 {
            e.hear(&voice(n, own(n) * 0.02), own(n));
        }
        e.begin("loa 100");
        for n in 0..200 {
            assert_ne!(e.hear(&voice(n, own(n) * 0.5), own(n)), Heard::Somebody, "frame {n}");
        }
    }
}
