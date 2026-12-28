//! Its body (gum.rs, goo.rs): which film is shown, when a hand has it and it is
//! computed, how it goes back to the plain form; and how that is drawn.
use crate::goo::{self, field, shown, Field, Film, Form, Play, Wall, V};
use crate::gum::{Gum, Hold, Kind, RUBBER};
use crate::morph_engine::{Layer, Piece};
use std::cell::{Cell, OnceCell};
use std::ffi::{c_char, c_void, CStr};
use std::sync::Arc;

/// What it is like now: how soft, how fast its films are, how much of them
#[derive(Clone, Copy, Debug)]
pub struct Nature {
    pub kind: Kind,
    pub tempo: f32,
    pub amp: f32,
}
pub const USUAL: Nature = Nature { kind: RUBBER, tempo: 1.0, amp: 1.0 };
/// sad, sleepy: it hangs, and is soon still
pub const LIMP: Nature = Nature { kind: Kind { firm: 260.0, damp: 4.5, pull: 11.0, calm: 0.2, air: 2.4, trail: 14.0, ..RUBBER }, tempo: 0.62, amp: 0.9 };
/// happy: it cannot stand still
pub const LIVELY: Nature = Nature { kind: Kind { firm: 350.0, damp: 1.8, calm: 0.06, air: 0.8, ..RUBBER }, tempo: 1.2, amp: 1.25 };
/// it sticks, and becomes long
pub const TAR: Nature = Nature { kind: Kind { firm: 270.0, damp: 3.4, calm: 0.16, air: 1.8, trail: 15.0, grip: 0.6, ..RUBBER }, tempo: 0.8, amp: 1.0 };

/// Let go on something hard: it bounces, hops to the end, falls, bounces
#[derive(Clone, Copy, Debug)]
pub struct Spill {
    pub on: Form,
    pub floor: f32,
    /// to that side
    pub way: f32,
}

/// what the body does while it is computed
#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub form: Form,
    /// a finger holds it, or it flies
    pub held: bool,
    pub flies: bool,
    /// the edge of the screen: where, which way is out
    pub edge: (f32, f32),
    /// it stays in there
    pub room: [f32; 4],
    pub nature: Nature,
    /// taken off the edge just now: it does not let go at once
    pub sticks: bool,
    /// the eyes, where they are without its drift: it always covers them
    pub eyes: [Form; 2],
}

pub struct Wet {
    /// how fine it is when a hand has it: so many rings of points
    pub rings: usize,
    pub spill: Option<Spill>,
    /// the body as it is drawn now, the bubble
    pub body: Option<Arc<Field>>,
    pub bubble: Option<Arc<Field>>,
    gum: Option<Gum>,
    /// how much of it counts; still for so long
    lay: f32,
    still: f32,
    /// so much of its form is behind the edge of the screen and not there
    cut: f32,
    /// it falls: since when it hops no more, and since when it is down
    hops: f32,
    down: Option<f32>,
    plays: Vec<Play>,
    pour: Option<Play>,
    /// something goes through it: where, how fast, for how long still
    hand: Option<(V, V, f32)>,
    /// where the eyes go with it
    pub drift: V,
}
impl Default for Wet {
    fn default() -> Self {
        Wet { rings: 6, spill: None, body: None, bubble: None, gum: None, lay: 0.0, still: 0.0, cut: 0.0, hops: 0.0, down: None, plays: Vec::new(), pour: None, hand: None, drift: (0.0, 0.0) }
    }
}

fn far(a: V, b: V) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

