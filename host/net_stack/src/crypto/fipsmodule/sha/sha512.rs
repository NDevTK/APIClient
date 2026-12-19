//! SHA-384 and SHA-512 (FIPS 180-4 §6.4 and §6.5), as BoringSSL's crypto/fipsmodule/sha/sha512.cc.inc computes
//! them, with SHA384() and SHA512() from crypto/sha/sha512.cc. SHA-512/256, which nothing in the stack names, is
//! not ported.

/// SHA512_CBLOCK.
pub const SHA512_CBLOCK: usize = 128;
/// SHA384_DIGEST_LENGTH.
pub const SHA384_DIGEST_LENGTH: usize = 48;
/// SHA512_DIGEST_LENGTH.
pub const SHA512_DIGEST_LENGTH: usize = 64;

/// SHA512_CTX: the chaining value `h`, the bytes hashed so far as a 128-bit count, the partial block `p` whose
/// first `num` bytes are pending, and the digest length init chose.
#[derive(Clone)]
pub struct Sha512Ctx {
    h: [u64; 8],
    bytes_so_far_low: u64,
    bytes_so_far_high: u64,
    p: [u8; SHA512_CBLOCK],
    num: usize,
    md_len: usize,
}

impl Sha512Ctx {
    const fn init(h: [u64; 8], md_len: usize) -> Self {
        Self {
            h,
            bytes_so_far_low: 0,
            bytes_so_far_high: 0,
            p: [0; SHA512_CBLOCK],
            num: 0,
            md_len,
        }
    }

    /// SHA384_Init: FIPS 180-4 §5.3.4's initial hash value.
    pub const fn sha384_init() -> Self {
        Self::init(
            [
                0xcbbb9d5dc1059ed8,
                0x629a292a367cd507,
                0x9159015a3070dd17,
                0x152fecd8f70e5939,
                0x67332667ffc00b31,
                0x8eb44a8768581511,
                0xdb0c2e0d64f98fa7,
                0x47b5481dbefa4fa4,
            ],
            SHA384_DIGEST_LENGTH,
        )
    }

    /// SHA512_Init: FIPS 180-4 §5.3.5's initial hash value.
    pub const fn sha512_init() -> Self {
        Self::init(
            [
                0x6a09e667f3bcc908,
                0xbb67ae8584caa73b,
                0x3c6ef372fe94f82b,
                0xa54ff53a5f1d36f1,
                0x510e527fade682d1,
                0x9b05688c2b3e6c1f,
                0x1f83d9abfb41bd6b,
                0x5be0cd19137e2179,
            ],
            SHA512_DIGEST_LENGTH,
        )
    }

    /// SHA512_Update, which SHA384_Update also is. The byte count wraps at 2^128, as the C counters do.
    pub fn sha512_update(&mut self, mut data: &[u8]) {
        if data.is_empty() {
            return;
        }
        let len = data.len() as u64;
        self.bytes_so_far_low = self.bytes_so_far_low.wrapping_add(len);
        if self.bytes_so_far_low < len {
            self.bytes_so_far_high = self.bytes_so_far_high.wrapping_add(1);
        }

        if self.num != 0 {
            let n = SHA512_CBLOCK - self.num;
            if data.len() < n {
                self.p[self.num..self.num + data.len()].copy_from_slice(data);
                self.num += data.len();
                return;
            }
            self.p[self.num..].copy_from_slice(&data[..n]);
            self.num = 0;
            data = &data[n..];
            sha512_block_data_order(&mut self.h, core::slice::from_ref(&self.p));
        }

        let (blocks, rest) = data.as_chunks::<SHA512_CBLOCK>();
        if !blocks.is_empty() {
            sha512_block_data_order(&mut self.h, blocks);
        }
        if !rest.is_empty() {
            self.p[..rest.len()].copy_from_slice(rest);
            self.num = rest.len();
        }
    }

    /// SHA384_Final, paired with SHA384_Init. Taking the context by value stands for the cleanse that follows.
    pub fn sha384_final(self) -> [u8; SHA384_DIGEST_LENGTH] {
        let mut out = [0u8; SHA384_DIGEST_LENGTH];
        self.sha512_final_impl(&mut out);
        out
    }

