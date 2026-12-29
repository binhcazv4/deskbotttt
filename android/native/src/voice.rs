//! The talk with the Xiaozhi server: a WebSocket with Opus sound both ways and
//! JSON lines beside it (the same as DeskBot elsewhere, src/main.rs).
//!
//! There is a connection only while there is something to say. A touch opens the
//! microphone at once; what is said meanwhile waits until the server is there.
use crate::ears::{self, Ears, Heard};
use crate::react::React;
use crate::{chat, conf, opus, roles};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tungstenite::client::IntoClientRequest;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

type Ws = WebSocket<MaybeTlsStream<TcpStream>>;

/// 60 ms at 16 kHz: what the server is sent
pub const FRAME: usize = 960;
pub const OTA: &str = if cfg!(test) {
    "http://127.0.0.1:9/"
} else if cfg!(all(target_os = "android", target_arch = "x86_64")) {
    // the emulator: tests never go to the real one, so this build does not know it
    "http://10.0.2.2:8000/ota/"
} else {
    "https://api.tenclass.net/xiaozhi/ota/"
};
/// said while the connection is made: at most so many frames (12 s)
const EARLY: usize = 200;
/// what the server is sent once more when it begins to listen again: so many
/// frames. (Before that there was the silence that ended the sentence)
const AGAIN: usize = 10;

pub enum Ev {
    /// begin a talk; stop it; cut an answer short
    Tap,
    /// one sentence, as long as the finger is there
    Hold,
    Release,
    /// only write down what is said: it goes there, nothing answers it. Over when
    /// nobody has said anything for so many seconds (0: as after any sentence)
    Write(Sender<String>, u64),
    /// a talk that knows what is new (another role, something to look at): not
    /// over the connection that is still there. A line about it
    Anew(String),
    /// away with all of it
    Cancel,
    /// from the microphone: which time it was opened, 60 ms
    Mic(u32, Vec<i16>),
    /// it cannot be opened
    Deaf(u32, String),
    /// a tool has finished: session, answer
    Reply(String, Value),
}

/// What a tool wants of the talk it was called in
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wish {
    /// the user's own voice, as the server got it: so many sentences ago
    Replay(usize),
    /// after this answer it does not listen any more
    End,
    /// the same, and it lies still for a while
    Doze,
    /// another microphone was chosen
    Mic,
}
static WISHES: Mutex<Vec<Wish>> = Mutex::new(Vec::new());
pub fn wish(w: Wish) {
    WISHES.lock().unwrap().push(w);
}
/// so many sentences can be played back now
pub static TAPED: AtomicUsize = AtomicUsize::new(0);
/// so many seconds it lies still when it was told off
pub const DOZE: u32 = 30 * 60;

/// What the server was given to hear, packet by packet, and whether somebody
/// spoke in it: only for as long as a talk goes on
#[derive(Default)]
struct Tape {
    now: VecDeque<(Vec<u8>, bool)>,
    /// the last sentences, the newest first
    said: VecDeque<Vec<Vec<u8>>>,
}
impl Tape {
    /// 20 s of one sentence, so many sentences
    const LONG: usize = 20_000 / 60;
    const MOST: usize = 3;
    fn keep(&mut self, p: &[u8], speech: bool) {
        if self.now.len() >= Self::LONG {
            self.now.pop_front();
        }
        self.now.push_back((p.to_vec(), speech));
    }
    /// a sentence was understood: without the quiet around it
    fn cut(&mut self) {
        let l = std::mem::take(&mut self.now);
        if let (Some(a), Some(b)) = (l.iter().position(|p| p.1), l.iter().rposition(|p| p.1)) {
            self.said.push_front(l.into_iter().take(b + 6).skip(a.saturating_sub(5)).map(|p| p.0).collect());
            self.said.truncate(Self::MOST);
        }
        TAPED.store(self.said.len(), Ordering::Relaxed);
    }
    /// at this rate; none: nobody said so much
    fn play(&self, n: usize, rate: u32) -> Option<Vec<i16>> {
        let mut dec = opus::Decoder::new(rate).ok()?;
        let mut pcm = vec![0i16; rate as usize * 12 / 100];
        let mut out = Vec::new();
        for p in self.said.get(n)? {
            let k = dec.decode(p, &mut pcm).ok()?;
            out.extend_from_slice(&pcm[..k]);
        }
        Some(out)
    }
}

/// What the talk needs of the device
pub trait Body {
    /// a line for the face
    fn face(&self, line: &str);
    /// open the microphone, its frames come as Ev::Mic with this number; 0: close it
    fn mic(&self, n: u32);
    fn speaker(&self, rate: u32) -> Result<Box<dyn Out>, String>;
    /// where the sound goes to and how loud: another echo each time
    fn way(&self) -> String {
        String::new()
    }
    /// others are quiet meanwhile
    fn focus(&self, on: bool);
    /// a message of the server's tools; what comes later comes as Ev::Reply
    fn mcp(&self, msg: &Value, session: &str) -> Option<Value>;
    /// the talk is over, nothing is needed for a while
    fn rest(&self) {}
    fn log(&self, s: &str);
}

/// a loudspeaker
pub trait Out {
    fn push(&mut self, pcm: &[i16]);
    /// nothing more comes
    fn end(&mut self);
    /// all of it was heard
    fn over(&self) -> bool;
    /// how loud each part of it was since the last time this was asked
    fn loud(&self) -> ears::Parts {
        ears::Parts::default()
    }
    /// quieter: somebody may be talking
    fn duck(&mut self, _on: bool) {}
}

/// The loudspeaker of an answer that is only read (setting `voice` 0): it
/// takes as long as the words would have, and a little more for the last of them
struct Hush {
    rate: u32,
    n: usize,
    since: Option<Instant>,
    ended: bool,
}
impl Out for Hush {
    fn push(&mut self, pcm: &[i16]) {
        self.since.get_or_insert_with(Instant::now);
        self.n += pcm.len();
    }
    fn end(&mut self) {
        self.ended = true;
    }
    fn over(&self) -> bool {
        let after = if cfg!(test) { 0.05 } else { 2.5 * crate::own::num("stay") as f32 };
        self.ended && self.since.is_none_or(|t| t.elapsed().as_secs_f32() > self.n as f32 / self.rate as f32 + after)
    }
}

/// how long things last
#[derive(Clone, Copy)]
pub struct Times {
    /// nobody says anything: the talk is over
    pub quiet: Duration,
    /// the connection stays for another question
    pub linger: Duration,
    /// no answer
    pub answer: Duration,
    /// it listens at most so long without a sentence that is one
    pub open: Duration,
    /// asking whether the code was typed in
    pub again: Duration,
}
pub const TIMES: Times = Times { quiet: Duration::from_secs(12), linger: Duration::from_secs(25), answer: Duration::from_secs(14), open: Duration::from_secs(45), again: Duration::from_secs(4) };

/// The microphone's sound for the server's ears: no hum, not too quiet. It
/// learns how loud to make it from speech only: between two sentences the noise
/// stays as low as it is, or the server does not hear where a sentence ends.
pub struct Agc {
    x: f32,
    y: f32,
    gain: f32,
    /// how loud the room is without speech
    floor: f32,
    /// this frame is speech, most likely
    pub speech: bool,
}
impl Default for Agc {
    fn default() -> Self {
        Agc { x: 0.0, y: 0.0, gain: 2.0, floor: 90.0, speech: false }
    }
}
impl Agc {
    pub fn process(&mut self, f: &mut [i16]) {
        let mut v: Vec<f32> = Vec::with_capacity(f.len());
        for s in f.iter() {
            let x = *s as f32;
            self.y = 0.969 * (self.y + x - self.x);
            self.x = x;
            v.push(self.y);
        }
        // (the quietest part of the frame is the room's: speech has gaps)
        let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt();
        let low = v.chunks(v.len().div_ceil(6).max(1)).map(rms).fold(f32::MAX, f32::min).max(12.0);
        self.floor = if low < self.floor { low + (self.floor - low) * 0.6 } else { self.floor + (low - self.floor).min(self.floor * 0.02) };
        self.speech = rms(&v) > (self.floor * 2.2).max(110.0);
        let peak = v.iter().fold(0f32, |m, x| m.max(x.abs())).max(300.0);
        let want = (14000.0 / peak).clamp(1.0, 6.0);
        let old = self.gain;
        if want < old {
            self.gain = want;
        } else if self.speech {
            self.gain = old + (want - old) * 0.06;
        }
        // louder over the whole frame, quieter within 5 ms: no step in it
        let ramp = if self.gain < old { 80.0 } else { f.len() as f32 };
        for (n, (s, x)) in f.iter_mut().zip(v).enumerate() {
            let y = x * (old + (self.gain - old) * (n as f32 / ramp).min(1.0));
            // bent, not cut, above 24000
            let y = if y.abs() > 24000.0 { y.signum() * (24000.0 + (y.abs() - 24000.0) * 0.2) } else { y };
            *s = y.clamp(-32767.0, 32767.0) as i16;
        }
    }
}

