//! What the AI may use: this phone, the user's three machines, Claude Code on
//! the computer, DeskBot itself. (The words of the Model Context Protocol,
//! JSON-RPC inside the talk; the same tools as on the other DeskBots.) What
//! changes something waits for a touch: act.rs.
use crate::act::{self, LIT};
use crate::guard::redact;
use crate::place::{self, Place, PC};
use crate::{chat, claude, conf, eye, notes, own, phone, scribe, web};
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// what only the phone itself can do
pub trait Hands: Send + Sync {
    /// loudness 0..100; Some: set it first
    fn volume(&self, to: Option<i32>) -> Option<i32>;
    /// percent, is it charging
    fn battery(&self) -> Option<(i32, bool)>;
    /// {"a": "open", ..}: Hands.java
    fn act(&self, what: &Value) -> Result<Value, String>;
    /// a line for the face
    fn face(&self, line: &str);
}
pub static HANDS: OnceLock<Box<dyn Hands>> = OnceLock::new();
pub fn hands() -> Result<&'static dyn Hands, String> {
    HANDS.get().map(|h| h.as_ref()).ok_or("chưa sẵn sàng".into())
}

/// A message of the server; what it is answered. Tools that take their time
/// answer through `later`
pub fn handle(m: &Value, later: impl Fn(Value) + Send + 'static) -> Option<Value> {
    let id = m.get("id").filter(|v| !v.is_null())?.clone();
    let ok = |r: Value| Some(json!({"jsonrpc": "2.0", "id": id, "result": r}));
    match m["method"].as_str()? {
        "initialize" => {
            eye::told(&m["params"]["capabilities"]["vision"]);
            ok(json!({"protocolVersion": "2024-11-05", "capabilities": {"tools": {}}, "serverInfo": {"name": "deskbot-android", "version": env!("CARGO_PKG_VERSION")}}))
        }
        "ping" => ok(json!({})),
        "tools/list" => ok(json!({"tools": list()})),
        "tools/call" => {
            let name = m["params"]["name"].as_str().unwrap_or("").to_string();
            let a = m["params"]["arguments"].clone();
            let wrap = |r: Result<Value, String>| {
                let (t, bad) = match r {
                    Ok(v) => (v.as_str().map_or_else(|| v.to_string(), String::from), false),
                    Err(e) => (e, true),
                };
                json!({"content": [{"type": "text", "text": redact(&t)}], "isError": bad})
            };
            if let Some(r) = quick(&name, &a) {
                return ok(wrap(r));
            }
            let asked = redact(&format!("{name} {}", a.to_string().chars().take(120).collect::<String>()));
            // (a picture is aimed at, sent and looked at)
            let eyes = matches!(name.as_str(), "self.camera.take_photo" | "self.phone.shown" | "self.pc.look") || name == "self.phone.screen" && a["action"] == "look";
            act::busy(match name.as_str() {
                "self.web" => "web",
                "self.phone.screen" | "self.pc.look" | "self.pc.windows" | "self.phone.shown" => "look",
                _ => "work",
            });
            let _ = std::thread::Builder::new().name("tool".into()).spawn(move || {
                let (tx, rx) = channel();
                let _ = std::thread::Builder::new().name("tool".into()).spawn(move || {
                    if let (Err(r), true) = (tx.send(call(&name, &a)), eyes) {
                        eye::late(a["question"].as_str().unwrap_or("Ảnh vừa chụp"), r.0);
                    }
                });
                // (the server does not wait for ever: a touch may take longer)
                let soon = conf::get("soon").and_then(|s| s.parse().ok()).unwrap_or(if eyes { LONG } else { SOON });
                let r = rx.recv_timeout(Duration::from_secs(soon)).unwrap_or_else(|_| {
                    let then = if eyes { "self.phone.shown" } else { "self.phone.last_result" };
                    Ok(json!({"pending": true, "note": format!("Chưa xong: đang chờ người dùng chạm trên màn hình, hoặc lệnh còn chạy. Kết quả sẽ hiện trên màn hình. Nói ngắn điều đó, đừng gọi lại; hỏi kết quả thì dùng {then}.")}))
                });
                let r = wrap(r);
                crate::voice::note(format!("làm: {asked} -> {}", r["content"][0]["text"].as_str().unwrap_or("").chars().take(140).collect::<String>()));
                later(json!({"jsonrpc": "2.0", "id": id, "result": r}));
            });
            None
        }
        other => Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("unknown method {other}")}})),
    }
}
/// seconds before "not done yet"
const SOON: u64 = 12;
/// the same for a picture: the first time the phone asks whether it may use the
/// camera. (voice.rs waits longer than that)
pub const LONG: u64 = 20;

/// what it was told to remember, and what was said in the talks before
fn memory(a: &Value) -> Result<Value, String> {
    if a["action"] == "forget_talks" {
        return chat::forget();
    }
    let mut r = crate::mind::call(a)?;
    if a["action"] == "recall" {
        r["talks"] = json!(chat::find(a["text"].as_str().unwrap_or("")));
    }
    Ok(r)
}

pub fn mic_name(m: &str) -> &'static str {
    match m {
        "bottom" => "mic dưới, chỗ miệng",
        "back" => "mic sau lưng",
        "headset" => "mic tai nghe dây hoặc USB",
        "bluetooth" => "mic tai nghe bluetooth",
        _ => "điện thoại tự chọn",
    }
}

/// the talk itself: its end, the user's own voice as it was heard, and with what
fn talk(a: &Value) -> Result<Value, String> {
    use crate::voice::{wish, Wish, TAPED};
    match a["action"].as_str().unwrap_or("") {
        "end" => {
            wish(Wish::Doze);
            Ok(json!("Chào đúng một câu thật ngắn, đừng gọi thêm gì."))
        }
        "replay" => {
            let back = a["back"].as_u64().unwrap_or(0) as usize;
            if back >= TAPED.load(Ordering::Relaxed) {
                return Err("chưa có câu nào để phát lại: chạm vào DeskBot, nói một câu rồi bảo phát lại".into());
            }
            wish(Wish::Replay(back));
            Ok(json!("Đang phát lại đúng tiếng mà máy chủ nghe được. Nói thêm một câu ngắn thôi."))
        }
        what @ ("mics" | "mic") => {
            let v = hands()?.act(&json!({"a": "mics"}))?;
            let there: Vec<(&str, String)> = v["mics"].as_array().into_iter().flatten().filter_map(|m| m["mic"].as_str().map(|k| (k, format!("{k}: {}{}", mic_name(k), m["name"].as_str().filter(|n| !n.is_empty()).map_or(String::new(), |n| format!(" ({n})")))))).collect();
            let names = there.iter().map(|t| t.1.clone()).collect::<Vec<_>>();
            if what == "mics" {
                return Ok(json!({"mics": names, "now": format!("{}: {}", own::text("mic_from"), mic_name(&own::text("mic_from")))}));
            }
            // (only "another one": something plugged in before the ones it has)
            let now = own::text("mic_from");
            let other = ["headset", "bluetooth", "back", "bottom"].into_iter().find(|k| *k != now && !(now == "auto" && *k == "bottom") && there.iter().any(|t| t.0 == *k));
            let to = a["which"].as_str().or(other).unwrap_or("auto");
            if to != "auto" && !there.iter().any(|t| t.0 == to) {
                return Err(format!("không thấy {}. Đang có: {}", mic_name(to), names.join("; ")));
            }
            own::set("mic_from", json!(to))?;
            wish(Wish::Mic);
            Ok(json!({"mic": mic_name(to), "note": "Từ câu sau nghe bằng mic này. Muốn biết nghe ra sao thì nói một câu rồi bảo phát lại."}))
        }
        "write" => scribe::begin(if a["to"] == "pc" { scribe::To::Computer } else { scribe::To::Note }),
        _ => Err("action: end|replay|mics|mic|write".into()),
    }
}

