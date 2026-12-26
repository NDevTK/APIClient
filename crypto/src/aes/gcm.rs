//! BoringSSL's crypto/fipsmodule/aes/gcm.cc.inc and the AES-GCM of crypto/fipsmodule/cipher/e_aes.cc.inc: NIST SP 800-38D with a tag of 16
//! bytes, in place, as a whole message or in pieces.

use super::{AES_BLOCK_SIZE, AesKey, Block, gcm_nohw, xor16};
#[cfg(target_arch = "x86_64")]
use crate::asm::aes::GcmVaes;
use crate::asm::aes::{GcmHw, Powers};
use crate::mem::{crypto_memcmp, openssl_cleanse};

/// The nonce of each message of TLS and QUIC. `AesGcm::first_counter` takes others.
pub const GCM_NONCE_SIZE: usize = 12;
pub const GCM_TAG_SIZE: usize = 16;

/// SP 800-38D §5.2.1.1 Input Data: the bytes of the longest text, whose counters do not come back to the first.
pub const GCM_MAX_TEXT: u64 = (1 << 36) - 32;

/// gcm_impl_t.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Impl {
    /// gcm_separate, with aes_nohw and gcm_nohw.
    Separate,
    /// gcm_x86_aesni and gcm_arm64_aes.
    Hw(GcmHw),
    /// gcm_x86_vaes_avx2.
    #[cfg(target_arch = "x86_64")]
    Vaes(GcmVaes),
}

impl Impl {
    /// CRYPTO_gcm128_init_aes_key's choice, by the CPU.
    fn choose() -> Impl {
        #[cfg(target_arch = "x86_64")]
        if let Some(vaes) = GcmVaes::detect() {
            return Impl::Vaes(vaes);
        }
        GcmHw::detect().map_or(Impl::Separate, Impl::Hw)
    }

    fn hw(self) -> Option<GcmHw> {
        match self {
            Impl::Separate => None,
            Impl::Hw(hw) => Some(hw),
            #[cfg(target_arch = "x86_64")]
            Impl::Vaes(vaes) => Some(vaes.hw()),
        }
    }

    /// Those that this CPU can run.
    #[cfg(test)]
    pub(super) fn all() -> Vec<Impl> {
        let mut all = vec![Impl::Separate];
        all.extend(GcmHw::detect().map(Impl::Hw));
        #[cfg(target_arch = "x86_64")]
        all.extend(GcmVaes::detect().map(Impl::Vaes));
        all
    }
}

/// GCM128_KEY: a key with its round keys and the powers of the hash key, wiped as `AesKey` is.
pub struct AesGcm {
    aes: AesKey,
    /// Htable: as `GcmHw` lays it out, or the first power alone for gcm_nohw.
    powers: Powers,
    by: Impl,
}

impl Drop for AesGcm {
    fn drop(&mut self) {
        for power in &mut self.powers {
            let mut bytes = power.to_ne_bytes();
            openssl_cleanse(&mut bytes);
            *power = u128::from_ne_bytes(bytes);
        }
    }
}

/// GCM128_CONTEXT: where a message is between two pieces. It is plain bytes and numbers, which can be kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GcmState {
    /// The counter block that the tag is encrypted with.
    pub first: Block,
    /// The one of the next block of the text.
    pub counter: Block,
    /// Xi: the hash of what came.
    pub sum: Block,
    /// The bytes of the additional data and of the text that came.
    pub ad_len: u64,
    pub text_len: u64,
}

impl AesGcm {
    /// aead_aes_gcm_init_impl: none for a key of neither 16 nor 32 bytes.
    pub fn new(key: &[u8]) -> Option<AesGcm> {
        AesGcm::with(Impl::choose(), key)
    }

    /// As `AesKey::portable`.
    pub fn portable(key: &[u8]) -> Option<AesGcm> {
        AesGcm::with(Impl::Separate, key)
    }

    /// CRYPTO_gcm128_init_aes_key.
    pub(super) fn with(by: Impl, key: &[u8]) -> Option<AesGcm> {
        let aes = AesKey::with(by.hw().map(GcmHw::aes), key)?;
        let mut h = [0; AES_BLOCK_SIZE];
        aes.encrypt(&mut h);
        let first = gcm_nohw::init(u128::from_be_bytes(h));
        openssl_cleanse(&mut h);
        let powers = match by.hw() {
            Some(hw) => hw.init(first),
            None => [first; _],
        };
        Some(AesGcm { aes, powers, by })
    }

