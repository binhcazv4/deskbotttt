# DeskBot cho Galaxy J2 Prime SM-G532G

[Tải bản ARMv7](dist/DeskBot-J2.tar.gz?raw=true) · [Mã nguồn](dist/DeskBot-J2-source.zip?raw=true)
Bản thử cho Arch Linux ARMv7, kernel 3.18, fb0 RGBA 540×960 và j2-touch. Chạy qua SSH khi màn hình đang bật. Đóng ứng dụng đang dùng màn hình và lưu công việc trước khi chạy. Không flash boot, không sửa inittab.

## Bản Rust + GPU (nhánh j2-gpu)

Một binary `deskbot` (Rust): client Xiaozhi (OTA, WebSocket TLS, Opus qua dlopen libopus) và mặt động vẽ bằng GPU (`deskbot --face`, libhybris EGL + cửa sổ hwcomposer từ libj2hwc, giống PPSSPP). Không có GPU thì vẫn có hoạt ảnh trên fb0. Xiaozhi không cần Python.

- Mở từ icon trong shell (`/usr/local/bin/j2-deskbot`): shell tắt trong lúc chạy. Home: chạy nền (SIGSTOP), shell quay lại. Back: thoát.
- Tự xoay theo gia tốc kế; ngược chiều thì `DESKBOT_ROT_FLIP=1`, tắt bằng `DESKBOT_ROTATE=0`.
- Âm thanh MTK: `bin/arecord`, `bin/aplay` mở stream rồi mới bật switch mixer (`bin/j2mix`).
- Cài: giải nén `DeskBot-J2.tar.gz` (artifact của GitHub Actions) vào `/data`, `install -m755 /data/deskbot/j2-deskbot /usr/local/bin/`. Cần `opus`, `alsa-utils`, `ca-certificates`.
- Log: `/data/arch-boot/deskbot.log`.

## Cài từ PC cùng Wi-Fi với J2

Đặt file tar.gz trong thư mục hiện tại. Đặt biến J2_KEY thành đường dẫn khóa SSH và J2_IP thành địa chỉ của J2.

```sh
scp -O -i "$J2_KEY" DeskBot-J2.tar.gz root@$J2_IP:/data/
ssh -i "$J2_KEY" root@$J2_IP
cd /data
tar xzf DeskBot-J2.tar.gz
cd deskbot
pacman -S --needed opus alsa-utils ca-certificates
./run.sh --check
```

## Mặt và giọng nói

Chỉ hiển thị mắt. Khi chờ, mắt chớp và đổi biểu cảm. Lúc nghe, mắt nhướng theo mic. Khi nghĩ, mắt nhìn lên và xoáy. Khi trả lời, mắt nhún theo âm lượng và nhận cảm xúc từ Xiaozhi. Mắt cụp xuống sau khi nheo là lỗi.

Trên J2 chỉ phát PCM **16 kHz**. Phát 24 kHz trực tiếp từng làm kernel panic. Mic thu stereo và lấy kênh trái.

### Xiaozhi mặc định

Mặc định client gửi ID ngẫu nhiên lưu trong file identity và thông tin tương thích board ESP32 mô phỏng tới https://api.tenclass.net/xiaozhi/ota/ để lấy URL WebSocket v1 và token. Không nạp firmware. Nếu log có MA, nhập mã vào mục thêm thiết bị trên xiaozhi.me. Xem log riêng trên J2 bằng `grep " MA " /data/arch-boot/deskbot.log`. Dịch vụ có thể yêu cầu xác thực phần cứng mà bản này chưa hỗ trợ. Đảm bảo ngày giờ đúng cho TLS. Giữ kín file identity.

Với backend Xiaozhi riêng, đặt XIAOZHI_WS thành URL đầy đủ, ví dụ `XIAOZHI_WS=wss://example.org/xiaozhi/v1/ ./run.sh`. Nếu cần, cấp XIAOZHI_TOKEN qua môi trường. Chỉ dùng ws:// trong mạng thử tin cậy. Khi đặt URL riêng, client bỏ qua OTA.

Giữ để nói và thả để gửi, hoặc chạm nhanh để trò chuyện tự động. Chạm lần nữa để kết thúc. Back thoát, Home tạm dừng.

### Muse Gadget SDK trên J2

