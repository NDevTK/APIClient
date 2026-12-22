//! quiche/http2/hpack/decoder/hpack_whole_entry_buffer.cc at ac027f30: assembles the parts HpackEntryDecoder
//! reports into whole entries, so its listener sees one call per entry however the block was split.
//!
//! The listener and the decode call's input are borrowed per call through `with_listener`, where quiche's buffer
//! keeps a listener pointer. After the first error nothing reaches any listener, where quiche swaps in a no-op
//! listener that a later set_listener could replace; HpackDecoder never calls set_listener.

use super::hpack_decoder_string_buffer::HpackDecoderStringBuffer;
use super::hpack_decoding_error::HpackDecodingError;
use super::hpack_entry_decoder_listener::HpackEntryDecoderListener;
use super::hpack_whole_entry_listener::HpackWholeEntryListener;
use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;

pub struct HpackWholeEntryBuffer {
    name: HpackDecoderStringBuffer,
    value: HpackDecoderStringBuffer,
    /// The longest on-the-wire string, plain or Huffman encoded, accepted (RFC 7541 §5.2 String Literal
    /// Representation); a longer one is a COMPRESSION_ERROR, a connection error.
    max_string_size_bytes: usize,
    /// The name index of the literal being decoded, or 0 for a literal name.
    maybe_name_index: usize,
    /// The kind of the literal being decoded; None before the first.
    entry_type: Option<HpackEntryType>,
    error_detected: bool,
}

impl HpackWholeEntryBuffer {
    pub fn new(max_string_size_bytes: usize) -> Self {
        Self {
            name: HpackDecoderStringBuffer::default(),
            value: HpackDecoderStringBuffer::default(),
            max_string_size_bytes,
            maybe_name_index: 0,
            entry_type: None,
            error_detected: false,
        }
    }

    pub fn set_max_string_size_bytes(&mut self, max_string_size_bytes: usize) {
        self.max_string_size_bytes = max_string_size_bytes;
    }

    /// Copies the strings still read from `input` into their buffers, for an entry that continues past it. See
    /// HpackDecoder::decode_fragment.
    pub fn buffer_strings_if_unbuffered(&mut self, input: &[u8]) {
        self.name.buffer_string_if_unbuffered(input);
        self.value.buffer_string_if_unbuffered(input);
    }

    /// Whether an error was detected and reported; no listener call follows it.
    pub fn error_detected(&self) -> bool {
        self.error_detected
    }

    /// The HpackEntryDecoderListener that assembles the parts of entries decoded from `input` for `listener`.
    pub fn with_listener<'b>(
        &'b mut self,
        listener: &'b mut dyn HpackWholeEntryListener,
        input: &'b [u8],
    ) -> HpackWholeEntryBufferListener<'b> {
        HpackWholeEntryBufferListener {
            buffer: self,
            listener,
            input,
        }
    }
}

/// An HpackWholeEntryBuffer bound to the listener and input of one decode call.
pub struct HpackWholeEntryBufferListener<'b> {
    buffer: &'b mut HpackWholeEntryBuffer,
    listener: &'b mut dyn HpackWholeEntryListener,
    input: &'b [u8],
}

impl HpackWholeEntryBufferListener<'_> {
    fn report_error(&mut self, error: HpackDecodingError) {
        if !self.buffer.error_detected {
            self.buffer.error_detected = true;
            self.listener.on_hpack_decode_error(error);
        }
    }
}

impl HpackEntryDecoderListener for HpackWholeEntryBufferListener<'_> {
    fn on_indexed_header(&mut self, index: usize) {
        if !self.buffer.error_detected {
            self.listener.on_indexed_header(index);
        }
    }

    fn on_start_literal_header(&mut self, entry_type: HpackEntryType, maybe_name_index: usize) {
        self.buffer.entry_type = Some(entry_type);
        self.buffer.maybe_name_index = maybe_name_index;
    }

    fn on_name_start(&mut self, huffman_encoded: bool, len: usize) {
        debug_assert_eq!(self.buffer.maybe_name_index, 0);
        if self.buffer.error_detected {
            return;
        }
        if len > self.buffer.max_string_size_bytes {
            self.report_error(HpackDecodingError::NameTooLong);
            return;
        }
        self.buffer.name.on_start(huffman_encoded, len);
    }

    fn on_name_data(&mut self, data: &[u8]) {
        debug_assert_eq!(self.buffer.maybe_name_index, 0);
        if !self.buffer.error_detected && !self.buffer.name.on_data(data, self.input) {
            self.report_error(HpackDecodingError::NameHuffmanError);
        }
    }

    fn on_name_end(&mut self) {
        debug_assert_eq!(self.buffer.maybe_name_index, 0);
        if !self.buffer.error_detected && !self.buffer.name.on_end() {
            self.report_error(HpackDecodingError::NameHuffmanError);
        }
    }

    fn on_value_start(&mut self, huffman_encoded: bool, len: usize) {
        if self.buffer.error_detected {
            return;
        }
        if len > self.buffer.max_string_size_bytes {
            self.report_error(HpackDecodingError::ValueTooLong);
            return;
        }
        self.buffer.value.on_start(huffman_encoded, len);
    }

    fn on_value_data(&mut self, data: &[u8]) {
        if !self.buffer.error_detected && !self.buffer.value.on_data(data, self.input) {
            self.report_error(HpackDecodingError::ValueHuffmanError);
        }
    }

    fn on_value_end(&mut self) {
        if self.buffer.error_detected {
            return;
        }
        if !self.buffer.value.on_end() {
            self.report_error(HpackDecodingError::ValueHuffmanError);
            return;
        }
        let buffer = &mut *self.buffer;
        let entry_type = buffer
            .entry_type
            .expect("HpackEntryDecoder starts a literal before its value");
        if buffer.maybe_name_index == 0 {
            self.listener.on_literal_name_and_value(
                entry_type,
                &mut buffer.name,
                &mut buffer.value,
                self.input,
            );
            buffer.name.reset();
        } else {
            self.listener.on_name_index_and_literal_value(
                entry_type,
                buffer.maybe_name_index,
                &mut buffer.value,
                self.input,
            );
        }
        buffer.value.reset();
    }

    fn on_dynamic_table_size_update(&mut self, size: usize) {
        if !self.buffer.error_detected {
            self.listener.on_dynamic_table_size_update(size);
        }
    }
}
