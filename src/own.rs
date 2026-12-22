//! DeskBot's own settings and the shortcuts it was taught. It may change both
//! itself; the rules of what needs a touch are not here (guard.rs).
use super::*;
use std::sync::Mutex;

const FILE: &str = "config.json";
const GOOD: &str = "config.good.json";
const TRIAL: &str = "config.trial";
const CUTS: &str = "shortcuts.json";
static NOW: Mutex<Option<Value>> = Mutex::new(None);

/// key, default, what it is, what it may be
const KEYS: &[(&str, &str, &str, &str)] = &[
    ("read_claude", "\"auto\"", "đọc to khi Claude xong: auto (đọc tóm tắt), ask (chỉ báo), off", "auto|ask|off"),
    ("quiet_from", "23", "giờ bắt đầu yên lặng, không tự đọc to", "0-23"),
    ("quiet_to", "6", "giờ hết yên lặng", "0-23"),
    ("claude_project", "\"\"", "dự án mặc định khi mở Claude", "text"),
    ("claude_model", "\"\"", "model cho phiên Claude mới (trống: như trên máy tính)", "text"),
    ("result_seconds", "6", "kết quả lệnh ở lại trên màn hình bao nhiêu giây", "2-60"),
    ("command_seconds", "120", "lệnh trên điện thoại được chạy tối đa bao nhiêu giây", "5-900"),
];

fn save(p: &str, v: &Value) -> Result<(), String> {
    let t = format!("{p}.tmp");
    std::fs::write(&t, serde_json::to_string_pretty(v).unwrap_or_default()).and_then(|_| std::fs::rename(&t, p)).map_err(|e| e.to_string())
}
fn load(p: &str) -> Value { std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).filter(Value::is_object).unwrap_or_else(|| json!({})) }

/// At the start. The last change did not live for a minute: take the one before it
pub fn init() {
    if Path::new(TRIAL).exists() {
        log("the last settings did not run for a minute: the ones before them");
        if Path::new(GOOD).exists() { let _ = std::fs::copy(GOOD, FILE); } else { let _ = std::fs::remove_file(FILE); }
        let _ = std::fs::remove_file(TRIAL);
    }
    *NOW.lock().unwrap() = Some(load(FILE));
}

fn trial() {
    let _ = std::fs::write(TRIAL, "");
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        if N.load(Ordering::Relaxed) == n { accept(); }
    });
}
/// it runs (or ends as asked): these settings are good
pub fn accept() {
    if Path::new(TRIAL).exists() { let _ = std::fs::copy(FILE, GOOD); let _ = std::fs::remove_file(TRIAL); }
}

pub fn get(k: &str) -> Value {
    let v = NOW.lock().unwrap().get_or_insert_with(|| load(FILE)).get(k).cloned();
    v.or_else(|| KEYS.iter().find(|x| x.0 == k).and_then(|x| serde_json::from_str(x.1).ok())).unwrap_or(Value::Null)
}
pub fn num(k: &str) -> u64 { get(k).as_u64().unwrap_or(10) }
pub fn text(k: &str) -> String { get(k).as_str().unwrap_or("").to_string() }

pub fn list() -> Value {
    Value::Array(KEYS.iter().map(|x| json!({"key": x.0, "value": get(x.0), "what": x.2, "allowed": x.3})).collect())
}

