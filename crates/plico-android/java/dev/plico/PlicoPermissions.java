// Android permission mapping follows MyGO 2b2ff53d, plugins/permissionflow/android (MIT, licenses/MyGo-MIT.txt).
package dev.plico;

import android.Manifest;
import android.app.Activity;
import android.app.NotificationManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** Runtime grants are owned by this Activity. All queue mutations run on the UI thread. */
public final class PlicoPermissions {
    static final int PENDING = -1, UNSUPPORTED = -2, UNDECLARED = -3, CLOSED = -4, FAILED = -5;
    static final int UNKNOWN = 0, NOT_ASKED = 1, DENIED = 2, GRANTED = 3;
    private static final int REQUEST_CODE = 0x504c;
    private final Activity activity;
    private final ArrayDeque<Call> queue = new ArrayDeque<>();
    private Call active;
    private volatile boolean closed;

    public PlicoPermissions(Activity activity) { this.activity = activity; }

    static String[] names(String p, int sdk) {
        switch (p) {
            case "camera": return new String[]{Manifest.permission.CAMERA};
            case "microphone": return new String[]{Manifest.permission.RECORD_AUDIO};
            case "photos": return new String[]{sdk >= 33 ? Manifest.permission.READ_MEDIA_IMAGES : Manifest.permission.READ_EXTERNAL_STORAGE};
            case "contacts": return new String[]{Manifest.permission.READ_CONTACTS};
            case "location": return new String[]{Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION};
            case "bluetooth": return sdk >= 31 ? new String[]{Manifest.permission.BLUETOOTH_CONNECT} : new String[0];
            case "calendars": return new String[]{Manifest.permission.READ_CALENDAR, Manifest.permission.WRITE_CALENDAR};
            case "notifications": return sdk >= 33 ? new String[]{Manifest.permission.POST_NOTIFICATIONS} : new String[0];
            default: return null;
        }
    }

    private SharedPreferences asked() {
        return activity.getSharedPreferences("plico.permissions", Context.MODE_PRIVATE);
    }

    int check(String permission) {
        if (closed) return CLOSED;
        String[] required = names(permission, Build.VERSION.SDK_INT);
        if (required == null) return UNSUPPORTED;
        boolean asked = asked().getBoolean(permission, false);
        if (permission.equals("notifications") && !activity.getSystemService(NotificationManager.class).areNotificationsEnabled())
            return asked || required.length == 0 ? DENIED : NOT_ASKED;
        for (String name : required) {
            if (activity.checkSelfPermission(name) != PackageManager.PERMISSION_GRANTED)
                return asked ? DENIED : NOT_ASKED;
        }
        return GRANTED;
    }

    /** Kept by one requesting Rust worker. Finishing or retiring the Activity wakes the wait. */
    public static final class Call {
        final String permission;
        private int status = PENDING;
        Call(String permission) { this.permission = permission; }
        synchronized void finish(int result) { if (status == PENDING) { status = result; notifyAll(); } }
        public synchronized int awaitResult(long millis) throws InterruptedException {
            if (status == PENDING) wait(millis);
            return status;
        }
        public void cancel() { finish(CLOSED); }
        synchronized boolean pending() { return status == PENDING; }
    }

    Call request(String permission) {
        Call call = new Call(permission);
        activity.runOnUiThread(() -> {
            if (closed) { call.finish(CLOSED); return; }
            queue.add(call);
            next();
        });
        return call;
    }

    private void next() {
        while (!closed && active == null && !queue.isEmpty()) {
            Call call = queue.remove();
            if (!call.pending()) continue;
            try {
                String[] required = names(call.permission, Build.VERSION.SDK_INT);
                if (required == null) { call.finish(UNSUPPORTED); continue; }
                String[] declared = activity.getPackageManager().getPackageInfo(activity.getPackageName(), PackageManager.GET_PERMISSIONS).requestedPermissions;
                List<String> listed = declared == null ? java.util.Collections.emptyList() : Arrays.asList(declared);
                if (!listed.containsAll(Arrays.asList(required))) { call.finish(UNDECLARED); continue; }
                ArrayList<String> missing = new ArrayList<>();
                for (String name : required) {
                    if (activity.checkSelfPermission(name) != PackageManager.PERMISSION_GRANTED) missing.add(name);
                }
                if (missing.isEmpty()) { answer(call); continue; }
                active = call;
                activity.requestPermissions(missing.toArray(new String[0]), REQUEST_CODE);
            } catch (RuntimeException | PackageManager.NameNotFoundException error) {
                active = null;
                call.finish(FAILED);
            }
        }
    }

    private void answer(Call call) {
        asked().edit().putBoolean(call.permission, true).apply();
        call.finish(check(call.permission));
    }

    void result(int code) {
        if (code != REQUEST_CODE || active == null) return;
        if (activity.isFinishing() || activity.isDestroyed()) { close(); return; }
        Call call = active;
        active = null;
        try { answer(call); } catch (RuntimeException error) { call.finish(FAILED); }
        next();
    }

    void close() {
        closed = true;
        if (active != null) active.finish(CLOSED);
        active = null;
        while (!queue.isEmpty()) queue.remove().finish(CLOSED);
    }

    int openSettings() {
        if (closed) return CLOSED;
        activity.startActivity(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
            Uri.parse("package:" + activity.getPackageName())).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        return GRANTED;
    }
}
