//! crypto/fipsmodule/sha/asm/sha1-x86_64.pl's SHA-1 block functions as core::arch intrinsics, instruction for
//! instruction with the perlasm output BoringSSL builds ($shaext=1): the Intel SHA extensions path. The
//! perlasm's software pipelining (loading the next block during the last rounds) and its prefetch hint are
//! scheduling, left to the compiler.

use core::arch::x86_64::{
    __m128i, __m256i, _mm_add_epi32, _mm_alignr_epi8, _mm_cvtsi128_si32, _mm_cvtsi128_si64,
    _mm_or_si128, _mm_set_epi32, _mm_set_epi64x, _mm_set1_epi32, _mm_setzero_si128,
    _mm_sha1msg1_epu32, _mm_sha1msg2_epu32, _mm_sha1nexte_epu32, _mm_sha1rnds4_epu32,
    _mm_shuffle_epi8, _mm_shuffle_epi32, _mm_slli_epi32, _mm_slli_si128, _mm_srli_epi32,
    _mm_srli_si128, _mm_unpackhi_epi64, _mm_unpacklo_epi64, _mm_xor_si128, _mm256_add_epi32,
    _mm256_alignr_epi8, _mm256_castsi256_si128, _mm256_extracti128_si256, _mm256_or_si256,
    _mm256_set_epi32, _mm256_set_m128i, _mm256_set1_epi32, _mm256_setzero_si256,
    _mm256_shuffle_epi8, _mm256_slli_epi32, _mm256_slli_si256, _mm256_srli_epi32,
    _mm256_srli_si256, _mm256_xor_si256,
};

use crate::crypto::fipsmodule::sha::sha1::SHA_CBLOCK;

/// movdqu of 16 bytes, without a raw pointer: the compiler emits the one unaligned load.
#[inline]
#[target_feature(enable = "sse2")]
fn loadu(bytes: &[u8; 16]) -> __m128i {
    let v = u128::from_le_bytes(*bytes);
    _mm_set_epi64x((v >> 64) as i64, v as i64)
}

/// sha1_block_data_order_hw (the shaext path): A to D in one register with A in the high word, E in the high
/// word of another, four rounds per sha1rnds4 and the schedule in four registers with sha1msg1 and sha1msg2.
#[target_feature(enable = "sha,sse2,ssse3")]
pub fn sha1_block_data_order_hw(state: &mut [u32; 5], blocks: &[[u8; SHA_CBLOCK]]) {
    // K_XX_XX+0xa0, the byte-n-word swap: the 16 bytes in reverse order.
    let bswap = _mm_set_epi64x(0x0001020304050607, 0x08090a0b0c0d0e0f);
    // movdqu of A to D: two words a 64-bit lane, which the compiler emits as one load.
    let lo = u64::from(state[0]) | (u64::from(state[1]) << 32);
    let hi = u64::from(state[2]) | (u64::from(state[3]) << 32);
    let mut abcd = _mm_set_epi64x(hi as i64, lo as i64);
    let mut e = _mm_set_epi32(0, 0, 0, state[4] as i32);
    abcd = _mm_shuffle_epi32::<0b00011011>(abcd); // flip word order
    e = _mm_shuffle_epi32::<0b00011011>(e); // flip word order
    let mut e_save = e;

    for block in blocks {
        let m = block.as_chunks::<16>().0;
        let mut msg = [
            _mm_shuffle_epi8(loadu(&m[0]), bswap),
            _mm_shuffle_epi8(loadu(&m[1]), bswap),
            _mm_shuffle_epi8(loadu(&m[2]), bswap),
            _mm_shuffle_epi8(loadu(&m[3]), bswap),
        ];
        e = _mm_add_epi32(e, msg[0]);
        let abcd_save = abcd;
        let mut e_: __m128i;

        // One iteration of the perlasm's loop over i = 0, 2, ..., 14: eight rounds, @MSG rotated by two after.
        macro_rules! pair {
            ($f0:literal, $f1:literal, $m0:literal, $m1:literal, $m2:literal, $m3:literal) => {
                msg[$m0] = _mm_sha1msg1_epu32(msg[$m0], msg[$m1]);
                e_ = abcd;
                abcd = _mm_sha1rnds4_epu32::<$f0>(abcd, e);
                e_ = _mm_sha1nexte_epu32(e_, msg[$m1]);
                msg[$m0] = _mm_xor_si128(msg[$m0], msg[$m2]);
                msg[$m1] = _mm_sha1msg1_epu32(msg[$m1], msg[$m2]);
                msg[$m0] = _mm_sha1msg2_epu32(msg[$m0], msg[$m3]);

                e = abcd;
                abcd = _mm_sha1rnds4_epu32::<$f1>(abcd, e_);
                e = _mm_sha1nexte_epu32(e, msg[$m2]);
                msg[$m1] = _mm_xor_si128(msg[$m1], msg[$m3]);
                msg[$m1] = _mm_sha1msg2_epu32(msg[$m1], msg[$m0]);
            };
        }
        pair!(0, 0, 0, 1, 2, 3); // rounds 0-7
        pair!(0, 0, 2, 3, 0, 1); // rounds 8-15
        pair!(0, 1, 0, 1, 2, 3); // rounds 16-23
        pair!(1, 1, 2, 3, 0, 1); // rounds 24-31
        pair!(1, 1, 0, 1, 2, 3); // rounds 32-39
        pair!(2, 2, 2, 3, 0, 1); // rounds 40-47
        pair!(2, 2, 0, 1, 2, 3); // rounds 48-55
        pair!(2, 3, 2, 3, 0, 1); // rounds 56-63

        e_ = abcd;
        abcd = _mm_sha1rnds4_epu32::<3>(abcd, e); // rounds 64-67
        e_ = _mm_sha1nexte_epu32(e_, msg[1]);

        e = abcd;
        abcd = _mm_sha1rnds4_epu32::<3>(abcd, e_); // rounds 68-71
        e = _mm_sha1nexte_epu32(e, msg[2]);

        e_ = abcd;
        abcd = _mm_sha1rnds4_epu32::<3>(abcd, e); // rounds 72-75
        e_ = _mm_sha1nexte_epu32(e_, msg[3]);

        e = abcd;
        abcd = _mm_sha1rnds4_epu32::<3>(abcd, e_); // rounds 76-79
        e = _mm_sha1nexte_epu32(e, e_save);

        abcd = _mm_add_epi32(abcd, abcd_save);
        e_save = e;
    }

    abcd = _mm_shuffle_epi32::<0b00011011>(abcd);
    e = _mm_shuffle_epi32::<0b00011011>(e);
    let lo = _mm_cvtsi128_si64(abcd) as u64;
    let hi = _mm_cvtsi128_si64(_mm_unpackhi_epi64(abcd, abcd)) as u64;
    *state = [
        lo as u32,
        (lo >> 32) as u32,
        hi as u32,
        (hi >> 32) as u32,
        _mm_cvtsi128_si32(e) as u32,
    ];
}