/// The last things the server understood, and how loud it was: for "it hears
/// something else" (`test heard`). Only in memory, never sent anywhere.
static HEARD: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
pub fn note(s: String) {
    let mut h = HEARD.lock().unwrap();
    if h.len() >= 40 {
        h.pop_front();
    }
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    h.push_back(format!("{} {}", crate::own::clock(t), s.chars().take(300).collect::<String>()));
}
pub fn heard() -> String {
    HEARD.lock().unwrap().iter().cloned().collect::<Vec<_>>().join("\n")
}

/// how loud it is, 0..100: a syllable is well above what is between two
pub fn level(f: &[i16]) -> i32 {
    let e: f32 = f.iter().map(|s| (*s as f32).powi(2)).sum::<f32>() / f.len().max(1) as f32;
    ((e.sqrt() - 180.0).max(0.0) / 45.0).min(100.0) as i32
}

// ---- what is played --------------------------------------------------------

#[derive(PartialEq, Debug)]
pub enum Take {
    /// nothing to play yet
    Wait,
    /// so many samples
    Play(usize),
    Over,
}

/// The answer between the network and the loudspeaker: it begins when a little
/// has come, so that a late packet does not cut a word
pub struct Flow {
    q: VecDeque<i16>,
    start: usize,
    primed: bool,
    since: Option<Instant>,
    ended: bool,
    // the loudspeaker is small and may be loud
    x: f32,
    y: f32,
}
impl Flow {
    pub fn new(rate: u32) -> Flow {
        Flow { q: VecDeque::new(), start: rate as usize * 24 / 100, primed: false, since: None, ended: false, x: 0.0, y: 0.0 }
    }
    pub fn push(&mut self, pcm: &[i16]) {
        self.q.extend(pcm);
        self.since.get_or_insert_with(Instant::now);
    }
    pub fn end(&mut self) {
        self.ended = true;
    }
    /// be quiet at once, without a click
    pub fn cut(&mut self) {
        self.q.truncate(240);
        let n = self.q.len();
        for (k, s) in self.q.iter_mut().enumerate() {
            *s = (*s as i32 * (n - k) as i32 / n as i32) as i16;
        }
        self.ended = true;
        self.primed = true;
    }
    pub fn take(&mut self, out: &mut [i16]) -> Take {
        if self.q.is_empty() {
            self.primed = false;
            self.since = None;
            return if self.ended { Take::Over } else { Take::Wait };
        }
        if !self.primed && !self.ended && self.q.len() < self.start && self.since.is_some_and(|t| t.elapsed() < Duration::from_millis(300)) {
            return Take::Wait;
        }
        self.primed = true;
        let n = self.q.len().min(out.len());
        for (o, s) in out.iter_mut().zip(self.q.drain(..n)) {
            let x = s as f32;
            self.y = 0.985 * (self.y + x - self.x);
            self.x = x;
            let more = (self.y.abs() - 24000.0).max(0.0);
            *o = (self.y.signum() * (self.y.abs().min(24000.0) + more / (1.0 + more / 8000.0))) as i16;
        }
        Take::Play(n)
    }
}

// ---- the way there -----------------------------------------------------------

/// who this is for the server: (Device-Id, Client-Id), made up once
pub fn identity() -> (String, String) {
    let uid = conf::get("id").filter(|s| s.len() == 36).unwrap_or_else(|| {
        let mut b = [0u8; 16];
        let _ = std::fs::File::open("/dev/urandom").and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b));
        b[6] = (b[6] & 0x0f) | 0x40;
        b[8] = (b[8] & 0x3f) | 0x80;
        let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
        let id = format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32]);
        conf::set(&[("id", Some(id.clone()))]);
        id
    });
    let hex = uid.replace('-', "");
    let mac = format!("02:{}", (0..5).map(|i| &hex[i * 2..i * 2 + 2]).collect::<Vec<_>>().join(":"));
    (mac, uid)
}

enum Link {
    Ready(Box<Ws>, String, u32),
    Code(String),
}

/// the server's address: the user may have one of their own
fn home(or: &str) -> String {
    conf::get("ota").filter(|s| s.starts_with("http")).unwrap_or_else(|| or.into())
}

/// asks where the server is; the code to type in, when it does not know us yet
fn ask(ota: &str) -> Result<Result<(String, String), String>, String> {
    let (mac, uid) = identity();
    let body = json!({"version": 2, "language": "vi-VN", "mac_address": mac, "uuid": uid, "chip_model_name": "esp32s3",
        "application": {"name": "deskbot", "version": "1.9.0"}, "board": {"type": "bread-compact-wifi", "mac": mac}});
    let r: Value = ureq::builder()
        .timeout_connect(Duration::from_secs(5))
        .timeout(Duration::from_secs(10))
        .build()
        .post(ota)
        .set("Device-Id", &mac)
        .set("Client-Id", &uid)
        .set("Protocol-Version", "1")
        .set("Accept-Language", "vi-VN")
        .set("User-Agent", "bread-compact-wifi/1.9.0")
        .set("Activation-Version", "1")
        .send_json(body)
        .map_err(|e| net(&e.to_string()))?
        .into_json()
        .map_err(|e| e.to_string())?;
    if let Some(a) = r.get("activation") {
        let code = a.get("code").map(|c| c.as_str().map(String::from).unwrap_or_else(|| c.to_string())).unwrap_or_default();
        return Ok(Err(code));
    }
    let url = r["websocket"]["url"].as_str().ok_or("máy chủ không cho địa chỉ")?.to_string();
    // (one's own server at home may do without)
    if !url.starts_with("wss://") && ota.starts_with("https://") {
        return Err("máy chủ đòi kết nối không mã hoá".into());
    }
    Ok(Ok((url, r["websocket"]["token"].as_str().unwrap_or("").to_string())))
}

fn net(e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("dns") || l.contains("resolve") || l.contains("lookup") || l.contains("unreachable") { "không có mạng".into() } else { "không tới được máy chủ".into() }
}

/// `hands`: it may use the tools
fn open(url: &str, token: &str, hands: bool) -> Result<Link, String> {
    let (mac, uid) = identity();
    let mut req = url.into_client_request().map_err(|e| e.to_string())?;
    let host = req.uri().host().unwrap_or("").to_string();
    let port = req.uri().port_u16().unwrap_or(if url.starts_with("wss") { 443 } else { 80 });
    let h = req.headers_mut();
    for (k, v) in [("Device-Id", mac.as_str()), ("Client-Id", uid.as_str()), ("Protocol-Version", "1")] {
        h.insert(k, v.parse().map_err(|_| "tên máy")?);
    }
    if !token.is_empty() {
        let t = token.strip_prefix("Bearer ").unwrap_or(token);
        h.insert("Authorization", format!("Bearer {t}").parse().map_err(|_| "token")?);
    }
    // each address for a moment only: one that is not there would hold us for minutes
    let mut tcp = Err("không có mạng".to_string());
    for a in (host.as_str(), port).to_socket_addrs().map_err(|_| "không có mạng")?.take(4) {
        tcp = TcpStream::connect_timeout(&a, Duration::from_secs(4)).map_err(|e| net(&e.to_string()));
        if tcp.is_ok() {
            break;
        }
    }
    let tcp = tcp?;
    let _ = tcp.set_nodelay(true);
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(8)));
    let _ = tcp.set_write_timeout(Some(Duration::from_secs(8)));
    let (mut ws, _) = tungstenite::client_tls(req, tcp).map_err(|e| format!("ws: {e}"))?;
    ws.send(Message::text(
        json!({"type": "hello", "version": 1, "transport": "websocket", "features": {"mcp": hands},
            "audio_params": {"format": "opus", "sample_rate": 16000, "channels": 1, "frame_duration": 60}})
        .to_string(),
    ))
    .map_err(|e| e.to_string())?;
    let hello: Value = loop {
        if let Message::Text(t) = ws.read().map_err(|e| format!("hello: {e}"))? {
            break serde_json::from_str(&t).map_err(|e| e.to_string())?;
        }
    };
    if hello["type"] != "hello" {
        return Err("máy chủ không chào lại".into());
    }
    let rate = hello["audio_params"]["sample_rate"].as_u64().unwrap_or(24000) as u32;
    if ![8000, 12000, 16000, 24000, 48000].contains(&rate) {
        return Err("tần số lạ".into());
    }
    Ok(Link::Ready(Box::new(ws), hello["session_id"].as_str().unwrap_or("").to_string(), rate))
}

/// A network that came a moment ago is not ready at once, and one that went a
/// moment ago comes back: once more then. (What is said meanwhile is kept)
fn connect(ota: &str, hands: bool) -> Result<Link, String> {
    let r = there(ota, hands);
    if r.is_err() && crate::place::steady(Duration::from_secs(6)).is_ok_and(|t| t < Duration::from_secs(8)) {
        std::thread::sleep(Duration::from_millis(900));
        return there(ota, hands);
    }
    r
}
/// Straight there with what the server said last time; asks again when that
/// does not work any more
fn there(ota: &str, hands: bool) -> Result<Link, String> {
    if let (Some(url), Some(token), true) = (conf::get("ws_url"), conf::get("ws_token"), conf::get("ws_from").as_deref() == Some(ota)) {
        if let Ok(l) = open(&url, &token, hands) {
            return Ok(l);
        }
    }
    match ask(ota)? {
        Err(code) => Ok(Link::Code(code)),
        Ok((url, token)) => {
            keep(ota, &url, &token);
            open(&url, &token, hands)
        }
    }
}

