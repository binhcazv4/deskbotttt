//! Doing things for the user: what needs a touch is shown on the screen and
//! waits, everything is written down. The voice server only ever asks; the
//! touch comes from this phone. (What needs one: guard.rs, the same file as on
//! the other DeskBots.)
use crate::conf;
use crate::guard::{classify, redact, Level};
use serde_json::{json, Value};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// where the cards go (Card.java)
pub static SCREEN: OnceLock<fn(&str)> = OnceLock::new();
/// can they be seen: the screen is on and not locked (as it was told last)
pub static LIT: AtomicBool = AtomicBool::new(true);
/// asks the phone itself: what it tells comes a moment late
pub static SEEN: OnceLock<fn() -> bool> = OnceLock::new();
fn seen() -> bool {
    SEEN.get().map_or_else(|| LIT.load(Ordering::Relaxed), |f| f())
}

fn screen(line: &str) {
    if let Some(s) = SCREEN.get() {
        s(line);
    }
}

/// what the face waits for meanwhile (react.rs)
pub fn busy(what: &str) {
    if let Some(h) = crate::tools::HANDS.get() {
        h.face(&format!("@BUSY {what}"));
    }
}

// ---- the question ----------------------------------------------------------------

#[derive(Clone, Default)]
pub struct Ask {
    /// "V50S · root", "Máy tính", "Claude · v50s"
    pub place: String,
    pub title: String,
    pub text: String,
    pub note: String,
    /// hold for two seconds
    pub hold: bool,
    /// a command: may be changed on the screen, its level follows the new text
    pub command: Option<Rules>,
    /// answers to choose from (label, note)
    pub opts: Vec<(String, String)>,
    pub many: bool,
    /// a third button
    pub all: String,
    /// Claude's: it may wait
    pub later: bool,
    /// a password for sudo: what is typed goes back as Other
    pub secret: bool,
    /// only a field to write in: that goes back as Other too
    pub write: bool,
    /// other words on its buttons; `more`: one that opens a field
    pub yes: String,
    pub no: String,
    pub more: String,
    pub key: String,
}

#[derive(Debug, PartialEq)]
pub enum Answer {
    Yes(String),
    All,
    Opts(Vec<usize>),
    Other(String),
    No,
    /// nobody touched it, or it is no longer asked
    Gone,
}

/// which machine's rules
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rules {
    /// the computer: nothing is impossible there, only dangerous
    Computer,
    V50s,
    J2,
    /// this phone, with adb's rights
    Phone,
}

/// Android's own commands that only look (and at nothing private: no
/// notifications, messages, accounts)
fn looks_here(cmd: &str) -> bool {
    const OK: [&str; 16] = [
        "getprop", "pm list packages", "pm path", "settings get", "settings list system", "wm size", "wm density", "dumpsys battery", "dumpsys cpuinfo", "dumpsys meminfo", "dumpsys diskstats", "dumpsys thermalservice", "cmd wifi status", "cmd battery get", "dumpsys uptime", "ip route",
    ];
    cmd.chars().all(|c| c.is_ascii_alphanumeric() || " ._-/:".contains(c)) && OK.iter().any(|o| cmd.trim() == *o || cmd.trim().starts_with(&format!("{o} ")))
}

pub fn judge(cmd: &str, r: Rules) -> (Level, &'static str) {
    let (l, why) = classify(cmd);
    match r {
        // the partitions and DeskBot's own files are the phones', not the computer's
        Rules::Computer if l == Level::Never && !why.contains("ẩn") && !why.contains("dài") => (Level::Danger, why),
        // (starting its Wi-Fi a second time stops that phone's kernel)
        // (it does not change what it may do, and does not answer its own questions)
        Rules::Phone if ["org.cheip.deskbot", "accessibility", "enabled_notification", "adb_keys"].iter().any(|w| cmd.to_lowercase().contains(w)) => (Level::Never, "động tới quyền và phần xác nhận của DeskBot"),
        Rules::Phone if l == Level::Change && looks_here(cmd) => (Level::Read, "chỉ xem"),
        Rules::Phone
            if l == Level::Change
                && ["uninstall", "clear", "disable", "grant", "revoke", "install", "wipe", "reset", "recovery", "content", "input", "sendevent", "monkey", "uinput", "sm", "sms", "tcpip", "appops", "dpm", "device_config", "bmgr", "overlay", "locksettings"]
                    .iter()
                    .any(|w| cmd.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|x| x == *w)) =>
        {
            (Level::Danger, "đụng tới app, dữ liệu hoặc quyền trên điện thoại")
        }
        Rules::J2 if cmd.contains("wmt_") && l != Level::Read => (Level::Never, "nạp lại Wi-Fi của J2 làm máy đó treo cứng"),
        Rules::J2 if cmd.contains("mmcblk") && l == Level::Change => (Level::Danger, "có thể ghi thẳng vào bộ nhớ"),
        _ => (l, why),
    }
}

