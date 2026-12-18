//! DeskBot face, run as `deskbot --face` (a child process, so Home can end it
//! and hand the hwcomposer back to the shell: libj2hwc has no way to let go
//! of its window inside a process).
//!
//! GPU: libhybris EGL + the hwcomposer window from libj2hwc, the same way as
//! PPSSPP on the J2. The eyes, mouth and effects are drawn by the fragment
//! shader every frame; the words are a texture made only when they change.
//! No GPU: the still face is written to /dev/fb0.
//!
//! stdin, one per line: a state ("READY", "LISTENING", ...), "@ROT 0|90|270",
//! "@LVL 0..100" (sound level: the mouth while speaking, the eyes while listening).

use crate::font::GLYPH;
use libloading::Library;
use std::ffi::{c_char, c_void, CString};
use std::io::Read;
use std::time::{Duration, Instant};

const PW: usize = 540;
const PH: usize = 960;
const BG: u32 = 0xff20140c;

#[derive(Clone, Copy, PartialEq)]
enum Mood { Ready, Listen, Think, Speak, Error, Connect }

fn mood(s: &str) -> Mood {
    match s {
        "LISTENING" => Mood::Listen,
        "DANG NGHI" => Mood::Think,
        "SPEAKING" => Mood::Speak,
        "READY" => Mood::Ready,
        _ if s.starts_with("ERROR") => Mood::Error,
        _ => Mood::Connect,
    }
}

fn color(m: Mood) -> u32 {
    match m { Mood::Listen => 0xff80ecff, Mood::Error => 0xff787aff, _ => 0xffddf054 }
}

/// A picture W x H, RGBA bytes in memory (u32 little-endian 0xAABBGGRR)
struct Canvas { w: usize, h: usize, px: Vec<u32> }

impl Canvas {
    fn new(w: usize, h: usize, fill: u32) -> Self { Canvas { w, h, px: vec![fill; w * h] } }
    fn set(&mut self, x: i32, y: i32, c: u32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h { self.px[y as usize * self.w + x as usize] = c; }
    }
    fn oval(&mut self, x: i32, y: i32, a: i32, b: i32, c: u32) {
        for j in -b..=b { for i in -a..=a {
            if i * i * b * b + j * j * a * a <= a * a * b * b { self.set(x + i, y + j, c); }
        } }
    }
    fn label(&mut self, s: &str, y: i32, k: i32, c: u32) {
        let max = (self.w as i32 - 12) / (12 * k);
        let s: Vec<u8> = s.bytes().take(max as usize).collect();
        let n = s.len() as i32;
        let x0 = self.w as i32 / 2 - 6 * k * n;
        for (i, ch) in s.iter().enumerate() {
            if !(32..=126).contains(ch) { continue; }
            let g = &GLYPH[(*ch - 32) as usize];
            for j in 0..24 * k { for x in 0..12 * k {
                if g[(j / k) as usize] & (1 << (x / k)) != 0 { self.set(x0 + i as i32 * 12 * k + x, y + j, c); }
            } }
        }
    }
}

/// Eye height, eye spread, mouth height for a picture of this shape
fn geometry(w: usize, h: usize) -> (f32, f32, f32) {
    if w > h { (170.0, 150.0, 270.0) } else { (351.0, 105.0, 462.0) }
}

/// The words and the X; transparent elsewhere when `bg` is 0
fn words(c: &mut Canvas, s: &str, bg: u32) {
    let land = c.w > c.h;
    let col = color(mood(s));
    let w = c.w as i32;
    c.px.iter_mut().for_each(|p| *p = bg);
    c.label("D E S K B O T", if land { 24 } else { 80 }, 2, col);
    c.label(s, if land { 340 } else { 602 }, if s.len() > 22 { 1 } else { 2 }, 0xffffffff);
    c.label("CHAM: TRO CHUYEN", if land { 400 } else { 760 }, 2, col);
    c.label("GIU: NOI MOT CAU", if land { 452 } else { 816 }, 1, col);
    c.label("CHAM GOC TREN PHAI DE THOAT", if land { 490 } else { 888 }, 1, 0xffb6a293);
    for i in -12..=12 { c.oval(w - 42 + i, 42 + i, 2, 2, col); c.oval(w - 42 + i, 42 - i, 2, 2, col); }
}