Chạy trực tiếp qua Wi-Fi. Không có máy chuyển tiếp. Chỉ dùng voice-call, không chạy dịch vụ thực thi lệnh từ xa. Dùng phiên bản [SDK đã thử](https://github.com/meta/muse-gadget-sdk/tree/8dc5508a6942bbadd88c2e8cd77f230300dc5678/linux). Cài trên J2 nếu chưa có thư mục muse-sdk.

```sh
cd /data/deskbot
pacman -S --needed python python-websockets python-cryptography
export PYTHONPATH="$PWD/muse-sdk"
python -m musegadget info
```

Thư mục muse-sdk chứa musegadget/ từ linux/src của SDK và LICENSE. CI đóng gói cả hai. Để tự build, sao chép hai mục này từ commit trên trước khi chạy.

Cần tài khoản Muse, SDK token, ứng dụng Muse, VM đang được cấp và quyền truy cập voice. Làm theo [ghép đôi một lần cho thiết bị thiếu Bluetooth LE](https://github.com/meta/muse-gadget-sdk/blob/8dc5508a6942bbadd88c2e8cd77f230300dc5678/linux/docs/raspberry-pi-2-headless.md). Dùng `python -m musegadget` thay cho `musegadget` trên J2. Giữ dữ liệu ghép đôi ở /var/lib/musegadget, quyền riêng cho root. Không đưa thông tin đăng nhập vào repo.

Sau ghép đôi, đóng DeskBot bằng Back rồi chạy trên J2 với MUSE_VM_ID là ID chính xác của VM được cấp.

```sh
cd /data/deskbot
umask 077
printf '%s\n' "${MUSE_VM_ID:?}" >muse-vm
echo muse >backend
```

Mở lại app, chạm để gọi, chờ mắt nhướng rồi nói. Chạm lần nữa để dừng cuộc gọi. Khi loa phát, mic gửi khoảng lặng để tránh vọng. Nếu lỗi, kiểm tra log. Chuyển lại bằng `echo xiaozhi >/data/deskbot/backend` và mở lại app.

## Kiểm thử

`PYTHONPATH=muse-sdk python test_muse.py` thử PCM hai chiều ngoại tuyến. Build Rust bằng `cargo build --release --target armv7-unknown-linux-gnueabihf` với toolchain như workflow. Chạy thử GPU và chuyển đổi âm thanh trên J2 chưa xác nhận được cuộc gọi Muse khi chưa ghép đôi.

## Cử chỉ và màn hình

- Vuốt ngang trong 20% trên cùng, đi ít nhất 1/7 chiều rộng để cười. Vuốt lại trong 1,7 giây để hiện tim. Vùng này không mở mic. Chạm bên dưới để nói.
- Khi chờ, lắc để mắt xoáy. Úp khoảng 0,7 giây để khép mắt và giảm xuống 4 fps. Lật lại để mở mắt. Đây là hiệu ứng nghỉ, không tắt mic khi đang gọi và không suspend hệ thống.
- Khi không sạc và pin còn tối đa 15%, mắt ngái ngủ. Cắm sạc hiện tim nếu đang chờ. Kiểm tra mỗi 15 giây.
- EGL đọc kích thước surface và vẽ mắt trực tiếp. Khi chạy thử với DESKBOT_AUDIT=1, đọc lại từng khung trước khi đổi buffer. Không bật tùy chọn này khi dùng bình thường.

## Âm lượng và trò chuyện khi tắt màn hình

- Phím âm lượng chỉnh 0–10. Mặc định 8, lưu riêng ở /data/deskbot/volume. Mức 0 tắt tiếng loa, mic vẫn hoạt động. Ampli mặc định 8 dB, tín hiệu đi qua bộ lọc trầm, giới hạn đỉnh và hàng đợi PCM 16 kHz. Khi mạng khựng, luồng phát bù khoảng lặng.
- Chạm nhanh vào giữa mặt để bắt đầu cuộc trò chuyện tự động. Bấm nguồn để tắt hoặc bật màn hình. Trong cuộc gọi, mic vẫn truyền tiếng khi nghe, màn hình tắt sẽ bỏ qua chạm. Back thoát hoặc Home tạm dừng. Mất mạng làm kết thúc phiên, không tự mở lại mic.
- Khi tắt màn hình, dừng vẽ và tắt gia tốc kế. Khi hết phiên, tạm ngừng kết nối và cho phép j2-sleepd đưa máy vào suspend. Phím nguồn bật lại màn hình. Khi chờ với màn hình sáng, giảm xuống 10 fps ngoài lúc chớp mắt hoặc phản ứng.
- Chỉ bật DESKBOT_DEBUG_AUDIO=1 khi cần lưu mẫu mic thủ công ở /run/deskbot-last.raw. Không bật khi dùng hằng ngày.

## Chuyển động của mắt

Khi mở hoặc trở lại từ Home, mắt mở dần trong 0,64 giây. Khi Back hoặc Home, mắt khép trong 0,4 giây. Phím âm lượng thay đổi chiều cao mắt theo mức 0–10, nhướng lên khi tăng, hạ xuống khi giảm, khép mỏng khi tắt tiếng. Hiệu ứng không bật lại màn hình đang tắt.

## Thử nghiệm từ khóa ngoại tuyến

Chưa bật nghe nền. Trên J2, thư viện Hey Muse do linux/wakeword/build.sh của SDK biên dịch với CC và CXX cho armv7 hard-float xử lý được PCM mono 16 kHz. Với 60 giây im lặng, wrapper Python dùng khoảng 0,71 giây CPU. Đây không phải phép đo mức pin hoặc độ chính xác. Mở mic liên tục sẽ ngăn j2-sleepd suspend vì tiến trình thu giữ PCM RUNNING. Chưa xác minh khả năng đánh thức từ suspend bằng VOW của MTK.

Bản J2 bổ sung wake_local.py với libmuse_wakeword.so ARMv7 và lệnh j2-wake. Dùng `j2-wake on` nếu muốn tự mở phiên thoại sau từ khóa Hey Muse lúc đang cắm sạc và tắt màn hình ở trạng thái chờ. Dùng `j2-wake off` để tắt. Không phải chế độ nhận diện trong suspend. Chỉ sau khi nhận diện mới mở phiên thoại, nhưng mô hình thực nghiệm có thể khớp nhầm. Chế độ này mặc định tắt. Độ sáng giảm khi chờ 45 giây (20 giây nếu pin yếu).

## Xiaozhi điều khiển J2 và máy tính (MCP)

Client báo `features.mcp` trong `hello`. Server Xiaozhi tự lấy danh sách tool trên thiết bị (`src/mcp.rs`). Trên V50S (giao diện mắt) nó chạy được mọi lệnh, nhưng lệnh nào thay đổi gì đó đều phải chạm trên màn hình: xem mục V50S bên dưới.

- J2: `self.get_device_status`, `self.audio_speaker.set_volume`, `self.screen.set_brightness`, `self.screen.set_power`, `self.face.set_emotion`.
- Máy tính: `self.pc.wake` (Wake-on-LAN), `self.pc.run` (lệnh do máy tính định nghĩa).

### Cài phía máy tính

```sh
install -Dm755 pc/j2-pc-agent ~/.local/bin/j2-pc-agent
install -Dm644 pc/commands.example ~/.config/j2-pc/commands
```

Trên J2 tạo khoá riêng `ssh-keygen -t ed25519 -N "" -f /root/.ssh/pc_agent`. Thêm khoá công khai vào `~/.ssh/authorized_keys` của máy tính, giới hạn chỉ chạy agent:

```
restrict,command="/home/USER/.local/bin/j2-pc-agent" ssh-ed25519 AAAA... j2-deskbot-agent
```

Tạo `/data/deskbot/pc` trên J2:

```
host=USER@IP_MAY_TINH
mac=MAC_CARD_MANG
broadcast=192.168.1.255
key=/root/.ssh/pc_agent
```

### Thêm lệnh

Sửa `~/.config/j2-pc/commands` trên máy tính. Mỗi dòng có dạng `tên | mô tả cho AI | lệnh bash`, tham số nhận qua `"$1"`. Mở lại DeskBot để Xiaozhi thấy lệnh mới. Không cần build lại. J2 lưu danh sách gần nhất ở `/data/deskbot/pc-commands`, dùng khi máy tính đang tắt.

Đặt `!` trước tên lệnh (ví dụ `!poweroff`) để bắt xác nhận. Lần gọi đầu chỉ trả mã; Xiaozhi phải hỏi lại và gửi `confirm=<mã>` trong 60 giây thì lệnh mới chạy.

Wake-on-LAN cần bật trong BIOS và card mạng (`nmcli con modify "<kết nối>" 802-3-ethernet.wake-on-lan magic`). Tắt máy và ngủ qua SSH cần polkit cho phép, xem `pc/50-j2-deskbot.rules`.

### Ngủ và đánh thức

- Tắt màn hình mà vẫn nói chuyện: đang trò chuyện (chạm nhanh) thì bấm nút nguồn, hoặc nói "tắt màn hình nhưng vẫn nói chuyện". Khi trò chuyện kết thúc (chạm, Xiaozhi chào tạm biệt hoặc hết thời gian), máy mới ngủ.
- Giọng nói: "ngủ đi" hoặc "đi ngủ". Xiaozhi gọi `self.screen.set_power`. DeskBot ngắt cuộc trò chuyện, tắt màn hình, rồi `j2-sleepd` cho máy ngủ.
- Từ máy khác: `ssh j2 j2-deskbot --sleep` / `ssh j2 j2-deskbot --wake` (SIGUSR2 / SIGUSR1). Gói SSH đánh thức SoC qua WoWLAN, sau đó màn hình bật và Xiaozhi kết nối lại trong khoảng 3 giây. Nếu DeskBot chưa chạy, `--wake` sẽ mở nó.
- Khi máy đã ngủ, mic tắt nên không gọi được bằng giọng nói. Ngoại lệ là "Hey Muse" khi đang cắm sạc (`j2-wake on`). Kernel chưa nhận từ khoá trong suspend (VOW).

## V50S: điều khiển mọi thứ bằng giọng nói, xác nhận bằng chạm

Chỉ có khi DeskBot chạy trong giao diện mắt của cheip-shell (`DESKBOT_FACE=morph`). Server giọng nói chỉ *đề nghị*; điện thoại quyết định.

- `src/guard.rs`: phân mức lệnh. Chỉ xem: chạy ngay, hiện trên màn hình. Thay đổi: chạm. Nguy hiểm (xoá, flash, tắt máy, mạng, sudo...): giữ 2 giây. Không bao giờ: phân vùng persist/modem/boot_a..., bảng phân vùng, chính DeskBot, lệnh có ký tự ẩn. Luật nằm trong chương trình, không tool hay cài đặt nào đổi được. Đây là danh sách nhận dạng, không phải hộp cát: vẫn phải đọc lệnh trước khi chạm.
- Mọi kết quả đi qua `redact()` trước khi gửi lên server giọng nói (mật khẩu, token, khoá riêng, mã dài).
- `src/act.rs`: hỏi, chạy, dừng, nhật ký (`history.jsonl`), hoàn tác cài đặt. Lệnh bash đã chạy không hoàn tác được.
- Dừng khẩn cấp: giữ 3 ngón đứng yên 1 giây ở bất cứ đâu (hoặc giữ phím giảm âm lượng 1,5 giây), hoặc nói "dừng hết". Khi có nhiều ngón trên màn hình thì không nút cho phép nào ăn.
- `src/own.rs`: cài đặt DeskBot tự đổi được (`config.json`, sập trong 60 giây đầu thì tự quay lại bản trước) và lệnh tắt được dạy (`shortcuts.json`).
- Tool chạy ở luồng riêng. Quá 20 giây (đang chờ chạm) thì trả "chưa xong"; kết quả hiện trên màn hình và ở `self.phone.last_result`.

### Claude Code trên máy tính

```sh
pc/claude/install        # cần uv, ffmpeg, Claude Code đã đăng nhập
```

- `pc/claude/deskbot-claude` chạy Claude Code qua Agent SDK chính thức, tự khởi động khi điện thoại nối vào, tự tắt khi không ai dùng. Mọi yêu cầu quyền được chuyển lên điện thoại; máy tính không tự trả lời thay.
- `~/.config/j2-pc/claude.json`: `projects` (tên gọi -> thư mục), `default`, `model`, `terminal`.
- Khi xong, điện thoại đọc tóm tắt bằng giọng Piper chạy trên máy tính (VAIS1000, CC BY 4.0). Server giọng nói không nhận nội dung đó, trừ khi bạn hỏi Xiaozhi về câu trả lời của Claude.
- Màn hình tắt: máy tính gõ cửa cổng SSH của điện thoại để đánh thức Wi-Fi, rồi báo bằng thông báo.
- File `pc` trên điện thoại có thể có `name=máy.local` (router đổi địa chỉ thì tự tìm lại theo tên) và `alias=TÊN` (mục trong `known_hosts` phải khớp, dù địa chỉ nào).