    /// CRYPTO_ghash_init's ghash_func: whole blocks into `xi`.
    fn ghash_blocks(&self, xi: &mut u128, blocks: &[Block]) {
        match self.by.hw() {
            Some(hw) => hw.ghash(xi, &self.powers, blocks),
            None => gcm_nohw::ghash(xi, self.powers[0], blocks),
        }
    }

    fn ghash_padded(&self, xi: &mut u128, bytes: &[u8]) {
        let (blocks, rest) = bytes.as_chunks::<AES_BLOCK_SIZE>();
        if !blocks.is_empty() {
            self.ghash_blocks(xi, blocks);
        }
        if !rest.is_empty() {
            let mut last = [0; AES_BLOCK_SIZE];
            last[..rest.len()].copy_from_slice(rest);
            self.ghash_blocks(xi, &[last]);
        }
    }

    /// GHASH (SP 800-38D §6.4) from `sum` on over the bytes with zeros behind them up to a whole block.
    pub fn ghash(&self, sum: &Block, bytes: &[u8]) -> Block {
        let mut xi = u128::from_be_bytes(*sum);
        self.ghash_padded(&mut xi, bytes);
        xi.to_be_bytes()
    }

    /// The whole blocks of CRYPTO_gcm128_encrypt, or of CRYPTO_gcm128_decrypt where not `SEALS`.
    fn update<const SEALS: bool>(&self, ivec: &Block, xi: &mut u128, blocks: &mut [Block]) {
        /// GHASH_CHUNK in blocks: what is hashed while it is still in the first cache.
        const CHUNK: usize = 3 * 1024 / AES_BLOCK_SIZE;
        let (aes, powers) = (&self.aes, &self.powers);
        match self.by {
            Impl::Separate => {
                let mut ivec = *ivec;
                for blocks in blocks.chunks_mut(CHUNK) {
                    if !SEALS {
                        self.ghash_blocks(xi, blocks);
                    }
                    aes.ctr32_encrypt_blocks(&ivec, blocks);
                    if SEALS {
                        self.ghash_blocks(xi, blocks);
                    }
                    advance(&mut ivec, blocks.len());
                }
            }
            Impl::Hw(hw) => hw.update::<SEALS>(aes, powers, ivec, xi, blocks),
            #[cfg(target_arch = "x86_64")]
            Impl::Vaes(vaes) => vaes.update::<SEALS>(aes, powers, ivec, xi, blocks),
        }
    }

    /// SP 800-38D §7.1, step 2: the counter block ahead of the text's, which is the nonce's hash where the nonce has not 12 bytes. That one is
    /// `ghash` from zeros over the nonce, and then over 8 bytes of zeros and the count of its bits as 8 bytes. Who calls has refused an empty nonce.
    pub fn first_counter(&self, nonce: &[u8]) -> Block {
        assert!(
            !nonce.is_empty(),
            "a nonce has a bit at least (SP 800-38D §5.2.1.1)"
        );
        let mut out = [0; AES_BLOCK_SIZE];
        if nonce.len() == GCM_NONCE_SIZE {
            out[..GCM_NONCE_SIZE].copy_from_slice(nonce);
            out[AES_BLOCK_SIZE - 1] = 1;
            return out;
        }
        let sum = self.ghash(&out, nonce);
        out[8..].copy_from_slice(&(8 * nonce.len() as u64).to_be_bytes());
        self.ghash(&sum, &out)
    }

    /// CRYPTO_gcm128_init_ctx, with `first_counter`'s block.
    pub fn start(&self, first: &Block) -> GcmState {
        let mut counter = *first;
        advance(&mut counter, 1);
        GcmState {
            first: *first,
            counter,
            sum: [0; AES_BLOCK_SIZE],
            ad_len: 0,
            text_len: 0,
        }
    }

