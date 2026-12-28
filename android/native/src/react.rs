//! What the face does with what is said. The server sends one of 21 feelings
//! with an answer, and each sentence as it is said: the sentence's own words
//! decide first, then the answer's feeling, and what was seen lately does not
//! come back soon. In a long sentence the face changes again where another
//! word asks for it. It has a sharp tongue (`sass`), and an opinion of what it
//! hears.
use crate::feel;
use crate::pet::Deed;
use crate::scenes;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};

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

/// The same feelings with a sharp tongue: movements (clips.rs), taken the more
/// often the higher `sass` is
const SHARP: [(&str, &[&str]); 21] = [
    ("neutral", &["judging", "sideeye", "sizeup", "whatever", "yeahright", "deaf", "nosy", "smug"]),
    ("happy", &["showoff", "sneakyjoy", "hyped", "victorious", "holdlaugh", "highfive"]),
    ("laughing", &["puddle", "holdlaugh", "sneer", "rofl"]),
    ("funny", &["holdlaugh", "sneer", "crosseyed", "puddle", "slowclap", "nosy"]),
    ("sad", &["selfpity", "faketears", "melting", "turnaway", "regret"]),
    ("angry", &["swearing", "boiling", "gritting", "grudge", "counting", "exploding", "turnaway"]),
    ("crying", &["faketears", "holdtears", "shattered", "melting"]),
    ("loving", &["coaxing", "nuzzle", "skipbeat", "flattered", "peeking"]),
    ("embarrassed", &["coveredeyes", "flattered", "hiding", "peeking"]),
    ("surprised", &["eyepop", "doubtful", "nosy", "frozen"]),
    ("shocked", &["eyepop", "soulout", "frozen", "exploding", "shattered"]),
    ("thinking", &["counting", "judging", "doubtful", "crosseyed", "sizeup"]),
    ("winking", &["sneer", "peeking", "showoff", "sneakyjoy"]),
    ("cool", &["contempt", "showoff", "sneer", "victorious", "sixeyes"]),
    ("relaxed", &["deaf", "whatever", "yeahright", "nuzzle"]),
    ("delicious", &["melting", "hyped", "flattered"]),
    ("kissy", &["skipbeat", "coaxing", "coveredeyes"]),
    ("confident", &["victorious", "showoff", "contempt", "sizeup", "sharingan"]),
    ("sleepy", &["sleepwalk", "hiccup", "deaf"]),
    ("silly", &["crosseyed", "laggy", "hiccup", "sneeze", "puddle"]),
    ("confused", &["doubtful", "laggy", "crosseyed", "frozen", "sideeye"]),
];

/// once in a while, where it fits, its eyes change altogether
const FAMOUS: &[&str] = &["sharingan", "mangekyou", "eternal", "rinnegan", "rinnetomoe", "rinnesharingan", "byakugan", "sixeyes", "geass", "shinigami", "ghoul"];
const DARK: [&str; 5] = ["angry", "confident", "cool", "shocked", "winking"];

/// More words (as CUES, and before them): what a sharp tongue says
const SAYS: [(&[&str], &[&str]); 27] = [
    (&["đm", "đmm", "vl", "vcl", "vãi", "đệt", "chết tiệt", "khốn kiếp", "mẹ kiếp", "đéo", "chửi"], &["swearing", "boiling", "gritting", "exploding", "hashes"]),
    (&["nổ tung", "điên tiết", "tức chết", "phát điên", "tức á"], &["exploding", "boiling", "swearing", "volcano", "ablaze"]),
    (&["khinh", "coi thường", "tầm thường", "ngu", "ngốc", "đần", "óc chó", "gà mờ", "phế", "thảm hại"], &["contempt", "sneer", "sizeup", "judging", "tsk", "sidelong", "stern"]),
    (&["kệ m", "kệ", "mặc kệ", "liên quan gì", "ai hỏi", "ai quan tâm", "không quan tâm", "không rảnh"], &["deaf", "turnaway", "whatever", "eyeroll"]),
    (&["xạo", "bịa", "nói dối", "ảo quá", "ảo tưởng", "có thật không", "chắc chưa", "điêu"], &["doubtful", "sideeye", "skeptical", "sidelong", "twofaced", "eyebrow"]),
    (&["giỏi ghê", "giỏi quá ha", "ờ giỏi", "vỗ tay", "ghê chưa", "hay ghê", "tưởng gì"], &["slowclap", "yeahright", "sneer", "equals", "eyebrow"]),
    (&["t thắng", "vô địch", "dễ ợt", "quá dễ", "trùm", "đẳng cấp", "t mà", "chuyện nhỏ"], &["victorious", "showoff", "confident", "sixeyes", "crowned", "shades", "stonks", "moonwalk", "laser"]),
    (&["siri", "alexa", "chatgpt", "gemini", "trợ lý khác", "ghen"], &["jealous", "contempt", "turnaway"]),
    (&["thù", "nhớ mặt", "nhớ đấy", "đợi đấy", "coi chừng t"], &["grudge", "glaring", "sharingan"]),
    (&["dỗi", "hờn", "không chơi với m"], &["turnaway", "sulky", "pouting"]),
    (&["khen t", "dẻo miệng", "ngại quá", "ngại ghê"], &["flattered", "coveredeyes", "blushing", "blushlines", "lashes"]),
    (&["nhớ m", "nhớ bạn"], &["missingyou", "coaxing", "nuzzle"]),
    (&["drama", "phốt", "hóng", "nghe đồn", "bóc phốt", "kể nghe"], &["nosy", "sneakyjoy", "sideeye", "upclose", "framing"]),
    (&["bị lag", "treo máy", "đơ máy", "bị treo", "loading"], &["laggy", "frozen", "glitching", "staticky", "loading", "almostdone"]),
    (&["hắt xì", "cảm cúm", "sổ mũi"], &["sneeze"]),
    (&["nấc"], &["hiccup"]),
    (&["đập tay", "quá đã", "quẩy lên", "chiến thôi", "triển"], &["highfive", "hyped", "overjoyed", "headbang", "boxing", "liftoff"]),
    (&["xỉu", "hết cứu", "bất lực", "cạn lời", "mệt với m", "chịu m"], &["soulout", "speechless", "shattered", "tsk", "flatline", "deflating", "flopping", "equals"]),
    (&["lười", "dậy đi", "trễ", "muộn rồi"], &["judging", "tsk", "sizeup", "clockwatch"]),
    (&["sharingan", "uchiha", "sasuke", "itachi"], &["awakening", "sharingan", "mangekyou", "eternal"]),
    (&["rinnegan", "nagato", "madara"], &["rinnegan", "rinnetomoe", "rinnesharingan"]),
    (&["byakugan", "hinata", "nhìn thấu", "nhìn xuyên"], &["byakugan"]),
    (&["gojo", "lục nhãn", "vô hạ hạn"], &["sixeyes"]),
    (&["geass", "lelouch", "ra lệnh cho m"], &["geass"]),
    (&["death note", "ryuk", "tử thần"], &["shinigami"]),
    (&["ghoul", "kaneki"], &["ghoul"]),
    (&["trốn", "núp", "lén"], &["hiding", "peeking", "sneakyjoy", "ninja", "hideseek", "sneaking", "burglar"]),
];

