//! crypto/fipsmodule/sha/asm/sha512-x86_64.pl's SHA-256 and SHA-512 block functions as core::arch intrinsics,
//! instruction for instruction with the perlasm output BoringSSL builds ($avx = 1, $shaext = 1): the Intel SHA
//! extensions path for SHA-256. Each is a `#[target_feature]` function its dispatcher calls once the CPU's
//! capability is checked.

use core::arch::x86_64::{
    __m128i, _mm_add_epi32, _mm_add_epi64, _mm_alignr_epi8, _mm_cvtsi128_si64, _mm_set_epi32,
    _mm_set_epi64x, _mm_sha256msg1_epu32, _mm_sha256msg2_epu32, _mm_sha256rnds2_epu32,
    _mm_shuffle_epi8, _mm_shuffle_epi32, _mm_slli_epi32, _mm_slli_epi64, _mm_slli_si128,
    _mm_srli_epi32, _mm_srli_epi64, _mm_srli_si128, _mm_unpackhi_epi64, _mm_unpacklo_epi64,
    _mm_xor_si128,
};

use crate::crypto::fipsmodule::sha::sha256::{K256, SHA256_CBLOCK};
use crate::crypto::fipsmodule::sha::sha512::{K512, SHA512_CBLOCK};

/// movdqu of 16 bytes, without a raw pointer: the compiler emits the one unaligned load.
#[inline]
#[target_feature(enable = "sse2")]
fn loadu(bytes: &[u8; 16]) -> __m128i {
    let v = u128::from_le_bytes(*bytes);
    _mm_set_epi64x((v >> 64) as i64, v as i64)
}

/// movdqu of a register to 16 bytes, without a raw pointer.
#[inline]
#[target_feature(enable = "sse2")]
fn storeu(out: &mut [u32], v: __m128i) {
    let lo = _mm_cvtsi128_si64(v) as u64;
    let hi = _mm_cvtsi128_si64(_mm_unpackhi_epi64(v, v)) as u64;
    out.copy_from_slice(&[lo as u32, (lo >> 32) as u32, hi as u32, (hi >> 32) as u32]);
}

/// The four round constants K256[4i..4i+4] as one register, the row `movdqa i*32-0x80(Tbl)` reads.
#[inline]
#[target_feature(enable = "sse2")]
fn k256(i: usize) -> __m128i {
    let k = &K256[4 * i..4 * i + 4];
    _mm_set_epi32(k[3] as i32, k[2] as i32, k[1] as i32, k[0] as i32)
}

