//! The slime on it (goo.rs): which film is shown, when a hand has it and it is
//! computed, how it goes back to the plain form; and how that is drawn.
use crate::goo::{self, field, shown, Field, Film, Form, Kind, Play, Sim, Wall, SLIME, V};
use crate::morph_engine::{Layer, Piece};
use std::cell::{Cell, OnceCell};
use std::ffi::{c_char, c_void, CStr};
use std::sync::Arc;

/// What it is like now: how thick, how fast its films are, how much of them
#[derive(Clone, Copy, Debug)]
pub struct Nature {
    pub kind: Kind,
    pub tempo: f32,
    pub amp: f32,
}
pub const USUAL: Nature = Nature { kind: SLIME, tempo: 1.0, amp: 1.0 };
/// sad, sleepy: honey
pub const THICK: Nature = Nature { kind: Kind { thick: 0.42, pull: 10.0, drag: 4.0, hold: 0.15, ..SLIME }, tempo: 0.62, amp: 0.9 };
/// happy: thin, it cannot stand still
pub const THIN: Nature = Nature { kind: Kind { thick: 0.17, pull: 15.0, drag: 1.9, hold: 0.11, ..SLIME }, tempo: 1.2, amp: 1.25 };
/// it draws threads
pub const TAR: Nature = Nature { kind: Kind { thick: 0.36, pull: 11.0, drag: 2.6, hold: 0.165, ..SLIME }, tempo: 0.8, amp: 1.0 };

/// Let go on something hard: it lies there, creeps over the end, falls
#[derive(Clone, Copy, Debug)]
pub struct Spill {
    pub on: Form,
    pub floor: f32,
    /// to that side
    pub way: f32,
}

/// what the body does while the slime is computed
#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub form: Form,
    /// a finger holds it (or it flies)
    pub held: bool,
    /// the edge of the screen: where, which way is out
    pub edge: (f32, f32),
    /// it stays in there
    pub room: [f32; 4],
    pub nature: Nature,
    /// the eyes, where they are without its drift: it clings to them
    pub eyes: [Form; 2],
}

pub struct Wet {
    /// how many particles a hand moves
    pub many: usize,
    pub spill: Option<Spill>,
    /// the body's slime as it is drawn now, the bubble's
    pub body: Option<Arc<Field>>,
    pub bubble: Option<Arc<Field>>,
    sim: Option<Sim>,
    /// how much of it counts; still for so long
    lay: f32,
    still: f32,
    /// where the form was, and whether it was held
    was: Option<(V, bool)>,
    /// it hit something: how long it is still dazed
    dazed: f32,
    plays: Vec<Play>,
    pour: Option<Play>,
    /// something goes through it: where, how fast, for how long still
    hand: Option<(V, V, f32)>,
    /// where the eyes float to
    pub drift: V,
}
impl Default for Wet {
    fn default() -> Self {
        Wet { many: 240, spill: None, body: None, bubble: None, sim: None, lay: 0.0, still: 0.0, was: None, dazed: 0.0, plays: Vec::new(), pour: None, hand: None, drift: (0.0, 0.0) }
    }
}

fn far(a: V, b: V) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