    /// SHA512_Final, paired with SHA512_Init. Taking the context by value stands for the cleanse that follows.
    pub fn sha512_final(self) -> [u8; SHA512_DIGEST_LENGTH] {
        let mut out = [0u8; SHA512_DIGEST_LENGTH];
        self.sha512_final_impl(&mut out);
        out
    }

    /// sha512_final_impl: FIPS 180-4 §5.1.2's padding (a 1 bit, zeros, and the length in bits as a 128-bit
    /// integer), then the first `out.len()` bytes of the big-endian chaining value.
    fn sha512_final_impl(mut self, out: &mut [u8]) {
        debug_assert_eq!(
            out.len(),
            self.md_len,
            "a final is paired with the init that chose the digest length"
        );
        let mut n = self.num;
        self.p[n] = 0x80; // There always is a room for one.
        n += 1;
        if n > SHA512_CBLOCK - 16 {
            self.p[n..].fill(0);
            n = 0;
            sha512_block_data_order(&mut self.h, core::slice::from_ref(&self.p));
        }

        self.p[n..SHA512_CBLOCK - 16].fill(0);
        let nh = (self.bytes_so_far_high << 3) | (self.bytes_so_far_low >> (64 - 3));
        let nl = self.bytes_so_far_low << 3;
        self.p[SHA512_CBLOCK - 16..SHA512_CBLOCK - 8].copy_from_slice(&nh.to_be_bytes());
        self.p[SHA512_CBLOCK - 8..].copy_from_slice(&nl.to_be_bytes());

        sha512_block_data_order(&mut self.h, core::slice::from_ref(&self.p));

        for (o, h) in out.as_chunks_mut::<8>().0.iter_mut().zip(&self.h) {
            *o = h.to_be_bytes();
        }
    }
}

/// SHA384: the digest of `data`.
pub fn sha384(data: &[u8]) -> [u8; SHA384_DIGEST_LENGTH] {
    let mut ctx = Sha512Ctx::sha384_init();
    ctx.sha512_update(data);
    ctx.sha384_final()
}

/// SHA512: the digest of `data`.
pub fn sha512(data: &[u8]) -> [u8; SHA512_DIGEST_LENGTH] {
    let mut ctx = Sha512Ctx::sha512_init();
    ctx.sha512_update(data);
    ctx.sha512_final()
}

/// K512: FIPS 180-4 §4.2.3's constants.
#[rustfmt::skip]
pub static K512: [u64; 80] = [
    0x428a2f98d728ae22, 0x7137449123ef65cd, 0xb5c0fbcfec4d3b2f, 0xe9b5dba58189dbbc,
    0x3956c25bf348b538, 0x59f111f1b605d019, 0x923f82a4af194f9b, 0xab1c5ed5da6d8118,
    0xd807aa98a3030242, 0x12835b0145706fbe, 0x243185be4ee4b28c, 0x550c7dc3d5ffb4e2,
    0x72be5d74f27b896f, 0x80deb1fe3b1696b1, 0x9bdc06a725c71235, 0xc19bf174cf692694,
    0xe49b69c19ef14ad2, 0xefbe4786384f25e3, 0x0fc19dc68b8cd5b5, 0x240ca1cc77ac9c65,
    0x2de92c6f592b0275, 0x4a7484aa6ea6e483, 0x5cb0a9dcbd41fbd4, 0x76f988da831153b5,
    0x983e5152ee66dfab, 0xa831c66d2db43210, 0xb00327c898fb213f, 0xbf597fc7beef0ee4,
    0xc6e00bf33da88fc2, 0xd5a79147930aa725, 0x06ca6351e003826f, 0x142929670a0e6e70,
    0x27b70a8546d22ffc, 0x2e1b21385c26c926, 0x4d2c6dfc5ac42aed, 0x53380d139d95b3df,
    0x650a73548baf63de, 0x766a0abb3c77b2a8, 0x81c2c92e47edaee6, 0x92722c851482353b,
    0xa2bfe8a14cf10364, 0xa81a664bbc423001, 0xc24b8b70d0f89791, 0xc76c51a30654be30,
    0xd192e819d6ef5218, 0xd69906245565a910, 0xf40e35855771202a, 0x106aa07032bbd1b8,
    0x19a4c116b8d2d0c8, 0x1e376c085141ab53, 0x2748774cdf8eeb99, 0x34b0bcb5e19b48a8,
    0x391c0cb3c5c95a63, 0x4ed8aa4ae3418acb, 0x5b9cca4f7763e373, 0x682e6ff3d6b2b8a3,
    0x748f82ee5defb2fc, 0x78a5636f43172f60, 0x84c87814a1f0ab72, 0x8cc702081a6439ec,
    0x90befffa23631e28, 0xa4506cebde82bde9, 0xbef9a3f7b2c67915, 0xc67178f2e372532b,
    0xca273eceea26619c, 0xd186b8c721c0c207, 0xeada7dd6cde0eb1e, 0xf57d4f7fee6ed178,
    0x06f067aa72176fba, 0x0a637dc5a2c898a6, 0x113f9804bef90dae, 0x1b710b35131c471b,
    0x28db77f523047d84, 0x32caab7b40c72493, 0x3c9ebe0a15c9bebc, 0x431d67c49c100d4c,
    0x4cc5d4becb3e42b6, 0x597f299cfc657e2a, 0x5fcb6fab3ad6faec, 0x6c44198c4a475817,
];

