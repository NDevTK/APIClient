//! BIGNUM, as BoringSSL's crypto/fipsmodule/bn computes with it for RSA's public-key operations: bn.cc.inc's
//! widths and bit counts, bytes.cc.inc's big-endian conversions and cmp.cc.inc's comparison here, the word
//! arithmetic, products, shifts, division, Montgomery multiplication and exponentiation in their own files.
//! Words are 64 bits, BoringSSL's BN_ULONG on every target the host builds for. Every number here is
//! non-negative, since the public-key operations never form a negative one, so a BIGNUM's sign is not kept.

pub mod consttime;
pub mod div;
pub mod exponentiation;
pub mod generic;
pub mod montgomery;
pub mod montgomery_small;
pub mod mul;
pub mod shift;

#[cfg(test)]
mod bn_test;

use std::cmp::Ordering;

use crate::internal::{
    CryptoWord, constant_time_eq_w, constant_time_is_zero_w, constant_time_lt_w,
    constant_time_select_int,
};

/// BN_ULONG.
pub type BnUlong = u64;

const _: () = assert!(
    BnUlong::BITS <= CryptoWord::BITS,
    "crypto_word_t holds a BN_ULONG, as cmp.cc.inc's static_assert requires"
);

/// BN_BITS2 and BN_BYTES: a word's bits and bytes.
pub const BN_BITS2: usize = 64;
pub const BN_BYTES: usize = 8;

/// BIGNUM without a sign: `d` holds the words, least significant first, and its length is the width, which
/// need not be minimal (leading zero words are allowed, as BoringSSL's `width` allows them).
#[derive(Clone, Debug, Default)]
pub struct Bignum {
    pub(crate) d: Vec<BnUlong>,
}

impl Bignum {
    /// BN_new: zero, of width zero.
    pub fn new() -> Self {
        Self::default()
    }

    /// BN_set_word.
    pub fn from_word(w: BnUlong) -> Self {
        let mut bn = Self { d: vec![w] };
        bn.set_minimal_width();
        bn
    }

    /// The words, least significant first; their count is the width.
    pub fn words(&self) -> &[BnUlong] {
        &self.d
    }

    /// BN_bin2bn: the big-endian `input`, at the width that holds every byte (bn_big_endian_to_words).
    pub fn bin2bn(input: &[u8]) -> Self {
        let mut d = vec![0; input.len().div_ceil(BN_BYTES)];
        for (word, chunk) in d.iter_mut().zip(input.rchunks(BN_BYTES)) {
            *word = chunk.iter().fold(0, |w, &b| (w << 8) | BnUlong::from(b));
        }
        Self { d }
    }

    /// BN_bn2bin_padded: the number big-endian in exactly `out.len()` bytes, zero-padded on the left; false,
    /// with `out` unspecified, when it does not fit.
    pub fn bn2bin_padded(&self, out: &mut [u8]) -> bool {
        if self.num_bytes() > out.len() {
            return false;
        }
        for (i, byte) in out.iter_mut().rev().enumerate() {
            let word = self.d.get(i / BN_BYTES).copied().unwrap_or(0);
            *byte = (word >> (8 * (i % BN_BYTES))) as u8;
        }
        true
    }

    /// BN_bn2bin: the number big-endian in BN_num_bytes bytes, with no leading zero.
    pub fn bn2bin(&self) -> Vec<u8> {
        let mut out = vec![0u8; self.num_bytes()];
        assert!(
            self.bn2bin_padded(&mut out),
            "BN_num_bytes bytes hold the number"
        );
        out
    }

    /// bn_minimal_width: the width without leading zero words.
    pub fn minimal_width(&self) -> usize {
        self.d.iter().rposition(|&w| w != 0).map_or(0, |i| i + 1)
    }

    /// bn_set_minimal_width.
    pub fn set_minimal_width(&mut self) {
        self.d.truncate(self.minimal_width());
    }

