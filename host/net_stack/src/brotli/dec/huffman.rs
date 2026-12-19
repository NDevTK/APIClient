//! brotli dec/huffman.h and huffman.c: the two-level lookup tables a prefix code decodes through (RFC 7932 §3
//! Compressed Representation of Prefix Codes).
//!
//! A table's root has 2^root_bits entries indexed by the next root_bits input bits, least significant first.
//! An entry with `bits` at most root_bits is a symbol of that code length; one with more points at a
//! second-level table `value` entries past itself, indexed by the next `bits - root_bits` bits.

use crate::brotli::common::constants::BROTLI_CODE_LENGTH_CODES;

pub const BROTLI_HUFFMAN_MAX_CODE_LENGTH: usize = 15;

/// The largest table an alphabet of each size builds with 8 root bits: 26 symbols (block lengths), 258 (block
/// types) and 272 (context maps).
pub const BROTLI_HUFFMAN_MAX_SIZE_26: usize = 396;
pub const BROTLI_HUFFMAN_MAX_SIZE_258: usize = 632;
pub const BROTLI_HUFFMAN_MAX_SIZE_272: usize = 646;

pub const BROTLI_HUFFMAN_MAX_CODE_LENGTH_CODE_LENGTH: usize = 5;

/// The offset of symbol_lists[0] in its array, so the heads of the 16 code lengths' chains sit at -16..-1.
pub const SYMBOL_LISTS_OFFSET: usize = BROTLI_HUFFMAN_MAX_CODE_LENGTH + 1;

/// HuffmanCode: a table entry.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct HuffmanCode {
    /// The code length of the symbol, or, in a root entry pointing at a second-level table, root bits plus the
    /// table's bits.
    pub bits: u8,
    /// The symbol, or the offset from this entry to the second-level table.
    pub value: u16,
}

/// ConstructHuffmanCode.
#[inline]
pub const fn construct_huffman_code(bits: u8, value: u16) -> HuffmanCode {
    HuffmanCode { bits, value }
}

/// BROTLI_REVERSE_BITS_LOWEST: the step that advances a bit-reversed 8-bit key by one at its top bit.
const BROTLI_REVERSE_BITS_LOWEST: u32 = 1 << 7;

/// BrotliReverseBits: the 8-bit reversal of `num` (kReverseBits, or ARM's rbit).
#[inline]
fn reverse_bits(num: u32) -> usize {
    debug_assert!(num < 256, "a key of more than 8 bits");
    usize::from((num as u8).reverse_bits())
}

/// ReplicateValue: stores `code` in table[0], table[step], ... up to table[end - step]; `end` is a multiple of
/// `step`.
#[inline]
fn replicate_value(table: &mut [HuffmanCode], step: usize, mut end: usize, code: HuffmanCode) {
    loop {
        end -= step;
        table[end] = code;
        if end == 0 {
            break;
        }
    }
}

/// NextTableBitSize: the width of the next second-level table, given `count`, the histogram of the code lengths
/// still to place, and `len`, the code length of the next symbol.
#[inline]
fn next_table_bit_size(count: &[u16; 16], mut len: usize, root_bits: usize) -> usize {
    let mut left: i32 = 1 << (len - root_bits);
    while len < BROTLI_HUFFMAN_MAX_CODE_LENGTH {
        left -= i32::from(count[len]);
        if left <= 0 {
            break;
        }
        len += 1;
        left <<= 1;
    }
    len - root_bits
}