/// One K_XX_XX row: K for rounds 20i to 20i+19 in every word.
#[inline]
#[target_feature(enable = "sse2")]
fn k_xx_xx(i: usize) -> __m128i {
    _mm_set1_epi32([0x5a827999u32, 0x6ed9eba1, 0x8f1bbcdc, 0xca62c1d6][i] as i32)
}

/// movdqa of a register of four words to the rounds' stack slots.
#[inline]
#[target_feature(enable = "sse2")]
fn store4(out: &mut [u32], v: __m128i) {
    let lo = _mm_cvtsi128_si64(v) as u64;
    let hi = _mm_cvtsi128_si64(_mm_unpackhi_epi64(v, v)) as u64;
    out.copy_from_slice(&[lo as u32, (lo >> 32) as u32, hi as u32, (hi >> 32) as u32]);
}

// body_00_19, body_20_39 and body_40_59: one round, the schedule word and its constant already summed in `w`.
macro_rules! r00_19 {
    ($w:expr, $a:ident, $b:ident, $c:ident, $d:ident, $e:ident) => {
        $e = $e
            .wrapping_add($w)
            .wrapping_add($a.rotate_left(5))
            .wrapping_add((($c ^ $d) & $b) ^ $d);
        $b = $b.rotate_right(2);
    };
}
macro_rules! r20_39 {
    ($w:expr, $a:ident, $b:ident, $c:ident, $d:ident, $e:ident) => {
        $e = $e
            .wrapping_add($w)
            .wrapping_add($a.rotate_left(5))
            .wrapping_add($b ^ $c ^ $d);
        $b = $b.rotate_right(2);
    };
}
macro_rules! r40_59 {
    ($w:expr, $a:ident, $b:ident, $c:ident, $d:ident, $e:ident) => {
        $e = $e
            .wrapping_add($w)
            .wrapping_add($a.rotate_left(5))
            .wrapping_add((($b ^ $c) & ($c ^ $d)) ^ $c);
        $b = $b.rotate_right(2);
    };
}
macro_rules! r60_79 {
    ($w:expr, $a:ident, $b:ident, $c:ident, $d:ident, $e:ident) => {
        r20_39!($w, $a, $b, $c, $d, $e);
    };
}

/// Xupdate_ssse3_16_31: W[t..t+3] from X[-4..-1] (W[t-16..t-1]): rotl1(W[t-16] ^ W[t-14] ^ W[t-8] ^ W[t-3]),
/// the last word's W[t] term, missing from the vector, then folded in as rotl2 of the first word's input.
#[inline]
#[target_feature(enable = "ssse3")]
fn xupdate_ssse3_16_31(xm4: __m128i, xm3: __m128i, xm2: __m128i, xm1: __m128i) -> __m128i {
    let mut x0 = _mm_shuffle_epi32::<0xee>(xm4);
    let mut tx0 = xm1;
    x0 = _mm_unpacklo_epi64(x0, xm3); // compose "X[-14]" in "X[0]"
    tx0 = _mm_srli_si128::<4>(tx0); // "X[-3]", 3 dwords
    x0 = _mm_xor_si128(x0, xm4); // "X[0]"^="X[-16]"
    tx0 = _mm_xor_si128(tx0, xm2); // "X[-3]"^"X[-8]"
    x0 = _mm_xor_si128(x0, tx0); // "X[0]"^="X[-3]"^"X[-8]"
    let mut tx2 = x0;
    tx0 = x0;
    tx2 = _mm_slli_si128::<12>(tx2); // "X[0]"<<96, extract one dword
    x0 = _mm_add_epi32(x0, x0);
    tx0 = _mm_srli_epi32::<31>(tx0);
    let mut tx1 = tx2;
    tx2 = _mm_srli_epi32::<30>(tx2);
    x0 = _mm_or_si128(x0, tx0); // "X[0]"<<<=1
    tx1 = _mm_slli_epi32::<2>(tx1);
    x0 = _mm_xor_si128(x0, tx2);
    _mm_xor_si128(x0, tx1) // "X[0]"^=("X[0]">>96)<<<2
}

/// Xupdate_ssse3_32_79: W[t..t+3] = rotl2(W[t-32] ^ W[t-28] ^ W[t-16] ^ W[t-6]), from X[-8], X[-7], X[-4],
/// X[-2] and X[-1].
#[inline]
#[target_feature(enable = "ssse3")]
fn xupdate_ssse3_32_79(
    xm8: __m128i,
    xm7: __m128i,
    xm4: __m128i,
    xm2: __m128i,
    xm1: __m128i,
) -> __m128i {
    let mut x0 = _mm_xor_si128(xm8, xm4); // "X[0]"="X[-32]"^"X[-16]"
    let mut tx0 = _mm_unpacklo_epi64(_mm_shuffle_epi32::<0xee>(xm2), xm1); // compose "X[-6]"
    x0 = _mm_xor_si128(x0, xm7); // "X[0]"^="X[-28]"
    x0 = _mm_xor_si128(x0, tx0); // "X[0]"^="X[-6]"
    tx0 = x0;
    x0 = _mm_slli_epi32::<2>(x0);
    tx0 = _mm_srli_epi32::<30>(tx0);
    _mm_or_si128(x0, tx0) // "X[0]"<<<=2
}

