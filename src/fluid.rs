//! The face on the V50S (SDL2: a window in cheip-shell, or the whole screen):
//! the same engine as cheip-shell's MORPH home (morph_engine.rs, a copy of
//! shell/src/morph_engine.rs in cheip-os, keep them the same).
//!
//! A frame is drawn only while something moves, at the panel's rate; with the
//! eyes at rest the loop only listens (stdin, touch).
use super::morph_engine::{emotion, Engine, Gpu, Input};
use super::{mood, panel_off, wait_input, Mood, Sdl};
use libloading::Library;
use std::ffi::{c_void, CStr};
use std::io::Read;
use std::time::Instant;

/// small expressions while nothing is asked
const IDLE: [&str; 18] = [
    "winking", "happy", "daydream", "starstruck", "cat", "thinking", "paw", "spring", "bored", "magic", "loving", "sly",
    "cold", "relaxed", "hungry", "robot", "playful", "suspicious",
];

struct Face {
    mood: Mood,
    /// what the answer sounds like
    emo: i32,
    /// a reaction and when it ends
    react: Option<(i32, f32)>,
    hud: Option<(f32, f32)>,
    down: bool,
    low: bool,
    look: (f32, f32),
    closing: Option<f32>,
}

impl Face {
    fn input(&self, w: f32, h: f32) -> Input {
        let expr = match (self.react, self.mood) {
            (Some((e, _)), _) => e,
            _ if self.down => emotion("listening"),
            (_, Mood::Listen) => emotion("listening"),
            (_, Mood::Think) => 0,
            (_, Mood::Speak) => self.emo,
            (_, Mood::Error) => emotion("sad"),
            (_, Mood::Connect) => emotion("connecting"),
            _ if self.low => emotion("sleepy"),
            _ => 0,
        };
        Input {
            w,
            h,
            expr,
            look: self.look,
            hide: self.closing.is_some(),
            bot: match self.mood {
                Mood::Listen => 1,
                Mood::Think => 2,
                Mood::Speak => 3,
                Mood::Connect => 4,
                _ => 0,
            },
            hud: self.hud.map(|h| h.0),
            dot: if self.low { 2 } else { 0 },
            ..Default::default()
        }
    }
}