fn check(k: &str, v: Value) -> Result<Value, String> {
    let x = KEYS.iter().find(|x| x.0 == k).ok_or_else(|| format!("không có cài đặt {k}; có: {}. Luật xác nhận lệnh không đổi được.", KEYS.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")))?;
    let s = v.as_str().map(String::from).unwrap_or_else(|| v.to_string());
    if x.3 == "text" { return if s.chars().count() <= 80 && !s.chars().any(char::is_control) { Ok(json!(s)) } else { Err("dài quá".into()) }; }
    if let Some((a, b)) = x.3.split_once('-').and_then(|(a, b)| Some((a.parse::<u64>().ok()?, b.parse::<u64>().ok()?))) {
        return s.trim().parse::<u64>().ok().filter(|n| (a..=b).contains(n)).map(|n| json!(n)).ok_or(format!("{k} phải từ {a} đến {b}"));
    }
    if x.3.split('|').any(|o| o == s) { Ok(json!(s)) } else { Err(format!("{k} chỉ nhận {}", x.3)) }
}

/// null: back to the default. The old value
pub fn put(k: &str, v: Value) -> Result<Value, String> {
    let v = if v.is_null() { v } else { check(k, v)? };
    let mut g = NOW.lock().unwrap();
    let c = g.get_or_insert_with(|| load(FILE));
    let old = c.get(k).cloned().unwrap_or(Value::Null);
    if v.is_null() { c.as_object_mut().unwrap().remove(k); } else { c[k] = v; }
    save(FILE, c)?;
    trial();
    Ok(old)
}
pub fn set(k: &str, v: Value) -> Result<Value, String> {
    let old = put(k, v)?;
    let now = get(k);
    act::note("V50S", &format!("cài đặt {k} = {now}"), "tự đổi", None, Some(json!({"kind": "config", "key": k, "old": old})));
    Ok(json!({"key": k, "value": now}))
}

pub fn quiet() -> bool {
    let t = unsafe { libc::time(std::ptr::null_mut()) };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    within(tm.tm_hour as u64, num("quiet_from"), num("quiet_to"))
}
fn within(h: u64, a: u64, b: u64) -> bool { if a <= b { h >= a && h < b } else { h >= a || h < b } }

// ------------------------------------------------------------ taught ----

pub fn shortcuts() -> Value { load(CUTS) }
/// null: forget it
pub fn put_shortcut(name: &str, v: Value) -> Result<(), String> {
    let mut all = load(CUTS);
    if v.is_null() { all.as_object_mut().unwrap().remove(name); } else { all[name] = v; }
    save(CUTS, &all)
}

const DOES: [(&str, &str); 5] = [("phone", "V50S"), ("pc", "Máy tính"), ("claude", "Claude"), ("open_app", "Mở app trên V50S"), ("pc_app", "Mở app trên máy tính")];

/// the steps as the screen shows them, and whether one is dangerous
pub fn steps(v: &Value) -> Result<(String, bool), String> {
    use crate::guard::{classify, Level};
    let a = v.as_array().filter(|a| !a.is_empty() && a.len() <= 12).ok_or("cần từ 1 đến 12 bước")?;
    let mut danger = false;
    let mut out = Vec::new();
    for s in a {
        let (d, val) = (s["do"].as_str().unwrap_or(""), s["value"].as_str().unwrap_or("").trim());
        let what = DOES.iter().find(|x| x.0 == d).ok_or_else(|| format!("bước phải là một trong: {}", DOES.map(|x| x.0).join(", ")))?.1;
        if val.is_empty() { return Err("có bước trống".into()); }
        if matches!(d, "phone" | "pc") {
            match classify(val) { (Level::Never, why) => return Err(format!("không nhận bước {val}: {why}")), (Level::Danger, _) => danger = true, _ => {} }
        }
        let p = s["project"].as_str().filter(|p| !p.is_empty()).map(|p| format!(" ({p})")).unwrap_or_default();
        out.push(format!("{what}{p}: {val}"));
    }
    Ok((out.join("\n"), danger))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn values() {
        assert_eq!(check("quiet_from", json!("22")).unwrap(), json!(22));
        assert!(check("quiet_from", json!(24)).is_err() && check("read_claude", json!("loud")).is_err() && check("claude_model", json!("a\nb")).is_err());
        // the rules are nobody's setting
        for k in ["confirm", "guard", "level", "hold_seconds", "allow"] { assert!(check(k, json!(0)).is_err()); }
        assert!(within(23, 23, 6) && within(3, 23, 6) && !within(6, 23, 6) && !within(12, 23, 6) && !within(5, 0, 0));
        for k in KEYS { assert!(!get(k.0).is_null(), "{}", k.0); check(k.0, serde_json::from_str(k.1).unwrap()).unwrap(); }
    }
    #[test]
    fn taught() {
        assert_eq!(steps(&json!([{"do": "claude", "value": "xem lỗi", "project": "v50s"}, {"do": "pc", "value": "rm a"}])).unwrap(), ("Claude (v50s): xem lỗi\nMáy tính: rm a".into(), true));
        for bad in [json!([]), json!([{"do": "x", "value": "a"}]), json!([{"do": "pc", "value": " "}]), json!([{"do": "phone", "value": "sgdisk a"}]), json!("ls")] { assert!(steps(&bad).is_err(), "{bad}"); }
    }
}
