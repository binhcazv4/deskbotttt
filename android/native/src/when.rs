//! Hiểu lúc nào: "10 phút nữa", "7 rưỡi tối mai", "8 giờ kém 15", "thứ hai hàng tuần
//! 9h", "ngày 31/12". Chỉ tính bằng giờ của máy, không hỏi ai cả.
use crate::own::local;
use crate::vi::{fold, modern};

/// một mẩu của câu: chữ, số, hay một dấu
#[derive(Clone, Debug)]
pub struct Bit {
    pub text: String,
    pub fold: String,
    pub num: Option<f64>,
    /// dính liền với mẩu trước
    pub glued: bool,
    /// từ chữ thứ mấy tới chữ thứ mấy
    pub at: (usize, usize),
}

pub fn bits(s: &str) -> Vec<Bit> {
    let c: Vec<char> = s.chars().collect();
    let mut l: Vec<Bit> = Vec::new();
    let mut k = 0;
    while k < c.len() {
        if c[k].is_whitespace() {
            k += 1;
            continue;
        }
        let from = k;
        let mut num = None;
        if c[k].is_ascii_digit() {
            while k < c.len() && (c[k].is_ascii_digit() || (matches!(c[k], '.' | ',') && c.get(k + 1).is_some_and(char::is_ascii_digit))) {
                k += 1;
            }
            num = number(&c[from..k].iter().collect::<String>());
        } else if c[k].is_alphabetic() {
            while k < c.len() && (c[k].is_alphabetic() || ('\u{300}'..='\u{36f}').contains(&c[k])) {
                k += 1;
            }
        } else {
            k += 1;
        }
        let text = modern(&c[from..k].iter().flat_map(|c| c.to_lowercase()).collect::<String>());
        l.push(Bit { fold: fold(&text), text, num, glued: l.last().is_some_and(|b| b.at.1 == from), at: (from, k) });
    }
    l
}
/// "1.500" là một nghìn rưỡi, "1.5" và "1,5" là một rưỡi
pub fn number(s: &str) -> Option<f64> {
    let marks: Vec<(usize, char)> = s.char_indices().filter(|c| !c.1.is_ascii_digit()).collect();
    let clean = |t: char| s.chars().filter(|c| *c != t).collect::<String>();
    let threes = |t: char| s.split(t).skip(1).all(|p| p.split([',', '.']).next().is_some_and(|p| p.len() == 3));
    match marks.as_slice() {
        [] => s.parse().ok(),
        [(at, m)] if s.len() - at - 1 == 3 && *at <= 3 && !s.starts_with('0') => clean(*m).parse().ok(),
        [_] => s.replace(',', ".").parse().ok(),
        l => {
            // dấu cuối khác các dấu trước thì là dấu thập phân
            let (first, last) = (l[0].1, l[l.len() - 1].1);
            if !threes(first) {
                return None;
            }
            if first == last { clean(first).parse().ok() } else { clean(first).replace(last, ".").parse().ok() }
        }
    }
}

/// những từ mà bỏ dấu rồi thì dễ nhầm với từ khác
const EASY_TO_MIX: [&str; 13] = ["sáu", "năm", "tối", "bảy", "chín", "tư", "mốt", "kém", "đêm", "tám", "tí", "các", "tới"];

/// một câu đã tách thành mẩu, để hỏi "có nói từ này không"
pub struct Text {
    pub b: Vec<Bit>,
    /// cả câu gõ không dấu
    pub plain: bool,
    pub used: Vec<bool>,
}
impl Text {
    pub fn new(s: &str) -> Text {
        let b = bits(s);
        Text { plain: s.is_ascii(), used: vec![false; b.len()], b }
    }
    /// những từ này, liền nhau, ở bất cứ đâu
    pub fn has(&self, w: &str) -> Option<(usize, usize)> {
        (0..self.b.len()).find_map(|k| self.words(k, w).map(|n| (k, n)))
    }
    pub fn has_any(&self, l: &[&str]) -> Option<(usize, usize)> {
        l.iter().find_map(|w| self.has(w))
    }
    pub fn is(&self, k: usize, w: &str) -> bool {
        let Some(b) = self.b.get(k) else { return false };
        b.text == w || (b.text.is_ascii() && b.num.is_none() && b.fold == fold(w) && (self.plain || !EASY_TO_MIX.contains(&w)))
    }
    pub fn any(&self, k: usize, l: &[&str]) -> bool {
        l.iter().any(|w| self.is(k, w))
    }
    /// nhiều từ liền nhau
    pub fn words(&self, k: usize, w: &str) -> Option<usize> {
        let mut n = k;
        for w in w.split(' ') {
            if !self.is(n, w) {
                return None;
            }
            n += 1;
        }
        Some(n)
    }
    pub fn one(&self, k: usize, l: &[&str]) -> Option<usize> {
        l.iter().find_map(|w| self.words(k, w))
    }
    fn whole(&self, k: usize) -> Option<u32> {
        self.b.get(k)?.num.filter(|n| n.fract() == 0.0 && *n >= 0.0 && *n < 1e9).map(|n| n as u32)
    }

