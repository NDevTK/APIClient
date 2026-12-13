//! base::Time, base::TimeTicks and base::TimeDelta (Chromium base/time/time.h at 155.0.8059.84), microseconds. base::Time counts
//! from 1601; this one counts from the Unix epoch, which changes no comparison or difference. The stack reads no
//! clock: every Time arrives from the zone, which records it as a flow's input.

use std::ops::{Add, Sub};

/// base::TimeDelta: a signed duration in microseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TimeDelta(i64);

impl TimeDelta {
    pub const fn from_microseconds(us: i64) -> Self {
        Self(us)
    }

    /// base::Seconds, which clamps at the representable range.
    pub const fn from_seconds(s: i64) -> Self {
        Self(s.saturating_mul(1_000_000))
    }

    /// base::Days.
    pub const fn from_days(d: i64) -> Self {
        Self::from_seconds(d * 86_400)
    }

    pub const fn in_microseconds(self) -> i64 {
        self.0
    }

    /// InSecondsFloored: whole seconds, rounded towards negative infinity.
    pub const fn in_seconds_floored(self) -> i64 {
        self.0.div_euclid(1_000_000)
    }
}

/// base::Time: a point in time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time(i64);

/// kTimeTToMicrosecondsOffset: base::Time's 1601 epoch is this many microseconds before the Unix epoch.
const TIME_T_TO_MICROSECONDS_OFFSET: i64 = 11_644_473_600_000_000;

impl Time {
    /// UnixEpoch.
    pub const UNIX_EPOCH: Time = Time(0);

    /// is_null: base::Time's internal value 0, 1601-01-01T00:00:00Z.
    pub const fn is_null(self) -> bool {
        self.0 == -TIME_T_TO_MICROSECONDS_OFFSET
    }

    /// is_max: base::Time::Max, whose internal value is the largest int64.
    pub const fn is_max(self) -> bool {
        self.0 == i64::MAX - TIME_T_TO_MICROSECONDS_OFFSET
    }

    /// FromTimeT: `t` seconds after the Unix epoch.
    pub const fn from_time_t(t: i64) -> Self {
        Self(t * 1_000_000)
    }

    /// FromMillisecondsSinceUnixEpoch.
    pub const fn from_milliseconds_since_unix_epoch(ms: i64) -> Self {
        Self(ms * 1_000)
    }

    /// ToTimeT: whole seconds since the Unix epoch, rounded towards negative infinity.
    pub const fn to_time_t(self) -> i64 {
        self.0.div_euclid(1_000_000)
    }

    /// InMillisecondsSinceUnixEpoch, rounded towards negative infinity.
    pub const fn in_milliseconds_since_unix_epoch(self) -> i64 {
        self.0.div_euclid(1_000)
    }
}

impl Default for Time {
    /// base::Time(): the null time.
    fn default() -> Self {
        Self(-TIME_T_TO_MICROSECONDS_OFFSET)
    }
}

/// base::TimeTicks: a reading of a monotonic clock, from an origin that has no meaning of its own. The default is
/// the null reading.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeTicks(i64);

impl TimeTicks {
    pub const fn from_microseconds(us: i64) -> Self {
        Self(us)
    }

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

impl Add<TimeDelta> for TimeTicks {
    type Output = TimeTicks;
    fn add(self, rhs: TimeDelta) -> TimeTicks {
        TimeTicks(self.0 + rhs.0)
    }
}

/// base::Clock and base::TickClock: where a component that stamps its results reads the time. The zone supplies
/// the clock and records each reading as the flow's input.
pub trait Clock {
    /// Clock::Now.
    fn now(&mut self) -> Time;
    /// TickClock::NowTicks.
    fn now_ticks(&mut self) -> TimeTicks;
}

impl Sub for Time {
    type Output = TimeDelta;
    fn sub(self, rhs: Time) -> TimeDelta {
        TimeDelta(self.0 - rhs.0)
    }
}

impl Add<TimeDelta> for Time {
    type Output = Time;
    fn add(self, rhs: TimeDelta) -> Time {
        Time(self.0 + rhs.0)
    }
}

impl Sub<TimeDelta> for Time {
    type Output = Time;
    fn sub(self, rhs: TimeDelta) -> Time {
        Time(self.0 - rhs.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floors_towards_negative_infinity() {
        let t = Time::UNIX_EPOCH - TimeDelta::from_microseconds(1);
        assert_eq!(t.to_time_t(), -1);
        assert_eq!((t - Time::UNIX_EPOCH).in_seconds_floored(), -1);
        assert_eq!(
            Time::from_time_t(5).in_milliseconds_since_unix_epoch(),
            5000
        );
        assert_eq!(
            Time::from_milliseconds_since_unix_epoch(1999).to_time_t(),
            1
        );
    }
}
