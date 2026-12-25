//! What sort of day it has: a little creature's mood, kept as three numbers. No
//! clock runs for it: how much time went by is counted when somebody asks.
use crate::feel;
use crate::conf;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pet {
    /// 0 angry .. 1 in the best of moods; comes back to the middle in hours
    pub mood: f32,
    /// how close you are: talks and strokes; less after days without
    pub close: f32,
    /// seconds: when that was, and when somebody was there last
    pub t: i64,
    pub seen: i64,
    /// pushed around: how often in a row
    pub poked: u32,
}

/// what happens to it
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Deed {
    Stroke,
    Poke,
    Throw,
    Shake,
    Talk,
    Praise,
    Insult,
}

/// how the phone is: its battery is the creature's stomach
#[derive(Clone, Copy, Default, Debug)]
pub struct Phone {
    pub hour: u32,
    pub battery: i32,
    pub charging: bool,
}

const HOUR: f32 = 3600.0;

impl Pet {
    pub fn new(t: i64) -> Pet {
        Pet { mood: 0.6, close: 0.3, t, seen: t, poked: 0 }
    }
    pub fn load(t: i64) -> Pet {
        let v: Vec<f64> = conf::get("pet").unwrap_or_default().split(' ').filter_map(|x| x.parse().ok()).collect();
        match v[..] {
            [m, c, at, seen] if at <= t as f64 => Pet { mood: (m as f32).clamp(0.0, 1.0), close: (c as f32).clamp(0.0, 1.0), t: at as i64, seen: seen as i64, poked: 0 },
            _ => Pet::new(t),
        }
    }
    pub fn keep(&self) {
        conf::set(&[("pet", Some(format!("{:.3} {:.3} {} {}", self.mood, self.close, self.t, self.seen)))]);
    }
    fn go(&mut self, t: i64) {
        let h = (t - self.t).max(0) as f32 / HOUR;
        self.mood = 0.6 + (self.mood - 0.6) * (-h / 2.0).exp();
        // (the first day costs nothing)
        let away = ((t - self.seen) as f32 / HOUR - 24.0).max(0.0);
        self.close = (self.close - away.min(h) * 0.004).max(0.05);
        if h * 60.0 > 1.0 {
            self.poked = 0;
        }
        self.t = t;
    }

    /// how it feels now
    pub fn now(&mut self, t: i64) -> f32 {
        self.go(t);
        self.mood
    }

    /// something was done to it: the face it makes about that
    pub fn did(&mut self, d: Deed, t: i64, n: u32) -> &'static str {
        self.go(t);
        self.seen = t;
        let (mood, close) = match d {
            Deed::Stroke => (0.16, 0.02),
            Deed::Talk => (0.04, 0.01),
            Deed::Praise => (0.2, 0.02),
            Deed::Poke => (-0.16, 0.0),
            Deed::Throw => (-0.12, -0.005),
            Deed::Shake => (-0.2, -0.005),
            Deed::Insult => (-0.3, -0.01),
        };
        self.mood = (self.mood + mood).clamp(0.0, 1.0);
        self.close = (self.close + close).clamp(0.05, 1.0);
        let one = |l: &[&'static str]| l[n as usize % l.len()];
        match d {
            // (still angry: it takes more than one stroke)
            Deed::Stroke if self.mood < 0.35 => one(&["turnaway", "sulky", "sideeye"]),
            Deed::Stroke if self.close > 0.6 => one(&["nuzzle", "skipbeat", "flattered", "adoring", "cuddly"]),
            Deed::Stroke => one(&["nuzzle", "coaxing", "flattered", "content", "relaxed"]),
            Deed::Poke => {
                self.poked += 1;
                // (one never knows; but in the end it has enough)
                if self.poked < 6 {
                    match n % 20 {
                        12..=14 => return one(&["deaf", "whatever", "turnaway"]),
                        15 | 16 => return "playdead",
                        17..=19 => return one(&["ticklish", "eyepop", "sneeze", "cowering"]),
                        _ => {}
                    }
                }
                const WORSE: [&str; 6] = ["irritated", "sideeye", "gritting", "boiling", "swearing", "exploding"];
                WORSE[(self.poked as usize - 1).min(5)]
            }
            Deed::Throw => one(&["startled", "eyepop", "dizzy", "grudge", "swearing"]),
            Deed::Shake => one(&["dizzy", "queasy", "hypnotized"]),
            Deed::Talk | Deed::Praise => one(&["smug", "content"]),
            Deed::Insult => one(&["grudge", "turnaway"]),
        }
    }

