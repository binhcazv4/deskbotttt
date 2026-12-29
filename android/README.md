# DeskBot cho OnePlus Ace 6

Một cái đầu nhỏ ló ra từ cạnh màn hình, nằm trên mọi ứng dụng. Chạm để nói chuyện (nó đang nói mà chen vào thì nó im và nghe), chạm hai cái để gõ thay vì nói, giữ để nói rồi thả để gửi, kéo để đổi chỗ (thả ra thì nó bám vào cạnh gần nhất). Đang nói chuyện mà vuốt nhanh nó ra cạnh nó đang bám thì nó im và chui vào mép. Điện thoại nằm ngang thì nó tự ẩn.

Phần chính là Rust (`native/`), Java chỉ là lớp vỏ mỏng để gọi hệ thống Android. Không dùng Gradle, quyền trợ năng chỉ tự bật trong lúc bấm hộ.

## Mắt

Mắt thường không có con ngươi. Có 421 biểu cảm (`native/src/feel.rs`): 130 kiểu giữ nguyên dáng, 56 kiểu có động tác riêng (`clips.rs`: khinh bỉ, chửi bậy, nổ tung, đuổi ruồi, giả chết...), 12 kiểu mắt nổi tiếng có màu và chảy được từ dạng này sang dạng khác (`sigil.rs`: Sharingan, Rinnegan, Lục Nhãn...), 223 cảnh diễn vẽ bằng nét (`signs.rs` ký hiệu, `shows.rs` cảnh nhỏ, `acts.rs` trò: pháo hoa, né búa, đếm cừu, hít đất, đĩa bay...). Cái nào hiện ra do `react.rs` chọn: theo từ trong câu, theo cảm xúc của câu trả lời, theo câu người dùng vừa nói, không lặp lại trong 14 lần gần nhất, câu dài thì đổi mặt giữa câu.

Cài đặt đổi bằng lời hoặc `test conf`:

| Khoá | Ý nghĩa |
|---|---|
| `random` 0-1 | cho sự ngẫu nhiên có tiếng nói (mặc định 1), xem dưới |
| `hears` 0-20 | lúc nghe: 0 ngẫu nhiên (mặc định), 5 chăm chú, 6 nhún nhảy, 7 dịu, 8 hờn dỗi, 9 buồn ngủ, 10 vểnh tai, 11 hút tiếng, 12 gợn sóng, 13 chống cằm, 14 dí sát, 15 bắp rang, 16 thám tử, 17 ghi chép, 18 tai nghe, 19 phán xét, 20 hai đứa; 1-4 là kiểu cũ |
| `skin` | hoá thân: `auto` (mặc định, lúc rảnh tự biến vài giây như một cảm xúc) hoặc `none` |
| `talks` 0, 1, 3, 4 | mắt lúc nói: 0 ngẫu nhiên (mặc định), 1 vươn và hụp, 3 tách ba vạch, 4 khép mở |
| `hints` 0-2 | tự để ý rồi nhắc bằng chữ, không ra tiếng (mặc định 1, nhiều nhất 10 lần một ngày), xem "Tự để ý" |
| `voice` 0-1 | nói với nó thì nó trả lời ra tiếng (1) hay chỉ hiện chữ (0) |
| `cut` 0-1 | nó đang nói mà người dùng nói chen thì im và nghe (mặc định 1); 0: chỉ ngắt được bằng cách chạm |
| `recap` 0-1 | nhớ mấy câu cuối của lần nói chuyện trước (mặc định 1), chỉ nằm trong máy |
| `stay` 1-6 | chữ trong bong bóng ở lại lâu gấp mấy lần (mặc định 1) |
| `mutter` 0-1 | lúc rảnh tự nói bằng chữ, ngày vài lần, không ra tiếng (mặc định 0) |
| `sass` 0-3 | độ láo của nét mặt và lời nói (mặc định 3) |
| `lively` 0-2 | lúc rảnh nghịch nhiều hay ít (1: một hai phút một trò, vẫn nhỏ; 2: liên tục) |
| `dark_talk` 0-1 | tắt màn hình vẫn nói chuyện tiếp (mặc định 1) |
| `city` | nơi ở, cho thời tiết |
| `tell_apps` | app nào có thông báo thì báo ngay |