impl Wet {
    /// computed now, not played
    pub fn live(&self) -> bool {
        self.gum.is_some()
    }
    /// a part of it still holds to the edge
    pub fn sticks(&self) -> bool {
        self.gum.as_ref().is_some_and(Gum::sticks)
    }
    pub fn melts(&self) -> bool {
        self.plays.iter().any(|p| p.film == Film::Melt)
    }
    pub fn busy(&self) -> bool {
        self.gum.is_some() || !self.plays.is_empty()
    }
    /// one that falls: where it is, and for how long it has been down there
    pub fn falls(&self) -> Option<(V, f32)> {
        Some((self.gum.as_ref().filter(|_| self.spill.is_some())?.middle(), self.down.unwrap_or(0.0)))
    }
    pub fn play(&mut self, film: Film, amp: f32, rate: f32, flip: (bool, bool)) {
        if self.gum.is_some() {
            // (a hand has it: that is enough)
            return;
        }
        if film == Film::Melt {
            self.plays.retain(|p| p.film.round());
        } else if self.plays.iter().filter(|p| !p.film.round()).count() > 2 {
            let n = self.plays.iter().position(|p| !p.film.round()).unwrap();
            self.plays.remove(n);
        }
        self.plays.extend(Play::new(film, amp, rate, flip));
    }
    pub fn stop(&mut self, film: Film) {
        self.plays.retain(|p| p.film != film);
    }
    /// these go round and round now, others end. (film, how much)
    pub fn rounds(&mut self, all: &[(Film, f32)], tempo: f32, left: bool) {
        for p in self.plays.iter_mut().filter(|p| p.film.round()) {
            p.to = 0.0;
        }
        for (f, amp) in all {
            match self.plays.iter_mut().find(|p| p.film == *f) {
                Some(p) => (p.to, p.amp) = (1.0, *amp),
                None => self.plays.extend(Play::new(*f, *amp, tempo, (left, false))),
            }
        }
    }
    /// a hand is there, this fast; it strokes it
    pub fn hand(&mut self, at: V, v: V) {
        let g = (420.0 / v.0.hypot(v.1).max(1.0)).min(1.0);
        self.hand = Some((at, (v.0 * g, v.1 * g), 0.1));
    }