// FIPS 180-4 §4.1.3.
const fn big_sigma0(x: u64) -> u64 {
    x.rotate_right(28) ^ x.rotate_right(34) ^ x.rotate_right(39)
}
const fn big_sigma1(x: u64) -> u64 {
    x.rotate_right(14) ^ x.rotate_right(18) ^ x.rotate_right(41)
}
const fn sigma0(x: u64) -> u64 {
    x.rotate_right(1) ^ x.rotate_right(8) ^ (x >> 7)
}
const fn sigma1(x: u64) -> u64 {
    x.rotate_right(19) ^ x.rotate_right(61) ^ (x >> 6)
}
const fn ch(x: u64, y: u64, z: u64) -> u64 {
    (x & y) ^ (!x & z)
}
const fn maj(x: u64, y: u64, z: u64) -> u64 {
    (x & y) ^ (x & z) ^ (y & z)
}

/// ROUND_00_15: one round with `t1` already holding the schedule word.
macro_rules! round_00_15 {
    ($k:expr, $t1:ident, $a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident, $g:ident, $h:ident) => {
        $t1 = $t1
            .wrapping_add($h)
            .wrapping_add(big_sigma1($e))
            .wrapping_add(ch($e, $f, $g))
            .wrapping_add($k);
        $h = big_sigma0($a).wrapping_add(maj($a, $b, $c));
        $d = $d.wrapping_add($t1);
        $h = $h.wrapping_add($t1);
    };
}

/// ROUND_16_80: the schedule's next word, in place in the 16-word window `x`, then the round.
macro_rules! round_16_80 {
    ($j:expr, $k:expr, $x:ident, $t1:ident,
     $a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident, $g:ident, $h:ident) => {
        let s0 = sigma0($x[($j + 1) & 0x0f]);
        let s1 = sigma1($x[($j + 14) & 0x0f]);
        $x[$j & 0x0f] = $x[$j & 0x0f]
            .wrapping_add(s0)
            .wrapping_add(s1)
            .wrapping_add($x[($j + 9) & 0x0f]);
        $t1 = $x[$j & 0x0f];
        round_00_15!($k, $t1, $a, $b, $c, $d, $e, $f, $g, $h);
    };
}

/// The `i`th big-endian word of `block`.
fn load(block: &[u8; SHA512_CBLOCK], i: usize) -> u64 {
    u64::from_be_bytes(block.as_chunks::<8>().0[i])
}