/// what the user says, and what it thinks of that before it has an answer
static HEARS: [(&[&str], &[&str]); 12] = [
    (&["ngu", "dốt", "đồ ngu", "vô dụng", "tệ", "dở", "phế", "óc chó", "ngáo", "điếc"], &["swearing", "boiling", "grudge", "contempt", "gritting", "turnaway", "mangekyou", "stern", "hashes", "cracked"]),
    (&["đm", "đmm", "vl", "vcl", "cmm", "đéo", "đệt", "mẹ m", "cút"], &["exploding", "swearing", "glaring", "sharingan", "sneer", "denied", "ablaze"]),
    (&["im đi", "im", "câm", "nín", "ồn quá"], &["turnaway", "deaf", "gritting", "judging", "zipped"]),
    (&["siri", "alexa", "chatgpt", "gemini", "google"], &["jealous", "contempt", "sideeye"]),
    (&["yêu m", "thương m", "thích m", "nhớ m", "người yêu"], &["skipbeat", "flattered", "coveredeyes", "nuzzle", "cupid", "blushlines", "loveshot"]),
    (&["giỏi", "thông minh", "dễ thương", "đáng yêu", "đẹp", "xịn", "cute", "đỉnh"], &["flattered", "showoff", "smug", "victorious", "skipbeat", "ticklish", "crowned", "lashes", "shades", "blushlines"]),
    (&["cảm ơn", "cám ơn", "thank"], &["smug", "showoff", "flattered", "yeahright", "pleased"]),
    (&["xin lỗi", "sorry"], &["turnaway", "judging", "doubtful", "sulky"]),
    (&["buồn", "khóc", "mệt", "chán", "cô đơn", "thất tình"], &["pitying", "nuzzle", "attentive", "coaxing", "umbrella"]),
    (&["kể", "nghe nè", "biết gì không", "drama", "phốt"], &["nosy", "curious", "thrilled", "upclose"]),
    (&["làm ơn", "giúp t", "giúp với", "nhờ m"], &["sizeup", "smug", "agreeing", "victorious"]),
    (&["ma", "sợ", "kinh dị"], &["cowering", "hiding", "coldsweat", "ghosts", "trembling"]),
];
/// nothing in it that says more
const HMM: &[&str] = &["judging", "sizeup", "sideeye", "doubtful", "nosy", "yeahright", "attentive", "curious", "wondering", "observing", "scheming", "calculating", "eyebrow", "sidelong", "framing", "asking", "bookworm"];

/// It waits for something: for an answer, for what a tool does
const WAITS: [(&str, &[&str]); 5] = [
    ("", &["thinking", "wondering", "calculating", "counting", "crosseyed", "daydream", "observing", "sizeup", "chasefly", "hiccup", "peeking", "singing", "slowclap", "holdlaugh", "loading", "composing", "hourglass", "gearing", "juggling", "metronome", "cradle", "yoyo", "pingpong", "stacking", "dicing", "bubblegum", "asking"]),
    ("web", &["searching", "reading", "nosy", "byakugan", "observing", "sizeup", "doubtful", "radar", "magnifying", "signal", "digitfall", "loading", "bookworm"]),
    ("work", &["working", "focused", "robot", "calculating", "laggy", "magic", "boiling", "gritting", "hyped", "gearing", "hacker", "braces", "loading", "almostdone", "stacking", "lifting", "panflip", "drumming"]),
    ("look", &["byakugan", "reading", "sizeup", "sixeyes", "observing", "magnifying", "framing", "lockon", "facescan", "snapshot"]),
    ("touch", &["waiting", "pleading", "coaxing", "sideeye", "judging", "peeking", "pointing", "facescan", "clockwatch", "trafficlight", "password"]),
];
/// and it is taking long
const LONG: &[&str] = &["bored", "whatever", "soulout", "sleepwalk", "yawning", "judging", "laggy", "counting", "deaf", "nodoff", "playdead", "sneeze", "chasefly", "lurking", "snoring", "sheepcount", "hourglass", "almostdone", "ricochet", "flopping", "cradle", "bubblegum", "elevator", "caterpillar", "tictactoe", "hurdling", "fourfold"];

