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
#[derive(Clone, Copy)]
pub struct Manner {
    /// it wants a code typed in so many times first
    pub codes: usize,
    /// so many answers, then it only listens
    pub answers: usize,
    /// a sentence is so many times 60 ms long
    pub frames: usize,
    /// thinks a while, and talks as fast as it is heard
    pub slow: bool,
}

/// Its WebSocket is at `ws`. After eight frames of sound it answers with two
/// sentences
pub fn serve(http: TcpListener, sock: TcpListener, ws: String, how: Manner) -> Log {
    std::thread::spawn(move || {
        for (n, s) in http.incoming().enumerate() {
            let Ok(mut s) = s else { continue };
            let (mut b, mut got) = ([0u8; 4096], String::new());
            while !got.contains("\"board\"") {
                match s.read(&mut b) {
                    Ok(n) if n > 0 => got += &String::from_utf8_lossy(&b[..n]),
                    _ => break,
                }
            }
            let known = got.to_lowercase().contains("device-id: 02:");
            let j = if !known || n < how.codes { json!({"activation": {"code": "123456", "message": "xiaozhi.me"}}) } else { json!({"websocket": {"url": ws, "token": "t0"}}) }.to_string();
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{j}", j.len());
        }
    });
    let log = Log::default();
    let l = log.clone();
    let left = Arc::new(Mutex::new(how.answers));
    std::thread::spawn(move || {
        for s in sock.incoming().flatten() {
            let (l, left) = (l.clone(), left.clone());
            std::thread::spawn(move || {
                let _ = talk(s, &l, how, &left);
            });
        }
    });
    log
}

fn talk(s: std::net::TcpStream, log: &Log, how: Manner, left: &Mutex<usize>) -> Result<(), Box<dyn std::error::Error>> {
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
                }
                if v["state"] == "start" {
                    (heard, answered) = (0, false);
                }
                // (typed: it answers at once)
                if v["state"] == "detect" {
                    log.lock().unwrap().push(format!("typed {}", w("text")));
                    answer(&mut ws, how, &w("text"))?;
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
                answer(&mut ws, how, "mở nhạc đi")?;
            }
            _ => {}
        }
    }
}

fn answer(ws: &mut tungstenite::WebSocket<std::net::TcpStream>, how: Manner, to: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut say = |v: Value| ws.send(Message::text(v.to_string()));
    say(json!({"type": "stt", "text": to}))?;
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
    Ok(())
}
