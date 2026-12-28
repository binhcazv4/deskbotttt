//! DeskBot's own settings and the shortcuts it was taught. It may change both
//! itself; the rules of what needs a touch are not here (guard.rs).
use crate::guard::{classify, Level};
use crate::{act, conf};
use serde_json::{json, Value};

/// key, default, what it is, what it may be
const KEYS: &[(&str, &str, &str, &str)] = &[
    ("random", "1", "ngẫu nhiên: kiểu nghe, thức dậy, đi ngủ, lúc chờ, mắt của ngày, mắt hiếm, trò lúc rảnh, tự hoá thân, phản ứng khi bị chọc. 1 có, 0 không", "0-1"),
    ("hears", "0", "mắt lúc nghe: 0 ngẫu nhiên theo tâm trạng, 1 giọt nước rung, 2 đổi xanh, 3 tròn to nở theo giọng, 4 nghiêng đầu, 5 chăm chú (nhún theo từng tiếng, đổi bên nghiêng), 6 nhún nhảy, 7 dịu, 8 hờn dỗi (nhìn đi chỗ khác), 9 buồn ngủ, 10 vểnh tai, 11 hút tiếng, 12 gợn sóng, 13 chống cằm, 14 dí sát, 15 ăn bắp rang hóng chuyện, 16 thám tử cầm kính lúp, 17 ghi chép, 18 đeo tai nghe, 19 phán xét, 20 hai đứa cùng nghe", "0-20"),
    ("skin", "auto", "hoá thân (vẫn màu đen, thêm tai, đuôi, miệng) là một kiểu cảm xúc, hiện vài giây rồi thôi: auto lúc rảnh tự biến, none không tự biến. Muốn xem một con thì bảo nó \"biến thành mèo đi\", không cần đổi cài đặt", "auto|none"),
    ("talks", "0", "mắt lúc nói: 0 ngẫu nhiên mỗi câu trả lời, 1 vươn và hụp theo tiếng, 3 tách ba vạch, 4 khép mở như miệng", "0|1|3|4"),
    ("size", "100", "cái đầu to bao nhiêu phần trăm", "70-160"),
    ("lively", "1", "lúc rảnh nghịch nhiều hay ít: 0 nằm im, 1 vừa (một hai phút một trò, vẫn nhỏ), 2 liên tục", "0-2"),
    ("sass", "3", "độ láo của nét mặt: 0 hiền, 1, 2, 3 láo hết cỡ", "0-3"),
    ("hints", "1", "tự để ý rồi nhắc bằng chữ, không ra tiếng: tóm tắt buổi sáng, sắp tới hẹn, cuộc gọi nhỡ, pin yếu lúc đi ngủ, thức khuya, dán mắt lâu, mưa, tin nhắn có hẹn giờ, app hay mở, việc hay nhờ (chạm vào bong bóng là làm). 0 không, 1 vừa (nhiều nhất 10 lần một ngày), 2 nhiều", "0-2"),
    ("voice", "1", "trả lời: 1 nói ra tiếng, 0 chỉ hiện chữ", "0-1"),
    ("cut", "1", "đang nói mà người dùng nói chen vào thì im và nghe: 1 có, 0 không (0: chỉ ngắt được bằng cách chạm)", "0-1"),
    ("recap", "1", "nhớ mấy câu cuối của lần nói chuyện trước (chỉ nằm trong máy này): 1 có, 0 không", "0-1"),
    ("stay", "1", "chữ trong bong bóng ở lại lâu gấp mấy lần (đọc không kịp thì tăng lên)", "1-6"),
    ("mutter", "0", "tự nói bằng chữ lúc rảnh, ngày 2-4 lần, không ra tiếng: 1 có, 0 không", "0-1"),
    ("dark_talk", "1", "tắt màn hình thì vẫn nói chuyện tiếp: 1 có, 0 không", "0-1"),
    ("city", "", "nơi người dùng ở, để xem thời tiết", "text"),
    ("tell_apps", "", "những app mà có thông báo thì DeskBot báo ngay (tên app, cách nhau dấu phẩy; trống: không báo)", "text"),
    ("hold", "280", "giữ ngón tay bao nhiêu mili giây thì là giữ để nói", "200-1500"),
    ("mic", "clean", "micro: clean (lọc tiếng ồn và tiếng loa của điện thoại), raw (không lọc, chỉ khi clean nghe kém)", "clean|raw"),
    ("mic_from", "auto", "nghe bằng mic nào: auto (điện thoại tự chọn), bottom (mic dưới, chỗ miệng), back (mic sau lưng), headset (tai nghe dây hoặc USB), bluetooth (tai nghe bluetooth)", "auto|bottom|back|headset|bluetooth"),
    ("read_claude", "ask", "khi Claude xong: auto (đọc to tóm tắt), ask (chỉ hiện chữ), off", "auto|ask|off"),
    ("quiet_from", "23", "giờ bắt đầu yên lặng, không tự đọc to", "0-23"),
    ("quiet_to", "6", "giờ hết yên lặng", "0-23"),
    ("claude_project", "", "dự án mặc định khi mở Claude", "text"),
    ("claude_model", "", "model cho phiên Claude mới (trống: như trên máy tính)", "text"),
    ("result_seconds", "6", "kết quả lệnh ở lại trên màn hình bao nhiêu giây", "2-60"),
    ("command_seconds", "120", "lệnh trên V50S và J2 được chạy tối đa bao nhiêu giây", "5-900"),
];

