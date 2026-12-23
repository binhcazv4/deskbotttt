//! The few things only Java can do (class Native).
use crate::sys::*;
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use std::sync::OnceLock;

pub struct Java {
    vm: JavaVM,
    class: GlobalRef,
}
pub static JAVA: OnceLock<Java> = OnceLock::new();

/// Keep the class: threads made here could not find it by name
pub fn init(env: &mut JNIEnv, class: &JClass) {
    if let (Ok(vm), Ok(class)) = (env.get_java_vm(), env.new_global_ref(class)) {
        let _ = JAVA.set(Java { vm, class });
    }
}

/// run with this thread's Java environment
pub fn with<T>(f: impl FnOnce(&mut JNIEnv, &JClass) -> jni::errors::Result<T>) -> Option<T> {
    let j = JAVA.get()?;
    let mut env = j.vm.attach_current_thread_permanently().ok()?;
    let class: &JClass = j.class.as_obj().into();
    // objects made on the way are freed at once: this thread never returns to Java
    let r = env.with_local_frame(16, |env| f(env, class));
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    match r {
        Ok(v) => Some(v),
        Err(e) => {
            log(&format!("java: {e}"));
            None
        }
    }
}

/// A Java object with graphics memory behind it: given back at once, not when
/// the garbage collector comes along
pub struct Held(pub GlobalRef);
impl Drop for Held {
    fn drop(&mut self) {
        with(|env, _| env.call_method(&self.0, "release", "()V", &[])?.v());
    }
}

/// a layer that takes GPU frames: the layer, its window, what to give back later
pub fn canvas(root: &GlobalRef, w: i32, h: i32) -> Option<(Plane, *mut ANativeWindow, [Held; 2])> {
    with(|env, c| {
        let sc = env.call_static_method(c, "layer", "(Landroid/view/SurfaceControl;II)Landroid/view/SurfaceControl;", &[JValue::Object(root.as_obj()), w.into(), h.into()])?.l()?;
        let su = env.call_static_method(c, "canvas", "(Landroid/view/SurfaceControl;)Landroid/view/Surface;", &[JValue::Object(&sc)])?.l()?;
        let raw = env.get_raw().cast();
        let plane = Plane(unsafe { ASurfaceControl_fromJava(raw, sc.as_raw().cast()) });
        let win = unsafe { ANativeWindow_fromSurface(raw, su.as_raw().cast()) };
        Ok((plane, win, [Held(env.new_global_ref(su)?), Held(env.new_global_ref(sc)?)]))
    })
}

/// a sheet to draw on once: `draw` gets its window, then the picture is kept
pub fn sheet(w: i32, h: i32, draw: impl FnOnce(*mut ANativeWindow) -> bool) -> Option<Sheet> {
    let reader = with(|env, c| {
        let r = env.call_static_method(c, "reader", "(II)Landroid/media/ImageReader;", &[w.into(), h.into()])?.l()?;
        env.new_global_ref(r)
    })?;
    let win = with(|env, _| {
        let s = env.call_method(&reader, "getSurface", "()Landroid/view/Surface;", &[])?.l()?;
        Ok(unsafe { ANativeWindow_fromSurface(env.get_raw().cast(), s.as_raw().cast()) })
    })?;
    if !draw(win) {
        return None;
    }
    with(|env, c| {
        let b = env.call_static_method(c, "take", "(Landroid/media/ImageReader;)Landroid/hardware/HardwareBuffer;", &[JValue::Object(reader.as_obj())])?.l()?;
        if b.is_null() {
            return Ok(None);
        }
        let p = unsafe { AHardwareBuffer_fromHardwareBuffer(env.get_raw().cast(), b.as_raw().cast()) };
        unsafe { AHardwareBuffer_acquire(p) };
        env.call_method(&b, "close", "()V", &[])?;
        Ok(Some(Sheet(p)))
    })?
}

/// The window that is touched (left, top, right, bottom in pixels; empty: none);
/// everything else goes to the app under it. `black`: the body it shows, and its
/// corner (0: nothing); once that is on the screen, Native.inked() is called
pub fn pad(at: [i32; 4], black: [f32; 5]) {
    let a: Vec<JValue> = at.iter().map(|v| (*v).into()).chain(black.iter().map(|v| (*v).into())).collect();
    with(|env, c| env.call_static_method(c, "pad", "(IIIIFFFFF)V", &a)?.v());
}

pub fn text(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(|s| s.into()).unwrap_or_default()
}

pub fn keep(env: &mut JNIEnv, o: &JObject) -> Option<GlobalRef> {
    env.new_global_ref(o).ok()
}
