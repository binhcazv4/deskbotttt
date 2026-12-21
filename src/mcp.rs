//! MCP over the Xiaozhi WebSocket: the server's LLM calls these tools.
//! The phone's own tools are a fixed list; on the computer (through the
//! forced-command key) it may also run any command as the user. sudo needs
//! the password typed on the phone (MORPH face): it goes over SSH only.
use super::*;

const BL: &str = "/sys/class/backlight/panel";
const BAT: &str = "/sys/class/power_supply/battery";

/// /data/deskbot/pc: "host=user@ip", "mac=aa:bb:..", "key=/root/.ssh/pc_agent" lines
fn pc_conf(k: &str) -> Option<String> {
    rd("pc").lines().find_map(|l| l.strip_prefix(&format!("{k}=")).map(|v| v.trim().to_string())).filter(|v| !v.is_empty())
}

/// runs "list" or "run NAME ARG" through the restricted key; the PC decides what exists
fn pc_ssh(cmd: &str) -> Result<String, String> {
    let host = pc_conf("host").ok_or("no host in /data/deskbot/pc")?;
    let key = pc_conf("key").unwrap_or("/root/.ssh/pc_agent".into());
    let o = Command::new("ssh").args(["-o", "BatchMode=yes", "-o", "ConnectTimeout=3", "-i", &key, &host, cmd])
        .stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if o.status.success() { Ok(text) } else if o.status.code() == Some(255) { Err("máy tính không kết nối được (đang tắt?)".into()) } else { Err(text) }
}

/// a verb of the PC agent with text on its stdin: (output, exit code)
fn pc_ssh_in(verb: &str, input: &str) -> Result<(String, i32), String> {
    use std::io::Write as _;
    let host = pc_conf("host").ok_or("no host in pc")?;
    let key = pc_conf("key").unwrap_or("/root/.ssh/pc_agent".into());
    let mut c = Command::new("ssh").args(["-o", "BatchMode=yes", "-o", "ConnectTimeout=3", "-i", &key, &host, verb])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    if let Some(mut i) = c.stdin.take() { let _ = i.write_all(input.as_bytes()); }
    let o = c.wait_with_output().map_err(|e| e.to_string())?;
    let code = o.status.code().unwrap_or(1);
    if code == 255 { return Err("máy tính không kết nối được (đang tắt?)".into()); }
    Ok((String::from_utf8_lossy(&o.stdout).trim().to_string(), code))
}

/// the face asks for the password; None when cancelled, not typed in 90 s,
/// or the face cannot ask (only the MORPH face can)
fn ask_password(face: &mut Face, what: &str) -> Option<String> {
    if std::env::var("DESKBOT_FACE").as_deref() != Ok("morph") { return None; }
    *PASS.0.lock().unwrap() = None;
    let short: String = what.chars().take(80).collect();
    face.send(&format!("@PASS Máy tính cần mật khẩu sudo: {short}"));
    let g = PASS.0.lock().unwrap();
    let (mut g, _) = PASS.1.wait_timeout_while(g, Duration::from_secs(90), |p| p.is_none()).unwrap();
    let p = g.take().flatten();
    drop(g);
    face.send("@PASSEND");
    p
}

fn pc_shell(face: &mut Face, cmd: &str) -> Result<Value, String> {
    let (out, code) = pc_ssh_in("sh", cmd)?;
    if code != 3 || !out.contains("NEED_SUDO_PASSWORD") { return Ok(json!({"output": out})); }
    for _ in 0..2 {
        let Some(pw) = ask_password(face, cmd) else {
            return Err("lệnh cần sudo nhưng không có mật khẩu (người dùng huỷ hoặc không nhập)".into());
        };
        let (out, code) = pc_ssh_in("sh-pass", &format!("{pw}\n{cmd}"))?;
        // a wrong password: ask once more
        if code == 3 || out.contains("incorrect password") || out.contains("Sorry, try again") { continue; }
        return Ok(json!({"output": out}));
    }
    Err("mật khẩu sudo sai".into())
}

