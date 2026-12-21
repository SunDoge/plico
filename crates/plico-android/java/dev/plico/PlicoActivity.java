package dev.plico;

import android.app.NativeActivity;
import android.content.Context;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.database.ContentObserver;
import android.provider.Settings;
import android.view.HapticFeedbackConstants;
import android.text.Editable;
import android.text.Selection;
import android.view.View;
import android.view.ViewGroup;
import android.view.inputmethod.*;
import android.widget.FrameLayout;

/** The surface keeps rendering Plico; this non-drawing view serves Android's IME. */
public class PlicoActivity extends NativeActivity {
    private final PlicoPermissions permissions = new PlicoPermissions(this);

    public int plicoCheckPermission(String permission) { return permissions.check(permission); }
    public PlicoPermissions.Call plicoRequestPermission(String permission) { return permissions.request(permission); }
    public int plicoOpenPermissionSettings() { return permissions.openSettings(); }

    @Override public void onRequestPermissionsResult(int code, String[] names, int[] results) {
        super.onRequestPermissionsResult(code, names, results);
        permissions.result(code);
    }

    /** Keep transparent system bars legible when the app changes its surface color. */
    public void plicoSystemBarIcons(boolean dark) {
        runOnUiThread(() -> {
            if (Build.VERSION.SDK_INT >= 30) {
                android.view.WindowInsetsController controller = getWindow().getInsetsController();
                if (controller == null) return;
                int mask = android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                         | android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                controller.setSystemBarsAppearance(dark ? mask : 0, mask);
            } else {
                View decor = getWindow().getDecorView();
                int mask = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
                int flags = decor.getSystemUiVisibility();
                decor.setSystemUiVisibility(dark ? flags | mask : flags & ~mask);
            }
        });
    }

    private long activityToken;
    private Runnable removeBack;
    private ContentObserver motionObserver;
    private static native void reducedMotion(long token, boolean reduced);
    private static native void backGesture(long token, int phase, float progress);
    private static native boolean requestBack(long token);
    private static native void safeArea(long token, int top, int right, int bottom, int left);
    private Editor editor;
    private View surfaceFocus;
    private long session;
    private String initial;
    private int cursor, anchor, type;
    private static native void edit(long session, int kind, String text, int before, int after);

    @Override public void onCreate(Bundle state) {
        try {
            Bundle metadata = getPackageManager().getActivityInfo(getComponentName(),
                    PackageManager.GET_META_DATA).metaData;
            System.loadLibrary(metadata.getString("android.app.lib_name"));
        } catch (PackageManager.NameNotFoundException e) { throw new IllegalStateException(e); }
        super.onCreate(state);
        editor = new Editor(this);
        editor.setFocusableInTouchMode(true);
        editor.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        addContentView(editor, new FrameLayout.LayoutParams(1, 1));
    }

    public void plicoInstallEvents(long token) {
        runOnUiThread(() -> {
            if (isDestroyed()) return;
            activityToken = token;
            if (motionObserver == null) {
                motionObserver = new ContentObserver(new android.os.Handler(getMainLooper())) {
                    @Override public void onChange(boolean selfChange) { reportMotionPreference(); }
                };
                getContentResolver().registerContentObserver(
                        Settings.Global.getUriFor(Settings.Global.ANIMATOR_DURATION_SCALE), false, motionObserver);
            }
            reportMotionPreference();
            if (Build.VERSION.SDK_INT >= 30) Api30.observeInsets(this);
            if (Build.VERSION.SDK_INT >= 33 && removeBack == null) {
                removeBack = Build.VERSION.SDK_INT >= 34 ? Api34.register(this) : Api33.register(this);
            }
        });
    }

