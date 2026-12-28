//! What it knows about the user: small facts it was told to keep, on this
//! phone only. The voice server's AI forgets everything between two talks;
//! what is here is told to it again with the list of the tools. What sounds
//! like a secret is never told again: it is shown on the screen.
use crate::notes::flat;
use crate::{act, conf, own};
use serde_json::{json, Value};
use std::sync::Mutex;

const FILE: &str = "mind.json";
const MOST: usize = 300;
/// characters of them that go along with each talk
const ALONG: usize = 1500;
static ONE: Mutex<()> = Mutex::new(());

fn load() -> Vec<Value> {
    conf::file(FILE).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn save(l: &[Value]) -> Result<(), String> {
    let path = conf::file(FILE).ok_or("không ghi được")?;
    let new = path.with_extension("new");
    std::fs::write(&new, Value::from(l.to_vec()).to_string()).and_then(|_| std::fs::rename(new, path)).map_err(|e| e.to_string())
}

/// a password, a code, a card: kept, but never sent anywhere
pub fn secret(s: &str) -> bool {
    let f = format!(" {} ", s.to_lowercase());
    let digits = f.split(|c: char| !(c.is_ascii_digit() || c == ' ' || c == '-' || c == '.')).any(|w| w.chars().filter(char::is_ascii_digit).count() >= 9 && !w.trim().starts_with(['0']));
    digits
        || ["mật khẩu", "mật mã", "password", "passcode", "pass ", " pin ", "mã pin", "otp", "số thẻ", "cvv", "căn cước", "cccd", "cmnd", "hộ chiếu", "số tài khoản", "stk", "khoá riêng", "private key", "api key", "token", "seed phrase"].iter().any(|w| f.contains(w))
}

fn words(s: &str) -> Vec<String> {
    const SMALL: [&str; 26] = ["là", "của", "t", "tôi", "tao", "mình", "m", "cái", "con", "có", "và", "thì", "ở", "cho", "với", "được", "gì", "nào", "ai", "đâu", "bao", "nhiêu", "mấy", "hay", "nhớ", "rằng"];
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !SMALL.contains(w)).map(flat).filter(|w| !w.is_empty()).collect()
}
/// how much of what is asked for is in it, 0..1
fn like(fact: &str, q: &[String]) -> f32 {
    let have = words(fact);
    q.iter().filter(|w| have.iter().any(|h| h == *w || w.len() > 3 && (h.starts_with(w.as_str()) || w.starts_with(h.as_str()) && h.len() > 3))).count() as f32 / q.len().max(1) as f32
}

fn row(x: &Value) -> String {
    format!("{}. {}", x["id"], x["text"].as_str().unwrap_or(""))
}

pub fn call(a: &Value) -> Result<Value, String> {
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
    let _g = ONE.lock().unwrap();
    let mut l = load();
    match s("action").as_str() {
        "remember" => {
            let text: String = s("text").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect();
            if text.is_empty() {
                return Err("text?".into());
            }
            // the same thing told anew takes the place of the old one
            let w = words(&text);
            let same = l.iter().position(|x| x["id"] == a["id"] && !a["id"].is_null() || { let o = x["text"].as_str().unwrap_or(""); like(o, &w) > 0.99 && words(o).len() == w.len() });
            let id = match same {
                Some(n) => {
                    let id = l[n]["id"].clone();
                    l.remove(n);
                    id
                }
                None => json!(l.iter().filter_map(|x| x["id"].as_u64()).max().unwrap_or(0) + 1),
            };
            if l.len() >= MOST {
                return Err("trí nhớ đầy rồi: bảo người dùng cho quên bớt".into());
            }
            l.push(json!({"id": id, "t": own::now(), "text": text}));
            save(&l)?;
            Ok(json!({"remembered": id, "note": if secret(&text) { "điều này bí mật: chỉ nằm trong máy, lúc hỏi lại thì hiện lên màn hình chứ không gửi đi" } else { "" }}))
        }
        "forget" => {
            let n = match a["id"].as_u64() {
                Some(id) => l.iter().position(|x| x["id"] == id).ok_or(format!("không có số {id}"))?,
                None => {
                    let w = words(&s("text"));
                    if w.is_empty() {
                        return Err("id hoặc text?".into());
                    }
                    let m: Vec<usize> = (0..l.len()).filter(|n| like(l[*n]["text"].as_str().unwrap_or(""), &w) > 0.99).collect();
                    match m[..] {
                        [n] => n,
                        [] => return Err("không nhớ điều nào như vậy".into()),
                        _ => return Err(format!("có {} điều giống vậy, nói rõ số: {}", m.len(), m.iter().map(|n| if secret(l[*n]["text"].as_str().unwrap_or("")) { format!("{} (bí mật)", l[*n]["id"]) } else { row(&l[*n]) }).collect::<Vec<_>>().join("; "))),
                    }
                }
            };
            let x = l.remove(n);
            save(&l)?;
            Ok(json!({"forgotten": x["id"]}))
        }
        // (whoever holds a locked phone does not read them)
        _ => {
            act::unlocked()?;
            let w = words(&s("text"));
            let mut m: Vec<(f32, &Value)> = l.iter().map(|x| (if w.is_empty() { 1.0 } else { like(x["text"].as_str().unwrap_or(""), &w) }, x)).filter(|x| x.0 > 0.3).collect();
            m.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1["t"].as_i64().cmp(&a.1["t"].as_i64())));
            m.truncate(if w.is_empty() { 60 } else { 8 });
            let (hide, tell): (Vec<_>, Vec<_>) = m.into_iter().map(|x| x.1).partition(|x| secret(x["text"].as_str().unwrap_or("")));
            if w.is_empty() || !hide.is_empty() {
                let all = if w.is_empty() { tell.iter().chain(&hide).map(|x| row(x)).collect::<Vec<_>>() } else { hide.iter().map(|x| row(x)).collect() };
                act::card("DeskBot", "trí nhớ", &if all.is_empty() { "chưa có gì".into() } else { all.join("\n") }, "ok");
            }
            Ok(json!({"facts": tell.iter().map(|x| row(x)).collect::<Vec<_>>(), "on_screen_only": hide.len()}))
        }
    }
}

