//! What the face does with what the AI says. The server sends one of 21
//! feelings with an answer, and each sentence as it is said: the sentence's own
//! words decide first, then the answer's feeling, never twice the same in a row.
use crate::feel;
use std::collections::VecDeque;

/// the server's 21 names, and the faces that go with each
const POOLS: [(&str, &[&str]); 21] = [
    ("neutral", &["neutral", "attentive", "observing", "agreeing", "listening", "zen"]),
    ("happy", &["happy", "smiling", "cheerful", "beaming", "content", "playful", "spring"]),
    ("laughing", &["laughing", "giggling", "rofl"]),
    ("funny", &["funny", "giggling", "teasing", "playful", "scheming", "hungry"]),
    ("sad", &["sad", "disappointed", "gloomy", "lonely", "pouting", "sulky"]),
    ("angry", &["angry", "grumpy", "annoyed", "glaring", "furious", "raging"]),
    ("crying", &["crying", "sobbing", "teary", "tears", "heartbroken"]),
    ("loving", &["loving", "adoring", "heartbeat", "cuddly", "puppy"]),
    ("embarrassed", &["embarrassed", "blushing", "shy", "innocent"]),
    ("surprised", &["surprised", "startled", "amazed", "thrilled"]),
    ("shocked", &["shocked", "mindblown", "speechless", "terrified", "electric"]),
    ("thinking", &["thinking", "wondering", "curious", "calculating", "daydream"]),
    ("winking", &["winking", "teasing", "mischievous", "sly"]),
    ("cool", &["cool", "smug", "confident", "robot", "whatever"]),
    ("relaxed", &["relaxed", "zen", "content", "relieved", "daydream"]),
    ("delicious", &["delicious", "hungry", "moved", "content"]),
    ("kissy", &["kissy", "flirty", "adoring"]),
    ("confident", &["confident", "determined", "proud", "smug", "inspired"]),
    ("sleepy", &["sleepy", "dozing", "yawning", "night", "exhausted"]),
    ("silly", &["silly", "tipsy", "funny", "eyeroll", "glitching"]),
    ("confused", &["confused", "puzzled", "skeptical", "dizzy", "suspicious"]),
];

