//! Doing things for the user: what needs a touch is shown on the eyes and
//! waits, commands run where they can be stopped, everything is written down
//! and settings can be taken back. The voice server only ever asks; the touch
//! comes from the screen of this phone.
use super::*;
use crate::guard::{classify, redact, Level};
use std::sync::{Condvar, Mutex};

// ------------------------------------------------------- the question ----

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
    pub command: bool,
    /// answers to choose from (label, note)
    pub opts: Vec<(String, String)>,
    pub many: bool,
    /// a third button
    pub all: String,
    /// Claude's: it may wait, home does not answer it
    pub later: bool,
    pub key: String,
}

#[derive(Debug, PartialEq)]
pub enum Answer { Yes(String), All, Opts(Vec<usize>), Other(String), No, Gone }

struct Open { id: String, ask: Ask, hidden: bool, got: Option<Answer> }
static OPEN: (Mutex<Vec<Open>>, Condvar) = (Mutex::new(Vec::new()), Condvar::new());

fn nonce() -> String {
    let mut b = [0u8; 8];
    let _ = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b));
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn morph() -> bool { std::env::var("DESKBOT_FACE").as_deref() == Ok("morph") }

fn show(o: &[Open]) {
    match o.iter().rev().find(|x| x.got.is_none() && !x.hidden) {
        Some(x) => {
            let a = &x.ask;
            face_send(&format!("@ASK {}", json!({"id": x.id, "place": a.place, "title": a.title, "text": a.text, "note": a.note, "hold": a.hold,
                "edit": a.command, "many": a.many, "all": a.all, "later": a.later,
                "opts": a.opts.iter().map(|(l, n)| json!({"label": l, "note": n})).collect::<Vec<_>>()})));
        }
        None => face_send("@ASKEND"),
    }
}

/// Waits for the touch. `limit` None: as long as it takes
pub fn ask(a: Ask, limit: Option<Duration>) -> Answer {
    if !morph() { return Answer::Gone; }
    let id = nonce();
    let (m, c) = &OPEN;
    let mut g = m.lock().unwrap();
    g.push(Open { id: id.clone(), ask: a, hidden: false, got: None });
    show(&g);
    let end = limit.map(|l| Instant::now() + l);
    loop {
        if let Some(i) = g.iter().position(|x| x.id == id && x.got.is_some()) {
            let r = g.remove(i).got.unwrap();
            show(&g);
            return r;
        }
        let left = end.map_or(Duration::from_secs(3600), |e| e.saturating_duration_since(Instant::now()));
        if left.is_zero() || TERM.load(Ordering::Relaxed) {
            g.retain(|x| x.id != id);
            show(&g);
            return Answer::Gone;
        }
        g = c.wait_timeout(g, left.min(Duration::from_secs(1))).unwrap().0;
    }
}

/// "@IN ask {..}" from the shell
pub fn answered(line: &str) {
    let v: Value = serde_json::from_str(line).unwrap_or(Value::Null);
    let (m, c) = &OPEN;
    let mut g = m.lock().unwrap();
    let Some(x) = g.iter_mut().find(|x| Some(x.id.as_str()) == v["id"].as_str() && x.got.is_none()) else { return };
    let text = v["text"].as_str().unwrap_or("").to_string();
    match v["r"].as_str() {
        // exactly what was on the screen, held when it had to be
        Some("yes") if x.ask.opts.is_empty() && (!x.ask.hold || v["held"].as_bool() == Some(true)) => x.got = Some(Answer::Yes(x.ask.text.clone())),
        Some("all") if !x.ask.all.is_empty() => x.got = Some(Answer::All),
        Some("opts") => {
            let n: Vec<usize> = v["n"].as_array().into_iter().flatten().filter_map(|n| n.as_u64().map(|n| n as usize)).filter(|n| *n < x.ask.opts.len()).collect();
            if !n.is_empty() { x.got = Some(Answer::Opts(n)); }
        }
        Some("other") if !x.ask.opts.is_empty() && !text.trim().is_empty() => x.got = Some(Answer::Other(text)),
        // changed on the screen: judged again and shown again, never run at once
        Some("edit") if x.ask.command && !text.trim().is_empty() => {
            let (l, why) = classify(&text);
            if l != Level::Never { x.ask.text = text; x.ask.hold = l == Level::Danger; }
            x.ask.note = if l == Level::Never { format!("không nhận: {why}") } else { why.into() };
        }
        Some("later") if x.ask.later => x.hidden = true,
        Some("no" | "later") => x.got = Some(Answer::No),
        _ => return,
    }
    show(&g);
    c.notify_all();
}