/// BrotliBuildCodeLengthsHuffmanTable: the 32-entry table of the code length code, from `code_lengths` in symbol
/// order and `count`, their histogram over 1..5.
pub fn brotli_build_code_lengths_huffman_table(
    table: &mut [HuffmanCode; 32],
    code_lengths: &[u8; BROTLI_CODE_LENGTH_CODES],
    count: &[u16; 16],
) {
    let mut sorted = [0usize; BROTLI_CODE_LENGTH_CODES];
    let mut offset = [0i32; BROTLI_HUFFMAN_MAX_CODE_LENGTH_CODE_LENGTH + 1];

    // Generate offsets into the sorted symbol table by code length.
    let mut symbol: i32 = -1;
    for (bits, o) in offset.iter_mut().enumerate().skip(1) {
        symbol += i32::from(count[bits]);
        *o = symbol;
    }
    // Symbols with code length 0 are placed after all other symbols.
    offset[0] = BROTLI_CODE_LENGTH_CODES as i32 - 1;

    // Sort symbols by length, by symbol order within each length.
    for symbol in (0..BROTLI_CODE_LENGTH_CODES).rev() {
        let o = &mut offset[usize::from(code_lengths[symbol])];
        sorted[*o as usize] = symbol;
        *o -= 1;
    }

    let table_size = 1usize << BROTLI_HUFFMAN_MAX_CODE_LENGTH_CODE_LENGTH;

    // Special case: all symbols but one have 0 code length.
    if offset[0] == 0 {
        let code = construct_huffman_code(0, sorted[0] as u16);
        table.fill(code);
        return;
    }

    // Fill in the table.
    let mut key = 0u32;
    let mut key_step = BROTLI_REVERSE_BITS_LOWEST;
    let mut symbol = 0usize;
    let mut step = 2usize;
    let lengths = count
        .iter()
        .enumerate()
        .take(BROTLI_HUFFMAN_MAX_CODE_LENGTH_CODE_LENGTH + 1);
    for (bits, &bits_count) in lengths.skip(1) {
        for _ in 0..bits_count {
            let code = construct_huffman_code(bits as u8, sorted[symbol] as u16);
            symbol += 1;
            replicate_value(&mut table[reverse_bits(key)..], step, table_size, code);
            key += key_step;
        }
        step <<= 1;
        key_step >>= 1;
    }
}

/// BrotliBuildHuffmanTable: the table of a complete prefix code with `root_bits` root bits, from
/// `symbols_lists_array` (the chains of each code length's symbols, from heads at SYMBOL_LISTS_OFFSET - 16 +
/// length) and `count`, their histogram. Returns the table's size; `count` is left zero above root_bits.
pub fn brotli_build_huffman_table(
    root_table: &mut [HuffmanCode],
    root_bits: usize,
    symbols_lists_array: &[u16],
    count: &mut [u16; 16],
) -> u32 {
    let symbol_lists = |i: i32| symbols_lists_array[(SYMBOL_LISTS_OFFSET as i32 + i) as usize];
    debug_assert!(root_bits <= 8 && BROTLI_HUFFMAN_MAX_CODE_LENGTH - root_bits <= 8);

    let mut max_length: i32 = -1;
    while symbol_lists(max_length) == 0xFFFF {
        max_length -= 1;
    }
    let max_length = (max_length + BROTLI_HUFFMAN_MAX_CODE_LENGTH as i32 + 1) as usize;

    let mut table = 0usize;
    let mut table_bits = root_bits;
    let mut table_size = 1usize << table_bits;
    let mut total_size = table_size;

    // Fill in the root table. Reduce the table size if possible, and create the repetitions by copying.
    if table_bits > max_length {
        table_bits = max_length;
        table_size = 1 << table_bits;
    }
    let mut key = 0u32;
    let mut key_step = BROTLI_REVERSE_BITS_LOWEST;
    let mut step = 2usize;
    for (bits, &bits_count) in count.iter().enumerate().take(table_bits + 1).skip(1) {
        let mut symbol = bits as i32 - (BROTLI_HUFFMAN_MAX_CODE_LENGTH as i32 + 1);
        for _ in 0..bits_count {
            symbol = i32::from(symbol_lists(symbol));
            let code = construct_huffman_code(bits as u8, symbol as u16);
            replicate_value(&mut root_table[reverse_bits(key)..], step, table_size, code);
            key += key_step;
        }
        step <<= 1;
        key_step >>= 1;
    }

    // If root_bits != table_bits then replicate to fill the remaining slots.
    while total_size != table_size {
        root_table.copy_within(0..table_size, table_size);
        table_size <<= 1;
    }

    // Fill in 2nd level tables and add pointers to the root table.
    key_step = BROTLI_REVERSE_BITS_LOWEST >> (root_bits - 1);
    let mut sub_key = BROTLI_REVERSE_BITS_LOWEST << 1;
    let mut sub_key_step = BROTLI_REVERSE_BITS_LOWEST;
    let mut step = 2usize;
    for len in root_bits + 1..=max_length {
        let mut symbol = len as i32 - (BROTLI_HUFFMAN_MAX_CODE_LENGTH as i32 + 1);
        while count[len] != 0 {
            if sub_key == BROTLI_REVERSE_BITS_LOWEST << 1 {
                table += table_size;
                table_bits = next_table_bit_size(count, len, root_bits);
                table_size = 1 << table_bits;
                total_size += table_size;
                let root_key = reverse_bits(key);
                key += key_step;
                root_table[root_key] = construct_huffman_code(
                    (table_bits + root_bits) as u8,
                    (table - root_key) as u16,
                );
                sub_key = 0;
            }
            symbol = i32::from(symbol_lists(symbol));
            let code = construct_huffman_code((len - root_bits) as u8, symbol as u16);
            replicate_value(
                &mut root_table[table + reverse_bits(sub_key)..],
                step,
                table_size,
                code,
            );
            sub_key += sub_key_step;
            count[len] -= 1;
        }
        step <<= 1;
        sub_key_step >>= 1;
    }
    total_size as u32
}

