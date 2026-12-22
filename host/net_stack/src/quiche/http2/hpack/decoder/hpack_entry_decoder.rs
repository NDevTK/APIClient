//! quiche/http2/hpack/decoder/hpack_entry_decoder.cc at ac027f30: decodes one HPACK entry (RFC 7541 §6 Binary
//! Format), its kind and integer and then any literal name and value, resumably across buffers, reporting each
//! part to an HpackEntryDecoderListener as it is decoded.

use super::hpack_decoding_error::HpackDecodingError;
use super::hpack_entry_decoder_listener::HpackEntryDecoderListener;
use super::hpack_entry_type_decoder::HpackEntryTypeDecoder;
use super::hpack_string_decoder::HpackStringDecoder;
use super::hpack_string_decoder_listener::HpackStringDecoderListener;
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::hpack::http2_hpack_constants::HpackEntryType;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EntryDecoderState {
    /// The kind and integer were begun in an earlier buffer.
    #[default]
    ResumeDecodingType,
    /// The kind and integer are decoded. The entry ends here for an indexed header or a size update; a literal
    /// goes on to its name when the integer is 0, else to its value.
    DecodedType,
    /// A literal name comes next.
    StartDecodingName,
    /// A literal name was begun in an earlier buffer.
    ResumeDecodingName,
    /// A literal value comes next.
    StartDecodingValue,
    /// A literal value was begun in an earlier buffer.
    ResumeDecodingValue,
}

/// Reports a string's parts as a literal name's.
struct NameDecoderListener<'a>(&'a mut dyn HpackEntryDecoderListener);

impl HpackStringDecoderListener for NameDecoderListener<'_> {
    fn on_string_start(&mut self, huffman_encoded: bool, len: usize) {
        self.0.on_name_start(huffman_encoded, len);
    }
    fn on_string_data(&mut self, data: &[u8]) {
        self.0.on_name_data(data);
    }
    fn on_string_end(&mut self) {
        self.0.on_name_end();
    }
}

/// Reports a string's parts as a literal value's.
struct ValueDecoderListener<'a>(&'a mut dyn HpackEntryDecoderListener);

impl HpackStringDecoderListener for ValueDecoderListener<'_> {
    fn on_string_start(&mut self, huffman_encoded: bool, len: usize) {
        self.0.on_value_start(huffman_encoded, len);
    }
    fn on_string_data(&mut self, data: &[u8]) {
        self.0.on_value_data(data);
    }
    fn on_string_end(&mut self) {
        self.0.on_value_end();
    }
}

#[derive(Default)]
pub struct HpackEntryDecoder {
    entry_type_decoder: HpackEntryTypeDecoder,
    string_decoder: HpackStringDecoder,
    state: EntryDecoderState,
    error: HpackDecodingError,
}

impl HpackEntryDecoder {
    /// Starts decoding an entry at `db`'s cursor, which the caller guarantees has a byte.
    pub fn start(
        &mut self,
        db: &mut DecodeBuffer<'_>,
        listener: &mut dyn HpackEntryDecoderListener,
    ) -> DecodeStatus {
        debug_assert!(db.has_data());
        let status = self.entry_type_decoder.start(db);
        match status {
            DecodeStatus::DecodeDone => {
                // An index fits in 32 bits, since SETTINGS_HEADER_TABLE_SIZE, which bounds the table, does.
                if self.entry_type_decoder.varint() > u64::from(u32::MAX) {
                    self.error = HpackDecodingError::IndexVarintError;
                    return DecodeStatus::DecodeError;
                }
                // An indexed header, by far the most common entry, is only its kind and index.
                if self.entry_type_decoder.entry_type() == HpackEntryType::IndexedHeader {
                    listener.on_indexed_header(self.entry_type_decoder.varint() as usize);
                    return DecodeStatus::DecodeDone;
                }
                self.state = EntryDecoderState::DecodedType;
                self.resume(db, listener)
            }
            DecodeStatus::DecodeInProgress => {
                // The buffer ended inside the integer.
                debug_assert_eq!(0, db.remaining());
                self.state = EntryDecoderState::ResumeDecodingType;
                status
            }
            DecodeStatus::DecodeError => {
                // The integer was too long.
                self.error = HpackDecodingError::IndexVarintError;
                status
            }
        }
    }