/// Xupdate_avx_16_31: the SSSE3 step in three-operand form, composing X[-14] with vpalignr.
#[inline]
#[target_feature(enable = "avx")]
fn xupdate_avx_16_31(xm4: __m128i, xm3: __m128i, xm2: __m128i, xm1: __m128i) -> __m128i {
    let mut x0 = _mm_alignr_epi8::<8>(xm3, xm4); // compose "X[-14]" in "X[0]"
    let mut tx0 = _mm_srli_si128::<4>(xm1); // "X[-3]", 3 dwords
    x0 = _mm_xor_si128(x0, xm4); // "X[0]"^="X[-16]"
    tx0 = _mm_xor_si128(tx0, xm2); // "X[-3]"^"X[-8]"
    x0 = _mm_xor_si128(x0, tx0); // "X[0]"^="X[-3]"^"X[-8]"
    tx0 = _mm_srli_epi32::<31>(x0);
    let mut tx2 = _mm_slli_si128::<12>(x0); // "X[0]"<<96, extract one dword
    x0 = _mm_add_epi32(x0, x0);
    let tx1 = _mm_srli_epi32::<30>(tx2);
    x0 = _mm_or_si128(x0, tx0); // "X[0]"<<<=1
    tx2 = _mm_slli_epi32::<2>(tx2);
    x0 = _mm_xor_si128(x0, tx1);
    _mm_xor_si128(x0, tx2) // "X[0]"^=("X[0]">>96)<<<2
}

/// Xupdate_avx_32_79: the SSSE3 step in three-operand form, composing X[-6] with vpalignr.
#[inline]
#[target_feature(enable = "avx")]
fn xupdate_avx_32_79(
    xm8: __m128i,
    xm7: __m128i,
    xm4: __m128i,
    xm2: __m128i,
    xm1: __m128i,
) -> __m128i {
    let mut tx0 = _mm_alignr_epi8::<8>(xm1, xm2); // compose "X[-6]"
    let mut x0 = _mm_xor_si128(xm8, xm4); // "X[0]"="X[-32]"^"X[-16]"
    x0 = _mm_xor_si128(x0, xm7); // "X[0]"^="X[-28]"
    x0 = _mm_xor_si128(x0, tx0); // "X[0]"^="X[-6]"
    tx0 = _mm_srli_epi32::<30>(x0);
    x0 = _mm_slli_epi32::<2>(x0);
    _mm_or_si128(x0, tx0) // "X[0]"<<<=2
}

/// sha1_block_data_order_ssse3: the schedule four words a register in a ring of eight, each four summed
/// with their round constant into the stack slots the scalar rounds read; rounds 0-63 interleave with the
/// schedule of words 16-79, rounds 64-79 read the last slots.
#[target_feature(enable = "ssse3")]
pub fn sha1_block_data_order_ssse3(state: &mut [u32; 5], blocks: &[[u8; SHA_CBLOCK]]) {
    // K_XX_XX+0x80, the byte swap within each word.
    let bswap = _mm_set_epi32(0x0c0d0e0f, 0x08090a0b, 0x04050607, 0x00010203);
    for block in blocks {
        let m = block.as_chunks::<16>().0;
        let mut v = [_mm_setzero_si128(); 8];
        let mut w = [0u32; 16];
        for (i, m) in m.iter().enumerate() {
            v[i] = _mm_shuffle_epi8(loadu(m), bswap);
            store4(&mut w[4 * i..4 * i + 4], _mm_add_epi32(v[i], k_xx_xx(0)));
        }
        let [mut a, mut b, mut c, mut d, mut e] = *state;
        {
            v[4] = xupdate_ssse3_16_31(v[0], v[1], v[2], v[3]);
            r00_19!(w[0], a, b, c, d, e);
            r00_19!(w[1], e, a, b, c, d);
            r00_19!(w[2], d, e, a, b, c);
            r00_19!(w[3], c, d, e, a, b);
            store4(&mut w[0..4], _mm_add_epi32(v[4], k_xx_xx(0)));
            v[5] = xupdate_ssse3_16_31(v[1], v[2], v[3], v[4]);
            r00_19!(w[4], b, c, d, e, a);
            r00_19!(w[5], a, b, c, d, e);
            r00_19!(w[6], e, a, b, c, d);
            r00_19!(w[7], d, e, a, b, c);
            store4(&mut w[4..8], _mm_add_epi32(v[5], k_xx_xx(1)));
            v[6] = xupdate_ssse3_16_31(v[2], v[3], v[4], v[5]);
            r00_19!(w[8], c, d, e, a, b);
            r00_19!(w[9], b, c, d, e, a);
            r00_19!(w[10], a, b, c, d, e);
            r00_19!(w[11], e, a, b, c, d);
            store4(&mut w[8..12], _mm_add_epi32(v[6], k_xx_xx(1)));
            v[7] = xupdate_ssse3_16_31(v[3], v[4], v[5], v[6]);
            r00_19!(w[12], d, e, a, b, c);
            r00_19!(w[13], c, d, e, a, b);
            r00_19!(w[14], b, c, d, e, a);
            r00_19!(w[15], a, b, c, d, e);
            store4(&mut w[12..16], _mm_add_epi32(v[7], k_xx_xx(1)));
            v[0] = xupdate_ssse3_32_79(v[0], v[1], v[4], v[6], v[7]);
            r00_19!(w[0], e, a, b, c, d);
            r00_19!(w[1], d, e, a, b, c);
            r00_19!(w[2], c, d, e, a, b);
            r00_19!(w[3], b, c, d, e, a);
            store4(&mut w[0..4], _mm_add_epi32(v[0], k_xx_xx(1)));
            v[1] = xupdate_ssse3_32_79(v[1], v[2], v[5], v[7], v[0]);
            r20_39!(w[4], a, b, c, d, e);
            r20_39!(w[5], e, a, b, c, d);
            r20_39!(w[6], d, e, a, b, c);
            r20_39!(w[7], c, d, e, a, b);
            store4(&mut w[4..8], _mm_add_epi32(v[1], k_xx_xx(1)));
            v[2] = xupdate_ssse3_32_79(v[2], v[3], v[6], v[0], v[1]);
            r20_39!(w[8], b, c, d, e, a);
            r20_39!(w[9], a, b, c, d, e);
            r20_39!(w[10], e, a, b, c, d);
            r20_39!(w[11], d, e, a, b, c);
            store4(&mut w[8..12], _mm_add_epi32(v[2], k_xx_xx(2)));
            v[3] = xupdate_ssse3_32_79(v[3], v[4], v[7], v[1], v[2]);
            r20_39!(w[12], c, d, e, a, b);
            r20_39!(w[13], b, c, d, e, a);
            r20_39!(w[14], a, b, c, d, e);
            r20_39!(w[15], e, a, b, c, d);
            store4(&mut w[12..16], _mm_add_epi32(v[3], k_xx_xx(2)));
            v[4] = xupdate_ssse3_32_79(v[4], v[5], v[0], v[2], v[3]);
            r20_39!(w[0], d, e, a, b, c);
            r20_39!(w[1], c, d, e, a, b);
            r20_39!(w[2], b, c, d, e, a);
            r20_39!(w[3], a, b, c, d, e);
            store4(&mut w[0..4], _mm_add_epi32(v[4], k_xx_xx(2)));
            v[5] = xupdate_ssse3_32_79(v[5], v[6], v[1], v[3], v[4]);
            r20_39!(w[4], e, a, b, c, d);
            r20_39!(w[5], d, e, a, b, c);
            r20_39!(w[6], c, d, e, a, b);
            r20_39!(w[7], b, c, d, e, a);
            store4(&mut w[4..8], _mm_add_epi32(v[5], k_xx_xx(2)));
            v[6] = xupdate_ssse3_32_79(v[6], v[7], v[2], v[4], v[5]);
            r40_59!(w[8], a, b, c, d, e);
            r40_59!(w[9], e, a, b, c, d);
            r40_59!(w[10], d, e, a, b, c);
            r40_59!(w[11], c, d, e, a, b);
            store4(&mut w[8..12], _mm_add_epi32(v[6], k_xx_xx(2)));
            v[7] = xupdate_ssse3_32_79(v[7], v[0], v[3], v[5], v[6]);
            r40_59!(w[12], b, c, d, e, a);
            r40_59!(w[13], a, b, c, d, e);
            r40_59!(w[14], e, a, b, c, d);
            r40_59!(w[15], d, e, a, b, c);
            store4(&mut w[12..16], _mm_add_epi32(v[7], k_xx_xx(3)));
            v[0] = xupdate_ssse3_32_79(v[0], v[1], v[4], v[6], v[7]);
            r40_59!(w[0], c, d, e, a, b);
            r40_59!(w[1], b, c, d, e, a);
            r40_59!(w[2], a, b, c, d, e);
            r40_59!(w[3], e, a, b, c, d);
            store4(&mut w[0..4], _mm_add_epi32(v[0], k_xx_xx(3)));
            v[1] = xupdate_ssse3_32_79(v[1], v[2], v[5], v[7], v[0]);
            r40_59!(w[4], d, e, a, b, c);
            r40_59!(w[5], c, d, e, a, b);
            r40_59!(w[6], b, c, d, e, a);
            r40_59!(w[7], a, b, c, d, e);
            store4(&mut w[4..8], _mm_add_epi32(v[1], k_xx_xx(3)));
            v[2] = xupdate_ssse3_32_79(v[2], v[3], v[6], v[0], v[1]);
            r40_59!(w[8], e, a, b, c, d);
            r40_59!(w[9], d, e, a, b, c);
            r40_59!(w[10], c, d, e, a, b);
            r40_59!(w[11], b, c, d, e, a);
            store4(&mut w[8..12], _mm_add_epi32(v[2], k_xx_xx(3)));
            v[3] = xupdate_ssse3_32_79(v[3], v[4], v[7], v[1], v[2]);
            r60_79!(w[12], a, b, c, d, e);
            r60_79!(w[13], e, a, b, c, d);
            r60_79!(w[14], d, e, a, b, c);
            r60_79!(w[15], c, d, e, a, b);
            store4(&mut w[12..16], _mm_add_epi32(v[3], k_xx_xx(3)));
            r60_79!(w[0], b, c, d, e, a);
            r60_79!(w[1], a, b, c, d, e);
            r60_79!(w[2], e, a, b, c, d);
            r60_79!(w[3], d, e, a, b, c);
            r60_79!(w[4], c, d, e, a, b);
            r60_79!(w[5], b, c, d, e, a);
            r60_79!(w[6], a, b, c, d, e);
            r60_79!(w[7], e, a, b, c, d);
            r60_79!(w[8], d, e, a, b, c);
            r60_79!(w[9], c, d, e, a, b);
            r60_79!(w[10], b, c, d, e, a);
            r60_79!(w[11], a, b, c, d, e);
            r60_79!(w[12], e, a, b, c, d);
            r60_79!(w[13], d, e, a, b, c);
            r60_79!(w[14], c, d, e, a, b);
            r60_79!(w[15], b, c, d, e, a);
        }
        for (s, x) in state.iter_mut().zip([a, b, c, d, e]) {
            *s = s.wrapping_add(x);
        }
    }
}