/// The still face, for the CPU fallback
fn still(c: &mut Canvas, s: &str) {
    words(c, s, BG);
    let m = mood(s);
    let col = color(m);
    let (ey, ex, my) = geometry(c.w, c.h);
    let (ey, ex, my, cx) = (ey as i32, ex as i32, my as i32, c.w as i32 / 2);
    for x in [cx - ex, cx + ex] { c.oval(x, ey, 40, 74, col); c.oval(x - 10, ey - 33, 10, 14, 0xffffffff); }
    c.oval(cx, my, 56, 37, col);
    if m != Mood::Speak { c.oval(cx, my - 16, 61, 40, BG); }
}

// ---------------------------------------------------------------- GPU ----

type P = *mut c_void;
macro_rules! api {
    ($($name:ident : fn($($a:ty),*) $(-> $r:ty)?;)*) => {
        #[allow(non_snake_case)]
        struct Gl { $($name: unsafe extern "C" fn($($a),*) $(-> $r)?,)* _libs: Vec<Library> }
        impl Gl {
            unsafe fn load(libs: Vec<Library>) -> Result<Gl, String> {
                Ok(Gl { $($name: {
                    let n = concat!(stringify!($name), "\0");
                    let mut f = None;
                    for l in &libs { if let Ok(s) = l.get::<unsafe extern "C" fn($($a),*) $(-> $r)?>(n.as_bytes()) { f = Some(*s); break; } }
                    f.ok_or_else(|| format!("no {}", stringify!($name)))?
                },)* _libs: libs })
            }
        }
    };
}
api! {
    j2_hwc_window: fn() -> P;
    eglGetDisplay: fn(P) -> P;
    eglInitialize: fn(P, *mut i32, *mut i32) -> u32;
    eglChooseConfig: fn(P, *const i32, *mut P, i32, *mut i32) -> u32;
    eglCreateWindowSurface: fn(P, P, P, *const i32) -> P;
    eglCreateContext: fn(P, P, P, *const i32) -> P;
    eglMakeCurrent: fn(P, P, P, P) -> u32;
    eglSwapBuffers: fn(P, P) -> u32;
    glCreateShader: fn(u32) -> u32;
    glShaderSource: fn(u32, i32, *const *const c_char, *const i32);
    glCompileShader: fn(u32);
    glGetShaderiv: fn(u32, u32, *mut i32);
    glGetShaderInfoLog: fn(u32, i32, *mut i32, *mut c_char);
    glCreateProgram: fn() -> u32;
    glAttachShader: fn(u32, u32);
    glLinkProgram: fn(u32);
    glGetProgramiv: fn(u32, u32, *mut i32);
    glUseProgram: fn(u32);
    glGetAttribLocation: fn(u32, *const c_char) -> i32;
    glGetUniformLocation: fn(u32, *const c_char) -> i32;
    glUniform1i: fn(i32, i32);
    glUniform1f: fn(i32, f32);
    glUniform2f: fn(i32, f32, f32);
    glUniform3f: fn(i32, f32, f32, f32);
    glGenTextures: fn(i32, *mut u32);
    glBindTexture: fn(u32, u32);
    glTexParameteri: fn(u32, u32, i32);
    glTexImage2D: fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void);
    glVertexAttribPointer: fn(u32, i32, u32, u8, i32, *const c_void);
    glEnableVertexAttribArray: fn(u32);
    glDrawArrays: fn(u32, i32, i32);
    glViewport: fn(i32, i32, i32, i32);
}

const VS: &str = "attribute vec2 a; varying vec2 p;
void main(){ p = vec2(a.x + 1.0, 1.0 - a.y) * 0.5; gl_Position = vec4(a, 0.0, 1.0); }";

