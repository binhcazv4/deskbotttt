//! Somebody talks while it talks. The microphone stays open then, and hears the
//! phone's own loudspeaker too: the phone takes most of that out (audio.rs, as
//! for a call), how much is left is learned here, for each part of the sound by
//! itself, and anew when the loudness or the headset changes. What is there
//! beyond that, in several parts at once and with the tone of a voice, is
//! somebody. First it becomes quieter, and only when the voice goes on it stops.
//! When it was wrong it is harder to convince the next time.
use std::collections::VecDeque;
use std::sync::OnceLock;

/// so many frames of 60 ms are kept: what was said before it was noticed
const KEPT: usize = 15;
/// so many frames of its own voice before it dares to judge
const LEARN: u32 = 18;
/// the parts of the sound, in Hz: closer together where words are
const EDGES: [f32; 15] = [150.0, 250.0, 350.0, 475.0, 620.0, 800.0, 1000.0, 1250.0, 1550.0, 1950.0, 2450.0, 3100.0, 4000.0, 5200.0, 7000.0];
pub const PARTS: usize = EDGES.len() - 1;
/// how loud each part is
pub type Parts = [f32; PARTS];
/// before anybody talked over it (how far above the echo a voice must be)
pub const MARGIN: f32 = 2.0;
const SPREAD: f32 = 0.04;
const CHANGE: f32 = 0.8;
const ATTACK: f32 = 0.12;
const LEAST: f32 = 1.5;
const MOST: f32 = 16.0;

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Heard {
    Nobody,
    /// be quieter, and listen on
    Maybe,
    Somebody,
}

pub struct Ears {
    /// how much of the loudspeaker comes back
    leak: Parts,
    margin: f32,
    /// the room, when nobody says anything
    floor: Parts,
    /// the user's voice, as the microphone heard it when it was understood
    me: f32,
    /// the loudspeaker lately: the sound takes a while through the room
    out: VecDeque<Parts>,
    /// is somebody there: grows while there is, and goes away slower than it came
    sure: f32,
    /// the last frames: was there something, and how much it changed
    hits: VecDeque<(bool, f32)>,
    /// what was there beyond the echo, a frame ago
    was: Option<Parts>,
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

const N: usize = 1024;

/// how loud each part of up to 1024 samples is
pub fn parts(f: &[i16], rate: u32) -> Parts {
    static TURN: OnceLock<Vec<(f32, f32)>> = OnceLock::new();
    let turn = TURN.get_or_init(|| (0..N / 2).map(|k| (-2.0 * std::f32::consts::PI * k as f32 / N as f32).sin_cos()).collect());
    let n = f.len().min(N);
    let mut p = [0f32; PARTS];
    if n < 64 {
        return p;
    }
    // (its beginning and end faded, each sample where the transform wants it)
    let mut x = [(0f32, 0f32); N];
    for (k, s) in f[..n].iter().enumerate() {
        let w = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * (k as f32 + 0.5) / n as f32).cos();
        x[(k as u32).reverse_bits() as usize >> (32 - N.trailing_zeros())].0 = *s as f32 * w;
    }
    let mut half = 1;
    while half < N {
        let step = N / 2 / half;
        for a in (0..N).step_by(half * 2) {
            for k in 0..half {
                let (s, c) = turn[k * step];
                let (i, j) = (a + k, a + k + half);
                let t = (x[j].0 * c - x[j].1 * s, x[j].0 * s + x[j].1 * c);
                x[j] = (x[i].0 - t.0, x[i].1 - t.1);
                x[i] = (x[i].0 + t.0, x[i].1 + t.1);
            }
        }
        half *= 2;
    }
    let bin = |hz: f32| ((hz * N as f32 / rate as f32).round() as usize).min(N / 2);
    for (b, p) in p.iter_mut().enumerate() {
        let e: f32 = x[bin(EDGES[b])..bin(EDGES[b + 1])].iter().map(|x| x.0 * x.0 + x.1 * x.1).sum();
        *p = (2.0 * e / (N as f32 * 0.375 * n as f32)).sqrt();
    }
    p
}

