//! quiche/http2/hpack/decoder/hpack_decoder_listener.h at 0b2bc13f: what HpackDecoder reports, the header list
//! of each block. HpackDecoderNoOpListener, which no member-3 code uses, is not ported.

pub trait HpackDecoderListener {
    /// A block begins, once per block however many CONTINUATION frames carry it.
    fn on_header_list_start(&mut self);

    /// A header field, in block order; each value of a repeated name is its own call.
    fn on_header(&mut self, name: &[u8], value: &[u8]);

    /// The block decoded without error, once per block.
    fn on_header_list_end(&mut self);

    /// An error was detected; `error_message` may be a GOAWAY's opaque data.
    fn on_header_error_detected(&mut self, error_message: &str);
}