/// How well this text answers that question, 0..1. (Of one word there must be
/// more: "xe đâu" is about any car)
pub fn fit(text: &str, q: &str) -> f32 {
    let w = words(q);
    if w.is_empty() { 0.0 } else { like(text, &w) }
}
/// the fact that answers a question, if one clearly does
pub fn best(q: &str) -> Option<String> {
    let _g = ONE.lock().unwrap();
    load().iter().filter_map(|x| x["text"].as_str().map(|t| (fit(t, q), t))).filter(|x| x.0 > 0.74).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1.to_string())
}

/// what goes along with a talk: the newest first, nothing secret, nothing at
/// all while the phone is locked
pub fn along() -> String {
    if act::unlocked().is_err() {
        return String::new();
    }
    let mut out = String::new();
    for x in load().iter().rev() {
        let t = x["text"].as_str().unwrap_or("");
        if secret(t) {
            continue;
        }
        if out.chars().count() + t.chars().count() > ALONG {
            break;
        }
        out += if out.is_empty() { "" } else { "; " };
        out += t;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers() {
        let dir = std::env::temp_dir().join(format!("deskbot-mind-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        let say = |a: &str, t: &str| call(&json!({"action": a, "text": t}));
        say("remember", "sinh nhật mẹ là 12/3").unwrap();
        say("remember", "xe để ở tầng B2, cột 14").unwrap();
        say("remember", "mật khẩu wifi quán quen là meo12345").unwrap();
        say("remember", "t dị ứng tôm").unwrap();
        // told once more: not twice
        say("remember", "Sinh nhật mẹ là 12/3").unwrap();
        assert_eq!(load().len(), 4);
        let r = say("recall", "xe để đâu").unwrap().to_string();
        assert!(r.contains("tầng B2") && !r.contains("tôm"), "{r}");
        assert!(say("recall", "sinh nhat me").unwrap().to_string().contains("12/3"));
        // a secret stays here
        let r = say("recall", "mật khẩu wifi").unwrap().to_string();
        assert!(!r.contains("meo") && r.contains("\"on_screen_only\":1"), "{r}");
        let a = along();
        assert!(a.contains("dị ứng tôm") && a.contains("12/3") && !a.contains("meo12345"), "{a}");
        assert!(say("forget", "máy bay").is_err());
        say("forget", "dị ứng").unwrap();
        assert!(!along().contains("tôm"));
        assert_eq!(call(&json!({"action": "remember", "id": 2, "text": "xe để ở tầng B1"})).unwrap()["remembered"], 2);
        assert!(along().contains("B1") && !along().contains("B2"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_is_secret() {
        for s in ["Mật khẩu laptop là abc", "số thẻ 9704 1234 5678 9012", "mã pin 1234", "CCCD của t 079200001234", "pass wifi nhà là x"] {
            assert!(secret(s), "{s}");
        }
        for s in ["sinh nhật mẹ 12/3/1970", "số Lan 0912 345 678", "xe ở B2", "t thích phở", "passport hết hạn 2030-05-01"] {
            assert!(!secret(s), "{s}");
        }
    }
}
