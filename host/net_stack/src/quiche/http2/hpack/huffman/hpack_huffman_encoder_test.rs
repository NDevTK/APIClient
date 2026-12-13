//! quiche/http2/hpack/huffman/hpack_huffman_encoder_test.cc at 0b2bc13f, case for case, with
//! hpack_huffman_encoder_64bit_accumulator false, the one encoder ported. Negative controls check that a wrong
//! expected encoding fails and that a wrong encoded_size is refused.

use super::hpack_huffman_encoder::{huffman_encode, huffman_size};

fn hex(s: &str) -> Vec<u8> {
    assert!(s.len().is_multiple_of(2), "{s}");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// Encodes each plain string of `test_table`'s (encoded hex, plain) pairs and checks size and bytes.
fn check_examples(test_table: &[(&str, &[u8])]) {
    for &(encoded_hex, plain_string) in test_table {
        let huffman_encoded = hex(encoded_hex);
        let encoded_size = huffman_size(plain_string);
        assert_eq!(huffman_encoded.len(), encoded_size);
        let mut buffer = Vec::with_capacity(huffman_encoded.len());
        huffman_encode(plain_string, encoded_size, &mut buffer);
        assert_eq!(
            buffer,
            huffman_encoded,
            "Error encoding {}",
            String::from_utf8_lossy(plain_string)
        );
    }
}

#[test]
fn empty() {
    let empty = b"";
    let encoded_size = huffman_size(empty);
    assert_eq!(0, encoded_size);

    let mut buffer = Vec::new();
    huffman_encode(empty, encoded_size, &mut buffer);
    assert_eq!(b"", buffer.as_slice());
}

#[test]
fn spec_request_examples() {
    check_examples(&[
        ("f1e3c2e5f23a6ba0ab90f4ff", b"www.example.com"),
        ("a8eb10649cbf", b"no-cache"),
        ("25a849e95ba97d7f", b"custom-key"),
        ("25a849e95bb8e8b4bf", b"custom-value"),
    ]);
}

#[test]
fn spec_response_examples() {
    check_examples(&[
        ("6402", b"302"),
        ("aec3771a4b", b"private"),
        (
            "d07abe941054d444a8200595040b8166e082a62d1bff",
            b"Mon, 21 Oct 2013 20:13:21 GMT",
        ),
        (
            "9d29ad171863c78f0b97c8e9ae82ae43d3",
            b"https://www.example.com",
        ),
        (
            "94e7821dd7f2e6c7b335dfdfcd5b3960d5af27087f3672c1ab270fb5291f9587316065c003ed4ee5b1063d5007",
            b"foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1",
        ),
    ]);
}

#[test]
fn encoded_size_agrees_with_encode_string() {
    // The last entry covers every code.
    let all_codes: Vec<u8> = (0..=255).collect();
    let test_table: [&[u8]; 7] = [
        b"",
        b"Mon, 21 Oct 2013 20:13:21 GMT",
        b"https://www.example.com",
        b"foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1",
        b"\0",
        b"foo\0bar",
        &all_codes,
    ];
    for plain_string in test_table {
        let encoded_size = huffman_size(plain_string);
        let mut huffman_encoded = Vec::new();
        huffman_encode(plain_string, encoded_size, &mut huffman_encoded);
        assert_eq!(encoded_size, huffman_encoded.len());
    }
}

/// Encoding appends to the output without overwriting it.
#[test]
fn append_to_output() {
    let encoded_size = huffman_size(b"foo");
    let mut buffer = Vec::new();
    huffman_encode(b"foo", encoded_size, &mut buffer);
    assert_eq!(hex("94e7"), buffer);

    let encoded_size = huffman_size(b"bar");
    huffman_encode(b"bar", encoded_size, &mut buffer);
    assert_eq!(hex("94e78c767f"), buffer);
}

#[test]
#[should_panic(expected = "Error encoding no-cache")]
fn negative_control_wrong_expected_encoding() {
    check_examples(&[("a8eb10649cbe", b"no-cache")]);
}

#[test]
#[should_panic(expected = "encoded_size is not huffman_size(input)")]
fn negative_control_wrong_encoded_size() {
    let mut buffer = Vec::new();
    huffman_encode(b"no-cache", huffman_size(b"no-cache") - 1, &mut buffer);
}
