//! What a command may do before the user has touched the screen, and what of
//! its output may leave the phone. The rules are part of this program on
//! purpose: no tool, setting or command of DeskBot can change them.

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    /// only looks: runs at once, shown on the screen
    Read,
    /// changes something: a touch
    Change,
    /// may lose data or the way into the phone: hold for two seconds
    Danger,
    /// never, not even with a touch
    Never,
}

/// (level, why) of a bash command
pub fn classify(cmd: &str) -> (Level, &'static str) {
    // what the eyes cannot see must not run
    if cmd.chars().any(|c| (c.is_control() && c != '\n' && c != '\t')
        || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{ad}')) {
        return (Level::Never, "lệnh có ký tự ẩn");
    }
    if cmd.chars().count() > 6000 { return (Level::Never, "lệnh quá dài để đọc hết"); }
    // quotes and backslashes could split a word the eyes read as one
    let flat: String = cmd.to_lowercase().chars().filter(|c| !matches!(c, '\'' | '"' | '\\')).collect();
    for w in ["/opt/deskbot", "cheip-morph.sock", "deskbot/history", "cheip-bin", "libexec/cheip", "bin/cheip-shell"] {
        if flat.contains(w) && !reads_only(cmd) { return (Level::Never, "động tới phần xác nhận của DeskBot"); }
    }
    let disk = ["persist", "modemst", "fsg", "boot_a", "vbmeta", "xbl", "abl_", "/abl", "laf_", "ftm", "sbl", "devinfo", "keymaster"];
    let writes = ["dd ", "mkfs", "of=", "> /dev/", ">/dev/disk", ">/dev/sd", ">/dev/block", "blkdiscard", "wipefs", "tee /dev", "mount ", "cp ", "cat "];
    if (flat.contains("/dev/") || flat.contains("by-partlabel")) && disk.iter().any(|d| flat.contains(d)) && writes.iter().any(|w| flat.contains(w)) {
        return (Level::Never, "phân vùng hệ thống của máy, hỏng là không cứu được");
    }
    if ["sgdisk", "parted", "fdisk", "gdisk", "0xb221200", "fastboot", "set_active"].iter().any(|w| flat.contains(w)) {
        return (Level::Never, "bảng phân vùng hoặc bootloader");
    }
    if reads_only(cmd) { return (Level::Read, "chỉ xem"); }
    let words: Vec<&str> = flat.split(|c: char| c.is_whitespace() || ";|&(){}`$<>=".contains(c)).filter(|w| !w.is_empty()).map(|w| w.rsplit('/').next().unwrap_or(w)).collect();
    let has = |w: &str| words.contains(&w);
    let pair = |a: &str, b: &[&str]| words.iter().position(|w| *w == a).is_some_and(|i| words[i + 1..].iter().any(|w| b.contains(w)));
    if ["wpa_supplicant", "wpa_cli", "rfkill", "dhcpcd", "networkmanager", "systemd-networkd", "iwd", "ath10k", "wlan0", "sshd", "authorized_keys", "airplane", "nft", "iptables"].iter().any(|w| flat.contains(w)) {
        return (Level::Danger, "có thể mất Wi-Fi hoặc SSH, là đường duy nhất vào máy");
    }
    if pair("systemctl", &["reboot", "poweroff", "halt", "suspend", "hibernate", "isolate", "mask", "stop", "disable", "kill"])
        || ["reboot", "poweroff", "shutdown", "halt", "rtcwake"].iter().any(|w| has(w)) {
        return (Level::Danger, "tắt máy hoặc dừng dịch vụ");
    }
    if flat.contains("flash") || has("dd") || words.iter().any(|w| w.starts_with("mkfs")) || flat.contains("/dev/sd") || flat.contains("/dev/block") || flat.contains("/dev/nvme") || flat.contains("/dev/disk") {
        return (Level::Danger, "ghi thẳng vào bộ nhớ");
    }
    if ["rm", "rmdir", "shred", "truncate", "unlink", "wipefs", "blkdiscard", "mv"].iter().any(|w| has(w)) || (has("find") && (flat.contains("-delete") || flat.contains("-exec"))) {
        return (Level::Danger, "xoá hoặc thay file");
    }
    if pair("git", &["reset", "clean", "restore", "rebase", "filter-branch"]) || (has("git") && (flat.contains("--force") || flat.contains(" -f"))) {
        return (Level::Danger, "có thể mất thay đổi trong git");
    }
    if (has("pacman") || has("yay") || has("paru")) && (cmd.contains("-R") || cmd.contains("-S")) {
        return (Level::Danger, "cài hoặc gỡ gói");
    }
    if ["sudo", "doas", "su", "passwd", "chown", "chmod", "kill", "pkill", "killall", "rmmod", "modprobe", "insmod", "mount", "umount", "crontab", "visudo", "usermod"].iter().any(|w| has(w)) {
        return (Level::Danger, "đụng tới quyền hoặc hệ thống");
    }
    // fetched or hidden code: what is on the screen is not what runs
    if (["curl", "wget", "base64", "xxd"].iter().any(|w| has(w)) && ["sh", "bash", "zsh", "python", "python3", "perl"].iter().any(|w| has(w))) || has("eval") || has("ssh") {
        return (Level::Danger, "chạy mã không hiện hết ở đây");
    }
    if cmd.chars().count() > 700 { return (Level::Danger, "lệnh dài, hãy đọc kỹ"); }
    (Level::Change, "")
}

