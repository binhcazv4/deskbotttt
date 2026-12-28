//! Chữ Việt: bỏ dấu để so sánh, và gõ Telex (hay VNI) ngay trong ô hỏi. Ô hỏi nhận
//! phím thẳng từ bàn phím nên tự bỏ dấu lấy, không cần bộ gõ nào.

/// mỗi hàng một nguyên âm: ngang, sắc, huyền, hỏi, ngã, nặng
const ROWS: [[char; 6]; 12] = [
    ['a', 'á', 'à', 'ả', 'ã', 'ạ'],
    ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'],
    ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'],
    ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'],
    ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'],
    ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'],
    ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'],
    ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'],
    ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'],
    ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'],
    ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'],
    ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'],
];
const PLAIN: [char; 12] = ['a', 'a', 'a', 'e', 'e', 'i', 'o', 'o', 'o', 'u', 'u', 'y'];

fn low(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}
fn like(c: char, as_in: char) -> char {
    if as_in.is_uppercase() { c.to_uppercase().next().unwrap_or(c) } else { c }
}
/// hàng nào, thanh nào
fn vowel(c: char) -> Option<(usize, usize)> {
    let c = low(c);
    if c.is_ascii() && !"aeiouy".contains(c) {
        return None;
    }
    ROWS.iter().enumerate().find_map(|(r, l)| l.iter().position(|v| *v == c).map(|t| (r, t)))
}
/// chữ thường không dấu, một chữ đổi thành đúng một chữ
pub fn bare(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_lowercase();
    }
    match (vowel(c), low(c)) {
        (Some((r, _)), _) => PLAIN[r],
        (_, 'đ') => 'd',
        (_, c) => c,
    }
}
/// "Nhắc T" → "nhac t". Chữ có dấu rời (NFD) cũng gộp lại
pub fn fold(s: &str) -> String {
    s.chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(bare).collect()
}

/// biểu thức tìm chữ này dù viết có dấu hay không: "bao" tìm ra cả "Báo"
pub fn pattern(w: &str) -> String {
    w.chars()
        .map(bare)
        .map(|c| match PLAIN.contains(&c) {
            true => format!("[{}]", ROWS.iter().zip(PLAIN).filter(|r| r.1 == c).flat_map(|r| r.0).collect::<String>()),
            _ if c == 'd' => "[dđ]".into(),
            _ if c.is_alphanumeric() => c.to_string(),
            _ => format!("\\x{{{:x}}}", c as u32),
        })
        .collect()
}

/// "hủy, hóa, khỏe" thành "huỷ, hoá, khoẻ": hai kiểu đặt dấu là một
pub fn modern(w: &str) -> String {
    let mut c: Vec<char> = w.chars().collect();
    let n = c.len();
    if n >= 2 && !(n > 2 && c[n - 3] == 'q') {
        if let (Some((r, t @ 1..)), Some((r2, 0))) = (vowel(c[n - 2]), vowel(c[n - 1])) {
            if matches!((r, r2), (6, 0) | (6, 3) | (9, 11)) {
                (c[n - 2], c[n - 1]) = (ROWS[r][0], ROWS[r2][t]);
            }
        }
    }
    c.into_iter().collect()
}

// ---- gõ -------------------------------------------------------------------------------

/// một âm tiết tách ra: phụ âm đầu dài bao nhiêu, nguyên âm từ đâu tới đâu
fn cut(w: &[char]) -> (usize, usize) {
    let v = |k: usize| w.get(k).is_some_and(|c| vowel(*c).is_some());
    let mut from = (0..w.len()).find(|k| v(*k)).unwrap_or(w.len());
    // "qu", "gi" là phụ âm khi sau nó còn nguyên âm
    if from > 0 && v(from + 1) {
        let (a, b) = (low(w[from - 1]), bare(w[from]));
        if from == 1 && ((a == 'q' && b == 'u') || (a == 'g' && b == 'i')) {
            from += 1;
        }
    }
    let to = (from..w.len()).find(|k| !v(*k)).unwrap_or(w.len());
    (from, to)
}

const HEADS: &str = " b c ch d đ g gh gi h k kh l m n ng ngh nh p ph q qu r s t th tr v x ";
/// những vần còn thêm được phụ âm cuối (cả lúc đang gõ dở: "uo", "ie")
const OPEN: &str = " a ă â e ê i o ô ơ u ư y iê ie yê ye oa oă oe uâ uê ue uô uo ươ ưo uơ uy uyê uye oo ";
/// những vần đứng một mình
const SHUT: &str = " ai ao au ay âu ây eo eu êu ia iu oi ôi ơi ua ui ưa ưi ưu iêu ieu yêu yeu oai oay oeo oao uây uay uôi uoi ươi ưoi ươu ưou uou uya uyu ";
const TAILS: &str = " c ch k m n ng nh p t ";