/// sha1_block_data_order_avx: the SSSE3 path's structure with the AVX schedule steps.
#[target_feature(enable = "avx")]
pub fn sha1_block_data_order_avx(state: &mut [u32; 5], blocks: &[[u8; SHA_CBLOCK]]) {
    // K_XX_XX+0x80, the byte swap within each word.
    let bswap = _mm_set_epi32(0x0c0d0e0f, 0x08090a0b, 0x04050607, 0x00010203);
    for block in blocks {
        let m = block.as_chunks::<16>().0;
        let mut v = [_mm_setzero_si128(); 8];
        let mut w = [0u32; 16];
        for (i, m) in m.iter().enumerate() {
            v[i] = _mm_shuffle_epi8(loadu(m), bswap);
            store4(&mut w[4 * i..4 * i + 4], _mm_add_epi32(v[i], k_xx_xx(0)));
        }
        let [mut a, mut b, mut c, mut d, mut e] = *state;
        {
            v[4] = xupdate_avx_16_31(v[0], v[1], v[2], v[3]);
            r00_19!(w[0], a, b, c, d, e);
            r00_19!(w[1], e, a, b, c, d);
            r00_19!(w[2], d, e, a, b, c);
            r00_19!(w[3], c, d, e, a, b);
            store4(&mut w[0..4], _mm_add_epi32(v[4], k_xx_xx(0)));
            v[5] = xupdate_avx_16_31(v[1], v[2], v[3], v[4]);
            r00_19!(w[4], b, c, d, e, a);
            r00_19!(w[5], a, b, c, d, e);
            r00_19!(w[6], e, a, b, c, d);
            r00_19!(w[7], d, e, a, b, c);
            store4(&mut w[4..8], _mm_add_epi32(v[5], k_xx_xx(1)));
            v[6] = xupdate_avx_16_31(v[2], v[3], v[4], v[5]);
            r00_19!(w[8], c, d, e, a, b);
            r00_19!(w[9], b, c, d, e, a);
            r00_19!(w[10], a, b, c, d, e);
            r00_19!(w[11], e, a, b, c, d);
            store4(&mut w[8..12], _mm_add_epi32(v[6], k_xx_xx(1)));
            v[7] = xupdate_avx_16_31(v[3], v[4], v[5], v[6]);
            r00_19!(w[12], d, e, a, b, c);
            r00_19!(w[13], c, d, e, a, b);
            r00_19!(w[14], b, c, d, e, a);
            r00_19!(w[15], a, b, c, d, e);
            store4(&mut w[12..16], _mm_add_epi32(v[7], k_xx_xx(1)));
            v[0] = xupdate_avx_32_79(v[0], v[1], v[4], v[6], v[7]);
            r00_19!(w[0], e, a, b, c, d);
            r00_19!(w[1], d, e, a, b, c);
            r00_19!(w[2], c, d, e, a, b);
            r00_19!(w[3], b, c, d, e, a);
            store4(&mut w[0..4], _mm_add_epi32(v[0], k_xx_xx(1)));
            v[1] = xupdate_avx_32_79(v[1], v[2], v[5], v[7], v[0]);
            r20_39!(w[4], a, b, c, d, e);
            r20_39!(w[5], e, a, b, c, d);
            r20_39!(w[6], d, e, a, b, c);
            r20_39!(w[7], c, d, e, a, b);
            store4(&mut w[4..8], _mm_add_epi32(v[1], k_xx_xx(1)));
            v[2] = xupdate_avx_32_79(v[2], v[3], v[6], v[0], v[1]);
            r20_39!(w[8], b, c, d, e, a);
            r20_39!(w[9], a, b, c, d, e);
            r20_39!(w[10], e, a, b, c, d);
            r20_39!(w[11], d, e, a, b, c);
            store4(&mut w[8..12], _mm_add_epi32(v[2], k_xx_xx(2)));
            v[3] = xupdate_avx_32_79(v[3], v[4], v[7], v[1], v[2]);
            r20_39!(w[12], c, d, e, a, b);
            r20_39!(w[13], b, c, d, e, a);
            r20_39!(w[14], a, b, c, d, e);
            r20_39!(w[15], e, a, b, c, d);
            store4(&mut w[12..16], _mm_add_epi32(v[3], k_xx_xx(2)));
            v[4] = xupdate_avx_32_79(v[4], v[5], v[0], v[2], v[3]);
            r20_39!(w[0], d, e, a, b, c);
            r20_39!(w[1], c, d, e, a, b);
            r20_39!(w[2], b, c, d, e, a);
            r20_39!(w[3], a, b, c, d, e);
            store4(&mut w[0..4], _mm_add_epi32(v[4], k_xx_xx(2)));
            v[5] = xupdate_avx_32_79(v[5], v[6], v[1], v[3], v[4]);
            r20_39!(w[4], e, a, b, c, d);
            r20_39!(w[5], d, e, a, b, c);
            r20_39!(w[6], c, d, e, a, b);
            r20_39!(w[7], b, c, d, e, a);
            store4(&mut w[4..8], _mm_add_epi32(v[5], k_xx_xx(2)));
            v[6] = xupdate_avx_32_79(v[6], v[7], v[2], v[4], v[5]);
            r40_59!(w[8], a, b, c, d, e);
            r40_59!(w[9], e, a, b, c, d);
            r40_59!(w[10], d, e, a, b, c);
            r40_59!(w[11], c, d, e, a, b);
            store4(&mut w[8..12], _mm_add_epi32(v[6], k_xx_xx(2)));
            v[7] = xupdate_avx_32_79(v[7], v[0], v[3], v[5], v[6]);
            r40_59!(w[12], b, c, d, e, a);
            r40_59!(w[13], a, b, c, d, e);
            r40_59!(w[14], e, a, b, c, d);
            r40_59!(w[15], d, e, a, b, c);
            store4(&mut w[12..16], _mm_add_epi32(v[7], k_xx_xx(3)));
            v[0] = xupdate_avx_32_79(v[0], v[1], v[4], v[6], v[7]);
            r40_59!(w[0], c, d, e, a, b);
            r40_59!(w[1], b, c, d, e, a);
            r40_59!(w[2], a, b, c, d, e);
            r40_59!(w[3], e, a, b, c, d);
            store4(&mut w[0..4], _mm_add_epi32(v[0], k_xx_xx(3)));
            v[1] = xupdate_avx_32_79(v[1], v[2], v[5], v[7], v[0]);
            r40_59!(w[4], d, e, a, b, c);
            r40_59!(w[5], c, d, e, a, b);
            r40_59!(w[6], b, c, d, e, a);
            r40_59!(w[7], a, b, c, d, e);
            store4(&mut w[4..8], _mm_add_epi32(v[1], k_xx_xx(3)));
            v[2] = xupdate_avx_32_79(v[2], v[3], v[6], v[0], v[1]);
            r40_59!(w[8], e, a, b, c, d);
            r40_59!(w[9], d, e, a, b, c);
            r40_59!(w[10], c, d, e, a, b);
            r40_59!(w[11], b, c, d, e, a);
            store4(&mut w[8..12], _mm_add_epi32(v[2], k_xx_xx(3)));
            v[3] = xupdate_avx_32_79(v[3], v[4], v[7], v[1], v[2]);
            r60_79!(w[12], a, b, c, d, e);
            r60_79!(w[13], e, a, b, c, d);
            r60_79!(w[14], d, e, a, b, c);
            r60_79!(w[15], c, d, e, a, b);
            store4(&mut w[12..16], _mm_add_epi32(v[3], k_xx_xx(3)));
            r60_79!(w[0], b, c, d, e, a);
            r60_79!(w[1], a, b, c, d, e);
            r60_79!(w[2], e, a, b, c, d);
            r60_79!(w[3], d, e, a, b, c);
            r60_79!(w[4], c, d, e, a, b);
            r60_79!(w[5], b, c, d, e, a);
            r60_79!(w[6], a, b, c, d, e);
            r60_79!(w[7], e, a, b, c, d);
            r60_79!(w[8], d, e, a, b, c);
            r60_79!(w[9], c, d, e, a, b);
            r60_79!(w[10], b, c, d, e, a);
            r60_79!(w[11], a, b, c, d, e);
            r60_79!(w[12], e, a, b, c, d);
            r60_79!(w[13], d, e, a, b, c);
            r60_79!(w[14], c, d, e, a, b);
            r60_79!(w[15], b, c, d, e, a);
        }
        for (s, x) in state.iter_mut().zip([a, b, c, d, e]) {
            *s = s.wrapping_add(x);
        }
    }
}

