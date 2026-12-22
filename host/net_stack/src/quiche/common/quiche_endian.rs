//! quiche/common/quiche_endian.h at ac027f30: conversion between host and network byte order, and the lengths of
//! RFC 9000 §16 Variable-Length Integer Encoding.
//!
//! quiche's conversions assume a little-endian host and always swap; these convert with `to_be`/`from_be`, which
//! agree on every target the host builds for and stay right on a big-endian one.

/// The byte order a reader or writer gives its fixed-width integers. A variable-length integer is always in
/// network order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Endianness {
    /// Big endian.
    NetworkByteOrder,
    /// The host's own order.
    HostByteOrder,
}

/// A fixed-width unsigned integer whose bytes can be reversed, for QuicheEndian::portable_byte_swap.
pub trait PortableByteSwap: Copy {
    fn byte_swapped(self) -> Self;
}

impl PortableByteSwap for u16 {
    fn byte_swapped(self) -> Self {
        self.swap_bytes()
    }
}

impl PortableByteSwap for u32 {
    fn byte_swapped(self) -> Self {
        self.swap_bytes()
    }
}

impl PortableByteSwap for u64 {
    fn byte_swapped(self) -> Self {
        self.swap_bytes()
    }
}

pub struct QuicheEndian;

impl QuicheEndian {
    pub fn host_to_net16(x: u16) -> u16 {
        x.to_be()
    }

    pub fn host_to_net32(x: u32) -> u32 {
        x.to_be()
    }

    pub fn host_to_net64(x: u64) -> u64 {
        x.to_be()
    }

    pub fn net_to_host16(x: u16) -> u16 {
        u16::from_be(x)
    }

    pub fn net_to_host32(x: u32) -> u32 {
        u32::from_be(x)
    }

    pub fn net_to_host64(x: u64) -> u64 {
        u64::from_be(x)
    }

    /// The value with its bytes reversed, whatever the host's order.
    pub fn portable_byte_swap<T: PortableByteSwap>(input: T) -> T {
        input.byte_swapped()
    }
}

/// How many bytes a variable-length integer takes; 0 means none is present. A newtype over the length, as
/// quiche's enum is, so lengths compare by size.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct QuicheVariableLengthIntegerLength(pub u8);

impl QuicheVariableLengthIntegerLength {
    pub const VARIABLE_LENGTH_INTEGER_LENGTH_0: Self = Self(0);
    pub const VARIABLE_LENGTH_INTEGER_LENGTH_1: Self = Self(1);
    pub const VARIABLE_LENGTH_INTEGER_LENGTH_2: Self = Self(2);
    pub const VARIABLE_LENGTH_INTEGER_LENGTH_4: Self = Self(4);
    pub const VARIABLE_LENGTH_INTEGER_LENGTH_8: Self = Self(8);
}

/// An IETF long header's Length field is written in the 2-byte encoding even when the length is below 64, so it
/// can be filled in once the length is known.
pub const QUICHE_DEFAULT_LONG_HEADER_LENGTH_LENGTH: QuicheVariableLengthIntegerLength =
    QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_2;

pub const ALL_QUICHE_VARIABLE_LENGTH_INTEGER_LENGTHS: [QuicheVariableLengthIntegerLength; 5] = [
    QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_0,
    QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_1,
    QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_2,
    QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_4,
    QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_8,
];
