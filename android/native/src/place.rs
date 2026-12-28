//! The user's machines: the computer (through its agent, pc/j2-pc-agent), the
//! V50S and the J2 (a root shell). Where they are, who they are and this
//! phone's key are in the settings, written there once by android/pair.
use crate::act::{self, Rules};
use crate::ssh::{host_key, Input, Key, Next, Output, Ssh};
use crate::{conf, own};
use serde_json::{json, Value};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct Place {
    pub id: &'static str,
    pub name: &'static str,
    pub rules: Rules,
    line: Mutex<Option<Ssh>>,
}
pub static PC: Place = Place { id: "pc", name: "Máy tính", rules: Rules::Computer, line: Mutex::new(None) };
pub static V50S: Place = Place { id: "v50s", name: "V50S · root", rules: Rules::V50s, line: Mutex::new(None) };
pub static J2: Place = Place { id: "j2", name: "J2 · root", rules: Rules::J2, line: Mutex::new(None) };

pub fn all() -> [&'static Place; 3] {
    [&PC, &V50S, &J2]
}
pub fn find(id: &str) -> Option<&'static Place> {
    all().into_iter().find(|p| p.id == id)
}

/// this phone's key, made when it is first needed
pub fn key() -> Result<Key, String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let path = conf::file("key").ok_or("chưa sẵn sàng")?;
    if let Ok(s) = std::fs::read(&path) {
        if s.len() == 32 {
            return Key::new(&s);
        }
    }
    let s = Key::seed();
    std::fs::OpenOptions::new().create(true).write(true).truncate(true).mode(0o600).open(path).and_then(|mut f| f.write_all(&s)).map_err(|e| e.to_string())?;
    Key::new(&s)
}

/// "host", "host:port", "name.local"
fn whose(a: &str) -> Option<SocketAddr> {
    let full = if a.contains(':') { a.to_string() } else { format!("{a}:22") };
    let (host, port) = full.rsplit_once(':')?;
    if host.ends_with(".local") {
        return crate::mdns::find(host, Duration::from_millis(1800)).map(|ip| (ip, port.parse().unwrap_or(22)).into());
    }
    full.to_socket_addrs().ok()?.find(|s| s.is_ipv4())
}

/// when another network came, or the last one went (Brain.java says it)
static CHANGED: Mutex<Option<Instant>> = Mutex::new(None);
/// one that went a moment ago comes back, mostly: so long it is waited for
const BACK: Duration = Duration::from_secs(20);
pub const DARK: &str = "điện thoại đang mất mạng";