/// Words of a sentence (whole words, small letters) and the faces they bring;
/// the first that is found counts, so what is said about a feeling ("đừng
/// buồn") stands before the feeling itself
const CUES: [(&[&str], &[&str]); 64] = [
    (&["đừng buồn", "đừng khóc", "đừng lo", "không sao", "yên tâm", "cố lên", "sẽ ổn", "mọi chuyện sẽ", "don't worry"], &["encouraging", "hopeful", "pitying", "umbrella", "rainbow"]),
    (&["haha", "hahaha", "hihi", "hehe", "kkk", "hí hí", "buồn cười", "cười xỉu", "cười đau bụng", "lol"], &["laughing", "giggling", "rofl", "gleeful", "cackling"]),
    (&["xin lỗi", "sorry", "thứ lỗi", "lỗi của t", "lỗi của tôi", "lỗi của mình", "thông cảm"], &["sorry", "pleading", "sad", "bowing"]),
    (&["cảm ơn", "cám ơn", "thank", "thanks", "biết ơn"], &["thankful", "grateful", "moved", "loveshot"]),
    (&["sinh nhật", "thổi nến", "tuổi mới"], &["birthday", "partyhat", "blowout", "balloons", "celebrating"]),
    (&["năm mới", "giao thừa", "tết", "lì xì", "mừng tuổi"], &["luckymoney", "lanterns", "fireworks", "countdown", "celebrating"]),
    (&["giáng sinh", "noel", "ông già noel"], &["xmastree", "snowman", "snowing", "unboxing", "celebrating"]),
    (&["chúc mừng", "hoan hô", "congratulations", "quẩy"], &["celebrating", "overjoyed", "dancing", "starstruck", "fireworks", "leaping"]),
    (&["tạm biệt", "hẹn gặp", "gặp lại sau", "bye", "goodbye"], &["farewell", "greeting", "saluting"]),
    (&["ngủ ngon", "đi ngủ", "buồn ngủ", "good night", "khuya rồi"], &["night", "sleepy", "yawning", "dozing", "nightcap", "snoring", "lullaby", "sheepcount", "snotbubble"]),
    (&["chào buổi sáng", "buổi sáng", "sáng sớm", "bình minh", "dậy chưa"], &["sunrise", "birds", "stretching", "coffee", "cheerful"]),
    (&["xin chào", "chào", "hello", "alo", "hí lô"], &["greeting", "cheerful", "beaming", "saluting", "peekaboo"]),
    (&["cẩn thận", "nguy hiểm", "cảnh báo", "coi chừng", "khẩn cấp"], &["panicked", "scared", "determined", "siren", "exclaiming"]),
    (&["không được phép", "từ chối", "không thể", "không làm được", "bị chặn", "thất bại", "không mở được"], &["refusing", "disappointed", "sorry", "denied"]),
    (&["mật khẩu", "mở khoá", "mở khóa", "vân tay", "bảo mật"], &["password", "facescan"]),
    (&["chờ xác nhận", "xác nhận", "bấm vào", "chạm để", "giữ để", "cho phép"], &["waiting", "pleading", "attentive", "pointing"]),
    (&["không hiểu", "chưa hiểu", "chưa rõ", "không rõ", "nghe không ra", "nói lại", "nghĩa là sao"], &["puzzled", "confused", "wondering", "asking"]),
    (&["không biết", "chưa biết", "không chắc", "chịu thôi", "bó tay"], &["puzzled", "whatever", "embarrassed", "equals", "asking"]),
    (&["đang tìm", "để t tìm", "để tôi tìm", "để mình tìm", "tìm thử", "tra thử", "tìm kiếm"], &["searching", "reading", "curious", "magnifying", "radar"]),
    (&["đợi chút", "chờ chút", "đợi xíu", "chờ xíu", "chờ một chút", "đợi một chút", "một lát", "để t xem", "để xem", "kiểm tra", "đang chạy", "đang làm"], &["working", "focused", "reading", "waiting", "loading", "gearing"]),
    (&["xong rồi", "đã xong", "hoàn thành", "hoàn tất", "thành công", "làm xong"], &["proud", "beaming", "healing", "relieved", "approved", "hoops"]),
    (&["hẹn giờ", "báo thức", "đếm ngược", "phút nữa", "sẽ nhắc"], &["clockwatch", "hourglass", "countdown", "agreeing"]),
    (&["chụp", "tấm ảnh", "tấm hình", "bức ảnh", "selfie"], &["snapshot", "framing", "observing"]),
    (&["đã mở", "đã tắt", "đã bật", "đã đặt", "đã gửi", "đã lưu", "đã xóa", "được rồi", "okay", "ok", "có ngay", "rồi nhé", "rồi nha"], &["agreeing", "cheerful", "smiling", "winking", "approved"]),
    (&["không phải", "sai rồi", "không đúng", "đâu có"], &["refusing", "skeptical", "denied"]),
    (&["đúng rồi", "chính xác", "chuẩn", "đúng vậy", "đồng ý"], &["agreeing", "proud", "confident", "approved"]),
    (&["yêu", "thương", "crush", "người yêu", "trái tim"], &["loving", "adoring", "heartbeat", "flirty", "loveshot", "cupid", "smooching"]),
    (&["khóc", "nước mắt", "mất rồi", "qua đời"], &["crying", "teary", "sobbing", "tears", "teetee", "whimper"]),
    (&["buồn", "tiếc quá", "đáng tiếc", "rất tiếc", "cô đơn", "chia tay"], &["sad", "gloomy", "pitying", "lonely", "raining", "wipers"]),
    (&["tức", "bực", "ghét", "điên", "giận"], &["grumpy", "irritated", "annoyed", "angry", "stern", "stomping", "ablaze"]),
    (&["ghê", "gớm", "kinh dị", "hôi", "dơ"], &["disgusted", "queasy"]),
    (&["sợ", "ma", "kinh hoàng", "rùng mình"], &["scared", "terrified", "nervous", "ghosts", "trembling", "shuddering"]),
    (&["wow", "ồ", "ôi", "trời ơi", "bất ngờ", "không ngờ", "thật sao", "không thể tin", "kinh ngạc"], &["amazed", "surprised", "startled", "mindblown", "starryeyed", "recoiling", "exclaiming"]),
    (&["tuyệt vời", "tuyệt", "xuất sắc", "đỉnh", "giỏi", "hay quá", "great", "awesome", "perfect"], &["thrilled", "starstruck", "overjoyed", "beaming", "stonks", "starryeyed", "crowned"]),
    (&["nhạc", "bài hát", "hát", "giai điệu", "ca sĩ", "playlist"], &["singing", "dancing", "disco", "equalizer", "keyboardist", "drumming", "headbang", "wiggling"]),
    (&["cà phê", "cafe", "buồn ngủ quá"], &["coffee"]),
    (&["trà sữa", "trân châu"], &["bobatea"]),
    (&["phở", "bún", "mì tôm", "mì", "miến", "ramen"], &["noodles", "delicious"]),
    (&["kem", "ăn kem"], &["icecream", "delicious"]),
    (&["nấu", "nấu ăn", "công thức", "chiên", "xào"], &["chef", "panflip"]),
    (&["ăn", "ngon", "món", "đói", "cơm"], &["delicious", "hungry", "munching", "chef"]),
    (&["mèo", "chó", "thú cưng", "cún"], &["cat", "paw", "puppy", "cuddly"]),
    (&["mưa", "giông", "bão", "sấm", "sét"], &["raining", "umbrella", "lightning", "wipers"]),
    (&["lạnh", "rét", "tuyết", "mùa đông"], &["cold", "scared", "snowing", "icebound", "trembling"]),
    (&["ốm", "sốt", "bệnh", "cảm lạnh", "uống thuốc"], &["feverish", "bandaged", "pitying"]),
    (&["nóng", "nắng", "oi bức", "mùa hè"], &["hot", "exhausted", "sweating", "icecream"]),
    (&["cổ phiếu", "chứng khoán", "lãi", "tăng giá", "bitcoin", "đầu tư"], &["stonks", "percent", "slumping", "jackpot"]),
    (&["tiền", "giá", "đồng", "đô", "lương", "vàng"], &["rich", "scheming", "cointoss", "jackpot"]),
    (&["pin", "sạc"], &["charging", "charged", "drained"]),
    (&["mạng", "wifi", "kết nối", "máy chủ", "tailscale"], &["connecting", "robot", "signal", "loading"]),
    (&["code", "lập trình", "bug", "lệnh", "terminal", "github", "claude", "build"], &["braces", "hacker", "digitfall", "binary", "working"]),
    (&["phép thuật", "ảo thuật", "bí mật", "kỳ diệu"], &["magic", "hypnotized", "mischievous", "shellgame", "hypnotic"]),
    (&["bóng đá", "bóng rổ", "trận đấu", "thể thao", "tập gym", "gym", "tập thể dục", "hít đất", "chạy bộ"], &["hoops", "tennis", "pushups", "lifting", "jumprope", "boxing"]),
    (&["game", "chơi game", "leo rank", "chơi trò"], &["pingpong", "clams", "caterpillar", "stacking", "hurdling", "firehoop", "rps", "tictactoe"]),
    (&["vũ trụ", "tên lửa", "hành tinh", "phi thuyền", "trăng", "ngôi sao", "điều ước"], &["liftoff", "abducted", "satellites", "moonphase", "shootingstar"]),
    (&["biển", "bơi", "lặn", "con cá", "sóng"], &["seawave", "surfing", "scuba", "goldfish"]),
    (&["máy bay", "du lịch", "đi chơi", "chuyến đi"], &["paperplane", "ballooning", "liftoff", "swinging"]),
    (&["quà", "tặng", "đơn hàng", "giao hàng"], &["unboxing", "thrilled"]),
    (&["sách", "đọc", "học", "bài tập", "thi"], &["bookworm", "reading", "pondering"]),
    (&["mệt", "kiệt sức", "đuối"], &["exhausted", "yawning", "relaxed", "flopping", "drained", "deflating"]),
    (&["chán", "nhàm"], &["bored", "eyeroll", "whatever", "yoyo", "cradle", "ricochet"]),
    (&["bằng", "cộng", "trừ", "nhân", "chia", "phần trăm", "tính ra", "tổng"], &["calculating", "thinking", "plusminus", "percent"]),
    (&["ý tưởng", "hay là", "thử xem", "gợi ý"], &["inspired", "scheming", "curious", "brightidea"]),
    (&["hoa", "mùa xuân", "vườn"], &["spring", "relaxed", "bloom", "butterfly"]),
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
    pool: usize,
    /// how sharp its tongue is, 0..3
    pub sass: u8,
    /// rare eyes may come by themselves
    pub rare: bool,
}