fn all(p: &Parts) -> f32 {
    p.iter().map(|x| x * x).sum::<f32>().sqrt()
}

/// how different two sounds are, a little also in their loudness: 0..2
fn far(a: &Parts, b: &Parts) -> f32 {
    let (x, y) = (all(a).max(1.0), all(b).max(1.0));
    a.iter().zip(b).map(|(a, b)| (a / x - b / y).powi(2)).sum::<f32>().sqrt() + (x / y).ln().abs().min(1.0) * 0.6
}

/// A voice has a tone: the sound repeats itself, 80 to 400 times a second
/// (16 kHz). Looked for in 20 ms: it glides
fn tone(f: &[i16]) -> bool {
    let x: Vec<f32> = f.chunks_exact(2).map(|p| p[0] as f32 + p[1] as f32).collect();
    (0..x.len().saturating_sub(260)).step_by(100).any(|a| {
        let own: f32 = x[a..a + 160].iter().map(|v| v * v).sum::<f32>() + 1.0;
        (20..100).any(|lag| {
            let (mut both, mut late) = (0f32, 1f32);
            for k in a..a + 160 {
                both += x[k] * x[k + lag];
                late += x[k + lag] * x[k + lag];
            }
            both > 0.72 * (own * late).sqrt()
        })
    })
}

impl Ears {
    pub fn new(margin: f32) -> Ears {
        Ears { leak: [0.03; PARTS], margin: margin.clamp(LEAST, MOST), floor: [25.0; PARTS], me: 0.0, out: VecDeque::new(), sure: 0.0, hits: VecDeque::new(), was: None, learned: 0, kept: VecDeque::new(), way: String::new() }
    }
    pub fn margin(&self) -> f32 {
        self.margin
    }

    /// It begins to talk; `way`: where to and how loud. Another one: learn anew
    pub fn begin(&mut self, way: &str) {
        self.out.clear();
        self.hits.clear();
        self.sure = 0.0;
        self.kept.clear();
        if self.way != way {
            self.way = way.into();
            self.learned = 0;
            self.leak = [0.03; PARTS];
        }
    }

    /// 60 ms of the microphone while the loudspeaker is so loud
    pub fn hear(&mut self, f: &[i16], out: &Parts) -> Heard {
        let m = parts(f, 16000);
        self.out.push_back(*out);
        if self.out.len() > 6 {
            self.out.pop_front();
        }
        let mut s = [0f32; PARTS];
        for o in &self.out {
            for (s, o) in s.iter_mut().zip(o) {
                *s = s.max(*o);
            }
        }
        let sum = all(&s);
        let loud = sum > 250.0;
        // (where much comes back it also changes more)
        let much = self.leak.iter().zip(&s).map(|(l, s)| (l * s).powi(2)).sum::<f32>().sqrt() / sum.max(1.0);
        let margin = self.margin * (1.0 + (much - 0.1).clamp(0.0, 0.4) * 2.0);
        let (mut over, mut extra, mut rest) = (0, 0f32, [0f32; PARTS]);
        for b in 0..PARTS {
            // (a small loudspeaker makes a little of everything out of everything)
            s[b] = s[b].max(sum * SPREAD);
            let echo = if loud { self.leak[b] * s[b] } else { 0.0 };
            let most = (self.floor[b] * 2.5).max(25.0).max(echo * margin);
            if m[b] > most {
                over += 1;
                extra += m[b] * m[b] - most * most;
            }
            rest[b] = (m[b] * m[b] - echo * echo - self.floor[b] * self.floor[b]).max(0.0).sqrt();
        }
        let hit = (!loud || self.learned > LEARN) && over >= 2 && extra.sqrt() > (self.me * 0.35).max(100.0);
        let sings = hit && tone(f);
        // (words change all the time; a motor, a fan or a horn does not)
        let change = match (&self.was, hit) {
            (Some(w), true) => far(w, &rest),
            _ => 0.0,
        };
        self.was = hit.then_some(rest);
        for b in 0..PARTS {
            if !loud || m[b] < self.floor[b] {
                self.floor[b] += (m[b] - self.floor[b]) * if m[b] < self.floor[b] { 0.3 } else { 0.012 };
            }
            if loud {
                let r = m[b] / s[b];
                self.leak[b] += (r - self.leak[b]) * if sings { 0.0 } else if r > self.leak[b] { ATTACK } else { 0.015 };
            }
        }
        if loud {
            self.learned = self.learned.saturating_add(1);
        }
        self.kept.push_back(f.to_vec());
        if self.kept.len() > KEPT {
            self.kept.pop_front();
        }
        self.hits.push_back((hit, change));
        if self.hits.len() > 6 {
            self.hits.pop_front();
        }
        self.sure = (self.sure + if sings { 1.0 } else if hit { 0.4 } else { -0.35 }).clamp(0.0, 6.0);
        // (that it began is one great change: not counted)
        let changed = self.hits.iter().map(|h| h.1).sum::<f32>() - self.hits.iter().map(|h| h.1).fold(0.0, f32::max);
        if self.sure > 4.0 && changed > CHANGE {
            Heard::Somebody
        } else if self.sure > 1.9 && changed > CHANGE * 0.4 {
            Heard::Maybe
        } else {
            Heard::Nobody
        }
    }

