//! The GPU: a context that exists only while something must be drawn.
use crate::morph_engine::{Gpu, Layer};
use crate::sys::*;
use std::ffi::{c_void, CStr};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};

/// How a layer goes on what is there: over it, only where something is, or it
/// cuts. The engine's `draw` sets its blending with this in place of glBlendFunc
static INK: AtomicU32 = AtomicU32::new(OVER);
const OVER: u32 = 1; // ONE
const INSIDE: u32 = 0x0304; // DST_ALPHA
const CUT: u32 = 0; // ZERO
extern "C" fn blend(_: u32, _: u32) {
    unsafe { glBlendFunc(INK.load(Ordering::Relaxed), 0x0303) }; // ONE_MINUS_SRC_ALPHA
}

pub struct Gl {
    dpy: Egl,
    cfg: Egl,
    ctx: Egl,
    none: Egl,
    pen: Gpu,
    /// for what is wet (its program is made when it is first needed)
    slime: Option<crate::wet::Pen>,
}

/// something to draw on: a layer of the screen, or a sheet
pub struct Paper {
    dpy: Egl,
    surf: Egl,
    win: *mut ANativeWindow,
    pub w: i32,
    pub h: i32,
}

impl Drop for Paper {
    fn drop(&mut self) {
        unsafe {
            eglDestroySurface(self.dpy, self.surf);
            ANativeWindow_release(self.win);
        }
    }
}

impl Gl {
    pub fn new() -> Result<Gl, String> {
        unsafe {
            let dpy = eglGetDisplay(null_mut());
            if eglInitialize(dpy, null_mut(), null_mut()) == 0 {
                return Err(format!("eglInitialize: {:x}", eglGetError()));
            }
            // RGBA 8888, a window or a small picture, ES 2 is enough
            let want = [0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3040, 4, 0x3033, 5, 0x3038];
            let (mut cfg, mut n) = (null_mut(), 0);
            if eglChooseConfig(dpy, want.as_ptr(), &mut cfg, 1, &mut n) == 0 || n < 1 {
                eglTerminate(dpy);
                return Err("no EGL config".into());
            }
            // low priority: never in the way of the app in front
            let mut ctx = eglCreateContext(dpy, cfg, null_mut(), [0x3098, 2, 0x3100, 0x3103, 0x3038].as_ptr());
            if ctx.is_null() {
                ctx = eglCreateContext(dpy, cfg, null_mut(), [0x3098, 2, 0x3038].as_ptr());
            }
            if ctx.is_null() {
                eglTerminate(dpy);
                return Err(format!("eglCreateContext: {:x}", eglGetError()));
            }
            let none = eglCreatePbufferSurface(dpy, cfg, [0x3057, 1, 0x3056, 1, 0x3038].as_ptr());
            eglMakeCurrent(dpy, none, none, ctx);
            let get = |n: &CStr| -> *const c_void {
                if n == c"glBlendFunc" {
                    return blend as *const c_void;
                }
                libc::dlsym(libc::RTLD_DEFAULT, n.as_ptr())
            };
            match Gpu::new(&get) {
                Ok(pen) => Ok(Gl { dpy, cfg, ctx, none, pen, slime: crate::wet::Pen::new(&get) }),
                Err(e) => {
                    eglMakeCurrent(dpy, null_mut(), null_mut(), null_mut());
                    eglDestroyContext(dpy, ctx);
                    eglTerminate(dpy);
                    Err(e)
                }
            }
        }
    }

    /// takes the window over
    pub fn paper(&self, win: *mut ANativeWindow, w: i32, h: i32) -> Result<Paper, String> {
        let surf = unsafe { eglCreateWindowSurface(self.dpy, self.cfg, win, [0x3038].as_ptr()) };
        if surf.is_null() {
            unsafe { ANativeWindow_release(win) };
            return Err(format!("eglCreateWindowSurface: {:x}", unsafe { eglGetError() }));
        }
        Ok(Paper { dpy: self.dpy, surf, win, w, h })
    }

    fn on(&self, p: &Paper) -> bool {
        unsafe { eglMakeCurrent(self.dpy, p.surf, p.surf, self.ctx) != 0 }
    }

    /// The live head: its first layers (`ground`) are the body and what grows on
    /// it, the others stay inside of them.
    /// `at`: the paper's corner on the screen, dp; `s`: pixels per dp
    pub fn island(&self, p: &Paper, (ground, layers, skins): (usize, &mut [Layer], &[crate::wet::Skin]), at: (f32, f32), s: f32) -> bool {
        if layers.is_empty() || !self.on(p) {
            return false;
        }
        let size = (p.w as f32, p.h as f32);
        unsafe {
            glClearColor(0.0, 0.0, 0.0, 0.0);
            glClear(0x4000);
            INK.store(OVER, Ordering::Relaxed);
            for n in 0..layers.len() {
                if n == ground {
                    INK.store(INSIDE, Ordering::Relaxed);
                }
                let own: Vec<_> = skins.iter().filter(|k| k.layer == n).collect();
                if own.is_empty() || !self.slime.as_ref().is_some_and(|p| p.draw(&layers[n], &own, at, s, size)) {
                    layers[n].p.iter_mut().for_each(|q| q.c = (q.c.0 - at.0, q.c.1 - at.1));
                    self.pen.draw(&layers[n..=n], s, size, 0);
                }
            }
            eglSwapBuffers(self.dpy, p.surf) != 0
        }
    }

    /// The resting eyes' pictures, once, all on one sheet. What is black in them
    /// is cut out: the head under them is black. (Of a dressed head there is all)
    pub fn book(&self, p: &Paper, b: &crate::book::Book) -> bool {
        if !self.on(p) {
            return false;
        }
        unsafe {
            glClearColor(0.0, 0.0, 0.0, 0.0);
            glClear(0x4000);
            glEnable(0x0C11);
            for (c, layers, ground) in &b.ink {
                // (GL counts from below)
                glScissor(c.x, p.h - c.y - c.h, c.w, c.h);
                for (n, l) in layers.chunks(1).enumerate() {
                    let ink = match *ground {
                        0 if l[0].col[..3] == [0.0; 3] => CUT,
                        g if n < g || g == 0 => OVER,
                        _ => INSIDE,
                    };
                    INK.store(ink, Ordering::Relaxed);
                    self.pen.draw(l, b.scale, (p.w as f32, p.h as f32), 0);
                }
            }
            glDisable(0x0C11);
            eglSwapBuffers(self.dpy, p.surf) != 0
        }
    }

    /// the surface may go now
    pub fn off(&self) {
        unsafe { eglMakeCurrent(self.dpy, self.none, self.none, self.ctx) };
    }
}

impl Drop for Gl {
    fn drop(&mut self) {
        unsafe {
            eglMakeCurrent(self.dpy, null_mut(), null_mut(), null_mut());
            eglDestroySurface(self.dpy, self.none);
            eglDestroyContext(self.dpy, self.ctx);
            eglTerminate(self.dpy);
            eglReleaseThread();
        }
    }
}

