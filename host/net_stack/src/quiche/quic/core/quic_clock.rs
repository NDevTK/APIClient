//! quiche/quic/core/quic_clock.h at 0b2bc13f: the interface the connection reads time through.

use super::quic_time::{QuicTime, QuicWallTime};

pub trait QuicClock {
    /// A recent reading of the monotonic clock, which may lag Now() and is cheaper to read.
    fn approximate_now(&self) -> QuicTime;
    /// The monotonic clock's reading now.
    fn now(&self) -> QuicTime;
    /// The wall clock's reading now.
    fn wall_now(&self) -> QuicWallTime;
}
