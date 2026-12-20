//! BoringSSL's crypto/fipsmodule/mldsa (mldsa.cc.inc), FIPS 204 (Module-Lattice-Based Digital Signature
//! Standard): ML-DSA-44, -65 and -87 verification as crypto/mldsa/mldsa.cc's MLDSA*_parse_public_key,
//! MLDSA*_marshal_public_key and MLDSA*_verify expose it. The stack only verifies a peer's signature, which reads
//! public data alone, so signing and private keys are not ported; key generation's public half is, test-only,
//! for the tests that derive keys from seeds. BoringSSL's two- and four-way Keccak paths compute the same
//! matrix as the one-way path ported here.

use crate::crypto::fipsmodule::keccak::{KeccakConfig, KeccakSt, boringssl_keccak};
use crate::crypto::internal::{CryptoWord, constant_time_select_32};

const DEGREE: usize = 256;
const RHO_BYTES: usize = 32;
const TR_BYTES: usize = 64;
pub const MLDSA_MU_BYTES: usize = 64;
#[cfg(test)]
pub const MLDSA_SEED_BYTES: usize = 32;
#[cfg(test)]
const SIGMA_BYTES: usize = 64;
#[cfg(test)]
const K_BYTES: usize = 32;

/// 2^23 − 2^13 + 1.
const PRIME: u32 = 8380417;
/// −q⁻¹ mod 2^32.
const PRIME_NEG_INVERSE: u32 = 4236238847;
const DROPPED_BITS: u32 = 13;
const HALF_PRIME: u32 = (PRIME - 1) / 2;
/// 256⁻¹ · R² mod q: 256⁻¹ converted to Montgomery form twice.
const INVERSE_DEGREE_DOUBLE_MONTGOMERY: u32 = 41978;

/// FIPS 204 §4 Table 1 and Table 2, by k: ML-DSA-44 has k = 4, ML-DSA-65 k = 6, ML-DSA-87 k = 8.
const fn l_of(k: usize) -> usize {
    match k {
        4 => 4,
        6 => 5,
        8 => 7,
        _ => panic!("ML-DSA's k is 4, 6 or 8"),
    }
}

const fn tau(k: usize) -> usize {
    match k {
        4 => 39,
        6 => 49,
        _ => 60,
    }
}

/// λ/8: half the length of the commitment hash c̃.
const fn lambda_bytes(k: usize) -> usize {
    match k {
        4 => 128 / 8,
        6 => 192 / 8,
        _ => 256 / 8,
    }
}

const fn gamma1_bits(k: usize) -> u32 {
    if k == 4 { 17 } else { 19 }
}

const fn gamma1(k: usize) -> u32 {
    1 << gamma1_bits(k)
}

const fn scalar_le_gamma1_bytes(k: usize) -> usize {
    (gamma1_bits(k) as usize + 1) * DEGREE / 8
}

const fn w1_coeffs_bits(k: usize) -> usize {
    if k == 4 { 6 } else { 4 }
}

const fn w1_scalar_bytes(k: usize) -> usize {
    w1_coeffs_bits(k) * DEGREE / 8
}

/// (q − 1)/γ2.
const fn prime_minus_one_over_gamma2(k: usize) -> u32 {
    if k == 4 { 88 } else { 32 }
}

const fn gamma2(k: usize) -> u32 {
    (PRIME - 1) / prime_minus_one_over_gamma2(k)
}

const fn beta(k: usize) -> u32 {
    match k {
        4 => 78,
        6 => 196,
        _ => 120,
    }
}

const fn omega(k: usize) -> usize {
    match k {
        4 => 80,
        6 => 55,
        _ => 75,
    }
}

#[cfg(test)]
const fn eta(k: usize) -> u32 {
    if k == 6 { 4 } else { 2 }
}

const fn public_key_bytes(k: usize) -> usize {
    RHO_BYTES + 320 * k
}

const fn signature_bytes(k: usize) -> usize {
    2 * lambda_bytes(k) + l_of(k) * scalar_le_gamma1_bytes(k) + omega(k) + k
}

pub const MLDSA44_PUBLIC_KEY_BYTES: usize = public_key_bytes(4);
pub const MLDSA44_SIGNATURE_BYTES: usize = signature_bytes(4);
pub const MLDSA65_PUBLIC_KEY_BYTES: usize = public_key_bytes(6);
pub const MLDSA65_SIGNATURE_BYTES: usize = signature_bytes(6);
pub const MLDSA87_PUBLIC_KEY_BYTES: usize = public_key_bytes(8);
pub const MLDSA87_SIGNATURE_BYTES: usize = signature_bytes(8);
const _: () = assert!(MLDSA44_PUBLIC_KEY_BYTES == 1312 && MLDSA44_SIGNATURE_BYTES == 2420);
const _: () = assert!(MLDSA65_PUBLIC_KEY_BYTES == 1952 && MLDSA65_SIGNATURE_BYTES == 3309);
const _: () = assert!(MLDSA87_PUBLIC_KEY_BYTES == 2592 && MLDSA87_SIGNATURE_BYTES == 4627);

/// A polynomial of Z_q[X]/(X^256 + 1), or its NTT; reduced (below q) except where a function says otherwise.
#[derive(Clone, Copy, Debug)]
struct Scalar {
    c: [u32; DEGREE],
}

const ZERO: Scalar = Scalar { c: [0; DEGREE] };

/// A public key (FIPS 204 Algorithm 23 pkDecode): ρ, t1, and tr = H(pk), which the message representative
/// hashes.
#[derive(Clone, Debug)]
pub struct MldsaPublicKey<const K: usize> {
    rho: [u8; RHO_BYTES],
    t1: [Scalar; K],
    public_key_hash: [u8; TR_BYTES],
}

pub type Mldsa44PublicKey = MldsaPublicKey<4>;
pub type Mldsa65PublicKey = MldsaPublicKey<6>;
pub type Mldsa87PublicKey = MldsaPublicKey<8>;

