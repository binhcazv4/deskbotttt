//! What it is told to remember, and what it does by itself: notes, reminders,
//! things that run at a time or when something happens. Nothing runs to watch
//! the clock: the phone wakes it for the next one (Clock.java).
use crate::{act, conf, own, tools};
use serde_json::{json, Value};
use std::sync::Mutex;

const NOTES: &str = "notes.json";
const AUTOS: &str = "autos.json";
static ONE: Mutex<()> = Mutex::new(());
/// when each of those that wait for a message ran last
static LAST: Mutex<std::collections::BTreeMap<i64, i64>> = Mutex::new(std::collections::BTreeMap::new());

fn load(name: &str) -> Vec<Value> {
    conf::file(name).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn save(name: &str, l: &[Value]) -> Result<(), String> {
    let path = conf::file(name).ok_or("không ghi được")?;
    let new = path.with_extension("new");
    std::fs::write(&new, Value::from(l.to_vec()).to_string()).and_then(|_| std::fs::rename(new, path)).map_err(|e| e.to_string())
}

/// small letters without accents: what was said and what was written are the same
pub fn flat(s: &str) -> String {
    let plain = |c: char| match c {
        'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ' | 'ẩ' | 'ẫ' | 'ậ' => 'a',
        'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => 'e',
        'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
        'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở' | 'ỡ' | 'ợ' => 'o',
        'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => 'u',
        'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
        'đ' => 'd',
        c => c,
    };
    s.chars().flat_map(char::to_lowercase).map(plain).filter(char::is_ascii_alphanumeric).collect()
}

// ---- when -----------------------------------------------------------------------

/// "2026-12-25 18:30", "18:30" (the next time it is that late), or as people
/// say it ("thứ sáu tuần sau 7h tối"); seconds since 1970
pub fn when(s: &str, now: i64) -> Result<i64, String> {
    // (only digits: that was meant to be exact, and is wrong)
    strict(s, now).or_else(|e| crate::when::when(s, now).filter(|w| s.chars().any(char::is_alphabetic) && !w.guess && w.at > now).map(|w| w.at).ok_or(e))
}
fn strict(s: &str, now: i64) -> Result<i64, String> {
    let bad = || "giờ phải là YYYY-MM-DD HH:MM hoặc HH:MM".to_string();
    let s = s.trim().replace('T', " ");
    let (day, clock) = match s.split_once(' ') {
        Some((d, c)) => (Some(d), c),
        None => (None, s.as_str()),
    };
    let nums = |s: &str, by: char| s.split(by).map(|p| p.trim().parse::<i32>().ok()).collect::<Option<Vec<_>>>();
    let c = nums(clock, ':').filter(|c| (2..=3).contains(&c.len()) && (0..24).contains(&c[0]) && (0..60).contains(&c[1])).ok_or_else(bad)?;
    let mut t = own::local(now);
    if let Some(d) = day {
        let d = nums(d, '-').filter(|d| d.len() == 3 && (2020..2100).contains(&d[0]) && (1..=12).contains(&d[1]) && (1..=31).contains(&d[2])).ok_or_else(bad)?;
        (t.tm_year, t.tm_mon, t.tm_mday) = (d[0] - 1900, d[1] - 1, d[2]);
    }
    (t.tm_hour, t.tm_min, t.tm_sec, t.tm_isdst) = (c[0], c[1], 0, -1);
    let at = own::since(&t);
    if day.is_none() && at <= now {
        t = own::local(now);
        (t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec, t.tm_isdst) = (t.tm_mday + 1, c[0], c[1], 0, -1);
        return Ok(own::since(&t));
    }
    Ok(at)
}

/// the same time on another day; days: 1 = Monday .. 7, empty: every day
fn after(at: i64, days: &[u64], now: i64) -> i64 {
    let mut t = own::local(at);
    loop {
        t.tm_mday += 1;
        t.tm_isdst = -1;
        let n = own::since(&t);
        t = own::local(n);
        let day = if t.tm_wday == 0 { 7 } else { t.tm_wday as u64 };
        if n > now && (days.is_empty() || days.contains(&day)) {
            return n;
        }
    }
}

fn days(v: &Value) -> Vec<u64> {
    v.as_array().into_iter().flatten().filter_map(Value::as_u64).filter(|d| (1..=7).contains(d)).collect()
}

fn next_id(l: &[Value]) -> u64 {
    l.iter().filter_map(|x| x["id"].as_u64()).max().unwrap_or(0) + 1
}

/// by its number or its words
fn pick(l: &[Value], a: &Value, key: &str) -> Result<usize, String> {
    if let Some(n) = a["id"].as_u64() {
        return l.iter().position(|x| x["id"] == n).ok_or(format!("không có số {n}"));
    }
    let q = flat(a["text"].as_str().or(a["query"].as_str()).unwrap_or(""));
    if q.is_empty() {
        return Err("id hoặc text?".into());
    }
    let m: Vec<usize> = (0..l.len()).filter(|n| flat(l[*n][key].as_str().unwrap_or("")).contains(&q)).collect();
    match m[..] {
        [n] => Ok(n),
        [] => Err("không thấy cái nào như vậy".into()),
        _ => Err(format!("có {} cái giống vậy, nói rõ số: {}", m.len(), m.iter().map(|n| format!("{} ({})", l[*n]["id"], l[*n][key].as_str().unwrap_or(""))).collect::<Vec<_>>().join(", "))),
    }
}

// ---- notes ------------------------------------------------------------------------

fn row(x: &Value) -> String {
    let again = x["repeat"].is_array() || x["each"].is_i64() || x["month"].is_i64();
    let due = x["due"].as_i64().map(|t| format!(" ⏰ {}{}", own::clock(t), if again { " (lặp lại)" } else { "" })).unwrap_or_default();
    let t = x["text"].as_str().unwrap_or("");
    let t = if t.len() > LONG { crate::scribe::title(t, x["t"].as_i64().unwrap_or(0)) } else { t.into() };
    format!("{}. {t}{due}", x["id"])
}

/// a note is only named in a list from so many bytes on; read by so many letters
const LONG: usize = 3000;
const PAGE: usize = 6000;

/// what is dictated (scribe.rs): one note, kept while it grows. Its number
pub fn long(id: Option<u64>, text: &str) -> Result<u64, String> {
    let _g = ONE.lock().unwrap();
    let mut l = load(NOTES);
    let id = match id.filter(|i| l.iter().any(|x| x["id"] == *i)) {
        Some(i) => {
            l.iter_mut().filter(|x| x["id"] == i).for_each(|x| x["text"] = json!(text));
            i
        }
        None => {
            let i = next_id(&l);
            l.push(json!({"id": i, "t": own::now(), "text": text}));
            i
        }
    };
    save(NOTES, &l)?;
    Ok(id)
}

pub fn note(a: &Value) -> Result<Value, String> {
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
    let now = own::now();
    let r = {
        let _g = ONE.lock().unwrap();
        let mut l = load(NOTES);
        match s("action").as_str() {
            "add" => {
                let text: String = s("text").chars().take(2000).collect();
                if text.is_empty() {
                    return Err("text?".into());
                }
                let due = match a["in_minutes"].as_f64().filter(|m| *m > 0.0) {
                    Some(m) => Some(now + (m * 60.0) as i64),
                    None if !s("at").is_empty() => Some(when(&s("at"), now)?),
                    None => None,
                };
                if due.is_some_and(|d| d <= now) {
                    return Err(format!("giờ đó đã qua; bây giờ là {}", own::stamp(now)));
                }
                let mut x = json!({"id": next_id(&l), "t": now, "text": text});
                if let Some(d) = due {
                    x["due"] = json!(d);
                    if a["repeat"].as_bool() == Some(true) || a["days"].is_array() {
                        x["repeat"] = json!(days(&a["days"]));
                    } else if let Some(s) = a["each"].as_i64() {
                        x["each"] = json!(s.max(60));
                    } else if let Some(d) = a["month"].as_i64().filter(|d| (1..=31).contains(d)) {
                        x["month"] = json!(d);
                    }
                }
                let say = row(&x);
                l.push(x);
                save(NOTES, &l)?;
                json!({"saved": say})
            }
            "delete" => {
                // (a time that was typed: whatever is due then)
                if let Some(at) = a["at"].as_i64() {
                    let Some(n) = l.iter().position(|x| x["due"].as_i64().is_some_and(|d| (d - at).abs() < 60)) else { drop(_g); return drop_auto(at) };
                    let x = l.remove(n);
                    save(NOTES, &l)?;
                    drop(_g);
                    arm();
                    return Ok(json!({"deleted": row(&x)}));
                }
                let n = match pick(&l, a, "text") {
                    // ("khi về nhà nhắc t tưới cây" waits among what it does by itself)
                    Err(e) if a["id"].is_null() => { drop(_g); return forget(a).ok_or(e) }
                    n => n?,
                };
                let x = l.remove(n);
                save(NOTES, &l)?;
                json!({"deleted": row(&x)})
            }
            "read" => {
                act::unlocked()?;
                let x = &l[pick(&l, a, "text")?];
                let (t, from) = (x["text"].as_str().unwrap_or(""), a["from"].as_u64().unwrap_or(0) as usize);
                let part: String = t.chars().skip(from).take(PAGE).collect();
                let more = (from + PAGE < t.chars().count()).then(|| from + PAGE);
                act::card("DeskBot", &format!("ghi chú số {}", x["id"]), &part.chars().take(1100).collect::<String>(), "ok");
                json!({"text": part, "more_from": more})
            }
            "edit" => {
                let n = pick(&l, &json!({"id": a["id"]}), "text")?;
                l[n]["text"] = json!(s("text"));
                save(NOTES, &l)?;
                json!({"saved": row(&l[n])})
            }
            _ => {
                // (whoever holds a locked phone does not read them)
                act::unlocked()?;
                let q = flat(&s("query"));
                let rows: Vec<String> = l.iter().rev().filter(|x| q.is_empty() || flat(x["text"].as_str().unwrap_or("")).contains(&q)).take(40).map(row).collect();
                act::card("DeskBot", "ghi chú", &if rows.is_empty() { "chưa có gì".into() } else { rows.join("\n") }, "ok");
                json!({"notes": rows, "now": own::stamp(now)})
            }
        }
    };
    arm();
    Ok(r)
}

/// one more, from an offer that was taken
pub fn add(at: i64, text: &str) -> Result<Value, String> {
    note(&json!({"action": "add", "text": text, "at": own::stamp(at)[..16]}))
}
/// what is due in this time
pub fn between(from: i64, to: i64) -> Vec<(i64, String)> {
    let _g = ONE.lock().unwrap();
    load(NOTES).iter().filter_map(|x| Some((x["due"].as_i64().filter(|d| (from..to).contains(d))?, x["text"].as_str()?.to_string()))).collect()
}

/// what it does by itself in this time, once
pub fn soon(from: i64, to: i64) -> Vec<(i64, String)> {
    load(AUTOS).iter().filter(|x| x["once"] == true).filter_map(|x| Some((x["due"].as_i64().filter(|d| (from..to).contains(d))?, format!("t {}", x["name"].as_str()?)))).collect()
}
fn drop_auto(at: i64) -> Result<Value, String> {
    let _g = ONE.lock().unwrap();
    let mut l = load(AUTOS);
    let n = l.iter().position(|x| x["due"].as_i64().is_some_and(|d| (d - at).abs() < 60)).ok_or("lúc đó đâu có hẹn gì")?;
    let x = l.remove(n);
    save(AUTOS, &l)?;
    drop(_g);
    arm();
    Ok(json!({"deleted": x["name"]}))
}
/// the one reminder that waits for something to happen, by its words
fn forget(a: &Value) -> Option<Value> {
    let _g = ONE.lock().unwrap();
    let mut l = load(AUTOS);
    let n = pick(&l, a, "name").ok().filter(|n| l[*n]["steps"][0]["do"] == "remind")?;
    let x = l.remove(n);
    save(AUTOS, &l).ok()?;
    Some(json!({"deleted": x["name"]}))
}
/// "khi về nhà nhắc t tưới cây": it rings when that happens, the next time or
/// each time
pub fn waits(e: &str, what: &str, once: bool) -> Result<(), String> {
    act::unlocked()?;
    let _g = ONE.lock().unwrap();
    let mut l = load(AUTOS);
    if l.len() > 60 {
        return Err("nhiều hẹn quá rồi, bỏ bớt đi".into());
    }
    let what: String = what.chars().take(200).collect();
    l.push(json!({"id": next_id(&l), "name": format!("nhắc {what}"), "event": e, "once": once, "steps": [{"do": "remind", "value": what}]}));
    save(AUTOS, &l)
}
/// what waits like that: "khi về tới nhà nhắc tưới cây"
pub fn waiting() -> Vec<String> {
    let _g = ONE.lock().unwrap();
    load(AUTOS).iter().filter(|x| x["steps"][0]["do"] == "remind").filter_map(|x| Some(format!("{} {}", EVENTS.iter().find(|e| x["event"] == e.0)?.1, x["name"].as_str()?))).collect()
}
/// Typed by whoever holds the phone, harmless, once: no touch for that. (What
/// the AI wants to happen by itself asks for one, see `auto`)
pub fn once(at: i64, name: &str, steps: Value) -> Result<(), String> {
    act::unlocked()?;
    if own::steps(&steps)?.1 {
        return Err("việc đó phải có người chạm mới làm, không hẹn được".into());
    }
    let _g = ONE.lock().unwrap();
    let mut l = load(AUTOS);
    if l.len() > 60 {
        return Err("nhiều hẹn quá rồi, bỏ bớt đi".into());
    }
    l.push(json!({"id": next_id(&l), "name": name.chars().take(60).collect::<String>(), "due": at, "once": true, "steps": steps}));
    save(AUTOS, &l)?;
    drop(_g);
    arm();
    Ok(())
}

/// the note that answers a question
pub fn best(q: &str) -> Option<String> {
    let _g = ONE.lock().unwrap();
    load(NOTES).iter().rev().filter_map(|x| x["text"].as_str().filter(|t| t.len() < 1500).map(|t| (crate::mind::fit(t, q), t))).filter(|x| x.0 > 0.74).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1.to_string())
}

