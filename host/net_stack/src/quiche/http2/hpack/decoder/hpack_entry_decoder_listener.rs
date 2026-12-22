//! quiche/http2/hpack/decoder/hpack_entry_decoder_listener.h at ac027f30: what HpackEntryDecoder reports, one
//! entry at a time. HpackEntryDecoderVLoggingListener, which only logs, and HpackEntryDecoderNoOpListener, which
//! no member-3 code uses, are not ported.

use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;

pub trait HpackEntryDecoderListener {
    /// An indexed header field (RFC 7541 §6.1 Indexed Header Field Representation); the index should be non-zero,
    /// which the caller has not checked.
    fn on_indexed_header(&mut self, index: usize);

    /// The start of a literal header field (§6.2 Literal Header Field Representation). `maybe_name_index` is 0
    /// for a literal name, which on_name_start begins next; else it indexes the name in the static or dynamic
    /// table and on_value_start comes next. `entry_type` says whether the field is added to the dynamic table.
    fn on_start_literal_header(&mut self, entry_type: HpackEntryType, maybe_name_index: usize);

    /// A literal name of `len` encoded bytes begins; on_name_data gives them.
    fn on_name_start(&mut self, huffman_encoded: bool, len: usize);
    fn on_name_data(&mut self, data: &[u8]);
    /// The name is complete; on_value_start comes next.
    fn on_name_end(&mut self);

    /// A literal value of `len` encoded bytes begins; on_value_data gives them.
    fn on_value_start(&mut self, huffman_encoded: bool, len: usize);
    fn on_value_data(&mut self, data: &[u8]);
    /// The value, and with it the literal header field, is complete.
    fn on_value_end(&mut self);

    /// A dynamic table size update (§6.3 Dynamic Table Size Update).
    fn on_dynamic_table_size_update(&mut self, size: usize);
}