/// kNTTRootsMontgomery: montgomery_transform(1753^bitreverse(i) mod q), the NTT's 256 roots in Montgomery
/// form.
const NTT_ROOTS_MONTGOMERY: [u32; 256] = [
    4193792, 25847, 5771523, 7861508, 237124, 7602457, 7504169, 466468, 1826347, 2353451, 8021166,
    6288512, 3119733, 5495562, 3111497, 2680103, 2725464, 1024112, 7300517, 3585928, 7830929,
    7260833, 2619752, 6271868, 6262231, 4520680, 6980856, 5102745, 1757237, 8360995, 4010497,
    280005, 2706023, 95776, 3077325, 3530437, 6718724, 4788269, 5842901, 3915439, 4519302, 5336701,
    3574422, 5512770, 3539968, 8079950, 2348700, 7841118, 6681150, 6736599, 3505694, 4558682,
    3507263, 6239768, 6779997, 3699596, 811944, 531354, 954230, 3881043, 3900724, 5823537, 2071892,
    5582638, 4450022, 6851714, 4702672, 5339162, 6927966, 3475950, 2176455, 6795196, 7122806,
    1939314, 4296819, 7380215, 5190273, 5223087, 4747489, 126922, 3412210, 7396998, 2147896,
    2715295, 5412772, 4686924, 7969390, 5903370, 7709315, 7151892, 8357436, 7072248, 7998430,
    1349076, 1852771, 6949987, 5037034, 264944, 508951, 3097992, 44288, 7280319, 904516, 3958618,
    4656075, 8371839, 1653064, 5130689, 2389356, 8169440, 759969, 7063561, 189548, 4827145,
    3159746, 6529015, 5971092, 8202977, 1315589, 1341330, 1285669, 6795489, 7567685, 6940675,
    5361315, 4499357, 4751448, 3839961, 2091667, 3407706, 2316500, 3817976, 5037939, 2244091,
    5933984, 4817955, 266997, 2434439, 7144689, 3513181, 4860065, 4621053, 7183191, 5187039,
    900702, 1859098, 909542, 819034, 495491, 6767243, 8337157, 7857917, 7725090, 5257975, 2031748,
    3207046, 4823422, 7855319, 7611795, 4784579, 342297, 286988, 5942594, 4108315, 3437287,
    5038140, 1735879, 203044, 2842341, 2691481, 5790267, 1265009, 4055324, 1247620, 2486353,
    1595974, 4613401, 1250494, 2635921, 4832145, 5386378, 1869119, 1903435, 7329447, 7047359,
    1237275, 5062207, 6950192, 7929317, 1312455, 3306115, 6417775, 7100756, 1917081, 5834105,
    7005614, 1500165, 777191, 2235880, 3406031, 7838005, 5548557, 6709241, 6533464, 5796124,
    4656147, 594136, 4603424, 6366809, 2432395, 2454455, 8215696, 1957272, 3369112, 185531,
    7173032, 5196991, 162844, 1616392, 3014001, 810149, 1652634, 4686184, 6581310, 5341501,
    3523897, 3866901, 269760, 2213111, 7404533, 1717735, 472078, 7953734, 1723600, 6577327,
    1910376, 6712985, 7276084, 8119771, 4546524, 5441381, 6144432, 7959518, 6094090, 183443,
    7403526, 1612842, 4834730, 7826001, 3919660, 8332111, 7018208, 3937738, 1400424, 7534263,
    1976782,
];

/// reduce_once: `x` mod q for 0 <= x < 2q, by a mask.
#[inline(always)]
fn reduce_once(x: u32) -> u32 {
    debug_assert!(x < 2 * PRIME, "{x} is not below 2q");
    let subtracted = x.wrapping_sub(PRIME);
    let mask = 0u32.wrapping_sub(subtracted >> 31);
    (mask & x) | (!mask & subtracted)
}

/// reduce_from_u32: `x` mod q for any `x`. With x = hi·2^23 + lo and 2^23 ≡ 2^13 − 1 mod q, hi·2^13 − hi + lo
/// is below 2q.
#[inline(always)]
fn reduce_from_u32(x: u32) -> u32 {
    let (hi, lo) = (x >> 23, x & ((1 << 23) - 1));
    reduce_once((hi << 13) - hi + lo)
}

/// abs_mod_prime: |x| for x read as a residue in (−q/2, q/2].
#[inline(always)]
fn abs_mod_prime(x: u32) -> u32 {
    debug_assert!(x < PRIME);
    let mask = 0u32.wrapping_sub(x.wrapping_sub(HALF_PRIME + 1) >> 31);
    constant_time_select_32(mask as CryptoWord, x, PRIME - x)
}

/// maximum_reduced: the larger of two reduced values.
#[inline(always)]
fn maximum_reduced(x: u32, y: u32) -> u32 {
    debug_assert!(x < PRIME && y < PRIME);
    let mask = 0u32.wrapping_sub(x.wrapping_sub(y) >> 31);
    constant_time_select_32(mask as CryptoWord, y, x)
}

/// mod_sub: a − b mod q for reduced a and b.
#[inline(always)]
fn mod_sub(a: u32, b: u32) -> u32 {
    debug_assert!(a < PRIME && b < PRIME);
    let r = a.wrapping_sub(b);
    let mask = 0u32.wrapping_sub(r >> 31);
    (mask & r.wrapping_add(PRIME)) | (!mask & r)
}

fn scalar_add(out: &mut Scalar, rhs: &Scalar) {
    for (o, r) in out.c.iter_mut().zip(&rhs.c) {
        *o = reduce_once(*o + r);
    }
}

fn scalar_sub(out: &mut Scalar, rhs: &Scalar) {
    for (o, r) in out.c.iter_mut().zip(&rhs.c) {
        *o = mod_sub(*o, *r);
    }
}

/// reduce_montgomery_partial: a value congruent to x·R⁻¹ mod q (R = 2^32) and below 2q, for x <= q·R.
#[inline(always)]
fn reduce_montgomery_partial(x: u64) -> u32 {
    debug_assert!(x <= u64::from(PRIME) << 32);
    let a = u64::from((x as u32).wrapping_mul(PRIME_NEG_INVERSE));
    let b = x + a * u64::from(PRIME);
    debug_assert_eq!(b & 0xffff_ffff, 0);
    (b >> 32) as u32
}

/// reduce_montgomery: x·R⁻¹ mod q, fully reduced, for x <= q·R.
#[inline(always)]
fn reduce_montgomery(x: u64) -> u32 {
    reduce_once(reduce_montgomery_partial(x))
}

/// scalar_mult_montgomery: the product in the NTT domain, each term carrying an extra R⁻¹ that
/// scalar_inverse_ntt_montgomery cancels.
fn scalar_mult_montgomery(out: &mut Scalar, lhs: &Scalar, rhs: &Scalar) {
    for ((o, l), r) in out.c.iter_mut().zip(&lhs.c).zip(&rhs.c) {
        *o = reduce_montgomery(u64::from(*l) * u64::from(*r));
    }
}

/// One layer of the NTT's butterflies. Intermediate values are not reduced; after the eight layers each is
/// below 17q, which fits u32.
#[inline(always)]
fn ntt_layer<const STEP: usize, const OFFSET: usize>(c: &mut [u32; DEGREE]) {
    for (i, block) in c.chunks_exact_mut(2 * OFFSET).enumerate() {
        let step_root = u64::from(NTT_ROOTS_MONTGOMERY[STEP + i]);
        let (evens, odds) = block.split_at_mut(OFFSET);
        for (e, o) in evens.iter_mut().zip(odds) {
            let even = *e;
            let odd = reduce_montgomery_partial(step_root * u64::from(*o));
            *e = even + odd;
            *o = even + 2 * PRIME - odd;
        }
    }
}