    /// bn_fits_in_words: every word from `num` on is zero.
    pub fn fits_in_words(&self, num: usize) -> bool {
        self.d.iter().skip(num).fold(0, |mask, &w| mask | w) == 0
    }

    /// bn_resize_words: the width set to `words`, with zeros added or zero words dropped; false when a dropped
    /// word is not zero.
    pub fn resize_words(&mut self, words: usize) -> bool {
        if !self.fits_in_words(words) {
            return false;
        }
        self.d.resize(words, 0);
        true
    }

    /// BN_num_bits.
    pub fn num_bits(&self) -> usize {
        match self.minimal_width() {
            0 => 0,
            width => (width - 1) * BN_BITS2 + num_bits_word(self.d[width - 1]),
        }
    }

    /// BN_num_bytes.
    pub fn num_bytes(&self) -> usize {
        self.num_bits().div_ceil(8)
    }

    /// BN_is_zero.
    pub fn is_zero(&self) -> bool {
        self.fits_in_words(0)
    }

    /// BN_is_odd.
    pub fn is_odd(&self) -> bool {
        self.d.first().is_some_and(|w| w & 1 == 1)
    }

    /// BN_is_bit_set.
    pub fn is_bit_set(&self, n: usize) -> bool {
        self.d
            .get(n / BN_BITS2)
            .is_some_and(|w| (w >> (n % BN_BITS2)) & 1 == 1)
    }

    /// BN_set_bit: the width grows to hold bit `n`.
    pub fn set_bit(&mut self, n: usize) {
        let i = n / BN_BITS2;
        if self.d.len() <= i {
            self.d.resize(i + 1, 0);
        }
        self.d[i] |= 1 << (n % BN_BITS2);
    }
}

/// BN_num_bits_word: the bit length of `l`, counted without a branch on its value, since the bits below a
/// secret number's top bit are secret.
pub fn num_bits_word(mut l: BnUlong) -> usize {
    let mut bits = usize::from(l != 0);
    for shift in [32, 16, 8, 4, 2, 1] {
        let x = l >> shift;
        // All ones when `x`, the bits above `shift`, is non-zero.
        let mask = 0u64.wrapping_sub(0u64.wrapping_sub(x) >> (BN_BITS2 - 1));
        bits += shift & (mask as usize);
        l ^= (x ^ l) & mask;
    }
    bits
}

/// BN_ucmp (bn_cmp_words_consttime): the order of `a` and `b`, read from every word of both, so no word's
/// value steers a branch.
pub fn ucmp(a: &Bignum, b: &Bignum) -> Ordering {
    let mut ret = 0i32;
    for (&x, &y) in a.d.iter().zip(&b.d) {
        let (x, y) = (x as CryptoWord, y as CryptoWord);
        let eq = constant_time_eq_w(x, y);
        let lt = constant_time_lt_w(x, y);
        ret = constant_time_select_int(eq, ret, constant_time_select_int(lt, -1, 1));
    }
    let min = a.d.len().min(b.d.len());
    let high = |words: &[BnUlong]| words[min..].iter().fold(0, |m, &w| m | w) as CryptoWord;
    if a.d.len() < b.d.len() {
        ret = constant_time_select_int(constant_time_is_zero_w(high(&b.d)), ret, -1);
    } else if b.d.len() < a.d.len() {
        ret = constant_time_select_int(constant_time_is_zero_w(high(&a.d)), ret, 1);
    }
    ret.cmp(&0)
}

/// bn_select_words: `r` = `a` where `mask` is all ones, `b` where it is zero, every word read and written.
pub fn select_words(r: &mut [BnUlong], mask: BnUlong, a: &[BnUlong], b: &[BnUlong]) {
    debug_assert!(r.len() == a.len() && r.len() == b.len());
    for ((r, &a), &b) in r.iter_mut().zip(a).zip(b) {
        *r = (mask & a) | (!mask & b);
    }
}