struct Open {
    id: String,
    ask: Ask,
    hidden: bool,
    got: Option<Answer>,
}
static OPEN: (Mutex<Vec<Open>>, Condvar) = (Mutex::new(Vec::new()), Condvar::new());

fn nonce() -> String {
    crate::ssh::Key::seed()[..8].iter().map(|x| format!("{x:02x}")).collect()
}

fn show(o: &[Open]) {
    match o.iter().rev().find(|x| x.got.is_none() && !x.hidden) {
        Some(x) => {
            let a = &x.ask;
            screen(&format!(
                "@ASK {}",
                json!({"id": x.id, "place": a.place, "title": a.title, "text": a.text, "note": a.note, "hold": a.hold,
                    "edit": a.command.is_some(), "many": a.many, "all": a.all, "later": a.later, "secret": a.secret, "write": a.write, "yes": a.yes, "no": a.no, "more": a.more,
                    "opts": a.opts.iter().map(|(l, n)| json!({"label": l, "note": n})).collect::<Vec<_>>()})
            ));
        }
        None => screen("@ASKEND"),
    }
}

/// Waits for the touch. `limit` None: as long as it takes
pub fn ask(a: Ask, limit: Option<Duration>) -> Answer {
    let id = nonce();
    let (m, c) = &OPEN;
    let mut g = m.lock().unwrap();
    g.push(Open { id: id.clone(), ask: a, hidden: false, got: None });
    show(&g);
    busy("touch");
    let end = limit.map(|l| Instant::now() + l);
    loop {
        if let Some(i) = g.iter().position(|x| x.id == id && x.got.is_some()) {
            let r = g.remove(i).got.unwrap();
            show(&g);
            busy("work");
            return r;
        }
        let left = end.map_or(Duration::from_secs(3600), |e| e.saturating_duration_since(Instant::now()));
        if left.is_zero() {
            g.retain(|x| x.id != id);
            show(&g);
            return Answer::Gone;
        }
        g = c.wait_timeout(g, left).unwrap().0;
    }
}

// ---- speaking instead of typing ----

/// listen, and send what is said there, sentence by sentence, until nobody has
/// said anything for so many seconds (0: not long); nobody there: stop
pub static PEN: OnceLock<fn(Option<(Sender<String>, u64)>)> = OnceLock::new();
/// begin a talk, with a line about it
pub static TALK: OnceLock<fn(&str)> = OnceLock::new();
pub fn talk(say: &str) {
    if let Some(t) = TALK.get() {
        t(say);
    }
}
/// the card that is being told what to write
static WRITES: Mutex<String> = Mutex::new(String::new());

/// what is said goes into the field of that card, until nobody says anything
fn write_down(id: String) {
    let Some(pen) = PEN.get() else { return };
    let (tx, rx) = channel();
    *WRITES.lock().unwrap() = id.clone();
    pen(Some((tx, 0)));
    screen(&format!("@PEN {}", json!({"id": id, "on": true})));
    for s in rx {
        if *WRITES.lock().unwrap() != id {
            return;
        }
        screen(&format!("@PEN {}", json!({"id": id, "on": true, "text": s})));
    }
    let mut w = WRITES.lock().unwrap();
    if *w == id {
        w.clear();
        screen(&format!("@PEN {}", json!({"id": id, "on": false})));
    }
}
/// enough: the card is gone, or the finger says so
fn hush() {
    if !std::mem::take(&mut *WRITES.lock().unwrap()).is_empty() {
        if let Some(pen) = PEN.get() {
            pen(None);
        }
    }
}

