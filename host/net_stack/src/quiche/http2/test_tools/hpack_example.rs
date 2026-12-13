//! quiche/http2/test_tools/hpack_example.cc at 0b2bc13f: reads the bytes of an example written as RFC 7541
//! Appendix C writes them, hex digit pairs with whitespace between and `|` comments to the end of the line.

/// The example's bytes; panics on a malformed or empty example.
pub fn hpack_example_to_string_or_die(mut example: &[u8]) -> Vec<u8> {
    let mut output = Vec::new();
    while let Some(&c0) = example.first() {
        if c0.is_ascii_hexdigit() {
            assert!(example.len() > 1, "Truncated hex byte?");
            let c1 = example[1];
            assert!(c1.is_ascii_hexdigit(), "Found half a byte?");
            let pair = std::str::from_utf8(&example[..2]).expect("hex digits are ASCII");
            output.push(u8::from_str_radix(pair, 16).expect("Can't parse hex byte"));
            example = &example[2..];
            continue;
        }
        if c0.is_ascii_whitespace() || c0 == 0x0b {
            example = &example[1..];
            continue;
        }
        if c0 == b'|' {
            // A comment, to the end of the line or of the input.
            match example.iter().position(|&c| c == b'\n') {
                None => break,
                Some(pos) => example = &example[pos + 1..],
            }
            continue;
        }
        panic!(
            "Can't parse byte {c0} (0x{c0:x})\nExample: {}",
            String::from_utf8_lossy(example)
        );
    }
    assert!(!output.is_empty(), "Example is empty.");
    output
}
