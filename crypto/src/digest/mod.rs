//! EVP_MD and EVP_MD_CTX, as BoringSSL's crypto/fipsmodule/digest/digest.cc.inc and digests.cc.inc define them:
//! the hash functions a caller names at run time, a state of one that is plain bytes, and a running hash over one of them. Each EVP_MD_CTX arm
//! holds crypto/fipsmodule/sha's context, which digests.cc.inc's init, update and final functions run.

pub mod md32_common;

use crate::sha::sha1::{SHA1_INITIAL, ShaCtx, sha1_block_data_order};
use crate::sha::sha256::{SHA256_INITIAL, Sha256Ctx, sha256_block_data_order};
use crate::sha::sha512::{SHA384_INITIAL, SHA512_INITIAL, Sha512Ctx, sha512_block_data_order};

/// EVP_MAX_MD_SIZE: SHA-512's output is the longest.
pub const EVP_MAX_MD_SIZE: usize = 64;

/// EVP_MAX_MD_BLOCK_SIZE: SHA-384's and SHA-512's block is the longest.
pub const EVP_MAX_MD_BLOCK_SIZE: usize = 128;

/// The state between two blocks: the words of the chaining value, each big-endian, then zeros. Who hashes a long message in pieces keeps it.
pub type State = [u8; 64];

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

    /// The state ahead of the first block.
    pub fn start(self) -> State {
        match self {
            EvpMd::Sha1 => narrow(&SHA1_INITIAL),
            EvpMd::Sha256 => narrow(&SHA256_INITIAL),
            EvpMd::Sha384 => wide(&SHA384_INITIAL),
            EvpMd::Sha512 => wide(&SHA512_INITIAL),
        }
    }

    /// `state` behind these blocks, which are whole.
    pub fn blocks(self, state: &State, blocks: &[u8]) -> State {
        debug_assert!(
            blocks.len().is_multiple_of(self.block_size()),
            "{} bytes are not whole blocks of {}",
            blocks.len(),
            self.block_size()
        );
        match self {
            EvpMd::Sha1 => {
                let mut words = narrow_of::<5>(state);
                sha1_block_data_order(&mut words, blocks.as_chunks().0);
                narrow(&words)
            }
            EvpMd::Sha256 => {
                let mut words = narrow_of::<8>(state);
                sha256_block_data_order(&mut words, blocks.as_chunks().0);
                narrow(&words)
            }
            EvpMd::Sha384 | EvpMd::Sha512 => {
                let mut words = wide_of(state);
                sha512_block_data_order(&mut words, blocks.as_chunks().0);
                wide(&words)
            }
        }
    }

    /// The state behind a message of `length` bytes whose bytes behind its last whole block are `rest`. The digest is its first `size` bytes.
    pub fn end(self, state: &State, rest: &[u8], length: u64) -> State {
        let (last, end) = self.padded(rest, length);
        self.blocks(state, &last[..end])
    }

    /// FIPS 180-4 §5.1 Padding the Message: the last one or two blocks, and their bytes.
    fn padded(self, rest: &[u8], length: u64) -> ([u8; 2 * EVP_MAX_MD_BLOCK_SIZE], usize) {
        let block = self.block_size();
        debug_assert!(
            rest.len() as u64 == length % block as u64,
            "{} bytes are not what {length} leave behind blocks of {block}",
            rest.len()
        );
        // The bits' count is the last eighth of a block.
        let count = block / 8;
        let mut last = [0; 2 * EVP_MAX_MD_BLOCK_SIZE];
        last[..rest.len()].copy_from_slice(rest);
        last[rest.len()] = 0x80;
        let has_room = rest.len() + 1 + count <= block;
        let end = if has_room { block } else { 2 * block };
        let bits = (u128::from(length) * 8).to_be_bytes();
        last[end - count..end].copy_from_slice(&bits[16 - count..]);
        (last, end)
    }

    /// EVP_Digest: the hash of `data`.
    pub fn digest(self, data: &[u8]) -> Vec<u8> {
        let mut ctx = EvpMdCtx::new(self);
        ctx.update(data);
        ctx.finish()
    }
}

