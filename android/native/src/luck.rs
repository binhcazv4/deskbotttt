//! Chance, with a character: which way it listens, talks, waits, wakes and goes
//! back to sleep this time, what its eyes are like today, which rare ones it
//! has. How it feels weighs in, and nothing comes twice in a row.
use crate::conf;
use crate::feel::{Look, PLAIN};
use crate::sigil::WAYS;
use crate::skins::{self, Skin};

/// what it is like now
#[derive(Clone, Copy, Debug)]
pub struct Mind {
    /// 0 angry .. 1 in the best of moods
    pub mood: f32,
    pub sleepy: bool,
}

pub struct Luck {
    seed: u32,
    last: [u8; 7],
    /// what it played by itself
    played: std::collections::VecDeque<usize>,
}
/// (so many of them do not come back)
const PLAYED: usize = 40;

/// how it wakes (Island::wakes)
pub const PLAINLY: u8 = 0;
pub const STARTLED: u8 = 1;
pub const ONE_EYE: u8 = 2;
pub const GLARE: u8 = 3;
pub const FLASH: u8 = 4;
/// how the drops go while it thinks (Island::spin)
pub const SPINS: u8 = 5;

/// The rare eyes: out of a hundred
pub const RARE: [(&str, u32); 11] = [
    ("sharingan", 22), ("byakugan", 16), ("ghoul", 14), ("geass", 12), ("shinigami", 10), ("sixeyes", 8), ("mangekyou", 7), ("rinnegan", 5), ("eternal", 3), ("rinnetomoe", 2), ("rinnesharingan", 1),
];

/// one of them for a number: each as often as it says
pub fn rare(dice: u32) -> &'static str {
    let mut n = dice % 100;
    for (name, w) in RARE {
        if n < w {
            return name;
        }
        n -= w;
    }
    RARE[0].0
}