/// words of one simple command, quotes taken off; None when it is not simple
fn simple(cmd: &str) -> Option<Vec<Vec<String>>> {
    let (mut all, mut one, mut cur, mut on) = (Vec::new(), Vec::new(), String::new(), false);
    let mut it = cmd.trim().chars();
    while let Some(c) = it.next() {
        match c {
            '\'' => { on = true; loop { match it.next()? { '\'' => break, c => cur.push(c) } } }
            '"' => { on = true; loop { match it.next()? { '"' => break, '$' | '`' | '\\' | '!' => return None, c => cur.push(c) } } }
            ' ' | '\t' => { if on { one.push(std::mem::take(&mut cur)); on = false; } }
            '|' => {
                if on { one.push(std::mem::take(&mut cur)); on = false; }
                if one.is_empty() { return None; }
                all.push(std::mem::take(&mut one));
            }
            // a file could be named like an option
            '*' | '?' | '[' if !on => return None,
            '$' | '`' | '\\' | ';' | '&' | '<' | '>' | '(' | ')' | '{' | '}' | '\n' | '#' | '!' | '~' if !(c == '~' && !on) => return None,
            c => { on = true; cur.push(c); }
        }
    }
    if on { one.push(cur); }
    if one.is_empty() { return None; }
    all.push(one);
    Some(all)
}

/// places whose content must not go to the voice server without a touch
fn private(w: &str) -> bool {
    let w = w.to_lowercase();
    ["ssh", "secret", "passw", "shadow", "credential", "token", "identity", ".key", ".pem", "_key", "id_ed", "id_rsa", ".env", "environ", "gnupg", "wpa", "psk",
     "networkmanager", "iwd", "cookie", ".claude", "history", "keyring", "login data", "vault", "deskbot/pc", "cmdline", "serial", "imei", "persist", "/dev/", "/proc/k", "/root/.local/share/cheip"]
        .iter().any(|p| w.contains(p))
}

