package org.cheip.deskbot;

import android.content.Context;
import android.content.res.Configuration;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.hardware.display.DisplayManager;
import android.os.SystemClock;
import android.text.InputType;
import android.text.SpannableString;
import android.text.style.ForegroundColorSpan;
import android.text.style.RelativeSizeSpan;
import android.util.Log;
import android.view.Display;
import android.view.Gravity;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * A question that waits for a touch, or what a command is doing: a black card
 * at the bottom of the screen, where the thumb is. The window is there only as
 * long as the card. What may be done with a touch is decided in act.rs: this
 * only shows it and says what was touched.
 */
final class Card {
    private static final int WHITE = 0xfff2f2f2, GREY = 0xff9a9a9f, BLOCK = 0xff17171a, WARN = 0xffffb454, RED = 0xffff5a4f, GREEN = 0xff4cd07d;
    /** a card that has just come is not what the finger meant */
    private static final long FRESH = 450;

    private static Card me;
    /** the question on the screen, and whether what a command does may be shown over it */
    private static volatile boolean asks;
    private static final Runnable gone = () -> close(false);

    private final Context c;
    private final WindowManager wm;
    private final WindowManager.LayoutParams at;
    private final Box box;
    private final float d;
    private long since;

    /** "@ASK {..}", "@ASKEND", "@RUN {..}", "@PEN {..}": from any thread */
    static void line(String s) {
        Brain.MAIN.post(() -> {
            try {
                int sp = s.indexOf(' ');
                JSONObject j = sp > 0 ? new JSONObject(s.substring(sp + 1)) : null;
                if (s.startsWith("@ASK ")) ask(j);
                else if (s.equals("@ASKEND")) asked();
                else if (s.startsWith("@RUN ")) run(j);
                else if (s.startsWith("@PEN ")) pen(j);
            } catch (JSONException | RuntimeException e) {
                Log.w("DeskBot", "card", e);
                close(asks);
            }
        });
    }

    /** (what it allowed shows itself in the same card a moment later) */
    private static void asked() {
        if (!asks) return;
        asks = false;
        Brain.MAIN.removeCallbacks(gone);
        Brain.MAIN.postDelayed(gone, 180);
    }

    /** is there one that waits for a finger, and only for that */
    static boolean asking() {
        return asks;
    }

    static void away() {
        close(asks);
    }

    /** question: only if it is one */
    private static void close(boolean question) {
        if (me == null || question != asks) return;
        Card k = me;
        me = null;
        asks = false;
        Brain.MAIN.removeCallbacks(gone);
        try {
            k.wm.removeView(k.box);
        } catch (RuntimeException e) {
            Log.w("DeskBot", "card closes", e);
        }
    }

    private static Card open() {
        if (me == null) {
            Context s = Brain.service();
            if (s == null || !android.provider.Settings.canDrawOverlays(s)) return null;
            me = new Card(s);
        }
        return me;
    }

    private Card(Context service) {
        Display dp = service.getSystemService(DisplayManager.class).getDisplay(Display.DEFAULT_DISPLAY);
        c = service.createWindowContext(dp, WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY, null);
        wm = c.getSystemService(WindowManager.class);
        d = c.getResources().getDisplayMetrics().density;
        box = new Box(c);
        int w = wm.getCurrentWindowMetrics().getBounds().width();
        at = new WindowManager.LayoutParams(Math.min(w - px(20), px(460)), WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE | WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL
                        | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN, PixelFormat.TRANSLUCENT);
        at.setTitle("DeskBot card");
        at.gravity = Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL;
        at.y = px(10);
        // over the bar at the bottom, and over a keyboard
        at.setFitInsetsTypes(WindowInsets.Type.systemBars() | WindowInsets.Type.ime());
        // it slides in without being drawn again
        at.windowAnimations = android.R.style.Animation_InputMethod;
    }

    private void show() {
        if (box.isAttachedToWindow() || box.getParent() != null) {
            wm.updateViewLayout(box, at);
        } else {
            since = SystemClock.uptimeMillis();
            wm.addView(box, at);
        }
    }

    // ---- a question ----

