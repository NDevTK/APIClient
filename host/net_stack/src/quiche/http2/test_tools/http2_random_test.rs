//! quiche/http2/test_tools/http2_random_test.cc at ac027f30, case for case, and the RFC 8439 §2.3.2 block
//! vector for the keystream the generator draws from. STLShuffle shuffles with a Fisher-Yates driven by
//! `uniform`, where the C++ hands the generator to std::shuffle.

use std::collections::BTreeSet;

use crypto::chacha::crypto_chacha_20;

use super::http2_random::Http2Random;

#[test]
fn chacha_20_block_function_test_vector() {
    let key: [u8; 32] = std::array::from_fn(|i| i as u8);
    let nonce = [0, 0, 0, 0x09, 0, 0, 0, 0x4a, 0, 0, 0, 0];
    let mut block = [0u8; 64];
    crypto_chacha_20(&mut block, &key, &nonce, 1);
    #[rustfmt::skip]
    let expected: [u8; 64] = [
        0x10, 0xf1, 0xe7, 0xe4, 0xd1, 0x3b, 0x59, 0x15, 0x50, 0x0f, 0xdd, 0x1f, 0xa3, 0x20, 0x71, 0xc4,
        0xc7, 0xd1, 0xf4, 0xc7, 0x33, 0xc0, 0x68, 0x03, 0x04, 0x22, 0xaa, 0x9a, 0xc3, 0xd4, 0x6c, 0x4e,
        0xd2, 0x82, 0x64, 0x46, 0x07, 0x9f, 0xaa, 0x09, 0x14, 0xc2, 0xd7, 0x05, 0xd9, 0x8b, 0x02, 0xa2,
        0xb5, 0x12, 0x9c, 0xd1, 0xde, 0x16, 0x4e, 0xb9, 0xcb, 0xd0, 0x83, 0xe8, 0xa2, 0x50, 0x3c, 0x4e,
    ];
    assert_eq!(block, expected);
}

#[test]
fn produces_different_numbers() {
    let mut random = Http2Random::new();
    let value1 = random.rand64();
    let value2 = random.rand64();
    let value3 = random.rand64();

    assert_ne!(value1, value2);
    assert_ne!(value2, value3);
    assert_ne!(value3, value1);
}

#[test]
fn starts_with_different_keys() {
    let mut random1 = Http2Random::new();
    let mut random2 = Http2Random::new();

    assert_ne!(random1.key(), random2.key());
    assert_ne!(random1.rand64(), random2.rand64());
    assert_ne!(random1.rand64(), random2.rand64());
    assert_ne!(random1.rand64(), random2.rand64());
}

#[test]
fn reproducible_random() {
    let mut random = Http2Random::new();
    let value1 = random.rand64();
    let value2 = random.rand64();

    let mut clone_random = Http2Random::with_key(&random.key());
    assert_eq!(clone_random.key(), random.key());
    assert_eq!(value1, clone_random.rand64());
    assert_eq!(value2, clone_random.rand64());
}

#[test]
fn stl_shuffle() {
    let mut random = Http2Random::new();
    let original = b"abcdefghijklmonpqrsuvwxyz".to_vec();
    let mut shuffled = original.clone();
    for i in (1..shuffled.len()).rev() {
        let j = random.uniform(i as u32 + 1) as usize;
        shuffled.swap(i, j);
    }
    assert_ne!(original, shuffled);
}

#[test]
fn rand_float() {
    let mut random = Http2Random::new();
    for _ in 0..10000 {
        let value = random.rand_float();
        assert!(value >= 0.0);
        assert!(value <= 1.0);
    }
}

#[test]
fn rand_string_with_alphabet() {
    let mut random = Http2Random::new();
    let str = random.rand_string_with_alphabet(1000, b"xyz");
    assert_eq!(1000, str.len());

    let characters: BTreeSet<u8> = str.into_iter().collect();
    assert_eq!(characters.into_iter().collect::<Vec<_>>(), b"xyz");
}

#[test]
fn skewed_low() {
    let mut random = Http2Random::new();
    const MAX: u64 = 1234;
    for _ in 0..10000 {
        let value = random.random_size_skewed_low(MAX);
        assert!(value <= MAX);
    }
}

// Checks that random_size_skewed_low() generates the full range, which some unit tests need to end.
#[test]
fn skewed_low_full_range() {
    let mut random = Http2Random::new();
    let mut values = BTreeSet::new();
    for _ in 0..1000 {
        values.insert(random.random_size_skewed_low(3));
    }
    assert_eq!(values.into_iter().collect::<Vec<_>>(), [0, 1, 2, 3]);
}