/// One K_XX_XX row in both lanes: K for rounds 20i to 20i+19 in every word.
#[inline]
#[target_feature(enable = "avx2")]
fn k_xx_xx_avx2(i: usize) -> __m256i {
    _mm256_set1_epi32([0x5a827999u32, 0x6ed9eba1, 0x8f1bbcdc, 0xca62c1d6][i] as i32)
}

/// Xupdate_avx2_16_31: the AVX step on both lanes, each lane one block's schedule.
#[inline]
#[target_feature(enable = "avx2")]
fn xupdate_avx2_16_31(xm4: __m256i, xm3: __m256i, xm2: __m256i, xm1: __m256i) -> __m256i {
    let mut x0 = _mm256_alignr_epi8::<8>(xm3, xm4); // compose "X[-14]" in "X[0]"
    let mut tx0 = _mm256_srli_si256::<4>(xm1); // "X[-3]", 3 dwords
    x0 = _mm256_xor_si256(x0, xm4); // "X[0]"^="X[-16]"
    tx0 = _mm256_xor_si256(tx0, xm2); // "X[-3]"^"X[-8]"
    x0 = _mm256_xor_si256(x0, tx0); // "X[0]"^="X[-3]"^"X[-8]"
    tx0 = _mm256_srli_epi32::<31>(x0);
    let mut tx2 = _mm256_slli_si256::<12>(x0); // "X[0]"<<96, extract one dword
    x0 = _mm256_add_epi32(x0, x0);
    let tx1 = _mm256_srli_epi32::<30>(tx2);
    x0 = _mm256_or_si256(x0, tx0); // "X[0]"<<<=1
    tx2 = _mm256_slli_epi32::<2>(tx2);
    x0 = _mm256_xor_si256(x0, tx1);
    _mm256_xor_si256(x0, tx2) // "X[0]"^=("X[0]">>96)<<<2
}

