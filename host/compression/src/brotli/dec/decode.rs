//! brotli dec/decode.c: the streaming decoder (RFC 7932 §10 Decoding Algorithm) and its one-shot form.
//!
//! BrotliDecoderDecompressStream decodes whatever part of a stream each call is handed into whatever output room
//! it is given, as BrotliSourceStream feeds it chunk by chunk, so every split of the input and output gives the
//! same bytes. Reads that may run out of input are "safe" ones that save and restore the bit reader; while
//! BrotliCheckInputAmount holds, the command loop runs unchecked reads first. When input runs out mid-read, the
//! unread tail goes to an 8-byte buffer that the next call extends a byte at a time until the read completes.

use std::rc::Rc;

use super::bit_reader::{BitReader, bit_mask};
use super::huffman::{
    BROTLI_HUFFMAN_MAX_CODE_LENGTH, BROTLI_HUFFMAN_MAX_CODE_LENGTH_CODE_LENGTH,
    BROTLI_HUFFMAN_MAX_SIZE_26, BROTLI_HUFFMAN_MAX_SIZE_258, HuffmanCode, HuffmanTreeGroup,
    SYMBOL_LISTS_OFFSET, brotli_build_code_lengths_huffman_table, brotli_build_huffman_table,
    brotli_build_simple_huffman_table,
};
use super::prefix::CMD_LUT;
use super::state::{
    BLOCK_LEN_TREES, BrotliDecoderState, CompoundDictionary, ContextMapState, DecodeUint8State,
    HuffmanState, MetablockHeaderArena, MetablockHeaderState, ReadBlockLengthState, RunningState,
    TreeGroupState, UncompressedState, block_type_trees, huffman_tree_group_init,
};
use crate::brotli::common::constants::{
    BROTLI_CODE_LENGTH_CODES, BROTLI_DISTANCE_CONTEXT_BITS, BROTLI_INITIAL_REPEATED_CODE_LENGTH,
    BROTLI_LITERAL_CONTEXT_BITS, BROTLI_MAX_ALLOWED_DISTANCE, BROTLI_MAX_DISTANCE_BITS,
    BROTLI_NUM_BLOCK_LEN_SYMBOLS, BROTLI_NUM_COMMAND_SYMBOLS, BROTLI_NUM_DISTANCE_SHORT_CODES,
    BROTLI_NUM_LITERAL_SYMBOLS, BROTLI_PREFIX_CODE_RANGES, BROTLI_REPEAT_PREVIOUS_CODE_LENGTH,
    BROTLI_WINDOW_GAP, brotli_distance_alphabet_size,
};
use crate::brotli::common::context::{brotli_context, brotli_context_lut};
use crate::brotli::common::dictionary::{
    BROTLI_DICTIONARY, SHARED_BROTLI_MAX_COMPOUND_DICTS, SHARED_BROTLI_MAX_DICTIONARY_WORD_LENGTH,
    SHARED_BROTLI_MIN_DICTIONARY_WORD_LENGTH,
};
use crate::brotli::common::transform::{
    BROTLI_IDENTITY_TRANSFORM, BROTLI_TRANSFORMS, brotli_transform_dictionary_word,
};

/// BrotliDecoderResult.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BrotliDecoderResult {
    Error = 0,
    Success = 1,
    NeedsMoreInput = 2,
    NeedsMoreOutput = 3,
}

/// BrotliDecoderErrorCode: the codes this port can produce. The list's others cannot arise here: allocation
/// failure aborts, as every Rust allocation does; slices make INVALID_ARGUMENTS impossible; the dictionary's
/// data is always set; and an enum leaves no unreachable state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BrotliDecoderErrorCode {
    NoError = 0,
    Success = 1,
    NeedsMoreInput = 2,
    NeedsMoreOutput = 3,
    FormatExuberantNibble = -1,
    FormatReserved = -2,
    FormatExuberantMetaNibble = -3,
    FormatSimpleHuffmanAlphabet = -4,
    FormatSimpleHuffmanSame = -5,
    FormatClSpace = -6,
    FormatHuffmanSpace = -7,
    FormatContextMapRepeat = -8,
    FormatBlockLength1 = -9,
    FormatBlockLength2 = -10,
    FormatTransform = -11,
    FormatDictionary = -12,
    FormatWindowBits = -13,
    FormatPadding1 = -14,
    FormatPadding2 = -15,
    FormatDistance = -16,
    FormatBlockSwitch = -17,
    CompoundDictionary = -18,
}

use BrotliDecoderErrorCode as E;

impl BrotliDecoderErrorCode {
    /// Whether the code is an unrecoverable error.
    pub fn is_error(self) -> bool {
        (self as i32) < 0
    }
}

const HUFFMAN_TABLE_BITS: u32 = 8;
const HUFFMAN_TABLE_MASK: u64 = 0xFF;

/// kRingBufferWriteAheadSlack: room past the ring buffer for two 16-byte copies of a backward reference, and for
/// a transformed dictionary word (a 255-byte prefix, a 32-byte word and a 255-byte suffix).
const RING_BUFFER_WRITE_AHEAD_SLACK: usize = 542;