/// the ones put aside come back
pub fn reshow() -> usize {
    let mut g = OPEN.0.lock().unwrap();
    for x in g.iter_mut() { x.hidden = false; }
    show(&g);
    g.len()
}

/// Claude no longer waits for these (answered elsewhere, or its session ended)
pub fn withdraw(keep: impl Fn(&str) -> bool) {
    let mut g = OPEN.0.lock().unwrap();
    for x in g.iter_mut().filter(|x| !x.ask.key.is_empty() && !keep(&x.ask.key)) { x.got.get_or_insert(Answer::Gone); }
    OPEN.1.notify_all();
}

/// A command and where it runs. Ok(the text to run), after a touch if it needs one
pub fn allow(place: &str, title: &str, cmd: &str, here: bool) -> Result<String, String> {
    let (mut l, why) = classify(cmd);
    // the partitions and DeskBot's own files are this phone's, not the computer's
    if !here && l == Level::Never && !why.contains("ẩn") && !why.contains("dài") { l = Level::Danger; }
    match l {
        Level::Never => { note(place, cmd, "chặn", None, None); Err(format!("DeskBot không chạy lệnh này: {why}. Không có cách nào cho phép bằng lời.")) }
        Level::Read => { note(place, cmd, "tự chạy", None, None); Ok(cmd.into()) }
        _ => match ask(Ask { place: place.into(), title: title.into(), text: cmd.into(), note: why.into(), hold: l == Level::Danger, command: true, ..Default::default() }, Some(Duration::from_secs(120))) {
            Answer::Yes(t) => { note(place, &t, "chạm", None, None); Ok(t) }
            Answer::Gone => { note(place, cmd, "không ai chạm", None, None); Err(if morph() { "chưa chạy: người dùng không chạm xác nhận trên màn hình" } else { "chưa chạy: cần giao diện mắt để xác nhận bằng chạm" }.into()) }
            _ => { note(place, cmd, "từ chối", None, None); Err("người dùng đã từ chối trên màn hình, đừng thử lại".into()) }
        },
    }
}

/// something that is not a command: a plain yes or no
pub fn confirm(place: &str, title: &str, text: &str, why: &str, hold: bool) -> Result<(), String> {
    match ask(Ask { place: place.into(), title: title.into(), text: text.into(), note: why.into(), hold, ..Default::default() }, Some(Duration::from_secs(120))) {
        Answer::Yes(_) => { note(place, &format!("{title}: {text}"), "chạm", None, None); Ok(()) }
        Answer::Gone => Err("chưa làm: không có ai chạm xác nhận trên màn hình".into()),
        _ => { note(place, &format!("{title}: {text}"), "từ chối", None, None); Err("người dùng đã từ chối trên màn hình, đừng thử lại".into()) }
    }
}

// ------------------------------------------------------- running it ----

static JOBS: Mutex<Vec<i32>> = Mutex::new(Vec::new());
pub static LAST: Mutex<String> = Mutex::new(String::new());

