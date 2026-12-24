//! The Claude Code sessions on the computer (pc/claude/deskbot-claude): one
//! command that stays open, JSON lines both ways. Claude's questions come to
//! the screen; the touch goes back.
//!
//! The line is there only while there is something to follow: it is opened by
//! the first request, and closed when no session is left.
use crate::act::{self, Answer, Ask, Rules, LIT};
use crate::guard::Level;
use crate::own;
use crate::place::PC;
use crate::ssh::{Input, Next};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

static OUT: Mutex<Option<Input>> = Mutex::new(None);
static WAIT: Mutex<Option<HashMap<u64, Sender<Value>>>> = Mutex::new(None);
static LIST: Mutex<Vec<Value>> = Mutex::new(Vec::new());
/// the session that "it" means
static CUR: Mutex<String> = Mutex::new(String::new());
static KICK: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());
/// the thread with the line is there
static RUNS: AtomicBool = AtomicBool::new(false);
static ASKED: Mutex<Option<Instant>> = Mutex::new(None);
/// without a session it stays so long after the last request
const LINGER: Duration = Duration::from_secs(600);

/// what the phone does with news: a line for the face, words to read aloud
pub struct Tell {
    pub note: fn(&str),
    pub aloud: fn(String),
}
pub static TELL: OnceLock<Tell> = OnceLock::new();

fn write(v: &Value) -> bool {
    let mut g = OUT.lock().unwrap();
    let ok = g.as_mut().is_some_and(|o| o.write(format!("{v}\n").as_bytes()).is_ok());
    if !ok {
        *g = None;
    }
    ok
}

/// now rather than later
fn kick() {
    if !RUNS.swap(true, Ordering::AcqRel) {
        let _ = std::thread::Builder::new().name("claude".into()).spawn(follow);
    }
    *KICK.0.lock().unwrap() = true;
    KICK.1.notify_all();
}

pub fn request(mut v: Value) -> Result<String, String> {
    static N: AtomicU64 = AtomicU64::new(1);
    let n = N.fetch_add(1, Ordering::Relaxed);
    v["n"] = json!(n);
    *ASKED.lock().unwrap() = Some(Instant::now());
    if OUT.lock().unwrap().is_none() {
        if v["op"] == "stop" {
            return Err("không nối tới Claude".into());
        }
        // (says why, when it does not go)
        PC.reach()?;
        kick();
        let end = Instant::now() + Duration::from_secs(10);
        while OUT.lock().unwrap().is_none() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(60));
        }
    }
    let (tx, rx) = channel();
    WAIT.lock().unwrap().get_or_insert_with(HashMap::new).insert(n, tx);
    let r = if write(&v) { rx.recv_timeout(Duration::from_secs(15)).map_err(|_| "Claude trên máy tính không trả lời".to_string()) } else { Err("không nối được Claude trên máy tính (chưa cài pc/claude?)".into()) };
    WAIT.lock().unwrap().get_or_insert_with(HashMap::new).remove(&n);
    let r = r?;
    if let Some(s) = r["sid"].as_str() {
        *CUR.lock().unwrap() = s.into();
    }
    let t = r["text"].as_str().unwrap_or("").to_string();
    if r["ok"].as_bool() == Some(true) { Ok(t) } else { Err(t) }
}

/// Those that were opened from here, then those the user has open in terminals
/// on the computer (asked for each time: nothing has to follow them)
fn all() -> Result<Vec<Value>, String> {
    awake()?;
    let theirs = request(json!({"op": "terminals"})).ok().and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok()).unwrap_or_default();
    let mut l = LIST.lock().unwrap().clone();
    l.extend(theirs);
    Ok(l)
}

/// as it sounds: small letters without marks, words
fn plain(s: &str) -> Vec<String> {
    let s: String = s
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à'..='ã' | 'ă' | 'ạ'..='ặ' => 'a',
            'è'..='ê' | 'ẹ'..='ệ' => 'e',
            'ì' | 'í' | 'ĩ' | 'ỉ'..='ị' => 'i',
            'ò'..='õ' | 'ơ' | 'ọ'..='ợ' => 'o',
            'ù' | 'ú' | 'ũ' | 'ư' | 'ụ'..='ự' => 'u',
            'ý' | 'ỳ'..='ỹ' => 'y',
            'đ' => 'd',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect();
    s.split_whitespace().map(String::from).collect()
}

