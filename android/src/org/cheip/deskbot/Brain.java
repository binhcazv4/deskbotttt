package org.cheip.deskbot;

import android.app.AppOpsManager;
import android.app.KeyguardManager;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.os.Handler;
import android.os.Looper;
import android.os.PowerManager;
import android.service.voice.VoiceInteractionService;
import java.io.FileDescriptor;
import java.io.PrintWriter;

/**
 * The assistant: the system starts it at boot and keeps it, and lets it use the
 * microphone and open apps while another app is in front.
 */
public final class Brain extends VoiceInteractionService {
    static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static Brain me;

    private final BroadcastReceiver power = new BroadcastReceiver() {
        @Override public void onReceive(Context c, Intent i) {
            seen();
        }
    };
    /** the user allows or forbids the floating window */
    private final AppOpsManager.OnOpChangedListener allowed = (op, pkg) -> MAIN.post(this::windows);

    @Override public void onReady() {
        super.onReady();
        me = this;
        Native.begin(getFilesDir().getPath());
        IntentFilter f = new IntentFilter(Intent.ACTION_SCREEN_ON);
        f.addAction(Intent.ACTION_SCREEN_OFF);
        f.addAction(Intent.ACTION_USER_PRESENT);
        registerReceiver(power, f);
        getSystemService(AppOpsManager.class).startWatchingMode(
                AppOpsManager.OPSTR_SYSTEM_ALERT_WINDOW, getPackageName(), allowed);
        seen();
        windows();
    }

    @Override public void onShutdown() {
        if (me == this) {
            me = null;
            unregisterReceiver(power);
            getSystemService(AppOpsManager.class).stopWatchingMode(allowed);
            Island.close();
        }
        super.onShutdown();
    }

    /** is anybody there to see it? (it is under the lock screen) */
    private void seen() {
        Native.screen(getSystemService(PowerManager.class).isInteractive()
                && !getSystemService(KeyguardManager.class).isKeyguardLocked());
    }

    private void windows() {
        if (me != this) return;
        if (android.provider.Settings.canDrawOverlays(this)) Island.open(this);
        else Island.close();
    }

    /** adb shell dumpsys activity service org.cheip.deskbot/.Brain face|test ... (needs DUMP: not for apps) */
    @Override protected void dump(FileDescriptor fd, PrintWriter out, String[] args) {
        StringBuilder rest = new StringBuilder();
        for (int i = 1; i < args.length; i++) rest.append(i > 1 ? " " : "").append(args[i]);
        if (args.length > 1 && args[0].equals("face")) {
            Native.line(rest.toString());
            out.println("ok");
        } else if (args.length > 1 && args[0].equals("test")) {
            out.println(Native.test(rest.toString()));
        } else {
            out.println(Island.state());
            out.println(Native.test("stat"));
        }
    }
}
