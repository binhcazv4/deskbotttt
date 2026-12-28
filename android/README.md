# DeskBot cho OnePlus Ace 6

Một cái đầu nhỏ ló ra từ cạnh màn hình, nằm trên mọi ứng dụng. Chạm để nói chuyện, giữ để nói rồi thả để gửi, kéo để đổi chỗ (thả ra thì nó bám vào cạnh gần nhất). Điện thoại nằm ngang thì nó tự ẩn.

Phần chính là Rust (`native/`), Java chỉ là lớp vỏ mỏng để gọi hệ thống Android. Không dùng Gradle, quyền trợ năng chỉ tự bật trong lúc bấm hộ.

## Mắt

Mắt thường không có con ngươi. Có 198 biểu cảm (`native/src/feel.rs`): 130 kiểu giữ nguyên dáng, 56 kiểu có động tác riêng (`clips.rs`: khinh bỉ, chửi bậy, nổ tung, đuổi ruồi, giả chết...), 12 kiểu mắt nổi tiếng có màu và chảy được từ dạng này sang dạng khác (`sigil.rs`: Sharingan, Rinnegan, Lục Nhãn...). Cái nào hiện ra do `react.rs` chọn: theo từ trong câu, theo cảm xúc của câu trả lời, theo câu người dùng vừa nói, không lặp lại trong 14 lần gần nhất, câu dài thì đổi mặt giữa câu.

Cài đặt đổi bằng lời hoặc `test conf`:

| Khoá | Ý nghĩa |
|---|---|
| `random` 0-1 | cho sự ngẫu nhiên có tiếng nói (mặc định 1), xem dưới |
| `hears` 0-20 | lúc nghe: 0 ngẫu nhiên (mặc định), 5 chăm chú, 6 nhún nhảy, 7 dịu, 8 hờn dỗi, 9 buồn ngủ, 10 vểnh tai, 11 hút tiếng, 12 gợn sóng, 13 chống cằm, 14 dí sát, 15 bắp rang, 16 thám tử, 17 ghi chép, 18 tai nghe, 19 phán xét, 20 hai đứa; 1-4 là kiểu cũ |
| `skin` | hoá thân: `auto` (mặc định, lúc rảnh tự biến vài giây như một cảm xúc) hoặc `none` |
| `talks` 0, 1, 3, 4 | mắt lúc nói: 0 ngẫu nhiên (mặc định), 1 vươn và hụp, 3 tách ba vạch, 4 khép mở |
| `mutter` 0-1 | lúc rảnh tự nói bằng chữ, ngày vài lần, không ra tiếng (mặc định 0) |
| `sass` 0-3 | độ láo của nét mặt và lời nói (mặc định 3) |
| `lively` 0-2 | lúc rảnh nghịch nhiều hay ít (1: vài phút một trò, vẫn nhỏ) |
| `dark_talk` 0-1 | tắt màn hình vẫn nói chuyện tiếp (mặc định 1) |
| `city` | nơi ở, cho thời tiết |
| `tell_apps` | app nào có thông báo thì báo ngay |

Nó là thú cưng (`pet.rs`): vuốt chậm thì thích, chạm liên tục 4 lần thì cáu dần tới nổ tung, lắc thì chóng mặt, ném mạnh thì hờn; pin là cái bụng của nó. Tâm trạng là ba con số, chỉ tính lại khi có việc, không có đồng hồ nào chạy.

**Ngẫu nhiên** (`luck.rs`), có tính tâm trạng, giờ giấc, và không trùng lần trước: kiểu nghe, kiểu nói, gật/nhướn mày/ngáp khi nghe lâu, kiểu thức dậy và đi ngủ, kiểu chờ (năm kiểu giọt nước, xen với mặt), phản ứng khi bị chọc. Mỗi ngày mắt có màu hoặc dáng khác, 12 ngày một vòng. Mắt hiếm tự hiện theo tỉ lệ (Sharingan 22% tới Rinne Sharingan 1%), nó nhớ đã gặp con nào (`album`).

**Lúc không làm gì nó luôn nhỏ.** Trò lúc rảnh (`island.rs`, `Trick`) diễn ngay ở cỡ nhỏ: nháy đôi, nháy một mắt, một nét mặt, mắt hiếm, lặn vào mép rồi hé một mắt, bò dọc mép, thả một giọt rồi hút lại, tách một đứa con. Có app toàn màn hình thì thôi. Nó chỉ to ra khi được gọi, bị chạm hoặc có việc cần báo (và khi `mutter` bật).