// ---- by itself ----------------------------------------------------------------------

pub const EVENTS: [(&str, &str); 9] = [
    ("charging", "khi cắm sạc"),
    ("unplugged", "khi rút sạc"),
    ("battery_low", "khi sắp hết pin"),
    ("battery_full", "khi pin đầy"),
    ("headphones", "khi nối tai nghe"),
    ("headphones_off", "khi rút tai nghe"),
    ("morning", "lần mở khoá đầu tiên buổi sáng"),
    ("home", "khi về tới nhà"),
    ("notice", "khi có thông báo"),
];

/// is there one that does this already?
pub fn has_auto(what: &str, value: &str) -> bool {
    load(AUTOS).iter().any(|x| x["shortcut"] == value && what == "shortcut" || x["steps"].as_array().into_iter().flatten().any(|s| s["do"] == what && s["value"] == value))
}
/// those that wait for this event
pub fn ran(e: &str) {
    let hit: Vec<Value> = {
        let _g = ONE.lock().unwrap();
        let mut l = load(AUTOS);
        let hit: Vec<Value> = l.iter().filter(|x| x["event"] == e && e != "notice").cloned().collect();
        // (what was wanted once has happened)
        if hit.iter().any(|x| x["once"] == true) {
            l.retain(|x| x["event"] != e || x["once"] != true);
            let _ = save(AUTOS, &l);
        }
        hit
    };
    hit.iter().for_each(run);
}