impl Wet {
    /// computed now, not played
    pub fn live(&self) -> bool {
        self.sim.is_some()
    }
    pub fn melts(&self) -> bool {
        self.plays.iter().any(|p| p.film == Film::Melt)
    }
    pub fn busy(&self) -> bool {
        self.sim.is_some() || !self.plays.is_empty()
    }
    /// where most of it is: for one that is let go
    pub fn heart(&self, at: V) -> Option<V> {
        let s = self.sim.as_ref()?;
        let near = |p: V| s.x.iter().filter(|x| far(**x, p) < 34.0).count();
        // most of it has run away: there it is now
        let best = s.x.iter().step_by(9).max_by_key(|p| near(**p)).copied()?;
        s.deep(if near(best) > near(at) * 5 / 2 { best } else { at }, 34.0)
    }
    pub fn play(&mut self, film: Film, amp: f32, rate: f32, flip: (bool, bool)) {
        if self.sim.is_some() {
            // (a hand has it: the same as a push)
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
    /// a hand is there, this fast; it goes through the slime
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
        // what is behind the edge of the screen is not there for it
        let mut form = n.form;
        if !n.held {
            let (x, out) = n.edge;
            let over = (form.c.0 + out * form.b.0 - x) * out;
            if over > 0.0 && over < form.b.0 * 1.6 {
                form.b.0 -= over / 2.0;
                form.c.0 -= out * over / 2.0;
            }
        }
        if want && self.sim.is_none() {
            self.sim = Some(Sim::new(form, self.many, n.nature.kind));
            (self.lay, self.still, self.was) = (0.0, 0.0, None);
            self.plays.clear();
        }
        let Some(s) = &mut self.sim else {
            self.drift = (0.0, 0.0);
            self.body = if self.plays.is_empty() { None } else { shown(&self.plays, &n.form).map(Arc::new) };
            return !self.plays.is_empty();
        };
        s.kind = n.nature.kind;
        // (nothing pulls at it: it wants its form back)
        if !n.held && self.spill.is_none() {
            s.kind.pull *= 2.8;
            s.kind.drag *= 1.5;
        }
        // against the edge it spreads and sticks, and only then takes its form
        if self.was.is_some_and(|w| w.1) && !n.held {
            self.dazed = 0.36;
            // (it slaps, it is not blown to pieces)
            for v in &mut s.v {
                let g = (1100.0 / far(*v, (0.0, 0.0)).max(1.0)).min(1.0);
                *v = (v.0 * g, v.1 * g);
            }
        }
        self.dazed = (self.dazed - dt).max(0.0);
        let k = (self.dazed / 0.24).min(1.0);
        if k > 0.0 {
            let to = |a: f32, b: f32| a + (b - a) * k;
            s.kind = Kind { thick: to(s.kind.thick, 0.5), pull: to(s.kind.pull, 20.0), drag: to(s.kind.drag, 7.0), hold: to(s.kind.hold, 0.17), ..s.kind };
        }
        s.walls.clear();
        // (let go it is another form: that is no movement)
        let was = self.was.replace((form.c, n.held)).filter(|w| w.1 == n.held).map_or(form.c, |w| w.0);
        let by = if dt > 0.0 { ((form.c.0 - was.0) / dt, (form.c.1 - was.1) / dt) } else { (0.0, 0.0) };
        s.with = (by.0.clamp(-3000.0, 3000.0), by.1.clamp(-3000.0, 3000.0));
        // its form grows or shrinks by itself: it is that already, and only what
        // is different from it has to flow
        if !n.held && self.spill.is_none() {
            let (a, to) = (s.form, 1.0 - k);
            let g = (form.b.0 / a.b.0.max(1.0), form.b.1 / a.b.1.max(1.0));
            for x in &mut s.x {
                let q = (form.c.0 + (x.0 - a.c.0) * g.0, form.c.1 + (x.1 - a.c.1) * g.1);
                *x = (x.0 + (q.0 - x.0) * to, x.1 + (q.1 - x.1) * to);
            }
            s.with = (s.with.0 * k, s.with.1 * k);
        }
        s.form = form;
        s.fill(form.area());
        let r = n.room;
        s.walls.push(Wall::In(Form { c: ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0), b: ((r[2] - r[0]) / 2.0, (r[3] - r[1]) / 2.0), r: 1.0 }));
        let (with, c) = (s.with, form.c);
        let hold = form.b.0.min(form.b.1) * 1.5;
        if let Some(p) = self.spill {
            s.kind = Kind { thick: 0.2, pull: 0.0, drag: 0.25, hold: 0.13, fall: 1500.0, ..s.kind };
            s.with = (0.0, 0.0);
            s.walls.push(Wall::Box(p.on));
            s.walls.push(Wall::Line((0.0, p.floor), (0.0, -1.0)));
            let top = p.on.c.1 - p.on.b.1;
            s.run(dt, |_, x, v| if x.1 < top + 6.0 { ((p.way * 190.0 - v.0) * 5.0, 0.0) } else { (-v.0 * 2.0, 0.0) });
        } else {
            s.walls.push(Wall::Line((n.edge.0, 0.0), (-n.edge.1, 0.0)));
            if let Some((at, v, _)) = self.hand.filter(|_| near && !n.held) {
                // (it parts it at the rim; further in, where the eyes are, it only
                // takes it along)
                let deep = (-form.far(at).0 / (form.b.0.min(form.b.1) * 0.5)).clamp(0.0, 1.0);
                if deep < 0.9 {
                    s.walls.push(Wall::Ball(at, 7.0 * (1.0 - deep), v));
                }
            }
            let held = n.held;
            let hand = self.hand.filter(|_| near).map(|h| (h.0, h.1));
            s.run(dt, |_, x, v| {
                if !held {
                    let Some((at, w)) = hand else { return (0.0, 0.0) };
                    let g = (1.0 - far(x, at) / 15.0).max(0.0) * 9.0;
                    return ((w.0 - v.0) * g, (w.1 - v.1) * g);
                }
                // the finger has hold of what is around it
                let g = (1.0 - far(x, c) / hold).max(0.0) * 40.0;
                ((with.0 - v.0) * g, (with.1 - v.1) * g)
            });
        }
        let ahead = if n.held && self.spill.is_none() { s.ahead() } else { (0.0, 0.0) };
        s.shift(ahead);
        // the eyes float with what is around them
        let at = (c.0 + self.drift.0, c.1 + self.drift.1);
        // (by itself it has its form: they are in the middle of the whole)
        let loose = n.held || self.spill.is_some();
        let mid = if loose { s.deep(at, hold * 0.62) } else { s.heart(c, form.b.0.hypot(form.b.1) * 1.3) };
        let mut to = mid.map_or((0.0, 0.0), |h| (h.0 - c.0, h.1 - c.1));
        // a hand that is too fast for it takes it along
        let (gone, most) = (far(to, (0.0, 0.0)), hold * 0.75);
        if n.held && self.spill.is_none() && gone > most {
            // (one that jumps: all the way)
            let k = (1.0 - most / gone) * (0.6 + 0.4 * ((gone / most - 1.0) / 1.2).min(1.0));
            let by = (to.0 * k, to.1 * k);
            s.shift((-by.0, -by.1));
            to = (to.0 - by.0, to.1 - by.1);
            self.drift = (self.drift.0 - by.0, self.drift.1 - by.1);
        }
        let k = 1.0 - (-dt * 90.0).exp();
        self.drift = (self.drift.0 + (to.0 - self.drift.0) * k, self.drift.1 + (to.1 - self.drift.1) * k);
        let on = n.eyes.map(|e| Form { c: (e.c.0 + self.drift.0, e.c.1 + self.drift.1), ..e });
        // still again: the plain form takes over
        self.still = if want || !s.calm() { (self.still - dt).max(0.0) } else { self.still + dt };
        let rest = !want && self.still > 0.12;
        self.lay = (self.lay + if rest { -dt / 0.28 } else { dt / 0.05 }).clamp(0.0, 1.0);
        if rest && self.lay == 0.0 {
            (self.sim, self.body, self.drift) = (None, None, (0.0, 0.0));
            return true;
        }
        self.body = Some(Arc::new(field(s, &n.form, &on, r, self.lay, 1.7)));
        s.shift((-ahead.0, -ahead.1));
        true
    }

