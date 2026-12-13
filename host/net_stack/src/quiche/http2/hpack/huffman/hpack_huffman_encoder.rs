//! quiche/http2/hpack/huffman/hpack_huffman_encoder.cc at 0b2bc13f: encodes a string with HPACK's Huffman code
//! (RFC 7541 §5.2 String Literal Representation, and Appendix B Huffman Code).
//!
//! quiche's reloadable flag hpack_huffman_encoder_64bit_accumulator selects a second encoder for inputs of 25
//! bytes or more. Chrome 155 builds quiche's default flags (quiche_flags_impl.cc), which set each flag to its
//! external value, false for this one (quiche_feature_flags_list.h). Only the byte-at-a-time encoder is ported.

use super::huffman_spec_tables::{CODE_LENGTHS, LEFT_CODES};

/// The size in bytes of the Huffman encoding of `plain`, which may exceed `plain.len()`.
pub fn huffman_size(plain: &[u8]) -> usize {
    let bits: u64 = plain
        .iter()
        .map(|&c| u64::from(CODE_LENGTHS[usize::from(c)]))
        .sum();
    let result = bits.div_ceil(8);
    if result > u64::from(u32::MAX) {
        return plain.len();
    }
    result as usize
}

/// Appends the Huffman encoding of `input` to `output`, padded with ones to a whole byte. `encoded_size` is
/// huffman_size(input).
pub fn huffman_encode(input: &[u8], encoded_size: usize, output: &mut Vec<u8>) {
    let original_size = output.len();
    let final_size = original_size + encoded_size;
    // A code shifted to its bit offset spans five bytes, so four spare bytes let the last code be written whole;
    // they stay zero, and are cut off below.
    output.resize(final_size + 4, 0);

    let first = original_size;
    let mut bit_counter: usize = 0;
    for &c in input {
        // The longest code is 30 bits, shifted right by up to 7 to its bit offset: the high 25 bits and the low 2
        // of `code` are always zero.
        let code = u64::from(LEFT_CODES[usize::from(c)]) << (8 - (bit_counter % 8));
        // The byte the code's first bit goes in.
        let current = first + (bit_counter / 8);

        bit_counter += usize::from(CODE_LENGTHS[usize::from(c)]);

        output[current] |= (code >> 32) as u8;
        output[current + 1] |= ((code >> 24) & 0xff) as u8;
        // A zero byte means the rest of the code is zero too.
        if (code & 0xff0000) == 0 {
            continue;
        }
        output[current + 2] |= ((code >> 16) & 0xff) as u8;
        if (code & 0xff00) == 0 {
            continue;
        }
        output[current + 3] |= ((code >> 8) & 0xff) as u8;
        output[current + 4] |= (code & 0xff) as u8;
    }

    // A wrong size would put a cut or overlong string on the wire, so this holds in release too.
    assert_eq!(
        encoded_size,
        bit_counter.div_ceil(8),
        "encoded_size is not huffman_size(input)"
    );

    // The padding: the most significant bits of EOS's code, which are all ones.
    if !bit_counter.is_multiple_of(8) {
        output[first + encoded_size - 1] |= 0xff >> (bit_counter & 7);
    }

    output.truncate(final_size);
}