pub fn auto(a: &Value) -> Result<Value, String> {
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
    let now = own::now();
    let what = |x: &Value| {
        let w = match x["due"].as_i64() {
            Some(d) if x["once"] == true => format!("lúc {}", own::clock(d)),
            Some(d) => format!("lúc {}{}", &own::clock(d)[6..], x["repeat"].as_array().filter(|d| !d.is_empty()).map_or(" mỗi ngày".into(), |d| format!(", thứ {}", d.iter().map(|d| d.as_u64().map_or(0, |d| d + 1).to_string().replace('8', "CN")).collect::<Vec<_>>().join(" ")))),
            None => EVENTS.iter().find(|e| x["event"] == e.0).map_or("", |e| e.1).to_string() + &x["from"].as_str().map_or(String::new(), |f| format!(" của {f}")),
        };
        format!("{}. {}: {w}{}", x["id"], x["name"].as_str().unwrap_or(""), if x["once"] == true { ", một lần" } else { "" })
    };
    match s("action").as_str() {
        "add" => {
            let mut x = json!({});
            if let Some(e) = EVENTS.iter().find(|e| e.0 == s("event")) {
                x["event"] = json!(e.0);
                if e.0 == "notice" {
                    if flat(&s("from")).len() < 2 {
                        return Err("from? (tên app hoặc người, thông báo của ai)".into());
                    }
                    x["from"] = json!(s("from").chars().take(60).collect::<String>());
                } else if a["once"] == true {
                    x["once"] = json!(true);
                }
            } else {
                x["due"] = json!(when(&s("at"), now).map_err(|e| format!("cần at hoặc event; {e}"))?);
                x["repeat"] = json!(days(&a["days"]));
            }
            // its steps are kept here as they were shown: a shortcut that is taught anew changes nothing
            let steps = match (a["steps"].is_array(), s("shortcut")) {
                (true, _) => a["steps"].clone(),
                (_, n) => tools::shortcut_steps(&n)?.1,
            };
            let (text, _, danger) = own::steps(&steps)?;
            if danger {
                return Err("có bước nguy hiểm: việc đó phải có người giữ nút, không tự chạy được".into());
            }
            x["steps"] = steps;
            if !s("shortcut").is_empty() {
                x["shortcut"] = json!(s("shortcut"));
            }
            x["name"] = json!(if s("name").is_empty() { s("shortcut") } else { s("name") }.chars().take(60).collect::<String>());
            x["id"] = json!(next_id(&load(AUTOS)));
            act::confirm("Tự động", &what(&x), &text, "từ nay tự chạy, không hỏi lại", false)?;
            let _g = ONE.lock().unwrap();
            let mut l = load(AUTOS);
            x["id"] = json!(next_id(&l));
            let say = what(&x);
            l.push(x);
            save(AUTOS, &l)?;
            drop(_g);
            arm();
            Ok(json!({"saved": say}))
        }
        "delete" => {
            let g = ONE.lock().unwrap();
            let mut l = load(AUTOS);
            let x = l.remove(pick(&l, &json!({"id": a["id"], "text": a["name"]}), "name")?);
            save(AUTOS, &l)?;
            drop(g);
            arm();
            Ok(json!({"deleted": what(&x)}))
        }
        _ => Ok(json!({"automations": load(AUTOS).iter().map(what).collect::<Vec<_>>()})),
    }
}

