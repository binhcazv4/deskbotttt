//! DeskBot for Android: a head that looks in over the edge of the screen.
#[path = "../../../src/morph_engine.rs"]
#[allow(dead_code)]
pub mod morph_engine;
#[path = "../../../src/guard.rs"]
pub mod guard;

pub mod act;
pub mod book;
pub mod claude;
pub mod conf;
pub mod chat;
pub mod clips;
pub mod ears;
pub mod eye;
pub mod feast;
pub mod feel;
pub mod sigil;
pub mod scenes;
pub mod signs;
pub mod shows;
pub mod acts;
pub mod zoo;
pub mod island;
pub mod life;
pub mod mdns;
pub mod mind;
#[allow(dead_code)]
pub mod moon;
#[cfg(any(test, feature = "mock"))]
pub mod mock;
pub mod opus;
pub mod luck;
pub mod skins;
pub mod props;
pub mod drips;
pub mod four;
pub mod goo;
pub mod gum;
pub mod wet;
pub mod notes;
pub mod orders;
pub mod own;
pub mod pet;
pub mod phone;
pub mod place;
pub mod react;
pub mod roles;
pub mod scribe;
pub mod ssh;
#[allow(dead_code)]
pub mod sums;
pub mod tools;
/// (what people type, and when they mean; the same files as in the computer's island)
#[allow(dead_code)]
pub mod vi;
pub mod voice;
pub mod web;
#[allow(dead_code)]
pub mod when;
pub mod wits;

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
    use crate::{act, claude, conf, device, face, java, place, sys, tools, wits};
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
        let was = act::LIT.swap(on != 0, std::sync::atomic::Ordering::Relaxed);
        send(Cmd::Screen(on != 0));
        if on != 0 {
            claude::lit();
        }
        match (was, on != 0) {
            (true, false) => wits::shut(),
            (false, true) => {
                let _ = std::thread::Builder::new().name("wits".into()).spawn(wits::open);
            }
            _ => {}
        }
    }

    #[no_mangle]
    extern "system" fn Java_org_cheip_deskbot_Native_shrink(env: JNIEnv, _: JClass, from: JObject, to: JObject) -> jboolean {
        unsafe { sys::shrink(env.get_raw().cast(), from.as_raw().cast(), to.as_raw().cast()) }.into()
    }

    /// something happened on the phone (notes.rs)
    #[no_mangle]
    extern "system" fn Java_org_cheip_deskbot_Native_event(mut env: JNIEnv, _: JClass, s: JString) {
        let s = java::text(&mut env, &s);
        place::network(&s);
        let _ = std::thread::Builder::new().name("event".into()).spawn(move || crate::notes::event(&s));
    }

    /// {"id": .., "r": "yes", ..}: a touch on a card
    #[no_mangle]
    extern "system" fn Java_org_cheip_deskbot_Native_answer(mut env: JNIEnv, _: JClass, s: JString) {
        let s = java::text(&mut env, &s);
        let v: serde_json::Value = serde_json::from_str(&s).unwrap_or_default();
        match v["r"].as_str() {
            Some("stop") => {
                let _ = std::thread::Builder::new().name("stop".into()).spawn(move || tools::stop_at(v["place"].as_str().unwrap_or("")));
            }
            Some("again") => act::again(),
            _ => act::answered(&s),
        }
    }

    /// for tests and for android/pair, over adb: "way auto|gpu|off", "life 0..2 seed",
    /// "conf name [value]", "key" (the public one), "reach", "tool name {..}", "see base64 [question]", "event name", "write [text]", "stat"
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
            (Some("key"), _) => place::key().map_or_else(|e| e, |k| k.line("deskbot-ace6")),
            (Some("reach"), _) => {
                let all: Vec<_> = place::all().into_iter().filter(|p| p.known()).map(|p| std::thread::spawn(move || (p.id, p.reach().err().unwrap_or("ok".into())))).collect();
                all.into_iter().filter_map(|t| t.join().ok()).map(|(n, r)| format!("{n}: {r}")).collect::<Vec<_>>().join("\n")
            }
            (Some("tool"), Some(n)) => {
                // (as if the AI had asked: what needs a touch waits for one)
                let a = w.collect::<Vec<_>>().join(" ");
                let m = serde_json::json!({"id": 1, "method": "tools/call", "params": {"name": n, "arguments": serde_json::from_str::<serde_json::Value>(&a).unwrap_or_default()}});
                tools::handle(&m, |r| sys::log(&format!("tool: {}", r["result"]))).map_or("asked; the answer is in the log".into(), |r| r["result"].to_string())
            }
            // (a picture for the voice server's eyes, nothing is shown or said)
            (Some("see"), Some(j)) => {
                let (j, q) = (crate::ssh::unb64(j).unwrap_or_default(), w.collect::<Vec<_>>().join(" "));
                let _ = std::thread::Builder::new().name("see".into()).spawn(move || sys::log(&format!("see: {:?}", crate::eye::explain(&j, &q))));
                "asked; the answer is in the log".into()
            }
            // (a recording for its ears, 16 kHz, 16 bits: what is understood is in the log)
            (Some("ear"), Some(f)) => crate::device::trial(f),
            (Some("heard"), _) => crate::voice::heard(),
            // (as if it had happened: "event headphones", "event notice {..}")
            (Some("event"), Some(_)) => {
                let e = s.trim_start().strip_prefix("event").unwrap_or("").trim().to_string();
                let _ = std::thread::Builder::new().name("event".into()).spawn(move || crate::notes::event(&e));
                "ok".into()
            }
            (Some("write"), t) => {
                let t = t.map(|t| std::iter::once(t).chain(w).collect::<Vec<_>>().join(" "));
                let _ = std::thread::Builder::new().name("write".into()).spawn(move || t.map_or_else(crate::orders::write, |t| wits::typed(&t)));
                "ok".into()
            }
            (Some("stat"), _) => {
                let (tx, rx) = std::sync::mpsc::channel();
                send(Cmd::Stat(tx));
                rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap_or_else(|_| "no answer from the face".into())
            }
            _ => "way auto|gpu|off, life 0..2 [seed], conf name [value], key, reach, tool name {..}, see base64 [question], event name, write [text], heard, stat".into(),
        };
        env.new_string(out).map_or(std::ptr::null_mut(), |s| s.into_raw())
    }
}
