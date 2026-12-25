package org.cheip.deskbot;

import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** It is woken when a reminder is due (notes.rs). */
public final class Clock extends BroadcastReceiver {
    @Override public void onReceive(Context c, Intent i) {
        Native.begin(c.getFilesDir().getPath());
        Native.event("clock");
    }

    /** 0: nothing is due */
    static void at(Context c, long ms) {
        AlarmManager a = c.getSystemService(AlarmManager.class);
        PendingIntent p = PendingIntent.getBroadcast(c, 0, new Intent(c, Clock.class), PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        if (ms <= 0) a.cancel(p);
        else if (a.canScheduleExactAlarms()) a.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, ms, p);
        else a.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, ms, p);
    }

    static void ring(Context c, String title, String text) {
        NotificationManager m = c.getSystemService(NotificationManager.class);
        m.createNotificationChannel(new NotificationChannel("remind", "Nhắc việc", NotificationManager.IMPORTANCE_HIGH));
        m.notify((int) (System.currentTimeMillis() / 1000), new Notification.Builder(c, "remind").setSmallIcon(R.drawable.icon).setContentTitle(title)
                .setContentText(text).setStyle(new Notification.BigTextStyle().bigText(text)).setAutoCancel(true)
                .setCategory(Notification.CATEGORY_REMINDER).build());
    }
}
