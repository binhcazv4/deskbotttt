//! What is used of Android's C libraries (API 34 and later).
#![allow(non_camel_case_types, non_snake_case)]
use std::ffi::{c_char, c_int, c_void, CStr, CString};

pub enum ASurfaceControl {}
pub enum ASurfaceTransaction {}
pub enum AHardwareBuffer {}
pub enum ANativeWindow {}
pub enum ALooper {}
pub enum AChoreographer {}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ARect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[link(name = "android")]
extern "C" {
    pub fn ASurfaceControl_fromJava(env: *mut c_void, sc: *mut c_void) -> *mut ASurfaceControl;
    pub fn ASurfaceControl_create(parent: *mut ASurfaceControl, name: *const c_char) -> *mut ASurfaceControl;
    pub fn ASurfaceControl_release(sc: *mut ASurfaceControl);
    pub fn ASurfaceTransaction_create() -> *mut ASurfaceTransaction;
    pub fn ASurfaceTransaction_delete(t: *mut ASurfaceTransaction);
    pub fn ASurfaceTransaction_apply(t: *mut ASurfaceTransaction);
    pub fn ASurfaceTransaction_reparent(t: *mut ASurfaceTransaction, sc: *mut ASurfaceControl, to: *mut ASurfaceControl);
    pub fn ASurfaceTransaction_setVisibility(t: *mut ASurfaceTransaction, sc: *mut ASurfaceControl, on: i8);
    pub fn ASurfaceTransaction_setZOrder(t: *mut ASurfaceTransaction, sc: *mut ASurfaceControl, z: i32);
    pub fn ASurfaceTransaction_setBuffer(t: *mut ASurfaceTransaction, sc: *mut ASurfaceControl, b: *mut AHardwareBuffer, fence: c_int);
    pub fn ASurfaceTransaction_setGeometry(t: *mut ASurfaceTransaction, sc: *mut ASurfaceControl, from: *const ARect, to: *const ARect, turn: i32);
    pub fn ASurfaceTransaction_setPosition(t: *mut ASurfaceTransaction, sc: *mut ASurfaceControl, x: i32, y: i32);
    pub fn ASurfaceTransaction_setCrop(t: *mut ASurfaceTransaction, sc: *mut ASurfaceControl, r: *const ARect);
    pub fn ASurfaceTransaction_setBufferAlpha(t: *mut ASurfaceTransaction, sc: *mut ASurfaceControl, a: f32);
    pub fn ASurfaceTransaction_setBufferTransparency(t: *mut ASurfaceTransaction, sc: *mut ASurfaceControl, kind: i8);
    pub fn ASurfaceTransaction_setDesiredPresentTime(t: *mut ASurfaceTransaction, ns: i64);
    pub fn AHardwareBuffer_fromHardwareBuffer(env: *mut c_void, b: *mut c_void) -> *mut AHardwareBuffer;
    pub fn AHardwareBuffer_acquire(b: *mut AHardwareBuffer);
    pub fn AHardwareBuffer_release(b: *mut AHardwareBuffer);
    pub fn ANativeWindow_fromSurface(env: *mut c_void, s: *mut c_void) -> *mut ANativeWindow;
    pub fn ANativeWindow_release(w: *mut ANativeWindow);
    pub fn ALooper_prepare(opts: c_int) -> *mut ALooper;
    pub fn ALooper_acquire(l: *mut ALooper);
    pub fn ALooper_wake(l: *mut ALooper);
    pub fn ALooper_pollOnce(ms: c_int, fd: *mut c_int, ev: *mut c_int, data: *mut *mut c_void) -> c_int;
    pub fn AChoreographer_getInstance() -> *mut AChoreographer;
    pub fn AChoreographer_postFrameCallback64(c: *mut AChoreographer, f: extern "C" fn(i64, *mut c_void), data: *mut c_void);
}