/// scalar_ntt: the NTT in place (FIPS 204 Algorithm 41).
fn scalar_ntt(s: &mut Scalar) {
    ntt_layer::<1, 128>(&mut s.c);
    ntt_layer::<2, 64>(&mut s.c);
    ntt_layer::<4, 32>(&mut s.c);
    ntt_layer::<8, 16>(&mut s.c);
    ntt_layer::<16, 8>(&mut s.c);
    ntt_layer::<32, 4>(&mut s.c);
    ntt_layer::<64, 2>(&mut s.c);
    ntt_layer::<128, 1>(&mut s.c);
    for c in &mut s.c {
        *c = reduce_from_u32(*c);
    }
}

/// One layer of the inverse NTT's butterflies, the roots taken negated in reverse. After the eight layers
/// each value is below 256q.
#[inline(always)]
fn inverse_ntt_layer<const STEP: usize, const OFFSET: usize>(c: &mut [u32; DEGREE]) {
    for (i, block) in c.chunks_exact_mut(2 * OFFSET).enumerate() {
        let step_root = u64::from(PRIME - NTT_ROOTS_MONTGOMERY[STEP + (STEP - 1 - i)]);
        let (evens, odds) = block.split_at_mut(OFFSET);
        for (e, o) in evens.iter_mut().zip(odds) {
            let (even, odd) = (*e, *o);
            *e = odd + even;
            *o = reduce_montgomery_partial(step_root * u64::from(128 * PRIME + even - odd));
        }
    }
}

/// scalar_inverse_ntt_montgomery: NTT⁻¹ in place (FIPS 204 Algorithm 42) with each term multiplied by an extra
/// R, which cancels the R⁻¹ of a Montgomery product. The final multiplication also reduces fully.
fn scalar_inverse_ntt_montgomery(s: &mut Scalar) {
    inverse_ntt_layer::<128, 1>(&mut s.c);
    inverse_ntt_layer::<64, 2>(&mut s.c);
    inverse_ntt_layer::<32, 4>(&mut s.c);
    inverse_ntt_layer::<16, 8>(&mut s.c);
    inverse_ntt_layer::<8, 16>(&mut s.c);
    inverse_ntt_layer::<4, 32>(&mut s.c);
    inverse_ntt_layer::<2, 64>(&mut s.c);
    inverse_ntt_layer::<1, 128>(&mut s.c);
    for c in &mut s.c {
        *c = reduce_montgomery(u64::from(*c) * u64::from(INVERSE_DEGREE_DOUBLE_MONTGOMERY));
    }
}

/// matrix_mult_montgomery: Â ∘ a, each term with the extra R⁻¹ of scalar_mult_montgomery.
fn matrix_mult_montgomery<const K: usize, const L: usize>(
    out: &mut [Scalar; K],
    m: &[[Scalar; L]; K],
    a: &[Scalar; L],
) {
    for (out, row) in out.iter_mut().zip(m) {
        *out = ZERO;
        for (m, a) in row.iter().zip(a) {
            let mut product = ZERO;
            scalar_mult_montgomery(&mut product, m, a);
            scalar_add(out, &product);
        }
    }
}

/// high_bits: HighBits (FIPS 204 Algorithm 37), r1 of x = r1·2γ2 + r0, with the reference implementation's
/// division-free formulas; r1 = (q − 1)/2γ2 wraps to 0.
#[inline(always)]
fn high_bits<const K: usize>(x: u32) -> u32 {
    let r1 = (x + 127) >> 7;
    if prime_minus_one_over_gamma2(K) == 32 {
        // γ2 = 2^18 − 2^8: ((ceil(x / 2^7)·(2^10 + 1) + 2^21) / 2^22) mod 2^4.
        ((r1 * 1025 + (1 << 21)) >> 22) & 15
    } else {
        // 11275/2^24 is close enough to 1/(128·1488) that this is x/2γ2 rounded down; 44 wraps to 0.
        let r1 = (r1 * 11275 + (1 << 23)) >> 24;
        r1 ^ ((((43 - r1 as i32) >> 31) as u32) & r1)
    }
}

/// decompose: Decompose (FIPS 204 Algorithm 36), r = r1·2γ2 + r0 with r0 centered, as (r1, r0).
#[inline(always)]
fn decompose<const K: usize>(r: u32) -> (u32, i32) {
    let r1 = high_bits::<K>(r);
    let mut r0 = r.wrapping_sub(r1 * 2 * const { gamma2(K) }) as i32;
    r0 -= ((HALF_PRIME as i32 - r0) >> 31) & PRIME as i32;
    (r1, r0)
}

/// use_hint_vartime: UseHint (FIPS 204 Algorithm 40), the high bits of `r` moved one step towards its low
/// bits' sign where the hint `h` is set, modulo m = (q − 1)/2γ2.
#[inline(always)]
fn use_hint_vartime<const K: usize>(h: u32, r: u32) -> u32 {
    let (r1, r0) = decompose::<K>(r);
    if h == 0 {
        return r1;
    }
    if prime_minus_one_over_gamma2(K) == 32 {
        // m = 16.
        if r0 > 0 {
            (r1 + 1) & 15
        } else {
            r1.wrapping_sub(1) & 15
        }
    } else if r0 > 0 {
        // m = 44.
        if r1 == 43 { 0 } else { r1 + 1 }
    } else if r1 == 0 {
        43
    } else {
        r1 - 1
    }
}

/// scale_power2_round: t1·2^d, the inverse of Power2Round's scaling.
#[inline(always)]
fn scale_power2_round(r1: u32) -> u32 {
    debug_assert!(r1 < 1 << 10);
    let out = r1 << DROPPED_BITS;
    debug_assert!(out < PRIME);
    out
}

/// scalar_encode<4>: SimpleBitPack (FIPS 204 Algorithm 16) with bitlen(b) = 4.
fn scalar_encode_4(out: &mut [u8], s: &Scalar) {
    for (out, pair) in out.iter_mut().zip(s.c.chunks_exact(2)) {
        debug_assert!(pair[0] < 16 && pair[1] < 16);
        *out = (pair[0] | (pair[1] << 4)) as u8;
    }
}

