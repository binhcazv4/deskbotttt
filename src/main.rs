//! DeskBot for the Galaxy J2 Prime: a Xiaozhi voice client.
//!
//! Hold the screen and speak, let go to send; the answer is played back.
//! Home freezes it (SIGSTOP, j2-deskbot brings the shell back), Back or the X
//! in the corner ends it. The face is this same program run as a child
//! (`deskbot --face`, see face.rs).

mod face;
mod font;

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use tungstenite::client::IntoClientRequest;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

type Ws = WebSocket<MaybeTlsStream<std::net::TcpStream>>;

const OUT_RATE: u32 = 16000;
const ACCEL: &str = "/sys/class/sensors/accelerometer_sensor/raw_data";
static ROT: AtomicU32 = AtomicU32::new(0);
static TERM: AtomicBool = AtomicBool::new(false);

enum Ev { Down, Up, Exit, Home, Rot(u32), Mic(u32, Vec<u8>) }

fn running(comm: &str) -> bool {
    std::fs::read_dir("/proc").into_iter().flatten().flatten()
        .any(|e| std::fs::read_to_string(e.path().join("comm")).map(|c| c.trim() == comm).unwrap_or(false))
}

fn env(k: &str) -> Option<String> { std::env::var(k).ok().filter(|v| !v.is_empty()) }

fn log(s: &str) {
    let t = unsafe { libc::time(std::ptr::null_mut()) };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&t, &mut tm) };
    println!("{:02}:{:02}:{:02} {}", tm.tm_hour, tm.tm_min, tm.tm_sec, s);
}

// ------------------------------------------------------------- face ----

/// The face process; Home ends it so the shell gets the hwcomposer back
struct Face { child: Option<(Child, ChildStdin)>, state: String }

impl Face {
    fn start(&mut self) {
        // the shell must have let go of the hwcomposer first (j2-deskbot only asks it to quit)
        for _ in 0..100 {
            if !running("cheip-shell") { break; }
            std::thread::sleep(Duration::from_millis(50));
        }
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("./deskbot"));
        let mut cmd = Command::new(exe);
        cmd.arg("--face").stdin(Stdio::piped());
        unsafe {
            use std::os::unix::process::CommandExt;
            // the face goes when DeskBot goes, even when killed
            cmd.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM); Ok(()) });
        }
        match cmd.spawn() {
            Ok(mut c) => {
                let stdin = c.stdin.take().unwrap();
                self.child = Some((c, stdin));
                self.send(&format!("@ROT {}", ROT.load(Ordering::Relaxed)));
                let s = self.state.clone();
                if !s.is_empty() { self.send(&s); }
            }
            Err(e) => log(&format!("face: {e}")),
        }
    }
    fn stop(&mut self) {
        if let Some((mut c, stdin)) = self.child.take() {
            drop(stdin);
            for _ in 0..20 {
                if let Ok(Some(_)) = c.try_wait() { return; }
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = c.kill();
            let _ = c.wait();
        }
    }
    fn send(&mut self, s: &str) {
        if let Some((_, stdin)) = &mut self.child { let _ = writeln!(stdin, "{s}"); }
    }
    fn show(&mut self, s: &str) {
        if self.state != s { log(s); }
        self.state = s.to_string();
        self.send(s);
    }
}

// ------------------------------------------------------------ input ----

/// input_event on 32-bit ARM: timeval (8), type u16, code u16, value i32
fn events(dev: &str, mut f: impl FnMut(u16, u16, i32)) {
    let Ok(mut file) = std::fs::File::open(format!("/dev/input/{dev}")) else { return };
    let mut b = [0u8; 16];
    while file.read_exact(&mut b).is_ok() {
        f(u16::from_ne_bytes([b[8], b[9]]), u16::from_ne_bytes([b[10], b[11]]), i32::from_ne_bytes([b[12], b[13], b[14], b[15]]));
    }
}

fn input_devices() -> Vec<(String, String)> {
    let mut v = Vec::new();
    for e in std::fs::read_dir("/sys/class/input").into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if !n.starts_with("event") { continue; }
        if let Ok(name) = std::fs::read_to_string(e.path().join("device/name")) { v.push((n, name.trim().to_string())); }
    }
    v
}

