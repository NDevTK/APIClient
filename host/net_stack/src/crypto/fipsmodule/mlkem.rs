//! BoringSSL's crypto/fipsmodule/mlkem (mlkem.cc.inc) at ML-KEM-768, FIPS 203 (Module-Lattice-Based
//! Key-Encapsulation Mechanism Standard): the post-quantum half of the X25519MLKEM768 key share. Only rank 768
//! is ported; no group Chrome offers uses ML-KEM-1024. BoringSSL's two- and four-way Keccak paths compute the
//! same matrix and noise as the one-way path ported here.
//!
//! Constant time: the private key's s and implicit-rejection secret, the decrypted message, and all that is
//! derived from them (the re-encryption's noise, the expected ciphertext, both candidate keys) steer data
//! only. No branch or memory index depends on them: reduction, the noise sampler and compression are
//! arithmetic masks, and decapsulation compares ciphertexts with CRYPTO_memcmp and chooses its key with
//! crypto/internal.h's constant-time select. The variable-time steps read public values alone: matrix
//! expansion reads rho, and the key and ciphertext encodings' lengths are fixed.
//! testing/net_stack_constant_time.sh checks the compiled decapsulation under Valgrind's Memcheck with the
//! whole decapsulation key secret.

use crate::crypto::fipsmodule::keccak::{KeccakConfig, KeccakSt, boringssl_keccak};
use crate::crypto::internal::{
    CryptoWord, constant_time_eq_int_8, constant_time_lt_w, constant_time_select_8,
};
use crate::crypto::mem::crypto_memcmp;

/// FIPS 203 §8 Parameter Sets, ML-KEM-768: the encapsulation key, ciphertext, shared key and key-generation
/// seed (d ‖ z) lengths.
pub const MLKEM768_PUBLIC_KEY_BYTES: usize = 1184;
pub const MLKEM768_CIPHERTEXT_BYTES: usize = 1088;
pub const MLKEM_SHARED_SECRET_BYTES: usize = 32;
pub const MLKEM_SEED_BYTES: usize = 64;
/// The encapsulation randomness m, and the expanded decapsulation key's length (FIPS 203 §7.3).
#[cfg(test)]
pub const BCM_MLKEM_ENCAP_ENTROPY: usize = 32;
#[cfg(test)]
pub const BCM_MLKEM768_PRIVATE_KEY_BYTES: usize = 2400;

const DEGREE: usize = 256;
const BARRETT_MULTIPLIER: u64 = 1290167;
const BARRETT_SHIFT: u32 = 32;
const PRIME: u16 = 3329;
const LOG2_PRIME: usize = 12;
const HALF_PRIME: u16 = (PRIME - 1) / 2;
/// 128⁻¹ mod 3329; 128 because 3329 has no 512th root of unity.
const INVERSE_DEGREE: u32 = 3303;
const RANK: usize = 3;
const DU: u32 = 10;
const DV: u32 = 4;

const ENCODED_SCALAR_SIZE: usize = LOG2_PRIME * DEGREE / 8;
const ENCODED_VECTOR_SIZE: usize = ENCODED_SCALAR_SIZE * RANK;
const COMPRESSED_SCALAR_SIZE: usize = DU as usize * DEGREE / 8;
const COMPRESSED_VECTOR_SIZE: usize = COMPRESSED_SCALAR_SIZE * RANK;
const _: () = assert!(ENCODED_VECTOR_SIZE + 32 == MLKEM768_PUBLIC_KEY_BYTES);
const _: () =
    assert!(COMPRESSED_VECTOR_SIZE + DV as usize * DEGREE / 8 == MLKEM768_CIPHERTEXT_BYTES);

/// A polynomial of Z_q[X]/(X^256 + 1), or its NTT. On every function entry and exit, 0 <= c < PRIME.
#[derive(Clone, Copy)]
struct Scalar {
    c: [u16; DEGREE],
}

const ZERO: Scalar = Scalar { c: [0; DEGREE] };

type Vector = [Scalar; RANK];
type Matrix = [[Scalar; RANK]; RANK];

/// An encapsulation key: t̂ and ρ, its hash H(ek), and the matrix ρ expands to.
pub struct Mlkem768PublicKey {
    t: Vector,
    rho: [u8; 32],
    public_key_hash: [u8; 32],
    m: Matrix,
}

/// A decapsulation key: the encapsulation key, ŝ, and the implicit-rejection secret z.
pub struct Mlkem768PrivateKey {
    pub_key: Mlkem768PublicKey,
    s: Vector,
    fo_failure_secret: [u8; 32],
}

/// FIPS 203 §4.1's PRF_η: SHAKE256 of a 32-byte seed and a counter byte.
fn prf(out: &mut [u8], input: &[u8; 33]) {
    boringssl_keccak(out, input, KeccakConfig::Shake256);
}

/// FIPS 203 §4.1's H, SHA3-256.
fn hash_h(input: &[u8]) -> [u8; 32] {
    let mut out = [0; 32];
    boringssl_keccak(&mut out, input, KeccakConfig::Sha3_256);
    out
}

/// FIPS 203 §4.1's G, SHA3-512.
fn hash_g(input: &[u8]) -> [u8; 64] {
    let mut out = [0; 64];
    boringssl_keccak(&mut out, input, KeccakConfig::Sha3_512);
    out
}

/// FIPS 203 §4.1's J: SHAKE256 of the implicit-rejection secret and the ciphertext.
fn kdf(failure_secret: &[u8; 32], ciphertext: &[u8]) -> [u8; MLKEM_SHARED_SECRET_BYTES] {
    let mut st = KeccakSt::new(KeccakConfig::Shake256);
    st.absorb(failure_secret);
    st.absorb(ciphertext);
    let mut out = [0; MLKEM_SHARED_SECRET_BYTES];
    st.squeeze(&mut out);
    out
}

