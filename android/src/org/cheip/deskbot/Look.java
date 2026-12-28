package org.cheip.deskbot;

import android.Manifest;
import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.Matrix;
import android.graphics.Outline;
import android.graphics.SurfaceTexture;
import android.graphics.drawable.GradientDrawable;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CameraMetadata;
import android.hardware.camera2.CaptureRequest;
import android.hardware.camera2.CaptureResult;
import android.hardware.camera2.TotalCaptureResult;
import android.hardware.camera2.params.OutputConfiguration;
import android.hardware.camera2.params.SessionConfiguration;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.ResultReceiver;
import android.os.SystemClock;
import android.util.Base64;
import android.util.Log;
import android.util.Size;
import android.view.Gravity;
import android.view.HapticFeedbackConstants;
import android.view.OrientationEventListener;
import android.view.Surface;
import android.view.TextureView;
import android.view.View;
import android.view.ViewOutlineProvider;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.io.ByteArrayOutputStream;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import org.json.JSONObject;

/**
 * What is in front of the phone, for DeskBot (eye.rs): a small finder at the
 * bottom of the screen. It takes the picture by itself once it is sharp and
 * nothing moves; a touch takes it at once, one beside it or "back" not at all.
 * Nothing is kept: the picture goes to who asked, and the camera is closed.
 */
public final class Look extends Activity implements TextureView.SurfaceTextureListener {
    /** time to aim; so long nothing moves; whatever moves, it is taken then */
    private static final long LEAST = 1300, STILL = 450, MOST = 6000;
    /** the longer side of the picture, and what fits through to the other process */
    private static final int LONG = 1280, ROOM = 400_000;

