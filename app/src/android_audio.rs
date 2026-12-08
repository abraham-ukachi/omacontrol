//! Playing the host's audio on the phone, through an Android `AudioTrack`. The
//! player owns one thread's attached JNI environment: create it, feed it, drop
//! it, all from the audio thread the desktop session spawns.

use jni::objects::{GlobalRef, JValue};
use jni::JavaVM;

/// `AudioManager.STREAM_MUSIC`.
const STREAM_MUSIC: i32 = 3;
/// `AudioFormat.ENCODING_PCM_16BIT`.
const ENCODING_PCM_16BIT: i32 = 2;
/// `AudioTrack.MODE_STREAM`.
const MODE_STREAM: i32 = 1;
/// `AudioFormat.CHANNEL_OUT_STEREO` / `CHANNEL_OUT_MONO`.
const CHANNEL_OUT_STEREO: i32 = 12;
const CHANNEL_OUT_MONO: i32 = 4;
/// `MediaRecorder.AudioSource.MIC`.
const AUDIO_SOURCE_MIC: i32 = 6;
/// `AudioFormat.CHANNEL_IN_MONO`.
const CHANNEL_IN_MONO: i32 = 16;

/// A playing `AudioTrack`. `write` blocks when the track's buffer is full, which
/// is the pacing: the network feeds a little faster than real time and the track
/// drains it at exactly the capture rate.
pub struct Player {
    vm: JavaVM,
    track: GlobalRef,
}

impl Player {
    /// Starts a stereo or mono track at `sample_rate`, already playing, with a
    /// few minimum-buffers of room so network jitter never underflows it.
    pub fn start(sample_rate: u32, channels: u16) -> Result<Self, String> {
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.map_err(|e| e.to_string())?;
        let mut env = vm
            .attach_current_thread_permanently()
            .map_err(|e| e.to_string())?;
        let result = (|| -> jni::errors::Result<GlobalRef> {
            let track_class = env.find_class("android/media/AudioTrack")?;
            let channel_config = if channels >= 2 {
                CHANNEL_OUT_STEREO
            } else {
                CHANNEL_OUT_MONO
            };
            let min_buffer = env
                .call_static_method(
                    &track_class,
                    "getMinBufferSize",
                    "(III)I",
                    &[
                        JValue::Int(sample_rate as i32),
                        JValue::Int(channel_config),
                        JValue::Int(ENCODING_PCM_16BIT),
                    ],
                )?
                .i()?;
            if min_buffer <= 0 {
                return Err(jni::errors::Error::JavaException);
            }
            // Four minimum buffers: about 150-300 ms of slack on a typical phone.
            let track = env.new_object(
                &track_class,
                "(IIIII)V",
                &[
                    JValue::Int(STREAM_MUSIC),
                    JValue::Int(sample_rate as i32),
                    JValue::Int(channel_config),
                    JValue::Int(ENCODING_PCM_16BIT),
                    JValue::Int(min_buffer * 4),
                    JValue::Int(MODE_STREAM),
                ],
            )?;
            let track_ref = env.new_global_ref(&track)?;
            env.call_method(&track, "play", "()V", &[])?;
            Ok(track_ref)
        })();
        let track = clear_exception(&mut env, result)?;
        Ok(Player { vm, track })
    }

    /// Hands one PCM chunk (little-endian s16, interleaved) to the track, blocking
    /// while its buffer is full.
    pub fn write(&mut self, pcm: &[u8]) -> Result<(), String> {
        let mut env = self.vm.attach_current_thread_permanently().map_err(|e| e.to_string())?;
        let result = (|| -> jni::errors::Result<()> {
            let bytes = env.byte_array_from_slice(pcm)?;
            let track = self.track.as_obj();
            env.call_method(
                track,
                "write",
                "([BII)I",
                &[
                    JValue::Object(&bytes),
                    JValue::Int(0),
                    JValue::Int(pcm.len() as i32),
                ],
            )?;
            Ok(())
        })();
        clear_exception(&mut env, result)?;
        Ok(())
    }