/// kNTTRoots: 17^bitreverse(i) mod 3329, the 128 roots the NTT's butterflies take.
const NTT_ROOTS: [u16; 128] = [
    1, 1729, 2580, 3289, 2642, 630, 1897, 848, 1062, 1919, 193, 797, 2786, 3260, 569, 1746, 296,
    2447, 1339, 1476, 3046, 56, 2240, 1333, 1426, 2094, 535, 2882, 2393, 2879, 1974, 821, 289, 331,
    3253, 1756, 1197, 2304, 2277, 2055, 650, 1977, 2513, 632, 2865, 33, 1320, 1915, 2319, 1435,
    807, 452, 1438, 2868, 1534, 2402, 2647, 2617, 1481, 648, 2474, 3110, 1227, 910, 17, 2761, 583,
    2649, 1637, 723, 2288, 1100, 1409, 2662, 3281, 233, 756, 2156, 3015, 3050, 1703, 1651, 2789,
    1789, 1847, 952, 1461, 2687, 939, 2308, 2437, 2388, 733, 2337, 268, 641, 1584, 2298, 2037,
    3220, 375, 2549, 2090, 1645, 1063, 319, 2773, 757, 2099, 561, 2466, 2594, 2804, 1092, 403,
    1026, 1143, 2150, 2775, 886, 1722, 1212, 1874, 1029, 2110, 2935, 885, 2154,
];

/// kInverseNTTRoots: 17^-bitreverse(i) mod 3329.
const INVERSE_NTT_ROOTS: [u16; 128] = [
    1, 1600, 40, 749, 2481, 1432, 2699, 687, 1583, 2760, 69, 543, 2532, 3136, 1410, 2267, 2508,
    1355, 450, 936, 447, 2794, 1235, 1903, 1996, 1089, 3273, 283, 1853, 1990, 882, 3033, 2419,
    2102, 219, 855, 2681, 1848, 712, 682, 927, 1795, 461, 1891, 2877, 2522, 1894, 1010, 1414, 2009,
    3296, 464, 2697, 816, 1352, 2679, 1274, 1052, 1025, 2132, 1573, 76, 2998, 3040, 1175, 2444,
    394, 1219, 2300, 1455, 2117, 1607, 2443, 554, 1179, 2186, 2303, 2926, 2237, 525, 735, 863,
    2768, 1230, 2572, 556, 3010, 2266, 1684, 1239, 780, 2954, 109, 1292, 1031, 1745, 2688, 3061,
    992, 2596, 941, 892, 1021, 2390, 642, 1868, 2377, 1482, 1540, 540, 1678, 1626, 279, 314, 1173,
    2573, 3096, 48, 667, 1920, 2229, 1041, 2606, 1692, 680, 2746, 568, 3312,
];

/// kModRoots: 17^(2·bitreverse(i)+1) mod 3329, the moduli X² − ζ of the NTT domain's 128 quadratic factors.
const MOD_ROOTS: [u16; 128] = [
    17, 3312, 2761, 568, 583, 2746, 2649, 680, 1637, 1692, 723, 2606, 2288, 1041, 1100, 2229, 1409,
    1920, 2662, 667, 3281, 48, 233, 3096, 756, 2573, 2156, 1173, 3015, 314, 3050, 279, 1703, 1626,
    1651, 1678, 2789, 540, 1789, 1540, 1847, 1482, 952, 2377, 1461, 1868, 2687, 642, 939, 2390,
    2308, 1021, 2437, 892, 2388, 941, 733, 2596, 2337, 992, 268, 3061, 641, 2688, 1584, 1745, 2298,
    1031, 2037, 1292, 3220, 109, 375, 2954, 2549, 780, 2090, 1239, 1645, 1684, 1063, 2266, 319,
    3010, 2773, 556, 757, 2572, 2099, 1230, 561, 2768, 2466, 863, 2594, 735, 2804, 525, 1092, 2237,
    403, 2926, 1026, 2303, 1143, 2186, 2150, 1179, 2775, 554, 886, 2443, 1722, 1607, 1212, 2117,
    1874, 1455, 1029, 2300, 2110, 1219, 2935, 394, 885, 2444, 2154, 1175,
];

/// reduce_once: `x` mod 3329 for 0 <= x < 2·3329, by a mask. BoringSSL leaves the value barrier out here since
/// it blocks vectorization and Clang emits no branch for this select.
#[inline(always)]
fn reduce_once(x: u16) -> u16 {
    debug_assert!(x < 2 * PRIME, "{x} is not below 2q");
    let subtracted = x.wrapping_sub(PRIME);
    let mask = 0u16.wrapping_sub(subtracted >> 15);
    (mask & x) | (!mask & subtracted)
}

/// reduce_partial: a value congruent to any `x` mod 3329 and below 2·3329, by Barrett reduction.
#[inline(always)]
fn reduce_partial(x: u32) -> u32 {
    let product = u64::from(x) * BARRETT_MULTIPLIER;
    let quotient = (product >> BARRETT_SHIFT) as u32;
    x - quotient * u32::from(PRIME)
}

/// reduce: `x` mod 3329 in constant time, for any `x`.
#[inline(always)]
fn reduce(x: u32) -> u16 {
    reduce_once(reduce_partial(x) as u16)
}

/// One layer of the NTT's butterflies (FIPS 203 Algorithm 9): each of STEP blocks takes one root.
/// Intermediate values are not reduced; after the seven layers each is below 15·3329, which fits u16.
#[inline(always)]
fn ntt_layer<const STEP: usize, const OFFSET: usize>(c: &mut [u16; DEGREE]) {
    for (i, block) in c.chunks_exact_mut(2 * OFFSET).enumerate() {
        let step_root = u32::from(NTT_ROOTS[STEP + i]);
        let (evens, odds) = block.split_at_mut(OFFSET);
        for (e, o) in evens.iter_mut().zip(odds) {
            let even = u32::from(*e);
            let odd = reduce_partial(step_root * u32::from(*o));
            *e = (even + odd) as u16;
            *o = (even + 2 * u32::from(PRIME) - odd) as u16;
        }
    }
}

