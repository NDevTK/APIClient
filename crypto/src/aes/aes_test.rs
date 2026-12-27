//! BoringSSL's crypto/fipsmodule/aes/aes_test.cc's TestVectors and crypto/cipher/aead_test.cc's over AES-GCM at 7968531b, each by every
//! implementation that this CPU can run, and that these agree on texts of every length up to some hundred bytes.

use super::gcm::{AesGcm, Impl};
use super::{AES_BLOCK_SIZE, AesKey};
use crate::asm::aes::AesHw;
use crate::file_test::FileTest;

/// Without the CPU's instructions and, where it has them, with them.
fn forms() -> impl Iterator<Item = Option<AesHw>> {
    [None].into_iter().chain(AesHw::detect().map(Some))
}

/// The raw vectors, but for those of 192 bits. The key wrap of the others is not ported.
#[test]
fn test_vectors() {
    let mut run = 0;
    let cases = FileTest::run(
        "crypto/fipsmodule/aes/aes_tests.txt",
        include_str!("testdata/aes_tests.txt"),
        |t| {
            let [key, plaintext, ciphertext] =
                ["Key", "Plaintext", "Ciphertext"].map(|name| t.get_bytes(name));
            if t.get("Mode") != "Raw" || key.len() == 24 {
                return;
            }
            run += 1;
            for hw in forms() {
                let key = AesKey::with(hw, &key).expect("a key of AES");
                let mut block: [u8; AES_BLOCK_SIZE] = plaintext[..].try_into().expect("a block");
                key.encrypt(&mut block);
                assert_eq!(block, ciphertext[..], "by the CPU: {hw:?}");
                key.decrypt(&mut block);
                assert_eq!(block, plaintext[..], "by the CPU: {hw:?}");
            }
        },
    );
    assert_eq!(
        (run, cases),
        (2, 11),
        "of 128 and of 256 bits, and all cases"
    );
}

fn bytes(count: usize, seed: u32) -> Vec<u8> {
    let mut state = seed;
    let next = || {
        state = state.wrapping_mul(1103515245).wrapping_add(12345);
        (state >> 16) as u8
    };
    std::iter::repeat_with(next).take(count).collect()
}

/// The modes by their definition, a block at a time, against those that take several together, over a counter that wraps.
#[test]
fn modes_are_chained_as_defined() {
    for size in [16, 32] {
        let key = bytes(size, 1);
        let mut ivec: [u8; AES_BLOCK_SIZE] = bytes(16, 2)[..].try_into().expect("a block");
        ivec[12..].copy_from_slice(&(u32::MAX - 5).to_be_bytes());
        for hw in forms() {
            let key = AesKey::with(hw, &key).expect("a key of AES");
            for count in 0..20 {
                let text = bytes(16 * count, 3);
                let blocks = text.as_chunks::<AES_BLOCK_SIZE>().0;
                let (mut chained, mut counted) = (blocks.to_vec(), blocks.to_vec());
                let mut last = ivec;
                for (i, block) in chained.iter_mut().enumerate() {
                    super::xor16(block, &last);
                    key.encrypt(block);
                    last = *block;
                    let mut mask = ivec;
                    mask[12..]
                        .copy_from_slice(&(u32::MAX - 5).wrapping_add(i as u32).to_be_bytes());
                    key.encrypt(&mut mask);
                    super::xor16(&mut counted[i], &mask);
                }
                let mut made = blocks.to_vec();
                let next = key.cbc_encrypt(&ivec, &mut made);
                assert_eq!(next, *chained.last().unwrap_or(&ivec));
                assert_eq!(made, chained, "{count} blocks, by the CPU: {hw:?}");
                assert_eq!(key.cbc_decrypt(&ivec, &mut made), next);
                assert_eq!(made, blocks, "{count} blocks, by the CPU: {hw:?}");
                key.ctr32_encrypt_blocks(&ivec, &mut made);
                assert_eq!(made, counted, "{count} blocks, by the CPU: {hw:?}");
            }
        }
    }
}

