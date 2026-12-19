//! TLS 1.2's CBC record protection with HMAC-SHA1 (RFC 5246 §6.2.3.2 CBC Block Cipher, MAC-then-encrypt), as
//! BoringSSL's crypto/cipher/e_tls.cc seals and opens it, with crypto/cipher/tls_cbc.cc's constant-time padding
//! check, MAC extraction and MAC computation: how much of a record is padding is secret until the MAC verifies,
//! so neither timing nor memory access may depend on it (the Lucky Thirteen countermeasure).

use aes::cipher::{Array, BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use aes::{Aes128, Aes256};

use crate::crypto::fipsmodule::digest::EvpMd;
use crate::crypto::fipsmodule::hmac::HmacCtx;
use crate::crypto::fipsmodule::sha::sha1::{
    SHA_CBLOCK, SHA_DIGEST_LENGTH, ShaCtx, sha1_output_state,
};
use crate::crypto::mem::crypto_memcmp;

/// AES's block length.
const AES_BLOCK_SIZE: usize = 16;

/// crypto/internal.h's constant-time primitives over machine words: each returns all ones for true and zero
/// for false, without a branch on its operands.
fn msb(a: usize) -> usize {
    0usize.wrapping_sub(a >> (usize::BITS - 1))
}

fn ct_lt(a: usize, b: usize) -> usize {
    msb(a ^ ((a ^ b) | (a.wrapping_sub(b) ^ a)))
}

fn ct_ge(a: usize, b: usize) -> usize {
    !ct_lt(a, b)
}

fn ct_is_zero(a: usize) -> usize {
    msb(!a & a.wrapping_sub(1))
}

fn ct_eq(a: usize, b: usize) -> usize {
    ct_is_zero(a ^ b)
}

/// value_barrier_w: hides `a` from the optimizer, so a mask is not turned back into a branch.
fn barrier(a: usize) -> usize {
    std::hint::black_box(a)
}

/// EVP_tls_cbc_remove_padding: for `input`, a record's last bytes whose final byte is the padding length,
/// whether the padding is well formed (all ones or zero) and the length without it. Every one of the last 256
/// bytes is read whatever the padding length. None only when the lengths, which are public, cannot hold a MAC.
fn remove_padding(input: &[u8], mac_size: usize) -> Option<(usize, usize)> {
    let overhead = 1 + mac_size;
    if overhead > input.len() {
        return None;
    }
    let padding_length = usize::from(input[input.len() - 1]);
    let mut good = ct_ge(input.len(), overhead + padding_length);
    for i in 0..input.len().min(256) {
        let mask = ct_ge(padding_length, i);
        let b = usize::from(input[barrier(input.len() - 1 - i)]);
        good &= !(mask & (padding_length ^ b));
    }
    let good = ct_eq(0xff, good & 0xff);
    // A bad padding is taken as no padding, so the MAC's position does not reveal which check failed.
    let padding_length = good & (padding_length + 1);
    Some((good, input.len() - padding_length))
}

/// EVP_tls_cbc_copy_mac: the `md_size` bytes ending at secret offset `in_len` of `input`, read by scanning every
/// position the MAC can occupy and rotating the result into place in log2(md_size) constant-time steps.
fn copy_mac(md_size: usize, input: &[u8], in_len: usize) -> [u8; SHA_DIGEST_LENGTH] {
    debug_assert!(md_size == SHA_DIGEST_LENGTH && in_len >= md_size);
    let orig_len = input.len();
    let mac_end = in_len;
    let mac_start = mac_end - md_size;
    // The MAC's position varies by at most 255 bytes, so earlier bytes need not be scanned.
    let scan_start = orig_len.saturating_sub(md_size + 255 + 1);
    let mut rotated = [0u8; SHA_DIGEST_LENGTH];
    let mut rotate_offset = 0usize;
    let mut mac_started = 0u8;
    let mut j = 0;
    for (i, &byte) in input.iter().enumerate().skip(scan_start) {
        if j >= md_size {
            j -= md_size;
        }
        let is_mac_start = ct_eq(i, mac_start);
        mac_started |= is_mac_start as u8;
        let mac_ended = ct_ge(i, mac_end) as u8;
        rotated[j] |= byte & mac_started & !mac_ended;
        rotate_offset |= j & is_mac_start;
        j += 1;
    }
    let mut offset = 1;
    while offset < md_size {
        let skip_rotate = ((rotate_offset & 1) as u8).wrapping_sub(1);
        let mut tmp = [0u8; SHA_DIGEST_LENGTH];
        let mut k = offset;
        for (i, t) in tmp.iter_mut().enumerate().take(md_size) {
            if k >= md_size {
                k -= md_size;
            }
            *t = (skip_rotate & rotated[i]) | (!skip_rotate & rotated[k]);
            k += 1;
        }
        rotated = tmp;
        offset <<= 1;
        rotate_offset >>= 1;
    }
    rotated
}

/// EVP_sha1_final_with_secret_suffix: the digest of what `ctx` hashed and `input[..len]`, where `len` is secret
/// and at most `input.len()`: every block up to the public maximum is compressed, and the one that ends at
/// `len` is kept by mask. None where the bit count would not fit four bytes, which TLS's record limits never
/// reach.
fn evp_sha1_final_with_secret_suffix(
    ctx: &mut ShaCtx,
    input: &[u8],
    len: usize,
) -> Option<[u8; SHA_DIGEST_LENGTH]> {
    let max_len = input.len();
    debug_assert!(
        len <= max_len,
        "the secret length {len} is within the {max_len} bytes given"
    );
    // Bound the input length so `total_bits` below fits in four bytes. This also ensures `input_idx` below
    // does not overflow.
    let max_len_bits = max_len.checked_mul(8)?;
    if ctx.nh != 0 || (ctx.nl as usize).checked_add(max_len_bits)? > u32::MAX as usize {
        return None;
    }

    // What is hashed: ctx.data[..ctx.num], input[..len], a 0x80 byte, zeros to pad up to a block, and eight
    // bytes of length.
    let num_blocks = (ctx.num + len + 1 + 8 + SHA_CBLOCK - 1) >> 6;
    let last_block = num_blocks - 1;
    let max_blocks = (ctx.num + max_len + 1 + 8 + SHA_CBLOCK - 1) >> 6;

    // The bounds above imply `total_bits` fits in four bytes.
    let length_bytes = (ctx.nl + (len << 3) as u32).to_be_bytes();

    // Each expected block is constructed and processed in constant time.
    let mut result = [0u32; 5];
    // `input_idx` is the index into `input` of the current block; it runs past `max_len`, which simplifies
    // the 0x80 byte.
    let mut input_idx = 0;
    for i in 0..max_blocks {
        // Fill `block` from the partial block in `ctx` and from `input`, as if hashing up to `max_len`, and
        // zero the excess afterwards.
        let mut block = [0u8; SHA_CBLOCK];
        let mut block_start = 0;
        if i == 0 {
            block[..ctx.num].copy_from_slice(&ctx.data[..ctx.num]);
            block_start = ctx.num;
        }
        if input_idx < max_len {
            let to_copy = (SHA_CBLOCK - block_start).min(max_len - input_idx);
            block[block_start..block_start + to_copy]
                .copy_from_slice(&input[input_idx..input_idx + to_copy]);
        }

        // Zero any bytes beyond `len` and add the 0x80 byte.
        for (j, b) in block.iter_mut().enumerate().skip(block_start) {
            let idx = input_idx + j - block_start;
            let is_in_bounds = ct_lt(idx, barrier(len)) as u8;
            let is_padding_byte = ct_eq(idx, barrier(len)) as u8;
            *b &= is_in_bounds;
            *b |= 0x80 & is_padding_byte;
        }

        input_idx += SHA_CBLOCK - block_start;

        // Fill in the length if this is the last block.
        let is_last_block = barrier(ct_eq(i, last_block));
        for (j, &l) in length_bytes.iter().enumerate() {
            block[SHA_CBLOCK - 4 + j] |= (is_last_block as u8) & l;
        }

        // Process the block and save the hash state if it is the final value.
        ctx.sha1_transform(&block);
        for (r, &h) in result.iter_mut().zip(&ctx.h) {
            *r |= (is_last_block as u32) & h;
        }
    }
    Some(sha1_output_state(&result))
}

/// tls_cbc_digest_record_sha1: HMAC-SHA1 over `ad`, the plaintext length, the public prefix of the record's
/// data and the first `data_in_trailer` (secret) bytes of `trailer`, at constant time in that length; None
/// where EVP_sha1_final_with_secret_suffix refuses the lengths.
fn digest_record_sha1(
    mac_key: &[u8],
    ad: &[u8],
    len_header: [u8; 2],
    prefix: &[u8],
    trailer: &[u8],
    data_in_trailer: usize,
) -> Option<[u8; SHA_DIGEST_LENGTH]> {
    debug_assert!(
        mac_key.len() <= SHA_CBLOCK,
        "TLS MAC keys are the hash's length"
    );
    let mut pad = [0u8; SHA_CBLOCK];
    pad[..mac_key.len()].copy_from_slice(mac_key);
    for b in &mut pad {
        *b ^= 0x36;
    }
    let mut ctx = ShaCtx::sha1_init();
    ctx.sha1_update(&pad);
    ctx.sha1_update(ad);
    ctx.sha1_update(&len_header);
    // Hash the public minimum length directly, which reduces the number of blocks computed in constant time.
    ctx.sha1_update(prefix);
    let inner = evp_sha1_final_with_secret_suffix(&mut ctx, trailer, data_in_trailer)?;
    // Complete the HMAC in the standard manner.
    for b in &mut pad {
        *b ^= 0x6a;
    }
    let mut outer = ShaCtx::sha1_init();
    outer.sha1_update(&pad);
    outer.sha1_update(&inner);
    Some(outer.sha1_final())
}

/// The block cipher of a CBC suite.
enum Cipher {
    Aes128(Box<Aes128>),
    Aes256(Box<Aes256>),
}

/// One direction's AES-CBC-HMAC-SHA1 state (AEAD_TLS_CTX without an implicit IV): the MAC and encryption keys.
pub struct TlsCbcSha1 {
    mac_key: [u8; SHA_DIGEST_LENGTH],
    cipher: Cipher,
}

/// A record that does not open: bad_record_mac, whichever check failed.
#[derive(Debug, PartialEq, Eq)]
pub struct BadDecrypt;

impl TlsCbcSha1 {
    /// aead_tls_init for AES-128 or AES-256 with HMAC-SHA1: a 20-byte MAC key and a 16- or 32-byte AES key.
    pub fn new(mac_key: &[u8], enc_key: &[u8]) -> Self {
        let mac_key = mac_key.try_into().expect("an HMAC-SHA1 key is 20 bytes");
        let cipher = match enc_key.len() {
            16 => Cipher::Aes128(Box::new(Aes128::new_from_slice(enc_key).expect("16 bytes"))),
            32 => Cipher::Aes256(Box::new(Aes256::new_from_slice(enc_key).expect("32 bytes"))),
            n => panic!("a {n}-byte key is not AES-128's or AES-256's"),
        };
        Self { mac_key, cipher }
    }

    fn encrypt_block(&self, block: &mut [u8]) {
        let block: &mut Array<u8, _> = block.try_into().expect("one AES block");
        match &self.cipher {
            Cipher::Aes128(c) => c.encrypt_block(block),
            Cipher::Aes256(c) => c.encrypt_block(block),
        }
    }

    fn decrypt_block(&self, block: &mut [u8]) {
        let block: &mut Array<u8, _> = block.try_into().expect("one AES block");
        match &self.cipher {
            Cipher::Aes128(c) => c.decrypt_block(block),
            Cipher::Aes256(c) => c.decrypt_block(block),
        }
    }

    /// AES-CBC encryption of whole blocks in place (NIST SP 800-38A §6.2), chained from `iv`.
    pub(crate) fn cbc_encrypt(&self, iv: &[u8; AES_BLOCK_SIZE], buf: &mut [u8]) {
        debug_assert!(buf.len().is_multiple_of(AES_BLOCK_SIZE), "whole blocks");
        let mut prev = *iv;
        for block in buf.chunks_mut(AES_BLOCK_SIZE) {
            for (b, p) in block.iter_mut().zip(&prev) {
                *b ^= p;
            }
            self.encrypt_block(block);
            prev.copy_from_slice(block);
        }
    }

    /// AES-CBC decryption of whole blocks in place, chained from `iv`.
    pub(crate) fn cbc_decrypt(&self, iv: &[u8; AES_BLOCK_SIZE], buf: &mut [u8]) {
        debug_assert!(buf.len().is_multiple_of(AES_BLOCK_SIZE), "whole blocks");
        let mut prev = *iv;
        for block in buf.chunks_mut(AES_BLOCK_SIZE) {
            let saved: [u8; AES_BLOCK_SIZE] = (&*block).try_into().expect("one block");
            self.decrypt_block(block);
            for (b, p) in block.iter_mut().zip(&prev) {
                *b ^= p;
            }
            prev = saved;
        }
    }

    /// The ciphertext length aead_tls_seal produces for `len` bytes: the MAC, then padding to the next whole
    /// block (always at least one byte), after the explicit IV.
    pub fn sealed_len(len: usize) -> usize {
        let pad_len = AES_BLOCK_SIZE - ((len + SHA_DIGEST_LENGTH) & (AES_BLOCK_SIZE - 1));
        AES_BLOCK_SIZE + len + SHA_DIGEST_LENGTH + pad_len
    }

    /// aead_tls_seal: HMAC-SHA1 over `ad` (sequence number, type and version), the length and `input`; the
    /// minimal padding; CBC encryption under `iv`, which precedes the ciphertext.
    pub fn seal(&self, iv: &[u8; AES_BLOCK_SIZE], ad: &[u8; 11], input: &[u8]) -> Vec<u8> {
        let len = u16::try_from(input.len()).expect("a record fragment's length fits 16 bits");
        let mut mac = HmacCtx::new(EvpMd::Sha1, &self.mac_key);
        mac.update(ad);
        mac.update(&len.to_be_bytes());
        mac.update(input);
        let mut buf = input.to_vec();
        buf.extend_from_slice(&mac.finish());
        let pad_len = AES_BLOCK_SIZE - ((input.len() + SHA_DIGEST_LENGTH) & (AES_BLOCK_SIZE - 1));
        buf.resize(buf.len() + pad_len, (pad_len - 1) as u8);
        self.cbc_encrypt(iv, &mut buf);
        let mut out = iv.to_vec();
        out.extend_from_slice(&buf);
        out
    }

    /// aead_tls_openv: CBC decryption of `ciphertext` (after its explicit `iv`), then the padding and the MAC
    /// over `ad`, the recovered length and the data, checked together in constant time.
    pub fn open(
        &self,
        iv: &[u8; AES_BLOCK_SIZE],
        ad: &[u8; 11],
        ciphertext: &[u8],
    ) -> Result<Vec<u8>, BadDecrypt> {
        if ciphertext.len() < SHA_DIGEST_LENGTH || !ciphertext.len().is_multiple_of(AES_BLOCK_SIZE)
        {
            return Err(BadDecrypt);
        }
        let mut buf = ciphertext.to_vec();
        self.cbc_decrypt(iv, &mut buf);
        let total = buf.len();
        // The plaintext ends at least the MAC and at most 256 bytes of padding before the record's end.
        let trailer_len = total.min(SHA_DIGEST_LENGTH + 256);
        let (prefix, trailer) = buf.split_at(total - trailer_len);
        let Some((padding_ok, trailer_minus_padding)) = remove_padding(trailer, SHA_DIGEST_LENGTH)
        else {
            return Err(BadDecrypt);
        };
        let data_in_trailer = trailer_minus_padding - SHA_DIGEST_LENGTH;
        let max_data_in_trailer = trailer_len - SHA_DIGEST_LENGTH;
        let data_len = total - trailer_len + data_in_trailer;
        let Some(mac) = digest_record_sha1(
            &self.mac_key,
            ad,
            (data_len as u16).to_be_bytes(),
            prefix,
            &trailer[..max_data_in_trailer],
            data_in_trailer,
        ) else {
            return Err(BadDecrypt);
        };
        let record_mac = copy_mac(SHA_DIGEST_LENGTH, trailer, trailer_minus_padding);
        let good = ct_eq(crypto_memcmp(&record_mac, &mac) as usize, 0) & padding_ok;
        if barrier(good) == 0 {
            return Err(BadDecrypt);
        }
        buf.truncate(data_len);
        Ok(buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    /// BoringSSL's crypto/cipher/test/aes_{128,256}_cbc_sha1_tls_tests.txt (b780f192), every case: KEY is the
    /// MAC key then the AES key, NONCE the explicit IV, AD the 11-byte sequence-type-version prefix, CT||TAG the
    /// ciphertext. Cases marked NO_SEAL carry non-minimal or bad padding and are only opened; FAILS must not
    /// open.
    #[test]
    fn boringssl_vectors() {
        for (file, data) in [
            (
                "aes_128",
                include_str!("testdata/aes_128_cbc_sha1_tls_tests.txt"),
            ),
            (
                "aes_256",
                include_str!("testdata/aes_256_cbc_sha1_tls_tests.txt"),
            ),
        ] {
            let mut cases = 0;
            for case in data.split("\n\n") {
                let field = |name: &str| {
                    case.lines()
                        .find_map(|l| l.strip_prefix(&format!("{name}: ")))
                        .map(|v| hex(v.trim()))
                };
                let Some(key) = field("KEY") else { continue };
                let (iv, input, ad) = (
                    field("NONCE").unwrap(),
                    field("IN").unwrap(),
                    field("AD").unwrap(),
                );
                let ct = [field("CT").unwrap(), field("TAG").unwrap()].concat();
                let (no_seal, fails) = (field("NO_SEAL").is_some(), field("FAILS").is_some());
                let ctx = TlsCbcSha1::new(&key[..20], &key[20..]);
                let iv: [u8; 16] = iv.try_into().unwrap();
                let ad: [u8; 11] = ad.try_into().unwrap();
                let opened = ctx.open(&iv, &ad, &ct);
                if fails {
                    assert_eq!(opened, Err(BadDecrypt), "{file} case {cases}");
                } else {
                    assert_eq!(opened, Ok(input.clone()), "{file} case {cases}");
                }
                if !no_seal && !fails {
                    let mut expected = iv.to_vec();
                    expected.extend(&ct);
                    assert_eq!(ctx.seal(&iv, &ad, &input), expected, "{file} case {cases}");
                    assert_eq!(TlsCbcSha1::sealed_len(input.len()), expected.len());
                }
                cases += 1;
            }
            assert_eq!(cases, 424, "{file}: every case read");
        }
    }

    #[test]
    fn constant_time_primitives() {
        for (a, b) in [
            (0, 0),
            (1, 0),
            (0, 1),
            (usize::MAX, 0),
            (5, usize::MAX),
            (300, 300),
        ] {
            assert_eq!(ct_lt(a, b) != 0, a < b, "{a} < {b}");
            assert_eq!(ct_ge(a, b) != 0, a >= b);
            assert_eq!(ct_eq(a, b) != 0, a == b);
            assert!(ct_lt(a, b) == 0 || ct_lt(a, b) == usize::MAX);
        }
    }

    /// The secret-suffix SHA-1 equals SHA-1 of the prefix and the suffix for every suffix length; a context
    /// whose bit count leaves no room for the suffix's is refused.
    #[test]
    fn secret_suffix_sha1() {
        use crate::crypto::fipsmodule::sha::sha1::sha1;
        let data: Vec<u8> = (0..300u32).map(|i| (i * 7) as u8).collect();
        for prefix in [0, 1, 55, 64, 100] {
            for len in [0, 1, 55, 56, 63, 64, 65, 119, 120, 200] {
                let mut ctx = ShaCtx::sha1_init();
                ctx.sha1_update(&data[..prefix]);
                let got =
                    evp_sha1_final_with_secret_suffix(&mut ctx, &data[prefix..prefix + 200], len);
                assert_eq!(
                    got,
                    Some(sha1(&data[..prefix + len])),
                    "prefix {prefix}, len {len}"
                );
            }
        }
        let mut ctx = ShaCtx::sha1_init();
        ctx.nl = u32::MAX - 8 * 199;
        assert_eq!(
            evp_sha1_final_with_secret_suffix(&mut ctx, &data[..200], 0),
            None
        );
        let mut ctx = ShaCtx::sha1_init();
        ctx.nh = 1;
        assert_eq!(
            evp_sha1_final_with_secret_suffix(&mut ctx, &data[..1], 0),
            None
        );
    }
}