/// sha256_block_data_order_hw (the shaext path): the state as ABEF and CDGH, four rounds per sha256rnds2
/// pair, the schedule in four registers with sha256msg1 and sha256msg2.
#[target_feature(enable = "sha,sse2,ssse3")]
pub fn sha256_block_data_order_hw(state: &mut [u32; 8], blocks: &[[u8; SHA256_CBLOCK]]) {
    // movdqu of the state words: two words a 64-bit lane, which the compiler emits as one load.
    let st = |i: usize| {
        let lo = u64::from(state[i]) | (u64::from(state[i + 1]) << 32);
        let hi = u64::from(state[i + 2]) | (u64::from(state[i + 3]) << 32);
        _mm_set_epi64x(hi as i64, lo as i64)
    };
    let mut abef = st(0); // DCBA
    let mut cdgh = st(4); // HGFE
    let bswap = _mm_set_epi32(0x0c0d0e0f, 0x08090a0b, 0x04050607, 0x00010203);

    let mut wi = _mm_shuffle_epi32::<0x1b>(abef); // ABCD
    abef = _mm_shuffle_epi32::<0xb1>(abef); // CDAB
    cdgh = _mm_shuffle_epi32::<0x1b>(cdgh); // EFGH
    abef = _mm_alignr_epi8::<8>(abef, cdgh); // ABEF
    cdgh = _mm_unpacklo_epi64(cdgh, wi); // CDGH

    for block in blocks {
        let m = block.as_chunks::<16>().0;
        let mut msg = [loadu(&m[0]), loadu(&m[1]), loadu(&m[2]), loadu(&m[3])];
        msg[0] = _mm_shuffle_epi8(msg[0], bswap);

        // Rounds 0-3.
        wi = _mm_add_epi32(k256(0), msg[0]);
        msg[1] = _mm_shuffle_epi8(msg[1], bswap);
        let cdgh_save = cdgh;
        cdgh = _mm_sha256rnds2_epu32(cdgh, abef, wi);
        wi = _mm_shuffle_epi32::<0x0e>(wi);
        let abef_save = abef;
        abef = _mm_sha256rnds2_epu32(abef, cdgh, wi);

        // Rounds 4-7.
        wi = _mm_add_epi32(k256(1), msg[1]);
        msg[2] = _mm_shuffle_epi8(msg[2], bswap);
        cdgh = _mm_sha256rnds2_epu32(cdgh, abef, wi);
        wi = _mm_shuffle_epi32::<0x0e>(wi);
        msg[0] = _mm_sha256msg1_epu32(msg[0], msg[1]);
        abef = _mm_sha256rnds2_epu32(abef, cdgh, wi);

        // Rounds 8-11.
        wi = _mm_add_epi32(k256(2), msg[2]);
        msg[3] = _mm_shuffle_epi8(msg[3], bswap);
        cdgh = _mm_sha256rnds2_epu32(cdgh, abef, wi);
        wi = _mm_shuffle_epi32::<0x0e>(wi);
        let mut tmp = _mm_alignr_epi8::<4>(msg[3], msg[2]);
        msg[0] = _mm_add_epi32(msg[0], tmp);
        msg[1] = _mm_sha256msg1_epu32(msg[1], msg[2]);
        abef = _mm_sha256rnds2_epu32(abef, cdgh, wi);

        // Rounds 12-15.
        wi = _mm_add_epi32(k256(3), msg[3]);
        msg[0] = _mm_sha256msg2_epu32(msg[0], msg[3]);
        cdgh = _mm_sha256rnds2_epu32(cdgh, abef, wi);
        wi = _mm_shuffle_epi32::<0x0e>(wi);
        tmp = _mm_alignr_epi8::<4>(msg[0], msg[3]);
        msg[1] = _mm_add_epi32(msg[1], tmp);
        msg[2] = _mm_sha256msg1_epu32(msg[2], msg[3]);
        abef = _mm_sha256rnds2_epu32(abef, cdgh, wi);

        // Rounds 16-51, the perlasm's loop over i = 4..13 with @MSG rotated by one each time.
        for i in 4..13 {
            let [m0, m1, m2, m3] = [i % 4, (i + 1) % 4, (i + 2) % 4, (i + 3) % 4];
            wi = _mm_add_epi32(k256(i), msg[m0]);
            msg[m1] = _mm_sha256msg2_epu32(msg[m1], msg[m0]);
            cdgh = _mm_sha256rnds2_epu32(cdgh, abef, wi);
            wi = _mm_shuffle_epi32::<0x0e>(wi);
            tmp = _mm_alignr_epi8::<4>(msg[m1], msg[m0]);
            msg[m2] = _mm_add_epi32(msg[m2], tmp);
            msg[m3] = _mm_sha256msg1_epu32(msg[m3], msg[m0]);
            abef = _mm_sha256rnds2_epu32(abef, cdgh, wi);
        }

        // Rounds 52-55; @MSG has rotated nine times, so @MSG[0] is msg[1].
        wi = _mm_add_epi32(k256(13), msg[1]);
        msg[2] = _mm_sha256msg2_epu32(msg[2], msg[1]);
        cdgh = _mm_sha256rnds2_epu32(cdgh, abef, wi);
        wi = _mm_shuffle_epi32::<0x0e>(wi);
        tmp = _mm_alignr_epi8::<4>(msg[2], msg[1]);
        abef = _mm_sha256rnds2_epu32(abef, cdgh, wi);
        msg[3] = _mm_add_epi32(msg[3], tmp);

        // Rounds 56-59.
        wi = _mm_add_epi32(k256(14), msg[2]);
        cdgh = _mm_sha256rnds2_epu32(cdgh, abef, wi);
        wi = _mm_shuffle_epi32::<0x0e>(wi);
        msg[3] = _mm_sha256msg2_epu32(msg[3], msg[2]);
        abef = _mm_sha256rnds2_epu32(abef, cdgh, wi);

        // Rounds 60-63.
        wi = _mm_add_epi32(k256(15), msg[3]);
        cdgh = _mm_sha256rnds2_epu32(cdgh, abef, wi);
        wi = _mm_shuffle_epi32::<0x0e>(wi);
        abef = _mm_sha256rnds2_epu32(abef, cdgh, wi);

        cdgh = _mm_add_epi32(cdgh, cdgh_save);
        abef = _mm_add_epi32(abef, abef_save);
    }

    cdgh = _mm_shuffle_epi32::<0xb1>(cdgh); // DCHG
    let tmp = _mm_shuffle_epi32::<0x1b>(abef); // FEBA
    abef = _mm_shuffle_epi32::<0xb1>(abef); // BAFE
    abef = _mm_unpackhi_epi64(abef, cdgh); // DCBA
    cdgh = _mm_alignr_epi8::<8>(cdgh, tmp); // HGFE
    storeu(&mut state[..4], abef);
    storeu(&mut state[4..], cdgh);
}