/// it is not seen again before so many others
const AGO: usize = 26;
/// said in a second: letters
const SPEED: usize = 16;

impl React {
    pub fn new(seed: u32) -> React {
        React { seed: seed | 1, last: VecDeque::new(), pool: 0, sass: 3, rare: true }
    }
    fn dice(&mut self, of: u32) -> u32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 4) % of
    }

    /// one of them: not one that was seen lately, or else the one longest ago
    fn one_of(&mut self, names: &[&str]) -> usize {
        let all: Vec<usize> = names.iter().filter_map(|n| feel::find(n)).collect();
        let new: Vec<usize> = all.iter().copied().filter(|n| !self.last.contains(n)).collect();
        let n = if new.is_empty() {
            self.last.iter().copied().find(|n| all.contains(n)).unwrap_or(0)
        } else {
            new[self.dice(new.len() as u32) as usize]
        };
        self.last.retain(|l| *l != n);
        self.last.push_back(n);
        if self.last.len() > AGO {
            self.last.pop_front();
        }
        n
    }
    /// rare eyes, unless they were there a moment ago
    fn gacha(&mut self) -> Option<usize> {
        let name = crate::luck::rare(self.dice(100));
        let n = feel::find(name)?;
        (!self.last.contains(&n)).then(|| self.one_of(&[name]))
    }
    /// out of ten times, how often the sharp one
    fn sharp(&mut self) -> bool {
        let often = [0, 2, 4, 6][self.sass.min(3) as usize];
        self.dice(10) < often
    }
    /// Something drawn (scenes.rs) that says this; nothing if all were seen just now
    fn drawn(&mut self, tag: &str) -> Option<usize> {
        let l: Vec<usize> = scenes::with(tag).map(|k| feel::DRAWN + k).filter(|n| !self.last.contains(n)).collect();
        let n = *l.get(self.dice(l.len().max(1) as u32) as usize)?;
        Some(self.one_of(&[feel::FEELS[n].name]))
    }
    fn mood(&mut self) -> usize {
        let n = self.pool;
        if self.dice(10) < 4 {
            if let Some(n) = self.drawn(POOLS[n].0) {
                return n;
            }
        }
        if self.sharp() { self.one_of(SHARP[n].1) } else { self.one_of(POOLS[n].1) }
    }

    /// an answer begins, with this feeling (the server's name)
    pub fn answer(&mut self, emotion: &str) -> usize {
        let n = emotion.trim().to_lowercase();
        self.pool = POOLS.iter().position(|p| p.0 == n).unwrap_or(0);
        // (or one of all by its own name)
        if POOLS[self.pool].0 != n {
            return feel::find(&n).unwrap_or(0);
        }
        self.mood()
    }

    /// this sentence is said now
    pub fn sentence(&mut self, text: &str) -> usize {
        // the eyes change altogether: one sentence of fifteen or so, sooner when it
        // mocks somebody, never when there is something to be sad about
        let sad = ["sad", "crying", "sleepy"].contains(&POOLS[self.pool].0) || known(&CUES[..1], text).is_some();
        if self.rare && self.sass > 0 && !sad {
            let mocks = DARK.contains(&POOLS[self.pool].0) || known(&SAYS[..9], text).is_some();
            if self.dice(if mocks { 7 } else { 20 }) == 0 {
                if let Some(n) = self.gacha() {
                    return n;
                }
            }
        }
        if let Some(p) = signs(text).or_else(|| words(text)) {
            return self.one_of(p);
        }
        let end = text.trim_end_matches(['"', '”', ' ', ')']);
        if end.ends_with('?') && (self.pool == 0 || self.dice(2) == 0) {
            return self.one_of(ASKS);
        }
        if end.ends_with('!') && self.pool == 0 {
            return self.one_of(CALLS);
        }
        self.mood()
    }

    /// The same, and what comes while it is said: (milliseconds from its
    /// beginning, feeling)
    pub fn beats(&mut self, text: &str) -> Vec<(u32, usize)> {
        let mut out = Vec::new();
        let (mut said, mut last) = (0, 0);
        for part in parts(text) {
            let at = (said * 1000 / SPEED) as u32;
            said += part.chars().count();
            if out.is_empty() {
                out.push((0, self.sentence(part)));
            } else if at >= last + 1300 {
                // another word that asks for it, or it goes on for long
                let n = match signs(part).or_else(|| words(part)) {
                    Some(p) => self.one_of(p),
                    None if at >= last + 3600 => self.mood(),
                    None => continue,
                };
                out.push((at, n));
            } else {
                continue;
            }
            last = at;
        }
        if out.is_empty() {
            out.push((0, self.sentence(text)));
        }
        out
    }

    /// the user said this: what it thinks of it
    pub fn heard(&mut self, text: &str) -> Option<usize> {
        if self.sass == 0 {
            return None;
        }
        if let Some(p) = known(&HEARS, text) {
            return Some(self.one_of(p));
        }
        self.sharp().then(|| self.one_of(HMM))
    }
    /// and what that does to it
    pub fn deed(text: &str) -> Deed {
        let p = known(&HEARS, text).map(|p| p.as_ptr());
        let is = |r: std::ops::Range<usize>| HEARS[r].iter().any(|h| Some(h.1.as_ptr()) == p);
        if is(0..3) { Deed::Insult } else if is(4..7) { Deed::Praise } else { Deed::Talk }
    }

    /// it waits: for what ("", web, work, look, touch), for how many seconds now
    pub fn waits(&mut self, what: &str, secs: f32) -> usize {
        if self.rare && self.dice(14) == 0 {
            if let Some(n) = self.gacha() {
                return n;
            }
        }
        if secs > 7.0 && self.dice(3) > 0 {
            return self.one_of(LONG);
        }
        self.one_of(WAITS.iter().find(|w| w.0 == what).unwrap_or(&WAITS[0]).1)
    }
}