impl Luck {
    pub fn new(seed: u32) -> Luck {
        Luck { seed: seed | 1, last: [u8::MAX; 7], played: Default::default() }
    }
    pub fn dice(&mut self, of: u32) -> u32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 4) % of.max(1)
    }
    /// one of them by weight, not the one of last time
    fn one(&mut self, what: usize, all: &[(u8, u32)]) -> u8 {
        let last = self.last[what];
        let free = |x: &&(u8, u32)| x.0 != last;
        let sum = all.iter().filter(free).map(|x| x.1).sum();
        let mut n = self.dice(sum);
        for (v, w) in all.iter().filter(free) {
            if n < *w {
                self.last[what] = *v;
                return *v;
            }
            n -= w;
        }
        all[0].0
    }

    /// The ways to hear (numbers of `hears`, see `own`): the one to begin with, and
    /// two more for a long talk. `worn`: it has ears and a face of its own already
    pub fn hears(&mut self, m: Mind, worn: bool) -> [u8; 3] {
        let all: &[(u8, u32)] = match m {
            // sulks, judges, writes everything down
            m if m.mood < 0.35 => &[(8, 6), (19, 6), (5, 2), (13, 2), (17, 2), (14, 1), (16, 1)],
            m if m.sleepy => &[(9, 5), (13, 5), (7, 3), (18, 2), (12, 2), (5, 1), (20, 1)],
            m if m.mood > 0.78 => &[(6, 4), (10, 4), (15, 4), (18, 4), (20, 4), (11, 3), (14, 3), (5, 1), (12, 1)],
            _ => &[(5, 2), (6, 2), (7, 1), (8, 1), (10, 3), (11, 3), (12, 2), (13, 2), (14, 2), (15, 3), (16, 3), (17, 3), (18, 2), (19, 2), (20, 3)],
        };
        // (popcorn before a cat's mouth would be too much)
        let plain: Vec<(u8, u32)> = all.iter().copied().filter(|w| !worn || !matches!(w.0, 10 | 15 | 16 | 17 | 18)).collect();
        let first = self.one(0, &plain);
        let more = [self.one(0, &plain), self.one(0, &plain)];
        self.last[0] = first;
        [first, more[0], more[1]]
    }
    /// What it turns into by itself
    pub fn skin(&mut self, m: Mind, close: f32) -> Skin {
        use Skin::*;
        let l: &[(Skin, u32)] = match m {
            m if m.mood < 0.35 => &[(Venom, 5), (Dragon, 3), (Imp, 4), (Shark, 3), (Ninja, 2), (Spider, 2), (Flame, 3), (Pumpkin, 1), (NoFace, 1), (Rooster, 1)],
            m if m.sleepy => &[(Owl, 5), (Boo, 3), (Bat, 4), (NoFace, 2), (Cat, 2), (Slime, 2), (Cloud, 3), (Bear, 2), (Alien, 2), (Wizard, 1), (Snail, 1), (Hedgehog, 1)],
            m if m.mood > 0.78 => &[(Dog, 4), (Kirby, 2), (Rabbit, 3), (Frog, 2), (Slime, 1), (Fox, 2), (Octopus, 2), (Unicorn, 3), (Penguin, 3), (Monkey, 3), (Duck, 3), (Angel, 2), (Sprout, 2), (Bee, 2), (Lion, 2), (Pig, 2)],
            _ => &[
                (Crew, 2), (Cat, 4), (Boo, 2), (Slime, 2), (Fox, 2), (Frog, 2), (Octopus, 2), (Owl, 1), (Dragon, 1), (NoFace, 1), (Kirby, 1), (Rabbit, 2), (Dog, 2), (Venom, 1), //
                (Penguin, 2), (Bear, 2), (Pig, 2), (Monkey, 2), (Lion, 2), (Deer, 1), (Unicorn, 2), (Bee, 2), (Shark, 2), (Spider, 1), (Bat, 1), (Hedgehog, 2), (Imp, 1), (Angel, 1), (Robot, 2), (Alien, 2), (Wizard, 2), (Ninja, 2), (Cactus, 2), (Pumpkin, 1), (Duck, 2), (Mushroom, 2), (Snail, 2), (Flame, 1), (Cloud, 2), (Rooster, 2), (Cow, 2), (Sprout, 2),
            ],
        };
        // (close to you it likes to be stroked)
        let soft = |s: Skin| close > 0.6 && matches!(s, Cat | Dog | Rabbit | Bear | Penguin | Fox);
        let l = l.iter().map(|x| (x.0, if soft(x.0) { x.1 * 2 } else { x.1 })).collect::<Vec<_>>();
        let l: Vec<(u8, u32)> = l.iter().map(|x| (x.0 as u8, x.1)).collect();
        let n = self.one(5, &l);
        skins::ALL.iter().find(|s| s.skin as u8 == n).map_or(No, |s| s.skin)
    }
    /// What it does, small, while nobody asks: 0 a face, 1 rare eyes, 2 it turns
    /// into something, 3 dives, 4 crawls, 5 lets a drop hang, 6 there are two of it,
    /// 7 some faces one after the other
    pub fn trick(&mut self, worn: bool) -> u8 {
        self.one(6, if worn { &[(3, 3), (4, 3), (6, 2), (0, 2)] } else { &[(0, 7), (1, 3), (2, 7), (3, 3), (4, 3), (5, 2), (6, 3), (7, 5)] })
    }
    /// It was not seen among the last ones (and now it is)
    pub fn fresh(&mut self, n: usize) -> bool {
        if self.played.contains(&n) {
            return false;
        }
        self.played.push_back(n);
        if self.played.len() > PLAYED {
            self.played.pop_front();
        }
        true
    }
    /// 0 a plain blink, 1 twice, 2 slowly, 3 and 4 with one eye
    pub fn blinks(&mut self) -> u8 {
        match self.dice(20) {
            0..=2 => 1,
            3 | 4 => 2,
            5 => 3,
            6 => 4,
            _ => 0,
        }
    }
    /// of `talks`
    pub fn talks(&mut self) -> u8 {
        self.one(1, &[(1, 4), (3, 3), (4, 3)])
    }
    pub fn wakes(&mut self, m: Mind) -> u8 {
        self.one(2, match m {
            m if m.mood < 0.35 => &[(GLARE, 6), (FLASH, 2), (PLAINLY, 1)],
            m if m.sleepy => &[(ONE_EYE, 5), (STARTLED, 3), (GLARE, 2), (PLAINLY, 1)],
            _ => &[(PLAINLY, 3), (STARTLED, 3), (ONE_EYE, 3), (GLARE, 2), (FLASH, 1)],
        })
    }
    /// back to sleep: with which face, for how many seconds
    pub fn bye(&mut self, m: Mind) -> Option<(&'static str, f32)> {
        const ALL: [(&str, f32); 7] = [("lightsout", 1.3), ("yawning", 1.9), ("winking", 1.0), ("eyeroll", 1.5), ("turnaway", 1.4), ("farewell", 1.5), ("dozing", 1.6)];
        let n = self.one(3, match m {
            m if m.mood < 0.35 => &[(4, 5), (3, 4), (0, 3)],
            m if m.sleepy => &[(1, 5), (6, 3), (0, 3)],
            _ => &[(0, 3), (1, 1), (2, 3), (3, 2), (5, 2), (99, 3)],
        });
        ALL.get(n as usize).copied()
    }
    pub fn spin(&mut self) -> u8 {
        self.one(4, &[(0, 1), (1, 1), (2, 1), (3, 1), (4, 1)])
    }

    /// it says something to itself, only in letters
    pub fn mutters(&mut self, m: Mind, hungry: bool, hour: u32) -> (&'static str, &'static str) {
        let l: &[(&str, &str)] = match m {
            _ if hungry => &[("Đói. Cắm sạc cho t đi, đứng đó nhìn à.", "hungry"), ("Pin vầy mà m còn lướt được hả.", "judging"), ("T mà tắt là tại m đó.", "selfpity")],
            m if m.mood < 0.35 => &[("Chuyện hồi nãy t chưa quên đâu.", "grudge"), ("Đừng có chọc. T cắn.", "glaring"), ("Hừ.", "turnaway")],
            _ if (6..10).contains(&hour) => &[("Dậy rồi hả, tưởng m ngủ luôn.", "judging"), ("Sáng ra mặt m nhìn cũng thường.", "sizeup"), ("Bữa nay làm được gì không hay lại lướt.", "sideeye")],
            m if m.mood > 0.78 => &[("T đẹp trai quá trời, tiếc là m chỉ có một con.", "showoff"), ("Nay t vui, m xin gì xin lẹ đi.", "victorious"), ("Khen t đi, đang rảnh.", "smug")],
            _ => &[
                ("Lướt nữa đi, mòn ngón tay chưa.", "judging"),
                ("T ngồi đây nãy giờ nha, có thấy không.", "sideeye"),
                ("Chán. M làm trò gì coi.", "bored"),
                ("T biết hết m đang coi gì đó nha. Giỡn thôi.", "nosy"),
                ("Uống nước đi, khô như ngói rồi.", "tsk"),
                ("Siri mà ở đây chắc nó ngủ gật rồi.", "contempt"),
                ("Có con ruồi. Để t.", "chasefly"),
                ("Ngồi thẳng lưng lên, nhìn như con tôm.", "sizeup"),
                ("T không nhớ m đâu. Hỏi vậy thôi.", "missingyou"),
            ],
        };
        l[self.dice(l.len() as u32) as usize]
    }
}

