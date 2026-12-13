//! quiche/http2/hpack/huffman/hpack_huffman_decoder.cc at 0b2bc13f: decodes a string encoded with HPACK's Huffman
//! code (RFC 7541 Appendix B Huffman Code) incrementally, as fragments of it arrive.
//!
//! A symbol is a byte, or EOS (256). A symbol's canonical is its position when the symbols are sorted by code
//! length and then by value: canonical 0 is '0', the first 5-bit code, and the last is EOS, the last 30-bit
//! code. Codes of one length are consecutive, in symbol order.
//!
//! quiche's reloadable flag hpack_huffman_decoder_optimizations selects between two decoders. Chrome 155 builds
//! quiche's default flags (quiche_flags_impl.cc), which set each flag to its external value, true for this one
//! (quiche_feature_flags_list.h). Only that decoder is ported: an 8-bit table for codes of 8 bits or fewer, and
//! an 8-byte read into an empty accumulator.

use std::fmt;

/// The bits extracted from the encoded string and not yet decoded. A u64 holds the longest code (30 bits) plus
/// a whole byte, so bits are always added in whole bytes.
pub type HuffmanAccumulator = u64;
pub type HuffmanAccumulatorBitCount = usize;

/// A code (5 to 30 bits).
type HuffmanCode = u32;

const MIN_CODE_BIT_COUNT: u16 = 5;
const MAX_CODE_BIT_COUNT: u16 = 30;
const HUFFMAN_CODE_BIT_COUNT: u32 = HuffmanCode::BITS;
const HUFFMAN_ACCUMULATOR_BIT_COUNT: HuffmanAccumulatorBitCount = HuffmanAccumulator::BITS as usize;
const EXTRA_ACCUMULATOR_BIT_COUNT: u32 = HuffmanAccumulator::BITS - HUFFMAN_CODE_BIT_COUNT;

/// The codes of one length.
#[derive(Debug)]
struct PrefixInfo {
    /// The first code of this length, left-justified: its first bit is the high-order bit.
    first_code: HuffmanCode,
    code_length: u16,
    /// The canonical of the first code of this length.
    first_canonical: u16,
}

impl PrefixInfo {
    /// The canonical of the code of this length that `bits`, the leading bits of the encoded string, start with.
    fn decode_to_canonical(&self, bits: HuffmanCode) -> u32 {
        let ordinal_in_length =
            (bits - self.first_code) >> (HUFFMAN_CODE_BIT_COUNT - u32::from(self.code_length));
        u32::from(self.first_canonical) + ordinal_in_length
    }
}

