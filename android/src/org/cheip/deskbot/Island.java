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

    Island(Context c) {
        super(c, Brain.MAIN);
    }

    @Override public void onCreate() {
        super.onCreate();
        me = this;
        Window w = getWindow().getWindow();
        w.takeSurface(this);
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
        setKeepAwake(false);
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
                            : a == MotionEvent.ACTION_UP ? 2 : 3, e.getX(), e.getY());
                }
                return true;
            }
        };
        return pad;
    }

    // ---- the window's surface is only a hook for the layers ----

    @Override public void surfaceCreated(SurfaceHolder h) {
        attach();
    }

    @Override public void surfaceChanged(SurfaceHolder h, int format, int w, int height) {
        if (w != width) attach();
    }

    @Override public void surfaceDestroyed(SurfaceHolder h) {
        Native.detach();
        width = 0;
    }

    @Override public void surfaceRedrawNeeded(SurfaceHolder h) {}

    private void attach() {
        AttachedSurfaceControl a = pad.getRootSurfaceControl();
        Display d = c().getDisplay();
        if (a == null || d == null) {
            Log.w("DeskBot", "no root surface yet");
            return;
        }
        int panel = 0;
        for (Display.Mode m : d.getSupportedModes()) panel = Math.max(panel, m.getPhysicalWidth());
        width = c().getResources().getDisplayMetrics().widthPixels;
        root = new SurfaceControl.Builder().setName("DeskBot").build();
        SurfaceControl.Transaction t = a.buildReparentTransaction(root);
        if (t == null) {
            Log.w("DeskBot", "the window has no surface");
            return;
        }
        t.setVisibility(root, true).setLayer(root, 1).apply();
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
            if (me != null && me.pad != null) me.pad.requestLayout();
        });
    }

    // ---- it stays ----

    @Override public void onShow(Bundle args, int flags) {
        super.onShow(args, flags);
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
            return "island: width " + i.width + ", touch " + touch.toShortString();
        }
    }
}
