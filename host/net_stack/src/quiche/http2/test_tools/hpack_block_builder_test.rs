//! quiche/http2/test_tools/hpack_block_builder_test.cc at ac027f30, case for case: the RFC 7541 Appendix C.2,
//! C.3 and C.4 examples, and dynamic table size updates.

use super::hpack_block_builder::HpackBlockBuilder;
use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;

const UNCOMPRESSED: bool = false;
const COMPRESSED: bool = true;

const STATIC_TABLE_METHOD_GET: u64 = 2;
const STATIC_TABLE_PATH_SLASH: u64 = 4;
const STATIC_TABLE_SCHEME_HTTP: u64 = 6;

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn examples_from_spec_c2() {
    {
        let mut b = HpackBlockBuilder::default();
        b.append_literal_name_and_value(
            HpackEntryType::IndexedLiteralHeader,
            UNCOMPRESSED,
            b"custom-key",
            UNCOMPRESSED,
            b"custom-header",
        );
        assert_eq!(26, b.size());
        // Literal indexed, name length 10, name, value length 13, value.
        assert_eq!(b"\x40\x0acustom-key\x0dcustom-header", b.buffer());
    }
    {
        let mut b = HpackBlockBuilder::default();
        b.append_name_index_and_literal_value(
            HpackEntryType::UnindexedLiteralHeader,
            4,
            UNCOMPRESSED,
            b"/sample/path",
        );
        assert_eq!(14, b.size());
        // Literal unindexed with name index 4, value length 12, value.
        assert_eq!(b"\x04\x0c/sample/path", b.buffer());
    }
    {
        let mut b = HpackBlockBuilder::default();
        b.append_literal_name_and_value(
            HpackEntryType::NeverIndexedLiteralHeader,
            UNCOMPRESSED,
            b"password",
            UNCOMPRESSED,
            b"secret",
        );
        assert_eq!(17, b.size());
        // Literal never indexed, name length 8, name, value length 6, value.
        assert_eq!(b"\x10\x08password\x06secret", b.buffer());
    }
    {
        let mut b = HpackBlockBuilder::default();
        b.append_indexed_header(2);
        assert_eq!(1, b.size());
        assert_eq!(b"\x82", b.buffer());
    }
}

#[test]
fn examples_from_spec_c3() {
    // :method: GET, :scheme: http, :path: /, :authority: www.example.com.
    let mut b = HpackBlockBuilder::default();
    b.append_indexed_header(2);
    b.append_indexed_header(6);
    b.append_indexed_header(4);
    b.append_name_index_and_literal_value(
        HpackEntryType::IndexedLiteralHeader,
        1,
        UNCOMPRESSED,
        b"www.example.com",
    );
    assert_eq!(20, b.size());
    // The RFC's hex dump.
    assert_eq!(hex("828684410f7777772e6578616d706c652e636f6d"), b.buffer());
}

#[test]
fn examples_from_spec_c4() {
    // As C.3, with :authority Huffman encoded.
    let mut b = HpackBlockBuilder::default();
    b.append_indexed_header(STATIC_TABLE_METHOD_GET);
    b.append_indexed_header(STATIC_TABLE_SCHEME_HTTP);
    b.append_indexed_header(STATIC_TABLE_PATH_SLASH);
    let huffman_www_example_com = hex("f1e3c2e5f23a6ba0ab90f4ff");
    b.append_name_index_and_literal_value(
        HpackEntryType::IndexedLiteralHeader,
        1,
        COMPRESSED,
        &huffman_www_example_com,
    );
    assert_eq!(17, b.size());
    assert_eq!(hex("828684418cf1e3c2e5f23a6ba0ab90f4ff"), b.buffer());
}

#[test]
fn dynamic_table_size_update() {
    let mut b = HpackBlockBuilder::default();
    b.append_dynamic_table_size_update(0);
    assert_eq!(1, b.size());
    assert_eq!(b"\x20", b.buffer());

    // The default size.
    let mut b = HpackBlockBuilder::default();
    b.append_dynamic_table_size_update(4096);
    assert_eq!(3, b.size());
    assert_eq!(b"\x3f\xe1\x1f", b.buffer());

    let mut b = HpackBlockBuilder::default();
    b.append_dynamic_table_size_update(1000000000000);
    assert_eq!(7, b.size());
    assert_eq!(b"\x3f\xe1\x9f\x94\xa5\x8d\x1d", b.buffer());
}
