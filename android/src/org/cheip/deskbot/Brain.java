package org.cheip.deskbot;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.PowerManager;
import android.service.voice.VoiceInteractionService;
import java.io.FileDescriptor;
import java.io.PrintWriter;

/** The assistant: the system starts it at boot and keeps it. It only keeps the island there. */
public final class Brain extends VoiceInteractionService {
    static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static Brain me;
    private final Runnable show = this::show;

    private final BroadcastReceiver power = new BroadcastReceiver() {
        @Override public void onReceive(Context c, Intent i) {
            Native.screen(Intent.ACTION_SCREEN_ON.equals(i.getAction()));
        }
    };

    @Override public void onReady() {
        super.onReady();
        me = this;
        IntentFilter f = new IntentFilter(Intent.ACTION_SCREEN_ON);
        f.addAction(Intent.ACTION_SCREEN_OFF);
        registerReceiver(power, f);
        Native.screen(getSystemService(PowerManager.class).isInteractive());
        show();
    }

    @Override public void onShutdown() {
        if (me == this) {
            me = null;
            MAIN.removeCallbacks(show);
            unregisterReceiver(power);
        }
        super.onShutdown();
    }

    private void show() {
        if (me == this) showSession(new Bundle(), 0);
    }

    /** something closed the island: put it back */
    static void again() {
        Brain b = me;
        if (b == null) return;
        MAIN.removeCallbacks(b.show);
        MAIN.postDelayed(b.show, 400);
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
