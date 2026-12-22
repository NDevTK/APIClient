//! quiche/http2/hpack/decoder/hpack_decoder_state.cc at ac027f30: the HPACK decompressor state. It resolves each
//! whole entry against the static and dynamic tables, applies RFC 7541 §3.2 Header Field Representation
//! Processing to the dynamic table, and reports the resulting header fields to an HpackDecoderListener.
//!
//! The listener is borrowed per call: `with_listener` binds the state to one, and the bound value is the
//! HpackWholeEntryListener that HpackWholeEntryBuffer drives.

use super::hpack_decoder_listener::HpackDecoderListener;
use super::hpack_decoder_string_buffer::HpackDecoderStringBuffer;
use super::hpack_decoder_tables::HpackDecoderTables;
use super::hpack_decoding_error::{HpackDecodingError, hpack_decoding_error_to_string};
use super::hpack_whole_entry_listener::HpackWholeEntryListener;
use crate::quiche::http2::core::http2_constants::Http2SettingsInfo;
use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;

/// The complete string in `string_buffer`, which is reset; `input` is as for HpackDecoderStringBuffer::str.
fn extract_string(string_buffer: &mut HpackDecoderStringBuffer, input: &[u8]) -> Vec<u8> {
    if string_buffer.is_buffered() {
        string_buffer.release_string(input)
    } else {
        let result = string_buffer.str(input).to_vec();
        string_buffer.reset();
        result
    }
}

pub struct HpackDecoderState {
    decoder_tables: HpackDecoderTables,
    /// The most recent SETTINGS_HEADER_TABLE_SIZE the peer acknowledged.
    final_header_table_size: u32,
    /// The lowest SETTINGS_HEADER_TABLE_SIZE the peer acknowledged since the last block's first size update.
    lowest_header_table_size: u32,
    /// Whether the block's next entry must be a dynamic table size update.
    require_dynamic_table_size_update: bool,
    /// Whether the block's next entry may be a dynamic table size update.
    allow_dynamic_table_size_update: bool,
    saw_dynamic_table_size_update: bool,
    /// The first error detected and reported; no listener call follows it.
    error: HpackDecodingError,
}

impl Default for HpackDecoderState {
    fn default() -> Self {
        let final_header_table_size = Http2SettingsInfo::default_header_table_size();
        Self {
            decoder_tables: HpackDecoderTables::default(),
            final_header_table_size,
            lowest_header_table_size: final_header_table_size,
            require_dynamic_table_size_update: false,
            allow_dynamic_table_size_update: true,
            saw_dynamic_table_size_update: false,
            error: HpackDecodingError::Ok,
        }
    }
}

impl HpackDecoderState {
    /// Notes a SETTINGS_HEADER_TABLE_SIZE the peer acknowledged. Between a SETTINGS ACK and the next block, the
    /// caller applies the lowest value acknowledged and then the final one, so that the next block's size updates
    /// can be checked against both (RFC 7541 §4.2 Maximum Table Size).
    pub fn apply_header_table_size_setting(&mut self, header_table_size: u32) {
        debug_assert!(self.lowest_header_table_size <= self.final_header_table_size);
        if header_table_size < self.lowest_header_table_size {
            self.lowest_header_table_size = header_table_size;
        }
        self.final_header_table_size = header_table_size;
    }

    /// The most recently applied SETTINGS_HEADER_TABLE_SIZE.
    pub fn get_current_header_table_size_setting(&self) -> usize {
        self.final_header_table_size as usize
    }

    /// A HEADERS or PUSH_PROMISE block begins. After an acknowledged setting below the size the peer's encoder
    /// uses, the block must begin with a size update at most the lowest acknowledged value (§4.2).
    pub fn on_header_block_start(&mut self, listener: &mut dyn HpackDecoderListener) {
        // After an error the encoder's and decoder's tables may differ, so the state is not reused.
        debug_assert_eq!(self.error, HpackDecodingError::Ok);
        debug_assert!(self.lowest_header_table_size <= self.final_header_table_size);
        self.allow_dynamic_table_size_update = true;
        self.saw_dynamic_table_size_update = false;
        self.require_dynamic_table_size_update = (self.lowest_header_table_size as usize)
            < self.decoder_tables.current_header_table_size()
            || (self.final_header_table_size as usize)
                < self.decoder_tables.header_table_size_limit();
        listener.on_header_list_start();
    }

    /// The block, with any CONTINUATION frames, has been decoded.
    pub fn on_header_block_end(&mut self, listener: &mut dyn HpackDecoderListener) {
        if self.error != HpackDecodingError::Ok {
            return;
        }
        if self.require_dynamic_table_size_update {
            // The block lacked the size update it had to begin with.
            self.report_error(HpackDecodingError::MissingDynamicTableSizeUpdate, listener);
        } else {
            listener.on_header_list_end();
        }
    }

    /// The first error detected, or Ok.
    pub fn error(&self) -> HpackDecodingError {
        self.error
    }

    pub fn get_dynamic_table_size(&self) -> usize {
        self.decoder_tables.current_header_table_size()
    }