    /** waits for the picture: not on the main thread */
    static JSONObject shoot(Context c, JSONObject j) throws Exception {
        CountDownLatch done = new CountDownLatch(1);
        Bundle got = new Bundle();
        ResultReceiver to = new ResultReceiver(null) {
            @Override protected void onReceiveResult(int code, Bundle b) {
                if (done.getCount() > 0 && b != null) got.putAll(b);
                done.countDown();
            }
        };
        Hands.start(c, new Intent(c, Look.class).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP).putExtra("to", to)
                .putExtra("front", j.optString("side").equals("front")).putExtra("q", j.optString("q")));
        if (!done.await(45, TimeUnit.SECONDS)) throw new IllegalStateException("không mở được camera");
        byte[] b = got.getByteArray("jpeg");
        if (b == null) throw new IllegalStateException(got.getString("why", "không chụp được"));
        return new JSONObject().put("jpeg", Base64.encodeToString(b, Base64.NO_WRAP));
    }

    private final Handler main = new Handler(Looper.getMainLooper());
    private ResultReceiver to;
    private TextureView view;
    private boolean front, asking, over, here;
    private CameraDevice camera;
    private CaptureRequest.Builder request;
    private CameraCaptureSession session;
    private OrientationEventListener turned;
    /** how the phone is held: degrees */
    private int held;
    private long begun, moved;
    private volatile boolean sharp, dark;
    private boolean lit;
    /** what it saw a moment ago, very small */
    private int[] was;

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        to = getIntent().getParcelableExtra("to", ResultReceiver.class);
        front = getIntent().getBooleanExtra("front", false);
        // (a second one instead of the first, or something else that starts it: nothing to do)
        if (to == null || b != null) {
            finish();
            return;
        }
        build();
        turned = new OrientationEventListener(this) {
            @Override public void onOrientationChanged(int d) {
                if (d >= 0) held = (d + 45) / 90 * 90 % 360;
            }
        };
        if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            asking = true;
            requestPermissions(new String[] {Manifest.permission.CAMERA}, 1);
        }
    }

    /** told to look once more while it still looks: only the last one counts */
    @Override protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        ResultReceiver next = i.getParcelableExtra("to", ResultReceiver.class);
        if (next == null || over || to == null) return;
        Bundle b = new Bundle();
        b.putString("why", "đã mở lại camera");
        to.send(0, b);
        to = next;
        front = i.getBooleanExtra("front", false);
        shut();
        begin();
    }

    private void build() {
        float d = getResources().getDisplayMetrics().density;
        FrameLayout all = new FrameLayout(this);
        all.setOnClickListener(v -> away("người dùng không chụp"));
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        int p = Math.round(12 * d);
        card.setPadding(p, p, p, p);
        card.setClickable(true);
        GradientDrawable g = new GradientDrawable();
        g.setColor(Color.BLACK);
        g.setCornerRadius(30 * d);
        g.setStroke(Math.max(1, Math.round(0.8f * d)), Color.argb(0.16f, 1, 1, 1));
        card.setBackground(g);
        view = new TextureView(this);
        view.setSurfaceTextureListener(this);
        view.setClipToOutline(true);
        view.setOutlineProvider(new ViewOutlineProvider() {
            @Override public void getOutline(View v, Outline o) {
                o.setRoundRect(0, 0, v.getWidth(), v.getHeight(), 20 * d);
            }
        });
        view.setOnClickListener(v -> take());
        view.setContentDescription("Chụp");
        // (three by four, whatever the screen is like: most of its height stays for what is behind)
        int w = Math.min(Math.round(300 * d), Math.round(getResources().getDisplayMetrics().widthPixels * 0.78f));
        card.addView(view, new LinearLayout.LayoutParams(w, w * 4 / 3));
        TextView say = words("Giữ yên là t tự chụp", 0xffb9b9be, 0);
        LinearLayout.LayoutParams s = new LinearLayout.LayoutParams(w, LinearLayout.LayoutParams.WRAP_CONTENT);
        s.topMargin = Math.round(9 * d);
        card.addView(say, s);
        LinearLayout row = new LinearLayout(this);
        row.addView(pill("Thôi", 0xff17171a, Color.WHITE, () -> away("người dùng không chụp")), wide(d));
        row.addView(pill("Đổi", 0xff17171a, Color.WHITE, this::other), wide(d));
        row.addView(pill("Chụp", Color.WHITE, Color.BLACK, this::take), wide(d));
        LinearLayout.LayoutParams r = new LinearLayout.LayoutParams(w, LinearLayout.LayoutParams.WRAP_CONTENT);
        r.topMargin = Math.round(10 * d);
        card.addView(row, r);
        FrameLayout.LayoutParams at = new FrameLayout.LayoutParams(FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL);
        at.bottomMargin = Math.round(34 * d);
        all.addView(card, at);
        setContentView(all);
    }

    private TextView words(String s, int color, int pad) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextSize(14);
        t.setTextColor(color);
        t.setGravity(Gravity.CENTER);
        t.setPadding(pad, pad, pad, pad);
        return t;
    }

    private TextView pill(String s, int back, int ink, Runnable go) {
        float d = getResources().getDisplayMetrics().density;
        TextView t = words(s, ink, 0);
        t.setTextSize(15);
        GradientDrawable g = new GradientDrawable();
        g.setColor(back);
        g.setCornerRadius(24 * d);
        t.setBackground(g);
        t.setOnClickListener(v -> go.run());
        return t;
    }

    private static LinearLayout.LayoutParams wide(float d) {
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, Math.round(46 * d), 1);
        p.setMargins(Math.round(3 * d), 0, Math.round(3 * d), 0);
        return p;
    }

    @Override public void onRequestPermissionsResult(int code, String[] p, int[] r) {
        asking = false;
        if (r.length > 0 && r[0] == PackageManager.PERMISSION_GRANTED) begin();
        else away("chưa được dùng camera: người dùng chưa cho phép");
    }

    // ---- the camera ----

    @Override protected void onResume() {
        super.onResume();
        here = true;
        if (turned != null) turned.enable();
        begin();
    }

    @Override protected void onPause() {
        here = false;
        if (turned != null) turned.disable();
        shut();
        // (the question whether it may is asked over it)
        if (!asking) away("người dùng không chụp");
        super.onPause();
    }

    @Override protected void onDestroy() {
        away("người dùng không chụp");
        super.onDestroy();
    }

    @Override public void onSurfaceTextureAvailable(SurfaceTexture t, int w, int h) {
        begin();
    }

    @Override public void onSurfaceTextureSizeChanged(SurfaceTexture t, int w, int h) {}

    @Override public boolean onSurfaceTextureDestroyed(SurfaceTexture t) {
        shut();
        return true;
    }

    @Override public void onSurfaceTextureUpdated(SurfaceTexture t) {}

    private void other() {
        front = !front;
        shut();
        begin();
    }

    /** once there is a place for the picture, and the user allows it */
    private void begin() {
        if (over || asking || camera != null || !here || view == null || !view.isAvailable()) return;
        if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) return;
        CameraManager m = getSystemService(CameraManager.class);
        try {
            String id = null;
            for (String i : m.getCameraIdList()) {
                Integer f = m.getCameraCharacteristics(i).get(CameraCharacteristics.LENS_FACING);
                boolean fits = f != null && f == (front ? CameraMetadata.LENS_FACING_FRONT : CameraMetadata.LENS_FACING_BACK);
                // (the first one is the good one; a phone with one camera only has that)
                if (fits) {
                    id = i;
                    break;
                }
                if (id == null) id = i;
            }
            if (id == null) {
                away("máy không có camera");
                return;
            }
            CameraCharacteristics k = m.getCameraCharacteristics(id);
            Size s = size(k.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP).getOutputSizes(SurfaceTexture.class));
            view.getSurfaceTexture().setDefaultBufferSize(s.getWidth(), s.getHeight());
            begun = moved = 0;
            lit = sharp = dark = false;
            was = null;
            Surface out = new Surface(view.getSurfaceTexture());
            m.openCamera(id, getMainExecutor(), new CameraDevice.StateCallback() {
                @Override public void onOpened(CameraDevice d) {
                    if (over || !here) {
                        d.close();
                        return;
                    }
                    camera = d;
                    run(k, out);
                }

                @Override public void onDisconnected(CameraDevice d) {
                    d.close();
                    if (camera == d) away("camera đang bị app khác dùng");
                }

                @Override public void onError(CameraDevice d, int e) {
                    d.close();
                    away("camera hỏng (" + e + ")");
                }
            });
        } catch (CameraAccessException | RuntimeException e) {
            Log.w("DeskBot", "camera", e);
            away("không mở được camera");
        }
    }

    /** three by four, about as big as the picture will be */
    private static Size size(Size[] l) {
        Size best = l[0];
        double least = Double.MAX_VALUE;
        for (Size s : l) {
            double shape = Math.abs(s.getWidth() / (double) s.getHeight() - 4 / 3.0) * 6, much = Math.abs(Math.log(s.getWidth() / 1440.0));
            if (shape + much < least) {
                least = shape + much;
                best = s;
            }
        }
        return best;
    }

    private void run(CameraCharacteristics k, Surface out) {
        try {
            request = camera.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW);
            request.addTarget(out);
            boolean focuses = false;
            int[] af = k.get(CameraCharacteristics.CONTROL_AF_AVAILABLE_MODES);
            for (int i = 0; af != null && i < af.length; i++) focuses |= af[i] == CameraMetadata.CONTROL_AF_MODE_CONTINUOUS_PICTURE;
            if (focuses) request.set(CaptureRequest.CONTROL_AF_MODE, CameraMetadata.CONTROL_AF_MODE_CONTINUOUS_PICTURE);
            boolean lamp = Boolean.TRUE.equals(k.get(CameraCharacteristics.FLASH_INFO_AVAILABLE)), waits = focuses;
            CameraCaptureSession.CaptureCallback told = new CameraCaptureSession.CaptureCallback() {
                @Override public void onCaptureCompleted(CameraCaptureSession s, CaptureRequest r, TotalCaptureResult t) {
                    Integer f = t.get(CaptureResult.CONTROL_AF_STATE), e = t.get(CaptureResult.CONTROL_AE_STATE);
                    dark = lamp && e != null && e == CameraMetadata.CONTROL_AE_STATE_FLASH_REQUIRED;
                    sharp = !waits || f == null || f == CameraMetadata.CONTROL_AF_STATE_PASSIVE_FOCUSED || f == CameraMetadata.CONTROL_AF_STATE_FOCUSED_LOCKED;
                }
            };
            camera.createCaptureSession(new SessionConfiguration(SessionConfiguration.SESSION_REGULAR, List.of(new OutputConfiguration(out)), getMainExecutor(),
                    new CameraCaptureSession.StateCallback() {
                        @Override public void onConfigured(CameraCaptureSession s) {
                            if (camera != s.getDevice()) return;
                            session = s;
                            try {
                                s.setRepeatingRequest(request.build(), told, main);
                            } catch (CameraAccessException | RuntimeException e) {
                                away("camera không chạy");
                                return;
                            }
                            main.postDelayed(Look.this::watch, 200);
                        }

                        @Override public void onConfigureFailed(CameraCaptureSession s) {
                            away("camera không chạy");
                        }
                    }));
            repeat = told;
        } catch (CameraAccessException | RuntimeException e) {
            Log.w("DeskBot", "camera", e);
            away("camera không chạy");
        }
    }

    private CameraCaptureSession.CaptureCallback repeat;

    /** is it time: sharp, and the hand is still */
    private void watch() {
        if (over || camera == null || session == null) return;
        long t = SystemClock.uptimeMillis();
        Bitmap b = view.getBitmap(24, 32);
        if (b != null) {
            int[] now = new int[24 * 32];
            b.getPixels(now, 0, 24, 0, 0, 24, 32);
            b.recycle();
            if (begun == 0) begun = moved = t;
            if (was == null || far(was, now) > 9 || !sharp) moved = t;
            was = now;
            // (too dark to read anything: the lamp, and once more)
            if (dark && !lit && t - begun > 700) {
                lit = true;
                moved = t;
                begun = Math.max(begun, t - LEAST + 600);
                try {
                    request.set(CaptureRequest.FLASH_MODE, CameraMetadata.FLASH_MODE_TORCH);
                    session.setRepeatingRequest(request.build(), repeat, main);
                } catch (CameraAccessException | RuntimeException e) {
                    Log.w("DeskBot", "lamp", e);
                }
            }
            if (t - begun > LEAST && t - moved > STILL || t - begun > MOST) {
                take();
                return;
            }
        }
        main.postDelayed(this::watch, 90);
    }

    /** how much is different, 0..255 */
    private static int far(int[] a, int[] b) {
        long s = 0;
        for (int i = 0; i < a.length; i++) s += Math.abs((a[i] >> 8 & 255) - (b[i] >> 8 & 255));
        return (int) (s / a.length);
    }

    private void take() {
        if (over || session == null) return;
        Bitmap b = view.getBitmap(LONG * 3 / 4, LONG);
        if (b == null) return;
        view.performHapticFeedback(HapticFeedbackConstants.CONFIRM);
        // upright, however the phone is held, and not as in a mirror
        Matrix m = new Matrix();
        if (front) m.postScale(-1, 1);
        m.postRotate(front ? -held : held);
        Bitmap up = m.isIdentity() ? b : Bitmap.createBitmap(b, 0, 0, b.getWidth(), b.getHeight(), m, true);
        Bundle r = new Bundle();
        r.putByteArray("jpeg", jpeg(up, ROOM));
        send(r);
    }

    static byte[] jpeg(Bitmap b, int room) {
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        for (int q = 84; q >= 30; q -= 18) {
            o.reset();
            b.compress(Bitmap.CompressFormat.JPEG, q, o);
            if (o.size() <= room) break;
        }
        return o.toByteArray();
    }

    // ---- the end of it ----

    private void away(String why) {
        if (over || to == null) return;
        Bundle b = new Bundle();
        b.putString("why", why);
        send(b);
    }

    private void send(Bundle b) {
        if (over) return;
        over = true;
        to.send(0, b);
        shut();
        finish();
        overrideActivityTransition(OVERRIDE_TRANSITION_CLOSE, 0, 0);
    }

    private void shut() {
        main.removeCallbacksAndMessages(null);
        session = null;
        if (camera != null) camera.close();
        camera = null;
    }
}
