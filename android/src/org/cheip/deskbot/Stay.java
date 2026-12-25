package org.cheip.deskbot;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.IBinder;
import android.os.PowerManager;
import android.util.Log;

/** A talk that goes on in the dark: the system neither sleeps nor stops it meanwhile. */
public final class Stay extends Service {
    private PowerManager.WakeLock awake;

    static void set(Context c, boolean on) {
        Intent i = new Intent(c, Stay.class);
        try {
            if (on) c.startForegroundService(i);
            else c.stopService(i);
        } catch (RuntimeException e) {
            Log.w("DeskBot", "stay", e);
        }
    }

    @Override public int onStartCommand(Intent i, int flags, int id) {
        NotificationManager m = getSystemService(NotificationManager.class);
        m.createNotificationChannel(new NotificationChannel("talk", "Đang nói chuyện", NotificationManager.IMPORTANCE_LOW));
        Notification n = new Notification.Builder(this, "talk").setSmallIcon(R.drawable.icon).setContentTitle("DeskBot đang nói chuyện")
                .setOngoing(true).build();
        try {
            startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE);
        } catch (RuntimeException e) {
            Log.w("DeskBot", "stay", e);
            stopSelf();
            return START_NOT_STICKY;
        }
        if (awake == null) {
            awake = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "deskbot:talk");
            awake.acquire(15 * 60_000);
        }
        return START_NOT_STICKY;
    }

    @Override public void onDestroy() {
        if (awake != null && awake.isHeld()) awake.release();
        super.onDestroy();
    }

    @Override public IBinder onBind(Intent i) {
        return null;
    }
}
