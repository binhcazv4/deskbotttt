package org.cheip.deskbot;

import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.PowerManager;

/** It is woken when a reminder is due (notes.rs). */
public final class Clock extends BroadcastReceiver {
    @Override public void onReceive(Context c, Intent i) {
        if (Brain.service() == null) {
            // (just started, by this: what is due rings once it is there, "start")
            at(c, System.currentTimeMillis() + 60_000);
            return;
        }
        // (longer than this call: the phone sleeps again right after it)
        c.getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "deskbot:clock").acquire(20_000);
        Native.event("clock");
    }

    /** 0: nothing is due */
    static void at(Context c, long ms) {
        AlarmManager a = c.getSystemService(AlarmManager.class);
        PendingIntent p = PendingIntent.getBroadcast(c, 0, new Intent(c, Clock.class), PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        long hour = 60 * 60_000;
        if (ms <= 0) a.cancel(p);
        // ColorOS lets an exact alarm come late, by up to three quarters of
        // the time until then (an hour at most), but not one like the clock's own. That one has a sign beside the
        // time, so only for the last hours: until then it is asked again (notes.rs)
        else if (ms - System.currentTimeMillis() > 2 * hour) a.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, ms - hour * 3 / 2, p);
        else a.setAlarmClock(new AlarmManager.AlarmClockInfo(ms,
                PendingIntent.getActivity(c, 0, new Intent(c, Main.class), PendingIntent.FLAG_IMMUTABLE)), p);
    }

    static void ring(Context c, String title, String text) {
        NotificationManager m = c.getSystemService(NotificationManager.class);
        m.createNotificationChannel(new NotificationChannel("remind", "Nhắc việc", NotificationManager.IMPORTANCE_HIGH));
        m.notify((int) (System.currentTimeMillis() / 1000), new Notification.Builder(c, "remind").setSmallIcon(R.drawable.icon).setContentTitle(title)
                .setContentText(text).setStyle(new Notification.BigTextStyle().bigText(text)).setAutoCancel(true)
                .setCategory(Notification.CATEGORY_REMINDER).build());
    }
}