    /// is somebody in the middle of a word right now
    pub fn begun(&self) -> bool {
        self.sure > 0.9 && self.hits.iter().rev().take(3).filter(|h| h.0).count() > 1
    }
    /// what it heard last, to be sent on
    pub fn take(&mut self) -> Vec<Vec<i16>> {
        self.hits.clear();
        self.sure = 0.0;
        self.kept.drain(..).collect()
    }
    /// a sentence was understood that was so loud
    pub fn known(&mut self, loud: f32) {
        self.me = if self.me == 0.0 { loud } else { self.me + (loud - self.me) * 0.3 };
    }
    /// it stopped talking for this: was somebody there
    pub fn judged(&mut self, right: bool) {
        self.margin = (self.margin * if right { 0.95 } else { 1.35 }).clamp(LEAST, MOST);
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Something like a voice, 60 ms of it at a time: another sound every 180 ms
    pub fn speech(who: u32, frame: usize, loud: f32) -> Vec<i16> {
        const MOUTH: [(f32, f32); 6] = [(730.0, 1090.0), (270.0, 2290.0), (300.0, 870.0), (660.0, 1720.0), (570.0, 840.0), (440.0, 1020.0)];
        let low = 105.0 + 40.0 * who as f32;
        (frame * 960..(frame + 1) * 960)
            .map(|k| {
                let (syl, at) = (k / 2880, (k % 2880) as f32 / 2880.0);
                let (a, b) = MOUTH[(syl * 7 + syl / 6 + who as usize * 3) % 6];
                let f = low * (1.0 + 0.04 * (syl % 5) as f32);
                let t = k as f32 / 16000.0;
                let s: f32 = (1..24).map(|h| {
                    let f = f * h as f32;
                    let near = |c: f32, w: f32| 1.0 / (1.0 + ((f - c) / w).powi(2));
                    (near(a, 90.0) + 0.6 * near(b, 140.0)) * (std::f32::consts::TAU * (f * t).fract()).sin()
                }).sum();
                (s * loud * 0.8 * (at * std::f32::consts::PI).sin().sqrt()) as i16
            })
            .collect()
    }
    fn mix(a: &[i16], b: &[i16], k: f32) -> Vec<i16> {
        a.iter().zip(b).map(|(a, b)| (*a as f32 + *b as f32 * k) as i16).collect()
    }
    fn over(e: &mut Ears, frames: std::ops::Range<usize>, leak: f32, user: impl Fn(usize) -> Vec<i16>) -> Vec<Heard> {
        frames
            .map(|n| {
                let own = speech(2, n, 3000.0);
                e.hear(&mix(&user(n), &own, leak), &parts(&own, 16000))
            })
            .collect()
    }

    #[test]
    fn each_part_by_itself() {
        for (rate, n) in [(16000u32, 960usize), (24000, 960), (48000, 1024)] {
            let f: Vec<i16> = (0..n).map(|k| ((k as f32 * 550.0 / rate as f32 * std::f32::consts::TAU).sin() * 1000.0) as i16).collect();
            let p = parts(&f, rate);
            assert!((all(&p) / 707.0 - 1.0).abs() < 0.06, "{rate}: {p:?}");
            assert!(p[3] > 0.9 * all(&p), "{rate}: {p:?}");
        }
        assert_eq!(parts(&[0; 960], 16000), [0.0; PARTS]);
        assert_eq!(parts(&[5; 3], 16000), [0.0; PARTS]);
        assert!(tone(&speech(1, 1, 1000.0)) && !tone(&[0; 960]));
    }

    #[test]
    fn itself_and_somebody() {
        for leak in [0.0, 0.01, 0.05, 0.1] {
            let mut e = Ears::new(MARGIN);
            e.begin("a");
            // half a minute of its own voice
            let own = over(&mut e, 0..500, leak, |_| vec![0; 960]);
            assert!(own.iter().all(|h| *h == Heard::Nobody), "{leak}: {:?}", own.iter().position(|h| *h != Heard::Nobody));
            let both = over(&mut e, 500..512, leak, |n| speech(1, n, 2500.0));
            let (maybe, sure) = (both.iter().position(|h| *h == Heard::Maybe), both.iter().position(|h| *h == Heard::Somebody));
            assert!(maybe.is_some_and(|m| m < 5) && sure.is_some_and(|s| s > maybe.unwrap() && s < 11), "{leak}: {both:?}");
            assert!(e.begun());
            // what is sent on begins before the first word
            let kept = e.take();
            assert!(kept.len() == KEPT && rms(&kept[0]) < rms(&kept[KEPT - 3]) * 0.6, "{leak}");
            assert!(!e.begun() && e.take().is_empty());
        }
    }

    #[test]
    fn a_motor_is_nobody() {
        let mut e = Ears::new(MARGIN);
        e.begin("a");
        let motor = |n: usize| {
            (0..960).map(|k| {
                let t = (n * 960 + k) as f32 / 16000.0;
                ((1..14).map(|h| (std::f32::consts::TAU * (62.0 * t * h as f32).fract()).sin() / h as f32).sum::<f32>() * 1500.0 * (t / 6.0).min(1.0)) as i16
            }).collect::<Vec<_>>()
        };
        assert!(!over(&mut e, 0..300, 0.02, motor).contains(&Heard::Somebody));
        // before it says anything, too; there it need not learn first
        let mut e = Ears::new(MARGIN);
        e.begin("a");
        let quiet = [0.0; PARTS];
        assert!((0..200).all(|n| e.hear(&motor(n), &quiet) != Heard::Somebody));
        let mut e = Ears::new(MARGIN);
        e.begin("a");
        assert!((0..12).any(|n| e.hear(&speech(1, n, 2000.0), &quiet) == Heard::Somebody));
    }

    #[test]
    fn learns() {
        let mut e = Ears::new(MARGIN);
        e.judged(true);
        assert!(e.margin() < MARGIN);
        (0..40).for_each(|_| e.judged(false));
        assert_eq!(e.margin(), MOST);
        // so much that nobody gets through any more
        e.begin("a");
        assert!(!over(&mut e, 0..60, 0.1, |n| speech(1, n, 2500.0)).contains(&Heard::Somebody));
        (0..99).for_each(|_| e.judged(true));
        assert_eq!(e.margin(), LEAST);
        // another loudspeaker: what was learned does not count
        let leak = e.leak;
        e.begin("a");
        assert_eq!(e.leak, leak);
        e.begin("b");
        assert_eq!((e.leak, e.learned), ([0.03; PARTS], 0));
        // the user is known to be loud: somebody far away is not the user
        e.known(4000.0);
        assert!(!over(&mut e, 0..100, 0.0, |n| speech(1, n, 700.0)).contains(&Heard::Somebody));
    }
}
