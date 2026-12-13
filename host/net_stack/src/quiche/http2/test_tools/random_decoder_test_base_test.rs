//! quiche/http2/test_tools/random_decoder_test_base_test.cc at 0b2bc13f, case for case except the two
//! CorruptEnumTest cases, whose subject is not ported (random_decoder_test_base.rs). The C++ callbacks read the
//! fixture's input buffer, which here is lent to decode_segments, so the fixture counts what each call consumed
//! and the callbacks read that.

use super::random_decoder_test_base::{
    RandomDecoderTest, RandomDecoderTestBase, SelectSize, Validator, validate_done_and_empty,
};
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;

const DATA: [u8; 8] = [0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07];
const RETURN_NON_ZERO_ON_FIRST: bool = true;
const MAY_RETURN_ZERO_ON_FIRST: bool = false;

/// What the callbacks may read: the call counts, the input consumed before this call, and their own state.
#[derive(Default)]
struct Ctx {
    start_decoding_calls: usize,
    resume_decoding_calls: usize,
    consumed: usize,
    decoded_since_start: usize,
}

type DecodingFn = Box<dyn FnMut(&mut Ctx, &mut DecodeBuffer<'_>) -> DecodeStatus>;

struct RandomDecoderTestTest {
    base: RandomDecoderTestBase,
    ctx: Ctx,
    stop_decode_on_done_calls: usize,
    start_decoding_fn: Option<DecodingFn>,
    resume_decoding_fn: Option<DecodingFn>,
    sub_stop_decode_on_done: bool,
    override_stop_decode_on_done: bool,
}

impl RandomDecoderTestTest {
    fn new() -> Self {
        Self {
            base: RandomDecoderTestBase::default(),
            ctx: Ctx::default(),
            stop_decode_on_done_calls: 0,
            start_decoding_fn: None,
            resume_decoding_fn: None,
            sub_stop_decode_on_done: true,
            override_stop_decode_on_done: true,
        }
    }

    fn call(&mut self, start: bool, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        let f = if start {
            &mut self.start_decoding_fn
        } else {
            &mut self.resume_decoding_fn
        };
        let status = match f {
            Some(f) => f(&mut self.ctx, db),
            None => DecodeStatus::DecodeError,
        };
        self.ctx.consumed += db.offset();
        status
    }
}

impl RandomDecoderTest for RandomDecoderTestTest {
    fn base(&mut self) -> &mut RandomDecoderTestBase {
        &mut self.base
    }

    fn start_decoding(&mut self, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        self.ctx.start_decoding_calls += 1;
        self.ctx.consumed = 0;
        self.call(true, db)
    }

    fn resume_decoding(&mut self, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        self.ctx.resume_decoding_calls += 1;
        self.call(false, db)
    }

    fn stop_decode_on_done(&mut self) -> bool {
        self.stop_decode_on_done_calls += 1;
        if self.override_stop_decode_on_done {
            return self.sub_stop_decode_on_done;
        }
        self.base.stop_decode_on_done
    }
}

/// Decodes one byte on the StartDecoding call, then stops.
#[test]
fn stop_on_start_partially_done() {
    let mut t = RandomDecoderTestTest::new();
    t.start_decoding_fn = Some(Box::new(|ctx, db| {
        assert_eq!(1, ctx.start_decoding_calls);
        // The buffer handed over is the input's.
        assert_eq!(DATA.as_ptr(), db.cursor().as_ptr());
        assert_eq!(DATA.len(), db.remaining());
        db.decode_uint8();
        DecodeStatus::DecodeDone
    }));

    let mut data_db = DecodeBuffer::new(&DATA);
    assert_eq!(
        DecodeStatus::DecodeDone,
        t.decode_segments(&mut data_db, &mut SelectSize::Remaining)
    );
    assert_eq!(1, data_db.offset());
    // StartDecoding is called once per call of DecodeSegments.
    assert_eq!(1, t.ctx.start_decoding_calls);
    assert_eq!(0, t.ctx.resume_decoding_calls);
    assert_eq!(1, t.stop_decode_on_done_calls);
}

/// Stops decoding on return from the first ResumeDecoding call.
#[test]
fn stop_on_resume_partially_done() {
    let mut t = RandomDecoderTestTest::new();
    t.start_decoding_fn = Some(Box::new(|ctx, db| {
        assert_eq!(1, ctx.start_decoding_calls);
        db.decode_uint8();
        DecodeStatus::DecodeInProgress
    }));
    t.resume_decoding_fn = Some(Box::new(|ctx, db| {
        assert_eq!(1, ctx.resume_decoding_calls);
        // The buffer handed over starts at the input's cursor.
        assert_eq!(DATA[ctx.consumed..].as_ptr(), db.cursor().as_ptr());
        db.decode_uint16();
        DecodeStatus::DecodeDone
    }));

    // The base honours its member stop_decode_on_done.
    t.override_stop_decode_on_done = false;
    t.base.stop_decode_on_done = true;

    let mut data_db = DecodeBuffer::new(&DATA);
    assert_eq!(
        DecodeStatus::DecodeDone,
        t.decode_segments(&mut data_db, &mut SelectSize::Remaining)
    );
    assert_eq!(3, data_db.offset());
    assert_eq!(1, t.ctx.start_decoding_calls);
    assert_eq!(1, t.ctx.resume_decoding_calls);
    assert_eq!(1, t.stop_decode_on_done_calls);
}

/// Decodes random-sized chunks, always reporting DecodeInProgress.
#[test]
fn in_progress_when_empty() {
    let mut t = RandomDecoderTestTest::new();
    t.start_decoding_fn = Some(Box::new(|ctx, db| {
        assert_eq!(1, ctx.start_decoding_calls);
        // Consumes up to 2 bytes.
        if db.has_data() {
            db.decode_uint8();
            if db.has_data() {
                db.decode_uint8();
            }
        }
        DecodeStatus::DecodeInProgress
    }));
    t.resume_decoding_fn = Some(Box::new(|_, db| {
        // Consumes all there is.
        if db.has_data() {
            db.advance_cursor(db.remaining());
        }
        DecodeStatus::DecodeInProgress
    }));

    let mut data_db = DecodeBuffer::new(&DATA);
    assert_eq!(
        DecodeStatus::DecodeInProgress,
        t.decode_segments(
            &mut data_db,
            &mut SelectSize::Random {
                return_non_zero_on_first: MAY_RETURN_ZERO_ON_FIRST
            }
        )
    );
    assert!(data_db.empty());
    assert_eq!(1, t.ctx.start_decoding_calls);
    assert!(1 <= t.ctx.resume_decoding_calls);
    assert_eq!(0, t.stop_decode_on_done_calls);
}

#[test]
fn done_exactly_at_end() {
    let mut t = RandomDecoderTestTest::new();
    t.start_decoding_fn = Some(Box::new(|ctx, db| {
        assert_eq!(1, ctx.start_decoding_calls);
        assert_eq!(1, db.remaining());
        assert_eq!(1, db.full_size());
        db.decode_uint8();
        DecodeStatus::DecodeInProgress
    }));
    t.resume_decoding_fn = Some(Box::new(|ctx, db| {
        assert_eq!(1, db.remaining());
        assert_eq!(1, db.full_size());
        db.decode_uint8();
        if DATA.len() - ctx.consumed == 1 {
            return DecodeStatus::DecodeDone;
        }
        DecodeStatus::DecodeInProgress
    }));
    t.override_stop_decode_on_done = true;
    t.sub_stop_decode_on_done = true;

    let mut data_db = DecodeBuffer::new(&DATA);
    assert_eq!(
        DecodeStatus::DecodeDone,
        t.decode_segments(&mut data_db, &mut SelectSize::One)
    );
    assert_eq!(0, data_db.remaining());
    assert_eq!(1, t.ctx.start_decoding_calls);
    assert_eq!(DATA.len() - 1, t.ctx.resume_decoding_calls);
    // The decoder did not finish early, so StopDecodeOnDone was not needed.
    assert_eq!(0, t.stop_decode_on_done_calls);
}

#[test]
fn decode_several_ways_to_end() {
    // Each call consumes all it is given, and reports DecodeDone once all the input is consumed.
    fn shared_fn(ctx: &mut Ctx, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        ctx.decoded_since_start += db.remaining();
        db.advance_cursor(db.remaining());
        assert_eq!(0, db.remaining());
        if ctx.decoded_since_start == DATA.len() {
            return DecodeStatus::DecodeDone;
        }
        DecodeStatus::DecodeInProgress
    }
    let mut t = RandomDecoderTestTest::new();
    t.start_decoding_fn = Some(Box::new(|ctx, db| {
        ctx.decoded_since_start = 0;
        shared_fn(ctx, db)
    }));
    t.resume_decoding_fn = Some(Box::new(shared_fn));

    let validator = validate_done_and_empty(None);
    let mut data_db = DecodeBuffer::new(&DATA);
    assert!(
        t.decode_and_validate_several_ways(&mut data_db, MAY_RETURN_ZERO_ON_FIRST, &validator)
            .is_ok()
    );

    // The end was reached.
    assert_eq!(0, data_db.remaining());
    // There are 4 ways of decoding.
    assert_eq!(4, t.ctx.start_decoding_calls);
    // The decoder did not finish early, so StopDecodeOnDone was not needed.
    assert_eq!(0, t.stop_decode_on_done_calls);
}

#[test]
fn decode_two_ways_and_stop_early() {
    // On the second decoding, reports DecodeDone before the end.
    fn shared_fn(ctx: &mut Ctx, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        let mut amount = db.remaining();
        if ctx.start_decoding_calls == 2 && amount > 1 {
            amount = 1;
        }
        ctx.decoded_since_start += amount;
        db.advance_cursor(amount);
        if ctx.decoded_since_start == DATA.len() {
            return DecodeStatus::DecodeDone;
        }
        if ctx.decoded_since_start > 1 && ctx.start_decoding_calls == 2 {
            return DecodeStatus::DecodeDone;
        }
        DecodeStatus::DecodeInProgress
    }
    let mut t = RandomDecoderTestTest::new();
    t.start_decoding_fn = Some(Box::new(|ctx, db| {
        ctx.decoded_since_start = 0;
        shared_fn(ctx, db)
    }));
    t.resume_decoding_fn = Some(Box::new(shared_fn));

    // The first and second decodings succeed, but the second ends at another offset, which
    // DecodeAndValidateSeveralWays refuses.
    let validator: Validator<'_, RandomDecoderTestTest> = Box::new(|t, _, status| {
        if t.ctx.start_decoding_calls <= 2 && status != DecodeStatus::DecodeDone {
            return Err(format!("Expected DecodeStatus::kDecodeDone, not {status}"));
        }
        if t.ctx.start_decoding_calls > 2 {
            return Err(format!(
                "How did we get to pass {}",
                t.ctx.start_decoding_calls
            ));
        }
        Ok(())
    });
    let mut data_db = DecodeBuffer::new(&DATA);
    assert!(
        t.decode_and_validate_several_ways(&mut data_db, MAY_RETURN_ZERO_ON_FIRST, &validator)
            .is_err()
    );
    assert_eq!(2, t.ctx.start_decoding_calls);
    assert_eq!(1, t.stop_decode_on_done_calls);
}