/// session by name; none: the one that waits, else the one talked about last
fn find(l: &[Value], name: &str) -> Result<Value, String> {
    if l.is_empty() {
        return Err("chưa có phiên Claude nào, cả trong terminal trên máy tính cũng không".into());
    }
    // "Claude" as the server hears it is not the name of one of them
    const HEARD: [&str; 14] = ["claude", "cloud", "club", "plot", "clot", "clao", "clau", "code", "con", "cot", "co", "lot", "phien", "terminal"];
    let name = if plain(name).iter().all(|w| HEARD.contains(&w.as_str())) { "" } else { name };
    let q = name.trim().to_lowercase();
    let named = |s: &Value| s["name"].as_str().unwrap_or("").to_lowercase();
    // (a spoken name is seldom the whole one: most of its words are enough)
    let words = plain(name);
    let like = |s: &Value| {
        let n = plain(s["name"].as_str().unwrap_or(""));
        words.iter().filter(|w| n.contains(w)).count()
    };
    if q.is_empty() {
        let c = CUR.lock().unwrap().clone();
        return Ok(l.iter().find(|s| s["state"] == "wait").or_else(|| l.iter().find(|s| s["sid"] == c.as_str())).unwrap_or(&l[0]).clone());
    }
    l.iter()
        .find(|s| s["sid"] == q.as_str() || named(s) == q)
        .or_else(|| l.iter().find(|s| named(s).contains(&q)))
        .or_else(|| l.iter().rev().max_by_key(|s| like(s)).filter(|s| like(s) * 2 > words.len()))
        .cloned()
        .ok_or_else(|| format!("không có phiên {name}; đang có: {}", l.iter().filter_map(|s| s["name"].as_str()).collect::<Vec<_>>().join(", ")))
}

/// the line, if it is not there yet (not again and again while the computer is off)
fn awake() -> Result<(), String> {
    if OUT.lock().unwrap().is_none() { request(json!({"op": "projects"})).map(drop) } else { Ok(()) }
}

pub fn status() -> Result<Value, String> {
    let l = all()?;
    let w = |s: &str| match s {
        "work" => "đang làm",
        "wait" => "đang CHỜ người dùng trả lời",
        "done" => "đã xong",
        _ => "lỗi",
    };
    let place = |s: &Value| if s["term"] == true { "terminal trên máy tính (xem, đọc, gửi lời nhắn được)" } else { "mở từ điện thoại này" };
    Ok(json!({"sessions": l.iter().map(|s| json!({"name": s["name"], "state": w(s["state"].as_str().unwrap_or("")), "where": place(s), "asked": s["asked"], "detail": s["detail"], "summary": s["say"]})).collect::<Vec<_>>()}))
}

pub fn read(name: &str, aloud: bool) -> Result<Value, String> {
    let l = all()?;
    let s = find(&l, name)?;
    let text = s["text"].as_str().unwrap_or("").to_string();
    *CUR.lock().unwrap() = s["sid"].as_str().unwrap_or("").into();
    let others: Vec<&Value> = l.iter().filter(|x| x["sid"] != s["sid"]).map(|x| &x["name"]).collect();
    if text.is_empty() {
        return Ok(json!({"session": s["name"], "state": s["state"], "detail": s["detail"], "asked": s["asked"], "previous_answer": s["before"], "other_sessions": others, "note": "chưa trả lời câu mới nhất"}));
    }
    if aloud {
        if let Some(t) = TELL.get() {
            (t.aloud)(text);
            return Ok(json!({"note": "điện thoại sẽ tự đọc to toàn bộ sau khi bạn nói xong; đừng đọc lại, chỉ nói ngắn 'được'"}));
        }
    }
    Ok(json!({"session": s["name"], "state": s["state"], "detail": s["detail"], "asked": s["asked"], "other_sessions": others, "summary": s["say"], "text": text.chars().take(2500).collect::<String>()}))
}

