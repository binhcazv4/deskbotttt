package org.cheip.deskbot;

import android.content.Context;
import android.content.res.Configuration;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.RectF;
import android.os.Bundle;
import android.service.voice.VoiceInteractionSession;
import android.util.DisplayMetrics;
import android.util.Log;
import android.view.AttachedSurfaceControl;
import android.view.Display;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.SurfaceControl;
import android.view.SurfaceHolder;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;

/**
 * The island's two windows, both the assistant's own and above the status bar:
 *
 * The large one never draws and has no buffer; the Rust side hangs its layers
 * under it. It cannot be touched: the system gives no touches to a window
 * without a picture.
 *
 * The small one under it, the pad, is as large as what may be touched now. At
 * rest it is the black of the island too, so it costs no layer of its own.
 */
final class Island extends VoiceInteractionSession implements SurfaceHolder.Callback2 {
    private static Island me;
    /** what happened, for `dumpsys activity service` */
    private static String note = "";

    private WindowManager wm;
    private View hook;
    private Pad pad;
    private WindowManager.LayoutParams at;
    private SurfaceControl root;
    private int width;

    /** what the face wants, pixels on the screen: the pad, and the black on it (no corner: none) */
    private static final Rect want = new Rect();
    private static final RectF black = new RectF();
    private static float corner;

    private final Runnable late = () -> {
        if (root == null) {
            note += " late";
            attach();
        }
    };
    private final Runnable lay = this::lay;

    Island(Context c) {
        super(c, Brain.MAIN);
    }

    @Override public void onCreate() {
        super.onCreate();
        Window w = getWindow().getWindow();
        if (w.getDecorView().getParent() == null) {
            // the system has already given this session up, another one follows
            note += " stale";
            return;
        }
        me = this;
        wm = c().getSystemService(WindowManager.class);
        w.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
        w.addFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                | WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE
                | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN
                | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS);
        w.setBackgroundDrawable(null);
        w.setFormat(PixelFormat.TRANSLUCENT);
        w.setWindowAnimations(0);
        WindowManager.LayoutParams p = w.getAttributes();
        p.setTitle("DeskBot");
        p.gravity = Gravity.TOP | Gravity.START;
        p.width = WindowManager.LayoutParams.MATCH_PARENT;
        // only the room it may ever need: without a buffer its size costs nothing
        p.height = Math.round(560 * c().getResources().getDisplayMetrics().density);
        p.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        p.setFitInsetsTypes(0);
        w.setAttributes(p);

