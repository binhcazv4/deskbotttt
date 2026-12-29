package org.cheip.deskbot;

import android.Manifest;
import android.app.Activity;
import android.app.role.RoleManager;
import android.content.ComponentName;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Bundle;
import android.provider.Settings;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

/** What DeskBot still needs from the user, and nothing else. */
public final class Main extends Activity {
    private TextView text;
    private Button assistant, over, mic, debug, more, notices, watch, look, place;
    /** only for what is asked of it; nothing else needs them */
    private static final String[] MORE = {Manifest.permission.READ_CONTACTS, Manifest.permission.CALL_PHONE, Manifest.permission.SEND_SMS,
            Manifest.permission.READ_CALENDAR, Manifest.permission.WRITE_CALENDAR, Manifest.permission.POST_NOTIFICATIONS};

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        float d = getResources().getDisplayMetrics().density;
        LinearLayout l = new LinearLayout(this);
        l.setOrientation(LinearLayout.VERTICAL);
        l.setGravity(Gravity.CENTER);
        l.setPadding((int) (32 * d), (int) (64 * d), (int) (32 * d), (int) (32 * d));
        text = new TextView(this);
        text.setTextSize(18);
        text.setGravity(Gravity.CENTER);
        l.addView(text);
        assistant = new Button(this);
        assistant.setText("Chọn DeskBot làm trợ lý");
        assistant.setOnClickListener(v -> startActivity(new Intent(Settings.ACTION_VOICE_INPUT_SETTINGS)));
        l.addView(assistant);
        over = new Button(this);
        over.setText("Cho phép hiện trên ứng dụng khác");
        over.setOnClickListener(v -> startActivity(new Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                Uri.fromParts("package", getPackageName(), null))));
        l.addView(over);
        mic = new Button(this);
        mic.setText("Cho phép dùng micro");
        mic.setOnClickListener(v -> requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, 1));
        l.addView(mic);
        more = new Button(this);
        more.setText("Cho dùng danh bạ, gọi, nhắn tin, lịch, nhắc việc");
        more.setOnClickListener(v -> requestPermissions(MORE, 2));
        l.addView(more);
        look = new Button(this);
        look.setText("Cho dùng camera (khi bảo \"nhìn cái này đi\")");
        look.setOnClickListener(v -> requestPermissions(new String[] {Manifest.permission.CAMERA}, 3));
        l.addView(look);
        place = new Button(this);
        place.setText("Cho xem vị trí (khi hỏi \"t đang ở đâu\")");
        place.setOnClickListener(v -> requestPermissions(new String[] {Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION}, 4));
        l.addView(place);
        notices = new Button(this);
        notices.setText("Cho đọc thông báo");
        notices.setOnClickListener(v -> startActivity(new Intent(Settings.ACTION_NOTIFICATION_LISTENER_DETAIL_SETTINGS).putExtra(
                Settings.EXTRA_NOTIFICATION_LISTENER_COMPONENT_NAME, new ComponentName(this, Ring.class).flattenToString())));
        l.addView(notices);
        watch = new Button(this);
        watch.setText("Cho xem app nào hay dùng (để đoán ý, chỉ nằm trong máy)");
        watch.setOnClickListener(v -> {
            try {
                startActivity(new Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS, Uri.fromParts("package", getPackageName(), null)));
            } catch (android.content.ActivityNotFoundException e) {
                startActivity(new Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS));
            }
        });
        l.addView(watch);
        debug = new Button(this);
        debug.setText("Nối gỡ lỗi (để bấm hộ, đổi Wi-Fi, độ sáng…)");
        debug.setOnClickListener(v -> join());
        l.addView(debug);
        setContentView(l);
    }

    /** the phone's own dialog asks; then it may switch its accessibility service on and off by itself */
    private void join() {
        debug.setEnabled(false);
        debug.setText("Bấm \"Luôn cho phép\" trong hộp thoại vừa hiện…");
        new Thread(() -> {
            String r;
            try {
                r = new String(Adb.run(this, "shell:pm grant " + getPackageName() + " android.permission.WRITE_SECURE_SETTINGS 2>&1 | head -c 300", 20, true),
                        java.nio.charset.StandardCharsets.UTF_8).trim();
                if (!r.isEmpty()) r = "Nối được rồi, nhưng máy chưa cho đổi cài đặt: " + r;
            } catch (java.io.IOException e) {
                r = "Chưa nối được: " + e.getMessage();
            }
            String say = r;
            runOnUiThread(() -> {
                debug.setEnabled(true);
                debug.setText(say.isEmpty() ? "Đã nối gỡ lỗi" : say + "\n(bấm để thử lại)");
                if (say.isEmpty()) debug.setVisibility(View.GONE);
            });
        }).start();
    }

    @Override protected void onResume() {
        super.onResume();
        boolean on = getSystemService(RoleManager.class).isRoleHeld(RoleManager.ROLE_ASSISTANT);
        boolean hears = checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED;
        boolean floats = Settings.canDrawOverlays(this);
        assistant.setVisibility(on ? View.GONE : View.VISIBLE);
        over.setVisibility(floats ? View.GONE : View.VISIBLE);
        mic.setVisibility(hears ? View.GONE : View.VISIBLE);
        boolean all = true;
        for (String p : MORE) all &= checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED;
        more.setVisibility(all ? View.GONE : View.VISIBLE);
        look.setVisibility(checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED ? View.GONE : View.VISIBLE);
        place.setVisibility(checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED ? View.GONE : View.VISIBLE);
        notices.setVisibility(getSystemService(android.app.NotificationManager.class)
                .isNotificationListenerAccessGranted(new ComponentName(this, Ring.class)) ? View.GONE : View.VISIBLE);
        watch.setVisibility(More.mayWatch(this) ? View.GONE : View.VISIBLE);
        debug.setVisibility(Adb.mayWrite(this) ? View.GONE : View.VISIBLE);
        text.setText(on && hears && floats
                ? "DeskBot đang ló ra ở mép màn hình.\n\nChạm: nói chuyện.\nChạm hai cái: gõ thay vì nói.\nGiữ yên: nói tới khi thả.\nĐang nói mà m chen vào: nó im và nghe.\nVuốt nhanh nó ra cạnh: nó im và chui vào mép.\n\"Nhìn cái này đi\": nó mở camera.\n\"T đang ở đâu\": nó xem vị trí.\n\"Lướt TikTok hộ t\": nó tự lướt, chạm nó là dừng.\n\"Tắt mày đi\": nó thôi nghe và nằm im.\nChia sẻ ảnh hay chữ cho DeskBot rồi hỏi nó.\nBong bóng ghi \"chạm t\": chạm là nó làm.\nKéo: dời đi chỗ khác.\nVuốt ve: nó thích. Chọc nhiều lần: nó chửi.\n"
                : "DeskBot còn cần:");
    }

    @Override public void onRequestPermissionsResult(int code, String[] p, int[] r) {
        onResume();
    }
}