    /// Somebody looks after a long time: what it shows of that
    pub fn back(&mut self, t: i64, n: u32) -> Option<&'static str> {
        let h = (t - self.seen) as f32 / HOUR;
        self.go(t);
        if h < 3.0 {
            return None;
        }
        self.seen = t;
        let l: &[&str] = if self.close > 0.5 { &["missingyou", "hyped", "coaxing", "overjoyed"] } else { &["sideeye", "sulky", "judging", "turnaway"] };
        Some(l[n as usize % l.len()])
    }

    /// what it does when nobody asks anything
    pub fn plays(&mut self, t: i64, p: Phone, n: u32) -> &'static str {
        self.go(t);
        let night = p.hour >= 23 || p.hour < 6;
        let mut l: Vec<&str> = Vec::new();
        if p.charging {
            l.extend(["delicious", "charging", "content", "electric"]);
        } else if p.battery > 0 && p.battery <= 15 {
            l.extend(["hungry", "selfpity", "exhausted", "soulout", "pleading", "faketears"]);
        }
        if night {
            l.extend(["sleepwalk", "dozing", "yawning", "judging", "night"]);
        } else if (6..9).contains(&p.hour) {
            l.extend(["yawning", "hyped", "sneeze"]);
        }
        l.extend(match self.mood {
            m if m < 0.3 => ["grudge", "turnaway", "counting", "boiling", "sulky", "contempt", "lurking"].iter(),
            m if m < 0.75 => ["nosy", "sizeup", "sideeye", "hiccup", "sneeze", "crosseyed", "deaf", "showoff", "peeking", "judging", "laggy", "chasefly", "nodoff", "lurking", "playdead"].iter(),
            _ => ["victorious", "dancing", "singing", "puddle", "highfive", "sneakyjoy", "playful", "coaxing", "holdlaugh", "chasefly", "lurking", "ticklish", "showoff"].iter(),
        });
        if self.close > 0.6 {
            l.extend(["nuzzle", "missingyou", "peeking", "skipbeat"]);
        }
        if (t - self.seen) as f32 / HOUR > 6.0 {
            l.extend(["lonely", "missingyou", "bored"]);
        }
        l[n as usize % l.len()]
    }

    /// in words, for the AI
    pub fn words(&mut self, t: i64, p: Phone) -> String {
        self.go(t);
        let mut s = vec![match self.mood {
            m if m < 0.3 => "đang cáu, còn thù vụ vừa rồi",
            m if m < 0.5 => "hơi quạu",
            m if m < 0.75 => "bình thường, hơi láo",
            _ => "đang vui, vênh váo",
        }];
        if !p.charging && p.battery > 0 && p.battery <= 15 {
            s.push("đói (sắp hết pin)");
        }
        if p.charging {
            s.push("đang được ăn (sạc)");
        }
        if p.hour >= 23 || p.hour < 6 {
            s.push("buồn ngủ");
        }
        s.push(match self.close {
            c if c < 0.3 => "chưa thân với người dùng",
            c if c < 0.65 => "khá thân với người dùng",
            _ => "rất thân với người dùng",
        });
        s.join(", ")
    }
}

/// a feeling by its name (all of them here are known: see the test)
pub fn face(name: &str) -> usize {
    feel::find(name).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn a_day() {
        let day = Phone { hour: 14, battery: 80, charging: false };
        let mut p = Pet::new(0);
        // pushed around it gets worse, and that is forgotten
        let l: Vec<_> = (0..7).map(|n| p.did(Deed::Poke, n, 0)).collect();
        assert!(l[0] == "irritated" && l[5] == "exploding" && l[6] == "exploding" && p.mood < 0.05, "{l:?}");
        assert!(p.words(7, day).contains("cáu"));
        assert_eq!(p.did(Deed::Stroke, 8, 0), "turnaway");
        for n in 0..4 {
            p.did(Deed::Stroke, 9 + n, 0);
        }
        assert_eq!(p.did(Deed::Stroke, 14, 0), "nuzzle");
        p.did(Deed::Insult, 20, 0);
        assert_eq!(p.did(Deed::Poke, 9 * 3600, 0), "irritated");
        // a while without you
        assert!(p.back(9 * 3600 + 60, 0).is_none() && p.back(20 * 3600, 0).is_some() && p.back(20 * 3600 + 5, 0).is_none());
        let was = p.close;
        p.go(24 * 3600 * 9);
        assert!(p.close < was && p.close >= 0.05 && (p.mood - 0.6).abs() < 0.01);
    }

    #[test]
    fn it_plays() {
        for (hour, battery, charging, must) in [(2, 80, false, "dozing"), (14, 9, false, "hungry"), (14, 50, true, "delicious"), (7, 50, false, "hyped")] {
            let q = Phone { hour, battery, charging };
            for mood in [0.1, 0.5, 0.9] {
                let l: BTreeSet<_> = (0..60).map(|n| Pet { mood, close: 0.8, ..Pet::new(0) }.plays(0, q, n)).collect();
                assert!(l.contains(must) && l.len() > 10, "{hour} {mood}: {l:?}");
                assert!(l.iter().all(|n| feel::find(n).is_some()), "{l:?}");
            }
        }
        for d in [Deed::Stroke, Deed::Throw, Deed::Shake, Deed::Talk, Deed::Praise, Deed::Insult, Deed::Poke] {
            for n in 0..6 {
                for mood in [0.0, 0.9] {
                    let mut p = Pet { mood, close: 0.9, ..Pet::new(0) };
                    assert!(feel::find(p.did(d, 1, n)).is_some());
                    assert!(p.back(90_000, n).is_some_and(|n| feel::find(n).is_some()));
                }
            }
        }
    }
}