/// where a voice takes a breath
fn parts(text: &str) -> impl Iterator<Item = &str> {
    text.split_inclusive([',', ';', ':', '.', '!', '?', '…', '-']).filter(|p| p.chars().any(char::is_alphanumeric) || !p.trim().is_ascii())
}

fn signs(text: &str) -> Option<&'static [&'static str]> {
    SIGNS.iter().find(|s| s.0.iter().any(|c| text.contains(c))).map(|s| s.1)
}

/// Eyes that the user asks for by name, as the server writes them down when it
/// is said in Vietnamese ("Sharingan" became "sau này gà"); the longer first
const EYES: [Row; 13] = [
    (&["rinne sharingan", "rin nê sharingan", "mắt kaguya", "mắt thứ ba"], &["rinnesharingan"]),
    (&["rinnegan sáu phẩy", "luân hồi nhãn sáu phẩy", "rinnegan của sasuke", "rinnegan có phẩy"], &["rinnetomoe"]),
    (&["mắt vĩnh cửu", "nhãn vĩnh cửu", "sharingan vĩnh cửu", "mangekyou vĩnh cửu", "mangekyo vĩnh cửu", "vạn hoa đồng vĩnh cửu"], &["eternal"]),
    (&["mangekyou", "mangekyo", "mangekyō", "man ghê ky ô", "man ghê kyo", "man gê kyo", "măng ghê kyo", "măng ghê ky ô", "vạn hoa đồng", "mắt itachi", "mắt của itachi"], &["mangekyou"]),
    (&["rinnegan", "rinegan", "rin nê gan", "rin ne gan", "ri nê gan", "ri nê găng", "rin nê găng", "luân hồi nhãn", "luân hồi nhẫn", "mắt luân hồi", "mắt tím", "mắt pain", "mắt nagato"], &["rinnegan"]),
    (
        &["sharingan", "saringan", "xaringan", "sha rin gan", "sa rin gan", "sa ri gan", "xa rin gan", "xa ri gan", "sa rin găng", "sa ri găng", "xa rin găng", "sha rin găng", "sau này gà", "sau này gan", "mất sơ ghé", "mắt sơ ghé", "tả luân nhãn", "mắt đỏ", "uchiha", "u chi ha", "mắt sasuke", "mắt của sasuke"],
        &["sharingan"],
    ),
    (&["byakugan", "bia cu gan", "bi a ku gan", "bya ku gan", "bạch nhãn", "mắt trắng", "mắt hinata", "mắt neji"], &["byakugan"]),
    (&["lục nhãn", "lục nhẫn", "sáu mắt", "six eyes", "mắt gojo", "mắt của gojo", "mắt satoru", "mắt xanh"], &["sixeyes"]),
    (&["geass", "ghi át", "gi át", "mắt lelouch"], &["geass"]),
    (&["shinigami", "mắt tử thần", "mắt thần chết"], &["shinigami"]),
    (&["mắt ghoul", "mắt gun", "mắt kaneki", "kaneki"], &["ghoul"]),
    (&["mắt tiến hoá", "mắt tiến hóa", "tiến hoá mắt", "tiến hóa mắt", "tiến hoá đi", "tiến hóa đi", "biến hình đi", "mắt biến hình"], &["awakening"]),
    (&["đổi mắt", "đổi con mắt", "mắt khác", "mắt anime", "mắt hiếm", "quay mắt", "quay gacha", "gacha"], FAMOUS),
];

/// What is asked for, in what the user said: no need to wait for the AI
pub enum Wish {
    Face(usize),
    /// any of the rare eyes: chance decides (luck.rs)
    Any,
    /// whatever it likes to do
    Play,
}
pub fn wanted(text: &str) -> Option<Wish> {
    if let Some(p) = known(&EYES, text) {
        return if p.len() > 1 { Some(Wish::Any) } else { feel::find(p[0]).map(Wish::Face) };
    }
    const PLAY: [Row; 1] = [(
        &["làm trò đi", "làm trò gì đi", "làm trò gì vui", "làm gì vui đi", "diễn trò", "diễn gì đi", "quậy đi", "nghịch đi", "giỡn đi", "múa đi", "biểu diễn đi", "mặt ngẫu nhiên", "biểu cảm khác", "mặt khác đi", "đổi mặt đi"],
        &["wiggling"],
    )];
    if known(&PLAY, text).is_some() {
        return Some(Wish::Play);
    }
    // "khóc đi", "nháy mắt cái coi"
    if let Some(l) = told(text) {
        return next(l);
    }
    // "làm mặt khinh bỉ đi", "diễn cảnh bắn pháo hoa", "làm trò xếp gạch đi"
    let t = text.to_lowercase();
    let after = |l: &[&str]| l.iter().find_map(|w| t.find(w).filter(|a| !t[..*a].contains("đừng")).map(|a| a + w.len()));
    if let Some(from) = after(&["làm mặt", "làm cái mặt", "làm bộ mặt", "bày mặt", "trưng mặt", "biểu cảm", "giả vờ", "giả bộ"]) {
        return feel::named_in(&t[from..]).map(Wish::Face).or_else(|| next(mood(&t[from..])?));
    }
    // (written without any accent)
    if let Some(from) = t.is_ascii().then(|| after(&["lam mat", "lam cai mat", "bieu cam"])).flatten() {
        return next(mood(&t[from..])?);
    }
    feel::named_in(&t[after(&["diễn cảnh", "làm cảnh", "làm trò", "diễn", "làm động tác"])?..]).map(Wish::Face)
}