/// p: place on the panel (0..1, y down); n: place in the turned picture
const FS: &str = "precision highp float;
varying vec2 p;
uniform sampler2D txt;
uniform int r, st;
uniform vec2 sz, look;
uniform float t, blink, mouth, lvl;
uniform vec3 col, geo;
float fill(vec2 q, vec2 c, vec2 rad) {
  float e = length((q - c) / rad);
  float aa = 1.5 / min(rad.x, rad.y);
  return 1.0 - smoothstep(1.0 - aa, 1.0 + aa, e);
}
void main() {
  vec2 n = r == 90 ? vec2(1.0 - p.y, p.x) : r == 270 ? vec2(p.y, 1.0 - p.x) : p;
  vec2 q = n * sz;
  vec3 bg = vec3(0.047, 0.078, 0.125);
  vec3 c = bg;
  float cx = sz.x * 0.5;
  float bob = st == 5 ? 0.0 : sin(t * 1.7) * 4.0;
  float ey = geo.x + bob;
  vec2 mc = vec2(cx, geo.z + bob * 0.6);
  if (st == 1) {                       // listening: rings from the mouth, louder = brighter
    float d = length(q - mc);
    float w = fract(d / 70.0 - t * 1.3);
    float a = smoothstep(0.0, 0.1, w) * smoothstep(0.4, 0.1, w) * (0.12 + 0.5 * lvl) * smoothstep(620.0, 120.0, d);
    c = mix(c, col, a);
  }
  if (st == 5) {                       // connecting: a dot running round
    float ang = t * 3.0;
    c = mix(c, col, fill(q, mc + vec2(cos(ang), sin(ang)) * 46.0, vec2(9.0)));
  }
  float grow = st == 1 ? 1.0 + 0.15 * lvl : 1.0;
  vec2 er = vec2(40.0 * grow, max(74.0 * grow * blink, 5.0));
  for (int i = 0; i < 2; i++) {
    vec2 ec = vec2(cx + (i == 0 ? -geo.y : geo.y), ey);
    c = mix(c, col, fill(q, ec, er));
    if (blink > 0.45)
      c = mix(c, vec3(1.0), fill(q, ec + vec2(-10.0, -33.0 * blink) + look, vec2(10.0, 14.0)));
  }
  if (st == 3) {                       // speaking: the mouth opens with the sound
    c = mix(c, col, fill(q, mc, vec2(46.0 + 10.0 * mouth, 6.0 + 34.0 * mouth)));
  } else if (st == 2) {                // thinking: three dots
    for (int k = 0; k < 3; k++) {
      float fk = float(k);
      vec2 d = mc + vec2((fk - 1.0) * 40.0, -abs(sin(t * 4.0 - fk * 0.7)) * 18.0);
      c = mix(c, col, fill(q, d, vec2(11.0)));
    }
  } else if (st == 4) {
    c = mix(c, col, fill(q, mc, vec2(50.0, 6.0)));
  } else if (st != 5) {                // a smile
    float s = fill(q, mc, vec2(56.0, 37.0)) * (1.0 - fill(q, mc - vec2(0.0, 16.0), vec2(61.0, 40.0)));
    c = mix(c, col, s);
  }
  vec4 tx = texture2D(txt, n);
  gl_FragColor = vec4(mix(c, tx.rgb, tx.a), 1.0);
}";

struct Gpu { gl: Gl, dpy: P, surf: P, u: [i32; 11] }