/// Xupdate_avx2_32_79: the AVX step on both lanes.
#[inline]
#[target_feature(enable = "avx2")]
fn xupdate_avx2_32_79(
    xm8: __m256i,
    xm7: __m256i,
    xm4: __m256i,
    xm2: __m256i,
    xm1: __m256i,
) -> __m256i {
    let mut tx0 = _mm256_alignr_epi8::<8>(xm1, xm2); // compose "X[-6]"
    let mut x0 = _mm256_xor_si256(xm8, xm4); // "X[0]"="X[-32]"^"X[-16]"
    x0 = _mm256_xor_si256(x0, xm7); // "X[0]"^="X[-28]"
    x0 = _mm256_xor_si256(x0, tx0); // "X[0]"^="X[-6]"
    tx0 = _mm256_srli_epi32::<30>(x0);
    x0 = _mm256_slli_epi32::<2>(x0);
    _mm256_or_si256(x0, tx0) // "X[0]"<<<=2
}

/// The schedule word plus constant of round `r` for lane `lane`'s block: word r % 4 of that lane of w[r / 4].
#[inline]
#[target_feature(enable = "avx2")]
fn word(w: &[__m256i; 20], r: usize, lane: usize) -> u32 {
    let v = if lane == 0 {
        _mm256_castsi256_si128(w[r / 4])
    } else {
        _mm256_extracti128_si256::<1>(w[r / 4])
    };
    let q = _mm_cvtsi128_si64(if r % 4 < 2 {
        v
    } else {
        _mm_unpackhi_epi64(v, v)
    }) as u64;
    (q >> (32 * (r % 2))) as u32
}