    private void reportMotionPreference() {
        reducedMotion(activityToken, Settings.Global.getFloat(getContentResolver(),
                Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f);
    }

    private void commitBack() {
        if (!requestBack(activityToken)) moveTaskToBack(true);
    }

    @Override public void onBackPressed() { commitBack(); }

    @Override protected void onDestroy() {
        permissions.close();
        if (removeBack != null) removeBack.run();
        if (motionObserver != null) getContentResolver().unregisterContentObserver(motionObserver);
        activityToken = 0;
        super.onDestroy();
    }

    private static final class Api30 {
        static void observeInsets(PlicoActivity activity) {
            View decor = activity.getWindow().getDecorView();
            // Observe the root's unconsumed values without replacing its insets listener.
            decor.getViewTreeObserver().addOnGlobalLayoutListener(new android.view.ViewTreeObserver.OnGlobalLayoutListener() {
                android.graphics.Insets previous;
                @Override public void onGlobalLayout() {
                    android.view.WindowInsets insets = decor.getRootWindowInsets();
                    if (insets == null) return;
                    android.graphics.Insets edges = insets.getInsets(android.view.WindowInsets.Type.systemBars()
                            | android.view.WindowInsets.Type.displayCutout() | android.view.WindowInsets.Type.ime());
                    if (!edges.equals(previous)) {
                        previous = edges;
                        safeArea(activity.activityToken, edges.top, edges.right, edges.bottom, edges.left);
                    }
                }
            });
            decor.requestLayout();
        }
    }

    private static final class Api34 {
        static Runnable register(PlicoActivity activity) {
            android.window.OnBackAnimationCallback callback = new android.window.OnBackAnimationCallback() {
                @Override public void onBackStarted(android.window.BackEvent event) {
                    backGesture(activity.activityToken, 0, 0);
                }
                @Override public void onBackProgressed(android.window.BackEvent event) {
                    backGesture(activity.activityToken, 1, event.getProgress());
                }
                @Override public void onBackCancelled() { backGesture(activity.activityToken, 2, 0); }
                @Override public void onBackInvoked() { activity.commitBack(); }
            };
            android.window.OnBackInvokedDispatcher dispatcher = activity.getOnBackInvokedDispatcher();
            dispatcher.registerOnBackInvokedCallback(android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, callback);
            return () -> dispatcher.unregisterOnBackInvokedCallback(callback);
        }
    }

    private static final class Api33 {
        static Runnable register(PlicoActivity activity) {
            android.window.OnBackInvokedDispatcher dispatcher = activity.getOnBackInvokedDispatcher();
            android.window.OnBackInvokedCallback callback = activity::commitBack;
            dispatcher.registerOnBackInvokedCallback(
                    android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, callback);
            return () -> dispatcher.unregisterOnBackInvokedCallback(callback);
        }
    }

    // MyGO HostImpl.kt haptic (MIT, 2b2ff53d). View dispatch honors system preferences.
    public void plicoHaptic(String kind) {
        runOnUiThread(() -> {
            if (isFinishing() || isDestroyed()) return;
            int feedback;
            switch (kind) {
                case "selection": feedback = HapticFeedbackConstants.CLOCK_TICK; break;
                case "light": feedback = HapticFeedbackConstants.KEYBOARD_TAP; break;
                case "medium": feedback = HapticFeedbackConstants.CONTEXT_CLICK; break;
                case "heavy": feedback = HapticFeedbackConstants.LONG_PRESS; break;
                case "success": feedback = Build.VERSION.SDK_INT >= 30
                        ? HapticFeedbackConstants.CONFIRM : HapticFeedbackConstants.VIRTUAL_KEY; break;
                case "warning":
                case "error": feedback = Build.VERSION.SDK_INT >= 30
                        ? HapticFeedbackConstants.REJECT : HapticFeedbackConstants.LONG_PRESS; break;
                default: return;
            }
            getWindow().getDecorView().performHapticFeedback(feedback);
        });
    }

    public void plicoEditor(long id, String text, int caret, int mark, int inputType) {
        runOnUiThread(() -> {
            if (isFinishing() || editor == null) return;
            InputMethodManager im = getSystemService(InputMethodManager.class);
            if (session == 0 && id != 0) surfaceFocus = getCurrentFocus();
            session = id;
            initial = text;
            cursor = caret;
            anchor = mark;
            type = inputType;
            if (id == 0) {
                im.hideSoftInputFromWindow(editor.getWindowToken(), 0);
                editor.clearFocus();
                if (surfaceFocus != null) surfaceFocus.requestFocus();
                surfaceFocus = null;
            } else {
                editor.requestFocus();
                im.restartInput(editor);
                im.showSoftInput(editor, InputMethodManager.SHOW_IMPLICIT);
            }
        });
    }

    private final class Editor extends View {
        Editor(Context context) { super(context); }
        @Override public boolean onCheckIsTextEditor() { return session != 0; }
        @Override public InputConnection onCreateInputConnection(EditorInfo info) {
            if (session == 0) return null;
            final long id = session;
            info.inputType = type;
            info.imeOptions = EditorInfo.IME_FLAG_NO_EXTRACT_UI;
            info.initialSelStart = anchor;
            info.initialSelEnd = cursor;
            BaseInputConnection connection = new BaseInputConnection(this, true) {
                private String composing = "";
                @Override public boolean setComposingText(CharSequence s, int pos) {
                    if (id != session) return false;
                    composing = s.toString();
                    edit(id, 0, composing, 0, 0);
                    return super.setComposingText(s, pos);
                }
                @Override public boolean commitText(CharSequence s, int pos) {
                    if (id != session) return false;
                    composing = "";
                    edit(id, 1, s.toString(), 0, 0);
                    return super.commitText(s, pos);
                }
                @Override public boolean finishComposingText() {
                    if (id == session && !composing.isEmpty()) edit(id, 1, composing, 0, 0);
                    composing = "";
                    return super.finishComposingText();
                }
                @Override public boolean deleteSurroundingText(int before, int after) {
                    if (id != session) return false;
                    int b = getTextBeforeCursor(before, 0).toString().getBytes(java.nio.charset.StandardCharsets.UTF_8).length;
                    int a = getTextAfterCursor(after, 0).toString().getBytes(java.nio.charset.StandardCharsets.UTF_8).length;
                    edit(id, 2, "", b, a);
                    return super.deleteSurroundingText(before, after);
                }
            };
            Editable buffer = connection.getEditable();
            buffer.replace(0, buffer.length(), initial);
            Selection.setSelection(buffer, anchor, cursor);
            return connection;
        }
    }
}