/// scalar_encode<6>: SimpleBitPack with bitlen(b) = 6, four coefficients into three bytes.
fn scalar_encode_6(out: &mut [u8], s: &Scalar) {
    for (out, quad) in out.chunks_exact_mut(3).zip(s.c.chunks_exact(4)) {
        let (a, b, c, d) = (quad[0], quad[1], quad[2], quad[3]);
        debug_assert!((a | b | c | d) < 64);
        out[0] = (a | (b << 6)) as u8;
        out[1] = ((b >> 2) | (c << 4)) as u8;
        out[2] = ((c >> 4) | (d << 2)) as u8;
    }
}

/// scalar_encode<10>: SimpleBitPack with bitlen(b) = 10, four coefficients into five bytes.
fn scalar_encode_10(out: &mut [u8], s: &Scalar) {
    for (out, quad) in out.chunks_exact_mut(5).zip(s.c.chunks_exact(4)) {
        let (a, b, c, d) = (quad[0], quad[1], quad[2], quad[3]);
        debug_assert!((a | b | c | d) < 1024);
        out[0] = a as u8;
        out[1] = ((a >> 8) | (b << 2)) as u8;
        out[2] = ((b >> 6) | (c << 4)) as u8;
        out[3] = ((c >> 4) | (d << 6)) as u8;
        out[4] = (d >> 2) as u8;
    }
}

/// scalar_decode<10>: SimpleBitUnpack (FIPS 204 Algorithm 18) with bitlen(b) = 10.
fn scalar_decode_10(out: &mut Scalar, input: &[u8]) {
    for (quad, i) in out.c.chunks_exact_mut(4).zip(input.chunks_exact(5)) {
        let v = u32::from_le_bytes([i[0], i[1], i[2], i[3]]);
        quad[0] = v & 0x3ff;
        quad[1] = (v >> 10) & 0x3ff;
        quad[2] = (v >> 20) & 0x3ff;
        quad[3] = (v >> 30) | (u32::from(i[4]) << 2);
    }
}

/// scalar_decode_signed<18, 2^17>: BitUnpack (FIPS 204 Algorithm 19) into (−2^17, 2^17], which no 18-bit
/// value falls outside.
fn scalar_decode_signed_18(out: &mut Scalar, input: &[u8]) {
    const MAX: u32 = 1 << 17;
    for (quad, i) in out.c.chunks_exact_mut(4).zip(input.chunks_exact(9)) {
        let i: [u32; 9] = std::array::from_fn(|k| u32::from(i[k]));
        let a = i[0] | (i[1] << 8) | ((i[2] & 0x3) << 16);
        let b = (i[2] >> 2) | (i[3] << 6) | ((i[4] & 0xf) << 14);
        let c = (i[4] >> 4) | (i[5] << 4) | ((i[6] & 0x3f) << 12);
        let d = (i[6] >> 6) | (i[7] << 2) | (i[8] << 10);
        quad[0] = mod_sub(MAX, a);
        quad[1] = mod_sub(MAX, b);
        quad[2] = mod_sub(MAX, c);
        quad[3] = mod_sub(MAX, d);
    }
}

/// scalar_decode_signed<20, 2^19>: BitUnpack into (−2^19, 2^19], which no 20-bit value falls outside.
fn scalar_decode_signed_20(out: &mut Scalar, input: &[u8]) {
    const MAX: u32 = 1 << 19;
    const BITS20: u32 = (1 << 20) - 1;
    for (quad, i) in out.c.chunks_exact_mut(4).zip(input.chunks_exact(10)) {
        let a = u32::from_le_bytes([i[0], i[1], i[2], i[3]]);
        let b = u32::from_le_bytes([i[4], i[5], i[6], i[7]]);
        let c = u32::from(u16::from_le_bytes([i[8], i[9]]));
        quad[0] = mod_sub(MAX, a & BITS20);
        quad[1] = mod_sub(MAX, (a >> 20) | ((b & 0xff) << 12));
        quad[2] = mod_sub(MAX, (b >> 8) & BITS20);
        quad[3] = mod_sub(MAX, (b >> 28) | (c << 4));
    }
}

/// hint_bit_unpack: HintBitUnpack (FIPS 204 Algorithm 21), refusing a malformed hint: a running count that
/// falls or passes ω, indices that do not strictly increase within a polynomial, or nonzero padding.
fn hint_bit_unpack<const K: usize>(h: &mut [Scalar; K], input: &[u8]) -> bool {
    let omega = const { omega(K) };
    debug_assert_eq!(input.len(), omega + K);
    *h = [ZERO; K];
    let mut index = 0;
    for (i, h) in h.iter_mut().enumerate() {
        let limit = usize::from(input[omega + i]);
        if limit < index || limit > omega {
            return false;
        }
        let mut last = None;
        while index < limit {
            let byte = input[index];
            index += 1;
            if last.is_some_and(|last| byte <= last) {
                return false;
            }
            last = Some(byte);
            h.c[usize::from(byte)] = 1;
        }
    }
    input[index..omega].iter().all(|&b| b == 0)
}

/// SHAKE128's block, which rejection sampling reads whole: 56 three-byte candidates.
const SHAKE128_RATE: usize = 168;

/// scalar_from_keccak_block_vartime: appends the candidates of one block below q to `out` from `done` on,
/// two at a time without a branch while the coefficients cannot run out, then one at a time (FIPS 204
/// Algorithm 14 CoeffFromThreeBytes).
fn scalar_from_keccak_block_vartime(
    out: &mut Scalar,
    done: &mut usize,
    block: &[u8; SHAKE128_RATE],
) {
    const STEP: usize = 2;
    let coefficient =
        |b: &[u8]| u32::from(b[0]) | (u32::from(b[1]) << 8) | ((u32::from(b[2]) & 0x7f) << 16);
    let mut i = 0;
    while i <= SHAKE128_RATE - 3 * STEP && *done <= DEGREE - STEP {
        let d: [u32; STEP] = std::array::from_fn(|k| coefficient(&block[i + 3 * k..]));
        for d in d {
            out.c[*done] = d;
            *done += usize::from(d < PRIME);
        }
        i += 3 * STEP;
    }
    while i < SHAKE128_RATE && *done < DEGREE {
        let value = coefficient(&block[i..]);
        if value < PRIME {
            out.c[*done] = value;
            *done += 1;
        }
        i += 3;
    }
}

/// scalar_from_keccak_vartime: RejNTTPoly (FIPS 204 Algorithm 30), rejection sampling a SHAKE128 stream into
/// uniform coefficients. Its input, ρ and the indices, is public.
fn scalar_from_keccak_vartime(out: &mut Scalar, keccak_ctx: &mut KeccakSt) {
    debug_assert!(keccak_ctx.at_squeeze_block_start() && keccak_ctx.rate_bytes() == SHAKE128_RATE);
    let mut done = 0;
    while done < DEGREE {
        let mut block = [0; SHAKE128_RATE];
        keccak_ctx.squeeze(&mut block);
        scalar_from_keccak_block_vartime(out, &mut done, &block);
    }
}