/// scalar_ntt: the NTT in place (FIPS 203 Algorithm 9). 3329 has no 512th root of unity, so the last layer of
/// a full FFT is left off and the output is 128 elements of GF(3329²), consecutive coefficient pairs.
fn scalar_ntt(s: &mut Scalar) {
    ntt_layer::<1, 128>(&mut s.c);
    ntt_layer::<2, 64>(&mut s.c);
    ntt_layer::<4, 32>(&mut s.c);
    ntt_layer::<8, 16>(&mut s.c);
    ntt_layer::<16, 8>(&mut s.c);
    ntt_layer::<32, 4>(&mut s.c);
    ntt_layer::<64, 2>(&mut s.c);
    for c in &mut s.c {
        *c = reduce(u32::from(*c));
    }
}

fn vector_ntt(a: &mut Vector) {
    a.iter_mut().for_each(scalar_ntt);
}

/// One layer of the inverse NTT's butterflies. After the seven layers each value is below 128·3329.
#[inline(always)]
fn inverse_ntt_layer<const STEP: usize, const OFFSET: usize>(c: &mut [u32; DEGREE]) {
    for (i, block) in c.chunks_exact_mut(2 * OFFSET).enumerate() {
        let step_root = u32::from(INVERSE_NTT_ROOTS[STEP + i]);
        let (evens, odds) = block.split_at_mut(OFFSET);
        for (e, o) in evens.iter_mut().zip(odds) {
            let (even, odd) = (*e, *o);
            *e = odd + even;
            *o = reduce_partial(step_root * (128 * u32::from(PRIME) + even - odd));
        }
    }
}

/// scalar_inverse_ntt: NTT⁻¹ in place (FIPS 203 Algorithm 10), leaving off the first layer as scalar_ntt leaves
/// off the last. The final multiplication by 128⁻¹ also reduces fully.
fn scalar_inverse_ntt(s: &mut Scalar) {
    let mut c = s.c.map(u32::from);
    inverse_ntt_layer::<64, 2>(&mut c);
    inverse_ntt_layer::<32, 4>(&mut c);
    inverse_ntt_layer::<16, 8>(&mut c);
    inverse_ntt_layer::<8, 16>(&mut c);
    inverse_ntt_layer::<4, 32>(&mut c);
    inverse_ntt_layer::<2, 64>(&mut c);
    inverse_ntt_layer::<1, 128>(&mut c);
    for (out, c) in s.c.iter_mut().zip(c) {
        *out = reduce(c * INVERSE_DEGREE);
    }
}

fn vector_inverse_ntt(a: &mut Vector) {
    a.iter_mut().for_each(scalar_inverse_ntt);
}

fn scalar_add(lhs: &mut Scalar, rhs: &Scalar) {
    for (l, r) in lhs.c.iter_mut().zip(&rhs.c) {
        *l = reduce_once(*l + r);
    }
}

fn scalar_sub(lhs: &mut Scalar, rhs: &Scalar) {
    for (l, r) in lhs.c.iter_mut().zip(&rhs.c) {
        *l = reduce_once(*l + PRIME - r);
    }
}

/// scalar_mult: the product in the NTT domain (FIPS 203 Algorithm 11 MultiplyNTTs), coefficient pair i an
/// element of GF(3329)[X]/(X² − MOD_ROOTS[i]). Barrett reduction multiplies two reduced values only, hence
/// the intermediate reductions.
fn scalar_mult(out: &mut Scalar, lhs: &Scalar, rhs: &Scalar) {
    let pairs = out
        .c
        .chunks_exact_mut(2)
        .zip(lhs.c.chunks_exact(2).zip(rhs.c.chunks_exact(2)));
    for ((out, (l, r)), &mod_root) in pairs.zip(&MOD_ROOTS) {
        let real_real = u32::from(l[0]) * u32::from(r[0]);
        let img_img = u32::from(l[1]) * u32::from(r[1]);
        let real_img = u32::from(l[0]) * u32::from(r[1]);
        let img_real = u32::from(l[1]) * u32::from(r[0]);
        out[0] = reduce(real_real + u32::from(reduce(img_img)) * u32::from(mod_root));
        out[1] = reduce(img_real + real_img);
    }
}

fn vector_add(lhs: &mut Vector, rhs: &Vector) {
    for (l, r) in lhs.iter_mut().zip(rhs) {
        scalar_add(l, r);
    }
}

/// matrix_mult: m ∘ a, which is Âᵀ ∘ a since m is the standard's Â transposed.
fn matrix_mult(out: &mut Vector, m: &Matrix, a: &Vector) {
    for (out, row) in out.iter_mut().zip(m) {
        scalar_inner_product(out, row, a);
    }
}

/// matrix_mult_transpose: mᵀ ∘ a, which is Â ∘ a.
fn matrix_mult_transpose(out: &mut Vector, m: &Matrix, a: &Vector) {
    for (i, out) in out.iter_mut().enumerate() {
        *out = ZERO;
        for (row, a) in m.iter().zip(a) {
            let mut product = ZERO;
            scalar_mult(&mut product, &row[i], a);
            scalar_add(out, &product);
        }
    }
}

fn scalar_inner_product(out: &mut Scalar, lhs: &Vector, rhs: &Vector) {
    *out = ZERO;
    for (l, r) in lhs.iter().zip(rhs) {
        let mut product = ZERO;
        scalar_mult(&mut product, l, r);
        scalar_add(out, &product);
    }
}

/// SHAKE128's block, which rejection sampling reads whole; it holds 56 three-byte pairs of candidates.
const SHAKE128_RATE: usize = 168;