/// Words of a sentence (whole words, small letters) and the faces they bring;
/// the first that is found counts, so what is said about a feeling ("đừng
/// buồn") stands before the feeling itself
const CUES: [(&[&str], &[&str]); 41] = [
    (&["đừng buồn", "đừng khóc", "đừng lo", "không sao", "yên tâm", "cố lên", "sẽ ổn", "mọi chuyện sẽ", "don't worry"], &["encouraging", "hopeful", "pitying"]),
    (&["haha", "hahaha", "hihi", "hehe", "kkk", "hí hí", "buồn cười", "cười xỉu", "cười đau bụng", "lol"], &["laughing", "giggling", "rofl"]),
    (&["xin lỗi", "sorry", "thứ lỗi", "lỗi của t", "lỗi của tôi", "lỗi của mình", "thông cảm"], &["sorry", "pleading", "sad"]),
    (&["cảm ơn", "cám ơn", "thank", "thanks", "biết ơn"], &["thankful", "grateful", "moved"]),
    (&["chúc mừng", "hoan hô", "congratulations", "sinh nhật", "năm mới", "giáng sinh", "quẩy"], &["celebrating", "overjoyed", "dancing", "starstruck"]),
    (&["tạm biệt", "hẹn gặp", "gặp lại sau", "bye", "goodbye"], &["farewell", "greeting"]),
    (&["ngủ ngon", "đi ngủ", "buồn ngủ", "good night", "khuya rồi"], &["night", "sleepy", "yawning", "dozing"]),
    (&["xin chào", "chào", "hello", "alo", "hí lô"], &["greeting", "cheerful", "beaming"]),
    (&["cẩn thận", "nguy hiểm", "cảnh báo", "coi chừng", "khẩn cấp"], &["panicked", "scared", "determined"]),
    (&["không được phép", "từ chối", "không thể", "không làm được", "bị chặn", "thất bại", "không mở được"], &["refusing", "disappointed", "sorry"]),
    (&["chờ xác nhận", "xác nhận", "bấm vào", "chạm để", "giữ để", "cho phép"], &["waiting", "pleading", "attentive"]),
    (&["không hiểu", "chưa hiểu", "chưa rõ", "không rõ", "nghe không ra", "nói lại", "nghĩa là sao"], &["puzzled", "confused", "wondering"]),
    (&["không biết", "chưa biết", "không chắc", "chịu thôi", "bó tay"], &["puzzled", "whatever", "embarrassed"]),
    (&["đang tìm", "để t tìm", "để tôi tìm", "để mình tìm", "tìm thử", "tra thử", "tìm kiếm"], &["searching", "reading", "curious"]),
    (&["đợi chút", "chờ chút", "đợi xíu", "chờ xíu", "chờ một chút", "đợi một chút", "một lát", "để t xem", "để xem", "kiểm tra", "đang chạy", "đang làm"], &["working", "focused", "reading", "waiting"]),
    (&["xong rồi", "đã xong", "hoàn thành", "hoàn tất", "thành công", "làm xong"], &["proud", "beaming", "healing", "relieved"]),
    (&["đã mở", "đã tắt", "đã bật", "đã đặt", "đã gửi", "đã lưu", "đã xóa", "được rồi", "okay", "ok", "có ngay", "rồi nhé", "rồi nha"], &["agreeing", "cheerful", "smiling", "winking"]),
    (&["không phải", "sai rồi", "không đúng", "đâu có"], &["refusing", "skeptical"]),
    (&["đúng rồi", "chính xác", "chuẩn", "đúng vậy", "đồng ý"], &["agreeing", "proud", "confident"]),
    (&["yêu", "thương", "crush", "người yêu", "trái tim"], &["loving", "adoring", "heartbeat", "flirty"]),
    (&["khóc", "nước mắt", "mất rồi", "qua đời"], &["crying", "teary", "sobbing", "tears"]),
    (&["buồn", "tiếc quá", "đáng tiếc", "rất tiếc", "cô đơn", "chia tay"], &["sad", "gloomy", "pitying", "lonely"]),
    (&["tức", "bực", "ghét", "điên", "giận"], &["grumpy", "irritated", "annoyed", "angry"]),
    (&["ghê", "gớm", "kinh dị", "hôi", "dơ"], &["disgusted", "queasy"]),
    (&["sợ", "ma", "kinh hoàng", "rùng mình"], &["scared", "terrified", "nervous"]),
    (&["wow", "ồ", "ôi", "trời ơi", "bất ngờ", "không ngờ", "thật sao", "không thể tin", "kinh ngạc"], &["amazed", "surprised", "startled", "mindblown"]),
    (&["tuyệt vời", "tuyệt", "xuất sắc", "đỉnh", "giỏi", "hay quá", "great", "awesome", "perfect"], &["thrilled", "starstruck", "overjoyed", "beaming"]),
    (&["nhạc", "bài hát", "hát", "giai điệu", "ca sĩ", "playlist"], &["singing", "dancing"]),
    (&["ăn", "ngon", "món", "đói", "phở", "cơm", "trà sữa", "cà phê"], &["delicious", "hungry"]),
    (&["mèo", "chó", "thú cưng", "cún"], &["cat", "paw", "puppy", "cuddly"]),
    (&["lạnh", "rét", "tuyết", "mùa đông"], &["cold", "scared"]),
    (&["nóng", "nắng", "oi bức", "mùa hè"], &["hot", "exhausted"]),
    (&["tiền", "giá", "đồng", "đô", "lương", "vàng"], &["rich", "scheming"]),
    (&["pin", "sạc"], &["charging"]),
    (&["mạng", "wifi", "kết nối", "máy chủ", "tailscale"], &["connecting", "robot"]),
    (&["phép thuật", "ảo thuật", "bí mật", "kỳ diệu"], &["magic", "hypnotized", "mischievous"]),
    (&["mệt", "kiệt sức", "đuối"], &["exhausted", "yawning", "relaxed"]),
    (&["chán", "nhàm"], &["bored", "eyeroll", "whatever"]),
    (&["bằng", "cộng", "trừ", "nhân", "chia", "phần trăm", "tính ra", "tổng"], &["calculating", "thinking"]),
    (&["ý tưởng", "hay là", "thử xem", "gợi ý"], &["inspired", "scheming", "curious"]),
    (&["hoa", "mùa xuân", "vườn"], &["spring", "relaxed"]),
];