Nó là thú cưng (`pet.rs`): vuốt chậm thì thích, chạm liên tục 4 lần thì cáu dần tới nổ tung, lắc thì chóng mặt, ném mạnh thì hờn; pin là cái bụng của nó. Tâm trạng là ba con số, chỉ tính lại khi có việc, không có đồng hồ nào chạy.

**Ngẫu nhiên** (`luck.rs`), có tính tâm trạng, giờ giấc, và không trùng lần trước: kiểu nghe, kiểu nói, gật/nhướn mày/ngáp khi nghe lâu, kiểu thức dậy và đi ngủ, kiểu chờ (năm kiểu giọt nước, xen với mặt), phản ứng khi bị chọc. Mỗi ngày mắt có màu hoặc dáng khác, 12 ngày một vòng. Mắt hiếm tự hiện theo tỉ lệ (Sharingan 22% tới Rinne Sharingan 1%), nó nhớ đã gặp con nào (`album`).

**Lúc không làm gì nó luôn nhỏ.** Trò lúc rảnh (`island.rs`, `Trick`) diễn ngay ở cỡ nhỏ: nháy đôi, nháy một mắt, một nét mặt, mắt hiếm, lặn vào mép rồi hé một mắt, bò dọc mép, thõng một sợi dài xuống rồi bật lại, tách một đứa con. Có app toàn màn hình thì thôi. Nó chỉ to ra khi được gọi, bị chạm hoặc có việc cần báo (và khi `mutter` bật).

**Hoá thân** (`skins.rs`): mèo, chó, Venom, Among Us, ma Boo, slime, cáo chín đuôi, thỏ, ếch, cú, bạch tuộc, rồng con, Vô Diện, Kirby, và 28 con tự nghĩ ra (`zoo.rs`: thú, cây cỏ, tinh linh nhỏ). Thân luôn đen, mắt trắng, chỉ thêm tai, đuôi, miệng và vài chấm màu. Nó bẹp xuống rồi bật nhảy lên thành con mới. Là một kiểu cảm xúc chứ không phải bộ đồ: tự chọn theo tâm trạng, hiện 6-10 giây rồi trở lại hai con mắt; chọc quá thì thành Venom 7 giây; "biến thành mèo đi" thì 12 giây. Bảo làm mặt gì thì nó làm mặt đó, mỗi lần một kiểu: "làm mặt giận đi", "khóc đi coi", "nháy mắt cái" (`react.rs`). Lúc nghĩ vẫn là hai giọt nước như cũ.

**Thân cao su** (`gum.rs`): một miếng cao su dẻo, là lưới 216 tam giác nhớ dáng cũ (neo-Hookean, XPBD, tính bốn tam giác một lúc bằng NEON). Kéo khỏi mép thì nó dính lại, dãn thành cổ dài rồi bật về rung rung; ném vào mép thì bẹp dựng lên rồi nảy ra; vuốt thì lún. Không đứt, không chảy giọt. Nó tính theo thân đang di chuyển và chỉ thấy tốc độ đổi, nên tay nhanh mấy cũng không nhàu. Chỉ tính khi có tay chạm vào; động tác lặp lại được thì dựng sẵn thành phim (`goo_films.rs`, `goo.bin`): chọc, bẹp rồi bật, kéo bong bóng ra, thõng sợi, sôi, trĩu, xúc tu.

Lúc rảnh, mắt là ảnh vẽ sẵn một lần bằng GPU rồi giao cho hệ thống hiển thị, nên không vẽ khung nào. Lúc nghe, nói hoặc bị kéo thì GPU vẽ trực tiếp. Xong 10 giây thì trả lại bộ nhớ GPU.

## Nghe

Micro mở theo kiểu "gọi thoại", vì trên Ace 6 chỉ kiểu này có khử ồn và khử tiếng loa của máy. Đổi bằng cài đặt `mic`: `clean` (mặc định) hoặc `raw`. Nơi ồn thì giữ ngón tay để nói rồi thả.

**Nói chen** (`ears.rs`): đang nói thì micro vẫn mở, nhưng không gửi gì đi. Máy học xem tiếng loa lọt vào micro bao nhiêu, riêng từng dải âm (học lại khi đổi âm lượng hay tai nghe), nghe thấy ai nói to hơn mức đó thì nhỏ tiếng trước, người ta nói tiếp thì im hẳn và gửi luôn từ chữ đầu tiên. Lỡ nhầm (không ai nói, hoặc nghe lại chính lời mình) thì lần sau khó tính hơn. Tiếng xe, quạt, còi kêu đều đều thì bỏ qua. Chạm vẫn ngắt được như cũ. Không thích thì "đừng nghe lúc đang nói nữa".

