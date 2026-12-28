//! What it notices and works out by itself: the day in one piece, a hint
//! without a voice, an offer that one touch takes, what is done again and
//! again. Nothing here runs to watch anything: it is asked when the screen
//! comes on, when something happens, or while the face is awake anyway. What it
//! learns stays in a file on this phone.
use crate::when::{self, clock_of, length, Every};
use crate::{act, conf, moon, notes, own, place, sums, tools, web};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::Mutex;

const MIN: i64 = 60;
const HOUR: i64 = 3600;
const DAY: i64 = 86_400;

// ---- what there is to see ------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Meet {
    pub at: i64,
    pub all_day: bool,
    pub title: String,
    pub place: String,
}
/// what a person sent, or a call nobody took
#[derive(Clone, Debug, PartialEq)]
pub struct Sent {
    pub app: String,
    pub who: String,
    pub call: bool,
    /// seconds ago
    pub ago: i64,
}
/// the phone, or a doll in the tests
pub trait World {
    fn battery(&self) -> Option<(i32, bool)>;
    /// when the clock of the phone wakes them next
    fn alarm(&self) -> Option<i64>;
    fn meets(&self, from: i64, to: i64) -> Vec<Meet>;
    fn reminders(&self, from: i64, to: i64) -> Vec<(i64, String)>;
    fn sent(&self) -> Vec<Sent>;
    fn sky(&self) -> Option<web::Sky>;
    /// the first app that was opened within some minutes after each of these times
    fn opened(&self, after: &[i64]) -> Vec<String>;
}
struct Phone;
fn hand(v: Value) -> Option<Value> {
    tools::HANDS.get()?.act(&v).ok()
}
impl World for Phone {
    fn battery(&self) -> Option<(i32, bool)> {
        tools::HANDS.get()?.battery()
    }
    fn alarm(&self) -> Option<i64> {
        hand(json!({"a": "next_alarm"}))?.as_i64().map(|ms| ms / 1000).filter(|t| *t > own::now())
    }
    fn meets(&self, from: i64, to: i64) -> Vec<Meet> {
        let v = hand(json!({"a": "events", "from": from * 1000, "to": to * 1000})).unwrap_or_default();
        let s = |e: &Value, k: &str| e[k].as_str().unwrap_or("").trim().to_string();
        v["events"].as_array().into_iter().flatten().map(|e| Meet { at: e["begin"].as_i64().unwrap_or(0), all_day: e["all_day"] == true, title: s(e, "title"), place: s(e, "place") }).collect()
    }
    fn reminders(&self, from: i64, to: i64) -> Vec<(i64, String)> {
        notes::between(from, to)
    }
    fn sent(&self) -> Vec<Sent> {
        let v = hand(json!({"a": "notices", "do": "list", "to": ""})).unwrap_or_default();
        v["notifications"].as_array().into_iter().flatten().filter_map(sent).collect()
    }
    fn sky(&self) -> Option<web::Sky> {
        web::sky_today().or_else(|| {
            // (just woken, the network comes a moment later)
            if own::text("city").is_empty() {
                return None;
            }
            std::thread::sleep(std::time::Duration::from_secs(4));
            web::sky_today()
        })
    }
    fn opened(&self, after: &[i64]) -> Vec<String> {
        let v = hand(json!({"a": "opened", "after": after.iter().map(|t| t * 1000).collect::<Vec<_>>(), "within": 180_000})).unwrap_or_default();
        v["apps"].as_array().into_iter().flatten().map(|a| a.as_str().unwrap_or("").to_string()).collect()
    }
}
/// None: a shop, a game, the system: nobody waits for an answer
fn sent(n: &Value) -> Option<Sent> {
    let kind = n["kind"].as_str().unwrap_or("");
    let call = kind == "missed_call";
    if !call && n["can_reply"] != true && kind != "msg" {
        return None;
    }
    Some(Sent { app: n["app"].as_str()?.into(), who: name(n["title"].as_str().unwrap_or("")), call, ago: n["minutes_ago"].as_i64().unwrap_or(0) * MIN })
}
/// "Nhóm lớp (3 tin nhắn): Lan" is "Nhóm lớp"
fn name(title: &str) -> String {
    let mut t = title.trim();
    if let Some(k) = t.find(" (").filter(|k| t[k + 2..].starts_with(|c: char| c.is_ascii_digit())) {
        t = &t[..k];
    }
    let t = t.split(": ").next().unwrap_or(t).trim();
    cut(t, 22)
}
fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.into() } else { s.chars().take(n - 1).collect::<String>().trim_end().to_string() + "…" }
}

// ---- what is kept ------------------------------------------------------------------------

const FILE: &str = "wits.json";
/// {"morning": the day it was said, .., "did": [[t, what, value]], "events": [[t, name]], "asked": {..}, "no": {..}}
pub struct Memo(Value);
impl Memo {
    fn load() -> Memo {
        Memo(conf::file(FILE).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).filter(Value::is_object).unwrap_or_else(|| json!({})))
    }
    fn keep(&self) {
        let Some(path) = conf::file(FILE) else { return };
        let new = path.with_extension("new");
        if std::fs::write(&new, self.0.to_string()).is_ok() {
            let _ = std::fs::rename(new, path);
        }
    }
    fn n(&self, k: &str) -> i64 {
        self.0[k].as_i64().unwrap_or(0)
    }
    fn set(&mut self, k: &str, v: i64) {
        self.0[k] = json!(v);
    }
    /// not said yet today (tonight, ..): it is now
    fn first(&mut self, k: &str, v: i64) -> bool {
        let new = self.n(k) != v;
        self.set(k, v);
        new
    }
    fn rows(&self, k: &str) -> &[Value] {
        self.0[k].as_array().map_or(&[], Vec::as_slice)
    }
    fn push(&mut self, k: &str, v: Value, most: usize) {
        let mut l = self.rows(k).to_vec();
        l.push(v);
        let from = l.len().saturating_sub(most);
        self.0[k] = Value::Array(l.split_off(from));
    }
    /// how often it was offered and nobody wanted it
    fn no(&self, k: &str) -> i64 {
        self.0["no"][k].as_i64().unwrap_or(0)
    }
    fn count_no(&mut self, k: &str, n: i64) {
        if !self.0["no"].is_object() {
            self.0["no"] = json!({});
        }
        self.0["no"][k] = json!(n);
    }
}

/// a number for the day; a night belongs to the day before it
fn day_of(t: i64) -> i64 {
    let t = own::local(t);
    moon::day_number(i64::from(t.tm_mday), i64::from(t.tm_mon) + 1, i64::from(t.tm_year) + 1900)
}
fn night_of(t: i64) -> i64 {
    day_of(t - 7 * HOUR)
}
fn hour(t: i64) -> f32 {
    let t = own::local(t);
    t.tm_hour as f32 + t.tm_min as f32 / 60.0
}
/// from `a` to `b` o'clock, past midnight as well
fn between(t: i64, a: f32, b: f32) -> bool {
    let h = hour(t);
    if a <= b { h >= a && h < b } else { h >= a || h < b }
}