// ---- the eyes of the day --------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Day {
    pub vi: &'static str,
    pub tint: [f32; 3],
    pub look: Look,
}
const W: [f32; 3] = [1.0; 3];
pub const USUAL: Day = Day { vi: "trắng như thường", tint: W, look: PLAIN };
pub const DAYS: [Day; 12] = [
    USUAL,
    Day { vi: "xanh trời", tint: [0.55, 0.82, 1.0], look: PLAIN },
    Day { vi: "vàng mật", tint: [1.0, 0.84, 0.42], look: PLAIN },
    Day { vi: "hồng phấn", tint: [1.0, 0.72, 0.85], look: PLAIN },
    Day { vi: "xanh bạc hà", tint: [0.6, 1.0, 0.8], look: PLAIN },
    Day { vi: "tím khói", tint: [0.8, 0.7, 1.0], look: PLAIN },
    Day { vi: "cam đào", tint: [1.0, 0.73, 0.54], look: PLAIN },
    Day { vi: "mắt to", tint: W, look: Look { w: 1.12, h: 1.08, ..PLAIN } },
    Day { vi: "lim dim", tint: W, look: Look { up: [0.26; 2], ..PLAIN } },
    Day { vi: "mắt cao", tint: W, look: Look { w: 0.86, h: 1.1, ..PLAIN } },
    Day { vi: "mắt to mắt nhỏ", tint: W, look: Look { odd: 0.16, ..PLAIN } },
    Day { vi: "mắt xếch", tint: W, look: Look { up: [0.18; 2], slant: [11.0; 2], ..PLAIN } },
];

