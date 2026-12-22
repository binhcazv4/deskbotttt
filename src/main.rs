//! DeskBot for the Galaxy J2 Prime: a Xiaozhi voice client.
//!
//! Hold the screen and speak, let go to send; the answer is played back.
//! Home freezes it (SIGSTOP, j2-deskbot brings the shell back), Back or the X
//! in the corner ends it. The face is this same program run as a child
//! (`deskbot --face`, see face.rs).

mod act;
mod claude;
mod face;
mod guard;
mod mcp;
mod muse;
mod own;
mod playback;
mod power;
use playback::Speaker;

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
/// screen asked from outside (j2-deskbot --wake / --sleep): 1 on, 2 off
static SCREEN_REQ: AtomicU32 = AtomicU32::new(0);
/// end the conversation once the screen is dark (voice "sleep", --sleep); a dark screen alone keeps talking
pub static HANGUP: AtomicBool = AtomicBool::new(false);

/// the face's window sends touch back (Wayland)
static TOUCH: std::sync::OnceLock<std::sync::Mutex<Sender<Ev>>> = std::sync::OnceLock::new();
static DARK:AtomicBool=AtomicBool::new(false);
/// the sudo password typed on the face (MORPH): Some(None) = cancelled
pub static PASS: (std::sync::Mutex<Option<Option<String>>>, std::sync::Condvar) =
    (std::sync::Mutex::new(None), std::sync::Condvar::new());
enum Ev { Volume(u32,bool), Power, Act(&'static str), Down, Up, Exit, Home, Rot(u32), Mic(u32, Vec<u8>),
    /// a tool has finished: (session, answer)
    Reply(String, Value) }

/// the face's stdin: any thread may tell the face something
static FACE_IN: std::sync::Mutex<Option<ChildStdin>> = std::sync::Mutex::new(None);
pub fn face_send(s: &str) { if let Some(i) = FACE_IN.lock().unwrap().as_mut() { let _ = writeln!(i, "{s}"); } }
/// what the face was last told to be (READY, LISTENING, ...)
pub static STATE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// the screen is on (the shell says so when it owns it)
pub static LIT: AtomicBool = AtomicBool::new(true);

/// battery class dir: J2 `battery`, V50S `qcom-battery`
pub fn bat() -> &'static str {
    if Path::new("/sys/class/power_supply/qcom-battery").exists() { "/sys/class/power_supply/qcom-battery" } else { "/sys/class/power_supply/battery" }
}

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
struct Face { child: Option<Child>, state: String }

impl Face {
    fn screen(&mut self,dark:bool){
        // a borrowed face: the shell owns the screen and the power key
        if borrowed(){return}
        if DARK.load(Ordering::Relaxed)==dark{return}
        if std::fs::write("/sys/class/backlight/panel/bl_power",if dark{"4"}else{"0"}).is_err(){return}
        DARK.store(dark,Ordering::Relaxed);
        if dark{
            self.send("@DARK");
            accel(false);
        }else{
            self.send("@LIGHT");
            HANGUP.store(false,Ordering::Relaxed);
            if env("DESKBOT_ROTATE").as_deref()!=Some("0"){accel(true);}
        }
        log(if dark{"display off"}else{"display on"});
    }
    fn volume(&mut self,v:u32,up:bool){
        if !DARK.load(Ordering::Relaxed){
            self.send(&format!("@VOL {} {v}",if up{"+"}else{"-"}));
        }
    }
    fn toggle(&mut self){self.screen(!DARK.load(Ordering::Relaxed));}

