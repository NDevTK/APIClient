//! quiche/http2/hpack/hpack_constants.cc at 0b2bc13f: the 61 entries of RFC 7541 Appendix A Static Table
//! Definition, the one HpackStaticTable built from them, and the prefixes the encoder writes. The Huffman code
//! vector is not ported: no file in quiche reads it, and the encoder reads huffman_spec_tables.

use std::sync::OnceLock;

use super::hpack_static_table::HpackStaticTable;

/// The initial SETTINGS_HEADER_TABLE_SIZE (RFC 9113 §6.5.2 Defined Settings).
pub const DEFAULT_HEADER_TABLE_SIZE_SETTING: u32 = 4096;

/// `bits` stored in the top `bit_size` bits of a byte.
#[derive(Clone, Copy, Debug)]
pub struct HpackPrefix {
    pub bits: u8,
    pub bit_size: usize,
}

/// A static table entry as written in the source.
pub struct HpackStaticEntry {
    pub name: &'static [u8],
    pub value: &'static [u8],
}

const fn se(name: &'static [u8], value: &'static [u8]) -> HpackStaticEntry {
    HpackStaticEntry { name, value }
}

/// The static table, index 1 first; checked row for row against RFC 7541 Appendix A.
#[rustfmt::skip]
static HPACK_STATIC_TABLE: [HpackStaticEntry; 61] = [
    se(b":authority", b""),
    se(b":method", b"GET"),
    se(b":method", b"POST"),
    se(b":path", b"/"),
    se(b":path", b"/index.html"),
    se(b":scheme", b"http"),
    se(b":scheme", b"https"),
    se(b":status", b"200"),
    se(b":status", b"204"),
    se(b":status", b"206"),
    se(b":status", b"304"),
    se(b":status", b"400"),
    se(b":status", b"404"),
    se(b":status", b"500"),
    se(b"accept-charset", b""),
    se(b"accept-encoding", b"gzip, deflate"),
    se(b"accept-language", b""),
    se(b"accept-ranges", b""),
    se(b"accept", b""),
    se(b"access-control-allow-origin", b""),
    se(b"age", b""),
    se(b"allow", b""),
    se(b"authorization", b""),
    se(b"cache-control", b""),
    se(b"content-disposition", b""),
    se(b"content-encoding", b""),
    se(b"content-language", b""),
    se(b"content-length", b""),
    se(b"content-location", b""),
    se(b"content-range", b""),
    se(b"content-type", b""),
    se(b"cookie", b""),
    se(b"date", b""),
    se(b"etag", b""),
    se(b"expect", b""),
    se(b"expires", b""),
    se(b"from", b""),
    se(b"host", b""),
    se(b"if-match", b""),
    se(b"if-modified-since", b""),
    se(b"if-none-match", b""),
    se(b"if-range", b""),
    se(b"if-unmodified-since", b""),
    se(b"last-modified", b""),
    se(b"link", b""),
    se(b"location", b""),
    se(b"max-forwards", b""),
    se(b"proxy-authenticate", b""),
    se(b"proxy-authorization", b""),
    se(b"range", b""),
    se(b"referer", b""),
    se(b"refresh", b""),
    se(b"retry-after", b""),
    se(b"server", b""),
    se(b"set-cookie", b""),
    se(b"strict-transport-security", b""),
    se(b"transfer-encoding", b""),
    se(b"user-agent", b""),
    se(b"vary", b""),
    se(b"via", b""),
    se(b"www-authenticate", b""),
];

pub fn hpack_static_table_vector() -> &'static [HpackStaticEntry] {
    &HPACK_STATIC_TABLE
}

/// The process's one static table, built on first use.
pub fn obtain_hpack_static_table() -> &'static HpackStaticTable {
    static SHARED_STATIC_TABLE: OnceLock<HpackStaticTable> = OnceLock::new();
    SHARED_STATIC_TABLE.get_or_init(|| {
        let mut table = HpackStaticTable::default();
        table.initialize(hpack_static_table_vector());
        assert!(table.is_initialized());
        table
    })
}
