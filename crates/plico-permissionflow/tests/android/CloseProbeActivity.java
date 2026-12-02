package dev.plico;

import android.os.Handler;
import android.os.Looper;

/** Finish the requesting Activity while Android's modal permission dialog owns focus. */
public final class CloseProbeActivity extends PlicoActivity {
    @Override protected void onPause() {
        super.onPause();
        new Handler(Looper.getMainLooper()).postDelayed(this::finishAndRemoveTask, 350);
    }
}
