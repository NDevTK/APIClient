//! quiche/http2/hpack/hpack_encoder_test.cc at ac027f30, case for case. HpackEncoderPeer's reads are the
//! encoder's cfg(test) accessors. Each HpackEncoderTest case runs on a fresh fixture once per encode strategy;
//! the HpackEncoderTestWithDefaultStrategy cases run on kDefault alone. Negative controls check that a wrong
//! expected encoding fails under each strategy and that the incremental strategies return several pieces.

use std::cell::RefCell;
use std::rc::Rc;

use super::hpack_constants::{
    HEADER_TABLE_SIZE_UPDATE_OPCODE, INDEXED_OPCODE, LITERAL_INCREMENTAL_INDEX_OPCODE,
    LITERAL_NO_INDEX_OPCODE, STRING_LITERAL_HUFFMAN_ENCODED, STRING_LITERAL_IDENTITY_ENCODED,
};
use super::hpack_encoder::{HpackEncoder, ProgressiveEncoder, Representation};
use super::hpack_header_table::HpackHeaderTable;
use super::hpack_output_stream::HpackOutputStream;
use super::hpack_static_table::STATIC_TABLE_SIZE;
use super::huffman::hpack_huffman_encoder::{huffman_encode, huffman_size};
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::test_tools::http2_random::Http2Random;

const STATIC_ENTRY_INDEX: usize = 1;

/// Calculated from the names and values SetUp inserts: four entries of 10 bytes and 32 of overhead.
const INITIAL_DYNAMIC_TABLE_SIZE: usize = 4 * (10 + 32);

#[derive(Clone, Copy, Debug, PartialEq)]
enum EncodeStrategy {
    Default,
    Incremental,
    Representations,
}

const ALL_STRATEGIES: [EncodeStrategy; 3] = [
    EncodeStrategy::Default,
    EncodeStrategy::Incremental,
    EncodeStrategy::Representations,
];

type Observed = Rc<RefCell<Vec<(Vec<u8>, Vec<u8>)>>>;

fn pair(name: &[u8], value: &[u8]) -> (Vec<u8>, Vec<u8>) {
    (name.to_vec(), value.to_vec())
}

fn u32_of(n: usize) -> u32 {
    u32::try_from(n).expect("a test's index or length fits in 32 bits")
}

/// Drains `encoderator` in pieces of sizes drawn from a fresh Http2Random in [0, 16).
fn drain(mut encoderator: Box<dyn ProgressiveEncoder + '_>) -> (Vec<u8>, usize) {
    let mut random = Http2Random::new();
    let mut size = || usize::try_from(random.uniform_in_range(0, 16)).unwrap();
    let mut output_buffer = encoderator.next(size());
    let mut pieces = 1;
    while encoderator.has_next() {
        output_buffer.extend(encoderator.next(size()));
        pieces += 1;
    }
    (output_buffer, pieces)
}

fn encode_incremental(encoder: &mut HpackEncoder, header_set: &HttpHeaderBlock) -> Vec<u8> {
    drain(encoder.encode_header_set(header_set)).0
}

