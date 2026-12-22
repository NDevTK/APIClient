//! quiche/http2/hpack/decoder/hpack_whole_entry_listener.h at ac027f30: what HpackWholeEntryBuffer reports, one
//! whole entry at a time. HpackWholeEntryNoOpListener, which quiche's buffer swaps in after an error, is not
//! ported: here the buffer makes no listener call once it has reported an error.

use super::hpack_decoder_string_buffer::HpackDecoderStringBuffer;
use super::hpack_decoding_error::HpackDecodingError;
use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;

/// A literal's string buffers are handed with `input`, the input of the decode call that completed the entry,
/// against which an unbuffered string is read.
pub trait HpackWholeEntryListener {
    /// An indexed header field (RFC 7541 §6.1 Indexed Header Field Representation); the index should be non-zero,
    /// which the caller has not checked.
    fn on_indexed_header(&mut self, index: usize);

    /// A literal header field with an indexed name (§6.2 Literal Header Field Representation); `name_index` is
    /// non-zero, and `entry_type` is one of the three literal kinds.
    fn on_name_index_and_literal_value(
        &mut self,
        entry_type: HpackEntryType,
        name_index: usize,
        value_buffer: &mut HpackDecoderStringBuffer,
        input: &[u8],
    );

    /// A literal header field with a literal name; `entry_type` is one of the three literal kinds.
    fn on_literal_name_and_value(
        &mut self,
        entry_type: HpackEntryType,
        name_buffer: &mut HpackDecoderStringBuffer,
        value_buffer: &mut HpackDecoderStringBuffer,
        input: &[u8],
    );

    /// A dynamic table size update (§6.3 Dynamic Table Size Update).
    fn on_dynamic_table_size_update(&mut self, size: usize);

    /// The first error the buffer detected; no call follows it.
    fn on_hpack_decode_error(&mut self, error: HpackDecodingError);
}