/// sha1_block_data_order_avx2: two blocks at a time, one a lane of each 256-bit register, so one schedule
/// computation serves both; the first block's rounds interleave with the schedule of words 32-79, and the
/// second block's rounds follow. An odd last block fills both lanes, as the perlasm's "next or same block"
/// does, and its second lane's rounds are not run.
#[target_feature(enable = "avx2,bmi1,bmi2")]
pub fn sha1_block_data_order_avx2(state: &mut [u32; 5], blocks: &[[u8; SHA_CBLOCK]]) {
    // K_XX_XX+0x80, the byte swap within each word, in both lanes.
    let bswap = _mm256_set_epi32(
        0x0c0d0e0f, 0x08090a0b, 0x04050607, 0x00010203, 0x0c0d0e0f, 0x08090a0b, 0x04050607,
        0x00010203,
    );
    for pair in blocks.chunks(2) {
        let lo = pair[0].as_chunks::<16>().0;
        let hi = pair.get(1).unwrap_or(&pair[0]).as_chunks::<16>().0;
        let mut v = [_mm256_setzero_si256(); 8];
        let mut w = [_mm256_setzero_si256(); 20];
        for i in 0..4 {
            v[i] = _mm256_shuffle_epi8(_mm256_set_m128i(loadu(&hi[i]), loadu(&lo[i])), bswap);
            w[i] = _mm256_add_epi32(v[i], k_xx_xx_avx2(0));
        }
        for i in 4..8 {
            v[i] = xupdate_avx2_16_31(v[i - 4], v[i - 3], v[i - 2], v[i - 1]);
            w[i] = _mm256_add_epi32(v[i], k_xx_xx_avx2(i / 5));
        }

        let [mut a, mut b, mut c, mut d, mut e] = *state;
        {
            v[0] = xupdate_avx2_32_79(v[0], v[1], v[4], v[6], v[7]);
            w[8] = _mm256_add_epi32(v[0], k_xx_xx_avx2(1));
            r00_19!(word(&w, 0, 0), a, b, c, d, e);
            r00_19!(word(&w, 1, 0), e, a, b, c, d);
            r00_19!(word(&w, 2, 0), d, e, a, b, c);
            r00_19!(word(&w, 3, 0), c, d, e, a, b);
            r00_19!(word(&w, 4, 0), b, c, d, e, a);
            v[1] = xupdate_avx2_32_79(v[1], v[2], v[5], v[7], v[0]);
            w[9] = _mm256_add_epi32(v[1], k_xx_xx_avx2(1));
            r00_19!(word(&w, 5, 0), a, b, c, d, e);
            r00_19!(word(&w, 6, 0), e, a, b, c, d);
            r00_19!(word(&w, 7, 0), d, e, a, b, c);
            r00_19!(word(&w, 8, 0), c, d, e, a, b);
            r00_19!(word(&w, 9, 0), b, c, d, e, a);
            v[2] = xupdate_avx2_32_79(v[2], v[3], v[6], v[0], v[1]);
            w[10] = _mm256_add_epi32(v[2], k_xx_xx_avx2(2));
            r00_19!(word(&w, 10, 0), a, b, c, d, e);
            r00_19!(word(&w, 11, 0), e, a, b, c, d);
            r00_19!(word(&w, 12, 0), d, e, a, b, c);
            r00_19!(word(&w, 13, 0), c, d, e, a, b);
            r00_19!(word(&w, 14, 0), b, c, d, e, a);
            v[3] = xupdate_avx2_32_79(v[3], v[4], v[7], v[1], v[2]);
            w[11] = _mm256_add_epi32(v[3], k_xx_xx_avx2(2));
            r00_19!(word(&w, 15, 0), a, b, c, d, e);
            r00_19!(word(&w, 16, 0), e, a, b, c, d);
            r00_19!(word(&w, 17, 0), d, e, a, b, c);
            r00_19!(word(&w, 18, 0), c, d, e, a, b);
            r00_19!(word(&w, 19, 0), b, c, d, e, a);
            v[4] = xupdate_avx2_32_79(v[4], v[5], v[0], v[2], v[3]);
            w[12] = _mm256_add_epi32(v[4], k_xx_xx_avx2(2));
            r20_39!(word(&w, 20, 0), a, b, c, d, e);
            r20_39!(word(&w, 21, 0), e, a, b, c, d);
            r20_39!(word(&w, 22, 0), d, e, a, b, c);
            r20_39!(word(&w, 23, 0), c, d, e, a, b);
            r20_39!(word(&w, 24, 0), b, c, d, e, a);
            v[5] = xupdate_avx2_32_79(v[5], v[6], v[1], v[3], v[4]);
            w[13] = _mm256_add_epi32(v[5], k_xx_xx_avx2(2));
            r20_39!(word(&w, 25, 0), a, b, c, d, e);
            r20_39!(word(&w, 26, 0), e, a, b, c, d);
            r20_39!(word(&w, 27, 0), d, e, a, b, c);
            r20_39!(word(&w, 28, 0), c, d, e, a, b);
            r20_39!(word(&w, 29, 0), b, c, d, e, a);
            v[6] = xupdate_avx2_32_79(v[6], v[7], v[2], v[4], v[5]);
            w[14] = _mm256_add_epi32(v[6], k_xx_xx_avx2(2));
            r20_39!(word(&w, 30, 0), a, b, c, d, e);
            r20_39!(word(&w, 31, 0), e, a, b, c, d);
            r20_39!(word(&w, 32, 0), d, e, a, b, c);
            r20_39!(word(&w, 33, 0), c, d, e, a, b);
            r20_39!(word(&w, 34, 0), b, c, d, e, a);
            v[7] = xupdate_avx2_32_79(v[7], v[0], v[3], v[5], v[6]);
            w[15] = _mm256_add_epi32(v[7], k_xx_xx_avx2(3));
            r20_39!(word(&w, 35, 0), a, b, c, d, e);
            r20_39!(word(&w, 36, 0), e, a, b, c, d);
            r20_39!(word(&w, 37, 0), d, e, a, b, c);
            r20_39!(word(&w, 38, 0), c, d, e, a, b);
            r20_39!(word(&w, 39, 0), b, c, d, e, a);
            v[0] = xupdate_avx2_32_79(v[0], v[1], v[4], v[6], v[7]);
            w[16] = _mm256_add_epi32(v[0], k_xx_xx_avx2(3));
            r40_59!(word(&w, 40, 0), a, b, c, d, e);
            r40_59!(word(&w, 41, 0), e, a, b, c, d);
            r40_59!(word(&w, 42, 0), d, e, a, b, c);
            r40_59!(word(&w, 43, 0), c, d, e, a, b);
            r40_59!(word(&w, 44, 0), b, c, d, e, a);
            v[1] = xupdate_avx2_32_79(v[1], v[2], v[5], v[7], v[0]);
            w[17] = _mm256_add_epi32(v[1], k_xx_xx_avx2(3));
            r40_59!(word(&w, 45, 0), a, b, c, d, e);
            r40_59!(word(&w, 46, 0), e, a, b, c, d);
            r40_59!(word(&w, 47, 0), d, e, a, b, c);
            r40_59!(word(&w, 48, 0), c, d, e, a, b);
            r40_59!(word(&w, 49, 0), b, c, d, e, a);
            v[2] = xupdate_avx2_32_79(v[2], v[3], v[6], v[0], v[1]);
            w[18] = _mm256_add_epi32(v[2], k_xx_xx_avx2(3));
            r40_59!(word(&w, 50, 0), a, b, c, d, e);
            r40_59!(word(&w, 51, 0), e, a, b, c, d);
            r40_59!(word(&w, 52, 0), d, e, a, b, c);
            r40_59!(word(&w, 53, 0), c, d, e, a, b);
            r40_59!(word(&w, 54, 0), b, c, d, e, a);
            v[3] = xupdate_avx2_32_79(v[3], v[4], v[7], v[1], v[2]);
            w[19] = _mm256_add_epi32(v[3], k_xx_xx_avx2(3));
            r40_59!(word(&w, 55, 0), a, b, c, d, e);
            r40_59!(word(&w, 56, 0), e, a, b, c, d);
            r40_59!(word(&w, 57, 0), d, e, a, b, c);
            r40_59!(word(&w, 58, 0), c, d, e, a, b);
            r40_59!(word(&w, 59, 0), b, c, d, e, a);
            r60_79!(word(&w, 60, 0), a, b, c, d, e);
            r60_79!(word(&w, 61, 0), e, a, b, c, d);
            r60_79!(word(&w, 62, 0), d, e, a, b, c);
            r60_79!(word(&w, 63, 0), c, d, e, a, b);
            r60_79!(word(&w, 64, 0), b, c, d, e, a);
            r60_79!(word(&w, 65, 0), a, b, c, d, e);
            r60_79!(word(&w, 66, 0), e, a, b, c, d);
            r60_79!(word(&w, 67, 0), d, e, a, b, c);
            r60_79!(word(&w, 68, 0), c, d, e, a, b);
            r60_79!(word(&w, 69, 0), b, c, d, e, a);
            r60_79!(word(&w, 70, 0), a, b, c, d, e);
            r60_79!(word(&w, 71, 0), e, a, b, c, d);
            r60_79!(word(&w, 72, 0), d, e, a, b, c);
            r60_79!(word(&w, 73, 0), c, d, e, a, b);
            r60_79!(word(&w, 74, 0), b, c, d, e, a);
            r60_79!(word(&w, 75, 0), a, b, c, d, e);
            r60_79!(word(&w, 76, 0), e, a, b, c, d);
            r60_79!(word(&w, 77, 0), d, e, a, b, c);
            r60_79!(word(&w, 78, 0), c, d, e, a, b);
            r60_79!(word(&w, 79, 0), b, c, d, e, a);
        }
        for (s, x) in state.iter_mut().zip([a, b, c, d, e]) {
            *s = s.wrapping_add(x);
        }

        if pair.len() == 2 {
            let [mut a, mut b, mut c, mut d, mut e] = *state;
            {
                r00_19!(word(&w, 0, 1), a, b, c, d, e);
                r00_19!(word(&w, 1, 1), e, a, b, c, d);
                r00_19!(word(&w, 2, 1), d, e, a, b, c);
                r00_19!(word(&w, 3, 1), c, d, e, a, b);
                r00_19!(word(&w, 4, 1), b, c, d, e, a);
                r00_19!(word(&w, 5, 1), a, b, c, d, e);
                r00_19!(word(&w, 6, 1), e, a, b, c, d);
                r00_19!(word(&w, 7, 1), d, e, a, b, c);
                r00_19!(word(&w, 8, 1), c, d, e, a, b);
                r00_19!(word(&w, 9, 1), b, c, d, e, a);
                r00_19!(word(&w, 10, 1), a, b, c, d, e);
                r00_19!(word(&w, 11, 1), e, a, b, c, d);
                r00_19!(word(&w, 12, 1), d, e, a, b, c);
                r00_19!(word(&w, 13, 1), c, d, e, a, b);
                r00_19!(word(&w, 14, 1), b, c, d, e, a);
                r00_19!(word(&w, 15, 1), a, b, c, d, e);
                r00_19!(word(&w, 16, 1), e, a, b, c, d);
                r00_19!(word(&w, 17, 1), d, e, a, b, c);
                r00_19!(word(&w, 18, 1), c, d, e, a, b);
                r00_19!(word(&w, 19, 1), b, c, d, e, a);
                r20_39!(word(&w, 20, 1), a, b, c, d, e);
                r20_39!(word(&w, 21, 1), e, a, b, c, d);
                r20_39!(word(&w, 22, 1), d, e, a, b, c);
                r20_39!(word(&w, 23, 1), c, d, e, a, b);
                r20_39!(word(&w, 24, 1), b, c, d, e, a);
                r20_39!(word(&w, 25, 1), a, b, c, d, e);
                r20_39!(word(&w, 26, 1), e, a, b, c, d);
                r20_39!(word(&w, 27, 1), d, e, a, b, c);
                r20_39!(word(&w, 28, 1), c, d, e, a, b);
                r20_39!(word(&w, 29, 1), b, c, d, e, a);
                r20_39!(word(&w, 30, 1), a, b, c, d, e);
                r20_39!(word(&w, 31, 1), e, a, b, c, d);
                r20_39!(word(&w, 32, 1), d, e, a, b, c);
                r20_39!(word(&w, 33, 1), c, d, e, a, b);
                r20_39!(word(&w, 34, 1), b, c, d, e, a);
                r20_39!(word(&w, 35, 1), a, b, c, d, e);
                r20_39!(word(&w, 36, 1), e, a, b, c, d);
                r20_39!(word(&w, 37, 1), d, e, a, b, c);
                r20_39!(word(&w, 38, 1), c, d, e, a, b);
                r20_39!(word(&w, 39, 1), b, c, d, e, a);
                r40_59!(word(&w, 40, 1), a, b, c, d, e);
                r40_59!(word(&w, 41, 1), e, a, b, c, d);
                r40_59!(word(&w, 42, 1), d, e, a, b, c);
                r40_59!(word(&w, 43, 1), c, d, e, a, b);
                r40_59!(word(&w, 44, 1), b, c, d, e, a);
                r40_59!(word(&w, 45, 1), a, b, c, d, e);
                r40_59!(word(&w, 46, 1), e, a, b, c, d);
                r40_59!(word(&w, 47, 1), d, e, a, b, c);
                r40_59!(word(&w, 48, 1), c, d, e, a, b);
                r40_59!(word(&w, 49, 1), b, c, d, e, a);
                r40_59!(word(&w, 50, 1), a, b, c, d, e);
                r40_59!(word(&w, 51, 1), e, a, b, c, d);
                r40_59!(word(&w, 52, 1), d, e, a, b, c);
                r40_59!(word(&w, 53, 1), c, d, e, a, b);
                r40_59!(word(&w, 54, 1), b, c, d, e, a);
                r40_59!(word(&w, 55, 1), a, b, c, d, e);
                r40_59!(word(&w, 56, 1), e, a, b, c, d);
                r40_59!(word(&w, 57, 1), d, e, a, b, c);
                r40_59!(word(&w, 58, 1), c, d, e, a, b);
                r40_59!(word(&w, 59, 1), b, c, d, e, a);
                r60_79!(word(&w, 60, 1), a, b, c, d, e);
                r60_79!(word(&w, 61, 1), e, a, b, c, d);
                r60_79!(word(&w, 62, 1), d, e, a, b, c);
                r60_79!(word(&w, 63, 1), c, d, e, a, b);
                r60_79!(word(&w, 64, 1), b, c, d, e, a);
                r60_79!(word(&w, 65, 1), a, b, c, d, e);
                r60_79!(word(&w, 66, 1), e, a, b, c, d);
                r60_79!(word(&w, 67, 1), d, e, a, b, c);
                r60_79!(word(&w, 68, 1), c, d, e, a, b);
                r60_79!(word(&w, 69, 1), b, c, d, e, a);
                r60_79!(word(&w, 70, 1), a, b, c, d, e);
                r60_79!(word(&w, 71, 1), e, a, b, c, d);
                r60_79!(word(&w, 72, 1), d, e, a, b, c);
                r60_79!(word(&w, 73, 1), c, d, e, a, b);
                r60_79!(word(&w, 74, 1), b, c, d, e, a);
                r60_79!(word(&w, 75, 1), a, b, c, d, e);
                r60_79!(word(&w, 76, 1), e, a, b, c, d);
                r60_79!(word(&w, 77, 1), d, e, a, b, c);
                r60_79!(word(&w, 78, 1), c, d, e, a, b);
                r60_79!(word(&w, 79, 1), b, c, d, e, a);
            }
            for (s, x) in state.iter_mut().zip([a, b, c, d, e]) {
                *s = s.wrapping_add(x);
            }
        }
    }
}
