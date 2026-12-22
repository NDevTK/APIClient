//! quiche/http2/hpack/varint/hpack_varint_decoder.cc at ac027f30: decodes an HPACK integer (RFC 7541 §5.1
//! Integer Representation) resumably across buffers. `start` or `start_extended` takes the byte holding the
//! prefix, `resume` continues when either returned DecodeInProgress, and `value` is the result once done.
//!
//! An integer that does not fit in 64 bits, or that has more than ten extension bytes, is a DecodeError.

use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;

/// The offset that marks a finished decoding, which only debug builds record, to catch a `resume` or `value`
/// out of turn.
const OFFSET_DONE: u8 = u8::MAX;

#[derive(Default, Debug)]
pub struct HpackVarintDecoder {
    /// The integer accumulated so far; the result once decoding is done.
    value: u64,
    /// How far left the next extension byte's 7 bits shift: 0 for the first, 7 more for each after.
    offset: u8,
}

impl HpackVarintDecoder {
    /// Decodes from `prefix_value`, the integer's first byte, whose low `prefix_length` (3 to 8) bits hold its
    /// prefix, and from `db`, the bytes after it.
    pub fn start(
        &mut self,
        prefix_value: u8,
        prefix_length: u8,
        db: &mut DecodeBuffer<'_>,
    ) -> DecodeStatus {
        debug_assert!(
            (3..=8).contains(&prefix_length),
            "prefix_length {prefix_length}"
        );
        // The prefix's bits, all ones when an extension byte follows.
        let prefix_mask = ((1u16 << prefix_length) - 1) as u8;
        self.value = u64::from(prefix_value & prefix_mask);
        if self.value < u64::from(prefix_mask) {
            self.mark_done();
            return DecodeStatus::DecodeDone;
        }
        self.offset = 0;
        self.resume(db)
    }

    /// Decodes an integer whose caller has found the low `prefix_length` bits of its first byte all ones, so
    /// that extension bytes follow in `db`.
    pub fn start_extended(&mut self, prefix_length: u8, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        debug_assert!(
            (3..=8).contains(&prefix_length),
            "prefix_length {prefix_length}"
        );
        self.value = (1u64 << prefix_length) - 1;
        self.offset = 0;
        self.resume(db)
    }

    /// Continues after `start` or `start_extended` returned DecodeInProgress.
    pub fn resume(&mut self, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        // At most ten extension bytes: the offset is 0 for the first and 63 for the tenth.
        const MAX_OFFSET: u8 = 63;
        self.check_not_done();
        // The extension bytes before the tenth cannot overflow.
        while self.offset < MAX_OFFSET {
            if db.empty() {
                return DecodeStatus::DecodeInProgress;
            }
            let byte = db.decode_uint8();
            // A 7-bit value shifted left at most 56 places, added to at most 2^8 - 1 + 2^56 - 1.
            debug_assert!(self.offset <= 56, "offset {}", self.offset);
            let summand = u64::from(byte & 0x7f) << self.offset;
            debug_assert!(self.value <= u64::MAX - summand, "{self:?} + {summand}");
            self.value += summand;
            // The integer ends at a byte without the continuation bit.
            if byte & 0x80 == 0 {
                self.mark_done();
                return DecodeStatus::DecodeDone;
            }
            self.offset += 7;
        }
        if db.empty() {
            return DecodeStatus::DecodeInProgress;
        }
        debug_assert_eq!(MAX_OFFSET, self.offset);
        let byte = db.decode_uint8();
        // No extension byte may follow the tenth, and its bits must fit in the 64.
        if byte & 0x80 == 0 {
            let summand = u64::from(byte & 0x7f);
            if summand <= u64::MAX >> self.offset {
                let summand = summand << self.offset;
                if self.value <= u64::MAX - summand {
                    self.value += summand;
                    self.mark_done();
                    return DecodeStatus::DecodeDone;
                }
            }
        }
        self.mark_done();
        DecodeStatus::DecodeError
    }

    pub fn value(&self) -> u64 {
        self.check_done();
        self.value
    }

    /// Sets the result, for a caller that decoded a prefix-only integer itself.
    pub fn set_value(&mut self, v: u64) {
        self.mark_done();
        self.value = v;
    }

    fn mark_done(&mut self) {
        if cfg!(debug_assertions) {
            self.offset = OFFSET_DONE;
        }
    }

    fn check_not_done(&self) {
        debug_assert_ne!(OFFSET_DONE, self.offset, "resume after decoding finished");
    }

    fn check_done(&self) {
        debug_assert_eq!(OFFSET_DONE, self.offset, "value before decoding finished");
    }
}