    /// True while it moves
    pub fn step(&mut self, dt: f32, n: &Now) -> bool {
        self.plays.retain_mut(|p| p.step(dt));
        if let Some(h) = &mut self.hand {
            h.2 -= dt;
            h.0 = (h.0 .0 + h.1 .0 * dt, h.0 .1 + h.1 .1 * dt);
            h.1 = (h.1 .0 * 0.8, h.1 .1 * 0.8);
        }
        self.hand = self.hand.filter(|h| h.2 > 0.0);
        let near = self.hand.is_some_and(|h| n.form.far(h.0).0 < 9.0);
        let want = n.held || self.spill.is_some() || near;
        if !want && self.gum.is_none() {
            self.drift = (0.0, 0.0);
            self.body = if self.plays.is_empty() { None } else { shown(&self.plays, &n.form).map(Arc::new) };
            return !self.plays.is_empty();
        }
        // what is behind the edge of the screen is not there for it. (A little
        // behind it, so nobody sees where it ends.) Taken off it grows again,
        // thrown back it is flat against it first
        let (edge, out) = (n.edge.0 + 3.0 * n.edge.1, n.edge.1);
        let mut form = n.form;
        let over = ((form.c.0 - edge) * out + form.b.0).clamp(0.0, form.b.0 * 1.5);
        if self.gum.is_none() {
            self.cut = over;
        }
        self.cut = (self.cut + (if n.flies { 0.6 * over } else if n.held { 0.0 } else { over } - self.cut) * (1.0 - (-dt * 12.0).exp())).min(over);
        form.b.0 -= self.cut / 2.0;
        form.c.0 -= out * self.cut / 2.0;
        let g = self.gum.get_or_insert_with(|| {
            let mut g = Gum::new(form, self.rings, n.nature.kind);
            if n.sticks {
                g.stick(edge, 2.1 * form.b.1);
            }
            (self.lay, self.still) = (0.0, 0.0);
            self.plays.clear();
            g
        });
        g.kind = n.nature.kind;
        g.walls.clear();
        let r = n.room;
        g.walls.push(Wall::In(Form { c: ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0), b: ((r[2] - r[0]) / 2.0, (r[3] - r[1]) / 2.0), r: 1.0 }));
        if let Some(p) = self.spill {
            if g.hold != Hold::Free {
                g.loose();
                (g.hold, self.hops, self.down) = (Hold::Free, 0.0, None);
            }
            // (its own form, whatever it was doing)
            g.kind = Kind { fall: 1700.0, pull: 12.0, air: 0.5, ..n.nature.kind };
            g.walls.push(Wall::Box(p.on));
            g.walls.push(Wall::Line((0.0, p.floor), (0.0, -1.0)));
            g.run(dt, |_, _, _| (0.0, 0.0));
            // on something: it rests a moment, and hops on. On the floor it stays
            let (low, m) = (g.lowest(), g.middle());
            if let Some(d) = &mut self.down {
                *d += dt;
            } else if low > p.floor - 2.0 {
                self.down = Some(0.0);
            } else if low > p.on.c.1 - p.on.b.1 - 2.0 && (m.0 - p.on.c.0).abs() < p.on.b.0 + 6.0 {
                self.hops += dt;
                if self.hops > 0.3 {
                    self.hops = 0.0;
                    g.hop((p.way * 210.0, -390.0));
                }
            }
        } else {
            if g.hold == Hold::Free {
                g.seen_from(form);
            }
            g.hold = if n.held { Hold::Hand } else { Hold::Place };
            g.follow(form, dt);
            g.walls.push(Wall::Line((edge, 0.0), (-out, 0.0)));
            let hand = self.hand.filter(|_| near && !n.held).map(|h| (h.0, h.1));
            if let Some((at, v)) = hand {
                // (it gives way at the rim; further in, where the eyes are, it is
                // only taken along)
                let deep = (-form.far(at).0 / (form.b.0.min(form.b.1) * 0.5)).clamp(0.0, 1.0);
                if deep < 0.9 {
                    g.walls.push(Wall::Ball(at, 7.0 * (1.0 - deep), v));
                }
            }
            g.run(dt, |_, x, v| {
                let Some((at, w)) = hand else { return (0.0, 0.0) };
                let k = (1.0 - far(x, at) / 15.0).max(0.0) * 9.0;
                ((w.0 - v.0) * k, (w.1 - v.1) * k)
            });
        }
        // the eyes are inside of it
        let d = g.drift();
        self.drift = (d.0 + g.form.c.0 - form.c.0, d.1 + g.form.c.1 - form.c.1);
        let on = n.eyes.map(|e| Form { c: (e.c.0 + self.drift.0, e.c.1 + self.drift.1), ..e });
        // still again: the plain form takes over
        self.still = if want || !g.calm() { (self.still - dt).max(0.0) } else { self.still + dt };
        let rest = !want && self.still > 0.12;
        self.lay = (self.lay + if rest { -dt / 0.2 } else { dt / 0.05 }).clamp(0.0, 1.0);
        if rest && self.lay == 0.0 {
            (self.gum, self.body, self.drift) = (None, None, (0.0, 0.0));
            return true;
        }
        self.body = Some(Arc::new(field(&g.rim(), &n.form, &on, r, self.lay, 1.7)));
        true
    }

    /// The bubble, open so far (0..1), and whether it opens: how it is drawn out of
    /// the head and swings, or goes back. `from`: how far the head is above (-1) or
    /// below (1) the bubble's middle. True while there is something to see
    pub fn pours(&mut self, dt: f32, o: f32, opens: bool, from: f32, form: Form, left: bool) -> bool {
        if o <= 0.01 {
            (self.bubble, self.pour) = (None, None);
            return false;
        }
        if self.pour.is_none() {
            let low = from.abs() > 0.34;
            self.pour = Play::new(if low { Film::PourLow } else { Film::Pour }, 1.0, 1.0, (left, low && from < 0.0));
        }
        let Some(p) = &mut self.pour else { return false };
        // (it is there as soon as the words are, and has some time to swing)
        p.t = if opens { (p.t + dt * 1.9).max(o * 0.5 * p.film.secs()) } else { p.t.min(o * p.film.secs()) };
        let over = opens && p.t >= p.film.secs();
        self.bubble = if over { None } else { shown(std::slice::from_ref(p), &form).map(Arc::new) };
        !over
    }
}

