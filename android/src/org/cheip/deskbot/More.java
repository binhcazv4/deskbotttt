package org.cheip.deskbot;

import android.app.AlarmManager;
import android.app.AppOpsManager;
import android.app.SearchManager;
import android.app.usage.UsageEvents;
import android.app.usage.UsageStatsManager;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ContentUris;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.net.Uri;
import android.os.Process;
import android.provider.CalendarContract;
import android.provider.ContactsContract.CommonDataKinds.Phone;
import android.provider.MediaStore;
import android.provider.Settings;
import android.telephony.SmsManager;
import java.util.ArrayList;
import java.util.TimeZone;
import org.json.JSONArray;
import org.json.JSONObject;

/** People, messages, the calendar, maps and pages: the rest of what an assistant does here. */
final class More {
    private More() {}

    /** (what the user asks for brings up the phone's own question; what it looks up by itself does not) */
    private static void may(Context c, JSONObject j, String p, String what) throws InterruptedException {
        if (j.optBoolean("ask")) Ask.need(c, what, "android.permission." + p);
        else if (c.checkSelfPermission("android.permission." + p) != PackageManager.PERMISSION_GRANTED)
            throw new SecurityException("chưa có quyền " + what + ": mở app DeskBot để cấp");
    }

    /** null: not one of these */
    static Object go(Context c, JSONObject j) throws Exception {
        switch (j.getString("a")) {
            case "people":
                return people(c, j);
            case "call":
                may(c, j, "CALL_PHONE", "gọi điện");
                Hands.start(c, new Intent(Intent.ACTION_CALL, Uri.fromParts("tel", j.getString("number"), null)));
                return new JSONObject().put("calling", j.getString("number"));
            case "sms": {
                may(c, j, "SEND_SMS", "gửi tin nhắn");
                SmsManager m = c.getSystemService(SmsManager.class);
                ArrayList<String> parts = m.divideMessage(j.getString("text"));
                m.sendMultipartTextMessage(j.getString("number"), null, parts, null, null);
                return new JSONObject().put("sent_to", j.getString("number"));
            }
            case "events":
                return events(c, j, j.getLong("from"), j.getLong("to"));
            case "event":
                return event(c, j);
            case "launch":
                return launch(c, j.getString("kind"), j.optString("q"));
            case "clip":
                c.getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("DeskBot", j.getString("text")));
                return "ok";
            case "clock":
                Clock.at(c, j.getLong("ms"));
                return "ok";
            case "ring":
                Clock.ring(c, j.getString("title"), j.getString("text"));
                return "ok";
            case "sh":
                return new JSONObject().put("out", Adb.shell(c, j.getString("cmd"), j.optInt("secs", 20)));
            case "screen":
                return Reach.go(c, j);
            case "notices":
                return Ring.go(c, j);
            case "next_alarm": {
                AlarmManager.AlarmClockInfo a = c.getSystemService(AlarmManager.class).getNextAlarmClock();
                // (our own reminders are no alarm that wakes anybody)
                if (a == null || a.getShowIntent() != null && c.getPackageName().equals(a.getShowIntent().getCreatorPackage())) return 0L;
                return a.getTriggerTime();
            }
            case "where":
                return Where.go(c);
            case "mics":
                return Mics.list(c);
            case "names":
                return names(c, j.getJSONArray("uids"));
            case "usage":
                return usage(c, j.getLong("from"), j.getLong("to"));
            case "opened":
                return opened(c, j.getJSONArray("after"), j.getLong("within"));
            default:
                return null;
        }
    }

    // ---- which apps, and when (the user allows it in the settings: Main.java) ----

    static boolean mayWatch(Context c) {
        return c.getSystemService(AppOpsManager.class).checkOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), c.getPackageName())
                == AppOpsManager.MODE_ALLOWED;
    }

    private static UsageStatsManager watch(Context c) {
        if (!mayWatch(c)) throw new SecurityException("chưa có quyền xem app nào đang dùng: mở app DeskBot để cấp");
        return c.getSystemService(UsageStatsManager.class);
    }

    /** null: the launcher, the system, ourselves, a bank */
    private static String label(Context c, String pkg, String home) {
        PackageManager m = c.getPackageManager();
        if (pkg.equals(home) || pkg.equals(c.getPackageName()) || Reach.closed(pkg) || m.getLaunchIntentForPackage(pkg) == null) return null;
        try {
            return m.getApplicationLabel(m.getApplicationInfo(pkg, 0)).toString();
        } catch (PackageManager.NameNotFoundException e) {
            return null;
        }
    }

    /** whose uid that is: "" for the banks' and those without a name */
    private static JSONObject names(Context c, JSONArray uids) throws Exception {
        PackageManager m = c.getPackageManager();
        JSONArray r = new JSONArray();
        for (int i = 0; i < uids.length(); i++) {
            String name = "";
            String[] l = m.getPackagesForUid(uids.getInt(i));
            for (int k = 0; l != null && k < l.length && name.isEmpty(); k++) {
                if (Reach.closed(l[k])) break;
                try {
                    name = m.getApplicationLabel(m.getApplicationInfo(l[k], 0)).toString();
                } catch (PackageManager.NameNotFoundException e) {
                    // (gone meanwhile)
                }
            }
            r.put(name);
        }
        return new JSONObject().put("names", r);
    }

    private static String home(Context c) {
        android.content.pm.ResolveInfo i = c.getPackageManager().resolveActivity(new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME), 0);
        return i == null ? "" : i.activityInfo.packageName;
    }

    /** counted from what came to the front and left it: the system's own sums are for whole days */
    private static JSONObject usage(Context c, long from, long to) throws Exception {
        UsageEvents l = watch(c).queryEvents(from, to);
        UsageEvents.Event e = new UsageEvents.Event();
        java.util.HashMap<String, Long> sum = new java.util.HashMap<>();
        String front = null;
        long since = 0;
        while (l != null && l.getNextEvent(e)) {
            int t = e.getEventType();
            boolean in = t == UsageEvents.Event.ACTIVITY_RESUMED;
            boolean out = t == UsageEvents.Event.ACTIVITY_PAUSED && e.getPackageName().equals(front) || t == UsageEvents.Event.SCREEN_NON_INTERACTIVE;
            if (!in && !out) continue;
            if (front != null) sum.merge(front, e.getTimeStamp() - since, Long::sum);
            front = in ? e.getPackageName() : null;
            since = e.getTimeStamp();
        }
        if (front != null) sum.merge(front, to - since, Long::sum);
        String home = home(c);
        long all = 0;
        ArrayList<java.util.Map.Entry<String, Long>> best = new ArrayList<>(sum.entrySet());
        best.sort((a, b) -> Long.compare(b.getValue(), a.getValue()));
        JSONArray r = new JSONArray();
        for (java.util.Map.Entry<String, Long> x : best) {
            String name = label(c, x.getKey(), home);
            if (name == null) continue;
            all += x.getValue();
            if (r.length() < 8 && x.getValue() >= 60_000) r.put(new JSONObject().put("app", name).put("minutes", x.getValue() / 60_000));
        }
        return new JSONObject().put("total", all / 60_000).put("apps", r);
    }

    /** the first app that was opened within so long after each of these times */
    private static JSONObject opened(Context c, JSONArray after, long within) throws Exception {
        UsageStatsManager m = watch(c);
        String home = home(c);
        JSONArray r = new JSONArray();
        for (int i = 0; i < after.length(); i++) {
            long t = after.getLong(i);
            UsageEvents l = m.queryEvents(t, t + within);
            UsageEvents.Event e = new UsageEvents.Event();
            String name = null;
            while (name == null && l != null && l.getNextEvent(e))
                if (e.getEventType() == UsageEvents.Event.ACTIVITY_RESUMED) name = label(c, e.getPackageName(), home);
            r.put(name == null ? "" : name);
        }
        return new JSONObject().put("apps", r);
    }

    private static JSONObject people(Context c, JSONObject j) throws Exception {
        may(c, j, "READ_CONTACTS", "danh bạ");
        String q = Hands.flat(j.optString("name"));
        JSONArray good = new JSONArray(), some = new JSONArray();
        if (q.isEmpty()) throw new IllegalArgumentException("tên ai?");
        try (Cursor r = c.getContentResolver().query(Phone.CONTENT_URI, new String[] {Phone.DISPLAY_NAME, Phone.NUMBER}, null, null, Phone.DISPLAY_NAME)) {
            java.util.HashSet<String> once = new java.util.HashSet<>();
            while (r != null && r.moveToNext()) {
                String n = r.getString(0), t = r.getString(1), f = Hands.flat(n);
                if (t == null || !f.contains(q) || !once.add(f + t.replaceAll("[^0-9+]", ""))) continue;
                (f.equals(q) ? good : some).put(new JSONObject().put("name", n).put("number", t));
            }
        }
        JSONArray l = good.length() > 0 ? good : some;
        while (l.length() > 8) l.remove(8);
        return new JSONObject().put("people", l);
    }

    private static JSONObject events(Context c, JSONObject j, long from, long to) throws Exception {
        may(c, j, "READ_CALENDAR", "lịch");
        Uri.Builder u = CalendarContract.Instances.CONTENT_URI.buildUpon();
        ContentUris.appendId(u, from);
        ContentUris.appendId(u, to);
        JSONArray l = new JSONArray();
        try (Cursor r = c.getContentResolver().query(u.build(), new String[] {CalendarContract.Instances.TITLE, CalendarContract.Instances.BEGIN,
                CalendarContract.Instances.END, CalendarContract.Instances.ALL_DAY, CalendarContract.Instances.EVENT_LOCATION}, null, null, CalendarContract.Instances.BEGIN)) {
            while (r != null && r.moveToNext() && l.length() < 20)
                l.put(new JSONObject().put("title", r.getString(0)).put("begin", r.getLong(1) / 1000).put("end", r.getLong(2) / 1000)
                        .put("all_day", r.getInt(3) == 1).put("place", r.getString(4) == null ? "" : r.getString(4)));
        }
        return new JSONObject().put("events", l);
    }

    private static JSONObject event(Context c, JSONObject j) throws Exception {
        may(c, j, "WRITE_CALENDAR", "lịch");
        long id = -1;
        try (Cursor r = c.getContentResolver().query(CalendarContract.Calendars.CONTENT_URI, new String[] {CalendarContract.Calendars._ID},
                CalendarContract.Calendars.CALENDAR_ACCESS_LEVEL + ">=" + CalendarContract.Calendars.CAL_ACCESS_CONTRIBUTOR + " AND "
                        + CalendarContract.Calendars.VISIBLE + "=1", null, CalendarContract.Calendars.IS_PRIMARY + " DESC")) {
            if (r != null && r.moveToFirst()) id = r.getLong(0);
        }
        if (id < 0) throw new IllegalStateException("điện thoại chưa có lịch nào để ghi vào");
        ContentValues v = new ContentValues();
        v.put(CalendarContract.Events.CALENDAR_ID, id);
        v.put(CalendarContract.Events.TITLE, j.getString("title"));
        v.put(CalendarContract.Events.EVENT_LOCATION, j.optString("place"));
        v.put(CalendarContract.Events.DTSTART, j.getLong("from"));
        v.put(CalendarContract.Events.DTEND, j.getLong("to"));
        v.put(CalendarContract.Events.EVENT_TIMEZONE, TimeZone.getDefault().getID());
        Uri u = c.getContentResolver().insert(CalendarContract.Events.CONTENT_URI, v);
        if (u == null) throw new IllegalStateException("không ghi được vào lịch");
        ContentValues r = new ContentValues();
        r.put(CalendarContract.Reminders.EVENT_ID, ContentUris.parseId(u));
        r.put(CalendarContract.Reminders.MINUTES, 15);
        r.put(CalendarContract.Reminders.METHOD, CalendarContract.Reminders.METHOD_ALERT);
        c.getContentResolver().insert(CalendarContract.Reminders.CONTENT_URI, r);
        return new JSONObject().put("added", j.getString("title"));
    }

    private static Object launch(Context c, String kind, String q) throws Exception {
        String e = Uri.encode(q);
        Intent i;
        switch (kind) {
            case "url":
                if (!q.matches("(?i)https?://\\S+")) throw new IllegalArgumentException("địa chỉ phải bắt đầu bằng https://");
                i = new Intent(Intent.ACTION_VIEW, Uri.parse(q));
                break;
            case "web_search": i = new Intent(Intent.ACTION_VIEW, Uri.parse("https://www.google.com/search?q=" + e)); break;
            case "map": i = new Intent(Intent.ACTION_VIEW, Uri.parse("geo:0,0?q=" + e)); break;
            case "navigate": i = new Intent(Intent.ACTION_VIEW, Uri.parse("google.navigation:q=" + e)); break;
            case "youtube": i = new Intent(Intent.ACTION_VIEW, Uri.parse("https://www.youtube.com/results?search_query=" + e)); break;
            case "music":
                i = new Intent(MediaStore.INTENT_ACTION_MEDIA_PLAY_FROM_SEARCH).putExtra(MediaStore.EXTRA_MEDIA_FOCUS, "vnd.android.cursor.item/*")
                        .putExtra(SearchManager.QUERY, q);
                break;
            case "email": i = new Intent(Intent.ACTION_SENDTO, Uri.parse("mailto:" + e)); break;
            case "dial": i = new Intent(Intent.ACTION_DIAL, Uri.fromParts("tel", q, null)); break;
            case "camera": i = new Intent(MediaStore.INTENT_ACTION_STILL_IMAGE_CAMERA); break;
            case "video": i = new Intent(MediaStore.INTENT_ACTION_VIDEO_CAMERA); break;
            case "settings": {
                String s;
                switch (q) {
                    case "wifi": s = Settings.ACTION_WIFI_SETTINGS; break;
                    case "bluetooth": s = Settings.ACTION_BLUETOOTH_SETTINGS; break;
                    case "display": s = Settings.ACTION_DISPLAY_SETTINGS; break;
                    case "sound": s = Settings.ACTION_SOUND_SETTINGS; break;
                    case "battery": s = Intent.ACTION_POWER_USAGE_SUMMARY; break;
                    case "apps": s = Settings.ACTION_APPLICATION_SETTINGS; break;
                    case "storage": s = Settings.ACTION_INTERNAL_STORAGE_SETTINGS; break;
                    case "location": s = Settings.ACTION_LOCATION_SOURCE_SETTINGS; break;
                    default: s = Settings.ACTION_SETTINGS;
                }
                i = new Intent(s);
                break;
            }
            default: throw new IllegalArgumentException("kind?");
        }
        Hands.start(c, i);
        return new JSONObject().put("opened", kind).put("q", q);
    }
}