    /// Continues after `start` or `resume` returned DecodeInProgress.
    pub fn resume(
        &mut self,
        db: &mut DecodeBuffer<'_>,
        listener: &mut dyn HpackEntryDecoderListener,
    ) -> DecodeStatus {
        loop {
            match self.state {
                EntryDecoderState::ResumeDecodingType => {
                    let status = self.entry_type_decoder.resume(db);
                    if status == DecodeStatus::DecodeError {
                        self.error = HpackDecodingError::IndexVarintError;
                    }
                    if status != DecodeStatus::DecodeDone {
                        return status;
                    }
                    self.state = EntryDecoderState::DecodedType;
                }
                EntryDecoderState::DecodedType => {
                    if self.entry_type_decoder.varint() > u64::from(u32::MAX) {
                        self.error = HpackDecodingError::IndexVarintError;
                        return DecodeStatus::DecodeError;
                    }
                    if self.dispatch_on_type(listener) {
                        return DecodeStatus::DecodeDone;
                    }
                }
                EntryDecoderState::StartDecodingName | EntryDecoderState::ResumeDecodingName => {
                    let mut ncb = NameDecoderListener(&mut *listener);
                    let status = if self.state == EntryDecoderState::StartDecodingName {
                        self.string_decoder.start(db, &mut ncb)
                    } else {
                        self.string_decoder.resume(db, &mut ncb)
                    };
                    if status != DecodeStatus::DecodeDone {
                        // For DecodeInProgress; a DecodeError comes only from a name length too long.
                        self.state = EntryDecoderState::ResumeDecodingName;
                        if status == DecodeStatus::DecodeError {
                            self.error = HpackDecodingError::NameLengthVarintError;
                        }
                        return status;
                    }
                    self.state = EntryDecoderState::StartDecodingValue;
                }
                EntryDecoderState::StartDecodingValue | EntryDecoderState::ResumeDecodingValue => {
                    let mut vcb = ValueDecoderListener(&mut *listener);
                    let status = if self.state == EntryDecoderState::StartDecodingValue {
                        self.string_decoder.start(db, &mut vcb)
                    } else {
                        self.string_decoder.resume(db, &mut vcb)
                    };
                    if status == DecodeStatus::DecodeError {
                        self.error = HpackDecodingError::ValueLengthVarintError;
                    }
                    if status == DecodeStatus::DecodeDone {
                        // The value ends the entry.
                        return status;
                    }
                    // For DecodeInProgress; a DecodeError comes only from a value length too long.
                    self.state = EntryDecoderState::ResumeDecodingValue;
                    return status;
                }
            }
        }
    }

    /// The error, after `start` or `resume` returned DecodeError.
    pub fn error(&self) -> HpackDecodingError {
        self.error
    }

    /// Handles the decoded kind and integer: reports an entry that ends with them and returns true, or reports the
    /// start of a literal and sets the state for its name or value.
    fn dispatch_on_type(&mut self, listener: &mut dyn HpackEntryDecoderListener) -> bool {
        let entry_type = self.entry_type_decoder.entry_type();
        let varint = self.entry_type_decoder.varint() as u32;
        debug_assert_eq!(u64::from(varint), self.entry_type_decoder.varint());
        match entry_type {
            HpackEntryType::IndexedHeader => {
                listener.on_indexed_header(varint as usize);
                true
            }
            HpackEntryType::IndexedLiteralHeader
            | HpackEntryType::UnindexedLiteralHeader
            | HpackEntryType::NeverIndexedLiteralHeader => {
                // A literal value, after a literal name when the index is 0 (RFC 7541 §6.2).
                listener.on_start_literal_header(entry_type, varint as usize);
                self.state = if varint == 0 {
                    EntryDecoderState::StartDecodingName
                } else {
                    EntryDecoderState::StartDecodingValue
                };
                false
            }
            HpackEntryType::DynamicTableSizeUpdate => {
                listener.on_dynamic_table_size_update(varint as usize);
                true
            }
        }
    }
}
