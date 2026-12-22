//! net/base/backoff_entry.cc at 159.0.8154.112: exponential back-off for a resource whose requests fail. The
//! entry reads its tick clock for every decision; the clock is the task runner its owner runs on, whose ticks are
//! base::TimeTicks::Now for that code.

use std::rc::Rc;

use super::rand_util::rand_double;
use super::time::{TickClock, TimeDelta, TimeTicks};

/// BackoffEntry::Policy: the parameters of one back-off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Policy {
    /// Initial errors, in sequence, ignored before back-off applies.
    pub num_errors_to_ignore: i32,
    /// The first delay once back-off starts, or with always_use_initial_delay the delay between every request.
    pub initial_delay_ms: i64,
    /// What each further failure multiplies the delay by.
    pub multiply_factor: f64,
    /// The fraction of the delay taken off at random: 0.1 spreads requests over 90% to 100% of it.
    pub jitter_factor: f64,
    /// The longest delay, or -1 for none.
    pub maximum_backoff_ms: i64,
    /// How long an entry with no significant state is kept, or -1 to keep it always.
    pub entry_lifetime_ms: i64,
    /// Delay by initial_delay_ms even before num_errors_to_ignore errors were seen.
    pub always_use_initial_delay: bool,
}

/// BackoffEntry.
pub struct BackoffEntry {
    policy: Policy,
    clock: Rc<dyn TickClock>,
    /// When the back-off lets requests through again.
    exponential_backoff_release_time: TimeTicks,
    /// Failures, decremented on success.
    failure_count: i32,
}

impl BackoffEntry {
    pub fn new(policy: Policy, clock: Rc<dyn TickClock>) -> Self {
        let mut entry = Self {
            policy,
            clock,
            exponential_backoff_release_time: TimeTicks::default(),
            failure_count: 0,
        };
        entry.reset();
        entry
    }

    /// InformOfRequest. A success decrements the failure count rather than clearing it, and never pulls the
    /// release time earlier, so a success among in-flight failures keeps their horizon.
    pub fn inform_of_request(&mut self, succeeded: bool) {
        if !succeeded {
            self.failure_count = self.failure_count.saturating_add(1);
            self.exponential_backoff_release_time = self.calculate_release_time();
        } else {
            if self.failure_count > 0 {
                self.failure_count -= 1;
            }
            let delay = if self.policy.always_use_initial_delay {
                TimeDelta::from_milliseconds(self.policy.initial_delay_ms)
            } else {
                TimeDelta::default()
            };
            self.exponential_backoff_release_time = std::cmp::max(
                self.get_time_ticks_now() + delay,
                self.exponential_backoff_release_time,
            );
        }
    }

    pub fn should_reject_request(&self) -> bool {
        self.exponential_backoff_release_time > self.get_time_ticks_now()
    }

    /// GetTimeUntilRelease: zero once the release time is past.
    pub fn get_time_until_release(&self) -> TimeDelta {
        let now = self.get_time_ticks_now();
        if self.exponential_backoff_release_time <= now {
            return TimeDelta::default();
        }
        self.exponential_backoff_release_time - now
    }

    pub fn get_release_time(&self) -> TimeTicks {
        self.exponential_backoff_release_time
    }

    /// SetCustomReleaseTime: rejects requests until `release_time`, as a Retry-After would.
    pub fn set_custom_release_time(&mut self, release_time: TimeTicks) {
        self.exponential_backoff_release_time = release_time;
    }

    /// CanDiscard: the entry holds no significant state and has held none for entry_lifetime_ms; with failures,
    /// for the longer of that and maximum_backoff_ms, since a further failure would add to their back-off.
    pub fn can_discard(&self) -> bool {
        if self.policy.entry_lifetime_ms == -1 {
            return false;
        }
        let now = self.get_time_ticks_now();
        let unused_since_ms = (now - self.exponential_backoff_release_time).in_milliseconds();
        if unused_since_ms < 0 {
            return false;
        }
        if self.failure_count > 0 {
            return unused_since_ms
                >= std::cmp::max(
                    self.policy.maximum_backoff_ms,
                    self.policy.entry_lifetime_ms,
                );
        }
        unused_since_ms >= self.policy.entry_lifetime_ms
    }

    /// Reset: as constructed. The release time returns to the null reading, which no request waits for.
    pub fn reset(&mut self) {
        self.failure_count = 0;
        self.exponential_backoff_release_time = TimeTicks::default();
    }

    pub fn failure_count(&self) -> i32 {
        self.failure_count
    }

    pub fn get_time_ticks_now(&self) -> TimeTicks {
        self.clock.now_ticks()
    }

    /// CalculateReleaseTime: initial_delay * multiply_factor^(effective failures - 1), less a random share of
    /// jitter_factor, capped at maximum_backoff_ms and never before the release time already set. A delay too
    /// large for int64 microseconds, infinity and NaN included, is int64's maximum, as CheckedNumeric's
    /// ValueOrDefault answers.
    fn calculate_release_time(&self) -> TimeTicks {
        let mut effective_failure_count = self
            .failure_count
            .saturating_sub(self.policy.num_errors_to_ignore)
            .max(0);
        if self.policy.always_use_initial_delay {
            effective_failure_count = effective_failure_count.saturating_add(1);
        }
        if effective_failure_count == 0 {
            return std::cmp::max(
                self.get_time_ticks_now(),
                self.exponential_backoff_release_time,
            );
        }

        let mut delay_ms = self.policy.initial_delay_ms as f64;
        delay_ms *= self
            .policy
            .multiply_factor
            .powf(f64::from(effective_failure_count - 1));
        delay_ms -= rand_double() * self.policy.jitter_factor * delay_ms;

        let backoff_duration_us = checked_f64_to_i64(delay_ms + 0.5)
            .and_then(|ms| ms.checked_mul(1000))
            .unwrap_or(i64::MAX);
        let release_time = self
            .backoff_duration_to_release_time(TimeDelta::from_microseconds(backoff_duration_us));
        std::cmp::max(release_time, self.exponential_backoff_release_time)
    }

    /// BackoffDurationToReleaseTime: now plus `backoff_duration`, limited by maximum_backoff_ms, each sum
    /// that overflows standing at int64's maximum.
    pub fn backoff_duration_to_release_time(&self, backoff_duration: TimeDelta) -> TimeTicks {
        let now_us = (self.get_time_ticks_now() - TimeTicks::default()).in_microseconds();
        let calculated_release_time_us = backoff_duration.in_microseconds().checked_add(now_us);
        let maximum_release_time_us = if self.policy.maximum_backoff_ms >= 0 {
            self.policy
                .maximum_backoff_ms
                .checked_mul(1000)
                .and_then(|us| us.checked_add(now_us))
        } else {
            Some(i64::MAX)
        };
        let release_time_us = std::cmp::min(
            calculated_release_time_us.unwrap_or(i64::MAX),
            maximum_release_time_us.unwrap_or(i64::MAX),
        );
        TimeTicks::default() + TimeDelta::from_microseconds(release_time_us)
    }
}

/// CheckedNumeric<int64_t> from a double: valid where the value lies in int64's range, truncated towards zero;
/// NaN and anything outside the range are invalid.
fn checked_f64_to_i64(value: f64) -> Option<i64> {
    // -2^63 is an int64; 2^63 is the first double past int64's maximum.
    const TWO_TO_THE_63: f64 = 9_223_372_036_854_775_808.0;
    (-TWO_TO_THE_63..TWO_TO_THE_63)
        .contains(&value)
        .then_some(value as i64)
}