/// signs anywhere in it
const SIGNS: [(&[&str], &[&str]); 8] = [
    (&["😂", "🤣", "=))", ":))", ":)))"], &["laughing", "rofl", "giggling"]),
    (&["❤", "😍", "🥰", "💕", "<3"], &["loving", "adoring", "heartbeat"]),
    (&["😭", "😢", "🥺"], &["crying", "teary", "pleading"]),
    (&["😡", "😠"], &["angry", "grumpy"]),
    (&["🎉", "🥳", "🎂"], &["celebrating", "overjoyed"]),
    (&["😴", "💤"], &["sleepy", "dozing"]),
    (&["😮", "😱", "🤯"], &["amazed", "mindblown"]),
    (&["😉", "😜"], &["winking", "silly"]),
];
const ASKS: &[&str] = &["curious", "wondering", "attentive", "skeptical"];
const CALLS: &[&str] = &["cheerful", "thrilled", "beaming", "playful"];

pub struct React {
    seed: u32,
    last: VecDeque<usize>,
    /// the answer's feeling
    pool: &'static [&'static str],
}

impl React {
    pub fn new(seed: u32) -> React {
        React { seed: seed | 1, last: VecDeque::new(), pool: POOLS[0].1 }
    }

    fn one_of(&mut self, names: &[&str]) -> usize {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        let all: Vec<usize> = names.iter().filter_map(|n| feel::find(n)).collect();
        // not one of the last ones, or at least not the last one
        let without = |k: usize| -> Vec<usize> { all.iter().copied().filter(|n| !self.last.iter().rev().take(k).any(|l| l == n)).collect() };
        let from = [without(3), without(1), all.clone()].into_iter().find(|v| !v.is_empty()).unwrap_or_default();
        let n = from.get(self.seed as usize % from.len().max(1)).copied().unwrap_or(0);
        self.last.push_back(n);
        if self.last.len() > 3 {
            self.last.pop_front();
        }
        n
    }

    /// an answer begins, with this feeling (the server's name)
    pub fn answer(&mut self, emotion: &str) -> usize {
        let n = emotion.trim().to_lowercase();
        match POOLS.iter().find(|p| p.0 == n) {
            Some(p) => {
                self.pool = p.1;
                self.one_of(p.1)
            }
            // one of the 130 by its own name
            None => {
                self.pool = POOLS[0].1;
                feel::find(&n).unwrap_or(0)
            }
        }
    }

    /// this sentence is said now
    pub fn sentence(&mut self, text: &str) -> usize {
        if let Some(p) = signs(text).or_else(|| words(text)) {
            return self.one_of(p);
        }
        let plain = self.pool == POOLS[0].1;
        let end = text.trim_end_matches(['"', '”', ' ', ')']);
        if end.ends_with('?') && (plain || self.seed & 1 == 0) {
            return self.one_of(ASKS);
        }
        if end.ends_with('!') && plain {
            return self.one_of(CALLS);
        }
        self.one_of(self.pool)
    }
}

fn signs(text: &str) -> Option<&'static [&'static str]> {
    SIGNS.iter().find(|s| s.0.iter().any(|c| text.contains(c))).map(|s| s.1)
}

