//! DeskBot face, run as `deskbot --face` (a child process, so Home can end it
//! and hand the hwcomposer back to the shell: libj2hwc has no way to let go
//! of its window inside a process).
//!
//! Shared eye geometry for EGL and the framebuffer fallback.
#[path = "eyes.rs"]
mod eyes;
#[path = "fluid.rs"]
mod fluid;
#[path = "morph_engine.rs"]
#[allow(dead_code)] // the CPU drawing is cheip-shell's
mod morph_engine;
use eyes::Pose;
use libloading::Library;
use std::ffi::{c_char, c_void, CString};
use std::io::Read;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
enum Mood {
    Ready,
    Listen,
    Think,
    Speak,
    Error,
    Connect,
}

fn mood(s: &str) -> Mood {
    match s {
        "LISTENING" => Mood::Listen,
        "DANG NGHI" => Mood::Think,
        "SPEAKING" => Mood::Speak,
        "READY" => Mood::Ready,
        "KHONG NGHE RO" => Mood::Error,
        _ if s.starts_with("ERROR") => Mood::Error,
        _ => Mood::Connect,
    }
}

/// A picture W x H, RGBA bytes in memory (u32 little-endian 0xAABBGGRR)
struct Canvas {
    w: usize,
    h: usize,
    px: Vec<u32>,
}