    fn start(&mut self) {
        // the shell must have let go of the hwcomposer first (j2-deskbot only asks it to quit)
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let borrowed = std::env::var_os("DESKBOT_FACE").is_some_and(|v| !v.is_empty());
        for _ in 0..100 {
            if wayland || borrowed || !running("cheip-shell") { break; }
            std::thread::sleep(Duration::from_millis(50));
        }
        // DESKBOT_FACE: another program is the face (MORPH OS: the shell's own
        // two eyes become DeskBot's); same lines on stdin, same @IN on stdout
        let other = std::env::var_os("DESKBOT_FACE").filter(|v| !v.is_empty());
        let mut cmd = match &other {
            // "morph": the eyes of the running shell, through its socket
            Some(face) if face == "morph" => {
                let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("./deskbot"));
                let mut c = Command::new(exe);
                c.arg("--relay");
                c
            }
            Some(face) => Command::new(face),
            None => {
                let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("./deskbot"));
                let mut c = Command::new(exe);
                c.arg("--face");
                c
            }
        };
        cmd.stdin(Stdio::piped());
        if wayland || other.is_some() { cmd.stdout(Stdio::piped()); }
        unsafe {
            use std::os::unix::process::CommandExt;
            // the face goes when DeskBot goes, even when killed
            cmd.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM); Ok(()) });
        }
        match cmd.spawn() {
            Ok(mut c) => {
                let stdin = c.stdin.take().unwrap();
                if let (Some(out), Some(tx)) = (c.stdout.take(), TOUCH.get()) {
                    let tx = tx.lock().unwrap().clone();
                    std::thread::spawn(move || {
                        use std::io::BufRead;
                        for l in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                            // the password never goes through the event loop or the log
                            if let Some(p) = l.strip_prefix("@IN pass ").map(|p| Some(p.to_string()))
                                .or((l == "@IN pass-cancel").then_some(None)) {
                                *PASS.0.lock().unwrap() = Some(p);
                                PASS.1.notify_all();
                                continue;
                            }
                            if let Some(a) = l.strip_prefix("@IN ask ") { act::answered(a); continue; }
                            if let Some(a) = l.strip_prefix("@IN did ") { act::did(a); continue; }
                            if let Some(a) = l.strip_prefix("@IN claude ") { claude::choose(a.trim()); continue; }
                            match l.as_str() {
                                "@IN asks" => { act::reshow(); continue; }
                                "@IN stop" => { std::thread::spawn(act::stop_all); continue; }
                                "@IN read" => { std::thread::spawn(|| { let _ = claude::read("", true); }); continue; }
                                "@IN halt" => { std::thread::spawn(|| { let _ = claude::op("interrupt", "", ""); }); continue; }
                                "@IN pc" => { std::thread::spawn(|| { if let Err(e) = claude::op("open", "", "") { act::card("Claude", "mở trên máy tính", &e, "fail"); } }); continue; }
                                "@IN light" => { LIT.store(true, Ordering::Relaxed); claude::lit(); continue; }
                                "@IN dark" => { LIT.store(false, Ordering::Relaxed); act::hush(); continue; }
                                _ => {}
                            }
                            let e = match l.as_str() {
                                "@IN down" => Ev::Down, "@IN up" => Ev::Up,
                                "@IN pet" => Ev::Act("pet"), "@IN exit" => Ev::Exit, _ => continue,
                            };
                            if tx.send(e).is_err() { break; }
                        }
                    });
                }
                self.child = Some(c);
                *FACE_IN.lock().unwrap() = Some(stdin);
                self.send(&format!("@ROT {}", ROT.load(Ordering::Relaxed)));
                let s = self.state.clone();
                if !s.is_empty() { self.send(&s); }
            }
            Err(e) => log(&format!("face: {e}")),
        }
    }
    fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            // Keep the pipe open until the child has finished its closing frames.
            face_send("@BYE");
            for _ in 0..20 {
                if let Ok(Some(_)) = c.try_wait() { *FACE_IN.lock().unwrap() = None; return; }
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = c.kill();
            let _ = c.wait();
            *FACE_IN.lock().unwrap() = None;
        }
    }
    fn send(&mut self, s: &str) {
        if DARK.load(Ordering::Relaxed) && (s.starts_with("@LVL") || s.starts_with("@ACT")){return}
        face_send(s);
    }
    fn show(&mut self, s: &str) {
        if self.state != s { log(s); }
        self.state = s.to_string();
        *STATE.lock().unwrap() = s.to_string();
        // (Claude's answer is being read aloud: the face goes on speaking)
        if !act::SAYING.load(Ordering::Relaxed) { self.send(s); }
    }
}

// ------------------------------------------------------------ input ----