/// scalar_from_keccak_block_vartime: appends the candidates of one block below 3329 to `out` from `done` on,
/// two pairs at a time without a branch while the coefficients cannot run out, then one pair at a time.
fn scalar_from_keccak_block_vartime(
    out: &mut Scalar,
    done: &mut usize,
    block: &[u8; SHAKE128_RATE],
) {
    const STEP: usize = 2;
    let mut i = 0;
    while i <= SHAKE128_RATE - 3 * STEP && *done <= DEGREE - 2 * STEP {
        let mut d = [0u16; 2 * STEP];
        for k in 0..STEP {
            let (b0, b1, b2) = (block[i + 3 * k], block[i + 3 * k + 1], block[i + 3 * k + 2]);
            d[2 * k] = u16::from(b0) + 256 * u16::from(b1 % 16);
            d[2 * k + 1] = u16::from(b1 / 16) + 16 * u16::from(b2);
        }
        for d in d {
            out.c[*done] = d;
            *done += usize::from(d < PRIME);
        }
        i += 3 * STEP;
    }
    while i < SHAKE128_RATE && *done < DEGREE {
        let d1 = u16::from(block[i]) + 256 * u16::from(block[i + 1] % 16);
        let d2 = u16::from(block[i + 1] / 16) + 16 * u16::from(block[i + 2]);
        if d1 < PRIME {
            out.c[*done] = d1;
            *done += 1;
        }
        if d2 < PRIME && *done < DEGREE {
            out.c[*done] = d2;
            *done += 1;
        }
        i += 3;
    }
}

/// scalar_from_keccak_vartime: FIPS 203 Algorithm 7 SampleNTT, rejection sampling a SHAKE128 stream into
/// uniform coefficients. It reads public input only (ρ and the indices).
fn scalar_from_keccak_vartime(out: &mut Scalar, keccak_ctx: &mut KeccakSt) {
    debug_assert!(keccak_ctx.at_squeeze_block_start() && keccak_ctx.rate_bytes() == SHAKE128_RATE);
    let mut done = 0;
    while done < DEGREE {
        let mut block = [0; SHAKE128_RATE];
        keccak_ctx.squeeze(&mut block);
        scalar_from_keccak_block_vartime(out, &mut done, &block);
    }
}

/// scalar_centered_binomial_distribution_eta_2: each coefficient the difference of two 2-bit popcounts of
/// `entropy`, so −2..2 (FIPS 203 Algorithm 8 SamplePolyCBD_2). The wrap to q is a mask; BoringSSL notes the
/// narrow range tempts Clang to branch when written as reduce_once.
fn scalar_centered_binomial_distribution_eta_2(out: &mut Scalar, entropy: &[u8; 128]) {
    let coefficient = |nibble: u16| {
        let value = ((nibble & 1) + ((nibble >> 1) & 1))
            .wrapping_sub(((nibble >> 2) & 1) + ((nibble >> 3) & 1));
        let mask = 0u16.wrapping_sub(value >> 15);
        (value.wrapping_add(PRIME) & mask) | (value & !mask)
    };
    for (pair, &byte) in out.c.chunks_exact_mut(2).zip(entropy) {
        pair[0] = coefficient(u16::from(byte & 0xf));
        pair[1] = coefficient(u16::from(byte >> 4));
    }
}

/// scalar_centered_binomial_distribution_eta_2_with_prf: SamplePolyCBD_2(PRF_2(`input`)).
fn scalar_centered_binomial_distribution_eta_2_with_prf(out: &mut Scalar, input: &[u8; 33]) {
    let mut entropy = [0u8; 2 * 2 * DEGREE / 8];
    prf(&mut entropy, input);
    scalar_centered_binomial_distribution_eta_2(out, &entropy);
}

/// vector_generate_secret_eta_2: a noise vector from `seed`, one PRF counter value per entry, advancing
/// `counter`.
fn vector_generate_secret_eta_2(out: &mut Vector, counter: &mut u8, seed: &[u8; 32]) {
    let mut input = [0u8; 33];
    input[..32].copy_from_slice(seed);
    for s in out {
        input[32] = *counter;
        *counter += 1;
        scalar_centered_binomial_distribution_eta_2_with_prf(s, &input);
    }
}

/// matrix_expand: the matrix from ρ (FIPS 203 Algorithm 13 lines 3 to 7), entry (i, j) sampled from
/// SHAKE128(ρ ‖ i ‖ j). The standard's Â[i, j] samples ρ ‖ j ‖ i, so this is Â transposed.
fn matrix_expand(out: &mut Matrix, rho: &[u8; 32]) {
    let mut input = [0u8; 34];
    input[..32].copy_from_slice(rho);
    for (i, row) in out.iter_mut().enumerate() {
        for (j, entry) in row.iter_mut().enumerate() {
            input[32] = i as u8;
            input[33] = j as u8;
            let mut keccak_ctx = KeccakSt::new(KeccakConfig::Shake128);
            keccak_ctx.absorb(&input);
            scalar_from_keccak_vartime(entry, &mut keccak_ctx);
        }
    }
}

/// scalar_encode<12>: ByteEncode_12 (FIPS 203 Algorithm 5), two coefficients into three bytes, least
/// significant bit first.
fn scalar_encode_12(out: &mut [u8; ENCODED_SCALAR_SIZE], s: &Scalar) {
    let (out, _) = out.as_chunks_mut::<3>();
    for (out, pair) in out.iter_mut().zip(s.c.chunks_exact(2)) {
        let (s0, s1) = (pair[0], pair[1]);
        debug_assert!((s0 | s1) < (1 << 12));
        *out = [s0 as u8, ((s0 >> 8) | (s1 << 4)) as u8, (s1 >> 4) as u8];
    }
}

/// scalar_encode<10>: ByteEncode_10, four coefficients into five bytes.
fn scalar_encode_10(out: &mut [u8; COMPRESSED_SCALAR_SIZE], s: &Scalar) {
    let (out, _) = out.as_chunks_mut::<5>();
    for (out, quad) in out.iter_mut().zip(s.c.chunks_exact(4)) {
        let (s0, s1, s2, s3) = (quad[0], quad[1], quad[2], quad[3]);
        debug_assert!((s0 | s1 | s2 | s3) < (1 << 10));
        *out = [
            s0 as u8,
            ((s0 >> 8) | (s1 << 2)) as u8,
            ((s1 >> 6) | (s2 << 4)) as u8,
            ((s2 >> 4) | (s3 << 6)) as u8,
            (s3 >> 2) as u8,
        ];
    }
}

