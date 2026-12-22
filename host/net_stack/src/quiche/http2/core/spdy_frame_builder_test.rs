//! quiche/http2/core/spdy_frame_builder_test.cc at ac027f30. Its GetWritableBuffer case is ported; its
//! GetWritableOutput and GetWritableOutputNegative cases test the ZeroCopyOutputBuffer mode, which is not ported.
//! Added: the frame header begin_new_frame writes, and negative controls that a write past the capacity, or a
//! frame begun past a frame left open, is refused.

use super::spdy_frame_builder::SpdyFrameBuilder;
use super::spdy_protocol::SpdyFrameType;
#[cfg(debug_assertions)]
use crate::quiche::http2::test_tools::quiche_test::expect_debug_death;

/// The writable buffer builds a serialized frame.
#[test]
fn get_writable_buffer() {
    const BUILDER_SIZE: usize = 10;
    let mut builder = SpdyFrameBuilder::new(BUILDER_SIZE);
    let writable_buffer = builder.peer_get_writable_buffer(BUILDER_SIZE).unwrap();
    writable_buffer.fill(!1);
    assert!(builder.seek(BUILDER_SIZE));
    let frame = builder.take();
    let expected = [!1u8; BUILDER_SIZE];
    assert_eq!(expected.as_slice(), frame.data());
}

/// begin_new_frame writes the 9-octet frame header, its Length field the rest of the capacity; a frame begun
/// with a length after it starts where the first ends.
#[test]
fn begin_new_frame_writes_header() {
    let mut builder = SpdyFrameBuilder::new(9 + 4 + 9);
    assert!(builder.begin_new_frame_with_length(SpdyFrameType::WINDOW_UPDATE, 0, 3, 4));
    assert!(builder.write_uint32(0x01020304));
    assert!(builder.begin_new_frame_with_length(SpdyFrameType::SETTINGS, 1, 0, 0));
    assert_eq!(22, builder.length());
    let frame = builder.take();
    assert_eq!(
        [
            0, 0, 4, 8, 0, 0, 0, 0, 3, 1, 2, 3, 4, //
            0, 0, 0, 4, 1, 0, 0, 0, 0
        ]
        .as_slice(),
        frame.data()
    );

    let mut builder = SpdyFrameBuilder::new(9 + 8);
    assert!(builder.begin_new_frame(SpdyFrameType::PING, 1, 0));
    assert!(builder.write_uint64(0x0102030405060708));
    assert_eq!(
        [0, 0, 8, 6, 1, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8].as_slice(),
        builder.take().data()
    );
}

#[cfg(debug_assertions)]
/// Negative control: a write past the capacity is a bug in the caller that sized the builder.
#[test]
fn negative_control_write_past_capacity() {
    expect_debug_death(
        || {
            let mut builder = SpdyFrameBuilder::new(3);
            builder.write_uint32(1)
        },
        "Requested: 4 capacity: 3 used: 0",
    );
}

#[cfg(debug_assertions)]
/// Negative control: begin_new_frame after a frame with octets in it is refused in a debug build.
#[test]
fn negative_control_begin_after_open_frame() {
    expect_debug_death(
        || {
            let mut builder = SpdyFrameBuilder::new(30);
            builder.begin_new_frame(SpdyFrameType::PING, 0, 0);
            builder.begin_new_frame(SpdyFrameType::PING, 0, 0)
        },
        "a frame is begun after an unfinished one",
    );
}
