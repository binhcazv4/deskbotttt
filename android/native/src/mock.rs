//! A pretend Xiaozhi server, for tests here and for the emulator.
use crate::opus;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tungstenite::Message;

/// what the clients said: "hello", "listen start auto", ...
pub type Log = Arc<Mutex<Vec<String>>>;

/// how it answers
#[derive(Clone, Copy, Default)]
pub struct Manner {
    /// it wants a code typed in so many times first
    pub codes: usize,
    /// so many answers, then it only listens
    pub answers: usize,
    /// a sentence is so many times 60 ms long
    pub frames: usize,
    /// thinks a while, and talks as fast as it is heard
    pub slow: bool,
    /// what it understands, whatever is said (nothing: "mở nhạc đi")
    pub text: &'static str,
    /// a tool it uses before it answers: {"name": .., "arguments": ..}
    pub call: Option<&'static str>,
    /// after each sentence it hangs up
    pub hangs: bool,
    /// so many milliseconds until it knows what was said
    pub late: u64,
}

/// Its WebSocket is at `ws`. After eight frames of sound it answers with two
/// sentences
pub fn serve(http: TcpListener, sock: TcpListener, ws: String, how: Manner) -> Log {
    let log = Log::default();
    let l = log.clone();
    let eyes = format!("{}/vision/explain", ws.replacen("ws://", "http://", 1).trim_end_matches('/').rsplit_once(':').map_or(String::new(), |h| format!("{}:{}", h.0, http.local_addr().unwrap().port())));
    std::thread::spawn(move || {
        let mut n = 0;
        for s in http.incoming() {
            let Ok(mut s) = s else { continue };
            // all of it: the head says how much there is
            let (mut b, mut all) = ([0u8; 4096], Vec::new());
            let got = loop {
                match s.read(&mut b) {
                    Ok(k) if k > 0 => all.extend_from_slice(&b[..k]),
                    _ => break String::from_utf8_lossy(&all).into_owned(),
                }
                let t = String::from_utf8_lossy(&all).into_owned();
                let long = t.to_lowercase().split("content-length: ").nth(1).and_then(|l| l.split("\r\n").next()?.trim().parse::<usize>().ok()).unwrap_or(0);
                if all.windows(4).position(|w| w == b"\r\n\r\n").is_some_and(|h| all.len() >= h + 4 + long) {
                    break t;
                }
            };
            if got.starts_with("POST /vision/explain") {
                let q = got.split("name=\"question\"\r\n\r\n").nth(1).and_then(|q| q.split("\r\n").next()).unwrap_or("").to_string();
                let jpeg = all.windows(3).any(|w| w == [0xff, 0xd8, 0xff]);
                let may = got.contains("Bearer v0");
                // (like the real one: it speaks Chinese unless it is told not to, in Chinese)
                let vi = q.contains("只输出");
                l.lock().unwrap().push(format!("vision {} {}", if jpeg { "jpeg" } else { "nothing" }, q.rsplit("问题：").next().unwrap_or("")));
                let (code, j) = if may { ("200 OK", json!({"success": true, "text": if vi { "Một cái cốc xanh trên bàn gỗ." } else { "木桌上有一个蓝色的杯子。" }})) } else { ("401 Unauthorized", json!({"success": false})) };
                let j = j.to_string();
                let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{j}", j.len());
                continue;
            }
            n += 1;
            let known = got.to_lowercase().contains("device-id: 02:");
            let j = if !known || n <= how.codes { json!({"activation": {"code": "123456", "message": "xiaozhi.me"}}) } else { json!({"websocket": {"url": ws, "token": "t0"}}) }.to_string();
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{j}", j.len());
        }
    });
    let l = log.clone();
    let left = Arc::new(Mutex::new(how.answers));
    std::thread::spawn(move || {
        for s in sock.incoming().flatten() {
            let (l, left, eyes) = (l.clone(), left.clone(), eyes.clone());
            std::thread::spawn(move || {
                let _ = talk(s, &l, how, &left, &eyes);
            });
        }
    });
    log
}

