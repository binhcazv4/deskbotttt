//! What was talked about lately. The voice server's AI forgets a talk when it
//! is over; here the last of them stay, on this phone only, and a little of it
//! goes along with the next one, so that "hồi nãy m nói gì" has an answer.
//! What sounds like a secret is not kept at all.
use crate::notes::flat;
use crate::{act, conf, mind, own};
use serde_json::{json, Value};
use std::sync::Mutex;

const FILE: &str = "talks.json";
const MOST: usize = 80;
/// characters of it that go along with a talk
const ALONG: usize = 420;
static ONE: Mutex<()> = Mutex::new(());

fn load() -> Vec<Value> {
    conf::file(FILE).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn short(s: &str, n: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > n { s.chars().take(n - 1).chain(['…']).collect() } else { s }
}

/// one question and what it said to it
pub fn said(user: &str, bot: &str) {
    if own::num("recap") == 0 || user.trim().is_empty() || bot.trim().is_empty() || mind::secret(user) || mind::secret(bot) {
        return;
    }
    let _g = ONE.lock().unwrap();
    let mut l = load();
    l.push(json!({"t": own::now(), "u": short(user, 240), "b": short(bot, 400)}));
    let n = l.len().saturating_sub(MOST);
    let Some(path) = conf::file(FILE) else { return };
    let new = path.with_extension("new");
    let _ = std::fs::write(&new, Value::from(l.split_off(n)).to_string()).and_then(|_| std::fs::rename(new, path));
}

pub fn forget() -> Result<Value, String> {
    let _g = ONE.lock().unwrap();
    if let Some(p) = conf::file(FILE).filter(|p| p.exists()) {
        std::fs::remove_file(p).map_err(|e| e.to_string())?;
    }
    Ok(json!("đã quên hết các cuộc trò chuyện"))
}

fn line(x: &Value) -> String {
    format!("{} người dùng: \"{}\" · DeskBot: \"{}\"", own::stamp(x["t"].as_i64().unwrap_or(0)), x["u"].as_str().unwrap_or(""), x["b"].as_str().unwrap_or(""))
}

/// The end of the last talk, for the next one; nothing while the phone is
/// locked: whoever holds it then may be somebody else
pub fn along() -> String {
    if own::num("recap") == 0 || act::unlocked().is_err() {
        return String::new();
    }
    let (now, mut out) = (own::now(), String::new());
    let _g = ONE.lock().unwrap();
    for x in load().iter().rev().take(4).filter(|x| now - x["t"].as_i64().unwrap_or(0) < 2 * 86400) {
        let l = format!("[{}] họ: \"{}\", t: \"{}\"", own::clock(x["t"].as_i64().unwrap_or(0)), short(x["u"].as_str().unwrap_or(""), 90), short(x["b"].as_str().unwrap_or(""), 130));
        if out.chars().count() + l.chars().count() > ALONG {
            break;
        }
        out = if out.is_empty() { l } else { format!("{l}; {out}") };
    }
    out
}

/// what was said about it, the newest first; everything lately when nothing is asked for
pub fn find(q: &str) -> Vec<String> {
    let _g = ONE.lock().unwrap();
    let l = load();
    if q.trim().is_empty() {
        return l.iter().rev().take(6).map(line).collect();
    }
    let mut m: Vec<(f32, &Value)> = l.iter().rev().map(|x| (mind::fit(&format!("{} {}", x["u"].as_str().unwrap_or(""), x["b"].as_str().unwrap_or("")), q), x)).filter(|x| x.0 > 0.45).collect();
    m.sort_by(|a, b| b.0.total_cmp(&a.0));
    m.iter().take(6).map(|x| line(x.1)).collect()
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric()).map(flat).filter(|w| !w.is_empty()).collect()
}

/// It heard itself: what was understood is what it was just saying
pub fn echo(heard: &str, own: &str) -> bool {
    let (h, o) = (words(heard), words(own));
    // (a word or two may be anybody's)
    h.len() > 2 && h.iter().filter(|w| o.contains(w)).count() * 10 >= h.len() * 8 && h.windows(2).filter(|p| o.windows(2).any(|q| q == *p)).count() * 2 >= h.len() - 1
}

/// " only words "; none: too much for a goodbye
pub fn plain(s: &str) -> Option<String> {
    let t = s.to_lowercase();
    let w: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    (!w.is_empty() && w.len() <= 9).then(|| format!(" {} ", w.join(" ")))
}

/// "Tắt mày đi", "thôi đi ngủ đi": it is meant itself, not the light, the music
/// or the computer. It goes, and lies still
pub fn off(s: &str) -> bool {
    let Some(t) = plain(s) else { return false };
    const OTHER: [&str; 22] = [" máy ", " đèn ", " nhạc ", " wifi ", " màn hình ", " tivi ", " quạt ", " báo thức ", " điện thoại ", " app ", " bài ", " loa ", " mic ", " tiếng ", " nhắc ", " khi ", " mấy giờ ", " bao giờ ", " đừng ", " không ", " chưa ", " sao "];
    if OTHER.iter().any(|x| t.contains(x)) {
        return false;
    }
    const YOU: [&str; 9] = [" mày ", " m ", " mi ", " cưng ", " em ", " bạn ", " bot ", " deskbot ", " con này "];
    let you = YOU.iter().any(|y| t.contains(y));
    // (so it is said to nobody but the pet)
    const PLAIN: [&str; 17] = [" đi ngủ đi ", " ngủ đi ", " tự tắt đi ", " nghỉ đi ", " im đi ", " im mồm ", " câm mồm ", " biến đi ", " cút đi ", " lượn đi ", " nằm im đi ", " nằm im ", " ngồi yên đi ", " im lặng đi ", " trật tự đi ", " nín đi ", " đi chỗ khác chơi "];
    PLAIN.iter().any(|x| t.contains(x)) || you && [" tắt ", " ngủ ", " nghỉ ", " im "].iter().any(|x| t.contains(x)) && (t.contains(" đi ") || t.contains(" cơ ") || t.contains(" thôi ") || t.split_whitespace().count() < 4)
}