**Tạm biệt**: "thôi t đi ngủ đây", "ok cảm ơn" thì nó chào rồi nghỉ, không chờ nghe tiếp.

**Vuốt vào cạnh** (`Place::flicked`, `Island::dive`, `away` trong `face.rs`): nó đang nghe, nghĩ, nói hay hiện bong bóng mà bị vuốt ra cạnh (hơn 14 dp, nhanh hơn 100 dp một giây, ngang nhiều hơn dọc) thì im ngay, đóng mic, chui khuất vào mép rồi hé một mắt; chỗ ở không đổi. Câu trả lời máy chủ gửi tới sau đó cũng bỏ, tới khi được hỏi lại. Đang ghi chép thì là xong, chữ vẫn còn. Kéo chậm, kéo lên xuống hay kéo sang bên kia vẫn chỉ là dời chỗ.

`test heard` cho xem những câu cuối máy chủ nghe được, độ to, độ ồn và việc DeskBot đã làm. Chỉ nằm trong bộ nhớ.

## Dùng máy chủ giọng nói cho hết

Máy chủ (xiaozhi.me, dòng máy và ngôn ngữ do người dùng chọn trên đó) cho nghe, nghĩ, nói và nhìn. Ở đây dùng thêm:

- **Mắt** (`eye.rs`, `Look.java`): "nhìn cái này đi", "đọc hộ t tờ này", "dịch cái menu": khung ngắm nhỏ hiện lên, rõ nét và tay yên thì tự chụp, chạm thì chụp ngay, chạm ra ngoài thì thôi. Lần đầu Android hỏi quyền camera. Ảnh gửi có mã hoá, không lưu lại. Mắt của máy chủ được dặn bằng tiếng Trung (hỏi tiếng Việt thì nó chỉ tả cảnh bằng tiếng Trung), nên nó trả lời đúng câu hỏi, bằng tiếng Việt. Nhìn màn hình điện thoại và màn hình máy tính cũng đi đường này.
- **Chia sẻ** (`Share.java`): trong app bất kỳ bấm Chia sẻ rồi chọn DeskBot (ảnh hoặc chữ), hoặc bôi đen chữ rồi chọn "Hỏi DeskBot": nói chuyện về nó, đọc chữ, dịch, giải bài, ghi lại, đặt nhắc, đưa sang máy tính. Nó nhớ thứ đó 30 phút cho câu hỏi sau. Chữ chỉ được đưa cho AI khi người dùng hỏi tới bằng giọng.
- **Đổi kiểu nói chuyện** (`roles.rs`): phiên dịch hai chiều, luyện tiếng Anh, từ vựng, kể chuyện, ru ngủ, đố vui, nối từ, đoán ý nghĩ, nhập vai, cà khịa, tranh luận, phỏng vấn thử, nghe tâm sự, đứng bếp, giảng bài, bói vui. Nói ("luyện tiếng Anh với t"), gõ, hoặc chạm nút dưới ô gõ; "thôi" thì trở lại như cũ, bỏ đó 40 phút cũng tự hết.
- **Nhớ lần trước** (`chat.rs`): vài câu cuối của lần nói chuyện trước đi kèm lần sau (dưới 2 ngày, không khi máy đang khoá, không có mật khẩu hay số thẻ); hỏi "hôm bữa t nói gì về..." thì nó tìm lại trong 80 câu gần nhất. "Xoá hết các lần nói chuyện đi" là xoá, "đừng nhớ lần trước nữa" là thôi hẳn.
- **Nghe lại giọng mình** (`self.talk`): "phát lại giọng t" thì loa phát đúng thứ máy chủ nghe được (gói Opus đã gửi đi), để biết nó điếc hay mic dở. Ba câu gần nhất, chỉ nằm trong RAM, hết cuộc nói chuyện là mất. "Đổi mic", "dùng mic sau lưng / tai nghe": khoá `mic_from`, đổi từ câu sau; mic đó bị rút thì điện thoại tự chọn.
- **Ghi chép** (`scribe.rs`): "ghi chép đi" rồi cứ nói (bài giảng, cuộc họp, ý tưởng), mỗi câu thành chữ, không ai trả lời. Chạm vào nó, nói "dừng ghi", hay im 90 giây là xong; "xoá câu vừa rồi", "xuống dòng" cũng hiểu. Nằm trong ghi chú, vừa nói vừa cất, mất mạng một lát thì tự nối lại; xong thì mời nói chuyện về nó, nhờ Claude trên máy tính tóm tắt, hay đưa sang máy tính. **"T đọc m gõ"**: chữ vào thẳng cửa sổ đang mở trên máy tính (chạm một lần cho phép, đổi cửa sổ thì hỏi lại; không bao giờ bấm Enter).
- **Bảo nó nghỉ**: "tắt mày đi", "đi ngủ đi", "im đi": nó chào một câu, đóng mic, nằm im nửa tiếng (chạm là dậy). Tắt nhạc, tắt đèn, tắt máy tính thì vẫn là chuyện khác.
- **Nói thay vì gõ**: nút "Nói" cạnh ô gõ, nói câu nào chữ hiện câu đó; lúc này AI không trả lời và không dùng được công cụ nào.

