//! MCP over the Xiaozhi WebSocket: the server's LLM calls these tools.
//! What changes something is shown on the eyes and waits for a touch (act.rs,
//! the rules are in guard.rs). sudo on the computer also needs the password
//! typed on the phone (MORPH face): it goes over SSH only.
//! Tools run on their own thread: the conversation goes on meanwhile.
use super::*;

const BL: &str = "/sys/class/backlight/panel";


/// /data/deskbot/pc: "host=user@ip", "mac=aa:bb:..", "key=/root/.ssh/pc_agent" lines;
/// "name=computer.local" finds it again when the router gave it another address,
/// "alias=NAME" is the known_hosts entry that has to match, whatever the address
pub fn pc_conf(k: &str) -> Option<String> {
    rd("pc").lines().find_map(|l| l.strip_prefix(&format!("{k}=")).map(|v| v.trim().to_string())).filter(|v| !v.is_empty())
}

/// when the computer last answered, and when it was last not found
static SEEN: std::sync::Mutex<(Option<Instant>, Option<Instant>)> = std::sync::Mutex::new((None, None));

/// user@address. Looked at before a command goes out and never after: a command
/// that may have started is not sent a second time
fn pc_host() -> String {
    use std::net::{TcpStream, ToSocketAddrs};
    let host = pc_conf("host").unwrap_or_default();
    let Some(name) = pc_conf("name") else { return host };
    let recent = |t: Option<Instant>| t.is_some_and(|t| t.elapsed() < Duration::from_secs(60));
    let mut seen = SEEN.lock().unwrap();
    if recent(seen.0) || recent(seen.1) { return host; }
    let up = |h: &str| (h, 22).to_socket_addrs().ok().and_then(|mut a| a.find(|a| a.is_ipv4() && TcpStream::connect_timeout(a, Duration::from_millis(1500)).is_ok()));
    let (user, ip) = host.split_once('@').unwrap_or(("root", &host));
    if up(ip).is_some() { seen.0 = Some(Instant::now()); return host; }
    let Some(a) = up(&name) else { seen.1 = Some(Instant::now()); return host };
    let new = format!("{user}@{}", a.ip());
    let conf: String = rd("pc").lines().map(|l| if l.starts_with("host=") { format!("host={new}\n") } else { format!("{l}\n") }).collect();
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::write("pc.new", conf).and_then(|_| std::fs::set_permissions("pc.new", std::fs::Permissions::from_mode(0o600))).and_then(|_| std::fs::rename("pc.new", "pc"));
    log("pc: found at another address");
    seen.0 = Some(Instant::now());
    new
}

/// the PC agent with one verb
pub fn pc_cmd(verb: &str) -> Command {
    let key = pc_conf("key").unwrap_or("/root/.ssh/pc_agent".into());
    let mut c = Command::new("ssh");
    c.args(["-o", "BatchMode=yes", "-o", "ConnectTimeout=3", "-i", &key]);
    if let Some(a) = pc_conf("alias") { c.args(["-o", &format!("HostKeyAlias={a}"), "-o", "StrictHostKeyChecking=yes"]); }
    c.args([&pc_host(), verb]);
    c
}

/// runs "list" or "run NAME ARG" through the restricted key; the PC decides what exists
pub fn pc_ssh(cmd: &str) -> Result<String, String> {
    pc_conf("host").ok_or("no host in /data/deskbot/pc")?;
    let o = pc_cmd(cmd)
        .stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if o.status.success() { Ok(text) } else if o.status.code() == Some(255) { Err("máy tính không kết nối được (đang tắt?)".into()) } else { Err(text) }
}

/// a verb of the PC agent with text on its stdin: (output, exit code)
fn pc_ssh_in(verb: &str, input: &str) -> Result<(String, i32), String> {
    use std::io::Write as _;
    pc_conf("host").ok_or("no host in pc")?;
    let mut c = pc_cmd(verb)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    if let Some(mut i) = c.stdin.take() { let _ = i.write_all(input.as_bytes()); }
    let o = c.wait_with_output().map_err(|e| e.to_string())?;
    let code = o.status.code().unwrap_or(1);
    if code == 255 { return Err("máy tính không kết nối được (đang tắt?)".into()); }
    Ok((String::from_utf8_lossy(&o.stdout).trim().to_string(), code))
}

/// the face asks for the password; None when cancelled, not typed in 90 s,
/// or the face cannot ask (only the MORPH face can)
fn ask_password(what: &str) -> Option<String> {
    if std::env::var("DESKBOT_FACE").as_deref() != Ok("morph") { return None; }
    *PASS.0.lock().unwrap() = None;
    let short: String = what.chars().take(80).collect();
    face_send(&format!("@PASS Máy tính cần mật khẩu sudo: {short}"));
    let g = PASS.0.lock().unwrap();
    let (mut g, _) = PASS.1.wait_timeout_while(g, Duration::from_secs(90), |p| p.is_none()).unwrap();
    let p = g.take().flatten();
    drop(g);
    face_send("@PASSEND");
    p
}

const PC: &str = "Máy tính";

/// already allowed: runs it on the computer
fn pc_run(cmd: &str) -> Result<Value, String> {
    act::card(PC, cmd, "", "run");
    let r = pc_sudo(cmd);
    match r {
        Ok(out) => {
            let code = out.rsplit("[exit ").next().and_then(|c| c.trim_end().trim_end_matches(']').parse().ok());
            Ok(act::finish(PC, cmd, out.rsplit_once("[exit ").map_or(out.as_str(), |x| x.0).trim_end().to_string(), code))
        }
        Err(e) => { act::card(PC, cmd, &e, "fail"); act::note(PC, cmd, &e, None, None); Err(e) }
    }
}