    /// CRYPTO_gcm128_aad: a piece of the additional data, which comes ahead of the text. Each but the last is of whole blocks.
    pub fn aad(&self, state: &mut GcmState, ad: &[u8]) {
        debug_assert!(
            state.text_len == 0 && state.ad_len.is_multiple_of(AES_BLOCK_SIZE as u64),
            "additional data behind {} bytes of it and {} of the text",
            state.ad_len,
            state.text_len
        );
        state.sum = self.ghash(&state.sum, ad);
        state.ad_len += ad.len() as u64;
    }

    /// CRYPTO_gcm128_encrypt, or CRYPTO_gcm128_decrypt where not `SEALS`: a piece of the text, of which each but the last is of whole blocks.
    fn crypt<const SEALS: bool>(&self, state: &mut GcmState, inout: &mut [u8]) {
        debug_assert!(
            state.text_len.is_multiple_of(AES_BLOCK_SIZE as u64),
            "a piece of the text behind {} bytes of it",
            state.text_len
        );
        state.text_len += inout.len() as u64;
        assert!(
            state.text_len <= GCM_MAX_TEXT,
            "a text of {} bytes, which the caller refuses",
            state.text_len
        );
        let mut xi = u128::from_be_bytes(state.sum);
        let (blocks, rest) = inout.as_chunks_mut::<AES_BLOCK_SIZE>();
        self.update::<SEALS>(&state.counter, &mut xi, blocks);
        advance(&mut state.counter, blocks.len());
        if !rest.is_empty() {
            let mut mask = state.counter;
            self.aes.encrypt(&mut mask);
            if !SEALS {
                self.ghash_padded(&mut xi, rest);
            }
            for (byte, mask) in rest.iter_mut().zip(mask) {
                *byte ^= mask;
            }
            if SEALS {
                self.ghash_padded(&mut xi, rest);
            }
        }
        state.sum = xi.to_be_bytes();
    }

    pub fn encrypt(&self, state: &mut GcmState, inout: &mut [u8]) {
        self.crypt::<true>(state, inout);
    }

    /// The text of ciphertext that is not known to be authentic: a caller gives nothing of it on before `tag` is the message's.
    pub fn decrypt(&self, state: &mut GcmState, inout: &mut [u8]) {
        self.crypt::<false>(state, inout);
    }

    /// CRYPTO_gcm128_tag.
    pub fn tag(&self, state: &GcmState) -> [u8; GCM_TAG_SIZE] {
        let mut lengths = [0; AES_BLOCK_SIZE];
        lengths[..8].copy_from_slice(&(8 * state.ad_len).to_be_bytes());
        lengths[8..].copy_from_slice(&(8 * state.text_len).to_be_bytes());
        let sum = self.ghash(&state.sum, &lengths);
        let mut tag = state.first;
        self.aes.encrypt(&mut tag);
        xor16(&mut tag, &sum);
        tag
    }

    fn whole<const SEALS: bool>(
        &self,
        nonce: &[u8],
        ad: &[u8],
        inout: &mut [u8],
    ) -> [u8; GCM_TAG_SIZE] {
        let mut state = self.start(&self.first_counter(nonce));
        self.aad(&mut state, ad);
        self.crypt::<SEALS>(&mut state, inout);
        self.tag(&state)
    }

    /// aead_aes_gcm_seal_scatter: the plaintext becomes the ciphertext, whose tag it gives.
    pub fn seal(&self, nonce: &[u8], ad: &[u8], inout: &mut [u8]) -> [u8; GCM_TAG_SIZE] {
        self.whole::<true>(nonce, ad, inout)
    }

    /// aead_aes_gcm_openv_detached: the ciphertext becomes the plaintext, or zeros, and false, where the tag is not the message's.
    #[must_use]
    pub fn open(
        &self,
        nonce: &[u8],
        ad: &[u8],
        inout: &mut [u8],
        tag: &[u8; GCM_TAG_SIZE],
    ) -> bool {
        let is_it = crypto_memcmp(&self.whole::<false>(nonce, ad, inout), tag) == 0;
        if !is_it {
            inout.fill(0);
        }
        is_it
    }
}

/// The counter in the last four bytes, big endian, by so many blocks.
fn advance(ivec: &mut Block, blocks: usize) {
    let counter = &mut ivec[GCM_NONCE_SIZE..];
    let ctr = u32::from_be_bytes((&*counter).try_into().expect("four bytes"));
    counter.copy_from_slice(&ctr.wrapping_add(blocks as u32).to_be_bytes());
}
