//! A machine at home by its name ("computer.local"): one question to all of
//! this network (multicast DNS, RFC 6762 6.7), the answer comes to us alone.
//! The router gives them another address now and then; their names stay.
use std::net::{Ipv4Addr, UdpSocket};
use std::time::{Duration, Instant};

pub fn find(name: &str, limit: Duration) -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    let id = std::process::id() as u16 ^ s.local_addr().ok()?.port();
    let q = question(id, name)?;
    let end = Instant::now() + limit;
    let mut buf = [0u8; 1500];
    loop {
        // (nobody says that it was lost: again, a little later)
        s.send_to(&q, ("224.0.0.251", 5353)).ok()?;
        let again = Instant::now() + Duration::from_millis(350);
        loop {
            let left = again.min(end).saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            s.set_read_timeout(Some(left)).ok()?;
            if let Ok((n, _)) = s.recv_from(&mut buf) {
                if let Some(a) = answer(&buf[..n], id) {
                    return Some(a);
                }
            }
        }
        if Instant::now() >= end {
            return None;
        }
    }
}

fn question(id: u16, name: &str) -> Option<Vec<u8>> {
    let mut q = id.to_be_bytes().to_vec();
    q.extend([0, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
    for l in name.trim_end_matches('.').split('.') {
        if l.is_empty() || l.len() > 63 {
            return None;
        }
        q.push(l.len() as u8);
        q.extend(l.as_bytes());
    }
    // the end of the name; an IPv4 address; on the internet
    q.extend([0, 0, 1, 0, 1]);
    Some(q)
}

/// the first IPv4 address in it (what it is asked for is all it answers)
fn answer(b: &[u8], id: u16) -> Option<Ipv4Addr> {
    let two = |at: usize| Some(u16::from_be_bytes([*b.get(at)?, *b.get(at + 1)?]));
    if two(0)? != id || b.get(2)? & 0x80 == 0 {
        return None;
    }
    let name = |mut at: usize| loop {
        match *b.get(at)? {
            0 => break Some(at + 1),
            n if n >= 0xc0 => break Some(at + 2),
            n => at += 1 + n as usize,
        }
    };
    let mut at = 12;
    for _ in 0..two(4)? {
        at = name(at)? + 4;
    }
    for _ in 0..two(6)? {
        at = name(at)?;
        let (kind, len) = (two(at)?, two(at + 8)? as usize);
        let data = b.get(at + 10..at + 10 + len)?;
        if kind == 1 && len == 4 {
            return Some(Ipv4Addr::new(data[0], data[1], data[2], data[3]));
        }
        at += 10 + len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets() {
        let q = question(7, "pc.local").unwrap();
        assert_eq!(q, b"\0\x07\0\0\0\x01\0\0\0\0\0\0\x02pc\x05local\0\0\x01\0\x01");
        assert!(question(7, "a..b").is_none() && answer(&q, 7).is_none());
        // the question again, an address of the other kind, then ours (its name is a pointer)
        let mut a = b"\0\x07\x84\0\0\x01\0\x02\0\0\0\0\x02pc\x05local\0\0\x01\0\x01".to_vec();
        a.extend(b"\xc0\x0c\0\x1c\0\x01\0\0\0\x0a\0\x10\xfe\x80\0\0\0\0\0\0\0\0\0\0\0\0\0\x01");
        a.extend(b"\xc0\x0c\0\x01\0\x01\0\0\0\x0a\0\x04\x0a\0\0\x09");
        assert_eq!(answer(&a, 7), Some(Ipv4Addr::new(10, 0, 0, 9)));
        assert!(answer(&a, 8).is_none());
        // cut anywhere: no address, no panic
        for n in 0..a.len() {
            assert!(answer(&a[..n], 7).is_none());
        }
    }

    /// NAME=computer.local cargo test asks -- --ignored --nocapture
    #[test]
    #[ignore]
    fn asks() {
        let t = Instant::now();
        println!("{:?} after {:?}", find(&std::env::var("NAME").unwrap(), Duration::from_secs(2)), t.elapsed());
    }
}