/// what was touched, from the screen: {"id": .., "r": "yes", "held": true}
pub fn answered(line: &str) {
    let v: Value = serde_json::from_str(line).unwrap_or(Value::Null);
    match v["r"].as_str() {
        Some("speak") => {
            let id = v["id"].as_str().unwrap_or("").to_string();
            let _ = std::thread::Builder::new().name("pen".into()).spawn(move || write_down(id));
            return;
        }
        Some("hush") => {
            hush();
            return screen(&format!("@PEN {}", json!({"id": v["id"], "on": false})));
        }
        _ => hush(),
    }
    let (m, c) = &OPEN;
    let mut g = m.lock().unwrap();
    let Some(x) = g.iter_mut().find(|x| Some(x.id.as_str()) == v["id"].as_str() && x.got.is_none()) else { return };
    let text = v["text"].as_str().unwrap_or("").to_string();
    match v["r"].as_str() {
        // exactly what was on the screen, held when it had to be
        Some("yes") if x.ask.opts.is_empty() && !x.ask.secret && !x.ask.write && (!x.ask.hold || v["held"].as_bool() == Some(true)) => x.got = Some(Answer::Yes(x.ask.text.clone())),
        Some("all") if !x.ask.all.is_empty() => x.got = Some(Answer::All),
        Some("opts") => {
            let n: Vec<usize> = v["n"].as_array().into_iter().flatten().filter_map(|n| n.as_u64().map(|n| n as usize)).filter(|n| *n < x.ask.opts.len()).collect();
            if !n.is_empty() {
                x.got = Some(Answer::Opts(n));
            }
        }
        Some("other") if (x.ask.secret || x.ask.write || !x.ask.opts.is_empty() || !x.ask.more.is_empty()) && !text.trim().is_empty() => x.got = Some(Answer::Other(text)),
        // changed on the screen: judged again and shown again, never run at once
        Some("edit") if !text.trim().is_empty() => {
            let Some(rules) = x.ask.command else { return };
            let (l, why) = judge(&text, rules);
            if l != Level::Never {
                x.ask.text = text;
                x.ask.hold = l == Level::Danger;
            }
            x.ask.note = if l == Level::Never { format!("không nhận: {why}") } else { why.into() };
        }
        Some("later") if x.ask.later => x.hidden = true,
        Some("no" | "later") => x.got = Some(Answer::No),
        _ => return,
    }
    show(&g);
    c.notify_all();
}

/// the ones put aside come back; how many wait
pub fn reshow() -> usize {
    let mut g = OPEN.0.lock().unwrap();
    for x in g.iter_mut() {
        x.hidden = false;
    }
    show(&g);
    g.len()
}

/// the screen was turned: what stood there stands there again
pub fn again() {
    show(&OPEN.0.lock().unwrap());
}

/// Claude no longer waits for these (answered elsewhere, or its session ended)
pub fn withdraw(keep: impl Fn(&str) -> bool) {
    let mut g = OPEN.0.lock().unwrap();
    for x in g.iter_mut().filter(|x| !x.ask.key.is_empty() && !keep(&x.ask.key)) {
        x.got.get_or_insert(Answer::Gone);
    }
    OPEN.1.notify_all();
}

/// nothing that waits for a touch is done any more
pub fn refuse_all() {
    withdraw(|_| false);
    for x in OPEN.0.lock().unwrap().iter_mut() {
        x.got.get_or_insert(Answer::No);
    }
    OPEN.1.notify_all();
}

const TOUCH: Duration = Duration::from_secs(120);
const LOCKED: &str = "chưa làm: điện thoại đang khoá hoặc tắt màn hình. Bảo người dùng mở khoá rồi nói lại.";
const REFUSED: &str = "người dùng đã từ chối trên màn hình, đừng thử lại";

