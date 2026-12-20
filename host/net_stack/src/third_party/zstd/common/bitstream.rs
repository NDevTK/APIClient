//! zstd's common/bitstream.h, the decoder half: a bitstream read backward from its end (RFC 8878 §4.1 FSE and
//! §4.2.2 Huffman-Coded Streams), whose last byte's highest set bit marks where the useful bits start.
//!
//! The container holds the 64 bits ending at `ptr`; reads take its highest unconsumed bits. A stream read past
//! its start overflows: it is never refilled again and never reaches its end, so a decoder that ran out of
//! bits fails its end check whatever it decoded meanwhile.

use crate::third_party::zstd::common::zstd_internal::highbit32;
use crate::third_party::zstd::{ErrorCode, ZstdResult};

/// BIT_DStream_status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BitDStreamStatus {
    /// Fully refilled.
    Unfinished,
    /// The container reached the stream's start and is partly filled.
    EndOfBuffer,
    /// Every bit is consumed.
    Completed,
    /// More bits were consumed than the stream has.
    Overflow,
}

/// BIT_DStream_t over `src`. `ptr` is the index the container was loaded from; C's start is 0 and its
/// limitPtr is 8.
#[derive(Clone)]
pub struct BitDStream<'a> {
    container: u64,
    bits_consumed: u32,
    src: &'a [u8],
    ptr: usize,
    /// C points ptr at a static zero once the stream overflows.
    overflowed: bool,
}

const CONTAINER_BITS: u32 = 64;
const LIMIT: usize = 8;

impl<'a> BitDStream<'a> {
    /// BIT_initDStream: a stream over all of `src`, or an error when `src` is empty or its last byte holds no
    /// end mark.
    pub fn new(src: &'a [u8]) -> ZstdResult<Self> {
        if src.is_empty() {
            return Err(ErrorCode::SrcSizeWrong);
        }
        let last_byte = src[src.len() - 1];
        let mut bits_consumed = if last_byte != 0 {
            8 - highbit32(u32::from(last_byte))
        } else {
            0
        };
        let (ptr, container) = if src.len() >= 8 {
            let ptr = src.len() - 8;
            if last_byte == 0 {
                return Err(ErrorCode::Generic);
            }
            (ptr, read_le64(&src[ptr..]))
        } else {
            let mut container = u64::from(src[0]);
            for (i, &b) in src.iter().enumerate().skip(1) {
                container += u64::from(b) << (8 * i);
            }
            if last_byte == 0 {
                return Err(ErrorCode::CorruptionDetected);
            }
            bits_consumed += (8 - src.len() as u32) * 8;
            (0, container)
        };
        Ok(Self {
            container,
            bits_consumed,
            src,
            ptr,
            overflowed: false,
        })
    }

    /// BIT_lookBits: the next `nb_bits` bits, without consuming them; undefined (but safe) past the end.
    pub fn look_bits(&self, nb_bits: u32) -> u64 {
        // BIT_getMiddleBits as x86-64 computes it.
        let start = CONTAINER_BITS
            .wrapping_sub(self.bits_consumed)
            .wrapping_sub(nb_bits);
        (self.container >> (start & 63)) & ((1u64 << nb_bits) - 1)
    }

    /// BIT_lookBitsFast: as look_bits, for `nb_bits` of at least 1.
    pub fn look_bits_fast(&self, nb_bits: u32) -> u64 {
        debug_assert!(nb_bits >= 1, "a fast read of no bits");
        (self.container << (self.bits_consumed & 63)) >> ((CONTAINER_BITS - nb_bits) & 63)
    }

    /// BIT_skipBits.
    pub fn skip_bits(&mut self, nb_bits: u32) {
        self.bits_consumed += nb_bits;
    }

    /// BIT_readBits.
    pub fn read_bits(&mut self, nb_bits: u32) -> u64 {
        let value = self.look_bits(nb_bits);
        self.skip_bits(nb_bits);
        value
    }

    /// BIT_readBitsFast.
    pub fn read_bits_fast(&mut self, nb_bits: u32) -> u64 {
        let value = self.look_bits_fast(nb_bits);
        self.skip_bits(nb_bits);
        value
    }

    fn load(&mut self) {
        self.container = read_le64(&self.src[self.ptr..]);
    }

    /// BIT_reloadDStream_internal.
    fn reload_internal(&mut self) -> BitDStreamStatus {
        assert!(
            self.bits_consumed <= CONTAINER_BITS,
            "a refill after {} bits",
            self.bits_consumed
        );
        self.ptr -= (self.bits_consumed >> 3) as usize;
        self.bits_consumed &= 7;
        self.load();
        BitDStreamStatus::Unfinished
    }