fn words(text: &str) -> Option<&'static [&'static str]> {
    // only words, one space between them
    let mut t = String::with_capacity(text.len() + 2);
    t.push(' ');
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() || c == '\'' {
            t.push(c);
        } else if !t.ends_with(' ') {
            t.push(' ');
        }
    }
    if !t.ends_with(' ') {
        t.push(' ');
    }
    CUES.iter()
        .find(|c| {
            c.0.iter().any(|w| {
                t.match_indices(w).any(|(at, _)| t.as_bytes()[at - 1] == b' ' && t.as_bytes().get(at + w.len()) == Some(&b' '))
            })
        })
        .map(|c| c.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feel::FEELS;
    use std::collections::BTreeSet;

    #[test]
    fn all_names_are_known() {
        for n in POOLS.iter().flat_map(|p| p.1).chain(CUES.iter().flat_map(|p| p.1)).chain(SIGNS.iter().flat_map(|p| p.1)).chain(ASKS).chain(CALLS) {
            assert!(feel::find(n).is_some(), "{n}");
        }
        for (n, p) in POOLS {
            assert!(feel::find(n).is_some() && p.len() >= 3, "{n}");
        }
        for (w, _) in CUES {
            assert!(w.iter().all(|w| *w == w.to_lowercase() && !w.contains("  ")), "{w:?}");
        }
    }

    #[test]
    fn sentences() {
        let name = |s: &str, emotion: &str| {
            let mut r = React::new(5);
            r.answer(emotion);
            FEELS[r.sentence(s)].name
        };
        for (s, emotion, any) in [
            ("Xin chào, t là DeskBot đây!", "neutral", &["greeting", "cheerful", "beaming"][..]),
            ("Haha, câu này hay đó.", "neutral", &["laughing", "giggling", "rofl"]),
            ("Đừng buồn nữa, mai lại vui thôi.", "sad", &["encouraging", "hopeful", "pitying"]),
            ("T xin lỗi, mạng nhà mình đang chậm.", "neutral", &["sorry", "pleading", "sad"]),
            ("Đã tắt màn hình máy tính rồi nhé.", "happy", &["agreeing", "cheerful", "smiling", "winking"]),
            ("Để t xem máy tính đang chạy gì đã.", "neutral", &["working", "focused", "reading", "waiting"]),
            ("Bạn muốn mở bản nào?", "neutral", ASKS),
            ("Hôm nay là thứ tư.", "loving", POOLS[7].1),
            ("Chúc mừng sinh nhật 🎂", "neutral", &["celebrating", "overjoyed"]),
        ] {
            let n = name(s, emotion);
            assert!(any.contains(&n), "{s}: {n}");
        }
        // a word is not a part of another one: "ma" in "màn", "ăn" in "trăng"
        assert!(words("Vầng trăng trên màn hình").is_none());
    }

    #[test]
    fn never_the_same_twice() {
        let mut r = React::new(9);
        for (n, _) in POOLS {
            let mut was = r.answer(n);
            for _ in 0..40 {
                let now = r.sentence("Câu này không có gì đặc biệt.");
                assert!(now != was, "{n}: {} twice", FEELS[now].name);
                was = now;
            }
        }
    }

    /// most of the 130 are seen in talks; the rest is for states and for rest
    #[test]
    fn most_are_used() {
        let used: BTreeSet<&str> = POOLS.iter().flat_map(|p| p.1).chain(CUES.iter().flat_map(|p| p.1)).chain(SIGNS.iter().flat_map(|p| p.1)).chain(ASKS).chain(CALLS).copied().collect();
        let not: Vec<_> = FEELS.iter().map(|f| f.name).filter(|n| !used.contains(n)).collect();
        println!("{} used, not: {not:?}", used.len());
        assert!(used.len() >= 115, "{} only; not: {not:?}", used.len());
    }
}
