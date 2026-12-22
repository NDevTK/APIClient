//! quiche/quic/core/quic_packet_number.cc at ac027f30: a full packet number (RFC 9000 §12.3 Packet Numbers), or
//! none. Comparing or doing arithmetic on the uninitialized value is a caller's bug; the arithmetic wraps as
//! quiche's unsigned arithmetic does where its debug checks are off.

use std::cmp::Ordering;
use std::fmt;
use std::ops::{Add, AddAssign, Sub, SubAssign};

#[derive(Clone, Copy)]
pub struct QuicPacketNumber {
    packet_number: u64,
}

impl Default for QuicPacketNumber {
    /// The uninitialized packet number.
    fn default() -> Self {
        Self {
            packet_number: Self::uninitialized_packet_number(),
        }
    }
}

impl QuicPacketNumber {
    /// An initialized packet number; u64::MAX is reserved for none.
    pub fn new(packet_number: u64) -> Self {
        debug_assert_ne!(
            Self::uninitialized_packet_number(),
            packet_number,
            "Use default constructor for uninitialized packet number"
        );
        Self { packet_number }
    }

    pub const fn uninitialized_packet_number() -> u64 {
        u64::MAX
    }

    /// Makes the packet number uninitialized.
    pub fn clear(&mut self) {
        self.packet_number = Self::uninitialized_packet_number();
    }

    /// Raises the packet number to `new_value` when that is initialized and larger, or this is uninitialized.
    pub fn update_max(&mut self, new_value: QuicPacketNumber) {
        if !new_value.is_initialized() {
            return;
        }
        if !self.is_initialized() {
            self.packet_number = new_value.to_uint64();
        } else {
            self.packet_number = self.packet_number.max(new_value.to_uint64());
        }
    }

    pub fn hash(&self) -> u64 {
        debug_assert!(self.is_initialized());
        self.packet_number
    }

    pub fn to_uint64(&self) -> u64 {
        debug_assert!(self.is_initialized());
        self.packet_number
    }

    pub fn is_initialized(&self) -> bool {
        self.packet_number != Self::uninitialized_packet_number()
    }

    /// ++p: advances by one and returns the new value.
    pub fn pre_increment(&mut self) -> Self {
        self.check_increment();
        self.packet_number = self.packet_number.wrapping_add(1);
        *self
    }

    /// p++: advances by one and returns the old value.
    pub fn post_increment(&mut self) -> Self {
        self.check_increment();
        let previous = *self;
        self.packet_number = self.packet_number.wrapping_add(1);
        previous
    }

    /// --p: steps back by one and returns the new value.
    pub fn pre_decrement(&mut self) -> Self {
        self.check_decrement();
        self.packet_number = self.packet_number.wrapping_sub(1);
        *self
    }

    /// p--: steps back by one and returns the old value.
    pub fn post_decrement(&mut self) -> Self {
        self.check_decrement();
        let previous = *self;
        self.packet_number = self.packet_number.wrapping_sub(1);
        previous
    }

    fn check_increment(&self) {
        debug_assert!(self.is_initialized());
        debug_assert!(
            self.packet_number < u64::MAX - 1,
            "{} + 1 reaches the uninitialized value",
            self.packet_number
        );
    }

    fn check_decrement(&self) {
        debug_assert!(self.is_initialized());
        debug_assert!(self.packet_number >= 1, "packet number 0 - 1");
    }

    fn check_comparable(lhs: &Self, rhs: &Self) {
        debug_assert!(
            lhs.is_initialized() && rhs.is_initialized(),
            "{lhs} vs. {rhs}"
        );
    }
}

impl fmt::Display for QuicPacketNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.is_initialized() {
            return f.write_str("uninitialized");
        }
        write!(f, "{}", self.packet_number)
    }
}

impl fmt::Debug for QuicPacketNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl PartialEq for QuicPacketNumber {
    fn eq(&self, other: &Self) -> bool {
        Self::check_comparable(self, other);
        self.packet_number == other.packet_number
    }
}

impl PartialOrd for QuicPacketNumber {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Self::check_comparable(self, other);
        Some(self.packet_number.cmp(&other.packet_number))
    }
}

impl Add<u64> for QuicPacketNumber {
    type Output = QuicPacketNumber;
    fn add(self, delta: u64) -> QuicPacketNumber {
        debug_assert!(self.is_initialized());
        debug_assert!(u64::MAX - self.to_uint64() > delta, "{self} + {delta}");
        QuicPacketNumber::new(self.packet_number.wrapping_add(delta))
    }
}

impl Sub<u64> for QuicPacketNumber {
    type Output = QuicPacketNumber;
    fn sub(self, delta: u64) -> QuicPacketNumber {
        debug_assert!(self.is_initialized());
        debug_assert!(self.to_uint64() >= delta, "{self} - {delta}");
        QuicPacketNumber::new(self.packet_number.wrapping_sub(delta))
    }
}

/// The distance from `rhs` up to `self`, which is not below it.
impl Sub<QuicPacketNumber> for QuicPacketNumber {
    type Output = u64;
    fn sub(self, rhs: QuicPacketNumber) -> u64 {
        debug_assert!(
            self.is_initialized() && rhs.is_initialized() && self >= rhs,
            "{self} vs. {rhs}"
        );
        self.packet_number.wrapping_sub(rhs.packet_number)
    }
}

impl AddAssign<u64> for QuicPacketNumber {
    fn add_assign(&mut self, delta: u64) {
        debug_assert!(self.is_initialized());
        debug_assert!(u64::MAX - self.to_uint64() > delta, "{self} += {delta}");
        self.packet_number = self.packet_number.wrapping_add(delta);
    }
}

impl SubAssign<u64> for QuicPacketNumber {
    fn sub_assign(&mut self, delta: u64) {
        debug_assert!(self.is_initialized());
        debug_assert!(self.to_uint64() >= delta, "{self} -= {delta}");
        self.packet_number = self.packet_number.wrapping_sub(delta);
    }
}
