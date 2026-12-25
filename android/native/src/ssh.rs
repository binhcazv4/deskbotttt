//! A small SSH client: one connection, any number of commands in it.
//!
//! Only what today's OpenSSH servers speak: curve25519-sha256, ssh-ed25519,
//! aes128-gcm@openssh.com (the sums are ring's). The server's key is known
//! beforehand: there is no "trust it the first time". The phone's own key is
//! made on the phone and never leaves it.
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_128_GCM};
use ring::agreement::{agree_ephemeral, EphemeralPrivateKey, UnparsedPublicKey, X25519};
use ring::digest::{digest, SHA256};
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{self, Ed25519KeyPair, KeyPair};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const KEX: &str = "curve25519-sha256,curve25519-sha256@libssh.org";
const ED: &str = "ssh-ed25519";
const CIPHER: &str = "aes128-gcm@openssh.com";
/// a channel may be sent so much before we say "more"
const WINDOW: u32 = 512 << 10;
const PACKET: usize = 256 << 10;

type Res<T> = Result<T, String>;

// ---- writing and reading its pieces ----------------------------------------------

fn put(o: &mut Vec<u8>, s: &[u8]) {
    o.extend((s.len() as u32).to_be_bytes());
    o.extend(s);
}
/// a number, as SSH writes them: no zeros in front, never negative
fn put_num(o: &mut Vec<u8>, n: &[u8]) {
    let n = &n[n.iter().take_while(|b| **b == 0).count()..];
    let sign = n.first().is_some_and(|b| b & 0x80 != 0);
    o.extend((n.len() as u32 + sign as u32).to_be_bytes());
    if sign {
        o.push(0);
    }
    o.extend(n);
}