fn pc_sudo(cmd: &str) -> Result<String, String> {
    let (out, code) = pc_ssh_in("sh", cmd)?;
    if code != 3 || !out.contains("NEED_SUDO_PASSWORD") { return Ok(out); }
    for _ in 0..2 {
        let Some(pw) = ask_password(cmd) else {
            return Err("lệnh cần sudo nhưng không có mật khẩu (người dùng huỷ hoặc không nhập)".into());
        };
        let (out, code) = pc_ssh_in("sh-pass", &format!("{pw}\n{cmd}"))?;
        // a wrong password: ask once more
        if code == 3 || out.contains("incorrect password") || out.contains("Sorry, try again") { continue; }
        return Ok(out);
    }
    Err("mật khẩu sudo sai".into())
}

/// taught by the user: all steps on one screen, one touch
fn shortcut_run(name: &str) -> Result<Value, String> {
    let all = own::shortcuts();
    let q = name.trim().to_lowercase();
    let (k, v) = all.as_object().and_then(|m| m.iter().find(|(k, _)| k.to_lowercase() == q).or_else(|| m.iter().find(|(k, _)| !q.is_empty() && k.to_lowercase().contains(&q))))
        .ok_or_else(|| format!("chưa có lệnh tắt {name}"))?;
    let (text, danger) = own::steps(v)?;
    // only looking and opening: no touch
    if v.as_array().into_iter().flatten().any(|s| matches!(s["do"].as_str(), Some("phone" | "pc")) && guard::classify(s["value"].as_str().unwrap_or("")).0 != guard::Level::Read) {
        act::confirm("Lệnh tắt", k, &text, if danger { "có bước nguy hiểm" } else { "" }, danger)?;
    }
    let mut out = Vec::new();
    for s in v.as_array().into_iter().flatten() {
        let val = s["value"].as_str().unwrap_or("");
        let r = match s["do"].as_str().unwrap_or("") {
            "phone" => act::run_here(val),
            "pc" => pc_run(val),
            "claude" => claude::start(s["project"].as_str().unwrap_or(""), "", val, false),
            "open_app" => act::shell(json!({"a": "open", "name": val})),
            _ => pc_ssh(&format!("open {}", app_name(val))).map(|o| json!(o)),
        };
        match r { Ok(v) => out.push(v), Err(e) => { out.push(json!({"error": e, "stopped_at": val})); break; } }
    }
    Ok(json!({"done": k, "results": out}))
}

fn app_name(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric() || " ._+-".contains(*c)).take(80).collect() }

/// command list, fresh when the PC answers, else the last one seen
fn pc_commands() -> Vec<(String, String)> {
    let text = match pc_ssh("list") {
        Ok(t) => { let _ = std::fs::write("pc-commands", &t); t }
        Err(_) => rd("pc-commands"),
    };
    text.lines().filter_map(|l| {
        let mut c = l.split('\t');
        let (n, d) = (c.next()?, c.next()?);
        Some((n.to_string(), if c.next() == Some("confirm") { format!("{d} (người dùng chạm xác nhận trên điện thoại)") } else { d.to_string() }))
    }).collect()
}

/// a verb of the PC agent whose stdout is bytes (the screen JPEG)
fn pc_raw(verb: &str) -> Result<Vec<u8>, String> {
    pc_conf("host").ok_or("no host in pc")?;
    let o = pc_cmd(verb)
        .stdin(Stdio::null()).stderr(Stdio::null()).output().map_err(|e| e.to_string())?;
    if o.status.code() == Some(255) { return Err("máy tính không kết nối được (đang tắt?)".into()); }
    if !o.status.success() || o.stdout.is_empty() { return Err("không chụp được màn hình máy tính".into()); }
    Ok(o.stdout)
}

/// the server's image explainer (initialize.capabilities.vision): url, token
pub static VISION: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