/// scalar_encode<4>: ByteEncode_4, two coefficients per byte.
fn scalar_encode_4(out: &mut [u8; 4 * DEGREE / 8], s: &Scalar) {
    for (out, pair) in out.iter_mut().zip(s.c.chunks_exact(2)) {
        debug_assert!((pair[0] | pair[1]) < (1 << 4));
        *out = (pair[0] | (pair[1] << 4)) as u8;
    }
}

/// scalar_encode<1>: ByteEncode_1, eight coefficients per byte.
fn scalar_encode_1(out: &mut [u8; DEGREE / 8], s: &Scalar) {
    for (out, bits) in out.iter_mut().zip(s.c.chunks_exact(8)) {
        let mut out_byte = 0u8;
        for (j, &bit) in bits.iter().enumerate() {
            debug_assert!(bit <= 1);
            out_byte |= (bit as u8) << j;
        }
        *out = out_byte;
    }
}

fn vector_encode_12(out: &mut [u8; ENCODED_VECTOR_SIZE], a: &Vector) {
    let (out, _) = out.as_chunks_mut::<ENCODED_SCALAR_SIZE>();
    for (out, s) in out.iter_mut().zip(a) {
        scalar_encode_12(out, s);
    }
}

fn vector_encode_10(out: &mut [u8; COMPRESSED_VECTOR_SIZE], a: &Vector) {
    let (out, _) = out.as_chunks_mut::<COMPRESSED_SCALAR_SIZE>();
    for (out, s) in out.iter_mut().zip(a) {
        scalar_encode_10(out, s);
    }
}

/// scalar_decode<10>: ByteDecode_10 (FIPS 203 Algorithm 6), infallible since every 10-bit value is below q.
fn scalar_decode_10(out: &mut Scalar, input: &[u8; COMPRESSED_SCALAR_SIZE]) {
    let (input, _) = input.as_chunks::<5>();
    for (quad, i) in out.c.chunks_exact_mut(4).zip(input) {
        quad[0] = u16::from(i[0]) | (u16::from(i[1] & 0x03) << 8);
        quad[1] = u16::from(i[1] >> 2) | (u16::from(i[2] & 0x0f) << 6);
        quad[2] = u16::from(i[2] >> 4) | (u16::from(i[3] & 0x3f) << 4);
        quad[3] = u16::from(i[3] >> 6) | (u16::from(i[4]) << 2);
    }
}

/// scalar_decode<4>: ByteDecode_4.
fn scalar_decode_4(out: &mut Scalar, input: &[u8; 4 * DEGREE / 8]) {
    for (pair, &i) in out.c.chunks_exact_mut(2).zip(input) {
        pair[0] = u16::from(i & 0x0f);
        pair[1] = u16::from(i >> 4);
    }
}

/// scalar_decode<1>: ByteDecode_1.
fn scalar_decode_1(out: &mut Scalar, input: &[u8; DEGREE / 8]) {
    for (bits, &byte) in out.c.chunks_exact_mut(8).zip(input) {
        for (j, bit) in bits.iter_mut().enumerate() {
            *bit = u16::from((byte >> j) & 1);
        }
    }
}

/// scalar_decode_12: ByteDecode_12, refusing a coefficient of q or more (FIPS 203 §7.2's modulus check). It
/// branches on its input, which is a public key or, in the test-only expanded key format, a secret whose
/// validity may leak.
#[cfg(test)]
fn scalar_decode_12(out: &mut Scalar, input: &[u8; ENCODED_SCALAR_SIZE]) -> bool {
    let (input, _) = input.as_chunks::<3>();
    for (pair, i) in out.c.chunks_exact_mut(2).zip(input) {
        let s0 = u16::from(i[0]) | (u16::from(i[1] & 0x0f) << 8);
        let s1 = u16::from(i[1] >> 4) | (u16::from(i[2]) << 4);
        if s0 >= PRIME || s1 >= PRIME {
            return false;
        }
        pair[0] = s0;
        pair[1] = s1;
    }
    true
}

fn vector_decode_10(out: &mut Vector, input: &[u8; COMPRESSED_VECTOR_SIZE]) {
    let (input, _) = input.as_chunks::<COMPRESSED_SCALAR_SIZE>();
    for (s, input) in out.iter_mut().zip(input) {
        scalar_decode_10(s, input);
    }
}

#[cfg(test)]
fn vector_decode_12(out: &mut Vector, input: &[u8; ENCODED_VECTOR_SIZE]) -> bool {
    let (input, _) = input.as_chunks::<ENCODED_SCALAR_SIZE>();
    out.iter_mut()
        .zip(input)
        .all(|(s, input)| scalar_decode_12(s, input))
}

/// compress: Compress_d (FIPS 203 §4.2.1), round(2^`bits`/q · x) mod 2^`bits`. The Barrett quotient is
/// rounded by masks on the remainder, so neither depends on a branch.
#[inline(always)]
fn compress(x: u16, bits: u32) -> u16 {
    let shifted = u32::from(x) << bits;
    let product = u64::from(shifted) * BARRETT_MULTIPLIER;
    let quotient = (product >> BARRETT_SHIFT) as u32;
    let remainder = shifted - quotient * u32::from(PRIME);
    debug_assert!(remainder < 2 * u32::from(PRIME));
    // 0 <= remainder <= q/2 rounds down; q/2 < remainder <= 3q/2 rounds to 1; above, to 2.
    let remainder = remainder as CryptoWord;
    let mut quotient = quotient as CryptoWord;
    quotient += 1 & constant_time_lt_w(CryptoWord::from(HALF_PRIME), remainder);
    quotient += 1 & constant_time_lt_w(CryptoWord::from(PRIME + HALF_PRIME), remainder);
    (quotient & ((1 << bits) - 1)) as u16
}

/// decompress: Decompress_d, round(q/2^`bits` · x), by shifts since the divisor is a power of two.
#[inline(always)]
fn decompress(x: u16, bits: u32) -> u16 {
    let product = u32::from(x) * u32::from(PRIME);
    let power = 1u32 << bits;
    let remainder = product & (power - 1);
    let lower = product >> bits;
    (lower + (remainder >> (bits - 1))) as u16
}