/// A command and where it runs. Ok(the text to run), after a touch if it needs one
pub fn allow(place: &str, title: &str, cmd: &str, rules: Rules) -> Result<String, String> {
    let (l, why) = judge(cmd, rules);
    if l == Level::Never {
        note(place, cmd, "chặn", None, None);
        return Err(format!("DeskBot không chạy lệnh này: {why}. Không có cách nào cho phép bằng lời."));
    }
    // (looking too: a locked phone may be in anybody's hand)
    unlocked()?;
    if l == Level::Read {
        note(place, cmd, "tự chạy", None, None);
        return Ok(cmd.into());
    }
    match ask(Ask { place: place.into(), title: title.into(), text: cmd.into(), note: why.into(), hold: l == Level::Danger, command: Some(rules), ..Default::default() }, Some(TOUCH)) {
        Answer::Yes(t) => {
            note(place, &t, "chạm", None, None);
            Ok(t)
        }
        Answer::Gone => {
            note(place, cmd, "không ai chạm", None, None);
            Err("chưa chạy: người dùng không chạm xác nhận trên màn hình".into())
        }
        _ => {
            note(place, cmd, "từ chối", None, None);
            Err(REFUSED.into())
        }
    }
}

/// something that is not a command: a plain yes or no
pub fn confirm(place: &str, title: &str, text: &str, why: &str, hold: bool) -> Result<(), String> {
    unlocked()?;
    let what = format!("{title}: {text}");
    match ask(Ask { place: place.into(), title: title.into(), text: text.into(), note: why.into(), hold, ..Default::default() }, Some(TOUCH)) {
        Answer::Yes(_) => {
            note(place, &what, "chạm", None, None);
            Ok(())
        }
        Answer::Gone => Err("chưa làm: không có ai chạm xác nhận trên màn hình".into()),
        _ => {
            note(place, &what, "từ chối", None, None);
            Err(REFUSED.into())
        }
    }
}

pub fn unlocked() -> Result<(), String> {
    if seen() { Ok(()) } else { Err(LOCKED.into()) }
}

/// for sudo on the computer; it is typed here and goes over SSH only
pub fn password(what: &str) -> Option<String> {
    let short: String = what.chars().take(200).collect();
    match ask(Ask { place: "Máy tính".into(), title: "Mật khẩu sudo".into(), text: short, secret: true, ..Default::default() }, Some(TOUCH)) {
        Answer::Other(t) => Some(t),
        _ => None,
    }
}

// ---- what runs, on the screen ------------------------------------------------------

/// the last result, for "what came out of it?"
pub static LAST: Mutex<String> = Mutex::new(String::new());

/// state run | ok | fail
pub fn card(place: &str, text: &str, out: &str, state: &str) {
    let n = out.chars().count();
    let tail: String = out.chars().skip(n.saturating_sub(1200)).collect();
    screen(&format!("@RUN {}", json!({"place": place, "text": text, "out": tail, "state": state, "secs": crate::own::num("result_seconds")})));
}

pub fn finish(place: &str, cmd: &str, out: String, code: Option<i32>) -> Value {
    card(place, cmd, &out, if code == Some(0) { "ok" } else { "fail" });
    note(place, cmd, "xong", code, None);
    let n = out.chars().count();
    let short: String = if n > 3600 { out.chars().take(1800).chain("\n…\n".chars()).chain(out.chars().skip(n - 1800)).collect() } else { out };
    let short = redact(&short);
    *LAST.lock().unwrap() = format!("{cmd}\n{short}\n[exit {}]", code.map_or("dừng".into(), |c| c.to_string()));
    json!({"output": short, "exit": code})
}

// ---- written down, undone ----------------------------------------------------------

const LOG: &str = "history.jsonl";

