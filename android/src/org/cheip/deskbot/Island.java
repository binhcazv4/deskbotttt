package org.cheip.deskbot;

import android.app.Dialog;
import android.content.Context;
import android.content.res.Configuration;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.RectF;
import android.graphics.Region;
import android.hardware.display.DisplayManager;
import android.provider.Settings;
import android.util.DisplayMetrics;
import android.util.Log;
import android.view.AttachedSurfaceControl;
import android.view.Display;
import android.view.Gravity;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.SurfaceControl;
import android.view.SurfaceHolder;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowManager;
import java.util.List;

/**
 * DeskBot's two windows over the other apps.
 *
 * The large one never draws and has no buffer; the Rust side hangs its layers
 * under it. It takes no touches: the system gives none to a window without a
 * picture, and its touchable region is empty. (It must not have the flag "not
 * touchable": the system makes such a window of another app see-through.)
 *
 * The small one under it, the pad, is as large as what may be touched now. At
 * rest it is the black of the head too, so that costs no layer of its own.
 *
 * They must be ordinary floating windows: ColorOS freezes an assistant's
 * process a few seconds after its last touch, but not one with such a window.
 */
final class Island implements SurfaceHolder.Callback2 {
    private static Island me;
    /** what happened, for `dumpsys activity service` */
    private static String note = "";

    private final Context c;
    private final WindowManager wm;
    private final Dialog hook;
    private final View inside;
    private final Pad pad;
    private final WindowManager.LayoutParams at;
    private SurfaceControl root;
    /** the screen as Rust knows it */
    private String known = "";

    /** what the face wants, pixels on the screen: the pad, and the black on it (no corner: none) */
    private static final Rect want = new Rect();
    private static final RectF black = new RectF();
    private static float corner;

    private final Runnable lay = this::lay;
    private final Runnable look = this::look;

    static boolean open(Context service) {
        if (me != null) return true;
        if (!Settings.canDrawOverlays(service)) {
            note += " not-allowed";
            return false;
        }
        try {
            me = new Island(service);
            me.show();
        } catch (RuntimeException e) {
            note += " " + e;
            Log.w("DeskBot", "no window", e);
            close();
        }
        return me != null;
    }

    static void close() {
        Island i = me;
        if (i == null) return;
        note += " closed";
        i.drop();
        me = null;
        Brain.MAIN.removeCallbacks(i.lay);
        Brain.MAIN.removeCallbacks(i.look);
        try {
            i.hook.dismiss();
            if (i.pad.getParent() != null) i.wm.removeViewImmediate(i.pad);
        } catch (RuntimeException e) {
            Log.w("DeskBot", "closing", e);
        }
    }