/// vmovdqa of a register of four words to the rounds' stack slots.
#[inline]
#[target_feature(enable = "sse2")]
fn store4(out: &mut [u32], v: __m128i) {
    let lo = _mm_cvtsi128_si64(v) as u64;
    let hi = _mm_cvtsi128_si64(_mm_unpackhi_epi64(v, v)) as u64;
    out.copy_from_slice(&[lo as u32, (lo >> 32) as u32, hi as u32, (hi >> 32) as u32]);
}

/// body_00_15 for SHA-256: one round, the schedule word and its constant already summed in `w`.
macro_rules! round_256 {
    ($w:expr, $a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident, $g:ident, $h:ident) => {
        $h = $h
            .wrapping_add($w)
            .wrapping_add((($f ^ $g) & $e) ^ $g)
            .wrapping_add($e.rotate_right(6) ^ $e.rotate_right(11) ^ $e.rotate_right(25));
        $d = $d.wrapping_add($h);
        $h = $h
            .wrapping_add((($a ^ $b) & ($b ^ $c)) ^ $b)
            .wrapping_add($a.rotate_right(2) ^ $a.rotate_right(13) ^ $a.rotate_right(22));
    };
}

/// The SSSE3 path's schedule step (SSSE3_256_00_47's live branch): X[0..3] + X[9..12] + sigma0(X[1..4]), then
/// sigma1 of X[14..15] and of the new X[16..17], each through 64-bit shifts of duplicated words, gathered with
/// pshufd and a byte shift.
#[inline]
#[target_feature(enable = "ssse3")]
fn xupdate_256_ssse3(x0: __m128i, x1: __m128i, x2: __m128i, x3: __m128i) -> __m128i {
    let mut t0 = _mm_alignr_epi8::<4>(x1, x0); // X[1..4]
    let mut t3 = _mm_alignr_epi8::<4>(x3, x2); // X[9..12]
    let mut t1 = t0;
    let mut t2 = t0;
    t0 = _mm_srli_epi32::<3>(t0);
    let mut x0 = _mm_add_epi32(x0, t3); // X[0..3] += X[9..12]
    t2 = _mm_srli_epi32::<7>(t2);
    t3 = _mm_shuffle_epi32::<0b11111010>(x3); // X[14..15]
    t1 = _mm_slli_epi32::<14>(t1);
    t0 = _mm_xor_si128(t0, t2);
    t2 = _mm_srli_epi32::<11>(t2);
    t0 = _mm_xor_si128(t0, t1);
    t1 = _mm_slli_epi32::<11>(t1);
    t0 = _mm_xor_si128(t0, t2);
    t2 = t3;
    t0 = _mm_xor_si128(t0, t1); // sigma0(X[1..4])
    t3 = _mm_srli_epi32::<10>(t3);
    x0 = _mm_add_epi32(x0, t0); // X[0..3] += sigma0(X[1..4])
    t2 = _mm_srli_epi64::<17>(t2);
    t3 = _mm_xor_si128(t3, t2);
    t2 = _mm_srli_epi64::<2>(t2);
    t3 = _mm_xor_si128(t3, t2);
    t3 = _mm_shuffle_epi32::<0b10000000>(t3);
    t3 = _mm_srli_si128::<8>(t3); // sigma1(X[14..15])
    x0 = _mm_add_epi32(x0, t3); // X[0..1] += sigma1(X[14..15])
    t3 = _mm_shuffle_epi32::<0b01010000>(x0); // X[16..17]
    t2 = t3;
    t3 = _mm_srli_epi32::<10>(t3);
    t2 = _mm_srli_epi64::<17>(t2);
    t3 = _mm_xor_si128(t3, t2);
    t2 = _mm_srli_epi64::<2>(t2);
    t3 = _mm_xor_si128(t3, t2);
    t3 = _mm_shuffle_epi32::<0b00001000>(t3);
    t3 = _mm_slli_si128::<8>(t3);
    _mm_add_epi32(x0, t3) // X[2..3] += sigma1(X[16..17])
}