#[link(name = "log")]
extern "C" {
    fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

pub type Egl = *mut c_void;
#[link(name = "EGL")]
extern "C" {
    pub fn eglGetDisplay(d: Egl) -> Egl;
    pub fn eglInitialize(d: Egl, major: *mut i32, minor: *mut i32) -> u32;
    pub fn eglChooseConfig(d: Egl, want: *const i32, out: *mut Egl, n: i32, got: *mut i32) -> u32;
    pub fn eglCreateContext(d: Egl, cfg: Egl, share: Egl, want: *const i32) -> Egl;
    pub fn eglCreateWindowSurface(d: Egl, cfg: Egl, w: *mut ANativeWindow, want: *const i32) -> Egl;
    pub fn eglCreatePbufferSurface(d: Egl, cfg: Egl, want: *const i32) -> Egl;
    pub fn eglMakeCurrent(d: Egl, draw: Egl, read: Egl, ctx: Egl) -> u32;
    pub fn eglSwapBuffers(d: Egl, s: Egl) -> u32;
    pub fn eglDestroySurface(d: Egl, s: Egl) -> u32;
    pub fn eglDestroyContext(d: Egl, c: Egl) -> u32;
    pub fn eglTerminate(d: Egl) -> u32;
    pub fn eglReleaseThread() -> u32;
    pub fn eglGetError() -> i32;
}

#[link(name = "GLESv2")]
extern "C" {
    pub fn glClear(bits: u32);
    pub fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    pub fn glBlendFunc(s: u32, d: u32);
    pub fn glEnable(what: u32);
    pub fn glDisable(what: u32);
    pub fn glScissor(x: i32, y: i32, w: i32, h: i32);
}

pub fn log(s: &str) {
    if let Ok(t) = CString::new(s.replace('\0', " ")) {
        unsafe { __android_log_write(4, c"DeskBot".as_ptr(), t.as_ptr()) };
    }
}

/// monotonic, the clock of the frames
pub fn now() -> i64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    t.tv_sec as i64 * 1_000_000_000 + t.tv_nsec as i64
}

/// Several changes that the screen shows at once
pub struct Change(*mut ASurfaceTransaction);
impl Change {
    pub fn new() -> Change {
        Change(unsafe { ASurfaceTransaction_create() })
    }
    /// at this time, not before
    pub fn at(self, ns: i64) -> Change {
        unsafe { ASurfaceTransaction_setDesiredPresentTime(self.0, ns) };
        self
    }
    pub fn show(&self, s: &Plane, on: bool) {
        unsafe { ASurfaceTransaction_setVisibility(self.0, s.0, on as i8) };
    }
    /// off the screen for good
    pub fn gone(&self, s: &Plane) {
        unsafe { ASurfaceTransaction_reparent(self.0, s.0, std::ptr::null_mut()) };
    }
    pub fn z(&self, s: &Plane, z: i32) {
        unsafe { ASurfaceTransaction_setZOrder(self.0, s.0, z) };
    }
    pub fn place(&self, s: &Plane, x: i32, y: i32) {
        unsafe { ASurfaceTransaction_setPosition(self.0, s.0, x, y) };
    }
    /// only this much of it and of what hangs under it: left, top, right, bottom
    pub fn crop(&self, s: &Plane, r: [i32; 4]) {
        unsafe { ASurfaceTransaction_setCrop(self.0, s.0, &ARect { left: r[0], top: r[1], right: r[2].max(r[0] + 1), bottom: r[3].max(r[1] + 1) }) };
    }
    pub fn alpha(&self, s: &Plane, a: f32) {
        unsafe { ASurfaceTransaction_setBufferAlpha(self.0, s.0, a) };
    }
    pub fn sheet(&self, s: &Plane, b: &Sheet, opaque: bool) {
        unsafe {
            ASurfaceTransaction_setBuffer(self.0, s.0, b.0, -1);
            ASurfaceTransaction_setBufferTransparency(self.0, s.0, if opaque { 2 } else { 1 });
        }
    }
    /// this part of the sheet, there on the screen
    pub fn part(&self, s: &Plane, from: (i32, i32), size: (i32, i32), to: (i32, i32)) {
        let r = |p: (i32, i32)| ARect { left: p.0, top: p.1, right: p.0 + size.0, bottom: p.1 + size.1 };
        unsafe { ASurfaceTransaction_setGeometry(self.0, s.0, &r(from), &r(to), 0) };
    }
    pub fn go(self) {
        unsafe { ASurfaceTransaction_apply(self.0) };
    }
}
impl Drop for Change {
    fn drop(&mut self) {
        unsafe { ASurfaceTransaction_delete(self.0) };
    }
}

/// a layer of the screen
pub struct Plane(pub *mut ASurfaceControl);
unsafe impl Send for Plane {}
impl Plane {
    pub fn under(parent: &Plane, name: &CStr) -> Plane {
        Plane(unsafe { ASurfaceControl_create(parent.0, name.as_ptr()) })
    }
}
impl Drop for Plane {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // released alone it would stay on the screen as long as its parent does
            let c = Change::new();
            c.gone(self);
            c.go();
            unsafe { ASurfaceControl_release(self.0) };
        }
    }
}

/// a picture in graphics memory
pub struct Sheet(pub *mut AHardwareBuffer);
impl Drop for Sheet {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { AHardwareBuffer_release(self.0) };
        }
    }
}
