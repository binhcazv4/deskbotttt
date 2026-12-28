package org.cheip.deskbot;

import android.accessibilityservice.AccessibilityService;
import android.accessibilityservice.AccessibilityServiceInfo;
import android.accessibilityservice.GestureDescription;
import android.content.ComponentName;
import android.content.ContentResolver;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.ColorSpace;
import android.graphics.Path;
import android.graphics.Rect;
import android.hardware.HardwareBuffer;
import android.os.Bundle;
import android.os.SystemClock;
import android.provider.Settings;
import android.util.Base64;
import android.view.Display;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import org.json.JSONObject;

/**
 * Its eyes and fingers in other apps. It is on only while something is done
 * there and for a moment after: off, no app sees an accessibility service. It
 * never looks into banks, wallets, password keepers or what is typed as a
 * password, and never answers the system's own questions about permissions.
 */
public final class Reach extends AccessibilityService {
    private static volatile Reach me;
    private static final long STAYS = 25_000;
    private static final Runnable OFF = Reach::off;
    /** what was shown last, by its number; there was a field with something in it */
    private static final List<Item> seen = new ArrayList<>();
    private static boolean typed;
    /** the last time a list was moved: by us, by the user's own finger */
    private volatile long ours, theirs;

    private static final String[] CLOSED = {"bank", "mbmobile", "vtpay", "viettelpay", "momo", "zalopay", "vnpay", "wallet", "binance",
            "bidv", "vietcombank", "vcb", "techcombank", "tpb.", "vietinbank", "agribank", "sacombank", "acb.", "timo", "cake.",
            "authenticator", "vnid", "paypal", "password", "bitwarden", "keepass", "lastpass", "metamask", "trustwallet",
            "permissioncontroller", "packageinstaller", "securitypermission", "deeptesting"};

    static boolean closed(String pkg) {
        String p = pkg.toLowerCase(Locale.ROOT);
        for (String c : CLOSED) if (p.contains(c)) return true;
        return false;
    }

    private static final class Item {
        final AccessibilityNodeInfo node;
        final String label, kind;
        Item(AccessibilityNodeInfo n, String l, String k) {
            node = n;
            label = l;
            kind = k;
        }
    }

    @Override protected void onServiceConnected() {
        me = this;
    }

    @Override public boolean onUnbind(android.content.Intent i) {
        me = null;
        synchronized (seen) {
            seen.clear();
        }
        return super.onUnbind(i);
    }

    @Override public void onAccessibilityEvent(AccessibilityEvent e) {
        if (e.getEventType() != AccessibilityEvent.TYPE_VIEW_SCROLLED || e.getClassName() == null) return;
        String c = e.getClassName().toString();
        long t = SystemClock.uptimeMillis();
        // (what we pushed rolls on for a moment)
        if (t - ours > 2500 && (c.contains("Recycler") || c.contains("Pager") || c.contains("Scroll") || c.contains("List") || c.contains("Web"))) theirs = t;
    }

    /** told of what the user's finger moves: only while it scrolls by itself */
    private void follow(boolean on) {
        AccessibilityServiceInfo i = getServiceInfo();
        int want = AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED | (on ? AccessibilityEvent.TYPE_VIEW_SCROLLED : 0);
        if (i == null || i.eventTypes == want) return;
        i.eventTypes = want;
        i.notificationTimeout = on ? 200 : 1000;
        theirs = 0;
        setServiceInfo(i);
    }

    @Override public void onInterrupt() {}

    // ---- on and off ----

    private static String name(Context c) {
        return new ComponentName(c, Reach.class).flattenToString();
    }

    private static void set(Context c, boolean on) throws IOException {
        ContentResolver r = c.getContentResolver();
        String was = Settings.Secure.getString(r, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES);
        StringBuilder now = new StringBuilder();
        for (String s : (was == null ? "" : was).split(":")) {
            if (!s.isEmpty() && !s.equals("null") && !s.startsWith(c.getPackageName() + "/")) now.append(now.length() > 0 ? ":" : "").append(s);
        }
        boolean others = now.length() > 0;
        if (on) now.append(others ? ":" : "").append(name(c));
        if (Adb.mayWrite(c)) {
            Settings.Secure.putString(r, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES, now.toString());
            Settings.Secure.putInt(r, Settings.Secure.ACCESSIBILITY_ENABLED, on || others ? 1 : 0);
        } else {
            Adb.shell(c, "settings put secure enabled_accessibility_services '" + now + "'; settings put secure accessibility_enabled "
                    + (on || others ? 1 : 0), 8);
        }
    }