    /// Stops and releases the track.
    pub fn stop(&mut self) {
        if let Ok(mut env) = self.vm.attach_current_thread_permanently() {
            let track = self.track.as_obj();
            let _ = env.call_method(track, "stop", "()V", &[]);
            let _ = clear_exception(&mut env, Ok::<(), jni::errors::Error>(()));
            let _ = env.call_method(track, "release", "()V", &[]);
            let _ = clear_exception(&mut env, Ok::<(), jni::errors::Error>(()));
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Turns a Java exception into an error message instead of a pending crash.
fn clear_exception<T>(env: &mut jni::JNIEnv<'_>, result: jni::errors::Result<T>) -> Result<T, String> {
    if env.exception_check().unwrap_or(false) {
        let message = env
            .exception_occurred()
            .ok()
            .and_then(|e| {
                env.call_method(&e, "getMessage", "()Ljava/lang/String;", &[])
                    .ok()
                    .and_then(|m| m.l().ok())
                    .filter(|m| !m.is_null())
                    .and_then(|m| {
                        env.get_string((&m).into()).ok().map(|s| s.to_string_lossy().into_owned())
                    })
            })
            .unwrap_or_else(|| "audio player failed".into());
        env.exception_clear().ok();
        return Err(message);
    }
    result.map_err(|e| e.to_string())
}

/// The phone's microphone, recording for the host's virtual source. Reads block
/// until the mic has another bufferful, which is the pacing on this direction:
/// the reader thread sends each bufferful as it arrives.
pub struct MicRecorder {
    vm: JavaVM,
    record: GlobalRef,
}

impl MicRecorder {
    /// Starts recording mono s16 at `sample_rate` from the phone's microphone,
    /// asking for the permission first. A first-time ask answers with an error
    /// (the dialog is up); toggling again starts once the user allowed it.
    pub fn start(sample_rate: u32) -> Result<Self, String> {
        if !crate::android_voice::microphone_allowed()? {
            return Err("the phone's microphone permission was asked; toggle again".into());
        }
        let ctx = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.map_err(|e| e.to_string())?;
        let mut env = vm
            .attach_current_thread_permanently()
            .map_err(|e| e.to_string())?;
        let result = (|| -> jni::errors::Result<GlobalRef> {
            let record_class = env.find_class("android/media/AudioRecord")?;
            let min_buffer = env
                .call_static_method(
                    &record_class,
                    "getMinBufferSize",
                    "(III)I",
                    &[
                        JValue::Int(sample_rate as i32),
                        JValue::Int(CHANNEL_IN_MONO),
                        JValue::Int(ENCODING_PCM_16BIT),
                    ],
                )?
                .i()?;
            if min_buffer <= 0 {
                return Err(jni::errors::Error::JavaException);
            }
            let record = env.new_object(
                &record_class,
                "(IIIII)V",
                &[
                    JValue::Int(AUDIO_SOURCE_MIC),
                    JValue::Int(sample_rate as i32),
                    JValue::Int(CHANNEL_IN_MONO),
                    JValue::Int(ENCODING_PCM_16BIT),
                    JValue::Int(min_buffer * 4),
                ],
            )?;
            let state = env
                .call_method(&record, "getState", "()I", &[])?
                .i()?;
            if state != 1 {
                // STATE_UNINITIALIZED: the constructor refused (bad rate, no mic).
                return Err(jni::errors::Error::JavaException);
            }
            let record_ref = env.new_global_ref(&record)?;
            env.call_method(&record, "startRecording", "()V", &[])?;
            let started = env
                .call_method(&record, "getRecordingState", "()I", &[])?
                .i()?;
            if started != 3 {
                // RECORDSTATE_RECORDING never came: the mic is busy or blocked.
                return Err(jni::errors::Error::JavaException);
            }
            Ok(record_ref)
        })();
        let record = clear_exception(&mut env, result)?;
        Ok(MicRecorder { vm, record })
    }

    /// Reads the mic into `buffer`, answering how many bytes arrived. Blocks
    /// until the mic has some; 0 means the recording stopped.
    pub fn read(&mut self, buffer: &mut [u8]) -> Result<usize, String> {
        let mut env = self.vm.attach_current_thread_permanently().map_err(|e| e.to_string())?;
        let result = (|| -> jni::errors::Result<usize> {
            let bytes = env.byte_array_from_slice(&buffer[..buffer.len().min(16_384)])?;
            let record = self.record.as_obj();
            let n = env
                .call_method(
                    record,
                    "read",
                    "([BII)I",
                    &[
                        JValue::Object(&bytes),
                        JValue::Int(0),
                        JValue::Int(buffer.len().min(16_384) as i32),
                    ],
                )?
                .i()?;
            if n > 0 {
                let got = env.convert_byte_array(&bytes)?;
                buffer[..n as usize].copy_from_slice(&got[..n as usize]);
            }
            Ok(n.max(0) as usize)
        })();
        clear_exception(&mut env, result)
    }

    /// Stops and releases the mic.
    pub fn stop(&mut self) {
        if let Ok(mut env) = self.vm.attach_current_thread_permanently() {
            let record = self.record.as_obj();
            let _ = env.call_method(record, "stop", "()V", &[]);
            let _ = clear_exception(&mut env, Ok::<(), jni::errors::Error>(()));
            let _ = env.call_method(record, "release", "()V", &[]);
            let _ = clear_exception(&mut env, Ok::<(), jni::errors::Error>(()));
        }
    }
}

impl Drop for MicRecorder {
    fn drop(&mut self) {
        self.stop();
    }
}