/// command list, fresh when the PC answers, else the last one seen
fn pc_commands() -> Vec<(String, String)> {
    let text = match pc_ssh("list") {
        Ok(t) => { let _ = std::fs::write("pc-commands", &t); t }
        Err(_) => rd("pc-commands"),
    };
    text.lines().filter_map(|l| {
        let mut c = l.split('\t');
        let (n, d) = (c.next()?, c.next()?);
        Some((n.to_string(), if c.next() == Some("confirm") { format!("{d} (NGUY HIỂM: cần người dùng xác nhận)") } else { d.to_string() }))
    }).collect()
}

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
                "description": "Chạy một lệnh bash bất kỳ trên máy tính (PC) của người dùng, trả về kết nối ra và [exit N]. Dùng khi không có lệnh sẵn trong self.pc.run. Lệnh có sudo thì điện thoại tự hỏi mật khẩu người dùng trên màn hình, đừng hỏi mật khẩu bằng lời. Trước lệnh xoá dữ liệu, tắt máy hay thay đổi lớn: nói rõ sẽ làm gì và chờ người dùng đồng ý.",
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
        ] { t.as_array_mut().unwrap().push(tool); }
    }
    if !cmds.is_empty() {
        let list: Vec<String> = cmds.iter().map(|(n, d)| format!("{n}: {d}")).collect();
        let names: Vec<&String> = cmds.iter().map(|(n, _)| n).collect();
        t.as_array_mut().unwrap().push(json!({"name": "self.pc.run",
            "description": format!("Điều khiển máy tính (PC, không phải điện thoại này). Lệnh nguy hiểm trả về CONFIRM <mã>: khi đó PHẢI hỏi lại người dùng, chỉ khi họ đồng ý rõ ràng mới gọi lại cùng command với confirm=<mã>; họ từ chối thì thôi. Lệnh có sẵn:\n{}", list.join("\n")),
            "inputSchema": {"type": "object", "properties": {
                "command": {"type": "string", "enum": names},
                "arg": {"type": "string", "description": "tham số nếu lệnh cần (số hoặc nội dung ngắn)"},
                "confirm": {"type": "string", "description": "mã xác nhận, chỉ sau khi người dùng đồng ý"}},
                "required": ["command"]}}));
    }
    t
}

fn base_tools() -> Value {
    let obj = |props: Value, req: &[&str]| json!({"type": "object", "properties": props, "required": req});
    json!([
        {"name": "self.get_device_status",
         "description": "Trạng thái điện thoại J2 (robot để bàn): pin, sạc, âm lượng (0-100), độ sáng (0-100), màn hình, nhiệt độ, IP Wi-Fi, thời gian chạy. Gọi trước khi đổi cài đặt hoặc khi được hỏi về máy.",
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
    let temp = rd(&format!("{BAT}/temp")).parse::<f32>().ok().map(|t| t / 10.0);
    json!({
        "battery_percent": rd(&format!("{BAT}/capacity")).parse::<u32>().ok(),
        "battery_status": rd(&format!("{BAT}/status")),
        "battery_temp_c": temp,
        "volume": playback::level() * 10,
        "brightness": b * 100 / max,
        "screen_on": !DARK.load(Ordering::Relaxed),
        "wifi_ip": ip,
        "uptime_min": up / 60,
    })
}

/// Handles one JSON-RPC message; returns the reply payload (None for notifications).
pub fn handle(face: &mut Face, req: &Value) -> Option<Value> {
    let id = req.get("id")?.clone();
    let method = req["method"].as_str().unwrap_or("");
    let ok = |r: Value| Some(json!({"jsonrpc": "2.0", "id": id, "result": r}));
    let err = |c: i32, m: String| Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": c, "message": m}}));
    match method {
        "initialize" => ok(json!({"protocolVersion": "2024-11-05", "capabilities": {"tools": {}},
            "serverInfo": {"name": "deskbot-j2", "version": env!("CARGO_PKG_VERSION")}})),
        "tools/list" => ok(json!({"tools": tools()})),
        "tools/call" => {
            let name = req["params"]["name"].as_str().unwrap_or("");
            let a = &req["params"]["arguments"];
            let pct = |k: &str| a[k].as_i64().map(|v| v.clamp(0, 100) as u32);
            log(&format!("mcp: {name} {a}"));
            let r: Result<Value, String> = match name {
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
                "self.pc.wake" => wake(),
                "self.pc.shell" => match a["command"].as_str().filter(|c| !c.trim().is_empty()) {
                    Some(c) => pc_shell(face, c),
                    None => Err("command?".into()),
                },
                "self.pc.apps" => pc_ssh(if a["running"].as_bool() == Some(true) { "running" } else { "apps" }).map(|o| json!({"apps": o})),
                "self.pc.open_app" | "self.pc.close_app" => match a["app"].as_str() {
                    Some(app) => {
                        let app: String = app.chars().filter(|c| c.is_alphanumeric() || " ._+-".contains(*c)).take(80).collect();
                        pc_ssh(&format!("{} {app}", if name == "self.pc.open_app" { "open" } else { "close" })).map(|o| json!({"output": o}))
                    }
                    None => Err("app?".into()),
                },
                "self.pc.run" => match a["command"].as_str().filter(|c| c.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')) {
                    Some(_) if a["confirm"].as_str().is_some_and(|c| !c.is_empty()) => {
                        let code: String = a["confirm"].as_str().unwrap().chars().filter(|c| c.is_ascii_digit()).take(6).collect();
                        pc_ssh(&format!("confirm {code}")).map(|o| json!({"output": o}))
                    }
                    Some(c) => {
                        let arg: String = a["arg"].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(200).collect();
                        pc_ssh(&format!("run {c} {arg}")).map(|o| json!({"output": o}))
                    }
                    None => Err("command?".into()),
                },
                _ => return err(-32601, format!("unknown tool {name}")),
            };
            match r {
                Ok(v) => ok(json!({"content": [{"type": "text", "text": v.to_string()}], "isError": false})),
                Err(e) => ok(json!({"content": [{"type": "text", "text": e}], "isError": true})),
            }
        }
        "ping" => ok(json!({})),
        _ => err(-32601, format!("unknown method {method}")),
    }
}
