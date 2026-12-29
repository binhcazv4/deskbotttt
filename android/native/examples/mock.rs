//! The pretend server for the emulator: mock HOST CODES ANSWERS FRAMES [TEXT] [CALL],
//! where HOST is this computer as the client sees it, a sentence FRAMES * 60 ms
//! long, TEXT what it understands, CALL a tool it uses first. http at 8000, WebSocket at 8001.
use deskbot::mock::{serve, Manner};
use std::net::TcpListener;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let num = |n: usize, or| a.get(n).and_then(|v| v.parse().ok()).unwrap_or(or);
    let host = a.get(1).map_or("127.0.0.1", |s| s);
    let word = |n: usize| a.get(n).map(|s| &*s.clone().leak());
    let port = |p| TcpListener::bind(("0.0.0.0", p)).expect("the port is taken");
    let log = serve(port(8000), port(8001), format!("ws://{host}:8001/"), Manner { codes: num(2, 0), answers: num(3, 9), frames: num(4, 40), slow: true, text: word(5).unwrap_or(""), call: word(6), ..Default::default() });
    let mut n = 0;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(300));
        for l in &log.lock().unwrap()[n..] {
            println!("{l}");
            n += 1;
        }
    }
}
