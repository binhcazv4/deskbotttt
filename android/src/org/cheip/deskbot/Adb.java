package org.cheip.deskbot;

import android.content.ContentResolver;
import android.content.Context;
import android.content.pm.PackageManager;
import android.net.nsd.NsdManager;
import android.net.nsd.NsdServiceInfo;
import android.provider.Settings;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import android.util.Log;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.math.BigInteger;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.NetworkInterface;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyPairGenerator;
import java.security.KeyStore;
import java.security.Principal;
import java.security.PrivateKey;
import java.security.Signature;
import java.security.cert.X509Certificate;
import java.security.interfaces.RSAPublicKey;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.TimeUnit;
import javax.net.ssl.KeyManager;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLSocket;
import javax.net.ssl.TrustManager;
import javax.net.ssl.X509ExtendedKeyManager;
import javax.net.ssl.X509TrustManager;

/**
 * The phone's own adb, from the phone: a shell with more rights than an app.
 * Only to this phone itself. Its key is made in the phone's key store and never
 * leaves it; the user allows it once, in the phone's own dialog. After a
 * restart the port is gone: then wireless debugging is on for a moment, to open
 * it again.
 */
final class Adb {
    static final int PORT = 5555;
    private static final int CNXN = 0x4e584e43, AUTH = 0x48545541, OPEN = 0x4e45504f, OKAY = 0x59414b4f,
            CLSE = 0x45534c43, WRTE = 0x45545257, STLS = 0x534c5453;
    private static final int VERSION = 0x01000001, MOST = 256 << 10;
    private static final String KEY = "adb";
    static final String NOT_YET = "chưa được phép gỡ lỗi: mở app DeskBot, bấm \"Nối gỡ lỗi\" rồi chọn luôn cho phép";

    private final Socket socket;
    private DataInputStream in;
    private OutputStream out;

    private Adb(int port) throws IOException {
        socket = new Socket();
        socket.connect(new InetSocketAddress(InetAddress.getLoopbackAddress(), port), 1500);
        socket.setTcpNoDelay(true);
        socket.setSoTimeout(5000);
        in = new DataInputStream(socket.getInputStream());
        out = socket.getOutputStream();
    }

    /** what a command writes; asks: the phone's dialog may come up for this */
    static synchronized byte[] run(Context c, String service, int secs, boolean asks) throws IOException {
        Adb a = null;
        try {
            try {
                a = new Adb(PORT);
            } catch (IOException e) {
                revive(c);
                a = new Adb(PORT);
            }
            a.greet(asks);
            return a.service(service, secs);
        } catch (GeneralSecurityException e) {
            throw new IOException(e);
        } finally {
            if (a != null) a.close();
        }
    }

    static String shell(Context c, String cmd, int secs) throws IOException {
        return new String(run(c, "shell:" + cmd, secs, false), StandardCharsets.UTF_8);
    }

    private void close() {
        try {
            socket.close();
        } catch (IOException e) {
            // it is gone
        }
    }

    // ---- the protocol ----

    private void send(int what, int a, int b, byte[] data) throws IOException {
        int sum = 0;
        for (byte x : data) sum += x & 0xff;
        ByteBuffer m = ByteBuffer.allocate(24 + data.length).order(ByteOrder.LITTLE_ENDIAN);
        m.putInt(what).putInt(a).putInt(b).putInt(data.length).putInt(sum).putInt(~what).put(data);
        out.write(m.array());
        out.flush();
    }

    private int a, b;
    private byte[] data;

    private int read() throws IOException {
        byte[] h = new byte[24];
        in.readFully(h);
        ByteBuffer m = ByteBuffer.wrap(h).order(ByteOrder.LITTLE_ENDIAN);
        int what = m.getInt();
        a = m.getInt();
        b = m.getInt();
        int n = m.getInt();
        if (n < 0 || n > 1 << 20) throw new IOException("adb: " + n);
        data = new byte[n];
        in.readFully(data);
        return what;
    }

    private static byte[] text(String s) {
        return (s + "\0").getBytes(StandardCharsets.UTF_8);
    }