/// "wifi", "mobile", "offline"
pub fn network(now: &str) {
    if ["wifi", "mobile", "offline"].contains(&now) {
        *CHANGED.lock().unwrap() = Some(Instant::now());
    }
}
/// is there a way out? (the kernel knows; nothing is sent. Any other trouble
/// is none of this one's: then it is tried)
#[cfg(not(test))]
fn out() -> bool {
    [("0.0.0.0:0", "1.1.1.1:53"), ("[::]:0", "[2606:4700:4700::1111]:53")].iter().any(|(a, b)| match std::net::UdpSocket::bind(a).and_then(|s| s.connect(b)) {
        Err(e) => !matches!(e.kind(), std::io::ErrorKind::NetworkUnreachable | std::io::ErrorKind::AddrNotAvailable),
        Ok(()) => true,
    })
}
#[cfg(test)]
pub static CUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(test)]
pub fn long_ago() {
    *CHANGED.lock().unwrap() = None;
}
#[cfg(test)]
fn out() -> bool {
    !CUT.load(std::sync::atomic::Ordering::Relaxed)
}
/// For how long the network is the same already. (In a lift, or from one Wi-Fi
/// to the next, there is none for a moment: no reason to give up before `most`)
pub fn steady(most: Duration) -> Result<Duration, String> {
    loop {
        let t = CHANGED.lock().unwrap().map_or(Duration::MAX, |t| t.elapsed());
        if out() {
            return Ok(t);
        }
        if t > most {
            return Err(format!("{DARK} nên chưa với tới máy nào được"));
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

/// The addresses that answer, the quickest first. (At home that is the one at
/// home; elsewhere it is Tailscale's. All are tried, each a little after the
/// one before it.)
fn dial(at: &str) -> impl Iterator<Item = (TcpStream, String)> {
    let (tx, rx) = channel();
    let mut n = 0;
    for (k, a) in at.split_whitespace().enumerate() {
        let (tx, a) = (tx.clone(), a.to_string());
        n += std::thread::Builder::new()
            .name("dial".into())
            .stack_size(128 << 10)
            .spawn(move || {
                std::thread::sleep(Duration::from_millis(250 * k as u64));
                let t = whose(&a).and_then(|s| TcpStream::connect_timeout(&s, Duration::from_secs(4)).ok());
                let _ = tx.send(t.map(|t| (t, a)));
            })
            .is_ok() as usize;
    }
    (0..n).filter_map(move |_| rx.recv_timeout(Duration::from_secs(6)).ok().flatten())
}

impl Place {
    fn get(&self, k: &str) -> Option<String> {
        conf::get(&format!("{}.{k}", self.id)).filter(|v| !v.is_empty())
    }
    /// was it paired?
    pub fn known(&self) -> bool {
        self.get("at").is_some() && self.get("host").is_some()
    }
    pub fn mac(&self) -> Option<String> {
        self.get("mac")
    }

    /// The connection there is, or a new one. It is looked at before a command
    /// goes out and never after: one that may have started is not sent twice
    fn line(&self) -> Result<Ssh, String> {
        let same = steady(BACK)?;
        let mut l = self.line.lock().unwrap();
        if let Some(s) = l.as_ref().filter(|s| s.alive()) {
            // (heard a moment ago, and over this same network)
            if s.quiet() < same.min(Duration::from_secs(15)) || s.ping(Duration::from_millis(1500)) {
                return Ok(s.clone());
            }
        }
        *l = None;
        let short = self.name.split(' ').next().unwrap_or(self.name);
        let (Some(mut at), Some(host)) = (self.get("at"), self.get("host").and_then(|h| host_key(&h))) else {
            return Err(format!("{} chưa được ghép với điện thoại này", if self.id == "pc" { self.name } else { short }));
        };
        // the one that worked last time first
        if let Some(good) = self.get("good").filter(|g| at.split_whitespace().any(|a| a == g)) {
            at = [vec![good.as_str()], at.split_whitespace().filter(|a| *a != good).collect()].concat().join(" ");
        }
        let away = || if self.id == "pc" { "máy tính không kết nối được (đang tắt, hoặc đang ở ngoài mà chưa bật Tailscale)".to_string() } else { format!("{short} không kết nối được (đang tắt, ngủ, hoặc không ở nhà)") };
        let (key, user) = (key()?, self.get("user").unwrap_or("root".into()));
        let mut why = None;
        for (tcp, good) in dial(&at) {
            match Ssh::open(tcp, &user, &key, &host) {
                Ok(s) => {
                    conf::set(&[(&format!("{}.good", self.id), Some(good))]);
                    *l = Some(s.clone());
                    return Ok(s);
                }
                // (its old address may be another machine's now: the next one)
                Err(e) => why = Some(format!("{}: {e}", self.name)),
            }
        }
        Err(match why {
            Some(e) if e.contains("KHÔNG đúng máy") => format!("{}; ở địa chỉ đã lưu giờ là một máy khác", away()),
            Some(e) => e,
            None => away(),
        })
    }

    /// can it be reached now? (why not)
    pub fn reach(&self) -> Result<(), String> {
        self.line().map(drop)
    }
    pub fn exec(&self, cmd: &str) -> Result<(Input, Output), String> {
        self.line()?.exec(cmd)
    }

    /// a verb of the computer's agent, `input` on its stdin: bytes, exit code
    pub fn raw(&self, verb: &str, input: &[u8], limit: u64) -> Result<(Vec<u8>, i32), String> {
        let (mut i, mut o) = self.exec(verb)?;
        i.write(input)?;
        i.end();
        o.all(Duration::from_secs(limit), 4 << 20)
    }
    pub fn verb(&self, verb: &str, input: &str) -> Result<(String, i32), String> {
        let (o, c) = self.raw(verb, input.as_bytes(), 110)?;
        Ok((String::from_utf8_lossy(&o).trim().to_string(), c))
    }
    /// its answer; what it says when it fails is the error
    pub fn say(&self, verb: &str) -> Result<String, String> {
        let (o, c) = self.verb(verb, "")?;
        if c == 0 { Ok(o) } else { Err(o) }
    }

    /// The computer only: one of our own commands, what it wrote and how it
    /// ended; no card, no journal
    pub fn quietly(&self, cmd: &str) -> Result<(String, Option<i32>), String> {
        self.agent(cmd)
    }

    /// already allowed: runs it there
    pub fn run(&self, cmd: &str) -> Result<Value, String> {
        act::card(self.name, cmd, if out() { "" } else { "Điện thoại vừa mất mạng, chờ có lại…" }, "run");
        let r = if self.id == "pc" { self.agent(cmd) } else { self.root(cmd) };
        match r {
            Ok((out, code)) => Ok(act::finish(self.name, cmd, out, code)),
            Err(e) => {
                act::card(self.name, cmd, &e, "fail");
                act::note(self.name, cmd, &e, None, None);
                Err(e)
            }
        }
    }

    fn agent(&self, cmd: &str) -> Result<(String, Option<i32>), String> {
        // "output [exit 0]"
        let split = |o: String| {
            let code = o.rsplit("[exit ").next().and_then(|c| c.trim_end().trim_end_matches(']').parse().ok());
            (o.rsplit_once("[exit ").map_or(o.as_str(), |x| x.0).trim_end().to_string(), code)
        };
        let (o, c) = self.verb("sh", cmd)?;
        if c != 3 || !o.contains("NEED_SUDO_PASSWORD") {
            return Ok(split(o));
        }
        for _ in 0..2 {
            let pw = act::password(cmd).ok_or("lệnh cần sudo nhưng không có mật khẩu (người dùng huỷ hoặc không nhập)")?;
            act::card(self.name, cmd, "", "run");
            let (o, c) = self.verb("sh-pass", &format!("{pw}\n{cmd}"))?;
            // a wrong password: ask once more
            if c == 3 || o.contains("incorrect password") || o.contains("Sorry, try again") {
                continue;
            }
            return Ok(split(o));
        }
        Err("mật khẩu sudo sai".into())
    }

    /// a root shell on one of the phones; the command goes there as it is
    fn root(&self, cmd: &str) -> Result<(String, Option<i32>), String> {
        let secs = own::num("command_seconds");
        let ssh = self.line()?;
        // (for any shell root may have: no quotes inside)
        let (mut i, mut o) = ssh.exec(&format!("env {MARK} timeout -k 3 {secs} bash -c 'c=$(cat); exec bash -c \"$c\" 2>&1 </dev/null'"))?;
        i.write(cmd.as_bytes())?;
        i.end();
        let (mut out, mut drawn) = (Vec::new(), Instant::now());
        let end = Instant::now() + Duration::from_secs(secs + 8);
        let code = loop {
            match o.next(Duration::from_millis(500)) {
                // (one that floods: its first and its last part are enough)
                Next::Data(b) => {
                    out.extend(b);
                    if out.len() > 400_000 {
                        out.drain(100_000..out.len() - 100_000);
                    }
                }
                Next::Over(Some(c)) => break Some(c),
                Next::Over(None) => return Err("mất kết nối giữa chừng, không biết lệnh đã xong chưa".into()),
                Next::Nothing if Instant::now() > end => break None,
                // still there?
                Next::Nothing if ssh.quiet() > Duration::from_secs(12) && !ssh.ping(Duration::from_secs(6)) => {}
                Next::Nothing => {}
            }
            if drawn.elapsed() > Duration::from_millis(400) && !out.is_empty() {
                drawn = Instant::now();
                act::card(self.name, cmd, &String::from_utf8_lossy(&out), "run");
            }
        };
        let mut out = String::from_utf8_lossy(&out).trim_end().to_string();
        if matches!(code, None | Some(124 | 137)) {
            out += "\n[quá thời gian, đã dừng]";
        }
        Ok((out, code))
    }

    /// what this phone started there and still runs
    pub fn stop(&self) -> Result<String, String> {
        if self.id == "pc" {
            return self.say("stop");
        }
        self.say(&format!("bash -c 'n=0; for p in /proc/[0-9]*; do grep -qsz \"^{MARK}\" \"$p/environ\" && kill \"${{p#/proc/}}\" 2>/dev/null && n=$((n+1)); done; echo \"stopped $n\"'"))
    }
    /// is there a connection now?
    pub fn open(&self) -> bool {
        self.line.try_lock().is_ok_and(|l| l.as_ref().is_some_and(|s| s.alive()))
    }
    /// is what is there still alive? (after a while in the pocket)
    pub fn look(&self) {
        let s = self.line.lock().unwrap().clone();
        if let Some(s) = s.filter(|s| s.alive()) {
            s.ping(Duration::from_secs(4));
        }
    }
    pub fn hang_up(&self) {
        if let Some(s) = self.line.lock().unwrap().take() {
            s.close();
        }
    }
}
/// Is this the network at home: one of the machines answers at its address
/// there, and is the one it should be
pub fn at_home() -> bool {
    let near = |a: &&str| {
        let ip = a.split(':').next().unwrap_or("");
        ip.ends_with(".local") || ip.parse::<std::net::Ipv4Addr>().is_ok_and(|i| i.is_private())
    };
    let Ok(key) = key() else { return false };
    all().into_iter().filter(|p| p.known()).any(|p| {
        let (Some(at), Some(host)) = (p.get("at"), p.get("host").and_then(|h| host_key(&h))) else { return false };
        let at = at.split_whitespace().filter(near).collect::<Vec<_>>().join(" ");
        let user = p.get("user").unwrap_or("root".into());
        dial(&at).any(|(tcp, _)| Ssh::open(tcp, &user, &key, &host).map(|s| s.close()).is_ok())
    })
}
/// how a command of ours is known
const MARK: &str = "DESKBOT_FROM_PHONE=1";

/// wakes the computer with the packet its network card waits for
pub fn wake() -> Result<Value, String> {
    let mac = PC.mac().ok_or("chưa biết địa chỉ MAC của máy tính")?;
    let b: Vec<u8> = mac.split(':').filter_map(|h| u8::from_str_radix(h, 16).ok()).collect();
    if b.len() != 6 {
        return Err("địa chỉ MAC hỏng".into());
    }
    let mut p = vec![0xffu8; 6];
    for _ in 0..16 {
        p.extend_from_slice(&b);
    }
    let s = std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.set_broadcast(true).map(|_| s)).map_err(|e| e.to_string())?;
    let to = conf::get("pc.broadcast").unwrap_or("255.255.255.255".into());
    for _ in 0..3 {
        for port in [9, 7] {
            let _ = s.send_to(&p, (to.as_str(), port));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(json!({"sent": true, "note": "máy tính cần khoảng 20-60 giây để khởi động; chỉ được khi điện thoại ở cùng mạng nhà"}))
}
