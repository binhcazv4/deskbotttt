# DeskBot cho Galaxy J2 Prime SM-G532G

[Tải bản ARMv7](dist/DeskBot-J2.tar.gz?raw=true) · [Mã nguồn](dist/DeskBot-J2-source.zip?raw=true)
Bản thử cho Arch Linux ARMv7, kernel 3.18, fb0 RGBA 540×960 và j2-touch. Chạy qua SSH khi màn hình đang bật. Đóng ứng dụng đang dùng màn hình và lưu công việc trước khi chạy. Không flash boot, không sửa inittab.

## Bản Rust + GPU (nhánh j2-gpu)

Một binary `deskbot` (Rust): client Xiaozhi (OTA, WebSocket TLS, Opus qua dlopen libopus) và mặt động vẽ bằng GPU (`deskbot --face`, libhybris EGL + cửa sổ hwcomposer từ libj2hwc, giống PPSSPP). Không có GPU thì vẽ tĩnh lên fb0. Không cần Python.

- Mở từ icon trong shell (`/usr/local/bin/j2-deskbot`): shell tắt trong lúc chạy. Home: chạy nền (SIGSTOP), shell quay lại. Back hoặc X: thoát.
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
pacman -S --needed python opus alsa-utils ca-certificates
./run.sh --check
```

Cần Python 3.9 trở lên. Đã kèm websocket-client 1.8.0. Nếu không có thiết bị capture/playback, cần cấu hình driver và mixer MTK trước. Thử ghi và phát lại trên J2 trước khi chạy.

```sh
arecord -D default -f S16_LE -c 1 -r 16000 -d 3 /tmp/j2-test.wav
aplay /tmp/j2-test.wav
./run.sh
```

Có thể chọn thiết bị bằng biến MIC và SPEAKER, ví dụ `MIC=plughw:0,0 SPEAKER=plughw:0,0 ./run.sh` nếu card 0, device 0 phù hợp. Loa phải phát được mono 24 kHz hoặc tần số server trả về.

## Kết nối

Mặc định client gửi ID ngẫu nhiên lưu trong file identity và thông tin tương thích board ESP32 mô phỏng tới https://api.tenclass.net/xiaozhi/ota/ để lấy URL WebSocket v1 và token. Không nạp firmware. Nếu hiện MA, nhập mã vào mục thêm thiết bị trên xiaozhi.me. Chờ READY. Dịch vụ có thể yêu cầu xác thực phần cứng mà bản này chưa hỗ trợ. Đảm bảo ngày giờ đúng cho TLS. Giữ kín file identity.

Với backend Xiaozhi riêng, đặt XIAOZHI_WS thành URL đầy đủ, ví dụ `XIAOZHI_WS=wss://example.org/xiaozhi/v1/ ./run.sh`. Nếu cần, cấp XIAOZHI_TOKEN qua môi trường. Chỉ dùng ws:// trong mạng thử tin cậy. Khi đặt URL riêng, client bỏ qua OTA.

Giữ màn hình khi READY, nói khi thấy LISTENING, thả để gửi kết thúc câu. Âm thanh truyền trực tiếp tới backend khi giữ. Chờ SPEAKING kết thúc. Chạm X góc phải trên để thoát hoặc Ctrl+C qua SSH. Khi đang kết nối có thể phải chờ hết timeout.

Launcher tạm tạo /data/arch-boot/no-shell nếu chưa có và dừng cheip-shell bằng TERM. Khi thoát bình thường, launcher xóa cờ do nó tạo để BusyBox có thể chạy lại shell. Nếu mất điện khi chạy và trước đó không có cờ, xóa cờ này qua SSH rồi khởi động lại khi cần.

## Kiểm thử và build lại

Chạy `python3 test.py` trên Linux có libopus và websockets 16 để thử với WebSocket cục bộ và PCM giả. Chạy `./build.sh` với Zig 0.13.0 để biên dịch lại face. Chương trình face hỗ trợ `echo READY | ./face test > ready.rgba` để xuất khung hình. Giao diện dùng bitmap DejaVu Sans Mono Bold.

Chưa thử trên J2 thật. Chưa xác minh đường âm thanh MTK, hiển thị khi chuyển từ hwcomposer về fb0, tọa độ cảm ứng, khôi phục shell và kích hoạt tài khoản thật.
