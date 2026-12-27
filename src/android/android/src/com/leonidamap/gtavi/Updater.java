package com.leonidamap.gtavi;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.os.Build;
import android.view.WindowManager;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;

/**
 * Updates the app without leaving it: reads which version is the latest, downloads the APK into an
 * installer session, checks its SHA-256 and asks Android to install it. Android shows its own
 * confirmation and only accepts an APK signed with the same key as this one.
 */
final class Updater {
    static final int VERSION = 0, PROGRESS = 1, CONFIRM = 2, FAILED = 3, CANCELLED = 4, OFFLINE = 5;

    private static final String RELEASE = "https://github.com/ShikoMT/leonida-map-gtavi/releases/latest/download";
    /** Only the test app can point to another server (one on the PC, over the cable). */
    static String base = RELEASE;

    private static volatile boolean busy = false;
    /** Android's confirmation, kept while the app is not in front. */
    private static Intent pendingConfirm;
    private static MainActivity front;

    private Updater() {}

    static void check() {
        new Thread(() -> {
            try {
                MainActivity.nativeOnUpdate(VERSION, manifest().optString("version"), 0);
            } catch (Throwable e) {
                MainActivity.nativeOnUpdate(OFFLINE, String.valueOf(e), 0);
            }
        }, "update-check").start();
    }

    static void install(MainActivity activity) {
        if (busy) return;
        busy = true;
        keepScreenOn(activity, true);
        Context app = activity.getApplicationContext();
        new Thread(() -> {
            PackageInstaller pi = app.getPackageManager().getPackageInstaller();
            int id = -1;
            try {
                for (PackageInstaller.SessionInfo old : pi.getMySessions()) {
                    try { pi.abandonSession(old.getSessionId()); } catch (Throwable ignored) {}
                }
                JSONObject apk = manifest().getJSONObject("android_apk");
                long size = apk.getLong("size");
                String sha = apk.getString("sha256").toLowerCase(java.util.Locale.ROOT);
                if (size <= 0 || !sha.matches("[0-9a-f]{64}")) throw new IOException("bad manifest");

                PackageInstaller.SessionParams p =
                        new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
                p.setAppPackageName(app.getPackageName());
                p.setSize(size);
                id = pi.createSession(p);
                try (PackageInstaller.Session s = pi.openSession(id)) {
                    download(s, size, sha);
                    Intent done = new Intent(app, Receiver.class).setPackage(app.getPackageName());
                    int flags = PendingIntent.FLAG_UPDATE_CURRENT
                            | (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ? PendingIntent.FLAG_MUTABLE : 0);
                    s.commit(PendingIntent.getBroadcast(app, id, done, flags).getIntentSender());
                }
            } catch (Throwable e) {
                if (id >= 0) {
                    try { pi.abandonSession(id); } catch (Throwable ignored) {}
                }
                finish(FAILED, String.valueOf(e));
            }
        }, "update-install").start();
    }

    private static void download(PackageInstaller.Session s, long size, String sha) throws Exception {
        MessageDigest md = MessageDigest.getInstance("SHA-256");
        HttpURLConnection c = open("/LeonidaMap-Android.apk");
        try (InputStream in = c.getInputStream(); OutputStream out = s.openWrite("leonida.apk", 0, size)) {
            byte[] buf = new byte[128 * 1024];
            long got = 0;
            int shown = -1, n;
            while ((n = in.read(buf)) > 0) {
                got += n;
                if (got > size) throw new IOException("bigger than expected");
                md.update(buf, 0, n);
                out.write(buf, 0, n);
                int pct = (int) (got * 100 / size);
                if (pct != shown) {
                    shown = pct;
                    MainActivity.nativeOnUpdate(PROGRESS, "", pct);
                }
            }
            if (got != size) throw new IOException("cut short");
            s.fsync(out);
        } finally {
            c.disconnect();
        }
        StringBuilder hex = new StringBuilder();
        for (byte b : md.digest()) hex.append(String.format("%02x", b));
        if (!hex.toString().equals(sha)) throw new IOException("SHA-256 does not match");
    }

    private static JSONObject manifest() throws Exception {
        HttpURLConnection c = open("/manifest.json");
        try (InputStream in = c.getInputStream()) {
            ByteArrayOutputStream bos = new ByteArrayOutputStream();
            byte[] buf = new byte[16384];
            int n;
            while ((n = in.read(buf)) > 0) {
                bos.write(buf, 0, n);
                if (bos.size() > 4 * 1024 * 1024) throw new IOException("too big");
            }
            return new JSONObject(new String(bos.toByteArray(), StandardCharsets.UTF_8));
        } finally {
            c.disconnect();
        }
    }

    private static HttpURLConnection open(String file) throws IOException {
        HttpURLConnection c = (HttpURLConnection) new URL(base + file).openConnection();
        c.setConnectTimeout(12000);
        c.setReadTimeout(30000);
        c.setRequestProperty("User-Agent", "LeonidaMap-Android");
        c.setUseCaches(false);
        if (c.getResponseCode() != 200) {
            c.disconnect();
            throw new IOException("HTTP " + c.getResponseCode());
        }
        return c;
    }

    static void resumed(MainActivity a) {
        front = a;
        showConfirm();
    }

    static void paused() {
        front = null;
    }

    private static void showConfirm() {
        if (front == null || pendingConfirm == null) return;
        Intent i = pendingConfirm;
        pendingConfirm = null;
        try {
            front.startActivity(i);
        } catch (Throwable e) {
            finish(FAILED, String.valueOf(e));
        }
    }

    private static void finish(int kind, String why) {
        busy = false;
        pendingConfirm = null;
        keepScreenOn(front, false);
        MainActivity.nativeOnUpdate(kind, why, 0);
    }

    private static void keepScreenOn(Activity a, boolean on) {
        if (a == null) return;
        a.runOnUiThread(() -> {
            if (on) a.getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            else a.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        });
    }

    /** What Android says about the installation. Not exported: only the system can call it, through our PendingIntent. */
    public static final class Receiver extends BroadcastReceiver {
        @Override
        @SuppressWarnings("deprecation")
        public void onReceive(Context context, Intent intent) {
            int st = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
            if (st == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                pendingConfirm = intent.getParcelableExtra(Intent.EXTRA_INTENT);
                // While Android asks, the button can be used again
                busy = false;
                keepScreenOn(front, false);
                MainActivity.nativeOnUpdate(CONFIRM, "", 100);
                showConfirm();
            } else if (st == PackageInstaller.STATUS_FAILURE_ABORTED) {
                finish(CANCELLED, "");
            } else if (st != PackageInstaller.STATUS_SUCCESS) {
                finish(FAILED, st + " " + intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
            }
        }
    }
}
