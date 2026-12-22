//! quiche/quic/core/quic_bandwidth.cc at ac027f30: a bandwidth in bits per second, never negative.
//!
//! Where C++ mixes the signed bit rate with the unsigned kNumMicrosPerSecond or a QuicByteCount, the signed
//! operand converts to unsigned as C++'s usual arithmetic conversions convert it; the `as u64` casts below are
//! those conversions.

use std::fmt;
use std::ops::{Add, Mul, Sub};

use super::quic_constants::NUM_MICROS_PER_SECOND;
use super::quic_time::QuicTimeDelta;
use super::quic_types::QuicByteCount;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QuicBandwidth {
    bits_per_second: i64,
}

impl QuicBandwidth {
    /// The private constructor: a negative rate is zero.
    const fn new(bits_per_second: i64) -> Self {
        Self {
            bits_per_second: if bits_per_second >= 0 {
                bits_per_second
            } else {
                0
            },
        }
    }

    pub const fn zero() -> Self {
        Self::new(0)
    }

    pub const fn infinite() -> Self {
        Self::new(i64::MAX)
    }

    pub const fn from_bits_per_second(bits_per_second: i64) -> Self {
        Self::new(bits_per_second)
    }

    pub const fn from_k_bits_per_second(k_bits_per_second: i64) -> Self {
        Self::new(k_bits_per_second * 1000)
    }

    pub const fn from_bytes_per_second(bytes_per_second: i64) -> Self {
        Self::new(bytes_per_second * 8)
    }

    pub const fn from_k_bytes_per_second(k_bytes_per_second: i64) -> Self {
        Self::new(k_bytes_per_second * 8000)
    }

    /// FromBytesAndTimeDelta: at least 1 bit per second for any bytes at all.
    pub fn from_bytes_and_time_delta(bytes: QuicByteCount, delta: QuicTimeDelta) -> Self {
        if bytes == 0 {
            return Self::new(0);
        }
        let num_micro_bits = i64::try_from(8 * bytes * NUM_MICROS_PER_SECOND)
            .expect("the micro-bits fit an int64_t");
        if num_micro_bits < delta.to_microseconds() {
            return Self::new(1);
        }
        Self::new(num_micro_bits / delta.to_microseconds())
    }

    pub const fn to_bits_per_second(self) -> i64 {
        self.bits_per_second
    }

    pub const fn to_k_bits_per_second(self) -> i64 {
        self.bits_per_second / 1000
    }

    pub const fn to_bytes_per_second(self) -> i64 {
        self.bits_per_second / 8
    }

    pub const fn to_k_bytes_per_second(self) -> i64 {
        self.bits_per_second / 8000
    }

    /// ToBytesPerPeriodSafe: None where the product of the rate and the period would overflow or either is
    /// negative.
    pub const fn to_bytes_per_period_safe(
        self,
        time_period: QuicTimeDelta,
    ) -> Option<QuicByteCount> {
        match safe_multiply_non_negatives(self.bits_per_second, time_period.to_microseconds()) {
            Some(bits_per_second_times_microseconds) => {
                Some((bits_per_second_times_microseconds / 8) as u64 / NUM_MICROS_PER_SECOND)
            }
            None => None,
        }
    }

    /// ToBytesPerPeriod: the period may be negative; otherwise the product must not overflow.
    pub fn to_bytes_per_period(self, time_period: QuicTimeDelta) -> QuicByteCount {
        debug_assert!(
            time_period < QuicTimeDelta::zero()
                || self.to_bytes_per_period_safe(time_period).is_some(),
            "bits_per_second: {}, time_period: {} us",
            self.bits_per_second,
            time_period.to_microseconds()
        );
        (self.bits_per_second * time_period.to_microseconds() / 8) as u64 / NUM_MICROS_PER_SECOND
    }

    pub fn to_k_bytes_per_period(self, time_period: QuicTimeDelta) -> i64 {
        ((self.bits_per_second * time_period.to_microseconds() / 8000) as u64
            / NUM_MICROS_PER_SECOND) as i64
    }

    pub const fn is_zero(self) -> bool {
        self.bits_per_second == 0
    }

    pub const fn is_infinite(self) -> bool {
        self.bits_per_second == Self::infinite().to_bits_per_second()
    }

    /// TransferTime: how long `bytes` take at this rate; zero at the zero rate.
    pub fn transfer_time(self, bytes: QuicByteCount) -> QuicTimeDelta {
        if self.bits_per_second == 0 {
            return QuicTimeDelta::zero();
        }
        QuicTimeDelta::from_microseconds(
            (bytes * 8 * NUM_MICROS_PER_SECOND / self.bits_per_second as u64) as i64,
        )
    }

    /// ToDebuggingValue: bits and bytes per second, scaled to k, M or G from 80000 bits per second up.
    pub fn to_debugging_value(self) -> String {
        if self.bits_per_second < 80000 {
            return format!(
                "{} bits/s ({} bytes/s)",
                self.bits_per_second,
                self.bits_per_second / 8
            );
        }
        let (divisor, unit) = if self.bits_per_second < 8 * 1000 * 1000 {
            (1e3, 'k')
        } else if self.bits_per_second < 8 * 1000 * 1000 * 1000 {
            (1e6, 'M')
        } else {
            (1e9, 'G')
        };
        let bits_per_second_with_unit = self.bits_per_second as f64 / divisor;
        let bytes_per_second_with_unit = bits_per_second_with_unit / 8.0;
        format!(
            "{bits_per_second_with_unit:.2} {unit}bits/s ({bytes_per_second_with_unit:.2} {unit}bytes/s)"
        )
    }
}

/// SafeMultiplyNonNegatives.
const fn safe_multiply_non_negatives(a: i64, b: i64) -> Option<i64> {
    if a < 0 || b < 0 {
        return None;
    }
    if a == 0 || b == 0 {
        return Some(0);
    }
    if a > i64::MAX / b {
        return None;
    }
    Some(a * b)
}

impl Add for QuicBandwidth {
    type Output = QuicBandwidth;
    fn add(self, rhs: QuicBandwidth) -> QuicBandwidth {
        QuicBandwidth::new(self.bits_per_second + rhs.bits_per_second)
    }
}

impl Sub for QuicBandwidth {
    type Output = QuicBandwidth;
    fn sub(self, rhs: QuicBandwidth) -> QuicBandwidth {
        QuicBandwidth::new(self.bits_per_second - rhs.bits_per_second)
    }
}

/// operator*(QuicBandwidth, float): the product in single precision, as int64_t times float is, rounded half
/// away from zero (llround).
impl Mul<f32> for QuicBandwidth {
    type Output = QuicBandwidth;
    fn mul(self, rhs: f32) -> QuicBandwidth {
        QuicBandwidth::new((self.bits_per_second as f32 * rhs).round() as i64)
    }
}

impl Mul<QuicBandwidth> for f32 {
    type Output = QuicBandwidth;
    fn mul(self, rhs: QuicBandwidth) -> QuicBandwidth {
        rhs * self
    }
}

/// operator*(QuicBandwidth, QuicTime::Delta): the bytes per that period.
impl Mul<QuicTimeDelta> for QuicBandwidth {
    type Output = QuicByteCount;
    fn mul(self, rhs: QuicTimeDelta) -> QuicByteCount {
        self.to_bytes_per_period(rhs)
    }
}

impl Mul<QuicBandwidth> for QuicTimeDelta {
    type Output = QuicByteCount;
    fn mul(self, rhs: QuicBandwidth) -> QuicByteCount {
        rhs * self
    }
}

impl fmt::Display for QuicBandwidth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_debugging_value())
    }
}