    /// số bằng chữ số hay bằng lời: giá trị, mẩu tiếp theo
    fn count(&self, k: usize) -> Option<(f64, usize)> {
        if let Some(n) = self.b.get(k)?.num {
            return Some((n, k + 1));
        }
        const ONES: [(&str, u32); 9] = [("một", 1), ("hai", 2), ("ba", 3), ("bốn", 4), ("năm", 5), ("sáu", 6), ("bảy", 7), ("tám", 8), ("chín", 9)];
        const LAST: [(&str, u32); 5] = [("mốt", 1), ("tư", 4), ("lăm", 5), ("nhăm", 5), ("bẩy", 7)];
        let one = |k: usize| ONES.iter().find(|w| self.is(k, w.0)).map(|w| w.1);
        let last = |k: usize| LAST.iter().find(|w| self.is(k, w.0)).map(|w| w.1).or_else(|| one(k));
        if self.is(k, "mười") {
            return Some(last(k + 1).map_or((10.0, k + 1), |n| (f64::from(10 + n), k + 2)));
        }
        let n = one(k)?;
        if self.is(k + 1, "mươi") {
            return Some(last(k + 2).map_or((f64::from(n * 10), k + 2), |m| (f64::from(n * 10 + m), k + 3)));
        }
        // "hai lăm" là 25
        if n > 1 && self.any(k + 1, &["lăm", "nhăm", "mốt"]) {
            return last(k + 1).map(|m| (f64::from(n * 10 + m), k + 2));
        }
        Some((f64::from(n), k + 1))
    }
    fn unit(&self, k: usize) -> Option<i64> {
        let glued = self.b.get(k).is_some_and(|b| b.glued);
        [
            (1, &["giây", "s", "sec"][..]),
            (60, &["phút", "p", "ph", "phut", "min", "'"]),
            (3600, &["tiếng", "giờ", "h", "hour"]),
            (86400, &["ngày", "hôm"]),
            (604_800, &["tuần"]),
            (MONTH, &["tháng"]),
        ]
        .into_iter()
        .find(|u| self.any(k, u.1))
        .map(|u| u.0)
        .or(if glued && self.is(k, "m") { Some(60) } else if glued && self.is(k, "g") { Some(3600) } else { None })
    }
    /// một khoảng thời gian: bao nhiêu giây, mẩu tiếp theo
    fn long(&self, k: usize) -> Option<(i64, usize)> {
        let (mut sum, mut n, mut small) = (0i64, k, i64::MAX);
        loop {
            if let (true, Some(u)) = (self.is(n, "nửa"), self.unit(n + 1)) {
                return Some((sum + u / 2, n + 2));
            }
            let Some((v, m)) = self.count(n) else { break };
            let Some(u) = self.unit(m).filter(|u| *u < small) else {
                // "1 tiếng 30"
                if small == 3600 && v < 60.0 && !self.any(m, &["sáng", "trưa", "chiều", "tối"]) {
                    return Some((sum + v as i64 * 60, m));
                }
                break;
            };
            sum += (v * u as f64) as i64;
            (n, small) = (m + 1, u);
            if self.is(n, "rưỡi") {
                return Some((sum + u / 2, n + 1));
            }
        }
        (sum > 0).then_some((sum, n))
    }
    fn part(&self, k: usize) -> Option<Part> {
        [(Part::Morning, "sáng"), (Part::Noon, "trưa"), (Part::Afternoon, "chiều"), (Part::Evening, "tối"), (Part::Night, "đêm"), (Part::Night, "khuya")].into_iter().find(|p| self.is(k, p.1)).map(|p| p.0)
    }
    /// thứ mấy: 0 chủ nhật .. 6 thứ bảy
    fn weekday(&self, k: usize) -> Option<(u8, usize)> {
        if let Some(n) = self.one(k, &["chủ nhật", "cn"]) {
            return Some((0, n));
        }
        // ("t" một mình là t, nên chỉ "t2" viết liền mới là thứ hai)
        let short = self.is(k, "t") && self.b.get(k + 1).is_some_and(|b| b.glued && b.num.is_some());
        if !short && !self.is(k, "thứ") {
            return None;
        }
        let (n, next) = match self.count(k + 1) {
            Some((n, m)) if n.fract() == 0.0 => (n as u8, m),
            _ if self.is(k + 1, "tư") => (4, k + 2),
            _ => return None,
        };
        (2..=7).contains(&n).then_some((n - 1, next))
    }
}