#[test]
fn decode_three_ways_and_error() {
    // On the third decoding, ResumeDecoding reports DecodeError.
    fn shared_fn(ctx: &mut Ctx, db: &mut DecodeBuffer<'_>) -> DecodeStatus {
        if ctx.start_decoding_calls == 3 && ctx.decoded_since_start > 0 {
            return DecodeStatus::DecodeError;
        }
        let mut amount = db.remaining();
        if ctx.start_decoding_calls == 3 && amount > 1 {
            amount = 1;
        }
        ctx.decoded_since_start += amount;
        db.advance_cursor(amount);
        if ctx.decoded_since_start == DATA.len() {
            return DecodeStatus::DecodeDone;
        }
        DecodeStatus::DecodeInProgress
    }
    let mut t = RandomDecoderTestTest::new();
    t.start_decoding_fn = Some(Box::new(|ctx, db| {
        ctx.decoded_since_start = 0;
        shared_fn(ctx, db)
    }));
    t.resume_decoding_fn = Some(Box::new(shared_fn));

    let validator = validate_done_and_empty(None);
    let mut data_db = DecodeBuffer::new(&DATA);
    assert!(
        t.decode_and_validate_several_ways(&mut data_db, RETURN_NON_ZERO_ON_FIRST, &validator)
            .is_err()
    );
    assert_eq!(3, t.ctx.start_decoding_calls);
    assert_eq!(0, t.stop_decode_on_done_calls);
}