/// what runs, on the eyes: state run | ok | fail
pub fn card(place: &str, text: &str, out: &str, state: &str) {
    let tail: String = { let n = out.chars().count(); out.chars().skip(n.saturating_sub(1800)).collect() };
    face_send(&format!("@RUN {}", json!({"place": place, "text": text, "out": tail, "state": state, "secs": own::num("result_seconds")})));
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

/// bash on this phone, already allowed
pub fn run_here(cmd: &str) -> Result<Value, String> {
    use std::os::unix::process::CommandExt;
    const P: &str = "V50S · root";
    card(P, cmd, "", "run");
    let mut c = Command::new("bash").args(["-c", "exec bash -c \"$1\" 2>&1", "_", cmd]).current_dir("/root")
        .env("DESKBOT_JOB", "1").env("PATH", "/usr/local/sbin:/usr/local/bin:/usr/bin").env_remove("DESKBOT_FACE").env_remove("LD_LIBRARY_PATH")
        .stdin(Stdio::null()).stdout(Stdio::piped()).process_group(0).spawn().map_err(|e| e.to_string())?;
    let pid = c.id() as i32;
    JOBS.lock().unwrap().push(pid);
    let mut so = c.stdout.take().unwrap();
    let (tx, rx) = channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut b = [0u8; 8192];
        while let Ok(n) = so.read(&mut b) { if n == 0 || tx.send(b[..n].to_vec()).is_err() { break; } }
    });
    let limit = Instant::now() + Duration::from_secs(own::num("command_seconds"));
    let (mut out, mut drawn, mut code, mut over) = (Vec::new(), Instant::now(), None, None);
    loop {
        match rx.recv_timeout(Duration::from_millis(150)) {
            // (a command that floods: the first and the last part are enough)
            Ok(b) => { out.extend(b); if out.len() > 400_000 { out.drain(100_000..out.len() - 100_000); } }
            Err(RecvTimeoutError::Disconnected) => { code = code.or_else(|| c.wait().ok()); break; }
            Err(RecvTimeoutError::Timeout) => {}
        }
        if code.is_none() { if let Ok(Some(s)) = c.try_wait() { code = Some(s); over = Some(Instant::now() + Duration::from_millis(800)); } }
        // it left something running that holds the pipe
        if over.is_some_and(|t| Instant::now() > t) { break; }
        if Instant::now() > limit { kill(pid); out.extend_from_slice("\n[quá thời gian, đã dừng]".as_bytes()); code = c.wait().ok(); break; }
        if drawn.elapsed() > Duration::from_millis(400) && !out.is_empty() { drawn = Instant::now(); card(P, cmd, &String::from_utf8_lossy(&out), "run"); }
    }
    JOBS.lock().unwrap().retain(|p| *p != pid);
    Ok(finish(P, cmd, String::from_utf8_lossy(&out).trim_end().to_string(), code.and_then(|s| s.code())))
}

fn kill(pid: i32) {
    unsafe { libc::kill(-pid, libc::SIGTERM) };
    std::thread::sleep(Duration::from_millis(400));
    unsafe { libc::kill(-pid, libc::SIGKILL) };
}

/// the emergency stop: everything DeskBot started, here, on the computer, in Claude
pub fn stop_all() -> Value {
    log("stop everything");
    hush();
    withdraw(|_| true);
    for x in OPEN.0.lock().unwrap().iter_mut().filter(|x| x.ask.key.is_empty()) { x.got.get_or_insert(Answer::No); }
    OPEN.1.notify_all();
    let jobs = JOBS.lock().unwrap().clone();
    for p in &jobs { kill(*p); }
    std::thread::spawn(|| { let _ = mcp::pc_ssh("stop"); });
    let c = claude::request(json!({"op": "stop"}));
    note("V50S", "dừng mọi lệnh", "chạm", None, None);
    json!({"stopped_here": jobs.len(), "claude": c.unwrap_or_else(|e| e)})
}

// ------------------------------------------------- written down, undo ----

const LOG: &str = "history.jsonl";

pub fn note(place: &str, what: &str, how: &str, code: Option<i32>, undo: Option<Value>) {
    let t = unsafe { libc::time(std::ptr::null_mut()) };
    let line = json!({"t": t, "place": place, "what": redact(what), "how": how, "exit": code, "undo": undo});
    static ONE: Mutex<()> = Mutex::new(());
    let _g = ONE.lock().unwrap();
    if std::fs::metadata(LOG).is_ok_and(|m| m.len() > 600_000) {
        let s = rd(LOG);
        let l: Vec<&str> = s.lines().collect();
        let _ = std::fs::write(LOG, l[l.len() / 2..].join("\n") + "\n");
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(LOG) { let _ = writeln!(f, "{line}"); }
}

pub fn history(n: usize) -> Value {
    let s = rd(LOG);
    let rows: Vec<String> = s.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok()).take(n).map(|v| {
        let t = v["t"].as_i64().unwrap_or(0) as libc::time_t;
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        unsafe { libc::localtime_r(&t, &mut tm) };
        let what: String = v["what"].as_str().unwrap_or("").replace('\n', " ⏎ ").chars().take(160).collect();
        format!("{:02}/{:02} {:02}:{:02} · {} · {}{} · {what}", tm.tm_mday, tm.tm_mon + 1, tm.tm_hour, tm.tm_min, v["place"].as_str().unwrap_or(""), v["how"].as_str().unwrap_or(""),
            v["exit"].as_i64().map(|c| format!(" (mã {c})")).unwrap_or_default())
    }).collect();
    card("V50S", "nhật ký", &rows.join("\n"), "ok");
    json!({"history": if rows.is_empty() { "chưa có gì".into() } else { rows.join("\n") }})
}

