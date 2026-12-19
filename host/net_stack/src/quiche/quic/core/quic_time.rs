//! quiche/quic/core/quic_time.cc at 0b2bc13f: QuicTimeDelta, a signed span of microseconds; QuicTime, a point on
//! a QuicClock's monotonic timeline, where 0 is uninitialized; and QuicWallTime, microseconds since the UNIX
//! epoch. Arithmetic past the 64-bit range is a caller's bug, as signed overflow is in quiche.

use std::fmt;
use std::ops::{Add, Mul, Shl, Shr, Sub};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QuicTimeDelta {
    time_offset: i64,
}

/// QuicTime::Delta.
pub type Delta = QuicTimeDelta;

impl QuicTimeDelta {
    /// The offset that stands for an infinite span.
    const INFINITE_TIME_US: i64 = i64::MAX;

    pub const fn zero() -> Self {
        Self { time_offset: 0 }
    }

    pub const fn infinite() -> Self {
        Self {
            time_offset: Self::INFINITE_TIME_US,
        }
    }

    pub const fn from_seconds(secs: i64) -> Self {
        Self {
            time_offset: secs * 1000 * 1000,
        }
    }

    pub const fn from_milliseconds(ms: i64) -> Self {
        Self {
            time_offset: ms * 1000,
        }
    }

    /// `ms` milliseconds, or None when the microseconds overflow 64 bits; never infinite.
    pub const fn try_from_milliseconds(ms: i64) -> Option<Self> {
        if ms > i64::MAX / 1000 || ms < i64::MIN / 1000 {
            return None;
        }
        Some(Self {
            time_offset: ms * 1000,
        })
    }

    pub const fn from_microseconds(us: i64) -> Self {
        Self { time_offset: us }
    }

    pub const fn to_seconds(&self) -> i64 {
        self.time_offset / 1000 / 1000
    }

    pub const fn to_milliseconds(&self) -> i64 {
        self.time_offset / 1000
    }

    pub const fn to_microseconds(&self) -> i64 {
        self.time_offset
    }

    pub const fn is_zero(&self) -> bool {
        self.time_offset == 0
    }

    pub const fn is_infinite(&self) -> bool {
        self.time_offset == Self::INFINITE_TIME_US
    }

    /// The value in the largest unit that shows it exactly: "3s", "3001ms", "3000001us".
    pub fn to_debugging_value(&self) -> String {
        const MILLISECOND_IN_MICROSECONDS: i64 = 1000;
        const SECOND_IN_MICROSECONDS: i64 = 1000 * MILLISECOND_IN_MICROSECONDS;
        let absolute_value = self.time_offset.unsigned_abs();
        if absolute_value >= SECOND_IN_MICROSECONDS as u64
            && absolute_value.is_multiple_of(SECOND_IN_MICROSECONDS as u64)
        {
            return format!("{}s", self.time_offset / SECOND_IN_MICROSECONDS);
        }
        if absolute_value >= MILLISECOND_IN_MICROSECONDS as u64
            && absolute_value.is_multiple_of(MILLISECOND_IN_MICROSECONDS as u64)
        {
            return format!("{}ms", self.time_offset / MILLISECOND_IN_MICROSECONDS);
        }
        format!("{}us", self.time_offset)
    }
}

impl fmt::Display for QuicTimeDelta {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_debugging_value())
    }
}

impl fmt::Debug for QuicTimeDelta {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_debugging_value())
    }
}

impl Shl<u32> for QuicTimeDelta {
    type Output = QuicTimeDelta;
    fn shl(self, rhs: u32) -> QuicTimeDelta {
        QuicTimeDelta::from_microseconds(self.time_offset << rhs)
    }
}

impl Shr<u32> for QuicTimeDelta {
    type Output = QuicTimeDelta;
    fn shr(self, rhs: u32) -> QuicTimeDelta {
        QuicTimeDelta::from_microseconds(self.time_offset >> rhs)
    }
}

impl Add for QuicTimeDelta {
    type Output = QuicTimeDelta;
    fn add(self, rhs: QuicTimeDelta) -> QuicTimeDelta {
        QuicTimeDelta::from_microseconds(self.time_offset + rhs.time_offset)
    }
}

impl Sub for QuicTimeDelta {
    type Output = QuicTimeDelta;
    fn sub(self, rhs: QuicTimeDelta) -> QuicTimeDelta {
        QuicTimeDelta::from_microseconds(self.time_offset - rhs.time_offset)
    }
}

impl Mul<i32> for QuicTimeDelta {
    type Output = QuicTimeDelta;
    fn mul(self, rhs: i32) -> QuicTimeDelta {
        QuicTimeDelta::from_microseconds(self.time_offset * i64::from(rhs))
    }
}

