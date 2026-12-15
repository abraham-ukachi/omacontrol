package io.github.abraham_ukachi.omacontrol;

import android.app.Activity;
import android.os.Build;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

/**
 * The desktop page's fullscreen: which way the activity may turn, and whether the
 * status and navigation bars step aside (immersive sticky: a swipe from an edge shows
 * them for a moment, then they hide again).
 *
 * Everything that touches the window or its views runs on the activity's UI thread:
 * Slint's event loop runs on the native thread, and a view changed from there throws
 * CalledFromWrongThreadException (which is why the bars never hid before).
 */
public final class Screen {
    /** Leave the requested orientation as it is. */
    public static final int KEEP = -2;

    private static int originalCutoutMode = -1;

    public static void apply(final Activity activity, final boolean immersive, final int orientation) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    if (orientation != KEEP) {
                        activity.setRequestedOrientation(orientation);
                    }
                    Window window = activity.getWindow();
                    if (Build.VERSION.SDK_INT >= 28) {
                        // Draw into the notch's side in landscape too, so the black bars
                        // around the laptop's screen are ours and not a system letterbox.
                        WindowManager.LayoutParams params = window.getAttributes();
                        if (originalCutoutMode < 0) {
                            originalCutoutMode = params.layoutInDisplayCutoutMode;
                        }
                        int mode = immersive
                                ? (Build.VERSION.SDK_INT >= 30 ? 3 /* ALWAYS */ : 1 /* SHORT_EDGES */)
                                : originalCutoutMode;
                        if (params.layoutInDisplayCutoutMode != mode) {
                            params.layoutInDisplayCutoutMode = mode;
                            window.setAttributes(params);
                        }
                    }
                    if (Build.VERSION.SDK_INT >= 30) {
                        WindowInsetsController controller = window.getInsetsController();
                        if (controller != null) {
                            int bars = WindowInsets.Type.statusBars() | WindowInsets.Type.navigationBars();
                            if (immersive) {
                                controller.setSystemBarsBehavior(
                                        WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                                controller.hide(bars);
                            } else {
                                controller.show(bars);
                            }
                        }
                    } else {
                        View decor = window.getDecorView();
                        int flags = View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                                | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                                | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                                | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                                | View.SYSTEM_UI_FLAG_FULLSCREEN;
                        decor.setSystemUiVisibility(immersive ? flags : 0);
                    }
                } catch (Throwable error) {
                    android.util.Log.w("OmaControl", "fullscreen: " + error);
                }
            }
        });
    }
}
