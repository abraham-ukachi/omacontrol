//! Keeps Android Wi-Fi multicast reception enabled while discovering Omacontrol hosts.

use jni::objects::{JObject, JValue};
use jni::JavaVM;

pub(crate) fn with_multicast_lock<T>(operation: impl FnOnce() -> T) -> Result<T, String> {
    let context = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(context.vm().cast()) }.map_err(|error| error.to_string())?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|error| error.to_string())?;
    let context = unsafe { JObject::from_raw(context.context().cast()) };
    let service_name = env.new_string("wifi").map_err(|error| error.to_string())?;
    let manager = env
        .call_method(
            &context,
            "getSystemService",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            &[JValue::Object(&service_name)],
        )
        .and_then(|value| value.l())
        .map_err(|error| error.to_string())?;
    if manager.is_null() {
        return Err("Wi-Fi service is unavailable".into());
    }

    let tag = env
        .new_string("omacontrol-host-discovery")
        .map_err(|error| error.to_string())?;
    let lock = env
        .call_method(
            &manager,
            "createMulticastLock",
            "(Ljava/lang/String;)Landroid/net/wifi/WifiManager$MulticastLock;",
            &[JValue::Object(&tag)],
        )
        .and_then(|value| value.l())
        .map_err(|error| error.to_string())?;
    env.call_method(&lock, "setReferenceCounted", "(Z)V", &[JValue::Bool(0)])
        .map_err(|error| error.to_string())?;
    env.call_method(&lock, "acquire", "()V", &[])
        .map_err(|error| error.to_string())?;

    let result = operation();
    env.call_method(&lock, "release", "()V", &[])
        .map_err(|error| error.to_string())?;
    Ok(result)
}
