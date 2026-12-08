//! Capturing the host's audio for the phone: PipeWire's recorder (`pw-record`)
//! reads the default output's monitor (what the speakers play) and hands raw
//! little-endian s16 PCM to the session that streams it.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use omacontrol_core::{Error, Result};

/// Capture rate and channel count; the phone's player is told the same.
pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: u16 = 2;

/// A running capture: `chunk` hands out the PCM as it is recorded, `stop` ends it.
pub struct Capture {
    recorder: Child,
    chunks: Receiver<Vec<u8>>,
    _feed: thread::JoinHandle<()>,
}

impl Capture {
    /// Starts recording the default output's monitor. The sink's name comes from
    /// `pactl` (PipeWire's pulse replacement answers for it); `pw-record` pointed
    /// at a sink records that sink's monitor.
    pub fn start() -> Result<Self> {
        let sink = Command::new("pactl")
            .arg("get-default-sink")
            .output()
            .map_err(|e| Error::Protocol(format!("audio capture: {e}")))?
            .stdout;
        let sink = String::from_utf8_lossy(&sink).trim().to_string();
        if sink.is_empty() {
            return Err(Error::Protocol("audio capture: no default output".into()));
        }
        let mut recorder = Command::new("pw-record")
            .arg("--raw")
            .arg("--format").arg("s16")
            .arg(format!("--rate={SAMPLE_RATE}"))
            .arg(format!("--channels={CHANNELS}"))
            .args(["--target", &sink, "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| Error::Protocol(format!("audio capture: {e}")))?;
        let stdout = recorder
            .stdout
            .take()
            .ok_or_else(|| Error::Protocol("audio capture: no recorder output".into()))?;
        let (send, recv) = mpsc::sync_channel::<Vec<u8>>(8);
        let feed = thread::spawn(move || {
            let mut pcm = [0u8; 4800]; // 25 ms of 48 kHz stereo s16
            let mut stream = stdout;
            while let Ok(n) = stream.read(&mut pcm) {
                if n == 0 || send.send(pcm[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            recorder,
            chunks: recv,
            _feed: feed,
        })
    }

    /// The next recorded chunk, when one is ready; `None` while the recorder has
    /// not filled another one yet.
    pub fn chunk(&self) -> Option<Vec<u8>> {
        match self.chunks.try_recv() {
            Ok(chunk) => Some(chunk),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => None,
        }
    }

    /// Ends the capture, dropping the unread chunks.
    pub fn stop(&mut self) {
        let _ = self.recorder.kill();
        let _ = self.recorder.wait();
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_hands_out_pcm_chunks() {
        if Command::new("pw-record").arg("--version").output().is_err() {
            // No PipeWire recorder here; nothing to assert.
            return;
        }
        let mut capture = Capture::start().unwrap();
        // The recorder needs a moment to open the monitor and fill a first chunk.
        let mut chunk = None;
        for _ in 0..50 {
            if let Some(ready) = capture.chunk() {
                chunk = Some(ready);
                break;
            }
            thread::sleep(std::time::Duration::from_millis(20));
        }
        let chunk = chunk.expect("no audio chunk within a second");
        assert!(!chunk.is_empty());
        assert_eq!(chunk.len() % 4, 0, "s16 stereo frames are 4 bytes");
        capture.stop();
    }
}