fn scalar_compress(s: &mut Scalar, bits: u32) {
    for c in &mut s.c {
        *c = compress(*c, bits);
    }
}

fn scalar_decompress(s: &mut Scalar, bits: u32) {
    for c in &mut s.c {
        *c = decompress(*c, bits);
    }
}

fn vector_compress(a: &mut Vector, bits: u32) {
    a.iter_mut().for_each(|s| scalar_compress(s, bits));
}

fn vector_decompress(a: &mut Vector, bits: u32) {
    a.iter_mut().for_each(|s| scalar_decompress(s, bits));
}

/// The ciphertext's halves: u, compressed to DU bits, and v, compressed to DV bits.
fn split_ciphertext(
    ciphertext: &[u8; MLKEM768_CIPHERTEXT_BYTES],
) -> (
    &[u8; COMPRESSED_VECTOR_SIZE],
    &[u8; DV as usize * DEGREE / 8],
) {
    let (u, v) = ciphertext.split_at(COMPRESSED_VECTOR_SIZE);
    (
        u.try_into().expect("u's length"),
        v.try_into().expect("v's length"),
    )
}

/// decrypt_cpa: K-PKE.Decrypt (FIPS 203 Algorithm 15), the 32-byte message `ciphertext` encrypts under ŝ.
fn decrypt_cpa(
    priv_key: &Mlkem768PrivateKey,
    ciphertext: &[u8; MLKEM768_CIPHERTEXT_BYTES],
) -> [u8; 32] {
    let (u_bytes, v_bytes) = split_ciphertext(ciphertext);
    let mut u = [ZERO; RANK];
    vector_decode_10(&mut u, u_bytes);
    vector_decompress(&mut u, DU);
    vector_ntt(&mut u);
    let mut v = ZERO;
    scalar_decode_4(&mut v, v_bytes);
    scalar_decompress(&mut v, DV);
    let mut mask = ZERO;
    scalar_inner_product(&mut mask, &priv_key.s, &u);
    scalar_inverse_ntt(&mut mask);
    scalar_sub(&mut v, &mask);
    scalar_compress(&mut v, 1);
    let mut out = [0; 32];
    scalar_encode_1(&mut out, &v);
    out
}

/// mlkem_marshal_public_key: ek = ByteEncode_12(t̂) ‖ ρ.
fn marshal_public_key(out: &mut [u8; MLKEM768_PUBLIC_KEY_BYTES], pub_key: &Mlkem768PublicKey) {
    let (t, rho) = out.split_at_mut(ENCODED_VECTOR_SIZE);
    vector_encode_12(t.try_into().expect("t̂'s length"), &pub_key.t);
    rho.copy_from_slice(&pub_key.rho);
}

/// encrypt_cpa: K-PKE.Encrypt (FIPS 203 Algorithm 14) of `message` with `randomness`. Without the
/// Fujisaki-Okamoto transform this is not CCA secure: lattice schemes are open to decryption-failure oracles.
fn encrypt_cpa(
    pub_key: &Mlkem768PublicKey,
    message: &[u8; 32],
    randomness: &[u8; 32],
) -> [u8; MLKEM768_CIPHERTEXT_BYTES] {
    let mut counter = 0u8;
    let mut secret = [ZERO; RANK];
    vector_generate_secret_eta_2(&mut secret, &mut counter, randomness);
    vector_ntt(&mut secret);
    let mut error = [ZERO; RANK];
    vector_generate_secret_eta_2(&mut error, &mut counter, randomness);
    let mut input = [0u8; 33];
    input[..32].copy_from_slice(randomness);
    input[32] = counter;
    let mut scalar_error = ZERO;
    scalar_centered_binomial_distribution_eta_2_with_prf(&mut scalar_error, &input);
    let mut u = [ZERO; RANK];
    matrix_mult(&mut u, &pub_key.m, &secret);
    vector_inverse_ntt(&mut u);
    vector_add(&mut u, &error);
    let mut v = ZERO;
    scalar_inner_product(&mut v, &pub_key.t, &secret);
    scalar_inverse_ntt(&mut v);
    scalar_add(&mut v, &scalar_error);
    let mut expanded_message = ZERO;
    scalar_decode_1(&mut expanded_message, message);
    scalar_decompress(&mut expanded_message, 1);
    scalar_add(&mut v, &expanded_message);

    let mut out = [0; MLKEM768_CIPHERTEXT_BYTES];
    let (u_bytes, v_bytes) = out.split_at_mut(COMPRESSED_VECTOR_SIZE);
    vector_compress(&mut u, DU);
    vector_encode_10(u_bytes.try_into().expect("u's length"), &u);
    scalar_compress(&mut v, DV);
    scalar_encode_4(v_bytes.try_into().expect("v's length"), &v);
    out
}

/// BCM_mlkem768_generate_key_external_seed: ML-KEM.KeyGen_internal (FIPS 203 Algorithm 16) from the seed
/// d ‖ z, writing the encapsulation key to `out_encoded_public_key`. MLKEM768_generate_key's seed comes from
/// the caller's CSPRNG, since the stack draws all its randomness from the one it is handed.
pub fn mlkem768_generate_key_external_seed(
    out_encoded_public_key: &mut [u8; MLKEM768_PUBLIC_KEY_BYTES],
    seed: &[u8; MLKEM_SEED_BYTES],
) -> Box<Mlkem768PrivateKey> {
    let (d, z) = seed.split_at(32);
    let mut augmented_seed = [0u8; 33];
    augmented_seed[..32].copy_from_slice(d);
    augmented_seed[32] = RANK as u8;
    let hashed = hash_g(&augmented_seed);
    let (rho, sigma) = hashed.split_at(32);
    let rho: &[u8; 32] = rho.try_into().expect("ρ's length");
    let sigma: &[u8; 32] = sigma.try_into().expect("σ's length");

    let mut priv_key = Box::new(Mlkem768PrivateKey {
        pub_key: Mlkem768PublicKey {
            t: [ZERO; RANK],
            rho: *rho,
            public_key_hash: [0; 32],
            m: [[ZERO; RANK]; RANK],
        },
        s: [ZERO; RANK],
        fo_failure_secret: z.try_into().expect("z's length"),
    });
    matrix_expand(&mut priv_key.pub_key.m, rho);
    let mut counter = 0u8;
    vector_generate_secret_eta_2(&mut priv_key.s, &mut counter, sigma);
    vector_ntt(&mut priv_key.s);
    let mut error = [ZERO; RANK];
    vector_generate_secret_eta_2(&mut error, &mut counter, sigma);
    vector_ntt(&mut error);
    let Mlkem768PrivateKey { pub_key, s, .. } = &mut *priv_key;
    matrix_mult_transpose(&mut pub_key.t, &pub_key.m, s);
    vector_add(&mut pub_key.t, &error);

    marshal_public_key(out_encoded_public_key, pub_key);
    pub_key.public_key_hash = hash_h(out_encoded_public_key);
    priv_key
}

