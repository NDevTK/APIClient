//! brotli dec/bit_reader.h and bit_reader.c: the bit reader over the decoder's current input (RFC 7932 §1.5.1
//! Packing into Bytes: bits are read from the least significant end of each byte).
//!
//! This is the 64-bit build with fast unaligned reads, Chrome's on x86-64 and arm64: the accumulator is a u64,
//! and a refill loads 7, 6 or 4 bytes at once. The reader keeps positions into the input it is set to (the
//! caller's input or the decoder's 8-byte internal buffer); every call that loads bytes takes that input.

/// BROTLI_SHORT_FILL_BIT_WINDOW_READ: the bytes the general refill loads.
const BROTLI_SHORT_FILL_BIT_WINDOW_READ: usize = 4;

/// BROTLI_FAST_INPUT_SLACK: the input past `guard_in` that one command's unchecked reads may load, 162 bits
/// plus the 7 bytes a refill loads beyond what it takes.
const BROTLI_FAST_INPUT_SLACK: usize = 28;

/// BROTLI_LARGE_MAX_WBITS: BrotliGetRemainingBytes caps its count at 1 << 30, past any ring buffer.
const BROTLI_REMAINING_BYTES_CAP: usize = 1 << 30;

/// BitMask: the low `n` bits set, for `n` in 0..=32.
#[inline]
pub fn bit_mask(n: u32) -> u64 {
    debug_assert!(n <= 32, "a mask of {n} bits");
    !(!0u64 << n)
}

/// BrotliBitReader. `val` holds `bit_pos` unread bits from its low end; bits above them are zero or the input
/// bits that follow (a refill loads more bytes than it counts).
#[derive(Clone, Copy, Default)]
pub struct BitReader {
    val: u64,
    bit_pos: u32,
    /// The next input byte to load.
    pub next_in: usize,
    /// The position from which the unchecked reads are not allowed.
    guard_in: usize,
    /// The end of the input.
    pub last_in: usize,
}

/// BrotliBitReaderState: a reader saved before a read that may run out of input.
#[derive(Clone, Copy)]
pub struct BitReaderState {
    val: u64,
    bit_pos: u32,
    next_in: usize,
    avail_in: usize,
}

#[inline]
fn load_u64_le(input: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(input[at..at + 8].try_into().expect("8 bytes"))
}

#[inline]
fn load_u32_le(input: &[u8], at: usize) -> u64 {
    u64::from(u32::from_le_bytes(
        input[at..at + 4].try_into().expect("4 bytes"),
    ))
}

impl BitReader {
    /// BrotliBitReaderGetAvailIn.
    #[inline]
    pub fn avail_in(&self) -> usize {
        self.last_in - self.next_in
    }

    /// BrotliBitReaderSaveState.
    #[inline]
    pub fn save_state(&self) -> BitReaderState {
        BitReaderState {
            val: self.val,
            bit_pos: self.bit_pos,
            next_in: self.next_in,
            avail_in: self.avail_in(),
        }
    }

    /// BrotliBitReaderSetInput: reads `avail_in` bytes of the current input from `next_in`.
    #[inline]
    pub fn set_input(&mut self, next_in: usize, avail_in: usize) {
        self.next_in = next_in;
        self.last_in = next_in + avail_in;
        self.guard_in = if avail_in + 1 > BROTLI_FAST_INPUT_SLACK {
            next_in + (avail_in + 1 - BROTLI_FAST_INPUT_SLACK)
        } else {
            next_in
        };
    }

    /// BrotliBitReaderRestoreState.
    #[inline]
    pub fn restore_state(&mut self, from: &BitReaderState) {
        self.val = from.val;
        self.bit_pos = from.bit_pos;
        self.set_input(from.next_in, from.avail_in);
    }

    /// BrotliGetAvailableBits.
    #[inline]
    pub fn available_bits(&self) -> u32 {
        self.bit_pos
    }