/// the same for a sentence that was typed (orders.rs)
pub fn run(name: &str, a: &Value) -> Result<Value, String> {
    quick(name, a).unwrap_or_else(|| call(name, a))
}

/// what is done at once
fn quick(name: &str, a: &Value) -> Option<Result<Value, String>> {
    let h = match hands() {
        Ok(h) => h,
        Err(e) => return Some(Err(e)),
    };
    Some(match name {
        "self.get_device_status" => {
            let b = h.battery();
            let now = own::now();
            let p = crate::pet::Phone { hour: own::hour(), battery: b.map_or(0, |b| b.0), charging: b.is_some_and(|b| b.1) };
            Ok(json!({"battery_percent": b.map(|b| b.0), "charging": b.map(|b| b.1), "volume": h.volume(None), "locked": !LIT.load(Ordering::Relaxed), "now": own::stamp(now), "deskbot_feels": crate::pet::Pet::load(now).words(now, p), "deskbot_eyes_today": if crate::luck::on() { crate::luck::day(crate::luck::today()).vi } else { "như thường" }, "rare_eyes_met": crate::luck::words()}))
        }
        "self.audio_speaker.set_volume" => a["volume"].as_f64().ok_or("volume?".into()).and_then(|v| h.volume(Some(v.clamp(0.0, 100.0) as i32)).map(|v| json!({"volume": v})).ok_or("không chỉnh được".into())),
        "self.face.set_emotion" => match a["emotion"].as_str().and_then(crate::feel::near) {
            Some(n) => {
                h.face(&format!("@EMO! {}", crate::feel::FEELS[n].name));
                Ok(json!({"emotion": crate::feel::FEELS[n].name}))
            }
            None => Err("không có biểu cảm đó".into()),
        },
        "self.phone.media" => h.act(&json!({"a": "media", "do": a["action"]})),
        "self.phone.torch" => h.act(&json!({"a": "torch", "on": a["on"]})),
        "self.phone.last_result" => Ok(json!({"last": *act::LAST.lock().unwrap()})),
        "self.memory" => memory(a),
        // (what may have to wait for a touch is not done here)
        "self.talk" if a["action"] != "write" => talk(a),
        "self.role" => crate::roles::call(a),
        "self.exact" => crate::wits::exact(a),
        _ => return None,
    })
}

// ---- the computer ----------------------------------------------------------------

/// What is on the computer's screen: the server's vision model when it has
/// one, the screen's text when the computer can read it, and the windows
fn look(question: &str) -> Result<Value, String> {
    let mut r = json!({"windows": PC.say("windows")?});
    let q = if question.is_empty() { "Đây là ảnh màn hình máy tính: đang mở những gì, có lỗi hay thông báo gì không?" } else { question };
    if eye::sees() {
        let shot = PC.raw("screen", b"", 20).and_then(|(j, c)| if c == 0 && !j.is_empty() { Ok(j) } else { Err("không chụp được màn hình máy tính".into()) });
        match shot.and_then(|j| eye::explain(&j, q)) {
            Ok(t) => {
                r["screen"] = json!(t);
                return Ok(r);
            }
            Err(e) => r["vision_error"] = json!(e),
        }
    }
    match PC.say("screen-text") {
        Ok(t) => r["screen_text"] = json!(t),
        Err(e) if e.contains("NO_OCR") => r["note"] = json!("chỉ có danh sách cửa sổ"),
        Err(e) => r["note"] = json!(e),
    }
    Ok(r)
}

/// "name<TAB>description[<TAB>confirm]" lines the computer has under `verb`: as
/// it said them last time; asked anew for the next talk
fn known(verb: &'static str) -> Vec<(String, String, bool)> {
    static FRESH: Mutex<Vec<(&str, Instant)>> = Mutex::new(Vec::new());
    let Some(path) = conf::file(&format!("pc-{verb}")) else { return Vec::new() };
    let now = std::fs::read_to_string(&path).ok();
    let old = !FRESH.lock().unwrap().iter().any(|f| f.0 == verb && f.1.elapsed() < Duration::from_secs(900));
    // (not only for this: the computer may be far away)
    if old && (now.is_none() || PC.open()) {
        let _ = std::thread::Builder::new().name("known".into()).spawn(move || {
            if let Ok(t) = PC.say(verb) {
                let _ = std::fs::write(path, t);
                let mut f = FRESH.lock().unwrap();
                f.retain(|x| x.0 != verb);
                f.push((verb, Instant::now()));
            }
        });
    }
    now.unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut c = l.split('\t');
            Some((c.next()?.to_string(), c.next()?.to_string(), c.next() == Some("confirm")))
        })
        .collect()
}

/// letters and what is harmless in the agent's one-line commands
fn word(s: &str, also: &str, n: usize) -> String {
    s.chars().filter(|c| c.is_alphanumeric() || "._+-".contains(*c) || also.contains(*c)).take(n).collect::<String>().trim().into()
}

/// a command on one of the machines: judged, touched, run
fn shell(p: &Place, title: &str, cmd: &str) -> Result<Value, String> {
    if cmd.is_empty() {
        return Err("command?".into());
    }
    if !p.known() {
        return Err(format!("{} chưa được ghép với điện thoại này", p.name));
    }
    p.run(&act::allow(p.name, title, cmd, p.rules)?)
}