fn encode_representations(
    encoder: &mut HpackEncoder,
    representations: &[Representation<'_>],
) -> Vec<u8> {
    drain(encoder.encode_representations(representations)).0
}

/// `headers[key] = value`.
fn set(headers: &mut HttpHeaderBlock, key: &[u8], value: &[u8]) {
    headers.value_proxy(key).assign(value);
}

struct HpackEncoderTest {
    encoder: HpackEncoder,
    key_1_index: usize,
    key_2_index: usize,
    cookie_a_index: usize,
    cookie_c_index: usize,
    dynamic_table_insertions: usize,
    headers_observed: Observed,
    expected: HpackOutputStream,
    strategy: EncodeStrategy,
}

impl HpackEncoderTest {
    /// SetUp: four dynamic entries, each of name.len() + value.len() == 10, with no room for more.
    fn new(strategy: EncodeStrategy) -> Self {
        let mut encoder = HpackEncoder::new();
        let table = encoder.peer_table();
        let mut dynamic_table_insertions = 0;
        let mut insert = |name: &[u8], value: &[u8]| {
            table.try_add_entry(name, value);
            dynamic_table_insertions += 1;
            dynamic_table_insertions - 1
        };
        let key_1_index = insert(b"key1", b"value1");
        let key_2_index = insert(b"key2", b"value2");
        let cookie_a_index = insert(b"cookie", b"a=bb");
        let cookie_c_index = insert(b"cookie", b"c=dd");
        // No further insertions may occur without evictions.
        table.set_max_size(table.size());
        assert_eq!(INITIAL_DYNAMIC_TABLE_SIZE, table.size());
        Self {
            encoder,
            key_1_index,
            key_2_index,
            cookie_a_index,
            cookie_c_index,
            dynamic_table_insertions,
            headers_observed: Observed::default(),
            expected: HpackOutputStream::new(),
            strategy,
        }
    }

    fn table(&mut self) -> &mut HpackHeaderTable {
        self.encoder.peer_table()
    }

    /// The first static entry's name and value.
    fn static_entry(&mut self) -> (Vec<u8>, Vec<u8>) {
        let entry = &self.table().peer_static_entries()[0];
        (entry.name().to_vec(), entry.value().to_vec())
    }

    /// SetHeaderListener with SaveHeaders.
    fn save_headers(&mut self) {
        let observed = self.headers_observed.clone();
        self.encoder
            .set_header_listener(Box::new(move |name, value| {
                observed.borrow_mut().push(pair(name, value))
            }));
    }

    fn observed(&self) -> Vec<(Vec<u8>, Vec<u8>)> {
        self.headers_observed.borrow().clone()
    }

    fn expect_index(&mut self, index: usize) {
        self.expected.append_prefix(INDEXED_OPCODE);
        self.expected.append_uint32(u32_of(index));
    }

    fn expect_indexed_literal_with_name_index(&mut self, key_index: usize, value: &[u8]) {
        self.expected
            .append_prefix(LITERAL_INCREMENTAL_INDEX_OPCODE);
        self.expected.append_uint32(u32_of(key_index));
        self.expect_string(value);
    }

    fn expect_indexed_literal(&mut self, name: &[u8], value: &[u8]) {
        self.expected
            .append_prefix(LITERAL_INCREMENTAL_INDEX_OPCODE);
        self.expected.append_uint32(0);
        self.expect_string(name);
        self.expect_string(value);
    }

    fn expect_non_indexed_literal(&mut self, name: &[u8], value: &[u8]) {
        self.expected.append_prefix(LITERAL_NO_INDEX_OPCODE);
        self.expected.append_uint32(0);
        self.expect_string(name);
        self.expect_string(value);
    }

    fn expect_non_indexed_literal_with_name_index(&mut self, key_index: usize, value: &[u8]) {
        self.expected.append_prefix(LITERAL_NO_INDEX_OPCODE);
        self.expected.append_uint32(u32_of(key_index));
        self.expect_string(value);
    }

    fn expect_string(&mut self, str: &[u8]) {
        let encoded_size = if self.encoder.peer_huffman_enabled() {
            huffman_size(str)
        } else {
            str.len()
        };
        if encoded_size < str.len() {
            self.expected.append_prefix(STRING_LITERAL_HUFFMAN_ENCODED);
            self.expected.append_uint32(u32_of(encoded_size));
            huffman_encode(str, encoded_size, self.expected.mutable_string());
        } else {
            self.expected.append_prefix(STRING_LITERAL_IDENTITY_ENCODED);
            self.expected.append_uint32(u32_of(str.len()));
            self.expected.append_bytes(str);
        }
    }

    fn expect_header_table_size_update(&mut self, size: usize) {
        self.expected.append_prefix(HEADER_TABLE_SIZE_UPDATE_OPCODE);
        self.expected.append_uint32(u32_of(size));
    }

    /// Encodes `header_set` under the fixture's strategy and compares it with the expected bytes.
    fn compare_with_expected_encoding(&mut self, header_set: &HttpHeaderBlock) {
        let expected_out = self.expected.take_string();
        let actual_out = match self.strategy {
            EncodeStrategy::Default => self.encoder.encode_header_block(header_set),
            EncodeStrategy::Incremental => encode_incremental(&mut self.encoder, header_set),
            EncodeStrategy::Representations => {
                let representations: Vec<_> = header_set.iter().collect();
                encode_representations(&mut self.encoder, &representations)
            }
        };
        assert_eq!(expected_out, actual_out, "strategy {:?}", self.strategy);
    }

    fn compare_with_expected_representations(&mut self, representations: &[Representation<'_>]) {
        let expected_out = self.expected.take_string();
        let actual_out = encode_representations(&mut self.encoder, representations);
        assert_eq!(expected_out, actual_out);
    }

    /// Converts a dynamic entry's insertion number to its HPACK index (RFC 7541 §2.3.3 Index Address Space).
    fn dynamic_index_to_wire_index(&self, index: usize) -> usize {
        self.dynamic_table_insertions - index + STATIC_TABLE_SIZE
    }

    fn get_by_name(&mut self, name: &[u8]) -> usize {
        self.table().get_by_name(name)
    }

    /// The newest dynamic entry's name and value.
    fn newest_entry(&mut self) -> (Vec<u8>, Vec<u8>) {
        let entry = self
            .table()
            .peer_dynamic_entries()
            .back()
            .expect("a dynamic entry");
        (entry.name().to_vec(), entry.value().to_vec())
    }

    fn dynamic_entry_count(&mut self) -> usize {
        self.table().peer_dynamic_entries().len()
    }
}

/// Runs `case` on a fresh fixture under each strategy.
fn for_each_strategy(case: impl Fn(&mut HpackEncoderTest)) {
    for strategy in ALL_STRATEGIES {
        case(&mut HpackEncoderTest::new(strategy));
    }
}

/// The header list the WithDefaultStrategy cases encode.
const HEADER_LIST: [Representation<'static>; 5] = [
    (b"cookie", b"val1; val2;val3"),
    (b":path", b"/home"),
    (b"accept", b"text/html, text/plain,application/xml"),
    (b"cookie", b"val4"),
    (b"withnul", b"one\0two"),
];

#[test]
fn with_default_strategy_encode_representations() {
    let t = &mut HpackEncoderTest::new(EncodeStrategy::Default);
    assert_eq!(
        INITIAL_DYNAMIC_TABLE_SIZE,
        t.encoder.get_dynamic_table_size()
    );
    t.save_headers();
    let path = t.get_by_name(b":path");
    t.expect_non_indexed_literal_with_name_index(path, b"/home");
    let cookie = t.get_by_name(b"cookie");
    t.expect_indexed_literal_with_name_index(cookie, b"val1");
    t.expect_indexed_literal_with_name_index(cookie, b"val2");
    t.expect_indexed_literal_with_name_index(cookie, b"val3");
    let accept = t.get_by_name(b"accept");
    t.expect_indexed_literal_with_name_index(accept, b"text/html, text/plain,application/xml");
    t.expect_indexed_literal_with_name_index(cookie, b"val4");
    t.expect_indexed_literal(b"withnul", b"one\0two");

    t.compare_with_expected_representations(&HEADER_LIST);
    assert_eq!(
        t.observed(),
        [
            pair(b":path", b"/home"),
            pair(b"cookie", b"val1"),
            pair(b"cookie", b"val2"),
            pair(b"cookie", b"val3"),
            pair(b"accept", b"text/html, text/plain,application/xml"),
            pair(b"cookie", b"val4"),
            pair(b"withnul", b"one\0two"),
        ]
    );
    // Insertions and evictions have happened over the course of the test.
    assert!(INITIAL_DYNAMIC_TABLE_SIZE >= t.encoder.get_dynamic_table_size());
}

#[test]
fn with_default_strategy_without_cookie_crumbling() {
    let t = &mut HpackEncoderTest::new(EncodeStrategy::Default);
    assert_eq!(
        INITIAL_DYNAMIC_TABLE_SIZE,
        t.encoder.get_dynamic_table_size()
    );
    t.save_headers();
    t.encoder.disable_cookie_crumbling();

    let path = t.get_by_name(b":path");
    t.expect_non_indexed_literal_with_name_index(path, b"/home");
    let cookie = t.get_by_name(b"cookie");
    t.expect_indexed_literal_with_name_index(cookie, b"val1; val2;val3");
    let accept = t.get_by_name(b"accept");
    t.expect_indexed_literal_with_name_index(accept, b"text/html, text/plain,application/xml");
    t.expect_indexed_literal_with_name_index(cookie, b"val4");
    t.expect_indexed_literal(b"withnul", b"one\0two");

    t.compare_with_expected_representations(&HEADER_LIST);
    assert_eq!(
        t.observed(),
        [
            pair(b":path", b"/home"),
            pair(b"cookie", b"val1; val2;val3"),
            pair(b"accept", b"text/html, text/plain,application/xml"),
            pair(b"cookie", b"val4"),
            pair(b"withnul", b"one\0two"),
        ]
    );
    // Insertions and evictions have happened over the course of the test.
    assert!(INITIAL_DYNAMIC_TABLE_SIZE >= t.encoder.get_dynamic_table_size());
}

#[test]
fn with_default_strategy_dynamic_table_grows() {
    let t = &mut HpackEncoderTest::new(EncodeStrategy::Default);
    assert_eq!(
        INITIAL_DYNAMIC_TABLE_SIZE,
        t.encoder.get_dynamic_table_size()
    );
    t.table().set_max_size(4096);
    t.save_headers();
    let out = encode_representations(&mut t.encoder, &HEADER_LIST);

    assert!(!out.is_empty());
    // Insertions have happened over the course of the test.
    assert!(t.encoder.get_dynamic_table_size() > INITIAL_DYNAMIC_TABLE_SIZE);
}

#[test]
fn with_default_strategy_dynamic_table_stable_with_upper_bound() {
    let t = &mut HpackEncoderTest::new(EncodeStrategy::Default);
    assert_eq!(
        INITIAL_DYNAMIC_TABLE_SIZE,
        t.encoder.get_dynamic_table_size()
    );
    t.table().set_max_size(4096);

    // Caps the dynamic table size at no larger than the initial size.
    t.encoder
        .set_header_table_size_bound(INITIAL_DYNAMIC_TABLE_SIZE);

    t.save_headers();
    let out = encode_representations(&mut t.encoder, &HEADER_LIST);

    assert!(!out.is_empty());
    // Insertions have happened over the course of the test, but the table is not any larger.
    assert!(t.encoder.get_dynamic_table_size() <= INITIAL_DYNAMIC_TABLE_SIZE);
}

#[test]
fn single_dynamic_index() {
    for_each_strategy(|t| {
        t.save_headers();

        t.expect_index(t.dynamic_index_to_wire_index(t.key_2_index));

        let mut headers = HttpHeaderBlock::new();
        set(&mut headers, b"key2", b"value2");
        t.compare_with_expected_encoding(&headers);
        assert_eq!(t.observed(), [pair(b"key2", b"value2")]);
    });
}

#[test]
fn single_static_index() {
    for_each_strategy(|t| {
        t.expect_index(STATIC_ENTRY_INDEX);

        let mut headers = HttpHeaderBlock::new();
        let (name, value) = t.static_entry();
        set(&mut headers, &name, &value);
        t.compare_with_expected_encoding(&headers);
    });
}

#[test]
fn single_static_index_too_large() {
    for_each_strategy(|t| {
        t.table().set_max_size(1); // Also evicts all fixtures.
        t.expect_index(STATIC_ENTRY_INDEX);

        let mut headers = HttpHeaderBlock::new();
        let (name, value) = t.static_entry();
        set(&mut headers, &name, &value);
        t.compare_with_expected_encoding(&headers);

        assert_eq!(0, t.dynamic_entry_count());
    });
}

#[test]
fn single_literal_with_index_name() {
    for_each_strategy(|t| {
        let index = t.dynamic_index_to_wire_index(t.key_2_index);
        t.expect_indexed_literal_with_name_index(index, b"value3");

        let mut headers = HttpHeaderBlock::new();
        set(&mut headers, b"key2", b"value3");
        t.compare_with_expected_encoding(&headers);

        // A new entry was inserted and added to the reference set.
        assert_eq!(t.newest_entry(), pair(b"key2", b"value3"));
    });
}

#[test]
fn single_literal_with_literal_name() {
    for_each_strategy(|t| {
        t.expect_indexed_literal(b"key3", b"value3");

        let mut headers = HttpHeaderBlock::new();
        set(&mut headers, b"key3", b"value3");
        t.compare_with_expected_encoding(&headers);

        assert_eq!(t.newest_entry(), pair(b"key3", b"value3"));
    });
}

#[test]
fn single_literal_too_large() {
    for_each_strategy(|t| {
        t.table().set_max_size(1); // Also evicts all fixtures.

        t.expect_indexed_literal(b"key3", b"value3");

        // A header overflowing the header table is still emitted. The header table is empty.
        let mut headers = HttpHeaderBlock::new();
        set(&mut headers, b"key3", b"value3");
        t.compare_with_expected_encoding(&headers);

        assert_eq!(0, t.dynamic_entry_count());
    });
}

#[test]
fn emit_than_evict() {
    for_each_strategy(|t| {
        // key1 is emitted, and then immediately evicted by key3.
        t.expect_index(t.dynamic_index_to_wire_index(t.key_1_index));
        t.expect_indexed_literal(b"key3", b"value3");

        let mut headers = HttpHeaderBlock::new();
        set(&mut headers, b"key1", b"value1");
        set(&mut headers, b"key3", b"value3");
        t.compare_with_expected_encoding(&headers);
    });
}

#[test]
fn cookie_header_is_crumbled() {
    for_each_strategy(|t| {
        t.expect_index(t.dynamic_index_to_wire_index(t.cookie_a_index));
        t.expect_index(t.dynamic_index_to_wire_index(t.cookie_c_index));
        let cookie = t.get_by_name(b"cookie");
        t.expect_indexed_literal_with_name_index(cookie, b"e=ff");

        let mut headers = HttpHeaderBlock::new();
        set(&mut headers, b"cookie", b"a=bb; c=dd; e=ff");
        t.compare_with_expected_encoding(&headers);
    });
}

#[test]
fn cookie_header_is_not_crumbled() {
    for_each_strategy(|t| {
        t.encoder.disable_cookie_crumbling();
        let cookie = t.get_by_name(b"cookie");
        t.expect_indexed_literal_with_name_index(cookie, b"a=bb; c=dd; e=ff");

        let mut headers = HttpHeaderBlock::new();
        set(&mut headers, b"cookie", b"a=bb; c=dd; e=ff");
        t.compare_with_expected_encoding(&headers);
    });
}

#[test]
fn multi_valued_headers_not_crumbled() {
    for_each_strategy(|t| {
        t.expect_indexed_literal(b"foo", b"bar, baz");
        let mut headers = HttpHeaderBlock::new();
        set(&mut headers, b"foo", b"bar, baz");
        t.compare_with_expected_encoding(&headers);
    });
}

#[test]
fn strings_dynamically_select_huffman_coding() {
    for_each_strategy(|t| {
        // Compactable string. Uses Huffman coding.
        t.encoder.peer_emit_string(b"feedbeef");
        t.expected.append_prefix(STRING_LITERAL_HUFFMAN_ENCODED);
        t.expected.append_uint32(6);
        t.expected.append_bytes(b"\x94\xA5\x92\x32\x96_");

        // Non-compactable. Uses identity coding.
        t.encoder.peer_emit_string(b"@@@@@@");
        t.expected.append_prefix(STRING_LITERAL_IDENTITY_ENCODED);
        t.expected.append_uint32(6);
        t.expected.append_bytes(b"@@@@@@");

        let expected_out = t.expected.take_string();
        assert_eq!(expected_out, t.encoder.peer_take_string());
    });
}

#[test]
fn string_encoding_when_huffman_disabled() {
    for_each_strategy(|t| {
        t.encoder.disable_huffman();
        // Compactable string, but will not use Huffman.
        t.encoder.peer_emit_string(b"feedbeef");
        t.expected.append_prefix(STRING_LITERAL_IDENTITY_ENCODED);
        t.expected.append_uint32(8);
        t.expected.append_bytes(b"feedbeef");

        let expected_out = t.expected.take_string();
        assert_eq!(expected_out, t.encoder.peer_take_string());
    });
}

/// The header block EncodingWithoutCompression and EncodingWithoutHuffman encode.
fn hello_headers() -> HttpHeaderBlock {
    let mut headers = HttpHeaderBlock::new();
    set(&mut headers, b":path", b"/index.html");
    set(&mut headers, b"cookie", b"foo=bar; baz=bing");
    set(&mut headers, b"hello", b"goodbye");
    headers.append_value_or_add_header(b"hello", b"aloha");
    set(&mut headers, b"multivalue", b"value1, value2");
    headers
}

/// What the listener hears for hello_headers: the joined "hello" value under kRepresentations, else its
/// fragments.
fn hello_observed(strategy: EncodeStrategy) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut observed = vec![
        pair(b":path", b"/index.html"),
        pair(b"cookie", b"foo=bar"),
        pair(b"cookie", b"baz=bing"),
    ];
    if strategy == EncodeStrategy::Representations {
        observed.push(pair(b"hello", b"goodbye\0aloha"));
    } else {
        observed.push(pair(b"hello", b"goodbye"));
        observed.push(pair(b"hello", b"aloha"));
    }
    observed.push(pair(b"multivalue", b"value1, value2"));
    observed
}

#[test]
fn encoding_without_compression() {
    for_each_strategy(|t| {
        t.save_headers();
        t.encoder.disable_compression();

        t.expect_non_indexed_literal(b":path", b"/index.html");
        t.expect_non_indexed_literal(b"cookie", b"foo=bar");
        t.expect_non_indexed_literal(b"cookie", b"baz=bing");
        if t.strategy == EncodeStrategy::Representations {
            t.expect_non_indexed_literal(b"hello", b"goodbye\0aloha");
        } else {
            t.expect_non_indexed_literal(b"hello", b"goodbye");
            t.expect_non_indexed_literal(b"hello", b"aloha");
        }
        t.expect_non_indexed_literal(b"multivalue", b"value1, value2");

        t.compare_with_expected_encoding(&hello_headers());

        assert_eq!(t.observed(), hello_observed(t.strategy));
        assert_eq!(
            INITIAL_DYNAMIC_TABLE_SIZE,
            t.encoder.get_dynamic_table_size()
        );
    });
}

#[test]
fn encoding_without_huffman() {
    for_each_strategy(|t| {
        t.save_headers();
        t.encoder.disable_huffman();
        assert!(!t.encoder.peer_huffman_enabled());
        assert!(t.encoder.peer_dynamic_table_enabled());

        // Static table entry: ":path", "/index.html"
        t.expect_index(5);
        // Static table name entry: "cookie"
        t.expect_indexed_literal_with_name_index(32, b"foo=bar");
        t.dynamic_table_insertions += 1;
        t.expect_indexed_literal_with_name_index(32, b"baz=bing");
        t.dynamic_table_insertions += 1;
        if t.strategy == EncodeStrategy::Representations {
            t.expect_indexed_literal(b"hello", b"goodbye\0aloha");
        } else {
            t.expect_indexed_literal(b"hello", b"goodbye");
            let hello_index = t.dynamic_table_insertions;
            t.dynamic_table_insertions += 1;
            // Dynamic table name entry: "hello"
            let index = t.dynamic_index_to_wire_index(hello_index);
            t.expect_indexed_literal_with_name_index(index, b"aloha");
        }
        t.expect_indexed_literal(b"multivalue", b"value1, value2");

        t.compare_with_expected_encoding(&hello_headers());

        assert_eq!(t.observed(), hello_observed(t.strategy));
    });
}

#[test]
fn multiple_encoding_passes() {
    for_each_strategy(|t| {
        t.save_headers();

        // Pass 1.
        {
            let mut headers = HttpHeaderBlock::new();
            set(&mut headers, b"key1", b"value1");
            set(&mut headers, b"cookie", b"a=bb");

            t.expect_index(t.dynamic_index_to_wire_index(t.key_1_index));
            t.expect_index(t.dynamic_index_to_wire_index(t.cookie_a_index));
            t.compare_with_expected_encoding(&headers);
        }
        // Header table is:
        // 65: key1: value1
        // 64: key2: value2
        // 63: cookie: a=bb
        // 62: cookie: c=dd
        // Pass 2.
        {
            let mut headers = HttpHeaderBlock::new();
            set(&mut headers, b"key2", b"value2");
            set(&mut headers, b"cookie", b"c=dd; e=ff");

            // "key2: value2"
            t.expect_index(t.dynamic_index_to_wire_index(t.key_2_index));
            // "cookie: c=dd"
            t.expect_index(t.dynamic_index_to_wire_index(t.cookie_c_index));
            // This cookie evicts key1 from the dynamic table.
            let cookie = t.get_by_name(b"cookie");
            t.expect_indexed_literal_with_name_index(cookie, b"e=ff");
            t.dynamic_table_insertions += 1;

            t.compare_with_expected_encoding(&headers);
        }
        // Header table is:
        // 65: key2: value2
        // 64: cookie: a=bb
        // 63: cookie: c=dd
        // 62: cookie: e=ff
        // Pass 3.
        {
            let mut headers = HttpHeaderBlock::new();
            set(&mut headers, b"key2", b"value2");
            set(&mut headers, b"cookie", b"a=bb; b=cc; c=dd");

            // "key2: value2"
            assert_eq!(65, t.dynamic_index_to_wire_index(t.key_2_index));
            t.expect_index(t.dynamic_index_to_wire_index(t.key_2_index));
            // "cookie: a=bb"
            assert_eq!(64, t.dynamic_index_to_wire_index(t.cookie_a_index));
            t.expect_index(t.dynamic_index_to_wire_index(t.cookie_a_index));
            // This cookie evicts key2 from the dynamic table.
            let cookie = t.get_by_name(b"cookie");
            t.expect_indexed_literal_with_name_index(cookie, b"b=cc");
            t.dynamic_table_insertions += 1;
            // "cookie: c=dd"
            t.expect_index(t.dynamic_index_to_wire_index(t.cookie_c_index));

            t.compare_with_expected_encoding(&headers);
        }

        assert_eq!(
            t.observed(),
            [
                pair(b"key1", b"value1"),
                pair(b"cookie", b"a=bb"),
                pair(b"key2", b"value2"),
                pair(b"cookie", b"c=dd"),
                pair(b"cookie", b"e=ff"),
                pair(b"key2", b"value2"),
                pair(b"cookie", b"a=bb"),
                pair(b"cookie", b"b=cc"),
                pair(b"cookie", b"c=dd"),
            ]
        );
    });
}

#[test]
fn pseudo_headers_first() {
    for_each_strategy(|t| {
        let mut headers = HttpHeaderBlock::new();
        // A pseudo-header that should not be indexed.
        set(&mut headers, b":path", b"/spam/eggs.html");
        // A pseudo-header to be indexed.
        set(&mut headers, b":authority", b"www.example.com");
        // A regular header which precedes ":" alphabetically, should still be encoded after pseudo-headers.
        set(&mut headers, b"-foo", b"bar");
        set(&mut headers, b"foo", b"bar");
        set(&mut headers, b"cookie", b"c=dd");

        // Headers are indexed in the order in which they were added.
        // This entry pushes "cookie: a=bb" back to 63.
        let path = t.get_by_name(b":path");
        t.expect_non_indexed_literal_with_name_index(path, b"/spam/eggs.html");
        let authority = t.get_by_name(b":authority");
        t.expect_indexed_literal_with_name_index(authority, b"www.example.com");
        t.expect_indexed_literal(b"-foo", b"bar");
        t.expect_indexed_literal(b"foo", b"bar");
        let cookie = t.get_by_name(b"cookie");
        t.expect_indexed_literal_with_name_index(cookie, b"c=dd");
        t.compare_with_expected_encoding(&headers);
    });
}

#[test]
fn cookie_to_crumbs() {
    for_each_strategy(|_| {
        let crumbs = HpackEncoder::peer_cookie_to_crumbs;
        // Leading and trailing whitespace is consumed. A space after ';' is consumed. All other spaces remain.
        // ';' at beginning and end of string produce empty crumbs.
        assert_eq!(
            crumbs(b" foo=1;bar=2 ; bar=3;  bing=4; "),
            [&b"foo=1"[..], b"bar=2 ", b"bar=3", b" bing=4", b""]
        );
        assert_eq!(
            crumbs(b";;foo = bar ;; ;baz =bing"),
            [&b""[..], b"", b"foo = bar ", b"", b"", b"baz =bing"]
        );
        assert_eq!(
            crumbs(b"baz=bing; foo=bar; baz=bing"),
            [&b"baz=bing"[..], b"foo=bar", b"baz=bing"]
        );
        assert_eq!(crumbs(b"baz=bing"), [b"baz=bing"]);
        assert_eq!(crumbs(b""), [b""]);
        assert_eq!(
            crumbs(b"foo;bar; baz;baz;bing;"),
            [&b"foo"[..], b"bar", b"baz", b"baz", b"bing", b""]
        );
        assert_eq!(
            crumbs(b" \t foo=1;bar=2 ; bar=3;\t  "),
            [&b"foo=1"[..], b"bar=2 ", b"bar=3", b""]
        );
        assert_eq!(
            crumbs(b" \t foo=1;bar=2 ; bar=3 \t  "),
            [&b"foo=1"[..], b"bar=2 ", b"bar=3"]
        );
    });
}

#[test]
fn decompose_representation() {
    for_each_strategy(|_| {
        let decompose = HpackEncoder::peer_decompose_representation;
        assert_eq!(decompose(b""), [b""]);
        assert_eq!(decompose(b"foobar"), [b"foobar"]);
        assert_eq!(decompose(b"foo\0bar"), [b"foo", b"bar"]);
        assert_eq!(decompose(b"\0foo\0bar"), [&b""[..], b"foo", b"bar"]);
        assert_eq!(decompose(b"foo\0bar\0"), [&b"foo"[..], b"bar", b""]);
        assert_eq!(decompose(b"\0foo\0bar\0"), [&b""[..], b"foo", b"bar", b""]);
    });
}

/// Encoded headers do not carry NUL-delimited values, which HTTP/2 forbids.
#[test]
fn crumble_null_byte_delimited_value() {
    for_each_strategy(|t| {
        if t.strategy == EncodeStrategy::Representations {
            // Asked to encode a list of representations, the encoder leaves NUL-delimited values to the caller.
            return;
        }
        let mut headers = HttpHeaderBlock::new();
        // A header field to be crumbled: "spam: foo\0bar".
        set(&mut headers, b"spam", b"foo");
        headers.append_value_or_add_header(b"spam", b"bar");
        assert_eq!(headers.value_proxy(b"spam"), *b"foo\0bar");

        t.expect_indexed_literal(b"spam", b"foo");
        t.expected.append_prefix(LITERAL_INCREMENTAL_INDEX_OPCODE);
        t.expected.append_uint32(62);
        t.expected.append_prefix(STRING_LITERAL_IDENTITY_ENCODED);
        t.expected.append_uint32(3);
        t.expected.append_bytes(b"bar");
        t.compare_with_expected_encoding(&headers);
    });
}

/// The case most HeaderTableSizeUpdate tests end with: "key3: value3" encoded after the updates expected so
/// far, and added to the dynamic table.
fn expect_key3_added(t: &mut HpackEncoderTest) {
    t.expect_indexed_literal(b"key3", b"value3");

    let mut headers = HttpHeaderBlock::new();
    set(&mut headers, b"key3", b"value3");
    t.compare_with_expected_encoding(&headers);

    assert_eq!(t.newest_entry(), pair(b"key3", b"value3"));
}

#[test]
fn header_table_size_update() {
    for_each_strategy(|t| {
        t.encoder.apply_header_table_size_setting(1024);
        t.expect_header_table_size_update(1024);
        expect_key3_added(t);
    });
}

#[test]
fn header_table_size_update_less_than_upper_bound() {
    for_each_strategy(|t| {
        t.encoder.set_header_table_size_bound(16 * 1024);
        t.encoder.apply_header_table_size_setting(1024);
        t.expect_header_table_size_update(1024);
        expect_key3_added(t);
    });
}

#[test]
fn header_table_size_update_greater_than_upper_bound() {
    for_each_strategy(|t| {
        t.encoder.set_header_table_size_bound(512);
        t.encoder.apply_header_table_size_setting(1024);
        // The peer's SETTINGS_HEADER_TABLE_SIZE is larger than the upper bound, so the dynamic table is limited
        // to the bound.
        t.expect_header_table_size_update(512);
        expect_key3_added(t);
    });
}

#[test]
fn header_table_size_update_upper_bound_smaller_then_larger() {
    for_each_strategy(|t| {
        t.encoder.apply_header_table_size_setting(1024);
        t.encoder.set_header_table_size_bound(512);
        // The upper bound is smaller than the value in SETTINGS, so it takes precedence.
        t.expect_header_table_size_update(512);
        t.expect_indexed_literal(b"key3", b"value3");

        let mut headers = HttpHeaderBlock::new();
        set(&mut headers, b"key3", b"value3");
        t.compare_with_expected_encoding(&headers);

        assert_eq!(t.newest_entry(), pair(b"key3", b"value3"));

        t.encoder.set_header_table_size_bound(2 * 1024);
        // Now that the upper bound has been relaxed, the value from SETTINGS is used.
        t.expect_header_table_size_update(1024);
        let key3 = t.table().get_by_name_and_value(b"key3", b"value3");
        t.expect_index(key3);
        t.expect_indexed_literal(b"key4", b"value4");

        set(&mut headers, b"key4", b"value4");
        t.compare_with_expected_encoding(&headers);

        assert_eq!(t.newest_entry(), pair(b"key4", b"value4"));
    });
}

#[test]
fn header_table_size_update_upper_bound_is_zero() {
    for_each_strategy(|t| {
        t.encoder.apply_header_table_size_setting(1024);
        t.encoder.set_header_table_size_bound(0);
        // A table size bound of 0 disables dynamic table compression.
        t.expect_header_table_size_update(0);
        t.expect_non_indexed_literal(b"key3", b"value3");

        let mut headers = HttpHeaderBlock::new();
        set(&mut headers, b"key3", b"value3");
        t.compare_with_expected_encoding(&headers);

        assert_eq!(0, t.dynamic_entry_count());
    });
}

#[test]
fn header_table_size_update_with_min() {
    for_each_strategy(|t| {
        let starting_size = t.table().settings_size_bound();
        let setting = u32::try_from(starting_size).unwrap();
        t.encoder.apply_header_table_size_setting(setting - 2);
        t.encoder.apply_header_table_size_setting(setting - 1);
        // The low watermark is encoded, so the peer knows to evict entries if necessary.
        t.expect_header_table_size_update(starting_size - 2);
        t.expect_header_table_size_update(starting_size - 1);
        expect_key3_added(t);
    });
}

#[test]
fn header_table_size_update_with_existing_size() {
    for_each_strategy(|t| {
        let size = t.table().settings_size_bound();
        t.encoder
            .apply_header_table_size_setting(u32::try_from(size).unwrap());
        // No encoded size update.
        expect_key3_added(t);
    });
}

#[test]
fn header_table_size_updates_with_greater_size() {
    for_each_strategy(|t| {
        let starting_size = t.table().settings_size_bound();
        let setting = u32::try_from(starting_size).unwrap();
        t.encoder.apply_header_table_size_setting(setting + 1);
        t.encoder.apply_header_table_size_setting(setting + 2);
        // Only a single size update to the final size.
        t.expect_header_table_size_update(starting_size + 2);
        expect_key3_added(t);
    });
}

/// Negative control: a wrong expectation (a literal where the encoder indexes) fails under every strategy.
#[test]
fn wrong_expectation_fails() {
    for strategy in ALL_STRATEGIES {
        let failed = std::panic::catch_unwind(|| {
            let t = &mut HpackEncoderTest::new(strategy);
            t.expect_indexed_literal(b"key2", b"value2");
            let mut headers = HttpHeaderBlock::new();
            set(&mut headers, b"key2", b"value2");
            t.compare_with_expected_encoding(&headers);
        })
        .is_err();
        assert!(failed, "strategy {strategy:?}");
    }
}

/// Control: the incremental strategies' blocks come back in several pieces, so their cases exercise Next's
/// bound, and the pieces join into the block kDefault encodes.
#[test]
fn incremental_strategies_take_pieces() {
    let mut headers = HttpHeaderBlock::new();
    set(
        &mut headers,
        b"key3",
        b"a value that is longer than sixteen bytes",
    );
    set(&mut headers, b"cookie", b"a=bb; c=dd; e=ff");
    let whole = HpackEncoder::new().encode_header_block(&headers);
    let (incremental, pieces) = drain(HpackEncoder::new().encode_header_set(&headers));
    assert_eq!((incremental, pieces > 1), (whole.clone(), true));
    let representations: Vec<_> = headers.iter().collect();
    let mut encoder = HpackEncoder::new();
    let (by_representations, pieces) = drain(encoder.encode_representations(&representations));
    assert_eq!((by_representations, pieces > 1), (whole, true));
}