impl Canvas {
    fn new(w: usize, h: usize, fill: u32) -> Self {
        Canvas {
            w,
            h,
            px: vec![fill; w * h],
        }
    }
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
    glUniform2f: fn(i32, f32, f32);
    eglQuerySurface: fn(P,P,i32,*mut i32)->u32;
    glUniform4f: fn(i32,f32,f32,f32,f32);
    glFinish: fn();
    glReadPixels: fn(i32,i32,i32,i32,u32,u32,*mut c_void);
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
uniform int r;
uniform vec2 sz, clockPhase;
uniform vec4 leftBox,rightBox,leftForm,rightForm,wave;
void main(){
  vec2 n = r == 90 ? vec2(1.0 - p.y, p.x) : r == 270 ? vec2(p.y, 1.0 - p.x) : p;
  float scale=min(sz.x,sz.y)/240.0;
  vec2 q=(n-0.5)*sz/scale;
  bool left=q.x<clockPhase.y;
  vec4 b=left?leftBox:rightBox;
  vec4 f=left?leftForm:rightForm;
  vec2 v=(q-b.xy)/vec2(1.0,f.z);
  float x=v.x, y=v.y, side=left?-1.0:1.0;
  float d=100.0;
  if(abs(x)<38.0 && abs(y)<60.0){
    if(f.w<0.5){
      vec2 z=v/b.zw;
      z*=z;
      d=max((dot(z,vec2(0.65)+0.35*z)-1.0)*12.0,f.y+f.x*x-y);
    }else if(f.w<1.5){
      d=max(abs(y+14.0-0.026*x*x)-5.5,abs(x)-31.0);
    }else if(f.w<2.5){
      d=max(abs(side*x+15.0-1.4*abs(y))-8.0,abs(y)-23.0);
    }else if(f.w<3.5){
      float rad=length(v);
      float a=atan(y,x+0.0001)*side+clockPhase.x;
      d=max(abs(mod(rad-a*2.6+8.0,16.33628)-8.0),rad-25.0)-4.3;
    }else if(f.w>4.5){
      d=max(abs(y+10.0-0.022*x*x)-b.w*0.42,abs(x)-b.z);
    }else{
      d=min(length(vec2(abs(x)-13.0,y+10.0))-16.0,max(abs(x)+0.9*y-26.0,-y-6.0));
    }
  }
  float ink=clamp(0.5-d*scale*f.z,0.0,1.0);
  if(wave.x>0.5 && abs(q.x)<62.0 && abs(q.y-82.0)<34.0){
    float k=clamp(floor(q.x/13.0+0.5),-4.0,4.0);
    float e=1.0-k*k/25.0, t=wave.z, h;
    if(wave.x<1.5) h=4.0*(0.5+0.5*sin(t*3.0-k*0.8))+22.0*wave.y*(0.6+0.4*sin(t*11.0+k*2.3));
    else h=26.0*wave.y*(0.55+0.45*sin(t*9.0+k*1.7))*(0.7+0.3*sin(t*5.3+k*k));
    h=(1.5+h*e)*wave.w;
    vec2 dd=vec2(q.x-k*13.0,max(abs(q.y-82.0)-h,0.0));
    ink=max(ink,clamp(0.5-(length(dd)-3.2*wave.w)*scale,0.0,1.0));
  }
  gl_FragColor=vec4(vec3(ink),1.0);
}";

/// SDL2 window on Wayland (V50S, inside cheip-shell): touch comes back to the
/// parent as "@IN ..." lines on stdout.
struct Sdl {
    _lib: Library,
    win: P,
    swap: unsafe extern "C" fn(P),
    poll: unsafe extern "C" fn(*mut u8) -> i32,
    size: unsafe extern "C" fn(P, *mut i32, *mut i32),
    finger: Option<(f32, f32, bool)>,
    /// keyboard focus gone: the shell shows another app (or its home)
    unfocused: bool,
}

impl Sdl {
    unsafe fn open() -> Result<Sdl, String> {
        let lib = libloading::os::unix::Library::open(Some("libSDL2-2.0.so.0"), libc::RTLD_NOW | libc::RTLD_GLOBAL)
            .map(Library::from).map_err(|e| e.to_string())?;
        macro_rules! f { ($n:literal, $t:ty) => { *lib.get::<$t>($n).map_err(|e| e.to_string())? } }
        if std::env::var_os("SDL_VIDEODRIVER").is_none() { std::env::set_var("SDL_VIDEODRIVER", "wayland"); }
        std::env::set_var("SDL_TOUCH_MOUSE_EVENTS", "0");
        std::env::set_var("SDL_MOUSE_TOUCH_EVENTS", "0");
        let init = f!(b"SDL_Init\0", unsafe extern "C" fn(u32) -> i32);
        let attr = f!(b"SDL_GL_SetAttribute\0", unsafe extern "C" fn(i32, i32) -> i32);
        let create = f!(b"SDL_CreateWindow\0", unsafe extern "C" fn(*const c_char, i32, i32, i32, i32, u32) -> P);
        let ctx = f!(b"SDL_GL_CreateContext\0", unsafe extern "C" fn(P) -> P);
        let interval = f!(b"SDL_GL_SetSwapInterval\0", unsafe extern "C" fn(i32) -> i32);
        if init(0x20) != 0 { return Err("SDL_Init".into()); }
        attr(21, 4); // CONTEXT_PROFILE_MASK = ES
        attr(17, 2); // MAJOR
        attr(18, 0); // MINOR
        // SDL_WINDOW_OPENGL | FULLSCREEN_DESKTOP | ALLOW_HIGHDPI
        // KMS: whole screen. Wayland: a plain resizable window, the shell
        // gives it the app area (fullscreen + HiDPI drew off-centre there)
        let kms = std::env::var("SDL_VIDEODRIVER").is_ok_and(|v| v == "kmsdrm");
        let flags = if kms { 0x2 | 0x1001 } else { 0x2 | 0x20 };
        let win = create(c"DeskBot".as_ptr(), 0, 0, 432, 936, flags);
        if win.is_null() { return Err("SDL window".into()); }
        if ctx(win).is_null() { return Err("SDL GL context".into()); }
        interval(1);
        if let Ok(stop) = lib.get::<unsafe extern "C" fn()>(b"SDL_StopTextInput\0") { stop(); }
        if let Ok(cur) = lib.get::<unsafe extern "C" fn(i32) -> i32>(b"SDL_ShowCursor\0") { cur(0); }
        Ok(Sdl {
            swap: f!(b"SDL_GL_SwapWindow\0", unsafe extern "C" fn(P)),
            poll: f!(b"SDL_PollEvent\0", unsafe extern "C" fn(*mut u8) -> i32),
            size: f!(b"SDL_GL_GetDrawableSize\0", unsafe extern "C" fn(P, *mut i32, *mut i32)),
            _lib: lib, win, finger: None, unfocused: false,
        })
    }
    fn drawable(&self) -> (i32, i32) {
        let (mut w, mut h) = (0, 0);
        unsafe { (self.size)(self.win, &mut w, &mut h) };
        (w, h)
    }
    /// touch: top fifth = stroke (pet), the rest = hold to talk
    fn events(&mut self) {
        let mut e = [0u8; 64];
        while unsafe { (self.poll)(e.as_mut_ptr()) } != 0 {
            let kind = u32::from_ne_bytes(e[0..4].try_into().unwrap());
            let fl = |o: usize| f32::from_ne_bytes(e[o..o + 4].try_into().unwrap());
            let say = |s: &str| println!("@IN {s}");
            match kind {
                0x100 => say("exit"),                    // SDL_QUIT
                0x200 => match e[12] {                   // WINDOWEVENT: FOCUS_GAINED / LOST
                    12 => self.unfocused = false,
                    13 => self.unfocused = true,
                    _ => {}
                },
                0x700 if self.finger.is_none() => {      // FINGERDOWN: x @24, y @28 (0..1)
                    let (x, y) = (fl(24), fl(28));
                    if x > 0.82 && y < 0.08 { say("exit"); continue; }   // top-right corner
                    // bottom edge: swipe up = home, like the shell
                    let edge = y > 0.95;
                    let top = y < 0.2 || edge;
                    if !top { say("down"); }
                    self.finger = Some((if edge { -2. } else { x }, y, top));
                }
                0x702 => if let Some((x0, y0, true)) = self.finger {  // FINGERMOTION
                    if x0 == -2. { if y0 - fl(28) > 0.12 { say("exit"); self.finger = Some((-1., 0., true)); } }
                    else if x0 >= 0. && (fl(24) - x0).abs() >= 1. / 7. { say("pet"); self.finger = Some((-1., 0., true)); }
                },
                0x701 => {                               // FINGERUP
                    if let Some((_, _, false)) = self.finger { say("up"); }
                    self.finger = None;
                }
                _ => {}
            }
        }
        use std::io::Write;
        let _ = std::io::stdout().flush();
    }
}

struct Gpu {
    sdl: Option<Sdl>,
    gl: Gl,
    dpy: P,
    surf: P,
    u: [i32; 8],
    size: (usize, usize),
    audit: Option<Vec<u32>>,
    frames: u32,
}

impl Gpu {
    unsafe fn open() -> Result<Gpu, String> {
        // RTLD_GLOBAL like PPSSPP: hybris and the window share symbols
        let glob = |n: &str| -> Result<Library, String> {
            libloading::os::unix::Library::open(Some(n), libc::RTLD_NOW | libc::RTLD_GLOBAL)
                .map(Library::from)
                .map_err(|e| e.to_string())
        };
        if std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("SDL_VIDEODRIVER").is_some() {
            let sdl = Sdl::open()?;
            let gl = Gl::load(vec![glob("libEGL.so.1")?, glob("libGLESv2.so.2")?])?;
            return Gpu::program(gl, std::ptr::null_mut(), std::ptr::null_mut(), Some(sdl));
        }
        let hwc = glob("libj2hwc.so")?;
        let j2_hwc_window = *hwc.get::<unsafe extern "C" fn() -> P>(b"j2_hwc_window\0").map_err(|e| e.to_string())?;
        let gl = Gl::load(vec![hwc, glob("libEGL.so.1")?, glob("libGLESv2.so.2")?])?;
        let win = j2_hwc_window();
        if win.is_null() {
            return Err("no hwcomposer window".into());
        }
        let dpy = (gl.eglGetDisplay)(std::ptr::null_mut());
        let (mut maj, mut min, mut n) = (0, 0, 0);
        let mut cfg: P = std::ptr::null_mut();
        let ca = [
            0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3033, 4, 0x3040, 4, 0x3038,
        ];
        let xa = [0x3098, 2, 0x3038];
        if dpy.is_null()
            || (gl.eglInitialize)(dpy, &mut maj, &mut min) == 0
            || (gl.eglChooseConfig)(dpy, ca.as_ptr(), &mut cfg, 1, &mut n) == 0
            || n < 1
        {
            return Err("egl config".into());
        }
        let surf = (gl.eglCreateWindowSurface)(dpy, cfg, win, std::ptr::null());
        let ctx = (gl.eglCreateContext)(dpy, cfg, std::ptr::null_mut(), xa.as_ptr());
        if surf.is_null() || ctx.is_null() || (gl.eglMakeCurrent)(dpy, surf, surf, ctx) == 0 {
            return Err("egl surface".into());
        }
        Gpu::program(gl, dpy, surf, None)
    }
    unsafe fn program(gl: Gl, dpy: P, surf: P, sdl: Option<Sdl>) -> Result<Gpu, String> {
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
                let msg: Vec<u8> = buf[..len.max(0) as usize]
                    .iter()
                    .map(|b| *b as u8)
                    .collect();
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
        if ok == 0 {
            return Err("link".into());
        }
        (gl.glUseProgram)(pr);
        static QUAD: [f32; 8] = [-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0];
        let a = (gl.glGetAttribLocation)(pr, c"a".as_ptr());
        (gl.glVertexAttribPointer)(a as u32, 2, 0x1406, 0, 0, QUAD.as_ptr() as *const c_void);
        (gl.glEnableVertexAttribArray)(a as u32);
        let names = [
            "r",
            "sz",
            "leftBox",
            "leftForm",
            "rightBox",
            "rightForm",
            "clockPhase",
            "wave",
        ];
        let mut u = [0; 8];
        for (i, nm) in names.iter().enumerate() {
            let c = CString::new(*nm).unwrap();
            u[i] = (gl.glGetUniformLocation)(pr, c.as_ptr());
        }
        let (mut w, mut h) = (0, 0);
        if let Some(s) = &sdl { (w, h) = s.drawable(); } else {
        (gl.eglQuerySurface)(dpy, surf, 0x3057, &mut w);
        (gl.eglQuerySurface)(dpy, surf, 0x3056, &mut h);
        }
        if w <= 0 || h <= 0 {
            return Err("surface dimensions".into());
        }
        (gl.glViewport)(0, 0, w, h);
        eprintln!("face: surface {w}x{h}");
        let audit = std::env::var_os("DESKBOT_AUDIT").map(|_| vec![0; w as usize * h as usize]);
        Ok(Gpu {
            sdl,
            gl,
            dpy,
            surf,
            u,
            size: (w as usize, h as usize),
            audit,
            frames: 0,
        })
    }
    unsafe fn frame(&mut self, a: &Anim, rot: u32, w: usize, h: usize) -> bool {
        let g = &self.gl;
        let u = &self.u;
        (g.glUniform1i)(u[0], rot as i32);
        (g.glUniform2f)(u[1], w as f32, h as f32);
        for (i, side) in [(2, -1.), (4, 1.)] {
            let ([x, y, r, s], [l, c, b, f]) = a.geometry(side);
            (g.glUniform4f)(u[i], x, y, r, s);
            (g.glUniform4f)(u[i + 1], l, c, b, f);
        }
        (g.glUniform2f)(
            u[6],
            ((a.t - a.since) * 6.) % std::f32::consts::TAU,
            a.look.0,
        );
        let [m, l, t, f] = a.wave();
        (g.glUniform4f)(u[7], m, l, t, f);
        (g.glDrawArrays)(5, 0, 4);
        (g.glFinish)();
        if let Some(buf) = &mut self.audit {
            let (width, height) = self.size;
            (g.glReadPixels)(
                0,
                0,
                width as i32,
                height as i32,
                0x1908,
                0x1401,
                buf.as_mut_ptr().cast(),
            );
            let count = buf.iter().filter(|&&p| p != 0xff000000).count();
            if count == 0
                || count > width * height / 3
                || buf
                    .chunks_exact(width)
                    .any(|row| row[0] != 0xff000000 || row[width - 1] != 0xff000000)
            {
                eprintln!("face: abnormal frame {} lit={count}", self.frames);
                return false;
            }
            self.frames += 1;
            if self.frames % 20 == 0 {
                eprintln!("face: audit {} frames lit={count}", self.frames);
            }
        }
        if let Some(s) = &self.sdl { (s.swap)(s.win); return true; }
        (g.eglSwapBuffers)(self.dpy, self.surf) != 0
    }
}

// ---------------------------------------------------------- animation ----

struct Anim {
    closing: Option<f32>,
    volume: Option<(f32, f32, f32)>,
    down: bool,
    low: bool,
    reaction: Option<(Pose, f32)>,
    mood: Mood,
    t: f32,
    blink: f32,
    expression: Pose,
    since: f32,
    lvl: f32,
    target: f32,
    look: (f32, f32),
    look_to: (f32, f32),
    next_blink: f32,
    next_look: f32,
    seed: u32,
}

impl Anim {
    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed % 10000) as f32 / 10000.0
    }
    fn step(&mut self, dt: f32) {
        self.t += dt;
        // blink every 2.5-5.5 s, 0.18 s long
        let since = self.t - self.next_blink;
        self.blink = if (0.0..0.18).contains(&since) {
            1.0 - (since / 0.18 * std::f32::consts::PI).sin()
        } else {
            1.0
        };
        if since >= 0.18 {
            self.next_blink = self.t + 2.5 + 3.0 * self.rand();
        }
        // the eyes look somewhere new now and then; thinking looks up
        if self.t >= self.next_look {
            self.look_to = (self.rand() * 12.0 - 6.0, self.rand() * 8.0 - 4.0);
            self.next_look = self.t + 1.5 + 2.5 * self.rand();
        }
        let to = if self.mood == Mood::Think {
            (6.0, -8.0)
        } else {
            self.look_to
        };
        let k = (dt * 6.0).min(1.0);
        self.look.0 += (to.0 - self.look.0) * k;
        self.look.1 += (to.1 - self.look.1) * k;
        // sound level: quick to rise, slower to fall
        self.target *= (1.0 - dt * 5.0).max(0.0);
        let k = if self.target > self.lvl {
            (dt * 25.0).min(1.0)
        } else {
            (dt * 8.0).min(1.0)
        };
        self.lvl += (self.target - self.lvl) * k;
    }
}