/// (một số không trùng với bao nhiêu ngày cả)
const MONTH: i64 = 30 * 86400 + 7;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Morning,
    Noon,
    Afternoon,
    Evening,
    Night,
}
impl Part {
    fn hour(self) -> u32 {
        match self {
            Part::Morning => 8,
            Part::Noon => 12,
            Part::Afternoon => 15,
            Part::Evening => 20,
            Part::Night => 22,
        }
    }
    /// giờ người ta nói thành giờ của đồng hồ (24: nửa đêm hôm sau)
    fn put(self, h: u32) -> u32 {
        match (self, h) {
            (Part::Morning, 12) => 0,
            (Part::Noon, 1..=3) | (Part::Afternoon, 1..=7) | (Part::Evening, 4..=11) | (Part::Night, 8..=11) => h + 12,
            (Part::Evening | Part::Night, 12) => 24,
            (Part::Night, 0..=5) => h + 24,
            _ => h,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Day {
    /// bao nhiêu ngày nữa
    In(i64),
    /// thứ mấy, tuần sau
    Week(u8, bool),
    /// ngày, tháng, năm
    Date(u32, Option<u32>, Option<i32>),
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Every {
    #[default]
    Once,
    Secs(i64),
    /// những thứ nào (bit 0: chủ nhật)
    Days(u8),
    /// ngày mấy hàng tháng
    Month(u32),
}
pub const ALL_DAYS: u8 = 0x7f;
const WORK: u8 = 0b011_1110;

#[derive(Clone, Debug)]
pub struct When {
    pub at: i64,
    pub every: Every,
    /// người ta không nói giờ nào, ta đoán
    pub guess: bool,
    /// những mẩu câu đã dùng vào việc này
    pub used: Vec<bool>,
}

fn make(y: i32, mon: i32, d: i32, h: i32, m: i32) -> i64 {
    let mut t: libc::tm = unsafe { std::mem::zeroed() };
    (t.tm_year, t.tm_mon, t.tm_mday, t.tm_hour, t.tm_min, t.tm_isdst) = (y, mon, d, h, m, -1);
    unsafe { libc::mktime(&mut t) as i64 }
}

#[derive(Default)]
struct Found {
    span: Option<i64>,
    /// "3 tháng nữa"
    months: i32,
    day: Option<Day>,
    part: Option<Part>,
    /// giờ, phút, đã rõ là giờ 24
    clock: Option<(u32, u32, bool)>,
    every: Every,
    vague: bool,
    /// có chữ "lúc", "h", ":"... chứ không chỉ một con số
    sure: bool,
}

/// tìm trong câu; `loose`: nhận cả khoảng thời gian không có "nữa" (câu ra lệnh)
fn find(t: &mut Text, loose: bool) -> Found {
    let mut f = Found::default();
    let mut k = 0;
    while k < t.b.len() {
        let Some(n) = take(t, k, &mut f, loose) else {
            k += 1;
            continue;
        };
        let n = n.max(k + 1).min(t.b.len());
        // chữ nối trước nó cũng là của nó
        if k > 0 && !t.used[k - 1] && t.any(k - 1, &["lúc", "vào", "hồi", "tầm", "khoảng", "cỡ", "trong", "sau", "đến", "tới", "từ"]) {
            t.used[k - 1] = true;
            if k > 1 && t.any(k - 2, &["vào"]) {
                t.used[k - 2] = true;
            }
        }
        t.used[k..n].iter_mut().for_each(|u| *u = true);
        k = n;
    }
    f
}

fn take(t: &Text, k: usize, f: &mut Found, loose: bool) -> Option<usize> {
    let once = f.every == Every::Once;
    // ---- lặp lại
    if once {
        if let Some(n) = t.one(k, &["mỗi", "mọi", "hàng", "hằng", "cứ mỗi", "cứ", "các"]) {
            if let Some((w, mut n)) = t.weekday(n) {
                let mut days = 1u8 << w;
                while let Some((w, m)) = if t.any(n, &["và", ",", "với"]) { t.weekday(n + 1) } else { t.weekday(n) } {
                    (days, n) = (days | 1 << w, m);
                }
                f.every = Every::Days(days);
                return Some(n);
            }
            if let Some(p) = t.part(n) {
                (f.every, f.part) = (Every::Days(ALL_DAYS), Some(p));
                return Some(n + 1);
            }
            if t.is(n, "ngày") {
                f.every = Every::Days(ALL_DAYS);
                return Some(n + 1);
            }
            if t.is(n, "tuần") {
                f.every = Every::Days(0);
                return Some(n + 1);
            }
            if t.is(n, "tháng") {
                f.every = Every::Month(0);
                return Some(n + 1);
            }
            if let Some((s, m)) = t.long(n) {
                f.every = Every::Secs(s.max(60));
                return Some(m);
            }
            if let Some(u) = t.unit(n).filter(|u| *u >= 60) {
                f.every = Every::Secs(u);
                return Some(n + 1);
            }
        }
        if let Some(n) = t.one(k, &["ngày nào cũng", "suốt tuần"]) {
            f.every = Every::Days(ALL_DAYS);
            return Some(n);
        }
        if let Some(n) = t.one(k, &["ngày thường", "ngày trong tuần", "ngày đi làm", "ngày đi học"]) {
            f.every = Every::Days(WORK);
            return Some(n);
        }
        // "từ thứ hai đến thứ sáu", "t2 - t7"
        if let Some((a, n)) = t.weekday(k).filter(|w| t.any(w.1, &["đến", "tới", "-", "–"])) {
            if let Some((b, n)) = t.weekday(n + 1).filter(|b| b.0 != a) {
                f.every = Every::Days((0..7).filter(|d| (d + 7 - a) % 7 <= (b + 7 - a) % 7).fold(0, |m, d| m | 1 << d));
                return Some(n);
            }
        }
    }
    // "thứ hai hàng tuần", "ngày 5 hàng tháng"
    if let Some(n) = t.one(k, &["hàng tuần", "hằng tuần", "mỗi tuần"]) {
        f.every = Every::Days(0);
        return Some(n);
    }
    // ---- khoảng
    if f.span.is_none() {
        if let Some(n) = t.one(k, &["lát nữa", "lát sau", "tí nữa", "tý nữa", "chút nữa", "tẹo nữa", "xíu nữa", "một lát nữa", "một chút nữa"]) {
            (f.span, f.vague) = (Some(20 * 60), true);
            return Some(n);
        }
        let from = t.one(k, &["trong vòng", "trong", "sau"]).unwrap_or(k);
        if let Some((s, n)) = t.long(from) {
            // ("7h toi mai" gõ không dấu là tối mai)
            let after = t.any(n, &["nữa", "sau", "nx"]) || t.b.get(n).is_some_and(|b| b.text == "tới");
            // ("2 giờ", "8h" trống không là một lúc, "2 tiếng" mới là một khoảng)
            let bare = loose && f.clock.is_none() && t.any(t.count(k).map_or(k + 1, |c| c.1), &["tiếng", "phút", "p", "ph", "phut", "giây", "s", "'"]);
            if after || from > k || bare {
                if s % MONTH == 0 {
                    f.months = (s / MONTH) as i32;
                    f.span = Some(0);
                } else {
                    f.span = Some(s);
                }
                return Some(n + usize::from(after));
            }
        }
    }
    // ---- ngày
    if f.day.is_none() {
        let with = |f: &mut Found, d: Day, n: usize| {
            f.day = Some(d);
            Some(n)
        };
        if let Some(p) = t.part(k) {
            if let Some(d) = [("nay", 0), ("mai", 1), ("mốt", 2), ("kia", 2)].iter().find(|w| t.is(k + 1, w.0)) {
                f.part = f.part.or(Some(p));
                return with(f, Day::In(d.1), k + 2);
            }
            if let Some((w, n)) = t.weekday(k + 1) {
                f.part = f.part.or(Some(p));
                return with(f, Day::Week(w, false), n);
            }
        }
        for (w, d) in [("hôm nay", 0), ("bữa nay", 0), ("ngày mai", 1), ("hôm sau", 1), ("ngày mốt", 2), ("ngày kia", 2), ("ngày kìa", 3)] {
            if let Some(n) = t.words(k, w) {
                return with(f, Day::In(d), n);
            }
        }
        // ("Mai" cũng là tên người: viết hoa giữa câu thì không phải ngày mai)
        if t.any(k, &["mai", "mốt"]) && (k == 0 || !t.b[k].at_upper()) {
            return with(f, Day::In(if t.is(k, "mai") { 1 } else { 2 }), k + 1);
        }
        if let Some((w, n)) = t.weekday(k) {
            let next = t.one(n, &["tuần sau", "tuần tới"]);
            if let Some(m) = t.one(n, &["hàng tuần", "hằng tuần", "mỗi tuần"]) {
                f.every = Every::Days(1 << w);
                return Some(m);
            }
            return with(f, Day::Week(w, next.is_some()), next.or_else(|| t.words(n, "tuần này")).unwrap_or(n));
        }
        if let Some(n) = t.words(k, "cuối tuần") {
            return with(f, Day::Week(6, false), n);
        }
        if let Some(n) = t.one(k, &["tuần sau", "tuần tới"]) {
            return with(f, Day::In(7), n);
        }
        let named = t.is(k, "ngày") || t.any(k, &["mùng", "mồng"]);
        let d0 = if named { k + 1 } else { k };
        if let Some(d) = t.whole(d0).filter(|d| (1..=31).contains(d)) {
            let slash = |k: usize| t.b.get(k).is_some_and(|b| b.text == "/" || (b.text == "-" && b.glued));
            let mon = if slash(d0 + 1) { t.whole(d0 + 2).map(|m| (m, d0 + 3)) } else if t.is(d0 + 1, "tháng") { t.whole(d0 + 2).map(|m| (m, d0 + 3)) } else { None };
            if let Some((m, n)) = mon.filter(|m| (1..=12).contains(&m.0)) {
                let year = |k: usize| t.whole(k).filter(|y| (2020..2100).contains(y) || (20..100).contains(y)).map(|y| if y < 100 { y as i32 + 2000 } else { y as i32 });
                let y = if slash(n) || t.is(n, "năm") { year(n + 1).map(|y| (y, n + 2)) } else { None };
                return with(f, Day::Date(d, Some(m), y.map(|y| y.0)), y.map_or(n, |y| y.1));
            }
            if named {
                let n = d0 + 1;
                if let Some(m) = t.one(n, &["hàng tháng", "hằng tháng", "mỗi tháng"]) {
                    f.every = Every::Month(d);
                    return Some(m);
                }
                return with(f, Day::Date(d, None, None), n);
            }
        }
    }
    // ---- giờ
    if f.clock.is_none() {
        if let Some((h, m, sure, n)) = clock(t, k) {
            (f.clock, f.sure) = (Some((h, m, sure)), true);
            let mut n = n;
            if let Some(p) = t.part(n) {
                f.part = Some(p);
                n += 1;
                // "7h sáng mai"
                if let Some(d) = [("nay", 0), ("mai", 1), ("mốt", 2), ("kia", 2)].iter().find(|w| t.is(n, w.0)).filter(|_| f.day.is_none()) {
                    f.day = Some(Day::In(d.1));
                    n += 1;
                }
            }
            return Some(n);
        }
        for (w, h) in [("giữa trưa", 12), ("nửa đêm", 24), ("đúng ngọ", 12)] {
            if let Some(n) = t.words(k, w) {
                (f.clock, f.sure) = (Some((h, 0, true)), true);
                return Some(n);
            }
        }
    }
    // "buổi tối", "vào sáng": chỉ khi chưa có gì hơn
    if f.part.is_none() && (t.is(k, "buổi") || (k > 0 && t.any(k - 1, &["vào", "lúc"]))) {
        let n = if t.is(k, "buổi") { k + 1 } else { k };
        if let Some(p) = t.part(n) {
            f.part = Some(p);
            return Some(n + 1);
        }
    }
    None
}

/// giờ, phút, chắc chắn là giờ 24, mẩu tiếp theo
fn clock(t: &Text, k: usize) -> Option<(u32, u32, bool, usize)> {
    let lead = k > 0 && t.any(k - 1, &["lúc", "hồi", "tầm", "khoảng", "vào"]);
    let (h, n) = t.count(k)?;
    if h.fract() != 0.0 || h > 24.0 {
        return None;
    }
    let h = h as u32;
    let sure = h > 12 || h == 0 || (t.b[k].text.starts_with('0') && t.b[k].text.len() == 2);
    let small = |k: usize| t.count(k).filter(|m| m.0.fract() == 0.0 && m.0 < 60.0).map(|m| (m.0 as u32, m.1));
    // 7:30
    if t.b.get(n).is_some_and(|b| b.text == ":" && b.glued) {
        let (m, n) = t.whole(n + 1).filter(|m| *m < 60).map(|m| (m, n + 2))?;
        // (7:30:15)
        let n = if t.b.get(n).is_some_and(|b| b.text == ":") { n + 2 } else { n };
        let n = if t.is(n, "h") { n + 1 } else { n };
        return Some((h, m, sure, n));
    }
    let mark = t.is(n, "giờ") || (t.any(n, &["h", "g"]) && t.b[n].glued) || (t.is(n, "h") && t.b[k].num.is_some());
    let mut n = n + usize::from(mark);
    if mark && t.any(n, &["nữa", "sau"]) {
        return None;
    }
    let (mut h, mut m, mut half) = (h, 0, false);
    if t.is(n, "rưỡi") {
        (m, n, half) = (30, n + 1, true);
    } else if t.is(n, "kém") {
        if let Some((v, e)) = small(n + 1) {
            (h, m, half) = ((h + 23) % 24, 60 - v.min(59), true);
            n = e + usize::from(t.any(e, &["phút", "p"]));
        }
    } else if mark {
        // (số đi liền sau giờ là phút; "7h 2 đứa đi ăn" thì không)
        if let Some((v, e)) = small(n) {
            let min = t.any(e, &["phút", "p"]);
            let end = e >= t.b.len() || t.part(e).is_some() || !t.b[e].text.starts_with(char::is_alphabetic) || t.any(e, &["mai", "ngày", "thứ", "hôm", "nhé", "nha"]);
            if min || t.b[n].glued || (end && v % 5 == 0) {
                (m, n) = (v, e + usize::from(min));
            }
        }
    }
    let part = t.part(n).is_some() && !t.is(n + 1, "bóng");
    (mark || half || lead || (part && h <= 12)).then_some((h, m, sure, n))
}

impl Bit {
    /// (bit không giữ chữ hoa: người gọi đánh dấu)
    fn at_upper(&self) -> bool {
        self.at.0 == usize::MAX
    }
}

fn settle(f: &Found, now: i64) -> Option<(i64, bool)> {
    let t = local(now);
    let (y, mon, d) = (t.tm_year, t.tm_mon, t.tm_mday);
    let on = |days: i64, h: u32, m: u32| make(y, mon, d + days as i32, h as i32, m as i32);
    // "3 ngày nữa lúc 8h", "2 tuần nữa"
    if let Some(s) = f.span {
        let whole = f.months > 0 || s % 86400 == 0;
        if let (true, Some((h, m, _))) = (whole, f.clock) {
            let h = f.part.map_or(if (1..5).contains(&h) { h + 12 } else { h }, |p| p.put(h));
            return Some((make(y, mon + f.months, d + (s / 86400) as i32, h as i32, m as i32), false));
        }
        if f.months > 0 {
            return Some((make(y, mon + f.months, d, t.tm_hour, t.tm_min), f.vague));
        }
        return Some((now + s, f.vague));
    }
    if let Every::Secs(s) = f.every {
        return Some((now + s, false));
    }
    if f.clock.is_none() && f.part.is_none() && f.day.is_none() && f.every == Every::Once {
        return None;
    }
    let guess = f.clock.is_none();
    let (h, m, sure) = f.clock.unwrap_or_else(|| (f.part.map_or(9, Part::hour), 0, true));
    // những giờ có thể là ý người ta
    let hours: Vec<u32> = match f.part {
        Some(p) if !guess => vec![p.put(h)],
        _ if sure || h == 0 => vec![h],
        // 12 giờ trống không là trưa, không thì nửa đêm
        _ if h == 12 => vec![12, 24],
        _ if f.every != Every::Once || !matches!(f.day, None | Some(Day::In(0))) => vec![if h < 5 { h + 12 } else { h }],
        _ => vec![h, h + 12],
    };
    let days: Vec<i64> = match (f.day, f.every) {
        (Some(Day::In(n)), _) => vec![n],
        (Some(Day::Week(w, next)), _) => {
            let far = (i64::from(w) - i64::from(t.tm_wday) + 7) % 7;
            if next {
                // (tuần bắt đầu từ thứ hai)
                let monday = 7 - (i64::from(t.tm_wday) + 6) % 7;
                vec![monday + (i64::from(w) + 6) % 7]
            } else {
                vec![far, far + 7]
            }
        }
        (Some(Day::Date(dd, mm, yy)), _) => {
            let days = |y0: i32, m0: i32| (make(y0, m0, dd as i32, 12, 0) - make(y, mon, d, 12, 0)) / 86400;
            match (mm, yy) {
                (Some(m), Some(y)) => vec![days(y - 1900, m as i32 - 1)],
                (Some(m), None) => vec![days(y, m as i32 - 1), days(y + 1, m as i32 - 1)],
                _ => vec![days(y, mon), days(y, mon + 1)],
            }
        }
        (None, Every::Days(mask)) if mask != 0 => (0..8).filter(|n| mask >> ((i64::from(t.tm_wday) + n) % 7) & 1 == 1).collect(),
        (None, Every::Month(dd)) if dd > 0 => (0..3).map(|k| (make(y, mon + k, dd as i32, 12, 0) - make(y, mon, d, 12, 0)) / 86400).collect(),
        _ => vec![0, 1],
    };
    let said = f.day.is_some() || f.every != Every::Once;
    for n in &days {
        for h in &hours {
            let at = on(*n, *h, m);
            if at <= now + 20 {
                continue;
            }
            let early = (1..5).contains(h);
            // rạng sáng chỉ khi sắp tới nơi, hay khi không còn cách hiểu nào khác
            if early && hours.len() > 1 && (said || at - now > 3 * 3600) {
                continue;
            }
            return Some((at, guess));
        }
    }
    // nói rõ một lúc đã qua
    Some((on(days[0], *hours.last()?, m), guess))
}

/// Lúc nào trong câu lệnh của người dùng. `None`: không nói gì về thời gian
pub fn when(s: &str, now: i64) -> Option<When> {
    let (t, f) = read(s, true);
    let (at, guess) = settle(&f, now)?;
    let every = match f.every {
        Every::Days(0) => Every::Days(1 << local(at).tm_wday),
        Every::Month(0) => Every::Month(local(at).tm_mday as u32),
        e => e,
    };
    Some(When { at, every, guess, used: t.used })
}
/// Chỉ một khoảng thời gian ("25 phút", "1h30"): để hẹn giờ
pub fn span(s: &str) -> Option<(i64, Vec<bool>)> {
    let t = Text::new(s);
    (0..t.b.len()).find_map(|k| t.long(k).filter(|l| l.0 < MONTH).map(|(s, n)| (s, k, n))).map(|(s, k, n)| {
        let from = if k > 0 && t.any(k - 1, &["trong", "sau"]) { k - 1 } else { k };
        let to = n + usize::from(t.any(n, &["nữa"]));
        (s, (0..t.b.len()).map(|x| (from..to).contains(&x)).collect())
    })
}
/// "im lặng 1 tiếng", "tắt wifi 2h": làm bao lâu, chứ không phải lúc nào ("23h", "30 phút nữa",
/// "mỗi 2 tiếng")
pub fn lasts(s: &str) -> Option<(i64, Vec<bool>)> {
    let (t, (secs, used)) = (Text::new(s), span(s)?);
    let has = |w: &[&str]| (0..t.b.len()).any(|n| used[n] && t.any(n, w));
    let k = used.iter().position(|u| *u)?;
    let another = has(&["nữa", "sau"]) || k > 0 && t.any(k - 1, &["lúc", "vào", "mỗi", "cứ", "hàng", "hằng", "đúng"]);
    // ("2h" là hai tiếng, "8h" thì là tám giờ)
    (!another && (secs <= 4 * 3600 || has(&["tiếng", "phút", "p", "ph", "giây"]))).then_some((secs, used))
}
fn read(s: &str, loose: bool) -> (Text, Found) {
    let mut b = bits(s);
    let c: Vec<char> = s.chars().collect();
    for x in &mut b {
        if x.text == "mai" && c[x.at.0].is_uppercase() {
            x.at.0 = usize::MAX;
        }
    }
    let mut t = Text { plain: s.is_ascii(), used: vec![false; b.len()], b };
    let f = find(&mut t, loose);
    (t, f)
}

/// Một tin nhắn có hẹn giờ không: chỉ khi nói rõ giờ, rõ ngày hay buổi, và còn ở phía
/// trước. Khoảng giờ mở cửa, nhiều giờ khác nhau thì không phải hẹn
pub fn meets(s: &str, now: i64) -> Option<i64> {
    let (t, f) = read(s, false);
    let (_, m, _) = f.clock.filter(|_| f.sure && f.span.is_none() && f.every == Every::Once)?;
    let asks = t.b.iter().any(|b| ["hẹn", "nhé", "nha", "nhá", "gặp", "họp", "đi", "học", "lịch", "đón", "ăn", "deadline", "meeting"].contains(&b.text.as_str()));
    if f.day.is_none() && !(f.part.is_some() && asks) {
        return None;
    }
    let hours = t.b.windows(2).enumerate().filter(|(k, w)| w[0].num.is_some() && w[1].glued && [":", "h", "g"].contains(&w[1].text.as_str()) && t.b.get(k + 2).is_none_or(|b| b.text != "/")).count();
    let range = t.b.windows(2).enumerate().any(|(k, w)| t.used[k] && !t.used[k + 1] && ["-", "–", "đến", "~"].contains(&w[1].text.as_str()) && t.b.get(k + 2).is_some_and(|b| b.num.is_some()));
    if hours > 1 || range || m > 59 {
        return None;
    }
    settle(&f, now).map(|a| a.0).filter(|at| *at > now + 5 * 60 && *at < now + 60 * 86400)
}

/// lần kế tiếp của một hẹn lặp lại, sau `now`
pub fn again(at: i64, every: Every, now: i64) -> Option<i64> {
    let t = local(at);
    let on = |days: i32| make(t.tm_year, t.tm_mon, t.tm_mday + days, t.tm_hour, t.tm_min);
    match every {
        Every::Once => None,
        Every::Secs(s) => Some(at + ((now - at).div_euclid(s) + 1).max(1) * s),
        Every::Days(mask) => {
            let skip = ((now - at) / 86400).max(0) as i32;
            (skip..skip + 10).map(on).find(|x| *x > now.max(at) && mask >> local(*x).tm_wday & 1 == 1)
        }
        Every::Month(d) => (0..240).map(|k| make(t.tm_year, t.tm_mon + k, d as i32, t.tm_hour, t.tm_min)).find(|x| *x > now && local(*x).tm_mday == d as i32),
    }
}

pub const WEEK: [&str; 7] = ["chủ nhật", "thứ hai", "thứ ba", "thứ tư", "thứ năm", "thứ sáu", "thứ bảy"];

/// "10 phút", "1 tiếng 30 phút"
pub fn length(s: i64) -> String {
    let (d, h, m, s) = (s / 86400, s / 3600 % 24, s / 60 % 60, s % 60);
    let l: Vec<String> = [(d, "ngày"), (h, "tiếng"), (m, "phút"), (if d + h > 0 { 0 } else { s }, "giây")].iter().filter(|x| x.0 > 0).take(2).map(|x| format!("{} {}", x.0, x.1)).collect();
    if l.is_empty() { "0 giây".into() } else { l.join(" ") }
}
/// "15:00", "7:30 mai", "9:00 thứ hai", "9:00 ngày 31/12"
pub fn clock_of(at: i64, now: i64) -> String {
    let (a, n) = (local(at), local(now));
    let days = (make(a.tm_year, a.tm_mon, a.tm_mday, 12, 0) - make(n.tm_year, n.tm_mon, n.tm_mday, 12, 0)) / 86400;
    let c = format!("{}:{:02}", a.tm_hour, a.tm_min);
    match days {
        0 => c,
        1 => format!("{c} mai"),
        2 => format!("{c} mốt"),
        3..=6 => format!("{c} {}", WEEK[a.tm_wday.clamp(0, 6) as usize]),
        _ if a.tm_year != n.tm_year && days > 300 => format!("{c} ngày {}/{}/{}", a.tm_mday, a.tm_mon + 1, a.tm_year + 1900),
        _ => format!("{c} ngày {}/{}", a.tm_mday, a.tm_mon + 1),
    }
}
pub fn repeats(e: Every) -> String {
    match e {
        Every::Once => String::new(),
        Every::Secs(s) => format!("mỗi {}", length(s)),
        Every::Days(ALL_DAYS) => "mỗi ngày".into(),
        Every::Days(WORK) => "thứ hai tới thứ sáu".into(),
        Every::Days(m) => format!("mỗi {}", (1..8).map(|k| k % 7).filter(|k| m >> k & 1 == 1).map(|k| WEEK[k]).collect::<Vec<_>>().join(", ")),
        Every::Month(d) => format!("ngày {d} hàng tháng"),
    }
}

/// mở đầu cho lịch sự, không phải việc cần làm
pub const POLITE: [&str; 30] = [
    "làm ơn", "giúp t", "giúp tao", "giúp tôi", "giúp mình", "hộ t", "hộ tao", "cho t", "cho tao", "cho tôi", "cho mình", "t muốn", "tao muốn", "tôi muốn", "mình muốn", "m ơi", "mày ơi", "ê m", "ê mày", "ơi", //
    "ê", "hãy", "này", "nè", "m", "mày", "bạn", "giúp", "hộ", "ừ",
];
const ME: [&str; 12] = ["t", "tao", "tôi", "mình", "tớ", "em", "anh", "chị", "là", "rằng", "phải", "nhớ"];
pub const TAIL: [&str; 16] = ["nhé", "nha", "nhá", "với", "ạ", "nhỉ", "đấy", "giúp", "hộ", "giùm", "dùm", "cái", "coi", "t", "m", "."];

/// Những chữ chưa dùng tới, đúng như đã viết
pub fn rest(s: &str, t: &Text, from: usize, used: &[bool]) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut keep: Vec<usize> = (from..t.b.len()).filter(|k| !used.get(*k).copied().unwrap_or(false)).collect();
    while keep.first().is_some_and(|k| t.any(*k, &ME) || !t.b[*k].text.starts_with(char::is_alphanumeric) && !"\"“'(".contains(&t.b[*k].text)) {
        keep.remove(0);
    }
    while keep.last().is_some_and(|k| TAIL.contains(&t.b[*k].text.as_str()) || ",;:-–".contains(&t.b[*k].text)) {
        keep.pop();
    }
    let mut out = String::new();
    for (n, k) in keep.iter().enumerate() {
        let (a, b) = t.b[*k].at;
        if n > 0 && (!t.b[*k].glued || keep[n - 1] + 1 != *k) {
            out.push(' ');
        }
        out.extend(&c[a..b]);
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// thứ hai 28/12/2026, giờ này
    pub fn at(h: i32, m: i32) -> i64 {
        make(126, 11, 28, h, m)
    }
    fn show(t: i64) -> String {
        let t = local(t);
        format!("{}/{} {}:{:02}", t.tm_mday, t.tm_mon + 1, t.tm_hour, t.tm_min)
    }

    #[test]
    fn numbers() {
        for (s, n) in [("7", 7.0), ("1.5", 1.5), ("1,5", 1.5), ("1.500", 1500.0), ("1.234.567", 1_234_567.0), ("1.234,5", 1234.5), ("1,234.5", 1234.5), ("0.125", 0.125), ("2.75", 2.75)] {
            assert_eq!(number(s), Some(n), "{s}");
        }
        let t = |s: &str| read(s, true).0.count(0).map(|c| c.0);
        for (s, n) in [("mười lăm", 15.0), ("hai mươi", 20.0), ("hai mươi mốt", 21.0), ("ba lăm", 35.0), ("năm", 5.0), ("bốn mươi tư", 44.0), ("muoi", 10.0)] {
            assert_eq!(t(s), Some(n), "{s}");
        }
    }

    #[test]
    fn understands() {
        let (day, eve, late) = (at(14, 0), at(22, 15), at(23, 40));
        let mut bad = Vec::new();
        for (now, s, want) in [
            (day, "10 phút nữa", "28/12 14:10"), (day, "sau 2 tiếng", "28/12 16:00"), (day, "nửa tiếng nữa", "28/12 14:30"), (day, "1 tiếng rưỡi nữa", "28/12 15:30"), (day, "1 tiếng 30 phút nữa", "28/12 15:30"), (day, "hai mươi phút nữa", "28/12 14:20"), //
            (day, "10p nữa", "28/12 14:10"), (day, "1h30p nữa", "28/12 15:30"), (day, "trong 45 phút", "28/12 14:45"), (day, "3 ngày nữa", "31/12 14:00"), (day, "3 ngày nữa lúc 8h", "31/12 8:00"), (day, "2 tuần nữa", "11/1 14:00"), (day, "1 tháng nữa", "28/1 14:00"), //
            (day, "lúc 7h", "28/12 19:00"), (day, "lúc 3 giờ", "28/12 15:00"), (day, "7h tối", "28/12 19:00"), (day, "19h", "28/12 19:00"), (day, "19:45", "28/12 19:45"), (day, "7 rưỡi tối", "28/12 19:30"), (day, "8 giờ kém 15 tối", "28/12 19:45"), (day, "3h15 chiều", "28/12 15:15"), //
            (day, "8h sáng", "29/12 8:00"), (day, "mai 8h", "29/12 8:00"), (day, "8h mai", "29/12 8:00"), (day, "mai 3h", "29/12 15:00"), (day, "7h sáng mai", "29/12 7:00"), (day, "sáng mai", "29/12 8:00"), (day, "tối nay", "28/12 20:00"), (day, "tối nay 9h", "28/12 21:00"), (day, "9h tối nay", "28/12 21:00"), //
            (day, "thứ sáu 9h", "1/1 9:00"), (day, "thứ 6", "1/1 9:00"), (day, "t6 9h", "1/1 9:00"), (day, "chủ nhật 7h tối", "3/1 19:00"), (day, "thứ hai 9h", "4/1 9:00"), (day, "thứ hai 16h", "28/12 16:00"), (day, "thứ ba tuần sau 9h", "5/1 9:00"), (day, "tối thứ bảy", "2/1 20:00"), //
            (day, "ngày 31/12 20h", "31/12 20:00"), (day, "31/12", "31/12 9:00"), (day, "ngày 5 lúc 10h", "5/1 10:00"), (day, "2 tháng 3 lúc 9h sáng", "2/3 9:00"), (day, "5/1/2027 7h30", "5/1 7:30"), //
            (day, "giữa trưa mai", "29/12 12:00"), (day, "12h", "29/12 0:00"), (at(9, 0), "12h", "28/12 12:00"), (day, "nửa đêm", "29/12 0:00"), (day, "12h đêm nay", "29/12 0:00"), //
            (eve, "7h", "29/12 7:00"), (eve, "11h", "28/12 23:00"), (late, "1h", "29/12 1:00"), (late, "5h", "29/12 5:00"), (late, "2h chiều", "29/12 14:00"), (late, "sáng nay 7h", "28/12 7:00"), //
            (day, "10 phut nua", "28/12 14:10"), (day, "7h toi mai", "29/12 19:00"), (day, "thu sau 9h sang", "1/1 9:00"), (day, "sang mai", "29/12 8:00"), (day, "sau 6 tieng", "28/12 20:00"),
        ] {
            let got = when(s, now).map(|w| show(w.at));
            if got.as_deref() != Some(want) {
                bad.push(format!("{s}: {got:?} chứ không phải {want}"));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
        for s in ["uống nước", "mua 2 quả trứng", "gọi chị Mai", "thử cái mới", "nam ở nhà", "có 3 đứa", "t đói"] {
            assert!(when(s, day).is_none(), "{s}: {:?}", when(s, day));
        }
    }

    #[test]
    fn repeated() {
        let now = at(14, 0);
        for (s, first, e) in [
            ("mỗi ngày 7h", "29/12 7:00", Every::Days(ALL_DAYS)), ("hàng ngày lúc 22h", "28/12 22:00", Every::Days(ALL_DAYS)), ("mỗi sáng", "29/12 8:00", Every::Days(ALL_DAYS)), ("mỗi tối 9h", "28/12 21:00", Every::Days(ALL_DAYS)), //
            ("mỗi thứ hai 9h", "4/1 9:00", Every::Days(2)), ("thứ hai hàng tuần 9h", "4/1 9:00", Every::Days(2)), ("mỗi thứ ba và thứ năm 18h", "29/12 18:00", Every::Days(0b1_0100)), ("ngày thường 7h", "29/12 7:00", Every::Days(WORK)), ("6h từ thứ hai đến thứ sáu", "29/12 6:00", Every::Days(WORK)), ("t7 tới cn 9h", "2/1 9:00", Every::Days(0b100_0001)), //
            ("cứ 45 phút", "28/12 14:45", Every::Secs(2700)), ("mỗi tiếng", "28/12 15:00", Every::Secs(3600)), ("mỗi 2 tiếng", "28/12 16:00", Every::Secs(7200)), ("ngày 5 hàng tháng", "5/1 9:00", Every::Month(5)),
        ] {
            let w = when(s, now).unwrap_or_else(|| panic!("{s}"));
            assert_eq!((show(w.at).as_str(), w.every), (first, e), "{s}");
            let next = again(w.at, w.every, w.at).unwrap();
            assert!(next > w.at, "{s}");
        }
        // máy tắt mấy hôm: lần sau vẫn ở phía trước, đúng giờ cũ
        let w = when("mỗi thứ hai 9h", now).unwrap();
        assert_eq!(show(again(w.at, w.every, w.at + 10 * 86400).unwrap()), "18/1 9:00");
        assert_eq!(show(again(at(8, 0), Every::Month(31), at(9, 0)).unwrap()), "31/12 8:00");
        assert_eq!(show(again(at(8, 0) + 3 * 86400, Every::Month(31), at(8, 0) + 3 * 86400).unwrap()), "31/1 8:00");
    }

    #[test]
    fn messages() {
        let now = at(14, 0);
        for (s, want) in [
            ("7h tối nay đi ăn nhé", Some("28/12 19:00")), ("Mai 8h họp nha mọi người", Some("29/12 8:00")), ("Lịch khám: 9:30 ngày 30/12", Some("30/12 9:30")), ("thứ 6 lúc 15h gặp ở quán cũ", Some("1/1 15:00")), //
            ("Mở cửa 8:00-22:00 hôm nay", None), ("OTP hết hạn lúc 10:25", None), ("5 phút nữa t tới", None), ("tối nay rảnh không", None), ("Trận đấu 19:00 và 21:00 tối nay", None), ("10h sáng nay", None), ("haha", None), ("Đơn hàng 7h/ngày", None),
        ] {
            assert_eq!(meets(s, now).map(show).as_deref(), want, "{s}");
        }
    }

    #[test]
    fn spans() {
        for (s, n) in [("25 phút", 1500), ("tập trung 1h30", 5400), ("1h30p", 5400), ("hẹn giờ 2 tiếng nấu cơm", 7200), ("90s", 90), ("nửa tiếng", 1800), ("mười lăm phút", 900), ("25p", 1500), ("2h", 7200)] {
            assert_eq!(span(s).map(|x| x.0), Some(n), "{s}");
        }
        assert!(span("nấu cơm").is_none());
    }

    #[test]
    fn says() {
        let now = at(14, 0);
        assert_eq!(length(5400), "1 tiếng 30 phút");
        assert_eq!(length(45), "45 giây");
        assert_eq!(clock_of(now + 3600, now), "15:00");
        assert_eq!(clock_of(now + 86400, now), "14:00 mai");
        assert_eq!(clock_of(now + 4 * 86400, now), "14:00 thứ sáu");
        assert_eq!(clock_of(now + 20 * 86400, now), "14:00 ngày 17/1");
assert_eq!(repeats(Every::Days(0b1_0100)), "mỗi thứ ba, thứ năm");
        assert_eq!(repeats(Every::Days(WORK)), "thứ hai tới thứ sáu");
        for (s, want) in [("im lặng 1 tiếng", 3600), ("tắt wifi 2h", 7200), ("mở nhạc trong 90 phút", 5400), ("mở nhạc 6 tiếng", 21600)] {
            assert_eq!(lasts(s).map(|x| x.0), Some(want), "{s}");
        }
        for s in ["tắt wifi 23h", "30 phút nữa tắt wifi", "mỗi 2 tiếng uống nước", "tắt tiếng lúc 2h", "sau 5 phút khoá máy", "tắt wifi"] {
            assert!(lasts(s).is_none(), "{s}");
        }
    }
}
