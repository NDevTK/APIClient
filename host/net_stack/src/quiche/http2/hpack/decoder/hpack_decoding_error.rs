//! quiche/http2/hpack/decoder/hpack_decoding_error.cc at ac027f30: why an HPACK block failed to decode.

use std::fmt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HpackDecodingError {
    /// No error detected so far.
    #[default]
    Ok,
    /// An integer past what the decoder accepts.
    IndexVarintError,
    NameLengthVarintError,
    ValueLengthVarintError,
    /// A string longer than the string buffer accepts.
    NameTooLong,
    ValueTooLong,
    /// A Huffman encoding error.
    NameHuffmanError,
    ValueHuffmanError,
    /// The block should have begun with a dynamic table size update.
    MissingDynamicTableSizeUpdate,
    /// An indexed header field's index is in neither table.
    InvalidIndex,
    /// A literal header field's name index is in neither table.
    InvalidNameIndex,
    /// A dynamic table size update after the block's first header field.
    DynamicTableSizeUpdateNotAllowed,
    /// The block's first size update is above the lowest size the decoder set since the last block.
    InitialDynamicTableSizeUpdateIsAboveLowWaterMark,
    /// A size update above the acknowledged SETTINGS_HEADER_TABLE_SIZE.
    DynamicTableSizeUpdateIsAboveAcknowledgedSetting,
    /// The block ends inside an entry.
    TruncatedBlock,
    /// A fragment longer than the decoder accepts.
    FragmentTooLong,
    /// The block's compressed size is past the decoder's limit.
    CompressedHeaderSizeExceedsLimit,
}

pub fn hpack_decoding_error_to_string(error: HpackDecodingError) -> &'static str {
    match error {
        HpackDecodingError::Ok => "No error detected",
        HpackDecodingError::IndexVarintError => "Index varint beyond implementation limit",
        HpackDecodingError::NameLengthVarintError => {
            "Name length varint beyond implementation limit"
        }
        HpackDecodingError::ValueLengthVarintError => {
            "Value length varint beyond implementation limit"
        }
        HpackDecodingError::NameTooLong => "Name length exceeds buffer limit",
        HpackDecodingError::ValueTooLong => "Value length exceeds buffer limit",
        HpackDecodingError::NameHuffmanError => "Name Huffman encoding error",
        HpackDecodingError::ValueHuffmanError => "Value Huffman encoding error",
        HpackDecodingError::MissingDynamicTableSizeUpdate => "Missing dynamic table size update",
        HpackDecodingError::InvalidIndex => "Invalid index in indexed header field representation",
        HpackDecodingError::InvalidNameIndex => {
            "Invalid index in literal header field with indexed name representation"
        }
        HpackDecodingError::DynamicTableSizeUpdateNotAllowed => {
            "Dynamic table size update not allowed"
        }
        HpackDecodingError::InitialDynamicTableSizeUpdateIsAboveLowWaterMark => {
            "Initial dynamic table size update is above low water mark"
        }
        HpackDecodingError::DynamicTableSizeUpdateIsAboveAcknowledgedSetting => {
            "Dynamic table size update is above acknowledged setting"
        }
        HpackDecodingError::TruncatedBlock => "Block ends in the middle of an instruction",
        HpackDecodingError::FragmentTooLong => "Incoming data fragment exceeds buffer limit",
        HpackDecodingError::CompressedHeaderSizeExceedsLimit => {
            "Total compressed HPACK data size exceeds limit"
        }
    }
}

impl fmt::Display for HpackDecodingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(hpack_decoding_error_to_string(*self))
    }
}