/// A moment on the line without a talk, for what the server tells everybody who
/// calls: where pictures go to (eye.rs)
pub fn greet() -> Result<(), String> {
    let Link::Ready(mut ws, sid, _) = connect(&home(OTA), true)? else { return Err("chưa ghép với xiaozhi.me: chạm vào t một cái".into()) };
    patience(&ws, Duration::from_millis(200));
    let (end, mut told) = (Instant::now() + Duration::from_secs(6), false);
    while !told && Instant::now() < end {
        match ws.read() {
            Ok(Message::Text(t)) => {
                let m: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
                if m["type"] == "mcp" {
                    told = m["payload"]["method"] == "initialize";
                    if let Some(p) = crate::tools::handle(&m["payload"], |_| {}) {
                        let _ = ws.send(Message::text(json!({"session_id": sid, "type": "mcp", "payload": p}).to_string()));
                    }
                }
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(e) => return Err(format!("ws: {e}")),
        }
    }
    let _ = ws.close(None);
    let _ = ws.flush();
    if told { Ok(()) } else { Err("máy chủ không cho mắt".into()) }
}

fn keep(ota: &str, url: &str, token: &str) {
    conf::set(&[("ws_url", Some(url.into())), ("ws_token", Some(token.into())), ("ws_from", Some(ota.into()))]);
}

fn patience(ws: &Ws, t: Duration) {
    let tcp = match ws.get_ref() {
        MaybeTlsStream::Plain(s) => s,
        MaybeTlsStream::Rustls(s) => s.get_ref(),
        _ => return,
    };
    let _ = tcp.set_read_timeout(Some(t));
}

// ---- the talk --------------------------------------------------------------

pub struct Voice<B: Body> {
    body: B,
    rx: Receiver<Ev>,
    react: React,
    ota: String,
    times: Times,
    /// the number of the microphone's last opening
    n: u32,
    /// it is open
    on: bool,
    ears: Ears,
    /// this question, and what it said to it so far
    asked: String,
    answer: String,
    /// the user said goodbye; and wants it to be quiet for a while
    bye: bool,
    doze: bool,
    /// told to stop: what still comes of that talk is for nobody, until the next
    /// question
    away: bool,
    tape: Tape,
    /// where what is written down goes to, and how long it waits for more
    pen: Option<Sender<String>>,
    wait: Duration,
    /// the last time there was something to write down
    wrote: Instant,
    /// shown when it begins to listen
    hint: String,
    /// what came while something else was still going on
    later: Option<Ev>,
}

#[derive(Clone, Copy, PartialEq)]
enum How {
    /// sentence by sentence, until nobody says anything
    Talk,
    /// one sentence, as long as the finger is there
    Hold,
    /// what is said is only written down
    Write,
}

/// why a session ends
enum End {
    /// by the user, or nothing more to say
    Over,
    /// by the server; begin again when it was in the middle of something
    Lost(bool),
}

impl<B: Body> Voice<B> {
    pub fn new(body: B, rx: Receiver<Ev>, ota: &str, times: Times, seed: u32) -> Self {
        let margin = conf::get("cut_margin").and_then(|s| s.parse().ok()).unwrap_or(ears::MARGIN);
        Voice { body, rx, react: React::new(seed), ota: ota.into(), times, n: 0, on: false, ears: Ears::new(margin), asked: String::new(), answer: String::new(), bye: false, doze: false, away: false, tape: Tape::default(), pen: None, wait: Duration::ZERO, wrote: Instant::now(), hint: String::new(), later: None }
    }

    pub fn run(&mut self) {
        while let Ok(e) = self.later.take().map_or_else(|| self.rx.recv(), Ok) {
            self.pen = None;
            let how = match e {
                Ev::Tap => How::Talk,
                Ev::Anew(s) => {
                    self.hint = s;
                    How::Talk
                }
                Ev::Hold => How::Hold,
                Ev::Write(to, secs) => {
                    (self.pen, self.wait, self.wrote) = (Some(to), Duration::from_secs(secs), Instant::now());
                    How::Write
                }
                _ => continue,
            };
            // (a server that hangs up at the first word is asked once more)
            let mut turn = 0;
            while turn < 2 {
                (self.bye, self.doze, self.away) = (false, false, false);
                WISHES.lock().unwrap().clear();
                let r = self.talk(how);
                self.shut();
                self.body.focus(false);
                self.diary();
                self.tape = Tape::default();
                TAPED.store(0, Ordering::Relaxed);
                match r {
                    // (a lecture is longer than a connection, a lift or a call: on with it)
                    Ok(End::Lost(_)) | Err(_) if how == How::Write && !self.wait.is_zero() && self.wrote.elapsed() < self.wait => {
                        if self.pause() {
                            continue;
                        }
                        self.body.face("READY");
                    }
                    Ok(End::Lost(true)) if turn == 0 && how != How::Hold => {
                        turn = 1;
                        conf::set(&[("ws_token", None)]);
                        continue;
                    }
                    Ok(_) => {
                        self.body.face("READY");
                        if self.doze {
                            self.body.face(&format!("@DOZE {DOZE}"));
                        }
                    }
                    Err(e) => {
                        self.body.log(&format!("talk: {e}"));
                        self.body.face("ERROR");
                        self.body.face(&format!("@TXT {}", upper(&e)));
                    }
                }
                break;
            }
            self.pen = None;
            self.body.rest();
        }
    }

    /// a moment before it is tried again; false: nobody wants that any more
    fn pause(&mut self) -> bool {
        let until = Instant::now() + self.times.again.min(Duration::from_millis(1500));
        loop {
            match self.rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(e @ (Ev::Write(..) | Ev::Anew(_))) => {
                    self.later = Some(e);
                    return false;
                }
                Ok(Ev::Tap | Ev::Hold | Ev::Cancel) | Err(RecvTimeoutError::Disconnected) => return false,
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => return true,
            }
        }
    }

    /// (it may be open already: for whoever talks over an answer)
    fn listen(&mut self) {
        if !self.on {
            self.n += 1;
            self.on = true;
            self.body.mic(self.n);
        }
        self.body.face("LISTENING");
    }
    fn shut(&mut self) {
        self.on = false;
        self.body.mic(0);
    }
    /// what was talked about, for the next time (not in the way of the sound)
    fn diary(&mut self) {
        let (u, b) = (std::mem::take(&mut self.asked), std::mem::take(&mut self.answer));
        if !u.is_empty() && !b.is_empty() {
            let write = move || chat::said(&u, &b);
            if cfg!(test) {
                write();
            } else {
                let _ = std::thread::Builder::new().name("diary".into()).spawn(write);
            }
        }
    }

    fn talk(&mut self, how: How) -> Result<End, String> {
        let hold = how == How::Hold;
        // (first what is seen)
        self.on = false;
        self.listen();
        let hint = std::mem::take(&mut self.hint);
        if !hint.is_empty() {
            self.body.face(&format!("@TXT {hint}"));
        }
        self.body.focus(true);
        let (tx, linked) = channel();
        let ota = home(&self.ota);
        let _ = std::thread::Builder::new().name("connect".into()).spawn(move || {
            let _ = tx.send(connect(&ota, how != How::Write));
        });
        let mut early: VecDeque<(Vec<i16>, bool)> = VecDeque::new();
        let mut agc = Agc::default();
        let mut released = false;
        let link = loop {
            match linked.try_recv() {
                Ok(l) => break l?,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return Err("không nối được".into()),
                Err(_) => {}
            }
            match self.rx.recv_timeout(Duration::from_millis(40)) {
                Ok(Ev::Mic(n, mut f)) if n == self.n && !released => {
                    agc.process(&mut f);
                    self.body.face(&format!("@LVL {}", level(&f)));
                    if early.len() >= EARLY {
                        early.pop_front();
                    }
                    early.push_back((f, agc.speech));
                }
                Ok(Ev::Deaf(n, e)) if n == self.n => return Err(e),
                Ok(Ev::Tap | Ev::Cancel) => return Ok(End::Over),
                Ok(e @ (Ev::Write(..) | Ev::Anew(_))) => {
                    self.later = Some(e);
                    return Ok(End::Over);
                }
                Ok(Ev::Release) if hold => {
                    released = true;
                    self.shut();
                    self.body.face("DANG NGHI");
                }
                Err(RecvTimeoutError::Disconnected) => return Ok(End::Over),
                _ => {}
            }
        };
        match link {
            Link::Code(code) => self.wait_for_code(&code),
            Link::Ready(ws, sid, rate) => self.session(*ws, sid, rate, how, released, early, agc),
        }
    }

    /// the user types the code on the server's page; then it knows us
    fn wait_for_code(&mut self, code: &str) -> Result<End, String> {
        self.shut();
        self.body.focus(false);
        self.body.face(&format!("MA {code}"));
        let until = Instant::now() + Duration::from_secs(300);
        while Instant::now() < until {
            match self.rx.recv_timeout(self.times.again) {
                Ok(Ev::Tap | Ev::Cancel) | Err(RecvTimeoutError::Disconnected) => return Ok(End::Over),
                Err(RecvTimeoutError::Timeout) => {}
                Ok(_) => continue,
            }
            let ota = home(&self.ota);
            if let Ok(Ok((url, token))) = ask(&ota) {
                keep(&ota, &url, &token);
                self.body.face("SPEAKING");
                self.body.face("@EMO celebrating");
                self.body.face("@TXT Xong, t được nhận rồi! Chạm vào t để nói chuyện nha.");
                let _ = self.rx.recv_timeout(self.times.again);
                return Ok(End::Over);
            }
        }
        Ok(End::Over)
    }

    #[allow(clippy::too_many_arguments)]
    fn session(&mut self, mut ws: Ws, sid: String, rate: u32, how: How, released: bool, early: VecDeque<(Vec<i16>, bool)>, mut agc: Agc) -> Result<End, String> {
        let hold = how == How::Hold;
        let mut enc = opus::Encoder::new()?;
        let mut dec = opus::Decoder::new(rate)?;
        let mut pcm = vec![0i16; rate as usize * 12 / 100];
        let send = |ws: &mut Ws, v: Value| ws.send(Message::text(v.to_string())).map_err(|e| format!("ws: {e}"));
        let listen = |ws: &mut Ws, state: &str, mode: &str| send(ws, json!({"type": "listen", "session_id": sid, "state": state, "mode": mode}));
        // (what the server sends, for whoever looks for a fault: `test heard`)
        let trace = conf::get("trace").is_some();
        patience(&ws, Duration::from_millis(30));

        // a tap: a talk, the server hears where a sentence ends. A finger that
        // stays: one sentence
        let mut talk = !hold;
        let mut open = !released;
        let mut said = early.len();
        listen(&mut ws, "start", if hold { "manual" } else { "auto" })?;
        for (f, speech) in early {
            self.give(&mut ws, &mut enc, &f, speech)?;
        }
        let mut waiting: Option<Instant> = None;
        if released {
            listen(&mut ws, "stop", "manual")?;
            waiting = Some(Instant::now());
        }
        let mut out: Option<Box<dyn Out>> = None;
        // the last time something was said, by whom ever
        let mut last = Instant::now();
        let mut since = last;
        // since when nobody wants the rest of this answer: what is still on its
        // way is not heard, until the next sentence is understood
        let mut enough: Option<Instant> = None;
        // the loudest of this sentence; all of it, as the microphone heard it
        let mut loud = 0;
        let mut voice = (0f32, 0f32);
        // the server's turn: nobody else is listened to
        let mut turn = false;
        // it stopped for somebody who talked over it: what it was saying
        let mut cut: Option<String> = None;
        let mut quiet = self.patience(how);
        // sentences written down; frames that are only the room's echo
        let (mut wrote, mut tail) = (0, 0);
        // what was heard last, for the one who writes down
        let mut again: VecDeque<Vec<i16>> = VecDeque::new();
        loop {
            match ws.read() {
                Ok(Message::Binary(b)) => {
                    let n = dec.decode(&b, &mut pcm)?;
                    if out.is_none() && enough.is_none() {
                        out = Some(self.begin(rate, talk)?);
                    }
                    waiting = None;
                    last = Instant::now();
                    if let Some(o) = &mut out {
                        o.push(&pcm[..n]);
                    }
                }
                Ok(Message::Text(t)) => {
                    let m: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
                    if trace {
                        note(format!("< {}", t.chars().take(220).collect::<String>()));
                    }
                    last = Instant::now();
                    match (m["type"].as_str().unwrap_or(""), m["state"].as_str().unwrap_or("")) {
                        // (a sentence that was over just before: it need not answer)
                        ("stt", _) if self.away => send(&mut ws, json!({"type": "abort", "session_id": sid, "reason": "tap"}))?,
                        ("llm" | "tts", _) if self.away => {}
                        ("stt", _) => {
                            let t = m["text"].as_str().unwrap_or("").replace(['\n', '\r'], " ");
                            note(format!("nghe: {t} (to {loud}, ồn {:.0}, tăng {:.1})", agc.floor, agc.gain));
                            loud = 0;
                            // (written down: that was all it had to do. Or it heard itself)
                            let mine = cut.take().map(|own| chat::echo(&t, &own));
                            if let Some(mine) = mine {
                                self.judge(!mine);
                            }
                            if how == How::Write || mine == Some(true) {
                                if how == How::Write && !t.trim().is_empty() {
                                    wrote += 1;
                                    if self.pen.as_ref().is_none_or(|p| p.send(t.trim().into()).is_err()) {
                                        return Ok(End::Over);
                                    }
                                    (since, self.wrote) = (last, last);
                                    if self.wait.is_zero() {
                                        quiet = self.times.quiet.min(Duration::from_secs(5));
                                    }
                                }
                                send(&mut ws, json!({"type": "abort", "session_id": sid}))?;
                                listen(&mut ws, "start", "auto")?;
                                // (it did not listen while it made up its mind)
                                for f in again.drain(..) {
                                    self.give(&mut ws, &mut enc, &f, false)?;
                                }
                                (enough, turn) = (Some(last), false);
                                continue;
                            }
                            enough = None;
                            if voice.1 > 4.0 {
                                self.ears.known(voice.0 / voice.1);
                            }
                            voice = (0.0, 0.0);
                            self.tape.cut();
                            self.diary();
                            self.bye = chat::bye(&t);
                            self.doze = chat::off(&t);
                            roles::goes_on();
                            // (it does not listen while it thinks)
                            waiting = Some(last);
                            if !(talk && cuts()) {
                                self.shut();
                            }
                            self.body.face("DANG NGHI");
                            self.text(&m);
                            self.body.face(&format!("@SAID {t}"));
                            self.asked = t;
                        }
                        ("llm", _) => {
                            if let Some(e) = m["emotion"].as_str() {
                                self.react.sass = crate::own::num("sass") as u8;
                                self.react.rare = crate::luck::on();
                                let n = self.react.answer(e);
                                self.feel(n);
                            }
                        }
                        // (nothing is answered to what is only written down)
                        ("tts", _) if how == How::Write => {}
                        ("tts", "start") => {
                            if enough.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
                                continue;
                            }
                            enough = None;
                            waiting = None;
                            turn = true;
                            if !(talk && cuts()) {
                                self.shut();
                            }
                        }
                        ("tts", "sentence_start") => {
                            if enough.is_some() {
                                continue;
                            }
                            if let Some(s) = m["text"].as_str() {
                                let beats = self.react.beats(s);
                                self.feel(beats[0].1);
                                if out.is_none() {
                                    out = Some(self.begin(rate, talk)?);
                                }
                                self.answer += s.trim();
                                self.answer.push(' ');
                                for (ms, n) in &beats[1..] {
                                    self.body.face(&format!("@EMO+ {ms} {}", crate::feel::FEELS[*n].name));
                                }
                            }
                            self.text(&m);
                        }
                        ("tts", "stop") => {
                            waiting = None;
                            turn = false;
                            match &mut out {
                                Some(o) => o.end(),
                                None if enough.is_none() => self.next(&mut ws, talk, &listen)?,
                                None => {}
                            }
                        }
                        ("mcp", _) if how == How::Write => {}
                        ("mcp", _) => {
                            // (what a tool does takes its time, and so does what it says to that)
                            waiting = waiting.map(|_| last);
                            match self.body.mcp(&m["payload"], &sid) {
                                Some(p) => {
                                    let long = self.wishes(&mut out, rate, talk)?;
                                    waiting = waiting.map(|_| last + long);
                                    send(&mut ws, json!({"session_id": sid, "type": "mcp", "payload": p}))?;
                                }
                                // (Ev::Reply comes, late as it may be)
                                None => waiting = waiting.map(|_| last + Duration::from_secs(crate::tools::LONG)),
                            }
                        }
                        ("goodbye", _) => return Ok(End::Lost(false)),
                        ("alert", _) => self.text(&m),
                        // (a voice message from the server: its words)
                        ("notify", _) => {
                            let t: Vec<&str> = m["subtitles"].as_array().into_iter().flatten().filter_map(|s| s["text"].as_str()).collect();
                            if !t.is_empty() {
                                self.body.face(&format!("@NOTE {}", t.join(" ").replace(['\n', '\r'], " ")));
                            }
                        }
                        _ => {}
                    }
                }
                Ok(Message::Close(_)) => {
                    let mut rest = self.bye || wrote > 0 && self.wait.is_zero() || !open && waiting.is_none() && out.is_none();
                    // (its last words are still to be heard)
                    if let Some(o) = &mut out {
                        o.end();
                        while !o.over() {
                            match self.rx.recv_timeout(Duration::from_millis(30)) {
                                Ok(Ev::Tap | Ev::Hold) => {
                                    rest = false;
                                    break;
                                }
                                Ok(Ev::Cancel) | Err(RecvTimeoutError::Disconnected) => {
                                    rest = true;
                                    break;
                                }
                                _ => {}
                            }
                        }
                    }
                    return Ok(if rest { End::Over } else { End::Lost(true) });
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(e) => {
                    self.body.log(&format!("ws: {e}"));
                    if how == How::Write && !self.wait.is_zero() {
                        return Ok(End::Lost(true));
                    }
                    // (while nobody talks it may go)
                    return if self.bye || wrote > 0 || !open && waiting.is_none() && out.is_none() { Ok(End::Over) } else if said == 0 { Ok(End::Lost(true)) } else { Err("mất kết nối giữa chừng".into()) };
                }
            }
            if out.as_ref().is_some_and(|o| o.over()) {
                out = None;
                last = Instant::now();
                since = last;
                self.diary();
                // (told to go: nobody waits for another question)
                if self.doze {
                    return Ok(End::Over);
                }
                quiet = self.patience(how);
                talk &= !self.bye;
                open = talk;
                self.next(&mut ws, talk, &listen)?;
                // (somebody began before it was through; else the first moment
                // is its own voice, still in the room)
                if self.on && self.ears.begun() {
                    for mut f in self.ears.take() {
                        agc.process(&mut f);
                        self.give(&mut ws, &mut enc, &f, agc.speech)?;
                    }
                } else if self.on {
                    tail = 3;
                }
            }
            if waiting.is_some_and(|t| Instant::now().saturating_duration_since(t) > self.times.answer) {
                return Err("chờ mãi không thấy trả lời".into());
            }
            // nobody there any more: the microphone first, the connection later
            if open && talk && out.is_none() && waiting.is_none() && !turn && (last.elapsed() > quiet || since.elapsed() > self.times.open.max(quiet)) {
                if cut.take().is_some() {
                    self.judge(false);
                }
                listen(&mut ws, "stop", "auto")?;
                if how == How::Write {
                    return Ok(End::Over);
                }
                (talk, open) = (false, false);
                self.stop();
                last = Instant::now();
            }
            if !open && out.is_none() && waiting.is_none() && last.elapsed() > self.times.linger {
                return Ok(End::Over);
            }
            // (a few at a time: the server is heard in between, however busy the
            // phone is)
            for _ in 0..6 {
                let e = match self.rx.try_recv() {
                    Ok(e) => e,
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(_) => return Ok(End::Over),
                };
                match e {
                    Ev::Mic(n, mut f) if n == self.n && open => {
                        if let Some(o) = out.as_mut().filter(|_| talk && self.on) {
                            let h = self.ears.hear(&f, &o.loud());
                            o.duck(h != Heard::Nobody);
                            if h != Heard::Somebody {
                                continue;
                            }
                            // let them talk: it was heard from the first word on
                            note(format!("bị nói chen (biên {:.1})", self.ears.margin()));
                            out = None;
                            (enough, turn, waiting) = (Some(Instant::now()), false, None);
                            last = Instant::now();
                            since = last;
                            cut = Some(self.answer.clone());
                            self.diary();
                            send(&mut ws, json!({"type": "abort", "session_id": sid, "reason": "wake_word_detected"}))?;
                            listen(&mut ws, "start", "auto")?;
                            self.body.face("LISTENING");
                            for mut f in self.ears.take() {
                                agc.process(&mut f);
                                self.give(&mut ws, &mut enc, &f, agc.speech)?;
                            }
                            continue;
                        }
                        if out.is_some() || waiting.is_some() || turn {
                            continue;
                        }
                        if tail > 0 {
                            tail -= 1;
                            continue;
                        }
                        let raw = ears::rms(&f);
                        agc.process(&mut f);
                        let l = level(&f);
                        self.body.face(&format!("@LVL {l}"));
                        if agc.speech {
                            last = Instant::now();
                            loud = loud.max(l);
                            voice = (voice.0 + raw, voice.1 + 1.0);
                        }
                        self.give(&mut ws, &mut enc, &f, agc.speech)?;
                        said += 1;
                        if how == How::Write {
                            again.push_back(f);
                            if again.len() > AGAIN {
                                again.pop_front();
                            }
                        }
                    }
                    // (while it is not its turn it can do without)
                    Ev::Deaf(n, _) if n == self.n && open && (out.is_some() || waiting.is_some() || turn) => self.on = false,
                    Ev::Deaf(n, e) if n == self.n && open => return Err(e),
                    e @ (Ev::Write(..) | Ev::Anew(_)) => {
                        self.later = Some(e);
                        return Ok(End::Over);
                    }
                    Ev::Tap | Ev::Hold | Ev::Cancel if how == How::Write => return Ok(End::Over),
                    Ev::Reply(s, p) if s == sid => {
                        let long = self.wishes(&mut out, rate, talk)?;
                        waiting = waiting.map(|_| Instant::now() + long);
                        send(&mut ws, json!({"session_id": sid, "type": "mcp", "payload": p}))?;
                    }
                    Ev::Tap | Ev::Hold if out.is_some() || waiting.is_some() || turn => {
                        // enough of this answer
                        self.away = false;
                        out = None;
                        (enough, turn) = (Some(Instant::now()), false);
                        waiting = None;
                        self.diary();
                        last = Instant::now();
                        since = last;
                        send(&mut ws, json!({"type": "abort", "session_id": sid, "reason": "tap"}))?;
                        talk = matches!(e, Ev::Tap);
                        open = true;
                        listen(&mut ws, "start", if talk { "auto" } else { "manual" })?;
                        self.listen();
                    }
                    Ev::Tap if open => {
                        listen(&mut ws, "stop", "auto")?;
                        (talk, open) = (false, false);
                        last = Instant::now();
                        self.stop();
                    }
                    Ev::Tap | Ev::Hold => {
                        // another question, the connection is still there
                        self.away = false;
                        talk = matches!(e, Ev::Tap);
                        open = true;
                        last = Instant::now();
                        since = last;
                        self.listen();
                        self.body.focus(true);
                        listen(&mut ws, "start", if talk { "auto" } else { "manual" })?;
                    }
                    Ev::Release if open && !talk => {
                        open = false;
                        self.shut();
                        listen(&mut ws, "stop", "manual")?;
                        self.body.face("DANG NGHI");
                        waiting = Some(Instant::now());
                    }
                    Ev::Cancel => {
                        if out.is_some() || waiting.is_some() {
                            send(&mut ws, json!({"type": "abort", "session_id": sid, "reason": "tap"}))?;
                        }
                        out = None;
                        self.away = true;
                        (enough, turn) = (Some(Instant::now()), false);
                        waiting = None;
                        (talk, open) = (false, false);
                        last = Instant::now();
                        self.stop();
                    }
                    _ => {}
                }
            }
        }
    }

    fn give(&mut self, ws: &mut Ws, enc: &mut opus::Encoder, f: &[i16], speech: bool) -> Result<(), String> {
        let p = enc.encode(f)?;
        self.tape.keep(&p, speech);
        ws.send(Message::binary(p)).map_err(|e| format!("ws: {e}"))
    }

    /// what a tool that has just finished wants; how long that takes to hear
    fn wishes(&mut self, out: &mut Option<Box<dyn Out>>, rate: u32, talk: bool) -> Result<Duration, String> {
        let mut long = Duration::ZERO;
        for w in std::mem::take(&mut *WISHES.lock().unwrap()) {
            match w {
                Wish::End => self.bye = true,
                Wish::Doze => (self.bye, self.doze) = (true, true),
                // (it is opened again when it is needed next)
                Wish::Mic => self.shut(),
                Wish::Replay(_) if self.away => {}
                Wish::Replay(n) => {
                    let Some(pcm) = self.tape.play(n, rate) else { continue };
                    if out.is_none() {
                        *out = Some(self.begin(rate, talk)?);
                    }
                    if let Some(o) = out {
                        // (a breath before what it says to it)
                        o.push(&pcm);
                        o.push(&vec![0; rate as usize / 3]);
                    }
                    long += Duration::from_millis(pcm.len() as u64 * 1000 / u64::from(rate) + 330);
                }
            }
        }
        Ok(long)
    }

    /// it begins to talk; the microphone stays, for whoever talks over it
    fn begin(&mut self, rate: u32, talk: bool) -> Result<Box<dyn Out>, String> {
        if talk && cuts() {
            self.ears.begin(&self.body.way());
            if !self.on {
                self.n += 1;
                self.on = true;
                self.body.mic(self.n);
            }
        } else {
            self.shut();
        }
        let o = self.mouth(rate)?;
        self.body.face("SPEAKING");
        Ok(o)
    }
    /// it stopped for somebody: was there one
    fn judge(&mut self, right: bool) {
        self.ears.judged(right);
        conf::set(&[("cut_margin", Some(format!("{:.2}", self.ears.margin())))]);
    }
    /// how long nobody has to say anything: a role may want more of it
    fn patience(&self, how: How) -> Duration {
        match roles::now() {
            _ if how == How::Write && !self.wait.is_zero() => self.wait,
            Some((r, _)) if how == How::Talk => self.times.quiet.max(Duration::from_secs(r.quiet)),
            _ => self.times.quiet,
        }
    }

    fn mouth(&self, rate: u32) -> Result<Box<dyn Out>, String> {
        if crate::own::num("voice") == 0 { Ok(Box::new(Hush { rate, n: 0, since: None, ended: false })) } else { self.body.speaker(rate) }
    }

    /// an answer was heard: listen again, or rest
    fn next(&mut self, ws: &mut Ws, talk: bool, listen: &impl Fn(&mut Ws, &str, &str) -> Result<(), String>) -> Result<(), String> {
        if talk {
            listen(ws, "start", "auto")?;
            self.listen();
        } else {
            self.stop();
        }
        Ok(())
    }

    /// quiet; the connection may stay a while
    fn stop(&mut self) {
        self.shut();
        self.body.focus(false);
        self.body.face("READY");
    }

    fn feel(&self, n: usize) {
        self.body.face(&format!("@EMO {}", crate::feel::FEELS[n].name));
    }
    fn text(&self, m: &Value) {
        if let Some(t) = m["text"].as_str().or(m["message"].as_str()) {
            let t = t.replace(['\n', '\r'], " ");
            if !t.trim().is_empty() {
                self.body.face(&format!("@TXT {}", t.trim()));
            }
        }
    }
}

