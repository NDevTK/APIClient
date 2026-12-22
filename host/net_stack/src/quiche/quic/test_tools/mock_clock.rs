//! quiche/quic/test_tools/mock_clock.cc at ac027f30: a clock that moves only when the test advances it. Reset is
//! not ported until a ported test calls it.

use std::cell::Cell;

use crate::quiche::quic::core::quic_clock::QuicClock;
use crate::quiche::quic::core::quic_time::{QuicTime, QuicTimeDelta, QuicWallTime};

pub struct MockClock {
    now: Cell<QuicTime>,
}

impl Default for MockClock {
    /// A clock at QuicTime::zero().
    fn default() -> Self {
        Self {
            now: Cell::new(QuicTime::zero()),
        }
    }
}

impl MockClock {
    pub fn advance_time(&self, delta: QuicTimeDelta) {
        self.now.set(self.now.get() + delta);
    }
}

impl QuicClock for MockClock {
    fn approximate_now(&self) -> QuicTime {
        self.now.get()
    }

    fn now(&self) -> QuicTime {
        self.now.get()
    }

    /// Whole seconds since the clock's zero, read as seconds since the UNIX epoch.
    fn wall_now(&self) -> QuicWallTime {
        QuicWallTime::from_unix_seconds((self.now.get() - QuicTime::zero()).to_seconds() as u64)
    }
}