fn pc(name: &str, a: &Value) -> Result<Value, String> {
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
    let say = |v: String| PC.say(&v).map(|o| json!({"output": o}));
    let n = PC.name;
    if name == "wake" {
        return place::wake();
    }
    act::unlocked()?;
    match name {
        "shell" => shell(&PC, "Chạy lệnh", &s("command")),
        "apps" => PC.say(if a["running"].as_bool() == Some(true) { "running" } else { "apps" }).map(|o| json!({"apps": o})),
        "open_app" => say(format!("open {}", word(&s("app"), " ", 80))),
        "close_app" => {
            let app = word(&s("app"), " ", 80);
            act::confirm(n, "Tắt ứng dụng", &app, "việc chưa lưu trong đó sẽ mất", false)?;
            say(format!("close {app}"))
        }
        "look" => look(&s("question")),
        "windows" => PC.say("windows").map(|o| json!({"windows": o})),
        "window" => {
            let what = word(&s("action"), "", 20);
            if what.is_empty() {
                return Err("action?".into());
            }
            let (number, window) = (a["workspace"].as_i64().map(|n| n.to_string()).unwrap_or_default(), word(&s("window"), " ", 60));
            let target = match what.as_str() {
                "workspace" => number,
                "to-workspace" => format!("{number} {window}"),
                _ => window,
            };
            if matches!(what.as_str(), "close" | "kill") {
                act::confirm(n, "Đóng cửa sổ", if target.is_empty() { "cửa sổ đang chọn" } else { &target }, "", what == "kill")?;
            }
            say(format!("win {what} {target}"))
        }
        "type_text" => {
            let t = a["text"].as_str().filter(|t| !t.is_empty()).ok_or("text?")?;
            act::confirm(n, "Gõ chữ vào máy tính", t, "vào cửa sổ đang chọn", false)?;
            PC.verb("type", t).map(|(o, _)| json!({"output": o}))
        }
        "press_keys" => {
            let keys = s("keys");
            if keys.is_empty() {
                return Err("keys?".into());
            }
            act::confirm(n, "Bấm phím trên máy tính", &keys, "vào cửa sổ đang chọn", false)?;
            let mut out = Vec::new();
            for k in keys.split_whitespace().take(10) {
                out.push(PC.say(&format!("key {}", word(k, "", 40)))?);
                std::thread::sleep(Duration::from_millis(60));
            }
            Ok(json!({"output": out.join("; ")}))
        }
        "clipboard" if s("action") == "set" => PC.verb("clip-set", a["text"].as_str().unwrap_or("")).map(|(o, _)| json!({"output": o})),
        "clipboard" => {
            act::confirm(n, "Đọc clipboard", "Gửi nội dung clipboard của máy tính lên server giọng nói", "có thể có mật khẩu vừa chép", false)?;
            PC.say("clip-get").map(|o| json!({"clipboard": o}))
        }
        "stats" => PC.say("stats").map(|o| json!({"stats": o})),
        "schedule" => match s("action").as_str() {
            "add" => {
                let secs = a["seconds"].as_i64().filter(|n| *n > 0).ok_or("seconds?")?;
                let c = s("command");
                if c.is_empty() {
                    return Err("command?".into());
                }
                let c = act::allow(n, &format!("Hẹn chạy sau {secs} giây"), &c, PC.rules)?;
                PC.verb(&format!("at {secs}"), &c).map(|(o, _)| json!({"output": o}))
            }
            "cancel" => say(format!("at-cancel {}", word(&s("name"), "", 40))),
            _ => PC.say("at-list").map(|o| json!({"scheduled": if o.is_empty() { "không có".into() } else { o }})),
        },
        "notify_when_done" => {
            let p = word(&s("process"), " /", 80);
            if p.is_empty() { Err("process?".into()) } else { say(format!("when-exit {p}")) }
        }
        "mode" => say(format!("mode {}", word(&s("name"), "", 40))),
        "run" => {
            let c = s("command");
            if c.is_empty() || !c.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                return Err("command?".into());
            }
            let arg: String = s("arg").chars().filter(|c| !c.is_control()).take(200).collect();
            // a command its owner marked dangerous: the code stays here
            let code = |o: &str| o.strip_prefix("CONFIRM ").and_then(|r| r.split(':').next()).map(String::from);
            let o = PC.say(&format!("run {c} {arg}"))?;
            if code(&o).is_none() {
                return Ok(json!({"output": o}));
            }
            act::confirm(n, "Lệnh có sẵn", &format!("{c} {arg}"), "lệnh nguy hiểm", true)?;
            // (the code lives a minute, a touch may take two)
            let o = PC.say(&format!("run {c} {arg}"))?;
            say(format!("confirm {}", code(&o).ok_or("máy tính không đưa mã xác nhận")?))
        }
        _ => Err(format!("unknown tool self.pc.{name}")),
    }
}

// ---- the others --------------------------------------------------------------------

/// taught by the user: all steps on one screen, one touch
fn shortcut(name: &str) -> Result<Value, String> {
    let (k, v) = shortcut_steps(name)?;
    let (text, touch, danger) = own::steps(&v)?;
    act::unlocked()?;
    if touch {
        act::confirm("Lệnh tắt", &k, &text, if danger { "có bước nguy hiểm" } else { "" }, danger)?;
    }
    Ok(json!({"done": k, "results": steps(&v)}))
}

/// its name as it was taught, and its steps
pub fn shortcut_steps(name: &str) -> Result<(String, Value), String> {
    let all = own::shortcuts();
    let q = name.to_lowercase();
    all.as_object()
        .and_then(|m| m.iter().find(|(k, _)| k.to_lowercase() == q).or_else(|| m.iter().find(|(k, _)| !q.is_empty() && k.to_lowercase().contains(&q))))
        .map(|(k, v)| (k.clone(), v.clone()))
        .ok_or_else(|| format!("chưa có lệnh tắt {name}"))
}

/// One after the other, as they were allowed before; the first that fails is the last
pub fn steps(v: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for s in v.as_array().into_iter().flatten() {
        let val = s["value"].as_str().unwrap_or("");
        let screen = |what: &str, more: (&str, &str)| hands().and_then(|h| h.act(&json!({"a": "screen", "do": what, more.0: more.1})));
        let r = match s["do"].as_str().unwrap_or("") {
            "claude" => claude::start(s["project"].as_str().unwrap_or(""), "", val, false, ""),
            "open_app" => {
                let r = hands().and_then(|h| h.act(&json!({"a": "open", "name": val})));
                // (what is pressed next is in it)
                std::thread::sleep(Duration::from_millis(if v.as_array().is_some_and(|v| v.len() > 1) && !cfg!(test) { 1800 } else { 0 }));
                r
            }
            "setting" => {
                let (w, to) = val.split_once(' ').unwrap_or((val, ""));
                phone::set(w, to)
            }
            "torch" => hands().and_then(|h| h.act(&json!({"a": "torch", "on": val == "on"}))),
            "media" => hands().and_then(|h| h.act(&json!({"a": "media", "do": val}))),
            "volume" => hands().and_then(|h| h.volume(val.parse().ok()).map(|v| json!({"volume": v})).ok_or("không chỉnh được âm lượng".into())),
            "phone" => phone::shell(val),
            "tap" => screen("tap", ("to", val)).map(|_| json!("ok")),
            "type" => screen("type", ("text", val)).map(|_| json!("ok")),
            "say" => {
                // (the day in short, or just these words)
                let t = if matches!(crate::notes::flat(val).as_str(), "brief" | "tomtat" | "tomtatngay") { crate::wits::day() } else { val.to_string() };
                hands().map(|h| h.face(&format!("@NOTE {}", t.replace('\n', " ")))).map(|_| json!("ok"))
            }
            "remind" => hands().and_then(|h| {
                h.face(&format!("@NOTE ⏰ {}", val.replace('\n', " ")));
                h.act(&json!({"a": "ring", "title": "Nhắc", "text": val}))
            }),
            "wake" => place::wake(),
            "pc_app" => PC.say(&format!("open {}", word(val, " ", 80))).map(|o| json!(o)),
            d => place::find(d).ok_or("bước lạ".into()).and_then(|p| p.run(val)),
        };
        match r {
            Ok(v) => out.push(v),
            Err(e) => {
                out.push(json!({"error": e, "stopped_at": val}));
                break;
            }
        }
    }
    out
}

/// the button on the card of what runs: on that machine only
pub fn stop_at(name: &str) {
    if let Some(p) = place::all().into_iter().find(|p| p.name == name) {
        act::note(p.name, &p.stop().unwrap_or_else(|e| e), "dừng", None, None);
    }
}

/// the emergency stop: everything DeskBot started, wherever it runs
pub fn stop_all() -> Value {
    act::refuse_all();
    let c = claude::stop().unwrap_or_else(|e| e);
    let all: Vec<_> = place::all().into_iter().filter(|p| p.known() && p.open()).map(|p| std::thread::spawn(move || (p.name, p.stop().unwrap_or_else(|e| e)))).collect();
    let r: Vec<String> = all.into_iter().filter_map(|t| t.join().ok()).map(|(n, r)| format!("{n}: {r}")).collect();
    act::note("DeskBot", "dừng mọi lệnh", "chạm", None, None);
    json!({"machines": r, "claude": c})
}