/// Xupdate_256_AVX: the SSSE3 step in three-operand form, gathering each sigma1 pair with vpshufb.
#[inline]
#[target_feature(enable = "avx")]
fn xupdate_256_avx(x0: __m128i, x1: __m128i, x2: __m128i, x3: __m128i) -> __m128i {
    // K256+2*SZ*rounds+32 and +64: words 0 and 2 to the low half, or to the high half, the rest zero.
    let t4 = _mm_set_epi32(-1, -1, 0x0b0a0908, 0x03020100);
    let t5 = _mm_set_epi32(0x0b0a0908, 0x03020100, -1, -1);
    let mut t0 = _mm_alignr_epi8::<4>(x1, x0); // X[1..4]
    let mut t3 = _mm_alignr_epi8::<4>(x3, x2); // X[9..12]
    let mut t2 = _mm_srli_epi32::<7>(t0);
    let mut x0 = _mm_add_epi32(x0, t3); // X[0..3] += X[9..12]
    t3 = _mm_srli_epi32::<3>(t0);
    let mut t1 = _mm_slli_epi32::<14>(t0);
    t0 = _mm_xor_si128(t3, t2);
    t3 = _mm_shuffle_epi32::<0b11111010>(x3); // X[14..15]
    t2 = _mm_srli_epi32::<11>(t2);
    t0 = _mm_xor_si128(t0, t1);
    t1 = _mm_slli_epi32::<11>(t1);
    t0 = _mm_xor_si128(t0, t2);
    t2 = _mm_srli_epi32::<10>(t3);
    t0 = _mm_xor_si128(t0, t1); // sigma0(X[1..4])
    t3 = _mm_srli_epi64::<17>(t3);
    x0 = _mm_add_epi32(x0, t0); // X[0..3] += sigma0(X[1..4])
    t2 = _mm_xor_si128(t2, t3);
    t3 = _mm_srli_epi64::<2>(t3);
    t2 = _mm_xor_si128(t2, t3);
    t2 = _mm_shuffle_epi8(t2, t4); // sigma1(X[14..15])
    x0 = _mm_add_epi32(x0, t2); // X[0..1] += sigma1(X[14..15])
    t3 = _mm_shuffle_epi32::<0b01010000>(x0); // X[16..17]
    t2 = _mm_srli_epi32::<10>(t3);
    t3 = _mm_srli_epi64::<17>(t3);
    t2 = _mm_xor_si128(t2, t3);
    t3 = _mm_srli_epi64::<2>(t3);
    t2 = _mm_xor_si128(t2, t3);
    t2 = _mm_shuffle_epi8(t2, t5);
    _mm_add_epi32(x0, t2) // X[2..3] += sigma1(X[16..17])
}