fn narrow(words: &[u32]) -> State {
    let mut state = [0; 64];
    for (to, word) in state.as_chunks_mut().0.iter_mut().zip(words) {
        *to = word.to_be_bytes();
    }
    state
}

fn narrow_of<const N: usize>(state: &State) -> [u32; N] {
    std::array::from_fn(|i| u32::from_be_bytes(state.as_chunks().0[i]))
}

fn wide(words: &[u64; 8]) -> State {
    let mut state = [0; 64];
    for (to, word) in state.as_chunks_mut().0.iter_mut().zip(words) {
        *to = word.to_be_bytes();
    }
    state
}

fn wide_of(state: &State) -> [u64; 8] {
    std::array::from_fn(|i| u64::from_be_bytes(state.as_chunks().0[i]))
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

    const ALL: [EvpMd; 4] = [EvpMd::Sha1, EvpMd::Sha256, EvpMd::Sha384, EvpMd::Sha512];

    /// NIST's examples by the portable compressions alone, which no CPU of today would run otherwise.
    #[test]
    fn the_portable_compressions_give_the_standard_s_digests() {
        use crate::sha::{sha1, sha256, sha512};
        let hex = |bytes: &[u8]| -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() };
        let digest = |md: EvpMd, message: &[u8]| {
            let (whole, rest) = message.split_at(message.len() - message.len() % md.block_size());
            let (last, end) = md.padded(rest, message.len() as u64);
            let blocks = [whole, &last[..end]].concat();
            let state = md.start();
            let state = match md {
                EvpMd::Sha1 => {
                    let mut words = narrow_of(&state);
                    sha1::sha1_block_data_order_nohw(&mut words, blocks.as_chunks().0);
                    narrow(&words)
                }
                EvpMd::Sha256 => {
                    let mut words = narrow_of(&state);
                    sha256::sha256_block_data_order_nohw(&mut words, blocks.as_chunks().0);
                    narrow(&words)
                }
                EvpMd::Sha384 | EvpMd::Sha512 => {
                    let mut words = wide_of(&state);
                    sha512::sha512_block_data_order_nohw(&mut words, blocks.as_chunks().0);
                    wide(&words)
                }
            };
            hex(&state[..md.size()])
        };
        assert_eq!(
            ALL.map(|md| digest(md, b"abc")),
            [
                "a9993e364706816aba3e25717850c26c9cd0d89d",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
                "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed\
                 8086072ba1e7cc2358baeca134c825a7",
                "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
                 2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f",
            ]
        );
        let million = vec![b'a'; 1_000_000];
        assert_eq!(
            digest(EvpMd::Sha1, &million),
            "34aa973cd4c4daa4f61eeb2bdbad27316534016f"
        );
        for length in [0, 55, 56, 64, 111, 112, 128, 700] {
            for md in ALL {
                assert_eq!(
                    digest(md, &million[..length]),
                    hex(&md.digest(&million[..length])),
                    "{md:?} of {length} bytes"
                );
            }
        }
    }

    /// A hash that stops behind every block says what one says that does not.
    #[test]
    fn a_hash_goes_on_from_its_state() {
        let message: Vec<u8> = (0..700u32).map(|i| (i * 131 + 7) as u8).collect();
        for md in ALL {
            for length in 0..message.len() {
                let block = md.block_size();
                let (whole, rest) = message[..length].split_at(length - length % block);
                let state = whole
                    .chunks(block)
                    .fold(md.start(), |state, block| md.blocks(&state, block));
                let end = md.end(&state, rest, length as u64);
                assert_eq!(end[..md.size()], md.digest(&message[..length])[..]);
            }
        }
    }
}