    private void greet(boolean asks) throws IOException, GeneralSecurityException {
        send(CNXN, VERSION, MOST, text("host::"));
        boolean signed = false;
        while (true) {
            int w = read();
            if (w == CNXN) return;
            if (w == STLS) {
                send(STLS, VERSION, 0, new byte[0]);
                secure();
            } else if (w == AUTH && a == 1 && !signed) {
                signed = true;
                send(AUTH, 2, 0, sign(data));
            } else if (w == AUTH && a == 1) {
                // it does not know this key yet
                if (!asks) throw new IOException(NOT_YET);
                send(AUTH, 3, 0, text(line()));
                socket.setSoTimeout(60_000);
            }
        }
    }

    private byte[] service(String name, int secs) throws IOException {
        long end = System.nanoTime() + secs * 1_000_000_000L;
        send(OPEN, 1, 0, text(name));
        ByteArrayOutputStream got = new ByteArrayOutputStream();
        while (true) {
            long left = (end - System.nanoTime()) / 1_000_000;
            if (left <= 0) throw new IOException("quá thời gian");
            socket.setSoTimeout((int) left);
            int w;
            try {
                w = read();
            } catch (java.net.SocketTimeoutException e) {
                throw new IOException("quá thời gian");
            } catch (java.io.EOFException e) {
                // (it restarts itself)
                if (name.startsWith("tcpip:")) return got.toByteArray();
                throw e;
            }
            if (w == WRTE) {
                if (got.size() < 24 << 20) got.write(data);
                send(OKAY, 1, a, new byte[0]);
            } else if (w == CLSE) {
                return got.toByteArray();
            }
        }
    }

    // ---- the key ----