/// sha256_block_data_order_ssse3: the schedule four words a register in X[0..3], each four summed with their
/// round constants into the stack slots the scalar rounds read; rounds 0-47 interleave with the next 48
/// words' schedule, rounds 48-63 read the last slots.
#[target_feature(enable = "ssse3")]
pub fn sha256_block_data_order_ssse3(state: &mut [u32; 8], blocks: &[[u8; SHA256_CBLOCK]]) {
    // K256+2*SZ*rounds, the byte swap within each word.
    let bswap = _mm_set_epi32(0x0c0d0e0f, 0x08090a0b, 0x04050607, 0x00010203);
    for block in blocks {
        let m = block.as_chunks::<16>().0;
        let mut x = [
            _mm_shuffle_epi8(loadu(&m[0]), bswap),
            _mm_shuffle_epi8(loadu(&m[1]), bswap),
            _mm_shuffle_epi8(loadu(&m[2]), bswap),
            _mm_shuffle_epi8(loadu(&m[3]), bswap),
        ];
        let mut w = [0u32; 16];
        for j in 0..4 {
            store4(&mut w[4 * j..4 * j + 4], _mm_add_epi32(x[j], k256(j)));
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for pass in 1..4 {
            x[0] = xupdate_256_ssse3(x[0], x[1], x[2], x[3]);
            round_256!(w[0], a, b, c, d, e, f, g, h);
            round_256!(w[1], h, a, b, c, d, e, f, g);
            round_256!(w[2], g, h, a, b, c, d, e, f);
            round_256!(w[3], f, g, h, a, b, c, d, e);
            store4(&mut w[0..4], _mm_add_epi32(x[0], k256(4 * pass)));
            x[1] = xupdate_256_ssse3(x[1], x[2], x[3], x[0]);
            round_256!(w[4], e, f, g, h, a, b, c, d);
            round_256!(w[5], d, e, f, g, h, a, b, c);
            round_256!(w[6], c, d, e, f, g, h, a, b);
            round_256!(w[7], b, c, d, e, f, g, h, a);
            store4(&mut w[4..8], _mm_add_epi32(x[1], k256(4 * pass + 1)));
            x[2] = xupdate_256_ssse3(x[2], x[3], x[0], x[1]);
            round_256!(w[8], a, b, c, d, e, f, g, h);
            round_256!(w[9], h, a, b, c, d, e, f, g);
            round_256!(w[10], g, h, a, b, c, d, e, f);
            round_256!(w[11], f, g, h, a, b, c, d, e);
            store4(&mut w[8..12], _mm_add_epi32(x[2], k256(4 * pass + 2)));
            x[3] = xupdate_256_ssse3(x[3], x[0], x[1], x[2]);
            round_256!(w[12], e, f, g, h, a, b, c, d);
            round_256!(w[13], d, e, f, g, h, a, b, c);
            round_256!(w[14], c, d, e, f, g, h, a, b);
            round_256!(w[15], b, c, d, e, f, g, h, a);
            store4(&mut w[12..16], _mm_add_epi32(x[3], k256(4 * pass + 3)));
        }
        round_256!(w[0], a, b, c, d, e, f, g, h);
        round_256!(w[1], h, a, b, c, d, e, f, g);
        round_256!(w[2], g, h, a, b, c, d, e, f);
        round_256!(w[3], f, g, h, a, b, c, d, e);
        round_256!(w[4], e, f, g, h, a, b, c, d);
        round_256!(w[5], d, e, f, g, h, a, b, c);
        round_256!(w[6], c, d, e, f, g, h, a, b);
        round_256!(w[7], b, c, d, e, f, g, h, a);
        round_256!(w[8], a, b, c, d, e, f, g, h);
        round_256!(w[9], h, a, b, c, d, e, f, g);
        round_256!(w[10], g, h, a, b, c, d, e, f);
        round_256!(w[11], f, g, h, a, b, c, d, e);
        round_256!(w[12], e, f, g, h, a, b, c, d);
        round_256!(w[13], d, e, f, g, h, a, b, c);
        round_256!(w[14], c, d, e, f, g, h, a, b);
        round_256!(w[15], b, c, d, e, f, g, h, a);
        for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }
}

/// sha256_block_data_order_avx: the SSSE3 path's structure with Xupdate_256_AVX's VEX-encoded schedule.
#[target_feature(enable = "avx")]
pub fn sha256_block_data_order_avx(state: &mut [u32; 8], blocks: &[[u8; SHA256_CBLOCK]]) {
    // K256+2*SZ*rounds, the byte swap within each word.
    let bswap = _mm_set_epi32(0x0c0d0e0f, 0x08090a0b, 0x04050607, 0x00010203);
    for block in blocks {
        let m = block.as_chunks::<16>().0;
        let mut x = [
            _mm_shuffle_epi8(loadu(&m[0]), bswap),
            _mm_shuffle_epi8(loadu(&m[1]), bswap),
            _mm_shuffle_epi8(loadu(&m[2]), bswap),
            _mm_shuffle_epi8(loadu(&m[3]), bswap),
        ];
        let mut w = [0u32; 16];
        for j in 0..4 {
            store4(&mut w[4 * j..4 * j + 4], _mm_add_epi32(x[j], k256(j)));
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for pass in 1..4 {
            x[0] = xupdate_256_avx(x[0], x[1], x[2], x[3]);
            round_256!(w[0], a, b, c, d, e, f, g, h);
            round_256!(w[1], h, a, b, c, d, e, f, g);
            round_256!(w[2], g, h, a, b, c, d, e, f);
            round_256!(w[3], f, g, h, a, b, c, d, e);
            store4(&mut w[0..4], _mm_add_epi32(x[0], k256(4 * pass)));
            x[1] = xupdate_256_avx(x[1], x[2], x[3], x[0]);
            round_256!(w[4], e, f, g, h, a, b, c, d);
            round_256!(w[5], d, e, f, g, h, a, b, c);
            round_256!(w[6], c, d, e, f, g, h, a, b);
            round_256!(w[7], b, c, d, e, f, g, h, a);
            store4(&mut w[4..8], _mm_add_epi32(x[1], k256(4 * pass + 1)));
            x[2] = xupdate_256_avx(x[2], x[3], x[0], x[1]);
            round_256!(w[8], a, b, c, d, e, f, g, h);
            round_256!(w[9], h, a, b, c, d, e, f, g);
            round_256!(w[10], g, h, a, b, c, d, e, f);
            round_256!(w[11], f, g, h, a, b, c, d, e);
            store4(&mut w[8..12], _mm_add_epi32(x[2], k256(4 * pass + 2)));
            x[3] = xupdate_256_avx(x[3], x[0], x[1], x[2]);
            round_256!(w[12], e, f, g, h, a, b, c, d);
            round_256!(w[13], d, e, f, g, h, a, b, c);
            round_256!(w[14], c, d, e, f, g, h, a, b);
            round_256!(w[15], b, c, d, e, f, g, h, a);
            store4(&mut w[12..16], _mm_add_epi32(x[3], k256(4 * pass + 3)));
        }
        round_256!(w[0], a, b, c, d, e, f, g, h);
        round_256!(w[1], h, a, b, c, d, e, f, g);
        round_256!(w[2], g, h, a, b, c, d, e, f);
        round_256!(w[3], f, g, h, a, b, c, d, e);
        round_256!(w[4], e, f, g, h, a, b, c, d);
        round_256!(w[5], d, e, f, g, h, a, b, c);
        round_256!(w[6], c, d, e, f, g, h, a, b);
        round_256!(w[7], b, c, d, e, f, g, h, a);
        round_256!(w[8], a, b, c, d, e, f, g, h);
        round_256!(w[9], h, a, b, c, d, e, f, g);
        round_256!(w[10], g, h, a, b, c, d, e, f);
        round_256!(w[11], f, g, h, a, b, c, d, e);
        round_256!(w[12], e, f, g, h, a, b, c, d);
        round_256!(w[13], d, e, f, g, h, a, b, c);
        round_256!(w[14], c, d, e, f, g, h, a, b);
        round_256!(w[15], b, c, d, e, f, g, h, a);
        for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }
}

/// The two round constants K512[2i..2i+2] as one register, the row `vpaddq 16*2*j-0x80(Tbl)` reads.
#[inline]
#[target_feature(enable = "avx")]
fn k512(i: usize) -> __m128i {
    _mm_set_epi64x(K512[2 * i + 1] as i64, K512[2 * i] as i64)
}

/// vmovdqa of a register of two words to the round's stack slots.
#[inline]
#[target_feature(enable = "avx")]
fn store2(out: &mut [u64], v: __m128i) {
    out.copy_from_slice(&[
        _mm_cvtsi128_si64(v) as u64,
        _mm_cvtsi128_si64(_mm_unpackhi_epi64(v, v)) as u64,
    ]);
}

/// Xupdate_512_AVX: the schedule's next two words from the ring X[0..7], two words a register: X[0..1] +
/// X[9..10] + sigma0(X[1..2]) + sigma1(X[14..15]), each rotation as two shifts.
#[inline]
#[target_feature(enable = "avx")]
fn xupdate_512_avx(x0: __m128i, x1: __m128i, x4: __m128i, x5: __m128i, x7: __m128i) -> __m128i {
    let mut t0 = _mm_alignr_epi8::<8>(x1, x0); // X[1..2]
    let mut t3 = _mm_alignr_epi8::<8>(x5, x4); // X[9..10]
    let mut t2 = _mm_srli_epi64::<1>(t0);
    let mut x0 = _mm_add_epi64(x0, t3); // X[0..1] += X[9..10]
    t3 = _mm_srli_epi64::<7>(t0);
    let mut t1 = _mm_slli_epi64::<56>(t0);
    t0 = _mm_xor_si128(t3, t2);
    t2 = _mm_srli_epi64::<7>(t2);
    t0 = _mm_xor_si128(t0, t1);
    t1 = _mm_slli_epi64::<7>(t1);
    t0 = _mm_xor_si128(t0, t2);
    t3 = _mm_srli_epi64::<6>(x7);
    t0 = _mm_xor_si128(t0, t1); // sigma0(X[1..2])
    t2 = _mm_slli_epi64::<3>(x7);
    x0 = _mm_add_epi64(x0, t0); // X[0..1] += sigma0(X[1..2])
    t1 = _mm_srli_epi64::<19>(x7);
    t3 = _mm_xor_si128(t3, t2);
    t2 = _mm_slli_epi64::<42>(t2);
    t3 = _mm_xor_si128(t3, t1);
    t1 = _mm_srli_epi64::<42>(t1);
    t3 = _mm_xor_si128(t3, t2);
    t3 = _mm_xor_si128(t3, t1); // sigma1(X[14..15])
    _mm_add_epi64(x0, t3) // X[0..1] += sigma1(X[14..15])
}

/// body_00_15 for SHA-512: one round, the schedule word and its constant already summed in `w`.
macro_rules! round_avx {
    ($w:expr, $a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident, $g:ident, $h:ident) => {
        $h = $h
            .wrapping_add($w)
            .wrapping_add((($f ^ $g) & $e) ^ $g)
            .wrapping_add($e.rotate_right(14) ^ $e.rotate_right(18) ^ $e.rotate_right(41));
        $d = $d.wrapping_add($h);
        $h = $h
            .wrapping_add((($a ^ $b) & ($b ^ $c)) ^ $b)
            .wrapping_add($a.rotate_right(28) ^ $a.rotate_right(34) ^ $a.rotate_right(39));
    };
}

/// sha512_block_data_order_avx: the schedule two words a register in X[0..7], each pair summed with its round
/// constants into the stack slots the scalar rounds read; rounds 0-63 interleave with the next 64 words'
/// schedule, rounds 64-79 read the last slots.
#[target_feature(enable = "avx")]
pub fn sha512_block_data_order_avx(state: &mut [u64; 8], blocks: &[[u8; SHA512_CBLOCK]]) {
    // K512+2*SZ*rounds, the byte swap within each word.
    let bswap = _mm_set_epi64x(0x08090a0b0c0d0e0f, 0x0001020304050607);
    for block in blocks {
        let m = block.as_chunks::<16>().0;
        let mut x: [__m128i; 8] = core::array::from_fn(|j| _mm_shuffle_epi8(loadu(&m[j]), bswap));
        let mut w = [0u64; 16];
        for (j, xj) in x.iter().enumerate() {
            store2(&mut w[2 * j..2 * j + 2], _mm_add_epi64(*xj, k512(j)));
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for pass in 1..5 {
            x[0] = xupdate_512_avx(x[0], x[1], x[4], x[5], x[7]);
            round_avx!(w[0], a, b, c, d, e, f, g, h);
            round_avx!(w[1], h, a, b, c, d, e, f, g);
            store2(&mut w[0..2], _mm_add_epi64(x[0], k512(8 * pass)));
            x[1] = xupdate_512_avx(x[1], x[2], x[5], x[6], x[0]);
            round_avx!(w[2], g, h, a, b, c, d, e, f);
            round_avx!(w[3], f, g, h, a, b, c, d, e);
            store2(&mut w[2..4], _mm_add_epi64(x[1], k512(8 * pass + 1)));
            x[2] = xupdate_512_avx(x[2], x[3], x[6], x[7], x[1]);
            round_avx!(w[4], e, f, g, h, a, b, c, d);
            round_avx!(w[5], d, e, f, g, h, a, b, c);
            store2(&mut w[4..6], _mm_add_epi64(x[2], k512(8 * pass + 2)));
            x[3] = xupdate_512_avx(x[3], x[4], x[7], x[0], x[2]);
            round_avx!(w[6], c, d, e, f, g, h, a, b);
            round_avx!(w[7], b, c, d, e, f, g, h, a);
            store2(&mut w[6..8], _mm_add_epi64(x[3], k512(8 * pass + 3)));
            x[4] = xupdate_512_avx(x[4], x[5], x[0], x[1], x[3]);
            round_avx!(w[8], a, b, c, d, e, f, g, h);
            round_avx!(w[9], h, a, b, c, d, e, f, g);
            store2(&mut w[8..10], _mm_add_epi64(x[4], k512(8 * pass + 4)));
            x[5] = xupdate_512_avx(x[5], x[6], x[1], x[2], x[4]);
            round_avx!(w[10], g, h, a, b, c, d, e, f);
            round_avx!(w[11], f, g, h, a, b, c, d, e);
            store2(&mut w[10..12], _mm_add_epi64(x[5], k512(8 * pass + 5)));
            x[6] = xupdate_512_avx(x[6], x[7], x[2], x[3], x[5]);
            round_avx!(w[12], e, f, g, h, a, b, c, d);
            round_avx!(w[13], d, e, f, g, h, a, b, c);
            store2(&mut w[12..14], _mm_add_epi64(x[6], k512(8 * pass + 6)));
            x[7] = xupdate_512_avx(x[7], x[0], x[3], x[4], x[6]);
            round_avx!(w[14], c, d, e, f, g, h, a, b);
            round_avx!(w[15], b, c, d, e, f, g, h, a);
            store2(&mut w[14..16], _mm_add_epi64(x[7], k512(8 * pass + 7)));
        }
        round_avx!(w[0], a, b, c, d, e, f, g, h);
        round_avx!(w[1], h, a, b, c, d, e, f, g);
        round_avx!(w[2], g, h, a, b, c, d, e, f);
        round_avx!(w[3], f, g, h, a, b, c, d, e);
        round_avx!(w[4], e, f, g, h, a, b, c, d);
        round_avx!(w[5], d, e, f, g, h, a, b, c);
        round_avx!(w[6], c, d, e, f, g, h, a, b);
        round_avx!(w[7], b, c, d, e, f, g, h, a);
        round_avx!(w[8], a, b, c, d, e, f, g, h);
        round_avx!(w[9], h, a, b, c, d, e, f, g);
        round_avx!(w[10], g, h, a, b, c, d, e, f);
        round_avx!(w[11], f, g, h, a, b, c, d, e);
        round_avx!(w[12], e, f, g, h, a, b, c, d);
        round_avx!(w[13], d, e, f, g, h, a, b, c);
        round_avx!(w[14], c, d, e, f, g, h, a, b);
        round_avx!(w[15], b, c, d, e, f, g, h, a);
        for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }
}