/// có thể là (phần đầu của) một âm tiết tiếng Việt
fn vietnamese(w: &[char]) -> bool {
    let (a, b) = cut(w);
    let part = |l: &[char]| l.iter().map(|c| vowel(*c).map_or(low(*c), |(r, _)| ROWS[r][0])).collect::<String>();
    let has = |all: &str, s: &str| all.contains(&format!(" {s} "));
    let (head, mid, tail) = (part(&w[..a]), part(&w[a..b]), part(&w[b..]));
    if !head.is_empty() && !has(HEADS, &head) {
        return false;
    }
    if tail.is_empty() {
        return mid.is_empty() || has(OPEN, &mid) || has(SHUT, &mid);
    }
    has(OPEN, &mid) && has(TAILS, &tail)
}

fn tone(w: &[char]) -> usize {
    w.iter().filter_map(|c| vowel(*c)).map(|v| v.1).find(|t| *t > 0).unwrap_or(0)
}
/// đặt thanh vào đúng chữ (kiểu mới: hoà, thuý)
fn set(w: &mut [char], t: usize) {
    for c in w.iter_mut() {
        if let Some((r, _)) = vowel(*c) {
            *c = like(ROWS[r][0], *c);
        }
    }
    let (a, b) = cut(w);
    if a == b || t == 0 {
        return;
    }
    let mid: Vec<usize> = w[a..b].iter().filter_map(|c| vowel(*c)).map(|v| v.0).collect();
    let marked = mid.iter().rposition(|r| [1, 2, 4, 7, 8, 10].contains(r));
    let plain: String = mid.iter().map(|r| PLAIN[*r]).collect();
    let at = a + match (marked, b - a) {
        (Some(k), _) => k,
        (_, 1) => 0,
        (_, 2) if b < w.len() || ["oa", "oe", "uy"].contains(&plain.as_str()) => 1,
        (_, 2) => 0,
        _ => 1,
    };
    if let Some((r, _)) = vowel(w[at]) {
        w[at] = like(ROWS[r][t], w[at]);
    }
}
/// đổi hàng của nguyên âm này, giữ thanh và chữ hoa
fn turn(w: &mut [char], k: usize, row: usize) {
    if let Some((_, t)) = vowel(w[k]) {
        w[k] = like(ROWS[row][t], w[k]);
    }
}

/// một phím làm gì: thanh 1..5, 0 bỏ thanh; mũ, móc, trăng, gạch; hay chỉ là chữ
enum Key {
    Tone(usize),
    /// chữ nào có mũ (VNI: chữ nào cũng được)
    Hat(Option<char>),
    Horn,
    Bow,
    Bar,
}
fn means(c: char, vni: bool) -> Option<Key> {
    Some(match (low(c), vni) {
        ('s', false) | ('1', true) => Key::Tone(1),
        ('f', false) | ('2', true) => Key::Tone(2),
        ('r', false) | ('3', true) => Key::Tone(3),
        ('x', false) | ('4', true) => Key::Tone(4),
        ('j', false) | ('5', true) => Key::Tone(5),
        ('z', false) | ('0', true) => Key::Tone(0),
        (c @ ('a' | 'e' | 'o'), false) => Key::Hat(Some(c)),
        ('6', true) => Key::Hat(None),
        ('w', false) | ('7', true) => Key::Horn,
        ('8', true) => Key::Bow,
        ('d', false) | ('9', true) => Key::Bar,
        _ => return None,
    })
}

