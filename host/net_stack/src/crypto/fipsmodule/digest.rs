//! EVP_MD and EVP_MD_CTX, as BoringSSL's crypto/fipsmodule/digest/digest.cc.inc and digests.cc.inc define them:
//! the hash functions the stack names at run time, and a running hash over one of them. Each EVP_MD_CTX arm
//! holds crypto/fipsmodule/sha's context, which digests.cc.inc's init, update and final functions run.

pub mod md32_common;

use crate::crypto::fipsmodule::sha::sha1::ShaCtx;
use crate::crypto::fipsmodule::sha::sha256::Sha256Ctx;
use crate::crypto::fipsmodule::sha::sha512::Sha512Ctx;

/// EVP_MAX_MD_SIZE: SHA-512's output is the longest.
pub const EVP_MAX_MD_SIZE: usize = 64;

/// EVP_MAX_MD_BLOCK_SIZE: SHA-384's and SHA-512's block is the longest.
pub const EVP_MAX_MD_BLOCK_SIZE: usize = 128;

/// EVP_MD: EVP_sha1, EVP_sha256, EVP_sha384 or EVP_sha512 (FIPS 180-4), the hashes TLS and certificate
/// verification name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvpMd {
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

impl EvpMd {
    /// EVP_MD_size: the output length in bytes.
    pub const fn size(self) -> usize {
        match self {
            EvpMd::Sha1 => 20,
            EvpMd::Sha256 => 32,
            EvpMd::Sha384 => 48,
            EvpMd::Sha512 => 64,
        }
    }

    /// EVP_MD_block_size: the compression function's block length in bytes.
    pub const fn block_size(self) -> usize {
        match self {
            EvpMd::Sha1 | EvpMd::Sha256 => 64,
            EvpMd::Sha384 | EvpMd::Sha512 => 128,
        }
    }

    /// EVP_Digest: the hash of `data`.
    pub fn digest(self, data: &[u8]) -> Vec<u8> {
        let mut ctx = EvpMdCtx::new(self);
        ctx.update(data);
        ctx.finish()
    }
}

/// EVP_MD_CTX: a running hash. Clone is EVP_MD_CTX_copy_ex.
#[derive(Clone)]
pub enum EvpMdCtx {
    Sha1(ShaCtx),
    Sha256(Sha256Ctx),
    Sha384(Sha512Ctx),
    Sha512(Sha512Ctx),
}

impl EvpMdCtx {
    /// EVP_DigestInit_ex: the initial state of `md`.
    pub fn new(md: EvpMd) -> Self {
        match md {
            EvpMd::Sha1 => EvpMdCtx::Sha1(ShaCtx::sha1_init()),
            EvpMd::Sha256 => EvpMdCtx::Sha256(Sha256Ctx::sha256_init()),
            EvpMd::Sha384 => EvpMdCtx::Sha384(Sha512Ctx::sha384_init()),
            EvpMd::Sha512 => EvpMdCtx::Sha512(Sha512Ctx::sha512_init()),
        }
    }

    /// EVP_MD_CTX_md.
    pub fn md(&self) -> EvpMd {
        match self {
            EvpMdCtx::Sha1(_) => EvpMd::Sha1,
            EvpMdCtx::Sha256(_) => EvpMd::Sha256,
            EvpMdCtx::Sha384(_) => EvpMd::Sha384,
            EvpMdCtx::Sha512(_) => EvpMd::Sha512,
        }
    }

    /// EVP_DigestUpdate.
    pub fn update(&mut self, data: &[u8]) {
        match self {
            EvpMdCtx::Sha1(h) => h.sha1_update(data),
            EvpMdCtx::Sha256(h) => h.sha256_update(data),
            EvpMdCtx::Sha384(h) | EvpMdCtx::Sha512(h) => h.sha512_update(data),
        }
    }

    /// EVP_DigestFinal_ex into `out`, which is EVP_MD_size bytes. Taking the state by value stands for the
    /// cleanse that follows the final block.
    pub fn final_into(self, out: &mut [u8]) {
        debug_assert_eq!(
            out.len(),
            self.md().size(),
            "EVP_DigestFinal_ex writes exactly EVP_MD_size bytes"
        );
        match self {
            EvpMdCtx::Sha1(h) => out.copy_from_slice(&h.sha1_final()),
            EvpMdCtx::Sha256(h) => out.copy_from_slice(&h.sha256_final()),
            EvpMdCtx::Sha384(h) => out.copy_from_slice(&h.sha384_final()),
            EvpMdCtx::Sha512(h) => out.copy_from_slice(&h.sha512_final()),
        }
    }

    /// EVP_DigestFinal_ex, returning the EVP_MD_size bytes.
    pub fn finish(self) -> Vec<u8> {
        let mut out = vec![0u8; self.md().size()];
        self.final_into(&mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FIPS 180-4's sizes and the first bytes of the "abc" digests in NIST's SHA examples; a context fed in
    /// pieces, and a copy taken midway, agree with the one-shot digest.
    #[test]
    fn sizes_and_abc() {
        for (md, size, block, abc_prefix) in [
            (EvpMd::Sha1, 20, 64, "a9993e36"),
            (EvpMd::Sha256, 32, 64, "ba7816bf"),
            (EvpMd::Sha384, 48, 128, "cb00753f"),
            (EvpMd::Sha512, 64, 128, "ddaf35a1"),
        ] {
            assert_eq!((md.size(), md.block_size()), (size, block));
            assert!(md.size() <= EVP_MAX_MD_SIZE && md.block_size() <= EVP_MAX_MD_BLOCK_SIZE);
            let abc = md.digest(b"abc");
            assert_eq!(abc.len(), size);
            let hex: String = abc[..4].iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(hex, abc_prefix, "{md:?}");
            let mut ctx = EvpMdCtx::new(md);
            assert_eq!(ctx.md(), md);
            ctx.update(b"a");
            let mut copy = ctx.clone();
            ctx.update(b"bc");
            copy.update(b"bc");
            assert_eq!(ctx.finish(), abc);
            assert_eq!(copy.finish(), abc);
        }
    }
}
