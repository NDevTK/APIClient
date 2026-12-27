//! What a caller outside this module has of the vector instructions for ChaCha20 and Poly1305, as `aes` has those of AES.

#[cfg(target_arch = "aarch64")]
use super::chacha_armv8 as chacha_hw;
#[cfg(target_arch = "x86_64")]
use super::{chacha_x86_64 as chacha_hw, cpu_intel::*, poly1305_avx2};
use crate::chacha::CHACHA_BLOCK_SIZE;
#[cfg(target_arch = "x86_64")]
use crate::poly1305::{BLOCK_SIZE, Limbs};

/// That this CPU has SSSE3 or NEON.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct By4(());

impl By4 {
    /// ChaCha20_ctr32_ssse3_4x_capable, or ChaCha20_ctr32_neon_capable, which every ARMv8 CPU is.
    pub fn detect() -> Option<By4> {
        #[cfg(target_arch = "x86_64")]
        let is_capable = crypto_is_ssse3_capable();
        #[cfg(target_arch = "aarch64")]
        let is_capable = true;
        is_capable.then_some(By4(()))
    }

    /// Four blocks of the keystream from `input`'s counter on, XORed over the bytes.
    pub fn xor_blocks(self, input: &[u32; 16], inout: &mut [[u8; CHACHA_BLOCK_SIZE]; 4]) {
        run!(chacha_hw::xor_4_blocks(input, inout));
    }
}

/// That this CPU has AVX2.
#[cfg(target_arch = "x86_64")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Avx2(By4);

#[cfg(target_arch = "x86_64")]
impl Avx2 {
    /// ChaCha20_ctr32_avx2_capable.
    pub fn detect() -> Option<Avx2> {
        By4::detect().filter(|_| crypto_is_avx2_capable()).map(Avx2)
    }

    pub fn by_4(self) -> By4 {
        self.0
    }

    /// As `By4`'s, of eight.
    pub fn xor_blocks(self, input: &[u32; 16], inout: &mut [[u8; CHACHA_BLOCK_SIZE]; 8]) {
        run!(chacha_hw::xor_8_blocks(input, inout));
    }

    /// Poly1305's `h` with the blocks behind it.
    pub fn poly1305_blocks(self, h: Limbs, r: Limbs, blocks: &[[[u8; BLOCK_SIZE]; 4]]) -> Limbs {
        run!(poly1305_avx2::blocks(h, r, blocks))
    }
}