/// Thêm một phím vào từ. Gõ lại đúng phím đó lần nữa là huỷ dấu
fn press(w: &mut Vec<char>, c: char, vni: bool) {
    let (a, b) = cut(w);
    let t = tone(w);
    let plain = |w: &mut Vec<char>| {
        w.push(c);
        // (chữ thêm vào có thể đã mang dấu sẵn: gõ tiếp một từ đã xong)
        let t = if t == 0 { tone(w) } else { t };
        // "thuở", nhưng thêm chữ nữa thì là "thương"
        if let Some(k) = w.windows(3).position(|x| [x[0], x[1]].map(|c| vowel(c).map(|v| v.0)) == [Some(9), Some(8)]) {
            turn(w, k, 10);
        }
        set(w, t);
    };
    let Some(k) = means(c, vni) else { return plain(w) };
    match k {
        Key::Tone(_) if a == b => plain(w),
        Key::Tone(0) if t == 0 => plain(w),
        Key::Tone(n) if n == t && n > 0 => {
            set(w, 0);
            w.push(c);
        }
        Key::Tone(n) => set(w, n),
        Key::Hat(only) => {
            // (mũ trước: â ê ô nằm sau a e o hai hàng, một hàng, một hàng)
            let hats = [(0, 2), (1, 2), (3, 4), (6, 7), (8, 7)];
            let fits = |r: usize| only.is_none_or(|c| PLAIN[r] == c);
            if let Some((k, to)) = (a..b).rev().find_map(|k| { let r = vowel(w[k])?.0; hats.iter().find(|h| h.0 == r && fits(r)).map(|h| (k, h.1)) }) {
                let was = w[k];
                turn(w, k, to);
                if !vietnamese(w) {
                    // ("ngoẻo": chữ o thứ hai là một chữ o nữa)
                    w[k] = was;
                    return plain(w);
                }
                set(w, t);
            } else if let Some(k) = (a..b).rev().find(|k| vowel(w[*k]).is_some_and(|v| [2, 4, 7].contains(&v.0) && fits(v.0))) {
                let r = vowel(w[k]).map_or(0, |v| v.0);
                turn(w, k, r - if r == 2 { 2 } else { 1 });
                plain(w);
            } else {
                plain(w);
            }
        }
        Key::Horn | Key::Bow => {
            let rows: Vec<usize> = w[a..b].iter().filter_map(|c| vowel(*c)).map(|v| v.0).collect();
            let at = |r: &[usize]| rows.iter().rposition(|x| r.contains(x)).map(|k| a + k);
            let horn = matches!(k, Key::Horn);
            // chữ "w" sau phụ âm là "ư"
            if !vni && a == b && !w.is_empty() {
                return w.push(like('ư', c));
            }
            if !horn || (!vni && at(&[6, 7, 8, 9, 10]).is_none()) {
                if let Some(k) = at(&[0, 2]) {
                    turn(w, k, 1);
                    return set(w, t);
                }
                if let Some(k) = at(&[1]) {
                    turn(w, k, 0);
                }
                return plain(w);
            }
            // "uo", "uô" + móc = "ươ"
            if let Some(k) = rows.windows(2).position(|x| x[0] == 9 && [6, 7].contains(&x[1])) {
                let alone = b == w.len() && rows.len() == 2 && ["h", "th", "kh"].contains(&w[..a].iter().map(|c| low(*c)).collect::<String>().as_str());
                turn(w, a + k, if alone { 9 } else { 10 });
                turn(w, a + k + 1, 8);
                return set(w, t);
            }
            if !vni && rows.last() == Some(&0) && rows.first() == Some(&6) {
                // "hoaw" = "hoă"
                turn(w, b - 1, 1);
                return set(w, t);
            }
            // (trong "ưu", "ưa" thì móc của chữ đầu)
            if let Some(k) = rows.iter().position(|r| [6, 7, 9].contains(r)) {
                turn(w, a + k, if rows[k] == 9 { 10 } else { 8 });
                return set(w, t);
            }
            if at(&[8, 10]).is_some() {
                for k in a..b {
                    match vowel(w[k]).map(|v| v.0) {
                        Some(8) => turn(w, k, 6),
                        Some(10) => turn(w, k, 9),
                        _ => {}
                    }
                }
                return plain(w);
            }
            plain(w);
        }
        Key::Bar => match w.first().copied() {
            Some('d') => w[0] = 'đ',
            Some('D') => w[0] = 'Đ',
            Some(x @ ('đ' | 'Đ')) => {
                w[0] = if x == 'đ' { 'd' } else { 'D' };
                plain(w);
            }
            _ => plain(w),
        },
    }
}