/// matrix_expand: ExpandA (FIPS 204 Algorithm 32), Â[i][j] sampled from SHAKE128(ρ ‖ j ‖ i).
fn matrix_expand<const K: usize, const L: usize>(
    out: &mut [[Scalar; L]; K],
    rho: &[u8; RHO_BYTES],
) {
    for (i, row) in out.iter_mut().enumerate() {
        for (j, entry) in row.iter_mut().enumerate() {
            let mut keccak_ctx = KeccakSt::new(KeccakConfig::Shake128);
            keccak_ctx.absorb(rho);
            keccak_ctx.absorb(&[j as u8, i as u8]);
            scalar_from_keccak_vartime(entry, &mut keccak_ctx);
        }
    }
}

/// SHAKE256's block.
const SHAKE256_RATE: usize = 136;

/// scalar_sample_in_ball_vartime: SampleInBall (FIPS 204 Algorithm 29), the challenge c with `tau` coefficients
/// ±1 from the seed c̃, by a Fisher-Yates shuffle whose memory accesses show where the zeros are. BoringSSL
/// notes that leak is safe though it precedes rejecting a bad signature; verification's inputs are public.
fn scalar_sample_in_ball_vartime(seed: &[u8], tau: usize) -> Scalar {
    let mut keccak_ctx = KeccakSt::new(KeccakConfig::Shake256);
    keccak_ctx.absorb(seed);
    debug_assert!(keccak_ctx.at_squeeze_block_start() && keccak_ctx.rate_bytes() == SHAKE256_RATE);
    let mut block = [0u8; SHAKE256_RATE];
    keccak_ctx.squeeze(&mut block);
    let mut signs = u64::from_le_bytes(block[..8].try_into().expect("8 bytes of signs"));
    let mut offset = 8;
    let mut out = ZERO;
    for i in DEGREE - tau..DEGREE {
        let byte = loop {
            if offset == SHAKE256_RATE {
                keccak_ctx.squeeze(&mut block);
                offset = 0;
            }
            let byte = usize::from(block[offset]);
            offset += 1;
            if byte <= i {
                break byte;
            }
        };
        out.c[i] = out.c[byte];
        out.c[byte] = mod_sub(1, 2 * (signs & 1) as u32);
        signs >>= 1;
    }
    out
}

/// mldsa_parse_public_key: pkDecode (FIPS 204 Algorithm 23) of a public key that is the whole of `input`,
/// with tr = H(pk, 64) cached.
fn parse_public_key<const K: usize>(input: &[u8]) -> Option<Box<MldsaPublicKey<K>>> {
    if input.len() != public_key_bytes(K) {
        return None;
    }
    let (rho, t1_bytes) = input.split_at(RHO_BYTES);
    let mut pub_key = Box::new(MldsaPublicKey {
        rho: rho.try_into().expect("ρ's length"),
        t1: [ZERO; K],
        public_key_hash: [0; TR_BYTES],
    });
    for (t1, bytes) in pub_key.t1.iter_mut().zip(t1_bytes.chunks_exact(320)) {
        scalar_decode_10(t1, bytes);
    }
    boringssl_keccak(&mut pub_key.public_key_hash, input, KeccakConfig::Shake256);
    Some(pub_key)
}

/// mldsa_marshal_public_key: pkEncode (FIPS 204 Algorithm 22), ρ ‖ SimpleBitPack(t1, 10).
fn marshal_public_key<const K: usize>(pub_key: &MldsaPublicKey<K>) -> Vec<u8> {
    let mut out = vec![0; const { public_key_bytes(K) }];
    let (rho, t1_bytes) = out.split_at_mut(RHO_BYTES);
    rho.copy_from_slice(&pub_key.rho);
    for (bytes, t1) in t1_bytes.chunks_exact_mut(320).zip(&pub_key.t1) {
        scalar_encode_10(bytes, t1);
    }
    out
}

/// The verification's intermediates, kilobytes for ML-DSA-87, on the heap as BoringSSL allocates them.
struct VerifyValues<const K: usize, const L: usize> {
    z: [Scalar; L],
    h: [Scalar; K],
    a_ntt: [[Scalar; L]; K],
    z_ntt: [Scalar; L],
    az_ntt: [Scalar; K],
    ct1_ntt: [Scalar; K],
}

/// mldsa_verify_mu: ML-DSA.Verify_internal (FIPS 204 Algorithm 8) over the message representative μ.
/// `encoded_signature` is the parameter set's signature length; a signature whose hint does not unpack is
/// refused (sigDecode, Algorithm 27).
fn verify_mu<const K: usize, const L: usize>(
    pub_key: &MldsaPublicKey<K>,
    encoded_signature: &[u8],
    mu: &[u8; MLDSA_MU_BYTES],
) -> bool {
    const { assert!(l_of(K) == L) };
    assert_eq!(encoded_signature.len(), const { signature_bytes(K) });
    let c_tilde_len = 2 * const { lambda_bytes(K) };
    let (c_tilde, rest) = encoded_signature.split_at(c_tilde_len);
    let (z_bytes, hint_bytes) = rest.split_at(L * const { scalar_le_gamma1_bytes(K) });

    let mut values = Box::new(VerifyValues::<K, L> {
        z: [ZERO; L],
        h: [ZERO; K],
        a_ntt: [[ZERO; L]; K],
        z_ntt: [ZERO; L],
        az_ntt: [ZERO; K],
        ct1_ntt: [ZERO; K],
    });
    let values = &mut *values;
    for (z, bytes) in values
        .z
        .iter_mut()
        .zip(z_bytes.chunks_exact(const { scalar_le_gamma1_bytes(K) }))
    {
        if gamma1_bits(K) == 17 {
            scalar_decode_signed_18(z, bytes);
        } else {
            scalar_decode_signed_20(z, bytes);
        }
    }
    if !hint_bit_unpack(&mut values.h, hint_bytes) {
        return false;
    }

    matrix_expand(&mut values.a_ntt, &pub_key.rho);
    let mut c_ntt = scalar_sample_in_ball_vartime(c_tilde, const { tau(K) });
    scalar_ntt(&mut c_ntt);

    values.z_ntt = values.z;
    values.z_ntt.iter_mut().for_each(scalar_ntt);
    matrix_mult_montgomery(&mut values.az_ntt, &values.a_ntt, &values.z_ntt);

    for (ct1, t1) in values.ct1_ntt.iter_mut().zip(&pub_key.t1) {
        let mut scaled = ZERO;
        for (s, t) in scaled.c.iter_mut().zip(&t1.c) {
            *s = scale_power2_round(*t);
        }
        scalar_ntt(&mut scaled);
        scalar_mult_montgomery(ct1, &scaled, &c_ntt);
    }

    let w1 = &mut values.az_ntt;
    let mut w1_encoded = vec![0u8; K * const { w1_scalar_bytes(K) }];
    for (((w, ct1), h), out) in w1
        .iter_mut()
        .zip(&values.ct1_ntt)
        .zip(&values.h)
        .zip(w1_encoded.chunks_exact_mut(const { w1_scalar_bytes(K) }))
    {
        scalar_sub(w, ct1);
        scalar_inverse_ntt_montgomery(w);
        for (c, h) in w.c.iter_mut().zip(&h.c) {
            *c = use_hint_vartime::<K>(*h, *c);
        }
        // w1Encode (FIPS 204 Algorithm 28).
        if w1_coeffs_bits(K) == 4 {
            scalar_encode_4(out, w);
        } else {
            scalar_encode_6(out, w);
        }
    }

    let mut keccak_ctx = KeccakSt::new(KeccakConfig::Shake256);
    keccak_ctx.absorb(mu);
    keccak_ctx.absorb(&w1_encoded);
    let mut computed_c_tilde = [0u8; 64];
    keccak_ctx.squeeze(&mut computed_c_tilde[..c_tilde_len]);

    let z_max = values
        .z
        .iter()
        .flat_map(|z| z.c.iter())
        .fold(0, |max, &c| maximum_reduced(max, abs_mod_prime(c)));
    z_max < const { gamma1(K) - beta(K) } && computed_c_tilde[..c_tilde_len] == *c_tilde
}