pub fn op(op: &str, name: &str, text: &str) -> Result<Value, String> {
    let s = find(&all()?, name)?;
    if s["term"] == true {
        let name = s["name"].as_str().unwrap_or("");
        if op != "send" {
            return Err(format!("phiên {name} người dùng tự mở trong terminal: từ đây xem, đọc và gửi lời nhắn (self.claude.send) được; dừng, đóng thì làm trên máy tính. Chuyển chỗ cửa sổ của nó: self.pc.window với window={name}"));
        }
        if s["state"] == "wait" {
            return Err(format!("phiên {name} đang hỏi người dùng, trả lời trên máy tính: {}", s["detail"].as_str().unwrap_or("")));
        }
        act::confirm(&format!("Claude · {name}"), "Gửi vào terminal", text, "", false)?;
        return request(json!({"op": "terminal_send", "sid": s["sid"], "text": text})).map(|r| json!({"result": r}));
    }
    request(json!({"op": op, "sid": s["sid"], "text": text})).map(|r| json!({"result": r}))
}

pub fn start(project: &str, name: &str, text: &str, resume: bool, from: &str) -> Result<Value, String> {
    let p = if project.is_empty() { own::text("claude_project") } else { project.into() };
    let m = own::text("claude_model");
    let mut v = json!({"op": if resume { "resume" } else { "start" }, "project": p, "text": text});
    // (which one is said by the user, not guessed: the newest was the wrong one)
    if resume && !from.is_empty() {
        v["from"] = find(&all()?, from)?["sid"].clone();
    }
    if !name.is_empty() {
        v["name"] = json!(name);
    }
    if !m.is_empty() {
        v["model"] = json!(m);
    }
    act::note("Claude", &format!("mở phiên {p}: {text}"), "giọng nói", None, None);
    request(v).map(|r| json!({"result": r, "note": "Claude làm ở nền; xong sẽ tự báo. Đừng chờ, đừng đoán kết quả."}))
}

pub fn stop() -> Result<String, String> {
    request(json!({"op": "stop"}))
}

/// one question of Claude's, to the screen and back to it
fn question(a: Value) {
    // (told twice: in the list and by itself)
    static BUSY: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let id = a["id"].as_str().unwrap_or("").to_string();
    {
        let mut b = BUSY.lock().unwrap();
        if b.contains(&id) {
            return;
        }
        b.push(id.clone());
    }
    if let Some(r) = answer(a) {
        write(&r);
    }
    BUSY.lock().unwrap().retain(|x| *x != id);
}

/// what goes back; None: it is no longer asked
fn answer(a: Value) -> Option<Value> {
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    let key = s("id");
    if let Some(sid) = a["sid"].as_str() {
        *CUR.lock().unwrap() = sid.into();
    }
    let place = format!("Claude · {}", s("name"));
    let base = Ask { place: place.clone(), title: s("title"), later: true, key: key.clone(), ..Default::default() };
    let mut r = json!({"op": "answer", "sid": a["sid"], "ask": key, "allow": false});
    if let Some(qs) = a["questions"].as_array().filter(|q| !q.is_empty()) {
        let mut ans = serde_json::Map::new();
        for q in qs {
            let text = q["q"].as_str().unwrap_or("").to_string();
            let opts: Vec<(String, String)> = q["options"].as_array().into_iter().flatten().map(|o| (o["label"].as_str().unwrap_or("").to_string(), o["note"].as_str().unwrap_or("").to_string())).collect();
            let got = match act::ask(Ask { text: text.clone(), many: q["many"].as_bool() == Some(true), opts: opts.clone(), ..base.clone() }, None) {
                Answer::Opts(n) => n.iter().map(|i| opts[*i].0.clone()).collect::<Vec<_>>().join(", "),
                Answer::Other(t) => t,
                Answer::Gone => return None,
                _ => {
                    r["message"] = json!("Người dùng không muốn trả lời câu này.");
                    return Some(r);
                }
            };
            ans.insert(text, json!(got));
        }
        r["allow"] = json!(true);
        r["answers"] = Value::Object(ans);
        return Some(r);
    }
    let tool = s("tool");
    let text = s("text");
    let (l, why) = if tool == "Bash" { act::judge(&text, Rules::Computer) } else { (Level::Change, "") };
    let edits = matches!(tool.as_str(), "Edit" | "Write" | "MultiEdit" | "NotebookEdit");
    // what cannot be seen on the screen cannot be allowed there
    let hidden = l == Level::Never;
    let ans = if hidden { Answer::No } else { act::ask(Ask { text: text.clone(), note: why.into(), hold: l >= Level::Danger, all: if edits { "Cho sửa file cả phiên này".into() } else { String::new() }, ..base }, None) };
    let how = match ans {
        Answer::Yes(_) => {
            r["allow"] = json!(true);
            "chạm"
        }
        Answer::All => {
            r["allow"] = json!(true);
            r["all"] = json!(true);
            "chạm (cả phiên)"
        }
        Answer::Gone => return None,
        _ => {
            r["message"] = json!(if hidden { format!("Bị chặn: {why}.") } else { "Người dùng từ chối trên điện thoại.".into() });
            "từ chối"
        }
    };
    act::note(&place, &format!("{}: {}", s("title"), text.chars().take(400).collect::<String>()), how, None, None);
    Some(r)
}