fn start_input(tx: &Sender<Ev>) {
    for (dev, name) in input_devices() {
        let tx = tx.clone();
        match name.as_str() {
            "j2-touch" => { std::thread::spawn(move || {
                let (mut x, mut y, mut pressed, mut old) = (0, 0, false, false);
                events(&dev, |kind, code, val| {
                    match (kind, code) {
                        (3, 0) => x = val,
                        (3, 1) => y = val,
                        (1, 330) => pressed = val != 0,
                        (0, 0) if pressed != old => {
                            old = pressed;
                            // panel place -> place in the turned picture
                            let (lx, ly, w) = match ROT.load(Ordering::Relaxed) { 90 => (959 - y, x, 960), 270 => (y, 539 - x, 960), _ => (x, y, 540) };
                            let _ = tx.send(if pressed && lx >= w - 100 && ly < 100 { Ev::Exit } else if pressed { Ev::Down } else { Ev::Up });
                        }
                        _ => {}
                    }
                });
            }); }
            // Home (gpio_keys) -> background, Back (j2-touchkeys) -> end
            "gpio_keys" | "j2-touchkeys" | "mtk-kpd" => { std::thread::spawn(move || {
                events(&dev, |kind, code, val| {
                    if kind == 1 && val == 1 {
                        match code { 102 | 172 => { let _ = tx.send(Ev::Home); } 158 => { let _ = tx.send(Ev::Exit); } _ => {} }
                    }
                });
            }); }
            _ => {}
        }
    }
}

fn accel(on: bool) {
    for e in std::fs::read_dir("/sys/class/input").into_iter().flatten().flatten() {
        if std::fs::read_to_string(e.path().join("name")).map(|n| n.trim() == "accelerometer_sensor").unwrap_or(false) {
            let _ = std::fs::write(e.path().join("enable"), if on { "1" } else { "0" });
        }
    }
}

/// Turn with the phone (~512 = 1 g); lying flat keeps the last turn
fn start_rotate(tx: &Sender<Ev>) {
    if env("DESKBOT_ROTATE").as_deref() == Some("0") || !Path::new(ACCEL).exists() { return; }
    accel(true);
    let flip = env("DESKBOT_ROT_FLIP").as_deref() == Some("1");
    let tx = tx.clone();
    std::thread::spawn(move || {
        let mut seen = None;
        loop {
            std::thread::sleep(Duration::from_millis(400));
            let Ok(t) = std::fs::read_to_string(ACCEL) else { continue };
            let v: Vec<i32> = t.trim().split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if v.len() < 3 { continue; }
            let (x, y) = (v[0], v[1]);
            let r = if y.abs() > x.abs() + 120 && y.abs() > 250 { 0 }
                else if x.abs() > y.abs() + 120 && x.abs() > 250 { if (x > 0) != flip { 90 } else { 270 } }
                else { continue };
            if seen == Some(r) && r != ROT.load(Ordering::Relaxed) {
                ROT.store(r, Ordering::Relaxed);
                let _ = tx.send(Ev::Rot(r));
            }
            seen = Some(r);
        }
    });
}

// ------------------------------------------------------------- opus ----

struct Opus { _lib: libloading::Library,
    enc_create: unsafe extern "C" fn(i32, i32, i32, *mut i32) -> *mut libc::c_void,
    dec_create: unsafe extern "C" fn(i32, i32, *mut i32) -> *mut libc::c_void,
    encode: unsafe extern "C" fn(*mut libc::c_void, *const i16, i32, *mut u8, i32) -> i32,
    decode: unsafe extern "C" fn(*mut libc::c_void, *const u8, i32, *mut i16, i32, i32) -> i32,
    enc_free: unsafe extern "C" fn(*mut libc::c_void),
    dec_free: unsafe extern "C" fn(*mut libc::c_void),
}

impl Opus {
    fn load() -> Result<Opus, String> {
        unsafe {
            let lib = libloading::Library::new("libopus.so.0").map_err(|e| e.to_string())?;
            macro_rules! f { ($n:literal) => { *lib.get($n).map_err(|e| e.to_string())? } }
            Ok(Opus { enc_create: f!(b"opus_encoder_create\0"), dec_create: f!(b"opus_decoder_create\0"),
                encode: f!(b"opus_encode\0"), decode: f!(b"opus_decode\0"),
                enc_free: f!(b"opus_encoder_destroy\0"), dec_free: f!(b"opus_decoder_destroy\0"), _lib: lib })
        }
    }
}