/// the phone wakes us for the next one
fn arm() {
    let next = [NOTES, AUTOS].iter().flat_map(|f| load(f)).filter_map(|x| x["due"].as_i64()).min().unwrap_or(0);
    if let Some(h) = tools::HANDS.get() {
        let _ = h.act(&json!({"a": "clock", "ms": next * 1000}));
    }
}

/// what is due is taken out, or put to its next time
fn due(name: &str, now: i64) -> Vec<Value> {
    let _g = ONE.lock().unwrap();
    let mut l = load(name);
    let (mut out, mut moved) = (Vec::new(), false);
    l.retain_mut(|x| {
        let Some(d) = x["due"].as_i64().filter(|d| *d <= now + 1) else { return true };
        // ("mỗi 2 tiếng" is not meant for the night)
        if let Some(s) = x["each"].as_i64() {
            if !own::quiet() {
                out.push(x.clone());
            }
            x["due"] = json!(d + ((now - d).max(0) / s.max(60) + 1) * s.max(60));
            moved = true;
            return true;
        }
        out.push(x.clone());
        if let Some(m) = x["month"].as_u64() {
            x["due"] = json!(crate::when::again(d, crate::when::Every::Month(m as u32), now));
            return true;
        }
        if !x["repeat"].is_array() {
            // (a note stays, without its time; what was to happen once has happened)
            x.as_object_mut().unwrap().remove("due");
            return name == NOTES;
        }
        x["due"] = json!(after(d, &days(&x["repeat"]), now));
        true
    });
    if moved || !out.is_empty() {
        let _ = save(name, &l);
    }
    out
}

