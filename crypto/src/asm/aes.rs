//! What a caller outside this module has of the AES and GHASH instructions: a value that only the CPU's own answer makes, and the functions
//! that ask for the instructions as its methods. crypto/fipsmodule/aes/internal.h's hwaes_capable and gcm.cc.inc's choice are the answers.

#[cfg(target_arch = "aarch64")]
use super::cpu_aarch64::{crypto_is_armv8_aes_capable, crypto_is_armv8_pmull_capable};
#[cfg(target_arch = "x86_64")]
use super::cpu_intel::{
    crypto_is_aesni_capable, crypto_is_avx2_capable, crypto_is_pclmul_capable,
    crypto_is_ssse3_capable, crypto_is_vaes_capable, crypto_is_vpclmulqdq_capable,
};
#[cfg(target_arch = "x86_64")]
use super::{aes_gcm_avx2_x86_64, aesni_x86_64 as aes_hw, ghash_x86_64 as gcm_hw};
#[cfg(target_arch = "aarch64")]
use super::{aesv8_armv8 as aes_hw, aesv8_gcm_armv8 as gcm_hw};
use crate::aes::{AES_BLOCK_SIZE, AesKey};

type Block = [u8; AES_BLOCK_SIZE];

/// The powers of a hash key from the first to the eighth, each times x as gcm_nohw's `init` has it.
pub type Powers = gcm_hw::Powers;

/// A call of a function with a `target_feature` list from a method of a value that says the CPU has what it names.
macro_rules! run {
    ($call:expr) => {
        // SAFETY: `detect` alone makes the value that this is a method of, where the CPU has the instructions that the function asks for.
        unsafe { $call }
    };
}

/// That this CPU has the instructions of `aes_hw`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AesHw(());

impl AesHw {
    /// hwaes_capable.
    pub fn detect() -> Option<AesHw> {
        #[cfg(target_arch = "x86_64")]
        let is_capable = crypto_is_aesni_capable() && crypto_is_ssse3_capable();
        #[cfg(target_arch = "aarch64")]
        let is_capable = crypto_is_armv8_aes_capable();
        is_capable.then_some(AesHw(()))
    }

    pub fn set_encrypt_key_128(self, key: &[u8; 16]) -> AesKey {
        run!(aes_hw::set_encrypt_key_128(key))
    }

    pub fn set_encrypt_key_256(self, key: &[u8; 32]) -> AesKey {
        run!(aes_hw::set_encrypt_key_256(key))
    }

    pub fn encrypt(self, key: &AesKey, block: &mut Block) {
        run!(aes_hw::encrypt(key, block));
    }

    pub fn ctr32_encrypt_blocks(self, key: &AesKey, ivec: &Block, blocks: &mut [Block]) {
        run!(aes_hw::ctr32_encrypt_blocks(key, ivec, blocks));
    }

    pub fn cbc_encrypt(self, key: &AesKey, ivec: &Block, blocks: &mut [Block]) {
        run!(aes_hw::cbc_encrypt(key, ivec, blocks));
    }

    pub fn cbc_decrypt(self, key: &AesKey, ivec: &Block, blocks: &mut [Block]) {
        run!(aes_hw::cbc_decrypt(key, ivec, blocks));
    }
}

/// That this CPU has the instructions of `gcm_hw`, which are `AesHw`'s and the carryless multiplication.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GcmHw(AesHw);

impl GcmHw {
    /// hwaes_capable and crypto_gcm_clmul_enabled.
    pub fn detect() -> Option<GcmHw> {
        #[cfg(target_arch = "x86_64")]
        let is_capable = crypto_is_pclmul_capable();
        #[cfg(target_arch = "aarch64")]
        let is_capable = crypto_is_armv8_pmull_capable();
        AesHw::detect().filter(|_| is_capable).map(GcmHw)
    }

    pub fn aes(self) -> AesHw {
        self.0
    }

    pub fn init(self, h: u128) -> Powers {
        run!(gcm_hw::init(h))
    }

    pub fn ghash(self, xi: &mut u128, powers: &Powers, blocks: &[Block]) {
        run!(gcm_hw::ghash(xi, powers, blocks));
    }

    /// The ciphertext of the whole blocks where it `SEALS`, and otherwise their text, with the ciphertext hashed into `xi`.
    pub fn update<const SEALS: bool>(
        self,
        key: &AesKey,
        powers: &Powers,
        ivec: &Block,
        xi: &mut u128,
        blocks: &mut [Block],
    ) {
        run!(gcm_hw::update::<SEALS>(key, powers, ivec, xi, blocks));
    }
}

/// That this CPU has those of `aes_gcm_avx2_x86_64` too.
#[cfg(target_arch = "x86_64")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GcmVaes(GcmHw);

#[cfg(target_arch = "x86_64")]
impl GcmVaes {
    /// CRYPTO_gcm128_init_aes_key's condition for gcm_x86_vaes_avx2.
    pub fn detect() -> Option<GcmVaes> {
        let is_capable =
            crypto_is_vaes_capable() && crypto_is_vpclmulqdq_capable() && crypto_is_avx2_capable();
        GcmHw::detect().filter(|_| is_capable).map(GcmVaes)
    }

    pub fn hw(self) -> GcmHw {
        self.0
    }

    /// As `GcmHw`'s.
    pub fn update<const SEALS: bool>(
        self,
        key: &AesKey,
        powers: &Powers,
        ivec: &Block,
        xi: &mut u128,
        blocks: &mut [Block],
    ) {
        run!(aes_gcm_avx2_x86_64::update::<SEALS>(
            key, powers, ivec, xi, blocks
        ));
    }
}
