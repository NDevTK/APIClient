//! quiche/http2/hpack/decoder/hpack_decoder_string_buffer_test.cc at 0b2bc13f, case for case. Each data call is
//! handed the input that holds it, here the test's own string, and so is each read. The identity rows check
//! that an unbuffered string is the input's own bytes and a buffered one a copy. Negative controls check that
//! data from outside the input it is handed with, and a read of an unbuffered string against another input, are
//! refused.

use super::hpack_decoder_string_buffer::{Backing, HpackDecoderStringBuffer, State};
use crate::quiche::http2::test_tools::verify_macros::{
    AssertionResult, expect_success, http2_verify_true,
};

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// Whether the buffer's debug string, read against `input`, contains each of `strs`.
fn verify_log_has_substrs(
    buf: &HpackDecoderStringBuffer,
    input: &[u8],
    strs: &[&str],
) -> AssertionResult {
    let dbg_str = buf.debug_string(input);
    for expected in strs {
        http2_verify_true!(dbg_str.contains(expected), "{dbg_str:?} lacks {expected:?}");
    }
    Ok(())
}

#[test]
fn plain_whole() {
    let mut buf = HpackDecoderStringBuffer::default();
    let data: &[u8] = b"some text.";
    assert_eq!(buf.state_for_testing(), State::Reset);

    buf.on_start(false, data.len());
    assert_eq!(buf.state_for_testing(), State::Collecting);
    assert_eq!(buf.backing_for_testing(), Backing::Reset);
    assert!(buf.on_data(data, data));
    assert_eq!(buf.state_for_testing(), State::Collecting);
    assert_eq!(buf.backing_for_testing(), Backing::Unbuffered);
    assert!(buf.on_end());
    assert_eq!(buf.state_for_testing(), State::Complete);
    assert_eq!(buf.backing_for_testing(), Backing::Unbuffered);
    assert_eq!(0, buf.buffered_length());
    expect_success(verify_log_has_substrs(
        &buf,
        data,
        &["state=COMPLETE", "backing=UNBUFFERED", "value: some text."],
    ));

    // The string is the input's own bytes.
    assert_eq!(data.as_ptr(), buf.str(data).as_ptr());
    assert_eq!(data.len(), buf.str(data).len());

    // Buffered, the string is the same bytes in another place.
    buf.buffer_string_if_unbuffered(data);
    assert_eq!(buf.backing_for_testing(), Backing::Buffered);
    assert_eq!(buf.buffered_length(), data.len());
    assert_eq!(data, buf.str(data));
    assert_ne!(data.as_ptr(), buf.str(data).as_ptr());
    expect_success(verify_log_has_substrs(
        &buf,
        data,
        &["state=COMPLETE", "backing=BUFFERED", "buffer: some text."],
    ));
}

#[test]
fn plain_split() {
    let mut buf = HpackDecoderStringBuffer::default();
    let data: &[u8] = b"some text.";
    let (part1, part2) = data.split_at(1);
    assert_eq!(buf.state_for_testing(), State::Reset);
    buf.on_start(false, data.len());
    assert_eq!(buf.state_for_testing(), State::Collecting);
    assert_eq!(buf.backing_for_testing(), Backing::Reset);

    // A part of the string is buffered.
    assert!(buf.on_data(part1, part1));
    assert_eq!(buf.state_for_testing(), State::Collecting);
    assert_eq!(buf.backing_for_testing(), Backing::Buffered);
    assert_eq!(buf.buffered_length(), part1.len());

    assert!(buf.on_data(part2, part2));
    assert_eq!(buf.state_for_testing(), State::Collecting);
    assert_eq!(buf.backing_for_testing(), Backing::Buffered);
    assert_eq!(buf.buffered_length(), data.len());

    assert!(buf.on_end());
    assert_eq!(buf.state_for_testing(), State::Complete);
    assert_eq!(buf.backing_for_testing(), Backing::Buffered);
    assert_eq!(buf.buffered_length(), data.len());
    let buffered = buf.str(data).to_vec();
    let buffered_ptr = buf.str(data).as_ptr();
    assert_eq!(data, &buffered[..]);
    assert_ne!(data.as_ptr(), buffered_ptr);

    // Already buffered, so nothing changes.
    buf.buffer_string_if_unbuffered(data);
    assert_eq!(buf.backing_for_testing(), Backing::Buffered);
    assert_eq!(buf.buffered_length(), data.len());
    assert_eq!(&buffered[..], buf.str(data));
    assert_eq!(buffered_ptr, buf.str(data).as_ptr());
}

