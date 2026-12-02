package dev.plico;

import java.util.Arrays;

/** SDK-dependent permission names at the two runtime policy transitions. */
public final class PermissionNamesTest {
    private static void expect(String key, int api, String... names) {
        for (int i = 0; i < names.length; i++) names[i] = "android.permission." + names[i];
        if (!Arrays.equals(PlicoPermissions.names(key, api), names)) throw new AssertionError(key + " " + api);
    }
    public static void main(String[] args) {
        expect("camera", 28, "CAMERA");
        expect("microphone", 28, "RECORD_AUDIO");
        expect("contacts", 28, "READ_CONTACTS");
        expect("calendars", 28, "READ_CALENDAR", "WRITE_CALENDAR");
        expect("location", 28, "ACCESS_FINE_LOCATION", "ACCESS_COARSE_LOCATION");
        expect("photos", 32, "READ_EXTERNAL_STORAGE");
        expect("photos", 33, "READ_MEDIA_IMAGES");
        expect("bluetooth", 30);
        expect("bluetooth", 31, "BLUETOOTH_CONNECT");
        expect("notifications", 32);
        expect("notifications", 33, "POST_NOTIFICATIONS");
        if (PlicoPermissions.names("accessibility", 35) != null) throw new AssertionError("unsupported");
    }
}
