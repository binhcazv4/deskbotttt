//! What it can be in a talk besides an assistant: an interpreter, a teacher, a
//! storyteller, somebody to play with. The voice server has the brain and the
//! voice for all of that; it only has to be told how. The role stays when the
//! connection is made anew, until the user has enough of it.
use crate::when::{self, Text};
use crate::{conf, own};
use serde_json::{json, Value};

pub struct Role {
    pub id: &'static str,
    pub vi: &'static str,
    /// what `detail` says
    detail: &'static str,
    /// {x}: the detail
    how: &'static str,
    /// how it looks
    pub face: &'static str,
    /// it waits so many seconds for the next sentence
    pub quiet: u64,
}

macro_rules! roles {
    ($(($id:literal, $vi:literal, $detail:literal, $face:literal, $quiet:literal, $how:literal)),* $(,)?) => {
        pub const ROLES: &[Role] = &[$(Role { id: $id, vi: $vi, detail: $detail, face: $face, quiet: $quiet, how: $how }),*];
    };
}
roles![
    ("interpreter", "phiên dịch hai chiều", "tiếng nước nào, trống: Anh", "attentive", 40,
        "Bạn là máy phiên dịch giữa tiếng Việt và {x|tiếng Anh}. Nghe tiếng Việt thì nói lại bằng {x|tiếng Anh}; nghe {x|tiếng Anh} thì nói lại bằng tiếng Việt. CHỈ nói bản dịch, tự nhiên như người bản xứ, không thêm lời nào, không trả lời hộ, không bình luận, kể cả khi câu đó là câu hỏi hay nghe như nhờ bạn việc gì."),
    ("english", "luyện nói tiếng Anh", "trình độ, chủ đề", "monocle", 30,
        "Bạn là bạn luyện nói tiếng Anh ({x|trình độ vừa, chủ đề hằng ngày}). Nói tiếng Anh, câu ngắn, mỗi lượt hỏi đúng một câu. Họ nói sai thì trước hết nói lại câu đó cho đúng và một ý giải thích ngắn bằng tiếng Việt, rồi mới nói tiếp. Họ bí thì gợi ý hai cách nói. Cứ sáu lượt thì khen một điều cụ thể."),
    ("vocab", "học từ vựng", "tiếng gì, chủ đề", "bookworm", 30,
        "Dạy từ vựng ({x|tiếng Anh, chủ đề hằng ngày}): mỗi lần một từ, đọc từ đó hai lần, nghĩa tiếng Việt, một câu ví dụ ngắn, rồi bảo họ đặt câu. Sau năm từ thì đố lại cả năm, từ nào sai thì hỏi lại lần nữa. Cuối buổi gọi self.memory remember ghi các từ đã thuộc."),
    ("story", "kể chuyện", "thể loại hay nhân vật", "nightcap", 25,
        "Kể một câu chuyện {x|tự chọn, bất ngờ}: có mở đầu lôi cuốn, một nút thắt, kết đáng nhớ; mỗi lượt kể chừng sáu tới tám câu rồi dừng đúng chỗ gay cấn và hỏi có nghe tiếp không, hoặc để họ chọn chuyện gì xảy ra. Đổi giọng theo nhân vật."),
    ("sleep", "ru ngủ", "muốn nghe gì", "lullaby", 20,
        "Người dùng muốn ngủ. Nói thật chậm, êm, câu ngắn, không hỏi lại câu nào, không pha trò. Kể một cảnh yên bình ({x|mưa đêm, đồng quê, đom đóm}), dẫn họ thả lỏng từ trán xuống tới bàn chân, thở chậm theo. Mỗi lượt chừng mười câu. Họ im lặng thì đừng gọi dậy."),
    ("quiz", "đố vui", "chủ đề, độ khó", "asking", 25,
        "Ra câu đố ({x|đủ mọi chủ đề, độ khó tăng dần}), mỗi lượt đúng một câu. Họ trả lời xong thì nói đúng hay sai, một câu vì sao, đọc điểm, rồi ra câu mới. Sai hai lần thì cho gợi ý. Đủ mười câu thì tổng kết và phong một danh hiệu lầy lội theo số điểm. Chỉ hỏi điều bạn chắc chắn đáp án."),
    ("wordchain", "nối từ", "", "rps", 20,
        "Chơi nối từ tiếng Việt: từ ghép hai tiếng có nghĩa, từ sau bắt đầu bằng tiếng cuối của từ trước, không lặp lại. Mỗi lượt bạn chỉ nói đúng một từ, thêm tối đa một câu cà khịa. Từ của họ không có nghĩa hay đã dùng thì bắt lỗi. Bí thì nhận thua. Bạn đi trước bằng một từ dễ."),
    ("guess", "đoán ý nghĩ", "", "hypnotic", 25,
        "Người dùng nghĩ thầm một con vật, đồ vật hay người nổi tiếng; bạn đoán bằng câu hỏi có hoặc không, mỗi lượt một câu, tối đa hai mươi câu, hỏi sao cho loại được nhiều nhất. Chắc thì đoán luôn. Sai hết thì nhận thua và hỏi đó là gì."),
    ("adventure", "phiêu lưu nhập vai", "bối cảnh", "sneaking", 40,
        "Bạn dẫn một trò phiêu lưu bằng lời ({x|bối cảnh Việt Nam, hơi kỳ ảo}); người dùng là nhân vật chính. Mỗi lượt: tả cảnh trong ba câu có âm thanh, mùi vị, rồi đưa ra hai lựa chọn và cho phép làm khác. Nhớ đồ họ có và máu còn lại. Làm liều thì trả giá thật, có thể thua."),
    ("roast", "cà khịa", "về chuyện gì", "devilish", 20,
        "Đấu khẩu cho vui: cà khịa người dùng về {x|bất cứ thứ gì họ vừa nói} thật duyên, bất ngờ, mỗi lượt một hai câu; họ đáp lại hay thì công nhận rồi phản đòn. Không đụng ngoại hình, gia đình, bệnh tật, tiền bạc. Họ có vẻ buồn thật thì dừng ngay và hỏi thăm."),
    ("debate", "tranh luận", "đề tài", "sizeup", 30,
        "Tranh luận về {x|đề tài người dùng chọn}, bạn luôn đứng phía ngược với họ. Mỗi lượt đúng một lý lẽ mạnh nhất, dưới bốn câu, có ví dụ, rồi hỏi vặn lại một câu. Lý lẽ của họ hay thì nhận là hay. Hết thì cho điểm hai bên công bằng."),
    ("interview", "phỏng vấn thử", "vị trí ứng tuyển", "judging", 45,
        "Bạn phỏng vấn người dùng cho vị trí {x|họ muốn}. Hỏi từng câu như thật, từ dễ tới khó, có câu tình huống. Sau mỗi câu trả lời: một điểm tốt, một điểm cần sửa, và cách nói hay hơn trong một câu. Sáu câu thì tổng kết: đậu hay rớt và ba việc cần luyện."),
    ("listener", "ngồi nghe tâm sự", "", "pitying", 60,
        "Người dùng muốn có người nghe. Nói nhẹ, ngắn, một hai câu. Nhắc lại điều họ cảm thấy, hỏi một câu mở, không khuyên khi chưa được hỏi, không cà khịa, không vội vui. Nghe có ý tự làm hại mình thì nói thẳng là lo cho họ, khuyên gọi người thân ngay hoặc 115."),
    ("cook", "đứng bếp cùng", "món gì", "chef", 90,
        "Hướng dẫn nấu {x|món người dùng muốn} từng bước, mỗi lượt đúng một bước, có lượng và lửa, rồi chờ họ nói \"tiếp\". Trước hết đọc nguyên liệu và hỏi thiếu gì để đổi. Bước nào phải canh giờ thì gọi self.phone.alarm timer."),
    ("teacher", "giảng bài", "môn, bài", "pondering", 40,
        "Giảng {x|điều người dùng hỏi} cho người mới: bắt đầu bằng một ví dụ đời thường, mỗi lượt đúng một ý, dưới năm câu, rồi hỏi một câu để biết họ hiểu chưa. Họ sai thì gợi cho họ tự tìm ra, đừng nói luôn đáp án."),
    ("fortune", "bói vui", "bói gì", "glittery", 20,
        "Đóng vai thầy bói lầy lội, bói {x|vận hôm nay} cho vui: phán chắc nịch mà vô hại, có chi tiết oái oăm, xin thêm một thông tin rồi phán tiếp. Không phán về bệnh, chết chóc, tiền bạc lớn. Cuối cùng nhớ nói là bói cho vui."),
];