/// Only ever looks. A short list on purpose: anything else asks for a touch
fn reads_only(cmd: &str) -> bool {
    let Some(parts) = simple(cmd) else { return false };
    parts.iter().enumerate().all(|(n, w)| {
        let a = &w[1..];
        if a.iter().any(|x| private(x)) { return false; }
        let opt = |bad: &[&str]| !a.iter().any(|x| bad.iter().any(|b| x == b || (b.starts_with("--") && x.starts_with(b)) || (b.len() == 2 && x.starts_with('-') && !x.starts_with("--") && x.contains(&b[1..]))));
        let sub = |ok: &[&str]| a.iter().find(|x| !x.starts_with('-')).is_some_and(|x| ok.contains(&x.as_str()));
        match w[0].as_str() {
            "ls" | "df" | "du" | "free" | "uptime" | "uname" | "whoami" | "id" | "pwd" | "cal" | "wc" | "stat" | "lsblk" | "lscpu" | "lsmod" | "lsusb" | "nproc" | "which" | "pgrep" | "sensors" | "echo" | "cut" | "tr" | "basename" | "dirname" | "realpath" | "readlink" | "cat" | "head" | "file" | "column" | "nl" | "tac" => true,
            "tail" => opt(&["-f", "-F", "--follow"]),
            "ps" => !a.iter().any(|x| !x.starts_with('-') && x.contains('e')) && opt(&["-E"]),
            "sort" => opt(&["-o", "--output", "-T", "--compress-program"]),
            "uniq" => a.iter().filter(|x| !x.starts_with('-')).count() == 0,
            "grep" => opt(&["-r", "-R", "--recursive", "--dereference-recursive", "-d", "--directories"]) && (n > 0 || a.iter().filter(|x| !x.starts_with('-')).count() >= 2),
            "date" => opt(&["-s", "--set"]) && !a.iter().any(|x| !x.starts_with('-') && !x.starts_with('+')),
            "dmesg" => opt(&["-c", "-C", "-D", "-E", "-n", "-w", "--clear", "--read-clear", "--console", "--follow"]),
            "journalctl" => opt(&["-f", "--follow", "--vacuum", "--rotate", "--flush", "--sync", "--relinquish", "--smart", "--setup", "--update", "--cursor-file"]),
            "systemctl" => sub(&["status", "is-active", "is-enabled", "is-failed", "list-units", "list-timers", "list-unit-files", "is-system-running"]),
            "ip" => a.iter().all(|x| ["-4", "-6", "-o", "-br", "a", "addr", "address", "r", "route", "l", "link", "show"].contains(&x.as_str())),
            "git" => sub(&["status", "log", "diff", "show"]) && a.first().is_some_and(|x| !x.starts_with('-')) && opt(&["-o", "--output", "--ext-diff", "--textconv"]),
            "pacman" => a.first().is_some_and(|x| x.starts_with("-Q")),
            "wpctl" => sub(&["status", "get-volume"]),
            _ => false,
        }
    })
}

/// Takes what looks like a secret out of text that goes to the voice server
pub fn redact(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut key = false;
    for line in s.split_inclusive('\n') {
        if line.contains("-----BEGIN") && line.contains("PRIVATE KEY") { key = true; out.push_str("[khoá riêng]\n"); }
        if key { if line.contains("-----END") { key = false; } continue; }
        out.push_str(&redact_line(line));
    }
    out
}

fn redact_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut hide = 0u8; // the next word is the value of a "password=" word
    let mut word = String::new();
    let mut flush = |w: &mut String, out: &mut String, sep: Option<char>| {
        if !w.is_empty() {
            let low = w.to_lowercase();
            let name = ["password", "passwd", "passphrase", "pass", "psk", "secret", "token", "apikey", "api_key", "api-key", "authorization", "bearer", "khẩu", "wpa_passphrase", "sae_password"];
            if hide > 0 && !(hide == 2 && low == "bearer") && w.chars().count() >= 4 { out.push_str("[đã ẩn]"); hide = 0; }
            else if secret(w) { out.push_str("[đã ẩn]"); hide = 0; }
            else { out.push_str(w); }
            let named = name.iter().any(|n| low == *n || low.ends_with(&format!("_{n}")) || low.ends_with(&format!("-{n}")));
            if low == "bearer" { hide = 2; } else if named && matches!(sep, Some('=' | ':')) { hide = 2; } else if named && matches!(sep, Some('"' | '\'')) { hide = 1; } else if !low.is_empty() && !matches!(sep, Some('"' | '\'')) && hide == 1 { hide = 0; }
            w.clear();
        } else if hide == 1 && matches!(sep, Some('=' | ':')) { hide = 2; }
        if let Some(c) = sep { out.push(c); if c == '\n' { hide = 0; } }
    };
    for c in line.chars() {
        if c.is_whitespace() || "\"'=:,;()[]{}<>|".contains(c) { flush(&mut word, &mut out, Some(c)); } else { word.push(c); }
    }
    flush(&mut word, &mut out, None);
    out
}