## Tự để ý

`wits.rs`, không có gì chạy ngầm: nó chỉ được hỏi lúc mở khoá, lúc có chuyện (cắm sạc, tai nghe, Wi-Fi, thông báo) và lúc mặt đang thức sẵn. Mọi thứ học được nằm trong máy.

- **Buổi sáng**, lần mở khoá đầu: ngủ được bao lâu, lịch, nhắc việc, thời tiết, có mưa thì nhắc áo mưa.
- **Sắp tới hẹn** trong lịch: nhắc, có địa điểm thì chạm một cái là chỉ đường.
- **Tin nhắn có hẹn giờ** ("mai 8h cà phê nhé"): chạm một cái là đặt nhắc.
- **Vắng lâu mới mở máy**: ai gọi nhỡ, ai nhắn.
- **Đêm**: pin yếu mà chưa cắm sạc, thức khuya mà báo thức sắp réo, mọi hôm có đặt báo thức mà hôm nay quên; ban ngày thì dán mắt 1 tiếng rưỡi liền.
- **Thói quen**: việc nhờ nó ba hôm cùng giờ, hoặc cứ sau một sự kiện lại nhờ, thì nó xin từ nay tự làm (vẫn hiện thẻ cho xem trước). Nếu cho quyền "xem app nào hay dùng" trong app DeskBot thì cắm tai nghe, về nhà, cắm sạc là nó mời mở đúng app hay mở; ba lần không thèm thì thôi hai tuần.
- **Về nhà** (nhận ra bằng khoá SSH của máy ở nhà): máy tính đang tắt thì mời bật.

Bong bóng ghi "chạm t" thì chạm là làm; không chạm thì tự biến mất.

**Trí nhớ** (`mind.rs`): bảo nó nhớ gì thì nó nhớ mãi, lần nói chuyện nào cũng biết. Mật khẩu, số thẻ... thì chỉ nằm trong máy, hỏi lại thì hiện lên màn hình chứ không gửi cho máy chủ giọng nói.

**Gõ** (`orders.rs`): chạm đúp vào nó rồi gõ. Điện thoại tự hiểu tại chỗ, không cần mạng, trả lời bằng chữ, không ra tiếng: "nhắc t 15h họp", "hẹn giờ 5 phút luộc trứng", "mở zalo", "bật đèn pin", "tắt wifi", "độ sáng 40", "gọi mẹ", "nhắn mẹ là con về muộn", "nghe bài lạc trôi", "chỉ đường tới hồ gươm", "nhớ xe để tầng B2" rồi "xe để đâu", "dịch cái này" (mở camera), "màn hình này báo lỗi gì", "kể chuyện ma", "mai mưa không", "có gì mới", "15% của 230k"... Nhiều việc một câu: "tắt wifi rồi mở zalo". Hẹn làm: "30 phút nữa dừng nhạc", "23h tắt wifi". Làm một lúc rồi thôi: "im lặng 1 tiếng", "nghe nhạc 30 phút". Theo việc xảy ra: "khi cắm sạc thì bật tiết kiệm pin", "khi về nhà nhắc t tưới cây" (chỉ lần tới; "mỗi khi" thì lần nào cũng vậy). Lặp lại: "nhắc t mỗi 2 tiếng uống nước" (khuya thì im), "nhắc t ngày 5 hàng tháng đóng tiền nhà", "báo thức 6h từ thứ hai đến thứ sáu". Bắt đầu bằng "máy tính" thì câu đó được giao cho `island` trên PC ("máy tính tắt tiếng"). Câu nào không hiểu thì hỏi Claude trên PC qua SSH (`island think`, dùng gói Claude của chính chủ máy); Claude không có công cụ nào, muốn làm gì thì chỉ được trả về một câu lệnh như trên. Máy chủ giọng nói không nhận chữ gõ.