/// input_event on 32-bit ARM: timeval (8), type u16, code u16, value i32
fn events(dev: &str, mut f: impl FnMut(u16, u16, i32)) {
    let Ok(mut file) = std::fs::File::open(format!("/dev/input/{dev}")) else { return };
    // timeval is 8 bytes on armv7, 16 on aarch64
    const T: usize = 2 * std::mem::size_of::<libc::c_long>();
    let mut b = [0u8; T + 8];
    while file.read_exact(&mut b).is_ok() {
        f(u16::from_ne_bytes([b[T], b[T + 1]]), u16::from_ne_bytes([b[T + 2], b[T + 3]]), i32::from_ne_bytes([b[T + 4], b[T + 5], b[T + 6], b[T + 7]]));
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
                let mut pet=None;
                let mut stroked=false;
                let (pw,ph)=std::fs::read_to_string("/sys/class/graphics/fb0/modes").ok().and_then(|s|{
                    let (w,h)=s.split_once(':')?.1.split_once('x')?;
                    Some((w.parse::<i32>().ok()?,h.split(|c:char|!c.is_ascii_digit()).next()?.parse::<i32>().ok()?))
                }).unwrap_or((540,960));
                events(&dev, |kind, code, val| {
                    match (kind, code) {
                        (3, 0) => x = val,
                        (3, 1) => y = val,
                        (1, 330) => pressed = val != 0,
                        (0, 0) => {
                            let (lx,ly,w,h)=match ROT.load(Ordering::Relaxed){
                                90=>(ph-1-y,x,ph,pw),270=>(y,pw-1-x,ph,pw),_=>(x,y,pw,ph)
                            };
                            if DARK.load(Ordering::Relaxed) {
                                if !pressed && old && pet.is_none(){let _=tx.send(Ev::Up);}
                                pet=None;
                            } else if pressed && !old {
                                if ly<h/5 {
                                    pet=Some(lx);
                                    stroked=false;
                                } else {let _=tx.send(Ev::Down);}
                            } else if let Some(start)=pet {
                                if !stroked && (lx-start).abs()>=w/7{
                                    stroked=true;
                                    let _=tx.send(Ev::Act("pet"));
                                }
                                if !pressed {pet=None;}
                            } else if !pressed && old {let _=tx.send(Ev::Up);}
                            old=pressed;
                        }
                        _ => {}
                    }
                });
            }); }
            // Home (gpio_keys) -> background, Back (j2-touchkeys) -> end
            // V50S, full screen on KMS: power key goes back to the shell
            "pm8941_pwrkey" => { std::thread::spawn(move || {
                events(&dev, |kind, code, val| { if kind == 1 && code == 116 && val == 1 { let _ = tx.send(Ev::Exit); } });
            }); }
            "gpio_keys" | "gpio-keys" | "pm8941_resin" | "j2-touchkeys" | "mtk-kpd" => { std::thread::spawn(move || {
                events(&dev, |kind, code, val| {
                    if kind == 1 && val == 1 {
                        match code { 114 | 115 => {
                            let up=code==115;
                            let level=playback::adjust(up);
                            if !DARK.load(Ordering::Relaxed){let _=tx.send(Ev::Volume(level,up));}
                        }, 116=>{let _=tx.send(Ev::Power);},102 | 172 => { let _ = tx.send(Ev::Home); } 158 => { let _ = tx.send(Ev::Exit); } _ => {} }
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
        let mut down=false;
        let mut stable=0;
        let mut bump=None;
        let mut cooldown=Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(100));
            if DARK.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(900));
                down=false;stable=0;continue;
            }
            let Ok(t) = std::fs::read_to_string(ACCEL) else { continue };
            let v: Vec<i32> = t.trim().split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if v.len() < 3 { continue; }
            let (x,y,z)=(v[0],v[1],v[2]);
            let now=Instant::now();
            let force=x as f32*x as f32+y as f32*y as f32+z as f32*z as f32;
            if force>850.*850. && now>=cooldown{
                if bump.is_some_and(|last|now.duration_since(last)<Duration::from_millis(650)){
                    let _=tx.send(Ev::Act("shake"));
                    bump=None;
                    cooldown=now+Duration::from_secs(2);
                }else {bump=Some(now);}
            }
            if (!down && z< -435 && force<650.*650.) || (down && z> -300){
                stable+=1;
                if stable>=if down{2}else{7}{
                    down=!down;
                    stable=0;
                    let _=tx.send(Ev::Act(if down{"down"}else{"up"}));
                }
            }else{stable=0;}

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

/// (Device-Id, Client-Id) as the Xiaozhi server knows this device
pub fn device_ids() -> (String, String) {
    let uid = identity();
    let hex: String = uid.replace('-', "");
    let mac = format!("02:{}", (0..5).map(|i| &hex[i * 2..i * 2 + 2]).collect::<Vec<_>>().join(":"));
    (mac, uid)
}

fn connect() -> Result<Link, String> {
    let (mac, uid) = device_ids();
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
        "features": {"mcp": true}, "audio_params": {"format": "opus", "sample_rate": 16000, "channels": 1, "frame_duration": 60}}).to_string()))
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