/// The codes whose length `value`, the leading bits of the encoded string, starts with. quiche generated this
/// tree; it is kept as written.
#[rustfmt::skip]
#[allow(clippy::collapsible_else_if, clippy::unusual_byte_groupings)]
fn prefix_to_info(value: HuffmanCode) -> PrefixInfo {
    if value < 0b10111000000000000000000000000000 {
        if value < 0b01010000000000000000000000000000 {
            PrefixInfo { first_code: 0b00000000000000000000000000000000, code_length: 5, first_canonical: 0 }
        } else {
            PrefixInfo { first_code: 0b01010000000000000000000000000000, code_length: 6, first_canonical: 10 }
        }
    } else {
        if value < 0b11111110000000000000000000000000 {
            if value < 0b11111000000000000000000000000000 {
                PrefixInfo { first_code: 0b10111000000000000000000000000000, code_length: 7, first_canonical: 36 }
            } else {
                PrefixInfo { first_code: 0b11111000000000000000000000000000, code_length: 8, first_canonical: 68 }
            }
        } else {
            if value < 0b11111111110000000000000000000000 {
                if value < 0b11111111101000000000000000000000 {
                    if value < 0b11111111010000000000000000000000 {
                        PrefixInfo { first_code: 0b11111110000000000000000000000000, code_length: 10, first_canonical: 74 }
                    } else {
                        PrefixInfo { first_code: 0b11111111010000000000000000000000, code_length: 11, first_canonical: 79 }
                    }
                } else {
                    PrefixInfo { first_code: 0b11111111101000000000000000000000, code_length: 12, first_canonical: 82 }
                }
            } else {
                if value < 0b11111111111111100000000000000000 {
                    if value < 0b11111111111110000000000000000000 {
                        if value < 0b11111111111100000000000000000000 {
                            PrefixInfo { first_code: 0b11111111110000000000000000000000, code_length: 13, first_canonical: 84 }
                        } else {
                            PrefixInfo { first_code: 0b11111111111100000000000000000000, code_length: 14, first_canonical: 90 }
                        }
                    } else {
                        PrefixInfo { first_code: 0b11111111111110000000000000000000, code_length: 15, first_canonical: 92 }
                    }
                } else {
                    if value < 0b11111111111111110100100000000000 {
                        if value < 0b11111111111111101110000000000000 {
                            if value < 0b11111111111111100110000000000000 {
                                PrefixInfo { first_code: 0b11111111111111100000000000000000, code_length: 19, first_canonical: 95 }
                            } else {
                                PrefixInfo { first_code: 0b11111111111111100110000000000000, code_length: 20, first_canonical: 98 }
                            }
                        } else {
                            PrefixInfo { first_code: 0b11111111111111101110000000000000, code_length: 21, first_canonical: 106 }
                        }
                    } else {
                        if value < 0b11111111111111111110101000000000 {
                            if value < 0b11111111111111111011000000000000 {
                                PrefixInfo { first_code: 0b11111111111111110100100000000000, code_length: 22, first_canonical: 119 }
                            } else {
                                PrefixInfo { first_code: 0b11111111111111111011000000000000, code_length: 23, first_canonical: 145 }
                            }
                        } else {
                            if value < 0b11111111111111111111101111000000 {
                                if value < 0b11111111111111111111100000000000 {
                                    if value < 0b11111111111111111111011000000000 {
                                        PrefixInfo { first_code: 0b11111111111111111110101000000000, code_length: 24, first_canonical: 174 }
                                    } else {
                                        PrefixInfo { first_code: 0b11111111111111111111011000000000, code_length: 25, first_canonical: 186 }
                                    }
                                } else {
                                    PrefixInfo { first_code: 0b11111111111111111111100000000000, code_length: 26, first_canonical: 190 }
                                }
                            } else {
                                if value < 0b11111111111111111111111111110000 {
                                    if value < 0b11111111111111111111111000100000 {
                                        PrefixInfo { first_code: 0b11111111111111111111101111000000, code_length: 27, first_canonical: 205 }
                                    } else {
                                        PrefixInfo { first_code: 0b11111111111111111111111000100000, code_length: 28, first_canonical: 224 }
                                    }
                                } else {
                                    PrefixInfo { first_code: 0b11111111111111111111111111110000, code_length: 30, first_canonical: 253 }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The symbol of each canonical below EOS.
#[rustfmt::skip]
const CANONICAL_TO_SYMBOL: [u8; 256] = [
    0x30, 0x31, 0x32, 0x61, 0x63, 0x65, 0x69, 0x6f,
    0x73, 0x74, 0x20, 0x25, 0x2d, 0x2e, 0x2f, 0x33,
    0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3d, 0x41,
    0x5f, 0x62, 0x64, 0x66, 0x67, 0x68, 0x6c, 0x6d,
    0x6e, 0x70, 0x72, 0x75, 0x3a, 0x42, 0x43, 0x44,
    0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x4b, 0x4c,
    0x4d, 0x4e, 0x4f, 0x50, 0x51, 0x52, 0x53, 0x54,
    0x55, 0x56, 0x57, 0x59, 0x6a, 0x6b, 0x71, 0x76,
    0x77, 0x78, 0x79, 0x7a, 0x26, 0x2a, 0x2c, 0x3b,
    0x58, 0x5a, 0x21, 0x22, 0x28, 0x29, 0x3f, 0x27,
    0x2b, 0x7c, 0x23, 0x3e, 0x00, 0x24, 0x40, 0x5b,
    0x5d, 0x7e, 0x5e, 0x7d, 0x3c, 0x60, 0x7b, 0x5c,
    0xc3, 0xd0, 0x80, 0x82, 0x83, 0xa2, 0xb8, 0xc2,
    0xe0, 0xe2, 0x99, 0xa1, 0xa7, 0xac, 0xb0, 0xb1,
    0xb3, 0xd1, 0xd8, 0xd9, 0xe3, 0xe5, 0xe6, 0x81,
    0x84, 0x85, 0x86, 0x88, 0x92, 0x9a, 0x9c, 0xa0,
    0xa3, 0xa4, 0xa9, 0xaa, 0xad, 0xb2, 0xb5, 0xb9,
    0xba, 0xbb, 0xbd, 0xbe, 0xc4, 0xc6, 0xe4, 0xe8,
    0xe9, 0x01, 0x87, 0x89, 0x8a, 0x8b, 0x8c, 0x8d,
    0x8f, 0x93, 0x95, 0x96, 0x97, 0x98, 0x9b, 0x9d,
    0x9e, 0xa5, 0xa6, 0xa8, 0xae, 0xaf, 0xb4, 0xb6,
    0xb7, 0xbc, 0xbf, 0xc5, 0xe7, 0xef, 0x09, 0x8e,
    0x90, 0x91, 0x94, 0x9f, 0xab, 0xce, 0xd7, 0xe1,
    0xec, 0xed, 0xc7, 0xcf, 0xea, 0xeb, 0xc0, 0xc1,
    0xc8, 0xc9, 0xca, 0xcd, 0xd2, 0xd5, 0xda, 0xdb,
    0xee, 0xf0, 0xf2, 0xf3, 0xff, 0xcb, 0xcc, 0xd3,
    0xd4, 0xd6, 0xdd, 0xde, 0xdf, 0xf1, 0xf4, 0xf5,
    0xf6, 0xf7, 0xf8, 0xfa, 0xfb, 0xfc, 0xfd, 0xfe,
    0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x0b,
    0x0c, 0x0e, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14,
    0x15, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1d,
    0x1e, 0x1f, 0x7f, 0xdc, 0xf9, 0x0a, 0x0d, 0x16,
];

/// The symbol a code of 8 bits or fewer encodes, and its length.
#[derive(Clone, Copy)]
struct ShortCodeInfo {
    symbol: u8,
    length: u8,
}

const fn sc(symbol: u8, length: u8) -> ShortCodeInfo {
    ShortCodeInfo { symbol, length }
}

/// The code of 8 bits or fewer that each 8-bit prefix of the encoded string starts with. The prefixes 0b11111110
/// and 0b11111111, past the end, start longer codes.
#[rustfmt::skip]
const SHORT_CODE_TABLE: [ShortCodeInfo; 254] = [
    sc(0x30, 5), sc(0x30, 5), sc(0x30, 5), sc(0x30, 5), sc(0x30, 5), sc(0x30, 5), sc(0x30, 5), sc(0x30, 5),
    sc(0x31, 5), sc(0x31, 5), sc(0x31, 5), sc(0x31, 5), sc(0x31, 5), sc(0x31, 5), sc(0x31, 5), sc(0x31, 5),
    sc(0x32, 5), sc(0x32, 5), sc(0x32, 5), sc(0x32, 5), sc(0x32, 5), sc(0x32, 5), sc(0x32, 5), sc(0x32, 5),
    sc(0x61, 5), sc(0x61, 5), sc(0x61, 5), sc(0x61, 5), sc(0x61, 5), sc(0x61, 5), sc(0x61, 5), sc(0x61, 5),
    sc(0x63, 5), sc(0x63, 5), sc(0x63, 5), sc(0x63, 5), sc(0x63, 5), sc(0x63, 5), sc(0x63, 5), sc(0x63, 5),
    sc(0x65, 5), sc(0x65, 5), sc(0x65, 5), sc(0x65, 5), sc(0x65, 5), sc(0x65, 5), sc(0x65, 5), sc(0x65, 5),
    sc(0x69, 5), sc(0x69, 5), sc(0x69, 5), sc(0x69, 5), sc(0x69, 5), sc(0x69, 5), sc(0x69, 5), sc(0x69, 5),
    sc(0x6f, 5), sc(0x6f, 5), sc(0x6f, 5), sc(0x6f, 5), sc(0x6f, 5), sc(0x6f, 5), sc(0x6f, 5), sc(0x6f, 5),
    sc(0x73, 5), sc(0x73, 5), sc(0x73, 5), sc(0x73, 5), sc(0x73, 5), sc(0x73, 5), sc(0x73, 5), sc(0x73, 5),
    sc(0x74, 5), sc(0x74, 5), sc(0x74, 5), sc(0x74, 5), sc(0x74, 5), sc(0x74, 5), sc(0x74, 5), sc(0x74, 5),
    sc(0x20, 6), sc(0x20, 6), sc(0x20, 6), sc(0x20, 6), sc(0x25, 6), sc(0x25, 6), sc(0x25, 6), sc(0x25, 6),
    sc(0x2d, 6), sc(0x2d, 6), sc(0x2d, 6), sc(0x2d, 6), sc(0x2e, 6), sc(0x2e, 6), sc(0x2e, 6), sc(0x2e, 6),
    sc(0x2f, 6), sc(0x2f, 6), sc(0x2f, 6), sc(0x2f, 6), sc(0x33, 6), sc(0x33, 6), sc(0x33, 6), sc(0x33, 6),
    sc(0x34, 6), sc(0x34, 6), sc(0x34, 6), sc(0x34, 6), sc(0x35, 6), sc(0x35, 6), sc(0x35, 6), sc(0x35, 6),
    sc(0x36, 6), sc(0x36, 6), sc(0x36, 6), sc(0x36, 6), sc(0x37, 6), sc(0x37, 6), sc(0x37, 6), sc(0x37, 6),
    sc(0x38, 6), sc(0x38, 6), sc(0x38, 6), sc(0x38, 6), sc(0x39, 6), sc(0x39, 6), sc(0x39, 6), sc(0x39, 6),
    sc(0x3d, 6), sc(0x3d, 6), sc(0x3d, 6), sc(0x3d, 6), sc(0x41, 6), sc(0x41, 6), sc(0x41, 6), sc(0x41, 6),
    sc(0x5f, 6), sc(0x5f, 6), sc(0x5f, 6), sc(0x5f, 6), sc(0x62, 6), sc(0x62, 6), sc(0x62, 6), sc(0x62, 6),
    sc(0x64, 6), sc(0x64, 6), sc(0x64, 6), sc(0x64, 6), sc(0x66, 6), sc(0x66, 6), sc(0x66, 6), sc(0x66, 6),
    sc(0x67, 6), sc(0x67, 6), sc(0x67, 6), sc(0x67, 6), sc(0x68, 6), sc(0x68, 6), sc(0x68, 6), sc(0x68, 6),
    sc(0x6c, 6), sc(0x6c, 6), sc(0x6c, 6), sc(0x6c, 6), sc(0x6d, 6), sc(0x6d, 6), sc(0x6d, 6), sc(0x6d, 6),
    sc(0x6e, 6), sc(0x6e, 6), sc(0x6e, 6), sc(0x6e, 6), sc(0x70, 6), sc(0x70, 6), sc(0x70, 6), sc(0x70, 6),
    sc(0x72, 6), sc(0x72, 6), sc(0x72, 6), sc(0x72, 6), sc(0x75, 6), sc(0x75, 6), sc(0x75, 6), sc(0x75, 6),
    sc(0x3a, 7), sc(0x3a, 7), sc(0x42, 7), sc(0x42, 7), sc(0x43, 7), sc(0x43, 7), sc(0x44, 7), sc(0x44, 7),
    sc(0x45, 7), sc(0x45, 7), sc(0x46, 7), sc(0x46, 7), sc(0x47, 7), sc(0x47, 7), sc(0x48, 7), sc(0x48, 7),
    sc(0x49, 7), sc(0x49, 7), sc(0x4a, 7), sc(0x4a, 7), sc(0x4b, 7), sc(0x4b, 7), sc(0x4c, 7), sc(0x4c, 7),
    sc(0x4d, 7), sc(0x4d, 7), sc(0x4e, 7), sc(0x4e, 7), sc(0x4f, 7), sc(0x4f, 7), sc(0x50, 7), sc(0x50, 7),
    sc(0x51, 7), sc(0x51, 7), sc(0x52, 7), sc(0x52, 7), sc(0x53, 7), sc(0x53, 7), sc(0x54, 7), sc(0x54, 7),
    sc(0x55, 7), sc(0x55, 7), sc(0x56, 7), sc(0x56, 7), sc(0x57, 7), sc(0x57, 7), sc(0x59, 7), sc(0x59, 7),
    sc(0x6a, 7), sc(0x6a, 7), sc(0x6b, 7), sc(0x6b, 7), sc(0x71, 7), sc(0x71, 7), sc(0x76, 7), sc(0x76, 7),
    sc(0x77, 7), sc(0x77, 7), sc(0x78, 7), sc(0x78, 7), sc(0x79, 7), sc(0x79, 7), sc(0x7a, 7), sc(0x7a, 7),
    sc(0x26, 8), sc(0x2a, 8), sc(0x2c, 8), sc(0x3b, 8), sc(0x58, 8), sc(0x5a, 8),
];

/// The leading edge of the bits to decode. The high-order bit of `accumulator` is the next bit to decode, and
/// the bits below the first `count` hold either zeros or the leading bits of the input not yet appended.
#[derive(Default)]
pub struct HuffmanBitBuffer {
    accumulator: HuffmanAccumulator,
    count: HuffmanAccumulatorBitCount,
}

impl HuffmanBitBuffer {
    /// Prepares for decoding a new string.
    pub fn reset(&mut self) {
        self.accumulator = 0;
        self.count = 0;
    }

    /// Adds as many whole bytes of `input` as fit, and returns how many it added. With 8 bytes or more of input,
    /// one big-endian read fills the accumulator; the bits it reads below the new count are the next bytes' own,
    /// which a later append writes again.
    pub fn append_bytes(&mut self, input: &[u8]) -> usize {
        let mut free_cnt = self.free_count();
        let bytes_available = input.len();
        if free_cnt < 8 || bytes_available == 0 {
            return 0;
        }
        if let Some(word) = input.first_chunk::<8>() {
            let loaded = u64::from_be_bytes(*word);
            let bytes_to_add = (free_cnt / 8).min(8);
            self.accumulator |= loaded >> self.count;
            self.count += bytes_to_add * 8;
            return bytes_to_add;
        }
        // Top up the accumulator until there is no room for a whole byte.
        let mut bytes_used = 0;
        for &b in input {
            free_cnt -= 8;
            self.accumulator |= HuffmanAccumulator::from(b) << free_cnt;
            bytes_used += 1;
            if free_cnt < 8 {
                break;
            }
        }
        self.count += bytes_used * 8;
        bytes_used
    }

    pub fn value(&self) -> HuffmanAccumulator {
        self.accumulator
    }

    /// The number of bits of the encoded string in the accumulator.
    pub fn count(&self) -> HuffmanAccumulatorBitCount {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The number of bits that can still be added.
    pub fn free_count(&self) -> HuffmanAccumulatorBitCount {
        HUFFMAN_ACCUMULATOR_BIT_COUNT - self.count
    }

    /// Consumes the leading `code_length` bits.
    pub fn consume_bits(&mut self, code_length: HuffmanAccumulatorBitCount) {
        debug_assert!(code_length <= self.count, "{code_length} > {self}");
        self.accumulator <<= code_length;
        self.count -= code_length;
    }

    /// Whether what remains may end an encoded string: RFC 7541 §5.2 pads the last byte with the most significant
    /// bits of EOS, all ones, so at most 7 bits remain and all are 1.
    pub fn input_properly_terminated(&self) -> bool {
        let cnt = self.count;
        if cnt < 8 {
            if cnt == 0 {
                return true;
            }
            let expected: HuffmanAccumulator = !(!0 >> cnt);
            // Decoding shifts left, and at the end no input is left to have been read below the count.
            debug_assert_eq!(
                self.accumulator & !expected,
                0,
                "\n  expected: {expected:064b}\n  {self}"
            );
            return self.accumulator == expected;
        }
        false
    }
}

impl fmt::Display for HuffmanBitBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{{accumulator: {:064b}; count: {}}}",
            self.accumulator, self.count
        )
    }
}

#[derive(Default)]
pub struct HpackHuffmanDecoder {
    bit_buffer: HuffmanBitBuffer,
}

impl HpackHuffmanDecoder {
    /// Prepares for decoding a new string.
    pub fn reset(&mut self) {
        self.bit_buffer.reset();
    }

    /// Decodes the part of an encoded string in `input`, appending its symbols to `output`, and stops when the
    /// input is drained and the bit buffer holds no whole code. At the start of a string the caller first calls
    /// `reset`; after the end, `input_properly_terminated`. Returns false when the input encodes EOS, which RFC
    /// 7541 §5.2 calls a decoding error.
    pub fn decode(&mut self, mut input: &[u8], output: &mut Vec<u8>) -> bool {
        input = &input[self.bit_buffer.append_bytes(input)..];
        loop {
            if self.bit_buffer.count() >= 8 {
                // The high 8 bits may hold a whole code of 5 to 8 bits.
                let short_code =
                    (self.bit_buffer.value() >> (HUFFMAN_ACCUMULATOR_BIT_COUNT - 8)) as usize;
                if let Some(info) = SHORT_CODE_TABLE.get(short_code) {
                    self.bit_buffer.consume_bits(usize::from(info.length));
                    output.push(info.symbol);
                    continue;
                }
            } else {
                // Top up a drained bit buffer and try the table again.
                let byte_count = self.bit_buffer.append_bytes(input);
                if byte_count > 0 {
                    input = &input[byte_count..];
                    continue;
                }
            }

            let code_prefix =
                (self.bit_buffer.value() >> EXTRA_ACCUMULATOR_BIT_COUNT) as HuffmanCode;
            let prefix_info = prefix_to_info(code_prefix);
            debug_assert!(
                (MIN_CODE_BIT_COUNT..=MAX_CODE_BIT_COUNT).contains(&prefix_info.code_length),
                "{prefix_info:?}"
            );
            if usize::from(prefix_info.code_length) <= self.bit_buffer.count() {
                let canonical = prefix_info.decode_to_canonical(code_prefix) as usize;
                // Only EOS lies past the bytes.
                let Some(&symbol) = CANONICAL_TO_SYMBOL.get(canonical) else {
                    return false;
                };
                output.push(symbol);
                self.bit_buffer
                    .consume_bits(usize::from(prefix_info.code_length));
                continue;
            }
            // Not enough bits for the next code: add as many bytes as are available and fit.
            let byte_count = self.bit_buffer.append_bytes(input);
            if byte_count == 0 {
                debug_assert!(input.is_empty(), "{} bytes left", input.len());
                return true;
            }
            input = &input[byte_count..];
        }
    }

    /// Whether what remains in the bit buffer may end an encoded string; called after `decode` returned true for
    /// the string's last fragment.
    pub fn input_properly_terminated(&self) -> bool {
        self.bit_buffer.input_properly_terminated()
    }
}

impl fmt::Display for HpackHuffmanDecoder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.bit_buffer.fmt(f)
    }
}
