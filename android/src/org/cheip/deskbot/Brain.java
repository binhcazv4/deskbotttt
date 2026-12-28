package org.cheip.deskbot;

import android.app.AppOpsManager;
import android.app.KeyguardManager;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.media.AudioAttributes;
import android.media.AudioDeviceCallback;
import android.media.AudioDeviceInfo;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.os.BatteryManager;
import android.os.Handler;
import android.os.Looper;
import android.os.PowerManager;
import android.service.voice.VoiceInteractionService;
import java.io.FileDescriptor;
import java.io.PrintWriter;

/**
 * The assistant: the system starts it at boot and keeps it, and lets it use the
 * microphone and open apps while another app is in front.
 */
public final class Brain extends VoiceInteractionService {
    static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static volatile Brain me;

    private final BroadcastReceiver power = new BroadcastReceiver() {
        @Override public void onReceive(Context c, Intent i) {
            switch (String.valueOf(i.getAction())) {
                case Intent.ACTION_POWER_CONNECTED: Native.event("charging"); fills(true); return;
                case Intent.ACTION_POWER_DISCONNECTED: fills(false); Native.event("unplugged"); return;
                case Intent.ACTION_BATTERY_LOW: Native.event("battery_low"); return;
                case Intent.ACTION_SCREEN_OFF: if (talks) Stay.set(Brain.this, true); break;
                default: break;
            }
            seen();
        }
    };
    /** how full it is: told all the time, so listened to only while it is charged, until it is full */
    private final BroadcastReceiver full = new BroadcastReceiver() {
        @Override public void onReceive(Context c, Intent i) {
            int n = i.getIntExtra(BatteryManager.EXTRA_LEVEL, 0), of = i.getIntExtra(BatteryManager.EXTRA_SCALE, 100);
            if (n < of && i.getIntExtra(BatteryManager.EXTRA_STATUS, 0) != BatteryManager.BATTERY_STATUS_FULL) return;
            boolean was = isInitialStickyBroadcast();
            fills(false);
            // (it was full when it was plugged in: nobody waits for that)
            if (!was) Native.event("battery_full");
        }
    };
    private boolean fills;

    private void fills(boolean on) {
        if (on == fills) return;
        fills = on;
        if (on) registerReceiver(full, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        else unregisterReceiver(full);
    }

    /** headphones, with a wire or without */
    private final AudioDeviceCallback sound = new AudioDeviceCallback() {
        private boolean first = true;

        private boolean on(AudioDeviceInfo[] l) {
            for (AudioDeviceInfo d : l) {
                int t = d.getType();
                if (d.isSink() && (t == AudioDeviceInfo.TYPE_WIRED_HEADPHONES || t == AudioDeviceInfo.TYPE_WIRED_HEADSET || t == AudioDeviceInfo.TYPE_USB_HEADSET
                        || t == AudioDeviceInfo.TYPE_BLUETOOTH_A2DP || t == AudioDeviceInfo.TYPE_BLE_HEADSET)) return true;
            }
            return false;
        }

        @Override public void onAudioDevicesAdded(AudioDeviceInfo[] l) {
            boolean was = first;
            first = false;
            if (!was && on(l)) Native.event("headphones");
        }

        @Override public void onAudioDevicesRemoved(AudioDeviceInfo[] l) {
            if (on(l) && !on(getSystemService(AudioManager.class).getDevices(AudioManager.GET_DEVICES_OUTPUTS))) Native.event("headphones_off");
        }
    };
    /** Wi-Fi comes and goes: is this home? (wits.rs) */
    private final ConnectivityManager.NetworkCallback net = new ConnectivityManager.NetworkCallback() {
        private String was = "";

        private void now(String s) {
            if (s.equals(was)) return;
            was = s;
            Native.event(s);
        }

        @Override public void onCapabilitiesChanged(Network n, NetworkCapabilities c) {
            now(c.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) ? "wifi" : "mobile");
        }

        @Override public void onLost(Network n) {
            now("offline");
        }
    };
    /** the user allows or forbids the floating window */
    private final AppOpsManager.OnOpChangedListener allowed = (op, pkg) -> MAIN.post(this::windows);

    private boolean gone;

