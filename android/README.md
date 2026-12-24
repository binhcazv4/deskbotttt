# DeskBot cho OnePlus Ace 6

Một cái đầu nhỏ ló ra từ cạnh màn hình, nằm trên mọi ứng dụng. Chạm để nói chuyện, giữ để nói rồi thả để gửi, kéo để đổi chỗ (thả ra thì nó bám vào cạnh gần nhất). Điện thoại nằm ngang thì nó tự ẩn.

Phần chính là Rust (`native/`), Java chỉ là lớp vỏ mỏng để gọi hệ thống Android. Không dùng Gradle, không dùng quyền trợ năng.

## Mắt

Không có con ngươi. Có 130 biểu cảm (`native/src/feel.rs`), đổi theo cảm xúc của câu trả lời. Lúc nghe và lúc nói mắt chuyển động khác nhau, chọn bằng cài đặt `hears` và `talks`:

| Số | `hears`: lúc nghe | `talks`: lúc nói |
|---|---|---|
| 1 | giọt nước rung theo giọng | vươn và hụp theo tiếng (mặc định) |
| 2 | đổi sang xanh | |
| 3 | tròn to, nở theo giọng | tách ba vạch |
| 4 | nghiêng đầu, một to một nhỏ (mặc định) | khép mở như miệng |

Lúc rảnh, mắt là ảnh vẽ sẵn một lần bằng GPU rồi giao cho hệ thống hiển thị, nên không vẽ khung nào. Lúc nghe, nói hoặc bị kéo thì GPU vẽ trực tiếp. Xong 10 giây thì trả lại bộ nhớ GPU.

## Nghe

Micro mở theo kiểu "gọi thoại", vì trên Ace 6 chỉ kiểu này có khử ồn và khử tiếng loa của máy. Đổi bằng cài đặt `mic`: `clean` (mặc định) hoặc `raw`. Micro đóng trong lúc DeskBot nói; muốn ngắt lời thì chạm. Nơi ồn thì giữ ngón tay để nói rồi thả.

`test heard` cho xem những câu cuối máy chủ nghe được, độ to, độ ồn và việc DeskBot đã làm. Chỉ nằm trong bộ nhớ.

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