/// mldsa_verify_internal: ML-DSA.Verify_internal with μ = H(tr ‖ `context_prefix` ‖ `context` ‖ `msg`, 64), the
/// prefix and context forming the message M' of FIPS 204 Algorithm 3.
fn verify_internal<const K: usize, const L: usize>(
    pub_key: &MldsaPublicKey<K>,
    encoded_signature: &[u8],
    msg: &[u8],
    context_prefix: &[u8],
    context: &[u8],
) -> bool {
    let mut keccak_ctx = KeccakSt::new(KeccakConfig::Shake256);
    keccak_ctx.absorb(&pub_key.public_key_hash);
    keccak_ctx.absorb(context_prefix);
    keccak_ctx.absorb(context);
    keccak_ctx.absorb(msg);
    let mut mu = [0u8; MLDSA_MU_BYTES];
    keccak_ctx.squeeze(&mut mu);
    verify_mu::<K, L>(pub_key, encoded_signature, &mu)
}

/// MLDSA*_verify: ML-DSA.Verify (FIPS 204 Algorithm 3), pure ML-DSA with the domain separator 0 and the
/// context's length before it. A context over 255 bytes or a signature of the wrong length is refused.
fn verify<const K: usize, const L: usize>(
    pub_key: &MldsaPublicKey<K>,
    signature: &[u8],
    msg: &[u8],
    context: &[u8],
) -> bool {
    let Ok(context_len) = u8::try_from(context.len()) else {
        return false;
    };
    if signature.len() != signature_bytes(K) {
        return false;
    }
    verify_internal::<K, L>(pub_key, signature, msg, &[0, context_len], context)
}

/// MLDSA44_parse_public_key, MLDSA44_marshal_public_key and MLDSA44_verify.
pub fn mldsa44_parse_public_key(input: &[u8]) -> Option<Box<Mldsa44PublicKey>> {
    parse_public_key(input)
}

pub fn mldsa44_marshal_public_key(pub_key: &Mldsa44PublicKey) -> Vec<u8> {
    marshal_public_key(pub_key)
}

pub fn mldsa44_verify(
    pub_key: &Mldsa44PublicKey,
    signature: &[u8],
    msg: &[u8],
    context: &[u8],
) -> bool {
    verify::<4, 4>(pub_key, signature, msg, context)
}

/// MLDSA65_parse_public_key, MLDSA65_marshal_public_key and MLDSA65_verify.
pub fn mldsa65_parse_public_key(input: &[u8]) -> Option<Box<Mldsa65PublicKey>> {
    parse_public_key(input)
}

pub fn mldsa65_marshal_public_key(pub_key: &Mldsa65PublicKey) -> Vec<u8> {
    marshal_public_key(pub_key)
}

pub fn mldsa65_verify(
    pub_key: &Mldsa65PublicKey,
    signature: &[u8],
    msg: &[u8],
    context: &[u8],
) -> bool {
    verify::<6, 5>(pub_key, signature, msg, context)
}

/// MLDSA87_parse_public_key, MLDSA87_marshal_public_key and MLDSA87_verify.
pub fn mldsa87_parse_public_key(input: &[u8]) -> Option<Box<Mldsa87PublicKey>> {
    parse_public_key(input)
}

pub fn mldsa87_marshal_public_key(pub_key: &Mldsa87PublicKey) -> Vec<u8> {
    marshal_public_key(pub_key)
}

pub fn mldsa87_verify(
    pub_key: &Mldsa87PublicKey,
    signature: &[u8],
    msg: &[u8],
    context: &[u8],
) -> bool {
    verify::<8, 7>(pub_key, signature, msg, context)
}

/// power2_round: Power2Round (FIPS 204 Algorithm 35), r = r1·2^d + r0 with r0 centered, as (r1, r0), by masks.
#[cfg(test)]
fn power2_round(r: u32) -> (u32, u32) {
    use crate::crypto::internal::{CryptoWord, constant_time_lt_w, constant_time_select_32};
    let r1 = r >> DROPPED_BITS;
    let r0 = r - (r1 << DROPPED_BITS);
    let r0_adjusted = mod_sub(r0, 1 << DROPPED_BITS);
    let r1_adjusted = r1 + 1;
    // Set iff r0 > 2^(d − 1).
    let mask = constant_time_lt_w(1 << (DROPPED_BITS - 1), r0 as CryptoWord);
    (
        constant_time_select_32(mask, r1_adjusted, r1),
        constant_time_select_32(mask, r0_adjusted, r0),
    )
}

/// coefficient_from_nibble: CoeffFromHalfByte (FIPS 204 Algorithm 15), whether `nibble` is accepted for
/// η = `eta` and the coefficient η − (nibble mod (2η + 1)).
#[cfg(test)]
fn coefficient_from_nibble(eta: u32, nibble: u32) -> (bool, u32) {
    if eta == 4 {
        (nibble < 9, mod_sub(4, nibble))
    } else {
        // nibble mod 5 without a division.
        let rem = nibble - 5 * ((205 * nibble) >> 10);
        (nibble < 15, mod_sub(2, rem))
    }
}

