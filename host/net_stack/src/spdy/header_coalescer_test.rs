//! Chromium net/spdy/header_coalescer_test.cc at 159.0.8154.112, case for case. ExpectEntry reads the NetLog entry
//! Chromium writes for a refused field; here it reads the coalescer's InvalidHeader, which holds the same name,
//! value and error, the name's bytes as received where the NetLog escapes them for its JSON. Controls: the bytes a
//! value may hold are field-content's (RFC 9110 §5.5 Field Values), and a field after a refused one is neither
//! added nor reported.

use super::header_coalescer::{HeaderCoalescer, InvalidHeader};
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::core::spdy_headers_handler_interface::SpdyHeadersHandlerInterface;

/// spdy_test_util_common.h's kMaxHeaderListSizeForTest.
const MAX_HEADER_LIST_SIZE_FOR_TEST: u32 = 1024;

struct HeaderCoalescerTest {
    header_coalescer: HeaderCoalescer,
}

impl HeaderCoalescerTest {
    fn new() -> Self {
        Self {
            header_coalescer: HeaderCoalescer::new(MAX_HEADER_LIST_SIZE_FOR_TEST),
        }
    }

    fn expect_entry(
        &self,
        expected_header_name: &[u8],
        expected_header_value: &[u8],
        expected_error_message: &str,
    ) {
        let expected = InvalidHeader {
            name: expected_header_name.to_vec(),
            value: expected_header_value.to_vec(),
            error: expected_error_message.to_string(),
        };
        assert_eq!(self.header_coalescer.invalid_header(), Some(&expected));
    }
}

/// The block's iteration, as ElementsAre(Pair(...)) reads it.
fn elements(block: &HttpHeaderBlock) -> Vec<(Vec<u8>, Vec<u8>)> {
    block
        .iter()
        .map(|(k, v)| (k.to_vec(), v.to_vec()))
        .collect()
}

fn pairs(expected: &[(&[u8], &[u8])]) -> Vec<(Vec<u8>, Vec<u8>)> {
    expected
        .iter()
        .map(|(k, v)| (k.to_vec(), v.to_vec()))
        .collect()
}

#[test]
fn correct_headers() {
    let mut t = HeaderCoalescerTest::new();
    t.header_coalescer.on_header(b":foo", b"bar");
    t.header_coalescer.on_header(b"baz", b"qux");
    assert!(!t.header_coalescer.error_seen());

    let header_block = t.header_coalescer.release_headers();
    assert_eq!(
        elements(&header_block),
        pairs(&[(b":foo", b"bar"), (b"baz", b"qux")])
    );
}

#[test]
fn empty_header_key() {
    let mut t = HeaderCoalescerTest::new();
    t.header_coalescer.on_header(b"", b"foo");
    assert!(t.header_coalescer.error_seen());
    t.expect_entry(b"", b"foo", "Header name must not be empty.");
}

#[test]
fn header_block_too_large() {
    let mut t = HeaderCoalescerTest::new();
    // key + value + overhead = 3 + kMaxHeaderListSizeForTest - 40 + 32 = kMaxHeaderListSizeForTest - 5
    let data = vec![b'a'; MAX_HEADER_LIST_SIZE_FOR_TEST as usize - 40];
    t.header_coalescer.on_header(b"foo", &data);
    assert!(!t.header_coalescer.error_seen());

    // Another 3 + 4 + 32 bytes: too large.
    t.header_coalescer.on_header(b"bar", b"abcd");
    assert!(t.header_coalescer.error_seen());
    t.expect_entry(b"bar", b"abcd", "Header list too large.");
}

#[test]
fn pseudo_headers_must_not_follow_regular_headers() {
    let mut t = HeaderCoalescerTest::new();
    t.header_coalescer.on_header(b"foo", b"bar");
    assert!(!t.header_coalescer.error_seen());
    t.header_coalescer.on_header(b":baz", b"qux");
    assert!(t.header_coalescer.error_seen());
    t.expect_entry(
        b":baz",
        b"qux",
        "Pseudo header must not follow regular headers.",
    );
}

#[test]
fn append() {
    let mut t = HeaderCoalescerTest::new();
    t.header_coalescer.on_header(b"foo", b"bar");
    t.header_coalescer.on_header(b"cookie", b"baz");
    t.header_coalescer.on_header(b"foo", b"quux");
    t.header_coalescer.on_header(b"cookie", b"qux");
    assert!(!t.header_coalescer.error_seen());

    let header_block = t.header_coalescer.release_headers();
    assert_eq!(
        elements(&header_block),
        pairs(&[(b"foo", b"bar\0quux"), (b"cookie", b"baz; qux")])
    );
}

