//! The desktop page's fullscreen and rotation, through the NativeActivity.
//!
//! Rotation is asked for from the UI side when the desktop page shows (and again on
//! every return to it), not only when a fresh session opens, and `Screen.java` backs
//! the request with a sensor watchdog (see its docs).
//!
//! The work happens in `android/java/…/Screen.java` (compiled into a dex by `build.rs`
//! and loaded here with an `InMemoryDexClassLoader`, like the sensors): it posts to the
//! activity's UI thread. Calling `View.setSystemUiVisibility` straight from Slint's
//! native thread, as earlier releases did, threw `CalledFromWrongThreadException`
//! (swallowed), so the bars never hid and fullscreen kept the status and navigation
//! bars' room.

use std::sync::OnceLock;

use jni::objects::{GlobalRef, JClass, JObject, JValue};
use jni::{JNIEnv, JavaVM};

static DEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/screen-dex/classes.dex"));
static CLASS: OnceLock<GlobalRef> = OnceLock::new();

/// `Screen.KEEP`: leave the rotation mode as it is.
const MODE_KEEP: i32 = -2;

/// Which way the activity may turn (`Screen`'s modes, see `Screen.java`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rotation {
    /// Upright: every page but the desktop.
    Portrait,
    /// The desktop page: turns with the phone when auto-rotate is on (with a sensor
    /// watchdog for builds that ignore the request).
    Auto,
    /// The rotate button: landscape even with the rotation lock on.
    Landscape,
    /// Fullscreen was left while sideways: upright until the phone is held upright,
    /// then [`Rotation::Auto`] again.
    Dismissed,
    /// Leave it as it is.
    Keep,
}

impl Rotation {
    fn mode(self) -> i32 {
        match self {
            Rotation::Portrait => 0,
            Rotation::Auto => 1,
            Rotation::Landscape => 2,
            Rotation::Dismissed => 3,
            Rotation::Keep => MODE_KEEP,
        }
    }
}

fn context<'a>() -> JObject<'a> {
    unsafe { JObject::from_raw(ndk_context::android_context().context().cast()) }
}

fn clear_exception(env: &mut JNIEnv) {
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
}

fn class(env: &mut JNIEnv) -> jni::errors::Result<&'static GlobalRef> {
    if let Some(class) = CLASS.get() {
        return Ok(class);
    }
    let buffer = unsafe { env.new_direct_byte_buffer(DEX.as_ptr() as *mut u8, DEX.len())? };
    let parent = env
        .call_method(context(), "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let loader = env.new_object(
        "dalvik/system/InMemoryDexClassLoader",
        "(Ljava/nio/ByteBuffer;Ljava/lang/ClassLoader;)V",
        &[JValue::Object(&buffer), JValue::Object(&parent)],
    )?;
    let name = env.new_string("io.github.abraham_ukachi.omacontrol.Screen")?;
    let class = env
        .call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&name)],
        )?
        .l()?;
    let global = env.new_global_ref(class)?;
    Ok(CLASS.get_or_init(|| global))
}

/// Hides (`immersive`) or shows the system bars and sets which way the activity may
/// turn. Safe from any thread: the Java side posts to the UI thread.
pub(crate) fn apply(immersive: bool, rotation: Rotation) {
    let ctx = ndk_context::android_context();
    let Ok(vm) = (unsafe { JavaVM::from_raw(ctx.vm().cast()) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };
    let orientation = rotation.mode();
    let result = (|| -> jni::errors::Result<()> {
        let class = class(&mut env)?;
        let class: &JClass = class.as_obj().into();
        env.call_static_method(
            class,
            "apply",
            "(Landroid/app/Activity;ZI)V",
            &[
                JValue::Object(&context()),
                JValue::Bool(immersive.into()),
                JValue::Int(orientation),
            ],
        )?;
        Ok(())
    })();
    if result.is_err() {
        clear_exception(&mut env);
        log::warn!("fullscreen: {result:?}");
    }
}

/// The last bars state asked for, so a rotation change keeps it.
static IMMERSIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Hides or shows the system bars, keeping the rotation.
pub(crate) fn set_immersive(on: bool) {
    IMMERSIVE.store(on, std::sync::atomic::Ordering::Relaxed);
    apply(on, Rotation::Keep);
}

/// Sets which way the activity may turn, keeping the bars as they are.
pub(crate) fn set_rotation(rotation: Rotation) {
    apply(IMMERSIVE.load(std::sync::atomic::Ordering::Relaxed), rotation);
}

/// Leaving the desktop page: bars back, upright again.
pub(crate) fn reset() {
    IMMERSIVE.store(false, std::sync::atomic::Ordering::Relaxed);
    apply(false, Rotation::Portrait);
}