#[test]
fn huffman_whole() {
    let mut buf = HpackDecoderStringBuffer::default();
    let encoded = hex("f1e3c2e5f23a6ba0ab90f4ff");
    let decoded: &[u8] = b"www.example.com";

    assert_eq!(buf.state_for_testing(), State::Reset);
    buf.on_start(true, encoded.len());
    assert_eq!(buf.state_for_testing(), State::Collecting);

    assert!(buf.on_data(&encoded, &encoded));
    assert_eq!(buf.state_for_testing(), State::Collecting);
    assert_eq!(buf.backing_for_testing(), Backing::Buffered);

    assert!(buf.on_end());
    assert_eq!(buf.state_for_testing(), State::Complete);
    assert_eq!(buf.backing_for_testing(), Backing::Buffered);
    assert_eq!(buf.buffered_length(), decoded.len());
    assert_eq!(decoded, buf.str(&encoded));
    expect_success(verify_log_has_substrs(
        &buf,
        &encoded,
        &[
            "{state=COMPLETE",
            "backing=BUFFERED",
            "buffer: www.example.com}",
        ],
    ));

    let s = buf.release_string(&encoded);
    assert_eq!(s, decoded);
    assert_eq!(buf.state_for_testing(), State::Reset);
}

#[test]
fn huffman_split() {
    let mut buf = HpackDecoderStringBuffer::default();
    let encoded = hex("f1e3c2e5f23a6ba0ab90f4ff");
    let (part1, part2) = encoded.split_at(5);
    let decoded: &[u8] = b"www.example.com";

    assert_eq!(buf.state_for_testing(), State::Reset);
    buf.on_start(true, encoded.len());
    assert_eq!(buf.state_for_testing(), State::Collecting);
    assert_eq!(buf.backing_for_testing(), Backing::Buffered);
    assert_eq!(0, buf.buffered_length());

    assert!(buf.on_data(part1, part1));
    assert_eq!(buf.state_for_testing(), State::Collecting);
    assert_eq!(buf.backing_for_testing(), Backing::Buffered);
    assert!(buf.buffered_length() > 0);
    assert!(buf.buffered_length() < decoded.len());

    assert!(buf.on_data(part2, part2));
    assert_eq!(buf.state_for_testing(), State::Collecting);
    assert_eq!(buf.backing_for_testing(), Backing::Buffered);
    assert_eq!(buf.buffered_length(), decoded.len());

    assert!(buf.on_end());
    assert_eq!(buf.state_for_testing(), State::Complete);
    assert_eq!(buf.backing_for_testing(), Backing::Buffered);
    assert_eq!(buf.buffered_length(), decoded.len());
    assert_eq!(decoded, buf.str(&encoded));

    buf.reset();
    assert_eq!(buf.state_for_testing(), State::Reset);
}

#[test]
fn invalid_huffman_on_data() {
    let mut buf = HpackDecoderStringBuffer::default();
    // An explicitly encoded EOS.
    let encoded = hex("ffffffff");
    buf.on_start(true, encoded.len());
    assert_eq!(buf.state_for_testing(), State::Collecting);

    assert!(!buf.on_data(&encoded, &encoded));
    assert_eq!(buf.state_for_testing(), State::Collecting);
    assert_eq!(buf.backing_for_testing(), Backing::Buffered);
}

#[test]
fn invalid_huffman_on_end() {
    let mut buf = HpackDecoderStringBuffer::default();
    // The last byte does not end with a prefix of EOS.
    let encoded = hex("00");
    buf.on_start(true, encoded.len());
    assert_eq!(buf.state_for_testing(), State::Collecting);

    assert!(buf.on_data(&encoded, &encoded));
    assert_eq!(buf.state_for_testing(), State::Collecting);
    assert_eq!(buf.backing_for_testing(), Backing::Buffered);

    assert!(!buf.on_end());
}

/// Negative control: a whole plain string handed with an input that does not hold it is refused.
#[test]
fn data_outside_its_input_is_refused() {
    let data = b"some text.".to_vec();
    let other = b"other text".to_vec();
    let refused = std::panic::catch_unwind(move || {
        let mut buf = HpackDecoderStringBuffer::default();
        buf.on_start(false, data.len());
        buf.on_data(&data, &other)
    });
    assert!(refused.is_err());
}

/// Negative control: an unbuffered string read against an input other than the one that delivered it is refused
/// in a debug build, though that input has the same length and holds the range; read against its own input, the
/// same read succeeds.
#[test]
fn unbuffered_read_against_another_input_is_refused() {
    let data = b"some text.".to_vec();
    let other = b"other text".to_vec();
    let mut buf = HpackDecoderStringBuffer::default();
    buf.on_start(false, data.len());
    assert!(buf.on_data(&data, &data));
    assert!(buf.on_end());
    assert_eq!(buf.str(&data), b"some text.");
    let refused = std::panic::catch_unwind(move || buf.str(&other).to_vec());
    assert_eq!(refused.is_err(), cfg!(debug_assertions));
}
