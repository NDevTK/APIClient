//! AES Key Wrap (RFC 3394), as BoringSSL's AES_wrap_key and AES_unwrap_key (crypto/fipsmodule/aes/key_wrap.cc.inc) have it: a key that is sealed by
//! another one. The same two give the same bytes, which says nothing where no key is there twice.

use super::AesKey;
use crate::mem::{crypto_memcmp, openssl_cleanse};

/// §2.2.3.1 Default Initial Value.
const DEFAULT_IV: [u8; 8] = [0xa6; 8];
const ROUNDS: u64 = 6;

/// How many bytes are more in what is sealed.
pub const MORE: usize = DEFAULT_IV.len();

type Block = [u8; 16];

fn halves(block: &mut Block) -> (&mut [u8], &mut [u8]) {
    block.split_at_mut(8)
}

/// A key of 256 bits, sealed by another such.
pub fn wrapped(by: &[u8; 32], key: &[u8; 32]) -> [u8; 32 + MORE] {
    let mut out = [0; 32 + MORE];
    wrap(
        &AesKey::new(by).expect("it has a length of these"),
        key,
        &mut out,
    );
    out
}

/// That key, or none where these bytes are not sealed by this one.
pub fn unwrapped(by: &[u8; 32], sealed: &[u8]) -> Option<[u8; 32]> {
    let sealed: &[u8; 32 + MORE] = sealed.try_into().ok()?;
    let mut out = [0; 32];
    let by = AesKey::new(by).expect("it has a length of these");
    unwrap(&by, sealed, &mut out).then_some(out)
}

/// §2.2.1 Key Wrap. `key` has two blocks of 64 bits or more, and `out` one more.
pub fn wrap(by: &AesKey, key: &[u8], out: &mut [u8]) {
    let count = key.len() / 8;
    assert!(key.len().is_multiple_of(8) && count >= 2, "it is no key");
    assert_eq!(out.len(), key.len() + MORE, "the sealed key has its room");
    let mut a: Block = [0; 16];
    a[..8].copy_from_slice(&DEFAULT_IV);
    out[8..].copy_from_slice(key);
    for step in 0..ROUNDS * count as u64 {
        let r = &mut out[8 * (step as usize % count + 1)..][..8];
        a[8..].copy_from_slice(r);
        by.encrypt(&mut a);
        let (msb, lsb) = halves(&mut a);
        r.copy_from_slice(lsb);
        let t = u64::from_be_bytes((&*msb).try_into().expect("half")) ^ (step + 1);
        msb.copy_from_slice(&t.to_be_bytes());
    }
    out[..8].copy_from_slice(&a[..8]);
    openssl_cleanse(&mut a);
}

/// §2.2.2 Key Unwrap. False, and nothing in `out`, where it is not sealed by this key.
pub fn unwrap(by: &AesKey, sealed: &[u8], out: &mut [u8]) -> bool {
    let count = (sealed.len() / 8).saturating_sub(1);
    assert_eq!(out.len() + MORE, sealed.len(), "the key has its room");
    if !sealed.len().is_multiple_of(8) || count < 2 {
        return false;
    }
    let mut a: Block = [0; 16];
    a[..8].copy_from_slice(&sealed[..8]);
    out.copy_from_slice(&sealed[8..]);
    for step in (0..ROUNDS * count as u64).rev() {
        let r = &mut out[8 * (step as usize % count)..][..8];
        let (msb, lsb) = halves(&mut a);
        let t = u64::from_be_bytes((&*msb).try_into().expect("half")) ^ (step + 1);
        msb.copy_from_slice(&t.to_be_bytes());
        lsb.copy_from_slice(r);
        by.decrypt(&mut a);
        r.copy_from_slice(&a[8..]);
    }
    let is_its = crypto_memcmp(&a[..8], &DEFAULT_IV) == 0;
    if !is_its {
        openssl_cleanse(out);
    }
    openssl_cleanse(&mut a);
    is_its
}

#[cfg(test)]
mod tests {
    use super::*;

    /// §4.6 Wrap 256 bits of Key Data with a 256-bit KEK, and §4.1 of 128 with 128.
    #[test]
    fn test_vectors() {
        let hex = |text: &str| -> Vec<u8> {
            let byte = |at: usize| u8::from_str_radix(&text[2 * at..][..2], 16).expect("hex");
            (0..text.len() / 2).map(byte).collect()
        };
        for (by, key, sealed) in [
            (
                "000102030405060708090A0B0C0D0E0F101112131415161718191A1B1C1D1E1F",
                "00112233445566778899AABBCCDDEEFF000102030405060708090A0B0C0D0E0F",
                "28C9F404C4B810F4CBCCB35CFB87F8263F5786E2D80ED326CBC7F0E71A99F43BFB988B9B7A02DD21",
            ),
            (
                "000102030405060708090A0B0C0D0E0F",
                "00112233445566778899AABBCCDDEEFF",
                "1FA68B0A8112B447AEF34BD8FB5A7B829D3E862371D2CFE5",
            ),
        ] {
            let (by, key, wanted) = (AesKey::new(&hex(by)).expect("a key"), hex(key), hex(sealed));
            let mut sealed = vec![0; wanted.len()];
            wrap(&by, &key, &mut sealed);
            assert_eq!(sealed, wanted);
            let mut opened = vec![0; key.len()];
            assert!(unwrap(&by, &sealed, &mut opened));
            assert_eq!(opened, key);
            for at in 0..sealed.len() {
                sealed[at] ^= 1;
                assert!(!unwrap(&by, &sealed, &mut opened) && opened.iter().all(|of| *of == 0));
                sealed[at] ^= 1;
            }
        }
        let by = AesKey::new(&[1; 32]).expect("a key");
        assert!(!unwrap(&by, &[0; 16], &mut [0; 8]), "it is too short");
        assert!(
            !unwrap(&by, &[0; 25], &mut [0; 17]),
            "it has no whole blocks"
        );
    }
}
