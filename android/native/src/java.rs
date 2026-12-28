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

/// a layer without a picture, for others to be under
pub fn spot(root: &GlobalRef) -> Option<(Plane, Held)> {
    with(|env, c| {
        let o = env.call_static_method(c, "layer", "(Landroid/view/SurfaceControl;II)Landroid/view/SurfaceControl;", &[JValue::Object(root.as_obj()), 0.into(), 0.into()])?.l()?;
        let p = Plane(unsafe { ASurfaceControl_fromJava(env.get_raw().cast(), o.as_raw().cast()) });
        Ok((p, Held(env.new_global_ref(o)?)))
    })
}

/// The words as a picture, white on nothing: as many as go on `lines` lines of
/// `room` pixels, letters of `size`. The picture, its size, how many of Java's
/// characters are on it
pub fn words(text: &str, room: i32, size: f32, lines: i32) -> Option<(Sheet, i32, i32, usize)> {
    with(|env, c| {
        let s = env.new_string(text)?;
        let got = env.new_int_array(3)?;
        let b = env.call_static_method(c, "words", "(Ljava/lang/String;IFI[I)Landroid/hardware/HardwareBuffer;", &[JValue::Object(&s), room.into(), size.into(), lines.into(), JValue::Object(&got)])?.l()?;
        if b.is_null() {
            return Ok(None);
        }
        let mut n = [0i32; 3];
        env.get_int_array_region(&got, 0, &mut n)?;
        Ok(Some((keep_buffer(env, &b)?, n[0], n[1], n[2].max(0) as usize)))
    })?
}

fn keep_buffer(env: &mut JNIEnv, b: &JObject) -> jni::errors::Result<Sheet> {
    let p = unsafe { AHardwareBuffer_fromHardwareBuffer(env.get_raw().cast(), b.as_raw().cast()) };
    unsafe { AHardwareBuffer_acquire(p) };
    env.call_method(b, "close", "()V", &[])?;
    Ok(Sheet(p))
}

/// a little shake under the finger
pub fn buzz() {
    with(|env, c| env.call_static_method(c, "buzz", "()V", &[])?.v());
}

/// others are quiet, and the screen stays on
pub fn focus(on: bool) {
    with(|env, c| env.call_static_method(c, "focus", "(Z)V", &[on.into()])?.v());
}

/// what the tools use (tools.rs)
pub struct Hands;
impl crate::tools::Hands for Hands {
    fn volume(&self, to: Option<i32>) -> Option<i32> {
        with(|env, c| env.call_static_method(c, "volume", "(I)I", &[to.unwrap_or(-1).into()])?.i()).filter(|v| *v >= 0)
    }
    fn battery(&self) -> Option<(i32, bool)> {
        // (the sign says whether it is charging)
        let v = with(|env, c| env.call_static_method(c, "battery", "()I", &[])?.i())?;
        Some((v.abs().min(100), v < 0))
    }
    fn act(&self, what: &serde_json::Value) -> Result<serde_json::Value, String> {
        let s = with(|env, c| {
            let w = env.new_string(what.to_string())?;
            let r: JString = env.call_static_method(c, "act", "(Ljava/lang/String;)Ljava/lang/String;", &[JValue::Object(&w)])?.l()?.into();
            Ok(text(env, &r))
        });
        let mut v: serde_json::Value = s.and_then(|s| serde_json::from_str(&s).ok()).ok_or("điện thoại không làm được")?;
        if v["ok"].as_bool() == Some(true) { Ok(v["r"].take()) } else { Err(v["r"].as_str().unwrap_or("không làm được").into()) }
    }
    fn face(&self, line: &str) {
        crate::face::send(crate::face::Cmd::Line(line.into()));
    }
}

/// where an answer sounds, and how loud it is there
pub fn way() -> String {
    with(|env, c| env.call_static_method(c, "way", "()I", &[])?.i()).unwrap_or(0).to_string()
}

/// the number of the microphone that is wanted; 0: the phone chooses. "": it is closed
pub fn mic(want: &str) -> i32 {
    with(|env, c| {
        let s = env.new_string(want)?;
        env.call_static_method(c, "mic", "(Ljava/lang/String;)I", &[JValue::Object(&s)])?.i()
    })
    .unwrap_or(0)
}

/// is the screen on and unlocked, now?
pub fn seen() -> bool {
    with(|env, c| env.call_static_method(c, "seen", "()Z", &[])?.z()).unwrap_or(false)
}

/// does an app have the whole screen (a game, a film)?
pub fn full() -> bool {
    with(|env, c| env.call_static_method(c, "full", "()Z", &[])?.z()).unwrap_or(false)
}

/// a question that waits for a touch, or what a command does
pub fn card(line: &str) {
    with(|env, c| {
        let s = env.new_string(line)?;
        env.call_static_method(c, "card", "(Ljava/lang/String;)V", &[JValue::Object(&s)])?.v()
    });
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
        Ok(Some(keep_buffer(env, &b)?))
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