    private static KeyStore.PrivateKeyEntry key() throws GeneralSecurityException, IOException {
        KeyStore k = KeyStore.getInstance("AndroidKeyStore");
        k.load(null);
        if (!k.containsAlias(KEY)) {
            KeyPairGenerator g = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_RSA, "AndroidKeyStore");
            g.initialize(new KeyGenParameterSpec.Builder(KEY, KeyProperties.PURPOSE_SIGN)
                    .setKeySize(2048)
                    .setDigests(KeyProperties.DIGEST_NONE, KeyProperties.DIGEST_SHA1, KeyProperties.DIGEST_SHA256,
                            KeyProperties.DIGEST_SHA384, KeyProperties.DIGEST_SHA512)
                    .setSignaturePaddings(KeyProperties.SIGNATURE_PADDING_RSA_PKCS1, KeyProperties.SIGNATURE_PADDING_RSA_PSS)
                    .build());
            g.generateKeyPair();
        }
        return (KeyStore.PrivateKeyEntry) k.getEntry(KEY, null);
    }

    /** the token is a hash already */
    private static byte[] sign(byte[] token) throws GeneralSecurityException, IOException {
        byte[] sha1 = {0x30, 0x21, 0x30, 0x09, 0x06, 0x05, 0x2b, 0x0e, 0x03, 0x02, 0x1a, 0x05, 0x00, 0x04, 0x14};
        Signature s = Signature.getInstance("NONEwithRSA");
        s.initSign(key().getPrivateKey());
        s.update(sha1);
        s.update(token);
        return s.sign();
    }

    /** the public key as adb has it */
    private static String line() throws GeneralSecurityException, IOException {
        RSAPublicKey p = (RSAPublicKey) key().getCertificate().getPublicKey();
        return Base64.encodeToString(pack(p.getModulus(), p.getPublicExponent().intValue()), Base64.NO_WRAP) + " deskbot@phone";
    }

    static byte[] pack(BigInteger n, int e) {
        BigInteger r = BigInteger.ONE.shiftLeft(32);
        ByteBuffer m = ByteBuffer.allocate(524).order(ByteOrder.LITTLE_ENDIAN);
        m.putInt(64);
        m.putInt(n.mod(r).modInverse(r).negate().mod(r).intValue());
        for (BigInteger v : new BigInteger[] {n, BigInteger.ONE.shiftLeft(4096).mod(n)}) {
            for (int i = 0; i < 64; i++) m.putInt(v.shiftRight(32 * i).intValue());
        }
        m.putInt(e);
        return m.array();
    }

    // ---- after a restart ----

    private void secure() throws IOException, GeneralSecurityException {
        KeyStore.PrivateKeyEntry k = key();
        KeyManager mine = new X509ExtendedKeyManager() {
            @Override public String[] getClientAliases(String t, Principal[] i) { return new String[] {KEY}; }
            @Override public String chooseClientAlias(String[] t, Principal[] i, Socket s) { return KEY; }
            @Override public String[] getServerAliases(String t, Principal[] i) { return null; }
            @Override public String chooseServerAlias(String t, Principal[] i, Socket s) { return null; }
            @Override public X509Certificate[] getCertificateChain(String a) { return new X509Certificate[] {(X509Certificate) k.getCertificate()}; }
            @Override public PrivateKey getPrivateKey(String a) { return k.getPrivateKey(); }
        };
        // (it makes a new certificate each time, and is reached on this phone's own loopback only)
        TrustManager any = new X509TrustManager() {
            @Override public void checkClientTrusted(X509Certificate[] c, String t) {}
            @Override public void checkServerTrusted(X509Certificate[] c, String t) {}
            @Override public X509Certificate[] getAcceptedIssuers() { return new X509Certificate[0]; }
        };
        SSLContext x = SSLContext.getInstance("TLSv1.3");
        x.init(new KeyManager[] {mine}, new TrustManager[] {any}, null);
        SSLSocket s = (SSLSocket) x.getSocketFactory().createSocket(socket, "localhost", socket.getPort(), true);
        s.setUseClientMode(true);
        s.startHandshake();
        in = new DataInputStream(s.getInputStream());
        out = s.getOutputStream();
    }

    static boolean mayWrite(Context c) {
        return c.checkSelfPermission(android.Manifest.permission.WRITE_SECURE_SETTINGS) == PackageManager.PERMISSION_GRANTED;
    }

    /** the port is closed: wireless debugging opens it, and is off again after that */
    private static void revive(Context c) throws IOException {
        ContentResolver r = c.getContentResolver();
        if (!mayWrite(c) || Settings.Global.getInt(r, Settings.Global.ADB_ENABLED, 0) == 0) throw new IOException(NOT_YET);
        boolean was = Settings.Global.getInt(r, "adb_wifi_enabled", 0) == 1;
        Settings.Global.putInt(r, "adb_wifi_enabled", 1);
        Adb a = null;
        try {
            a = new Adb(port(c));
            a.greet(false);
            a.service("tcpip:" + PORT, 5);
            Thread.sleep(1200);
        } catch (GeneralSecurityException | InterruptedException e) {
            throw new IOException(e);
        } finally {
            if (a != null) a.close();
            if (!was) Settings.Global.putInt(r, "adb_wifi_enabled", 0);
        }
    }

    /** where wireless debugging listens: it tells the network, and we are on it */
    @SuppressWarnings("deprecation")
    private static int port(Context c) throws IOException, InterruptedException {
        BlockingQueue<Integer> found = new ArrayBlockingQueue<>(4);
        NsdManager m = c.getSystemService(NsdManager.class);
        NsdManager.DiscoveryListener l = new NsdManager.DiscoveryListener() {
            @Override public void onStartDiscoveryFailed(String t, int e) {}
            @Override public void onStopDiscoveryFailed(String t, int e) {}
            @Override public void onDiscoveryStarted(String t) {}
            @Override public void onDiscoveryStopped(String t) {}
            @Override public void onServiceLost(NsdServiceInfo i) {}
            @Override public void onServiceFound(NsdServiceInfo i) {
                m.resolveService(i, new NsdManager.ResolveListener() {
                    @Override public void onResolveFailed(NsdServiceInfo i, int e) {}
                    @Override public void onServiceResolved(NsdServiceInfo i) {
                        try {
                            // another phone may be there too
                            if (NetworkInterface.getByInetAddress(i.getHost()) != null) found.offer(i.getPort());
                        } catch (IOException e) {
                            Log.w("DeskBot", "adb", e);
                        }
                    }
                });
            }
        };
        m.discoverServices("_adb-tls-connect._tcp", NsdManager.PROTOCOL_DNS_SD, l);
        try {
            Integer p = found.poll(7, TimeUnit.SECONDS);
            if (p == null) throw new IOException("gỡ lỗi không dây chưa bật được: cần có Wi-Fi, hoặc cắm máy tính chạy adb tcpip 5555");
            return p;
        } finally {
            m.stopServiceDiscovery(l);
        }
    }
}