    private static void ask(JSONObject j) {
        Context s = Brain.service();
        if (s == null) return;
        // (a film or a game is not interrupted: Claude can wait)
        if (j.optBoolean("later") && s.getResources().getConfiguration().orientation == Configuration.ORIENTATION_LANDSCAPE) return;
        Card k = open();
        if (k == null) return;
        Brain.MAIN.removeCallbacks(gone);
        asks = true;
        k.fill(j);
        k.show();
        k.since = SystemClock.uptimeMillis();
        k.box.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK);
    }

    private static void say(JSONObject q, Object... more) {
        try {
            JSONObject r = new JSONObject().put("id", q.optString("id"));
            for (int i = 0; i < more.length; i += 2) r.put((String) more[i], more[i + 1]);
            Native.answer(r.toString());
        } catch (JSONException e) {
            Log.w("DeskBot", "answer", e);
        }
    }

    // ---- speaking instead of typing (act.rs) ----

    /** the field that is written to now, the card it belongs to, its button */
    private Field open;
    private String asked = "";
    private TextView speak;
    private boolean speaks;

    /** {"id": .., "on": .., "text": what was said} */
    private static void pen(JSONObject j) {
        Card k = me;
        if (k == null || !asks || k.open == null || !j.optString("id").equals(k.asked)) return;
        String t = j.optString("text");
        if (!t.isEmpty()) {
            android.text.Editable e = k.open.getText();
            int at = Math.max(0, k.open.getSelectionEnd());
            e.insert(at, (at > 0 && !Character.isWhitespace(e.charAt(at - 1)) ? " " : "") + t);
        }
        k.hears(j.optBoolean("on"));
    }

    private void hears(boolean on) {
        speaks = on;
        if (speak == null) return;
        speak.setText(on ? "Đang nghe…" : "Nói");
        speak.setTextColor(on ? Color.BLACK : WHITE);
        speak.setBackground(round(on ? GREEN : BLOCK, 24));
    }

    /** the button that listens for this field */
    private TextView mouth(JSONObject j, Field e) {
        open = e;
        asked = j.optString("id");
        speak = pill("Nói", BLOCK, WHITE, () -> say(j, "r", speaks ? "hush" : "speak"));
        speaks = false;
        return speak;
    }

    private void fill(JSONObject j) {
        typing(false);
        running = null;
        open = null;
        speak = null;
        box.removeAllViews();
        head(j.optString("place"), j.optString("title"), GREY);
        boolean write = j.optBoolean("write");
        boolean secret = j.optBoolean("secret"), edit = j.optBoolean("edit"), hold = j.optBoolean("hold");
        JSONArray opts = j.optJSONArray("opts");
        boolean choose = !write && opts != null && opts.length() > 0;
        String text = j.optString("text");
        if (choose) box.addView(tall(words(text, 15, WHITE, 0), 0.2f), under());
        else if (!text.isEmpty()) block(text, 14, 0.34f, !j.optString("more").isEmpty());
        String note = j.optString("note");
        if (!note.isEmpty()) box.addView(words(note, 13, WARN, 8));
        LinearLayout row = row();
        if (secret) {
            Field e = field("", true);
            row.addView(pill("Huỷ", BLOCK, WHITE, () -> say(j, "r", "no")), wide(1));
            row.addView(pill("Gửi", WHITE, Color.BLACK, () -> say(j, "r", "other", "text", e.getText().toString())), wide(1));
            type(e);
        } else if (write) {
            Field e = field("", false);
            e.setHint("Hỏi gì, nhờ gì, hay \"nhắc t 15h…\"");
            e.setHintTextColor(GREY);
            e.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
            if (opts != null && opts.length() > 0) box.addView(chips(j, opts), under());
            row.addView(pill("Thôi", BLOCK, WHITE, () -> say(j, "r", "no")), wide(1));
            row.addView(mouth(j, e), wide(1));
            row.addView(pill("Gửi", WHITE, Color.BLACK, () -> say(j, "r", "other", "text", e.getText().toString())), wide(1));
            type(e);
        } else if (choose) {
            choices(j, opts, row);
        } else {
            String yes = j.optString("yes"), no = j.optString("no"), more = j.optString("more");
            row.addView(pill(no.isEmpty() ? "Không" : no, BLOCK, WHITE, () -> say(j, "r", "no")), wide(2));
            if (!more.isEmpty()) row.addView(pill(more, BLOCK, WHITE, () -> write(j, more, "", "other")), wide(3));
            if (edit) row.addView(pill("Sửa", BLOCK, WHITE, () -> change(j, text)), wide(2));
            if (j.optBoolean("later")) row.addView(pill("Để sau", BLOCK, WHITE, () -> say(j, "r", "later")), wide(2));
            if (hold) row.addView(new Hold(c, "Giữ để chạy", () -> say(j, "r", "yes", "held", true)), wide(3));
            else row.addView(pill(!yes.isEmpty() ? yes : edit ? "Chạy" : "Đồng ý", WHITE, Color.BLACK, () -> say(j, "r", "yes", "held", false)), wide(3));
        }
        box.addView(row);
        String all = j.optString("all");
        if (!all.isEmpty()) box.addView(pill(all, BLOCK, WHITE, () -> say(j, "r", "all")), under());
    }

    /** what is easier to touch than to type: one line of it, more by sliding */
    private View chips(JSONObject j, JSONArray opts) {
        LinearLayout l = new LinearLayout(c);
        for (int i = 0; i < opts.length(); i++) {
            int n = i;
            TextView t = pill(opts.optJSONObject(i).optString("label"), BLOCK, WHITE, () -> say(j, "r", "opts", "n", new JSONArray().put(n)));
            t.setTextSize(13);
            t.setMinHeight(px(40));
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT);
            p.setMarginEnd(px(6));
            l.addView(t, p);
        }
        android.widget.HorizontalScrollView v = new android.widget.HorizontalScrollView(c);
        v.setHorizontalScrollBarEnabled(false);
        v.addView(l);
        return v;
    }

    private void choices(JSONObject j, JSONArray opts, LinearLayout row) {
        boolean many = j.optBoolean("many");
        boolean[] on = new boolean[opts.length()];
        LinearLayout list = new LinearLayout(c);
        list.setOrientation(LinearLayout.VERTICAL);
        for (int i = 0; i < opts.length(); i++) {
            JSONObject o = opts.optJSONObject(i);
            int n = i;
            String l = o.optString("label"), about = o.optString("note");
            TextView v = pill("", BLOCK, WHITE, null);
            v.setText(option(l, about, false));
            v.setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
            v.setOnClickListener(x -> {
                if (early()) return;
                if (!many) {
                    say(j, "r", "opts", "n", new JSONArray().put(n));
                    return;
                }
                on[n] = !on[n];
                v.setBackground(round(on[n] ? WHITE : BLOCK, 18));
                v.setTextColor(on[n] ? Color.BLACK : WHITE);
                v.setText(option(l, about, on[n]));
            });
            v.setBackground(round(BLOCK, 18));
            list.addView(v, under());
        }
        box.addView(tall(list, 0.45f));
        row.addView(pill("Để sau", BLOCK, WHITE, () -> say(j, "r", j.optBoolean("later") ? "later" : "no")), wide(1));
        row.addView(pill("Ý khác", BLOCK, WHITE, () -> other(j)), wide(1));
        if (many) row.addView(pill("Xong", WHITE, Color.BLACK, () -> {
            JSONArray n = new JSONArray();
            for (int i = 0; i < on.length; i++) if (on[i]) n.put(i);
            if (n.length() > 0) say(j, "r", "opts", "n", n);
        }), wide(1));
    }

    /** what is chosen, and small under it what it means */
    private static CharSequence option(String l, String about, boolean on) {
        if (about.isEmpty()) return l;
        SpannableString s = new SpannableString(l + "\n" + about);
        s.setSpan(new RelativeSizeSpan(0.86f), l.length(), s.length(), 0);
        s.setSpan(new ForegroundColorSpan(on ? 0xff55555a : GREY), l.length(), s.length(), 0);
        return s;
    }

    /** the command as text to change; it is judged and shown again afterwards */
    private void change(JSONObject j, String text) {
        write(j, "Sửa lệnh", text, "edit");
    }

    private void other(JSONObject j) {
        write(j, j.optString("text"), "", "other");
    }

    private void write(JSONObject j, String title, String text, String as) {
        box.removeAllViews();
        head(j.optString("place"), title, GREY);
        Field e = field(text, false);
        LinearLayout row = row();
        row.addView(pill("Thôi", BLOCK, WHITE, () -> {
            if (speaks) say(j, "r", "hush");
            fill(j);
            show();
            since = SystemClock.uptimeMillis();
        }), wide(1));
        // (a command is not dictated)
        if (as.equals("other")) row.addView(mouth(j, e), wide(1));
        row.addView(pill("Xong", WHITE, Color.BLACK, () -> say(j, "r", as, "text", e.getText().toString())), wide(1));
        box.addView(row);
        type(e);
        e.setSelection(e.getText().length());
        show();
    }

    // ---- what runs ----

    /** the command whose output comes in; its card stays the same: a finger may be on it */
    private String running;
    private ScrollView output;
    /** a command that was put out of sight until it is over */
    private static String hidden = "";

    private static void run(JSONObject j) {
        String state = j.optString("state"), out = j.optString("out");
        String id = j.optString("place") + "\n" + j.optString("text");
        boolean runs = state.equals("run"), unseen = id.equals(hidden);
        // (over: the same command is seen again the next time)
        if (!runs && unseen) hidden = "";
        // (a question is more important)
        if (asks || runs && unseen) return;
        Card k = open();
        if (k == null) return;
        boolean same = id.equals(k.running);
        // (two at a time: the one that began last is seen)
        if (runs && !same && k.running != null && !out.isEmpty()) return;
        Brain.MAIN.removeCallbacks(gone);
        if (!runs || !same) k.result(j, state);
        k.running = runs ? id : null;
        ((TextView) k.output.getChildAt(0)).setText(out);
        k.output.setVisibility(out.isEmpty() ? View.GONE : View.VISIBLE);
        k.output.post(() -> k.output.fullScroll(View.FOCUS_DOWN));
        k.show();
        if (!runs) Brain.MAIN.postDelayed(gone, 1000L * j.optInt("secs", 6));
    }

    private void result(JSONObject j, String state) {
        boolean runs = state.equals("run"), ok = state.equals("ok");
        typing(false);
        box.removeAllViews();
        head(j.optString("place"), runs ? "Đang chạy…" : ok ? "Xong" : "Không được", runs ? GREY : ok ? GREEN : RED);
        TextView what = words(j.optString("text"), 13, GREY, 0);
        what.setTypeface(Typeface.MONOSPACE);
        what.setMaxLines(2);
        what.setEllipsize(android.text.TextUtils.TruncateAt.END);
        box.addView(what);
        output = block("", 12, 0.26f, false);
        LinearLayout row = row();
        if (runs) row.addView(pill("Dừng", RED, WHITE, () -> say(j, "r", "stop", "place", j.optString("place"))), wide(1));
        row.addView(pill("Ẩn", BLOCK, WHITE, () -> {
            if (running != null) hidden = running;
            close(false);
        }), wide(1));
        box.addView(row);
    }

    // ---- its parts ----

    private boolean early() {
        return SystemClock.uptimeMillis() - since < FRESH;
    }

    private int px(float dp) {
        return Math.round(dp * d);
    }

    private GradientDrawable round(int color, float r) {
        GradientDrawable g = new GradientDrawable();
        g.setColor(color);
        g.setCornerRadius(r * d);
        return g;
    }

    private TextView words(String s, float size, int color, int top) {
        TextView t = new TextView(c);
        t.setText(s);
        t.setTextSize(size);
        t.setTextColor(color);
        t.setPadding(px(4), px(top), px(4), 0);
        return t;
    }

    private void head(String place, String title, int color) {
        TextView p = words(place, 12, color, 0);
        box.addView(p);
        if (!title.isEmpty()) {
            TextView t = words(title, 17, WHITE, 1);
            t.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
            box.addView(t);
        }
    }

    /** a command, or what came out of it; prose: something to read */
    private ScrollView block(String s, float size, float most, boolean prose) {
        TextView t = new TextView(c);
        t.setText(s);
        if (!prose) t.setTypeface(Typeface.MONOSPACE);
        t.setTextSize(prose ? size + 2 : size);
        t.setTextColor(WHITE);
        t.setPadding(px(14), px(11), px(14), px(11));
        ScrollView v = tall(t, most);
        v.setBackground(round(BLOCK, 16));
        box.addView(v, under());
        return v;
    }

    /** what may be long scrolls: it has at most this part of the screen */
    private ScrollView tall(View what, float most) {
        int high = (int) (wm.getCurrentWindowMetrics().getBounds().height() * most);
        ScrollView v = new ScrollView(c) {
            @Override protected void onMeasure(int w, int h) {
                super.onMeasure(w, MeasureSpec.makeMeasureSpec(high, MeasureSpec.AT_MOST));
            }
        };
        v.setScrollbarFadingEnabled(false);
        v.addView(what);
        return v;
    }

    private Field field(String text, boolean secret) {
        Field e = new Field(c);
        e.setText(text);
        e.setTextSize(15);
        e.setTextColor(WHITE);
        e.setBackground(round(BLOCK, 16));
        e.setPadding(px(14), px(12), px(14), px(12));
        e.setInputType(secret ? InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD
                : InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        if (!secret) e.setMaxLines(8);
        e.setImeOptions(android.view.inputmethod.EditorInfo.IME_FLAG_NO_EXTRACT_UI
                | android.view.inputmethod.EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);
        box.addView(e, under());
        // (a password is in nobody's screenshot)
        if (secret) at.flags |= WindowManager.LayoutParams.FLAG_SECURE;
        return e;
    }

    /** the keyboard needs a window that can have the focus */
    private void typing(boolean on) {
        if (on) {
            at.flags &= ~WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE;
            at.softInputMode = WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE;
        } else {
            at.flags |= WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE;
            at.flags &= ~WindowManager.LayoutParams.FLAG_SECURE;
            at.softInputMode = 0;
        }
    }

    /**
     * The keyboard for this field. It opens by itself only for a window that is
     * new to the focus: not for one that has it already, nor for one that lost
     * it for a moment (a wrong password: asked, running, asked again).
     */
    private void type(Field e) {
        typing(true);
        e.requestFocus();
        e.keys();
    }

    private static final class Field extends EditText {
        private final Runnable open = this::open;
        private int tries;

        Field(Context c) {
            super(c);
        }

        void keys() {
            tries = 4;
            removeCallbacks(open);
            post(open);
        }

        private void open() {
            WindowInsets i = getRootWindowInsets();
            // (without the focus: once it comes)
            if (tries-- <= 0 || !hasWindowFocus() || i != null && i.isVisible(WindowInsets.Type.ime())) return;
            getContext().getSystemService(InputMethodManager.class).showSoftInput(this, 0);
            postDelayed(open, 300);
        }

        @Override public void onWindowFocusChanged(boolean has) {
            super.onWindowFocusChanged(has);
            if (has) keys();
        }
    }

    private LinearLayout row() {
        LinearLayout r = new LinearLayout(c);
        r.setPadding(0, px(12), 0, 0);
        return r;
    }

    private LinearLayout.LayoutParams wide(int part) {
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, px(48), part);
        p.setMargins(px(3), 0, px(3), 0);
        return p;
    }

    private LinearLayout.LayoutParams under() {
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        p.topMargin = px(8);
        return p;
    }

    private TextView pill(String s, int back, int ink, Runnable go) {
        TextView t = new TextView(c);
        t.setText(s);
        t.setTextSize(15);
        t.setTextColor(ink);
        t.setGravity(Gravity.CENTER);
        t.setMinHeight(px(48));
        t.setPadding(px(14), px(8), px(14), px(8));
        t.setBackground(round(back, 24));
        t.setOnClickListener(v -> {
            if (go == null || early()) return;
            v.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
            go.run();
        });
        return t;
    }

    /** the card: touches that come through another app's window do not count */
    private static final class Box extends LinearLayout {
        Box(Context c) {
            super(c);
            float d = getResources().getDisplayMetrics().density;
            setOrientation(VERTICAL);
            int p = Math.round(14 * d);
            setPadding(p, p, p, p);
            GradientDrawable g = new GradientDrawable();
            g.setColor(Color.BLACK);
            g.setCornerRadius(30 * d);
            g.setStroke(Math.max(1, Math.round(0.8f * d)), Color.argb(0.16f, 1, 1, 1));
            setBackground(g);
        }

        @Override public boolean dispatchTouchEvent(MotionEvent e) {
            return (e.getFlags() & MotionEvent.FLAG_WINDOW_IS_OBSCURED) != 0 || super.dispatchTouchEvent(e);
        }

        @Override protected void onConfigurationChanged(Configuration n) {
            // (turned: asked again, in the new place)
            Brain.MAIN.post(() -> {
                close(asks);
                Native.answer("{\"r\":\"again\"}");
            });
        }
    }

    /** for what is dangerous: two seconds, and it says so while it fills */
    private final class Hold extends View {
        private static final long LONG = 2000, BACK = 160;
        private final Paint ink = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final String label;
        private final Runnable done;
        private boolean down;
        private float part;
        private long last;

        Hold(Context c, String label, Runnable go) {
            super(c);
            this.label = label;
            done = () -> {
                down = false;
                performHapticFeedback(HapticFeedbackConstants.CONFIRM);
                go.run();
            };
            ink.setTextAlign(Paint.Align.CENTER);
            ink.setTextSize(15 * getResources().getDisplayMetrics().scaledDensity);
        }

        @Override protected void onDraw(Canvas g) {
            // (by the clock: the phone's setting for animations is not asked)
            long t = SystemClock.uptimeMillis();
            float dt = t - last;
            last = t;
            part = Math.max(0, Math.min(1, part + (down ? dt / LONG : -dt / BACK)));
            float w = getWidth(), h = getHeight(), r = h / 2;
            ink.setColor(0xff3a1614);
            g.drawRoundRect(0, 0, w, h, r, r, ink);
            if (part > 0) {
                g.save();
                g.clipRect(0, 0, w * part, h);
                ink.setColor(RED);
                g.drawRoundRect(0, 0, w, h, r, r, ink);
                g.restore();
            }
            ink.setColor(WHITE);
            g.drawText(label, w / 2, h / 2 - (ink.ascent() + ink.descent()) / 2, ink);
            if (down ? part < 1 : part > 0) postInvalidateOnAnimation();
        }

        @Override public boolean onTouchEvent(MotionEvent e) {
            int a = e.getActionMasked();
            boolean off = e.getX() < 0 || e.getY() < 0 || e.getX() > getWidth() || e.getY() > getHeight();
            // (as long as the finger is there, not as long as this app knows of it)
            if (a == MotionEvent.ACTION_DOWN) {
                if (early()) return false;
                performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
                long late = Math.max(0, SystemClock.uptimeMillis() - e.getEventTime());
                postDelayed(done, Math.max(0, LONG - late));
                part = Math.min(1, (float) late / LONG);
                hold(true);
            } else if (down && (a == MotionEvent.ACTION_UP || a == MotionEvent.ACTION_CANCEL || off)) {
                removeCallbacks(done);
                if (a == MotionEvent.ACTION_UP && !off && e.getEventTime() - e.getDownTime() >= LONG) done.run();
                else hold(false);
            }
            return true;
        }

        private void hold(boolean on) {
            down = on;
            last = SystemClock.uptimeMillis();
            invalidate();
        }
    }

    /** for tests: what can be touched, and where its middle is in the window */
    static String state() {
        if (me == null) return "no card";
        StringBuilder s = new StringBuilder(asks ? "card: asks" : "card: runs");
        find(me.box, s);
        return s.toString();
    }

    private static void find(View v, StringBuilder s) {
        if (v instanceof TextView && (v.hasOnClickListeners() || v instanceof EditText) || v instanceof Hold) {
            int[] p = new int[2];
            v.getLocationInWindow(p);
            String l = v instanceof Hold ? ((Hold) v).label : v instanceof EditText ? "field" : ((TextView) v).getText().toString().split("\n")[0];
            s.append(" [").append(l).append("] ").append(p[0] + v.getWidth() / 2).append(' ').append(p[1] + v.getHeight() / 2);
        } else if (v instanceof android.view.ViewGroup) {
            for (int i = 0; i < ((android.view.ViewGroup) v).getChildCount(); i++) find(((android.view.ViewGroup) v).getChildAt(i), s);
        }
    }
}