    private Island(Context service) {
        Display d = service.getSystemService(DisplayManager.class).getDisplay(Display.DEFAULT_DISPLAY);
        c = service.createWindowContext(d, WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY, null);
        wm = c.getSystemService(WindowManager.class);

        at = new WindowManager.LayoutParams(1, 1, WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                        | WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL
                        | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN
                        | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
                PixelFormat.TRANSLUCENT);
        at.setTitle("DeskBot pad");
        plain(at);
        at.setCanPlayMoveAnimation(false);
        pad = new Pad(c);
        pad.setVisibility(View.GONE);

        hook = new Dialog(c, R.style.Hook);
        hook.setCancelable(false);
        Window w = hook.getWindow();
        w.setType(WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY);
        w.takeSurface(this);
        w.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
        w.addFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                | WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL
                | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN
                | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS);
        w.setBackgroundDrawable(null);
        w.setFormat(PixelFormat.TRANSLUCENT);
        w.setWindowAnimations(0);
        // (room for a shadow would move all that hangs under it)
        w.setElevation(0);
        WindowManager.LayoutParams p = w.getAttributes();
        p.setTitle("DeskBot");
        p.width = WindowManager.LayoutParams.MATCH_PARENT;
        p.height = WindowManager.LayoutParams.MATCH_PARENT;
        plain(p);
        w.setAttributes(p);
        inside = new View(c) {
            @Override protected void onAttachedToWindow() {
                super.onAttachedToWindow();
                AttachedSurfaceControl a = getRootSurfaceControl();
                if (a != null) a.setTouchableRegion(new Region());
            }

            @Override protected void onConfigurationChanged(Configuration n) {
                Brain.MAIN.post(look);
            }
        };
        hook.setContentView(inside);
    }

    /** the whole screen is its place, bars and camera too */
    private static void plain(WindowManager.LayoutParams p) {
        p.gravity = Gravity.TOP | Gravity.START;
        p.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        p.setFitInsetsTypes(0);
    }

    private void show() {
        wm.addView(pad, at);
        // (after it, so above it)
        hook.show();
        note += " open";
    }

    // ---- the large window's surface is only a hook for the layers ----

    @Override public void surfaceCreated(SurfaceHolder h) {
        note += " created";
        known = "";
        look();
    }

    @Override public void surfaceChanged(SurfaceHolder h, int format, int w, int height) {
        look();
    }

    @Override public void surfaceDestroyed(SurfaceHolder h) {
        note += " destroyed";
        drop();
    }

    @Override public void surfaceRedrawNeeded(SurfaceHolder h) {}

    private void drop() {
        root = null;
        known = "";
        Native.detach();
    }

    /** has an app hidden the bars, as games do? (read by the face's thread: fields only) */
    static boolean full() {
        Island i = me;
        WindowInsets w = i == null ? null : i.inside.getRootWindowInsets();
        return w != null && !w.isVisible(WindowInsets.Type.statusBars());
    }

    /** the screen as it is now: turned, another size, other bars? */
    private void look() {
        Display d = inside.getDisplay();
        AttachedSurfaceControl a = inside.getRootSurfaceControl();
        if (me != this || d == null || a == null) return;
        DisplayMetrics m = new DisplayMetrics();
        d.getRealMetrics(m);
        if (m.widthPixels > m.heightPixels) {
            // on its side there is a film or a game: away
            if (root != null) {
                note += " wide";
                drop();
            }
            return;
        }
        Insets bars = wm.getMaximumWindowMetrics().getWindowInsets().getInsetsIgnoringVisibility(
                WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
        String now = m.widthPixels + "x" + m.heightPixels + " " + m.density + " " + bars.top + " " + bars.bottom;
        if (now.equals(known)) return;
        SurfaceControl sc = new SurfaceControl.Builder().setName("DeskBot root").setHidden(false).build();
        SurfaceControl.Transaction t = a.buildReparentTransaction(sc);
        if (t == null) {
            // not there yet: surfaceCreated comes
            note += " no-surface";
            return;
        }
        known = now;
        root = sc;
        t.setVisibility(root, true).setLayer(root, 1).apply();
        note += " attached";
        Native.attach(root, m.widthPixels, m.heightPixels, bars.top, bars.bottom, m.density);
        // a question that came while it was away
        Native.answer("{\"r\":\"again\"}");
    }

    // ---- the pad ----

    /** from the face's thread */
    static void pad(int l, int t, int r, int b, float bl, float bt, float br, float bb, float round) {
        Brain.MAIN.post(() -> {
            want.set(l, t, r, b);
            black.set(bl, bt, br, bb);
            corner = round;
            if (me != null) me.lay();
        });
    }

    /** the screen does not go dark in the middle of a talk */
    static void stay(boolean on) {
        if (me != null) me.pad.setKeepScreenOn(on);
    }

    static void buzz() {
        Brain.MAIN.post(() -> {
            Context b = Brain.service();
            if (me != null && Brain.lit()) me.pad.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS);
            // (in the dark a window does not shake)
            else if (b != null) b.getSystemService(android.os.Vibrator.class).vibrate(
                    android.os.VibrationEffect.createPredefined(android.os.VibrationEffect.EFFECT_CLICK),
                    android.os.VibrationAttributes.createForUsage(android.os.VibrationAttributes.USAGE_COMMUNICATION_REQUEST));
        });
    }

    /**
     * It moves only while it is empty and is filled a moment later: the black
     * would be seen stretched otherwise, or for a frame in the old place. (The
     * live head is above it all that time.)
     */
    private void lay() {
        Brain.MAIN.removeCallbacks(lay);
        if (want.isEmpty()) {
            pad.fill(null, 0);
            pad.setVisibility(View.GONE);
            return;
        }
        boolean fill = corner > 0;
        boolean moved = at.x != want.left || at.y != want.top || at.width != want.width() || at.height != want.height();
        boolean hidden = pad.getVisibility() != View.VISIBLE;
        if (moved && pad.body != null) {
            pad.fill(null, 0);
            Brain.MAIN.postDelayed(lay, 34);
            return;
        }
        if (moved) {
            at.x = want.left;
            at.y = want.top;
            at.width = want.width();
            at.height = want.height();
            wm.updateViewLayout(pad, at);
        }
        if (hidden) pad.setVisibility(View.VISIBLE);
        if (!fill) {
            pad.fill(null, 0);
        } else if (moved || hidden) {
            Brain.MAIN.postDelayed(lay, 50);
        } else {
            RectF r = new RectF(black);
            r.offset(-at.x, -at.y);
            pad.fill(r, corner);
        }
    }

    private static final class Pad extends View {
        private final Paint ink = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Paint rim = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final float line;
        RectF body;
        float round;

        Pad(Context c) {
            super(c);
            ink.setColor(Color.BLACK);
            // (as island.rs has it)
            line = 0.8f * getResources().getDisplayMetrics().density;
            rim.setStyle(Paint.Style.STROKE);
            rim.setStrokeWidth(line);
            rim.setColor(Color.argb(0.16f, 1, 1, 1));
        }

        void fill(RectF r, float corner) {
            if (r == null ? body != null : !r.equals(body)) {
                body = r;
                round = corner;
                invalidate();
            } else if (r != null) {
                Native.inked();
            }
        }

        @Override protected void onLayout(boolean changed, int l, int t, int r, int b) {
            // at the edge a swipe is for the head, not "back"
            if (changed) setSystemGestureExclusionRects(List.of(new Rect(0, 0, r - l, b - t)));
        }

        @Override protected void onDraw(Canvas c) {
            if (body == null) return;
            c.drawRoundRect(body, round, round, ink);
            float k = line / 2;
            c.drawRoundRect(body.left + k, body.top + k, body.right - k, body.bottom - k, round - k, round - k, rim);
            post(Native::inked);
        }

        @Override public boolean onTouchEvent(MotionEvent e) {
            int a = e.getActionMasked();
            if (a == MotionEvent.ACTION_DOWN) {
                performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
                requestUnbufferedDispatch(e);
                Native.touch(0, e.getRawX(), e.getRawY());
            } else if (a == MotionEvent.ACTION_MOVE) {
                Native.touch(1, e.getRawX(), e.getRawY());
            } else if (a == MotionEvent.ACTION_UP) {
                Native.touch(2, e.getRawX(), e.getRawY());
            } else if (a == MotionEvent.ACTION_CANCEL) {
                Native.touch(3, e.getRawX(), e.getRawY());
            }
            return true;
        }
    }

    static String state() {
        Island i = me;
        if (i == null) return "no island," + note;
        return "island: " + i.known + ", pad " + want.toShortString() + (i.pad.isShown() ? " shown" : " hidden")
                + (i.pad.body != null ? " black," : " clear,") + note;
    }
}