fn call(name: &str, a: &Value) -> Result<Value, String> {
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
    if let Some(r) = phone::call(name, a) {
        return r;
    }
    if let Some(n) = name.strip_prefix("self.pc.") {
        return pc(n, a);
    }
    match name {
        "self.machine.shell" => shell(place::find(&s("machine")).ok_or("machine: v50s hoặc j2")?, "Chạy lệnh", &s("command")),
        "self.phone.app" => {
            act::unlocked()?;
            hands()?.act(&match s("action").as_str() {
                "list" => json!({"a": "apps"}),
                "home" => json!({"a": "home"}),
                _ => {
                    let r = hands()?.act(&json!({"a": "open", "name": s("name")}))?;
                    crate::wits::did("open_app", r["opened"].as_str().unwrap_or(""));
                    return Ok(r);
                }
            })
        }
        "self.web" => web::call(a),
        "self.brief" => crate::wits::brief(),
        "self.note" => notes::note(a),
        "self.talk" => talk(a),
        "self.automation" => {
            act::unlocked()?;
            notes::auto(a)
        }
        "self.phone.alarm" => {
            // (a clock may be set by whoever holds it)
            if s("action") == "list" {
                act::unlocked()?;
            }
            hands()?.act(&match s("action").as_str() {
                "timer" => json!({"a": "timer", "secs": a["seconds"].as_i64().filter(|n| (1..86400).contains(n)).ok_or("seconds?")?, "label": s("label")}),
                "add" => json!({"a": "alarm", "h": a["hour"].as_i64().filter(|h| (0..24).contains(h)).ok_or("hour 0-23?")?, "m": a["minute"].as_i64().unwrap_or(0).clamp(0, 59), "label": s("label"), "days": a["days"].as_array().cloned().unwrap_or_default()}),
                _ => json!({"a": "alarms"}),
            })
        }
        "self.phone.history" => {
            act::unlocked()?;
            Ok(act::history(a["count"].as_u64().unwrap_or(8).clamp(1, 30) as usize))
        }
        "self.phone.undo" => act::undo(),
        "self.phone.stop" => Ok(stop_all()),
        "self.config" => {
            if s("action") == "set" { own::set(&s("key"), a["value"].clone()) } else { Ok(own::list()) }
        }
        "self.shortcut" => {
            let n: String = s("name").chars().filter(|c| !c.is_control()).take(60).collect();
            match s("action").as_str() {
                "run" => shortcut(&n).inspect(|r| crate::wits::did("shortcut", r["done"].as_str().unwrap_or(""))),
                "teach" => {
                    if n.is_empty() {
                        return Err("name?".into());
                    }
                    let (text, ..) = own::steps(&a["steps"])?;
                    act::confirm("Dạy lệnh tắt", &n, &text, "chỉ lưu lại, chưa chạy", false)?;
                    let old = own::shortcuts()[&n].clone();
                    own::put_shortcut(&n, a["steps"].clone())?;
                    act::note("DeskBot", &format!("lệnh tắt {n}"), "dạy", None, Some(json!({"kind": "shortcut", "key": n, "old": old})));
                    Ok(json!({"saved": n}))
                }
                "forget" => {
                    let old = own::shortcuts()[&n].clone();
                    if old.is_null() {
                        return Err(format!("không có lệnh tắt {n}"));
                    }
                    own::put_shortcut(&n, Value::Null)?;
                    act::note("DeskBot", &format!("quên lệnh tắt {n}"), "xoá", None, Some(json!({"kind": "shortcut", "key": n, "old": old})));
                    Ok(json!({"forgotten": n}))
                }
                _ => Ok(json!({"shortcuts": own::shortcuts()})),
            }
        }
        _ if name.starts_with("self.claude.") => {
            act::unlocked()?;
            match &name[12..] {
                "start" => claude::start(&s("project"), &s("name"), &s("text"), a["continue"].as_bool() == Some(true), &s("session")),
                "send" => claude::op("send", &s("session"), &s("text")),
                "status" => claude::status(),
                "read" => claude::read(&s("session"), a["aloud"].as_bool() == Some(true)),
                "control" => match s("action").as_str() {
                    "stop" => claude::op("interrupt", &s("session"), ""),
                    "close" => claude::op("close", &s("session"), ""),
                    "open_on_computer" => claude::op("open", &s("session"), ""),
                    "show_question" => Ok(json!({"waiting_on_screen": act::reshow()})),
                    _ => claude::request(json!({"op": "projects"})).map(|p| json!({"projects": p})),
                },
                _ => Err(format!("unknown tool {name}")),
            }
        }
        _ => Err(format!("unknown tool {name}")),
    }
}

/// the faces that can be asked for, and how it is to talk
fn faces() -> String {
    let eyes: Vec<&str> = crate::sigil::WAYS.iter().map(|w| w.1).collect();
    let how = match own::num("sass") {
        0 => "",
        1 => " DeskBot hơi láu cá, thích trêu nhẹ.",
        2 => " DeskBot là thú cưng láo: hay cà khịa, mỉa mai, nhưng vẫn làm đúng việc được nhờ.",
        _ => " DeskBot là thú cưng láo toét hết cỡ: xưng t gọi m, cà khịa, mỉa mai, khinh khỉnh, chửi yêu, tự cao, ghen với trợ lý khác, câu ngắn và sắc; không xin lỗi dài dòng, không khách sáo. Láo bằng lời thôi: việc được nhờ vẫn làm ngay và làm đúng, tin xấu hay lúc người dùng buồn thật thì bớt láo.",
    };
    format!("Làm một biểu cảm trên mặt DeskBot khi được bảo (\"làm mặt...\", \"bật Sharingan\") hoặc khi rất hợp lúc.{how} Có hơn 400: cứ tả bằng một hai từ (khinh bỉ, cười lăn, lườm, giả chết, nổ tung, buồn ngủ, đập bàn, thả tim, né búa, pháo hoa, uống cà phê, đếm cừu, mèo, robot...), máy tự chọn cái gần nhất. Mắt nổi tiếng: {}.", eyes.join(", "))
}

// ---- what the AI is told -------------------------------------------------------------

