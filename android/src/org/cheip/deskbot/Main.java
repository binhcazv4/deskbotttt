package org.cheip.deskbot;

import android.Manifest;
import android.app.Activity;
import android.app.role.RoleManager;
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
    private Button assistant, over, mic;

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
        setContentView(l);
    }

    @Override protected void onResume() {
        super.onResume();
        boolean on = getSystemService(RoleManager.class).isRoleHeld(RoleManager.ROLE_ASSISTANT);
        boolean hears = checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED;
        boolean floats = Settings.canDrawOverlays(this);
        assistant.setVisibility(on ? View.GONE : View.VISIBLE);
        over.setVisibility(floats ? View.GONE : View.VISIBLE);
        mic.setVisibility(hears ? View.GONE : View.VISIBLE);
        text.setText(on && hears && floats
                ? "DeskBot đang ló ra ở mép màn hình.\n\nChạm: nói chuyện.\nGiữ yên: nói tới khi thả.\nKéo: dời đi chỗ khác.\n"
                : "DeskBot còn cần:");
    }

    @Override public void onRequestPermissionsResult(int code, String[] p, int[] r) {
        onResume();
    }
}