/// `n`: the number of the day. All of them once, then all in another order
pub fn day(n: i64) -> Day {
    let many = DAYS.len() as i64;
    let mut l = Luck::new((n.div_euclid(many) as u32).wrapping_mul(2_654_435_761) ^ 0x5bd1_e995);
    let mut all: Vec<usize> = (0..DAYS.len()).collect();
    for k in (1..all.len()).rev() {
        all.swap(k, l.dice(k as u32 + 1) as usize);
    }
    DAYS[all[n.rem_euclid(many) as usize]]
}
/// Late at night its eyes are heavy, hungry they are dull; while it eats they shine
pub fn by_hour(d: Day, hour: u32, battery: i32, charging: bool) -> Day {
    let mut d = d;
    if charging {
        d.tint = d.tint.map(|v| v + (1.0 - v) * 0.4);
        d.look.h *= 1.05;
    } else if (1..=15).contains(&battery) {
        d.tint = d.tint.map(|v| v * 0.72);
        d.look.up = d.look.up.map(|u| u.max(0.3));
    }
    if !charging && !(6..23).contains(&hour) {
        d.look.up = d.look.up.map(|u| u.max(0.24));
    }
    d
}
pub fn today() -> i64 {
    let t = crate::own::local(crate::own::now());
    i64::from(t.tm_year) * 366 + i64::from(t.tm_yday)
}
pub fn on() -> bool {
    crate::own::num("random") != 0
}

// ---- which ones were met -----------------------------------------------------------

