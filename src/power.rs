use super::*;
use std::fs;
const BRIGHT: &str = "/sys/class/backlight/panel/brightness";
const SAVED: &str = "/run/j2-deskbot-brightness";
pub struct Dim {
    idle: Instant,
    saved: Option<u32>,
}
impl Dim {
    pub fn new() -> Self {
        Self {
            idle: Instant::now(),
            saved: None,
        }
    }
    pub fn active(&mut self) {
        self.idle = Instant::now();
        if let Some(v) = self.saved.take() {
            if fs::write(BRIGHT, v.to_string()).is_ok() {
                let _ = fs::remove_file(SAVED);
            }
        }
    }
    pub fn check(&mut self, low: bool) {
        if self.saved.is_some() || self.idle.elapsed().as_secs() < (if low { 20 } else { 45 }) {
            return;
        }
        let v = fs::read_to_string(BRIGHT)
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);
        let target = if low { 24 } else { 45 };
        if v > target
            && fs::write(SAVED, v.to_string()).is_ok()
            && fs::write(BRIGHT, target.to_string()).is_ok()
        {
            self.saved = Some(v);
        }
    }
    pub fn dimmed(&self) -> bool {
        self.saved.is_some()
    }
}
impl Drop for Dim {
    fn drop(&mut self) {
        self.active();
    }
}

// Only start the local detector after explicit opt-in, while no backend is connected.
/// "Hey Muse" detector (wake_local.py); exits 0 on a match. any_power: also on battery (screen on)
pub fn detector(any_power: bool) -> Option<Child> {
    if !Path::new("wake-on-charge").is_file() { return None; }
    let mut cmd = Command::new("/usr/bin/python");
    if any_power { cmd.env("WAKE_ANY_POWER", "1"); }
    cmd.args(["-B", "wake_local.py"])
        .env_remove("LD_LIBRARY_PATH")
        .env("PYTHONPATH", "muse-sdk")
        .env("MUSE_WAKEWORD_LIBRARY", "/data/deskbot/libmuse_wakeword.so")
        .stdout(Stdio::null()).stderr(Stdio::null());
    unsafe {
        use std::os::unix::process::CommandExt;
        cmd.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM); Ok(()) });
    }
    cmd.spawn().ok()
}

pub fn wait_dark(face: &mut Face, rx: &Receiver<Ev>) -> (Option<End>, bool) {
    let mut detector = if Path::new("wake-on-charge").is_file() {
        let mut cmd = Command::new("/usr/bin/python");
        cmd.args(["-B", "wake_local.py"])
            .env_remove("LD_LIBRARY_PATH")
            .env("PYTHONPATH", "muse-sdk")
            .env("MUSE_WAKEWORD_LIBRARY", "/data/deskbot/libmuse_wakeword.so");
        unsafe {
            use std::os::unix::process::CommandExt;
            cmd.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        cmd.spawn().ok()
    } else {
        None
    };
    let ui = |state: &str| {
        let _ = Command::new("/usr/libexec/cheip/cheip-helper")
            .args(["ui", state])
            .status();
    };
    let (mut end, mut asleep, mut wake) = (None, false, false);
    while DARK.load(Ordering::Relaxed) && end.is_none() {
        if let Some(child) = detector.as_mut() {
            if let Ok(Some(status)) = child.try_wait() {
                detector = None;
                if status.success() && Path::new("wake-on-charge").exists() {
                    wake = true;
                    face.screen(false);
                    log("local keyword detected");
                    break;
                }
            }
        }
        if detector.is_none() && !asleep {
            ui("off");
            asleep = true;
        }
        match rx.recv_timeout(Duration::from_millis(400)) {
            Ok(Ev::Power) => face.screen(false),
            Ok(Ev::Home) => end = Some(End::Home),
            Ok(Ev::Exit) | Err(RecvTimeoutError::Disconnected) => end = Some(End::Exit),
            _ => {}
        }
        if TERM.load(Ordering::Relaxed) {
            end = Some(End::Exit)
        }
    }
    if let Some(mut p) = detector {
        stop_child(&mut p);
    }
    if asleep {
        ui("on");
    }
    (end, wake)
}