/// scalar_uniform: RejBoundedPoly (FIPS 204 Algorithm 31), coefficients in [−η, η] from a SHAKE256 stream.
#[cfg(test)]
fn scalar_uniform(out: &mut Scalar, eta: u32, keccak_ctx: &mut KeccakSt) {
    debug_assert!(keccak_ctx.at_squeeze_block_start() && keccak_ctx.rate_bytes() == SHAKE256_RATE);
    let mut done = 0;
    while done < DEGREE {
        let mut block = [0u8; SHAKE256_RATE];
        keccak_ctx.squeeze(&mut block);
        for byte in block {
            if done == DEGREE {
                break;
            }
            for nibble in [byte & 0x0f, byte >> 4] {
                if done < DEGREE {
                    let (accepted, coefficient) = coefficient_from_nibble(eta, u32::from(nibble));
                    out.c[done] = coefficient;
                    done += usize::from(accepted);
                }
            }
        }
    }
}

/// The public half of mldsa_generate_key_external_entropy: ML-DSA.KeyGen_internal (FIPS 204 Algorithm 6)
/// steps 1 to 8 from `seed`, as EVP_PKEY_from_private_seed and EncodePublic derive it. ExpandS (Algorithm 33)
/// draws s1 then s2, one SHAKE256 stream per polynomial.
#[cfg(test)]
fn public_key_from_seed<const K: usize, const L: usize>(seed: &[u8; MLDSA_SEED_BYTES]) -> Vec<u8> {
    const { assert!(l_of(K) == L) };
    let mut augmented_entropy = [0u8; MLDSA_SEED_BYTES + 2];
    augmented_entropy[..MLDSA_SEED_BYTES].copy_from_slice(seed);
    augmented_entropy[MLDSA_SEED_BYTES] = K as u8;
    augmented_entropy[MLDSA_SEED_BYTES + 1] = L as u8;
    let mut expanded_seed = [0u8; RHO_BYTES + SIGMA_BYTES + K_BYTES];
    boringssl_keccak(
        &mut expanded_seed,
        &augmented_entropy,
        KeccakConfig::Shake256,
    );
    let rho: [u8; RHO_BYTES] = expanded_seed[..RHO_BYTES].try_into().expect("ρ's length");
    let sigma = &expanded_seed[RHO_BYTES..RHO_BYTES + SIGMA_BYTES];

    let mut s1 = [ZERO; L];
    let mut s2 = [ZERO; K];
    for (index, s) in s1.iter_mut().chain(s2.iter_mut()).enumerate() {
        let mut keccak_ctx = KeccakSt::new(KeccakConfig::Shake256);
        keccak_ctx.absorb(sigma);
        keccak_ctx.absorb(&[index as u8, 0]);
        scalar_uniform(s, const { eta(K) }, &mut keccak_ctx);
    }

    let mut a_ntt = Box::new([[ZERO; L]; K]);
    matrix_expand(&mut a_ntt, &rho);
    s1.iter_mut().for_each(scalar_ntt);
    let mut t = [ZERO; K];
    matrix_mult_montgomery(&mut t, &a_ntt, &s1);
    let mut pub_key = MldsaPublicKey {
        rho,
        t1: [ZERO; K],
        public_key_hash: [0; TR_BYTES],
    };
    for ((t, s2), t1) in t.iter_mut().zip(&s2).zip(&mut pub_key.t1) {
        scalar_inverse_ntt_montgomery(t);
        scalar_add(t, s2);
        for (t1, t) in t1.c.iter_mut().zip(&t.c) {
            *t1 = power2_round(*t).0;
        }
    }
    marshal_public_key(&pub_key)
}

/// The encoded ML-DSA-44, -65 and -87 public keys of `seed`.
#[cfg(test)]
pub fn mldsa44_public_key_from_seed(seed: &[u8; MLDSA_SEED_BYTES]) -> Vec<u8> {
    public_key_from_seed::<4, 4>(seed)
}

#[cfg(test)]
pub fn mldsa65_public_key_from_seed(seed: &[u8; MLDSA_SEED_BYTES]) -> Vec<u8> {
    public_key_from_seed::<6, 5>(seed)
}

#[cfg(test)]
pub fn mldsa87_public_key_from_seed(seed: &[u8; MLDSA_SEED_BYTES]) -> Vec<u8> {
    public_key_from_seed::<8, 7>(seed)
}

