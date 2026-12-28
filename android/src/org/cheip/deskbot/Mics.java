package org.cheip.deskbot;

import android.content.Context;
import android.media.AudioDeviceInfo;
import android.media.AudioManager;
import android.os.SystemClock;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** The microphones there are, and the number of the one that is wanted (audio.rs opens it). */
final class Mics {
    private Mics() {}

    private static volatile boolean linked;

    /** null: nothing that hears a person */
    private static String kind(AudioDeviceInfo d) {
        switch (d.getType()) {
            case AudioDeviceInfo.TYPE_BUILTIN_MIC:
                return d.getAddress().contains("back") ? "back" : "bottom";
            case AudioDeviceInfo.TYPE_WIRED_HEADSET:
            case AudioDeviceInfo.TYPE_USB_HEADSET:
            case AudioDeviceInfo.TYPE_USB_DEVICE:
            case AudioDeviceInfo.TYPE_USB_ACCESSORY:
            case AudioDeviceInfo.TYPE_LINE_ANALOG:
                return "headset";
            case AudioDeviceInfo.TYPE_BLUETOOTH_SCO:
            case AudioDeviceInfo.TYPE_BLE_HEADSET:
                return "bluetooth";
            default:
                return null;
        }
    }

    private static AudioDeviceInfo find(AudioDeviceInfo[] l, String want) {
        for (AudioDeviceInfo d : l) if (want.equals(kind(d))) return d;
        return null;
    }

    private static AudioDeviceInfo speaks(AudioManager m) {
        return find(m.getAvailableCommunicationDevices().toArray(new AudioDeviceInfo[0]), "bluetooth");
    }

    static JSONObject list(Context c) throws JSONException {
        AudioManager m = c.getSystemService(AudioManager.class);
        JSONArray l = new JSONArray();
        java.util.HashSet<String> once = new java.util.HashSet<>();
        for (AudioDeviceInfo d : m.getDevices(AudioManager.GET_DEVICES_INPUTS)) {
            String k = kind(d);
            if (k != null && once.add(k)) l.put(new JSONObject().put("mic", k).put("name", k.equals("headset") || k.equals("bluetooth") ? d.getProductName() : ""));
        }
        // (it is not heard before somebody wants to)
        AudioDeviceInfo b = speaks(m);
        if (b != null && once.add("bluetooth")) l.put(new JSONObject().put("mic", "bluetooth").put("name", b.getProductName()));
        return new JSONObject().put("mics", l);
    }

    /** 0: that one is not there; the phone chooses */
    static int pick(Context c, String want) {
        AudioManager m = c.getSystemService(AudioManager.class);
        AudioDeviceInfo d = find(m.getDevices(AudioManager.GET_DEVICES_INPUTS), want);
        if (want.equals("bluetooth")) {
            AudioDeviceInfo b = speaks(m);
            if (b == null || !m.setCommunicationDevice(b)) return 0;
            linked = true;
            long end = SystemClock.uptimeMillis() + 2500;
            while ((d = find(m.getDevices(AudioManager.GET_DEVICES_INPUTS), want)) == null && SystemClock.uptimeMillis() < end) SystemClock.sleep(60);
        }
        return d == null ? 0 : d.getId();
    }

    /** the microphone is closed: music sounds as before again */
    static void done(Context c) {
        if (!linked) return;
        linked = false;
        c.getSystemService(AudioManager.class).clearCommunicationDevice();
    }
}