struct Msg<'a>(&'a [u8]);
impl<'a> Msg<'a> {
    fn take(&mut self, n: usize) -> Res<&'a [u8]> {
        if self.0.len() < n {
            return Err("ssh: gói tin hỏng".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn byte(&mut self) -> Res<u8> {
        Ok(self.take(1)?[0])
    }
    fn num(&mut self) -> Res<u32> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn str(&mut self) -> Res<&'a [u8]> {
        let n = self.num()? as usize;
        self.take(n)
    }
}

// ---- keys ------------------------------------------------------------------------

/// the phone's own key
pub struct Key(Ed25519KeyPair);
impl Key {
    pub fn seed() -> [u8; 32] {
        let mut s = [0u8; 32];
        SystemRandom::new().fill(&mut s).expect("no random numbers");
        s
    }
    pub fn new(seed: &[u8]) -> Res<Key> {
        Ed25519KeyPair::from_seed_unchecked(seed).map(Key).map_err(|_| "khoá hỏng".into())
    }
    fn blob(&self) -> Vec<u8> {
        blob(self.0.public_key().as_ref())
    }
    /// as it stands in authorized_keys
    pub fn line(&self, name: &str) -> String {
        format!("{ED} {} {name}", b64(&self.blob()))
    }
}
fn blob(public: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(51);
    put(&mut o, ED.as_bytes());
    put(&mut o, public);
    o
}
pub fn unb64(s: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.decode(s).ok().filter(|b| !b.is_empty())
}
pub fn b64(b: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(b)
}
/// a server's key from "ssh-ed25519 AAAA.." or only "AAAA.."
pub fn host_key(s: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let w = s.split_whitespace().find(|w| w.starts_with("AAAA"))?;
    let b = base64::engine::general_purpose::STANDARD.decode(w).ok()?;
    (b.len() == 51 && b.starts_with(&blob(&[0; 32])[..19])).then_some(b)
}

// ---- packets ---------------------------------------------------------------------

/// one direction: nothing yet, or its key and the number of the next packet
struct Side(Option<(LessSafeKey, [u8; 12])>);
impl Side {
    fn new(key: &[u8], iv: &[u8]) -> Side {
        Side(Some((LessSafeKey::new(UnboundKey::new(&AES_128_GCM, &key[..16]).unwrap()), iv[..12].try_into().unwrap())))
    }
    fn nonce(iv: &mut [u8; 12]) -> Nonce {
        let n = Nonce::assume_unique_for_key(*iv);
        let c = u64::from_be_bytes(iv[4..].try_into().unwrap()).wrapping_add(1);
        iv[4..].copy_from_slice(&c.to_be_bytes());
        n
    }
    fn seal(&mut self, body: &[u8]) -> Vec<u8> {
        // (in the open the length counts too, encrypted it does not)
        let (block, open) = if self.0.is_some() { (16, 0) } else { (8, 4) };
        let mut pad = block - (open + 1 + body.len()) % block;
        if pad < 4 {
            pad += block;
        }
        let n = 1 + body.len() + pad;
        let mut o = Vec::with_capacity(4 + n + 16);
        o.extend((n as u32).to_be_bytes());
        o.push(pad as u8);
        o.extend(body);
        let at = o.len();
        o.resize(at + pad, 0);
        let _ = SystemRandom::new().fill(&mut o[at..]);
        if let Some((k, iv)) = &mut self.0 {
            let (len, rest) = o.split_at_mut(4);
            let tag = k.seal_in_place_separate_tag(Side::nonce(iv), Aad::from(&*len), rest).expect("seal");
            o.extend(tag.as_ref());
        }
        o
    }
    fn read(&mut self, r: &mut impl Read) -> Res<Vec<u8>> {
        let mut len = [0u8; 4];
        r.read_exact(&mut len).map_err(|e| lost(&e))?;
        let n = u32::from_be_bytes(len) as usize;
        if !(5..=PACKET).contains(&n) {
            return Err("ssh: gói tin quá lớn".into());
        }
        let mut b = vec![0u8; n + if self.0.is_some() { 16 } else { 0 }];
        r.read_exact(&mut b).map_err(|e| lost(&e))?;
        if let Some((k, iv)) = &mut self.0 {
            k.open_in_place(Side::nonce(iv), Aad::from(&len), &mut b).map_err(|_| "ssh: gói tin bị sửa trên đường")?;
            b.truncate(n);
        }
        let pad = b[0] as usize;
        if pad + 1 > n {
            return Err("ssh: gói tin hỏng".into());
        }
        b.truncate(n - pad);
        b.remove(0);
        Ok(b)
    }
}
fn lost(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => "máy đó không trả lời".into(),
        _ => "mất kết nối".into(),
    }
}

// ---- the connection --------------------------------------------------------------

enum Ev {
    /// their number of the channel, how much they take, how much at once
    Open(u32, u32),
    Yes,
    No(String),
    Data(Vec<u8>),
    Exit(i32),
    End,
}

/// what the writing end of a channel must know
struct Room {
    left: Mutex<Option<u32>>,
    more: Condvar,
    /// the other side's number of the channel
    theirs: AtomicU32,
}

struct Inner {
    tcp: TcpStream,
    out: Mutex<Side>,
    chans: Mutex<HashMap<u32, (Sender<Ev>, Arc<Room>)>>,
    next: AtomicU32,
    dead: AtomicBool,
    pong: (Mutex<u32>, Condvar),
    /// when something last came from the other side
    last: Mutex<Instant>,
}

impl Inner {
    fn send(&self, body: &[u8]) -> Res<()> {
        let mut o = self.out.lock().unwrap();
        // (sealed and sent in one go: the packets are numbered)
        let p = o.seal(body);
        (&self.tcp).write_all(&p).map_err(|e| {
            self.die();
            lost(&e)
        })
    }
    fn die(&self) {
        self.dead.store(true, Ordering::Release);
        let _ = self.tcp.shutdown(Shutdown::Both);
        for (_, (_, room)) in self.chans.lock().unwrap().drain() {
            *room.left.lock().unwrap() = None;
            room.more.notify_all();
        }
        self.pong.1.notify_all();
    }