    /// The bubble, open so far (0..1): how it flows out of the head. `from`: how
    /// far the head is above (-1) or below (1) the bubble's middle
    pub fn pours(&mut self, o: f32, from: f32, form: Form, left: bool) {
        if !(0.01..0.999).contains(&o) {
            self.bubble = None;
            if o <= 0.01 {
                self.pour = None;
            }
            return;
        }
        if self.pour.is_none() {
            let low = from.abs() > 0.34;
            self.pour = Play::new(if low { Film::PourLow } else { Film::Pour }, 1.0, 1.0, (left, low && from < 0.0));
        }
        let Some(p) = &mut self.pour else { return };
        p.t = o * p.film.secs();
        self.bubble = shown(std::slice::from_ref(p), &form).map(Arc::new);
    }
}

// ---- drawing ----------------------------------------------------------------------

/// piece `piece` of layer `layer` has this skin
#[derive(Clone)]
pub struct Skin {
    pub layer: usize,
    pub piece: usize,
    pub field: Arc<Field>,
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
            e = e.clamp(-s.field.most, s.field.most) + s.field.more(p);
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
    if (float(i) == fb[0].w) e = clamp(e, -fb[0].z, fb[0].z) + more(f0, fa[0], fb[0]);
    else if (float(i) == fb[1].w) e = clamp(e, -fb[1].z, fb[1].z) + more(f1, fa[1], fb[1]);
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
    u: [i32; 11],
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
        let u = [c"box", c"sur", c"n", c"col", c"bx", c"pr", c"gl", c"f0", c"f1", c"fa", c"fb"].map(|n| (g.glGetUniformLocation)(prog, n.as_ptr()));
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
        let t = self.tools.get_or_init(|| unsafe { self.made() }.map_err(|e| eprintln!("slime: {e}")).ok());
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