#[derive(Default)]
struct Now {
    /// since when nobody can see the screen
    dark: i64,
    /// the last hint, and the last look into the calendar
    hint: i64,
    looked: i64,
    /// how many offers there were; those that may still be taken
    n: u64,
    offers: VecDeque<(u64, i64, Offer)>,
    /// messages that were looked at already
    seen: VecDeque<u64>,
    /// when it was unlocked, the last times
    opens: VecDeque<i64>,
}
static NOW: Mutex<Option<Now>> = Mutex::new(None);
fn with<R>(f: impl FnOnce(&mut Now) -> R) -> R {
    f(NOW.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Now::default))
}
/// what changes the file, one after the other
static ONE: Mutex<()> = Mutex::new(());

fn level() -> u64 {
    own::num("hints")
}
/// one of these; the rude ones only when it may be rude
fn one(kind: &str, rude: &[&str]) -> String {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos() as usize / 1000);
    if own::num("sass") < 2 || rude.is_empty() { kind.into() } else { rude[n % rude.len()].into() }
}

// ---- offers ---------------------------------------------------------------------------------

/// what one touch does. Nothing of it leaves the phone or costs anything
#[derive(Clone, PartialEq, Debug)]
pub enum Offer {
    Remind(i64, String),
    /// the way to a place
    Way(String),
    App(String, String),
    /// from now on by itself: it is shown once more before it is kept
    Auto(Value),
    /// the computer
    Wake,
}
pub struct Hint {
    pub text: String,
    pub offer: Option<Offer>,
}
impl Hint {
    fn new(text: impl Into<String>) -> Hint {
        Hint { text: text.into(), offer: None }
    }
    fn with(text: impl Into<String>, o: Offer) -> Hint {
        Hint { text: text.into(), offer: Some(o) }
    }
}

pub fn face(line: &str) {
    if let Some(h) = tools::HANDS.get() {
        h.face(&line.replace('\n', " "));
    }
}

/// on the face, without a voice; not too many a day
fn show(m: &mut Memo, h: Hint, now: i64) -> bool {
    let most = [0, 10, 24][level().min(2) as usize];
    if m.n("day") != day_of(now) {
        m.set("day", day_of(now));
        m.set("many", 0);
    }
    if m.n("many") >= most {
        return false;
    }
    m.set("many", m.n("many") + 1);
    match h.offer {
        None => {
            with(|w| w.hint = now);
            face(&format!("@NOTE {}", h.text));
        }
        Some(o) => {
            let n = with(|w| {
                w.hint = now;
                w.n += 1;
                w.offers.push_back((w.n, now, o));
                while w.offers.len() > 8 {
                    w.offers.pop_front();
                }
                w.n
            });
            face(&format!("@OFFER {n} {}", h.text));
        }
    }
    true
}

/// it was touched
pub fn take(n: u64) {
    let now = own::now();
    let Some(o) = with(|w| w.offers.iter().position(|o| o.0 == n && now - o.1 < 12 * HOUR).and_then(|k| w.offers.remove(k))) else { return };
    let open = |v: Value| tools::hands().and_then(|h| h.act(&v)).map(|_| String::new());
    let r = match o.2 {
        Offer::Remind(at, text) if at > now => notes::add(at, &text).map(|_| format!("Ừ, {} t nhắc.", clock_of(at, now))),
        Offer::Remind(..) => Err("lúc đó qua mất rồi".into()),
        Offer::Way(p) => open(json!({"a": "launch", "kind": "navigate", "q": p})),
        Offer::App(key, a) => {
            let _g = ONE.lock().unwrap();
            let mut m = Memo::load();
            m.count_no(&key, 0);
            m.keep();
            open(json!({"a": "open", "name": a}))
        }
        Offer::Auto(v) => notes::auto(&v).map(|_| "Ừ, từ nay t tự làm. Chán thì bảo t bỏ.".into()),
        Offer::Wake => place::wake().map(|_| "Đang gọi nó dậy, chờ chừng nửa phút.".into()),
    };
    match r {
        Ok(t) if t.is_empty() => {}
        Ok(t) => face(&format!("@NOTE {t}")),
        Err(e) => face(&format!("@NOTE Không được: {e}")),
    }
}

/// does it still make sense? (it may have waited for the screen)
pub fn fresh(n: u64) -> bool {
    let now = own::now();
    with(|w| w.offers.iter().any(|o| {
        o.0 == n && match o.2 {
            Offer::Remind(at, _) => at > now,
            Offer::App(..) | Offer::Wake => now - o.1 < 10 * MIN,
            Offer::Way(_) => now - o.1 < 40 * MIN,
            Offer::Auto(_) => true,
        }
    }))
}

/// it was seen and not wanted: after some times it is not offered again for a while
pub fn passed(n: u64) {
    let Some(o) = with(|w| w.offers.iter().position(|o| o.0 == n).and_then(|k| w.offers.remove(k))) else { return };
    if let Offer::App(key, _) = o.2 {
        let _g = ONE.lock().unwrap();
        let mut m = Memo::load();
        let k = m.no(&key);
        m.count_no(&key, if k >= 2 { own::now() + 14 * DAY } else { k + 1 });
        m.keep();
    }
}

// ---- the day --------------------------------------------------------------------------------

/// "9:00 họp nhóm", "cả ngày: nghỉ lễ"
fn meet(e: &Meet, now: i64) -> String {
    let t = cut(&e.title, 34);
    if e.all_day { format!("cả ngày: {t}") } else { format!("{} {t}", clock_of(e.at, now)) }
}
fn midnight(now: i64) -> i64 {
    let mut t = own::local(now);
    (t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec, t.tm_isdst) = (t.tm_mday + 1, 0, 0, 0, -1);
    own::since(&t)
}
fn rain(s: &web::Sky, now: i64) -> Option<String> {
    let (h, p) = s.rain?;
    let soon = h as i64 - i64::from(own::local(now).tm_hour);
    Some(if (0..=1).contains(&soon) { format!("sắp mưa ({p}%)") } else { format!("{h}h mưa {p}%") })
}

