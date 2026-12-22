//! The Claude Code sessions on the computer (pc/claude/deskbot-claude): one
//! SSH line that stays open, JSON both ways. Claude's questions come to the
//! eyes; the touch goes back. Nothing polls: with the screen off the line is
//! silent, and the computer knocks on the phone's SSH port to wake it.
use super::*;
use crate::act::{Answer, Ask};
use crate::guard::{classify, Level};
use std::collections::HashMap;
use std::sync::Mutex;

static OUT: Mutex<Option<ChildStdin>> = Mutex::new(None);
static WAIT: Mutex<Option<HashMap<u64, Sender<Value>>>> = Mutex::new(None);
static LIST: Mutex<Vec<Value>> = Mutex::new(Vec::new());
/// the session the eyes show and "it" means
static CUR: Mutex<String> = Mutex::new(String::new());
static KICK: (Mutex<bool>, std::sync::Condvar) = (Mutex::new(false), std::sync::Condvar::new());
static PONG: AtomicBool = AtomicBool::new(true);

fn write(v: &Value) -> bool {
    let mut g = OUT.lock().unwrap();
    let ok = g.as_mut().is_some_and(|o| writeln!(o, "{v}").and_then(|_| o.flush()).is_ok());
    if !ok { *g = None; }
    ok
}

/// now rather than later (the screen came on, a voice request)
fn kick() { *KICK.0.lock().unwrap() = true; KICK.1.notify_all(); }

pub fn request(mut v: Value) -> Result<String, String> {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let n = N.fetch_add(1, Ordering::Relaxed);
    v["n"] = json!(n);
    if OUT.lock().unwrap().is_none() {
        if v["op"] == "stop" { return Err("không nối tới Claude".into()); }
        kick();
        let end = Instant::now() + Duration::from_secs(8);
        while OUT.lock().unwrap().is_none() && Instant::now() < end { std::thread::sleep(Duration::from_millis(100)); }
    }
    let (tx, rx) = channel();
    WAIT.lock().unwrap().get_or_insert_with(HashMap::new).insert(n, tx);
    if !write(&v) { return Err("không nối được Claude trên máy tính (máy tắt, hoặc chưa cài pc/claude)".into()); }
    let r = rx.recv_timeout(Duration::from_secs(15));
    WAIT.lock().unwrap().get_or_insert_with(HashMap::new).remove(&n);
    let r = r.map_err(|_| "Claude trên máy tính không trả lời".to_string())?;
    if let Some(s) = r["sid"].as_str() { choose(s); }
    let t = r["text"].as_str().unwrap_or("").to_string();
    if r["ok"].as_bool() == Some(true) { Ok(t) } else { Err(t) }
}

pub fn choose(sid: &str) { *CUR.lock().unwrap() = sid.into(); draw(); }

fn draw() {
    let l = LIST.lock().unwrap();
    let mut cur = CUR.lock().unwrap();
    if !l.iter().any(|s| s["sid"] == cur.as_str()) { *cur = l.first().and_then(|s| s["sid"].as_str()).unwrap_or("").into(); }
    let rows: Vec<Value> = l.iter().map(|s| json!({"sid": s["sid"], "name": s["name"], "state": s["state"], "detail": s["detail"], "say": s["say"], "text": s["text"]})).collect();
    face_send(&format!("@CLD {}", json!({"cur": *cur, "list": rows})));
}

/// session by name; none: the one that waits, else the shown one
fn find(name: &str) -> Result<Value, String> {
    let l = LIST.lock().unwrap();
    if l.is_empty() { return Err("chưa có phiên Claude nào".into()); }
    let q = name.trim().to_lowercase();
    if q.is_empty() {
        let c = CUR.lock().unwrap().clone();
        return Ok(l.iter().find(|s| s["sid"] == c.as_str()).unwrap_or(&l[0]).clone());
    }
    l.iter().find(|s| s["sid"] == q.as_str() || s["name"].as_str().is_some_and(|n| n.to_lowercase() == q))
        .or_else(|| l.iter().find(|s| s["name"].as_str().is_some_and(|n| n.to_lowercase().contains(&q)))).cloned()
        .ok_or_else(|| format!("không có phiên {name}; đang có: {}", l.iter().filter_map(|s| s["name"].as_str()).collect::<Vec<_>>().join(", ")))
}