    private static Reach on(Context c, long stays) throws IOException {
        Brain.MAIN.removeCallbacks(OFF);
        try {
            if (me == null) {
                set(c, true);
                for (int i = 0; i < 90 && me == null; i++) Thread.sleep(50);
            }
        } catch (InterruptedException e) {
            throw new IOException(e);
        } finally {
            Brain.MAIN.postDelayed(OFF, stays);
        }
        Reach r = me;
        if (r == null) throw new IOException("điện thoại không cho bật quyền trợ năng");
        return r;
    }

    private static void off() {
        Reach r = me;
        if (r != null) r.disableSelf();
    }

    /** (left on by a process that ended in the middle) */
    static void tidy(Context c) {
        String s = Settings.Secure.getString(c.getContentResolver(), Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES);
        if (s == null || !s.contains(c.getPackageName() + "/")) return;
        new Thread(() -> {
            try {
                set(c, false);
            } catch (IOException e) {
                android.util.Log.w("DeskBot", "reach", e);
            }
        }).start();
    }

    // ---- what is asked ----

    /** {"do": read|find|tap|hold|type|enter|scroll|swipe|key|shot|url, ..} */
    static Object go(Context c, JSONObject j) throws Exception {
        Reach r = on(c, Math.max(STAYS, j.optLong("stays")));
        String what = j.getString("do"), to = j.optString("to");
        r.follow(what.equals("swipe") && j.optLong("stays") > 0);
        switch (what) {
            case "read":
                return r.read();
            case "front":
                return new JSONObject().put("app", r.front());
            case "find": {
                Item i = r.find(to, j.optBoolean("field"));
                return new JSONObject().put("label", i.label).put("kind", i.kind).put("app", r.front()).put("typed", typed);
            }
            case "tap":
            case "hold": {
                if (Card.asking()) throw new IllegalStateException("đang có câu hỏi chờ chạm trên màn hình");
                Item i = r.find(to, false);
                if (!i.label.equals(j.optString("label", i.label))) throw new IllegalStateException("màn hình đã đổi, đọc lại rồi bấm");
                if (!r.press(i.node, what.equals("hold"))) throw new IllegalStateException("không bấm được " + i.label);
                Thread.sleep(700);
                return r.read();
            }
            case "type": {
                Item i = r.find(to, true);
                Bundle b = new Bundle();
                b.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, j.getString("text"));
                i.node.performAction(AccessibilityNodeInfo.ACTION_FOCUS);
                if (!i.node.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, b)) throw new IllegalStateException("ô này không nhận chữ");
                Thread.sleep(400);
                return r.read();
            }
            case "enter": {
                Item i = r.find(to, true);
                if (!i.node.performAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_IME_ENTER.getId())) throw new IllegalStateException("ô này không có nút xong");
                Thread.sleep(900);
                return r.read();
            }
            case "scroll":
                r.front();
                r.swipe(to, 260);
                Thread.sleep(700);
                return r.read();
            // (again and again, phone.rs: not in another app, and not when the user has just done it)
            case "swipe": {
                String app = r.front(), want = j.optString("app");
                long idle = j.optLong("idle"), since = SystemClock.uptimeMillis() - r.theirs;
                JSONObject o = new JSONObject().put("app", app);
                if (!want.isEmpty() && !want.equals(app)) return o;
                if (since < idle) return o.put("wait", idle - since);
                r.swipe(to, j.optInt("ms", 260));
                return o;
            }
            case "key": {
                int k;
                switch (to) {
                    case "back": k = GLOBAL_ACTION_BACK; break;
                    case "home": k = GLOBAL_ACTION_HOME; break;
                    case "recents": k = GLOBAL_ACTION_RECENTS; break;
                    case "notifications": k = GLOBAL_ACTION_NOTIFICATIONS; break;
                    case "quick_settings": k = GLOBAL_ACTION_QUICK_SETTINGS; break;
                    case "lock": k = GLOBAL_ACTION_LOCK_SCREEN; break;
                    case "screenshot": k = GLOBAL_ACTION_TAKE_SCREENSHOT; break;
                    default: throw new IllegalArgumentException("phím: back|home|recents|notifications|quick_settings|lock|screenshot");
                }
                r.performGlobalAction(k);
                return "ok";
            }
            case "shot":
                r.front();
                return r.shot();
            case "url":
                return new JSONObject().put("url", r.url());
            default:
                throw new IllegalArgumentException("việc lạ");
        }
    }

    /** the app in front; not one of those that are closed to it */
    private String front() throws Exception {
        AccessibilityNodeInfo n = root();
        return n.getPackageName() == null ? "" : n.getPackageName().toString();
    }

    private AccessibilityNodeInfo root() throws Exception {
        for (int i = 0; i < 12; i++) {
            AccessibilityNodeInfo n = getRootInActiveWindow();
            if (n != null && n.getPackageName() != null && !getPackageName().contentEquals(n.getPackageName())) {
                if (closed(n.getPackageName().toString())) {
                    off();
                    throw new SecurityException("DeskBot không đụng vào app ngân hàng, ví, mật khẩu hay hộp thoại xin quyền: để người dùng tự làm");
                }
                return n;
            }
            Thread.sleep(120);
        }
        throw new IllegalStateException("không thấy app nào trên màn hình");
    }

    private JSONObject read() throws Exception {
        AccessibilityNodeInfo n = root();
        StringBuilder s = new StringBuilder();
        synchronized (seen) {
            seen.clear();
            typed = false;
            walk(n, s, false, 0);
        }
        return new JSONObject().put("app", n.getPackageName()).put("screen", s.length() == 0 ? "(không có chữ, dùng look)" : s.toString());
    }

    private static String own(AccessibilityNodeInfo n) {
        if (n.isPassword()) return "(ô mật khẩu)";
        CharSequence t = n.getText(), d = n.getContentDescription();
        String s = t != null && t.length() > 0 ? t.toString() : d != null ? d.toString() : "";
        s = s.replaceAll("\\s+", " ").trim();
        // (a message with a code to sign in; not a button that is named so)
        return Ring.secret(s) && s.matches(".*\\d{4}.*") ? "(ẩn: mã hoặc số dư)" : s;
    }

    private static void words(AccessibilityNodeInfo n, StringBuilder s, int deep) {
        String t = own(n);
        if (!t.isEmpty() && s.indexOf(t) < 0) s.append(s.length() > 0 ? " · " : "").append(t);
        for (int i = 0; i < n.getChildCount() && deep < 12 && s.length() < 160; i++) {
            AccessibilityNodeInfo k = n.getChild(i);
            if (k != null && k.isVisibleToUser() && !k.isClickable()) words(k, s, deep + 1);
        }
    }

    /** numbered: what can be pressed or typed in; the rest only as words */
    private void walk(AccessibilityNodeInfo n, StringBuilder out, boolean inside, int deep) {
        if (!n.isVisibleToUser() || out.length() > 3600 || deep > 60) return;
        boolean can = n.isClickable() || n.isEditable() || n.isLongClickable();
        if (n.isEditable() && !n.isShowingHintText() && n.getText() != null && n.getText().length() > 0) typed = true;
        if (can) {
            StringBuilder w = new StringBuilder();
            words(n, w, 0);
            String id = n.getViewIdResourceName();
            if (w.length() == 0 && id != null) w.append(id.substring(id.indexOf('/') + 1));
            String label = w.length() > 160 ? w.substring(0, 160) : w.toString();
            if (!label.isEmpty() || n.isEditable()) {
                CharSequence hint = n.getHintText();
                if (n.isEditable() && label.isEmpty() && hint != null) label = hint.toString();
                seen.add(new Item(n, label, n.isEditable() ? "ô nhập" : "nút"));
                out.append(seen.size()).append(n.isEditable() ? " [ô nhập] " : n.isCheckable() ? n.isChecked() ? " [đang bật] " : " [đang tắt] " : " ")
                        .append(label).append('\n');
            }
        } else if (!inside) {
            String t = own(n);
            if (!t.isEmpty()) out.append("- ").append(t.length() > 300 ? t.substring(0, 300) + "…" : t).append('\n');
        }
        for (int i = 0; i < n.getChildCount(); i++) {
            AccessibilityNodeInfo k = n.getChild(i);
            if (k != null) walk(k, out, inside || can, deep + 1);
        }
    }

    /** by its number, or by what stands on it */
    private Item find(String to, boolean field) throws Exception {
        if (seen.isEmpty() || !to.matches("\\d+")) read();
        else root();
        synchronized (seen) {
            if (to.matches("\\d{1,3}")) {
                int n = Integer.parseInt(to);
                if (n >= 1 && n <= seen.size() && (!field || seen.get(n - 1).node.isEditable())) return ready(seen.get(n - 1));
            }
            String q = Hands.flat(to);
            Item best = null;
            int good = 9;
            for (Item i : seen) {
                if (field && !i.node.isEditable()) continue;
                String l = Hands.flat(i.label);
                int n = field && q.isEmpty() ? i.node.isFocused() ? 0 : 3 : q.isEmpty() ? 9 : l.equals(q) ? 0 : l.startsWith(q) ? 1 : l.contains(q) ? 2 : 9;
                if (n < good) {
                    good = n;
                    best = i;
                }
            }
            if (best == null) throw new IllegalArgumentException("không thấy \"" + to + "\" trên màn hình");
            return ready(best);
        }
    }

    private static Item ready(Item i) {
        if (!i.node.refresh()) throw new IllegalStateException("màn hình đã đổi, đọc lại rồi làm");
        if (i.node.isPassword()) throw new SecurityException("ô mật khẩu: để người dùng tự gõ");
        return i;
    }

    /** "down": what is further down comes up */
    private void swipe(String to, int ms) throws Exception {
        boolean up = to.equals("up"), side = to.equals("left") || to.equals("right");
        Rect s = getSystemService(android.view.WindowManager.class).getCurrentWindowMetrics().getBounds();
        float x = s.width() / 2f, y = s.height() / 2f, k = side ? s.width() * 0.32f : s.height() * 0.24f;
        float d = up || to.equals("left") ? k : -k;
        Path p = new Path();
        p.moveTo(side ? x - d : x, side ? y : y - d);
        p.lineTo(side ? x + d : x, side ? y : y + d);
        ours = SystemClock.uptimeMillis();
        draw(p, ms);
        ours = SystemClock.uptimeMillis();
    }

    private boolean press(AccessibilityNodeInfo n, boolean hold) throws Exception {
        if (n.performAction(hold ? AccessibilityNodeInfo.ACTION_LONG_CLICK : AccessibilityNodeInfo.ACTION_CLICK)) return true;
        Rect r = new Rect();
        n.getBoundsInScreen(r);
        if (r.isEmpty()) return false;
        Path p = new Path();
        p.moveTo(r.centerX(), r.centerY());
        return draw(p, hold ? 700 : 60);
    }

    private boolean draw(Path p, long ms) throws Exception {
        CompletableFuture<Boolean> done = new CompletableFuture<>();
        GestureDescription g = new GestureDescription.Builder().addStroke(new GestureDescription.StrokeDescription(p, 0, ms)).build();
        dispatchGesture(g, new GestureResultCallback() {
            @Override public void onCompleted(GestureDescription d) { done.complete(true); }
            @Override public void onCancelled(GestureDescription d) { done.complete(false); }
        }, Brain.MAIN);
        return done.get(3, TimeUnit.SECONDS);
    }

    private JSONObject shot() throws Exception {
        CompletableFuture<String> got = new CompletableFuture<>();
        takeScreenshot(Display.DEFAULT_DISPLAY, Runnable::run, new TakeScreenshotCallback() {
            @Override public void onSuccess(ScreenshotResult s) {
                try (HardwareBuffer b = s.getHardwareBuffer()) {
                    got.complete(jpeg(b, s.getColorSpace()));
                } catch (RuntimeException e) {
                    android.util.Log.w("DeskBot", "shot", e);
                    got.complete(null);
                }
            }
            @Override public void onFailure(int e) { got.complete(null); }
        });
        String j = got.get(5, TimeUnit.SECONDS);
        if (j == null) throw new IllegalStateException("không chụp được màn hình này");
        return new JSONObject().put("jpeg", j);
    }

    /** Read and made smaller here: asked to, the phone's own drawing library starts
     *  the GPU for it and keeps 20 MB from then on. */
    private static String jpeg(HardwareBuffer b, ColorSpace colors) {
        int w = Math.min(b.getWidth(), 720), h = Math.round(b.getHeight() * (w / (float) b.getWidth()));
        Bitmap s = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
        if (!Native.shrink(b, s)) {
            Bitmap g = Bitmap.wrapHardwareBuffer(b, colors);
            if (g == null) return null;
            Bitmap all = g.copy(Bitmap.Config.ARGB_8888, false);
            g.recycle();
            s.recycle();
            s = Bitmap.createScaledBitmap(all, w, h, true);
            if (s != all) all.recycle();
        }
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        s.compress(Bitmap.CompressFormat.JPEG, 72, o);
        s.recycle();
        return Base64.encodeToString(o.toByteArray(), Base64.NO_WRAP);
    }

    /** the address in a browser's bar */
    private String url() throws Exception {
        AccessibilityNodeInfo n = root();
        String p = n.getPackageName().toString();
        for (String id : new String[] {"url_bar", "location_bar_edit_text", "mozac_browser_toolbar_url_view", "url_field", "address_bar"}) {
            for (AccessibilityNodeInfo k : n.findAccessibilityNodeInfosByViewId(p + ":id/" + id)) {
                String s = own(k);
                if (s.contains(".") && !s.contains(" ")) return s.startsWith("http") ? s : "https://" + s;
            }
        }
        throw new IllegalStateException("không thấy địa chỉ trang web nào trên màn hình");
    }
}