// --------------------------------------------------------- CPU (fb0) ----

struct Fb {
    size: (usize, usize),
    fd: i32,
    mem: *mut u8,
    line: usize,
    smem: usize,
}

impl Fb {
    unsafe fn open() -> Option<Fb> {
        let fd = libc::open(c"/dev/fb0".as_ptr(), libc::O_RDWR);
        if fd < 0 {
            return None;
        }
        let mut v: [u32; 40] = [0; 40];
        let mut f: [u8; 80] = [0; 80];
        if libc::ioctl(fd, 0x4600, v.as_mut_ptr()) != 0
            || libc::ioctl(fd, 0x4602, f.as_mut_ptr()) != 0
        {
            return None;
        }
        // fb_var_screeninfo: xres, yres, .., bits_per_pixel [6], red.offset [8], green.offset [11], blue.offset [14]
        // fb_fix_screeninfo (32-bit): id[16], smem_start @16, smem_len @20, type, type_aux, visual,
        // xpanstep/ypanstep/ywrapstep (u16), line_length @44
        let smem = u32::from_ne_bytes(f[20..24].try_into().unwrap()) as usize;
        let line = u32::from_ne_bytes(f[44..48].try_into().unwrap()) as usize;
        let size = (v[0] as usize, v[1] as usize);
        if size.0 == 0
            || size.1 == 0
            || v[6] != 32
            || v[8] != 0
            || v[11] != 8
            || v[14] != 16
            || line < size.0 * 4
            || line % 4 != 0
        {
            return None;
        }
        let mem = libc::mmap(
            std::ptr::null_mut(),
            smem,
            libc::PROT_WRITE,
            libc::MAP_SHARED,
            fd,
            0,
        );
        if mem == libc::MAP_FAILED {
            return None;
        }
        Some(Fb {
            size,
            fd,
            mem: mem as *mut u8,
            line,
            smem,
        })
    }
    unsafe fn show(&self, c: &Canvas, rot: u32) -> bool {
        let mut v: [u32; 40] = [0; 40];
        if libc::ioctl(self.fd, 0x4600, v.as_mut_ptr()) != 0 || v[4] != 0 {
            return false;
        }
        let yoff = v[5] as usize;
        if self.size.1 > (self.smem / self.line).saturating_sub(yoff) {
            return false;
        }
        for y in 0..self.size.1 {
            let row = self.mem.add((yoff + y) * self.line) as *mut u32;
            for x in 0..self.size.0 {
                // same turn as the shader
                let p = match rot {
                    90 => c.px[x * c.w + (c.w - 1 - y)],
                    270 => c.px[(c.h - 1 - x) * c.w + y],
                    _ => c.px[y * c.w + x],
                };
                *row.add(x) = p;
            }
        }
        true
    }
}

