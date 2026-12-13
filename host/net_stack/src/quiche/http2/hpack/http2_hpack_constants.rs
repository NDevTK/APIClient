//! quiche/http2/hpack/http2_hpack_constants.h at 0b2bc13f: the kinds of HPACK entry (RFC 7541 §6 Binary Format)
//! and the first index of the dynamic table.

use std::fmt;

/// The index of the dynamic table's newest entry; the static table holds 1 to 61 (RFC 7541 §2.3.3 Index Address
/// Space).
pub const FIRST_DYNAMIC_TABLE_INDEX: usize = 62;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum HpackEntryType {
    /// An index into the static or dynamic table; decoding it leaves the dynamic table as it is.
    IndexedHeader,
    /// A literal value, with a literal or indexed name, added to the dynamic table after decoding.
    IndexedLiteralHeader,
    /// A literal value, with a literal or indexed name, not added to the dynamic table, though a proxy may add
    /// it when forwarding.
    UnindexedLiteralHeader,
    /// A literal value, with a literal or indexed name, that neither the decoder nor a forwarding proxy adds to
    /// a dynamic table.
    NeverIndexedLiteralHeader,
    /// The size limit of the encoder's dynamic table, within the decoder's SETTINGS_HEADER_TABLE_SIZE.
    DynamicTableSizeUpdate,
}

pub fn hpack_entry_type_to_string(v: HpackEntryType) -> &'static str {
    match v {
        HpackEntryType::IndexedHeader => "kIndexedHeader",
        HpackEntryType::DynamicTableSizeUpdate => "kDynamicTableSizeUpdate",
        HpackEntryType::IndexedLiteralHeader => "kIndexedLiteralHeader",
        HpackEntryType::UnindexedLiteralHeader => "kUnindexedLiteralHeader",
        HpackEntryType::NeverIndexedLiteralHeader => "kNeverIndexedLiteralHeader",
    }
}

impl fmt::Display for HpackEntryType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(hpack_entry_type_to_string(*self))
    }
}
