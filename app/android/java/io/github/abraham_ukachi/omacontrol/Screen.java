package io.github.abraham_ukachi.omacontrol;

import android.app.Activity;
import android.content.pm.ActivityInfo;
import android.content.res.Configuration;
import android.hardware.SensorManager;
import android.os.Build;
import android.os.SystemClock;
import android.provider.Settings;
import android.util.Log;
import android.view.OrientationEventListener;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

/**
 * The desktop page's rotation and fullscreen.
 *
 * <p>Modes (what the Rust side asks for):
 * <ul>
 * <li>{@link #PORTRAIT}: every other page. Upright.</li>
 * <li>{@link #AUTO}: the desktop page. It turns with the phone when the system's
 * auto-rotate is on ({@code FULL_USER}, which honours the rotation lock). Some
 * builds (HyperOS on the POCO X6 Pro among them) were seen not to turn a
 * NativeActivity that asks for a sensor orientation at run time, so a watchdog
 * backs it up: while auto-rotate is on, the phone held sideways for a moment with
 * the window still upright asks for {@code SENSOR_LANDSCAPE} outright, and if the
 * window still stays upright, falls back to fixed {@code LANDSCAPE} or
 * {@code REVERSE_LANDSCAPE} matching the tilt. Held upright again, it goes back
 * to {@code FULL_USER}.</li>
 * <li>{@link #LANDSCAPE}: the rotate button. {@code SENSOR_LANDSCAPE}: landscape
 * (either way round) even with the rotation lock on, with the same fixed
 * {@code LANDSCAPE} / {@code REVERSE_LANDSCAPE} fallback if the window stays
 * upright.</li>
 * <li>{@link #DISMISSED}: fullscreen was left while sideways. Upright until the
 * phone is held upright, then back to {@link #AUTO}, so turning it sideways again
 * fills the phone again.</li>
 * </ul>
 *
 * <p>Everything that touches the window or its views runs on the activity's UI
 * thread: Slint's event loop runs on the native thread, and a view changed from
 * there throws {@code CalledFromWrongThreadException}.
 */
public final class Screen {
    public static final int KEEP = -2;
    public static final int PORTRAIT = 0;
    public static final int AUTO = 1;
    public static final int LANDSCAPE = 2;
    public static final int DISMISSED = 3;

    private static final String TAG = "OmaControl";
    /** How long the phone must stay sideways (or upright) before the watchdog acts. */
    private static final long SETTLE_MS = 700;

    private static int originalCutoutMode = -1;
    private static int mode = PORTRAIT;
    private static boolean watchdogForced = false;
    private static boolean fallbackTried = false;
    private static int lastSideOrientation = ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE;
    private static long requestedAt = 0;
    private static OrientationEventListener listener;
    /** Since when the phone has been held sideways / upright (0: it isn't). */
    private static long sidewaysSince = 0;
    private static long uprightSince = 0;

