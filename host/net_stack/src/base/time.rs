//! base::Time, base::TimeTicks and base::TimeDelta (Chromium base/time/time.h at 159.0.8154.112), microseconds. base::Time counts
//! from 1601; this one counts from the Unix epoch, which changes no comparison or difference. The stack reads no
//! clock: every Time arrives from the zone, which records it as a flow's input.

use std::ops::{Add, Mul, Sub};

/// base::TimeDelta: a signed duration in microseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TimeDelta(i64);

impl TimeDelta {
    /// Max: the positive infinity, which no addition leaves.
    pub const MAX: TimeDelta = TimeDelta(i64::MAX);

    pub const fn from_microseconds(us: i64) -> Self {
        Self(us)
    }

    /// base::Milliseconds, which clamps at the representable range.
    pub const fn from_milliseconds(ms: i64) -> Self {
        Self(ms.saturating_mul(1_000))
    }

    /// is_inf: either infinity, the clamped ends of the range.
    pub const fn is_inf(self) -> bool {
        self.0 == i64::MAX || self.0 == i64::MIN
    }

    /// InDays: whole days, truncated towards zero; an infinity answers int's bound of its sign.
    pub const fn in_days(self) -> i32 {
        if self.is_inf() {
            return if self.0 < 0 { i32::MIN } else { i32::MAX };
        }
        (self.0 / 86_400_000_000) as i32
    }

    /// InMilliseconds: truncated towards zero; an infinity answers its own bound.
    pub const fn in_milliseconds(self) -> i64 {
        if self.is_inf() {
            return self.0;
        }
        self.0 / 1_000
    }

    /// base::Seconds, which clamps at the representable range.
    pub const fn from_seconds(s: i64) -> Self {
        Self(s.saturating_mul(1_000_000))
    }

    /// base::Minutes.
    pub const fn from_minutes(m: i64) -> Self {
        Self::from_seconds(m * 60)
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

    /// Max: base::Time's largest internal value.
    pub const MAX: Time = Time(i64::MAX - TIME_T_TO_MICROSECONDS_OFFSET);

    /// base::Time's internal value, microseconds since 1601, which every Time this crate makes has.
    const fn internal(self) -> TimeDelta {
        TimeDelta(self.0 + TIME_T_TO_MICROSECONDS_OFFSET)
    }

    /// The Time whose internal value is `internal`. base::Time::Min's neighbourhood, more than 292,000 years
    /// before 1601, has no Time here.
    fn from_internal(internal: TimeDelta) -> Time {
        Time(
            internal
                .0
                .checked_sub(TIME_T_TO_MICROSECONDS_OFFSET)
                .expect("a time before base::Time's range plus 1601's offset from the Unix epoch"),
        )
    }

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

/// TimeBase::operator+: Microseconds(us_) + delta, so it clamps.
impl Add<TimeDelta> for TimeTicks {
    type Output = TimeTicks;
    fn add(self, rhs: TimeDelta) -> TimeTicks {
        TimeTicks((TimeDelta(self.0) + rhs).0)
    }
}

/// TimeBase::operator-: Microseconds(us_) - delta, so it clamps.
impl Sub<TimeDelta> for TimeTicks {
    type Output = TimeTicks;
    fn sub(self, rhs: TimeDelta) -> TimeTicks {
        TimeTicks((TimeDelta(self.0) - rhs).0)
    }
}

/// TimeBase::operator-: the difference of the readings, clamped.
impl Sub for TimeTicks {
    type Output = TimeDelta;
    fn sub(self, rhs: TimeTicks) -> TimeDelta {
        TimeDelta(self.0.saturating_sub(rhs.0))
    }
}

/// base::TickClock for a component that only reads it: NowTicks through a shared reference, so the clock can be
/// the task runner the component runs on, whose tick clock is base::TimeTicks::Now for it.
pub trait TickClock {
    /// TickClock::NowTicks.
    fn now_ticks(&self) -> TimeTicks;
}

/// base::Clock and base::TickClock: where a component that stamps its results reads the time. The zone supplies
/// the clock and records each reading as the flow's input.
pub trait Clock {
    /// Clock::Now.
    fn now(&mut self) -> Time;
    /// TickClock::NowTicks.
    fn now_ticks(&mut self) -> TimeTicks;
}

/// TimeDelta::operator+: clamped, an infinite addend answering itself; two infinities must share a sign.
impl Add for TimeDelta {
    type Output = TimeDelta;
    fn add(self, rhs: TimeDelta) -> TimeDelta {
        if !rhs.is_inf() {
            return TimeDelta(self.0.saturating_add(rhs.0));
        }
        assert!(
            !self.is_inf() || self.0 == rhs.0,
            "{self:?} + {rhs:?} adds infinities of opposite signs"
        );
        rhs
    }
}

/// TimeDelta::operator*: the product, clamped as ClampedNumeric's multiplication clamps.
impl Mul<i64> for TimeDelta {
    type Output = TimeDelta;
    fn mul(self, rhs: i64) -> TimeDelta {
        TimeDelta(self.0.saturating_mul(rhs))
    }
}

/// TimeDelta::operator-: clamped, an infinite subtrahend answering the opposite infinity; two infinities must
/// differ in sign.
impl Sub for TimeDelta {
    type Output = TimeDelta;
    fn sub(self, rhs: TimeDelta) -> TimeDelta {
        if !rhs.is_inf() {
            return TimeDelta(self.0.saturating_sub(rhs.0));
        }
        assert_ne!(self.0, rhs.0, "subtracts an infinity from itself");
        if rhs.0 < 0 {
            TimeDelta(i64::MAX)
        } else {
            TimeDelta(i64::MIN)
        }
    }
}

/// TimeBase::operator-: the difference of the internal values, clamped.
impl Sub for Time {
    type Output = TimeDelta;
    fn sub(self, rhs: Time) -> TimeDelta {
        TimeDelta(self.internal().0.saturating_sub(rhs.internal().0))
    }
}

/// TimeBase::operator+: Microseconds(us_) + delta, so it clamps at base::Time::Max.
impl Add<TimeDelta> for Time {
    type Output = Time;
    fn add(self, rhs: TimeDelta) -> Time {
        Time::from_internal(self.internal() + rhs)
    }
}

/// TimeBase::operator-: Microseconds(us_) - delta.
impl Sub<TimeDelta> for Time {
    type Output = Time;
    fn sub(self, rhs: TimeDelta) -> Time {
        Time::from_internal(self.internal() - rhs)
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

    /// base::Time's arithmetic clamps: an SCT's timestamp of i64::MAX milliseconds is Time::Max.
    #[test]
    fn clamps_at_max() {
        assert!((Time::UNIX_EPOCH + TimeDelta::from_milliseconds(i64::MAX)).is_max());
        assert_eq!(
            Time::UNIX_EPOCH + TimeDelta::from_milliseconds(1_365_181_456_089),
            Time::from_milliseconds_since_unix_epoch(1_365_181_456_089)
        );
        assert!((Time::MAX + TimeDelta::from_seconds(60)).is_max());
        assert_eq!(TimeDelta::from_days(-69).in_days(), -69);
        assert_eq!(
            (TimeDelta::from_days(70) - TimeDelta::from_microseconds(1)).in_days(),
            69
        );
        assert_eq!(TimeDelta::MAX.in_days(), i32::MAX);
    }
}
