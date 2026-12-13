//! base::Time and base::TimeDelta (Chromium base/time/time.h at 155.0.8059.84), microseconds. base::Time counts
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

impl Time {
    /// UnixEpoch.
    pub const UNIX_EPOCH: Time = Time(0);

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