/// who talks over it is listened to
fn cuts() -> bool {
    crate::own::num("cut") == 1
}

fn upper(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::mpsc::Sender;
    use std::sync::Arc;

    #[derive(Clone, Default)]
    struct Doll {
        lines: Arc<Mutex<Vec<String>>>,
        heard: Arc<Mutex<Vec<i16>>>,
        mic: Arc<Mutex<u32>>,
        /// how loud the user is; none: as loud as ever
        user: Arc<Mutex<Option<f32>>>,
        /// it takes its time to say something (five times as fast as in life,
        /// like `mouth`), and the microphone hears it
        room: Option<Arc<Mutex<(bool, ears::Parts)>>>,
        /// what a tool does takes so long
        takes: Arc<Mutex<Option<(Duration, Sender<Ev>)>>>,
    }
    struct Loud(usize, Option<Instant>, bool, Arc<Mutex<(bool, ears::Parts)>>);
    impl Loud {
        fn plays(&self) -> bool {
            self.1.is_some_and(|t| t.elapsed().as_millis() * 5 < self.0 as u128 / 24)
        }
    }
    impl Out for Loud {
        fn push(&mut self, p: &[i16]) {
            self.1.get_or_insert_with(Instant::now);
            self.0 += p.len();
        }
        fn end(&mut self) {
            self.2 = true;
        }
        fn over(&self) -> bool {
            self.2 && !self.plays()
        }
        fn loud(&self) -> ears::Parts {
            let mut r = self.3.lock().unwrap();
            r.0 = self.plays();
            if r.0 { r.1 } else { Default::default() }
        }
    }
    impl Drop for Loud {
        fn drop(&mut self) {
            self.3.lock().unwrap().0 = false;
        }
    }
    struct Ear(Arc<Mutex<Vec<i16>>>, Flow, bool);
    impl Out for Ear {
        fn push(&mut self, p: &[i16]) {
            self.1.push(p);
            self.0.lock().unwrap().extend(p);
        }
        fn end(&mut self) {
            self.2 = true;
        }
        fn over(&self) -> bool {
            self.2
        }
    }
    impl Body for Doll {
        fn face(&self, l: &str) {
            if !l.starts_with("@LVL") {
                self.lines.lock().unwrap().push(l.into());
            }
        }
        fn mic(&self, n: u32) {
            *self.mic.lock().unwrap() = n;
        }
        fn speaker(&self, rate: u32) -> Result<Box<dyn Out>, String> {
            Ok(match &self.room {
                Some(r) => Box::new(Loud(0, None, false, r.clone())),
                None => Box::new(Ear(self.heard.clone(), Flow::new(rate), false)),
            })
        }
        fn focus(&self, _: bool) {}
        fn mcp(&self, m: &Value, s: &str) -> Option<Value> {
            let r = json!({"jsonrpc": "2.0", "id": m["id"], "result": {"content": [{"text": "xong"}]}});
            match m["params"]["arguments"]["action"].as_str() {
                Some("replay") => wish(Wish::Replay(0)),
                Some("end") => wish(Wish::Doze),
                _ => {}
            }
            let takes = self.takes.lock().unwrap().clone().filter(|_| m["method"] == "tools/call");
            let Some((t, tx)) = takes else { return Some(r) };
            let s = s.to_string();
            std::thread::spawn(move || {
                std::thread::sleep(t);
                let _ = tx.send(Ev::Reply(s, r));
            });
            None
        }
        fn log(&self, _: &str) {}
    }

    fn server(codes: usize) -> (String, crate::mock::Log) {
        serve(crate::mock::Manner { codes, answers: 9, frames: 5, ..Default::default() })
    }
    fn serve(how: crate::mock::Manner) -> (String, crate::mock::Log) {
        let (http, sock) = (TcpListener::bind("127.0.0.1:0").unwrap(), TcpListener::bind("127.0.0.1:0").unwrap());
        let (url, ws) = (format!("http://{}/ota/", http.local_addr().unwrap()), format!("ws://{}/", sock.local_addr().unwrap()));
        (url, crate::mock::serve(http, sock, ws, how))
    }

    fn wait(what: &str, d: &Doll, f: impl Fn(&[String]) -> bool) {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(8) {
            if f(&d.lines.lock().unwrap()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{what}: {:#?}", d.lines.lock().unwrap());
    }

    /// a voice as long as the microphone is open
    fn mouth(d: &Doll, tx: &Sender<Ev>) {
        let (d, tx) = (d.clone(), tx.clone());
        // (made before: the machine may be slow)
        let (user, own): (Vec<_>, Vec<_>) = (0..90).map(|k| (ears::tests::speech(1, k, 5000.0), ears::tests::speech(2, k, 3000.0))).unzip();
        let heard: Vec<_> = own.iter().map(|f| ears::parts(f, 16000)).collect();
        std::thread::spawn(move || for k in (0..90).cycle() {
            let n = *d.mic.lock().unwrap();
            if n > 0 {
                // (a tenth of what the loudspeaker says comes back)
                let room = d.room.as_ref().map_or(0.0, |r| {
                    let mut r = r.lock().unwrap();
                    r.1 = heard[k];
                    if r.0 { 0.1 } else { 0.0 }
                });
                let loud = d.user.lock().unwrap().unwrap_or(5000.0) / 5000.0;
                let f = user[k].iter().zip(&own[k]).map(|(u, o)| (*u as f32 * loud + *o as f32 * room) as i16).collect();
                if tx.send(Ev::Mic(n, f)).is_err() {
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(12));
        });
    }

    /// the whole way: the code, a tap, a talk, a tap to end it, a finger that stays
    #[test]
    fn a_talk() {
        let dir = std::env::temp_dir().join(format!("deskbot-voice-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        conf::set(&[("random", Some("0".into()))]);
        let (url, log) = server(1);
        let (tx, rx) = channel();
        let d = Doll::default();
        mouth(&d, &tx);
        let times = Times { quiet: Duration::from_secs(5), linger: Duration::from_millis(700), answer: Duration::from_secs(3), open: Duration::from_secs(9), again: Duration::from_millis(150) };
        let mut v = Voice::new(d.clone(), rx, &url, times, 3);
        std::thread::spawn(move || v.run());
        tx.send(Ev::Tap).unwrap();
        wait("the code", &d, |l| l.iter().any(|l| l == "MA 123456"));
        wait("known", &d, |l| l.iter().any(|l| l == "@EMO celebrating") && l.last().unwrap() == "READY");

        d.lines.lock().unwrap().clear();
        tx.send(Ev::Tap).unwrap();
        wait("an answer, and it listens again", &d, |l| l.iter().any(|l| l == "@TXT Haha, có ngay đây!") && l.iter().filter(|l| *l == "LISTENING").count() >= 2);
        let l = d.lines.lock().unwrap().clone();
        let at = |s: &str| l.iter().position(|x| x == s).unwrap_or_else(|| panic!("no {s} in {l:?}"));
        assert!(at("LISTENING") < at("DANG NGHI") && at("DANG NGHI") < at("@TXT mở nhạc đi") && at("@TXT mở nhạc đi") < at("SPEAKING") && at("SPEAKING") < at("@TXT Haha, có ngay đây!"));
        assert!(l.iter().any(|x| ["@EMO laughing", "@EMO giggling", "@EMO rofl", "@EMO gleeful", "@EMO cackling"].contains(&x.as_str())), "{l:?}");
        assert!(d.heard.lock().unwrap().len() >= 10 * 1440 && level(&d.heard.lock().unwrap()) > 40);

        // the end of it, and later the connection's
        tx.send(Ev::Cancel).unwrap();
        wait("rest", &d, |l| l.last().unwrap() == "READY");
        assert_eq!(*d.mic.lock().unwrap(), 0);
        std::thread::sleep(Duration::from_millis(1000));
        let said = log.lock().unwrap().clone();
        assert_eq!(said.iter().filter(|s| *s == "hello").count(), 1, "{said:?}");
        assert!(said.contains(&"listen start auto".into()) && said.contains(&"mcp".into()), "{said:?}");

        // a finger that stays, let go: one sentence and rest
        d.lines.lock().unwrap().clear();
        log.lock().unwrap().clear();
        tx.send(Ev::Hold).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        tx.send(Ev::Release).unwrap();
        wait("one sentence", &d, |l| l.iter().any(|l| l == "@TXT Haha, có ngay đây!") && l.last().unwrap() == "READY");
        let said = log.lock().unwrap().clone();
        assert!(said.contains(&"listen start manual".into()) && !said.contains(&"listen start auto".into()), "{said:?}");
        assert_eq!(*d.mic.lock().unwrap(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// a room with a loudspeaker and somebody who may talk any time
    fn room(name: &str, how: crate::mock::Manner) -> (Doll, Sender<Ev>, crate::mock::Log, std::path::PathBuf, std::sync::MutexGuard<'static, ()>) {
        let dir = std::env::temp_dir().join(format!("deskbot-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let one = conf::alone(dir.to_str().unwrap());
        conf::set(&[("random", Some("0".into()))]);
        let (url, log) = serve(how);
        let (tx, rx) = channel();
        let d = Doll { room: Some(Arc::default()), ..Default::default() };
        mouth(&d, &tx);
        let times = Times { quiet: Duration::from_millis(900), linger: Duration::from_millis(500), answer: Duration::from_secs(3), open: Duration::from_secs(9), again: Duration::from_millis(150) };
        let mut v = Voice::new(d.clone(), rx, &url, times, 3);
        std::thread::spawn(move || v.run());
        (d, tx, log, dir, one)
    }
    fn count(l: &[String], s: &str) -> usize {
        l.iter().filter(|x| *x == s).count()
    }

    #[test]
    fn who_talks_over_it_is_heard() {
        let (d, tx, log, dir, _one) = room("over", crate::mock::Manner { answers: 2, frames: 45, ..Default::default() });
        tx.send(Ev::Tap).unwrap();
        wait("it answers", &d, |l| count(l, "SPEAKING") == 1);
        *d.user.lock().unwrap() = Some(0.0);
        // only its own voice in the room: it goes on
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!((count(&d.lines.lock().unwrap(), "LISTENING"), count(&log.lock().unwrap(), "abort")), (1, 0));
        *d.user.lock().unwrap() = None;
        wait("it listens at once", &d, |l| count(l, "LISTENING") == 2);
        *d.user.lock().unwrap() = Some(0.0);
        // what was said before it noticed is there too: enough for an answer
        wait("and answers that", &d, |l| count(l, "SPEAKING") == 2);
        let said = log.lock().unwrap().clone();
        assert_eq!((count(&said, "abort"), count(&said, "listen start auto"), count(&said, "hello")), (1, 2, 1), "{said:?}");
        assert!(conf::get("cut_margin").unwrap().parse::<f32>().unwrap() < ears::MARGIN);
        wait("then nobody says anything", &d, |l| l.last().unwrap() == "READY");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn its_own_words_are_nobodys() {
        let (d, tx, log, dir, _one) = room("own", crate::mock::Manner { answers: 2, frames: 45, text: "muốn đổi bài thì cứ nói t nghe", ..Default::default() });
        tx.send(Ev::Tap).unwrap();
        wait("it answers", &d, |l| count(l, "SPEAKING") == 1);
        *d.user.lock().unwrap() = Some(0.0);
        std::thread::sleep(Duration::from_millis(500));
        *d.user.lock().unwrap() = None;
        wait("it was interrupted", &d, |l| count(l, "LISTENING") == 2);
        *d.user.lock().unwrap() = Some(0.0);
        wait("by itself: it does not answer that", &d, |l| l.last().unwrap() == "READY");
        assert_eq!((count(&d.lines.lock().unwrap(), "SPEAKING"), count(&log.lock().unwrap(), "abort")), (1, 2));
        assert!(conf::get("cut_margin").unwrap().parse::<f32>().unwrap() > ears::MARGIN);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Told to stop right after a sentence: it is understood only then, and the
    /// answer to it is for nobody. Asked again, it is there again
    #[test]
    fn told_to_stop() {
        let (d, tx, log, dir, _one) = room("stop", crate::mock::Manner { answers: 9, frames: 10, late: 350, ..Default::default() });
        tx.send(Ev::Tap).unwrap();
        wait("listens", &d, |l| l.last().is_some_and(|l| l == "LISTENING"));
        std::thread::sleep(Duration::from_millis(250));
        tx.send(Ev::Cancel).unwrap();
        wait("quiet", &d, |l| l.last().unwrap() == "READY");
        assert_eq!(*d.mic.lock().unwrap(), 0);
        d.lines.lock().unwrap().clear();
        std::thread::sleep(Duration::from_millis(450));
        let l = d.lines.lock().unwrap().clone();
        assert!(l.is_empty(), "{l:?}");
        assert_eq!((count(&log.lock().unwrap(), "abort"), *d.mic.lock().unwrap()), (1, 0));
        tx.send(Ev::Tap).unwrap();
        wait("it answers again", &d, |l| count(l, "SPEAKING") == 1);
        // (in the middle of it: no more, and nothing of it comes later)
        tx.send(Ev::Cancel).unwrap();
        wait("quiet again", &d, |l| l.last().unwrap() == "READY");
        assert!(!d.room.as_ref().unwrap().lock().unwrap().0);
        assert_eq!((count(&log.lock().unwrap(), "hello"), *d.mic.lock().unwrap()), (1, 0));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// told to stop while a tool works: what that wants to be heard is not
    #[test]
    fn told_to_stop_a_tool() {
        let (d, tx, log, dir, _one) = room("stop-tool", crate::mock::Manner { answers: 1, frames: 10, call: Some(r#"{"name": "self.talk", "arguments": {"action": "replay"}}"#), ..Default::default() });
        *d.takes.lock().unwrap() = Some((Duration::from_millis(300), tx.clone()));
        tx.send(Ev::Tap).unwrap();
        wait("it thinks", &d, |l| count(l, "DANG NGHI") == 1);
        std::thread::sleep(Duration::from_millis(100));
        tx.send(Ev::Cancel).unwrap();
        wait("quiet", &d, |l| l.last().unwrap() == "READY");
        std::thread::sleep(Duration::from_millis(400));
        let l = d.lines.lock().unwrap().clone();
        assert!(l.last().unwrap() == "READY" && count(&l, "SPEAKING") == 0, "{l:?}");
        // (the server gets its answer all the same)
        assert!(log.lock().unwrap().iter().any(|l| l.starts_with("used ")));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn goodbye() {
        let (d, tx, log, dir, _one) = room("bye", crate::mock::Manner { answers: 3, frames: 10, text: "thôi t đi ngủ đây", ..Default::default() });
        tx.send(Ev::Tap).unwrap();
        wait("it answers, and that was it", &d, |l| count(l, "SPEAKING") == 1 && l.last().unwrap() == "READY");
        std::thread::sleep(Duration::from_millis(900));
        assert_eq!((count(&d.lines.lock().unwrap(), "LISTENING"), count(&log.lock().unwrap(), "hello"), *d.mic.lock().unwrap()), (1, 1, 0));
        // (and it is known the next time)
        assert!(chat::find("đi ngủ")[0].contains("t đi ngủ đây"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn writes_down() {
        let (d, tx, log, dir, _one) = room("pen", crate::mock::Manner { answers: 2, frames: 10, text: "mai mua sữa nha", ..Default::default() });
        let (to, pen) = channel();
        tx.send(Ev::Write(to, 0)).unwrap();
        for _ in 0..2 {
            assert_eq!(pen.recv_timeout(Duration::from_secs(5)).unwrap(), "mai mua sữa nha");
        }
        // nobody says more: over, and the one who waits for it knows
        *d.user.lock().unwrap() = Some(0.0);
        assert!(pen.recv_timeout(Duration::from_secs(5)).is_err());
        wait("rest", &d, |l| l.last().unwrap() == "READY");
        let l = d.lines.lock().unwrap().clone();
        assert!(count(&l, "SPEAKING") == 0 && !l.iter().any(|l| l.starts_with("@SAID") || l.starts_with("@TXT")), "{l:?}");
        // (it could use nothing meanwhile)
        let said = log.lock().unwrap().clone();
        assert!(count(&said, "mcp") == 0 && count(&said, "abort") == 2, "{said:?}");
        // a talk that is still open makes room for it
        *d.user.lock().unwrap() = None;
        tx.send(Ev::Tap).unwrap();
        wait("listens", &d, |l| count(l, "LISTENING") > 1);
        let (to, pen) = channel();
        tx.send(Ev::Write(to, 0)).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        tx.send(Ev::Cancel).unwrap();
        assert!(pen.recv_timeout(Duration::from_secs(5)).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// a lecture: the server hangs up, the one who writes goes on
    #[test]
    fn writes_down_for_long() {
        let (d, tx, log, dir, _one) = room("lecture", crate::mock::Manner { answers: 2, frames: 10, text: "chương hai", hangs: true, ..Default::default() });
        *d.user.lock().unwrap() = Some(0.5);
        let (to, pen) = channel();
        tx.send(Ev::Write(to, 60)).unwrap();
        for _ in 0..2 {
            assert_eq!(pen.recv_timeout(Duration::from_secs(5)).unwrap(), "chương hai");
        }
        assert!(count(&log.lock().unwrap(), "hello") == 2);
        tx.send(Ev::Tap).unwrap();
        assert!(pen.recv_timeout(Duration::from_secs(5)).is_err());
        wait("rest", &d, |l| l.last().unwrap() == "READY");
        // (a minute of nothing is no reason to stop, a touch is)
        let (d2, tx, _log, dir2) = (d, tx, log, dir);
        let (to, pen) = channel();
        *d2.user.lock().unwrap() = None;
        tx.send(Ev::Write(to, 60)).unwrap();
        assert!(matches!(pen.recv_timeout(Duration::from_millis(2500)), Err(RecvTimeoutError::Timeout)));
        tx.send(Ev::Tap).unwrap();
        assert!(matches!(pen.recv_timeout(Duration::from_secs(5)), Err(RecvTimeoutError::Disconnected)));
        std::fs::remove_dir_all(dir2).unwrap();
    }

    #[test]
    fn looks_at_pictures() {
        let dir = std::env::temp_dir().join(format!("deskbot-eye-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        let (url, log) = server(0);
        conf::set(&[("ota", Some(url))]);
        let _ = crate::eye::ASK.set(greet);
        // nobody talks: it asks where pictures go to, and is not heard
        let j = [0xff, 0xd8, 0xff, 0xe0, 1, 2, 3];
        assert_eq!(crate::eye::explain(&j, "cái gì đây").unwrap(), "Một cái cốc xanh trên bàn gỗ.");
        // the token it had is no longer known
        let eyes = |t: &str| json!({"url": format!("http://127.0.0.1:{}/vision/explain", conf::get("ota").unwrap().rsplit(':').next().unwrap().trim_end_matches("/ota/")), "token": t});
        crate::eye::told(&eyes("old"));
        assert!(crate::eye::explain(&j, "màu gì").is_ok());
        let said = log.lock().unwrap().clone();
        assert!(said.contains(&"vision jpeg cái gì đây".into()) && count(&said, "vision jpeg màu gì") == 2 && !said.iter().any(|s| s.starts_with("listen")), "{said:?}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn plays_back_what_it_heard() {
        let dir = std::env::temp_dir().join(format!("deskbot-back-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        conf::set(&[("random", Some("0".into()))]);
        let (url, log) = serve(crate::mock::Manner { answers: 1, frames: 5, call: Some("{\"name\": \"self.talk\", \"arguments\": {\"action\": \"replay\"}}"), ..Default::default() });
        let (tx, rx) = channel();
        // (a loudspeaker that keeps what it is given)
        let d = Doll::default();
        mouth(&d, &tx);
        let times = Times { quiet: Duration::from_millis(500), linger: Duration::from_millis(300), answer: Duration::from_secs(3), open: Duration::from_secs(9), again: Duration::from_millis(150) };
        let mut v = Voice::new(d.clone(), rx, &url, times, 3);
        std::thread::spawn(move || v.run());
        tx.send(Ev::Tap).unwrap();
        wait("its answer, and it listens again", &d, |l| l.iter().any(|l| l == "@TXT Haha, có ngay đây!") && count(l, "LISTENING") > 1);
        // the user's own voice came first: eight times 60 ms at least, then the answer behind it
        let heard = d.heard.lock().unwrap().clone();
        assert!(heard.len() >= (8 + 5) * 1440 + 8000, "{}", heard.len());
        let of = |from: usize| level(&heard[from * 1440..][..1440 * 3]);
        assert!(of(2) > 30 && of(4) > 30, "{} {}", of(2), of(4));
        assert!(log.lock().unwrap().contains(&"used xong".into()));
        tx.send(Ev::Cancel).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn told_to_go() {
        // by its AI, that understood it so; and lies still then
        let (d, tx, log, dir, _one) = room("off", crate::mock::Manner { answers: 3, frames: 5, text: "ngủ ý của tao là tắt đấy", call: Some("{\"name\": \"self.talk\", \"arguments\": {\"action\": \"end\"}}"), ..Default::default() });
        tx.send(Ev::Tap).unwrap();
        wait("it says something, and that was it", &d, |l| count(l, "SPEAKING") == 1 && l.last().unwrap() == &format!("@DOZE {DOZE}"));
        std::thread::sleep(Duration::from_millis(700));
        assert_eq!((count(&d.lines.lock().unwrap(), "LISTENING"), count(&log.lock().unwrap(), "hello"), *d.mic.lock().unwrap()), (1, 1, 0));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// longer than any answer may take (3 s here)
    #[test]
    fn a_tool_takes_its_time() {
        let (d, tx, log, dir, _one) = room("tool", crate::mock::Manner { answers: 1, frames: 5, call: Some("{\"name\": \"self.camera.take_photo\"}"), ..Default::default() });
        *d.takes.lock().unwrap() = Some((Duration::from_millis(4200), tx.clone()));
        tx.send(Ev::Tap).unwrap();
        wait("the answer to that", &d, |l| count(l, "SPEAKING") == 1);
        assert!(log.lock().unwrap().contains(&"used xong".into()) && count(&d.lines.lock().unwrap(), "ERROR") == 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn no_network() {
        let dir = std::env::temp_dir().join(format!("deskbot-voice-no-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        let (tx, rx) = channel();
        let d = Doll::default();
        let mut v = Voice::new(d.clone(), rx, "http://127.0.0.1:9/", TIMES, 3);
        std::thread::spawn(move || v.run());
        tx.send(Ev::Tap).unwrap();
        wait("says so", &d, |l| l.iter().any(|l| l == "ERROR") && l.last().unwrap() == "@TXT Không tới được máy chủ");
        assert_eq!(*d.mic.lock().unwrap(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// told to be quiet: what is said is answered without a sound, the answer
    /// stays as long as it takes to say
    #[test]
    fn silent() {
        let dir = std::env::temp_dir().join(format!("deskbot-silent-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        conf::set(&[("voice", Some("0".into()))]);
        let (url, _) = server(0);
        let (tx, rx) = channel();
        let d = Doll::default();
        let mut v = Voice::new(d.clone(), rx, &url, TIMES, 3);
        std::thread::spawn(move || v.run());
        mouth(&d, &tx);
        tx.send(Ev::Tap).unwrap();
        wait("it is heard, and answers in words", &d, |l| l.iter().any(|l| l == "@TXT Haha, có ngay đây!") && l.iter().filter(|l| *l == "LISTENING").count() >= 2);
        assert!(d.heard.lock().unwrap().is_empty());
        tx.send(Ev::Cancel).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn sound() {
        // quiet speech becomes louder, a constant offset goes away
        let mut a = Agc::default();
        let mut p = 0;
        for k in 0..120 {
            let mut f: Vec<i16> = (0..FRAME).map(|n| 900 + (((n + k * FRAME) as f32 * 0.12).sin() * 1500.0) as i16).collect();
            a.process(&mut f);
            p = f.iter().map(|s| s.abs()).max().unwrap();
        }
        assert!((7000..=15000).contains(&p), "{p}");
        // noise between two sentences is not made louder, nor taken for speech
        let mut a = Agc::default();
        let mut seed = 7u32;
        let mut noise = move || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 16) as f32 / 32768.0 - 1.0
        };
        let (mut talk, mut quiet, mut wrong) = (0, 0f32, 0);
        for k in 0..200 {
            // (two seconds of speech, four of the room alone)
            let on = k % 100 < 33;
            let mut f: Vec<i16> = (0..FRAME)
                .map(|n| {
                    let t = (n + k * FRAME) as f32 / 16000.0;
                    let voice = if on { (t * 900.0).sin() * 9000.0 * (t * 14.0).sin().max(0.0) } else { 0.0 };
                    (voice + noise() * 400.0) as i16
                })
                .collect();
            let before = f.iter().map(|s| (*s as f32).abs()).sum::<f32>();
            a.process(&mut f);
            talk += (on && a.speech) as i32;
            wrong += (!on && k > 20 && a.speech) as i32;
            if !on {
                quiet = quiet.max(f.iter().map(|s| (*s as f32).abs()).sum::<f32>() / before);
            }
        }
        assert!(talk > 30 && wrong < 4, "{talk} of 66 heard (half of them are gaps), {wrong} wrong");
        assert!(quiet < 2.5, "{quiet} times louder");
        // it waits for a little, plays all of it, and is over
        let mut f = Flow::new(24000);
        let mut o = [0i16; 480];
        f.push(&[1000; 1440]);
        assert_eq!(f.take(&mut o), Take::Wait);
        f.push(&[1000; 1440 * 4]);
        assert_eq!(f.take(&mut o), Take::Play(480));
        f.end();
        let mut n = 480;
        while let Take::Play(k) = f.take(&mut o) {
            n += k;
        }
        assert!(n == 1440 * 5 && f.take(&mut o) == Take::Over);
        // cut: a few samples that fade, then nothing
        let mut f = Flow::new(24000);
        f.push(&(0..24000).map(|n| ((n as f32 * 0.09).sin() * 8000.0) as i16).collect::<Vec<_>>());
        f.take(&mut o);
        f.cut();
        assert_eq!(f.take(&mut o), Take::Play(240));
        assert!(f.take(&mut o) == Take::Over && o[239].abs() < 200);
    }
}