/// What ACVP's internal interface verifies: the message M' itself, or μ given directly.
#[cfg(test)]
pub enum InternalInput<'a> {
    Message(&'a [u8]),
    Mu(&'a [u8; MLDSA_MU_BYTES]),
}

/// BCM_mldsa*_verify_internal with no context prefix, or BCM_mldsa*_verify_message_representative, for the
/// parameter set of `pk`'s length: ACVP's internal interface, which TLS never calls, on the same core.
#[cfg(test)]
pub fn mldsa_verify_internal(pk: &[u8], signature: &[u8], input: InternalInput) -> bool {
    fn run<const K: usize, const L: usize>(
        pk: &[u8],
        signature: &[u8],
        input: InternalInput,
    ) -> bool {
        let Some(pub_key) = parse_public_key::<K>(pk) else {
            return false;
        };
        if signature.len() != signature_bytes(K) {
            return false;
        }
        match input {
            InternalInput::Message(msg) => {
                verify_internal::<K, L>(&pub_key, signature, msg, &[], &[])
            }
            InternalInput::Mu(mu) => verify_mu::<K, L>(&pub_key, signature, mu),
        }
    }
    match pk.len() {
        MLDSA44_PUBLIC_KEY_BYTES => run::<4, 4>(pk, signature, input),
        MLDSA65_PUBLIC_KEY_BYTES => run::<6, 5>(pk, signature, input),
        _ => run::<8, 7>(pk, signature, input),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pki::test_helpers::{read_test_data_from_pem_file, required};

    /// kNTTRootsMontgomery is montgomery_transform(1753^bitreverse8(i)) with R = 2^32, as its comment derives.
    #[test]
    fn ntt_roots_table() {
        let q = u64::from(PRIME);
        let pow = |mut b: u64, mut e: u32| {
            let mut r = 1u64;
            while e > 0 {
                if e & 1 == 1 {
                    r = r * b % q;
                }
                b = b * b % q;
                e >>= 1;
            }
            r
        };
        for (i, &root) in NTT_ROOTS_MONTGOMERY.iter().enumerate() {
            let expected = (pow(1753, (i as u8).reverse_bits().into()) << 32) % q;
            assert_eq!(u64::from(root), expected, "root {i}");
        }
    }

    /// The NTT and its inverse round-trip, the inverse's extra R removed by one Montgomery reduction.
    #[test]
    fn ntt_round_trip() {
        let mut s = ZERO;
        for (i, c) in s.c.iter_mut().enumerate() {
            *c = (i as u32 * 7_919_131 + 17) % PRIME;
        }
        let original = s;
        scalar_ntt(&mut s);
        scalar_inverse_ntt_montgomery(&mut s);
        for c in &mut s.c {
            *c = reduce_montgomery(u64::from(*c));
        }
        assert_eq!(s.c, original.c);
    }

    /// The public key, data and signature of BoringSSL's verify_signed_data_unittest mldsa-*.pem (Wycheproof's
    /// first vectors): the raw key from the SubjectPublicKeyInfo's BIT STRING.
    fn pem_vector(name: &str) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let blocks = read_test_data_from_pem_file(
            &format!("testdata/verify_signed_data_unittest/{name}"),
            &[
                required("PUBLIC KEY"),
                required("DATA"),
                required("SIGNATURE"),
            ],
        );
        // A sequence of the algorithm identifier and a bit string, each outer length in two bytes, and the bit
        // string's unused-bits byte before the key.
        let spki = &blocks["PUBLIC KEY"];
        let key = spki[4 + 2 + 11 + 4 + 1..].to_vec();
        let signature = blocks["SIGNATURE"][4 + 1..].to_vec();
        (key, blocks["DATA"].clone(), signature)
    }

    /// Each parameter set verifies its known signature with the empty context, and refuses it with another
    /// context, a context over 255 bytes, a flipped bit, a truncation or another message.
    #[test]
    fn verify_known_signatures() {
        type Verify = fn(&[u8], &[u8], &[u8], &[u8]) -> bool;
        let cases: [(&str, usize, Verify); 3] = [
            ("mldsa-44.pem", MLDSA44_SIGNATURE_BYTES, |k, s, m, c| {
                let key = mldsa44_parse_public_key(k).unwrap();
                assert_eq!(mldsa44_marshal_public_key(&key), k);
                mldsa44_verify(&key, s, m, c)
            }),
            ("mldsa-65.pem", MLDSA65_SIGNATURE_BYTES, |k, s, m, c| {
                let key = mldsa65_parse_public_key(k).unwrap();
                assert_eq!(mldsa65_marshal_public_key(&key), k);
                mldsa65_verify(&key, s, m, c)
            }),
            ("mldsa-87.pem", MLDSA87_SIGNATURE_BYTES, |k, s, m, c| {
                let key = mldsa87_parse_public_key(k).unwrap();
                assert_eq!(mldsa87_marshal_public_key(&key), k);
                mldsa87_verify(&key, s, m, c)
            }),
        ];
        for (name, signature_len, verify) in cases {
            let (key, data, signature) = pem_vector(name);
            assert_eq!(signature.len(), signature_len, "{name}");
            assert!(verify(&key, &signature, &data, b""), "{name}");
            assert!(!verify(&key, &signature, &data, b"ctx"), "{name}");
            assert!(!verify(&key, &signature, &data, &[0; 256]), "{name}");
            let mut flipped = signature.clone();
            flipped[0] ^= 1;
            assert!(!verify(&key, &flipped, &data, b""), "{name}");
            assert!(!verify(&key, &signature[1..], &data, b""), "{name}");
            assert!(!verify(&key, &signature, b"other", b""), "{name}");
        }
        assert!(mldsa65_parse_public_key(&[0; MLDSA65_PUBLIC_KEY_BYTES - 1]).is_none());
        assert!(mldsa65_parse_public_key(&[0; MLDSA65_PUBLIC_KEY_BYTES + 1]).is_none());
    }

    /// HintBitUnpack refuses a count past ω, a falling count, indices that do not increase, and nonzero
    /// padding, and accepts the all-zero hint.
    #[test]
    fn hint_bit_unpack_refuses_malformed_hints() {
        const K: usize = 4;
        let omega = omega(K);
        let mut h = [ZERO; K];
        let unpack = |input: &[u8], h: &mut [Scalar; K]| hint_bit_unpack(h, input);
        let zero = vec![0u8; omega + K];
        assert!(unpack(&zero, &mut h));
        let mut good = zero.clone();
        good[..2].copy_from_slice(&[3, 9]);
        good[omega..].copy_from_slice(&[2, 2, 2, 2]);
        assert!(unpack(&good, &mut h));
        assert_eq!((h[0].c[3], h[0].c[9], h[1].c[3]), (1, 1, 0));
        let mut past_omega = zero.clone();
        past_omega[omega] = omega as u8 + 1;
        assert!(!unpack(&past_omega, &mut h));
        let mut falling = good.clone();
        falling[omega + 1] = 1;
        assert!(!unpack(&falling, &mut h));
        let mut repeated = good.clone();
        repeated[1] = 3;
        assert!(!unpack(&repeated, &mut h));
        let mut padding = good.clone();
        padding[2] = 1;
        assert!(!unpack(&padding, &mut h));
    }

    /// KeyGenTests44, 65 and 87's first vectors (BoringSSL's mldsa_nist_keygen_*_tests.txt, from ACVP): the
    /// public key derived from the seed, compared by SHA3-256; testing/net_stack_vectors.sh runs ACVP's file.
    #[test]
    fn public_key_from_seed_matches_keygen_vectors() {
        let hex = |s: &str| -> Vec<u8> {
            (0..s.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
                .collect()
        };
        let digest = |pk: &[u8]| {
            let mut out = [0u8; 32];
            boringssl_keccak(&mut out, pk, KeccakConfig::Sha3_256);
            out.to_vec()
        };
        let seed = |s: &str| -> [u8; 32] { hex(s).try_into().unwrap() };
        let pk = mldsa44_public_key_from_seed(&seed(
            "d71361c000f9a7bc99dfb425bcb6bb27c32c36ab444ff3708b2d93b4e66d5b5b",
        ));
        assert_eq!(pk.len(), MLDSA44_PUBLIC_KEY_BYTES);
        assert_eq!(
            digest(&pk),
            hex("60f773db24086ff9cd0cf421cbb15a99735919765404d6b3b484efc0906607ac")
        );
        let pk = mldsa65_public_key_from_seed(&seed(
            "70cefb9aed5b68e018b079da8284b9d5cad5499ed9c265ff73588005d85c225c",
        ));
        assert_eq!(
            digest(&pk),
            hex("3bab48eb1a51111d56433219d7abe12d15a8a3a1e0a190a9d144cf93fa34185c")
        );
        let pk = mldsa87_public_key_from_seed(&seed(
            "19e9e5efe0c1549ddb1d72213636d16fe2faeb2428257004ae464094ca536a66",
        ));
        assert_eq!(
            digest(&pk),
            hex("fc6479ec74b94a35b65fed0b25e91054cc50e2665e412dcbdc904dff72fad326")
        );
    }
}
