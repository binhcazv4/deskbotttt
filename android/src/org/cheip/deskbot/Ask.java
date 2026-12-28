package org.cheip.deskbot;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Bundle;
import android.os.ResultReceiver;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

/**
 * What it was just told to do needs a right it does not have yet: the phone's
 * own question about it comes up right there, and the user answers that. Never
 * before it is needed, and never for something it does by itself.
 */
public final class Ask extends Activity {
    private static boolean has(Context c, String[] rights) {
        for (String r : rights) if (c.checkSelfPermission(r) == PackageManager.PERMISSION_GRANTED) return true;
        return false;
    }

    /** one of these is enough; waits for the answer: not on the main thread */
    static void need(Context c, String what, String... rights) throws InterruptedException {
        if (has(c, rights)) return;
        if (!Brain.lit()) throw new SecurityException("chưa có quyền " + what + ": bảo người dùng mở khoá rồi nói lại, điện thoại sẽ hỏi");
        CountDownLatch done = new CountDownLatch(1);
        ResultReceiver to = new ResultReceiver(null) {
            @Override protected void onReceiveResult(int code, Bundle b) {
                done.countDown();
            }
        };
        Hands.start(c, new Intent(c, Ask.class).putExtra("to", to).putExtra("rights", rights));
        done.await(60, TimeUnit.SECONDS);
        if (!has(c, rights))
            throw new SecurityException("người dùng chưa cho quyền " + what + ". Đổi ý thì bật trong Cài đặt, Ứng dụng, DeskBot, Quyền");
    }

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        String[] r = getIntent().getStringArrayExtra("rights");
        if (r == null) finish();
        else if (b == null) requestPermissions(r, 1);
    }

    @Override public void onRequestPermissionsResult(int code, String[] p, int[] r) {
        finish();
    }

    @Override protected void onDestroy() {
        ResultReceiver to = getIntent().getParcelableExtra("to", ResultReceiver.class);
        if (isFinishing() && to != null) to.send(0, null);
        super.onDestroy();
    }
}
