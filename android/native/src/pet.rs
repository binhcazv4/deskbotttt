//! What sort of day it has: a little creature's mood, kept as three numbers. No
//! clock runs for it: how much time went by is counted when somebody asks.
use crate::conf;
use crate::feel;
use crate::scenes::{self, scene};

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
            Deed::Stroke if self.mood < 0.35 => one(&["turnaway", "sulky", "sideeye", "sidelong"]),
            Deed::Stroke if self.close > 0.6 => one(&["nuzzle", "skipbeat", "flattered", "adoring", "cuddly", "loveshot", "blushlines", "smooching"]),
            Deed::Stroke => one(&["nuzzle", "coaxing", "flattered", "content", "relaxed", "pleased", "lashes"]),
            Deed::Poke => {
                self.poked += 1;
                // (one never knows; but in the end it has enough)
                if self.poked < 6 {
                    match n % 20 {
                        10..=12 => return one(&["deaf", "whatever", "turnaway", "zipped"]),
                        13 | 14 => return one(&["playdead", "flatline", "tvoff"]),
                        15..=19 => return one(&["ticklish", "eyepop", "sneeze", "cowering", "cracked", "eyefall", "dodging", "jellied", "seeingstars"]),
                        _ => {}
                    }
                }
                const WORSE: [&str; 6] = ["irritated", "sideeye", "gritting", "boiling", "swearing", "exploding"];
                WORSE[(self.poked as usize - 1).min(5)]
            }
            Deed::Throw => one(&["startled", "eyepop", "dizzy", "grudge", "swearing", "seeingstars", "bonking", "whirling"]),
            Deed::Shake => one(&["dizzy", "queasy", "hypnotized", "seeingstars", "marbles"]),
            Deed::Talk | Deed::Praise => one(&["smug", "content"]),
            Deed::Insult => one(&["grudge", "turnaway", "stern"]),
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
        let l: &[&str] = if self.close > 0.5 { &["missingyou", "hyped", "coaxing", "overjoyed", "leaping", "peekaboo", "starryeyed"] } else { &["sideeye", "sulky", "judging", "turnaway", "clockwatch", "stern"] };
        Some(l[n as usize % l.len()])
    }

    /// what it does when nobody asks anything
    pub fn plays(&mut self, t: i64, p: Phone, n: u32) -> &'static str {
        self.go(t);
        let mut seed = n.wrapping_add(1).wrapping_mul(2_654_435_761) | 1;
        let mut dice = |of: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed >> 5) as usize % of.max(1)
        };
        let night = p.hour >= 23 || p.hour < 6;
        // what kind of day it is
        let today = special(t, p.hour);
        if !today.is_empty() && dice(5) == 0 {
            return today[dice(today.len())];
        }
        // more often than not something drawn: a game, an act, what goes with the hour
        if dice(10) < 6 {
            let mut l = vec!["play"; 6];
            match p.hour {
                _ if night => l.extend(["night", "night", "sleepy"]),
                6..=8 => l.extend(["morning", "morning"]),
                11 | 12 | 18 | 19 => l.extend(["food", "delicious"]),
                13 | 14 => l.push("sleepy"),
                _ => l.push("work"),
            }
            if !p.charging && p.battery > 0 && p.battery <= 15 {
                l.extend(["bad", "sleepy"]);
            }
            l.extend(match self.mood {
                m if m < 0.3 => ["angry", "angry", "bad", "stern"].iter(),
                m if m < 0.75 => ["silly", "funny", "bored", "cool", "thinking", "game"].iter(),
                _ => ["happy", "party", "music", "funny", "sport"].iter(),
            });
            if self.close > 0.6 {
                l.push("loving");
            }
            if (t - self.seen) as f32 / HOUR > 6.0 {
                l.push("sad");
            }
            let l: Vec<usize> = scenes::with(l[dice(l.len())]).filter(|k| scene(*k).small).collect();
            if !l.is_empty() {
                return scene(l[dice(l.len())]).name;
            }
        }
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
        l[dice(l.len())]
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

/// Days that are not like others: what it does then, now and again
fn special(t: i64, hour: u32) -> &'static [&'static str] {
    let d = crate::own::local(t);
    let (y, m, day) = (d.tm_year + 1900, d.tm_mon + 1, d.tm_mday);
    // the first day of the lunar year, the middle of autumn
    const TET: [(i32, i32, i32); 9] = [(2027, 2, 6), (2028, 1, 26), (2029, 2, 13), (2030, 2, 2), (2031, 1, 23), (2032, 2, 11), (2033, 1, 31), (2034, 2, 19), (2035, 2, 8)];
    const MOON: [(i32, i32, i32); 6] = [(2027, 9, 15), (2028, 10, 3), (2029, 9, 22), (2030, 9, 12), (2031, 10, 1), (2032, 9, 19)];
    // (days since then, near enough)
    let since = |l: &[(i32, i32, i32)]| l.iter().find(|x| x.0 == y).map(|x| (m - x.1) * 30 + day - x.2);
    match (m, day) {
        _ if since(&TET).is_some_and(|n| (-7..=6).contains(&n)) => &["lanterns", "luckymoney", "fireworks", "bloom", "partyhat"],
        _ if since(&MOON).is_some_and(|n| (-3..=1).contains(&n)) => &["lanterns", "moonphase"],
        (12, 18..=26) => &["xmastree", "snowman", "snowing", "unboxing"],
        (12, 31) | (1, 1 | 2) => &["fireworks", "countdown", "partyhat", "balloons"],
        (2, 14) | (3, 8) | (10, 20) => &["loveshot", "cupid", "bloom", "balloons", "smooching"],
        (10, 28..=31) => &["ghosts", "spidey", "devilish"],
        _ => match (d.tm_wday, hour) {
            (5, 17..=22) | (6, 18..=22) => &["disco", "partyhat", "headbang", "moonwalk"],
            (1, 6..=10) => &["coffee", "flopping", "clockwatch"],
            _ => &[],
        },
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
                let l: BTreeSet<_> = (0..900).map(|n| Pet { mood, close: 0.8, ..Pet::new(0) }.plays(0, q, n)).collect();
                assert!(l.contains(must) && l.len() > 60, "{hour} {mood}: {l:?}");
                assert!(l.iter().all(|n| feel::find(n).is_some()), "{l:?}");
            }
        }
        // every day of some years: all it knows of them
        for day in 0..1500i64 {
            for hour in [7, 12, 20] {
                assert!(special(1_798_000_000 + day * 86_400, hour).iter().all(|n| feel::find(n).is_some_and(|n| n > 0)));
            }
        }
        assert!(special(1_801_900_000, 9).contains(&"luckymoney"), "Tết 2027");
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