fn talk(s: std::net::TcpStream, log: &Log, how: Manner, left: &Mutex<usize>, eyes: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut ws = tungstenite::accept(s).map_err(|e| e.to_string())?;
    let (mut heard, mut answered, mut dec) = (0, false, opus::Decoder::new(16000)?);
    let mut pcm = vec![0i16; 1920];
    loop {
        match ws.read()? {
            Message::Text(t) => {
                let v: Value = serde_json::from_str(&t)?;
                let w = |k: &str| v[k].as_str().unwrap_or("").to_string();
                log.lock().unwrap().push(format!("{} {} {}", w("type"), w("state"), w("mode")).trim().to_string());
                if v["type"] == "hello" {
                    ws.send(Message::text(json!({"type": "hello", "transport": "websocket", "session_id": "s1", "audio_params": {"sample_rate": 24000}}).to_string()))?;
                    if v["features"]["mcp"] == true {
                        ws.send(Message::text(json!({"type": "mcp", "payload": {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"capabilities": {"vision": {"url": eyes, "token": "v0"}}}}}).to_string()))?;
                    }
                }
                if v["state"] == "start" {
                    (heard, answered) = (0, false);
                }
            }
            Message::Binary(b) => {
                if dec.decode(&b, &mut pcm)? != 960 {
                    return Err("not 60 ms".into());
                }
                heard += 1;
                if heard < 8 || answered || *left.lock().unwrap() == 0 {
                    continue;
                }
                *left.lock().unwrap() -= 1;
                answered = true;
                std::thread::sleep(Duration::from_millis(how.late));
                ws.send(Message::text(json!({"type": "stt", "text": if how.text.is_empty() { "mở nhạc đi" } else { how.text }}).to_string()))?;
                if how.hangs {
                    ws.close(None)?;
                    return Ok(());
                }
                if let Some(c) = how.call.and_then(|c| serde_json::from_str::<Value>(c).ok()) {
                    ws.send(Message::text(json!({"type": "mcp", "payload": {"jsonrpc": "2.0", "id": 8, "method": "tools/call", "params": c}}).to_string()))?;
                    loop {
                        if let Message::Text(t) = ws.read()? {
                            let v: Value = serde_json::from_str(&t)?;
                            if v["payload"]["id"] == 8 {
                                log.lock().unwrap().push(format!("used {}", v["payload"]["result"]["content"][0]["text"].as_str().unwrap_or("")));
                                break;
                            }
                        }
                    }
                }
                let mut say = |v: Value| ws.send(Message::text(v.to_string()));
                say(json!({"type": "mcp", "payload": {"jsonrpc": "2.0", "id": 7, "method": "tools/list"}}))?;
                say(json!({"type": "llm", "emotion": "happy", "text": "🙂"}))?;
                if how.slow {
                    std::thread::sleep(Duration::from_millis(900));
                }
                say(json!({"type": "tts", "state": "start"}))?;
                let mut enc = opus::Encoder::at(24000)?;
                let mut n = 0;
                for text in ["Haha, có ngay đây!", "Nhạc lên rồi nè, muốn đổi bài thì cứ nói t nghe, hoặc chạm vào mặt t một cái là t dừng lại ngay."] {
                    ws.send(Message::text(json!({"type": "tts", "state": "sentence_start", "text": text}).to_string()))?;
                    for _ in 0..how.frames {
                        // syllables: four in a second
                        let f: Vec<i16> = (0..1440).map(|k| (n + k) as f32 / 24000.0).map(|t| ((t * 1300.0).sin() * 9000.0 * (t * 12.6).sin().max(0.0)) as i16).collect();
                        n += 1440;
                        ws.send(Message::binary(enc.encode(&f)?))?;
                        if how.slow {
                            std::thread::sleep(Duration::from_millis(57));
                        }
                    }
                }
                ws.send(Message::text(json!({"type": "tts", "state": "stop"}).to_string()))?;
            }
            _ => {}
        }
    }
}