fn event(v: Value) {
    let tell = |s: String| {
        if let Some(t) = TELL.get() {
            (t.note)(&s);
        }
    };
    let ask = |a: Value| {
        let _ = std::thread::Builder::new().name("question".into()).spawn(move || question(a));
    };
    match v["ev"].as_str() {
        Some("re") => {
            if let Some(tx) = v["n"].as_u64().and_then(|n| WAIT.lock().unwrap().as_ref().and_then(|w| w.get(&n).cloned())) {
                let _ = tx.send(v);
            }
        }
        Some("sessions") => {
            let l = v["list"].as_array().cloned().unwrap_or_default();
            let open: Vec<String> = l.iter().flat_map(|s| s["asks"].as_array().into_iter().flatten()).filter_map(|a| a.as_str().map(String::from)).collect();
            // asked while this end was away
            for a in l.iter().map(|s| s["ask"].clone()).filter(|a| a.is_object()) {
                ask(a);
            }
            *LIST.lock().unwrap() = l;
            act::withdraw(|k| open.iter().any(|o| o == k));
        }
        Some("ask") => {
            if !LIT.load(Ordering::Relaxed) {
                tell(format!("Claude · {} cần bạn trả lời", v["name"].as_str().unwrap_or("")));
            }
            ask(v);
        }
        Some("done") => {
            let (name, say) = (v["name"].as_str().unwrap_or("Claude"), v["say"].as_str().unwrap_or(""));
            let mode = own::text("read_claude");
            let loud = mode == "auto" && LIT.load(Ordering::Relaxed) && !own::quiet() && !say.is_empty();
            match TELL.get() {
                Some(t) if loud => (t.aloud)(format!("Claude, {name}. {say}")),
                _ if mode != "off" => tell(format!("Claude · {name} đã xong. {say}")),
                _ => {}
            }
        }
        _ => {}
    }
}

/// The screen came on: is the line still alive, was something put aside?
pub fn lit() {
    if !RUNS.load(Ordering::Relaxed) {
        return;
    }
    let _ = std::thread::Builder::new().name("lit".into()).spawn(|| {
        // (a dead one ends there, and `follow` opens another)
        PC.look();
        kick();
        act::reshow();
    });
}