/// MLKEM768_decap: ML-KEM.Decaps_internal (FIPS 203 Algorithm 18), the shared key `ciphertext` encapsulates,
/// or the implicit-rejection key J(z ‖ c) when re-encrypting the decrypted message does not reproduce it.
/// BCM_mlkem768_decap's refusal of a wrong-length ciphertext is the parameter's type.
pub fn mlkem768_decap(
    ciphertext: &[u8; MLKEM768_CIPHERTEXT_BYTES],
    priv_key: &Mlkem768PrivateKey,
) -> [u8; MLKEM_SHARED_SECRET_BYTES] {
    let mut decrypted = [0u8; 64];
    decrypted[..32].copy_from_slice(&decrypt_cpa(priv_key, ciphertext));
    decrypted[32..].copy_from_slice(&priv_key.pub_key.public_key_hash);
    let key_and_randomness = hash_g(&decrypted);
    let (key, randomness) = key_and_randomness.split_at(32);
    let expected_ciphertext = encrypt_cpa(
        &priv_key.pub_key,
        decrypted[..32].try_into().expect("m's length"),
        randomness.try_into().expect("r's length"),
    );
    let failure_key = kdf(&priv_key.fo_failure_secret, ciphertext);

    // The comparison reads every byte and the key is chosen by a mask, so which key results is not visible
    // in timing or memory access.
    let mask = constant_time_eq_int_8(crypto_memcmp(ciphertext, &expected_ciphertext), 0);
    let mut out = [0u8; MLKEM_SHARED_SECRET_BYTES];
    for ((out, &key), &failure) in out.iter_mut().zip(key).zip(&failure_key) {
        *out = constant_time_select_8(CryptoWord::from(mask), key, failure);
    }
    out
}

#[cfg(test)]
impl Mlkem768PrivateKey {
    /// BCM_mlkem768_public_of_private.
    pub fn public_key(&self) -> &Mlkem768PublicKey {
        &self.pub_key
    }
}

/// MLKEM768_private_key_from_seed: the key ML-KEM.KeyGen_internal derives from a 64-byte `seed`; None for any
/// other length.
#[cfg(test)]
pub fn mlkem768_private_key_from_seed(seed: &[u8]) -> Option<Box<Mlkem768PrivateKey>> {
    let seed: &[u8; MLKEM_SEED_BYTES] = seed.try_into().ok()?;
    let mut public_key = [0; MLKEM768_PUBLIC_KEY_BYTES];
    Some(mlkem768_generate_key_external_seed(&mut public_key, seed))
}

/// MLKEM768_marshal_public_key.
#[cfg(test)]
pub fn mlkem768_marshal_public_key(pub_key: &Mlkem768PublicKey) -> [u8; MLKEM768_PUBLIC_KEY_BYTES] {
    let mut out = [0; MLKEM768_PUBLIC_KEY_BYTES];
    marshal_public_key(&mut out, pub_key);
    out
}

/// mlkem_parse_public_key_with_trailing_data: an encapsulation key from the front of `input`, refused when a
/// coefficient of t̂ is q or more, and the rest of `input`.
#[cfg(test)]
fn parse_public_key_with_trailing_data(input: &[u8]) -> Option<(Mlkem768PublicKey, &[u8])> {
    let (t_bytes, rest) = input.split_at_checked(ENCODED_VECTOR_SIZE)?;
    let (rho, rest) = rest.split_at_checked(32)?;
    let mut pub_key = Mlkem768PublicKey {
        t: [ZERO; RANK],
        rho: rho.try_into().expect("ρ's length"),
        public_key_hash: hash_h(&input[..MLKEM768_PUBLIC_KEY_BYTES]),
        m: [[ZERO; RANK]; RANK],
    };
    if !vector_decode_12(&mut pub_key.t, t_bytes.try_into().expect("t̂'s length")) {
        return None;
    }
    matrix_expand(&mut pub_key.m, &pub_key.rho);
    Some((pub_key, rest))
}

/// MLKEM768_parse_public_key: an encapsulation key that is the whole of `input`.
#[cfg(test)]
pub fn mlkem768_parse_public_key(input: &[u8]) -> Option<Box<Mlkem768PublicKey>> {
    match parse_public_key_with_trailing_data(input)? {
        (pub_key, []) => Some(Box::new(pub_key)),
        _ => None,
    }
}

/// BCM_mlkem768_parse_private_key: the expanded decapsulation key ByteEncode_12(ŝ) ‖ ek ‖ H(ek) ‖ z (FIPS 203
/// §7.3), refused when H(ek) is not the key's hash or a coefficient is q or more.
#[cfg(test)]
pub fn mlkem768_parse_private_key(input: &[u8]) -> Option<Box<Mlkem768PrivateKey>> {
    let (s_bytes, rest) = input.split_at_checked(ENCODED_VECTOR_SIZE)?;
    let mut s = [ZERO; RANK];
    if !vector_decode_12(&mut s, s_bytes.try_into().expect("ŝ's length")) {
        return None;
    }
    let (pub_key, rest) = parse_public_key_with_trailing_data(rest)?;
    let (public_key_hash, rest) = rest.split_at_checked(32)?;
    if public_key_hash != pub_key.public_key_hash {
        return None;
    }
    let fo_failure_secret = rest.try_into().ok()?;
    Some(Box::new(Mlkem768PrivateKey {
        pub_key,
        s,
        fo_failure_secret,
    }))
}

