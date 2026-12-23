package org.cheip.deskbot;

import android.content.Context;
import android.content.res.Configuration;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.graphics.Region;
import android.os.Bundle;
import android.service.voice.VoiceInteractionSession;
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
 * The island's window: the assistant's own window, above the status bar. It
 * never draws and has no buffer; the Rust side hangs its layers under it.
 * Touches outside of the island go to whatever is under it.
 */
final class Island extends VoiceInteractionSession implements SurfaceHolder.Callback2 {
    private static Island me;
    private static final Rect touch = new Rect();
    private View pad;
    private SurfaceControl root;
    private int width;
    /** what happened, for `dumpsys activity service` */
    private static String note = "";
    private final Runnable late = () -> {
        if (root == null) {
            note += " late";
            attach();
        }
    };

    Island(Context c) {
        super(c, Brain.MAIN);
    }

    @Override public void onCreate() {
        super.onCreate();
        me = this;
        Window w = getWindow().getWindow();
        w.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
        w.addFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                | WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL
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
        take(w);
        setKeepAwake(false);
    }

    /**
     * The window without a buffer: its surface is ours. That can only be asked
     * for before the window is added, and getWindow() has already added it
     * (hidden), so it goes and comes back. Nothing may be changed in between:
     * a change is sent to a window that is not there.
     */
    private void take(Window w) {
        WindowManager wm = c().getSystemService(WindowManager.class);
        View decor = w.getDecorView();
        try {
            if (decor.getParent() != null) wm.removeViewImmediate(decor);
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
        pad = new View(c()) {
            @Override public boolean onTouchEvent(MotionEvent e) {
                int a = e.getActionMasked();
                if (a == MotionEvent.ACTION_DOWN || a == MotionEvent.ACTION_MOVE
                        || a == MotionEvent.ACTION_UP || a == MotionEvent.ACTION_CANCEL) {
                    Native.touch(a == MotionEvent.ACTION_DOWN ? 0 : a == MotionEvent.ACTION_MOVE ? 1
                            : a == MotionEvent.ACTION_UP ? 2 : 3, e.getRawX(), e.getRawY());
                }
                return true;
            }
        };
        return pad;
    }

    // ---- the window's surface is only a hook for the layers ----

    @Override public void surfaceCreated(SurfaceHolder h) {
        note += " created";
        attach();
    }

    @Override public void surfaceChanged(SurfaceHolder h, int format, int w, int height) {
        if (w != width) attach();
    }

    @Override public void surfaceDestroyed(SurfaceHolder h) {
        note += " destroyed";
        Native.detach();
        root = null;
        width = 0;
    }

    @Override public void surfaceRedrawNeeded(SurfaceHolder h) {}

    private void attach() {
        AttachedSurfaceControl a = pad == null ? null : pad.getRootSurfaceControl();
        Display d = pad == null ? null : pad.getDisplay();
        if (a == null || d == null) {
            note += " no-root";
            Log.w("DeskBot", "no root surface yet");
            return;
        }
        int panel = 0;
        for (Display.Mode m : d.getSupportedModes()) panel = Math.max(panel, m.getPhysicalWidth());
        width = c().getResources().getDisplayMetrics().widthPixels;
        SurfaceControl sc = new SurfaceControl.Builder().setName("DeskBot").build();
        SurfaceControl.Transaction t = a.buildReparentTransaction(sc);
        if (t == null) {
            note += " no-surface";
            Log.w("DeskBot", "the window has no surface");
            return;
        }
        root = sc;
        t.setVisibility(root, true).setLayer(root, 1).apply();
        note += " attached";
        synchronized (touch) {
            a.setTouchableRegion(new Region(touch));
        }
        Native.attach(root, width, panel);
    }

    @Override public void onConfigurationChanged(Configuration n) {
        super.onConfigurationChanged(n);
        if (pad != null && pad.isAttachedToWindow()) pad.requestLayout();
    }

    // ---- touches ----

    @Override public void onComputeInsets(Insets out) {
        out.contentInsets.setEmpty();
        out.touchableInsets = Insets.TOUCHABLE_INSETS_REGION;
        synchronized (touch) {
            out.touchableRegion.set(touch);
        }
    }

    /** from the face's thread, pixels */
    static void region(int l, int t, int r, int b) {
        synchronized (touch) {
            if (touch.left == l && touch.top == t && touch.right == r && touch.bottom == b) return;
            touch.set(l, t, r, b);
        }
        Brain.MAIN.post(() -> {
            AttachedSurfaceControl a = me == null || me.pad == null ? null : me.pad.getRootSurfaceControl();
            if (a == null) return;
            synchronized (touch) {
                a.setTouchableRegion(new Region(touch));
            }
        });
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
        if (me == this) me = null;
        Native.detach();
        super.onDestroy();
        Brain.again();
    }

    static String state() {
        Island i = me;
        if (i == null) return "no island";
        synchronized (touch) {
            return "island: width " + i.width + ", touch " + touch.toShortString() + "," + note;
        }
    }
}