// ---- drawing ----------------------------------------------------------------------

/// piece `piece` of layer `layer` has this skin
#[derive(Clone)]
pub struct Skin {
    pub layer: usize,
    pub piece: usize,
    pub field: Arc<Field>,
    /// so much smaller than the body: its edge shows around it
    pub less: f32,
}

pub fn form(q: &Piece) -> Form {
    Form { c: q.c, b: q.b, r: q.r }
}

/// left, top, right, bottom of a layer, with room for what flows
fn around(l: &Layer, skins: &[&Skin]) -> [f32; 4] {
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for q in &l.p {
        let (s, c) = (q.rot.sin().abs(), q.rot.cos().abs());
        let m = q.k * 0.5 + q.wave.abs() * 1.6 + 1.0;
        let (w, h) = (q.b.0 * c + q.b.1 * s + m, q.b.0 * s + q.b.1 * c + m);
        b = [b[0].min(q.c.0 - w), b[1].min(q.c.1 - h), b[2].max(q.c.0 + w), b[3].max(q.c.1 + h)];
    }
    for s in skins {
        let u = s.field.used;
        b = [b[0].min(u[0] - 2.0), b[1].min(u[1] - 2.0), b[2].max(u[2] + 2.0), b[3].max(u[3] + 2.0)];
    }
    b
}

/// How much of the place (x, y) such a layer covers, as the shader below has it
pub fn cover(l: &Layer, skins: &[&Skin], p: V, px: f32) -> f32 {
    let mut d = 1e5f32;
    for (n, q) in l.p.iter().enumerate() {
        let (sn, cs) = q.rot.sin_cos();
        let (x, y) = (p.0 - q.c.0, p.1 - q.c.1);
        let (x, y) = (cs * x + sn * y, cs * y - sn * x);
        let (ax, ay) = (x.abs() - q.b.0 + q.r, y.abs() - q.b.1 + q.r);
        let mut e = ax.max(0.0).hypot(ay.max(0.0)) + ax.max(ay).min(0.0) - q.r;
        if q.wave != 0.0 {
            let l = x.hypot(y).max(0.4);
            let (u, v) = (x / l, y / l);
            let inside = (l / (0.6 * q.b.0.max(q.b.1)).max(0.4)).min(1.0);
            e -= q.wave * inside * (u * (u * u - 3.0 * v * v) + 0.6 * (1.0 - 8.0 * u * u * v * v));
        }
        if let Some(s) = skins.iter().find(|s| s.piece == n) {
            e = e.clamp(s.less - s.field.most, s.less + s.field.most) + s.field.more(p);
        }
        let k = q.k.max(0.001);
        let h = (k - (d - e).abs()).max(0.0) / k;
        d = d.min(e) - h * h * h * k / 6.0;
    }
    (0.5 - d * px).clamp(0.0, 1.0)
}

