//! HMAC (RFC 2104), as BoringSSL's crypto/fipsmodule/hmac/hmac.cc.inc computes it over an EVP_MD: the key,
//! hashed when longer than a block and zero-padded to one, keys an inner and an outer hash once; each MAC then
//! resumes from copies of them. Its speed and constant-time behaviour are the hash's.

use crate::digest::{EVP_MAX_MD_BLOCK_SIZE, EVP_MAX_MD_SIZE, EvpMd, EvpMdCtx, State};

/// HMAC_CTX: the keyed inner and outer hashes, and the running inner hash of the MAC in progress, which
/// HMAC_Final consumes and `init` restores.
#[derive(Clone)]
pub struct HmacCtx {
    md: EvpMd,
    i_ctx: EvpMdCtx,
    o_ctx: EvpMdCtx,
    md_ctx: Option<EvpMdCtx>,
}

impl HmacCtx {
    /// HMAC_Init_ex with a key and `md` (RFC 2104 §2): the key block is the key, or its hash when it is longer
    /// than a block, padded with zeros; the inner hash absorbs it XORed with 0x36 and the outer with 0x5c.
    pub fn new(md: EvpMd, key: &[u8]) -> Self {
        let block_size = md.block_size();
        debug_assert!(
            block_size <= EVP_MAX_MD_BLOCK_SIZE && md.size() <= block_size,
            "{md:?}'s block holds its output"
        );
        let mut key_block = [0u8; EVP_MAX_MD_BLOCK_SIZE];
        if block_size < key.len() {
            // Long keys are hashed.
            let mut ctx = EvpMdCtx::new(md);
            ctx.update(key);
            ctx.final_into(&mut key_block[..md.size()]);
        } else {
            key_block[..key.len()].copy_from_slice(key);
        }
        let mut pad = [0u8; EVP_MAX_MD_BLOCK_SIZE];
        let mut keyed = |byte: u8| {
            for (p, k) in pad.iter_mut().zip(&key_block).take(block_size) {
                *p = byte ^ k;
            }
            let mut ctx = EvpMdCtx::new(md);
            ctx.update(&pad[..block_size]);
            ctx
        };
        let (i_ctx, o_ctx) = (keyed(0x36), keyed(0x5c));
        Self {
            md,
            md_ctx: Some(i_ctx.clone()),
            i_ctx,
            o_ctx,
        }
    }

    /// HMAC_Init_ex with no key and the same hash: the next MAC starts from the keyed inner hash.
    pub fn init(&mut self) {
        self.md_ctx = Some(self.i_ctx.clone());
    }

    /// HMAC_CTX_get_md.
    pub fn md(&self) -> EvpMd {
        self.md
    }

    /// HMAC_size: the MAC's length, the hash's.
    pub fn size(&self) -> usize {
        self.md.size()
    }

    /// HMAC_Update.
    pub fn update(&mut self, data: &[u8]) {
        self.md_ctx
            .as_mut()
            .expect("HMAC_Update follows HMAC_Init_ex: a context HMAC_Final consumed is re-initialised first")
            .update(data);
    }

    /// HMAC_Final into `out`, HMAC_size bytes: the outer hash over the inner hash's output. The context is
    /// consumed until `init`.
    pub fn final_into(&mut self, out: &mut [u8]) {
        debug_assert_eq!(out.len(), self.size(), "HMAC_Final writes HMAC_size bytes");
        let inner = self
            .md_ctx
            .take()
            .expect("HMAC_Final follows HMAC_Init_ex: a context HMAC_Final consumed is re-initialised first");
        let mut buf = [0u8; EVP_MAX_MD_SIZE];
        let buf = &mut buf[..self.md.size()];
        inner.final_into(buf);
        let mut outer = self.o_ctx.clone();
        outer.update(buf);
        outer.final_into(out);
    }

    /// HMAC_Final, returning the HMAC_size bytes.
    pub fn finish(&mut self) -> Vec<u8> {
        let mut out = vec![0u8; self.size()];
        self.final_into(&mut out);
        out
    }
}

