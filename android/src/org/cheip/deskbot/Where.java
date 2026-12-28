package org.cheip.deskbot;

import android.Manifest;
import android.content.Context;
import android.location.Address;
import android.location.Geocoder;
import android.location.Location;
import android.location.LocationManager;
import android.location.LocationRequest;
import android.os.CancellationSignal;
import android.os.SystemClock;
import android.util.Log;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import org.json.JSONObject;

/** Where the phone is, once, when the user asks for it: nothing goes on looking, nothing is kept. */
final class Where {
    private Where() {}

    /** as good as this and no older: that is an answer */
    private static final float NEAR = 60;
    private static final long NEW = 40_000, OLD = 20 * 60_000;

    static JSONObject go(Context c) throws Exception {
        Ask.need(c, "vị trí", Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION);
        LocationManager m = c.getSystemService(LocationManager.class);
        if (!m.isLocationEnabled()) throw new IllegalStateException("định vị đang tắt");
        Location best = null;
        List<String> from = m.getProviders(true);
        for (String p : from) best = better(best, m.getLastKnownLocation(p));
        if (best == null || age(best) > NEW || best.getAccuracy() > NEAR) {
            Location now = fresh(m, from);
            if (now != null) best = now;
        }
        if (best == null || age(best) > OLD) throw new IllegalStateException("chưa bắt được vị trí: ra chỗ thoáng hoặc bật Wi-Fi rồi thử lại");
        JSONObject r = new JSONObject().put("lat", best.getLatitude()).put("lon", best.getLongitude())
                .put("accuracy", Math.round(best.getAccuracy())).put("age", age(best) / 1000);
        if (best.hasSpeed()) r.put("speed", best.getSpeed());
        Address a = name(c, best);
        if (a != null) {
            StringBuilder s = new StringBuilder();
            for (int i = 0; i <= a.getMaxAddressLineIndex(); i++) s.append(i > 0 ? ", " : "").append(a.getAddressLine(i));
            r.put("address", s).put("city", a.getAdminArea() != null ? a.getAdminArea() : a.getLocality());
        }
        return r;
    }

    private static long age(Location l) {
        return (SystemClock.elapsedRealtimeNanos() - l.getElapsedRealtimeNanos()) / 1_000_000;
    }

    /** the newer one, unless the other is much the better and nearly as new */
    private static Location better(Location a, Location b) {
        if (a == null || b == null) return a == null ? b : a;
        Location late = age(a) < age(b) ? a : b, old = late == a ? b : a;
        return age(old) - age(late) < 30_000 && old.getAccuracy() * 2 < late.getAccuracy() ? old : late;
    }

    /** asks all of them at once; the first that is good enough, or the best after a while */
    private static Location fresh(LocationManager m, List<String> from) throws InterruptedException {
        LinkedBlockingQueue<Location> got = new LinkedBlockingQueue<>();
        CancellationSignal enough = new CancellationSignal();
        int asked = 0;
        for (String p : from) {
            if (p.equals(LocationManager.PASSIVE_PROVIDER)) continue;
            LocationRequest r = new LocationRequest.Builder(0).setQuality(LocationRequest.QUALITY_HIGH_ACCURACY).setDurationMillis(11_000).build();
            // (null: that one found nothing)
            m.getCurrentLocation(p, r, enough, Runnable::run, l -> got.add(l == null ? new Location("") : l));
            asked++;
        }
        Location best = null;
        long end = SystemClock.uptimeMillis() + 11_000;
        while (asked > 0) {
            // (a rough one is there: a little longer for a good one)
            Location l = got.poll(Math.max(0, Math.min(end - SystemClock.uptimeMillis(), best == null ? 11_000 : 5_000)), TimeUnit.MILLISECONDS);
            if (l == null) break;
            asked--;
            if (l.getProvider() == null || l.getProvider().isEmpty()) continue;
            if (best == null || l.getAccuracy() < best.getAccuracy()) best = l;
            if (best.getAccuracy() <= NEAR) break;
        }
        enough.cancel();
        return best;
    }

    /** the street, as the phone's own maps name it; null: they do not say */
    private static Address name(Context c, Location l) {
        if (!Geocoder.isPresent()) return null;
        try {
            CompletableFuture<List<Address>> got = new CompletableFuture<>();
            new Geocoder(c, new Locale("vi", "VN")).getFromLocation(l.getLatitude(), l.getLongitude(), 1, new Geocoder.GeocodeListener() {
                @Override public void onGeocode(List<Address> a) {
                    got.complete(a);
                }

                @Override public void onError(String e) {
                    Log.w("DeskBot", "geocoder: " + e);
                    got.complete(List.of());
                }
            });
            List<Address> a = got.get(6, TimeUnit.SECONDS);
            return a.isEmpty() ? null : a.get(0);
        } catch (Exception e) {
            Log.w("DeskBot", "geocoder", e);
            return null;
        }
    }
}