#[test]
fn header_name_not_valid() {
    let mut t = HeaderCoalescerTest::new();
    let header_name = b"\x01\x7F\x80\xFF";
    t.header_coalescer.on_header(header_name, b"foo");
    assert!(t.header_coalescer.error_seen());
    t.expect_entry(header_name, b"foo", "Invalid character in header name.");
}

/// RFC 9113 §8.2.1 Field Validity: an uppercase letter in a field name is invalid.
#[test]
fn header_name_has_uppercase() {
    let mut t = HeaderCoalescerTest::new();
    let header_name = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    t.header_coalescer.on_header(header_name, b"foo");
    assert!(t.header_coalescer.error_seen());
    t.expect_entry(
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        b"foo",
        "Upper case characters in header name.",
    );
}

/// A field name is a token (RFC 9110 §5.1 Field Names), each tchar one of "!#$%&'*+-.^_`|~", a digit or a letter;
/// uppercase letters are left out for RFC 9113 §8.2.1 Field Validity.
#[test]
fn header_name_valid() {
    let mut t = HeaderCoalescerTest::new();
    let header_name: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789!#$%&'*+-.^_`|~";
    t.header_coalescer.on_header(header_name, b"foo");
    assert!(!t.header_coalescer.error_seen());
    let header_block = t.header_coalescer.release_headers();
    assert_eq!(elements(&header_block), pairs(&[(header_name, b"foo")]));
}

/// A value may hold HTAB, SP, 0x21 to 0x7E and 0x80 to 0xFF.
#[test]
fn header_value_valid() {
    let mut t = HeaderCoalescerTest::new();
    t.header_coalescer
        .on_header(b"foo", b" bar \x21 \x7e baz\tqux\x80\xff ");
    assert!(!t.header_coalescer.error_seen());
}

#[test]
fn header_value_contains_lf() {
    let mut t = HeaderCoalescerTest::new();
    t.header_coalescer.on_header(b"foo", b"bar\nbaz");
    assert!(t.header_coalescer.error_seen());
    t.expect_entry(
        b"foo",
        b"bar\nbaz",
        "Invalid character 0x0A in header value.",
    );
}

#[test]
fn header_value_contains_cr() {
    let mut t = HeaderCoalescerTest::new();
    t.header_coalescer.on_header(b"foo", b"bar\rbaz");
    assert!(t.header_coalescer.error_seen());
    t.expect_entry(
        b"foo",
        b"bar\rbaz",
        "Invalid character 0x0D in header value.",
    );
}

#[test]
fn header_value_contains_0x7f() {
    let mut t = HeaderCoalescerTest::new();
    t.header_coalescer.on_header(b"foo", b"bar\x7f baz");
    assert!(t.header_coalescer.error_seen());
    t.expect_entry(
        b"foo",
        b"bar\x7F baz",
        "Invalid character 0x7F in header value.",
    );
}

/// Control: each byte a value may hold is field-content's, written as RFC 9110 §5.5 Field Values defines it (HTAB,
/// SP, VCHAR %x21-7E and obs-text %x80-FF), apart from the check's own form.
#[test]
fn value_bytes_are_field_contents() {
    for c in 0..=u8::MAX {
        let allowed = c == b'\t' || c == b' ' || (0x21..=0x7e).contains(&c) || c >= 0x80;
        let mut coalescer = HeaderCoalescer::new(MAX_HEADER_LIST_SIZE_FOR_TEST);
        coalescer.on_header(b"foo", &[b'a', c, b'b']);
        assert_eq!(coalescer.error_seen(), !allowed, "0x{c:02X}");
    }
}

/// Negative control: after a refused field, a valid one is neither added nor reported, and the first refusal
/// stays the one recorded.
#[test]
fn a_field_after_a_refused_one_is_dropped() {
    let mut t = HeaderCoalescerTest::new();
    t.header_coalescer.on_header(b"foo", b"bar\nbaz");
    t.header_coalescer.on_header(b"qux", b"quux");
    t.header_coalescer.on_header(b"Upper", b"x");
    t.expect_entry(
        b"foo",
        b"bar\nbaz",
        "Invalid character 0x0A in header value.",
    );
    assert!(t.header_coalescer.release_headers().is_empty());
}