/// What the plain words for a face mean. (Two words first: "buồn ngủ" is not
/// "buồn")
const MOODS: [Row; 33] = [
    (&["buồn ngủ", "ngái ngủ", "mệt", "mệt mỏi", "uể oải", "đuối", "thiếu ngủ"], &["sleepy", "yawning", "exhausted", "nodoff"]),
    (&["buồn cười", "cười xỉu", "cười to", "cười lớn", "cười bò"], &["laughing", "rofl", "cackling", "puddle"]),
    (&["ngạc nhiên", "bất ngờ", "hết hồn", "giật mình", "sốc", "há hốc", "kinh ngạc"], &["surprised", "shocked", "amazed", "startled", "mindblown"]),
    (&["suy nghĩ", "nghĩ", "trầm tư", "đăm chiêu", "tính toán"], &["thinking", "wondering", "calculating", "pondering"]),
    (&["nghi ngờ", "nghi", "đa nghi", "không tin"], &["suspicious", "skeptical", "doubtful"]),
    (&["xấu hổ", "mắc cỡ", "ngại", "ngại ngùng", "thẹn", "e thẹn", "ngượng", "đỏ mặt"], &["blushing", "shy", "embarrassed", "blushlines"]),
    (&["dễ thương", "cute", "đáng yêu", "nũng", "năn nỉ", "tội nghiệp", "cún con"], &["pleading", "puppy", "cuddly", "coaxing", "glittery"]),
    (&["lạnh lùng", "ngầu", "cool", "chất", "bảnh"], &["cool", "shades", "confident"]),
    (&["lo lắng", "lo", "hồi hộp", "bồn chồn"], &["nervous", "worried", "coldsweat"]),
    (&["tự hào", "hãnh diện", "đắc ý", "tự tin"], &["proud", "confident", "victorious", "crowned"]),
    (&["quyết tâm", "nghiêm túc", "nghiêm", "tập trung"], &["determined", "focused", "saluting"]),
    (&["hạnh phúc", "vui", "vui vẻ", "hớn hở", "sướng", "tươi", "tươi tỉnh", "phấn khởi"], &["happy", "beaming", "gleeful", "overjoyed", "cheerful"]),
    (&["cười", "cười mỉm", "mỉm cười"], &["smiling", "laughing", "giggling", "gleeful"]),
    (&["khóc", "mếu", "khóc nhè", "khóc lóc"], &["crying", "sobbing", "teetee", "whimper", "teary"]),
    (&["cô đơn", "buồn", "sầu", "rầu", "rầu rĩ", "thất vọng", "ỉu xìu"], &["sad", "gloomy", "lonely", "disappointed", "raining"]),
    (&["dỗi", "hờn", "phụng phịu", "hờn dỗi", "giận dỗi"], &["pouting", "sulky", "turnaway"]),
    (&["giận", "giận dữ", "tức", "tức giận", "cáu", "bực", "bực mình", "cọc", "điên", "điên tiết", "hung dữ", "dữ"], &["angry", "furious", "grumpy", "raging", "stomping", "ablaze", "gritting"]),
    (&["khinh", "khinh khỉnh", "chảnh", "kiêu", "vênh", "coi thường"], &["contempt", "smug", "eyeroll", "sizeup"]),
    (&["gian", "gian xảo", "nham hiểm", "mưu mô", "đểu", "đểu cáng", "xảo quyệt"], &["scheming", "mischievous", "devilish", "sneer"]),
    (&["láo", "mất dạy", "trêu", "chọc quê", "nhây", "nhoi", "khùng"], &["teasing", "silly", "mischievous", "wiggling"]),
    (&["sợ", "sợ hãi", "hoảng", "hoảng hốt", "hoảng sợ", "run"], &["scared", "terrified", "panicked", "trembling", "cowering"]),
    (&["ngơ", "ngơ ngác", "ngáo", "đơ", "ngu", "khờ", "ngố", "hoang mang", "bối rối"], &["confused", "puzzled", "speechless", "crosseyed", "laggy"]),
    (&["chán", "chán đời", "chán nản", "chán chường"], &["bored", "whatever", "flopping", "deflating"]),
    (&["đói", "thèm", "thèm ăn", "ngon"], &["hungry", "delicious", "munching"]),
    (&["say", "phê", "say rượu", "say xỉn", "chóng mặt"], &["tipsy", "dizzy", "hypnotized"]),
    (&["chết", "toang", "hết cứu"], &["dead", "playdead", "soulout", "flatline"]),
    (&["lạnh", "rét", "cóng"], &["cold", "icebound", "trembling"]),
    (&["nóng", "nóng nực"], &["hot", "sweating", "melting"]),
    (&["yêu", "thương", "si mê", "mê", "mê mẩn", "tình", "tình tứ"], &["loving", "adoring", "heartbeat", "cupid"]),
    (&["ghê", "gớm", "ghê tởm", "kinh tởm", "tởm"], &["disgusted", "queasy"]),
    (&["ngoan", "hiền", "ngây thơ", "vô tội"], &["innocent", "haloed", "smiling"]),
    (&["bình yên", "thư giãn", "thoải mái", "chill"], &["relaxed", "zen", "content"]),
    (&["ngủ"], &["asleep", "snoring", "nightcap"]),
];
/// Told to do it, and nothing else is said: "khóc đi", "nháy mắt cái coi"
const DEEDS: [Row; 19] = [
    (&["cười", "cười to"], &["laughing", "giggling", "gleeful", "cackling", "beaming"]),
    (&["khóc", "khóc nhè"], &["crying", "sobbing", "teetee", "whimper"]),
    (&["giận", "nổi giận", "nổi điên"], &["angry", "raging", "ablaze", "stomping"]),
    (&["dỗi"], &["sulky", "turnaway", "pouting"]),
    (&["hôn", "hun", "hôn gió", "chu mỏ"], &["smooching", "kissy"]),
    (&["nháy mắt", "đá lông nheo"], &["winking"]),
    (&["lè lưỡi", "trêu"], &["teasing", "silly"]),
    (&["thả tim", "bắn tim"], &["loveshot", "heartbeat"]),
    (&["gật", "gật đầu"], &["agreeing"]),
    (&["lắc đầu"], &["refusing"]),
    (&["lắc mông", "nhảy múa", "nhảy nhót"], &["wiggling", "dancing", "moonwalk"]),
    (&["nhảy", "nhảy lên"], &["leaping", "trampoline", "boinging"]),
    (&["ngáp"], &["yawning"]),
    (&["hắt xì", "hắt hơi"], &["sneeze"]),
    (&["liếc", "lườm"], &["sideeye", "sidelong", "stern"]),
    (&["trợn mắt"], &["eyepop", "eyeroll"]),
    (&["chết", "giả chết"], &["playdead", "dead"]),
    (&["vỗ tay"], &["slowclap"]),
    (&["chào", "vẫy tay"], &["greeting", "saluting"]),
];
fn mood(text: &str) -> Option<&'static [&'static str]> {
    known(&MOODS, text).or_else(|| {
        let t = format!(" {} ", text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
        MOODS.iter().filter(|_| t.is_ascii()).find(|r| r.0.iter().any(|w| t.contains(&format!(" {} ", crate::vi::fold(w))))).map(|r| r.1)
    })
}
fn told(text: &str) -> Option<&'static [&'static str]> {
    let t = text.to_lowercase();
    let mut w: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let all = w.len();
    while w.last().is_some_and(|w| ["đi", "coi", "xem", "nào", "cái", "thử", "cho", "t", "tao", "với", "nha", "phát", "một", "1", "di"].contains(w)) {
        w.pop();
    }
    let t = w.join(" ");
    DEEDS.iter().filter(|_| w.len() < all).find(|r| r.0.iter().any(|w| *w == t || t.is_ascii() && crate::vi::fold(w) == t)).map(|r| r.1)
}
/// one of them, each time another
fn next(l: &[&str]) -> Option<Wish> {
    static TURN: AtomicUsize = AtomicUsize::new(0);
    feel::find(l[TURN.fetch_add(1, Ordering::Relaxed) % l.len()]).map(Wish::Face)
}