/// "Thôi nha, t đi ngủ đây": it answers that, and does not listen any more
pub fn bye(s: &str) -> bool {
    let Some(t) = plain(s) else { return false };
    if off(s) {
        return true;
    }
    // (asked for something, or about it: not the end)
    if [" dịch ", " nghĩa ", " là gì ", " tiếng anh ", " nói sao ", " như nào ", " thế nào ", " nhắc ", " nhắn ", " bảo ", " hẹn "].iter().any(|x| t.contains(x)) {
        return false;
    }
    let ends = [" tạm biệt ", " bye ", " bai bai ", " bái bai ", " goodbye ", " đi ngủ đây ", " ngủ đây ", " đi ngủ nha ", " gặp lại sau ", " nói chuyện sau ", " vậy thôi nha ", " vậy thôi nhé ", " thế thôi nhé ", " thế thôi nha ", " không còn gì nữa ", " không cần gì nữa ", " hết việc rồi ", " chúc ngủ ngon ", " t đi đây ", " tao đi đây ", " tớ đi đây ", " mình đi đây "];
    const ALONE: [&str; 22] = [
        "thôi", "thôi nha", "thôi nhé", "thôi được rồi", "vậy thôi", "thế thôi", "thôi vậy thôi", "xong rồi", "xong rồi nha", "hết rồi", "được rồi cảm ơn", "ok cảm ơn", "cảm ơn nha", "cảm ơn nhé", "cảm ơn m", "cảm ơn mày", "ngủ ngon", "ngủ ngon nha", "ngủ ngon nhé", "nghỉ đi", "im đi", "thôi nghỉ đi",
    ];
    ends.iter().any(|x| t.contains(x)) || ALONE.contains(&t.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_and_finds() {
        let dir = std::env::temp_dir().join(format!("deskbot-chat-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        assert!(along().is_empty() && find("").is_empty());
        said("mai mấy giờ họp với Lan", "Chín giờ sáng, ở quán cà phê gần nhà Lan.");
        said("mật khẩu wifi là gì", "abc12345");
        said("con mèo nhà t tên gì", "Tên Mun, m kể hôm trước rồi mà.");
        let a = along();
        assert!(a.contains("họp với Lan") && a.contains("Mun") && a.find("Lan") < a.find("Mun") && !a.contains("abc12345"), "{a}");
        assert!(a.chars().count() <= ALONG);
        assert!(find("họp với Lan")[0].contains("Chín giờ") && find("mèo tên gì")[0].contains("Mun") && find("giá vàng").is_empty());
        for n in 0..100 {
            said(&format!("câu hỏi số {n}"), &"trả lời dài dòng ".repeat(60));
        }
        assert!(load().len() == MOST && along().chars().count() <= ALONG && find("").len() == 6);
        conf::set(&[("recap", Some("0".into()))]);
        said("câu cuối", "không giữ");
        assert!(along().is_empty() && !load().iter().any(|x| x["u"] == "câu cuối"));
        conf::set(&[("recap", None)]);
        forget().unwrap();
        assert!(find("").is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn its_own_words() {
        let own = "Nhạc lên rồi nè, muốn đổi bài thì cứ nói t nghe, hoặc chạm vào mặt t một cái là t dừng lại ngay.";
        for h in ["muốn đổi bài thì cứ nói t nghe", "Hoặc chạm vào mặt t một cái.", "nhạc lên rồi nè muốn đổi bài"] {
            assert!(echo(h, own), "{h}");
        }
        for h in ["đổi bài đi", "thôi dừng lại", "nói nhỏ thôi", "mai mấy giờ họp", "t muốn nghe bài khác cơ", "ừ"] {
            assert!(!echo(h, own), "{h}");
        }
    }

    #[test]
    fn when_it_is_over() {
        for s in ["Tạm biệt nha.", "thôi", "Thôi, t đi ngủ đây", "ok cảm ơn", "Bye bye!", "Cảm ơn m.", "ngủ ngon nhé", "vậy thôi nha", "Im đi."] {
            assert!(bye(s), "{s}");
        }
        for s in ["Thôi đi ngủ đi", "Tắt mày đi.", "mày tắt đi", "ý tao là tắt mày cơ", "Mày ngủ đi!", "im đi", "thôi mày nghỉ đi", "biến đi", "tắt bot"] {
            assert!(off(s) && bye(s), "{s}");
        }
        for s in ["tắt đèn đi", "tắt nhạc rồi đi ngủ đi", "tắt máy tính đi", "tắt đi", "cho máy tính ngủ đi", "mày đi ngủ chưa", "sao mày không ngủ đi", "đừng ngủ mày", "mày kể chuyện đi ngủ cho con t nghe đi nha", "tắt cái đó đi", "t buồn ngủ quá mày", "mấy giờ mày ngủ", "Tạm biệt nha."] {
            assert!(!off(s), "{s}");
        }
        for s in ["tạm biệt tiếng Anh nói sao", "thôi mở bài khác đi", "nhắc t đi ngủ đây nha 11 giờ", "cảm ơn, mai trời có mưa không", "bảo Lan là tạm biệt nhé", "", "mở nhạc", "thôi khỏi, kể chuyện khác nghe coi"] {
            assert!(!bye(s), "{s}");
        }
    }
}
