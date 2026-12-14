package io.github.abraham_ukachi.omacontrol;

import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;

import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * App updates on Android: the "update available" notification, and handing a downloaded,
 * already verified APK to the system installer through a PackageInstaller session (no
 * FileProvider needed). The installer's answer comes back through a broadcast this class
 * registers at run time and is posted to the Rust side.
 */
public final class Updates {
    private static final String CHANNEL = "updates";
    private static final int NOTIFICATION = 1;
    private static final String ACTION = "io.github.abraham_ukachi.omacontrol.INSTALL_STATUS";
    private static BroadcastReceiver receiver;

    /** The installer's status (PackageInstaller.STATUS_*) and its message. */
    public static native void installStatus(int status, String message);

    public static boolean canNotify(Context context) {
        if (Build.VERSION.SDK_INT >= 33
                && context.checkSelfPermission("android.permission.POST_NOTIFICATIONS")
                        != PackageManager.PERMISSION_GRANTED) {
            return false;
        }
        NotificationManager manager =
                (NotificationManager) context.getSystemService(Context.NOTIFICATION_SERVICE);
        return manager != null && manager.areNotificationsEnabled();
    }

    /** Asks for the notification permission (Android 13+); the answer is not awaited. */
    public static void askNotifications(Context context) {
        if (Build.VERSION.SDK_INT >= 33 && context instanceof Activity) {
            ((Activity) context).requestPermissions(
                    new String[] {"android.permission.POST_NOTIFICATIONS"}, 4382);
        }
    }

    public static void notify(Context context, String title, String text, String channelName) {
        try {
            NotificationManager manager =
                    (NotificationManager) context.getSystemService(Context.NOTIFICATION_SERVICE);
            if (manager == null || !canNotify(context)) {
                return;
            }
            manager.createNotificationChannel(
                    new NotificationChannel(CHANNEL, channelName, NotificationManager.IMPORTANCE_DEFAULT));
            Notification.Builder builder = new Notification.Builder(context, CHANNEL)
                    .setSmallIcon(android.R.drawable.stat_sys_download_done)
                    .setContentTitle(title)
                    .setContentText(text)
                    .setAutoCancel(true);
            Intent launch = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName());
            if (launch != null) {
                builder.setContentIntent(PendingIntent.getActivity(
                        context, 0, launch, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
            }
            manager.notify(NOTIFICATION, builder.build());
        } catch (RuntimeException e) {
            // A notification is a courtesy: the in-app prompt already says it.
        }
    }

    /** Whether "Install unknown apps" is allowed for OmaControl. */
    public static boolean canInstall(Context context) {
        return context.getPackageManager().canRequestPackageInstalls();
    }

    /** Opens Settings › Install unknown apps › OmaControl. */
    public static void openInstallSettings(Context context) {
        Intent intent = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:" + context.getPackageName()));
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        context.startActivity(intent);
    }

    /**
     * Streams the APK at `path` into an installer session and commits it; Android then asks
     * the user to confirm. Returns null when the session was committed, else the error.
     */
    public static String install(Context context, String path) {
        PackageInstaller.Session session = null;
        try {
            Context app = context.getApplicationContext();
            File apk = new File(path);
            PackageInstaller installer = app.getPackageManager().getPackageInstaller();
            PackageInstaller.SessionParams params =
                    new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            params.setAppPackageName(app.getPackageName());
            params.setSize(apk.length());
            int id = installer.createSession(params);
            session = installer.openSession(id);
            InputStream in = new FileInputStream(apk);
            OutputStream out = session.openWrite("omacontrol.apk", 0, apk.length());
            try {
                byte[] buffer = new byte[64 * 1024];
                int n;
                while ((n = in.read(buffer)) > 0) {
                    out.write(buffer, 0, n);
                }
                session.fsync(out);
            } finally {
                out.close();
                in.close();
            }
            register(app);
            Intent intent = new Intent(ACTION).setPackage(app.getPackageName());
            int flags = PendingIntent.FLAG_UPDATE_CURRENT;
            if (Build.VERSION.SDK_INT >= 31) {
                // The installer fills in the status extras, so the intent has to be mutable
                // (and explicit, which setPackage makes it).
                flags |= PendingIntent.FLAG_MUTABLE;
            }
            PendingIntent sender = PendingIntent.getBroadcast(app, id, intent, flags);
            session.commit(sender.getIntentSender());
            session.close();
            session = null;
            return null;
        } catch (Exception e) {
            if (session != null) {
                session.abandon();
            }
            return e.getClass().getSimpleName() + ": " + e.getMessage();
        }
    }

    private static synchronized void register(Context app) {
        if (receiver != null) {
            return;
        }
        receiver = new BroadcastReceiver() {
            @Override
            public void onReceive(Context context, Intent intent) {
                int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
                if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                    Intent confirm = (Intent) intent.getParcelableExtra(Intent.EXTRA_INTENT);
                    if (confirm != null) {
                        confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                        context.startActivity(confirm);
                    }
                    return;
                }
                installStatus(status, intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
            }
        };
        IntentFilter filter = new IntentFilter(ACTION);
        if (Build.VERSION.SDK_INT >= 33) {
            app.registerReceiver(receiver, filter, Context.RECEIVER_NOT_EXPORTED);
        } else {
            app.registerReceiver(receiver, filter);
        }
    }
}