/// Những phím đã gõ thành một từ. Không ra tiếng Việt ("google") thì để nguyên
pub fn typed(raw: &str, vni: bool) -> String {
    let mut w: Vec<char> = Vec::with_capacity(raw.len());
    for c in raw.chars() {
        press(&mut w, c, vni);
    }
    if w.iter().any(|c| !c.is_ascii()) && !vietnamese(&w) { raw.to_string() } else { w.into_iter().collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds() {
        assert_eq!(fold("Nhắc T uống NƯỚC lúc 7 rưỡi, Đà Nẵng"), "nhac t uong nuoc luc 7 ruoi, da nang");
        assert_eq!(fold("tiê\u{301}ng"), "tieng");
        assert_eq!(fold("đẹp ỷ ự").chars().count(), 7);
        for (a, b) in [("hủy", "huỷ"), ("xóa", "xoá"), ("khỏe", "khoẻ"), ("của", "của"), ("quý", "quý"), ("mùa", "mùa"), ("a", "a"), ("toán", "toán")] {
            assert_eq!(modern(a), b);
        }
        assert_eq!(pattern("Đx."), "[dđ]x\\x{2e}");
        assert!(pattern("bao").contains("áàả") && pattern("bao").ends_with("ợ]"));
    }

    #[test]
    fn telex() {
        let mut bad = Vec::new();
        for (raw, w) in [
            ("nhawcs", "nhắc"), ("nhacws", "nhắc"), ("uoongs", "uống"), ("uongos", "uống"), ("nuwowcs", "nước"), ("nuowcs", "nước"), ("nuocws", "nước"), //
            ("ddi", "đi"), ("did", "đi"), ("dduowcj", "được"), ("dduocwj", "được"), ("Ddaf", "Đà"), ("DDAF", "ĐÀ"), ("Nawngx", "Nẵng"), //
            ("hoaf", "hoà"), ("thuys", "thuý"), ("hoas", "hoá"), ("muas", "múa"), ("muaf", "mùa"), ("toans", "toán"), ("quas", "quá"), ("quys", "quý"), ("gias", "giá"), ("gif", "gì"), ("giuwowngf", "giường"), //
            ("nguyeenx", "nguyễn"), ("nguyenxe", "nguyễn"), ("khuyar", "khuỷa"), ("tieengs", "tiếng"), ("tiengse", "tiếng"), ("yeeu", "yêu"), ("nguwowif", "người"), ("nguoiwf", "người"), //
            ("ruowuj", "rượu"), ("luwu", "lưu"), ("tuw", "tư"), ("tw", "tư"), ("w", "w"), ("chuwa", "chưa"), ("muwaf", "mừa"), ("hoawcj", "hoặc"), ("xoawn", "xoăn"), ("thuowr", "thuở"), ("thuowng", "thương"), ("thuongw", "thương"), ("thuowfng", "thường"), ("huow", "huơ"), //
            ("cais", "cái"), ("caos", "cáo"), ("ngoaif", "ngoài"), ("ngoeor", "ngoẻo"), ("chieeuf", "chiều"), ("toois", "tối"), ("sangs", "sáng"), ("truwa", "trưa"), //
            // gõ lại là huỷ
            ("ass", "as"), ("aaa", "aa"), ("ddd", "dd"), ("oww", "ow"), ("tesst", "test"), ("moss", "mos"), ("asz", "a"), //
            // không phải tiếng Việt thì để nguyên
            ("google", "google"), ("telegram", "telegram"), ("browser", "browser"), ("discord", "discord"), ("spotify", "spotify"), ("music", "music"), ("brave", "brave"), ("settings", "settings"), ("downloads", "downloads"), ("terminal", "terminal"), ("window", "window"), ("obs", "obs"), ("kitty", "kitty"), ("web", "web"), ("firefox", "firefox"),
        ] {
            if typed(raw, false) != w {
                bad.push(format!("{raw} → {} chứ không phải {w}", typed(raw, false)));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn vni() {
        for (raw, w) in [("nha81c", "nhắc"), ("nu7o71c", "nước"), ("nuoc71", "nước"), ("d9i", "đi"), ("tie6ng1", "tiếng"), ("10", "10"), ("7", "7"), ("a11", "a1"), ("u7", "ư"), ("ngu7o72i", "người")] {
            assert_eq!(typed(raw, true), w, "{raw}");
        }
    }

    #[test]
    fn never_panics() {
        // mọi chuỗi ngắn trên vài phím hay gây chuyện
        let keys: Vec<char> = "aeowdsfugiqn".chars().collect();
        let n = keys.len();
        for k in 0..n.pow(5) {
            let s: String = (0..5).map(|p| keys[k / n.pow(p) % n]).collect();
            let w = typed(&s, false);
            assert!(!w.is_empty(), "{s}");
        }
    }
}
