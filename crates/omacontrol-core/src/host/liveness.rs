//! Whether the desktop session is still alive, decided within two seconds.
//!
//! The control connection is one command, one reply, so an idle session says nothing
//! for as long as the user does nothing. The session thread pings it when it has been
//! quiet for [`Liveness::PING_EVERY`] and gives every reply at most
//! [`Liveness::REPLY_WITHIN`], so a dropped Wi-Fi or a laptop gone to sleep shows on the
//! phone within ~2 s (0.12 needed fifty failed frames, ~5 s). The session then redials
//! every [`Liveness::RETRY_EVERY`] and gives up once it has been silent for
//! [`Liveness::GIVE_UP_AFTER`].

use std::time::{Duration, Instant};

/// What a failure means for the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// The session is lost and redials; `first` on the failure that lost it, when the
    /// phone says so.
    Lost { first: bool },
    /// Silent for too long: end the session with an error.
    GiveUp,
}

/// The session's heartbeat bookkeeping. Pure: the caller passes the clock in.
#[derive(Debug, Clone)]
pub struct Liveness {
    last_ok: Instant,
    lost: bool,
    last_retry: Option<Instant>,
}

impl Liveness {
    /// Ping when the session has been quiet this long.
    pub const PING_EVERY: Duration = Duration::from_millis(500);
    /// The longest a reply may take before the session counts as lost (the socket's
    /// read timeout on the control connection).
    pub const REPLY_WITHIN: Duration = Duration::from_millis(1500);
    /// How often a lost session redials.
    pub const RETRY_EVERY: Duration = Duration::from_secs(1);
    /// Silent this long, the session ends.
    pub const GIVE_UP_AFTER: Duration = Duration::from_secs(8);

    pub fn new(now: Instant) -> Self {
        Self {
            last_ok: now,
            lost: false,
            last_retry: None,
        }
    }

    /// A reply arrived (or the session was dialled again).
    pub fn ok(&mut self, now: Instant) {
        self.last_ok = now;
        self.lost = false;
        self.last_retry = None;
    }

    /// Whether the session is lost and redialling.
    pub fn is_lost(&self) -> bool {
        self.lost
    }

    /// Whether a heartbeat ping is due now.
    pub fn ping_due(&self, now: Instant) -> bool {
        !self.lost && now.duration_since(self.last_ok) >= Self::PING_EVERY
    }

    /// A command or ping failed with a network error (a timeout included).
    pub fn failed(&mut self, now: Instant) -> Link {
        if now.duration_since(self.last_ok) >= Self::GIVE_UP_AFTER {
            return Link::GiveUp;
        }
        let first = !self.lost;
        self.lost = true;
        if first {
            // Redial at once on the failure that lost the session.
            self.last_retry = None;
        }
        Link::Lost { first }
    }

    /// Whether a lost session should redial now; marks the attempt.
    pub fn retry_due(&mut self, now: Instant) -> bool {
        if !self.lost {
            return false;
        }
        if self.last_retry.is_some_and(|t| now.duration_since(t) < Self::RETRY_EVERY) {
            return false;
        }
        self.last_retry = Some(now);
        true
    }

    /// Whether a lost session has been silent long enough to give up.
    pub fn gave_up(&self, now: Instant) -> bool {
        self.lost && now.duration_since(self.last_ok) >= Self::GIVE_UP_AFTER
    }

    /// How long the session thread may sleep before the next ping or redial.
    pub fn next_wake(&self, now: Instant) -> Duration {
        if self.lost {
            return match self.last_retry {
                Some(t) => Self::RETRY_EVERY.saturating_sub(now.duration_since(t)),
                None => Duration::ZERO,
            };
        }
        Self::PING_EVERY.saturating_sub(now.duration_since(self.last_ok))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_quiet_session_is_pinged_every_half_second() {
        let t0 = Instant::now();
        let mut live = Liveness::new(t0);
        assert!(!live.ping_due(t0 + ms(499)));
        assert!(live.ping_due(t0 + ms(500)));
        assert_eq!(live.next_wake(t0 + ms(200)), ms(300));
        live.ok(t0 + ms(510));
        assert!(!live.ping_due(t0 + ms(900)));
        assert_eq!(live.next_wake(t0 + ms(900)), ms(110));
    }

    #[test]
    fn a_dropped_session_shows_within_two_seconds() {
        // The worst case: the link drops right after a reply. The ping goes out after
        // PING_EVERY and its read times out after REPLY_WITHIN.
        let t0 = Instant::now();
        let mut live = Liveness::new(t0);
        let ping_at = t0 + Liveness::PING_EVERY;
        assert!(live.ping_due(ping_at));
        let noticed_at = ping_at + Liveness::REPLY_WITHIN;
        assert!(noticed_at - t0 <= Duration::from_secs(2));
        assert_eq!(live.failed(noticed_at), Link::Lost { first: true });
        assert!(live.is_lost());
        // No pings while lost; redial at once, then once a second.
        assert!(!live.ping_due(noticed_at + ms(600)));
        assert!(live.retry_due(noticed_at));
        assert!(!live.retry_due(noticed_at + ms(999)));
        assert_eq!(live.next_wake(noticed_at + ms(400)), ms(600));
        assert!(live.retry_due(noticed_at + ms(1000)));
        assert_eq!(live.failed(noticed_at + ms(1100)), Link::Lost { first: false });
    }

    #[test]
    fn a_redial_brings_the_session_back() {
        let t0 = Instant::now();
        let mut live = Liveness::new(t0);
        live.failed(t0 + ms(2000));
        assert!(live.retry_due(t0 + ms(2000)));
        live.ok(t0 + ms(2300));
        assert!(!live.is_lost());
        assert!(!live.retry_due(t0 + ms(2400)));
        assert!(!live.gave_up(t0 + ms(20_000)));
        // Lost again later: the first failure is announced again.
        assert_eq!(live.failed(t0 + ms(5000)), Link::Lost { first: true });
    }

    #[test]
    fn eight_silent_seconds_end_the_session() {
        let t0 = Instant::now();
        let mut live = Liveness::new(t0);
        live.failed(t0 + ms(2000));
        assert!(!live.gave_up(t0 + ms(7999)));
        assert!(live.gave_up(t0 + ms(8000)));
        assert_eq!(live.failed(t0 + ms(8000)), Link::GiveUp);
    }
}
