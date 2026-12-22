//! Chromium net/spdy/spdy_buffer_unittest.cc at 159.0.8154.112, case for case. IOBufferForRemainingDataOutlivesBuffer
//! writes into the IOBuffer after the SpdyBuffer is gone to catch a use-after-free; the port's shared bytes are
//! read-only, so the case reads them instead.

use std::cell::Cell;
use std::rc::Rc;

use super::spdy_buffer::{ConsumeCallback, ConsumeSource, SpdyBuffer};
use crate::quiche::http2::core::spdy_protocol::SpdySerializedFrame;

const DATA: &[u8] = b"hello!\0hi.\0";

/// A callback that adds each consume's size to `x` and expects `expected_consume_source`.
fn increment_by(x: &Rc<Cell<usize>>, expected_consume_source: ConsumeSource) -> ConsumeCallback {
    let x = Rc::clone(x);
    Box::new(move |delta, consume_source| {
        assert_eq!(expected_consume_source, consume_source);
        x.set(x.get() + delta);
    })
}

#[test]
fn frame_constructor() {
    let buffer = SpdyBuffer::from_frame(SpdySerializedFrame::new(DATA.to_vec()));

    assert_eq!(DATA.len(), buffer.get_remaining_size());
    assert_eq!(DATA, buffer.get_remaining());
}

#[test]
fn data_constructor() {
    let mut data = DATA.to_vec();
    let buffer = SpdyBuffer::new(&data);
    // This mutation shouldn't affect `buffer`'s data.
    data[0] = b'H';

    assert_ne!(data.as_ptr(), buffer.get_remaining().as_ptr());
    assert_eq!(DATA.len(), buffer.get_remaining_size());
    assert_eq!(DATA, buffer.get_remaining());
}

#[test]
fn consume() {
    let mut buffer = SpdyBuffer::new(DATA);

    let x1 = Rc::new(Cell::new(0));
    let x2 = Rc::new(Cell::new(0));
    buffer.add_consume_callback(increment_by(&x1, ConsumeSource::Consume));
    buffer.add_consume_callback(increment_by(&x2, ConsumeSource::Consume));

    assert_eq!(DATA, buffer.get_remaining());

    buffer.consume(5);
    assert_eq!(&DATA[5..], buffer.get_remaining());
    assert_eq!(5, x1.get());
    assert_eq!(5, x2.get());

    buffer.consume(DATA.len() - 5);
    assert_eq!(0, buffer.get_remaining_size());
    assert_eq!(DATA.len(), x1.get());
    assert_eq!(DATA.len(), x2.get());
}

#[test]
fn consume_on_destruction() {
    let x = Rc::new(Cell::new(0));

    {
        let mut buffer = SpdyBuffer::new(DATA);
        buffer.add_consume_callback(increment_by(&x, ConsumeSource::Discard));
    }

    assert_eq!(DATA.len(), x.get());
}

#[test]
fn get_io_buffer_for_remaining_data() {
    let mut buffer = SpdyBuffer::new(DATA);

    buffer.consume(5);
    let io_buffer = buffer.get_io_buffer_for_remaining_data();
    let io_buffer_size = buffer.get_remaining_size();
    let expected_data = &DATA[5..];
    assert_eq!(expected_data, &io_buffer.span()[..io_buffer_size]);

    buffer.consume(DATA.len() - 5);
    assert_eq!(expected_data, &io_buffer.span()[..io_buffer_size]);
}

#[test]
fn io_buffer_for_remaining_data_outlives_buffer() {
    let buffer = SpdyBuffer::new(DATA);
    let io_buffer = buffer.get_io_buffer_for_remaining_data();
    drop(buffer);

    assert_eq!(DATA, io_buffer.span());
}

/// The armed control: a consume reported as the wrong source fails the callback's expectation.
#[test]
#[should_panic(expected = "assertion `left == right` failed")]
fn negative_control_wrong_source() {
    let x = Rc::new(Cell::new(0));
    let mut buffer = SpdyBuffer::new(DATA);
    buffer.add_consume_callback(increment_by(&x, ConsumeSource::Discard));
    buffer.consume(1);
}
