//! DeskBot for Android: a head that looks in over the edge of the screen.
#[path = "../../../src/morph_engine.rs"]
#[allow(dead_code)]
pub mod morph_engine;
#[path = "../../../src/guard.rs"]
pub mod guard;

pub mod act;
pub mod book;
pub mod conf;
pub mod feel;
pub mod island;
pub mod life;
#[cfg(any(test, feature = "mock"))]
pub mod mock;
pub mod opus;
pub mod own;
pub mod place;
pub mod react;
pub mod ssh;
pub mod tools;
pub mod voice;

#[cfg(any(target_os = "android", looked_at))]
mod audio;
#[cfg(any(target_os = "android", looked_at))]
mod device;
#[cfg(any(target_os = "android", looked_at))]
mod face;
#[cfg(any(target_os = "android", looked_at))]
mod gpu;
#[cfg(any(target_os = "android", looked_at))]
mod java;
#[cfg(any(target_os = "android", looked_at))]
mod sys;

/// class org.cheip.deskbot.Native
#[cfg(any(target_os = "android", looked_at))]
mod native {
    use crate::face::{send, Cmd, Way};
    use crate::island::Place;
    use crate::{conf, device, face, java, sys};
    use jni::objects::{JClass, JObject, JString};
    use jni::sys::{jboolean, jfloat, jint, jstring};
    use jni::JNIEnv;

    #[no_mangle]
    extern "system" fn Java_org_cheip_deskbot_Native_start(mut env: JNIEnv, class: JClass, dir: JString) {
        java::init(&mut env, &class);
        std::panic::set_hook(Box::new(|i| sys::log(&format!("panic: {i}"))));
        conf::open(&java::text(&mut env, &dir));
        face::start();
        device::start();
    }

    /// the screen: its size and that of the bars (pixels), pixels per dp
    #[no_mangle]
    extern "system" fn Java_org_cheip_deskbot_Native_attach(mut env: JNIEnv, _: JClass, root: JObject, w: jint, h: jint, top: jint, bottom: jint, px: jfloat) {
        let plane = sys::Plane(unsafe { sys::ASurfaceControl_fromJava(env.get_raw().cast(), root.as_raw().cast()) });
        if let Some(java) = java::keep(&mut env, &root) {
            let dp = |v: jint| v as f32 / px;
            send(Cmd::Attach(plane, java, Place { w: dp(w), h: dp(h), top: dp(top), bottom: dp(h - bottom), px, ..Default::default() }));
        }
    }

    #[no_mangle]
    extern "system" fn Java_org_cheip_deskbot_Native_detach(_: JNIEnv, _: JClass) {
        send(Cmd::Detach);
    }

    #[no_mangle]
    extern "system" fn Java_org_cheip_deskbot_Native_line(mut env: JNIEnv, _: JClass, s: JString) {
        send(Cmd::Line(java::text(&mut env, &s)));
    }

    #[no_mangle]
    extern "system" fn Java_org_cheip_deskbot_Native_touch(_: JNIEnv, _: JClass, what: jint, x: jfloat, y: jfloat) {
        send(Cmd::Touch(what, x, y));
    }

    #[no_mangle]
    extern "system" fn Java_org_cheip_deskbot_Native_inked(_: JNIEnv, _: JClass) {
        send(Cmd::Inked);
    }

    #[no_mangle]
    extern "system" fn Java_org_cheip_deskbot_Native_screen(_: JNIEnv, _: JClass, on: jboolean) {
        send(Cmd::Screen(on != 0));
    }

    /// for tests over adb: "way auto|gpu|off", "life 0..2 seed", "conf name [value]", "stat"
    #[no_mangle]
    extern "system" fn Java_org_cheip_deskbot_Native_test(mut env: JNIEnv, _: JClass, s: JString) -> jstring {
        let s = java::text(&mut env, &s);
        let mut w = s.split_whitespace();
        let out = match (w.next(), w.next()) {
            (Some("way"), Some(k)) => {
                send(Cmd::Way(match k {
                    "gpu" => Way::Gpu,
                    "off" => Way::Off,
                    _ => Way::Auto,
                }));
                "ok".to_string()
            }
            (Some("life"), Some(k)) => {
                send(Cmd::Life(k.parse().unwrap_or(1), w.next().and_then(|v| v.parse().ok()).unwrap_or(7)));
                "ok".into()
            }
            (Some("conf"), Some(k)) => {
                let v = w.collect::<Vec<_>>().join(" ");
                conf::set(&[(k, (!v.is_empty()).then_some(v))]);
                send(Cmd::Conf);
                "ok".into()
            }
            (Some("stat"), _) => {
                let (tx, rx) = std::sync::mpsc::channel();
                send(Cmd::Stat(tx));
                rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap_or_else(|_| "no answer from the face".into())
            }
            _ => "way auto|gpu|off, life 0..2 [seed], conf name [value], stat".into(),
        };
        env.new_string(out).map_or(std::ptr::null_mut(), |s| s.into_raw())
    }
}