/// What a MAC in pieces goes on from: the states of the inner and of the outer hash behind their key block (RFC 2104 §4). The inner one goes
/// over the message by `EvpMd::blocks`.
pub fn hmac_start(md: EvpMd, key: &[u8]) -> [State; 2] {
    let block_size = md.block_size();
    let mut key_block = [0; EVP_MAX_MD_BLOCK_SIZE];
    if key.len() > block_size {
        key_block[..md.size()].copy_from_slice(&md.digest(key));
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    [0x36, 0x5c].map(|pad| md.blocks(&md.start(), &key_block.map(|k| k ^ pad)[..block_size]))
}

/// The MAC, in the first bytes, of a message of `length` bytes whose whole blocks are in `inner` and whose bytes behind them are `rest`.
pub fn hmac_end(md: EvpMd, inner: &State, outer: &State, rest: &[u8], length: u64) -> State {
    let key_block = md.block_size() as u64;
    let hashed = md.end(inner, rest, key_block + length);
    md.end(outer, &hashed[..md.size()], key_block + md.size() as u64)
}

/// HMAC: the MAC of `data` under `key` with `md`.
pub fn hmac(md: EvpMd, key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut ctx = HmacCtx::new(md, key);
    ctx.update(data);
    ctx.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file_test::FileTest;

    /// GetDigest over the names hmac_tests.txt uses; None for MD5 and SHA-224, which no TLS or certificate
    /// algorithm the stack runs names, so it has no EVP_MD for them.
    fn get_digest(name: &str) -> Option<EvpMd> {
        match name {
            "SHA1" => Some(EvpMd::Sha1),
            "SHA256" => Some(EvpMd::Sha256),
            "SHA384" => Some(EvpMd::Sha384),
            "SHA512" => Some(EvpMd::Sha512),
            "MD5" | "SHA224" => None,
            _ => panic!("Unknown digest: {name}"),
        }
    }

    /// HMACTest.TestVectors over crypto/hmac/hmac_tests.txt at 7968531b (RFC 2104's, RFC 4231's and NIST's
    /// vectors): the one-shot MAC, the context, a context re-initialised with the same key, and the input fed
    /// one byte at a time.
    #[test]
    fn test_vectors() {
        let (mut run, mut skipped) = (0, 0);
        let cases = FileTest::run(
            "crypto/hmac/hmac_tests.txt",
            include_str!("testdata/hmac_tests.txt"),
            |t| {
                let digest_str = t.get("HMAC");
                let (key, input, output) = (
                    t.get_bytes("Key"),
                    t.get_bytes("Input"),
                    t.get_bytes("Output"),
                );
                let Some(digest) = get_digest(digest_str) else {
                    skipped += 1;
                    return;
                };
                assert_eq!(digest.size(), output.len());
                assert_eq!(hmac(digest, &key, &input), output);
                let mut ctx = HmacCtx::new(digest, &key);
                ctx.update(&input);
                assert_eq!(ctx.finish(), output);
                ctx.init();
                ctx.update(&input);
                assert_eq!(ctx.finish(), output);
                let block = digest.block_size();
                let (whole, rest) = input.split_at(input.len() - input.len() % block);
                let [inner, outer] = hmac_start(digest, &key);
                let inner = whole
                    .chunks(block)
                    .fold(inner, |state, block| digest.blocks(&state, block));
                let mac = hmac_end(digest, &inner, &outer, rest, input.len() as u64);
                assert_eq!(mac[..digest.size()], output[..]);
                ctx.init();
                for b in &input {
                    ctx.update(std::slice::from_ref(b));
                }
                assert_eq!(ctx.finish(), output);
                assert_eq!((ctx.md(), ctx.size()), (digest, digest.size()));
                run += 1;
            },
        );
        assert_eq!((cases, run, skipped), (23, 16, 7), "every case read");
    }

    /// RFC 4231 §4's test cases for HMAC-SHA-256, -384 and -512; SHA-224 has no EvpMd. Test Case 5's outputs are
    /// truncated to 128 bits, and compared as the MAC's prefix.
    #[test]
    fn rfc4231_vectors() {
        let (mut run, mut skipped) = (0, 0);
        let cases = FileTest::run(
            "rfc4231_tests.txt",
            include_str!("testdata/rfc4231_tests.txt"),
            |t| {
                let digest_str = t.get("HMAC");
                let (key, input, output) = (
                    t.get_bytes("Key"),
                    t.get_bytes("Input"),
                    t.get_bytes("Output"),
                );
                let truncate = t
                    .has_attribute("Truncate")
                    .then(|| usize::try_from(t.get_u64("Truncate")).expect("a length"));
                let Some(digest) = get_digest(digest_str) else {
                    skipped += 1;
                    return;
                };
                let mac = hmac(digest, &key, &input);
                assert_eq!(mac.len(), digest.size());
                assert_eq!(mac[..truncate.unwrap_or(mac.len())], output[..]);
                run += 1;
            },
        );
        assert_eq!((cases, run, skipped), (28, 21, 7), "every case read");
    }

    /// A context whose MAC was finalised is not updated again before `init`.
    #[test]
    #[should_panic(expected = "re-initialised first")]
    fn update_after_final() {
        let mut ctx = HmacCtx::new(EvpMd::Sha256, b"key");
        ctx.finish();
        ctx.update(b"more");
    }
}
