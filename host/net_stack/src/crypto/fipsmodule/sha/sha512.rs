//! SHA-384 and SHA-512 (FIPS 180-4 §6.4 and §6.5), as BoringSSL's crypto/fipsmodule/sha/sha512.cc.inc computes
//! them, with SHA384() and SHA512() from crypto/sha/sha512.cc. SHA-512/256, which nothing in the stack names, is
//! not ported. The portable compression is the `sha` crate's.

pub use sha::sha512::{
    K512, SHA384_INITIAL, SHA512_CBLOCK, SHA512_INITIAL, sha512_block_data_order_nohw,
};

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
        Self::init(SHA384_INITIAL, SHA384_DIGEST_LENGTH)
    }

    /// SHA512_Init: FIPS 180-4 §5.3.5's initial hash value.
    pub const fn sha512_init() -> Self {
        Self::init(SHA512_INITIAL, SHA512_DIGEST_LENGTH)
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