**Hoá thân** (`skins.rs`): mèo, chó, Venom, Among Us, ma Boo, slime, cáo chín đuôi, thỏ, ếch, cú, bạch tuộc, rồng con, Vô Diện, Kirby. Thân luôn đen, mắt trắng, chỉ thêm tai, đuôi, miệng và vài chấm màu. Nó tan thành vũng rồi mọc lại thành con mới. Là một kiểu cảm xúc chứ không phải bộ đồ: tự chọn theo tâm trạng, hiện 6-10 giây rồi trở lại hai con mắt; chọc quá thì thành Venom 7 giây; "biến thành mèo đi" thì 12 giây. Lúc nghĩ vẫn là hai giọt nước như cũ.

**Chất lỏng** (`drips.rs`): đổi dáng, bị ném, bị kéo khỏi mép đều để lại giọt nước, giọt tự chạy về nhập lại; kéo ra khỏi mép thì dính thành sợi rồi đứt, đập vào mép thì bẹp và bắn nước.

Lúc rảnh, mắt là ảnh vẽ sẵn một lần bằng GPU rồi giao cho hệ thống hiển thị, nên không vẽ khung nào. Lúc nghe, nói hoặc bị kéo thì GPU vẽ trực tiếp. Xong 10 giây thì trả lại bộ nhớ GPU.

## Nghe

Micro mở theo kiểu "gọi thoại", vì trên Ace 6 chỉ kiểu này có khử ồn và khử tiếng loa của máy. Đổi bằng cài đặt `mic`: `clean` (mặc định) hoặc `raw`. Micro đóng trong lúc DeskBot nói; muốn ngắt lời thì chạm. Nơi ồn thì giữ ngón tay để nói rồi thả.

`test heard` cho xem những câu cuối máy chủ nghe được, độ to, độ ồn và việc DeskBot đã làm. Chỉ nằm trong bộ nhớ.

## Việc trên điện thoại

- **Internet** (`web.rs`): tìm qua Bing RSS (dự phòng Wikipedia), đọc trang, thời tiết Open-Meteo, tin Google News. Không cần khoá. Không mở địa chỉ trong mạng nhà.
- **Ghi chú, nhắc việc, tự động** (`notes.rs`): nằm trên điện thoại. Android đánh thức app đúng lúc cần, không có gì chạy ngầm. Việc tự động được xem và chạm một lần lúc tạo.
- **Công tắc, danh bạ, gọi, SMS, lịch, thông báo, bấm hộ** (`phone.rs`, `More.java`, `Ring.java`, `Reach.java`). Gọi, nhắn, trả lời và mọi nút kiểu gửi/mua/xoá đều phải chạm xác nhận.
- **Quyền trợ năng** (`Reach.java`) chỉ bật lúc đang bấm hộ, 25 giây sau tự tắt. Không đọc, không bấm trong app ngân hàng, ví, mật khẩu, hộp thoại xin quyền; không gõ vào ô mật khẩu.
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
adb shell dumpsys activity service org.cheip.deskbot/.Brain              # trạng thái
adb shell dumpsys activity service org.cheip.deskbot/.Brain face SPEAKING
adb shell dumpsys activity service org.cheip.deskbot/.Brain test conf hears 2
```

`android/try.sh look|hands|talk|cards` chỉ chạy trên máy ảo. Máy chủ giọng nói trong bài thử là giả (`native/src/mock.rs`), không bao giờ gọi máy chủ thật.

## Điều cần biết về ColorOS

- Hệ thống đóng băng tiến trình của trợ lý khoảng 5 giây sau lần chạm cuối, trừ khi app có một cửa sổ nổi thường đang hiện. Vì vậy đầu DeskBot là cửa sổ nổi, không phải lớp phủ của trợ lý.
- Cửa sổ nổi có cờ "không nhận chạm" bị hệ thống làm mờ. Ở đây dùng cửa sổ không có ảnh và vùng chạm rỗng.
- Android không cho ứng dụng khác nhận chạm ở chỗ nằm dưới một lớp của mình, kể cả chỗ trong suốt. Vì vậy lớp vẽ lúc thức luôn được cắt sát cái đầu và bong bóng (`island.rs`, `clip`).
- Trong ứng dụng Cài đặt và hộp thoại xin quyền, Android tự ẩn mọi cửa sổ nổi, nên ở đó không thấy DeskBot.
- Cửa sổ có độ nổi (elevation) làm lệch các lớp treo dưới nó, nên phải đặt bằng 0.