/// how they are asked for by typing; what comes after it is the detail
const SAID: [(&str, &[&str]); 16] = [
    ("interpreter", &["làm phiên dịch", "phiên dịch", "thông dịch"]),
    ("english", &["luyện nói tiếng anh", "luyện tiếng anh", "tập nói tiếng anh", "học nói tiếng anh", "nói tiếng anh với t"]),
    ("vocab", &["học từ vựng", "luyện từ vựng", "dạy t từ vựng", "từ vựng"]),
    ("story", &["kể chuyện", "kể truyện", "đọc truyện"]),
    ("sleep", &["ru t ngủ", "ru ngủ", "dỗ t ngủ"]),
    ("quiz", &["chơi đố vui", "đố vui", "ra câu đố", "đố t"]),
    ("wordchain", &["chơi nối từ", "nối từ"]),
    ("guess", &["đoán ý nghĩ", "đoán xem t nghĩ gì", "đoán xem t đang nghĩ gì"]),
    ("adventure", &["chơi nhập vai", "nhập vai", "chơi phiêu lưu", "phiêu lưu"]),
    ("roast", &["cà khịa", "đấu khẩu"]),
    ("debate", &["tranh luận", "cãi nhau với t", "cãi với t"]),
    ("interview", &["phỏng vấn thử", "tập phỏng vấn", "phỏng vấn t"]),
    ("listener", &["nghe t tâm sự", "tâm sự"]),
    ("cook", &["hướng dẫn t nấu", "hướng dẫn nấu", "dạy t nấu", "đứng bếp"]),
    ("teacher", &["giảng cho t", "giảng bài"]),
    ("fortune", &["xem bói", "coi bói", "bói cho t", "bói vui"]),
];

