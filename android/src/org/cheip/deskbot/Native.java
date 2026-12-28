package org.cheip.deskbot;

import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.PixelFormat;
import android.graphics.PorterDuff;
import android.hardware.HardwareBuffer;
import android.media.Image;
import android.media.ImageReader;
import android.text.StaticLayout;
import android.text.TextPaint;
import android.view.Surface;
import android.view.SurfaceControl;

/** The Rust side (android/native). The methods with a body are called by it. */
final class Native {
    static {
        System.loadLibrary("deskbot");
    }

    private static volatile boolean begun;

    private Native() {}

    /** once, before anything else: where its settings are */
    static synchronized void begin(String dir) {
        if (!begun) start(dir);
        begun = true;
    }

    static boolean begun() {
        return begun;
    }

    private static native void start(String dir);
    /** the screen: its size, that of the bars, pixels per dp */
    static native void attach(SurfaceControl root, int w, int h, int top, int bottom, float density);
    static native void detach();
    /** a line of the face protocol */
    static native void line(String s);
    static native void touch(int what, float x, float y);
    /** the pad shows the black of the resting head now */
    static native void inked();
    static native void screen(boolean on);
    /** what was touched on a card (act.rs) */
    static native void answer(String json);
    /** something happened: "start", "clock", "charging", "notice {..}" (auto.rs) */
    static native void event(String s);
    static native String test(String s);
    /** a picture of the screen into a smaller one; false: this one cannot be read here */
    static native boolean shrink(HardwareBuffer from, android.graphics.Bitmap to);

    static SurfaceControl layer(SurfaceControl parent, int w, int h) {
        // (a layer made here starts hidden otherwise, unlike one made in C)
        SurfaceControl.Builder b = new SurfaceControl.Builder().setName(w > 0 ? "DeskBot live" : "DeskBot stage")
                .setParent(parent).setHidden(false);
        if (w > 0) b.setBufferSize(w, h).setFormat(PixelFormat.RGBA_8888);
        return b.build();
    }

    static Surface canvas(SurfaceControl layer) {
        return new Surface(layer);
    }

    static ImageReader reader(int w, int h) {
        return ImageReader.newInstance(w, h, PixelFormat.RGBA_8888, 1,
                HardwareBuffer.USAGE_GPU_COLOR_OUTPUT | HardwareBuffer.USAGE_GPU_SAMPLED_IMAGE
                        | HardwareBuffer.USAGE_COMPOSER_OVERLAY);
    }

    /** the picture drawn on the reader; the memory stays after both are closed */
    static HardwareBuffer take(ImageReader r) throws java.io.IOException {
        try (r; Image i = r.acquireNextImage()) {
            if (i == null) return null;
            i.getFence().awaitForever();
            return i.getHardwareBuffer();
        }
    }

    /** how many of the first lines go on the picture; got: its width, height, characters */
    static HardwareBuffer words(String s, int room, float size, int lines, int[] got) throws java.io.IOException {
        TextPaint p = new TextPaint(Paint.ANTI_ALIAS_FLAG);
        p.setColor(Color.WHITE);
        p.setTextSize(size);
        StaticLayout l = StaticLayout.Builder.obtain(s, 0, s.length(), p, room)
                .setIncludePad(false).setLineSpacing(0, 1.06f).build();
        int n = Math.min(l.getLineCount(), lines);
        if (n < 1) return null;
        float w = 1;
        for (int i = 0; i < n; i++) w = Math.max(w, l.getLineMax(i));
        got[0] = Math.min((int) Math.ceil(w), room);
        got[1] = l.getLineBottom(n - 1);
        got[2] = l.getLineEnd(n - 1);
        ImageReader r = ImageReader.newInstance(got[0], got[1], PixelFormat.RGBA_8888, 1,
                HardwareBuffer.USAGE_CPU_WRITE_OFTEN | HardwareBuffer.USAGE_GPU_SAMPLED_IMAGE
                        | HardwareBuffer.USAGE_COMPOSER_OVERLAY);
        Surface to = r.getSurface();
        Canvas c = to.lockCanvas(null);
        c.drawColor(0, PorterDuff.Mode.CLEAR);
        l.draw(c);
        to.unlockCanvasAndPost(c);
        return take(r);
    }

    static void buzz() {
        Island.buzz();
    }

    /** it listens or talks: others are quiet, the screen stays on */
    static void focus(boolean on) {
        Brain.focus(on);
    }

    /** an app has the whole screen */
    static boolean full() {
        return Island.full();
    }

    /** the screen is on and unlocked */
    static boolean seen() {
        return Brain.lit();
    }

    /** a question, or what a command does */
    static void card(String line) {
        Card.line(line);
    }

    /** something on this phone: {"a": ..}; {"ok": .., "r": ..} */
    static String act(String what) {
        return Hands.act(what);
    }

    /** how loud, 0..100; to: set it first (-1: do not) */
    static int volume(int to) {
        return Brain.volume(to);
    }

    /** where an answer sounds, and how loud it is there: another echo each time */
    static int way() {
        return Brain.way();
    }

    /** the number of the microphone that is wanted; 0: the phone chooses. "": it is closed */
    static int mic(String want) {
        android.content.Context c = Brain.service();
        if (c == null) return 0;
        if (!want.isEmpty()) return Mics.pick(c, want);
        Mics.done(c);
        return 0;
    }

    /** percent, less than nothing while it is charged */
    static int battery() {
        return Brain.battery();
    }

    static void pad(int l, int t, int r, int b, float bl, float bt, float br, float bb, float round) {
        Island.pad(l, t, r, b, bl, bt, br, bb, round);
    }
}