/// Rounded to the nearest microsecond, halves away from zero, as std::llround.
impl Mul<f64> for QuicTimeDelta {
    type Output = QuicTimeDelta;
    fn mul(self, rhs: f64) -> QuicTimeDelta {
        QuicTimeDelta::from_microseconds((self.time_offset as f64 * rhs).round() as i64)
    }
}

impl Mul<QuicTimeDelta> for i32 {
    type Output = QuicTimeDelta;
    fn mul(self, rhs: QuicTimeDelta) -> QuicTimeDelta {
        rhs * self
    }
}

impl Mul<QuicTimeDelta> for f64 {
    type Output = QuicTimeDelta;
    fn mul(self, rhs: QuicTimeDelta) -> QuicTimeDelta {
        rhs * self
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QuicTime {
    time: i64,
}

impl QuicTime {
    pub const fn zero() -> Self {
        Self { time: 0 }
    }

    pub const fn infinite() -> Self {
        Self {
            time: QuicTimeDelta::INFINITE_TIME_US,
        }
    }

    pub fn to_debugging_value(&self) -> i64 {
        self.time
    }

    pub fn is_initialized(&self) -> bool {
        self.time != 0
    }
}

impl fmt::Display for QuicTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.time)
    }
}

impl fmt::Debug for QuicTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.time)
    }
}

impl Add<QuicTimeDelta> for QuicTime {
    type Output = QuicTime;
    fn add(self, rhs: QuicTimeDelta) -> QuicTime {
        QuicTime {
            time: self.time + rhs.time_offset,
        }
    }
}

impl Sub<QuicTimeDelta> for QuicTime {
    type Output = QuicTime;
    fn sub(self, rhs: QuicTimeDelta) -> QuicTime {
        QuicTime {
            time: self.time - rhs.time_offset,
        }
    }
}

impl Sub for QuicTime {
    type Output = QuicTimeDelta;
    fn sub(self, rhs: QuicTime) -> QuicTimeDelta {
        QuicTimeDelta::from_microseconds(self.time - rhs.time)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct QuicWallTime {
    microseconds: u64,
}

impl QuicWallTime {
    pub const fn from_unix_seconds(seconds: u64) -> Self {
        Self {
            microseconds: seconds * 1_000_000,
        }
    }

    pub const fn from_unix_microseconds(microseconds: u64) -> Self {
        Self { microseconds }
    }

    pub const fn zero() -> Self {
        Self { microseconds: 0 }
    }

    pub fn to_unix_seconds(&self) -> u64 {
        self.microseconds / 1_000_000
    }

    pub fn to_unix_microseconds(&self) -> u64 {
        self.microseconds
    }

    pub fn is_after(&self, other: QuicWallTime) -> bool {
        self.microseconds > other.microseconds
    }

    pub fn is_before(&self, other: QuicWallTime) -> bool {
        self.microseconds < other.microseconds
    }

    pub fn is_zero(&self) -> bool {
        self.microseconds == 0
    }

    /// The distance between the two times, capped at the largest finite-looking delta.
    pub fn absolute_difference(&self, other: QuicWallTime) -> QuicTimeDelta {
        let d = self.microseconds.abs_diff(other.microseconds);
        QuicTimeDelta::from_microseconds(i64::try_from(d).unwrap_or(i64::MAX))
    }

    /// The time `delta` later, saturating at the largest time. quiche adds the delta's microseconds as an
    /// unsigned value, so a negative delta wraps and saturates the same way.
    #[must_use]
    pub fn add(&self, delta: QuicTimeDelta) -> QuicWallTime {
        let microseconds = self
            .microseconds
            .wrapping_add(delta.to_microseconds() as u64);
        if microseconds < self.microseconds {
            return QuicWallTime::from_unix_microseconds(u64::MAX);
        }
        QuicWallTime::from_unix_microseconds(microseconds)
    }

    /// The time `delta` earlier, saturating at zero; a negative delta wraps and saturates the same way.
    #[must_use]
    pub fn subtract(&self, delta: QuicTimeDelta) -> QuicWallTime {
        let microseconds = self
            .microseconds
            .wrapping_sub(delta.to_microseconds() as u64);
        if microseconds > self.microseconds {
            return QuicWallTime::zero();
        }
        QuicWallTime::from_unix_microseconds(microseconds)
    }
}

impl Sub for QuicWallTime {
    type Output = QuicTimeDelta;
    /// The signed difference, as quiche's subtraction of the unsigned microseconds read as int64_t.
    fn sub(self, rhs: QuicWallTime) -> QuicTimeDelta {
        QuicTimeDelta::from_microseconds(self.microseconds.wrapping_sub(rhs.microseconds) as i64)
    }
}