pub fn status() -> Value {
    let l = LIST.lock().unwrap();
    let w = |s: &str| match s { "work" => "đang làm", "wait" => "đang CHỜ người dùng chạm trên màn hình", "done" => "đã xong", _ => "lỗi" };
    json!({"sessions": l.iter().map(|s| json!({"name": s["name"], "state": w(s["state"].as_str().unwrap_or("")), "detail": s["detail"], "summary": s["say"]})).collect::<Vec<_>>(),
        "connected": OUT.lock().unwrap().is_some()})
}

pub fn read(name: &str, aloud: bool) -> Result<Value, String> {
    let s = find(name)?;
    let text = s["text"].as_str().unwrap_or("").to_string();
    choose(s["sid"].as_str().unwrap_or(""));
    if text.is_empty() { return Ok(json!({"state": s["state"], "note": "chưa có câu trả lời"})); }
    if aloud { act::say(text); return Ok(json!({"note": "điện thoại đang tự đọc to toàn bộ; đừng đọc lại, chỉ nói ngắn 'được'"})); }
    Ok(json!({"summary": s["say"], "text": text.chars().take(2500).collect::<String>()}))
}

pub fn op(op: &str, name: &str, text: &str) -> Result<Value, String> {
    let s = find(name)?;
    request(json!({"op": op, "sid": s["sid"], "text": text})).map(|r| json!({"result": r}))
}

pub fn start(project: &str, name: &str, text: &str, resume: bool) -> Result<Value, String> {
    let p = if project.is_empty() { own::text("claude_project") } else { project.into() };
    let m = own::text("claude_model");
    let mut v = json!({"op": if resume { "resume" } else { "start" }, "project": p, "text": text});
    if !name.is_empty() { v["name"] = json!(name); }
    if !m.is_empty() { v["model"] = json!(m); }
    act::note("Claude", &format!("mở phiên {p}: {text}"), "giọng nói", None, None);
    request(v).map(|r| json!({"result": r, "note": "Claude làm ở nền; xong sẽ tự báo. Đừng chờ, đừng đoán kết quả."}))
}

/// one question of Claude's, from the eyes back to it
fn question(a: Value) {
    // (told twice: in the list and by itself)
    static BUSY: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let id = a["id"].as_str().unwrap_or("").to_string();
    { let mut b = BUSY.lock().unwrap(); if b.contains(&id) { return; } b.push(id.clone()); }
    answer(a);
    BUSY.lock().unwrap().retain(|x| *x != id);
}

fn answer(a: Value) {
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    let key = s("id");
    if let Some(sid) = a["sid"].as_str() { choose(sid); }
    let place = format!("Claude · {}", s("name"));
    let base = Ask { place: place.clone(), title: s("title"), later: true, key: key.clone(), ..Default::default() };
    let mut r = json!({"op": "answer", "sid": a["sid"], "ask": key, "allow": false});
    if let Some(qs) = a["questions"].as_array().filter(|q| !q.is_empty()) {
        let mut ans = serde_json::Map::new();
        for q in qs {
            let text = q["q"].as_str().unwrap_or("").to_string();
            let opts: Vec<(String, String)> = q["options"].as_array().into_iter().flatten()
                .map(|o| (o["label"].as_str().unwrap_or("").to_string(), o["note"].as_str().unwrap_or("").to_string())).collect();
            let got = match act::ask(Ask { text: text.clone(), many: q["many"].as_bool() == Some(true), opts: opts.clone(), ..base.clone() }, None) {
                Answer::Opts(n) => n.iter().map(|i| opts[*i].0.clone()).collect::<Vec<_>>().join(", "),
                Answer::Other(t) => t,
                Answer::Gone => return,
                _ => { r["message"] = json!("Người dùng không muốn trả lời câu này."); write(&r); return; }
            };
            ans.insert(text, json!(got));
        }
        r["allow"] = json!(true);
        r["answers"] = Value::Object(ans);
    } else {
        let tool = s("tool");
        let text = s("text");
        let (l, why) = if tool == "Bash" { classify(&text) } else { (Level::Change, "") };
        let edits = matches!(tool.as_str(), "Edit" | "Write" | "MultiEdit" | "NotebookEdit");
        let hidden = l == Level::Never && (why.contains("ẩn") || why.contains("dài"));
        let ans = if hidden { Answer::No } else {
            act::ask(Ask { text: text.clone(), note: why.into(), hold: l >= Level::Danger, all: if edits { "Cho sửa file cả phiên này".into() } else { String::new() }, ..base }, None)
        };
        let how = match ans {
            Answer::Yes(_) => { r["allow"] = json!(true); "chạm" }
            Answer::All => { r["allow"] = json!(true); r["all"] = json!(true); "chạm (cả phiên)" }
            Answer::Gone => return,
            _ => { r["message"] = json!(if hidden { format!("Bị chặn: {why}.") } else { "Người dùng từ chối trên điện thoại.".into() }); "từ chối" }
        };
        act::note(&place, &format!("{}: {}", s("title"), text.chars().take(400).collect::<String>()), how, None, None);
    }
    write(&r);
}

