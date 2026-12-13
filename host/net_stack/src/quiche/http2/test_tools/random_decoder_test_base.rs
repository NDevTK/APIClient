//! quiche/http2/test_tools/random_decoder_test_base.cc at 0b2bc13f: RandomDecoderTest, the base of tests that
//! decode one input cut into buffers at many boundaries, as transport may cut it, and check each decoding.
//!
//! A test fixture implements the trait's start_decoding and resume_decoding. A validator is handed the fixture
//! with the input and the final status, where the C++ lambda captures `this`. CorruptEnum is not ported: a Rust
//! enum cannot hold a value outside its variants, so the states it exercised are unrepresentable.

use super::http2_random::Http2Random;
use super::verify_macros::{AssertionResult, http2_verify_eq, http2_verify_success};
use crate::quiche::http2::core::http2_constants::stream_id_mask;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;

/// Checks a decoding: the fixture, the input with its cursor advanced past what was decoded, and the status.
pub type Validator<'v, T> =
    Box<dyn Fn(&T, &DecodeBuffer<'_>, DecodeStatus) -> AssertionResult + 'v>;
/// A validator that reads only the fixture.
pub type NoArgValidator<'v, T> = Box<dyn Fn(&T) -> AssertionResult + 'v>;

/// The size of the next buffer to decode, from whether it is the first, the offset into the input and the bytes
/// remaining; zero is allowed. These are the selectors RandomDecoderTest provides.
pub enum SelectSize {
    /// All that remains.
    Remaining,
    /// One byte at a time.
    One,
    /// Alternately zero and one byte, starting with one when the flag is set.
    ZeroAndOne { zero_next: bool },
    /// Random sizes, the first non-zero when the flag is set.
    Random { return_non_zero_on_first: bool },
}

impl SelectSize {
    pub fn zero_and_one(return_non_zero_on_first: bool) -> Self {
        SelectSize::ZeroAndOne {
            zero_next: !return_non_zero_on_first,
        }
    }

    fn select(&mut self, first: bool, remaining: usize, random: &mut Http2Random) -> usize {
        match self {
            SelectSize::Remaining => remaining,
            SelectSize::One => 1,
            SelectSize::ZeroAndOne { zero_next } => {
                let size = if *zero_next { 0 } else { 1 };
                *zero_next = !*zero_next;
                size
            }
            SelectSize::Random {
                return_non_zero_on_first,
            } => {
                let r = random.rand32() as usize;
                if first && *return_non_zero_on_first {
                    assert!(0 < remaining);
                    if remaining == 1 {
                        return 1;
                    }
                    return 1 + (r % remaining); // In [1, remaining).
                }
                r % (remaining + 1) // In [0, remaining].
            }
        }
    }
}

/// The base's state: its generator, and whether DecodeDone stops decoding.
pub struct RandomDecoderTestBase {
    pub random: Http2Random,
    pub stop_decode_on_done: bool,
}

impl Default for RandomDecoderTestBase {
    fn default() -> Self {
        Self {
            random: Http2Random::new(),
            stop_decode_on_done: true,
        }
    }
}

pub trait RandomDecoderTest: Sized {
    fn base(&mut self) -> &mut RandomDecoderTestBase;

    /// Starts decoding, perhaps with an empty buffer; a fixture resets its decoder here.
    fn start_decoding(&mut self, db: &mut DecodeBuffer<'_>) -> DecodeStatus;

    /// Continues the decoding start_decoding began.
    fn resume_decoding(&mut self, db: &mut DecodeBuffer<'_>) -> DecodeStatus;

    /// Whether DecodeDone ends the decoding.
    fn stop_decode_on_done(&mut self) -> bool {
        self.base().stop_decode_on_done
    }

    fn random(&mut self) -> &mut Http2Random {
        &mut self.base().random
    }

    fn rand_stream_id(&mut self) -> u32 {
        self.random().rand32() & stream_id_mask()
    }

    /// Decodes `original` in buffers sized by `select_size` until the input runs out, or DecodeDone is returned
    /// and stop_decode_on_done says to stop; returns the final status.
    fn decode_segments(
        &mut self,
        original: &mut DecodeBuffer<'_>,
        select_size: &mut SelectSize,
    ) -> DecodeStatus {
        let mut status = DecodeStatus::DecodeInProgress;
        let mut first = true;
        while first || original.has_data() {
            let remaining = original.remaining();
            let size = remaining.min(select_size.select(first, remaining, self.random()));
            let mut db = DecodeBuffer::new(&original.cursor()[..size]);
            if first {
                first = false;
                status = self.start_decoding(&mut db);
            } else {
                status = self.resume_decoding(&mut db);
            }
            // A decoder consumes some of what it is given, or it could loop forever.
            assert!(
                !(db.offset() == 0 && db.has_data() && status != DecodeStatus::DecodeError),
                "Decoder didn't make any progress; db.FullSize={} original.Offset={}",
                db.full_size(),
                original.offset()
            );
            original.advance_cursor(db.offset());
            match status {
                DecodeStatus::DecodeDone => {
                    if original.empty() || self.stop_decode_on_done() {
                        return DecodeStatus::DecodeDone;
                    }
                }
                DecodeStatus::DecodeInProgress => {}
                DecodeStatus::DecodeError => return DecodeStatus::DecodeError,
            }
        }
        status
    }

    /// decode_segments, then `validator` with the input as far as it was consumed.
    fn decode_segments_and_validate(
        &mut self,
        original: &mut DecodeBuffer<'_>,
        mut select_size: SelectSize,
        validator: &Validator<'_, Self>,
    ) -> AssertionResult {
        let status = self.decode_segments(original, &mut select_size);
        validator(self, original, status)
    }

    /// Decodes `original` several times with different cuts, validating each and checking that each consumed
    /// the same amount; returns the first failure. On success `original` is advanced by that amount.
    fn decode_and_validate_several_ways(
        &mut self,
        original: &mut DecodeBuffer<'_>,
        return_non_zero_on_first: bool,
        validator: &Validator<'_, Self>,
    ) -> AssertionResult {
        let original_remaining = original.remaining();
        let first_consumed;
        {
            // Fast decoding: all of the input at once.
            let mut input = DecodeBuffer::new(&original.cursor()[..original_remaining]);
            http2_verify_success!(
                self.decode_segments_and_validate(&mut input, SelectSize::Remaining, validator),
                "\nFailed with SelectRemaining; input.Offset={}; input.Remaining={}",
                input.offset(),
                input.remaining()
            );
            first_consumed = input.offset();
        }
        if original_remaining <= 30 {
            let mut input = DecodeBuffer::new(&original.cursor()[..original_remaining]);
            http2_verify_success!(
                self.decode_segments_and_validate(&mut input, SelectSize::One, validator),
                "\nFailed with SelectOne; input.Offset={}; input.Remaining={}",
                input.offset(),
                input.remaining()
            );
            http2_verify_eq!(first_consumed, input.offset(), "\nFailed with SelectOne");
        }
        if original_remaining <= 20 {
            let mut input = DecodeBuffer::new(&original.cursor()[..original_remaining]);
            http2_verify_success!(
                self.decode_segments_and_validate(
                    &mut input,
                    SelectSize::zero_and_one(return_non_zero_on_first),
                    validator
                ),
                "\nFailed with SelectZeroAndOne"
            );
            http2_verify_eq!(
                first_consumed,
                input.offset(),
                "\nFailed with SelectZeroAndOne; input.Offset={}; input.Remaining={}",
                input.offset(),
                input.remaining()
            );
        }
        {
            let mut input = DecodeBuffer::new(&original.cursor()[..original_remaining]);
            http2_verify_success!(
                self.decode_segments_and_validate(
                    &mut input,
                    SelectSize::Random {
                        return_non_zero_on_first
                    },
                    validator
                ),
                "\nFailed with SelectRandom; input.Offset={}; input.Remaining={}",
                input.offset(),
                input.remaining()
            );
            http2_verify_eq!(first_consumed, input.offset(), "\nFailed with SelectRandom");
        }
        http2_verify_eq!(original_remaining, original.remaining());
        original.advance_cursor(first_consumed);
        Ok(())
    }
}

/// A validator that accepts every decoding, as quiche's ToValidator(nullptr).
pub fn to_validator<'v, T>(validator: Option<Validator<'v, T>>) -> Validator<'v, T> {
    validator.unwrap_or_else(|| Box::new(|_, _, _| Ok(())))
}

/// Wraps `wrapped` in a check that decoding is done and the input empty.
pub fn validate_done_and_empty<'v, T: 'v>(wrapped: Option<Validator<'v, T>>) -> Validator<'v, T> {
    Box::new(move |t, input, status| {
        http2_verify_eq!(status, DecodeStatus::DecodeDone);
        http2_verify_eq!(0, input.remaining(), "\nOffset={}", input.offset());
        match &wrapped {
            Some(wrapped) => wrapped(t, input, status),
            None => Ok(()),
        }
    })
}

/// As validate_done_and_empty, for a validator that reads only the fixture.
pub fn validate_done_and_empty_no_arg<'v, T: 'v>(
    wrapped: NoArgValidator<'v, T>,
) -> Validator<'v, T> {
    validate_done_and_empty(Some(Box::new(move |t, _, _| wrapped(t))))
}

/// A validator that decoding failed.
pub fn validate_error<'v, T: 'v>() -> Validator<'v, T> {
    Box::new(|_, _, status| {
        http2_verify_eq!(status, DecodeStatus::DecodeError);
        Ok(())
    })
}

/// Wraps `wrapped` in a check that decoding is done and has consumed `offset` bytes.
pub fn validate_done_and_offset<'v, T: 'v>(
    offset: usize,
    wrapped: Option<Validator<'v, T>>,
) -> Validator<'v, T> {
    Box::new(move |t, input, status| {
        http2_verify_eq!(status, DecodeStatus::DecodeDone);
        http2_verify_eq!(offset, input.offset(), "\nRemaining={}", input.remaining());
        match &wrapped {
            Some(wrapped) => wrapped(t, input, status),
            None => Ok(()),
        }
    })
}

/// As validate_done_and_offset, for a validator that reads only the fixture.
pub fn validate_done_and_offset_no_arg<'v, T: 'v>(
    offset: usize,
    wrapped: NoArgValidator<'v, T>,
) -> Validator<'v, T> {
    validate_done_and_offset(offset, Some(Box::new(move |t, _, _| wrapped(t))))
}