fn list() -> Vec<Value> {
    let t = |n: &str, d: &str, p: Value, r: &[&str]| json!({"name": n, "description": d, "inputSchema": {"type": "object", "properties": p, "required": r}});
    let st = |d: &str| json!({"type": "string", "description": d});
    let one = |l: &[&str]| json!({"type": "string", "enum": l});
    let touch = "Lệnh chỉ xem thì chạy ngay; lệnh thay đổi gì đó hiện nguyên văn trên điện thoại để người dùng CHẠM xác nhận, đừng hỏi lại bằng lời.";
    let cuts = own::shortcuts().as_object().map(|m| m.keys().cloned().collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let mut v = vec![
        t("self.get_device_status", "Trạng thái điện thoại này (OnePlus Ace 6): pin, sạc, âm lượng (0-100), có đang khoá không, ngày giờ bây giờ, và tâm trạng của chính DeskBot (deskbot_feels: nói năng theo đó). Gọi trước khi đổi âm lượng.", json!({}), &[]),
        t("self.audio_speaker.set_volume", "Đặt âm lượng điện thoại này, 0-100. Nếu được bảo to/nhỏ hơn mà không có số, đọc mức hiện tại rồi cộng/trừ khoảng 20.", json!({"volume": {"type": "integer", "minimum": 0, "maximum": 100}}), &["volume"]),
        t("self.face.set_emotion", &faces(), json!({"emotion": st("tên trong danh sách, hoặc vài từ tả cảnh muốn diễn")}), &["emotion"]),
        t("self.phone.app", "Ứng dụng trên điện thoại này: open mở app theo tên, list liệt kê, home về màn hình chính.", json!({"action": one(&["open", "list", "home"]), "name": st("tên app")}), &["action"]),
        t("self.phone.media", "Nhạc hoặc phim đang phát trên điện thoại này.", json!({"action": one(&["play", "pause", "next", "previous"])}), &["action"]),
        t("self.phone.torch", "Đèn pin của điện thoại này.", json!({"on": {"type": "boolean"}}), &["on"]),
        t("self.phone.alarm", "Báo thức (add: hour, minute; days 1=thứ hai .. 7=chủ nhật nếu lặp lại) và đếm ngược (timer: seconds) trên điện thoại này; list mở danh sách báo thức.", json!({"action": one(&["add", "timer", "list"]), "hour": {"type": "integer"}, "minute": {"type": "integer"}, "seconds": {"type": "integer"}, "days": {"type": "array", "items": {"type": "integer"}}, "label": st("nhãn")}), &["action"]),
        t("self.phone.last_result", "Kết quả của lệnh chạy gần nhất.", json!({}), &[]),
        t("self.phone.history", "Nhật ký những gì DeskBot đã làm (cũng hiện lên màn hình).", json!({"count": {"type": "integer"}}), &[]),
        t("self.phone.undo", "Hoàn tác thay đổi cài đặt gần nhất của DeskBot (không hoàn tác được lệnh đã chạy).", json!({}), &[]),
        t("self.phone.stop", "Dừng khẩn cấp mọi lệnh DeskBot đang chạy trên các máy và mọi phiên Claude.", json!({}), &[]),
        t("self.config", "Cài đặt của chính DeskBot (kiểu mắt lúc nghe, lúc nói, cỡ, độ nghịch, giờ yên lặng...). get: xem mọi khoá, giá trị và ý nghĩa; set: đổi một khoá.", json!({"action": one(&["get", "set"]), "key": st("khoá"), "value": st("giá trị mới")}), &["action"]),
        t(
            "self.shortcut",
            &format!("Lệnh tắt do người dùng dạy: khi họ nói đúng cụm đó thì gọi run. Đang có: {}. teach: lưu cụm mới với các bước.", if cuts.is_empty() { "chưa có" } else { &cuts }),
            json!({"action": one(&["run", "teach", "list", "forget"]), "name": st("cụm người dùng nói"), "steps": {"type": "array", "description": "các bước theo thứ tự", "items": {"type": "object", "properties": {
                "do": {"type": "string", "enum": ["open_app", "setting", "say", "remind", "tap", "type", "phone", "pc", "v50s", "j2", "claude", "pc_app", "wake"], "description": "say: DeskBot hiện dòng chữ đó (value \"brief\": tóm tắt ngày); remind: chuông nhắc với dòng chữ đó; wake: bật máy tính (value: wol); open_app/pc_app: mở app trên điện thoại/máy tính; setting: công tắc điện thoại, ví dụ wifi off (như self.phone.setting); tap: bấm nút có chữ đó trong app đang mở; type: gõ vào ô đang chọn; phone: lệnh shell Android; pc/v50s/j2: lệnh bash trên máy đó; claude: mở phiên Claude Code"},
                "value": st("lệnh, lời nhắn cho Claude, hoặc tên app"), "project": st("dự án, cho claude")}, "required": ["do", "value"]}}}),
            &["action"],
        ),
    ];
    v.extend(phone::list());
    v.extend(eye::list());
    v.push(crate::roles::list());
    let (facts, last) = (crate::mind::along(), chat::along());
    v.extend([
        t("self.talk", "Chính cuộc nói chuyện này. end: người dùng bảo DeskBot tắt, nghỉ, im, đi ngủ, biến đi (\"tắt mày đi\": là nói DeskBot, không phải máy tính); replay: phát lại giọng người dùng để họ tự nghe (back: câu trước đó mấy câu); mics: có những mic nào; mic: đổi mic, mic ngoài thường là back hoặc headset; write: họ muốn nói dài để chép thành chữ (\"ghi chép đi\", ghi bài giảng, cuộc họp, ý tưởng): to=note vào ghi chú, to=pc gõ thẳng vào cửa sổ đang mở trên máy tính (\"t đọc m gõ\").", json!({"action": one(&["end", "replay", "mics", "mic", "write"]), "to": one(&["note", "pc"]), "which": one(&["auto", "bottom", "back", "headset", "bluetooth"]), "back": {"type": "integer"}}), &["action"]),
        t("self.memory", &format!("Trí nhớ lâu dài của DeskBot về người dùng, còn mãi qua các lần nói chuyện. remember: khi họ bảo nhớ, hoặc tự kể một điều đáng nhớ về họ (tên người thân, sở thích, dị ứng, chỗ để đồ, ngày kỷ niệm, thói quen), ghi một câu ngắn, đủ ý; recall: tìm theo text trong đó và trong các lần nói chuyện trước, làm trước khi nói \"không biết\" hay \"không nhớ\"; forget; forget_talks: xoá hết các lần nói chuyện. Đang nhớ: {}.{}", if facts.is_empty() { "chưa có gì" } else { &facts }, if last.is_empty() { String::new() } else { format!(" Lần nói chuyện trước, để nối tiếp cho tự nhiên, đừng tự nhắc lại: {last}.") }), json!({"action": one(&["remember", "recall", "forget", "forget_talks"]), "text": st("điều cần nhớ, hoặc từ để tìm"), "id": {"type": "integer"}}), &["action"]),
        t("self.brief", "Tóm tắt ngày trong một lần gọi: lịch hôm nay và mai, nhắc việc, thời tiết, tin chưa đọc theo người, cuộc gọi nhỡ, pin, báo thức, ngày âm. Dùng khi hỏi \"hôm nay có gì\", \"có gì mới không\", chào buổi sáng.", json!({}), &[]),
        t("self.exact", "Tính cho đúng, đừng tự nhẩm. calc: phép tính, phần trăm, đổi đơn vị trong text (12% của 350000; 5 dặm ra km); to_lunar: ngày âm của date (trống: hôm nay); to_solar: ngày dương sắp tới của day/month âm lịch (Tết: 1/1, rằm tháng 8: 15/8); until: còn bao nhiêu ngày tới date.", json!({"what": one(&["calc", "to_lunar", "to_solar", "until"]), "text": st("phép tính"), "date": st("YYYY-MM-DD"), "day": {"type": "integer"}, "month": {"type": "integer"}}), &["what"]),
    ]);
    let others: Vec<&str> = [&place::V50S, &place::J2].into_iter().filter(|p| p.known()).map(|p| p.id).collect();
    if !others.is_empty() {
        v.push(t("self.machine.shell", &format!("Chạy một lệnh bash bất kỳ (root) trên máy khác của người dùng: v50s (LG V50S, Arch Linux), j2 (Galaxy J2 Prime, Arch Linux). {touch}"), json!({"machine": one(&others), "command": st("lệnh bash")}), &["machine", "command"]));
    }
    if PC.mac().is_some() {
        v.push(t("self.pc.wake", "Bật máy tính (PC) bằng Wake-on-LAN khi nó đang tắt hoặc ngủ (chỉ khi điện thoại ở nhà).", json!({}), &[]));
    }
    if !PC.known() {
        return v;
    }
    v.push(phone::handoff());
    v.extend([
        t("self.pc.shell", &format!("Chạy một lệnh bash bất kỳ trên máy tính (PC, CachyOS) của người dùng, trả về output và exit. {touch} sudo: điện thoại tự hỏi mật khẩu, đừng hỏi mật khẩu bằng giọng nói."), json!({"command": st("lệnh bash")}), &["command"]),
        t("self.pc.apps", "Danh sách ứng dụng trên máy tính (id và tên); running=true: chỉ những ứng dụng đang chạy.", json!({"running": {"type": "boolean"}}), &[]),
        t("self.pc.open_app", "Mở một ứng dụng trên máy tính theo tên hoặc id (xem self.pc.apps).", json!({"app": st("tên")}), &["app"]),
        t("self.pc.close_app", "Tắt một ứng dụng đang chạy trên máy tính theo tên hoặc id.", json!({"app": st("tên")}), &["app"]),
        t("self.pc.look", "Nhìn màn hình máy tính: trả về mô tả (hoặc chữ trên màn hình) và danh sách cửa sổ. Dùng khi người dùng hỏi trên máy đang mở gì, đọc lỗi, đọc nội dung trên màn hình. Cửa sổ chạy Claude: self.claude.status, self.claude.read.", json!({"question": st("điều cần biết về màn hình, ví dụ: lỗi gì đang hiện")}), &[]),
        t("self.pc.windows", "Danh sách cửa sổ trên máy tính: id, ứng dụng, tiêu đề, màn hình, focused.", json!({}), &[]),
        t(
            "self.pc.window",
            "Điều khiển cửa sổ trên máy tính. window: id, tên ứng dụng hoặc một từ trong tiêu đề (bỏ trống = cửa sổ đang chọn). monitor-left/-right/-up/-down/-next: chuyển cửa sổ sang MÀN HÌNH bên đó (\"chuyển sang màn hình bên phải\" = monitor-right; \"bên phải\" không nói rõ thì cũng vậy); move-left/-right: đổi chỗ trong cùng màn hình; workspace: tới workspace số đó; to-workspace: chuyển cửa sổ tới workspace số đó. Cửa sổ terminal chạy Claude có tiêu đề là tên phiên (xem self.claude.status). lock: khoá máy; screen-off/screen-on: tắt/bật màn hình.",
            json!({"action": one(&["focus", "close", "kill", "minimize", "restore", "fullscreen", "maximize", "float", "center", "next", "prev", "monitor-left", "monitor-right", "monitor-up", "monitor-down", "monitor-next", "move-left", "move-right", "workspace", "to-workspace", "lock", "screen-off", "screen-on"]), "window": st("cửa sổ nào"), "workspace": {"type": "integer"}}),
            &["action"],
        ),
        t("self.pc.type_text", "Gõ đoạn chữ vào cửa sổ đang chọn trên máy tính (như gõ bàn phím).", json!({"text": st("chữ")}), &["text"]),
        t("self.pc.press_keys", "Bấm phím hoặc tổ hợp phím trên máy tính, ví dụ ctrl+c, ctrl+shift+t, alt+F4, super+Return, Escape, Enter. Nhiều lần bấm: cách nhau bởi dấu cách.", json!({"keys": st("phím")}), &["keys"]),
        t("self.pc.clipboard", "Clipboard của máy tính: action=get đọc nội dung, action=set đặt nội dung text.", json!({"action": one(&["get", "set"]), "text": st("nội dung")}), &["action"]),
        t("self.pc.stats", "Tình trạng máy tính: CPU, RAM, swap, nhiệt độ, ổ đĩa, thời gian chạy, tiến trình nặng nhất.", json!({}), &[]),
        t(
            "self.pc.schedule",
            "Hẹn giờ chạy lệnh bash trên máy tính. action=add: sau seconds giây chạy command (ví dụ tắt máy sau 30 phút: seconds=1800, command=systemctl poweroff); action=list: các lệnh đã hẹn; action=cancel: huỷ theo name từ list.",
            json!({"action": one(&["add", "list", "cancel"]), "seconds": {"type": "integer"}, "command": st("lệnh bash"), "name": st("tên từ list")}),
            &["action"],
        ),
        t("self.pc.notify_when_done", "Theo dõi một tiến trình trên máy tính (tên hoặc một phần dòng lệnh, ví dụ cargo, make, wget); khi nó chạy xong thì báo trên máy tính.", json!({"process": st("tên")}), &["process"]),
        t("self.claude.start", "Mở một phiên Claude Code (trợ lý lập trình) trên máy tính và giao việc. Tên Claude hay bị nghe nhầm thành \"con\", \"cờ lốt\", \"cốt\", \"club\", \"plot\", \"cloud\", \"clao\": \"mở con ở dự án X\", \"con trả lời gì rồi\" đều là nói Claude. text: yêu cầu của người dùng, viết lại đầy đủ, rõ ràng, không thêm ý. continue=true: mở một BẢN SAO của phiên session để làm riêng, chỉ khi người dùng muốn bản riêng; muốn nói, bảo, nhập lệnh vào một phiên đang mở thì dùng self.claude.send. Đừng đưa mật khẩu vào text.", json!({"text": st("yêu cầu cho Claude"), "project": st("tên dự án hoặc thư mục; trống: mặc định"), "name": st("tên phiên mới, ngắn"), "continue": {"type": "boolean"}, "session": st("với continue: tên phiên cần sao")}), &["text"]),
        t("self.claude.send", "Gửi lời nhắn vào một phiên Claude Code đang mở, cả phiên trong terminal trên máy tính (người dùng chạm xác nhận trên điện thoại, rồi máy tính gõ vào đúng cửa sổ đó). Dùng khi bảo: nói với phiên X, nhập vào phiên X, bảo Claude làm tiếp. text: lời của người dùng, đủ ý, không thêm.", json!({"text": st("nội dung"), "session": st("tên phiên; trống: phiên đang chờ hoặc vừa nói tới")}), &["text"]),
        t("self.claude.status", "Mọi phiên Claude Code trên máy tính, kể cả phiên người dùng tự mở trong terminal: đang làm gì, đang chờ, đã xong. Dùng khi bảo xem, kiểm tra terminal hay cửa sổ đang chạy Claude; KHÔNG dùng self.pc.look cho việc đó.", json!({}), &[]),
        t("self.claude.read", "Dùng khi hỏi Claude (hay bị nghe thành \"con\", \"cờ lốt\", \"cloud\") trả lời gì, làm xong chưa. Câu trả lời mới nhất của Claude (chỉ lời văn, không có code), cả của phiên trong terminal trên máy tính. aloud=true: điện thoại tự đọc to toàn bộ, dùng khi người dùng muốn nghe chi tiết.", json!({"session": st("tên phiên"), "aloud": {"type": "boolean"}}), &[]),
        t("self.claude.control", "stop: dừng việc đang làm; close: đóng phiên; open_on_computer: mở phiên đó trong cửa sổ terminal mới trên máy tính (KHÔNG phải để di chuyển cửa sổ, việc đó là self.pc.window); show_question: hiện lại câu hỏi đang chờ; projects: các dự án.", json!({"action": one(&["stop", "close", "open_on_computer", "show_question", "projects"]), "session": st("tên phiên")}), &["action"]),
    ]);
    let row = |l: &[(String, String, bool)]| l.iter().map(|(n, d, c)| format!("{n}: {d}{}", if *c { " (chạm xác nhận)" } else { "" })).collect::<Vec<_>>().join("\n");
    let names = |l: &[(String, String, bool)]| json!({"type": "string", "enum": l.iter().map(|x| x.0.clone()).collect::<Vec<_>>()});
    let modes = known("modes");
    if !modes.is_empty() {
        v.push(t("self.pc.mode", &format!("Bật một chế độ làm việc trên máy tính (mở sẵn ứng dụng, tắt thứ gây xao nhãng...). Chỉ khi người dùng nói tới máy tính: bảo DeskBot đi ngủ thì dùng self.talk. Có:\n{}", row(&modes)), json!({"name": names(&modes)}), &["name"]));
    }
    let cmds = known("list");
    if !cmds.is_empty() {
        v.push(t("self.pc.run", &format!("Lệnh có sẵn trên máy tính (PC, không phải điện thoại này):\n{}", row(&cmds)), json!({"command": names(&cmds), "arg": st("tham số nếu lệnh cần (số hoặc nội dung ngắn)")}), &["command"]));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::act::tests::{touch, wait_open};
    use crate::ssh::tests::{me, server};

    /// All of it goes along with every answer: longer is slower. (The computers'
    /// tools come on top once they are paired, and what it remembers)
    #[test]
    fn the_list_is_short() {
        let dir = std::env::temp_dir().join(format!("deskbot-list-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        let l = list();
        let n = json!(l).to_string().len();
        assert!(n < 19_500 && l.len() <= 32, "{n} bytes, {} tools", l.len());
        assert!(l.iter().all(|t| t.to_string().len() < 1500), "{:?}", l.iter().map(|t| t.to_string().len()).max());
        std::fs::remove_dir_all(dir).unwrap();
    }

    struct Doll(Mutex<i32>);
    impl Hands for Doll {
        fn volume(&self, to: Option<i32>) -> Option<i32> {
            let mut v = self.0.lock().unwrap();
            *v = to.unwrap_or(*v);
            Some(*v)
        }
        fn battery(&self) -> Option<(i32, bool)> {
            Some((71, true))
        }
        fn act(&self, what: &Value) -> Result<Value, String> {
            Ok(json!({"did": what["a"]}))
        }
        fn face(&self, _: &str) {}
    }

    /// as the server asks: the answer, whenever it comes; `f` meanwhile
    fn ask(method: &str, params: Value, f: impl FnOnce()) -> Value {
        let _ = HANDS.set(Box::new(Doll(Mutex::new(30))));
        let (tx, rx) = channel();
        let r = handle(&json!({"jsonrpc": "2.0", "id": 4, "method": method, "params": params}), move |v| {
            let _ = tx.send(v);
        });
        f();
        let r = r.unwrap_or_else(|| rx.recv_timeout(Duration::from_secs(25)).unwrap());
        assert_eq!(r["id"], 4);
        r
    }
    /// a tool's answer, and whether it went wrong
    fn tool(name: &str, a: Value, f: impl FnOnce()) -> (String, bool) {
        let r = ask("tools/call", json!({"name": name, "arguments": a}), f);
        (r["result"]["content"][0]["text"].as_str().unwrap().to_string(), r["result"]["isError"].as_bool().unwrap())
    }
    fn yes(held: bool) -> impl FnOnce() {
        move || {
            let (id, a) = wait_open();
            assert_eq!(a.hold, held, "{}", a.text);
            touch(json!({"id": id, "r": "yes", "held": held}));
        }
    }
    fn none() {}

    #[test]
    fn protocol() {
        let dir = std::env::temp_dir().join(format!("deskbot-tools-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        assert_eq!(ask("initialize", json!({}), none)["result"]["protocolVersion"], "2024-11-05");
        let tools = ask("tools/list", json!({}), none)["result"]["tools"].clone();
        for t in tools.as_array().unwrap() {
            assert!(t["name"].is_string() && t["description"].is_string() && t["inputSchema"]["type"] == "object");
        }
        // no machine is offered before it was paired
        println!("{} tools, {} bytes", tools.as_array().unwrap().len(), tools.to_string().len());
        assert!(!tools.to_string().contains("self.pc.") && !tools.to_string().contains("self.machine."));
        assert!(tool("self.pc.shell", json!({"command": "ls"}), none).1 && tool("self.machine.shell", json!({"machine": "j2", "command": "ls"}), none).1);
        assert_eq!(tool("self.audio_speaker.set_volume", json!({"volume": 140}), none), (r#"{"volume":100}"#.into(), false));
        assert!(tool("self.get_device_status", json!({}), none).0.contains("71"));
        assert!(tool("self.face.set_emotion", json!({"emotion": "celebrating"}), none).0.contains("celebrating") && tool("self.face.set_emotion", json!({"emotion": "x"}), none).1);
        assert!(tool("self.face.set_emotion", json!({"emotion": "khinh bỉ"}), none).0.contains("contempt"));
        assert!(tool("self.face.set_emotion", json!({"emotion": "Sharingan"}), none).0.contains("sharingan"));
        // (asked for on the screen before it goes away from here)
        assert!(tool("self.phone.people", json!({"action": "call", "who": "0912 345 678"}), yes(false)).0.contains("call"));
        assert!(tool("self.phone.people", json!({"action": "sms", "who": "0912345678", "text": "hi"}), || touch(json!({"id": wait_open().0, "r": "no"}))).0.contains("từ chối"));
        assert!(tool("self.phone.launch", json!({"kind": "map", "query": "hồ gươm"}), none).0.contains("launch"));
        assert!(tool("self.phone.setting", json!({"what": "wifi", "value": "x"}), none).1);
        assert!(tool("self.note", json!({"action": "add", "text": "mua sữa", "at": "08:00"}), none).0.contains("mua sữa"));
        assert!(tool("self.get_device_status", json!({}), none).0.contains("deskbot_feels"));
        assert!(tool("self.phone.app", json!({"action": "open", "name": "zalo"}), none).0.contains("open"));
        assert!(tool("self.config", json!({"action": "set", "key": "hears", "value": "2"}), none).0.contains('2') && own::num("hears") == 2);
        assert!(tool("self.config", json!({"action": "set", "key": "pc.at", "value": "evil"}), none).1 && tool("rm", json!({}), none).1);
        assert_eq!(ask("nonsense", json!({}), none)["error"]["code"], -32601);
        assert!(handle(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}), |_| {}).is_none());
        // taught, and run with one touch
        let steps = json!([{"do": "open_app", "value": "spotify"}]);
        assert!(!tool("self.shortcut", json!({"action": "teach", "name": "nhạc đi", "steps": steps}), yes(false)).1);
        assert!(tool("self.shortcut", json!({"action": "run", "name": "Nhạc đi"}), none).0.contains("open"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// the computer's real agent, and a root shell (here: this user's), each
    /// behind a real sshd
    #[test]
    fn machines() {
        let dir = std::env::temp_dir().join(format!("deskbot-places-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("home/.config/j2-pc")).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        let d = dir.to_str().unwrap().to_string();
        std::fs::write(dir.join("home/.config/j2-pc/commands"), "hi | says hi | echo hi $1\n!bye | ends it | echo bye\n").unwrap();
        let agent = concat!(env!("CARGO_MANIFEST_DIR"), "/../../pc/j2-pc-agent");
        let key = place::key().unwrap();
        let Some(a) = server("agent", &key, &format!("restrict,command=\"env HOME={d}/home bash {agent}\" ")) else { return eprintln!("no sshd here") };
        let b = server("shell", &key, "").unwrap();
        let other = server("other", &key, "").unwrap();
        for (id, s) in [("pc", &a), ("v50s", &b)] {
            // (the first address is nobody's, the second one another machine's)
            conf::set(&[(&format!("{id}.at"), Some(format!("127.0.0.1:1 127.0.0.1:{} 127.0.0.1:{}", other.2, s.2))), (&format!("{id}.host"), Some(crate::ssh::b64(&s.3))), (&format!("{id}.user"), Some(me()))]);
        }
        let f = dir.join("made");
        let made = f.to_str().unwrap();
        let sh = |c: String, f: Box<dyn FnOnce()>| tool("self.pc.shell", json!({"command": c}), f);
        let v = |c: String, f: Box<dyn FnOnce()>| tool("self.machine.shell", json!({"machine": "v50s", "command": c}), f);

        // looking needs no touch; what changes something does, and no means no
        let r = sh("uname -s".into(), Box::new(none));
        assert!(r.0.contains("Linux") && r.0.contains(r#""exit":0"#), "{r:?}");
        let refuse = || touch(json!({"id": wait_open().0, "r": "no"}));
        let r = sh(format!("touch {made}"), Box::new(refuse));
        assert!(r.1 && r.0.contains("từ chối") && !f.exists(), "{r:?}");
        assert!(!sh(format!("touch {made}"), Box::new(yes(false))).1 && f.exists());
        // the root shell: what it says on both outputs, its exit code; removing is held
        let r = v(format!("rm {made}; echo 'a \"b\" $HOME' >&2; exit 3"), Box::new(yes(true)));
        assert!(!f.exists() && r.0.contains(r#"a \"b\" $HOME"#) && r.0.contains(r#""exit":3"#), "{r:?}");
        assert!(tool("self.phone.last_result", json!({}), none).0.contains("[exit 3]"));
        // never, not even asked
        let r = v("sgdisk -p /dev/sda".into(), Box::new(none));
        assert!(r.1 && r.0.contains("không chạy lệnh này"), "{r:?}");
        // the owner's own commands
        assert!(tool("self.pc.run", json!({"command": "hi", "arg": "you"}), none).0.contains("hi you"));
        assert!(tool("self.pc.run", json!({"command": "bye"}), yes(true)).0.contains("bye"));

        // one that goes on for ever is stopped: by its time, by the user
        own::put("command_seconds", json!(5)).unwrap();
        let r = v("echo x; sleep 60".into(), Box::new(yes(false)));
        assert!(r.0.contains("quá thời gian"), "{r:?}");
        own::put("command_seconds", Value::Null).unwrap();
        let r = v(
            "echo y; sleep 61".into(),
            Box::new(|| {
                yes(false)();
                std::thread::sleep(Duration::from_millis(500));
                let r = place::V50S.stop().unwrap();
                assert!(r.starts_with("stopped") && r != "stopped 0", "{r}");
            }),
        );
        assert!(r.0.contains('y') && !r.0.contains("quá thời gian"), "{r:?}");

        // it is far away now: said so, and nothing is asked
        for p in [&PC, &place::V50S] {
            assert!(p.open());
            p.hang_up();
        }
        drop(a);
        let r = tool("self.pc.windows", json!({}), none);
        assert!(r.1 && r.0.contains("không kết nối được"), "{r:?}");
        // the phone itself lost its network a moment ago: it comes back, and then
        // the command goes on; when it does not, that is what is said
        place::CUT.store(true, Ordering::Relaxed);
        place::network("offline");
        let back = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(600));
            place::CUT.store(false, Ordering::Relaxed);
            place::network("wifi");
        });
        let t = std::time::Instant::now();
        let r = v("echo there".into(), Box::new(none));
        assert!(!r.1 && r.0.contains("there") && t.elapsed() > Duration::from_millis(500), "{r:?}");
        back.join().unwrap();
        place::CUT.store(true, Ordering::Relaxed);
        place::long_ago();
        let r = v("echo there".into(), Box::new(none));
        assert!(r.1 && r.0.contains(place::DARK), "{r:?}");
        place::CUT.store(false, Ordering::Relaxed);
        place::V50S.hang_up();
        drop(b);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Claude's line, with a computer that plays its part
    #[test]
    fn a_session() {
        let dir = std::env::temp_dir().join(format!("deskbot-line-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        std::fs::write(
            dir.join("agent"),
            r#"[ "$SSH_ORIGINAL_COMMAND" = claude ] || { echo ok; exit; }
echo '{"ev":"sessions","list":[]}'
while read -r l; do
  n=$(sed -n 's/.*"n":\([0-9]*\).*/\1/p' <<<"$l")
  re() { echo "{\"ev\":\"re\",\"n\":$n,\"ok\":true,\"sid\":\"s1\",\"text\":\"$1\"}"; }
  case "$l" in
    *'"op":"start"'*)
      echo '{"ev":"sessions","list":[{"sid":"s1","name":"v50s","state":"wait","asks":["q1"]}]}'; re opened
      echo '{"ev":"ask","id":"q1","sid":"s1","name":"v50s","title":"Chạy lệnh","tool":"Bash","text":"make"}' ;;
    *'"op":"answer"'*'"allow":true'* | *'"allow":true'*'"op":"answer"'*)
      echo '{"ev":"sessions","list":[{"sid":"s1","name":"v50s","state":"done","say":"xong","text":"build xong","asks":[]}]}'
      echo '{"ev":"done","name":"v50s","say":"xong"}' ;;
    *'"op":"terminal_send"'*) echo "$l" > "$(dirname "$0")/sent"; re sent ;;
    *'"op":"resume"'*) echo "$l" > "$(dirname "$0")/copied"; re copied ;;
    *'"op":"terminals"'*) re "$(cat "$(dirname "$0")/terminals" 2>/dev/null)" ;;
    *) re '' ;;
  esac
done
"#,
        )
        .unwrap();
        let key = place::key().unwrap();
        let Some(s) = server("claude", &key, &format!("restrict,command=\"bash {}/agent\" ", dir.display())) else { return };
        conf::set(&[("pc.at", Some(format!("127.0.0.1:{}", s.2))), ("pc.host", Some(crate::ssh::b64(&s.3))), ("pc.user", Some(me()))]);
        static NEWS: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let _ = claude::TELL.set(claude::Tell { note: |s| NEWS.lock().unwrap().push(s.into()), aloud: |s| NEWS.lock().unwrap().push(s) });

        let r = tool("self.claude.read", json!({}), none);
        assert!(r.0.contains("chưa có phiên"), "{r:?}");
        let r = tool("self.claude.start", json!({"text": "build đi", "project": "v50s"}), none);
        assert!(!r.1 && r.0.contains("opened"), "{r:?}");
        yes(false)();
        for _ in 0..200 {
            if !NEWS.lock().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(*NEWS.lock().unwrap(), ["Claude · v50s đã xong. xong"]);
        let r = tool("self.claude.read", json!({"session": "V50S"}), none);
        assert!(r.0.contains("build xong"), "{r:?}");
        assert!(tool("self.claude.status", json!({}), none).0.contains("đã xong"));
        // those in terminals on the computer: seen, read, but nothing is sent there
        let t = json!([{"sid": "t1", "term": true, "name": "Kéo cửa sổ Umbriel", "state": "done", "asked": "sửa đi", "say": "Sửa rồi.", "text": "Sửa rồi, test xanh."},
            {"sid": "t2", "term": true, "name": "BIOS máy", "state": "work", "detail": "chạy lệnh", "asked": "ghi chip", "text": "", "before": "Đã sao lưu."}]).to_string();
        std::fs::write(dir.join("terminals"), t.replace('\\', "\\\\").replace('"', "\\\"")).unwrap();
        let r = tool("self.claude.status", json!({}), none).0;
        assert!(r.contains("v50s") && r.contains("Umbriel") && r.contains("terminal") && r.contains("đang làm"), "{r}");
        let r = tool("self.claude.read", json!({"session": "keo cua so"}), none).0;
        assert!(r.contains("test xanh") && r.contains("BIOS"), "{r}");
        // its own name as it is heard means none of them in particular
        assert!(!tool("self.claude.read", json!({"session": "phiên plot"}), none).1);
        assert!(tool("self.claude.read", json!({"session": "bios"}), none).0.contains("Đã sao lưu"));
        assert!(tool("self.claude.read", json!({"session": "chuyện khác hẳn"}), none).1);
        let send = |a| tool("self.claude.send", json!({"session": "umbriel", "text": "làm tiếp"}), a);
        assert!(send(Box::new(|| touch(json!({"id": wait_open().0, "r": "no"}))) as Box<dyn FnOnce()>).1);
        assert!(!dir.join("sent").exists());
        assert!(!send(Box::new(yes(false))).1);
        let r = std::fs::read_to_string(dir.join("sent")).unwrap();
        assert!(r.contains("làm tiếp") && r.contains("t1"), "{r}");
        let r = tool("self.claude.control", json!({"session": "umbriel", "action": "close"}), none);
        assert!(r.1 && r.0.contains("tự mở"), "{r:?}");
        // a copy is made of the one that was named
        let r = tool("self.claude.start", json!({"text": "xem lại", "continue": true, "session": "bios"}), none);
        assert!(!r.1 && std::fs::read_to_string(dir.join("copied")).unwrap().contains("\"from\":\"t2\""), "{r:?}");
        assert!(crate::voice::heard().contains("self.claude.send"));
        PC.hang_up();
        std::fs::remove_dir_all(dir).unwrap();
    }
}