// ------------------------------------------------------------ audio ----

/// arecord / aplay from PATH (j2-deskbot puts bin/ first: those switch the MTK mixer)
fn audio(cmd: &str, rate: u32) -> std::io::Result<Child> {
    let dev = env(if cmd == "arecord" { "MIC" } else { "SPEAKER" }).unwrap_or_else(|| "default".into());
    // the MTK capture hardware is stereo only: asked for mono it hands out both channels
    // interleaved as if they were one (garbled speech), so record 2 and keep the left (main mic)
    let ch = if cmd == "arecord" { "2" } else { "1" };
    let mut c = Command::new(cmd);
    c.args(["-q", "-D", &dev, "-t", "raw", "-f", "S16_LE", "-c", ch, "-r", &rate.to_string()]);
    if cmd == "arecord" { c.stdout(Stdio::piped()); } else { c.stdin(Stdio::piped()); }
    c.spawn()
}

fn stop_child(c: &mut Child) {
    unsafe { libc::kill(c.id() as i32, libc::SIGTERM) };
    for _ in 0..20 {
        if let Ok(Some(_)) = c.try_wait() { return; }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = c.kill();
    let _ = c.wait();
}

fn peak(pcm: &[u8]) -> i32 {
    pcm.chunks_exact(2).map(|b| (i16::from_le_bytes([b[0], b[1]]) as i32).abs()).max().unwrap_or(0)
}

// ---------------------------------------------------------- network ----

fn identity() -> String {
    let path = PathBuf::from(env("DESKBOT_ID").unwrap_or_else(|| "./identity".into()));
    if let Ok(s) = std::fs::read_to_string(&path) {
        let s = s.trim().to_string();
        if s.len() == 36 { return s; }
    }
    let mut b = [0u8; 16];
    let _ = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b));
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    let id = format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32]);
    let _ = std::fs::write(&path, &id);
    id
}

enum Link { Ready(Ws, String, u32), Activate(String) }

fn connect() -> Result<Link, String> {
    let uid = identity();
    let hex: String = uid.replace('-', "");
    let mac = format!("02:{}", (0..5).map(|i| &hex[i * 2..i * 2 + 2]).collect::<Vec<_>>().join(":"));
    let mut url = env("XIAOZHI_WS");
    let mut token = env("XIAOZHI_TOKEN").unwrap_or_default();
    if url.is_none() {
        let body = json!({"version": 2, "mac_address": mac, "uuid": uid, "chip_model_name": "esp32s3",
            "application": {"name": "deskbot", "version": "1.9.0"}, "board": {"type": "bread-compact-wifi", "mac": mac}});
        let r: Value = ureq::post("https://api.tenclass.net/xiaozhi/ota/")
            .timeout(Duration::from_secs(12))
            .set("Device-Id", &mac).set("Client-Id", &uid).set("Protocol-Version", "1")
            .set("User-Agent", "bread-compact-wifi/1.9.0").set("Activation-Version", "1")
            .send_json(body).map_err(|e| format!("ota: {e}"))?
            .into_json().map_err(|e| format!("ota: {e}"))?;
        if let Some(a) = r.get("activation") {
            let code = a.get("code").and_then(|c| c.as_str().map(String::from).or_else(|| Some(c.to_string()))).unwrap_or("?".into());
            return Ok(Link::Activate(code));
        }
        let u = r["websocket"]["url"].as_str().ok_or("ota: no websocket")?.to_string();
        if !u.starts_with("wss://") { return Err("TLS required".into()); }
        token = r["websocket"]["token"].as_str().unwrap_or("").to_string();
        url = Some(u);
    }
    let mut req = url.unwrap().into_client_request().map_err(|e| e.to_string())?;
    let h = req.headers_mut();
    h.insert("Device-Id", mac.parse().unwrap());
    h.insert("Client-Id", uid.parse().unwrap());
    h.insert("Protocol-Version", "1".parse().unwrap());
    if !token.is_empty() {
        let t = token.strip_prefix("Bearer ").unwrap_or(&token);
        h.insert("Authorization", format!("Bearer {t}").parse().map_err(|_| "token")?);
    }
    let (mut ws, _) = tungstenite::connect(req).map_err(|e| format!("ws: {e}"))?;
    set_timeout(&ws, Some(Duration::from_secs(12)));
    ws.send(Message::text(json!({"type": "hello", "version": 1, "transport": "websocket",
        "audio_params": {"format": "opus", "sample_rate": 16000, "channels": 1, "frame_duration": 60}}).to_string()))
        .map_err(|e| e.to_string())?;
    let hello: Value = loop {
        match ws.read().map_err(|e| format!("hello: {e}"))? {
            Message::Text(t) => break serde_json::from_str(&t).map_err(|e| e.to_string())?,
            _ => continue,
        }
    };
    if hello["type"] != "hello" { return Err("hello".into()); }
    let rate = hello["audio_params"]["sample_rate"].as_u64().unwrap_or(24000) as u32;
    if ![8000, 12000, 16000, 24000, 48000].contains(&rate) { return Err("rate".into()); }
    let sid = hello["session_id"].as_str().unwrap_or("").to_string();
    Ok(Link::Ready(ws, sid, rate))
}