    @Override public void onReady() {
        super.onReady();
        if (gone) return;
        me = this;
        Native.begin(getFilesDir().getPath());
        IntentFilter f = new IntentFilter(Intent.ACTION_SCREEN_ON);
        f.addAction(Intent.ACTION_SCREEN_OFF);
        f.addAction(Intent.ACTION_USER_PRESENT);
        f.addAction(Intent.ACTION_POWER_CONNECTED);
        f.addAction(Intent.ACTION_POWER_DISCONNECTED);
        f.addAction(Intent.ACTION_BATTERY_LOW);
        registerReceiver(power, f);
        fills(getSystemService(BatteryManager.class).isCharging());
        getSystemService(AudioManager.class).registerAudioDeviceCallback(sound, MAIN);
        getSystemService(ConnectivityManager.class).registerDefaultNetworkCallback(net, MAIN);
        Reach.tidy(this);
        Native.event("start");
        getSystemService(AppOpsManager.class).startWatchingMode(
                AppOpsManager.OPSTR_SYSTEM_ALERT_WINDOW, getPackageName(), allowed);
        seen();
        windows();
    }

    @Override public void onShutdown() {
        leave();
        super.onShutdown();
    }

    /** (it may be taken away before "onShutdown" is told: with an update) */
    @Override public void onDestroy() {
        leave();
        super.onDestroy();
    }

    private void leave() {
        gone = true;
        if (me != this) return;
        me = null;
        fills(false);
        unregisterReceiver(power);
        getSystemService(AudioManager.class).unregisterAudioDeviceCallback(sound);
        getSystemService(ConnectivityManager.class).unregisterNetworkCallback(net);
        Stay.set(this, false);
        getSystemService(AppOpsManager.class).stopWatchingMode(allowed);
        if (talks) getSystemService(AudioManager.class).abandonAudioFocusRequest(focus);
        talks = false;
        Card.away();
        Island.close();
    }

    /** is anybody there to see it? (it is under the lock screen) */
    private void seen() {
        Native.screen(lit());
    }

    static boolean lit() {
        Brain b = me;
        return b != null && b.getSystemService(PowerManager.class).isInteractive()
                && !b.getSystemService(KeyguardManager.class).isKeyguardLocked();
    }

    private void windows() {
        if (me != this) return;
        if (android.provider.Settings.canDrawOverlays(this)) Island.open(this);
        else Island.close();
    }

    static Context service() {
        return me;
    }

    static boolean talks() {
        Brain b = me;
        return b != null && b.talks;
    }

    // ---- what the talk needs ----

    private final AudioFocusRequest focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
            .setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANT)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build())
            .setOnAudioFocusChangeListener(this::heard, MAIN).build();
    private volatile boolean talks;

    /** somebody else has the sound now: a call, a film that was started */
    private void heard(int change) {
        if (talks && (change == AudioManager.AUDIOFOCUS_LOSS || change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT))
            Native.line("@STOP");
    }

    static void focus(boolean on) {
        MAIN.post(() -> {
            Brain b = me;
            if (b == null || b.talks == on) return;
            b.talks = on;
            AudioManager a = b.getSystemService(AudioManager.class);
            if (on) a.requestAudioFocus(b.focus);
            else {
                a.abandonAudioFocusRequest(b.focus);
                Hands.quiet();
            }
            Island.stay(on);
            // (begun in the dark, or it goes on there)
            if (!on) Stay.set(b, false);
            else if (!b.getSystemService(PowerManager.class).isInteractive()) Stay.set(b, true);
        });
    }

    static int volume(int to) {
        Brain b = me;
        if (b == null) return -1;
        AudioManager a = b.getSystemService(AudioManager.class);
        int top = a.getStreamMaxVolume(AudioManager.STREAM_MUSIC);
        if (to >= 0) a.setStreamVolume(AudioManager.STREAM_MUSIC, Math.round(to * top / 100f), 0);
        return Math.round(a.getStreamVolume(AudioManager.STREAM_MUSIC) * 100f / top);
    }

    static int way() {
        Brain b = me;
        if (b == null) return 0;
        java.util.List<AudioDeviceInfo> l = b.getSystemService(AudioManager.class).getAudioDevicesForAttributes(
                new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANT).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build());
        return (l.isEmpty() ? 0 : l.get(0).getType()) * 1000 + volume(-1);
    }

    static int battery() {
        Brain b = me;
        if (b == null) return 0;
        BatteryManager m = b.getSystemService(BatteryManager.class);
        int v = m.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY);
        return m.isCharging() ? -v : v;
    }

    /** adb shell dumpsys activity service org.cheip.deskbot/.Brain face|test ... (needs DUMP: not for apps) */
    @Override protected void dump(FileDescriptor fd, PrintWriter out, String[] args) {
        StringBuilder rest = new StringBuilder();
        for (int i = 1; i < args.length; i++) rest.append(i > 1 ? " " : "").append(args[i]);
        if (args.length > 1 && args[0].equals("face")) {
            Native.line(rest.toString());
            out.println("ok");
        } else if (args.length > 1 && args[0].equals("test")) {
            out.println(Native.test(rest.toString()));
        } else {
            out.println(Island.state());
            out.println(Card.state());
            out.println(Native.test("stat"));
        }
    }
}