impl Gpu {
    unsafe fn open() -> Result<Gpu, String> {
        // RTLD_GLOBAL like PPSSPP: hybris and the window share symbols
        let glob = |n: &str| -> Result<Library, String> {
            libloading::os::unix::Library::open(Some(n), libc::RTLD_NOW | libc::RTLD_GLOBAL).map(Library::from).map_err(|e| e.to_string())
        };
        let libs = vec![glob("libj2hwc.so")?, glob("libEGL.so.1")?, glob("libGLESv2.so.2")?];
        let gl = Gl::load(libs)?;
        let win = (gl.j2_hwc_window)();
        if win.is_null() { return Err("no hwcomposer window".into()); }
        let dpy = (gl.eglGetDisplay)(std::ptr::null_mut());
        let (mut maj, mut min, mut n) = (0, 0, 0);
        let mut cfg: P = std::ptr::null_mut();
        let ca = [0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3033, 4, 0x3040, 4, 0x3038];
        let xa = [0x3098, 2, 0x3038];
        if dpy.is_null() || (gl.eglInitialize)(dpy, &mut maj, &mut min) == 0
            || (gl.eglChooseConfig)(dpy, ca.as_ptr(), &mut cfg, 1, &mut n) == 0 || n < 1 {
            return Err("egl config".into());
        }
        let surf = (gl.eglCreateWindowSurface)(dpy, cfg, win, std::ptr::null());
        let ctx = (gl.eglCreateContext)(dpy, cfg, std::ptr::null_mut(), xa.as_ptr());
        if surf.is_null() || ctx.is_null() || (gl.eglMakeCurrent)(dpy, surf, surf, ctx) == 0 {
            return Err("egl surface".into());
        }
        let sh = |kind: u32, src: &str| -> Result<u32, String> {
            let s = (gl.glCreateShader)(kind);
            let c = CString::new(src).unwrap();
            let ptr = c.as_ptr();
            (gl.glShaderSource)(s, 1, &ptr, std::ptr::null());
            (gl.glCompileShader)(s);
            let mut ok = 0;
            (gl.glGetShaderiv)(s, 0x8B81, &mut ok);
            if ok == 0 {
                let mut buf = [0 as c_char; 1024];
                let mut len = 0;
                (gl.glGetShaderInfoLog)(s, 1024, &mut len, buf.as_mut_ptr());
                let msg: Vec<u8> = buf[..len.max(0) as usize].iter().map(|b| *b as u8).collect();
                return Err(format!("shader: {}", String::from_utf8_lossy(&msg)));
            }
            Ok(s)
        };
        let (vs, fs) = (sh(0x8B31, VS)?, sh(0x8B30, FS)?);
        let pr = (gl.glCreateProgram)();
        (gl.glAttachShader)(pr, vs);
        (gl.glAttachShader)(pr, fs);
        (gl.glLinkProgram)(pr);
        let mut ok = 0;
        (gl.glGetProgramiv)(pr, 0x8B82, &mut ok);
        if ok == 0 { return Err("link".into()); }
        (gl.glUseProgram)(pr);
        static QUAD: [f32; 8] = [-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0];
        let a = (gl.glGetAttribLocation)(pr, c"a".as_ptr());
        (gl.glVertexAttribPointer)(a as u32, 2, 0x1406, 0, 0, QUAD.as_ptr() as *const c_void);
        (gl.glEnableVertexAttribArray)(a as u32);
        let names = ["txt", "r", "st", "sz", "look", "t", "blink", "mouth", "lvl", "col", "geo"];
        let mut u = [0; 11];
        for (i, nm) in names.iter().enumerate() {
            let c = CString::new(*nm).unwrap();
            u[i] = (gl.glGetUniformLocation)(pr, c.as_ptr());
        }
        (gl.glUniform1i)(u[0], 0);
        let mut tex = 0;
        (gl.glGenTextures)(1, &mut tex);
        (gl.glBindTexture)(0x0DE1, tex);
        for (k, v) in [(0x2801, 0x2601), (0x2800, 0x2601), (0x2802, 0x812F), (0x2803, 0x812F)] {
            (gl.glTexParameteri)(0x0DE1, k, v);
        }
        (gl.glViewport)(0, 0, PW as i32, PH as i32);
        Ok(Gpu { gl, dpy, surf, u })
    }

    unsafe fn words(&self, c: &Canvas) {
        (self.gl.glTexImage2D)(0x0DE1, 0, 0x1908, c.w as i32, c.h as i32, 0, 0x1908, 0x1401, c.px.as_ptr() as *const c_void);
    }

