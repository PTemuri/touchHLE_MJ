/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The time the app sees.
//!
//! Normally this is the host's time. While input is recorded or replayed it is
//! a deterministic clock instead: it stands still while the app runs and moves
//! forward only when every thread waits, to the moment the first of them is
//! due to wake. The host still waits for that moment in real time, so the app
//! runs no faster than usual, but what the app sees no longer depends on how
//! fast the host is. Together with replayed input, this makes a replay play
//! the same round every time.

use std::cell::Cell;
use std::time::{Duration, Instant, SystemTime};

/// How far a deterministic clock moves each time the app reads it, so that an
/// app waiting for the time to change without sleeping does not wait forever.
const STEP_PER_APP_READ: Duration = Duration::from_micros(1);

/// How far the host may fall behind the clock before it stops trying to catch
/// up. The clock stands still while the app works, so the host is behind
/// after every piece of work and catches up while the app waits.
const MAX_LATENESS: Duration = Duration::from_millis(50);

pub struct Clock {
    deterministic: Option<Deterministic>,
}

struct Deterministic {
    start: Instant,
    start_since_epoch: Duration,
    elapsed: Cell<Duration>,
    /// How far the host may be behind the clock, beyond [MAX_LATENESS]. It only
    /// grows, so that time lost to slow host work (loading, for example) is not
    /// made up afterwards by running faster than real time.
    lag: Duration,
}

impl Clock {
    pub fn real() -> Clock {
        Clock {
            deterministic: None,
        }
    }

    /// A deterministic clock that starts at `since_epoch` (time since the
    /// Unix epoch).
    pub fn deterministic(since_epoch: Duration) -> Clock {
        Clock {
            deterministic: Some(Deterministic {
                start: Instant::now(),
                start_since_epoch: since_epoch,
                elapsed: Cell::new(Duration::ZERO),
                lag: Duration::ZERO,
            }),
        }
    }

    pub fn is_deterministic(&self) -> bool {
        self.deterministic.is_some()
    }

    pub fn now(&self) -> Instant {
        match &self.deterministic {
            None => Instant::now(),
            Some(clock) => clock.start + clock.elapsed.get(),
        }
    }

    /// Time since the Unix epoch.
    pub fn since_epoch(&self) -> Duration {
        match &self.deterministic {
            None => SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap(),
            Some(clock) => clock.start_since_epoch + clock.elapsed.get(),
        }
    }

    fn step_for_app(&self) {
        if let Some(clock) = &self.deterministic {
            clock.elapsed.set(clock.elapsed.get() + STEP_PER_APP_READ);
        }
    }

    /// Like [Clock::now], for a function that returns the time to the app.
    pub fn now_for_app(&self) -> Instant {
        let now = self.now();
        self.step_for_app();
        now
    }

    /// Like [Clock::since_epoch], for a function that returns the time to the
    /// app.
    pub fn since_epoch_for_app(&self) -> Duration {
        let since_epoch = self.since_epoch();
        self.step_for_app();
        since_epoch
    }

    pub fn system_time_for_app(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + self.since_epoch_for_app()
    }

    /// Block the host until `until`, a time from [Clock::now]. A deterministic
    /// clock is first moved forward to `until`.
    pub fn wait_until(&mut self, until: Instant) {
        let Some(clock) = &mut self.deterministic else {
            let now = Instant::now();
            if until > now {
                std::thread::sleep(until - now);
            }
            return;
        };
        let elapsed = clock.elapsed.get();
        let target = until.saturating_duration_since(clock.start).max(elapsed);
        clock.elapsed.set(target);
        let host_target = clock.start + target + clock.lag;
        let host_now = Instant::now();
        if host_target > host_now {
            std::thread::sleep(host_target - host_now);
        } else {
            clock.lag += (host_now - host_target).saturating_sub(MAX_LATENESS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deterministic_clock() {
        let mut clock = Clock::deterministic(Duration::from_secs(1_000_000));
        let start = clock.now();
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(clock.now(), start);
        let later = clock.now_for_app();
        assert_eq!(later, start);
        assert!(clock.now() > later, "reading for the app moves the clock");
        assert_eq!(
            clock.since_epoch().as_secs(),
            1_000_000,
            "the clock does not follow the host"
        );
        clock.wait_until(start + Duration::from_millis(20));
        let after_wait = clock.now();
        assert!(after_wait - start >= Duration::from_millis(20));
        assert!(after_wait - start < Duration::from_millis(21));
        clock.wait_until(start);
        assert_eq!(clock.now(), after_wait, "the clock never goes back");
    }
}