/// sha512_block_data_order_nohw, the version for CPUs with enough registers: the compression function over
/// each block in turn, its first 16 rounds unrolled and the other 64 in groups of sixteen, the working
/// variables rotating through the round macros' arguments.
pub fn sha512_block_data_order_nohw(state: &mut [u64; 8], blocks: &[[u8; SHA512_CBLOCK]]) {
    for block in blocks {
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        let mut t1: u64;
        let mut x = [0u64; 16];

        t1 = load(block, 0);
        x[0] = t1;
        round_00_15!(K512[0], t1, a, b, c, d, e, f, g, h);
        t1 = load(block, 1);
        x[1] = t1;
        round_00_15!(K512[1], t1, h, a, b, c, d, e, f, g);
        t1 = load(block, 2);
        x[2] = t1;
        round_00_15!(K512[2], t1, g, h, a, b, c, d, e, f);
        t1 = load(block, 3);
        x[3] = t1;
        round_00_15!(K512[3], t1, f, g, h, a, b, c, d, e);
        t1 = load(block, 4);
        x[4] = t1;
        round_00_15!(K512[4], t1, e, f, g, h, a, b, c, d);
        t1 = load(block, 5);
        x[5] = t1;
        round_00_15!(K512[5], t1, d, e, f, g, h, a, b, c);
        t1 = load(block, 6);
        x[6] = t1;
        round_00_15!(K512[6], t1, c, d, e, f, g, h, a, b);
        t1 = load(block, 7);
        x[7] = t1;
        round_00_15!(K512[7], t1, b, c, d, e, f, g, h, a);
        t1 = load(block, 8);
        x[8] = t1;
        round_00_15!(K512[8], t1, a, b, c, d, e, f, g, h);
        t1 = load(block, 9);
        x[9] = t1;
        round_00_15!(K512[9], t1, h, a, b, c, d, e, f, g);
        t1 = load(block, 10);
        x[10] = t1;
        round_00_15!(K512[10], t1, g, h, a, b, c, d, e, f);
        t1 = load(block, 11);
        x[11] = t1;
        round_00_15!(K512[11], t1, f, g, h, a, b, c, d, e);
        t1 = load(block, 12);
        x[12] = t1;
        round_00_15!(K512[12], t1, e, f, g, h, a, b, c, d);
        t1 = load(block, 13);
        x[13] = t1;
        round_00_15!(K512[13], t1, d, e, f, g, h, a, b, c);
        t1 = load(block, 14);
        x[14] = t1;
        round_00_15!(K512[14], t1, c, d, e, f, g, h, a, b);
        t1 = load(block, 15);
        x[15] = t1;
        round_00_15!(K512[15], t1, b, c, d, e, f, g, h, a);

        for k in K512.as_chunks::<16>().0.iter().skip(1) {
            round_16_80!(0, k[0], x, t1, a, b, c, d, e, f, g, h);
            round_16_80!(1, k[1], x, t1, h, a, b, c, d, e, f, g);
            round_16_80!(2, k[2], x, t1, g, h, a, b, c, d, e, f);
            round_16_80!(3, k[3], x, t1, f, g, h, a, b, c, d, e);
            round_16_80!(4, k[4], x, t1, e, f, g, h, a, b, c, d);
            round_16_80!(5, k[5], x, t1, d, e, f, g, h, a, b, c);
            round_16_80!(6, k[6], x, t1, c, d, e, f, g, h, a, b);
            round_16_80!(7, k[7], x, t1, b, c, d, e, f, g, h, a);
            round_16_80!(8, k[8], x, t1, a, b, c, d, e, f, g, h);
            round_16_80!(9, k[9], x, t1, h, a, b, c, d, e, f, g);
            round_16_80!(10, k[10], x, t1, g, h, a, b, c, d, e, f);
            round_16_80!(11, k[11], x, t1, f, g, h, a, b, c, d, e);
            round_16_80!(12, k[12], x, t1, e, f, g, h, a, b, c, d);
            round_16_80!(13, k[13], x, t1, d, e, f, g, h, a, b, c);
            round_16_80!(14, k[14], x, t1, c, d, e, f, g, h, a, b);
            round_16_80!(15, k[15], x, t1, b, c, d, e, f, g, h, a);
        }

        for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }
}

/// sha512_block_data_order: the first block function internal.h's order finds the CPU capable of.
fn sha512_block_data_order(state: &mut [u64; 8], blocks: &[[u8; SHA512_CBLOCK]]) {
    #[cfg(target_arch = "x86_64")]
    if super::internal::sha512_avx_capable() {
        // SAFETY: sha512_avx_capable checked AVX.
        return unsafe { super::asm::sha512_x86_64::sha512_block_data_order_avx(state, blocks) };
    }
    #[cfg(target_arch = "aarch64")]
    if super::internal::sha512_hw_capable() {
        // SAFETY: sha512_hw_capable checked the SHA-512 instructions, which Rust's `sha3` feature names.
        return unsafe { super::asm::sha512_armv8::sha512_block_data_order_hw(state, blocks) };
    }
    sha512_block_data_order_nohw(state, blocks);
}