macro_rules! gl {
    ($($n:ident($($a:ty),*) $(-> $r:ty)?;)*) => {
        #[allow(non_snake_case)]
        struct Gl { $($n: unsafe extern "C" fn($($a),*) $(-> $r)?,)* }
        impl Gl {
            unsafe fn load(get: &dyn Fn(&CStr) -> *const c_void) -> Option<Gl> {
                Some(Gl { $($n: {
                    let p = get(CStr::from_bytes_with_nul(concat!(stringify!($n), "\0").as_bytes()).ok()?);
                    if p.is_null() { return None; }
                    std::mem::transmute::<*const c_void, unsafe extern "C" fn($($a),*) $(-> $r)?>(p)
                },)* })
            }
        }
    };
}
gl! {
    glCreateShader(u32) -> u32;
    glShaderSource(u32, i32, *const *const c_char, *const i32);
    glCompileShader(u32);
    glGetShaderiv(u32, u32, *mut i32);
    glGetShaderInfoLog(u32, i32, *mut i32, *mut c_char);
    glCreateProgram() -> u32;
    glAttachShader(u32, u32);
    glBindAttribLocation(u32, u32, *const c_char);
    glLinkProgram(u32);
    glGetProgramiv(u32, u32, *mut i32);
    glUseProgram(u32);
    glGetUniformLocation(u32, *const c_char) -> i32;
    glUniform1i(i32, i32);
    glUniform1f(i32, f32);
    glUniform4f(i32, f32, f32, f32, f32);
    glUniform4fv(i32, i32, *const f32);
    glGenBuffers(i32, *mut u32);
    glBindBuffer(u32, u32);
    glBufferData(u32, isize, *const c_void, u32);
    glEnableVertexAttribArray(u32);
    glVertexAttribPointer(u32, i32, u32, u8, i32, *const c_void);
    glDrawArrays(u32, i32, i32);
    glGenTextures(i32, *mut u32);
    glActiveTexture(u32);
    glBindTexture(u32, u32);
    glTexParameteri(u32, u32, i32);
    glTexImage2D(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void);
    glPixelStorei(u32, i32);
    glEnable(u32);
    glDisable(u32);
    glBlendFunc(u32, u32);
    glViewport(i32, i32, i32, i32);
}

const VS: &CStr = c"attribute vec2 a; varying highp vec2 p; uniform highp vec4 box, sur;
void main(){
  p = mix(box.xy, box.zw, a);
  gl_Position = vec4(p.x/sur.x*2.0-1.0, 1.0-p.y/sur.y*2.0, 0.0, 1.0);
}";
/// The engine's shader without its drawn shapes, with two skins. fa: the grid's
/// corner and one over its step; fb: one over how many points it has, `most`,
/// which piece
const FS: &CStr = c"precision highp float;
varying vec2 p;
uniform int n;
uniform vec4 col;
uniform vec4 bx[16], pr[16], gl[16];
uniform sampler2D f0, f1;
uniform vec4 fa[2], fb[2];
uniform float less;
float more(sampler2D f, vec4 a, vec4 b){
  vec2 u = (p - a.xy) * a.zw + 0.5;
  vec2 i = floor(u - 0.5), t = u - 0.5 - i;
  vec2 t2 = t * t, t3 = t2 * t;
  vec2 w0 = (1.0 - 3.0*t + 3.0*t2 - t3) / 6.0, w3 = t3 / 6.0;
  vec2 w1 = (4.0 - 6.0*t2 + 3.0*t3) / 6.0, w2 = 1.0 - w0 - w1 - w3;
  vec2 g0 = w0 + w1, g1 = w2 + w3;
  vec2 h0 = (i - 0.5 + w1 / g0) * b.xy, h1 = (i + 1.5 + w3 / g1) * b.xy;
  float v = g0.y * (g0.x * texture2D(f, h0).r + g1.x * texture2D(f, vec2(h1.x, h0.y)).r)
    + g1.y * (g0.x * texture2D(f, vec2(h0.x, h1.y)).r + g1.x * texture2D(f, h1).r);
  return (v * 255.0 - 128.0) / 127.0 * 2.0 * b.z;
}
void main(){
  float d = 1e5;
  for (int i = 0; i < 16; i++) {
    if (i >= n) break;
    vec2 q = p - bx[i].xy;
    q = vec2(pr[i].y*q.x + pr[i].z*q.y, pr[i].y*q.y - pr[i].z*q.x);
    float r = pr[i].x;
    vec2 a = abs(q) - bx[i].zw + r;
    float e = length(max(a, 0.0)) + min(max(a.x, a.y), 0.0) - r;
    if (gl[i].w != 0.0) {
      float l = max(length(q), 1.0);
      vec2 u = q / l, v = u * u;
      e -= gl[i].w * min(l / max(0.6 * max(bx[i].z, bx[i].w), 1.0), 1.0) * (u.x * (v.x - 3.0 * v.y) + 0.6 - 4.8 * v.x * v.y);
    }
    if (float(i) == fb[0].w) e = clamp(e, less - fb[0].z, less + fb[0].z) + more(f0, fa[0], fb[0]);
    else if (float(i) == fb[1].w) e = clamp(e, less - fb[1].z, less + fb[1].z) + more(f1, fa[1], fb[1]);
    float k = max(gl[i].z, 0.001);
    float h = max(k - abs(d - e), 0.0) / k;
    d = min(d, e) - h*h*h*k*0.1666667;
  }
  float ink = clamp(0.5 - d, 0.0, 1.0) * col.a;
  gl_FragColor = vec4(col.rgb * ink, ink);
}";