    /// BIT_reloadDStreamFast: refills while at least eight bytes remain before `ptr`.
    pub fn reload_fast(&mut self) -> BitDStreamStatus {
        debug_assert!(!self.overflowed, "a fast refill of an overflowed stream");
        if self.ptr < LIMIT {
            return BitDStreamStatus::Overflow;
        }
        self.reload_internal()
    }

    /// BIT_reloadDStream: refills the container from the bytes before it, as far as the stream's start.
    pub fn reload(&mut self) -> BitDStreamStatus {
        if self.bits_consumed > CONTAINER_BITS {
            // Overflow: a stream stays overflowed, and its container keeps what it held.
            self.overflowed = true;
            return BitDStreamStatus::Overflow;
        }
        debug_assert!(
            !self.overflowed,
            "an overflowed stream keeps its consumed count"
        );
        if self.ptr >= LIMIT {
            return self.reload_internal();
        }
        if self.ptr == 0 {
            if self.bits_consumed < CONTAINER_BITS {
                return BitDStreamStatus::EndOfBuffer;
            }
            return BitDStreamStatus::Completed;
        }
        // 0 < ptr < 8: a cautious refill that stops at the start.
        let mut nb_bytes = (self.bits_consumed >> 3) as usize;
        let mut result = BitDStreamStatus::Unfinished;
        if self.ptr < nb_bytes {
            nb_bytes = self.ptr;
            result = BitDStreamStatus::EndOfBuffer;
        }
        self.ptr -= nb_bytes;
        self.bits_consumed -= (nb_bytes * 8) as u32;
        self.load();
        result
    }

    /// BIT_endOfDStream: every bit read, and none past the start.
    pub fn end_of_stream(&self) -> bool {
        !self.overflowed && self.ptr == 0 && self.bits_consumed == CONTAINER_BITS
    }
}

fn read_le64(p: &[u8]) -> u64 {
    u64::from_le_bytes(p[..8].try_into().expect("eight bytes"))
}

#[cfg(test)]
mod tests {
    use super::{BitDStream, BitDStreamStatus};
    use crate::third_party::zstd::ErrorCode;

    /// RFC 8878 §4.2.2's example, "0145" as 00010000 00001101: after the end mark, 1, 01, 0001, 0000 read
    /// backward.
    #[test]
    fn rfc_example_reads_backward() {
        let src = [0b0001_0000, 0b0000_1101];
        let mut s = BitDStream::new(&src).unwrap();
        assert_eq!(s.read_bits(1), 1);
        assert_eq!(s.read_bits(2), 0b01);
        assert_eq!(s.read_bits(4), 0b0001);
        assert_eq!(s.read_bits(4), 0b0000);
        assert_eq!(s.reload(), BitDStreamStatus::Completed);
        assert!(s.end_of_stream());
    }

    /// A long stream refills through its middle, ends exactly, and overflows when read past its start.
    #[test]
    fn refills_end_and_overflow() {
        // 20 bytes: nineteen 0xA5 and a final byte whose end mark leaves 3 useful bits (0b1_101).
        let mut src = vec![0xA5u8; 19];
        src.push(0b0000_1101);
        let total = 19 * 8 + 3;
        let mut s = BitDStream::new(&src).unwrap();
        let mut read = 0;
        let mut bits = Vec::new();
        while read < total {
            let n = 5.min(total - read);
            bits.push((s.read_bits(n), n));
            read += n;
            s.reload();
        }
        assert!(s.end_of_stream());
        // The first three useful bits are the last byte's, 101; then 0xA5's bits from the high end.
        assert_eq!(bits[0], (0b1_0110, 5));
        let mut over = s.clone();
        over.read_bits(1);
        assert_eq!(over.reload(), BitDStreamStatus::Overflow);
        assert!(!over.end_of_stream());
        over.read_bits(7);
        assert_eq!(over.reload(), BitDStreamStatus::Overflow);

        assert_eq!(BitDStream::new(&[]).err(), Some(ErrorCode::SrcSizeWrong));
        assert_eq!(
            BitDStream::new(&[1, 0]).err(),
            Some(ErrorCode::CorruptionDetected)
        );
        assert_eq!(
            BitDStream::new(&[1; 9].map(|_| 0)).err(),
            Some(ErrorCode::Generic)
        );
    }
}