/// BrotliBuildSimpleHuffmanTable: the table of a simple prefix code (RFC 7932 §3.4 Simple Prefix Codes) of
/// `val`'s first num_symbols + 1 symbols, num_symbols 4 meaning four symbols of lengths 1, 2, 3 and 3. Sorts
/// `val`; returns the table's size, 2^root_bits.
pub fn brotli_build_simple_huffman_table(
    table: &mut [HuffmanCode],
    root_bits: usize,
    val: &mut [u16],
    num_symbols: u32,
) -> u32 {
    let goal_size = 1usize << root_bits;
    let c = construct_huffman_code;
    let mut table_size = 1usize;
    match num_symbols {
        0 => table[0] = c(0, val[0]),
        1 => {
            let (lo, hi) = if val[1] > val[0] {
                (val[0], val[1])
            } else {
                (val[1], val[0])
            };
            table[0] = c(1, lo);
            table[1] = c(1, hi);
            table_size = 2;
        }
        2 => {
            table[0] = c(1, val[0]);
            table[2] = c(1, val[0]);
            let (lo, hi) = if val[2] > val[1] {
                (val[1], val[2])
            } else {
                (val[2], val[1])
            };
            table[1] = c(2, lo);
            table[3] = c(2, hi);
            table_size = 4;
        }
        3 => {
            for i in 0..3 {
                for k in i + 1..4 {
                    if val[k] < val[i] {
                        val.swap(i, k);
                    }
                }
            }
            table[0] = c(2, val[0]);
            table[2] = c(2, val[1]);
            table[1] = c(2, val[2]);
            table[3] = c(2, val[3]);
            table_size = 4;
        }
        4 => {
            if val[3] < val[2] {
                val.swap(2, 3);
            }
            table[0] = c(1, val[0]);
            table[1] = c(2, val[1]);
            table[2] = c(1, val[0]);
            table[3] = c(3, val[2]);
            table[4] = c(1, val[0]);
            table[5] = c(2, val[1]);
            table[6] = c(1, val[0]);
            table[7] = c(3, val[3]);
            table_size = 8;
        }
        _ => unreachable!(
            "a simple prefix code has 1 to 4 symbols, not {}",
            num_symbols + 1
        ),
    }
    while table_size != goal_size {
        table.copy_within(0..table_size, table_size);
        table_size <<= 1;
    }
    goal_size as u32
}

/// HuffmanTreeGroup: the tables of one alphabet, the trees of a meta-block's literals, commands or distances.
/// `alphabet_size_limit` bounds the symbols a simple code may name, `alphabet_size_max` the bits it reads them
/// with.
#[derive(Default)]
pub struct HuffmanTreeGroup {
    /// The offset of each tree's root in `codes`.
    pub htrees: Vec<usize>,
    pub codes: Vec<HuffmanCode>,
    pub alphabet_size_max: u16,
    pub alphabet_size_limit: u16,
    pub num_htrees: u16,
}
