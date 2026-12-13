//! quiche/http2/hpack/huffman/hpack_huffman_decoder_test.cc at 0b2bc13f, case for case. ReloadableFlag8BitTable
//! runs with the flag true, the one decoder ported. The file's HpackHuffmanDecoderTest fixture, a
//! RandomDecoderTest none of its cases decode through, is not ported. Negative controls check that EOS and a
//! wrongly padded string are refused and that a wrong expectation fails.

use super::hpack_huffman_decoder::{HpackHuffmanDecoder, HuffmanAccumulator, HuffmanBitBuffer};

fn hex(s: &str) -> Vec<u8> {
    assert!(s.len().is_multiple_of(2), "{s}");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// Appends `s` to `bb` and returns what was not added.
fn append<'a>(bb: &mut HuffmanBitBuffer, s: &'a [u8]) -> &'a [u8] {
    &s[bb.append_bytes(s)..]
}

#[test]
fn huffman_bit_buffer_reset() {
    let bb = HuffmanBitBuffer::default();
    assert!(bb.is_empty());
    assert!(bb.input_properly_terminated());
    assert_eq!(bb.count(), 0);
    assert_eq!(bb.free_count(), 64);
    assert_eq!(bb.value(), 0);
}

#[test]
fn huffman_bit_buffer_append_bytes_aligned() {
    let mut bb = HuffmanBitBuffer::default();
    let sp = append(&mut bb, b"\x11\x22\x33");
    assert!(sp.is_empty());
    assert!(!bb.is_empty(), "{bb}");
    assert!(!bb.input_properly_terminated());
    assert_eq!(bb.count(), 24, "{bb}");
    assert_eq!(bb.free_count(), 40, "{bb}");
    assert_eq!(bb.value(), (0x112233 as HuffmanAccumulator) << 40, "{bb}");

    let sp = append(&mut bb, b"\x44");
    assert!(sp.is_empty());
    assert_eq!(bb.count(), 32, "{bb}");
    assert_eq!(bb.free_count(), 32, "{bb}");
    assert_eq!(bb.value(), (0x11223344 as HuffmanAccumulator) << 32, "{bb}");

    let sp = append(&mut bb, b"\x55\x66\x77\x88\x99");
    assert_eq!(sp, b"\x99");
    assert_eq!(bb.count(), 64, "{bb}");
    assert_eq!(bb.free_count(), 0, "{bb}");
    assert_eq!(bb.value(), 0x1122334455667788, "{bb}");

    let sp = append(&mut bb, sp);
    assert_eq!(sp, b"\x99");
    assert_eq!(bb.count(), 64, "{bb}");
    assert_eq!(bb.free_count(), 0, "{bb}");
    assert_eq!(bb.value(), 0x1122334455667788, "{bb}");
}

#[test]
fn huffman_bit_buffer_consume_bits() {
    let mut bb = HuffmanBitBuffer::default();
    let sp = append(&mut bb, b"\x11\x22\x33");
    assert!(sp.is_empty());

    bb.consume_bits(1);
    assert_eq!(bb.count(), 23, "{bb}");
    assert_eq!(bb.free_count(), 41, "{bb}");
    assert_eq!(bb.value(), (0x112233 as HuffmanAccumulator) << 41, "{bb}");

    bb.consume_bits(20);
    assert_eq!(bb.count(), 3, "{bb}");
    assert_eq!(bb.free_count(), 61, "{bb}");
    assert_eq!(bb.value(), (0x3 as HuffmanAccumulator) << 61, "{bb}");
}

