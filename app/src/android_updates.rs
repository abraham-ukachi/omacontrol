//! Android's side of app updates, through `android/java/…/Updates.java` (compiled to a dex by
//! `build.rs` and loaded with an `InMemoryDexClassLoader`, like the sensors and the speech
//! recognizer): the "update available" notification and its permission, the "Install unknown
//! apps" check, and handing a verified APK to the system installer.
//!
//! The release APK is signed with the same permanent key as the installed one, so Android
//! upgrades in place and keeps the app's data.

use std::ffi::c_void;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::jint;
use jni::{JNIEnv, JavaVM, NativeMethod};

static DEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/updates-dex/classes.dex"));
static CLASS: OnceLock<GlobalRef> = OnceLock::new();

/// What the system installer said about a committed session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    /// Installed (the app is usually replaced before this arrives).
    Done,
    /// The user said no in the installer's dialog.
    Cancelled,
    Failed,
}

type Sink = Box<dyn Fn(Status, String) + Send>;
static SINK: Mutex<Option<Sink>> = Mutex::new(None);

/// Where the installer's answers go.
pub(crate) fn set_status_sink(sink: impl Fn(Status, String) + Send + 'static) {
    *SINK.lock().unwrap() = Some(Box::new(sink));
}

// PackageInstaller.STATUS_SUCCESS and STATUS_FAILURE_ABORTED.
const STATUS_SUCCESS: jint = 0;
const STATUS_FAILURE_ABORTED: jint = 3;

extern "system" fn install_status(mut env: JNIEnv, _class: JClass, status: jint, message: JString) {
    let message = if message.is_null() {
        String::new()
    } else {
        env.get_string(&message).map(String::from).unwrap_or_default()
    };
    let status = match status {
        STATUS_SUCCESS => Status::Done,
        STATUS_FAILURE_ABORTED => Status::Cancelled,
        _ => Status::Failed,
    };
    let message = if message.is_empty() { format!("installer status {status:?}") } else { message };
    if let Some(sink) = SINK.lock().unwrap().as_ref() {
        sink(status, message);
    }
}

fn jerr(error: impl std::fmt::Display) -> String {
    format!("update: {error}")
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

/// Loads `Updates` from the embedded dex once, and registers its native callback.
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
        let name = env.new_string("io.github.abraham_ukachi.omacontrol.Updates")?;
        let class = env
            .call_method(&loader, "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;", &[JValue::Object(&name)])?
            .l()?;
        let class = JClass::from(class);
        env.register_native_methods(
            &class,
            &[NativeMethod {
                name: "installStatus".into(),
                sig: "(ILjava/lang/String;)V".into(),
                fn_ptr: install_status as *mut c_void,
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

/// Runs `call` with the JNI env and the `Updates` class, clearing any Java exception.
fn with_class<T>(call: impl FnOnce(&mut JNIEnv, &JClass) -> jni::errors::Result<T>) -> Result<T, String> {
    let vm = vm()?;
    let mut env = vm.attach_current_thread().map_err(jerr)?;
    let class = class(&mut env)?;
    let class: &JClass = class.as_obj().into();
    let result = call(&mut env, class);
    if result.is_err() {
        clear_exception(&mut env);
    }
    result.map_err(jerr)
}

/// Whether a notification would show (permission granted and notifications on).
pub(crate) fn can_notify() -> bool {
    with_class(|env, class| {
        env.call_static_method(class, "canNotify", "(Landroid/content/Context;)Z", &[JValue::Object(&context())])?
            .z()
    })
    .unwrap_or(false)
}

/// Asks for POST_NOTIFICATIONS (Android 13+; older versions grant it at install).
pub(crate) fn ask_notifications() {
    let _ = with_class(|env, class| {
        env.call_static_method(class, "askNotifications", "(Landroid/content/Context;)V", &[JValue::Object(&context())])
            .map(|_| ())
    });
}

/// Posts "OmaControl X is available"; tapping it opens the app.
pub(crate) fn notify(title: &str, text: &str, channel_name: &str) {
    let result = with_class(|env, class| {
        let (title, text, channel) = (env.new_string(title)?, env.new_string(text)?, env.new_string(channel_name)?);
        env.call_static_method(
            class,
            "notify",
            "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
            &[JValue::Object(&context()), JValue::Object(&title), JValue::Object(&text), JValue::Object(&channel)],
        )
        .map(|_| ())
    });
    if let Err(error) = result {
        log::info!("{error}");
    }
}

/// Whether OmaControl may install apps ("Install unknown apps").
pub(crate) fn can_install() -> bool {
    with_class(|env, class| {
        env.call_static_method(class, "canInstall", "(Landroid/content/Context;)Z", &[JValue::Object(&context())])?
            .z()
    })
    .unwrap_or(false)
}

/// Opens the "Install unknown apps" switch for OmaControl.
pub(crate) fn open_install_settings() {
    let _ = with_class(|env, class| {
        env.call_static_method(class, "openInstallSettings", "(Landroid/content/Context;)V", &[JValue::Object(&context())])
            .map(|_| ())
    });
}

/// Hands the verified APK to the system installer, which then asks the user to confirm.
pub(crate) fn install(apk: &Path) -> Result<(), String> {
    let path = apk.to_string_lossy().into_owned();
    let error = with_class(|env, class| {
        let path = env.new_string(&path)?;
        let value = env
            .call_static_method(
                class,
                "install",
                "(Landroid/content/Context;Ljava/lang/String;)Ljava/lang/String;",
                &[JValue::Object(&context()), JValue::Object(&path)],
            )?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        let value = JString::from(value);
        let text: String = env.get_string(&value)?.into();
        Ok(Some(text))
    })?;
    match error {
        None => Ok(()),
        Some(error) => Err(error),
    }
}
