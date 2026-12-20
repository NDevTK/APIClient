//! BoringSSL's crypto/internal.h constant-time helpers that the ported primitives use. Each mask is all ones for
//! true and zero for false, computed without a branch on its operands, so a secret steers data and never
//! control flow or a memory address.

/// crypto_word_t: the native word the masks are computed in.
pub type CryptoWord = usize;

/// value_barrier_w: `a`, hidden from the optimizer so a mask is not turned back into a branch. BoringSSL uses an
/// empty asm statement; inline assembly is unsafe code, and black_box is Rust's safe equivalent.
#[inline(always)]
pub fn value_barrier_w(a: CryptoWord) -> CryptoWord {
    core::hint::black_box(a)
}

/// constant_time_msb_w: the most significant bit of `a` copied to every bit.
#[inline(always)]
pub fn constant_time_msb_w(a: CryptoWord) -> CryptoWord {
    0usize.wrapping_sub(a >> (CryptoWord::BITS - 1))
}

/// constant_time_lt_w: whether `a < b`.
#[inline(always)]
pub fn constant_time_lt_w(a: CryptoWord, b: CryptoWord) -> CryptoWord {
    constant_time_msb_w(a ^ ((a ^ b) | (a.wrapping_sub(b) ^ a)))
}

/// constant_time_lt_8: constant_time_lt_w as an 8-bit mask.
#[inline(always)]
pub fn constant_time_lt_8(a: CryptoWord, b: CryptoWord) -> u8 {
    constant_time_lt_w(a, b) as u8
}

/// constant_time_ge_w: whether `a >= b`.
#[inline(always)]
pub fn constant_time_ge_w(a: CryptoWord, b: CryptoWord) -> CryptoWord {
    !constant_time_lt_w(a, b)
}

/// constant_time_ge_8: constant_time_ge_w as an 8-bit mask.
#[inline(always)]
pub fn constant_time_ge_8(a: CryptoWord, b: CryptoWord) -> u8 {
    constant_time_ge_w(a, b) as u8
}

/// constant_time_is_zero_w: whether `a` is zero.
#[inline(always)]
pub fn constant_time_is_zero_w(a: CryptoWord) -> CryptoWord {
    constant_time_msb_w(!a & a.wrapping_sub(1))
}

/// constant_time_eq_w: whether `a == b`.
#[inline(always)]
pub fn constant_time_eq_w(a: CryptoWord, b: CryptoWord) -> CryptoWord {
    constant_time_is_zero_w(a ^ b)
}

/// constant_time_eq_8: constant_time_eq_w as an 8-bit mask.
#[inline(always)]
pub fn constant_time_eq_8(a: CryptoWord, b: CryptoWord) -> u8 {
    constant_time_eq_w(a, b) as u8
}

/// constant_time_eq_int: constant_time_eq_w over ints.
#[inline(always)]
pub fn constant_time_eq_int(a: i32, b: i32) -> CryptoWord {
    constant_time_eq_w(a as CryptoWord, b as CryptoWord)
}

/// constant_time_eq_int_8: whether `a == b`, as an 8-bit mask.
#[inline(always)]
pub fn constant_time_eq_int_8(a: i32, b: i32) -> u8 {
    constant_time_is_zero_w((a as CryptoWord) ^ (b as CryptoWord)) as u8
}

/// constant_time_select_w: `a` where `mask` is all ones and `b` where it is zero. The mask goes through the
/// barrier, so the compiler does not turn the select into a branch.
#[inline(always)]
pub fn constant_time_select_w(mask: CryptoWord, a: CryptoWord, b: CryptoWord) -> CryptoWord {
    let mask = value_barrier_w(mask);
    (mask & a) | (!mask & b)
}

/// constant_time_select_int: constant_time_select_w over ints.
#[inline(always)]
pub fn constant_time_select_int(mask: CryptoWord, a: i32, b: i32) -> i32 {
    constant_time_select_w(mask, a as CryptoWord, b as CryptoWord) as i32
}

/// constant_time_select_32: constant_time_select_w over 32-bit values.
#[inline(always)]
pub fn constant_time_select_32(mask: CryptoWord, a: u32, b: u32) -> u32 {
    constant_time_select_w(mask, a as CryptoWord, b as CryptoWord) as u32
}

/// constant_time_select_8: `a` where `mask` is all ones and `b` where it is zero. The mask goes through the
/// barrier as a word, then narrows.
#[inline(always)]
pub fn constant_time_select_8(mask: CryptoWord, a: u8, b: u8) -> u8 {
    let m = value_barrier_w(mask) as u8;
    (m & a) | (!m & b)
}

/// constant_time_conditional_memxor: xors `src` into `dst` if `mask` is all ones, and leaves `dst` as it is
/// if `mask` is zero. The mask is applied without a value barrier, as BoringSSL's vector loop applies it to
/// every whole 32 bytes on GCC and Clang; a barrier per call costs X25519's table select a few percent.
pub fn constant_time_conditional_memxor(dst: &mut [u8], src: &[u8], mask: CryptoWord) {
    debug_assert_eq!(dst.len(), src.len(), "the two ranges are the same length");
    let mask = mask as u8;
    for (d, s) in dst.iter_mut().zip(src) {
        *d ^= mask & s;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The masks over the boundary cases of each comparison, and the select they feed.
    #[test]
    fn constant_time_primitives() {
        let t = CryptoWord::MAX;
        for (a, b, lt) in [
            (0, 0, 0),
            (0, 1, t),
            (1, 0, 0),
            (t, 0, 0),
            (0, t, t),
            (t - 1, t, t),
        ] {
            assert_eq!(constant_time_lt_w(a, b), lt, "{a} < {b}");
        }
        assert_eq!(constant_time_is_zero_w(0), t);
        assert_eq!(constant_time_is_zero_w(1 << (CryptoWord::BITS - 1)), 0);
        assert_eq!(constant_time_eq_w(t, t), t);
        assert_eq!(constant_time_eq_w(t, t - 1), 0);
        assert_eq!((constant_time_ge_w(1, 1), constant_time_ge_w(0, 1)), (t, 0));
        assert_eq!(
            (constant_time_lt_8(0, t), constant_time_ge_8(0, t)),
            (0xff, 0)
        );
        assert_eq!(
            (constant_time_eq_8(3, 3), constant_time_eq_int(-1, 1)),
            (0xff, 0)
        );
        assert_eq!(constant_time_select_w(t, 5, 7), 5);
        assert_eq!(constant_time_select_int(0, -1, 1), 1);
        assert_eq!(constant_time_select_int(t, -1, 1), -1);
        assert_eq!(constant_time_eq_int_8(-1, -1), 0xff);
        assert_eq!(constant_time_eq_int_8(0, 1), 0);
        assert_eq!(constant_time_select_8(t, 1, 2), 1);
        assert_eq!(constant_time_select_8(0, 1, 2), 2);
        assert_eq!(constant_time_select_32(t, 1 << 31, 2), 1 << 31);
        assert_eq!(constant_time_select_32(0, 1 << 31, 2), 2);
    }
}