/// Mic cleanup for the server's speech recognition: the J2 mic is clean but quiet
/// (speech peaks ~4000) with a DC offset. High-pass ~80 Hz, then gain up to 6x
/// toward peaks of ~14000: drops at once on loud frames, rises slowly.
struct Agc { x1: f32, y1: f32, gain: f32 }
impl Default for Agc { fn default() -> Self { Agc { x1: 0., y1: 0., gain: 2.5 } } }
impl Agc {
    fn process(&mut self, f: &[u8]) -> Vec<i16> {
        let mut v: Vec<f32> = f.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32).collect();
        for x in v.iter_mut() {
            let y = 0.969 * (self.y1 + *x - self.x1);
            self.x1 = *x; self.y1 = y; *x = y;
        }
        let peak = v.iter().fold(0f32, |m, x| m.max(x.abs())).max(300.);
        let want = (14000. / peak).clamp(1., 6.);
        self.gain = if want < self.gain { want } else { self.gain + (want - self.gain) * 0.04 };
        v.iter().map(|x| {
            let y = x * self.gain;
            // soft knee above 24000 instead of clipping
            let y = if y.abs() > 24000. { y.signum() * (24000. + (y.abs() - 24000.) * 0.2) } else { y };
            y.clamp(-32767., 32767.) as i16
        }).collect()
    }
}

