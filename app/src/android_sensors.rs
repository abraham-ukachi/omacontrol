//! The phone's gyroscope as an air mouse: raw angular velocities from
//! `android.hardware.SensorManager`, posted to Rust.
//!
//! A `SensorEventListener` has to be a Java class, so
//! `android/java/…/Sensors.java` is compiled into a dex by `build.rs` and loaded
//! here with an `InMemoryDexClassLoader`, the same way the speech recognizer is.

use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use jni::objects::{GlobalRef, JClass, JObject, JValue};
use jni::sys::{jfloat, jlong};
use jni::{JNIEnv, JavaVM, NativeMethod};

static DEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sensors-dex/classes.dex"));
static CLASS: OnceLock<GlobalRef> = OnceLock::new();

/// One gyroscope sample: the Android timestamp in nanoseconds and the angular
/// velocities (radians per second) about the screen's x and y axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Motion {
    pub timestamp: i64,
    /// Rotation about the screen's x axis; tilting the top edge turns it negative.
    pub x: f32,
    /// Rotation about the screen's y axis; rolling the right edge down turns it positive.
    pub y: f32,
}

type Sink = Box<dyn Fn(Motion) + Send>;
static SINK: Mutex<Option<Sink>> = Mutex::new(None);

/// Where samples go (the app accumulates them and feeds the desktop session).
pub(crate) fn set_sink(sink: impl Fn(Motion) + Send + 'static) {
    *SINK.lock().unwrap() = Some(Box::new(sink));
}

extern "system" fn event(mut env: JNIEnv, _class: JClass, timestamp: jlong, x: jfloat, y: jfloat) {
    if let Some(sink) = SINK.lock().unwrap().as_ref() {
        sink(Motion {
            timestamp,
            x,
            y,
        });
    }
}

fn jerr(error: impl std::fmt::Display) -> String {
    format!("air mouse: {error}")
}

fn vm() -> Result<JavaVM, String> {
    unsafe { JavaVM::from_raw(ndk_context::android_context().vm().cast()) }.map_err(jerr)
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

/// Loads `Sensors` from the embedded dex once, and registers its native callback.
fn class(env: &mut JNIEnv) -> Result<&'static GlobalRef, String> {
    if let Some(class) = CLASS.get() {
        return Ok(class);
    }
    let result = (|| -> jni::errors::Result<GlobalRef> {
        let buffer = unsafe { env.new_direct_byte_buffer(DEX.as_ptr() as *mut u8, DEX.len())? };
        let parent = env
            .call_method(context(), "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
            .l()?;
        let loader = env.new_object(
            "dalvik/system/InMemoryDexClassLoader",
            "(Ljava/nio/ByteBuffer;Ljava/lang/ClassLoader;)V",
            &[JValue::Object(&buffer), JValue::Object(&parent)],
        )?;
        let name = env.new_string("io.github.abraham_ukachi.omacontrol.Sensors")?;
        let class = env
            .call_method(
                &loader,
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                &[JValue::Object(&name)],
            )?
            .l()?;
        let class = JClass::from(class);
        env.register_native_methods(
            &class,
            &[NativeMethod {
                name: "event".into(),
                sig: "(JFF)V".into(),
                fn_ptr: event as *mut c_void,
            }],
        )?;
        env.new_global_ref(class)
    })();
    match result {
        Ok(global) => Ok(CLASS.get_or_init(|| global)),
        Err(error) => {
            clear_exception(env);
            Err(jerr(error))
        }
    }
}

/// Starts the gyroscope; an error names the problem (usually no sensor).
pub(crate) fn start() -> Result<(), String> {
    let vm = vm()?;
    let mut jenv = vm.attach_current_thread().map_err(jerr)?;
    let class = class(&mut jenv)?;
    let result = (|| {
        let class: &JClass = class.as_obj().into();
        jenv.call_static_method(
            class,
            "start",
            "(Landroid/content/Context;)Z",
            &[JValue::Object(&context())],
        )?
        .z()
    })();
    match result {
        Ok(true) => Ok(()),
        Ok(false) => Err("air mouse: this phone has no gyroscope".into()),
        Err(error) => {
            clear_exception(&mut jenv);
            Err(jerr(error))
        }
    }
}

/// Stops the gyroscope; samples stop arriving.
pub(crate) fn stop() {
    let Ok(vm) = vm() else { return };
    let Ok(mut jenv) = vm.attach_current_thread() else { return };
    let Ok(class) = class(&mut jenv) else { return };
    let result = (|| {
        let class: &JClass = class.as_obj().into();
        jenv.call_static_method(class, "stop", "()V", &[]).map(|_| ())
    })();
    if result.is_err() {
        clear_exception(&mut jenv);
    }
}