    /// BrotliGetRemainingBytes: the unread whole bytes, those in the accumulator included, capped past any ring
    /// buffer.
    #[inline]
    pub fn remaining_bytes(&self) -> usize {
        let avail_in = self.avail_in();
        if avail_in > BROTLI_REMAINING_BYTES_CAP {
            return BROTLI_REMAINING_BYTES_CAP;
        }
        avail_in + (self.bit_pos >> 3) as usize
    }

    /// BrotliCheckInputAmount: whether the unchecked reads of one command may run.
    #[inline]
    pub fn check_input_amount(&self) -> bool {
        self.next_in < self.guard_in
    }

    /// The input bytes before the guard, negative once the reader is past it.
    #[inline]
    pub fn guard_distance(&self) -> i64 {
        self.guard_in as i64 - self.next_in as i64
    }

    /// BrotliBitReaderLoadBits: adds `count` bits at `offset`; bits already there must equal the new ones.
    #[inline]
    fn load_bits(&mut self, new_bits: u64, count: u32, offset: u32) {
        debug_assert!(
            (self.val >> offset) & !new_bits & !(!0u64 << count) == 0,
            "prefetched accumulator bits disagree with the input"
        );
        self.val |= new_bits << offset;
    }

    /// BrotliFillBitWindow for a constant request of at most 8 bits: refills 7 bytes once 8 or fewer remain.
    #[inline]
    fn fill_bit_window_8(&mut self, input: &[u8]) {
        if self.bit_pos <= 8 {
            self.load_bits(load_u64_le(input, self.next_in), 56, self.bit_pos);
            self.bit_pos += 56;
            self.next_in += 7;
        }
    }

    /// BrotliFillBitWindow for a constant request of at most 16 bits: refills 6 bytes once 16 or fewer remain.
    #[inline]
    fn fill_bit_window_16(&mut self, input: &[u8]) {
        if self.bit_pos <= 16 {
            self.load_bits(load_u64_le(input, self.next_in), 48, self.bit_pos);
            self.bit_pos += 48;
            self.next_in += 6;
        }
    }

    /// BrotliFillBitWindow for any request up to 24 bits: refills 4 bytes once 32 or fewer remain, so a reader
    /// holding a bit then holds at least 33. The caller has checked the input amount.
    #[inline]
    pub fn fill_bit_window(&mut self, input: &[u8]) {
        if self.bit_pos <= 32 {
            self.load_bits(load_u32_le(input, self.next_in), 32, self.bit_pos);
            self.bit_pos += 32;
            self.next_in += BROTLI_SHORT_FILL_BIT_WINDOW_READ;
        }
    }

    /// BrotliPullByte: loads one input byte; false when the input is exhausted.
    #[inline]
    pub fn pull_byte(&mut self, input: &[u8]) -> bool {
        if self.next_in == self.last_in {
            return false;
        }
        self.load_bits(u64::from(input[self.next_in]), 8, self.bit_pos);
        self.bit_pos += 8;
        self.next_in += 1;
        true
    }

    /// BrotliGetBitsUnmasked.
    #[inline]
    pub fn bits_unmasked(&self) -> u64 {
        self.val
    }

    /// BrotliGet16BitsUnmasked: at least 16 valid bits, unmasked.
    #[inline]
    pub fn get_16_bits_unmasked(&mut self, input: &[u8]) -> u64 {
        self.fill_bit_window_16(input);
        self.val
    }

    /// BrotliGetBits(br, 8): the next 8 bits, not consumed.
    #[inline]
    pub fn get_8_bits(&mut self, input: &[u8]) -> u64 {
        self.fill_bit_window_8(input);
        self.val & bit_mask(8)
    }

    /// BrotliSafeGetBits: the next `n_bits` bits, not consumed; None when the input ends first.
    #[inline]
    pub fn safe_get_bits(&mut self, input: &[u8], n_bits: u32) -> Option<u64> {
        while self.bit_pos < n_bits {
            if !self.pull_byte(input) {
                return None;
            }
        }
        Some(self.val & bit_mask(n_bits))
    }