pub(super) fn run() -> Result<i32, String> {
    let mut sdl = unsafe { Sdl::open()? };
    let gles = unsafe { Library::new("libGLESv2.so.2") }.map_err(|e| e.to_string())?;
    let get = |n: &CStr| -> *const c_void {
        unsafe { gles.get::<*const c_void>(n.to_bytes_with_nul()).map_or(std::ptr::null(), |s| *s) }
    };
    let gpu = Gpu::new(&get)?;
    let clear: unsafe extern "C" fn(u32) = unsafe { *gles.get(b"glClear\0").map_err(|e| e.to_string())? };
    let color: unsafe extern "C" fn(f32, f32, f32, f32) = unsafe { *gles.get(b"glClearColor\0").map_err(|e| e.to_string())? };
    eprintln!("face: renderer GPU (fluid)");
    unsafe { libc::fcntl(0, libc::F_SETFL, libc::fcntl(0, libc::F_GETFL) | libc::O_NONBLOCK) };

    let mut e = Engine::default();
    e.wake();
    let mut f = Face { mood: Mood::Connect, emo: 0, react: None, hud: None, down: false, low: false, look: (0.0, 0.0), closing: None };
    let mut seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos()) | 1;
    let mut rand = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed % 10000) as f32 / 10000.0
    };
    let (mut state, mut pending) = (String::from("DANG KET NOI"), Vec::new());
    let (mut dark, mut dim) = (false, crate::power::Dim::new());
    let (mut next_blink, mut next_idle, mut next_look, mut power_at) = (2.5, 9.0, 4.0, 0.0);
    let mut charging = None;
    let start = Instant::now();
    let (mut last, mut size) = (None::<Instant>, (0, 0));
    let mut moving = true;
    let mut stdin = std::io::stdin().lock();
    let trace = std::env::var_os("DESKBOT_FACE_TRACE").is_some();
    let (mut frames, mut worst, mut began) = (0u32, 0f32, 0f32);
    loop {
        let t = start.elapsed().as_secs_f32();
        let mut buf = [0u8; 1024];
        loop {
            match stdin.read(&mut buf) {
                Ok(0) => return Ok(0),
                Ok(n) => pending.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return Ok(0),
            }
        }
        let mut changed = false;
        while let Some(i) = pending.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = pending.drain(..=i).collect();
            let s = String::from_utf8_lossy(&line[..line.len() - 1]).to_string();
            changed = true;
            if s.starts_with("@VOL ") || s.starts_with("@ACT ") || matches!(s.as_str(), "@LIGHT" | "@DARK" | "LISTENING" | "SPEAKING" | "DANG NGHI") {
                dim.active();
            }
            let arg = |p: &str| s.strip_prefix(p).map(str::trim);
            if s == "@BYE" {
                if dark {
                    return Ok(0);
                }
                f.closing = Some(t);
            } else if s == "@DARK" {
                dark = true;
                f.down = false;
                f.hud = None;
            } else if s == "@LIGHT" {
                dark = false;
                power_at = 0.0;
                e.wake();
            } else if let Some(v) = arg("@VOL ") {
                if let Some(l) = v.split_once(' ').and_then(|v| v.1.parse::<f32>().ok()) {
                    f.hud = Some(((l / 10.0).clamp(0.0, 1.0), t + 1.3));
                }
            } else if let Some(l) = arg("@LVL ") {
                e.voice(l.parse::<f32>().unwrap_or(0.0) / 100.0);
            } else if let Some(n) = arg("@EMO ") {
                f.emo = emotion(n);
            } else if let Some(a) = arg("@ACT ") {
                match a {
                    "down" => f.down = true,
                    "up" => f.down = false,
                    "shake" => f.react = Some((emotion("dizzy"), t + 2.0)),
                    "pet" => f.react = Some((emotion(["loving", "laughing", "paw", "grateful"][(rand() * 3.99) as usize]), t + 1.7)),
                    _ => {}
                }
            } else if !s.starts_with('@') && s != state {
                f.mood = mood(&s);
                if matches!(f.mood, Mood::Listen | Mood::Ready) {
                    f.emo = 0;
                }
                f.look = (0.0, 0.0);
                next_idle = t + 6.0;
                state = s;
            }
        }
        if dark {
            last = None;
            wait_input(60.0);
            continue;
        }
        sdl.events();
        // in the background or with the panel off nobody sees the face
        if sdl.unfocused || panel_off() {
            last = None;
            moving = true;
            wait_input(1.0);
            continue;
        }
        if t >= power_at {
            power_at = t + 15.0;
            let read = |k: &str| std::fs::read_to_string(format!("{}/{k}", crate::bat())).unwrap_or_default();
            let plugged = matches!(read("status").trim(), "Charging" | "Full");
            if charging == Some(false) && plugged {
                f.react = Some((emotion("electric"), t + 2.0));
                changed = true;
            }
            charging = Some(plugged);
            let low = !plugged && read("capacity").trim().parse::<u8>().unwrap_or(100) <= 15;
            changed |= low != f.low;
            f.low = low;
        }
        if f.mood == Mood::Ready {
            dim.check(f.low);
        }
        // --- a little life of its own, less of it when dimmed or low
        let calm = f.low || dim.dimmed();
        if f.react.is_some_and(|r| t >= r.1) {
            f.react = None;
            changed = true;
        }
        if f.hud.is_some_and(|h| t >= h.1) {
            f.hud = None;
            changed = true;
        }
        if t >= next_blink {
            next_blink = t + 2.6 + 3.4 * rand();
            if f.mood != Mood::Think {
                e.blink();
                changed = true;
            }
        }
        if t >= next_look && !calm {
            next_look = t + 3.0 + 4.0 * rand();
            if f.mood != Mood::Think {
                f.look = if rand() < 0.4 { (0.0, 0.0) } else { (rand() * 26.0 - 13.0, rand() * 14.0 - 7.0) };
                changed = true;
            }
        }
        if t >= next_idle {
            next_idle = t + if calm { 25.0 } else { 8.0 + 5.0 * rand() };
            if f.mood == Mood::Ready && f.react.is_none() && !f.down {
                f.react = Some((emotion(IDLE[(rand() * IDLE.len() as f32) as usize % IDLE.len()]), t + 2.2));
                changed = true;
            }
        }
        if f.closing.is_some_and(|c| t - c > 0.4) {
            eprintln!("face: closed");
            return Ok(0);
        }

        // --- a frame, only if it differs from the last one
        let now = sdl.drawable();
        if now != size {
            size = now;
            changed = true;
        }
        if !moving && !changed {
            last = None;
            wait_input(0.04);
            continue;
        }
        if !moving {
            (frames, worst, began) = (0, 0.0, t);
        }
        let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32);
        let s = w.min(h) / 432.0;
        let i = f.input(w / s, h / s);
        // whole refreshes of a 60 Hz panel
        let real = last.map_or(1.0 / 60.0, |l| l.elapsed().as_secs_f32());
        worst = worst.max(real);
        last = Some(Instant::now());
        moving = e.step((real * 60.0).round().max(1.0) / 60.0, &i);
        unsafe {
            color(0.0, 0.0, 0.0, 1.0);
            clear(0x4000);
        }
        gpu.draw(&e.layers(&i), s, (w, h), 0);
        unsafe { (sdl.swap)(sdl.win) };
        frames += 1;
        if !moving && trace {
            eprintln!("face: {frames} frames in {:.0} ms, longest {:.1} ms", (t - began) * 1000.0, worst * 1000.0);
        }
    }
}
