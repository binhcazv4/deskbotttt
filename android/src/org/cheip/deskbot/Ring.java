package org.cheip.deskbot;

import android.app.Notification;
import android.app.PendingIntent;
import android.app.RemoteInput;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.service.notification.NotificationListenerService;
import android.service.notification.StatusBarNotification;
import java.util.regex.Pattern;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The notifications that are there now. Nothing is kept. Those of banks and
 * wallets, and any with a code to sign in, are never handed on.
 */
public final class Ring extends NotificationListenerService {
    private static volatile Ring me;
    private static final Pattern CODE = Pattern.compile(
            "(?iu)\\botp\\b|mã xác|xác thực|xác minh|mã đăng nhập|mật khẩu|verification|passcode|one.time|security code|login code|số dư|\\b(sd|tk)\\s*[:0-9]");

    static boolean secret(String s) {
        return CODE.matcher(s).find();
    }

    @Override public void onListenerConnected() {
        me = this;
    }

    @Override public void onListenerDisconnected() {
        me = null;
    }

    private static String text(Bundle b, String k) {
        CharSequence s = b.getCharSequence(k);
        return s == null ? "" : s.toString().replaceAll("\\s+", " ").trim();
    }

    private JSONObject see(StatusBarNotification n) {
        Notification x = n.getNotification();
        if (n.isOngoing() || (x.flags & Notification.FLAG_GROUP_SUMMARY) != 0 || n.getPackageName().equals(getPackageName())
                || Reach.closed(n.getPackageName())) return null;
        String title = text(x.extras, Notification.EXTRA_TITLE), big = text(x.extras, Notification.EXTRA_BIG_TEXT);
        String t = big.isEmpty() ? text(x.extras, Notification.EXTRA_TEXT) : big;
        if (title.isEmpty() && t.isEmpty() || secret(title + " " + t)) return null;
        try {
            String app = getPackageManager().getApplicationLabel(getPackageManager().getApplicationInfo(n.getPackageName(), 0)).toString();
            return new JSONObject().put("app", app).put("title", title).put("text", t.length() > 400 ? t.substring(0, 400) + "…" : t)
                    .put("minutes_ago", (System.currentTimeMillis() - n.getPostTime()) / 60000).put("can_reply", answer(x) != null)
                    .put("kind", x.category == null ? "" : x.category);
        } catch (Exception e) {
            return null;
        }
    }

    @Override public void onNotificationPosted(StatusBarNotification n) {
        // (asked for in the settings only: tell_apps)
        JSONObject j = Native.begun() && (n.getNotification().flags & Notification.FLAG_ONLY_ALERT_ONCE) == 0 ? see(n) : null;
        if (j != null) Native.event("notice " + j);
    }

    private static Notification.Action answer(Notification n) {
        if (n.actions != null) for (Notification.Action a : n.actions) if (a.getRemoteInputs() != null && a.getRemoteInputs().length > 0) return a;
        return null;
    }

    /** {"do": list|find|reply|clear, "to": .., "text": ..} */
    static Object go(Context c, JSONObject j) throws Exception {
        Ring r = me;
        if (r == null) throw new IllegalStateException("chưa có quyền đọc thông báo: mở app DeskBot để cấp");
        StatusBarNotification[] all = r.getActiveNotifications();
        String what = j.getString("do");
        if (what.equals("clear")) {
            r.cancelAllNotifications();
            return "đã xoá thông báo";
        }
        JSONArray l = new JSONArray();
        String q = Hands.flat(j.optString("to"));
        for (int i = all.length - 1; i >= 0 && l.length() < 25; i--) {
            JSONObject s = r.see(all[i]);
            if (s == null || !q.isEmpty() && !Hands.flat(s.getString("app") + s.getString("title")).contains(q)) continue;
            Notification.Action a = answer(all[i].getNotification());
            if (what.equals("list")) {
                l.put(s);
            } else if (a != null) {
                if (what.equals("find")) return s;
                Bundle b = new Bundle();
                for (RemoteInput x : a.getRemoteInputs()) b.putCharSequence(x.getResultKey(), j.getString("text"));
                Intent t = new Intent();
                RemoteInput.addResultsToIntent(a.getRemoteInputs(), t, b);
                a.actionIntent.send(r, 0, t, null, null, null, android.app.ActivityOptions.makeBasic()
                        .setPendingIntentBackgroundActivityStartMode(android.app.ActivityOptions.MODE_BACKGROUND_ACTIVITY_START_ALLOWED).toBundle());
                return new JSONObject().put("replied", s.getString("title"));
            }
        }
        if (what.equals("list")) return new JSONObject().put("notifications", l);
        throw new IllegalArgumentException("không có thông báo nào trả lời được của " + j.optString("to"));
    }
}
