//! Keeping the phone's brightness slider and the host's backlight in step.
//!
//! The slider sends at most one level every [`SEND_EVERY`] while the finger moves (the
//! last one always goes out), and the phone asks the host for its real level every
//! [`POLL_EVERY`] so a change made on the laptop shows up. A polled level is ignored for
//! [`HOLD_AFTER_LOCAL`] after the phone last asked for a level, so the slider never
//! jumps back to a value read before the host applied the new one.

use std::time::{Duration, Instant};

/// The fastest the phone sends levels while the finger drags.
pub const SEND_EVERY: Duration = Duration::from_millis(100);
/// How often the phone reads the host's level.
pub const POLL_EVERY: Duration = Duration::from_secs(2);
/// How long a polled level is ignored after the phone set one.
pub const HOLD_AFTER_LOCAL: Duration = Duration::from_millis(1200);

/// The throttle and the hold, on whatever clock the caller passes in.
#[derive(Debug, Default, Clone)]
pub struct BrightnessSync {
    pending: Option<u8>,
    last_sent: Option<Instant>,
    last_local: Option<Instant>,
    last_poll: Option<Instant>,
}

impl BrightnessSync {
    pub fn new() -> Self {
        Self::default()
    }

    /// The slider asked for `percent` (clamped to 100); a newer request replaces an
    /// unsent one.
    pub fn request(&mut self, percent: u8, now: Instant) {
        self.pending = Some(percent.min(100));
        self.last_local = Some(now);
    }

    /// The level to send now, if one is waiting and the throttle allows it.
    pub fn due(&mut self, now: Instant) -> Option<u8> {
        self.pending?;
        if self.last_sent.is_some_and(|sent| now.duration_since(sent) < SEND_EVERY) {
            return None;
        }
        self.last_sent = Some(now);
        self.pending.take()
    }

    /// How long until something is due (a waiting level or the next poll), at most `cap`.
    pub fn next_wake(&self, now: Instant, cap: Duration) -> Duration {
        let mut wake = cap;
        if self.pending.is_some() {
            let send_in = self
                .last_sent
                .map(|sent| SEND_EVERY.saturating_sub(now.duration_since(sent)))
                .unwrap_or_default();
            wake = wake.min(send_in);
        }
        let poll_in = self
            .last_poll
            .map(|poll| POLL_EVERY.saturating_sub(now.duration_since(poll)))
            .unwrap_or_default();
        wake.min(poll_in)
    }

    /// Whether it is time to read the host's level; marks the poll as done when it is.
    pub fn poll_due(&mut self, now: Instant) -> bool {
        if self.last_poll.is_some_and(|poll| now.duration_since(poll) < POLL_EVERY) {
            return false;
        }
        self.last_poll = Some(now);
        true
    }

    /// Whether a level read from the host may move the slider: not while a level is
    /// waiting to go out, nor shortly after the phone last asked for one.
    pub fn accept_remote(&self, now: Instant) -> bool {
        self.pending.is_none()
            && self
                .last_local
                .is_none_or(|local| now.duration_since(local) >= HOLD_AFTER_LOCAL)
    }
}

/// The level in the host's reply to a brightness change (`"brightness 42%"`); hosts
/// before 0.12 echo the requested level, newer ones the level the panel reads afterwards.
pub fn level_from_reply(message: &str) -> Option<u8> {
    let number = message.trim().strip_prefix("brightness ")?.strip_suffix('%')?;
    number.trim().parse::<u8>().ok().filter(|level| *level <= 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_sends_at_most_every_100_ms_and_always_the_last_level() {
        let t0 = Instant::now();
        let mut sync = BrightnessSync::new();
        assert!(sync.poll_due(t0));
        sync.request(10, t0);
        assert_eq!(sync.due(t0), Some(10));
        sync.request(20, t0 + Duration::from_millis(30));
        sync.request(30, t0 + Duration::from_millis(60));
        assert_eq!(sync.due(t0 + Duration::from_millis(60)), None);
        assert_eq!(sync.next_wake(t0 + Duration::from_millis(60), Duration::from_secs(1)), Duration::from_millis(40));
        // The newest request wins; the ones in between never go out.
        assert_eq!(sync.due(t0 + Duration::from_millis(100)), Some(30));
        assert_eq!(sync.due(t0 + Duration::from_millis(500)), None);
    }

    #[test]
    fn polled_levels_wait_until_the_phone_lets_go() {
        let t0 = Instant::now();
        let mut sync = BrightnessSync::new();
        assert!(sync.accept_remote(t0));
        sync.request(55, t0);
        assert!(!sync.accept_remote(t0), "a level is still waiting to go out");
        sync.due(t0);
        assert!(!sync.accept_remote(t0 + Duration::from_millis(500)));
        assert!(sync.accept_remote(t0 + HOLD_AFTER_LOCAL));
    }

    #[test]
    fn polls_every_two_seconds() {
        let t0 = Instant::now();
        let mut sync = BrightnessSync::new();
        assert!(sync.poll_due(t0));
        assert!(!sync.poll_due(t0 + Duration::from_millis(1999)));
        assert_eq!(sync.next_wake(t0 + Duration::from_millis(1500), Duration::from_secs(5)), Duration::from_millis(500));
        assert!(sync.poll_due(t0 + POLL_EVERY));
    }

    #[test]
    fn clamps_requests_to_100() {
        let mut sync = BrightnessSync::new();
        let now = Instant::now();
        sync.request(180, now);
        assert_eq!(sync.due(now), Some(100));
    }

    #[test]
    fn reads_the_level_from_the_hosts_reply() {
        assert_eq!(level_from_reply("brightness 42%"), Some(42));
        assert_eq!(level_from_reply("brightness 0%"), Some(0));
        assert_eq!(level_from_reply("brightness 101%"), None);
        assert_eq!(level_from_reply("showing eDP-1"), None);
    }
}
