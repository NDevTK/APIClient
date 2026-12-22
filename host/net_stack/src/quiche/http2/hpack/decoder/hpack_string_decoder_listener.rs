//! quiche/http2/hpack/decoder/hpack_string_decoder_listener.h at ac027f30: what HpackStringDecoder reports. quiche
//! decodes through a template parameter and declares this interface for its tests; here it is the trait the
//! decoder is generic over. HpackStringDecoderVLoggingListener, which only logs, is not ported.

pub trait HpackStringDecoderListener {
    /// Decoding of a string of `len` encoded bytes, perhaps zero, begins; it is Huffman encoded when
    /// `huffman_encoded` is set, else `len` is also its length in plain text.
    fn on_string_start(&mut self, huffman_encoded: bool, len: usize);

    /// Some of the string's encoded bytes, or once an empty slice for an empty string.
    fn on_string_data(&mut self, data: &[u8]);

    /// on_string_data has given every encoded byte.
    fn on_string_end(&mut self);
}
