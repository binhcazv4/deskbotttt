package org.cheip.deskbot;

import android.graphics.PixelFormat;
import android.hardware.HardwareBuffer;
import android.media.Image;
import android.media.ImageReader;
import android.view.Surface;
import android.view.SurfaceControl;

/** The Rust side (android/native). The methods with a body are called by it. */
final class Native {
    static {
        System.loadLibrary("deskbot");
        start();
    }

    private Native() {}

    private static native void start();
    static native void attach(SurfaceControl root, int width, int panelWidth);
    static native void detach();
    /** a line of the face protocol */
    static native void line(String s);
    static native void touch(int what, float x, float y);
    /** the pad shows the black of the resting island now */
    static native void inked();
    static native void screen(boolean on);
    static native String test(String s);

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

    static void pad(int l, int t, int r, int b, float bl, float bt, float br, float bb, float round) {
        Island.pad(l, t, r, b, bl, bt, br, bb, round);
    }
}