#[test]
fn huffman_bit_buffer_append_bytes_unaligned() {
    let mut bb = HuffmanBitBuffer::default();
    let sp = append(
        &mut bb,
        b"\x11\x22\x33\x44\x55\x66\x77\x88\x99\xaa\xbb\xcc\xdd",
    );
    assert_eq!(sp.len(), 5);
    assert!(!bb.input_properly_terminated());

    bb.consume_bits(15);
    assert_eq!(bb.count(), 49, "{bb}");
    assert_eq!(bb.free_count(), 15, "{bb}");

    let mut expected: HuffmanAccumulator = 0x1122334455667788;
    expected <<= 15;
    assert_eq!(bb.value(), expected);

    let sp = append(&mut bb, sp);
    assert_eq!(sp.len(), 4);
    assert_eq!(bb.count(), 57, "{bb}");
    assert_eq!(bb.free_count(), 7, "{bb}");

    expected |= (0x99 as HuffmanAccumulator) << 7;
    assert_eq!(
        bb.value(),
        expected,
        "{bb}\n   actual: {:x}\n expected: {expected:x}",
        bb.value()
    );
}

/// Decodes each encoded string of `test_table` whole, and checks it is properly terminated and decodes to the
/// plain string beside it.
fn decode_examples(test_table: &[(&str, &str)]) {
    let mut decoder = HpackHuffmanDecoder::default();
    for (huffman_encoded, plain_string) in test_table {
        let huffman_encoded = hex(huffman_encoded);
        let mut buffer = Vec::new();
        decoder.reset();
        assert!(decoder.decode(&huffman_encoded, &mut buffer), "{decoder}");
        assert!(decoder.input_properly_terminated(), "{decoder}");
        assert_eq!(buffer, plain_string.as_bytes());
    }
}

#[test]
fn hpack_huffman_decoder_spec_request_examples() {
    decode_examples(&[
        ("f1e3c2e5f23a6ba0ab90f4ff", "www.example.com"),
        ("a8eb10649cbf", "no-cache"),
        ("25a849e95ba97d7f", "custom-key"),
        ("25a849e95bb8e8b4bf", "custom-value"),
    ]);
}

#[test]
fn hpack_huffman_decoder_spec_response_examples() {
    decode_examples(&[
        ("6402", "302"),
        ("aec3771a4b", "private"),
        (
            "d07abe941054d444a8200595040b8166e082a62d1bff",
            "Mon, 21 Oct 2013 20:13:21 GMT",
        ),
        (
            "9d29ad171863c78f0b97c8e9ae82ae43d3",
            "https://www.example.com",
        ),
        (
            "94e7821dd7f2e6c7b335dfdfcd5b3960d5af27087f3672c1ab270fb5291f9587316065c003ed4ee5b1063d5007",
            "foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1",
        ),
    ]);
}

#[test]
fn hpack_huffman_decoder_standalone_reloadable_flag_8bit_table() {
    let huffman_encoded = hex("f1e3c2e5f23a6ba0ab90f4ff");
    let mut decoder = HpackHuffmanDecoder::default();
    let mut buffer = Vec::new();
    assert!(decoder.decode(&huffman_encoded, &mut buffer));
    assert!(decoder.input_properly_terminated());
    assert_eq!(buffer, b"www.example.com");
}

/// Negative controls: EOS (30 ones) is refused; padding of more than 7 bits, or with a zero bit, is not a proper
/// end; and a wrong expected string fails decode_examples.
#[test]
fn refusals_and_wrong_expectation() {
    let mut decoder = HpackHuffmanDecoder::default();
    let mut buffer = Vec::new();
    assert!(!decoder.decode(&hex("fffffffc"), &mut buffer), "{decoder}");

    for (encoded, decoded) in [
        ("f1e3c2e5f23a6ba0ab90f4ffff", "www.example.com"),
        ("1e", "a"),
    ] {
        decoder.reset();
        buffer.clear();
        assert!(decoder.decode(&hex(encoded), &mut buffer), "{decoder}");
        assert_eq!(buffer, decoded.as_bytes());
        assert!(!decoder.input_properly_terminated(), "{decoder}");
    }

    let wrong = std::panic::catch_unwind(|| decode_examples(&[("6402", "303")]));
    assert!(wrong.is_err());
}