struct Tools {
    prog: u32,
    vbo: u32,
    tex: [u32; 2],
    /// which field each has
    has: [Cell<u64>; 2],
    u: [i32; 12],
}
/// Draws the layers that have a skin. In the context it was made in
pub struct Pen {
    gl: Gl,
    // (compiled when it is needed first)
    tools: OnceCell<Option<Tools>>,
}

impl Pen {
    pub fn new(get: &dyn Fn(&CStr) -> *const c_void) -> Option<Pen> {
        Some(Pen { gl: unsafe { Gl::load(get) }?, tools: OnceCell::new() })
    }
    unsafe fn made(&self) -> Result<Tools, String> {
        let g = &self.gl;
        let shader = |kind: u32, src: &CStr| -> Result<u32, String> {
            let s = (g.glCreateShader)(kind);
            (g.glShaderSource)(s, 1, &src.as_ptr(), std::ptr::null());
            (g.glCompileShader)(s);
            let mut ok = 0;
            (g.glGetShaderiv)(s, 0x8B81, &mut ok);
            if ok == 0 {
                let mut b = [0u8; 1024];
                let mut n = 0;
                (g.glGetShaderInfoLog)(s, 1024, &mut n, b.as_mut_ptr().cast());
                return Err(String::from_utf8_lossy(&b[..n.clamp(0, 1024) as usize]).into_owned());
            }
            Ok(s)
        };
        let (vs, fs) = (shader(0x8B31, VS)?, shader(0x8B30, FS)?);
        let prog = (g.glCreateProgram)();
        (g.glAttachShader)(prog, vs);
        (g.glAttachShader)(prog, fs);
        (g.glBindAttribLocation)(prog, 0, c"a".as_ptr());
        (g.glLinkProgram)(prog);
        let mut ok = 0;
        (g.glGetProgramiv)(prog, 0x8B82, &mut ok);
        if ok == 0 {
            return Err("link".into());
        }
        let u = [c"box", c"sur", c"n", c"col", c"bx", c"pr", c"gl", c"f0", c"f1", c"fa", c"fb", c"less"].map(|n| (g.glGetUniformLocation)(prog, n.as_ptr()));
        let mut vbo = 0;
        (g.glGenBuffers)(1, &mut vbo);
        (g.glBindBuffer)(0x8892, vbo);
        let quad: [f32; 8] = [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        (g.glBufferData)(0x8892, 32, quad.as_ptr().cast(), 0x88E4);
        let mut tex = [0; 2];
        (g.glGenTextures)(2, tex.as_mut_ptr());
        for (n, t) in tex.iter().enumerate() {
            (g.glActiveTexture)(0x84C1 + n as u32);
            (g.glBindTexture)(0x0DE1, *t);
            for (k, v) in [(0x2801, 0x2601), (0x2800, 0x2601), (0x2802, 0x812F), (0x2803, 0x812F)] {
                (g.glTexParameteri)(0x0DE1, k, v);
            }
        }
        (g.glActiveTexture)(0x84C0);
        Ok(Tools { prog, vbo, tex, has: Default::default(), u })
    }

    /// `at`: the surface's corner, `s`: its pixels per unit. False: it cannot
    pub fn draw(&self, l: &Layer, skins: &[&Skin], at: V, s: f32, (sw, sh): (f32, f32)) -> bool {
        let t = self.tools.get_or_init(|| unsafe { self.made() }.map_err(|e| eprintln!("body: {e}")).ok());
        let Some(t) = t else { return false };
        let (g, u) = (&self.gl, &t.u);
        let b = around(l, skins);
        let b = [((b[0] - at.0) * s).floor().max(0.0), ((b[1] - at.1) * s).floor().max(0.0), ((b[2] - at.0) * s).ceil().min(sw), ((b[3] - at.1) * s).ceil().min(sh)];
        if b[2] <= b[0] || b[3] <= b[1] {
            return true;
        }
        let n = l.p.len().min(16);
        let mut a = [[0f32; 64]; 3];
        for (i, q) in l.p.iter().take(n).enumerate() {
            let (sn, cs) = q.rot.sin_cos();
            let v = [[(q.c.0 - at.0) * s, (q.c.1 - at.1) * s, q.b.0 * s, q.b.1 * s], [q.r * s, cs, sn, 0.0], [0.0, 0.0, q.k * s, q.wave * s]];
            for k in 0..3 {
                a[k][i * 4..i * 4 + 4].copy_from_slice(&v[k]);
            }
        }
        let (mut fa, mut fb) = ([0f32; 8], [0f32; 8]);
        (fb[3], fb[7]) = (-1.0, -1.0);
        unsafe {
            (g.glPixelStorei)(0x0CF5, 1);
            for (k, q) in skins.iter().take(2).enumerate() {
                let f = &q.field;
                (g.glActiveTexture)(0x84C1 + k as u32);
                (g.glBindTexture)(0x0DE1, t.tex[k]);
                if t.has[k].replace(f.id) != f.id {
                    (g.glTexImage2D)(0x0DE1, 0, 0x1909, f.w as i32, f.h as i32, 0, 0x1909, 0x1401, f.d.as_ptr().cast());
                }
                fa[k * 4..k * 4 + 4].copy_from_slice(&[(f.at.0 - at.0) * s, (f.at.1 - at.1) * s, 1.0 / (f.step.0 * s), 1.0 / (f.step.1 * s)]);
                fb[k * 4..k * 4 + 4].copy_from_slice(&[1.0 / f.w as f32, 1.0 / f.h as f32, f.most * s, q.piece as f32]);
            }
            (g.glPixelStorei)(0x0CF5, 4);
            (g.glActiveTexture)(0x84C0);
            (g.glViewport)(0, 0, sw as i32, sh as i32);
            (g.glDisable)(0x0B44);
            (g.glEnable)(0x0BE2);
            (g.glBlendFunc)(1, 0x0303);
            (g.glUseProgram)(t.prog);
            (g.glBindBuffer)(0x8892, t.vbo);
            (g.glEnableVertexAttribArray)(0);
            (g.glVertexAttribPointer)(0, 2, 0x1406, 0, 0, std::ptr::null());
            (g.glUniform4f)(u[0], b[0], b[1], b[2], b[3]);
            (g.glUniform4f)(u[1], sw, sh, 0.0, 0.0);
            (g.glUniform1i)(u[2], n as i32);
            (g.glUniform4f)(u[3], l.col[0], l.col[1], l.col[2], l.col[3]);
            for k in 0..3 {
                (g.glUniform4fv)(u[4 + k], n as i32, a[k].as_ptr());
            }
            (g.glUniform1i)(u[7], 1);
            (g.glUniform1i)(u[8], 2);
            (g.glUniform4fv)(u[9], 2, fa.as_ptr());
            (g.glUniform4fv)(u[10], 2, fb.as_ptr());
            (g.glUniform1f)(u[11], skins.first().map_or(0.0, |k| k.less * s));
            (g.glDrawArrays)(5, 0, 4);
            (g.glBindBuffer)(0x8892, 0);
        }
        true
    }
}

/// for tests: the films are all there
pub fn ready() -> bool {
    [Film::Poke, Film::Steam].iter().all(|f| goo::Play::new(*f, 1.0, 1.0, (false, false)).is_some())
}