fn set_timeout(ws: &Ws, t: Option<Duration>) {
    let tcp = match ws.get_ref() {
        MaybeTlsStream::Plain(s) => s,
        MaybeTlsStream::Rustls(s) => s.get_ref(),
        _ => return,
    };
    let _ = tcp.set_read_timeout(t);
}

// ---------------------------------------------------------- session ----

enum End { Exit, Home, Lost }

fn session(mut ws: Ws, sid: String, rate: u32, face: &mut Face, tx: &Sender<Ev>, rx: &Receiver<Ev>) -> Result<End, String> {
    let opus = Opus::load()?;
    let mut err = 0;
    let enc = unsafe { (opus.enc_create)(16000, 1, 2048, &mut err) };
    // the answer is decoded straight to 16 kHz: playing 24 kHz on the MTK DL1 (SRAM buffer)
    // panics the kernel (page fault in balance_dirty_pages); 16 kHz has always been safe
    let _ = rate;
    let rate = OUT_RATE;
    let dec = unsafe { (opus.dec_create)(rate as i32, 1, &mut err) };
    if enc.is_null() || dec.is_null() { return Err("opus".into()); }
    struct Free<'a>(&'a Opus, *mut libc::c_void, *mut libc::c_void);
    impl Drop for Free<'_> { fn drop(&mut self) { unsafe { (self.0.enc_free)(self.1); (self.0.dec_free)(self.2); } } }
    let _free = Free(&opus, enc, dec);

    // short reads: the socket, the screen and the mic are served in one loop
    set_timeout(&ws, Some(Duration::from_millis(30)));
    let mut mic: Option<Child> = None;
    let mut out: Option<Child> = None;
    let mut gen = 0u32;
    let mut packet = vec![0u8; 1500];
    let mut pcm = vec![0i16; (rate as usize) * 120 / 1000];
    // conversation: a tap starts it; the server hears when a turn ends (auto mode),
    // after each answer it listens again; a tap while it speaks cuts it short, a tap while
    // it listens ends the conversation. Holding is one sentence (manual mode), as before.
    let mut talk = false;
    let mut down_at: Option<Instant> = None;
    let mut think_since: Option<Instant> = None;
    // what the mic sent this turn: frames, loudest sample, and the sound itself for checking
    let (mut frames, mut loudest, mut take): (u32, i32, Vec<u8>) = (0, 0, Vec::new());
    let send = |ws: &mut Ws, v: Value| ws.send(Message::text(v.to_string()));
    let listen = |ws: &mut Ws, state: &str, mode: &str| send(ws, json!({"type": "listen", "session_id": sid, "state": state, "mode": mode}));
    face.show("READY");
    let result = loop {
        if TERM.load(Ordering::Relaxed) { break Ok(End::Exit); }
        match ws.read() {
            Ok(Message::Binary(b)) => {
                let n = unsafe { (opus.decode)(dec, b.as_ptr(), b.len() as i32, pcm.as_mut_ptr(), pcm.len() as i32, 0) };
                if n < 0 { break Err("decode".into()); }
                let bytes: Vec<u8> = pcm[..n as usize].iter().flat_map(|s| s.to_le_bytes()).collect();
                if out.is_none() {
                    out = Some(audio("aplay", rate).map_err(|e| format!("aplay: {e}"))?);
                    face.show("SPEAKING");
                }
                think_since = None;
                face.send(&format!("@LVL {}", (peak(&bytes) * 100 / 12000).min(100)));
                if let Some(o) = &mut out { if let Some(i) = &mut o.stdin { let _ = i.write_all(&bytes); } }
            }
            Ok(Message::Text(t)) => {
                let msg: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
                let mut short = serde_json::Map::new();
                for k in ["type", "state", "text", "emotion"] { if let Some(v) = msg.get(k) { short.insert(k.into(), v.clone()); } }
                log(&format!("server: {}", Value::Object(short)));
                match (msg["type"].as_str(), msg["state"].as_str()) {
                    (Some("stt"), _) => { think_since = None; face.show("DANG NGHI"); }
                    (Some("tts"), Some("start")) => { think_since = None; }
                    (Some("tts"), Some("stop")) => {
                        if let Some(mut o) = out.take() {
                            drop(o.stdin.take());
                            let _ = o.wait();
                        }
                        if talk && mic.is_some() {
                            listen(&mut ws, "start", "auto").map_err(|e| e.to_string())?;
                            face.show("LISTENING");
                        } else { face.show("READY"); }
                    }
                    (Some("goodbye"), _) => break Ok(End::Lost),
                    _ => {}
                }
            }
            Ok(Message::Close(_)) => break Ok(End::Lost),
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(e) => { log(&format!("ws: {e}")); break Ok(End::Lost); }
        }
        // heard nothing back: say so instead of thinking forever
        if think_since.is_some_and(|t| t.elapsed() > Duration::from_secs(12)) {
            think_since = None;
            log("no answer from the server");
            face.show("KHONG NGHE RO");
            if !talk { std::thread::sleep(Duration::from_millis(1200)); face.show("READY"); }
        }
        // everything else that came meanwhile
        loop {
            let e = match rx.try_recv() { Ok(e) => e, Err(_) => break };
            match e {
                Ev::Exit => return finish(mic, out, Ok(End::Exit)),
                Ev::Home => return finish(mic, out, Ok(End::Home)),
                Ev::Rot(r) => face.send(&format!("@ROT {r}")),
                Ev::Down if talk => {
                    if let Some(mut o) = out.take() {
                        // cut the answer short and listen again
                        stop_child(&mut o);
                        send(&mut ws, json!({"type": "abort", "session_id": sid, "reason": "tap"})).map_err(|e| e.to_string())?;
                        listen(&mut ws, "start", "auto").map_err(|e| e.to_string())?;
                        face.show("LISTENING");
                    } else {
                        talk = false;
                        if let Some(mut m) = mic.take() { stop_child(&mut m); }
                        gen += 1;
                        listen(&mut ws, "stop", "auto").map_err(|e| e.to_string())?;
                        log(&format!("conversation over: {frames} frames, peak {loudest}"));
                        face.show("READY");
                    }
                }
                Ev::Down if mic.is_none() && out.is_none() => {
                    let mut m = audio("arecord", 16000).map_err(|e| format!("arecord: {e}"))?;
                    gen += 1;
                    let (g, tx) = (gen, tx.clone());
                    let mut so = m.stdout.take().unwrap();
                    std::thread::spawn(move || {
                        let mut st = vec![0u8; 3840];   // 60 ms, 16 kHz stereo
                        let mut n = 0;
                        while so.read_exact(&mut st).is_ok() {
                            n += 1;
                            // left channel; the first 0.3 s holds the click of the mic switching on
                            let f: Vec<u8> = if n <= 5 { vec![0u8; 1920] } else { st.chunks_exact(4).flat_map(|c| [c[0], c[1]]).collect() };
                            if tx.send(Ev::Mic(g, f)).is_err() { break; }
                        }
                    });
                    mic = Some(m);
                    (frames, loudest) = (0, 0);
                    take.clear();
                    down_at = Some(Instant::now());
                    listen(&mut ws, "start", "manual").map_err(|e| e.to_string())?;
                    face.show("LISTENING");
                }
                Ev::Up if mic.is_some() && !talk => {
                    let short = down_at.take().is_some_and(|t| t.elapsed() < Duration::from_millis(400));
                    if short {
                        // a tap: carry on as a conversation, the server finds the ends of turns
                        talk = true;
                        listen(&mut ws, "start", "auto").map_err(|e| e.to_string())?;
                        log("conversation");
                        face.show("LISTENING");
                    } else {
                        stop_child(mic.as_mut().unwrap());
                        mic = None;
                        gen += 1;
                        listen(&mut ws, "stop", "manual").map_err(|e| e.to_string())?;
                        log(&format!("sent {frames} frames ({:.1} s), peak {loudest}", frames as f32 * 0.06));
                        let _ = std::fs::write("/run/deskbot-last.raw", &take);
                        think_since = Some(Instant::now());
                        face.show("DANG NGHI");
                    }
                }
                Ev::Mic(g, f) if g == gen && mic.is_some() => {
                    // no echo cancelling: while it speaks the mic is not sent
                    if out.is_some() { continue; }
                    let samples: Vec<i16> = f.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
                    let n = unsafe { (opus.encode)(enc, samples.as_ptr(), 960, packet.as_mut_ptr(), 1500) };
                    if n <= 0 { break; }
                    let p = peak(&f);
                    frames += 1;
                    loudest = loudest.max(p);
                    if take.len() < 16000 * 2 * 30 { take.extend_from_slice(&f); }
                    face.send(&format!("@LVL {}", (p * 100 / 8000).min(100)));
                    ws.send(Message::binary(packet[..n as usize].to_vec())).map_err(|e| e.to_string())?;
                }
                _ => {}
            }
        }
    };
    finish(mic, out, result)
}