/// the newest change that can be taken back and was not yet
pub fn undo() -> Result<Value, String> {
    let s = rd(LOG);
    let mut skip = 0;
    for v in s.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        if v["how"] == "hoàn tác" { skip += 1; continue; }
        let u = &v["undo"];
        if u.is_null() { continue; }
        if skip > 0 { skip -= 1; continue; }
        let r = match u["kind"].as_str() {
            Some("config") => own::put(u["key"].as_str().unwrap_or(""), u["old"].clone()).map(|_| ()),
            Some("shortcut") => own::put_shortcut(u["key"].as_str().unwrap_or(""), u["old"].clone()),
            Some("do") => shell(u["do"].clone()).map(|_| ()),
            Some("volume") => { playback::set(u["old"].as_u64().unwrap_or(8) as u32); Ok(()) }
            _ => Err("không hoàn tác được".into()),
        };
        r?;
        note("V50S", v["what"].as_str().unwrap_or(""), "hoàn tác", None, None);
        return Ok(json!({"undone": v["what"]}));
    }
    Err("không có thay đổi nào hoàn tác được (lệnh bash đã chạy thì không tự hoàn tác)".into())
}

// ------------------------------------------- the shell does something ----

static DID: (Mutex<Vec<Value>>, Condvar) = (Mutex::new(Vec::new()), Condvar::new());

/// {"a": "open", ..} to cheip-shell; what it answers
pub fn shell(mut v: Value) -> Result<Value, String> {
    if !morph() { return Err("chỉ làm được khi DeskBot chạy trong giao diện mắt".into()); }
    let id = nonce();
    v["id"] = json!(id);
    face_send(&format!("@DO {v}"));
    let g = DID.0.lock().unwrap();
    let (mut g, _) = DID.1.wait_timeout_while(g, Duration::from_secs(5), |d| !d.iter().any(|x| x["id"] == id.as_str())).unwrap();
    let i = g.iter().position(|x| x["id"] == id.as_str()).ok_or("giao diện không trả lời")?;
    let r = g.remove(i);
    if r["ok"].as_bool() == Some(true) { Ok(r["r"].clone()) } else { Err(r["r"].as_str().unwrap_or("không làm được").into()) }
}
pub fn did(line: &str) {
    if let Ok(v) = serde_json::from_str(line) {
        let mut g = DID.0.lock().unwrap();
        if g.len() > 20 { g.clear(); }
        g.push(v);
        DID.1.notify_all();
    }
}

/// into the phone's notifications, also with the screen off
pub fn post(app: &str, title: &str, text: &str) {
    let c = |s: &str| redact(s).replace(['\t', '\n'], " ").chars().take(280).collect::<String>();
    if let Ok(mut s) = std::os::unix::net::UnixStream::connect("/run/cheip-pcnote.sock") {
        let _ = writeln!(s, "NOTE\t{}\t{}\t{}", c(app), c(title), c(text));
    }
}

// --------------------------------------------------------- read aloud ----

pub static SAYING: AtomicBool = AtomicBool::new(false);
static HUSH: AtomicBool = AtomicBool::new(false);

/// be quiet; true when it was speaking
pub fn hush() -> bool {
    HUSH.store(true, Ordering::Relaxed);
    SAYING.load(Ordering::Relaxed)
}