/// `how`: tự chạy, chạm, từ chối, ...
pub fn note(place: &str, what: &str, how: &str, code: Option<i32>, undo: Option<Value>) {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let line = json!({"t": t, "place": place, "what": redact(what), "how": how, "exit": code, "undo": undo});
    static ONE: Mutex<()> = Mutex::new(());
    let _g = ONE.lock().unwrap();
    let Some(path) = conf::file(LOG) else { return };
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 400_000) {
        let s = std::fs::read_to_string(&path).unwrap_or_default();
        let l: Vec<&str> = s.lines().collect();
        let _ = std::fs::write(&path, l[l.len() / 2..].join("\n") + "\n");
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

fn lines() -> Vec<Value> {
    let s = conf::file(LOG).and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    s.lines().rev().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

pub fn history(n: usize) -> Value {
    let rows: Vec<String> = lines()
        .into_iter()
        .take(n)
        .map(|v| {
            let what: String = v["what"].as_str().unwrap_or("").replace('\n', " ⏎ ").chars().take(160).collect();
            let code = v["exit"].as_i64().map(|c| format!(" (mã {c})")).unwrap_or_default();
            format!("{} · {} · {}{code} · {what}", crate::own::clock(v["t"].as_i64().unwrap_or(0)), v["place"].as_str().unwrap_or(""), v["how"].as_str().unwrap_or(""))
        })
        .collect();
    card("DeskBot", "nhật ký", &rows.join("\n"), "ok");
    json!({"history": if rows.is_empty() { "chưa có gì".into() } else { rows.join("\n") }})
}

/// the newest change of DeskBot itself that can be taken back and was not yet
pub fn undo() -> Result<Value, String> {
    let mut skip = 0;
    for v in lines() {
        if v["how"] == "hoàn tác" {
            skip += 1;
            continue;
        }
        let u = &v["undo"];
        if u.is_null() {
            continue;
        }
        if skip > 0 {
            skip -= 1;
            continue;
        }
        let key = u["key"].as_str().unwrap_or("");
        match u["kind"].as_str() {
            Some("config") => {
                crate::own::put(key, u["old"].clone())?;
            }
            Some("shortcut") => crate::own::put_shortcut(key, u["old"].clone())?,
            _ => return Err("không hoàn tác được".into()),
        }
        note("DeskBot", v["what"].as_str().unwrap_or(""), "hoàn tác", None, None);
        return Ok(json!({"undone": v["what"]}));
    }
    Err("không có thay đổi nào hoàn tác được (lệnh đã chạy trên máy thì không tự hoàn tác)".into())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// the newest question that waits
    pub fn wait_open() -> (String, Ask) {
        for _ in 0..600 {
            if let Some(x) = OPEN.0.lock().unwrap().iter().rev().find(|x| x.got.is_none()) {
                return (x.id.clone(), x.ask.clone());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("nothing asked")
    }
    pub fn touch(v: Value) {
        answered(&v.to_string());
    }

    #[test]
    fn rules_of_the_places() {
        use Level::*;
        for (cmd, pc, v50s, j2) in [
            ("df -h", Read, Read, Read),
            ("touch a", Change, Change, Change),
            ("rm a", Danger, Danger, Danger),
            ("sgdisk -p /dev/sda", Danger, Never, Never),
            ("ls\u{202e}", Never, Never, Never),
            ("wmt_loader", Change, Change, Never),
            ("cat a > /dev/mmcblk0p3", Change, Change, Danger),
        ] {
            for (r, want) in [(Rules::Computer, pc), (Rules::V50s, v50s), (Rules::J2, j2)] {
                assert_eq!(judge(cmd, r).0, want, "{cmd} {r:?}");
            }
        }
    }

    #[test]
    fn rules_of_this_phone() {
        use Level::*;
        for (cmd, want) in [
            ("getprop ro.product.model", Read), ("pm list packages -3", Read), ("dumpsys battery", Read), ("df -h", Read),
            ("dumpsys notification", Change), ("settings put system x 1", Change), ("getprop; svc wifi enable", Change), ("pm disable-user com.a", Danger), ("am force-stop com.a", Change),
            ("pm uninstall com.a", Danger), ("pm clear com.a", Danger), ("sleep 3; input tap 5 5", Danger), ("rm -r /sdcard/x", Danger), ("content query --uri content://sms", Danger), ("reboot", Danger),
            ("pm grant org.cheip.deskbot android.permission.CAMERA", Never), ("settings put secure enabled_accessibility_services x", Never), ("fastboot x", Never),
        ] {
            assert_eq!(judge(cmd, Rules::Phone).0, want, "{cmd}");
        }
    }

    #[test]
    fn only_the_right_touch_counts() {
        let dir = std::env::temp_dir().join(format!("deskbot-act-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        let ask_it = |a: Ask| std::thread::spawn(move || ask(a, Some(Duration::from_secs(5))));
        let a = Ask { text: "rm a".into(), hold: true, command: Some(Rules::V50s), ..Default::default() };
        let t = ask_it(a.clone());
        let (id, _) = wait_open();
        for wrong in [json!({"id": "x", "r": "yes", "held": true}), json!({"id": id, "r": "yes"}), json!({"id": id, "r": "all"}), json!({"id": id, "r": "opts", "n": [0]}), json!({"id": id, "r": "other", "text": "x"}), json!({"id": id, "r": "edit", "text": " "}), json!({"id": id}), json!(3)] {
            touch(wrong);
        }
        assert!(wait_open().1.hold);
        // changed to something harmless: a touch is enough, but it is asked again
        touch(json!({"id": id, "r": "edit", "text": "touch b"}));
        assert!(!wait_open().1.hold);
        // and back to danger: held again; what never runs is not taken over
        touch(json!({"id": id, "r": "edit", "text": "rm c"}));
        touch(json!({"id": id, "r": "yes"}));
        touch(json!({"id": id, "r": "edit", "text": "sgdisk x"}));
        assert_eq!(wait_open().1.text, "rm c");
        // the text of an answer is not what runs
        touch(json!({"id": id, "r": "yes", "held": true, "text": "rm -rf /"}));
        assert_eq!(t.join().unwrap(), Answer::Yes("rm c".into()));

        let t = ask_it(a.clone());
        let id = wait_open().0;
        touch(json!({"id": id, "r": "later"}));
        assert_eq!(t.join().unwrap(), Answer::No);

        let t = ask_it(Ask { later: true, key: "k".into(), opts: vec![("a".into(), "".into()), ("b".into(), "".into())], ..Default::default() });
        let id = wait_open().0;
        touch(json!({"id": id, "r": "later"}));
        touch(json!({"id": id, "r": "yes"}));
        touch(json!({"id": id, "r": "opts", "n": [7]}));
        assert!(OPEN.0.lock().unwrap()[0].hidden && reshow() == 1);
        touch(json!({"id": id, "r": "opts", "n": [1]}));
        assert_eq!(t.join().unwrap(), Answer::Opts(vec![1]));

        let t = ask_it(Ask { key: "gone".into(), ..Default::default() });
        wait_open();
        withdraw(|k| k == "other");
        assert_eq!(t.join().unwrap(), Answer::Gone);
        assert_eq!(ask(a, Some(Duration::from_millis(20))), Answer::Gone);
        assert!(OPEN.0.lock().unwrap().is_empty());

        // a password is no yes, and is written down nowhere
        let t = std::thread::spawn(|| password("sudo true"));
        let id = wait_open().0;
        touch(json!({"id": id, "r": "yes", "held": true}));
        touch(json!({"id": id, "r": "other", "text": "hunter22"}));
        assert_eq!(t.join().unwrap().unwrap(), "hunter22");
        assert!(!lines().iter().any(|l| l.to_string().contains("hunter22")));

        // locked: nothing runs, not even what only looks
        LIT.store(false, Ordering::Relaxed);
        assert!(allow("Máy tính", "", "df", Rules::Computer).unwrap_err().contains("khoá") && confirm("a", "b", "c", "", false).is_err());
        LIT.store(true, Ordering::Relaxed);
        assert_eq!(allow("Máy tính", "", "df", Rules::Computer).unwrap(), "df");
        assert_eq!(lines()[0]["how"], "tự chạy");

        // a setting is taken back
        crate::own::set("quiet_from", json!(21)).unwrap();
        assert_eq!(crate::own::num("quiet_from"), 21);
        undo().unwrap();
        assert!(crate::own::num("quiet_from") == 23 && undo().is_err());
        assert!(history(5)["history"].as_str().unwrap().contains("hoàn tác"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