// -------------------------------------------------------------- main ----

pub fn run() -> i32 {
    // the V50S (SDL2): the fluid eyes
    let sdl = std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("SDL_VIDEODRIVER").is_some();
    if sdl && std::env::var_os("DESKBOT_FORCE_SW").is_none() {
        match fluid::run() {
            Ok(code) => return code,
            Err(e) => eprintln!("face: fluid eyes: {e}"),
        }
    }
    let gpu = if std::env::var_os("DESKBOT_FORCE_SW").is_some() {
        Err("forced".to_string())
    } else {
        unsafe { Gpu::open() }
    };
    let fb = if gpu.is_err() {
        unsafe { Fb::open() }
    } else {
        None
    };
    match (&gpu, &fb) {
        (Ok(_), _) => eprintln!("face: renderer GPU"),
        (Err(e), Some(_)) => eprintln!("face: renderer CPU ({e})"),
        (Err(e), None) => {
            eprintln!("face: no screen ({e})");
            return 1;
        }
    }
    let mut gpu = gpu.ok();
    let (pw, ph) = gpu
        .as_ref()
        .map(|g| g.size)
        .unwrap_or_else(|| fb.as_ref().unwrap().size);
    unsafe {
        libc::fcntl(
            0,
            libc::F_SETFL,
            libc::fcntl(0, libc::F_GETFL) | libc::O_NONBLOCK,
        );
    }
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(1)
        | 1;
    let mut a = Anim {
        closing: None,
        volume: None,
        down: false,
        low: false,
        reaction: None,
        mood: Mood::Connect,
        t: 0.0,
        blink: 1.0,
        expression: Pose::Open,
        since: 0.,
        lvl: 0.0,
        target: 0.0,
        look: (0.0, 0.0),
        look_to: (0.0, 0.0),
        next_blink: 2.0,
        next_look: 1.0,
        seed,
    };
    let (mut rot, mut state) = (0u32, String::from("DANG KET NOI"));
    let mut canvas = Canvas::new(0, 0, 0);
    let mut pending = Vec::new();
    let mut dark = false;
    let mut dim = crate::power::Dim::new();
    let mut power_at = 0.;
    let mut charging = None;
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
            if s.starts_with("@VOL ")
                || s == "@ACT pet"
                || s == "@ACT shake"
                || s == "@ACT up"
                || matches!(
                    s.as_str(),
                    "@LIGHT" | "@DARK" | "LISTENING" | "SPEAKING" | "DANG NGHI"
                )
            {
                dim.active();
            }
            if s == "@BYE" {
                if dark {
                    return 0;
                }
                a.closing = Some(a.t);
            } else if let Some(v) = s.strip_prefix("@VOL ") {
                if let Some((sign, level)) = v.split_once(' ') {
                    if let Ok(level) = level.parse::<u32>() {
                        a.volume = Some((
                            a.t,
                            level.min(10) as f32 / 10.,
                            if sign == "+" { 1. } else { -1. },
                        ));
                    }
                }
            } else if s == "@DARK" {
                a.volume = None;
                dark = true;
                a.down = false;
            } else if s == "@LIGHT" {
                dark = false;
                last = Instant::now();
                power_at = 0.;
            } else if let Some(r) = s.strip_prefix("@ROT ") {
                let r: u32 = r.trim().parse().unwrap_or(0);
                rot = if r == 90 || r == 270 { r } else { 0 };
            } else if let Some(l) = s.strip_prefix("@LVL ") {
                let l = l.trim().parse::<f32>().unwrap_or(0.0) / 100.0;
                a.target = a.target.max(l);
            } else if let Some(e) = s.strip_prefix("@EMO ") {
                a.expression = eyes::emotion(e);
            } else if let Some(action) = s.strip_prefix("@ACT ") {
                match action {
                    "down" => a.down = true,
                    "up" => {
                        a.down = false;
                        a.reaction = Some((Pose::Wide, a.t + 0.9));
                    }
                    "shake" => a.reaction = Some((Pose::Spiral, a.t + 2.0)),
                    "pet" => {
                        a.reaction = Some((
                            if a.reaction.is_some_and(|(_, until)| until > a.t) {
                                Pose::Heart
                            } else {
                                Pose::Laugh
                            },
                            a.t + 1.7,
                        ))
                    }
                    _ => {}
                }
            } else if s != state {
                a.since = a.t;
                if s == "LISTENING" || s == "READY" {
                    a.expression = Pose::Open;
                }
                state = s;
                a.mood = mood(&state);
            }
        }
        if dark {
            wait_input(60.);
            continue;
        }
        let (w, h) = if rot != 0 { (ph, pw) } else { (pw, ph) };
        if gpu.is_none() && (canvas.w != w || canvas.h != h) {
            canvas = Canvas::new(w, h, 0);
        }
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.25);
        last = now;
        // Event wakeups can follow a long idle frame; don't skip the first pose.
        a.step(if a.transition() { dt.min(0.04) } else { dt });
        if a.t >= power_at {
            power_at = a.t + 15.;
            let read = |k: &str| {
                std::fs::read_to_string(format!("{}/{k}", crate::bat()))
                    .unwrap_or_default()
            };
            let plugged = matches!(read("status").trim(), "Charging" | "Full");
            if charging == Some(false) && plugged {
                a.reaction = Some((Pose::Heart, a.t + 2.));
            }
            charging = Some(plugged);
            a.low = !plugged && read("capacity").trim().parse::<u8>().unwrap_or(100) <= 15;
        }
        if a.mood == Mood::Ready {
            dim.check(a.low);
        }
        let (mut w, mut h) = (w, h);
        if let Some(g) = &mut gpu {
            if let Some(s) = &mut g.sdl {
                s.events();
                // in the background or with the panel off nobody sees the face:
                // no GPU work, look again once a second (stdin still wakes us)
                if s.unfocused || panel_off() {
                    wait_input(1.0);
                    continue;
                }
                let (dw, dh) = s.drawable();
                if dw > 0 && dh > 0 { (w, h) = (dw as usize, dh as usize); unsafe { (g.gl.glViewport)(0, 0, dw, dh) }; }
            }
            if !unsafe { g.frame(&a, rot, w, h) } {
                return 3;
            }
        } else if let Some(f) = &fb {
            a.draw(&mut canvas);
            if !unsafe { f.show(&canvas, rot) } {
                return 3;
            }
        }
        if a.closing.is_some_and(|start| a.t - start >= 0.40) {
            eprintln!("face: closed");
            return 0;
        }
        let fps = if a.transition() {
            30.
        } else if a.down && a.mood == Mood::Ready {
            4.
        } else if gpu.is_none() {
            15.
        } else if a.mood == Mood::Ready {
            if a.blink < 1.
                || a.t + 0.1 >= a.next_blink
                || a.reaction.is_some_and(|(_, end)| end > a.t)
            {
                20.
            } else {
                if dim.dimmed() || a.low {
                    8.
                } else {
                    10.
                }
            }
        } else if a.mood == Mood::Listen {
            20.
        } else if a.mood == Mood::Connect || a.mood == Mood::Error {
            12.
        } else {
            25.
        };
        wait_input((1. / fps - now.elapsed().as_secs_f32()).max(0.));
    }
}

/// the shell's DPMS (V50S panel); false where there is no such connector
fn panel_off() -> bool {
    std::fs::read_to_string("/sys/class/drm/card1-DSI-1/dpms").is_ok_and(|s| s.trim() == "Off")
}

fn wait_input(secs: f32) {
    let mut p = libc::pollfd {
        fd: 0,
        events: libc::POLLIN,
        revents: 0,
    };
    let ms = Duration::from_secs_f32(secs).as_millis() as i32;
    unsafe { libc::poll(&mut p, 1, ms) };
}