## Việc trên điện thoại

- **Tóm tắt ngày** (`self.brief`), **tính cho đúng** (`self.exact`: phép tính, đổi đơn vị, âm lịch, đếm ngày), **dùng máy bao lâu, app nào tốn pin, chính nó tốn bao nhiêu** (`self.phone.usage`; pin lấy từ `dumpsys batterystats --usage`, từ lần sạc đầy gần nhất).
- **Đang ở đâu** (`self.phone.where`, `Where.java`): hỏi mới xem, một lần rồi thôi; định vị đang tắt thì bật vài giây rồi tắt lại. Tên đường do bộ tra địa chỉ của Android trả về; không có thì mở bản đồ.
- **Tự lướt** (`self.phone.screen` auto): "lướt TikTok hộ t", "tự lướt 20 giây một lần", "lướt fb 10 phút". Dừng khi chạm vào nó, sang app khác, tắt màn hình, hết giờ (mặc định 20 phút). Tay m vừa lướt thì nó đếm lại từ đầu, không giành.

- **Internet** (`web.rs`): tìm qua Bing RSS (dự phòng Wikipedia), đọc trang, thời tiết Open-Meteo, tin Google News. Không cần khoá. Không mở địa chỉ trong mạng nhà.
- **Ghi chú, nhắc việc, tự động** (`notes.rs`): nằm trên điện thoại. Giờ nói sao cũng hiểu ("thứ sáu tuần sau 7h tối"). Android đánh thức app đúng lúc cần, không có gì chạy ngầm. Việc tự động chạy theo giờ hoặc theo sự kiện (cắm/rút sạc, tai nghe, pin yếu, mở khoá buổi sáng, về nhà, có thông báo của ai đó), được xem và chạm một lần lúc tạo.
- **Công tắc, danh bạ, gọi, SMS, lịch, thông báo, bấm hộ** (`phone.rs`, `More.java`, `Ring.java`, `Reach.java`). Gọi, nhắn, trả lời và mọi nút kiểu gửi/mua/xoá đều phải chạm xác nhận; nút vô hại ("Chuyển đến vị trí của bạn", "Rút gọn") thì bấm luôn, nút không có tên chỉ hỏi khi trong ô chữ đang có gì đó. Thiếu quyền nào thì lúc cần Android hỏi ngay tại chỗ (`Ask.java`).
- **Quyền trợ năng** (`Reach.java`) chỉ bật lúc đang bấm hộ, 25 giây sau tự tắt (lúc tự lướt thì bật suốt). Ảnh màn hình được đọc và thu nhỏ ngay trên CPU: để thư viện vẽ của Android làm thì nó mở GPU và giữ 20 MB mãi. Không đọc, không bấm trong app ngân hàng, ví, mật khẩu, hộp thoại xin quyền; không gõ vào ô mật khẩu.
- **ADB** (`Adb.java`): app nối vào adbd của chính máy (cổng 5555) bằng khoá nằm trong kho khoá của Android. Lần đầu bấm "Nối gỡ lỗi" trong app rồi chọn "Luôn cho phép". Sau khi khởi động lại, app bật gỡ lỗi không dây một lát để mở lại cổng rồi tắt.
- **Tắt màn hình vẫn nói** (`Stay.java`): dịch vụ nền loại micro, chỉ sống trong lúc nói chuyện. Lúc khoá chỉ làm được: nhạc, đèn, âm lượng, báo thức, internet, thêm ghi chú.

## Claude Code

DeskBot thấy mọi phiên Claude Code trên máy tính, kể cả phiên tự mở trong terminal (`pc/claude/terminals.py` đọc bản ghi trong `~/.claude`). Gửi lời nhắn vào phiên trong terminal thì phải chạm xác nhận, rồi PC dán vào đúng cửa sổ đó và bấm Enter; không gửi được dòng bắt đầu bằng `!`, `/`, `#`. Phiên đang hỏi thì trả lời trên máy tính. "Làm tiếp" (`continue`) mở bản sao của đúng phiên được gọi tên.