        at = new WindowManager.LayoutParams(1, 1, p.type,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                        | WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL
                        | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN
                        | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
                PixelFormat.TRANSLUCENT);
        at.token = p.token;
        at.setTitle("DeskBot pad");
        at.gravity = Gravity.TOP | Gravity.START;
        at.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        at.setFitInsetsTypes(0);
        at.setCanPlayMoveAnimation(false);
        pad = new Pad(c());
        pad.setVisibility(View.GONE);
        wm.addView(pad, at);
        // (added after it, so above it)
        take(w);
        setKeepAwake(false);
    }

    /**
     * The large window without a buffer: its surface is ours. That can only be
     * asked for before the window is added, and getWindow() has already added
     * it (hidden), so it goes and comes back. Nothing may be changed in
     * between: a change is sent to a window that is not there.
     */
    private void take(Window w) {
        View decor = w.getDecorView();
        try {
            wm.removeViewImmediate(decor);
            w.takeSurface(this);
            wm.addView(decor, w.getAttributes());
            note += " taken";
        } catch (RuntimeException e) {
            // it works with a buffer too, that only costs some memory
            note += " not taken: " + e;
            Log.w("DeskBot", "surface not taken", e);
            w.takeSurface(null);
            if (decor.getParent() == null) wm.addView(decor, w.getAttributes());
        }
    }

    private Context c() {
        return getContext();
    }

    @Override public View onCreateContentView() {
        return hook = new View(c());
    }

    // ---- the large window's surface is only a hook for the layers ----

    @Override public void surfaceCreated(SurfaceHolder h) {
        note += " created";
        attach();
    }

    @Override public void surfaceChanged(SurfaceHolder h, int format, int w, int height) {
        if (w != width) attach();
    }

    @Override public void surfaceDestroyed(SurfaceHolder h) {
        note += " destroyed";
        drop();
        width = 0;
    }

    @Override public void surfaceRedrawNeeded(SurfaceHolder h) {}

    private void drop() {
        root = null;
        // (a session that is replaced goes after the new one came)
        if (me == this) Native.detach();
    }

    private void attach() {
        AttachedSurfaceControl a = hook == null ? null : hook.getRootSurfaceControl();
        Display d = hook == null ? null : hook.getDisplay();
        if (a == null || d == null || me != this) {
            note += " no-root";
            return;
        }
        // (as it is turned now; a service's own context is told of a turn later)
        DisplayMetrics screen = new DisplayMetrics();
        d.getRealMetrics(screen);
        width = screen.widthPixels;
        if (screen.widthPixels > screen.heightPixels) {
            // on its side the hole is elsewhere, and there is a film or a game
            note += " wide";
            drop();
            return;
        }
        int panel = 0;
        for (Display.Mode m : d.getSupportedModes()) panel = Math.max(panel, m.getPhysicalWidth());
        SurfaceControl sc = new SurfaceControl.Builder().setName("DeskBot root").setHidden(false).build();
        SurfaceControl.Transaction t = a.buildReparentTransaction(sc);
        if (t == null) {
            note += " no-surface";
            Log.w("DeskBot", "the window has no surface");
            return;
        }
        root = sc;
        t.setVisibility(root, true).setLayer(root, 1).apply();
        note += " attached";
        Native.attach(root, width, panel);
    }

    @Override public void onConfigurationChanged(Configuration n) {
        super.onConfigurationChanged(n);
        if (hook != null) hook.requestLayout();
    }

    @Override public void onComputeInsets(Insets out) {
        out.contentInsets.setEmpty();
        out.touchableInsets = Insets.TOUCHABLE_INSETS_FRAME;
    }

    // ---- the pad ----

    /** from the face's thread */
    static void pad(int l, int t, int r, int b, float bl, float bt, float br, float bb, float round) {
        Brain.MAIN.post(() -> {
            want.set(l, t, r, b);
            black.set(bl, bt, br, bb);
            corner = round;
            if (me != null && me.pad != null) me.lay();
        });
    }

    /**
     * It moves only while it is empty and is filled a moment later: the black
     * would be seen stretched otherwise, or for a frame in the old place. (The
     * live island is above it all that time.)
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
        RectF body;
        float round;

        Pad(Context c) {
            super(c);
            ink.setColor(Color.BLACK);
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

        @Override protected void onDraw(Canvas c) {
            if (body == null) return;
            c.drawRoundRect(body, round, round, ink);
            post(Native::inked);
        }

        @Override public boolean onTouchEvent(MotionEvent e) {
            int a = e.getActionMasked();
            if (a == MotionEvent.ACTION_DOWN || a == MotionEvent.ACTION_MOVE
                    || a == MotionEvent.ACTION_UP || a == MotionEvent.ACTION_CANCEL) {
                Native.touch(a == MotionEvent.ACTION_DOWN ? 0 : a == MotionEvent.ACTION_MOVE ? 1
                        : a == MotionEvent.ACTION_UP ? 2 : 3, e.getRawX(), e.getRawY());
            }
            return true;
        }
    }

    // ---- it stays ----

    @Override public void onShow(Bundle args, int flags) {
        super.onShow(args, flags);
        note += " show";
        Brain.MAIN.postDelayed(late, 700);
    }

    @Override public void onHide() {
        super.onHide();
        Brain.again();
    }

    @Override public void onBackPressed() {}

    @Override public void onCloseSystemDialogs() {}

    @Override public void onLockscreenShown() {}

    @Override public void onDestroy() {
        Brain.MAIN.removeCallbacks(late);
        Brain.MAIN.removeCallbacks(lay);
        drop();
        if (pad != null) {
            wm.removeViewImmediate(pad);
            pad = null;
        }
        if (me == this) {
            me = null;
            Brain.again();
        }
        super.onDestroy();
    }

    static String state() {
        Island i = me;
        if (i == null) return "no island," + note;
        return "island: width " + i.width + ", pad " + want.toShortString()
                + (i.pad != null && i.pad.isShown() ? " shown" : " hidden")
                + (i.pad != null && i.pad.body != null ? " black," : " clear,") + note;
    }
}