    public static void apply(final Activity activity, final boolean immersive, final int newMode) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    if (newMode != KEEP) {
                        setMode(activity, newMode);
                    }
                    bars(activity, immersive);
                } catch (Throwable error) {
                    Log.w(TAG, "screen: " + error);
                }
            }
        });
    }

    private static boolean autoRotate(Activity activity) {
        try {
            return Settings.System.getInt(activity.getContentResolver(),
                    Settings.System.ACCELEROMETER_ROTATION, 0) == 1;
        } catch (Throwable error) {
            return false;
        }
    }

    private static boolean windowLandscape(Activity activity) {
        return activity.getResources().getConfiguration().orientation
                == Configuration.ORIENTATION_LANDSCAPE;
    }

    private static void request(Activity activity, int orientation, String why) {
        activity.setRequestedOrientation(orientation);
        Log.i(TAG, "screen: " + why + " -> requested " + orientation + " (now "
                + activity.getRequestedOrientation() + ", auto-rotate "
                + autoRotate(activity) + ", window "
                + (windowLandscape(activity) ? "landscape" : "portrait") + ")");
    }

    private static void setMode(Activity activity, int newMode) {
        mode = newMode;
        watchdogForced = false;
        fallbackTried = false;
        requestedAt = SystemClock.uptimeMillis();
        sidewaysSince = 0;
        uprightSince = 0;
        switch (newMode) {
            case AUTO:
                request(activity, ActivityInfo.SCREEN_ORIENTATION_FULL_USER, "auto");
                listen(activity, true);
                break;
            case LANDSCAPE:
                request(activity, ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE, "landscape");
                listen(activity, true);
                break;
            case DISMISSED:
                request(activity, ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT, "dismissed");
                listen(activity, true);
                break;
            default:
                mode = PORTRAIT;
                request(activity, ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT, "portrait");
                listen(activity, false);
                break;
        }
    }

    private static void listen(final Activity activity, boolean on) {
        if (!on) {
            if (listener != null) {
                listener.disable();
            }
            return;
        }
        if (listener == null) {
            listener = new OrientationEventListener(activity, SensorManager.SENSOR_DELAY_NORMAL) {
                @Override
                public void onOrientationChanged(int degrees) {
                    try {
                        tilted(activity, degrees);
                    } catch (Throwable error) {
                        Log.w(TAG, "screen watchdog: " + error);
                    }
                }
            };
        }
        if (listener.canDetectOrientation()) {
            listener.enable();
        }
    }

    /** The phone's tilt, from the accelerometer, on the UI thread. */
    private static void tilted(Activity activity, int degrees) {
        if (degrees == OrientationEventListener.ORIENTATION_UNKNOWN) {
            return;
        }
        boolean sidewaysRight = degrees > 60 && degrees < 120;
        boolean sidewaysLeft = degrees > 240 && degrees < 300;
        boolean sideways = sidewaysRight || sidewaysLeft;
        boolean upright = degrees < 30 || degrees > 330 || (degrees > 150 && degrees < 210);
        // Android degrees increase clockwise: 90 is right-side down (REVERSE_LANDSCAPE),
        // 270 is left-side down (LANDSCAPE).
        if (sidewaysRight) {
            lastSideOrientation = ActivityInfo.SCREEN_ORIENTATION_REVERSE_LANDSCAPE;
        } else if (sidewaysLeft) {
            lastSideOrientation = ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE;
        }
        long now = SystemClock.uptimeMillis();
        sidewaysSince = sideways ? (sidewaysSince == 0 ? now : sidewaysSince) : 0;
        uprightSince = upright ? (uprightSince == 0 ? now : uprightSince) : 0;
        if (mode == DISMISSED) {
            if (uprightSince != 0 && now - uprightSince >= SETTLE_MS) {
                setMode(activity, AUTO);
            }
            return;
        }
        if (mode == LANDSCAPE) {
            if (!windowLandscape(activity) && !fallbackTried && now - requestedAt >= SETTLE_MS) {
                fallbackTried = true;
                requestedAt = now;
                request(activity, lastSideOrientation, "landscape fallback");
            } else if (fallbackTried && sideways
                    && activity.getRequestedOrientation() != lastSideOrientation) {
                request(activity, lastSideOrientation, "landscape flip");
            }
            return;
        }
        if (mode != AUTO) {
            return;
        }
        boolean auto = autoRotate(activity);
        if (!watchdogForced && auto && sidewaysSince != 0 && now - sidewaysSince >= SETTLE_MS
                && !windowLandscape(activity)) {
            watchdogForced = true;
            fallbackTried = false;
            requestedAt = now;
            request(activity, ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE, "watchdog: sideways");
        } else if (watchdogForced && !fallbackTried && auto && sideways
                && !windowLandscape(activity) && now - requestedAt >= SETTLE_MS) {
            fallbackTried = true;
            requestedAt = now;
            request(activity, lastSideOrientation, "watchdog: fixed landscape");
        } else if (watchdogForced && ((uprightSince != 0 && now - uprightSince >= SETTLE_MS) || !auto)) {
            watchdogForced = false;
            fallbackTried = false;
            requestedAt = now;
            request(activity, ActivityInfo.SCREEN_ORIENTATION_FULL_USER, "watchdog: upright");
        }
    }

    /** Hides (immersive sticky) or shows the status and navigation bars. */
    private static void bars(Activity activity, boolean immersive) {
        Window window = activity.getWindow();
        if (Build.VERSION.SDK_INT >= 28) {
            // Draw into the notch's side in landscape too, so the black bars around the
            // laptop's screen are ours and not a system letterbox.
            WindowManager.LayoutParams params = window.getAttributes();
            if (originalCutoutMode < 0) {
                originalCutoutMode = params.layoutInDisplayCutoutMode;
            }
            int cutout = immersive
                    ? (Build.VERSION.SDK_INT >= 30 ? 3 /* ALWAYS */ : 1 /* SHORT_EDGES */)
                    : originalCutoutMode;
            if (params.layoutInDisplayCutoutMode != cutout) {
                params.layoutInDisplayCutoutMode = cutout;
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
    }
}