    unsafe fn frame(&self, a: &Anim, rot: u32, w: usize, h: usize) {
        let g = &self.gl;
        let u = &self.u;
        let col = color(a.mood);
        let (ey, ex, my) = geometry(w, h);
        (g.glUniform1i)(u[1], rot as i32);
        (g.glUniform1i)(u[2], a.mood as i32);
        (g.glUniform2f)(u[3], w as f32, h as f32);
        (g.glUniform2f)(u[4], a.look.0, a.look.1);
        (g.glUniform1f)(u[5], a.t);
        (g.glUniform1f)(u[6], a.blink);
        (g.glUniform1f)(u[7], a.mouth);
        (g.glUniform1f)(u[8], a.lvl);
        (g.glUniform3f)(u[9], (col & 0xff) as f32 / 255.0, ((col >> 8) & 0xff) as f32 / 255.0, ((col >> 16) & 0xff) as f32 / 255.0);
        (g.glUniform3f)(u[10], ey, ex, my);
        (g.glDrawArrays)(5, 0, 4);
        (g.eglSwapBuffers)(self.dpy, self.surf);
    }
}

// ---------------------------------------------------------- animation ----

struct Anim { mood: Mood, t: f32, blink: f32, mouth: f32, lvl: f32, target: f32, look: (f32, f32),
              look_to: (f32, f32), next_blink: f32, next_look: f32, seed: u32 }

impl Anim {
    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5;
        (self.seed % 10000) as f32 / 10000.0
    }
    fn step(&mut self, dt: f32) {
        self.t += dt;
        // blink every 2.5-5.5 s, 0.18 s long
        let since = self.t - self.next_blink;
        self.blink = if (0.0..0.18).contains(&since) { 1.0 - (since / 0.18 * std::f32::consts::PI).sin() } else { 1.0 };
        if since >= 0.18 { self.next_blink = self.t + 2.5 + 3.0 * self.rand(); }
        // the eyes look somewhere new now and then; thinking looks up
        if self.t >= self.next_look {
            self.look_to = (self.rand() * 12.0 - 6.0, self.rand() * 8.0 - 4.0);
            self.next_look = self.t + 1.5 + 2.5 * self.rand();
        }
        let to = if self.mood == Mood::Think { (6.0, -8.0) } else { self.look_to };
        let k = (dt * 6.0).min(1.0);
        self.look.0 += (to.0 - self.look.0) * k;
        self.look.1 += (to.1 - self.look.1) * k;
        // sound level: quick to rise, slower to fall
        self.target *= (1.0 - dt * 5.0).max(0.0);
        let k = if self.target > self.lvl { (dt * 25.0).min(1.0) } else { (dt * 8.0).min(1.0) };
        self.lvl += (self.target - self.lvl) * k;
        self.mouth = if self.mood == Mood::Speak { self.lvl } else { 0.0 };
    }
}

// --------------------------------------------------------- CPU (fb0) ----

struct Fb { fd: i32, mem: *mut u8, line: usize, smem: usize }

impl Fb {
    unsafe fn open() -> Option<Fb> {
        let fd = libc::open(c"/dev/fb0".as_ptr(), libc::O_RDWR);
        if fd < 0 { return None; }
        let mut v: [u32; 40] = [0; 40];
        let mut f: [u8; 80] = [0; 80];
        if libc::ioctl(fd, 0x4600, v.as_mut_ptr()) != 0 || libc::ioctl(fd, 0x4602, f.as_mut_ptr()) != 0 { return None; }
        // fb_var_screeninfo: xres, yres, .., bits_per_pixel [6], red.offset [8], green.offset [11], blue.offset [14]
        // fb_fix_screeninfo (32-bit): id[16], smem_start @16, smem_len @20, type, type_aux, visual,
        // xpanstep/ypanstep/ywrapstep (u16), line_length @44
        let smem = u32::from_ne_bytes(f[20..24].try_into().unwrap()) as usize;
        let line = u32::from_ne_bytes(f[44..48].try_into().unwrap()) as usize;
        if v[0] as usize != PW || v[1] as usize != PH || v[6] != 32 || v[8] != 0 || v[11] != 8 || v[14] != 16 || line < PW * 4 { return None; }
        let mem = libc::mmap(std::ptr::null_mut(), smem, libc::PROT_WRITE, libc::MAP_SHARED, fd, 0);
        if mem == libc::MAP_FAILED { return None; }
        Some(Fb { fd, mem: mem as *mut u8, line, smem })
    }
    unsafe fn show(&self, c: &Canvas, rot: u32) -> bool {
        let mut v: [u32; 40] = [0; 40];
        if libc::ioctl(self.fd, 0x4600, v.as_mut_ptr()) != 0 || v[4] != 0 { return false; }
        let yoff = v[5] as usize;
        if PH > self.smem / self.line - yoff { return false; }
        for y in 0..PH {
            let row = self.mem.add((yoff + y) * self.line) as *mut u32;
            for x in 0..PW {   // same turn as the shader
                let p = match rot { 90 => c.px[x * c.w + (c.w - 1 - y)], 270 => c.px[(c.h - 1 - x) * c.w + y], _ => c.px[y * c.w + x] };
                *row.add(x) = p;
            }
        }
        true
    }
}

