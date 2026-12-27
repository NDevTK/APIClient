//! brotli common/constants.h and constants.c: the format's alphabet sizes and limits (RFC 7932), and the block
//! length prefix code ranges (RFC 7932 §6 Encoding of Block-Switch Commands).

/// RFC 7932 §3.3 Alphabet Sizes.
pub const BROTLI_NUM_LITERAL_SYMBOLS: u32 = 256;
pub const BROTLI_NUM_COMMAND_SYMBOLS: usize = 704;
pub const BROTLI_NUM_BLOCK_LEN_SYMBOLS: u32 = 26;

/// RFC 7932 §3.5 Complex Prefix Codes.
pub const BROTLI_REPEAT_PREVIOUS_CODE_LENGTH: u64 = 16;
pub const BROTLI_REPEAT_ZERO_CODE_LENGTH: u64 = 17;
pub const BROTLI_CODE_LENGTH_CODES: usize = BROTLI_REPEAT_ZERO_CODE_LENGTH as usize + 1;
/// "code length of 8 is repeated".
pub const BROTLI_INITIAL_REPEATED_CODE_LENGTH: u64 = 8;

/// RFC 7932 §4 Encoding of Distances.
pub const BROTLI_NUM_DISTANCE_SHORT_CODES: u32 = 16;
pub const BROTLI_MAX_DISTANCE_BITS: u32 = 24;

/// BROTLI_DISTANCE_ALPHABET_SIZE: the distance alphabet of NPOSTFIX and NDIRECT with `max_nbits` extra bits.
pub const fn brotli_distance_alphabet_size(npostfix: u32, ndirect: u32, max_nbits: u32) -> u32 {
    BROTLI_NUM_DISTANCE_SHORT_CODES + ndirect + (max_nbits << (npostfix + 1))
}

/// ((1 << 31) - 4), the distance past which the decoder fails: no sum of a decoded distance and a short code's
/// delta overflows a 32-bit signed integer.
pub const BROTLI_MAX_ALLOWED_DISTANCE: i32 = 0x7FFFFFFC;

/// RFC 7932 §7.1 Context Modes and Context ID Lookup for Literals: "context IDs for literals are in the range
/// of 0..63".
pub const BROTLI_LITERAL_CONTEXT_BITS: u32 = 6;
/// RFC 7932 §7.2 Context ID for Distances.
pub const BROTLI_DISTANCE_CONTEXT_BITS: u32 = 2;

/// RFC 7932 §9.1 Format of the Stream Header: the slack between the window and the largest backward distance.
pub const BROTLI_WINDOW_GAP: i32 = 16;

/// The values a block length prefix code covers: [offset, offset + 2^nbits).
#[derive(Clone, Copy)]
pub struct BrotliPrefixCodeRange {
    pub offset: u16,
    pub nbits: u8,
}

const fn r(offset: u16, nbits: u8) -> BrotliPrefixCodeRange {
    BrotliPrefixCodeRange { offset, nbits }
}

/// _kBrotliPrefixCodeRanges: the block length codes of RFC 7932 §6 Encoding of Block-Switch Commands.
pub const BROTLI_PREFIX_CODE_RANGES: [BrotliPrefixCodeRange;
    BROTLI_NUM_BLOCK_LEN_SYMBOLS as usize] = [
    r(1, 2),
    r(5, 2),
    r(9, 2),
    r(13, 2),
    r(17, 3),
    r(25, 3),
    r(33, 3),
    r(41, 3),
    r(49, 4),
    r(65, 4),
    r(81, 4),
    r(97, 4),
    r(113, 5),
    r(145, 5),
    r(177, 5),
    r(209, 5),
    r(241, 6),
    r(305, 6),
    r(369, 7),
    r(497, 8),
    r(753, 9),
    r(1265, 10),
    r(2289, 11),
    r(4337, 12),
    r(8433, 13),
    r(16625, 24),
];