fn run(x: &Value) {
    let name = x["name"].as_str().unwrap_or("");
    let r = tools::steps(&x["steps"]);
    act::note("DeskBot", &format!("tự động: {name}"), if r.iter().any(|r| r["error"].is_string()) { "lỗi" } else { "tự chạy" }, None, None);
    if let Some(e) = r.iter().find_map(|r| r["error"].as_str()) {
        say(&format!("Việc tự động \"{name}\" bị lỗi: {e}"));
    }
}

fn say(t: &str) {
    if let Some(h) = tools::HANDS.get() {
        h.face(&format!("@NOTE {}", t.replace('\n', " ")));
    }
}

/// Something happened: "start", "clock", "charging", .., "notice {..}"
pub fn event(e: &str) {
    let now = own::now();
    if let Some(n) = e.strip_prefix("notice ") {
        let v: Value = serde_json::from_str(n).unwrap_or_default();
        let app = flat(v["app"].as_str().unwrap_or(""));
        let told = own::text("tell_apps").split(',').map(flat).any(|a| !a.is_empty() && app.contains(&a));
        if told && !own::quiet() {
            say(&format!("{} · {}: {}", v["app"].as_str().unwrap_or(""), v["title"].as_str().unwrap_or(""), v["text"].as_str().unwrap_or("").chars().take(160).collect::<String>()));
        } else {
            crate::wits::message(&v);
        }
        let from = format!("{app} {}", flat(v["title"].as_str().unwrap_or("")));
        for x in load(AUTOS).iter().filter(|x| x["event"] == "notice" && x["from"].as_str().is_some_and(|f| from.contains(&flat(f)))) {
            // (twenty messages in a row are one)
            let id = x["id"].as_i64().unwrap_or(0);
            let mut last = LAST.lock().unwrap();
            let old = last.insert(id, now);
            drop(last);
            if old.is_none_or(|t| now - t > 60) {
                run(x);
            }
        }
        return;
    }
    // (another app, by the user's finger: Share.java)
    if let Some(v) = e.strip_prefix("shared ") {
        return crate::eye::given(&serde_json::from_str(v).unwrap_or_default());
    }
    if e == "charging" {
        if let Some(h) = tools::HANDS.get() {
            h.face("@SHOW delicious");
        }
    }
    if !matches!(e, "start" | "clock") {
        crate::wits::happened(e);
    }
    if matches!(e, "start" | "clock") {
        for x in due(NOTES, now) {
            let t = x["text"].as_str().unwrap_or("");
            let late = now - x["due"].as_i64().unwrap_or(now) > 120;
            if let Some(h) = tools::HANDS.get() {
                let _ = h.act(&json!({"a": "ring", "title": if late { "Nhắc (trễ)" } else { "Nhắc" }, "text": t}));
            }
            say(&format!("⏰ {t}"));
        }
        for x in due(AUTOS, now) {
            // (what was missed for long while the phone was off is not made up for)
            if now - x["due"].as_i64().unwrap_or(now) < 900 {
                run(&x);
            }
        }
        arm();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        let t = when("2026-12-25 18:30", 0).unwrap();
        assert_eq!(own::stamp(t), "2026-12-25 18:30, thứ sáu");
        // later today, or tomorrow
        assert_eq!(when("18:31", t).unwrap(), t + 60);
        assert_eq!(own::stamp(when("18:30", t).unwrap()), "2026-12-26 18:30, thứ bảy");
        assert_eq!(own::stamp(when("2026-12-31T07:05", t).unwrap()), "2026-12-31 07:05, thứ năm");
        for bad in ["", "25:00", "18", "2026-13-01 10:00", "mai", "2026-12-25"] {
            assert!(when(bad, t).is_err(), "{bad}");
        }
        assert_eq!(own::stamp(when("thứ sáu tuần sau 7h tối", t).unwrap()), "2027-01-01 19:00, thứ sáu");
        assert_eq!(when("10 phút nữa", t).unwrap(), t + 600);
        assert_eq!(own::stamp(after(t, &[], t)), "2026-12-26 18:30, thứ bảy");
        assert_eq!(own::stamp(after(t, &[1, 7], t)), "2026-12-27 18:30, chủ nhật");
        // it was off for a while
        assert_eq!(own::stamp(after(t, &[5], t + 9 * 86400)), "2027-01-08 18:30, thứ sáu");
        assert_eq!(flat("Mua SỮA, đường!"), "muasuaduong");
    }

    #[test]
    fn kept_and_due() {
        let dir = std::env::temp_dir().join(format!("deskbot-notes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        note(&json!({"action": "add", "text": "mua sữa"})).unwrap();
        note(&json!({"action": "add", "text": "gọi mẹ", "in_minutes": 5})).unwrap();
        note(&json!({"action": "add", "text": "uống thuốc", "at": "08:00", "repeat": true})).unwrap();
        assert!(note(&json!({"action": "add", "text": "x", "at": "2021-01-01 10:00"})).unwrap_err().contains("đã qua"));
        let l = note(&json!({"action": "list", "query": "sua"})).unwrap().to_string();
        assert!(l.contains("mua sữa") && !l.contains("gọi mẹ"), "{l}");
        // nothing yet, then the one; the daily one comes again
        let now = own::now();
        assert!(due(NOTES, now).is_empty());
        assert_eq!(due(NOTES, now + 301).iter().filter(|x| x["text"] == "gọi mẹ").count(), 1);
        assert!(due(NOTES, now + 302).iter().all(|x| x["text"] != "gọi mẹ"));
        assert!(due(NOTES, now + 86400 * 3).iter().any(|x| x["text"] == "uống thuốc"));
        let d = load(NOTES).iter().find(|x| x["text"] == "uống thuốc").unwrap()["due"].as_i64().unwrap();
        assert!(d > now + 86400 * 3 && d <= now + 86400 * 4 + 3600);
        assert!(note(&json!({"action": "delete", "text": "u"})).unwrap_err().contains("giống vậy"));
        note(&json!({"action": "delete", "text": "MUA sua"})).unwrap();
        note(&json!({"action": "edit", "id": 2, "text": "gọi ba"})).unwrap();
        assert!(load(NOTES).len() == 2 && load(NOTES)[0]["text"] == "gọi ba");
        // every two hours, except in the night; on a day of each month
        let at = own::stamp(now + 600)[..16].to_string();
        note(&json!({"action": "add", "text": "uống nước", "at": at, "each": 7200})).unwrap();
        note(&json!({"action": "add", "text": "tiền nhà", "at": at, "month": 5})).unwrap();
        let next = |t: &str| load(NOTES).iter().find(|x| x["text"] == t).unwrap()["due"].as_i64().unwrap();
        let first = next("uống nước");
        let l = due(NOTES, now + 601);
        assert_eq!(l.iter().any(|x| x["text"] == "uống nước"), !own::quiet());
        assert!(l.iter().any(|x| x["text"] == "tiền nhà") && next("uống nước") == first + 7200 && own::local(next("tiền nhà")).tm_mday == 5);
        // (the phone was off for a day: once, not twelve times)
        due(NOTES, first + 7200 * 12 + 60);
        assert_eq!(next("uống nước"), first + 7200 * 13);
        for t in ["uong nuoc", "tien nha"] {
            note(&json!({"action": "delete", "text": t})).unwrap();
        }
        // it waits for something to happen: once, or each time
        waits("home", "tưới cây", true).unwrap();
        waits("charging", "rút sớm", false).unwrap();
        assert_eq!(waiting(), ["khi về tới nhà nhắc tưới cây", "khi cắm sạc nhắc rút sớm"]);
        ran("unplugged");
        ran("charging");
        assert_eq!(waiting().len(), 2);
        ran("home");
        assert_eq!(waiting(), ["khi cắm sạc nhắc rút sớm"]);
        note(&json!({"action": "delete", "text": "rút sớm"})).unwrap();
        assert!(load(AUTOS).is_empty() && note(&json!({"action": "delete", "text": "rút sớm"})).is_err());

        // by itself: only after a touch, and never what is dangerous
        let steps = json!([{"do": "setting", "value": "dnd on"}, {"do": "open_app", "value": "spotify"}]);
        assert!(auto(&json!({"action": "add", "at": "23:00", "steps": [{"do": "phone", "value": "reboot"}]})).unwrap_err().contains("nguy hiểm"));
        assert!(auto(&json!({"action": "add", "steps": steps})).is_err());
        let t = std::thread::spawn({
            let steps = steps.clone();
            move || auto(&json!({"action": "add", "name": "đi ngủ", "at": "23:00", "days": [1, 7], "steps": steps}))
        });
        let (id, a) = act::tests::wait_open();
        assert!(a.text.contains("dnd on") && a.title.contains("23:00, thứ 2 CN"), "{} {}", a.title, a.text);
        act::tests::touch(json!({"id": id, "r": "yes"}));
        t.join().unwrap().unwrap();
        assert!(auto(&json!({"action": "list"})).unwrap().to_string().contains("đi ngủ"));
        auto(&json!({"action": "delete", "name": "di ngu"})).unwrap();
        assert!(load(AUTOS).is_empty());
        // for a message it must be said whose
        assert!(auto(&json!({"action": "add", "event": "notice", "steps": [{"do": "say", "value": "Mẹ nhắn kìa"}]})).unwrap_err().contains("from"));
        let t = std::thread::spawn(|| auto(&json!({"action": "add", "name": "mẹ nhắn", "event": "notice", "from": "Mẹ", "steps": [{"do": "say", "value": "Mẹ nhắn kìa"}]})));
        let (id, a) = act::tests::wait_open();
        assert!(a.title.contains("khi có thông báo của Mẹ") && a.text.contains("Mẹ nhắn kìa"), "{} {}", a.title, a.text);
        act::tests::touch(json!({"id": id, "r": "yes"}));
        t.join().unwrap().unwrap();
        assert!(has_auto("say", "Mẹ nhắn kìa") && !has_auto("say", "x"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