/// what today still brings, in one breath
pub fn today(w: &dyn World, now: i64) -> String {
    let end = midnight(now);
    let mut l: Vec<(i64, String)> = w.meets(now, end).iter().map(|e| (if e.all_day { 0 } else { e.at }, meet(e, now))).collect();
    l.extend(w.reminders(now, end).into_iter().map(|(at, t)| (at, format!("{} {}", clock_of(at, now), cut(&t, 34)))));
    l.sort();
    let more = l.len().saturating_sub(4);
    let mut s = l.into_iter().take(4).map(|x| x.1).collect::<Vec<_>>().join(", ");
    if more > 0 {
        s += &format!(" và {more} việc nữa");
    }
    if let Some(k) = w.sky() {
        s += if s.is_empty() { "" } else { ". " };
        s += &sky_words(&k, now);
    }
    s
}
fn upper(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// the day for a step of an automation
pub fn day() -> String {
    let s = today(&Phone, own::now());
    if s.is_empty() { "Hôm nay chưa có lịch gì.".into() } else { format!("Nay: {s}.") }
}

/// the whole of it for the AI: one question instead of six
pub fn brief() -> Result<Value, String> {
    act::unlocked()?;
    let (w, now) = (Phone, own::now());
    let end = midnight(now);
    let row = |e: &Meet| format!("{}{}", meet(e, now), if e.place.is_empty() { String::new() } else { format!(" ở {}", e.place) });
    let mut sent = w.sent();
    sent.retain(|s| s.ago < DAY);
    let apps = by_app(&sent);
    Ok(json!({
        "now": own::stamp(now),
        "lunar": lunar(now),
        "today": w.meets(now, end).iter().map(row).collect::<Vec<_>>(),
        "tomorrow": w.meets(end, end + DAY).iter().map(row).collect::<Vec<_>>(),
        "reminders": w.reminders(now, end + DAY).iter().map(|(t, s)| format!("{} {s}", clock_of(*t, now))).collect::<Vec<_>>(),
        "weather": w.sky().map(|k| format!("{}, {}-{}°C{}", k.words, k.low, k.high, rain(&k, now).map_or(String::new(), |r| format!(", {r}")))),
        "unread": apps,
        "battery": w.battery().map(|b| format!("{}%{}", b.0, if b.1 { " đang sạc" } else { "" })),
        "alarm": w.alarm().map(|t| clock_of(t, now)),
        "note": "kể ngắn gọn những gì đáng kể, bỏ mục trống",
    }))
}

/// "Zalo: Lan, Minh", calls first
fn by_app(l: &[Sent]) -> Vec<String> {
    let mut out: Vec<(String, Vec<String>, usize)> = Vec::new();
    for s in l.iter().filter(|s| s.call).chain(l.iter().filter(|s| !s.call)) {
        let k = if s.call { "Gọi nhỡ" } else { s.app.as_str() };
        let n = out.iter().position(|o| o.0 == k).unwrap_or_else(|| {
            out.push((k.into(), Vec::new(), 0));
            out.len() - 1
        });
        out[n].2 += 1;
        if !s.who.is_empty() && !out[n].1.contains(&s.who) {
            out[n].1.push(s.who.clone());
        }
    }
    out.into_iter().map(|(k, who, n)| {
        let more = who.len().saturating_sub(3);
        let l = who.into_iter().take(3).collect::<Vec<_>>().join(", ");
        match (l.is_empty(), more) {
            (true, _) => format!("{k} {n}"),
            (_, 0) => format!("{k}: {l}"),
            _ => format!("{k}: {l} và {more} người nữa"),
        }
    }).collect()
}

// ---- the screen comes on ----------------------------------------------------------------------

/// nobody can see it any more
pub fn shut() {
    with(|w| w.dark = own::now());
}

/// it was unlocked
pub fn open() {
    let now = own::now();
    let dark = with(|w| {
        w.opens.push_back(now);
        while w.opens.len() > 12 {
            w.opens.pop_front();
        }
        if w.dark > 0 { now - std::mem::take(&mut w.dark) } else { 0 }
    });
    let woke = {
        let _g = ONE.lock().unwrap();
        let mut m = Memo::load();
        let was = m.0.clone();
        let woke = wakes(&mut m, now, dark);
        let h = if level() > 0 { unlocked(&Phone, &mut m, now, dark, woke) } else { None };
        if let Some(h) = h {
            show(&mut m, h, now);
        }
        if m.0 != was {
            m.keep();
        }
        woke
    };
    if woke {
        happened("morning");
    }
}

/// the first time after a night
fn wakes(m: &mut Memo, now: i64, dark: i64) -> bool {
    dark >= 3 * HOUR && between(now, 5.0, 15.0) && m.first("morning", day_of(now))
}

/// what is worth a word when it was dark for so long, the most important only
fn unlocked(w: &dyn World, m: &mut Memo, now: i64, dark: i64, woke: bool) -> Option<Hint> {
    if woke {
        let slept = if (3 * HOUR..14 * HOUR).contains(&dark) { format!("Nghỉ được {}. ", length(dark / MIN * MIN)) } else { String::new() };
        let hello = one("Chào buổi sáng. ", &["Dậy rồi à. ", "Mắt còn dính ghèn kìa. ", "Sếp lười dậy rồi. ", "Chào. Tóc m đẹp đấy, như tổ quạ. "]);
        let day = today(w, now);
        if day.contains("mưa") {
            m.set("rain", day_of(now));
        }
        with(|n| n.looked = now);
        let day = if day.is_empty() { one("Hôm nay chưa có lịch gì.", &["Nay trống lịch. Sướng."]) } else { format!("Nay: {day}.") };
        return Some(Hint::new(format!("{hello}{slept}{day}")));
    }
    // something begins soon
    if now - with(|n| n.looked) >= 10 * MIN {
        with(|n| n.looked = now);
        for e in w.meets(now, now + 45 * MIN).iter().filter(|e| !e.all_day && e.at > now + MIN) {
            let left = e.at - now;
            if e.place.is_empty() && left > 20 * MIN || !m.first("meet", e.at) {
                continue;
            }
            let t = format!("{} nữa: {}", length(left / MIN * MIN), cut(&e.title, 40));
            return Some(match e.place.as_str() {
                "" => Hint::new(t + "."),
                p if p.starts_with("http") => Hint::new(format!("{t} (họp trên mạng).")),
                p => Hint::with(format!("{t} ở {}. Chạm t để chỉ đường.", cut(p, 40)), Offer::Way(p.into())),
            });
        }
    }
    let night = night_of(now);
    // to bed with an empty battery
    if between(now, 22.0, 4.0) {
        if let Some((p, false)) = w.battery().filter(|b| b.0 < 30) {
            if m.first("night", night) {
                let a = w.alarm().map_or(String::new(), |a| format!(" Báo thức {} đấy.", clock_of(a, now)));
                return Some(Hint::new(one(&format!("Còn {p}% pin, cắm sạc trước khi ngủ nhé."), &[&format!("Còn {p}%. Cắm sạc đi, sáng máy sập đừng chửi t."), &format!("{p}% pin mà vẫn tỉnh bơ. Cắm sạc.")]) + &a));
            }
        }
    }
    if let Some(h) = late(w, m, now) {
        return Some(h);
    }
    // what came while nobody looked
    if dark >= 40 * MIN {
        let mut l = w.sent();
        l.retain(|s| s.ago <= dark + MIN);
        let calls = l.iter().filter(|s| s.call).count();
        if calls > 0 || l.len() >= 3 {
            return Some(Hint::new(format!("Vắng {}: {}.", length(dark / MIN * MIN), by_app(&l).into_iter().take(4).collect::<Vec<_>>().join("; "))));
        }
    }
    None
}

/// still awake, and the alarm is near
fn late(w: &dyn World, m: &mut Memo, now: i64) -> Option<Hint> {
    if !between(now, 0.0, 4.5) || m.n("late") == night_of(now) {
        return None;
    }
    let a = w.alarm().filter(|a| a - now < 7 * HOUR)?;
    m.set("late", night_of(now));
    let (c, left, a) = (clock_of(now, now), length((a - now) / MIN * MIN), clock_of(a, now));
    Some(Hint::new(one(
        &format!("{c} rồi, {a} báo thức kêu. Còn ngủ được {left}."),
        &[&format!("{c} rồi, {a} báo thức réo. Ngủ được {left} thôi đấy, bỏ máy xuống."), &format!("Còn thức à? {left} nữa là báo thức réo. Mai đừng than."), &format!("{c}. Ngủ đi, còn có {left}.")],
    )))
}

/// While the face is awake: for how long the screen has been on. Cheap, it is
/// asked every minute or two; what it says comes from another thread.
pub fn awake(lit: i64) {
    let now = own::now();
    let night = between(now, 0.0, 4.5) && lit >= 20 * MIN;
    if level() == 0 || !(night || lit >= 90 * MIN) || with(|w| now - w.hint < 30 * MIN) {
        return;
    }
    let _ = std::thread::Builder::new().name("wits".into()).spawn(move || {
        let _g = ONE.lock().unwrap();
        let mut m = Memo::load();
        let h = if night { late(&Phone, &mut m, now) } else { None }.or_else(|| eyes(&mut m, now, lit));
        if h.is_some_and(|h| show(&mut m, h, now)) {
            m.keep();
        }
    });
}
fn eyes(m: &mut Memo, now: i64, lit: i64) -> Option<Hint> {
    if lit < 90 * MIN || now - m.n("eyes") < 90 * MIN {
        return None;
    }
    m.set("eyes", now);
    let t = length(lit / MIN * MIN);
    Some(Hint::new(one(&format!("Nhìn màn hình {t} liền rồi, nghỉ mắt một chút nhé."), &[&format!("Dán mắt {t} liền rồi đấy. Ngước lên coi."), &format!("{t} không nghỉ. Mắt m làm bằng sắt à?"), &format!("{t} rồi. Đứng dậy uống nước đi, t trông máy cho.")])))
}

// ---- something happens ----------------------------------------------------------------------------

/// "charging", "unplugged", "headphones", "morning", "home", "wifi", ..
pub fn happened(e: &str) {
    match e {
        "wifi" => return arrived(),
        "mobile" | "offline" => {
            let _g = ONE.lock().unwrap();
            let mut m = Memo::load();
            if m.n("home") == 1 && m.n("left") == 0 {
                m.set("left", own::now());
                m.keep();
            }
            return;
        }
        _ => {}
    }
    notes::ran(e);
    if !notes::EVENTS.iter().any(|x| x.0 == e) || matches!(e, "notice" | "battery_low" | "battery_full" | "headphones_off") {
        return;
    }
    let now = own::now();
    let _g = ONE.lock().unwrap();
    let mut m = Memo::load();
    let h = if level() > 0 { on(&Phone, &mut m, now, e) } else { None };
    m.push("events", json!([now, e]), 60);
    if let Some(h) = h {
        show(&mut m, h, now);
    }
    m.keep();
}

fn on(w: &dyn World, m: &mut Memo, now: i64, e: &str) -> Option<Hint> {
    let day = day_of(now);
    match e {
        "charging" if between(now, 21.5, 3.5) => {
            let night = night_of(now);
            let a = w.alarm().filter(|a| a - now < 15 * HOUR);
            // (the nights it was set: one without is noticed only when that is not usual)
            let nights = m.rows("alarms").iter().filter(|n| n.as_i64().is_some_and(|n| (night - 5..night).contains(&n))).count();
            if a.is_some() && !m.rows("alarms").iter().any(|n| *n == night) {
                m.push("alarms", json!(night), 10);
            }
            if m.n("bed") == night {
                return None;
            }
            let h = match a {
                Some(a) => Hint::new(format!("{} Báo thức {}, ngủ được {}.", one("Cắm sạc rồi, ngủ ngon nhé.", &["Ăn no rồi. Ngủ đi.", "Có điện. Giờ tới lượt m sạc.", "Sạc rồi. Ngủ."]), clock_of(a, now), length((a - now) / MIN * MIN))),
                None if nights >= 3 => Hint::new("Mọi hôm m đặt báo thức, nay chưa có. Giữ t rồi nói giờ."),
                None => return None,
            };
            m.set("bed", night);
            Some(h)
        }
        "unplugged" if between(now, 5.0, 19.0) && m.n("rain") != day => {
            let r = rain(&w.sky()?, now)?;
            m.set("rain", day);
            Some(Hint::new(format!("{}, mang áo mưa.", upper(&r))))
        }
        "headphones" | "charging" | "home" => {
            let a = opens(w, m, e, now)?;
            let key = format!("{e}|{a}");
            let why = match e {
                "headphones" => "Cắm tai nghe rồi.",
                "home" => "Về rồi à.",
                _ => "Cắm sạc rồi.",
            };
            Some(Hint::with(format!("{why} Chạm t để mở {a}."), Offer::App(key, a)))
        }
        _ => None,
    }
}

/// the app that is opened most times after this
fn opens(w: &dyn World, m: &Memo, e: &str, now: i64) -> Option<String> {
    let l: Vec<i64> = m.rows("events").iter().filter(|x| x[1] == e).filter_map(|x| x[0].as_i64()).filter(|t| (5 * MIN..14 * DAY).contains(&(now - t))).collect();
    let l = &l[l.len().saturating_sub(8)..];
    if l.len() < 4 {
        return None;
    }
    let apps = w.opened(l);
    let a = apps.iter().filter(|a| !a.is_empty()).max_by_key(|a| apps.iter().filter(|b| b == a).count())?;
    let n = apps.iter().filter(|b| *b == a).count();
    // (told no three times: not for two weeks)
    let no = m.no(&format!("{e}|{a}"));
    (n >= 3 && n * 5 >= l.len() * 3 && (no < 3 || no > 1_000_000 && no < now)).then(|| a.clone())
}

/// there is Wi-Fi: is it the one at home?
fn arrived() {
    let now = own::now();
    let (home, left) = {
        let m = Memo::load();
        (m.0["home"].as_i64(), m.n("left"))
    };
    if home == Some(1) && (left == 0 || now - left < 30 * MIN) {
        let _g = ONE.lock().unwrap();
        let mut m = Memo::load();
        if left != 0 {
            m.set("left", 0);
            m.keep();
        }
        return;
    }
    let there = place::at_home();
    {
        let _g = ONE.lock().unwrap();
        let mut m = Memo::load();
        m.set("home", there as i64);
        m.set("left", 0);
        m.keep();
    }
    // (The first time it only learns where it is. And a phone that slept at
    // home without Wi-Fi was not away: it was used somewhere else, or not)
    let away = with(|w| w.opens.iter().any(|t| *t > left + 10 * MIN && now - t > 2 * MIN));
    if !there || home.is_none() || !away {
        return;
    }
    happened("home");
    if level() > 0 && place::PC.mac().is_some() && place::PC.known() && place::PC.reach().is_err() {
        let _g = ONE.lock().unwrap();
        let mut m = Memo::load();
        if show(&mut m, Hint::with("Về rồi à. Máy tính đang tắt, chạm t để bật nó.", Offer::Wake), now) {
            m.keep();
        }
    }
}

/// somebody writes: "mai 8h cà phê nhé"
pub fn message(v: &Value) {
    if level() == 0 || v["can_reply"] != true {
        return;
    }
    let now = own::now();
    let (who, text) = (name(v["title"].as_str().unwrap_or("")), v["text"].as_str().unwrap_or(""));
    let Some(h) = date(&who, text, now) else { return };
    // (an app shows the same message again with the next one)
    let key = { use std::hash::{Hash, Hasher}; let mut k = std::collections::hash_map::DefaultHasher::new(); (&who, &h.text).hash(&mut k); k.finish() };
    if with(|w| {
        let old = w.seen.contains(&key);
        w.seen.push_back(key);
        while w.seen.len() > 30 {
            w.seen.pop_front();
        }
        old
    }) {
        return;
    }
    let _g = ONE.lock().unwrap();
    let mut m = Memo::load();
    if show(&mut m, h, now) {
        m.keep();
    }
}
fn date(who: &str, text: &str, now: i64) -> Option<Hint> {
    if text.chars().count() > 300 {
        return None;
    }
    let at = when::meets(text, now)?;
    let before = match at - now {
        x if x > 3 * HOUR => HOUR,
        x if x > 50 * MIN => 30 * MIN,
        _ => 10 * MIN,
    };
    let ring = (at - before).max(now + MIN);
    let who = if who.is_empty() { "Có người" } else { who };
    Some(Hint::with(format!("{who} hẹn {}. Chạm t để {} t nhắc.", clock_of(at, now), clock_of(ring, now)), Offer::Remind(ring, format!("{} {who}: {}", clock_of(at, ring), cut(text, 90)))))
}

// ---- what is asked again and again ----------------------------------------------------------------

/// They asked for this ("open_app", "Spotify"), as a step of what may run by
/// itself. The third time at the same hour, or after the same thing, it offers to
pub fn did(what: &str, value: &str) {
    let value = value.trim();
    if value.is_empty() || matches!(value.split(' ').next(), Some("lock" | "screenshot")) {
        return;
    }
    let now = own::now();
    let _g = ONE.lock().unwrap();
    let mut m = Memo::load();
    m.push("did", json!([now, what, value]), 200);
    let h = if level() > 0 { habit(&m, now, what, value) } else { None };
    if let Some(h) = h {
        if !m.0["asked"].is_object() {
            m.0["asked"] = json!({});
        }
        m.0["asked"][format!("{what} {value}")] = json!(now);
        show(&mut m, h, now);
    }
    m.keep();
}

fn habit(m: &Memo, now: i64, what: &str, value: &str) -> Option<Hint> {
    if m.0["asked"][format!("{what} {value}")].as_i64().is_some_and(|t| now - t < 30 * DAY) || notes::has_auto(what, value) {
        return None;
    }
    let l: Vec<i64> = m.rows("did").iter().filter(|d| d[1] == what && d[2] == value).filter_map(|d| d[0].as_i64()).filter(|t| now - t < 10 * DAY).collect();
    let say = match what {
        "open_app" => format!("mở {value}"),
        "shortcut" => format!("chạy \"{value}\""),
        _ => format!("chỉnh {}", value.replace("on", "bật").replace("off", "tắt")),
    };
    let steps = if what == "shortcut" { json!({"shortcut": value}) } else { json!({"steps": [{"do": what, "value": value}]}) };
    let with = |k: &str, v: Value| {
        let mut a = steps.clone();
        (a["action"], a["name"], a[k]) = (json!("add"), json!(cut(&say, 40)), v);
        a
    };
    // each time after the same thing happened
    for (e, words) in notes::EVENTS.iter().filter(|e| !matches!(e.0, "notice" | "battery_low")) {
        let times: Vec<i64> = m.rows("events").iter().filter(|x| x[1] == *e).filter_map(|x| x[0].as_i64()).collect();
        let times = &times[times.len().saturating_sub(5)..];
        let after = |t: &i64| l.iter().any(|d| (0..5 * MIN).contains(&(d - t)));
        if times.last().is_some_and(after) && times.iter().filter(|t| after(t)).count() >= 3 {
            return Some(Hint::with(format!("Cứ {words} là m bảo t {say}. Chạm t, từ nay t tự làm."), Offer::Auto(with("event", json!(e)))));
        }
    }
    // at the same time on some days
    let of_day = |t: i64| { let t = own::local(t); i64::from(t.tm_hour) * 60 + i64::from(t.tm_min) };
    let away = |t: i64| (of_day(t) - of_day(now) + 720).rem_euclid(1440) - 720;
    let mut days: Vec<(i64, i64)> = l.iter().map(|t| (day_of(*t), away(*t))).filter(|d| d.1.abs() <= 35).collect();
    days.sort();
    days.dedup_by_key(|d| d.0);
    if days.len() < 3 {
        return None;
    }
    let mean = days.iter().map(|d| d.1).sum::<i64>() / days.len() as i64;
    let at = (of_day(now) + mean).rem_euclid(1440) / 5 * 5;
    let at = format!("{}:{:02}", at / 60, at % 60);
    Some(Hint::with(format!("{} hôm rồi, cứ tầm này m bảo t {say}. Chạm t, từ nay {at} t tự làm.", days.len()), Offer::Auto(with("at", json!(at)))))
}

// ---- what must be exact ------------------------------------------------------------------------------

/// "mùng 10 tháng chạp năm Bính Ngọ"
pub fn lunar(at: i64) -> String {
    let t = own::local(at);
    lunar_of(i64::from(t.tm_mday), i64::from(t.tm_mon) + 1, i64::from(t.tm_year) + 1900)
}
fn lunar_of(d: i64, m: i64, y: i64) -> String {
    let l = moon::lunar(d, m, y);
    let day = match l.0 {
        n @ 1..=10 => format!("mùng {n}"),
        15 => "rằm".into(),
        n => format!("ngày {n}"),
    };
    let month = match l.1 {
        1 => "giêng".into(),
        12 => "chạp".into(),
        n => n.to_string(),
    };
    format!("{day} tháng {month}{} năm {}", if l.3 { " nhuận" } else { "" }, moon::year_name(l.2))
}

/// sums, the moon's calendar, how many days until: an AI guesses these
pub fn exact(a: &Value) -> Result<Value, String> {
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
    let now = own::now();
    let date = |s: &str| -> Result<(i64, i64, i64), String> {
        let n: Vec<i64> = s.split(['-', '/']).filter_map(|x| x.trim().parse().ok()).collect();
        let (y, m, d) = match n[..] {
            [y, m, d] if y > 1000 => (y, m, d),
            [d, m, y] if y > 1000 => (y, m, d),
            _ => return Err("date phải là YYYY-MM-DD".into()),
        };
        if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(1900..2200).contains(&y) || moon::date_of(moon::day_number(d, m, y)) != (d, m, y) {
            return Err("không có ngày đó".into());
        }
        Ok((d, m, y))
    };
    let here = { let t = own::local(now); (i64::from(t.tm_mday), i64::from(t.tm_mon) + 1, i64::from(t.tm_year) + 1900) };
    let first = moon::day_number(here.0, here.1, here.2);
    let show = |d: (i64, i64, i64)| {
        let n = moon::day_number(d.0, d.1, d.2);
        format!("{} {}/{}/{}", when::WEEK[(n + 1).rem_euclid(7) as usize], d.0, d.1, d.2)
    };
    match s("what").as_str() {
        "calc" => sums::work(&s("text")).map(|r| json!({"result": r.0})).ok_or("không tính được: viết phép tính bằng số, ví dụ 12% của 350000, 5 dặm ra km".into()),
        "to_lunar" => {
            let d = if s("date").is_empty() { here } else { date(&s("date"))? };
            Ok(json!({"date": show(d), "lunar": lunar_of(d.0, d.1, d.2)}))
        }
        "to_solar" => {
            let (d, m) = (a["day"].as_i64().unwrap_or(1), a["month"].as_i64().ok_or("month?")?);
            let r = moon::solar(d, m, first).ok_or("không có ngày âm đó")?;
            Ok(json!({"lunar": format!("{d}/{m} âm"), "date": show(r), "days_left": moon::day_number(r.0, r.1, r.2) - first}))
        }
        "until" => {
            let d = date(&s("date"))?;
            let n = moon::day_number(d.0, d.1, d.2) - first;
            Ok(json!({"date": show(d), "days": n, "weeks": format!("{} tuần {} ngày", n.abs() / 7, n.abs() % 7)}))
        }
        _ => Err("what: calc|to_lunar|to_solar|until".into()),
    }
}

// ---- typed instead of said ------------------------------------------------------------------------------

/// one sentence out of the field
pub fn typed(t: &str) {
    crate::orders::go(t);
}
/// writes it down, and what there is to say about it
pub fn noted(at: i64, what: &str, every: Every) -> String {
    let mut a = json!({"action": "add", "text": what, "at": own::stamp(at)[..16]});
    if let Every::Days(mask) = every {
        a["repeat"] = json!(true);
        // (1 = Monday .. 7 = Sunday)
        a["days"] = json!(if mask == when::ALL_DAYS { vec![] } else { (1..=7).filter(|d| mask >> (d % 7) & 1 == 1).collect::<Vec<i32>>() });
    }
    match every {
        Every::Secs(s) => a["each"] = json!(s),
        Every::Month(d) => a["month"] = json!(d),
        _ => {}
    }
    let first = clock_of(at, own::now());
    match notes::note(&a) {
        Ok(_) if every == Every::Once => format!("Ừ, {first} t nhắc: {what}"),
        Ok(_) => format!("Ừ, {} t nhắc: {what}. Lần tới {first}{}", when::repeats(every), if matches!(every, Every::Secs(_)) { ", khuya thì t im" } else { "" }),
        Err(e) => format!("Không được: {e}"),
    }
}

/// who wrote, who called, since yesterday
pub fn news() -> String {
    if act::unlocked().is_err() {
        return "Mở khoá đã rồi t kể".into();
    }
    let mut l = Phone.sent();
    l.retain(|s| s.ago < DAY);
    let l = by_app(&l);
    if l.is_empty() { "Không có gì mới, đời yên ả".into() } else { l.join(". ") }
}
/// what is written down for the next days
pub fn plans() -> String {
    let now = own::now();
    let end = midnight(now) + 2 * DAY;
    let mut l: Vec<(i64, String)> = Phone.meets(now, end).iter().map(|e| (if e.all_day { 0 } else { e.at }, meet(e, now))).collect();
    l.extend(Phone.reminders(now, now + 30 * DAY).into_iter().chain(notes::soon(now, now + 8 * DAY)).map(|(at, t)| (at, format!("{} {}", clock_of(at, now), cut(&t, 40)))));
    l.sort();
    l.extend(notes::waiting().into_iter().map(|t| (i64::MAX, cut(&t, 60))));
    let more = l.len().saturating_sub(6);
    let s = l.into_iter().take(6).map(|x| x.1).collect::<Vec<_>>().join(", ");
    match (s.is_empty(), more) {
        (true, _) => "Trống trơn, chưa hẹn gì".into(),
        (_, 0) => s,
        _ => format!("{s} và {more} việc nữa"),
    }
}
pub fn alarm() -> String {
    let now = own::now();
    Phone.alarm().map_or("Chưa đặt báo thức nào".into(), |t| format!("Báo thức {}, còn {}", clock_of(t, now), length(t - now)))
}
/// "Có mây, 20–27°C, 15h mưa 70%, mang áo mưa"
pub fn sky_words(k: &web::Sky, now: i64) -> String {
    upper(&format!("{}, {}–{}°C", k.words, k.low, k.high)) + &rain(k, now).map_or(String::new(), |r| format!(", {r}, mang áo mưa"))
}

/// "nhắc t 5 phút nữa tắt bếp": when, what, how often
pub fn remind(s: &str, now: i64) -> Option<(i64, String, Every)> {
    let t = when::Text::new(s);
    let mut k = 0;
    while let Some(n) = t.one(k, &["ê", "ơi", "m", "mày", "này", "nè", "giúp t", "làm ơn", "nhớ"]).filter(|n| *n < t.b.len()) {
        k = n;
    }
    let from = t.one(k, &["nhắc nhở", "đặt nhắc", "nhắc"])?;
    // ("mai uống thuốc" says no hour: nine, and it says so)
    let w = when::when(s, now).filter(|w| w.at > now)?;
    let what = when::rest(s, &t, from, &w.used);
    Some((w.at, if what.is_empty() { "Tới giờ rồi".into() } else { what }, w.every))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::when::tests::at;

    #[derive(Default)]
    struct Doll {
        battery: Option<(i32, bool)>,
        alarm: Option<i64>,
        meets: Vec<Meet>,
        notes: Vec<(i64, String)>,
        sent: Vec<Sent>,
        sky: Option<web::Sky>,
        opened: Vec<String>,
    }
    impl World for Doll {
        fn battery(&self) -> Option<(i32, bool)> {
            self.battery
        }
        fn alarm(&self) -> Option<i64> {
            self.alarm
        }
        fn meets(&self, from: i64, to: i64) -> Vec<Meet> {
            self.meets.iter().filter(|m| (from..to).contains(&m.at)).cloned().collect()
        }
        fn reminders(&self, from: i64, to: i64) -> Vec<(i64, String)> {
            self.notes.iter().filter(|m| (from..to).contains(&m.0)).cloned().collect()
        }
        fn sent(&self) -> Vec<Sent> {
            self.sent.clone()
        }
        fn sky(&self) -> Option<web::Sky> {
            self.sky.clone()
        }
        fn opened(&self, after: &[i64]) -> Vec<String> {
            self.opened.iter().take(after.len()).cloned().collect()
        }
    }
    fn dir(name: &str) -> (std::path::PathBuf, std::sync::MutexGuard<'static, ()>) {
        let d = std::env::temp_dir().join(format!("deskbot-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let g = conf::alone(d.to_str().unwrap());
        (d, g)
    }
    fn meet_at(at: i64, title: &str, place: &str) -> Meet {
        Meet { at, all_day: false, title: title.into(), place: place.into() }
    }
    fn from(app: &str, who: &str, call: bool, minutes: i64) -> Sent {
        Sent { app: app.into(), who: who.into(), call, ago: minutes * MIN }
    }

    #[test]
    fn the_morning() {
        let _d = dir("wits1");
        let now = at(7, 10);
        let w = Doll {
            meets: vec![meet_at(at(9, 0), "Họp nhóm", "")],
            notes: vec![(at(14, 0), "gọi mẹ".into())],
            sky: Some(web::Sky { words: "nhiều mây".into(), low: 19, high: 27, rain: Some((17, 80)) }),
            ..Default::default()
        };
        let mut m = Memo(json!({}));
        assert!(!wakes(&mut m, now, 20 * MIN) && wakes(&mut m, now, 7 * HOUR));
        let t = unlocked(&w, &mut m, now, 7 * HOUR, true).unwrap().text;
        assert!(t.contains("7 tiếng") && t.contains("9:00 Họp nhóm, 14:00 gọi mẹ") && t.contains("19–27°C") && t.contains("17h mưa 80%"), "{t}");
        // once a day; and it is known now that it rains
        assert!(!wakes(&mut m, now + HOUR, 4 * HOUR));
        assert!(on(&w, &mut m, now + HOUR, "unplugged").is_none());
        assert!(wakes(&mut m, now + DAY, 6 * HOUR));
        assert!(on(&w, &mut m, now + DAY, "unplugged").unwrap().text.contains("áo mưa"));
        // nothing at all
        assert!(unlocked(&Doll::default(), &mut m, now, 7 * HOUR, true).unwrap().text.contains("lịch"));
        // up all night: that is no morning
        assert!(!wakes(&mut Memo(json!({})), at(5, 30), 10 * MIN));
    }

    #[test]
    fn soon_and_missed() {
        let _d = dir("wits2");
        with(|w| w.looked = 0);
        let now = at(15, 0);
        let mut m = Memo(json!({}));
        let w = Doll { meets: vec![meet_at(now + 30 * MIN, "Khám răng", "12 Lê Lợi, Quận 1")], ..Default::default() };
        let h = unlocked(&w, &mut m, now, 2 * MIN, false).unwrap();
        assert!(h.text.starts_with("30 phút nữa: Khám răng ở 12 Lê Lợi") && h.offer == Some(Offer::Way("12 Lê Lợi, Quận 1".into())), "{}", h.text);
        // told once
        assert!(unlocked(&w, &mut m, now + 11 * MIN, 2 * MIN, false).is_none());
        let sent = vec![from("Zalo", "Lan", false, 10), from("Zalo", "Lan", false, 12), from("Zalo", "Minh", false, 30), from("Điện thoại", "Mẹ", true, 50), from("Zalo", "Cũ", false, 500)];
        let w = Doll { sent, ..Default::default() };
        assert!(unlocked(&w, &mut m, now + HOUR, 5 * MIN, false).is_none());
        let t = unlocked(&w, &mut m, now + HOUR, 2 * HOUR, false).unwrap().text;
        assert_eq!(t, "Vắng 2 tiếng: Gọi nhỡ: Mẹ; Zalo: Lan, Minh.");
        // two messages are not worth a word
        assert!(unlocked(&Doll { sent: vec![from("Zalo", "Lan", false, 1)], ..Default::default() }, &mut m, now + HOUR, 2 * HOUR, false).is_none());
        assert_eq!(name("Nhóm lớp (3 tin nhắn): Lan"), "Nhóm lớp");
        assert!(sent_row(json!({"app": "Shopee", "title": "Sale", "kind": "promo", "can_reply": false})).is_none());
    }
    fn sent_row(v: Value) -> Option<Sent> {
        super::sent(&v)
    }

    #[test]
    fn the_night() {
        let _d = dir("wits3");
        let now = at(23, 30);
        let mut m = Memo(json!({}));
        let w = Doll { battery: Some((18, false)), alarm: Some(now + 7 * HOUR), ..Default::default() };
        let t = unlocked(&w, &mut m, now, 2 * MIN, false).unwrap().text;
        assert!(t.contains("18%") && t.contains("Báo thức 6:30"), "{t}");
        // once a night, past midnight as well
        assert!(unlocked(&w, &mut m, now + 10 * MIN, 2 * MIN, false).is_none());
        let t = unlocked(&w, &mut m, now + 2 * HOUR, 2 * MIN, false).unwrap().text;
        assert!(t.contains("5 tiếng"), "{t}");
        assert!(unlocked(&w, &mut m, now + 3 * HOUR, 2 * MIN, false).is_none());
        // charged for the night
        let t = on(&w, &mut m, now, "charging").unwrap().text;
        assert!(t.contains("Báo thức 6:30") && t.contains("ngủ được 7 tiếng"), "{t}");
        assert!(on(&w, &mut m, now + HOUR, "charging").is_none());
        // no alarm: only told to whom always has one
        let none = Doll::default();
        assert!(on(&none, &mut m, now + DAY, "charging").is_none());
        for d in 1..4 {
            on(&w, &mut m, now + d * DAY, "charging");
        }
        assert!(on(&none, &mut m, now + 4 * DAY, "charging").unwrap().text.contains("báo thức"));
        // the eyes
        assert!(eyes(&mut m, now, 80 * MIN).is_none() && eyes(&mut m, now, 95 * MIN).unwrap().text.contains("1 tiếng 35 phút"));
        assert!(eyes(&mut m, now + 5 * MIN, 100 * MIN).is_none());
    }

    #[test]
    fn learns_what_follows() {
        let _d = dir("wits4");
        let now = at(18, 0);
        let mut m = Memo(json!({}));
        for d in (1..=6).rev() {
            m.push("events", json!([now - d * DAY, "headphones"]), 60);
        }
        let app = |l: [&str; 6]| Doll { opened: l.map(String::from).to_vec(), ..Default::default() };
        let w = app(["Spotify", "Zalo", "Spotify", "Spotify", "", "Spotify"]);
        let h = on(&w, &mut m, now, "headphones").unwrap();
        assert!(h.text.contains("mở Spotify") && matches!(h.offer, Some(Offer::App(..))));
        assert!(on(&app(["Spotify", "Zalo", "Chrome", "Spotify", "", "Tin"]), &mut m, now, "headphones").is_none());
        // told no three times: quiet for two weeks
        m.count_no("headphones|Spotify", now + 14 * DAY);
        assert!(on(&w, &mut m, now, "headphones").is_none());
        for d in 13..19 {
            m.push("events", json!([now + d * DAY, "headphones"]), 60);
        }
        assert!(on(&w, &mut m, now + 19 * DAY, "headphones").is_some());
    }

    #[test]
    fn learns_what_is_asked() {
        let _d = dir("wits5");
        let mut m = Memo(json!({}));
        let now = at(22, 58);
        for (d, min) in [(3, -10), (2, 5), (0, 0)] {
            m.push("did", json!([now - d * DAY + min * MIN, "setting", "dnd on"]), 200);
        }
        let h = habit(&m, now, "setting", "dnd on").unwrap();
        let Some(Offer::Auto(a)) = h.offer else { panic!() };
        assert!(h.text.contains("3 hôm") && a["at"] == "22:55" && a["steps"][0]["value"] == "dnd on", "{} {a}", h.text);
        // twice on one day is one day
        let mut m = Memo(json!({}));
        for min in [-20, -10, 0] {
            m.push("did", json!([now + min * MIN, "open_app", "Spotify"]), 200);
        }
        assert!(habit(&m, now, "open_app", "Spotify").is_none());
        // each time it is charged
        for d in [5, 3, 0] {
            m.push("events", json!([now - d * DAY - d * HOUR, "charging"]), 60);
            m.push("did", json!([now - d * DAY - d * HOUR + MIN, "setting", "wifi off"]), 200);
        }
        let Some(Offer::Auto(a)) = habit(&m, now + MIN, "setting", "wifi off").unwrap().offer else { panic!() };
        assert_eq!(a["event"], "charging");
        // asked already
        m.0["asked"] = json!({"setting wifi off": now});
        assert!(habit(&m, now + MIN, "setting", "wifi off").is_none());
    }

    #[test]
    fn a_date_in_a_message() {
        let _d = dir("wits6");
        let now = at(10, 0);
        let h = date("Lan", "mai 8h cà phê nhé", now).unwrap();
        assert!(h.text.contains("Lan hẹn 8:00 mai") && h.text.contains("7:00 mai"), "{}", h.text);
        let Some(Offer::Remind(t, s)) = h.offer else { panic!() };
        assert!(clock_of(t, now) == "7:00 mai" && s.contains("8:00 Lan: mai 8h"), "{s}");
        for s in ["ok", "giá 8h30k nhé", "shop mở 8h-22h hằng ngày"] {
            assert!(date("x", s, now).is_none(), "{s}");
        }
    }

    #[test]
    fn exactly() {
        let _d = dir("wits7");
        let e = |v: Value| exact(&v).map(|v| v.to_string());
        assert!(e(json!({"what": "calc", "text": "12% của 350000"})).unwrap().contains("42"));
        assert!(e(json!({"what": "to_lunar", "date": "2027-02-06"})).unwrap().contains("mùng 1 tháng giêng năm Đinh Mùi"));
        assert!(e(json!({"what": "to_lunar", "date": "2027-02-06"})).unwrap().contains("thứ bảy 6/2/2027"));
        assert!(e(json!({"what": "to_solar", "day": 15, "month": 8})).unwrap().contains("\"lunar\":\"15/8 âm\""));
        assert!(e(json!({"what": "to_lunar"})).unwrap().contains("tháng"));
        assert!(e(json!({"what": "until", "date": "2026-02-30"})).is_err() && e(json!({"what": "until", "date": "mai"})).is_err() && e(json!({"what": "x"})).is_err());
        let n = exact(&json!({"what": "until", "date": "2199-01-01"})).unwrap()["days"].as_i64().unwrap();
        assert!(n > 60_000);
    }

    #[test]
    fn typed_reminders() {
        let now = at(10, 0);
        let r = |s: &str| remind(s, now).map(|(t, w, e)| (clock_of(t, now), w, e));
        assert_eq!(r("nhắc t 5 phút nữa tắt bếp"), Some(("10:05".into(), "tắt bếp".into(), Every::Once)));
        assert_eq!(r("ê nhắc t 15h họp nhóm nhé"), Some(("15:00".into(), "họp nhóm".into(), Every::Once)));
        let (_, w, e) = r("nhắc t uống thuốc 8h mỗi ngày").unwrap();
        assert!(w == "uống thuốc" && e == Every::Days(when::ALL_DAYS));
        assert_eq!(r("nhắc t mai uống thuốc"), Some(("9:00 mai".into(), "uống thuốc".into(), Every::Once)));
        assert_eq!(r("nhắc t mỗi 2 tiếng uống nước"), Some(("12:00".into(), "uống nước".into(), Every::Secs(7200))));
        assert_eq!(r("nhắc t ngày 5 hàng tháng 8h đóng tiền nhà").map(|r| (r.1, r.2)), Some(("đóng tiền nhà".into(), Every::Month(5))));
        for s in ["nhắc t mua sữa", "hôm nay ăn gì", "bao giờ tới 15h"] {
            assert!(r(s).is_none(), "{s}");
        }
    }
}