## Điều khiển máy khác

PC đi qua `pc/j2-pc-agent` (khoá SSH chỉ chạy được agent này). V50S và J2 là shell root. Điện thoại có khoá SSH riêng và ghim khoá của từng máy.

Luật nằm trong `src/guard.rs` và `native/src/act.rs`, do điện thoại giữ chứ không phải AI:

- Lệnh chỉ xem: chạy ngay.
- Lệnh thay đổi gì đó: hiện nguyên văn trên thẻ ở cuối màn hình, chờ chạm.
- Lệnh nguy hiểm: phải giữ 2 giây.
- Điện thoại đang khoá: không chạy gì.

DeskBot tự đổi được cài đặt của nó (`native/src/own.rs`), trừ các luật trên và địa chỉ các máy.

## Build, cài, ghép

GitHub Actions build và chạy thử trên máy ảo mỗi lần push lên nhánh `ace6`. APK được ký ở máy này, khoá ký nằm trong `~/.config/deskbot-android` (nhớ sao lưu, mất khoá là phải gỡ app cài lại).

```sh
android/watch.sh                       # chờ lượt build mới nhất
android/install.sh                     # tải, ký, cài qua adb
android/pair.sh pc "ĐỊA_CHỈ_NHÀ ĐỊA_CHỈ_TAILSCALE"
android/pair.sh v50s "ĐỊA_CHỈ" LỆNH_SSH_TỚI_V50S
android/pair.sh j2 "ĐỊA_CHỈ" ssh j2
android/pair.sh                        # hỏi xem điện thoại có tới được các máy không
```

Lần đầu trên điện thoại: chọn DeskBot làm trợ lý mặc định và cho phép hiện trên ứng dụng khác. Chạm lần đầu sẽ hiện mã 6 số, nhập mã đó ở xiaozhi.me.

## Kiểm tra

```sh
cd android/native && cargo test        # có cả thử với sshd thật, bỏ qua nếu máy không có
adb shell dumpsys activity service org.cheip.deskbot/.Brain test event headphones   # như thể vừa có chuyện đó
adb shell dumpsys activity service org.cheip.deskbot/.Brain test write 12*3         # như thể vừa gõ
adb shell dumpsys activity service org.cheip.deskbot/.Brain test conf trace 1       # rồi "test heard": máy chủ gửi về những gì
adb shell dumpsys activity service org.cheip.deskbot/.Brain test see "$(base64 -w0 a.jpg)" có gì   # máy chủ thấy gì trong ảnh, trả lời nằm trong logcat
adb shell dumpsys activity service org.cheip.deskbot/.Brain test ear FILE   # máy chủ nghe ra gì từ một bản ghi (16 kHz, 16 bit), không phát gì, không cất gì
adb shell dumpsys activity service org.cheip.deskbot/.Brain              # trạng thái
adb shell dumpsys activity service org.cheip.deskbot/.Brain face SPEAKING
adb shell dumpsys activity service org.cheip.deskbot/.Brain test conf hears 2
```

`android/try.sh look|hands|talk|cards|eyes` chỉ chạy trên máy ảo. Máy chủ giọng nói trong bài thử là giả (`native/src/mock.rs`), không bao giờ gọi máy chủ thật.

## Điều cần biết về ColorOS

- Hệ thống đóng băng tiến trình của trợ lý khoảng 5 giây sau lần chạm cuối, trừ khi app có một cửa sổ nổi thường đang hiện. Vì vậy đầu DeskBot là cửa sổ nổi, không phải lớp phủ của trợ lý.
- Cửa sổ nổi có cờ "không nhận chạm" bị hệ thống làm mờ. Ở đây dùng cửa sổ không có ảnh và vùng chạm rỗng.
- Android không cho ứng dụng khác nhận chạm ở chỗ nằm dưới một lớp của mình, kể cả chỗ trong suốt. Vì vậy lớp vẽ lúc thức luôn được cắt sát cái đầu và bong bóng (`island.rs`, `clip`).
- Trong ứng dụng Cài đặt và hộp thoại xin quyền, Android tự ẩn mọi cửa sổ nổi, nên ở đó không thấy DeskBot.
- Cửa sổ có độ nổi (elevation) làm lệch các lớp treo dưới nó, nên phải đặt bằng 0.