fn finish(mic: Option<Child>, out: Option<Child>, r: Result<End, String>) -> Result<End, String> {
    for mut c in [mic, out].into_iter().flatten() { stop_child(&mut c); }
    r
}

/// Wait, but still hear Back / Home / turns
fn wait(rx: &Receiver<Ev>, face: &mut Face, d: Duration) -> Option<End> {
    let until = Instant::now() + d;
    loop {
        if TERM.load(Ordering::Relaxed) { return Some(End::Exit); }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() { return None; }
        match rx.recv_timeout(left.min(Duration::from_millis(200))) {
            Ok(Ev::Exit) => return Some(End::Exit),
            Ok(Ev::Home) => return Some(End::Home),
            Ok(Ev::Rot(r)) => face.send(&format!("@ROT {r}")),
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Some(End::Exit),
        }
    }
}

/// Home: give the screen back and freeze until j2-deskbot wakes us
fn suspend(face: &mut Face, rx: &Receiver<Ev>) {
    accel(false);
    face.stop();
    log("home: background");
    unsafe { libc::kill(libc::getpid(), libc::SIGSTOP) };
    log("resume");
    std::thread::sleep(Duration::from_millis(200));
    while rx.try_recv().is_ok() {}   // touches meant for the shell
    face.start();
    if Path::new(ACCEL).exists() && env("DESKBOT_ROTATE").as_deref() != Some("0") { accel(true); }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--face") { std::process::exit(face::run()); }
    unsafe {
        extern "C" fn term(_: i32) { TERM.store(true, Ordering::Relaxed); }
        libc::signal(libc::SIGTERM, term as extern "C" fn(i32) as usize);
        libc::signal(libc::SIGINT, term as extern "C" fn(i32) as usize);
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
    let (tx, rx) = channel();
    let mut face = Face { child: None, state: String::new() };
    face.start();
    start_input(&tx);
    start_rotate(&tx);
    loop {
        face.show("DANG KET NOI");
        let end = match connect() {
            Ok(Link::Activate(code)) => { face.show(&format!("MA {code}")); wait(&rx, &mut face, Duration::from_secs(10)) }
            Ok(Link::Ready(ws, sid, rate)) => match session(ws, sid, rate, &mut face, &tx, &rx) {
                Ok(End::Lost) => None,
                Ok(e) => Some(e),
                Err(e) => { log(&format!("error: {e}")); face.show("ERROR"); wait(&rx, &mut face, Duration::from_secs(3)) }
            },
            Err(e) => { log(&format!("error: {e}")); face.show(&format!("ERROR {}", e.split(':').next().unwrap_or("?"))); wait(&rx, &mut face, Duration::from_secs(3)) }
        };
        match end {
            Some(End::Exit) => break,
            Some(End::Home) => suspend(&mut face, &rx),
            _ => {}
        }
    }
    accel(false);
    face.stop();
}