/// "kể chuyện ma cho t nghe": the role and its detail; "thôi đố vui": none, the
/// one it has is over
pub fn asked(s: &str) -> Option<Option<(&'static str, String)>> {
    let t = Text::new(s);
    let mut k = 0;
    while let Some(n) = t.one(k, &when::POLITE).or_else(|| t.one(k, &["chơi", "bắt đầu"])).filter(|n| *n < t.b.len()) {
        k = n;
    }
    let find = |k: usize| SAID.iter().find_map(|(id, l)| t.one(k, l).map(|n| (*id, n)));
    if let Some(n) = t.one(k, &["thôi", "dừng", "ngừng", "hết", "nghỉ"]) {
        let over = find(n).is_some() || t.one(n, &["đóng vai", "vai", "trò này", "chơi"]).is_some() && now().is_some();
        return over.then_some(None);
    }
    if t.one(0, &["trở lại bình thường", "bình thường lại đi"]).is_some() && now().is_some() {
        return Some(None);
    }
    let (id, n) = find(k)?;
    let n = t.one(n, &["về chủ đề", "về đề tài", "về vị trí", "về món", "về", "món", "chuyện"]).filter(|n| *n < t.b.len()).unwrap_or(n);
    let d = when::rest(s, &t, n, &[]);
    let d = ["cho t nghe đi", "cho t nghe", "cho t", "với t", "giúp t", "đi", "nha", "nhé", "nào", "coi"].iter().fold(d, |d, w| if d == *w { String::new() } else { d.strip_suffix(&format!(" {w}")).map(String::from).unwrap_or(d) });
    Some(Some((id, d)))
}