    pub fn decoder_tables_for_test(&self) -> &HpackDecoderTables {
        &self.decoder_tables
    }

    /// The tables, as quiche's tests reach them through HpackDecoderStatePeer.
    #[cfg(test)]
    pub(crate) fn decoder_tables_mut_for_test(&mut self) -> &mut HpackDecoderTables {
        &mut self.decoder_tables
    }

    /// The HpackWholeEntryListener that applies whole entries to this state and reports to `listener`.
    pub fn with_listener<'b>(
        &'b mut self,
        listener: &'b mut dyn HpackDecoderListener,
    ) -> HpackDecoderStateListener<'b> {
        HpackDecoderStateListener {
            state: self,
            listener,
        }
    }

    /// Reports `error` to `listener` if it is the first.
    fn report_error(&mut self, error: HpackDecodingError, listener: &mut dyn HpackDecoderListener) {
        if self.error == HpackDecodingError::Ok {
            listener.on_header_error_detected(hpack_decoding_error_to_string(error));
            self.error = error;
        }
    }
}

/// An HpackDecoderState bound to one listener.
pub struct HpackDecoderStateListener<'b> {
    state: &'b mut HpackDecoderState,
    listener: &'b mut dyn HpackDecoderListener,
}

impl HpackDecoderStateListener<'_> {
    fn report_error(&mut self, error: HpackDecodingError) {
        self.state.report_error(error, self.listener);
    }

    /// Whether a header field may be decoded now; it ends the block's run of size updates.
    fn start_header_field(&mut self) -> bool {
        if self.state.error != HpackDecodingError::Ok {
            return false;
        }
        if self.state.require_dynamic_table_size_update {
            self.report_error(HpackDecodingError::MissingDynamicTableSizeUpdate);
            return false;
        }
        self.state.allow_dynamic_table_size_update = false;
        true
    }
}

impl HpackWholeEntryListener for HpackDecoderStateListener<'_> {
    fn on_indexed_header(&mut self, index: usize) {
        if !self.start_header_field() {
            return;
        }
        match self.state.decoder_tables.lookup(index) {
            Some(entry) => self.listener.on_header(entry.name(), entry.value()),
            None => self.report_error(HpackDecodingError::InvalidIndex),
        }
    }

    fn on_name_index_and_literal_value(
        &mut self,
        entry_type: HpackEntryType,
        name_index: usize,
        value_buffer: &mut HpackDecoderStringBuffer,
        input: &[u8],
    ) {
        if !self.start_header_field() {
            return;
        }
        let Some(entry) = self.state.decoder_tables.lookup(name_index) else {
            self.report_error(HpackDecodingError::InvalidNameIndex);
            return;
        };
        let value = extract_string(value_buffer, input);
        self.listener.on_header(entry.name(), &value);
        if entry_type == HpackEntryType::IndexedLiteralHeader {
            let name = entry.name().to_vec();
            self.state.decoder_tables.insert(name, value);
        }
    }

    fn on_literal_name_and_value(
        &mut self,
        entry_type: HpackEntryType,
        name_buffer: &mut HpackDecoderStringBuffer,
        value_buffer: &mut HpackDecoderStringBuffer,
        input: &[u8],
    ) {
        if !self.start_header_field() {
            return;
        }
        let name = extract_string(name_buffer, input);
        let value = extract_string(value_buffer, input);
        self.listener.on_header(&name, &value);
        if entry_type == HpackEntryType::IndexedLiteralHeader {
            self.state.decoder_tables.insert(name, value);
        }
    }

    /// §6.3 Dynamic Table Size Update: at most two, before the block's first header field; the first of a block
    /// that requires one is at most the lowest acknowledged setting, and any other at most the final one.
    fn on_dynamic_table_size_update(&mut self, size_limit: usize) {
        let state = &mut *self.state;
        if state.error != HpackDecodingError::Ok {
            return;
        }
        debug_assert!(state.lowest_header_table_size <= state.final_header_table_size);
        if !state.allow_dynamic_table_size_update {
            self.report_error(HpackDecodingError::DynamicTableSizeUpdateNotAllowed);
            return;
        }
        if state.require_dynamic_table_size_update {
            if size_limit > state.lowest_header_table_size as usize {
                self.report_error(
                    HpackDecodingError::InitialDynamicTableSizeUpdateIsAboveLowWaterMark,
                );
                return;
            }
            state.require_dynamic_table_size_update = false;
        } else if size_limit > state.final_header_table_size as usize {
            self.report_error(HpackDecodingError::DynamicTableSizeUpdateIsAboveAcknowledgedSetting);
            return;
        }
        state.decoder_tables.dynamic_table_size_update(size_limit);
        if state.saw_dynamic_table_size_update {
            state.allow_dynamic_table_size_update = false;
        } else {
            state.saw_dynamic_table_size_update = true;
        }
        // A later update in this block need not go below the acknowledged settings' low water mark.
        state.lowest_header_table_size = state.final_header_table_size;
    }

    fn on_hpack_decode_error(&mut self, error: HpackDecodingError) {
        self.report_error(error);
    }
}