fn album() -> Vec<(String, u32)> {
    let s = conf::get("album").unwrap_or_default();
    s.split(' ').filter_map(|x| x.split_once(':')).filter_map(|(n, c)| Some((n.to_string(), c.parse().ok()?))).collect()
}
/// It came by itself. Some: for the first time; how many there are now
pub fn met(name: &str) -> Option<usize> {
    RARE.iter().find(|r| r.0 == name)?;
    let mut l = album();
    let new = match l.iter_mut().find(|x| x.0 == name) {
        Some(x) => {
            x.1 += 1;
            false
        }
        None => {
            l.push((name.into(), 1));
            true
        }
    };
    conf::set(&[("album", Some(l.iter().map(|x| format!("{}:{}", x.0, x.1)).collect::<Vec<_>>().join(" ")))]);
    new.then_some(l.len())
}
pub fn called(name: &str) -> &'static str {
    WAYS.iter().find(|w| w.0 == name).map_or("", |w| w.1)
}
/// for the AI: "Sharingan (22%) 3 lần, ..; chưa gặp 8"
pub fn words() -> String {
    let l = album();
    let have: Vec<String> = RARE.iter().filter_map(|r| l.iter().find(|x| x.0 == r.0).map(|x| format!("{} ({}%) {} lần", called(r.0), r.1, x.1))).collect();
    format!("{}; chưa gặp {} con", if have.is_empty() { "chưa gặp con nào".into() } else { have.join(", ") }, RARE.len() - have.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn by_its_mood_and_never_twice() {
        let mut l = Luck::new(5);
        for (mood, sleepy, most) in [(0.1, false, [8, 19]), (0.6, true, [9, 13]), (0.9, false, [6, 10])] {
            let m = Mind { mood, sleepy };
            let (mut seen, mut last) = (BTreeMap::new(), 0);
            for _ in 0..600 {
                let [h, a, b] = l.hears(m, false);
                assert!(h != last && a != h && b != a && [h, a, b].iter().all(|h| (5..=20).contains(h)));
                assert!(l.hears(m, true).iter().all(|h| ![10, 15, 16, 17, 18].contains(h)));
                last = l.last[0];
                *seen.entry(h).or_insert(0) += 1;
            }
            let much = |h| seen.get(&h).copied().unwrap_or(0);
            assert!(seen.len() >= 7 && most.iter().all(|h| much(*h) > 600 / seen.len() as i32 / 2), "{seen:?}");
            let worn: BTreeSet<u8> = (0..200).map(|_| l.skin(m, 0.3) as u8).collect();
            assert!(worn.len() >= 4 && !worn.contains(&0), "{worn:?}");
            let w: BTreeSet<u8> = (0..200).map(|_| l.wakes(m)).collect();
            let b: BTreeSet<_> = (0..200).filter_map(|_| l.bye(m)).map(|b| b.0).collect();
            assert!(w.len() >= 3 && b.len() >= 3, "{w:?} {b:?}");
            assert!(b.iter().all(|n| crate::feel::find(n).is_some()), "{b:?}");
            for h in 0..24 {
                assert!(crate::feel::find(l.mutters(m, h % 5 == 0, h).1).is_some());
            }
        }
        assert_eq!((0..200).map(|_| l.spin()).collect::<BTreeSet<_>>().len(), SPINS as usize);
        assert_eq!((0..300).map(|_| l.trick(false)).collect::<BTreeSet<_>>(), (0..8).collect());
        assert!(l.fresh(7) && !l.fresh(7) && (100..100 + PLAYED).all(|n| l.fresh(n)) && l.fresh(7));
        assert!((0..300).all(|_| l.trick(true) != 2) && (0..300).map(|_| l.blinks()).collect::<BTreeSet<_>>().len() == 5);
        assert_eq!((0..200).map(|_| l.talks()).collect::<BTreeSet<_>>(), [1, 3, 4].into());
    }

    #[test]
    fn as_rare_as_it_says() {
        assert_eq!(RARE.iter().map(|r| r.1).sum::<u32>(), 100);
        assert_eq!((0..100).filter(|n| rare(*n) == "rinnesharingan").count(), 1);
        assert!(RARE.iter().all(|r| !called(r.0).is_empty()));
        let dir = std::env::temp_dir().join(format!("deskbot-luck-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        assert!(words().contains("chưa gặp 11"));
        assert!(met("rinnegan") == Some(1) && met("rinnegan").is_none() && met("ghoul") == Some(2) && met("happy").is_none());
        assert!(words().contains("Rinnegan (5%) 2 lần") && words().contains("chưa gặp 9"), "{}", words());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn each_day_another() {
        for from in [0i64, 120, 46_000] {
            let from = from / 12 * 12;
            let all: BTreeSet<_> = (from..from + 12).map(|n| day(n).vi).collect();
            assert!(all.len() == 12 && day(from) == day(from));
        }
        assert!((0..12).any(|n| day(n) != day(n + 12)));
    }
}