fn event(v: Value) {
    match v["ev"].as_str() {
        Some("pong") => PONG.store(true, Ordering::Relaxed),
        Some("re") => { if let Some(tx) = v["n"].as_u64().and_then(|n| WAIT.lock().unwrap().as_ref().and_then(|w| w.get(&n).cloned())) { let _ = tx.send(v); } }
        Some("sessions") => {
            let l = v["list"].as_array().cloned().unwrap_or_default();
            let open: Vec<String> = l.iter().flat_map(|s| s["asks"].as_array().into_iter().flatten()).filter_map(|a| a.as_str().map(String::from)).collect();
            // asked while this end was away
            for a in l.iter().map(|s| s["ask"].clone()).filter(|a| a.is_object()) { std::thread::spawn(move || question(a)); }
            *LIST.lock().unwrap() = l;
            act::withdraw(|k| open.iter().any(|o| o == k));
            draw();
        }
        Some("ask") => {
            let title = format!("{} cần bạn", v["name"].as_str().unwrap_or("Claude"));
            if !LIT.load(Ordering::Relaxed) { act::post("Claude", &title, v["title"].as_str().unwrap_or("")); }
            std::thread::spawn(move || question(v));
        }
        Some("done") => {
            let (name, say) = (v["name"].as_str().unwrap_or("Claude"), v["say"].as_str().unwrap_or("").to_string());
            log(&format!("claude: {name} done"));
            let mode = own::text("read_claude");
            let lit = LIT.load(Ordering::Relaxed);
            if mode != "off" { act::post("Claude", &format!("{name} đã xong"), &say); }
            if mode == "auto" && lit && !own::quiet() && !say.is_empty() { act::say(format!("Claude, {name}. {say}")); }
        }
        _ => {}
    }
}

/// the screen came on: is the line still alive?
pub fn lit() {
    kick();
    std::thread::spawn(|| {
        PONG.store(false, Ordering::Relaxed);
        if write(&json!({"op": "ping"})) {
            std::thread::sleep(Duration::from_secs(5));
            // no answer: closing it ends ssh, and the loop calls again
            if !PONG.load(Ordering::Relaxed) { *OUT.lock().unwrap() = None; if let Some(p) = PID.lock().unwrap().take() { unsafe { libc::kill(p, libc::SIGTERM) }; } kick(); }
        }
        act::reshow();
    });
}
static PID: Mutex<Option<i32>> = Mutex::new(None);

pub fn begin() {
    if !act::morph() || mcp::pc_conf("host").is_none() { return; }
    std::thread::spawn(|| {
        use std::io::BufRead;
        let mut pause = 5;
        loop {
            if let Ok(mut c) = mcp::pc_cmd("claude").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
                *PID.lock().unwrap() = Some(c.id() as i32);
                let so = c.stdout.take().unwrap();
                let mut si = c.stdin.take();
                for l in std::io::BufReader::new(so).lines().map_while(Result::ok) {
                    // the first line says that the other end is there
                    if let Some(i) = si.take() { *OUT.lock().unwrap() = Some(i); pause = 5; log("claude: connected"); }
                    if let Ok(v) = serde_json::from_str(&l) { event(v); }
                }
                *PID.lock().unwrap() = None;
                *OUT.lock().unwrap() = None;
                let _ = c.kill();
                let _ = c.wait();
                let mut l = LIST.lock().unwrap();
                if !l.is_empty() { l.clear(); drop(l); act::withdraw(|_| false); draw(); }
            }
            // the computer is off: rarely, and never while the screen is dark
            let mut g = KICK.0.lock().unwrap();
            let end = Instant::now() + Duration::from_secs(pause);
            while !*g && (Instant::now() < end || !LIT.load(Ordering::Relaxed)) { g = KICK.1.wait_timeout(g, if LIT.load(Ordering::Relaxed) { end.saturating_duration_since(Instant::now()).max(Duration::from_millis(50)) } else { Duration::from_secs(3600) }).unwrap().0; }
            *g = false;
            pause = (pause * 2).min(300);
        }
    });
}