// -------------------------------------------------------------- main ----

pub fn run() -> i32 {
    let gpu = if std::env::var_os("DESKBOT_FORCE_SW").is_some() { Err("forced".to_string()) } else { unsafe { Gpu::open() } };
    let fb = if gpu.is_err() { unsafe { Fb::open() } } else { None };
    match (&gpu, &fb) {
        (Ok(_), _) => eprintln!("face: renderer GPU"),
        (Err(e), Some(_)) => eprintln!("face: renderer CPU ({e})"),
        (Err(e), None) => { eprintln!("face: no screen ({e})"); return 1; }
    }
    let gpu = gpu.ok();
    unsafe { libc::fcntl(0, libc::F_SETFL, libc::fcntl(0, libc::F_GETFL) | libc::O_NONBLOCK); }
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(1) | 1;
    let mut a = Anim { mood: Mood::Connect, t: 0.0, blink: 1.0, mouth: 0.0, lvl: 0.0, target: 0.0, look: (0.0, 0.0),
                       look_to: (0.0, 0.0), next_blink: 2.0, next_look: 1.0, seed };
    let (mut rot, mut state) = (0u32, String::from("DANG KET NOI"));
    let mut canvas = Canvas::new(PW, PH, 0);
    let mut dirty = true;
    let mut pending = Vec::new();
    let mut last = Instant::now();
    let mut stdin = std::io::stdin().lock();
    loop {
        // read what came, without waiting
        let mut buf = [0u8; 1024];
        loop {
            match stdin.read(&mut buf) {
                Ok(0) => return 0,
                Ok(n) => pending.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return 0,
            }
        }
        while let Some(i) = pending.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = pending.drain(..=i).collect();
            let s = String::from_utf8_lossy(&line[..line.len() - 1]).to_string();
            if let Some(r) = s.strip_prefix("@ROT ") {
                let r: u32 = r.trim().parse().unwrap_or(0);
                rot = if r == 90 || r == 270 { r } else { 0 };
                dirty = true;
            } else if let Some(l) = s.strip_prefix("@LVL ") {
                let l = l.trim().parse::<f32>().unwrap_or(0.0) / 100.0;
                a.target = a.target.max(l);
            } else if s != state {
                state = s;
                a.mood = mood(&state);
                dirty = true;
            }
        }
        let (w, h) = if rot != 0 { (PH, PW) } else { (PW, PH) };
        if dirty && (canvas.w != w || canvas.h != h) { canvas = Canvas::new(w, h, 0); }
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.1);
        last = now;
        if let Some(g) = &gpu {
            if dirty { words(&mut canvas, &state, 0); unsafe { g.words(&canvas) }; dirty = false; }
            a.step(dt);
            unsafe { g.frame(&a, rot, w, h) };
            // 30 fps while something moves a lot, 20 otherwise
            let fps = match a.mood { Mood::Listen | Mood::Speak | Mood::Think | Mood::Connect => 30.0, _ => 20.0 };
            let spent = now.elapsed().as_secs_f32();
            wait_input((1.0 / fps - spent).max(0.0));
        } else if let Some(f) = &fb {
            if dirty {
                still(&mut canvas, &state);
                if !unsafe { f.show(&canvas, rot) } { return 3; }
                dirty = false;
            }
            wait_input(1.0);
        }
    }
}

fn wait_input(secs: f32) {
    let mut p = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
    let ms = Duration::from_secs_f32(secs).as_millis() as i32;
    unsafe { libc::poll(&mut p, 1, ms) };
}