fn session(mut ws: Ws, sid: String, rate: u32, face: &mut Face, tx: &Sender<Ev>, rx: &Receiver<Ev>,wake:bool) -> Result<End, String> {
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
    let mut out: Option<Speaker> = None;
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
    let mut agc = Agc::default();
    face.show("READY");
    let mut wake_at=wake.then(Instant::now);
    if wake {let _=tx.send(Ev::Down);let _=tx.send(Ev::Up);}
    // "Hey Muse" while waiting with the screen on; a tap takes the mic back first
    struct Det(Option<Child>);
    impl Drop for Det { fn drop(&mut self) { if let Some(mut d) = self.0.take() { stop_child(&mut d); } } }
    let mut det = Det(None);
    let mut det_at = Instant::now();
    let result = loop {
        if let Some(d) = det.0.as_mut() {
            if let Ok(Some(st)) = d.try_wait() {
                det.0 = None;
                det_at = Instant::now();
                if st.success() && mic.is_none() && out.is_none() {
                    log("hey muse");
                    let _ = tx.send(Ev::Down); let _ = tx.send(Ev::Up);
                }
            }
        } else if mic.is_none() && out.is_none() && !talk && think_since.is_none() && wake_at.is_none()
            && face.state == "READY" && !DARK.load(Ordering::Relaxed)
            && det_at.elapsed() > Duration::from_secs(2) {
            det_at = Instant::now();
            det.0 = power::detector(true);
        }
        if wake_at.is_some_and(|t|t.elapsed()>Duration::from_secs(12)) {break Ok(End::Lost)}
        if TERM.load(Ordering::Relaxed) { break Ok(End::Exit); }
        // screen off (power key, voice tool, remote): let the answer finish, then hang up so the phone can sleep
        if DARK.load(Ordering::Relaxed)&&out.is_none()&&(HANGUP.load(Ordering::Relaxed)||(!talk&&mic.is_none()&&face.state=="READY")){
            HANGUP.store(false,Ordering::Relaxed);
            if talk { let _=listen(&mut ws,"stop","auto"); }
            log("screen off: conversation over");
            break Ok(End::Lost)
        }
        match ws.read() {
            Ok(Message::Binary(b)) => {
                    wake_at=None;
                let n = unsafe { (opus.decode)(dec, b.as_ptr(), b.len() as i32, pcm.as_mut_ptr(), pcm.len() as i32, 0) };
                if n < 0 { break Err("decode".into()); }
                let bytes: Vec<u8> = pcm[..n as usize].iter().flat_map(|s| s.to_le_bytes()).collect();
                if out.is_none() {
                    out = Some(Speaker::open().map_err(|e| format!("aplay: {e}"))?);
                    face.show("SPEAKING");
                }
                think_since = None;
                face.send(&format!("@LVL {}", (peak(&bytes) * 100 / 12000).min(100)));
                if let Some(o)=&out {if let Err(e)=o.push(&bytes){break Err(e.to_string())}}
            }
            Ok(Message::Text(t)) => {
                let msg: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
                let mut short = serde_json::Map::new();
                for k in ["type", "state", "text", "emotion"] { if let Some(v) = msg.get(k) { short.insert(k.into(), v.clone()); } }
                log(&format!("server: {}", Value::Object(short)));
                if let Some(e)=msg["emotion"].as_str() {face.send(&format!("@EMO {}",e.lines().next().unwrap_or("")));}
                match (msg["type"].as_str(), msg["state"].as_str()) {
                    (Some("stt"), _) => { wake_at=None;think_since = None; face.show("DANG NGHI"); }
                    (Some("tts"), Some("start")) => { think_since = None; }
                    (Some("tts"), Some("stop")) => {
                        if let Some(o) = out.take() {
                            o.drain();
                        }
                        if talk && mic.is_some() {
                            listen(&mut ws, "start", "auto").map_err(|e| e.to_string())?;
                            face.show("LISTENING");
                        } else { face.show("READY"); }
                    }
                    (Some("mcp"), _) => {
                        if let Some(p) = mcp::handle(face, &msg["payload"], tx, &sid) {
                            send(&mut ws, json!({"session_id": sid, "type": "mcp", "payload": p})).map_err(|e| e.to_string())?;
                        }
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
            if matches!(e, Ev::Down | Ev::Exit | Ev::Home | Ev::Power) {
                if let Some(mut d) = det.0.take() { stop_child(&mut d); det_at = Instant::now(); }
            }
            // a touch while Claude's answer is read aloud only ends that
            if matches!(e, Ev::Down | Ev::Act("pet")) && act::hush() { continue; }
            match e {
                Ev::Reply(s, p) if s == sid => { send(&mut ws, json!({"session_id": sid, "type": "mcp", "payload": p})).map_err(|e| e.to_string())?; }
                Ev::Exit => return finish(mic, out, Ok(End::Exit)),
                Ev::Home => return finish(mic, out, Ok(End::Home)),
                Ev::Volume(v,up) => face.volume(v,up),
                Ev::Power => face.toggle(),
                Ev::Act(k) => face.send(&format!("@ACT {k}")),
                Ev::Rot(r) => face.send(&format!("@ROT {r}")),
                Ev::Down if talk => {
                    if let Some(o) = out.take() {
                        // cut the answer short and listen again
                        drop(o);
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
                        if env("DESKBOT_DEBUG_AUDIO").is_some(){let _=std::fs::write("/run/deskbot-last.raw",&take);}
                        think_since = Some(Instant::now());
                        face.show("DANG NGHI");
                    }
                }
                Ev::Mic(g, f) if g == gen && mic.is_some() => {
                    // no echo cancelling: while it speaks the mic is not sent
                    if out.is_some() || act::SAYING.load(Ordering::Relaxed) { continue; }
                    let samples = agc.process(&f);
                    let n = unsafe { (opus.encode)(enc, samples.as_ptr(), 960, packet.as_mut_ptr(), 1500) };
                    if n <= 0 { break; }
                    let p = peak(&f);
                    face.send(&format!("@LVL {}", (p * 100 / 8000).min(100)));
                    frames += 1;
                    loudest = loudest.max(p);
                    if env("DESKBOT_DEBUG_AUDIO").is_some() && take.len() < 16000 * 2 * 30 { take.extend_from_slice(&f); }
                    face.send(&format!("@LVL {}", (p * 100 / 8000).min(100)));
                    ws.send(Message::binary(packet[..n as usize].to_vec())).map_err(|e| e.to_string())?;
                }
                _ => {}
            }
        }
    };
    drop(det);
    finish(mic, out, result)
}

fn finish(mic: Option<Child>, out: Option<Speaker>, r: Result<End, String>) -> Result<End, String> {
    drop(out);
    if let Some(mut c)=mic {stop_child(&mut c);}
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
            Ok(Ev::Volume(v,up)) => face.volume(v,up),
            Ok(Ev::Power) => face.toggle(),
            Ok(Ev::Act(k)) => face.send(&format!("@ACT {k}")),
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
    face.screen(false);
    accel(false);
    log("home: background");
    unsafe { libc::kill(libc::getpid(), libc::SIGSTOP) };
    log("resume");
    std::thread::sleep(Duration::from_millis(200));
    while rx.try_recv().is_ok() {}   // touches meant for the shell
    face.start();
    if Path::new(ACCEL).exists() && env("DESKBOT_ROTATE").as_deref() != Some("0") { accel(true); }
}

fn borrowed() -> bool { std::env::var_os("DESKBOT_FACE").is_some_and(|v| !v.is_empty()) }

/// The face lives in cheip-shell (MORPH OS): carry the lines both ways
fn relay() -> i32 {
    use std::io::{BufRead, BufReader};
    use std::os::unix::net::UnixStream;
    let Ok(sock) = UnixStream::connect("/run/cheip-morph.sock") else { return 1 };
    let Ok(back) = sock.try_clone() else { return 1 };
    std::thread::spawn(move || {
        let mut out = std::io::stdout();
        for l in BufReader::new(back).lines().map_while(Result::ok) {
            if writeln!(out, "{l}").and_then(|_| out.flush()).is_err() { break; }
        }
        std::process::exit(0);
    });
    let mut sock = sock;
    for l in std::io::stdin().lock().lines().map_while(Result::ok) {
        if writeln!(sock, "{l}").is_err() { return 0; }
        if l == "@BYE" { break; }
    }
    0
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--face") { std::process::exit(face::run()); }
    if std::env::args().nth(1).as_deref() == Some("--relay") { std::process::exit(relay()); }
    unsafe {
        extern "C" fn term(_: i32) { TERM.store(true, Ordering::Relaxed); }
        libc::signal(libc::SIGTERM, term as extern "C" fn(i32) as usize);
        libc::signal(libc::SIGINT, term as extern "C" fn(i32) as usize);
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
        extern "C" fn on(_: i32) { SCREEN_REQ.store(1, Ordering::Relaxed); }
        extern "C" fn off(_: i32) { SCREEN_REQ.store(2, Ordering::Relaxed); }
        libc::signal(libc::SIGUSR1, on as extern "C" fn(i32) as usize);
        libc::signal(libc::SIGUSR2, off as extern "C" fn(i32) as usize);
    }
    let (tx, rx) = channel();
    let _ = TOUCH.set(std::sync::Mutex::new(tx.clone()));
    playback::init();
    own::init();
    let mut face = Face { child: None, state: String::new() };
    face.start();
    if !borrowed() {
        start_input(&tx);
        start_rotate(&tx);
    }
    // the power key's path: every loop already knows Ev::Power (toggle)
    { let tx = tx.clone(); std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(250));
        let r = SCREEN_REQ.swap(0, Ordering::Relaxed);
        let dark = DARK.load(Ordering::Relaxed);
        if (r == 1 && dark) || (r == 2 && !dark) {
            log(if r == 1 { "remote: screen on" } else { "remote: screen off" });
            if r == 2 { HANGUP.store(true, Ordering::Relaxed); }
            if tx.send(Ev::Power).is_err() { break; }
        }
    }); }
    claude::begin();
    loop {
        if TERM.load(Ordering::Relaxed){break;}
        let mut wake=false;
        if DARK.load(Ordering::Relaxed){
            let (end,hit)=power::wait_dark(&mut face,&rx);
            wake=hit;
            match end{Some(End::Exit)=>break,Some(End::Home)=>{suspend(&mut face,&rx);continue},_=>{}}
        }
        face.show("DANG KET NOI");
        let end = if std::fs::read_to_string("backend").unwrap_or_default().trim()=="muse" {
            if wake {let _=tx.send(Ev::Down);}
            match muse::session(&mut face,&rx) {
                Ok(end)=>Some(end),
                Err(e)=>{log(&format!("Muse: {e}"));face.show("ERROR");wait(&rx,&mut face,Duration::from_secs(3))}
            }
        } else {match connect() {
            Ok(Link::Activate(code)) => { face.show(&format!("MA {code}")); wait(&rx, &mut face, Duration::from_secs(10)) }
            Ok(Link::Ready(ws, sid, rate)) => match session(ws, sid, rate, &mut face, &tx, &rx,wake) {
                Ok(End::Lost) => None,
                Ok(e) => Some(e),
                Err(e) => { log(&format!("error: {e}")); face.show("ERROR"); wait(&rx, &mut face, Duration::from_secs(3)) }
            },
            Err(e) => { log(&format!("error: {e}")); face.show(&format!("ERROR {}", e.split(':').next().unwrap_or("?"))); wait(&rx, &mut face, Duration::from_secs(3)) }
        }};
        match end {
            Some(End::Exit) => break,
            Some(End::Home) => suspend(&mut face, &rx),
            _ => {}
        }
    }
    face.screen(false);
    accel(false);
    face.stop();
    own::accept();
}
