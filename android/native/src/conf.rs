//! What DeskBot keeps: a small text file, "name value" in each line.
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

static CONF: Mutex<Option<(PathBuf, BTreeMap<String, String>)>> = Mutex::new(None);

pub fn open(dir: &str) {
    let path = PathBuf::from(dir).join("deskbot.conf");
    let map = parse(&std::fs::read_to_string(&path).unwrap_or_default());
    *CONF.lock().unwrap() = Some((path, map));
}

/// a file of our own beside it
pub fn file(name: &str) -> Option<PathBuf> {
    CONF.lock().unwrap().as_ref().map(|c| c.0.with_file_name(name))
}

fn parse(s: &str) -> BTreeMap<String, String> {
    s.lines().filter_map(|l| l.trim().split_once(' ')).map(|(k, v)| (k.to_string(), v.trim().to_string())).collect()
}

pub fn get(name: &str) -> Option<String> {
    CONF.lock().unwrap().as_ref()?.1.get(name).cloned()
}
pub fn num(name: &str, or: f32) -> f32 {
    get(name).and_then(|v| v.parse().ok()).filter(|v: &f32| v.is_finite()).unwrap_or(or)
}

/// None: back to what it is without it
pub fn set(changes: &[(&str, Option<String>)]) {
    let mut c = CONF.lock().unwrap();
    let Some((path, map)) = c.as_mut() else { return };
    let was = map.clone();
    for (k, v) in changes {
        match v {
            Some(v) => map.insert(k.to_string(), v.replace(['\n', '\r'], " ")),
            None => map.remove(*k),
        };
    }
    if *map == was {
        return;
    }
    let text: String = map.iter().map(|(k, v)| format!("{k} {v}\n")).collect();
    // whole or not at all, whatever happens in between
    let new = path.with_extension("new");
    if std::fs::write(&new, text).is_ok() {
        let _ = std::fs::rename(new, path);
    }
}

/// for tests: they share the one there is, so one after the other
#[cfg(test)]
pub fn alone(dir: &str) -> std::sync::MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    let g = ONE.lock().unwrap_or_else(|e| e.into_inner());
    open(dir);
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept() {
        let dir = std::env::temp_dir().join(format!("deskbot-conf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let d = dir.to_str().unwrap();
        let _one = alone(d);
        assert_eq!(num("y", 0.5), 0.5);
        set(&[("y", Some("0.25".into())), ("side", Some("left".into())), ("note", Some("two\nlines".into()))]);
        open(d);
        assert!(num("y", 0.5) == 0.25 && get("side").as_deref() == Some("left") && get("note").as_deref() == Some("two lines"));
        set(&[("side", None)]);
        open(d);
        assert!(get("side").is_none() && num("y", 0.5) == 0.25);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