pub fn text(k: &str) -> String {
    conf::get(k).unwrap_or_else(|| KEYS.iter().find(|x| x.0 == k).map_or(String::new(), |x| x.1.into()))
}
pub fn num(k: &str) -> u64 {
    text(k).parse().unwrap_or(10)
}

pub fn list() -> Value {
    Value::Array(KEYS.iter().map(|x| json!({"key": x.0, "value": text(x.0), "what": x.2, "allowed": x.3})).collect())
}

fn check(k: &str, v: &Value) -> Result<String, String> {
    let x = KEYS.iter().find(|x| x.0 == k).ok_or_else(|| format!("không có cài đặt {k}; có: {}. Luật xác nhận lệnh không đổi được.", KEYS.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")))?;
    let s = v.as_str().map(String::from).unwrap_or_else(|| v.to_string()).trim().to_string();
    if x.3 == "text" {
        return if s.chars().count() <= 80 && !s.chars().any(char::is_control) { Ok(s) } else { Err("dài quá".into()) };
    }
    if let Some((a, b)) = x.3.split_once('-').and_then(|(a, b)| Some((a.parse::<u64>().ok()?, b.parse::<u64>().ok()?))) {
        return s.parse::<u64>().ok().filter(|n| (a..=b).contains(n)).map(|n| n.to_string()).ok_or(format!("{k} phải từ {a} đến {b}"));
    }
    if x.3.split('|').any(|o| o == s) { Ok(s) } else { Err(format!("{k} chỉ nhận {}", x.3)) }
}

/// null: back to the default. The old value
pub fn put(k: &str, v: Value) -> Result<Value, String> {
    let v = if v.is_null() { None } else { Some(check(k, &v)?) };
    let old = conf::get(k).map_or(Value::Null, Value::String);
    conf::set(&[(k, v)]);
    if let Some(f) = CHANGED.get() {
        f();
    }
    Ok(old)
}
/// the face looks again
pub static CHANGED: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

pub fn set(k: &str, v: Value) -> Result<Value, String> {
    let old = put(k, v)?;
    let now = text(k);
    act::note("DeskBot", &format!("cài đặt {k} = {now}"), "tự đổi", None, Some(json!({"kind": "config", "key": k, "old": old})));
    Ok(json!({"key": k, "value": now}))
}

pub fn local(t: i64) -> libc::tm {
    let t = t as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    tm
}
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
/// back to seconds; days beyond the month's end are the next month's
pub fn since(t: &libc::tm) -> i64 {
    let mut t = *t;
    unsafe { libc::mktime(&mut t) as i64 }
}
/// "2026-12-25 18:30, thứ sáu"
pub fn stamp(t: i64) -> String {
    let t = local(t);
    let day = ["chủ nhật", "thứ hai", "thứ ba", "thứ tư", "thứ năm", "thứ sáu", "thứ bảy"][t.tm_wday.clamp(0, 6) as usize];
    format!("{}-{:02}-{:02} {:02}:{:02}, {day}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min)
}
/// day/month hour:minute
pub fn clock(t: i64) -> String {
    let t = local(t);
    format!("{:02}/{:02} {:02}:{:02}", t.tm_mday, t.tm_mon + 1, t.tm_hour, t.tm_min)
}
pub fn hour() -> u32 {
    local(now()).tm_hour as u32
}
pub fn quiet() -> bool {
    within(local(now()).tm_hour as u64, num("quiet_from"), num("quiet_to"))
}
fn within(h: u64, a: u64, b: u64) -> bool {
    if a <= b { h >= a && h < b } else { h >= a || h < b }
}

// ---- taught ----------------------------------------------------------------------

const CUTS: &str = "shortcuts.json";

pub fn shortcuts() -> Value {
    conf::file(CUTS).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}
/// null: forget it
pub fn put_shortcut(name: &str, v: Value) -> Result<(), String> {
    let mut all = shortcuts();
    if v.is_null() {
        all.as_object_mut().unwrap().remove(name);
    } else {
        all[name] = v;
    }
    let path = conf::file(CUTS).ok_or("không ghi được")?;
    let new = path.with_extension("new");
    std::fs::write(&new, all.to_string()).and_then(|_| std::fs::rename(new, path)).map_err(|e| e.to_string())
}

const DOES: [(&str, &str); 16] = [("remind", "Nhắc"), ("torch", "Đèn pin"), ("media", "Nhạc trên điện thoại"), ("volume", "Âm lượng điện thoại"), ("say", "DeskBot hiện chữ"), ("wake", "Bật máy tính, cách"), ("phone", "Điện thoại"), ("setting", "Công tắc điện thoại"), ("tap", "Bấm trên điện thoại nút"), ("type", "Gõ trên điện thoại"), ("pc", "Máy tính"), ("v50s", "V50S"), ("j2", "J2"), ("claude", "Claude"), ("open_app", "Mở app trên điện thoại"), ("pc_app", "Mở app trên máy tính")];

/// the steps as the screen shows them, whether one needs a touch, whether one is dangerous
pub fn steps(v: &Value) -> Result<(String, bool, bool), String> {
    let a = v.as_array().filter(|a| !a.is_empty() && a.len() <= 12).ok_or("cần từ 1 đến 12 bước")?;
    let (mut touch, mut danger) = (false, false);
    let mut out = Vec::new();
    for s in a {
        let (d, val) = (s["do"].as_str().unwrap_or(""), s["value"].as_str().unwrap_or("").trim());
        let what = DOES.iter().find(|x| x.0 == d).ok_or_else(|| format!("bước phải là một trong: {}", DOES.map(|x| x.0).join(", ")))?.1;
        if val.is_empty() {
            return Err("có bước trống".into());
        }
        if d == "setting" {
            let (w, to) = val.split_once(' ').unwrap_or((val, ""));
            crate::phone::switch(w, to)?;
        }
        let good = match d {
            "torch" => matches!(val, "on" | "off"),
            "media" => matches!(val, "play" | "pause" | "next" | "previous"),
            "volume" => val.parse::<u32>().is_ok_and(|v| v <= 100),
            _ => true,
        };
        if !good {
            return Err(format!("{d}: không có {val} (torch: on, off; media: play, pause, next, previous; volume: 0-100)"));
        }
        touch |= d == "tap" && crate::phone::heavy(val);
        let rules = if d == "phone" { Some(act::Rules::Phone) } else { crate::place::find(d).map(|p| p.rules) };
        if let Some(rules) = rules {
            let (l, why) = if rules == act::Rules::Computer { classify(val) } else { act::judge(val, rules) };
            match l {
                Level::Never => return Err(format!("không nhận bước {val}: {why}")),
                Level::Danger => (touch, danger) = (true, true),
                Level::Change => touch = true,
                Level::Read => {}
            }
        }
        let p = s["project"].as_str().filter(|p| !p.is_empty()).map(|p| format!(" ({p})")).unwrap_or_default();
        out.push(format!("{what}{p}: {val}"));
    }
    Ok((out.join("\n"), touch, danger))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values() {
        assert_eq!(check("quiet_from", &json!("22")).unwrap(), "22");
        assert_eq!(check("talks", &json!(4)).unwrap(), "4");
        assert!(check("quiet_from", &json!(24)).is_err() && check("read_claude", &json!("loud")).is_err() && check("claude_model", &json!("a\nb")).is_err() && check("talks", &json!(2)).is_err());
        // the rules are nobody's setting, and neither is where the machines are
        for k in ["confirm", "guard", "level", "hold_seconds", "allow", "pc.at", "pc.host", "key", "ota", "ws_token"] {
            assert!(check(k, &json!(0)).is_err(), "{k}");
        }
        assert!(within(23, 23, 6) && within(3, 23, 6) && !within(6, 23, 6) && !within(12, 23, 6) && !within(5, 0, 0));
        for k in KEYS {
            check(k.0, &json!(k.1)).unwrap();
        }
    }

    #[test]
    fn taught() {
        assert_eq!(steps(&json!([{"do": "claude", "value": "xem lỗi", "project": "v50s"}, {"do": "pc", "value": "rm a"}])).unwrap(), ("Claude (v50s): xem lỗi\nMáy tính: rm a".into(), true, true));
        assert_eq!(steps(&json!([{"do": "open_app", "value": "zalo"}, {"do": "j2", "value": "uptime"}])).unwrap().1, false);
        assert_eq!(steps(&json!([{"do": "setting", "value": "wifi off"}, {"do": "tap", "value": "Phát"}, {"do": "phone", "value": "getprop ro.product.model"}])).unwrap().1, false);
        assert_eq!(steps(&json!([{"do": "tap", "value": "Gửi"}])).unwrap().1, true);
        for bad in [json!([{"do": "setting", "value": "wifi maybe"}]), json!([{"do": "phone", "value": "appops set org.cheip.deskbot X allow"}]), json!([]), json!([{"do": "x", "value": "a"}]), json!([{"do": "pc", "value": " "}]), json!([{"do": "v50s", "value": "sgdisk a"}]), json!("ls")] {
            assert!(steps(&bad).is_err(), "{bad}");
        }
    }
}