    /// BrotliDropBits.
    #[inline]
    pub fn drop_bits(&mut self, n_bits: u32) {
        self.bit_pos -= n_bits;
        self.val >>= n_bits;
    }

    /// BrotliBitReaderNormalize: clears the prefetched bits above the unread ones, needed before input bytes are
    /// skipped rather than loaded.
    #[inline]
    pub fn normalize(&mut self) {
        if self.bit_pos < 64 {
            self.val &= (1u64 << self.bit_pos) - 1;
        }
    }

    /// BrotliBitReaderUnload: returns the accumulator's whole unread bytes to the input.
    #[inline]
    pub fn unload(&mut self) {
        let unused_bytes = self.bit_pos >> 3;
        self.next_in -= unused_bytes as usize;
        self.bit_pos -= unused_bytes << 3;
        self.normalize();
    }

    /// BrotliTakeBits: the accumulator holds at least `n_bits`.
    #[inline]
    pub fn take_bits(&mut self, n_bits: u32) -> u64 {
        debug_assert!(
            self.bit_pos >= n_bits,
            "taking {n_bits} bits of {}",
            self.bit_pos
        );
        let val = self.val & bit_mask(n_bits);
        self.drop_bits(n_bits);
        val
    }

    /// BrotliReadBits24 and BrotliReadBits32, which are one read in the 64-bit build: `n_bits` bits, the input
    /// amount checked by the caller.
    #[inline]
    pub fn read_bits(&mut self, input: &[u8], n_bits: u32) -> u64 {
        debug_assert!(n_bits <= 24, "reading {n_bits} bits at once");
        self.fill_bit_window(input);
        self.take_bits(n_bits)
    }

    /// BrotliSafeReadBits: `n_bits` (at most 24) bits; None, consuming nothing, when the input ends first.
    #[inline]
    pub fn safe_read_bits(&mut self, input: &[u8], n_bits: u32) -> Option<u64> {
        debug_assert!(n_bits <= 24, "reading {n_bits} bits at once");
        while self.bit_pos < n_bits {
            if !self.pull_byte(input) {
                return None;
            }
        }
        Some(self.take_bits(n_bits))
    }

    /// BrotliJumpToByteBoundary: skips to the next byte boundary; false when a skipped bit is set.
    #[inline]
    pub fn jump_to_byte_boundary(&mut self) -> bool {
        let pad_bits_count = self.bit_pos & 7;
        let pad_bits = if pad_bits_count != 0 {
            self.take_bits(pad_bits_count)
        } else {
            0
        };
        self.normalize();
        pad_bits == 0
    }

    /// BrotliDropBytes: skips `num` input bytes; the accumulator is empty.
    #[inline]
    pub fn drop_bytes(&mut self, num: usize) {
        debug_assert!(
            self.bit_pos == 0 && self.val == 0,
            "bytes skipped past {} accumulated bits",
            self.bit_pos
        );
        self.next_in += num;
    }

    /// BrotliCopyBytes: copies `dest.len()` unread bytes, at most remaining_bytes(), to `dest`: the
    /// accumulator's whole bytes first, then input bytes. The reader is warmed up again after it.
    pub fn copy_bytes(&mut self, dest: &mut [u8], input: &[u8]) {
        let mut d = 0;
        while self.bit_pos >= 8 && d < dest.len() {
            dest[d] = self.val as u8;
            self.drop_bits(8);
            d += 1;
        }
        self.normalize();
        let num = dest.len() - d;
        if num > 0 {
            dest[d..].copy_from_slice(&input[self.next_in..self.next_in + num]);
            self.drop_bytes(num);
        }
    }

    /// BrotliWarmupBitReader: makes the accumulator non-empty; false when that needs input and there is none. A
    /// fast-unaligned-read build has no alignment to reach.
    pub fn warmup(&mut self, input: &[u8]) -> bool {
        if self.bit_pos == 0 {
            self.val = 0;
            if !self.pull_byte(input) {
                return false;
            }
        }
        true
    }
}
