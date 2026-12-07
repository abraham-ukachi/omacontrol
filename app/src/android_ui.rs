//! Fullscreen on the desktop page, through the NativeActivity: the phone follows the
//! device's rotation and the system bars (status and navigation) step out of the way,
//! so the host's screen can fill the phone's view entirely.
//!
//! `setSystemUiVisibility` is deprecated on newer Androids but still honored, and the
//! modern `WindowInsetsController` path needs API levels the app does not assume.

use jni::objects::{JObject, JValue};
use jni::JavaVM;

/// `ActivityInfo.SCREEN_ORIENTATION_FULL_SENSOR`: the page rotates with the device.
const ORIENTATION_FULL_SENSOR: i32 = 10;
/// `ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT`: everywhere else stays upright.
const ORIENTATION_SENSOR_PORTRAIT: i32 = 14;
/// IMMERSIVE_STICKY | LAYOUT_STABLE | LAYOUT_HIDE_NAVIGATION | LAYOUT_FULLSCREEN
/// | HIDE_NAVIGATION | FULLSCREEN.
const IMMERSIVE_STICKY_FLAGS: i32 = 0x1000 | 0x0400 | 0x0200 | 0x0008 | 0x0004 | 0x0002;

/// Enters (`on`) or leaves fullscreen: orientation follows the device, bars hide.
pub(crate) fn set_fullscreen(on: bool) {
    let ctx = ndk_context::android_context();
    let Ok(vm) = (unsafe { JavaVM::from_raw(ctx.vm().cast()) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread_permanently() else {
        return;
    };
    let result = (|| -> jni::errors::Result<()> {
        let activity = unsafe { JObject::from_raw(ctx.context().cast()) };
        env.call_method(
            &activity,
            "setRequestedOrientation",
            "(I)V",
            &[JValue::Int(if on {
                ORIENTATION_FULL_SENSOR
            } else {
                ORIENTATION_SENSOR_PORTRAIT
            })],
        )?;
        let window = env
            .call_method(&activity, "getWindow", "()Landroid/view/Window;", &[])?
            .l()?;
        let decor = env
            .call_method(&window, "getDecorView", "()Landroid/view/View;", &[])?
            .l()?;
        env.call_method(
            &decor,
            "setSystemUiVisibility",
            "(I)V",
            &[JValue::Int(if on { IMMERSIVE_STICKY_FLAGS } else { 0 })],
        )?;
        Ok(())
    })();
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    let _ = result;
}