fn explain(jpeg: &[u8], question: &str) -> Result<String, String> {
    let (url, token) = VISION.lock().unwrap().clone().ok_or("no vision")?;
    let (mac, uid) = device_ids();
    let b = "----deskbot7MA4YWxkTrZu0gW";
    let mut body = Vec::with_capacity(jpeg.len() + 512);
    body.extend_from_slice(format!("--{b}\r\nContent-Disposition: form-data; name=\"question\"\r\n\r\n{question}\r\n").as_bytes());
    body.extend_from_slice(format!("--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"screen.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n").as_bytes());
    body.extend_from_slice(jpeg);
    body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    let mut r = ureq::post(&url).timeout(Duration::from_secs(30))
        .set("Device-Id", &mac).set("Client-Id", &uid)
        .set("Content-Type", &format!("multipart/form-data; boundary={b}"));
    if !token.is_empty() {
        let t = token.strip_prefix("Bearer ").unwrap_or(&token);
        r = r.set("Authorization", &format!("Bearer {t}"));
    }
    let v: Value = r.send_bytes(&body).map_err(|e| format!("vision: {e}"))?.into_json().map_err(|e| format!("vision: {e}"))?;
    if v["success"].as_bool() == Some(false) { return Err(format!("vision: {}", v["message"])); }
    Ok(v["text"].as_str().map(String::from).unwrap_or_else(|| v.to_string()))
}

/// what is on the computer's screen: the server's vision model when it has
/// one, the screen's text (OCR) when the PC has tesseract, and the windows
fn pc_look(question: &str) -> Result<Value, String> {
    let windows = pc_ssh("windows")?;
    let mut r = json!({"windows": windows});
    let q = if question.trim().is_empty() { "Mô tả ngắn gọn màn hình máy tính này: đang mở gì, có lỗi hay thông báo gì quan trọng." } else { question };
    if VISION.lock().unwrap().is_some() {
        match pc_raw("screen").and_then(|j| explain(&j, q)) {
            Ok(t) => { r["screen"] = json!(t); return Ok(r); }
            Err(e) => { log(&format!("look: {e}")); r["vision_error"] = json!(e); }
        }
    }
    match pc_ssh("screen-text") {
        Ok(t) => { r["screen_text"] = json!(t); }
        Err(e) if e.contains("NO_OCR") => { r["note"] = json!("chỉ có danh sách cửa sổ (máy chủ không có vision, PC chưa cài tesseract)"); }
        Err(e) => { r["note"] = json!(e); }
    }
    Ok(r)
}

/// work modes, fresh when the PC answers, else the last list seen
fn pc_modes() -> Vec<(String, String)> {
    let text = match pc_ssh("modes") {
        Ok(t) => { let _ = std::fs::write("pc-modes", &t); t }
        Err(_) => rd("pc-modes"),
    };
    text.lines().filter_map(|l| { let mut c = l.split('\t'); Some((c.next()?.to_string(), c.next()?.to_string())) }).collect()
}

fn word(s: &str, n: usize) -> String { s.chars().filter(|c| c.is_alphanumeric() || "._+-".contains(*c)).take(n).collect() }

fn wake() -> Result<Value, String> {
    let mac = pc_conf("mac").ok_or("no mac in /data/deskbot/pc")?;
    let b: Vec<u8> = mac.split(':').filter_map(|h| u8::from_str_radix(h, 16).ok()).collect();
    if b.len() != 6 { return Err("bad mac".into()); }
    let mut pkt = vec![0xffu8; 6];
    for _ in 0..16 { pkt.extend_from_slice(&b); }
    let s = std::net::UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    s.set_broadcast(true).map_err(|e| e.to_string())?;
    let bc = pc_conf("broadcast").unwrap_or("255.255.255.255".into());
    for _ in 0..3 {
        for port in [9, 7] { let _ = s.send_to(&pkt, (bc.as_str(), port)); }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(json!({"sent": true, "note": "máy tính cần khoảng 20-60 giây để khởi động"}))
}

fn rd(p: &str) -> String { std::fs::read_to_string(p).unwrap_or_default().trim().to_string() }

fn tools() -> Value {
    let mut t = base_tools();
    if act::morph() { t.as_array_mut().unwrap().extend(own_tools()); }
    let cmds = pc_commands();
    if pc_conf("mac").is_some() {
        t.as_array_mut().unwrap().push(json!({"name": "self.pc.wake",
            "description": "Bật máy tính (PC) bằng Wake-on-LAN khi nó đang tắt hoặc ngủ.",
            "inputSchema": {"type": "object", "properties": {}, "required": []}}));
    }
    if pc_conf("host").is_some() {
        let obj = |props: Value, req: &[&str]| json!({"type": "object", "properties": props, "required": req});
        for tool in [
            json!({"name": "self.pc.shell",
                "description": "Chạy một lệnh bash bất kỳ trên máy tính (PC) của người dùng, trả về output và exit. Lệnh thay đổi gì đó sẽ hiện nguyên văn trên điện thoại để người dùng CHẠM xác nhận, đừng hỏi lại bằng lời. sudo: điện thoại tự hỏi mật khẩu, đừng hỏi mật khẩu bằng giọng nói.",
                "inputSchema": obj(json!({"command": {"type": "string", "description": "lệnh bash"}}), &["command"])}),
            json!({"name": "self.pc.apps",
                "description": "Danh sách ứng dụng trên máy tính (id và tên); running=true: chỉ những ứng dụng đang chạy.",
                "inputSchema": obj(json!({"running": {"type": "boolean"}}), &[])}),
            json!({"name": "self.pc.open_app",
                "description": "Mở một ứng dụng trên máy tính theo tên hoặc id (xem self.pc.apps).",
                "inputSchema": obj(json!({"app": {"type": "string"}}), &["app"])}),
            json!({"name": "self.pc.close_app",
                "description": "Tắt một ứng dụng đang chạy trên máy tính theo tên hoặc id.",
                "inputSchema": obj(json!({"app": {"type": "string"}}), &["app"])}),
            json!({"name": "self.pc.look",
                "description": "Nhìn màn hình máy tính: trả về mô tả (hoặc chữ trên màn hình) và danh sách cửa sổ. Dùng khi người dùng hỏi trên máy đang mở gì, đọc lỗi, đọc nội dung trên màn hình.",
                "inputSchema": obj(json!({"question": {"type": "string", "description": "điều cần biết về màn hình, ví dụ: lỗi gì đang hiện"}}), &[])}),
            json!({"name": "self.pc.windows",
                "description": "Danh sách cửa sổ trên máy tính: id, ứng dụng, tiêu đề, màn hình, focused.",
                "inputSchema": obj(json!({}), &[])}),
            json!({"name": "self.pc.window",
                "description": "Điều khiển cửa sổ trên máy tính. window: id, tên ứng dụng hoặc một từ trong tiêu đề (bỏ trống = cửa sổ đang chọn). workspace: số, với action=workspace. lock: khoá máy; screen-off/screen-on: tắt/bật màn hình.",
                "inputSchema": obj(json!({"action": {"type": "string", "enum": ["focus", "close", "kill", "minimize", "restore", "fullscreen", "maximize", "float", "center", "next", "prev", "workspace", "lock", "screen-off", "screen-on"]},
                    "window": {"type": "string"}, "workspace": {"type": "integer"}}), &["action"])}),
            json!({"name": "self.pc.type_text",
                "description": "Gõ đoạn chữ vào cửa sổ đang chọn trên máy tính (như gõ bàn phím).",
                "inputSchema": obj(json!({"text": {"type": "string"}}), &["text"])}),
            json!({"name": "self.pc.press_keys",
                "description": "Bấm phím hoặc tổ hợp phím trên máy tính, ví dụ ctrl+c, ctrl+shift+t, alt+F4, super+Return, Escape, Enter. Nhiều lần bấm: cách nhau bởi dấu cách.",
                "inputSchema": obj(json!({"keys": {"type": "string"}}), &["keys"])}),
            json!({"name": "self.pc.clipboard",
                "description": "Clipboard của máy tính: action=get đọc nội dung, action=set đặt nội dung text.",
                "inputSchema": obj(json!({"action": {"type": "string", "enum": ["get", "set"]}, "text": {"type": "string"}}), &["action"])}),
            json!({"name": "self.pc.stats",
                "description": "Tình trạng máy tính: CPU, RAM, swap, nhiệt độ, ổ đĩa, pin, thời gian chạy, tiến trình nặng nhất.",
                "inputSchema": obj(json!({}), &[])}),
            json!({"name": "self.pc.schedule",
                "description": "Hẹn giờ chạy lệnh bash trên máy tính. action=add: sau seconds giây chạy command (ví dụ tắt máy sau 30 phút: seconds=1800, command=systemctl poweroff); action=list: các lệnh đã hẹn; action=cancel: huỷ theo name từ list. Trước khi hẹn tắt máy hay xoá dữ liệu: nói rõ và chờ người dùng đồng ý.",
                "inputSchema": obj(json!({"action": {"type": "string", "enum": ["add", "list", "cancel"]}, "seconds": {"type": "integer"}, "command": {"type": "string"}, "name": {"type": "string"}}), &["action"])}),
            json!({"name": "self.pc.notify_when_done",
                "description": "Theo dõi một tiến trình trên máy tính (tên hoặc một phần dòng lệnh, ví dụ cargo, make, wget); khi nó chạy xong thì báo lên điện thoại.",
                "inputSchema": obj(json!({"process": {"type": "string"}}), &["process"])}),
        ] { t.as_array_mut().unwrap().push(tool); }
    }
    if pc_conf("host").is_some() {
        let modes = pc_modes();
        let list: Vec<String> = modes.iter().map(|(n, d)| format!("{n}: {d}")).collect();
        t.as_array_mut().unwrap().push(json!({"name": "self.pc.mode",
            "description": format!("Bật một chế độ làm việc trên máy tính (mở sẵn ứng dụng, tắt thứ gây xao nhãng...). Có:\n{}", if list.is_empty() { "(chưa có, sửa ~/.config/j2-pc/modes trên máy tính)".to_string() } else { list.join("\n") }),
            "inputSchema": {"type": "object", "properties": {"name": {"type": "string", "enum": modes.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()}}, "required": ["name"]}}));
    }
    if !cmds.is_empty() {
        let list: Vec<String> = cmds.iter().map(|(n, d)| format!("{n}: {d}")).collect();
        let names: Vec<&String> = cmds.iter().map(|(n, _)| n).collect();
        t.as_array_mut().unwrap().push(json!({"name": "self.pc.run",
            "description": format!("Điều khiển máy tính (PC, không phải điện thoại này). Lệnh nguy hiểm: điện thoại tự hỏi người dùng chạm xác nhận. Lệnh có sẵn:\n{}", list.join("\n")),
            "inputSchema": {"type": "object", "properties": {
                "command": {"type": "string", "enum": names},
                "arg": {"type": "string", "description": "tham số nếu lệnh cần (số hoặc nội dung ngắn)"}},
                "required": ["command"]}}));
    }
    t
}

fn base_tools() -> Value {
    let obj = |props: Value, req: &[&str]| json!({"type": "object", "properties": props, "required": req});
    json!([
        {"name": "self.get_device_status",
         "description": "Trạng thái điện thoại này (robot để bàn): pin, sạc, âm lượng (0-100), độ sáng (0-100), màn hình, nhiệt độ, IP Wi-Fi, thời gian chạy. Gọi trước khi đổi cài đặt hoặc khi được hỏi về máy.",
         "inputSchema": obj(json!({}), &[])},
        {"name": "self.audio_speaker.set_volume",
         "description": "Đặt âm lượng loa, 0-100. Nếu được bảo to/nhỏ hơn mà không có số, đọc mức hiện tại rồi cộng/trừ khoảng 20.",
         "inputSchema": obj(json!({"volume": {"type": "integer", "minimum": 0, "maximum": 100}}), &["volume"])},
        {"name": "self.screen.set_brightness",
         "description": "Đặt độ sáng màn hình, 0-100.",
         "inputSchema": obj(json!({"brightness": {"type": "integer", "minimum": 0, "maximum": 100}}), &["brightness"])},
        {"name": "self.screen.set_power",
         "description": "Màn hình của robot (điện thoại này). on=false, keep_talking=false: đi ngủ, ngắt trò chuyện, tiết kiệm pin (\"ngủ đi\", \"đi ngủ\", \"tạm biệt\"). on=false, keep_talking=true: chỉ tắt màn hình, vẫn tiếp tục nói chuyện (\"tắt màn hình đi\", \"tắt màn nhưng vẫn nói chuyện\"). on=true: bật màn hình.",
         "inputSchema": obj(json!({"on": {"type": "boolean"}, "keep_talking": {"type": "boolean"}}), &["on"])},
        {"name": "self.face.set_emotion",
         "description": "Đổi biểu cảm đôi mắt trên màn hình.",
         "inputSchema": obj(json!({"emotion": {"type": "string", "enum":
            ["neutral","happy","loving","surprised","angry","sad","confused","sleepy","winking","dizzy","excited"]}}), &["emotion"])}
    ])
}

fn status() -> Value {
    let max = rd(&format!("{BL}/max_brightness")).parse::<u32>().unwrap_or(255).max(1);
    let b = rd(&format!("{BL}/brightness")).parse::<u32>().unwrap_or(0);
    let ip = Command::new("ip").args(["-4", "-o", "addr", "show", "wlan0"]).output().ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.split_whitespace().skip_while(|w| *w != "inet").nth(1).map(|a| a.split('/').next().unwrap_or("").to_string()))
        .unwrap_or_default();
    let up = rd("/proc/uptime").split('.').next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let temp = rd(&format!("{}/temp", crate::bat())).parse::<f32>().ok().map(|t| t / 10.0);
    json!({
        "battery_percent": rd(&format!("{}/capacity", crate::bat())).parse::<u32>().ok(),
        "battery_status": rd(&format!("{}/status", crate::bat())),
        "battery_temp_c": temp,
        "volume": playback::level() * 10,
        "brightness": b * 100 / max,
        "screen_on": !DARK.load(Ordering::Relaxed),
        "wifi_ip": ip,
        "uptime_min": up / 60,
    })
}

/// Handles one JSON-RPC message; returns the reply payload (None for notifications).
/// (tools that take their time answer through `tx`)
pub fn handle(face: &mut Face, req: &Value, tx: &Sender<Ev>, sid: &str) -> Option<Value> {
    let id = req.get("id")?.clone();
    let method = req["method"].as_str().unwrap_or("");
    let ok = |r: Value| Some(json!({"jsonrpc": "2.0", "id": id, "result": r}));
    let err = |c: i32, m: String| Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": c, "message": m}}));
    match method {
        "initialize" => {
            let v = &req["params"]["capabilities"]["vision"];
            if let Some(url) = v["url"].as_str().filter(|u| u.starts_with("https://")) {
                *VISION.lock().unwrap() = Some((url.to_string(), v["token"].as_str().unwrap_or("").to_string()));
                log("mcp: server has vision");
            } else {
                log("mcp: server has no vision");
            }
            ok(json!({"protocolVersion": "2024-11-05", "capabilities": {"tools": {}},
            "serverInfo": {"name": "deskbot-j2", "version": env!("CARGO_PKG_VERSION")}}))
        }
        "tools/list" => { later(tx, sid, id, || Ok(json!({"tools": tools()})), None); None }
        "tools/call" => {
            let name = req["params"]["name"].as_str().unwrap_or("").to_string();
            let a = req["params"]["arguments"].clone();
            // (commands and texts are in the history, without what looks secret)
            log(&format!("mcp: {name} {}", guard::redact(&a.to_string()).chars().take(300).collect::<String>()));
            let wrap = |r: Result<Value, String>| match r {
                Ok(v) => json!({"content": [{"type": "text", "text": guard::redact(&v.to_string())}], "isError": false}),
                Err(e) => json!({"content": [{"type": "text", "text": guard::redact(&e)}], "isError": true}),
            };
            if let Some(r) = quick(face, &name, &a) { return ok(wrap(r)); }
            later(tx, sid, id, move || Ok(wrap(call(&name, &a))), Some(wrap(Ok(json!({"pending": true,
                "note": "Chưa xong: đang chờ người dùng chạm trên màn hình, hoặc lệnh còn chạy. Kết quả sẽ hiện trên màn hình. Nói ngắn điều đó, đừng gọi lại; hỏi kết quả thì dùng self.phone.last_result."})))));
            None
        }
        "ping" => ok(json!({})),
        _ => err(-32601, format!("unknown method {method}")),
    }
}

/// On its own thread. `soon`: what to answer when it takes longer than the
/// voice server waits
fn later(tx: &Sender<Ev>, sid: &str, id: Value, f: impl FnOnce() -> Result<Value, String> + Send + 'static, soon: Option<Value>) {
    let (tx, sid) = (tx.clone(), sid.to_string());
    std::thread::spawn(move || {
        let (dtx, drx) = channel();
        std::thread::spawn(move || { let _ = dtx.send(f()); });
        let r = match soon {
            Some(s) => drx.recv_timeout(Duration::from_secs(WAIT)).unwrap_or(Ok(s)),
            None => drx.recv().unwrap_or(Err("lỗi".into())),
        };
        let p = match r { Ok(v) => json!({"jsonrpc": "2.0", "id": id, "result": v}), Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": e}}) };
        let _ = tx.send(Ev::Reply(sid, p));
    });
}
/// seconds before "not done yet"
const WAIT: u64 = 20;

/// what is done at once, with the face at hand
fn quick(face: &mut Face, name: &str, a: &Value) -> Option<Result<Value, String>> {
    let pct = |k: &str| a[k].as_i64().map(|v| v.clamp(0, 100) as u32);
    // the shell owns the screen and its light when the eyes are its own
    if act::morph() && name.starts_with("self.screen.") { return None; }
    Some(match name {
                "self.get_device_status" => Ok(status()),
                "self.audio_speaker.set_volume" => match pct("volume") {
                    Some(v) => { let l = playback::set((v + 5) / 10); face.volume(l, true); Ok(json!({"volume": l * 10})) }
                    None => Err("volume?".into()),
                },
                "self.screen.set_brightness" => match pct("brightness") {
                    Some(v) => {
                        let max = rd(&format!("{BL}/max_brightness")).parse::<u32>().unwrap_or(255);
                        let raw = (v * max / 100).max(if v > 0 { 4 } else { 0 });
                        std::fs::write(format!("{BL}/brightness"), raw.to_string())
                            .map(|_| json!({"brightness": v})).map_err(|e| e.to_string())
                    }
                    None => Err("brightness?".into()),
                },
                "self.screen.set_power" => match a["on"].as_bool() {
                    Some(on) => {
                        let keep = a["keep_talking"].as_bool().unwrap_or(false);
                        if !on && !keep { HANGUP.store(true, Ordering::Relaxed); }
                        face.screen(!on);
                        Ok(json!({"screen_on": on, "still_talking": !on && keep}))
                    }
                    None => Err("on?".into()),
                },
                "self.face.set_emotion" => match a["emotion"].as_str() {
                    Some(e) => { face.send(&format!("@EMO {e}")); Ok(json!({"emotion": e})) }
                    None => Err("emotion?".into()),
                },
        _ => return None,
    })
}

fn call(name: &str, a: &Value) -> Result<Value, String> {
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
    match name {
                "self.pc.wake" => wake(),
                "self.pc.shell" => match a["command"].as_str().filter(|c| !c.trim().is_empty()) {
                    Some(c) => pc_run(&act::allow(PC, "Chạy lệnh", c, false)?),
                    None => Err("command?".into()),
                },
                "self.pc.apps" => pc_ssh(if a["running"].as_bool() == Some(true) { "running" } else { "apps" }).map(|o| json!({"apps": o})),
                "self.pc.open_app" | "self.pc.close_app" => match a["app"].as_str() {
                    Some(app) => {
                        let app = app_name(app);
                        if name == "self.pc.close_app" { act::confirm(PC, "Tắt ứng dụng", &app, "việc chưa lưu trong đó sẽ mất", false)?; }
                        pc_ssh(&format!("{} {app}", if name == "self.pc.open_app" { "open" } else { "close" })).map(|o| json!({"output": o}))
                    }
                    None => Err("app?".into()),
                },
                "self.pc.look" => pc_look(a["question"].as_str().unwrap_or("")),
                "self.pc.windows" => pc_ssh("windows").map(|o| json!({"windows": o})),
                "self.pc.window" => {
                    let act = word(a["action"].as_str().unwrap_or(""), 20);
                    let target = if act == "workspace" {
                        a["workspace"].as_i64().map(|n| n.to_string()).unwrap_or_default()
                    } else { a["window"].as_str().unwrap_or("").chars().filter(|c| c.is_alphanumeric() || " ._+-".contains(*c)).take(60).collect() };
                    if matches!(act.as_str(), "close" | "kill") { act::confirm(PC, "Đóng cửa sổ", if target.is_empty() { "cửa sổ đang chọn" } else { &target }, "", act == "kill")?; }
                    if act.is_empty() { Err("action?".into()) } else { pc_ssh(&format!("win {act} {target}")).map(|o| json!({"output": o})) }
                }
                "self.pc.type_text" => match a["text"].as_str().filter(|t| !t.is_empty()) {
                    Some(t) => act::confirm(PC, "Gõ chữ vào máy tính", t, "vào cửa sổ đang chọn", false).and_then(|_| pc_ssh_in("type", t)).map(|(o, _)| json!({"output": o})),
                    None => Err("text?".into()),
                },
                "self.pc.press_keys" => {
                    let keys = a["keys"].as_str().unwrap_or("");
                    if !keys.trim().is_empty() { act::confirm(PC, "Bấm phím trên máy tính", keys, "vào cửa sổ đang chọn", false)?; }
                    let mut out: Result<Vec<String>, String> = Ok(Vec::new());
                    for k in keys.split_whitespace().take(10) {
                        match pc_ssh(&format!("key {}", word(k, 40))) {
                            Ok(o) => { if let Ok(v) = out.as_mut() { v.push(o); } }
                            Err(e) => { out = Err(e); break; }
                        }
                        std::thread::sleep(Duration::from_millis(60));
                    }
                    match out {
                        Ok(v) if v.is_empty() => Err("keys?".into()),
                        Ok(v) => Ok(json!({"output": v.join("; ")})),
                        Err(e) => Err(e),
                    }
                }
                "self.pc.clipboard" => match a["action"].as_str() {
                    Some("set") => pc_ssh_in("clip-set", a["text"].as_str().unwrap_or("")).map(|(o, _)| json!({"output": o})),
                    _ => act::confirm(PC, "Đọc clipboard", "Gửi nội dung clipboard của máy tính lên server giọng nói", "có thể có mật khẩu vừa chép", false).and_then(|_| pc_ssh("clip-get")).map(|o| json!({"clipboard": o})),
                },
                "self.pc.stats" => pc_ssh("stats").map(|o| json!({"stats": o})),
                "self.pc.schedule" => match a["action"].as_str() {
                    Some("add") => match (a["seconds"].as_i64(), a["command"].as_str().filter(|c| !c.trim().is_empty())) {
                        (Some(n), Some(c)) if n > 0 => pc_ssh_in(&format!("at {n}"), &act::allow(PC, &format!("Hẹn chạy sau {n} giây"), c, false)?).map(|(o, _)| json!({"output": o})),
                        _ => Err("seconds và command?".into()),
                    },
                    Some("cancel") => pc_ssh(&format!("at-cancel {}", word(a["name"].as_str().unwrap_or(""), 40))).map(|o| json!({"output": o})),
                    _ => pc_ssh("at-list").map(|o| json!({"scheduled": if o.is_empty() { "không có".to_string() } else { o }})),
                },
                "self.pc.notify_when_done" => {
                    let p: String = a["process"].as_str().unwrap_or("").chars().filter(|c| c.is_alphanumeric() || " ._+-/".contains(*c)).take(80).collect();
                    if p.trim().is_empty() { Err("process?".into()) } else { pc_ssh(&format!("when-exit {p}")).map(|o| json!({"output": o})) }
                }
                "self.pc.mode" => pc_ssh(&format!("mode {}", word(a["name"].as_str().unwrap_or(""), 40))).map(|o| json!({"output": o})),
                "self.pc.run" => match a["command"].as_str().filter(|c| c.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')) {
                    Some(c) => {
                        let arg: String = a["arg"].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(200).collect();
                        let o = pc_ssh(&format!("run {c} {arg}"))?;
                        // a command its owner marked dangerous: the code stays here
                        match o.strip_prefix("CONFIRM ").and_then(|r| r.split(':').next()) {
                            Some(code) => {
                                act::confirm(PC, "Lệnh có sẵn", &format!("{c} {arg}"), "lệnh nguy hiểm", true)?;
                                // (the code lives a minute, a touch may take two)
                                let code = if let Some(n) = pc_ssh(&format!("run {c} {arg}"))?.strip_prefix("CONFIRM ").and_then(|r| r.split(':').next()) { n.to_string() } else { code.into() };
                                pc_ssh(&format!("confirm {code}")).map(|o| json!({"output": o}))
                            }
                            None => Ok(json!({"output": o})),
                        }
                    }
                    None => Err("command?".into()),
                },
        "self.screen.set_brightness" => {
            let v = a["brightness"].as_i64().ok_or("brightness?")?.clamp(1, 100);
            shell_undo("độ sáng", json!({"a": "brightness", "v": v as f64 / 100.0}))
        }
        "self.screen.set_power" => act::shell(json!({"a": "screen", "on": a["on"].as_bool().ok_or("on?")?})),
        "self.phone.shell" => {
            let c = s("command");
            if c.is_empty() { return Err("command?".into()); }
            act::run_here(&act::allow("V50S · root", "Chạy lệnh", &c, true)?)
        }
        "self.phone.app" => match s("action").as_str() {
            "list" => act::shell(json!({"a": "apps"})),
            "home" => act::shell(json!({"a": "home"})),
            _ => act::shell(json!({"a": "open", "name": s("name")})),
        },
        "self.phone.media" => act::shell(json!({"a": "media", "do": s("action")})),
        "self.phone.setting" => {
            let Some(on) = a["on"].as_bool() else { return act::shell(json!({"a": "toggles"})) };
            let n = s("name").to_lowercase();
            if (n.contains("wi") && n.contains("fi") && !on) || ((n.contains("air") || n.contains("máy bay") || n.contains("plane")) && on) {
                act::confirm("V50S", "Đổi cài đặt", &format!("{n}: {}", if on { "bật" } else { "tắt" }), "mất Wi-Fi: DeskBot và SSH sẽ đứt", true)?;
            }
            shell_undo(&n, json!({"a": "toggle", "name": n, "on": on}))
        }
        "self.phone.alarm" => match s("action").as_str() {
            "add" => shell_undo("báo thức", json!({"a": "alarm-add", "h": a["hour"].as_i64().filter(|h| (0..24).contains(h)).ok_or("hour 0-23?")?, "m": a["minute"].as_i64().unwrap_or(0).clamp(0, 59), "label": s("label")})),
            "delete" => {
                let id = a["id"].as_i64().ok_or("id? xem action=list")?;
                act::confirm("V50S", "Xoá báo thức", &format!("số {id}"), "", false)?;
                act::shell(json!({"a": "alarm-delete", "n": id}))
            }
            _ => act::shell(json!({"a": "alarms"})),
        },
        "self.phone.notifications" => act::shell(json!({"a": "notifications"})),
        "self.phone.history" => Ok(act::history(a["count"].as_u64().unwrap_or(8).clamp(1, 30) as usize)),
        "self.phone.undo" => act::undo(),
        "self.phone.last_result" => Ok(json!({"last": *act::LAST.lock().unwrap()})),
        "self.phone.stop" => Ok(act::stop_all()),
        "self.config" => if s("action") == "set" { own::set(&s("key"), a["value"].clone()) } else { Ok(own::list()) },
        "self.shortcut" => {
            let n: String = s("name").chars().filter(|c| !c.is_control()).take(60).collect();
            match s("action").as_str() {
                "run" => shortcut_run(&n),
                "teach" => {
                    if n.is_empty() { return Err("name?".into()); }
                    let (text, _) = own::steps(&a["steps"])?;
                    act::confirm("Dạy lệnh tắt", &n, &text, "chỉ lưu lại, chưa chạy", false)?;
                    let old = own::shortcuts()[&n].clone();
                    own::put_shortcut(&n, a["steps"].clone())?;
                    act::note("V50S", &format!("lệnh tắt {n}"), "dạy", None, Some(json!({"kind": "shortcut", "key": n, "old": old})));
                    Ok(json!({"saved": n}))
                }
                "forget" => {
                    let old = own::shortcuts()[&n].clone();
                    if old.is_null() { return Err(format!("không có lệnh tắt {n}")); }
                    own::put_shortcut(&n, Value::Null)?;
                    act::note("V50S", &format!("quên lệnh tắt {n}"), "xoá", None, Some(json!({"kind": "shortcut", "key": n, "old": old})));
                    Ok(json!({"forgotten": n}))
                }
                _ => Ok(json!({"shortcuts": own::shortcuts()})),
            }
        }
        "self.claude.start" => claude::start(&s("project"), &s("name"), &s("text"), a["continue"].as_bool() == Some(true)),
        "self.claude.send" => claude::op("send", &s("session"), &s("text")),
        "self.claude.status" => Ok(claude::status()),
        "self.claude.read" => claude::read(&s("session"), a["aloud"].as_bool() == Some(true)),
        "self.claude.control" => match s("action").as_str() {
            "stop" => claude::op("interrupt", &s("session"), ""),
            "close" => claude::op("close", &s("session"), ""),
            "open_on_computer" => claude::op("open", &s("session"), ""),
            "show_question" => Ok(json!({"waiting_on_screen": act::reshow()})),
            _ => claude::request(json!({"op": "projects"})).map(|p| json!({"projects": p})),
        },
        _ => Err(format!("unknown tool {name}")),
    }
}

/// done by the shell; what it answers under "undo" takes it back
fn shell_undo(what: &str, v: Value) -> Result<Value, String> {
    let r = act::shell(v)?;
    if r["undo"].is_object() { act::note("V50S", &format!("{what}: {}", r["now"].as_str().unwrap_or("")), "giọng nói", None, Some(json!({"kind": "do", "do": r["undo"]}))); }
    Ok(json!({"now": r["now"]}))
}

/// the tools of the eyes: this phone, Claude, DeskBot itself
fn own_tools() -> Vec<Value> {
    let t = |n: &str, d: &str, p: Value, r: &[&str]| json!({"name": n, "description": d, "inputSchema": {"type": "object", "properties": p, "required": r}});
    let st = |d: &str| json!({"type": "string", "description": d});
    let cuts = own::shortcuts().as_object().map(|m| m.keys().cloned().collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let mut v = vec![
        t("self.phone.shell", "Chạy một lệnh bash bất kỳ (root) trên chính điện thoại V50S này (Arch Linux, systemd). Lệnh chỉ xem thì chạy ngay; lệnh thay đổi gì đó hiện nguyên văn trên màn hình để người dùng CHẠM xác nhận, đừng hỏi lại bằng lời.", json!({"command": st("lệnh bash")}), &["command"]),
        t("self.phone.app", "Ứng dụng trên điện thoại này: open mở app theo tên, list liệt kê, home về màn hình chính.", json!({"action": {"type": "string", "enum": ["open", "list", "home"]}, "name": st("tên app")}), &["action"]),
        t("self.phone.media", "Nhạc đang phát trên điện thoại này.", json!({"action": {"type": "string", "enum": ["play_pause", "next", "previous", "status"]}}), &["action"]),
        t("self.phone.setting", "Công tắc nhanh của điện thoại này (Wi-Fi, Bluetooth, đèn pin, không làm phiền...). Không có on: liệt kê tên và trạng thái.", json!({"name": st("tên trong danh sách"), "on": {"type": "boolean"}}), &[]),
        t("self.phone.alarm", "Báo thức trên điện thoại này.", json!({"action": {"type": "string", "enum": ["list", "add", "delete"]}, "hour": {"type": "integer"}, "minute": {"type": "integer"}, "label": st("nhãn"), "id": {"type": "integer"}}), &["action"]),
        t("self.phone.notifications", "Đọc các thông báo đang có trên điện thoại này.", json!({}), &[]),
        t("self.phone.last_result", "Kết quả của lệnh chạy gần nhất.", json!({}), &[]),
        t("self.phone.history", "Nhật ký những gì DeskBot đã làm (cũng hiện lên màn hình).", json!({"count": {"type": "integer"}}), &[]),
        t("self.phone.undo", "Hoàn tác thay đổi cài đặt gần nhất của DeskBot (không hoàn tác được lệnh bash).", json!({}), &[]),
        t("self.phone.stop", "Dừng khẩn cấp mọi lệnh và mọi phiên Claude đang chạy.", json!({}), &[]),
        t("self.config", "Cài đặt của chính DeskBot. get: xem mọi khoá, giá trị và ý nghĩa; set: đổi một khoá.", json!({"action": {"type": "string", "enum": ["get", "set"]}, "key": st("khoá"), "value": st("giá trị mới")}), &["action"]),
        t("self.shortcut", &format!("Lệnh tắt do người dùng dạy: khi họ nói đúng cụm đó thì gọi run. Đang có: {}. teach: lưu cụm mới với các bước.", if cuts.is_empty() { "chưa có" } else { &cuts }),
            json!({"action": {"type": "string", "enum": ["run", "teach", "list", "forget"]}, "name": st("cụm người dùng nói"), "steps": {"type": "array", "description": "các bước theo thứ tự", "items": {"type": "object", "properties": {
                "do": {"type": "string", "enum": ["phone", "pc", "claude", "open_app", "pc_app"], "description": "phone/pc: lệnh bash; claude: mở phiên Claude Code; open_app/pc_app: mở app trên điện thoại/máy tính"},
                "value": st("lệnh, lời nhắn cho Claude, hoặc tên app"), "project": st("dự án, cho claude")}, "required": ["do", "value"]}}}), &["action"]),
    ];
    if pc_conf("host").is_some() {
        v.extend([
            t("self.claude.start", "Mở một phiên Claude Code (trợ lý lập trình) trên máy tính và giao việc. Tên Claude hay bị nghe nhầm thành \"con\", \"cờ lốt\", \"cốt\", \"cloud\", \"clao\": \"mở con ở dự án X\", \"con trả lời gì rồi\" đều là nói Claude. text: yêu cầu của người dùng, viết lại đầy đủ, rõ ràng, không thêm ý. continue=true: nói tiếp cuộc trò chuyện gần nhất của dự án đó.", json!({"text": st("yêu cầu cho Claude"), "project": st("tên dự án hoặc thư mục; trống: mặc định"), "name": st("tên phiên ngắn"), "continue": {"type": "boolean"}}), &["text"]),
            t("self.claude.send", "Nói tiếp với một phiên Claude Code đang mở.", json!({"text": st("nội dung"), "session": st("tên phiên; trống: phiên đang hiện")}), &["text"]),
            t("self.claude.status", "Các phiên Claude Code: phiên nào đang làm, đang chờ người dùng, đã xong.", json!({}), &[]),
            t("self.claude.read", "Dùng khi hỏi Claude (hay bị nghe thành \"con\", \"cờ lốt\", \"cloud\") trả lời gì, làm xong chưa. Câu trả lời mới nhất của Claude (chỉ lời văn, không có code). aloud=true: điện thoại tự đọc to toàn bộ, dùng khi người dùng muốn nghe chi tiết.", json!({"session": st("tên phiên"), "aloud": {"type": "boolean"}}), &[]),
            t("self.claude.control", "stop: dừng việc đang làm; close: đóng phiên; open_on_computer: mở phiên đó trong cửa sổ terminal trên máy tính; show_question: hiện lại câu hỏi đang chờ; projects: các dự án.", json!({"action": {"type": "string", "enum": ["stop", "close", "open_on_computer", "show_question", "projects"]}, "session": st("tên phiên")}), &["action"]),
        ]);
    }
    v
}
