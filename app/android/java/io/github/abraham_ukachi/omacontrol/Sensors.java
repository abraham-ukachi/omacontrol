package io.github.abraham_ukachi.omacontrol;

import android.content.Context;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;

/**
 * The phone's gyroscope as an air mouse: raw angular velocities about the screen's
 * x and y axes, posted to the Rust side with the sensor's own timestamp.
 */
public final class Sensors {
    private static SensorManager manager;
    private static Listener listener;

    public static native void event(long timestamp, float x, float y);

    public static boolean start(Context context) {
        manager = (SensorManager) context.getSystemService(Context.SENSOR_SERVICE);
        if (manager == null) {
            return false;
        }
        Sensor gyro = manager.getDefaultSensor(Sensor.TYPE_GYROSCOPE);
        if (gyro == null) {
            return false;
        }
        listener = new Listener();
        return manager.registerListener(listener, gyro, SensorManager.SENSOR_DELAY_GAME);
    }

    public static void stop() {
        if (manager != null && listener != null) {
            manager.unregisterListener(listener);
            listener = null;
        }
    }

    private static final class Listener implements SensorEventListener {
        @Override
        public void onSensorChanged(SensorEvent e) {
            // values[0]: rotation about the screen's x axis (tilting the top edge),
            // values[1]: about its y axis (rolling the right edge). A dead zone keeps
            // a still hand still.
            float x = Math.abs(e.values[0]) < 0.12f ? 0f : e.values[0];
            float y = Math.abs(e.values[1]) < 0.12f ? 0f : e.values[1];
            event(e.timestamp, x, y);
        }

        @Override
        public void onAccuracyChanged(Sensor sensor, int accuracy) {}
    }
}