/// the thread with the line
fn follow() {
    // (cut by a change from Wi-Fi to mobile, mostly: soon again, then rarer)
    let mut pause = 1;
    loop {
        *KICK.0.lock().unwrap() = false;
        if let Ok((input, mut o)) = PC.exec("claude") {
            let (mut input, mut buf) = (Some(input), Vec::new());
            loop {
                let idle = ASKED.lock().unwrap().map_or(LINGER, |t| t.elapsed());
                let wait = if !LIST.lock().unwrap().is_empty() { Duration::from_secs(24 * 3600) } else { LINGER.saturating_sub(idle) + Duration::from_secs(1) };
                match o.next(wait) {
                    Next::Data(b) => buf.extend(b),
                    Next::Nothing if LIST.lock().unwrap().is_empty() && ASKED.lock().unwrap().is_none_or(|t| t.elapsed() >= LINGER) => break,
                    Next::Nothing => {}
                    Next::Over(_) => break,
                }
                while let Some(n) = buf.iter().position(|b| *b == b'\n') {
                    let l: Vec<u8> = buf.drain(..=n).collect();
                    // the first line says that the other end is there
                    if let Some(i) = input.take() {
                        *OUT.lock().unwrap() = Some(i);
                        pause = 1;
                    }
                    if let Ok(v) = serde_json::from_slice(&l) {
                        event(v);
                    }
                }
            }
        }
        *OUT.lock().unwrap() = None;
        let sessions = std::mem::take(&mut *LIST.lock().unwrap());
        act::withdraw(|_| false);
        // nothing to follow: until somebody asks again
        if sessions.is_empty() && ASKED.lock().unwrap().is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
            RUNS.store(false, Ordering::Release);
            return;
        }
        if !sessions.is_empty() {
            *ASKED.lock().unwrap() = Some(Instant::now());
        }
        // the computer is off or far: rarely, and never while the screen is dark
        let mut g = KICK.0.lock().unwrap();
        let end = Instant::now() + Duration::from_secs(pause);
        while !*g && (Instant::now() < end || !LIT.load(Ordering::Relaxed)) {
            let t = if LIT.load(Ordering::Relaxed) { end.saturating_duration_since(Instant::now()).max(Duration::from_millis(50)) } else { Duration::from_secs(3600) };
            g = KICK.1.wait_timeout(g, t).unwrap().0;
        }
        pause = (pause * 2).min(300);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::act::tests::{touch, wait_open};
    use crate::conf;

    #[test]
    fn questions() {
        let dir = std::env::temp_dir().join(format!("deskbot-claude-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        let go = |a: Value| std::thread::spawn(move || answer(a));
        // a dangerous command is held, a harmless one touched
        let t = go(json!({"id": "a1", "sid": "s", "name": "x", "title": "Chạy lệnh", "tool": "Bash", "text": "rm -r b"}));
        let (id, a) = wait_open();
        assert!(a.hold && a.later && a.place == "Claude · x");
        touch(json!({"id": id, "r": "yes"}));
        touch(json!({"id": id, "r": "yes", "held": true}));
        assert_eq!(t.join().unwrap().unwrap()["allow"], true);
        // for the whole session
        let t = go(json!({"id": "a2", "sid": "s", "name": "x", "title": "Sửa file", "tool": "Edit", "text": "a.rs"}));
        let (id, _) = wait_open();
        touch(json!({"id": id, "r": "all"}));
        assert_eq!(t.join().unwrap().unwrap()["all"], true);
        // hidden signs: no, without asking
        assert_eq!(answer(json!({"id": "a3", "tool": "Bash", "text": "ls\u{202e}"})).unwrap()["allow"], false);
        // two questions with answers to choose from
        let t = go(json!({"id": "a4", "sid": "s", "name": "x", "questions": [{"q": "màu?", "options": [{"label": "đỏ"}, {"label": "xanh"}]}, {"q": "to?", "many": true, "options": [{"label": "a"}, {"label": "b"}]}]}));
        let (id, _) = wait_open();
        touch(json!({"id": id, "r": "opts", "n": [1]}));
        let id = (0..400).find_map(|_| Some(wait_open()).filter(|x| x.1.text == "to?").or_else(|| { std::thread::sleep(Duration::from_millis(5)); None })).unwrap().0;
        touch(json!({"id": id, "r": "other", "text": "vừa"}));
        let r = t.join().unwrap().unwrap();
        assert!(r["answers"]["màu?"] == "xanh" && r["answers"]["to?"] == "vừa", "{r}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