#[test]
fn gcm_vectors() {
    for (path, file, count) in [
        (
            "aes_128_gcm_tests.txt",
            include_str!("testdata/aes_128_gcm_tests.txt"),
            74,
        ),
        (
            "aes_256_gcm_tests.txt",
            include_str!("testdata/aes_256_gcm_tests.txt"),
            66,
        ),
    ] {
        let cases = FileTest::run(path, file, |t| {
            let [key, nonce, plaintext, ad, ciphertext, tag] =
                ["KEY", "NONCE", "IN", "AD", "CT", "TAG"].map(|name| t.get_bytes(name));
            for by in Impl::all() {
                let key = AesGcm::with(by, &key).expect("a key of AES");
                let mut text = plaintext.clone();
                let found = key.seal(&nonce, &ad, &mut text);
                assert_eq!((&text, &found[..]), (&ciphertext, &tag[..]), "{by:?}");
                assert!(key.open(&nonce, &ad, &mut text, &found), "{by:?}");
                assert_eq!(text, plaintext, "{by:?}");
            }
        });
        assert_eq!(cases, count, "{path}: all cases");
    }
}

#[test]
fn implementations_agree() {
    let (nonce, all) = ([7; 12], bytes(2100, 4));
    for size in [16, 32] {
        let keys: Vec<_> = Impl::all()
            .into_iter()
            .map(|by| AesGcm::with(by, &bytes(size, 5)).expect("a key of AES"))
            .collect();
        for length in (0..=600).chain([1023, 1024, 2047, 2100]) {
            let ad = &all[..length % 53];
            let mut expected = None;
            for key in &keys {
                let mut text = all[..length].to_vec();
                let tag = key.seal(&nonce, ad, &mut text);
                let made = (text.clone(), tag);
                assert_eq!(
                    expected.get_or_insert_with(|| made.clone()),
                    &made,
                    "{length} bytes"
                );
                // The same in pieces, of which the last alone may end within a block.
                let mut state = key.start(&key.first_counter(&nonce));
                ad.chunks(16).for_each(|piece| key.aad(&mut state, piece));
                let mut pieces = all[..length].to_vec();
                for piece in pieces.chunks_mut(16 * (1 + length % 19)) {
                    key.encrypt(&mut state, piece);
                }
                assert_eq!((&pieces, key.tag(&state)), (&text, tag), "{length} bytes");
                let mut state = key.start(&key.first_counter(&nonce));
                key.aad(&mut state, ad);
                for piece in pieces.chunks_mut(16 * (1 + length % 7)) {
                    key.decrypt(&mut state, piece);
                }
                assert_eq!((&pieces[..], key.tag(&state)), (&all[..length], tag));
                let mut opened = text.clone();
                assert!(key.open(&nonce, ad, &mut opened, &tag), "{length} bytes");
                assert_eq!(opened, all[..length], "{length} bytes");
                let mut other = tag;
                other[length % 16] ^= 1 << (length % 8);
                assert!(!key.open(&nonce, ad, &mut text, &other), "{length} bytes");
                assert!(text.iter().all(|byte| *byte == 0), "{length} bytes");
            }
        }
    }
}

/// Counters of every width, across the places where they and their last 32 bits wrap, against one block after another; and that a text goes on
/// from what it gave.
#[test]
fn counters_wrap_at_their_width() {
    let key = bytes(16, 6);
    let text = bytes(16 * 23, 7);
    let blocks = text.as_chunks::<AES_BLOCK_SIZE>().0;
    for hw in forms() {
        let key = AesKey::with(hw, &key).expect("a key of AES");
        for bits in 1..=128 {
            let mask = u128::MAX >> (128 - bits);
            let nonce = u128::from_be_bytes([0x5a; 16]) & !mask;
            for before in [0, 3, 9] {
                for first in [mask - before.min(mask), u128::from(u32::MAX - 5) & mask] {
                    let mut expected = blocks.to_vec();
                    let mut counter = first;
                    for block in &mut expected {
                        let mut stream = (nonce | counter).to_be_bytes();
                        key.encrypt(&mut stream);
                        super::xor16(block, &stream);
                        counter = counter.wrapping_add(1) & mask;
                    }
                    let mut made = blocks.to_vec();
                    let (one, two) = made.split_at_mut(7);
                    let ivec = (nonce | first).to_be_bytes();
                    let next = key.ctr_encrypt_blocks(&ivec, bits, one);
                    let next = key.ctr_encrypt_blocks(&next, bits, two);
                    assert_eq!(made, expected, "{bits} bits from {first:x}, {hw:?}");
                    assert_eq!(next, (nonce | counter).to_be_bytes());
                }
            }
        }
    }
}