/// kCodeLengthCodeOrder (RFC 7932 §3.5 Complex Prefix Codes).
const CODE_LENGTH_CODE_ORDER: [u8; BROTLI_CODE_LENGTH_CODES] =
    [1, 2, 3, 4, 0, 5, 17, 6, 16, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// The static prefix code of the code length code lengths, indexed by the next 4 bits: each code's length and
/// value.
const CODE_LENGTH_PREFIX_LENGTH: [u8; 16] = [2, 2, 2, 3, 2, 2, 2, 4, 2, 2, 2, 3, 2, 2, 2, 4];
const CODE_LENGTH_PREFIX_VALUE: [u8; 16] = [0, 4, 3, 2, 0, 4, 3, 1, 0, 4, 3, 2, 0, 4, 3, 5];

/// DecodeVarLenUint8: a number in 0..255 in 1 to 11 bits. `value` keeps the partial value between calls.
fn decode_var_len_uint8(
    substate: &mut DecodeUint8State,
    br: &mut BitReader,
    input: &[u8],
    value: &mut u64,
) -> BrotliDecoderErrorCode {
    if *substate == DecodeUint8State::None {
        let Some(bits) = br.safe_read_bits(input, 1) else {
            return E::NeedsMoreInput;
        };
        if bits == 0 {
            *value = 0;
            return E::Success;
        }
        *substate = DecodeUint8State::Short;
    }
    if *substate == DecodeUint8State::Short {
        let Some(bits) = br.safe_read_bits(input, 3) else {
            return E::NeedsMoreInput;
        };
        if bits == 0 {
            *value = 1;
            *substate = DecodeUint8State::None;
            return E::Success;
        }
        // The value keeps the number of bits to read.
        *value = bits;
        *substate = DecodeUint8State::Long;
    }
    let Some(bits) = br.safe_read_bits(input, *value as u32) else {
        return E::NeedsMoreInput;
    };
    *value = (1u64 << *value) + bits;
    *substate = DecodeUint8State::None;
    E::Success
}

/// DecodeSymbol: the symbol `bits` (at least 15 valid bits) starts with in `table`, whose bits it drops.
#[inline]
fn decode_symbol(bits: u64, table: &[HuffmanCode], br: &mut BitReader) -> u64 {
    let mut idx = (bits & HUFFMAN_TABLE_MASK) as usize;
    let mut entry = table[idx];
    if u32::from(entry.bits) > HUFFMAN_TABLE_BITS {
        let nbits = u32::from(entry.bits) - HUFFMAN_TABLE_BITS;
        br.drop_bits(HUFFMAN_TABLE_BITS);
        idx += usize::from(entry.value) + ((bits >> HUFFMAN_TABLE_BITS) & bit_mask(nbits)) as usize;
        entry = table[idx];
    }
    br.drop_bits(u32::from(entry.bits));
    u64::from(entry.value)
}

/// ReadSymbol: the next symbol, the input amount checked by the caller.
#[inline]
fn read_symbol(table: &[HuffmanCode], br: &mut BitReader, input: &[u8]) -> u64 {
    let bits = br.get_16_bits_unmasked(input);
    decode_symbol(bits, table, br)
}

/// SafeDecodeSymbol: the next symbol from the fewer than 15 bits available; None when they do not decide it.
fn safe_decode_symbol(table: &[HuffmanCode], br: &mut BitReader) -> Option<u64> {
    let mut available_bits = br.available_bits();
    if available_bits == 0 {
        if table[0].bits == 0 {
            return Some(u64::from(table[0].value));
        }
        return None;
    }
    let mut val = br.bits_unmasked();
    let mut idx = (val & HUFFMAN_TABLE_MASK) as usize;
    let entry = table[idx];
    if u32::from(entry.bits) <= HUFFMAN_TABLE_BITS {
        if u32::from(entry.bits) <= available_bits {
            br.drop_bits(u32::from(entry.bits));
            return Some(u64::from(entry.value));
        }
        return None;
    }
    if available_bits <= HUFFMAN_TABLE_BITS {
        return None;
    }
    // Speculatively drop HUFFMAN_TABLE_BITS.
    val = (val & bit_mask(u32::from(entry.bits))) >> HUFFMAN_TABLE_BITS;
    available_bits -= HUFFMAN_TABLE_BITS;
    idx += usize::from(entry.value) + val as usize;
    let entry = table[idx];
    if available_bits < u32::from(entry.bits) {
        return None;
    }
    br.drop_bits(HUFFMAN_TABLE_BITS + u32::from(entry.bits));
    Some(u64::from(entry.value))
}

/// SafeReadSymbol: the next symbol, or None, consuming nothing, when the input ends first.
#[inline]
fn safe_read_symbol(table: &[HuffmanCode], br: &mut BitReader, input: &[u8]) -> Option<u64> {
    match br.safe_get_bits(input, 15) {
        Some(val) => Some(decode_symbol(val, table, br)),
        None => safe_decode_symbol(table, br),
    }
}

/// A symbol PreloadSymbol looked up in the root table: its entry's bits and value.
struct Preloaded {
    bits: u32,
    value: u64,
}

/// PreloadSymbol: looks up the next 8 bits in the root of `table`.
#[inline]
fn preload_symbol(table: &[HuffmanCode], br: &mut BitReader, input: &[u8]) -> Preloaded {
    let entry = table[br.get_8_bits(input) as usize];
    Preloaded {
        bits: u32::from(entry.bits),
        value: u64::from(entry.value),
    }
}

/// ReadPreloadedSymbol: decodes the symbol `p` holds, reading 0 to 15 bits, and preloads the next.
#[inline]
fn read_preloaded_symbol(
    table: &[HuffmanCode],
    br: &mut BitReader,
    input: &[u8],
    p: &mut Preloaded,
) -> u64 {
    let mut result = p.value;
    if p.bits > HUFFMAN_TABLE_BITS {
        let val = br.get_16_bits_unmasked(input);
        let ext = (val & HUFFMAN_TABLE_MASK) as usize + p.value as usize;
        let mask = bit_mask(p.bits - HUFFMAN_TABLE_BITS);
        br.drop_bits(HUFFMAN_TABLE_BITS);
        let entry = table[ext + ((val >> HUFFMAN_TABLE_BITS) & mask) as usize];
        br.drop_bits(u32::from(entry.bits));
        result = u64::from(entry.value);
    } else {
        br.drop_bits(p.bits);
    }
    *p = preload_symbol(table, br, input);
    result
}

/// BrotliCopyPreloadedSymbolsToU8: decodes up to `limit` literals into `ringbuffer` from `pos`, as many as the
/// input amount allows; the caller has made room for `limit`. Returns the number decoded.
fn copy_preloaded_symbols_to_u8(
    table: &[HuffmanCode],
    br: &mut BitReader,
    input: &[u8],
    p: &mut Preloaded,
    ringbuffer: &mut [u8],
    mut pos: usize,
    limit: i32,
) -> i32 {
    // The range where BrotliCheckInputAmount always holds: the bytes before the guard, as bits, at most 15 bits
    // a symbol.
    let mut new_lim = br.guard_distance();
    new_lim *= 8;
    new_lim /= 15;
    const MAXIMAL_OVERREAD: i64 = 4;
    let mut pos_limit = limit;
    if new_lim - MAXIMAL_OVERREAD <= i64::from(limit) {
        pos_limit = (new_lim - MAXIMAL_OVERREAD) as i32;
    }
    if pos_limit < 0 {
        pos_limit = 0;
    }
    let mut copies = pos_limit;
    let pos_limit = pos + pos_limit as usize;
    // The fast path: the input amount is known to suffice.
    while pos < pos_limit {
        debug_assert!(
            br.check_input_amount(),
            "a preloaded literal past the input guard"
        );
        ringbuffer[pos] = read_preloaded_symbol(table, br, input, p) as u8;
        pos += 1;
    }
    // The remainder, each read checked.
    while br.check_input_amount() && copies < limit {
        ringbuffer[pos] = read_preloaded_symbol(table, br, input, p) as u8;
        pos += 1;
        copies += 1;
    }
    copies
}

/// Log2Floor as decode.c defines it: the number of bits `x` needs.
fn log2_floor(mut x: u64) -> u32 {
    let mut result = 0;
    while x != 0 {
        x >>= 1;
        result += 1;
    }
    result
}

/// ReadSimpleHuffmanSymbols: the h.symbol + 1 symbols of a simple prefix code (RFC 7932 §3.4 Simple Prefix
/// Codes), which must be distinct and below `alphabet_size_limit`.
fn read_simple_huffman_symbols(
    alphabet_size_max: u64,
    alphabet_size_limit: u64,
    h: &mut MetablockHeaderArena,
    br: &mut BitReader,
    input: &[u8],
) -> BrotliDecoderErrorCode {
    // max_bits is 1..11; 1 to 4 symbols are read.
    let max_bits = log2_floor(alphabet_size_max - 1);
    let mut i = h.sub_loop_counter;
    let num_symbols = h.symbol;
    while i <= num_symbols {
        let Some(v) = br.safe_read_bits(input, max_bits) else {
            h.sub_loop_counter = i;
            h.substate_huffman = HuffmanState::SimpleRead;
            return E::NeedsMoreInput;
        };
        if v >= alphabet_size_limit {
            return E::FormatSimpleHuffmanAlphabet;
        }
        h.symbols_lists_array[i as usize] = v as u16;
        i += 1;
    }
    let symbols = &h.symbols_lists_array[..=num_symbols as usize];
    for (i, symbol) in symbols.iter().enumerate() {
        if symbols[i + 1..].contains(symbol) {
            return E::FormatSimpleHuffmanSame;
        }
    }
    E::Success
}

impl MetablockHeaderArena {
    /// symbol_lists[i], for i from -16.
    #[inline]
    fn symbol_list(&mut self, i: i32) -> &mut u16 {
        &mut self.symbols_lists_array[(SYMBOL_LISTS_OFFSET as i32 + i) as usize]
    }

    /// ProcessSingleCodeLength: the next symbol has `code_len`; a non-zero length extends its chain, takes its
    /// share of the code space and counts in the histogram.
    #[inline]
    fn process_single_code_length(&mut self, code_len: u64) {
        self.repeat = 0;
        if code_len != 0 {
            let symbol = self.symbol as u16;
            let tail = self.next_symbol[code_len as usize];
            *self.symbol_list(tail) = symbol;
            self.next_symbol[code_len as usize] = i32::from(symbol);
            self.prev_code_len = code_len;
            self.space = self.space.wrapping_sub(32768 >> code_len);
            self.code_length_histo[code_len as usize] += 1;
        }
        self.symbol += 1;
    }

    /// ProcessRepeatedCodeLength: `code_len` 16 repeats the previous non-zero length, 17 repeats zero; a repeat
    /// right after one of the same kind extends it. A run past the alphabet ends the code with its space spoilt.
    #[inline]
    fn process_repeated_code_length(
        &mut self,
        code_len: u64,
        repeat_delta: u64,
        alphabet_size: u64,
    ) {
        let mut extra_bits = 3;
        let mut new_len = 0;
        if code_len == BROTLI_REPEAT_PREVIOUS_CODE_LENGTH {
            new_len = self.prev_code_len;
            extra_bits = 2;
        }
        if self.repeat_code_len != new_len {
            self.repeat = 0;
            self.repeat_code_len = new_len;
        }
        let old_repeat = self.repeat;
        if self.repeat > 0 {
            self.repeat -= 2;
            self.repeat <<= extra_bits;
        }
        self.repeat += repeat_delta + 3;
        let repeat_delta = self.repeat - old_repeat;
        if self.symbol + repeat_delta > alphabet_size {
            self.symbol = alphabet_size;
            self.space = 0xFFFFF;
            return;
        }
        if self.repeat_code_len != 0 {
            let last = self.symbol + repeat_delta;
            let mut next = self.next_symbol[self.repeat_code_len as usize];
            loop {
                *self.symbol_list(next) = self.symbol as u16;
                next = self.symbol as i32;
                self.symbol += 1;
                if self.symbol == last {
                    break;
                }
            }
            self.next_symbol[self.repeat_code_len as usize] = next;
            self.space = self
                .space
                .wrapping_sub(repeat_delta << (15 - self.repeat_code_len));
            let histo = &mut self.code_length_histo[self.repeat_code_len as usize];
            *histo = (u64::from(*histo) + repeat_delta) as u16;
        } else {
            self.symbol += repeat_delta;
        }
    }
}

/// ReadSymbolCodeLengths: the symbols' code lengths, decoded through the code length code while the input
/// amount suffices for unchecked reads.
fn read_symbol_code_lengths(
    alphabet_size: u64,
    h: &mut MetablockHeaderArena,
    br: &mut BitReader,
    input: &[u8],
) -> BrotliDecoderErrorCode {
    if !br.warmup(input) {
        return E::NeedsMoreInput;
    }
    while h.symbol < alphabet_size && h.space > 0 {
        if !br.check_input_amount() {
            return E::NeedsMoreInput;
        }
        br.fill_bit_window(input);
        let p = h.table[(br.bits_unmasked()
            & bit_mask(BROTLI_HUFFMAN_MAX_CODE_LENGTH_CODE_LENGTH as u32))
            as usize];
        br.drop_bits(u32::from(p.bits)); // 1..5 bits.
        let code_len = u64::from(p.value); // 0..17.
        if code_len < BROTLI_REPEAT_PREVIOUS_CODE_LENGTH {
            h.process_single_code_length(code_len);
        } else {
            let extra_bits = if code_len == BROTLI_REPEAT_PREVIOUS_CODE_LENGTH {
                2
            } else {
                3
            };
            let repeat_delta = br.bits_unmasked() & bit_mask(extra_bits);
            br.drop_bits(extra_bits);
            h.process_repeated_code_length(code_len, repeat_delta, alphabet_size);
        }
    }
    E::Success
}

/// SafeReadSymbolCodeLengths: ReadSymbolCodeLengths a byte of input at a time.
fn safe_read_symbol_code_lengths(
    alphabet_size: u64,
    h: &mut MetablockHeaderArena,
    br: &mut BitReader,
    input: &[u8],
) -> BrotliDecoderErrorCode {
    let mut get_byte = false;
    while h.symbol < alphabet_size && h.space > 0 {
        if get_byte && !br.pull_byte(input) {
            return E::NeedsMoreInput;
        }
        get_byte = false;
        let available_bits = br.available_bits();
        let bits = if available_bits != 0 {
            br.bits_unmasked()
        } else {
            0
        };
        let p =
            h.table[(bits & bit_mask(BROTLI_HUFFMAN_MAX_CODE_LENGTH_CODE_LENGTH as u32)) as usize];
        let p_bits = u32::from(p.bits);
        if p_bits > available_bits {
            get_byte = true;
            continue;
        }
        let code_len = u64::from(p.value); // 0..17.
        if code_len < BROTLI_REPEAT_PREVIOUS_CODE_LENGTH {
            br.drop_bits(p_bits);
            h.process_single_code_length(code_len);
        } else {
            let extra_bits = code_len as u32 - 14;
            let repeat_delta = (bits >> p_bits) & bit_mask(extra_bits);
            if available_bits < p_bits + extra_bits {
                get_byte = true;
                continue;
            }
            br.drop_bits(p_bits + extra_bits);
            h.process_repeated_code_length(code_len, repeat_delta, alphabet_size);
        }
    }
    E::Success
}

/// ReadCodeLengthCodeLengths: the 15 to 18 code length code lengths, each 2 to 4 bits of a static prefix code.
fn read_code_length_code_lengths(
    h: &mut MetablockHeaderArena,
    br: &mut BitReader,
    input: &[u8],
) -> BrotliDecoderErrorCode {
    let mut num_codes = h.repeat;
    let mut space = h.space;
    let mut i = h.sub_loop_counter as usize;
    while i < BROTLI_CODE_LENGTH_CODES {
        let code_len_idx = usize::from(CODE_LENGTH_CODE_ORDER[i]);
        let ix = match br.safe_get_bits(input, 4) {
            Some(ix) => ix as usize,
            None => {
                let available_bits = br.available_bits();
                let ix = if available_bits != 0 {
                    (br.bits_unmasked() & 0xF) as usize
                } else {
                    0
                };
                if u32::from(CODE_LENGTH_PREFIX_LENGTH[ix]) > available_bits {
                    h.sub_loop_counter = i as u64;
                    h.repeat = num_codes;
                    h.space = space;
                    h.substate_huffman = HuffmanState::Complex;
                    return E::NeedsMoreInput;
                }
                ix
            }
        };
        let v = CODE_LENGTH_PREFIX_VALUE[ix];
        br.drop_bits(u32::from(CODE_LENGTH_PREFIX_LENGTH[ix]));
        h.code_length_code_lengths[code_len_idx] = v;
        if v != 0 {
            space = space.wrapping_sub(32 >> v);
            num_codes += 1;
            h.code_length_histo[usize::from(v)] += 1;
            if space.wrapping_sub(1) >= 32 {
                // The space is 0 or wrapped around.
                break;
            }
        }
        i += 1;
    }
    if !(num_codes == 1 || space == 0) {
        return E::FormatClSpace;
    }
    E::Success
}

/// ReadHuffmanCode: a prefix code (RFC 7932 §3.4 Simple Prefix Codes, §3.5 Complex Prefix Codes), built into
/// `table`; `table_size`, when asked for, receives the table's size.
fn read_huffman_code(
    alphabet_size_max: u64,
    alphabet_size_limit: u64,
    table: &mut [HuffmanCode],
    table_size: Option<&mut u32>,
    h: &mut MetablockHeaderArena,
    br: &mut BitReader,
    input: &[u8],
) -> BrotliDecoderErrorCode {
    loop {
        match h.substate_huffman {
            HuffmanState::None => {
                let Some(v) = br.safe_read_bits(input, 2) else {
                    return E::NeedsMoreInput;
                };
                // 1 for a simple code; 0, 2 and 3 for a complex one, skipping that many code length codes.
                h.sub_loop_counter = v;
                if h.sub_loop_counter != 1 {
                    h.space = 32;
                    h.repeat = 0; // num_codes
                    h.code_length_histo[..BROTLI_HUFFMAN_MAX_CODE_LENGTH_CODE_LENGTH + 1].fill(0);
                    h.code_length_code_lengths.fill(0);
                    h.substate_huffman = HuffmanState::Complex;
                    continue;
                }
                h.substate_huffman = HuffmanState::SimpleSize;
            }
            HuffmanState::SimpleSize => {
                // The number of symbols, less one.
                let Some(v) = br.safe_read_bits(input, 2) else {
                    return E::NeedsMoreInput;
                };
                h.symbol = v;
                h.sub_loop_counter = 0;
                h.substate_huffman = HuffmanState::SimpleRead;
            }
            HuffmanState::SimpleRead => {
                let result = read_simple_huffman_symbols(
                    alphabet_size_max,
                    alphabet_size_limit,
                    h,
                    br,
                    input,
                );
                if result != E::Success {
                    return result;
                }
                h.substate_huffman = HuffmanState::SimpleBuild;
            }
            HuffmanState::SimpleBuild => {
                if h.symbol == 3 {
                    let Some(bits) = br.safe_read_bits(input, 1) else {
                        return E::NeedsMoreInput;
                    };
                    h.symbol += bits;
                }
                let size = brotli_build_simple_huffman_table(
                    table,
                    HUFFMAN_TABLE_BITS as usize,
                    &mut h.symbols_lists_array,
                    h.symbol as u32,
                );
                if let Some(table_size) = table_size {
                    *table_size = size;
                }
                h.substate_huffman = HuffmanState::None;
                return E::Success;
            }
            HuffmanState::Complex => {
                let result = read_code_length_code_lengths(h, br, input);
                if result != E::Success {
                    return result;
                }
                brotli_build_code_lengths_huffman_table(
                    &mut h.table,
                    &h.code_length_code_lengths,
                    &h.code_length_histo,
                );
                h.code_length_histo.fill(0);
                for i in 0..=BROTLI_HUFFMAN_MAX_CODE_LENGTH {
                    h.next_symbol[i] = i as i32 - (BROTLI_HUFFMAN_MAX_CODE_LENGTH as i32 + 1);
                    let head = h.next_symbol[i];
                    *h.symbol_list(head) = 0xFFFF;
                }
                h.symbol = 0;
                h.prev_code_len = BROTLI_INITIAL_REPEATED_CODE_LENGTH;
                h.repeat = 0;
                h.repeat_code_len = 0;
                h.space = 32768;
                h.substate_huffman = HuffmanState::LengthSymbols;
            }
            HuffmanState::LengthSymbols => {
                let mut result = read_symbol_code_lengths(alphabet_size_limit, h, br, input);
                if result == E::NeedsMoreInput {
                    result = safe_read_symbol_code_lengths(alphabet_size_limit, h, br, input);
                }
                if result != E::Success {
                    return result;
                }
                if h.space != 0 {
                    return E::FormatHuffmanSpace;
                }
                let size = brotli_build_huffman_table(
                    table,
                    HUFFMAN_TABLE_BITS as usize,
                    &h.symbols_lists_array,
                    &mut h.code_length_histo,
                );
                if let Some(table_size) = table_size {
                    *table_size = size;
                }
                h.substate_huffman = HuffmanState::None;
                return E::Success;
            }
        }
    }
}

/// ReadBlockLength: a block length in 3 to 39 bits (RFC 7932 §6 Encoding of Block-Switch Commands), the input
/// amount checked by the caller.
#[inline]
fn read_block_length(table: &[HuffmanCode], br: &mut BitReader, input: &[u8]) -> u64 {
    let code = read_symbol(table, br, input) as usize;
    let range = BROTLI_PREFIX_CODE_RANGES[code];
    u64::from(range.offset) + br.read_bits(input, u32::from(range.nbits))
}

/// SafeReadBlockLength: a block length, or None when the input ends first; a code read without its extra bits
/// is kept in `block_length_index`, so a caller that does not restore the reader resumes with this function.
fn safe_read_block_length(
    substate: &mut ReadBlockLengthState,
    block_length_index: &mut u64,
    table: &[HuffmanCode],
    br: &mut BitReader,
    input: &[u8],
) -> Option<u64> {
    let index = if *substate == ReadBlockLengthState::None {
        safe_read_symbol(table, br, input)?
    } else {
        *block_length_index
    };
    let range = BROTLI_PREFIX_CODE_RANGES[index as usize];
    let Some(bits) = br.safe_read_bits(input, u32::from(range.nbits)) else {
        *block_length_index = index;
        *substate = ReadBlockLengthState::Suffix;
        return None;
    };
    *substate = ReadBlockLengthState::None;
    Some(u64::from(range.offset) + bits)
}

/// InverseMoveToFrontTransform (RFC 7932 §7.3 Encoding of the Context Map): each value of `v` is replaced by that
/// entry of the list, which then moves to the list's front. `mtf` is the list at offset 4; only the 4-byte groups
/// the last transform could have changed are reset.
fn inverse_move_to_front_transform(
    v: &mut [u8],
    mtf: &mut [u8; 4 + 256],
    mtf_upper_bound: &mut u64,
) {
    for (k, m) in mtf[4..4 + 4 * (*mtf_upper_bound as usize).max(1) + 4]
        .iter_mut()
        .enumerate()
    {
        *m = k as u8;
    }
    let mut upper_bound = 0u64;
    for x in v.iter_mut() {
        let index = usize::from(*x);
        let value = mtf[4 + index];
        upper_bound |= u64::from(*x);
        *x = value;
        mtf.copy_within(4..4 + index, 5);
        mtf[4] = value;
    }
    *mtf_upper_bound = upper_bound >> 2;
}

/// HuffmanTreeGroupDecode: the group's prefix codes, each built after the last in its codes.
fn huffman_tree_group_decode(
    group: &mut HuffmanTreeGroup,
    h: &mut MetablockHeaderArena,
    br: &mut BitReader,
    input: &[u8],
) -> BrotliDecoderErrorCode {
    if h.substate_tree_group != TreeGroupState::Loop {
        h.next = 0;
        h.htree_index = 0;
        h.substate_tree_group = TreeGroupState::Loop;
    }
    while h.htree_index < usize::from(group.num_htrees) {
        let mut table_size = 0;
        let next = h.next;
        let result = read_huffman_code(
            u64::from(group.alphabet_size_max),
            u64::from(group.alphabet_size_limit),
            &mut group.codes[next..],
            Some(&mut table_size),
            h,
            br,
            input,
        );
        if result != E::Success {
            return result;
        }
        group.htrees[h.htree_index] = next;
        h.next += table_size as usize;
        h.htree_index += 1;
    }
    h.substate_tree_group = TreeGroupState::None;
    E::Success
}

/// One tree category: literals, commands (insert-and-copy lengths) or distances.
#[derive(Clone, Copy)]
enum TreeType {
    Literal = 0,
    Command = 1,
    Distance = 2,
}

impl BrotliDecoderState {
    /// BrotliDecoderAttachDictionary with BROTLI_SHARED_DICTIONARY_RAW, the one type Chrome's build accepts: a
    /// prefix that a backward reference past the window can copy from (Compression Dictionary Transport's
    /// "dcb"). Fails once decoding has begun, past SHARED_BROTLI_MAX_COMPOUND_DICTS prefixes, or when the
    /// prefixes' total exceeds the 32-bit addresses the decoder computes them with.
    pub fn attach_dictionary(&mut self, data: Rc<[u8]>) -> bool {
        if self.state != RunningState::Uninited {
            return false;
        }
        let addon = self.compound_dictionary.get_or_insert(CompoundDictionary {
            num_chunks: 0,
            total_size: 0,
            br_index: 0,
            br_offset: 0,
            br_length: 0,
            br_copied: 0,
            chunks: std::array::from_fn(|_| Rc::from([])),
            chunk_offsets: [0; SHARED_BROTLI_MAX_COMPOUND_DICTS + 1],
            block_bits: -1,
            block_map: [0; 256],
        });
        if addon.num_chunks == SHARED_BROTLI_MAX_COMPOUND_DICTS {
            return false;
        }
        let Some(total_size) = i32::try_from(data.len())
            .ok()
            .and_then(|n| addon.total_size.checked_add(n))
        else {
            return false;
        };
        addon.chunks[addon.num_chunks] = data;
        addon.num_chunks += 1;
        addon.total_size = total_size;
        addon.chunk_offsets[addon.num_chunks] = total_size;
        true
    }

    /// The decoder's error code (BrotliDecoderGetErrorCode): the last call's result, or its error.
    pub fn error_code(&self) -> BrotliDecoderErrorCode {
        self.error_code
    }

    /// SaveErrorCode.
    fn save_error_code(&mut self, e: BrotliDecoderErrorCode) -> BrotliDecoderResult {
        self.error_code = e;
        if self.buffer_length != 0 && self.br.next_in == self.br.last_in {
            // The internal buffer is depleted at last.
            self.buffer_length = 0;
        }
        match e {
            E::Success => BrotliDecoderResult::Success,
            E::NeedsMoreInput => BrotliDecoderResult::NeedsMoreInput,
            E::NeedsMoreOutput => BrotliDecoderResult::NeedsMoreOutput,
            _ => {
                debug_assert!(e.is_error(), "{e:?} saved as a call's result");
                BrotliDecoderResult::Error
            }
        }
    }

    /// DecodeWindowBits: WBITS (RFC 7932 §9.1 Format of the Stream Header) in 1 to 7 bits; the accumulator holds at
    /// least 8. Its large-window escape fails, as the parameter that allows it is never set.
    fn decode_window_bits(&mut self) -> BrotliDecoderErrorCode {
        if self.br.take_bits(1) == 0 {
            self.window_bits = 16;
            return E::Success;
        }
        let n = self.br.take_bits(3);
        if n != 0 {
            self.window_bits = 17 + n as u32;
            return E::Success;
        }
        let n = self.br.take_bits(3);
        if n == 1 {
            return E::FormatWindowBits;
        }
        if n != 0 {
            self.window_bits = 8 + n as u32;
            return E::Success;
        }
        self.window_bits = 17;
        E::Success
    }

    /// DecodeMetaBlockLength: ISLAST, ISLASTEMPTY, MNIBBLES and MLEN, or a metadata block's MSKIPBYTES and
    /// MSKIPLEN, and ISUNCOMPRESSED (RFC 7932 §9.2 Format of the Meta-Block Header), in 2 to 31 bits.
    fn decode_meta_block_length(&mut self, input: &[u8]) -> BrotliDecoderErrorCode {
        let br = &mut self.br;
        loop {
            match self.substate_metablock_header {
                MetablockHeaderState::None => {
                    let Some(bits) = br.safe_read_bits(input, 1) else {
                        return E::NeedsMoreInput;
                    };
                    self.is_last_metablock = bits != 0;
                    self.meta_block_remaining_len = 0;
                    self.is_uncompressed = false;
                    self.is_metadata = false;
                    self.substate_metablock_header = if self.is_last_metablock {
                        MetablockHeaderState::Empty
                    } else {
                        MetablockHeaderState::Nibbles
                    };
                }
                MetablockHeaderState::Empty => {
                    let Some(bits) = br.safe_read_bits(input, 1) else {
                        return E::NeedsMoreInput;
                    };
                    if bits != 0 {
                        self.substate_metablock_header = MetablockHeaderState::None;
                        return E::Success;
                    }
                    self.substate_metablock_header = MetablockHeaderState::Nibbles;
                }
                MetablockHeaderState::Nibbles => {
                    let Some(bits) = br.safe_read_bits(input, 2) else {
                        return E::NeedsMoreInput;
                    };
                    self.size_nibbles = bits as u8 + 4;
                    self.loop_counter = 0;
                    if bits == 3 {
                        self.is_metadata = true;
                        self.substate_metablock_header = MetablockHeaderState::Reserved;
                    } else {
                        self.substate_metablock_header = MetablockHeaderState::Size;
                    }
                }
                MetablockHeaderState::Size => {
                    let mut i = self.loop_counter;
                    while i < i32::from(self.size_nibbles) {
                        let Some(bits) = br.safe_read_bits(input, 4) else {
                            self.loop_counter = i;
                            return E::NeedsMoreInput;
                        };
                        if i + 1 == i32::from(self.size_nibbles)
                            && self.size_nibbles > 4
                            && bits == 0
                        {
                            return E::FormatExuberantNibble;
                        }
                        self.meta_block_remaining_len |= (bits << (i * 4)) as i32;
                        i += 1;
                    }
                    self.substate_metablock_header = MetablockHeaderState::Uncompressed;
                }
                MetablockHeaderState::Uncompressed => {
                    if !self.is_last_metablock {
                        let Some(bits) = br.safe_read_bits(input, 1) else {
                            return E::NeedsMoreInput;
                        };
                        self.is_uncompressed = bits != 0;
                    }
                    self.meta_block_remaining_len += 1;
                    self.substate_metablock_header = MetablockHeaderState::None;
                    return E::Success;
                }
                MetablockHeaderState::Reserved => {
                    let Some(bits) = br.safe_read_bits(input, 1) else {
                        return E::NeedsMoreInput;
                    };
                    if bits != 0 {
                        return E::FormatReserved;
                    }
                    self.substate_metablock_header = MetablockHeaderState::Bytes;
                }
                MetablockHeaderState::Bytes => {
                    let Some(bits) = br.safe_read_bits(input, 2) else {
                        return E::NeedsMoreInput;
                    };
                    if bits == 0 {
                        self.substate_metablock_header = MetablockHeaderState::None;
                        return E::Success;
                    }
                    self.size_nibbles = bits as u8;
                    self.substate_metablock_header = MetablockHeaderState::Metadata;
                }
                MetablockHeaderState::Metadata => {
                    let mut i = self.loop_counter;
                    while i < i32::from(self.size_nibbles) {
                        let Some(bits) = br.safe_read_bits(input, 8) else {
                            self.loop_counter = i;
                            return E::NeedsMoreInput;
                        };
                        if i + 1 == i32::from(self.size_nibbles)
                            && self.size_nibbles > 1
                            && bits == 0
                        {
                            return E::FormatExuberantMetaNibble;
                        }
                        self.meta_block_remaining_len |= (bits << (i * 8)) as i32;
                        i += 1;
                    }
                    self.meta_block_remaining_len += 1;
                    self.substate_metablock_header = MetablockHeaderState::None;
                    return E::Success;
                }
            }
        }
    }

    /// DecodeContextMap: a context map of `context_map_size` entries (RFC 7932 §7.3 Encoding of the Context
    /// Map): the number of trees, the run-length prefix, the map's prefix code, the entries with their zero runs,
    /// then the optional inverse move-to-front transform.
    fn decode_context_map(
        &mut self,
        context_map_size: u64,
        num_htrees: &mut u64,
        context_map: &mut Vec<u8>,
        input: &[u8],
    ) -> BrotliDecoderErrorCode {
        loop {
            match self.header.substate_context_map {
                ContextMapState::None => {
                    let result = decode_var_len_uint8(
                        &mut self.substate_decode_uint8,
                        &mut self.br,
                        input,
                        num_htrees,
                    );
                    if result != E::Success {
                        return result;
                    }
                    *num_htrees += 1;
                    self.header.context_index = 0;
                    *context_map = vec![0; context_map_size as usize];
                    if *num_htrees <= 1 {
                        return E::Success;
                    }
                    self.header.substate_context_map = ContextMapState::ReadPrefix;
                }
                ContextMapState::ReadPrefix => {
                    // ReadHuffmanCode then reads at least 4 bits, so 4 may be peeked past RLEMAX's flag.
                    let Some(bits) = self.br.safe_get_bits(input, 5) else {
                        return E::NeedsMoreInput;
                    };
                    if bits & 1 != 0 {
                        // Zeros are run-length coded.
                        self.header.max_run_length_prefix = (bits >> 1) + 1;
                        self.br.drop_bits(5);
                    } else {
                        self.header.max_run_length_prefix = 0;
                        self.br.drop_bits(1);
                    }
                    self.header.substate_context_map = ContextMapState::Huffman;
                }
                ContextMapState::Huffman => {
                    let alphabet_size = *num_htrees + self.header.max_run_length_prefix;
                    let result = read_huffman_code(
                        alphabet_size,
                        alphabet_size,
                        &mut self.context_map_table,
                        None,
                        &mut self.header,
                        &mut self.br,
                        input,
                    );
                    if result != E::Success {
                        return result;
                    }
                    self.header.code = 0xFFFF;
                    self.header.substate_context_map = ContextMapState::Decode;
                }
                ContextMapState::Decode => {
                    let h = &mut self.header;
                    let mut context_index = h.context_index;
                    let max_run_length_prefix = h.max_run_length_prefix;
                    let mut code = h.code;
                    let mut skip_preamble = code != 0xFFFF;
                    while context_index < context_map_size || skip_preamble {
                        if !skip_preamble {
                            let Some(c) =
                                safe_read_symbol(&self.context_map_table, &mut self.br, input)
                            else {
                                h.code = 0xFFFF;
                                h.context_index = context_index;
                                return E::NeedsMoreInput;
                            };
                            code = c;
                            if code == 0 {
                                context_map[context_index as usize] = 0;
                                context_index += 1;
                                continue;
                            }
                            if code > max_run_length_prefix {
                                context_map[context_index as usize] =
                                    (code - max_run_length_prefix) as u8;
                                context_index += 1;
                                continue;
                            }
                        } else {
                            skip_preamble = false;
                        }
                        // A run of zeros.
                        let Some(reps) = self.br.safe_read_bits(input, code as u32) else {
                            h.code = code;
                            h.context_index = context_index;
                            return E::NeedsMoreInput;
                        };
                        let reps = reps + (1u64 << code);
                        if context_index + reps > context_map_size {
                            return E::FormatContextMapRepeat;
                        }
                        context_map[context_index as usize..(context_index + reps) as usize]
                            .fill(0);
                        context_index += reps;
                    }
                    h.substate_context_map = ContextMapState::Transform;
                }
                ContextMapState::Transform => {
                    let Some(bits) = self.br.safe_read_bits(input, 1) else {
                        return E::NeedsMoreInput;
                    };
                    if bits != 0 {
                        inverse_move_to_front_transform(
                            context_map,
                            &mut self.mtf,
                            &mut self.mtf_upper_bound,
                        );
                    }
                    self.header.substate_context_map = ContextMapState::None;
                    return E::Success;
                }
            }
        }
    }

    /// DecodeBlockTypeAndLength: a block-switch command (RFC 7932 §6 Encoding of Block-Switch Commands) of
    /// `tree_type`, in 3 to 54 bits: the block type code, mapped through the category's last two types, and the new
    /// block's length.
    fn decode_block_type_and_length<const SAFE: bool>(
        &mut self,
        input: &[u8],
        tree_type: TreeType,
    ) -> BrotliDecoderErrorCode {
        let t = tree_type as usize;
        let max_block_type = self.num_block_types[t];
        let type_tree = &self.block_type_trees[t * BROTLI_HUFFMAN_MAX_SIZE_258..];
        let len_tree = &self.block_type_trees[BLOCK_LEN_TREES + t * BROTLI_HUFFMAN_MAX_SIZE_26..];
        if max_block_type <= 1 {
            return E::FormatBlockSwitch;
        }
        let mut block_type;
        if !SAFE {
            block_type = read_symbol(type_tree, &mut self.br, input);
            self.block_length[t] = read_block_length(len_tree, &mut self.br, input);
        } else {
            let memento = self.br.save_state();
            let Some(b) = safe_read_symbol(type_tree, &mut self.br, input) else {
                return E::NeedsMoreInput;
            };
            block_type = b;
            let Some(length) = safe_read_block_length(
                &mut self.substate_read_block_length,
                &mut self.block_length_index,
                len_tree,
                &mut self.br,
                input,
            ) else {
                self.substate_read_block_length = ReadBlockLengthState::None;
                self.br.restore_state(&memento);
                return E::NeedsMoreInput;
            };
            self.block_length[t] = length;
        }
        let ringbuffer = &mut self.block_type_rb[t * 2..t * 2 + 2];
        if block_type == 1 {
            block_type = ringbuffer[1] + 1;
        } else if block_type == 0 {
            block_type = ringbuffer[0];
        } else {
            block_type -= 2;
        }
        if block_type >= max_block_type {
            block_type -= max_block_type;
        }
        ringbuffer[0] = ringbuffer[1];
        ringbuffer[1] = block_type;
        E::Success
    }

    /// DetectTrivialLiteralBlockTypes: marks the literal block types whose 64 contexts map to one tree.
    fn detect_trivial_literal_block_types(&mut self) {
        self.trivial_literal_contexts = [0; 8];
        for i in 0..self.num_block_types[0] as usize {
            let offset = i << BROTLI_LITERAL_CONTEXT_BITS;
            let map = &self.context_map[offset..offset + (1 << BROTLI_LITERAL_CONTEXT_BITS)];
            if map.iter().all(|&c| c == map[0]) {
                self.trivial_literal_contexts[i >> 5] |= 1 << (i & 31);
            }
        }
    }

    /// PrepareLiteralDecoding: the current literal block type's context map, trivial tree and context mode.
    fn prepare_literal_decoding(&mut self) {
        let block_type = self.block_type_rb[1];
        let context_offset = (block_type << BROTLI_LITERAL_CONTEXT_BITS) as usize;
        self.context_map_slice = context_offset;
        let trivial = self.trivial_literal_contexts[(block_type >> 5) as usize];
        self.trivial_literal_context = (trivial >> (block_type & 31)) & 1 != 0;
        self.literal_htree =
            self.literal_hgroup.htrees[usize::from(self.context_map[context_offset])];
        let context_mode = self.context_modes[block_type as usize] & 3;
        self.context_lookup = brotli_context_lut(context_mode);
    }

    /// DecodeLiteralBlockSwitchInternal.
    fn decode_literal_block_switch<const SAFE: bool>(
        &mut self,
        input: &[u8],
    ) -> BrotliDecoderErrorCode {
        let result = self.decode_block_type_and_length::<SAFE>(input, TreeType::Literal);
        if result != E::Success {
            return result;
        }
        self.prepare_literal_decoding();
        E::Success
    }

    /// DecodeCommandBlockSwitchInternal.
    fn decode_command_block_switch<const SAFE: bool>(
        &mut self,
        input: &[u8],
    ) -> BrotliDecoderErrorCode {
        let result = self.decode_block_type_and_length::<SAFE>(input, TreeType::Command);
        if result != E::Success {
            return result;
        }
        self.htree_command = self.insert_copy_hgroup.htrees[self.block_type_rb[3] as usize];
        E::Success
    }

    /// DecodeDistanceBlockSwitchInternal.
    fn decode_distance_block_switch<const SAFE: bool>(
        &mut self,
        input: &[u8],
    ) -> BrotliDecoderErrorCode {
        let result = self.decode_block_type_and_length::<SAFE>(input, TreeType::Distance);
        if result != E::Success {
            return result;
        }
        self.dist_context_map_slice =
            (self.block_type_rb[5] << BROTLI_DISTANCE_CONTEXT_BITS) as usize;
        self.dist_htree_index =
            self.dist_context_map[self.dist_context_map_slice + self.distance_context as usize];
        E::Success
    }

    /// UnwrittenBytes: the decoded bytes not yet written out; with `wrap`, counting none past the ring buffer's
    /// end.
    fn unwritten_bytes(&self, wrap: bool) -> usize {
        let pos = if wrap && self.pos > self.ringbuffer_size {
            self.ringbuffer_size
        } else {
            self.pos
        } as usize;
        let partial_pos_rb = self.rb_roundtrips * self.ringbuffer_size as usize + pos;
        partial_pos_rb - self.partial_pos_out
    }

    /// WriteRingBuffer: writes what output room allows of the unwritten bytes to `out` at `out_pos`. Needs more
    /// output only when bytes remain and the ring buffer has reached the window, or `force`; once all are written
    /// at a full window, the position wraps.
    fn write_ring_buffer(
        &mut self,
        out: &mut [u8],
        out_pos: &mut usize,
        force: bool,
    ) -> BrotliDecoderErrorCode {
        let start = self.partial_pos_out & self.ringbuffer_mask as usize;
        let to_write = self.unwritten_bytes(true);
        let num_written = (out.len() - *out_pos).min(to_write);
        if self.meta_block_remaining_len < 0 {
            return E::FormatBlockLength1;
        }
        out[*out_pos..*out_pos + num_written]
            .copy_from_slice(&self.ringbuffer[start..start + num_written]);
        *out_pos += num_written;
        self.partial_pos_out += num_written;
        let full_window = self.ringbuffer_size == 1 << self.window_bits;
        if num_written < to_write {
            return if full_window || force {
                E::NeedsMoreOutput
            } else {
                E::Success
            };
        }
        // Wrap the ring buffer only once it has reached its maximal size.
        if full_window && self.pos >= self.ringbuffer_size {
            self.pos -= self.ringbuffer_size;
            self.rb_roundtrips += 1;
            self.should_wrap_ringbuffer = self.pos != 0;
        }
        E::Success
    }

    /// WrapRingBuffer: moves the bytes written past the ring buffer's end to its start.
    fn wrap_ring_buffer(&mut self) {
        if self.should_wrap_ringbuffer {
            let size = self.ringbuffer_size as usize;
            self.ringbuffer
                .copy_within(size..size + self.pos as usize, 0);
            self.should_wrap_ringbuffer = false;
        }
    }

    /// BrotliEnsureRingBuffer: grows the ring buffer to new_ringbuffer_size, keeping its bytes. A new buffer's
    /// last two bytes are zero, so the first literals' context reads them as it reads any earlier bytes.
    fn ensure_ring_buffer(&mut self) {
        if self.ringbuffer_size == self.new_ringbuffer_size {
            return;
        }
        let new_size = self.new_ringbuffer_size as usize;
        let mut ringbuffer = vec![0u8; new_size + RING_BUFFER_WRITE_AHEAD_SLACK];
        if !self.ringbuffer.is_empty() {
            let pos = self.pos as usize;
            ringbuffer[..pos].copy_from_slice(&self.ringbuffer[..pos]);
        }
        self.ringbuffer = ringbuffer;
        self.ringbuffer_size = self.new_ringbuffer_size;
        self.ringbuffer_mask = self.new_ringbuffer_size - 1;
    }

    /// SkipMetadataBlock: skips the metadata block's bytes, as no metadata callback is set.
    fn skip_metadata_block(&mut self, input: &[u8]) -> BrotliDecoderErrorCode {
        if self.meta_block_remaining_len == 0 {
            return E::Success;
        }
        debug_assert!(
            self.br.available_bits() & 7 == 0,
            "a metadata block starts at a byte boundary"
        );
        // Drain the accumulator.
        if self.br.available_bits() >= 8 {
            let mut buffer = [0u8; 8];
            let nbytes =
                ((self.br.available_bits() >> 3) as i32).min(self.meta_block_remaining_len);
            self.br.copy_bytes(&mut buffer[..nbytes as usize], input);
            self.meta_block_remaining_len -= nbytes;
            if self.meta_block_remaining_len == 0 {
                return E::Success;
            }
        }
        // Skip the input directly.
        let nbytes = (self.br.remaining_bytes() as i32).min(self.meta_block_remaining_len);
        if nbytes > 0 {
            self.br.drop_bytes(nbytes as usize);
            self.meta_block_remaining_len -= nbytes;
            if self.meta_block_remaining_len == 0 {
                return E::Success;
            }
        }
        debug_assert_eq!(
            self.br.remaining_bytes(),
            0,
            "a metadata block left input unskipped"
        );
        E::NeedsMoreInput
    }

    /// CopyUncompressedBlockToOutput: copies an uncompressed meta-block (ISUNCOMPRESSED, RFC 7932 §9.2 Format of
    /// the Meta-Block Header) through the ring buffer, writing it out whenever the window fills.
    fn copy_uncompressed_block_to_output(
        &mut self,
        input: &[u8],
        out: &mut [u8],
        out_pos: &mut usize,
    ) -> BrotliDecoderErrorCode {
        self.ensure_ring_buffer();
        loop {
            match self.substate_uncompressed {
                UncompressedState::None => {
                    let mut nbytes =
                        (self.br.remaining_bytes() as i32).min(self.meta_block_remaining_len);
                    if self.pos + nbytes > self.ringbuffer_size {
                        nbytes = self.ringbuffer_size - self.pos;
                    }
                    let pos = self.pos as usize;
                    self.br
                        .copy_bytes(&mut self.ringbuffer[pos..pos + nbytes as usize], input);
                    self.pos += nbytes;
                    self.meta_block_remaining_len -= nbytes;
                    if self.pos < 1 << self.window_bits {
                        if self.meta_block_remaining_len == 0 {
                            return E::Success;
                        }
                        return E::NeedsMoreInput;
                    }
                    self.substate_uncompressed = UncompressedState::Write;
                }
                UncompressedState::Write => {
                    let result = self.write_ring_buffer(out, out_pos, false);
                    if result != E::Success {
                        return result;
                    }
                    if self.ringbuffer_size == 1 << self.window_bits {
                        self.max_distance = self.max_backward_distance;
                    }
                    self.substate_uncompressed = UncompressedState::None;
                }
            }
        }
    }

    /// EnsureCompoundDictionaryInitialized: maps each of 256 equal blocks of the prefixes' address space to the
    /// first prefix it may start in.
    fn ensure_compound_dictionary_initialized(addon: &mut CompoundDictionary) {
        if addon.block_bits != -1 {
            return;
        }
        let mut block_bits = 8;
        while ((addon.total_size - 1) >> block_bits) != 0 {
            block_bits += 1;
        }
        block_bits -= 8;
        addon.block_bits = block_bits;
        let mut cursor = 0i64;
        let mut index = 0;
        while cursor < i64::from(addon.total_size) {
            while i64::from(addon.chunk_offsets[index + 1]) < cursor {
                index += 1;
            }
            addon.block_map[(cursor >> block_bits) as usize] = index as u8;
            cursor += 1 << block_bits;
        }
    }

    /// InitializeCompoundDictionaryCopy: starts a copy of `length` bytes at `address` in the prefixes; false
    /// when it runs past their end.
    fn initialize_compound_dictionary_copy(&mut self, address: i32, length: i32) -> bool {
        let addon = self
            .compound_dictionary
            .as_mut()
            .expect("a copy from the prefixes of a decoder that has them");
        Self::ensure_compound_dictionary_initialized(addon);
        let mut index = usize::from(addon.block_map[(address >> addon.block_bits) as usize]);
        while address >= addon.chunk_offsets[index + 1] {
            index += 1;
        }
        if i64::from(addon.total_size) < i64::from(address) + i64::from(length) {
            return false;
        }
        // Update the recent distances cache.
        self.dist_rb[(self.dist_rb_idx & 3) as usize] = self.distance_code;
        self.dist_rb_idx = self.dist_rb_idx.wrapping_add(1);
        self.meta_block_remaining_len -= length;
        addon.br_index = index;
        addon.br_offset = address - addon.chunk_offsets[index];
        addon.br_length = length;
        addon.br_copied = 0;
        true
    }

    /// GetCompoundDictionarySize.
    fn compound_dictionary_size(&self) -> i32 {
        self.compound_dictionary
            .as_ref()
            .map_or(0, |addon| addon.total_size)
    }

    /// CopyFromCompoundDictionary: continues the copy from the prefixes into the ring buffer at `pos`, up to its
    /// end; returns the number of bytes copied.
    fn copy_from_compound_dictionary(&mut self, mut pos: i32) -> i32 {
        let addon = self
            .compound_dictionary
            .as_mut()
            .expect("a copy from the prefixes of a decoder that has them");
        let orig_pos = pos;
        while addon.br_length != addon.br_copied {
            let space = self.ringbuffer_size - pos;
            let rem_chunk_length = (addon.chunk_offsets[addon.br_index + 1]
                - addon.chunk_offsets[addon.br_index])
                - addon.br_offset;
            let length = (addon.br_length - addon.br_copied)
                .min(rem_chunk_length)
                .min(space);
            let (src, dst) = (addon.br_offset as usize, pos as usize);
            self.ringbuffer[dst..dst + length as usize]
                .copy_from_slice(&addon.chunks[addon.br_index][src..src + length as usize]);
            pos += length;
            addon.br_offset += length;
            addon.br_copied += length;
            if length == rem_chunk_length {
                addon.br_index += 1;
                addon.br_offset = 0;
            }
            if pos == self.ringbuffer_size {
                break;
            }
        }
        pos - orig_pos
    }

    /// BrotliCalculateRingBufferSize: the smallest ring buffer, from 1024 bytes up to the window, that holds all
    /// output to the end of this meta-block, so a short stream does not allocate its whole window. The
    /// meta-block's length is decoded.
    fn calculate_ring_buffer_size(&mut self) {
        let window_size = 1 << self.window_bits;
        let mut new_ringbuffer_size = window_size;
        // At least 2 bytes are needed to get the last two bytes for context from there.
        let mut min_size = if self.ringbuffer_size != 0 {
            self.ringbuffer_size
        } else {
            1024
        };
        if self.ringbuffer_size == window_size {
            return;
        }
        // Metadata blocks do not touch the ring buffer.
        if self.is_metadata {
            return;
        }
        let output_size = if self.ringbuffer.is_empty() {
            0
        } else {
            self.pos
        } + self.meta_block_remaining_len;
        min_size = min_size.max(output_size);
        // A server that sends a short stream gets a ring buffer no larger than it needs; a later meta-block may
        // reallocate it, at worst holding 1.5 times its size for a moment.
        while (new_ringbuffer_size >> 1) >= min_size {
            new_ringbuffer_size >>= 1;
        }
        self.new_ringbuffer_size = new_ringbuffer_size;
    }

    /// ReadContextModes: the literal block types' 2-bit context modes (CMODE, RFC 7932 §9.2 Format of the
    /// Meta-Block Header).
    fn read_context_modes(&mut self, input: &[u8]) -> BrotliDecoderErrorCode {
        let mut i = self.loop_counter;
        while i < self.num_block_types[0] as i32 {
            let Some(bits) = self.br.safe_read_bits(input, 2) else {
                self.loop_counter = i;
                return E::NeedsMoreInput;
            };
            self.context_modes[i as usize] = bits as u8;
            i += 1;
        }
        E::Success
    }

    /// TakeDistanceFromRingBuffer: the distance of short code distance_code (0..15, RFC 7932 §4 Encoding of
    /// Distances) from the last four distances. Code 0 rolls the distance ring back, as its distance is not pushed
    /// again.
    fn take_distance_from_ring_buffer(&mut self) {
        let offset = self.distance_code - 3;
        if self.distance_code <= 3 {
            // Compensate the double distance-ring-buffer roll of dictionary items.
            self.distance_context = 1 >> self.distance_code;
            self.distance_code = self.dist_rb[(self.dist_rb_idx.wrapping_sub(offset) & 3) as usize];
            self.dist_rb_idx = self.dist_rb_idx.wrapping_sub(self.distance_context);
        } else {
            let mut index_delta = 3;
            let mut base = self.distance_code - 10;
            if self.distance_code < 10 {
                base = self.distance_code - 4;
            } else {
                index_delta = 2;
            }
            // Unpack one of six 4-bit values.
            let delta = ((0x605142 >> (4 * base)) & 0xF) - 3;
            self.distance_code =
                self.dist_rb[(self.dist_rb_idx.wrapping_add(index_delta) & 3) as usize] + delta;
            if self.distance_code <= 0 {
                // A huge distance fails soon after, which is cheaper than failing here.
                self.distance_code = 0x7FFFFFFF;
            }
        }
    }

    /// CalculateDistanceLut: each distance code's extra bits and offset under the meta-block's NPOSTFIX and
    /// NDIRECT (RFC 7932 §4 Encoding of Distances): distance = offset + (extra << NPOSTFIX).
    fn calculate_distance_lut(&mut self) {
        let b = &mut self.body;
        let npostfix = self.distance_postfix_bits;
        let ndirect = self.num_direct_distance_codes;
        let alphabet_size_limit = u64::from(self.distance_hgroup.alphabet_size_limit);
        let postfix = 1u64 << npostfix;
        let mut bits = 1u64;
        let mut half = 0u64;
        // Skip the short codes.
        let mut i = BROTLI_NUM_DISTANCE_SHORT_CODES as usize;
        // Fill the direct codes.
        for j in 0..ndirect {
            b.dist_extra_bits[i] = 0;
            b.dist_offset[i] = j + 1;
            i += 1;
        }
        // Fill the regular distance codes, always a complete group.
        while (i as u64) < alphabet_size_limit {
            let base = ndirect + ((((2 + half) << bits) - 4) << npostfix) + 1;
            for j in 0..postfix {
                b.dist_extra_bits[i] = bits as u8;
                b.dist_offset[i] = base + j;
                i += 1;
            }
            bits += half;
            half ^= 1;
        }
    }

    /// ReadDistanceInternal: the command's distance code and extra bits; the distance_code is negative, so the
    /// command does not imply the last distance. False, the reader restored, when the input ends first.
    fn read_distance<const SAFE: bool>(&mut self, input: &[u8]) -> bool {
        let tree = &self.distance_hgroup.codes
            [self.distance_hgroup.htrees[usize::from(self.dist_htree_index)]..];
        let mut memento = None;
        let code = if !SAFE {
            read_symbol(tree, &mut self.br, input)
        } else {
            memento = Some(self.br.save_state());
            let Some(code) = safe_read_symbol(tree, &mut self.br, input) else {
                return false;
            };
            code
        };
        self.block_length[2] -= 1;
        // Convert the distance code to the distance, possibly from the past distances.
        self.distance_context = 0;
        if code & !0xF == 0 {
            self.distance_code = code as i32;
            self.take_distance_from_ring_buffer();
            return true;
        }
        let extra_bits = u32::from(self.body.dist_extra_bits[code as usize]);
        let bits = if !SAFE {
            self.br.read_bits(input, extra_bits)
        } else {
            let Some(bits) = safe_read_bits_or_zero(&mut self.br, input, extra_bits) else {
                self.block_length[2] += 1;
                self.br
                    .restore_state(&memento.expect("saved before a safe read"));
                return false;
            };
            bits
        };
        self.distance_code =
            (self.body.dist_offset[code as usize] + (bits << self.distance_postfix_bits)) as i32;
        true
    }

    /// ReadCommandInternal: an insert-and-copy length code and its extra bits; returns the insert length through
    /// `insert_length`. False, the reader restored, when the input ends first.
    fn read_command<const SAFE: bool>(&mut self, input: &[u8], insert_length: &mut i32) -> bool {
        let tree = &self.insert_copy_hgroup.codes[self.htree_command..];
        let mut memento = None;
        let cmd_code = if !SAFE {
            read_symbol(tree, &mut self.br, input)
        } else {
            memento = Some(self.br.save_state());
            let Some(code) = safe_read_symbol(tree, &mut self.br, input) else {
                return false;
            };
            code
        };
        let v = CMD_LUT[cmd_code as usize];
        self.distance_code = i32::from(v.distance_code);
        self.distance_context = i32::from(v.context);
        self.dist_htree_index =
            self.dist_context_map[self.dist_context_map_slice + self.distance_context as usize];
        *insert_length = i32::from(v.insert_len_offset);
        let (insert_len_extra, copy_length) = if !SAFE {
            let insert_len_extra = if v.insert_len_extra_bits != 0 {
                self.br.read_bits(input, u32::from(v.insert_len_extra_bits))
            } else {
                0
            };
            (
                insert_len_extra,
                self.br.read_bits(input, u32::from(v.copy_len_extra_bits)),
            )
        } else {
            let memento = memento.expect("saved before a safe read");
            let Some(i) =
                safe_read_bits_or_zero(&mut self.br, input, u32::from(v.insert_len_extra_bits))
            else {
                self.br.restore_state(&memento);
                return false;
            };
            let Some(c) =
                safe_read_bits_or_zero(&mut self.br, input, u32::from(v.copy_len_extra_bits))
            else {
                self.br.restore_state(&memento);
                return false;
            };
            (i, c)
        };
        self.copy_length = copy_length as i32 + i32::from(v.copy_len_offset);
        self.block_length[1] -= 1;
        *insert_length += insert_len_extra as i32;
        true
    }

    /// ProcessCommandsInternal: the command loop (the inner do loop of RFC 7932 §10 Decoding Algorithm), from the
    /// state it stopped in, until the meta-block ends, the ring buffer fills, an error, or, with unchecked reads
    /// (!SAFE), the input amount runs low. Each command inserts its literals, then copies from the window, the
    /// prefixes or the static dictionary.
    fn process_commands<const SAFE: bool>(&mut self, input: &[u8]) -> BrotliDecoderErrorCode {
        #[derive(Clone, Copy)]
        enum Label {
            CommandBegin,
            CommandInner,
            CommandPostDecodeLiterals,
            CommandPostWrapCopy,
            NextLiteralBlock,
        }
        let mut pos = self.pos;
        let mut i = self.loop_counter;
        let mut result = E::Success;
        let compound_dictionary_size = self.compound_dictionary_size();

        let check_input_amount = |br: &BitReader| SAFE || br.check_input_amount();

        let mut label = match self.state {
            RunningState::CommandBegin => Label::CommandBegin,
            RunningState::CommandInner => Label::CommandInner,
            RunningState::CommandPostDecodeLiterals => Label::CommandPostDecodeLiterals,
            RunningState::CommandPostWrapCopy => Label::CommandPostWrapCopy,
            state => unreachable!("the command loop entered in {state:?}"),
        };
        'save_state_and_return: {
            if !check_input_amount(&self.br) {
                result = E::NeedsMoreInput;
                break 'save_state_and_return;
            }
            if !SAFE {
                self.br.warmup(input);
            }
            loop {
                match label {
                    Label::CommandBegin => {
                        if SAFE {
                            self.state = RunningState::CommandBegin;
                        }
                        if !check_input_amount(&self.br) {
                            self.state = RunningState::CommandBegin;
                            result = E::NeedsMoreInput;
                            break 'save_state_and_return;
                        }
                        if self.block_length[1] == 0 {
                            let status = self.decode_command_block_switch::<SAFE>(input);
                            if status != E::Success {
                                result = status;
                                break 'save_state_and_return;
                            }
                            continue;
                        }
                        // Read the insert and copy lengths of the command.
                        if !self.read_command::<SAFE>(input, &mut i) {
                            result = E::NeedsMoreInput;
                            break 'save_state_and_return;
                        }
                        if i == 0 {
                            label = Label::CommandPostDecodeLiterals;
                            continue;
                        }
                        self.meta_block_remaining_len -= i;
                        label = Label::CommandInner;
                    }
                    Label::CommandInner => {
                        if SAFE {
                            self.state = RunningState::CommandInner;
                        }
                        // Read the literals of the command.
                        if self.trivial_literal_context {
                            let table = &self.literal_hgroup.codes[self.literal_htree..];
                            if !SAFE {
                                let mut p = preload_symbol(table, &mut self.br, input);
                                // The hottest loop: the steps in which no check of the ring buffer, block or
                                // input amount can fail run unchecked, then the rest one by one.
                                let mut num_steps = i - 1;
                                if num_steps > 0 && num_steps as u64 > self.block_length[0] {
                                    num_steps = self.block_length[0] as i32;
                                }
                                if self.ringbuffer_size >= pos
                                    && (self.ringbuffer_size - pos) <= num_steps
                                {
                                    num_steps = self.ringbuffer_size - pos - 1;
                                }
                                if num_steps < 0 {
                                    num_steps = 0;
                                }
                                let num_steps = copy_preloaded_symbols_to_u8(
                                    table,
                                    &mut self.br,
                                    input,
                                    &mut p,
                                    &mut self.ringbuffer,
                                    pos as usize,
                                    num_steps,
                                );
                                pos += num_steps;
                                self.block_length[0] -= num_steps as u64;
                                i -= num_steps;
                                loop {
                                    if !check_input_amount(&self.br) {
                                        self.state = RunningState::CommandInner;
                                        result = E::NeedsMoreInput;
                                        break 'save_state_and_return;
                                    }
                                    if self.block_length[0] == 0 {
                                        break;
                                    }
                                    copy_preloaded_symbols_to_u8(
                                        table,
                                        &mut self.br,
                                        input,
                                        &mut p,
                                        &mut self.ringbuffer,
                                        pos as usize,
                                        1,
                                    );
                                    self.block_length[0] -= 1;
                                    pos += 1;
                                    if pos == self.ringbuffer_size {
                                        self.state = RunningState::CommandInnerWrite;
                                        i -= 1;
                                        break 'save_state_and_return;
                                    }
                                    i -= 1;
                                    if i == 0 {
                                        break;
                                    }
                                }
                            } else {
                                loop {
                                    if self.block_length[0] == 0 {
                                        break;
                                    }
                                    let Some(literal) =
                                        safe_read_symbol(table, &mut self.br, input)
                                    else {
                                        result = E::NeedsMoreInput;
                                        break 'save_state_and_return;
                                    };
                                    self.ringbuffer[pos as usize] = literal as u8;
                                    self.block_length[0] -= 1;
                                    pos += 1;
                                    if pos == self.ringbuffer_size {
                                        self.state = RunningState::CommandInnerWrite;
                                        i -= 1;
                                        break 'save_state_and_return;
                                    }
                                    i -= 1;
                                    if i == 0 {
                                        break;
                                    }
                                }
                            }
                        } else {
                            let mask = self.ringbuffer_mask;
                            let mut p1 = self.ringbuffer[((pos - 1) & mask) as usize];
                            let mut p2 = self.ringbuffer[((pos - 2) & mask) as usize];
                            loop {
                                if !check_input_amount(&self.br) {
                                    self.state = RunningState::CommandInner;
                                    result = E::NeedsMoreInput;
                                    break 'save_state_and_return;
                                }
                                if self.block_length[0] == 0 {
                                    break;
                                }
                                let context = brotli_context(p1, p2, self.context_lookup);
                                let tree = self.literal_hgroup.htrees[usize::from(
                                    self.context_map[self.context_map_slice + usize::from(context)],
                                )];
                                let hc = &self.literal_hgroup.codes[tree..];
                                p2 = p1;
                                if !SAFE {
                                    p1 = read_symbol(hc, &mut self.br, input) as u8;
                                } else {
                                    let Some(literal) = safe_read_symbol(hc, &mut self.br, input)
                                    else {
                                        result = E::NeedsMoreInput;
                                        break 'save_state_and_return;
                                    };
                                    p1 = literal as u8;
                                }
                                self.ringbuffer[pos as usize] = p1;
                                self.block_length[0] -= 1;
                                pos += 1;
                                if pos == self.ringbuffer_size {
                                    self.state = RunningState::CommandInnerWrite;
                                    i -= 1;
                                    break 'save_state_and_return;
                                }
                                i -= 1;
                                if i == 0 {
                                    break;
                                }
                            }
                        }
                        if self.block_length[0] == 0 && i != 0 {
                            label = Label::NextLiteralBlock;
                            continue;
                        }
                        if self.meta_block_remaining_len <= 0 {
                            self.state = RunningState::MetablockDone;
                            break 'save_state_and_return;
                        }
                        label = Label::CommandPostDecodeLiterals;
                    }
                    Label::NextLiteralBlock => {
                        let status = self.decode_literal_block_switch::<SAFE>(input);
                        if status != E::Success {
                            result = status;
                            break 'save_state_and_return;
                        }
                        label = Label::CommandInner;
                    }
                    Label::CommandPostDecodeLiterals => {
                        if SAFE {
                            self.state = RunningState::CommandPostDecodeLiterals;
                        }
                        if self.distance_code >= 0 {
                            // The command implies the last distance.
                            self.distance_context = if self.distance_code != 0 { 0 } else { 1 };
                            self.dist_rb_idx = self.dist_rb_idx.wrapping_sub(1);
                            self.distance_code = self.dist_rb[(self.dist_rb_idx & 3) as usize];
                        } else {
                            // Read the distance code of the command.
                            if self.block_length[2] == 0 {
                                let status = self.decode_distance_block_switch::<SAFE>(input);
                                if status != E::Success {
                                    result = status;
                                    break 'save_state_and_return;
                                }
                            }
                            if !self.read_distance::<SAFE>(input) {
                                result = E::NeedsMoreInput;
                                break 'save_state_and_return;
                            }
                        }
                        if self.max_distance != self.max_backward_distance {
                            self.max_distance = pos.min(self.max_backward_distance);
                        }
                        i = self.copy_length;
                        // A distance past the window references the prefixes, then the static dictionary.
                        if self.distance_code > self.max_distance {
                            // Past BROTLI_MAX_ALLOWED_DISTANCE no sum with a short code's delta overflows.
                            if self.distance_code > BROTLI_MAX_ALLOWED_DISTANCE {
                                return E::FormatDistance;
                            }
                            if self.distance_code - self.max_distance - 1 < compound_dictionary_size
                            {
                                let address = compound_dictionary_size
                                    - (self.distance_code - self.max_distance);
                                if !self.initialize_compound_dictionary_copy(address, i) {
                                    return E::CompoundDictionary;
                                }
                                pos += self.copy_from_compound_dictionary(pos);
                                if pos >= self.ringbuffer_size {
                                    self.state = RunningState::CommandPostWrite1;
                                    break 'save_state_and_return;
                                }
                            } else if (SHARED_BROTLI_MIN_DICTIONARY_WORD_LENGTH
                                ..=SHARED_BROTLI_MAX_DICTIONARY_WORD_LENGTH)
                                .contains(&i)
                            {
                                let status =
                                    self.copy_dictionary_word(pos, i, compound_dictionary_size);
                                let len = match status {
                                    Ok(len) => len,
                                    Err(e) => return e,
                                };
                                pos += len;
                                self.meta_block_remaining_len -= len;
                                if pos >= self.ringbuffer_size {
                                    self.state = RunningState::CommandPostWrite1;
                                    break 'save_state_and_return;
                                }
                            } else {
                                return E::FormatDictionary;
                            }
                        } else {
                            let mask = self.ringbuffer_mask;
                            let src_start = (pos - self.distance_code) & mask;
                            let dst_end = pos + i;
                            let src_end = src_start + i;
                            // Update the recent distances cache.
                            self.dist_rb[(self.dist_rb_idx & 3) as usize] = self.distance_code;
                            self.dist_rb_idx = self.dist_rb_idx.wrapping_add(1);
                            self.meta_block_remaining_len -= i;
                            // The ring buffer has 32 and more bytes of slack, and the 16 short codes make 16 bytes
                            // irrelevant, so 16 bytes are copied as a first guess.
                            let (dst, src) = (pos as usize, src_start as usize);
                            self.ringbuffer.copy_within(src..src + 16, dst);
                            if src_end > pos && dst_end > src_start {
                                // The regions intersect.
                                label = Label::CommandPostWrapCopy;
                                continue;
                            }
                            if dst_end >= self.ringbuffer_size || src_end >= self.ringbuffer_size {
                                // At least one region wraps.
                                label = Label::CommandPostWrapCopy;
                                continue;
                            }
                            pos += i;
                            if i > 16 {
                                let n = if i > 32 { i as usize - 16 } else { 16 };
                                self.ringbuffer
                                    .copy_within(src + 16..src + 16 + n, dst + 16);
                            }
                        }
                        if self.meta_block_remaining_len <= 0 {
                            // Next meta-block, if any.
                            self.state = RunningState::MetablockDone;
                            break 'save_state_and_return;
                        }
                        label = Label::CommandBegin;
                    }
                    Label::CommandPostWrapCopy => {
                        let mut wrap_guard = self.ringbuffer_size - pos;
                        let mask = self.ringbuffer_mask;
                        loop {
                            i -= 1;
                            if i < 0 {
                                break;
                            }
                            self.ringbuffer[pos as usize] =
                                self.ringbuffer[((pos - self.distance_code) & mask) as usize];
                            pos += 1;
                            wrap_guard -= 1;
                            if wrap_guard == 0 {
                                self.state = RunningState::CommandPostWrite2;
                                break 'save_state_and_return;
                            }
                        }
                        if self.meta_block_remaining_len <= 0 {
                            // Next meta-block, if any.
                            self.state = RunningState::MetablockDone;
                            break 'save_state_and_return;
                        }
                        label = Label::CommandBegin;
                    }
                }
            }
        }
        self.pos = pos;
        self.loop_counter = i;
        result
    }

    /// The static dictionary reference of a command copying `len` (4..31) bytes from past the window and the
    /// prefixes: word len's bucket indexed by the address's low bits, transformed by its high bits (RFC 7932 §8
    /// Static Dictionary). Writes the word at `pos` and returns its length.
    fn copy_dictionary_word(
        &mut self,
        pos: i32,
        len: i32,
        compound_dictionary_size: i32,
    ) -> Result<i32, BrotliDecoderErrorCode> {
        let words = &BROTLI_DICTIONARY;
        let l = len as usize;
        let shift = u32::from(words.size_bits_by_length[l]);
        let address = self.distance_code - self.max_distance - 1 - compound_dictionary_size;
        let mask = bit_mask(shift) as i32;
        let word_idx = address & mask;
        let transform_idx = address >> shift;
        // Compensate the double distance-ring-buffer roll.
        self.dist_rb_idx = self.dist_rb_idx.wrapping_add(self.distance_context);
        if shift == 0 {
            return Err(E::FormatDictionary);
        }
        if transform_idx as usize >= BROTLI_TRANSFORMS.len() {
            return Err(E::FormatTransform);
        }
        let offset = words.offsets_by_length[l] as usize + word_idx as usize * l;
        let word = &words.data[offset..offset + l];
        let dst = &mut self.ringbuffer[pos as usize..];
        if transform_idx as usize == BROTLI_IDENTITY_TRANSFORM {
            dst[..l].copy_from_slice(word);
            return Ok(len);
        }
        let len = brotli_transform_dictionary_word(dst, word, len, transform_idx as usize);
        if len == 0 && self.distance_code <= 120 {
            // A length-0 dictionary word after its transform.
            return Err(E::FormatTransform);
        }
        Ok(len)
    }

    /// BrotliDecoderDecompressStream: decodes from `input` into `output`, advancing both past the bytes consumed
    /// and written. Needs more input only once all input is consumed; needs more output only once the bit
    /// reader holds fewer than 8 bits; succeeds returning the input after the stream unconsumed. An error is
    /// final: every later call fails.
    pub fn decompress_stream(
        &mut self,
        input: &mut &[u8],
        output: &mut &mut [u8],
    ) -> BrotliDecoderResult {
        let inp = *input;
        let out = std::mem::take(output);
        let mut in_pos = 0;
        let mut out_pos = 0;
        let result = self.decompress_stream_internal(inp, &mut in_pos, out, &mut out_pos);
        *input = &inp[in_pos..];
        *output = &mut out[out_pos..];
        result
    }

    /// The body of BrotliDecoderDecompressStream over `inp` from `in_pos` and `out` from `out_pos`.
    fn decompress_stream_internal(
        &mut self,
        inp: &[u8],
        in_pos: &mut usize,
        out: &mut [u8],
        out_pos: &mut usize,
    ) -> BrotliDecoderResult {
        // Do not try to process further after an unrecoverable error.
        if self.error_code.is_error() {
            return BrotliDecoderResult::Error;
        }
        let mut result = E::Success;
        if self.buffer_length == 0 {
            // Just connect the bit reader to the input.
            self.br.set_input(0, inp.len());
        } else {
            // At least one more byte of input is required, more may be: the main loop reads them.
            result = E::NeedsMoreInput;
            self.br.set_input(0, self.buffer_length);
        }
        let result = 'main: loop {
            if result != E::Success {
                // An error, or more input or output is needed.
                if result == E::NeedsMoreInput {
                    if !self.ringbuffer.is_empty() {
                        // Pro-actively push output; this checks meta_block_remaining_len.
                        let intermediate_result = self.write_ring_buffer(out, out_pos, true);
                        if intermediate_result.is_error() {
                            break intermediate_result;
                        }
                    }
                    if self.buffer_length != 0 {
                        // Reading from the internal buffer.
                        if self.br.next_in == self.br.last_in {
                            // The read finished. The accumulator holds fewer than 8 bits, as the buffer grew a
                            // byte at a time until the read completed: switch to the input and restart.
                            self.buffer_length = 0;
                            result = E::Success;
                            self.br.set_input(*in_pos, inp.len() - *in_pos);
                            continue;
                        } else if *in_pos != inp.len() {
                            // Not enough in the buffer, but the input has one more byte for it.
                            result = E::Success;
                            debug_assert!(
                                self.buffer_length < 8,
                                "a read needing more than 64 bits"
                            );
                            self.buffer[self.buffer_length] = inp[*in_pos];
                            self.buffer_length += 1;
                            self.br.set_input(0, self.buffer_length);
                            *in_pos += 1;
                            continue;
                        }
                        // The read cannot finish and no input remains.
                        break E::NeedsMoreInput;
                    }
                    // The input ended mid-read: copy its tail to the internal buffer and return.
                    *in_pos = self.br.next_in;
                    while *in_pos != inp.len() {
                        debug_assert!(
                            self.buffer_length < 8,
                            "an input tail of 8 or more bytes left unread"
                        );
                        self.buffer[self.buffer_length] = inp[*in_pos];
                        self.buffer_length += 1;
                        *in_pos += 1;
                    }
                    break E::NeedsMoreInput;
                }
                // An error or more output needed.
                if self.buffer_length != 0 {
                    // The buffered input was consumed and produced output, or more input would be needed.
                    self.buffer_length = 0;
                } else {
                    // On the input, whose last switch to it left fewer than 8 bits in the accumulator: return
                    // the unused accumulator bytes to it.
                    self.br.unload();
                    *in_pos = self.br.next_in;
                }
                break result;
            }
            let buffer = self.buffer;
            let cur: &[u8] = if self.buffer_length != 0 {
                &buffer[..self.buffer_length]
            } else {
                inp
            };
            match self.state {
                RunningState::Uninited => {
                    // Prepare for the first read.
                    if !self.br.warmup(cur) {
                        result = E::NeedsMoreInput;
                        continue;
                    }
                    result = self.decode_window_bits();
                    if result != E::Success {
                        continue;
                    }
                    self.state = RunningState::Initialize;
                }
                RunningState::Initialize => {
                    // The largest backward distance (RFC 7932 §9.1 Format of the Stream Header).
                    self.max_backward_distance = (1 << self.window_bits) - BROTLI_WINDOW_GAP;
                    self.block_type_trees = block_type_trees();
                    self.state = RunningState::MetablockBegin;
                }
                RunningState::MetablockBegin => {
                    self.metablock_begin();
                    self.state = RunningState::MetablockHeader;
                }
                RunningState::MetablockHeader => {
                    result = self.decode_meta_block_length(cur);
                    if result != E::Success {
                        continue;
                    }
                    debug_assert!(
                        self.meta_block_remaining_len as u64 <= super::state::BROTLI_BLOCK_SIZE_CAP,
                        "a meta-block of {} bytes",
                        self.meta_block_remaining_len
                    );
                    if (self.is_metadata || self.is_uncompressed)
                        && !self.br.jump_to_byte_boundary()
                    {
                        result = E::FormatPadding1;
                        continue;
                    }
                    if self.is_metadata {
                        self.state = RunningState::Metadata;
                        continue;
                    }
                    if self.meta_block_remaining_len == 0 {
                        self.state = RunningState::MetablockDone;
                        continue;
                    }
                    self.calculate_ring_buffer_size();
                    if self.is_uncompressed {
                        self.state = RunningState::Uncompressed;
                        continue;
                    }
                    self.state = RunningState::BeforeCompressedMetablockHeader;
                }
                RunningState::BeforeCompressedMetablockHeader => {
                    self.loop_counter = 0;
                    let h = &mut self.header;
                    h.sub_loop_counter = 0;
                    h.substate_huffman = HuffmanState::None;
                    h.substate_tree_group = TreeGroupState::None;
                    h.substate_context_map = ContextMapState::None;
                    self.state = RunningState::HuffmanCode0;
                }
                RunningState::HuffmanCode0 => {
                    if self.loop_counter >= 3 {
                        self.state = RunningState::MetablockHeader2;
                        continue;
                    }
                    // NBLTYPESx, in 1 to 11 bits.
                    let t = self.loop_counter as usize;
                    result = decode_var_len_uint8(
                        &mut self.substate_decode_uint8,
                        &mut self.br,
                        cur,
                        &mut self.num_block_types[t],
                    );
                    if result != E::Success {
                        continue;
                    }
                    self.num_block_types[t] += 1;
                    if self.num_block_types[t] < 2 {
                        self.loop_counter += 1;
                        continue;
                    }
                    self.state = RunningState::HuffmanCode1;
                }
                RunningState::HuffmanCode1 => {
                    let t = self.loop_counter as usize;
                    let alphabet_size = self.num_block_types[t] + 2;
                    let offset = t * BROTLI_HUFFMAN_MAX_SIZE_258;
                    result = read_huffman_code(
                        alphabet_size,
                        alphabet_size,
                        &mut self.block_type_trees[offset..offset + BROTLI_HUFFMAN_MAX_SIZE_258],
                        None,
                        &mut self.header,
                        &mut self.br,
                        cur,
                    );
                    if result != E::Success {
                        continue;
                    }
                    self.state = RunningState::HuffmanCode2;
                }
                RunningState::HuffmanCode2 => {
                    let alphabet_size = u64::from(BROTLI_NUM_BLOCK_LEN_SYMBOLS);
                    let offset =
                        BLOCK_LEN_TREES + self.loop_counter as usize * BROTLI_HUFFMAN_MAX_SIZE_26;
                    result = read_huffman_code(
                        alphabet_size,
                        alphabet_size,
                        &mut self.block_type_trees[offset..offset + BROTLI_HUFFMAN_MAX_SIZE_26],
                        None,
                        &mut self.header,
                        &mut self.br,
                        cur,
                    );
                    if result != E::Success {
                        continue;
                    }
                    self.state = RunningState::HuffmanCode3;
                }
                RunningState::HuffmanCode3 => {
                    let t = self.loop_counter as usize;
                    let offset = BLOCK_LEN_TREES + t * BROTLI_HUFFMAN_MAX_SIZE_26;
                    let Some(length) = safe_read_block_length(
                        &mut self.substate_read_block_length,
                        &mut self.block_length_index,
                        &self.block_type_trees[offset..],
                        &mut self.br,
                        cur,
                    ) else {
                        result = E::NeedsMoreInput;
                        continue;
                    };
                    self.block_length[t] = length;
                    self.loop_counter += 1;
                    self.state = RunningState::HuffmanCode0;
                }
                RunningState::Uncompressed => {
                    result = self.copy_uncompressed_block_to_output(cur, out, out_pos);
                    if result != E::Success {
                        continue;
                    }
                    self.state = RunningState::MetablockDone;
                }
                RunningState::Metadata => {
                    result = self.skip_metadata_block(cur);
                    if result != E::Success {
                        continue;
                    }
                    self.state = RunningState::MetablockDone;
                }
                RunningState::MetablockHeader2 => {
                    let Some(bits) = self.br.safe_read_bits(cur, 6) else {
                        result = E::NeedsMoreInput;
                        continue;
                    };
                    // NPOSTFIX and NDIRECT.
                    self.distance_postfix_bits = bits & bit_mask(2);
                    self.num_direct_distance_codes = (bits >> 2) << self.distance_postfix_bits;
                    self.context_modes = vec![0; self.num_block_types[0] as usize];
                    self.loop_counter = 0;
                    self.state = RunningState::ContextModes;
                }
                RunningState::ContextModes => {
                    result = self.read_context_modes(cur);
                    if result != E::Success {
                        continue;
                    }
                    self.state = RunningState::ContextMap1;
                }
                RunningState::ContextMap1 => {
                    let mut num_htrees = self.num_literal_htrees;
                    let mut context_map = std::mem::take(&mut self.context_map);
                    result = self.decode_context_map(
                        self.num_block_types[0] << BROTLI_LITERAL_CONTEXT_BITS,
                        &mut num_htrees,
                        &mut context_map,
                        cur,
                    );
                    self.num_literal_htrees = num_htrees;
                    self.context_map = context_map;
                    if result != E::Success {
                        continue;
                    }
                    self.detect_trivial_literal_block_types();
                    self.state = RunningState::ContextMap2;
                }
                RunningState::ContextMap2 => {
                    let npostfix = self.distance_postfix_bits as u32;
                    let ndirect = self.num_direct_distance_codes as u32;
                    let distance_alphabet_size = u64::from(brotli_distance_alphabet_size(
                        npostfix,
                        ndirect,
                        BROTLI_MAX_DISTANCE_BITS,
                    ));
                    let mut num_htrees = self.num_dist_htrees;
                    let mut dist_context_map = std::mem::take(&mut self.dist_context_map);
                    result = self.decode_context_map(
                        self.num_block_types[2] << BROTLI_DISTANCE_CONTEXT_BITS,
                        &mut num_htrees,
                        &mut dist_context_map,
                        cur,
                    );
                    self.num_dist_htrees = num_htrees;
                    self.dist_context_map = dist_context_map;
                    if result != E::Success {
                        continue;
                    }
                    self.literal_hgroup = huffman_tree_group_init(
                        u64::from(BROTLI_NUM_LITERAL_SYMBOLS),
                        u64::from(BROTLI_NUM_LITERAL_SYMBOLS),
                        self.num_literal_htrees,
                    );
                    self.insert_copy_hgroup = huffman_tree_group_init(
                        BROTLI_NUM_COMMAND_SYMBOLS as u64,
                        BROTLI_NUM_COMMAND_SYMBOLS as u64,
                        self.num_block_types[1],
                    );
                    self.distance_hgroup = huffman_tree_group_init(
                        distance_alphabet_size,
                        distance_alphabet_size,
                        self.num_dist_htrees,
                    );
                    self.loop_counter = 0;
                    self.state = RunningState::TreeGroup;
                }
                RunningState::TreeGroup => {
                    let hgroup = match self.loop_counter {
                        0 => &mut self.literal_hgroup,
                        1 => &mut self.insert_copy_hgroup,
                        2 => &mut self.distance_hgroup,
                        n => unreachable!("tree group {n}"),
                    };
                    result = huffman_tree_group_decode(hgroup, &mut self.header, &mut self.br, cur);
                    if result != E::Success {
                        continue;
                    }
                    self.loop_counter += 1;
                    if self.loop_counter < 3 {
                        continue;
                    }
                    self.state = RunningState::BeforeCompressedMetablockBody;
                }
                RunningState::BeforeCompressedMetablockBody => {
                    self.prepare_literal_decoding();
                    self.dist_context_map_slice = 0;
                    self.htree_command = self.insert_copy_hgroup.htrees[0];
                    self.ensure_ring_buffer();
                    self.calculate_distance_lut();
                    self.state = RunningState::CommandBegin;
                }
                RunningState::CommandBegin
                | RunningState::CommandInner
                | RunningState::CommandPostDecodeLiterals
                | RunningState::CommandPostWrapCopy => {
                    result = self.process_commands::<false>(cur);
                    if result == E::NeedsMoreInput {
                        result = self.process_commands::<true>(cur);
                    }
                }
                RunningState::CommandInnerWrite
                | RunningState::CommandPostWrite1
                | RunningState::CommandPostWrite2 => {
                    result = self.write_ring_buffer(out, out_pos, false);
                    if result != E::Success {
                        continue;
                    }
                    self.wrap_ring_buffer();
                    if self.ringbuffer_size == 1 << self.window_bits {
                        self.max_distance = self.max_backward_distance;
                    }
                    match self.state {
                        RunningState::CommandPostWrite1 => {
                            if self
                                .compound_dictionary
                                .as_ref()
                                .is_some_and(|a| a.br_length != a.br_copied)
                            {
                                self.pos += self.copy_from_compound_dictionary(self.pos);
                                if self.pos >= self.ringbuffer_size {
                                    continue;
                                }
                            }
                            self.state = if self.meta_block_remaining_len == 0 {
                                // Next meta-block, if any.
                                RunningState::MetablockDone
                            } else {
                                RunningState::CommandBegin
                            };
                        }
                        RunningState::CommandPostWrite2 => {
                            self.state = RunningState::CommandPostWrapCopy
                        }
                        _ => {
                            // BROTLI_STATE_COMMAND_INNER_WRITE.
                            self.state = if self.loop_counter != 0 {
                                RunningState::CommandInner
                            } else if self.meta_block_remaining_len == 0 {
                                RunningState::MetablockDone
                            } else {
                                RunningState::CommandPostDecodeLiterals
                            };
                        }
                    }
                }
                RunningState::MetablockDone => {
                    if self.meta_block_remaining_len < 0 {
                        result = E::FormatBlockLength2;
                        continue;
                    }
                    self.cleanup_after_metablock();
                    if !self.is_last_metablock {
                        self.state = RunningState::MetablockBegin;
                        continue;
                    }
                    if !self.br.jump_to_byte_boundary() {
                        result = E::FormatPadding2;
                        continue;
                    }
                    if self.buffer_length == 0 {
                        self.br.unload();
                        *in_pos = self.br.next_in;
                    }
                    self.state = RunningState::Done;
                }
                RunningState::Done => {
                    if !self.ringbuffer.is_empty() {
                        result = self.write_ring_buffer(out, out_pos, true);
                        if result != E::Success {
                            continue;
                        }
                    }
                    break 'main E::Success;
                }
            }
        };
        self.save_error_code(result)
    }
}

/// SafeReadBits: `n_bits` bits, none read when `n_bits` is 0.
#[inline]
fn safe_read_bits_or_zero(br: &mut BitReader, input: &[u8], n_bits: u32) -> Option<u64> {
    if n_bits != 0 {
        br.safe_read_bits(input, n_bits)
    } else {
        Some(0)
    }
}

/// BrotliDecoderDecompress: decodes `encoded` whole into `decoded`; returns the result, an error for anything
/// but success, and the number of bytes decoded. Input after the stream's end is ignored.
pub fn brotli_decoder_decompress(
    encoded: &[u8],
    decoded: &mut [u8],
) -> (BrotliDecoderResult, usize) {
    let mut s = BrotliDecoderState::new();
    let mut next_in = encoded;
    let total = decoded.len();
    let mut next_out = decoded;
    let mut result = s.decompress_stream(&mut next_in, &mut next_out);
    if result != BrotliDecoderResult::Success {
        result = BrotliDecoderResult::Error;
    }
    (result, total - next_out.len())
}