/// BCM_mlkem768_marshal_private_key: the expanded decapsulation key.
#[cfg(test)]
pub fn mlkem768_marshal_private_key(priv_key: &Mlkem768PrivateKey) -> Vec<u8> {
    let mut s = [0; ENCODED_VECTOR_SIZE];
    vector_encode_12(&mut s, &priv_key.s);
    [
        &s[..],
        &mlkem768_marshal_public_key(&priv_key.pub_key),
        &priv_key.pub_key.public_key_hash,
        &priv_key.fo_failure_secret,
    ]
    .concat()
}

/// BCM_mlkem768_encap_external_entropy: ML-KEM.Encaps_internal (FIPS 203 Algorithm 17) with the randomness m
/// `entropy`: the ciphertext and the shared key. Only a server encapsulates; the tests drive decapsulation
/// with it.
#[cfg(test)]
pub fn mlkem768_encap_external_entropy(
    pub_key: &Mlkem768PublicKey,
    entropy: &[u8; BCM_MLKEM_ENCAP_ENTROPY],
) -> (
    [u8; MLKEM768_CIPHERTEXT_BYTES],
    [u8; MLKEM_SHARED_SECRET_BYTES],
) {
    let key_and_randomness = hash_g(&[&entropy[..], &pub_key.public_key_hash].concat());
    let (key, randomness) = key_and_randomness.split_at(32);
    let ciphertext = encrypt_cpa(pub_key, entropy, randomness.try_into().expect("r's length"));
    (ciphertext, key.try_into().expect("K's length"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Basic768: a key from a seed round-trips through both encodings, a public key with an unreduced first
    /// coefficient or a private key with a wrong hash or an unreduced coefficient is refused, and encapsulating
    /// to the key decapsulates, also with the reparsed private key.
    #[test]
    fn basic768() {
        let seed: [u8; MLKEM_SEED_BYTES] = std::array::from_fn(|i| (i * 31 + 7) as u8);
        let mut encoded_public_key = [0; MLKEM768_PUBLIC_KEY_BYTES];
        let priv_key = mlkem768_generate_key_external_seed(&mut encoded_public_key, &seed);
        let priv2 = mlkem768_private_key_from_seed(&seed).unwrap();
        assert_eq!(
            mlkem768_marshal_private_key(&priv_key),
            mlkem768_marshal_private_key(&priv2)
        );

        let mut invalid = encoded_public_key;
        invalid[..2].fill(0xff);
        assert!(mlkem768_parse_public_key(&invalid).is_none());
        let pub_key = mlkem768_parse_public_key(&encoded_public_key).unwrap();
        assert_eq!(mlkem768_marshal_public_key(&pub_key), encoded_public_key);
        assert_eq!(
            mlkem768_marshal_public_key(priv_key.public_key()),
            encoded_public_key
        );
        assert!(mlkem768_parse_public_key(&encoded_public_key[1..]).is_none());
        assert!(mlkem768_parse_public_key(&[&encoded_public_key[..], &[0]].concat()).is_none());

        let encoded_private_key = mlkem768_marshal_private_key(&priv_key);
        assert_eq!(encoded_private_key.len(), BCM_MLKEM768_PRIVATE_KEY_BYTES);
        let mut invalid = encoded_private_key.clone();
        invalid[..2].fill(0xff);
        assert!(mlkem768_parse_private_key(&invalid).is_none());
        // The last 64 bytes are H(ek) and z: flip a bit of the hash.
        let mut invalid = encoded_private_key.clone();
        let n = invalid.len();
        invalid[n - 33] ^= 1;
        assert!(mlkem768_parse_private_key(&invalid).is_none());
        let priv2 = mlkem768_parse_private_key(&encoded_private_key).unwrap();
        assert_eq!(mlkem768_marshal_private_key(&priv2), encoded_private_key);

        let (ciphertext, shared_secret) = mlkem768_encap_external_entropy(&pub_key, &[0x42; 32]);
        assert_eq!(mlkem768_decap(&ciphertext, &priv_key), shared_secret);
        assert_eq!(mlkem768_decap(&ciphertext, &priv2), shared_secret);
    }

    /// A ciphertext that is not the re-encryption of what it decrypts to yields J(z ‖ c), the implicit
    /// rejection key, not the encapsulated one.
    #[test]
    fn implicit_rejection() {
        let seed = [7u8; MLKEM_SEED_BYTES];
        let mut encoded_public_key = [0; MLKEM768_PUBLIC_KEY_BYTES];
        let priv_key = mlkem768_generate_key_external_seed(&mut encoded_public_key, &seed);
        let (mut ciphertext, shared_secret) =
            mlkem768_encap_external_entropy(priv_key.public_key(), &[1; 32]);
        ciphertext[0] ^= 1;
        let rejected = mlkem768_decap(&ciphertext, &priv_key);
        assert_ne!(rejected, shared_secret);
        assert_eq!(rejected, kdf(&seed[32..].try_into().unwrap(), &ciphertext));
    }

    /// Compress_d and Decompress_d at each d the scheme uses, against FIPS 203 §4.2.1's rounding computed
    /// exactly: round(a / b) = floor((2a + b) / 2b), halves rounding up.
    #[test]
    fn compress_and_decompress_round() {
        let q = u32::from(PRIME);
        for bits in [1, DV, DU] {
            for x in 0..PRIME {
                let expected = ((u32::from(x) << (bits + 1)) + q) / (2 * q) % (1 << bits);
                assert_eq!(
                    u32::from(compress(x, bits)),
                    expected,
                    "Compress_{bits}({x})"
                );
            }
            for y in 0..1u16 << bits {
                let expected = (2 * q * u32::from(y) + (1 << bits)) >> (bits + 1);
                assert_eq!(
                    u32::from(decompress(y, bits)),
                    expected,
                    "Decompress_{bits}({y})"
                );
            }
        }
    }
}