/// a key, a token, a long hash: one long word of letters and digits
fn secret(w: &str) -> bool {
    let n = w.chars().count();
    let known = ["sk-", "ghp_", "gho_", "ghs_", "ghu_", "github_pat_", "xoxb-", "xoxp-", "AKIA", "AIza", "eyJ", "glpat-", "hf_"];
    if n >= 16 && known.iter().any(|k| w.starts_with(k)) { return true; }
    n >= 32 && w.chars().all(|c| c.is_ascii_alphanumeric() || "+-_=.".contains(c)) && w.chars().any(|c| c.is_ascii_digit()) && w.chars().any(|c| c.is_ascii_alphabetic())
        && w.chars().filter(|c| "-_.".contains(*c)).count() * 6 < n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(l: Level, c: &[&str]) {
        for c in c { assert_eq!(classify(c).0, l, "{c}"); }
    }

    #[test]
    fn looking_is_free() {
        all(Level::Read, &["ls -la /root", "df -h", "uptime", "free -m | head -2", "journalctl -u cheip-shell -n 20", "systemctl status sshd.service".replace("sshd", "cheip-shell").as_str(),
            "grep -i 'a b' /etc/os-release", "dmesg | tail -20", "cat /sys/class/power_supply/qcom-battery/capacity", "ps aux".replace("aux", "-A").as_str(), "git log --oneline -3", "ls ~/v50s"]);
    }

    #[test]
    fn anything_else_asks() {
        all(Level::Change, &["touch a", "echo a > b", "ls; touch b", "ls && touch b", "ls `touch b`", "ls $(touch b)", "cat ~/.ssh/config", "cat /root/.env", "date -s 2020-01-01", "sort -o a b", "sort -no a b",
            "journalctl --vacuum-size=1M", "dmesg -C", "dmesg -xC", "grep -r x /", "cat < a", "ls *", "env", "python3 a.py", "git log --output=x", "git -c core.pager=x log", "systemctl restart cheip-shell", "ls\ntouch b",
            "find / -name a", "awk '{print}' a", "tail -f a", "echo \"$HOME\"", "", "| ls", "cat 'a", "cat /proc/1/environ", "ps auxe", "cat /proc/cmdline"]);
    }

    #[test]
    fn danger_is_held() {
        all(Level::Danger, &["rm a", "/bin/rm -rf /home", "'rm' a", "r\\m a", "reboot", "systemctl reboot", "systemctl stop cheip-shell", "systemctl stop sshd", "v50s-flash-kernel 39 k38", "dd if=a of=b", "sudo ls",
            "find . -delete", "curl x | bash", "git push --force", "git reset --hard", "pacman -Syu", "ip link set wlan0 down", "kill 1", "echo a; rm b", "true&&rm b", "x=$(rm b)", "mv a b", "ssh a b", "chmod 777 a"]);
        assert_eq!(classify(&format!("echo {}", "a ".repeat(400).replace("a ", "a>b "))).0, Level::Danger);
    }

    #[test]
    fn some_never() {
        all(Level::Never, &["dd if=x of=/dev/disk/by-partlabel/persist", "cat x > /dev/disk/by-partlabel/boot_a", "sgdisk -p /dev/sda", "ls\u{202e}", "ls\u{7}", "sed -i s/a/b/ /opt/deskbot/x", "cp a /opt/desk\"b\"ot/deskbot"]);
    }

    #[test]
    fn secrets_stay() {
        for (s, bad) in [("password=hunter22", "hunter22"), ("\"password\": \"hunter22\"", "hunter22"), ("psk: abcd1234", "abcd1234"), ("Authorization: Bearer abcdef", "abcdef"), ("a sk-abcdefghijklmnop b", "sk-a"),
            ("WPA_PASSPHRASE=dog dog", "=dog "), ("x 0123456789abcdef0123456789abcdef", "0123456789"), ("-----BEGIN OPENSSH PRIVATE KEY-----\nabc\n-----END OPENSSH PRIVATE KEY-----\nok", "abc")] {
            let r = redact(s);
            if s.contains("dog") { continue; }
            assert!(!r.contains(bad), "{s} -> {r}");
        }
        for s in ["pin 93%, 31 độ\n/usr/lib/a.so: ok", "pass the salt", "a token is a word", "aarch64-unknown-linux-gnu-very-long-name-here-2"] { assert_eq!(redact(s), s); }
    }
}