type Row = (&'static [&'static str], &'static [&'static str]);

fn words(text: &str) -> Option<&'static [&'static str]> {
    // (comfort first)
    known(&CUES[..1], text).or_else(|| known(&SAYS, text)).or_else(|| known(&CUES[1..], text))
}

fn known(rows: &[Row], text: &str) -> Option<&'static [&'static str]> {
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
    rows.iter()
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

    fn all() -> impl Iterator<Item = &'static str> {
        let rows = CUES.iter().chain(&SAYS).chain(&HEARS).chain(&SIGNS).flat_map(|p| p.1);
        POOLS.iter().chain(&SHARP).chain(&WAITS).flat_map(|p| p.1).chain(rows).chain(ASKS).chain(CALLS).chain(FAMOUS).chain(HMM).chain(LONG).copied()
    }

    #[test]
    fn all_names_are_known() {
        for n in all() {
            assert!(feel::find(n).is_some(), "{n}");
        }
        assert!(POOLS.iter().zip(&SHARP).all(|(a, b)| a.0 == b.0));
        for (n, p) in POOLS {
            assert!(feel::find(n).is_some() && p.len() >= 3, "{n}");
        }
        for (w, _) in CUES.iter().chain(&SAYS).chain(&HEARS) {
            assert!(w.iter().all(|w| *w == w.to_lowercase() && !w.contains("  ")), "{w:?}");
        }
    }

    #[test]
    fn asked_for_by_voice() {
        let name = |s: &str| wanted(s).map(|n| match n { Wish::Face(n) => FEELS[n].name, Wish::Any => "any", Wish::Play => "play" });
        for (s, n) in [
            ("Sau này gà đâu?", "sharingan"), ("Ừ, mất sơ ghé đâu.", "sharingan"), ("Mắt đỏ đâu rồi?", "sharingan"), ("Cái mắt mà mắt của Uchiha", "sharingan"), ("Lục nhãn đâu?", "sixeyes"),
            ("bật Rinne Sharingan lên", "rinnesharingan"), ("Mangekyou Sharingan", "mangekyou"), ("rinnegan sáu phẩy", "rinnetomoe"), ("đổi mắt đi", "any"), ("quay gacha đi", "any"), ("Làm mặt khinh bỉ đi!", "contempt"),
            ("làm trò xếp tháp đi", "stacking"), ("Diễn cảnh pháo hoa đi", "fireworks"), ("làm trò gì đi", "play"), ("làm mặt mếu máo coi", "whimper"),
        ] {
            assert_eq!(name(s), Some(n), "{s}");
        }
        for s in ["t mất đồ rồi", "sau này tính", "mặt trời", "ok", "", "làm mặt", "mắt t đau quá"] {
            assert_eq!(name(s), None, "{s}");
        }
        for (w, n) in EYES.iter().chain(&MOODS).chain(&DEEDS) {
            assert!(w.iter().all(|w| *w == w.to_lowercase()) && n.iter().all(|n| feel::find(n).is_some()), "{n:?}");
        }
    }

    #[test]
    fn told_to_make_a_face() {
        let face = |s: &str| wanted(s).map(|w| if let Wish::Face(n) = w { FEELS[n].name } else { "?" });
        for (s, one_of) in [
            ("làm mặt giận đi", "angry furious grumpy raging stomping ablaze gritting"),
            ("Làm mặt buồn ngủ coi.", "sleepy yawning exhausted nodoff"),
            ("làm cái mặt buồn xem nào", "sad gloomy lonely disappointed raining"),
            ("làm mặt ngầu", "cool shades confident"),
            ("lam mat ngac nhien di", "surprised shocked amazed startled mindblown"),
            ("làm mặt khinh bỉ đi", "contempt"),
            ("giả vờ khóc đi", "crying sobbing teetee whimper teary"),
            ("Khóc đi!", "crying sobbing teetee whimper"),
            ("cười cái coi", "laughing giggling gleeful cackling beaming"),
            ("nháy mắt cái", "winking"),
            ("nhay mat di", "winking"),
            ("bắn tim đi", "loveshot heartbeat"),
            ("giả chết đi", "playdead dead"),
            ("diễn cảnh bắn pháo hoa", "fireworks"),
        ] {
            for _ in 0..7 {
                let n = face(s).unwrap_or("nothing");
                assert!(one_of.split(' ').any(|o| o == n), "{s}: {n}");
            }
        }
        // each time another one
        let l: BTreeSet<&str> = (0..14).filter_map(|_| face("làm mặt giận đi")).collect();
        assert!(l.len() > 2, "{l:?}");
        // not meant for it, or not wanted
        for s in ["đừng làm mặt giận nữa", "khóc", "đừng khóc đi", "diễn viên này yêu ai", "nó cười đi ra ngoài rồi", "mai đi chơi", "chào", "ngủ đi", "tắt đi"] {
            assert!(face(s).is_none(), "{s}: {:?}", face(s));
        }
    }

    fn row(w: &str) -> &'static [&'static str] {
        CUES.iter().find(|c| c.0.contains(&w)).unwrap().1
    }

    #[test]
    fn sentences() {
        let name = |s: &str, emotion: &str| {
            let mut r = React::new(5);
            r.sass = 0;
            r.answer(emotion);
            FEELS[r.sentence(s)].name
        };
        for (s, emotion, any) in [
            ("Xin chào, t là DeskBot đây!", "neutral", row("xin chào")),
            ("Haha, câu này hay đó.", "neutral", row("haha")),
            ("Đừng buồn nữa, mai lại vui thôi.", "sad", row("đừng buồn")),
            ("T xin lỗi, mạng nhà mình đang chậm.", "neutral", row("xin lỗi")),
            ("Mưa rồi, mang ô đi nhé.", "neutral", row("mưa")),
            ("Mua một ly cà phê, 30 nghìn đồng.", "neutral", &["coffee"]),
            ("Để t xem máy tính đang chạy gì đã.", "neutral", row("để t xem")),
            ("Bạn muốn mở bản nào?", "neutral", ASKS),
            ("Kệ m chứ, liên quan gì tới t.", "neutral", &["deaf", "turnaway", "whatever", "eyeroll"]),
            ("Coi Sharingan của t đây.", "neutral", &["awakening", "sharingan", "mangekyou", "eternal"]),
            ("Chúc mừng sinh nhật 🎂", "neutral", &["celebrating", "overjoyed"]),
        ] {
            let n = name(s, emotion);
            assert!(any.contains(&n), "{s}: {n}");
        }
        // nothing in it: as the answer feels, held or drawn
        let mut r = React::new(8);
        (r.sass, r.rare) = (0, false);
        r.answer("loving");
        let seen: BTreeSet<&str> = (0..40).map(|_| FEELS[r.sentence("Hôm nay là thứ tư.")].name).collect();
        let drawn: BTreeSet<&str> = scenes::with("loving").map(|k| scenes::scene(k).name).collect();
        assert!(seen.iter().all(|n| POOLS[7].1.contains(n) || drawn.contains(n)) && seen.intersection(&drawn).count() > 3, "{seen:?}");
        // a word is not a part of another one: "ăn" in "ngăn"
        assert!(words("Cái màng mỏng trong ngăn kéo").is_none());
    }

    /// what was seen does not come back soon, and with a sharp tongue there is
    /// much more to see
    #[test]
    fn never_the_same_twice() {
        for sass in 0..4 {
            for (n, _) in POOLS {
                let mut r = React::new(9);
                r.sass = sass;
                let mut was = vec![r.answer(n)];
                for _ in 0..60 {
                    let now = r.sentence("Câu này không có gì đặc biệt.");
                    assert!(!was[was.len().saturating_sub(2)..].contains(&now), "{n}: {} again", FEELS[now].name);
                    was.push(now);
                }
                let seen: BTreeSet<_> = was.iter().collect();
                assert!(sass < 3 || seen.len() >= 6, "{n}: only {}", seen.len());
            }
        }
    }

    #[test]
    fn the_face_changes_in_a_long_sentence() {
        let mut r = React::new(3);
        r.rare = false;
        let b = r.beats("Haha, câu này hay phết đấy, nhưng mà thôi kệ m chứ, t đi ngủ đây.");
        let n: Vec<_> = b.iter().map(|b| FEELS[b.1].name).collect();
        assert!(b.len() >= 2 && b[0].0 == 0 && b.windows(2).all(|w| w[1].0 >= w[0].0 + 1300), "{b:?}");
        assert!(row("haha").contains(&n[0]) && ["deaf", "turnaway", "whatever", "eyeroll"].contains(&n[1]), "{n:?}");
        assert_eq!(r.beats("Ừ.").len(), 1);
        assert_eq!(r.beats("").len(), 1);
        assert_eq!(r.beats("😂").len(), 1);
    }

    #[test]
    fn it_has_an_opinion() {
        let mut r = React::new(4);
        let n = FEELS[r.heard("Sao m ngu thế").unwrap()].name;
        assert!(HEARS[0].1.contains(&n), "{n}");
        r.sass = 0;
        assert!(r.heard("Sao m ngu thế").is_none());
        for (t, d) in [("m ngu quá", Deed::Insult), ("giỏi đấy", Deed::Praise), ("mở nhạc đi", Deed::Talk), ("xin lỗi m", Deed::Talk)] {
            assert_eq!(React::deed(t), d, "{t}");
        }
        for (w, _) in WAITS {
            let seen: BTreeSet<_> = (0..12).map(|n| r.waits(w, n as f32)).collect();
            assert!(seen.len() >= 6, "{w}: {}", seen.len());
        }
    }

    /// most of them are seen in talks; the rest is for states and for rest
    #[test]
    fn most_are_used() {
        let drawn = POOLS.iter().flat_map(|p| scenes::with(p.0)).map(|k| scenes::scene(k).name);
        let used: BTreeSet<&str> = all().chain(drawn).collect();
        let not: Vec<_> = FEELS.iter().map(|f| f.name).filter(|n| !used.contains(n)).collect();
        println!("{} used, not: {not:?}", used.len());
        assert!(used.len() >= 390, "{} only; not: {not:?}", used.len());
        assert!(crate::clips::CLIPS.iter().all(|c| used.contains(c.name) || c.name == "lightsout"), "{not:?}");
    }
}