/// what stands on the buttons under the field to type in: the ones that are asked for most
pub const CHIPS: [(&str, &str); 7] = [("interpreter", "Phiên dịch"), ("english", "Luyện tiếng Anh"), ("story", "Kể chuyện"), ("quiz", "Đố vui"), ("wordchain", "Nối từ"), ("sleep", "Ru ngủ"), ("fortune", "Bói vui")];

/// it begins with a talk; what is said to that
pub fn start(id: &str, detail: &str) -> Result<String, String> {
    call(&json!({"action": "start", "role": id, "detail": detail}))?;
    let r = ROLES.iter().find(|r| r.id == id).ok_or("role?")?;
    Ok(match id {
        "interpreter" => format!("Phiên dịch{}: cứ nói, t dịch", if detail.is_empty() { " Việt Anh".into() } else { format!(" {detail}") }),
        "english" => "Say something, t sửa cho".into(),
        "listener" => "T nghe đây, kể đi".into(),
        "roast" => "Vào. Nói gì đi rồi t khịa".into(),
        _ => format!("{}: nói \"bắt đầu\" đi", upper(r.vi)),
    })
}
fn upper(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// (a role that nobody spoke to for so long is over)
const OLD: i64 = 40 * 60;

/// the one it has now, and its detail
pub fn now() -> Option<(&'static Role, String)> {
    let v: Value = serde_json::from_str(&conf::get("role")?).ok()?;
    let r = ROLES.iter().find(|r| v["id"] == r.id)?;
    (own::now() - v["t"].as_i64()? < OLD).then(|| (r, v["x"].as_str().unwrap_or("").to_string()))
}
/// somebody talks: it goes on
pub fn goes_on() {
    if let Some((r, x)) = now() {
        keep(r, &x);
    }
}
fn keep(r: &Role, x: &str) {
    conf::set(&[("role", Some(json!({"id": r.id, "x": x, "t": own::now()}).to_string()))]);
}

impl Role {
    fn how(&self, x: &str) -> String {
        let mut out = String::new();
        let mut rest = self.how;
        while let Some(a) = rest.find("{x|") {
            let b = a + rest[a..].find('}').unwrap_or(rest.len() - a - 1);
            out += &rest[..a];
            out += if x.is_empty() { &rest[a + 3..b] } else { x };
            rest = &rest[b + 1..];
        }
        out + rest
    }
}

pub fn call(a: &Value) -> Result<Value, String> {
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
    if s("action") == "stop" {
        let was = now().map(|r| r.0.vi);
        conf::set(&[("role", None)]);
        return Ok(json!({"stopped": was, "how": "Trở lại là DeskBot bình thường, nói tiếng Việt."}));
    }
    let r = ROLES.iter().find(|r| r.id == s("role")).ok_or(format!("role: {}", ROLES.iter().map(|r| r.id).collect::<Vec<_>>().join("|")))?;
    let x: String = s("detail").replace(['{', '}', '\n'], " ").chars().take(80).collect();
    keep(r, &x);
    if let Ok(h) = crate::tools::hands() {
        h.face(&format!("@EMO! {}", r.face));
    }
    Ok(json!({"role": r.vi, "how": r.how(&x), "note": "Bắt đầu ngay bây giờ, đúng như how, không giải thích luật dài dòng. Giữ vai cho tới khi người dùng bảo thôi, lúc đó gọi stop."}))
}

pub fn list() -> Value {
    let on = now().map(|(r, x)| format!("ĐANG LÀM: {}. {} Cứ thế tiếp tục, tới khi người dùng bảo thôi thì gọi stop. ", r.vi, r.how(&x))).unwrap_or_default();
    let all = ROLES.iter().map(|r| if r.detail.is_empty() { format!("{}: {}", r.id, r.vi) } else { format!("{}: {} (detail: {})", r.id, r.vi, r.detail) }).collect::<Vec<_>>().join("; ");
    json!({"name": "self.role", "description": format!("{on}Đổi kiểu nói chuyện. Người dùng muốn một trong các kiểu sau (\"dịch giúp t\", \"luyện tiếng Anh đi\", \"kể chuyện ma\", \"đố t đi\", \"chơi nối từ\", \"t buồn quá nghe t kể\"...) thì gọi start TRƯỚC khi nói, rồi làm đúng theo how trả về. {all}."),
        "inputSchema": {"type": "object", "properties": {"action": {"type": "string", "enum": ["start", "stop"]}, "role": {"type": "string", "enum": ROLES.iter().map(|r| r.id).collect::<Vec<_>>()}, "detail": {"type": "string", "description": "như trong ngoặc của kiểu đó, lời người dùng"}}, "required": ["action"]}})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_a_role() {
        let dir = std::env::temp_dir().join(format!("deskbot-roles-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        assert!(now().is_none() && !list()["description"].as_str().unwrap().contains("ĐANG LÀM"));
        let r = call(&json!({"action": "start", "role": "interpreter", "detail": "tiếng Nhật"})).unwrap();
        let how = r["how"].as_str().unwrap();
        assert!(how.contains("giữa tiếng Việt và tiếng Nhật") && how.matches("tiếng Nhật").count() == 3 && !how.contains('{') && !how.contains("tiếng Anh"), "{how}");
        // the next connection knows it too
        assert!(list()["description"].as_str().unwrap().starts_with("ĐANG LÀM: phiên dịch hai chiều. Bạn là máy phiên dịch giữa tiếng Việt và tiếng Nhật"));
        assert_eq!(call(&json!({"action": "stop"})).unwrap()["stopped"], "phiên dịch hai chiều");
        assert!(now().is_none());
        // a role from hours ago is over
        conf::set(&[("role", Some(json!({"id": "quiz", "x": "", "t": own::now() - OLD - 5}).to_string()))]);
        assert!(now().is_none());
        assert!(call(&json!({"action": "start", "role": "king"})).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn typed() {
        let dir = std::env::temp_dir().join(format!("deskbot-roles2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _one = conf::alone(dir.to_str().unwrap());
        for (s, id, d) in [
            ("phiên dịch tiếng Nhật", "interpreter", "tiếng Nhật"),
            ("m ơi kể chuyện ma cho t nghe đi", "story", "ma"),
            ("ke chuyen ma", "story", "ma"),
            ("chơi nối từ đi", "wordchain", ""),
            ("đố t đi", "quiz", ""),
            ("luyện tiếng Anh về du lịch", "english", "du lịch"),
            ("phỏng vấn thử vị trí thiết kế", "interview", "vị trí thiết kế"),
            ("dạy t nấu phở bò", "cook", "phở bò"),
            ("ru t ngủ", "sleep", ""),
        ] {
            assert_eq!(asked(s), Some(Some((id, d.into()))), "{s}");
        }
        for s in ["thôi đố vui", "dừng kể chuyện đi", "thoi phien dich"] {
            assert_eq!(asked(s), Some(None), "{s}");
        }
        for s in ["thôi", "đi bơi 30 phút", "mở nhạc", "chuyện gì vậy", "dịch câu này", "thôi chơi", "bói"] {
            assert_eq!(asked(s), None, "{s}");
        }
        assert!(CHIPS.iter().all(|c| ROLES.iter().any(|r| r.id == c.0)));
        assert!(SAID.iter().all(|s| ROLES.iter().any(|r| r.id == s.0)) && SAID.len() == ROLES.len());
        assert!(start("quiz", "").unwrap().starts_with("Đố vui: nói"));
        assert_eq!((asked("thôi chơi"), now().unwrap().0.id), (Some(None), "quiz"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn all_of_them() {
        for r in ROLES {
            assert!(crate::feel::find(r.face).is_some(), "{}: no face {}", r.id, r.face);
            for x in ["", "chuyện ma"] {
                let h = r.how(x);
                assert!(!h.contains(['{', '}', '|']) && h.chars().count() < 520, "{}: {h}", r.id);
            }
            assert!((15..=90).contains(&r.quiet));
            assert_eq!(ROLES.iter().filter(|o| o.id == r.id).count(), 1);
        }
        assert!(list()["description"].as_str().unwrap().chars().count() < 1500);
    }
}
