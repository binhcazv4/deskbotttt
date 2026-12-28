package org.cheip.deskbot;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.ImageDecoder;
import android.net.Uri;
import android.os.Bundle;
import android.util.Base64;
import android.util.Log;
import android.widget.Toast;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Another app gives DeskBot something, by the user's finger: "share", or words
 * that were marked. It shows nothing itself: the card that asks what to do with
 * it is eye.rs'.
 */
public final class Share extends Activity {
    private static final int LONG = 1280;

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        Intent i = getIntent();
        if (b != null || !Native.begun() || Brain.service() == null) {
            if (b == null) {
                Toast.makeText(this, "Chọn DeskBot làm trợ lý trước đã", Toast.LENGTH_LONG).show();
                startActivity(new Intent(this, Main.class));
            }
            finish();
            return;
        }
        Uri u = i.getParcelableExtra(Intent.EXTRA_STREAM, Uri.class);
        String type = i.getType() == null ? "" : i.getType();
        if (u != null && type.startsWith("image/")) {
            // (it may have to be fetched first; what we may read ends with this activity)
            new Thread(() -> {
                String r = picture(u);
                runOnUiThread(() -> {
                    if (r == null) Toast.makeText(this, "Không mở được ảnh này", Toast.LENGTH_LONG).show();
                    else give("jpeg", r);
                    finish();
                });
            }, "share").start();
            return;
        }
        CharSequence t = Intent.ACTION_PROCESS_TEXT.equals(i.getAction()) ? i.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT) : i.getCharSequenceExtra(Intent.EXTRA_TEXT);
        if (t != null && t.length() > 0) give("text", t.length() > 60_000 ? t.subSequence(0, 60_000).toString() : t.toString());
        finish();
    }

    private String picture(Uri u) {
        // (only what others hand over: not this app's own files)
        if (!"content".equals(u.getScheme())) return null;
        try {
            Bitmap b = ImageDecoder.decodeBitmap(ImageDecoder.createSource(getContentResolver(), u), (d, info, s) -> {
                int w = info.getSize().getWidth(), h = info.getSize().getHeight();
                float k = Math.min(1, LONG / (float) Math.max(w, h));
                d.setTargetSize(Math.max(1, Math.round(w * k)), Math.max(1, Math.round(h * k)));
                d.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
            });
            String r = Base64.encodeToString(Look.jpeg(b, 500_000), Base64.NO_WRAP);
            b.recycle();
            return r;
        } catch (java.io.IOException | RuntimeException e) {
            Log.w("DeskBot", "share", e);
            return null;
        }
    }

    private static void give(String what, String s) {
        try {
            Native.event("shared " + new JSONObject().put(what, s));
        } catch (JSONException e) {
            Log.w("DeskBot", "share", e);
        }
    }
}