    fn listen(&self, mut side: Side, mut tcp: TcpStream) -> Res<()> {
        loop {
            let b = side.read(&mut tcp)?;
            *self.last.lock().unwrap() = Instant::now();
            let mut m = Msg(&b);
            let kind = m.byte()?;
            match kind {
                // bye; and new keys after many gigabytes: better a new connection
                1 | 20 => return Ok(()),
                80 => {
                    m.str()?;
                    if m.byte()? != 0 {
                        self.send(&[82])?;
                    }
                }
                81 | 82 => {
                    *self.pong.0.lock().unwrap() += 1;
                    self.pong.1.notify_all();
                }
                90 => {
                    // (nobody may open one to us)
                    m.str()?;
                    let mut o = vec![92];
                    o.extend(m.num()?.to_be_bytes());
                    o.extend(1u32.to_be_bytes());
                    put(&mut o, b"");
                    put(&mut o, b"");
                    self.send(&o)?;
                }
                91..=100 => {
                    let id = m.num()?;
                    let Some((tx, room)) = self.chans.lock().unwrap().get(&id).map(|(t, r)| (t.clone(), r.clone())) else { continue };
                    let tell = |e| {
                        let _ = tx.send(e);
                    };
                    match kind {
                        91 => {
                            let theirs = m.num()?;
                            room.theirs.store(theirs, Ordering::Relaxed);
                            *room.left.lock().unwrap() = Some(m.num()?);
                            tell(Ev::Open(theirs, m.num()?.clamp(256, 32 << 10)));
                        }
                        92 => {
                            m.num()?;
                            tell(Ev::No(String::from_utf8_lossy(m.str()?).into()));
                            self.chans.lock().unwrap().remove(&id);
                        }
                        93 => {
                            let n = m.num()?;
                            if let Some(l) = room.left.lock().unwrap().as_mut() {
                                *l = l.saturating_add(n);
                            }
                            room.more.notify_all();
                        }
                        94 => tell(Ev::Data(m.str()?.to_vec())),
                        95 => {
                            m.num()?;
                            tell(Ev::Data(m.str()?.to_vec()));
                        }
                        97 => {
                            tell(Ev::End);
                            self.chans.lock().unwrap().remove(&id);
                            *room.left.lock().unwrap() = None;
                            room.more.notify_all();
                        }
                        98 => {
                            let what = m.str()?;
                            let wants = m.byte()? != 0;
                            match what {
                                b"exit-status" => tell(Ev::Exit(m.num()? as i32)),
                                b"exit-signal" => tell(Ev::Exit(-1)),
                                _ => {}
                            }
                            // ("are you still there?": any answer will do)
                            if wants {
                                let mut o = vec![100];
                                o.extend(room.theirs.load(Ordering::Relaxed).to_be_bytes());
                                self.send(&o)?;
                            }
                        }
                        99 => tell(Ev::Yes),
                        100 => tell(Ev::No("không chạy được lệnh".into())),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
}

/// a connection (all clones are the same one); it stays until close()
#[derive(Clone)]
pub struct Ssh(Arc<Inner>);

impl Ssh {
    /// `host`: the server's key, as host_key() reads it
    pub fn open(mut tcp: TcpStream, user: &str, key: &Key, host: &[u8]) -> Res<Ssh> {
        let limit = Some(Duration::from_secs(8));
        let _ = tcp.set_nodelay(true);
        let _ = (tcp.set_read_timeout(limit), tcp.set_write_timeout(limit));
        let (mut out, mut inn, sid) = shake(&mut tcp, host)?;
        login(&mut tcp, &mut out, &mut inn, &sid, user, key)?;
        let _ = tcp.set_read_timeout(None);
        let mine = tcp.try_clone().map_err(|e| e.to_string())?;
        let i = Arc::new(Inner {
            tcp,
            out: Mutex::new(out),
            chans: Mutex::default(),
            next: AtomicU32::new(0),
            dead: AtomicBool::new(false),
            pong: Default::default(),
            last: Mutex::new(Instant::now()),
        });
        let l = i.clone();
        std::thread::Builder::new()
            .name("ssh".into())
            .stack_size(256 << 10)
            .spawn(move || {
                let _ = l.listen(inn, mine);
                l.die();
            })
            .map_err(|e| e.to_string())?;
        Ok(Ssh(i))
    }
    pub fn alive(&self) -> bool {
        !self.0.dead.load(Ordering::Acquire)
    }
    pub fn close(&self) {
        self.0.die();
    }
    /// how long nothing came
    pub fn quiet(&self) -> Duration {
        self.0.last.lock().unwrap().elapsed()
    }
    /// is it still there? (a phone that changed its network does not notice)
    pub fn ping(&self, limit: Duration) -> bool {
        let mut o = vec![80];
        put(&mut o, b"keepalive@openssh.com");
        o.push(1);
        let mut n = self.0.pong.0.lock().unwrap();
        let was = *n;
        if self.0.send(&o).is_err() {
            return false;
        }
        let end = Instant::now() + limit;
        while *n == was {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() || !self.alive() {
                self.close();
                return false;
            }
            n = self.0.pong.1.wait_timeout(n, left).unwrap().0;
        }
        true
    }

    /// starts a command: what it is given, what it says
    pub fn exec(&self, cmd: &str) -> Res<(Input, Output)> {
        let id = self.0.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = channel();
        let room = Arc::new(Room { left: Mutex::new(None), more: Condvar::new(), theirs: AtomicU32::new(0) });
        self.0.chans.lock().unwrap().insert(id, (tx, room.clone()));
        if !self.alive() {
            self.0.chans.lock().unwrap().clear();
            return Err("mất kết nối".into());
        }
        let limit = Duration::from_secs(8);
        let mut o = vec![90];
        put(&mut o, b"session");
        for n in [id, WINDOW, 32 << 10] {
            o.extend(n.to_be_bytes());
        }
        self.0.send(&o)?;
        let (theirs, most) = match rx.recv_timeout(limit) {
            Ok(Ev::Open(t, m)) => (t, m as usize),
            Ok(Ev::No(e)) => return Err(e),
            _ => return Err("máy đó không trả lời".into()),
        };
        let mut o = vec![98];
        o.extend(theirs.to_be_bytes());
        put(&mut o, b"exec");
        o.push(1);
        put(&mut o, cmd.as_bytes());
        // (from here on it is closed when nobody holds it any more)
        let output = Output { ssh: self.0.clone(), theirs, rx, got: 0, exit: None, over: false };
        self.0.send(&o)?;
        match output.rx.recv_timeout(limit) {
            Ok(Ev::Yes) => {}
            Ok(Ev::No(e)) => return Err(e),
            _ => return Err("máy đó không trả lời".into()),
        }
        Ok((Input { ssh: self.0.clone(), theirs, room, most, ended: false }, output))
    }
}

/// what a command is given
pub struct Input {
    ssh: Arc<Inner>,
    theirs: u32,
    room: Arc<Room>,
    most: usize,
    ended: bool,
}
impl Input {
    pub fn write(&mut self, mut b: &[u8]) -> Res<()> {
        while !b.is_empty() {
            let n = {
                let mut l = self.room.left.lock().unwrap();
                let end = Instant::now() + Duration::from_secs(20);
                loop {
                    match *l {
                        None => return Err("lệnh đã kết thúc".into()),
                        Some(0) if Instant::now() > end => return Err("máy đó không nhận thêm".into()),
                        Some(0) => l = self.room.more.wait_timeout(l, Duration::from_secs(1)).unwrap().0,
                        Some(left) => {
                            let n = b.len().min(left as usize).min(self.most - 64);
                            *l = Some(left - n as u32);
                            break n;
                        }
                    }
                }
            };
            let mut o = vec![94];
            o.extend(self.theirs.to_be_bytes());
            put(&mut o, &b[..n]);
            self.ssh.send(&o)?;
            b = &b[n..];
        }
        Ok(())
    }
    /// nothing more comes
    pub fn end(&mut self) {
        if !self.ended && self.room.left.lock().unwrap().is_some() {
            let mut o = vec![96];
            o.extend(self.theirs.to_be_bytes());
            let _ = self.ssh.send(&o);
        }
        self.ended = true;
    }
}
impl Drop for Input {
    fn drop(&mut self) {
        self.end();
    }
}

#[derive(Debug, PartialEq)]
pub enum Next {
    Data(Vec<u8>),
    Nothing,
    /// it ended with this (None: it was cut off)
    Over(Option<i32>),
}

/// what a command says
pub struct Output {
    ssh: Arc<Inner>,
    theirs: u32,
    rx: Receiver<Ev>,
    got: u32,
    exit: Option<i32>,
    over: bool,
}
impl Output {
    pub fn next(&mut self, limit: Duration) -> Next {
        let end = Instant::now() + limit;
        while !self.over {
            match self.rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(Ev::Data(b)) => {
                    self.got += b.len() as u32;
                    if self.got > WINDOW / 4 {
                        let mut o = vec![93];
                        o.extend(self.theirs.to_be_bytes());
                        o.extend(self.got.to_be_bytes());
                        let _ = self.ssh.send(&o);
                        self.got = 0;
                    }
                    return Next::Data(b);
                }
                Ok(Ev::Exit(c)) => self.exit = Some(c),
                Ok(Ev::End) => {
                    self.over = true;
                    self.close();
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => return Next::Nothing,
                Err(RecvTimeoutError::Disconnected) => self.over = true,
            }
        }
        Next::Over(self.exit)
    }
    /// All of it, and how it ended. At most `most` bytes are kept
    pub fn all(&mut self, limit: Duration, most: usize) -> Res<(Vec<u8>, i32)> {
        let end = Instant::now() + limit;
        let mut o = Vec::new();
        loop {
            match self.next(end.saturating_duration_since(Instant::now())) {
                Next::Data(b) if o.len() < most => o.extend(b),
                Next::Data(_) => {}
                Next::Nothing => return Err("máy đó không trả lời kịp".into()),
                Next::Over(Some(c)) => return Ok((o, c)),
                Next::Over(None) => return Err("mất kết nối giữa chừng".into()),
            }
        }
    }
    fn close(&self) {
        let mut o = vec![97];
        o.extend(self.theirs.to_be_bytes());
        let _ = self.ssh.send(&o);
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        if !self.over && !self.ssh.dead.load(Ordering::Acquire) {
            self.close();
        }
    }
}

// ---- the beginning ---------------------------------------------------------------

/// both sides, and the session's name
fn shake(tcp: &mut TcpStream, host: &[u8]) -> Res<(Side, Side, Vec<u8>)> {
    const ME: &str = "SSH-2.0-DeskBot";
    tcp.write_all(format!("{ME}\r\n").as_bytes()).map_err(|e| lost(&e))?;
    let you = loop {
        let mut l = Vec::new();
        let mut b = [0u8];
        while b[0] != b'\n' && l.len() < 512 {
            tcp.read_exact(&mut b).map_err(|e| lost(&e))?;
            l.push(b[0]);
        }
        while l.last().is_some_and(|c| *c == b'\n' || *c == b'\r') {
            l.pop();
        }
        if l.starts_with(b"SSH-2.0-") {
            break l;
        }
        if l.starts_with(b"SSH-") {
            return Err("ssh: máy đó dùng bản quá cũ".into());
        }
    };
    let (mut out, mut inn) = (Side(None), Side(None));
    let mut mine = vec![20];
    mine.extend(&Key::seed()[..16]);
    // (strict: nothing may be slipped in before the keys are there)
    let kex = format!("{KEX},kex-strict-c-v00@openssh.com");
    for l in [kex.as_str(), ED, CIPHER, CIPHER, "hmac-sha2-256", "hmac-sha2-256", "none", "none", "", ""] {
        put(&mut mine, l.as_bytes());
    }
    mine.extend([0; 5]);
    tcp.write_all(&out.seal(&mine)).map_err(|e| lost(&e))?;
    let theirs = inn.read(tcp)?;
    let mut m = Msg(&theirs);
    if m.byte()? != 20 {
        return Err("ssh: máy đó nói lạ".into());
    }
    m.take(16)?;
    let mut lists = Vec::new();
    for _ in 0..8 {
        lists.push(String::from_utf8_lossy(m.str()?).into_owned());
    }
    let has = |n: usize, w: &str| lists[n].split(',').any(|x| x == w);
    if !KEX.split(',').any(|k| has(0, k)) || !has(1, ED) || !has(2, CIPHER) || !has(3, CIPHER) {
        return Err("ssh: hai bên không có kiểu mã hoá chung".into());
    }
    if !has(0, "kex-strict-s-v00@openssh.com") {
        return Err("ssh: máy đó cần bản OpenSSH mới hơn".into());
    }

    let rng = SystemRandom::new();
    let secret = EphemeralPrivateKey::generate(&X25519, &rng).map_err(|_| "ssh: khoá")?;
    let public = secret.compute_public_key().map_err(|_| "ssh: khoá")?;
    let mut o = vec![30];
    put(&mut o, public.as_ref());
    tcp.write_all(&out.seal(&o)).map_err(|e| lost(&e))?;
    let r = inn.read(tcp)?;
    let mut m = Msg(&r);
    if m.byte()? != 31 {
        return Err("ssh: máy đó nói lạ".into());
    }
    let (ks, qs, sig) = (m.str()?, m.str()?, m.str()?);
    // is it the machine we know?
    if ks != host {
        return Err("KHÔNG đúng máy đã ghép (khoá của nó khác), t không nối".into());
    }
    let mut k = Vec::new();
    agree_ephemeral(secret, &UnparsedPublicKey::new(&X25519, qs), |s| put_num(&mut k, s)).map_err(|_| "ssh: khoá")?;
    let mut h = Vec::new();
    for s in [ME.as_bytes(), &you, &mine, &theirs, ks, public.as_ref(), qs] {
        put(&mut h, s);
    }
    h.extend(&k);
    let h = digest(&SHA256, &h).as_ref().to_vec();
    let mut m = Msg(sig);
    if m.str()? != ED.as_bytes() {
        return Err("ssh: chữ ký lạ".into());
    }
    signature::UnparsedPublicKey::new(&signature::ED25519, &host[19..]).verify(&h, m.str()?).map_err(|_| "ssh: chữ ký của máy đó sai")?;

    tcp.write_all(&out.seal(&[21])).map_err(|e| lost(&e))?;
    if inn.read(tcp)? != [21] {
        return Err("ssh: máy đó nói lạ".into());
    }
    let derive = |x: u8| digest(&SHA256, &[k.as_slice(), &h, &[x], &h].concat()).as_ref().to_vec();
    out = Side::new(&derive(b'C'), &derive(b'A'));
    inn = Side::new(&derive(b'D'), &derive(b'B'));
    Ok((out, inn, h))
}

fn login(tcp: &mut TcpStream, out: &mut Side, inn: &mut Side, sid: &[u8], user: &str, key: &Key) -> Res<()> {
    let mut o = vec![5];
    put(&mut o, b"ssh-userauth");
    tcp.write_all(&out.seal(&o)).map_err(|e| lost(&e))?;
    let next = |inn: &mut Side, tcp: &mut TcpStream| loop {
        let b = inn.read(tcp)?;
        match b.first() {
            Some(1) => return Err("máy đó ngắt kết nối".to_string()),
            // (a greeting, extensions, nothing)
            Some(2..=4 | 7 | 53) => {}
            _ => return Ok(b),
        }
    };
    if next(inn, tcp)?.first() != Some(&6) {
        return Err("ssh: máy đó nói lạ".into());
    }
    let mut o = vec![50];
    for s in [user.as_bytes(), b"ssh-connection", b"publickey"] {
        put(&mut o, s);
    }
    o.push(1);
    put(&mut o, ED.as_bytes());
    put(&mut o, &key.blob());
    let mut signed = Vec::new();
    put(&mut signed, sid);
    signed.extend(&o);
    let mut sig = Vec::new();
    put(&mut sig, ED.as_bytes());
    put(&mut sig, key.0.sign(&signed).as_ref());
    put(&mut o, &sig);
    tcp.write_all(&out.seal(&o)).map_err(|e| lost(&e))?;
    match next(inn, tcp)?.first() {
        Some(52) => Ok(()),
        _ => Err("máy đó chưa nhận khoá của điện thoại này".into()),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};

    /// the process, its files, its port, its key
    pub struct Server(pub Child, pub std::path::PathBuf, pub u16, pub Vec<u8>);
    impl Drop for Server {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
            let _ = std::fs::remove_dir_all(&self.1);
        }
    }

    /// a real sshd of our own, for this user and this key only
    pub fn server(name: &str, key: &Key, front: &str) -> Option<Server> {
        let sshd = ["/usr/bin/sshd", "/usr/sbin/sshd"].into_iter().find(|p| std::path::Path::new(p).exists())?;
        let dir = std::env::temp_dir().join(format!("deskbot-ssh-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let d = dir.to_str().unwrap();
        assert!(Command::new("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-f", &format!("{d}/host")]).status().unwrap().success());
        std::fs::write(dir.join("keys"), format!("{front}{}\n", key.line("test"))).unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        std::fs::write(dir.join("conf"), format!("ListenAddress 127.0.0.1:{port}\nHostKey {d}/host\nAuthorizedKeysFile {d}/keys\nPidFile none\nStrictModes no\nUsePAM no\nPasswordAuthentication no\nClientAliveInterval 1\nClientAliveCountMax 2\n")).unwrap();
        let c = Command::new(sshd).args(["-D", "-e", "-f", &format!("{d}/conf")]).stderr(Stdio::null()).spawn().unwrap();
        let host = host_key(&std::fs::read_to_string(dir.join("host.pub")).unwrap()).unwrap();
        let s = Server(c, dir, port, host);
        for _ in 0..200 {
            if TcpStream::connect(("127.0.0.1", port)).is_ok() {
                return Some(s);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("sshd did not start");
    }
    pub fn me() -> String {
        String::from_utf8(Command::new("id").arg("-un").output().unwrap().stdout).unwrap().trim().into()
    }
    fn dial(s: &Server) -> TcpStream {
        TcpStream::connect(("127.0.0.1", s.2)).unwrap()
    }
    const LONG: Duration = Duration::from_secs(20);

    #[test]
    fn with_a_real_server() {
        let key = Key::new(&Key::seed()).unwrap();
        let Some(s) = server("real", &key, "") else { return eprintln!("no sshd here") };
        let ssh = Ssh::open(dial(&s), &me(), &key, &s.3).unwrap();

        // what it says, on both of its outputs, and how it ended
        let (_, mut o) = ssh.exec("echo chào; echo lỗi >&2; exit 7").unwrap();
        let (text, code) = o.all(LONG, 1 << 20).unwrap();
        let text = String::from_utf8(text).unwrap();
        assert!(text.contains("chào") && text.contains("lỗi") && code == 7, "{text} {code}");

        // more than one window both ways, unchanged
        let big: Vec<u8> = (0..3_000_000u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
        let (mut i, mut o) = ssh.exec("cat").unwrap();
        let b = big.clone();
        let w = std::thread::spawn(move || {
            i.write(&b).unwrap();
        });
        let (back, code) = o.all(LONG, 1 << 24).unwrap();
        w.join().unwrap();
        assert!(code == 0 && back == big, "{} of {}", back.len(), big.len());

        // several at the same time, in one connection
        let all: Vec<_> = (0..6)
            .map(|n| {
                let ssh = ssh.clone();
                std::thread::spawn(move || {
                    let (_, mut o) = ssh.exec(&format!("sleep 0.{}; echo {n}", 6 - n)).unwrap();
                    assert_eq!(o.all(LONG, 100).unwrap(), (format!("{n}\n").into_bytes(), 0));
                })
            })
            .collect();
        for t in all {
            t.join().unwrap();
        }
        // one that is left alone while it runs does not harm the others
        drop(ssh.exec("sleep 5").unwrap());
        assert!(ssh.ping(LONG));
        let (_, mut o) = ssh.exec("sleep 9").unwrap();
        assert_eq!(o.next(Duration::from_millis(80)), Next::Nothing);
        // (the server asks each second whether we are there, twice, then hangs up)
        assert_eq!(o.next(Duration::from_millis(4500)), Next::Nothing);
        assert!(ssh.ping(LONG));
        ssh.close();
        assert_eq!(o.next(LONG), Next::Over(None));
        assert!(!ssh.alive() && !ssh.ping(LONG) && ssh.exec("true").is_err());
    }

    /// not the machine we know, not a key it knows
    #[test]
    fn strangers() {
        let key = Key::new(&Key::seed()).unwrap();
        let Some(s) = server("strange", &key, "restrict,command=\"echo only $SSH_ORIGINAL_COMMAND\" ") else { return };
        let other = blob(Key::new(&Key::seed()).unwrap().0.public_key().as_ref());
        let e = Ssh::open(dial(&s), &me(), &key, &other).err().unwrap();
        assert!(e.contains("KHÔNG đúng máy"), "{e}");
        let e = Ssh::open(dial(&s), &me(), &Key::new(&Key::seed()).unwrap(), &s.3).err().unwrap();
        assert!(e.contains("chưa nhận khoá"), "{e}");
        // the restricted key of the computer: only its agent runs
        let ssh = Ssh::open(dial(&s), &me(), &key, &s.3).unwrap();
        assert_eq!(ssh.exec("rm x").unwrap().1.all(LONG, 100).unwrap(), (b"only rm x\n".to_vec(), 0));
    }

    /// a server that talks nonsense, or nothing
    #[test]
    fn nonsense() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for (n, s) in l.incoming().flatten().enumerate() {
                let mut s = s;
                let _ = s.write_all([&b"HTTP/1.1 400\r\n\r\n"[..], b"SSH-2.0-x\r\n\xff\xff\xff\xff\0\0\0\0\0", b"SSH-1.5-x\r\n", b"SSH-2.0-x\r\n\0\0\0\x0c\xff\0\0\0\0\0\0\0\0\0\0\0"][n % 4]);
            }
        });
        let key = Key::new(&Key::seed()).unwrap();
        for _ in 0..4 {
            assert!(Ssh::open(TcpStream::connect(at).unwrap(), "x", &key, &blob(&[1; 32])).is_err());
        }
        for (n, want) in [(&[0u8, 0, 5][..], &[0u8, 0, 0, 1, 5][..]), (&[0x80], &[0, 0, 0, 2, 0, 0x80]), (&[0], &[0, 0, 0, 0])] {
            let mut o = Vec::new();
            put_num(&mut o, n);
            assert_eq!(o, want);
        }
        assert!(host_key("ssh-ed25519 AAAA x").is_none() && host_key("").is_none());
    }
}