/// Reads text aloud with the voice on the computer (not the voice server's).
/// Waits for a pause in the conversation
pub fn say(text: String) {
    std::thread::spawn(move || {
        static ONE: Mutex<()> = Mutex::new(());
        let _g = ONE.lock().unwrap();
        let end = Instant::now() + Duration::from_secs(90);
        while !matches!(STATE.lock().unwrap().as_str(), "READY" | "LISTENING") {
            if Instant::now() > end || TERM.load(Ordering::Relaxed) { return; }
            std::thread::sleep(Duration::from_millis(200));
        }
        HUSH.store(false, Ordering::Relaxed);
        let Ok(mut c) = mcp::pc_cmd("say").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return };
        if let Some(mut i) = c.stdin.take() { let _ = i.write_all(text.as_bytes()); }
        let mut so = c.stdout.take().unwrap();
        let (mut b, mut spk, mut began, mut sent) = (vec![0u8; 2560], None::<Speaker>, Instant::now(), 0u64);
        while so.read_exact(&mut b).is_ok() {
            if HUSH.load(Ordering::Relaxed) || TERM.load(Ordering::Relaxed) { break; }
            if spk.is_none() {
                SAYING.store(true, Ordering::Relaxed);
                spk = Speaker::open().ok();
                began = Instant::now();
                if spk.is_none() { break; }
                face_send("SPEAKING");
            }
            if let Some(s) = &spk { if s.push(&b).is_err() { break; } }
            face_send(&format!("@LVL {}", (peak(&b) * 100 / 12000).min(100)));
            // 80 ms each; stay half a second ahead, so that a tap stops it at once
            sent += 80;
            let ahead = sent as i64 - began.elapsed().as_millis() as i64;
            if ahead > 500 { std::thread::sleep(Duration::from_millis(ahead as u64 - 500)); }
        }
        let cut = HUSH.load(Ordering::Relaxed);
        let _ = c.kill();
        let _ = c.wait();
        if let Some(s) = spk { if cut { drop(s) } else { s.drain() } }
        SAYING.store(false, Ordering::Relaxed);
        let st = STATE.lock().unwrap().clone();
        face_send(&st);
    });
}

fn rd(p: &str) -> String { std::fs::read_to_string(p).unwrap_or_default() }

#[cfg(test)]
mod tests {
    use super::*;

    fn wait_open() -> String {
        for _ in 0..200 {
            if let Some(x) = OPEN.0.lock().unwrap().last() { return x.id.clone(); }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("nothing asked")
    }

    /// one test: they share the list of questions
    #[test]
    fn only_the_right_touch_counts() {
        std::env::set_var("DESKBOT_FACE", "morph");
        let ask_it = |a: Ask| std::thread::spawn(move || ask(a, Some(Duration::from_secs(3))));
        let a = Ask { text: "rm a".into(), hold: true, command: true, ..Default::default() };
        let t = ask_it(a.clone());
        let id = wait_open();
        for wrong in [json!({"id": "x", "r": "yes", "held": true}), json!({"id": id, "r": "yes"}), json!({"id": id, "r": "all"}), json!({"id": id, "r": "opts", "n": [0]}), json!({"id": id, "r": "edit", "text": " "}), json!({"id": id}), json!(3)] {
            answered(&wrong.to_string());
        }
        assert!(OPEN.0.lock().unwrap()[0].got.is_none());
        // changed to something harmless: a touch is enough, but it is asked again
        answered(&json!({"id": id, "r": "edit", "text": "touch b"}).to_string());
        assert!(OPEN.0.lock().unwrap()[0].got.is_none() && !OPEN.0.lock().unwrap()[0].ask.hold);
        // and back to danger: held again; what never runs is not taken over
        answered(&json!({"id": id, "r": "edit", "text": "rm c"}).to_string());
        answered(&json!({"id": id, "r": "yes"}).to_string());
        answered(&json!({"id": id, "r": "edit", "text": "sgdisk x"}).to_string());
        assert_eq!(OPEN.0.lock().unwrap()[0].ask.text, "rm c");
        // the text of an answer is not what runs
        answered(&json!({"id": id, "r": "yes", "held": true, "text": "rm -rf /"}).to_string());
        assert_eq!(t.join().unwrap(), Answer::Yes("rm c".into()));

        let t = ask_it(a.clone());
        let id = wait_open();
        answered(&json!({"id": id, "r": "later"}).to_string());
        assert_eq!(t.join().unwrap(), Answer::No);

        let t = ask_it(Ask { later: true, key: "k".into(), opts: vec![("a".into(), "".into()), ("b".into(), "".into())], ..Default::default() });
        let id = wait_open();
        answered(&json!({"id": id, "r": "later"}).to_string());
        answered(&json!({"id": id, "r": "yes"}).to_string());
        answered(&json!({"id": id, "r": "opts", "n": [7]}).to_string());
        assert!(OPEN.0.lock().unwrap()[0].hidden && reshow() == 1);
        answered(&json!({"id": id, "r": "opts", "n": [1]}).to_string());
        assert_eq!(t.join().unwrap(), Answer::Opts(vec![1]));

        let t = ask_it(Ask { key: "gone".into(), ..Default::default() });
        wait_open();
        withdraw(|k| k == "other");
        assert_eq!(t.join().unwrap(), Answer::Gone);
        assert_eq!(ask(a, Some(Duration::from_millis(20))), Answer::Gone);
        assert!(OPEN.0.lock().unwrap().is_empty());
    }
}
