package org.cheip.deskbot;

import android.app.ActivityOptions;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraManager;
import android.media.AudioManager;
import android.os.SystemClock;
import android.provider.AlarmClock;
import android.view.KeyEvent;
import java.text.Normalizer;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.TreeSet;
import org.json.JSONArray;
import org.json.JSONObject;

/** What DeskBot does on this phone itself: {"a": "open", "name": ..} (tools.rs). */
final class Hands {
    private Hands() {}

    /** {"ok": true, "r": ..}; on any thread */
    static String act(String what) {
        JSONObject r = new JSONObject();
        try {
            Context c = Brain.service();
            if (c == null) throw new IllegalStateException("chưa sẵn sàng");
            r.put("r", go(c, new JSONObject(what))).put("ok", true);
        } catch (Exception e) {
            try {
                r.put("ok", false).put("r", e.getMessage() == null ? e.toString() : e.getMessage());
            } catch (org.json.JSONException x) {
                return "{\"ok\":false}";
            }
        }
        return r.toString();
    }

    private static Object go(Context c, JSONObject j) throws Exception {
        switch (j.getString("a")) {
            case "apps": {
                TreeSet<String> l = new TreeSet<>();
                for (ResolveInfo i : apps(c)) l.add(i.loadLabel(c.getPackageManager()).toString());
                return new JSONObject().put("apps", new JSONArray(l));
            }
            case "open": {
                ResolveInfo i = find(c, j.optString("name"));
                if (i == null) throw new IllegalArgumentException("không thấy app " + j.optString("name"));
                start(c, new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
                        .setClassName(i.activityInfo.packageName, i.activityInfo.name));
                return new JSONObject().put("opened", i.loadLabel(c.getPackageManager()).toString());
            }
            case "camera":
                return Look.shoot(c, j);
            case "home":
                start(c, new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME));
                return "ok";
            case "media":
                return media(j.optString("do"));
            case "torch": {
                CameraManager m = c.getSystemService(CameraManager.class);
                for (String id : m.getCameraIdList()) {
                    if (Boolean.TRUE.equals(m.getCameraCharacteristics(id).get(CameraCharacteristics.FLASH_INFO_AVAILABLE))) {
                        m.setTorchMode(id, j.getBoolean("on"));
                        return new JSONObject().put("torch", j.getBoolean("on"));
                    }
                }
                throw new IllegalStateException("máy không có đèn");
            }
            case "alarm": {
                Intent i = new Intent(AlarmClock.ACTION_SET_ALARM).putExtra(AlarmClock.EXTRA_HOUR, j.getInt("h"))
                        .putExtra(AlarmClock.EXTRA_MINUTES, j.getInt("m")).putExtra(AlarmClock.EXTRA_MESSAGE, j.optString("label"));
                // (1 = Monday .. 7 there, Sunday = 1 here; not every clock takes them, so it shows what it made of it)
                ArrayList<Integer> days = new ArrayList<>();
                JSONArray d = j.optJSONArray("days");
                for (int k = 0; d != null && k < d.length(); k++) if (d.getInt(k) > 0 && d.getInt(k) < 8) days.add(d.getInt(k) % 7 + 1);
                if (!days.isEmpty()) i.putExtra(AlarmClock.EXTRA_DAYS, days);
                start(c, i.putExtra(AlarmClock.EXTRA_SKIP_UI, days.isEmpty()));
                return new JSONObject().put("alarm", String.format(Locale.ROOT, "%02d:%02d", j.getInt("h"), j.getInt("m")));
            }
            case "timer":
                start(c, new Intent(AlarmClock.ACTION_SET_TIMER).putExtra(AlarmClock.EXTRA_LENGTH, j.getInt("secs"))
                        .putExtra(AlarmClock.EXTRA_MESSAGE, j.optString("label")).putExtra(AlarmClock.EXTRA_SKIP_UI, true));
                return new JSONObject().put("timer_seconds", j.getInt("secs"));
            case "alarms":
                start(c, new Intent(AlarmClock.ACTION_SHOW_ALARMS));
                return "đã mở danh sách báo thức";
            default: {
                Object r = More.go(c, j);
                if (r == null) throw new IllegalArgumentException("việc lạ");
                return r;
            }
        }
    }

    /** (an app that floats over the others may open one from the background) */
    static void start(Context c, Intent i) {
        c.startActivity(i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), ActivityOptions.makeBasic().toBundle());
    }

    private static List<ResolveInfo> apps(Context c) {
        return c.getPackageManager().queryIntentActivities(new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER),
                PackageManager.ResolveInfoFlags.of(0));
    }

    /** without accents, small, only letters and digits */
    static String flat(String s) {
        return Normalizer.normalize(s, Normalizer.Form.NFD).replaceAll("\\p{M}", "").replace('đ', 'd').replace('Đ', 'd')
                .toLowerCase(Locale.ROOT).replaceAll("[^a-z0-9]", "");
    }

    /** the same name, one that begins so, one that contains it, a package */
    private static ResolveInfo find(Context c, String name) {
        String q = flat(name);
        if (q.isEmpty()) return null;
        ResolveInfo best = null;
        int good = 9;
        for (ResolveInfo i : apps(c)) {
            String l = flat(i.loadLabel(c.getPackageManager()).toString());
            int n = l.equals(q) ? 0 : l.startsWith(q) ? 1 : l.contains(q) ? 2 : l.length() > 2 && q.contains(l) ? 3
                    : flat(i.activityInfo.packageName).contains(q) ? 4 : 9;
            if (n < good) {
                good = n;
                best = i;
            }
        }
        return best;
    }

    /** what the music shall do once the talk is over: it is quiet until then */
    private static volatile int later;

    private static Object media(String what) {
        int key;
        switch (what) {
            case "play": key = KeyEvent.KEYCODE_MEDIA_PLAY; break;
            case "pause": key = KeyEvent.KEYCODE_MEDIA_PAUSE; break;
            case "next": key = KeyEvent.KEYCODE_MEDIA_NEXT; break;
            case "previous": key = KeyEvent.KEYCODE_MEDIA_PREVIOUS; break;
            default: throw new IllegalArgumentException("action: play|pause|next|previous");
        }
        // (music that starts now would end the talk)
        if (key != KeyEvent.KEYCODE_MEDIA_PAUSE && Brain.talks()) {
            later = key;
            return "sẽ làm ngay khi nói xong";
        }
        press(key);
        return "ok";
    }

    static void quiet() {
        int k = later;
        later = 0;
        if (k != 0) Brain.MAIN.postDelayed(() -> press(k), 250);
    }

    private static void press(int key) {
        Context c = Brain.service();
        if (c == null) return;
        AudioManager a = c.getSystemService(AudioManager.class);
        long t = SystemClock.uptimeMillis();
        a.dispatchMediaKeyEvent(new KeyEvent(t, t, KeyEvent.ACTION_DOWN, key, 0));
        a.dispatchMediaKeyEvent(new KeyEvent(t, t, KeyEvent.ACTION_UP, key, 0));
    }
}
