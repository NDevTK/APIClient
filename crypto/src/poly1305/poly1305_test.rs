//! BoringSSL's crypto/poly1305/poly1305_test.cc at 7968531b, by every implementation that this CPU can run. Its splits of a message at places
//! other than a block's end are not ported, as `Poly1305` takes none.

use super::{BLOCK_SIZE, Poly1305};
use crate::file_test::FileTest;

/// Without the CPU's vectors and with what of them it has.
const FORMS: [fn(&[u8; 32]) -> Poly1305; 2] = [Poly1305::portable, Poly1305::new];

/// The tag of the message, whose blocks come in two parts, the first of so many.
fn tag(form: fn(&[u8; 32]) -> Poly1305, key: &[u8; 32], message: &[u8], first: usize) -> [u8; 16] {
    let mut poly = form(key);
    let (blocks, rest) = message.as_chunks::<BLOCK_SIZE>();
    let (first, second) = blocks.split_at(first.min(blocks.len()));
    poly.blocks(first);
    poly.blocks(second);
    poly.finish(rest)
}

/// TestSIMD and TestLengths.
#[test]
fn test_vectors() {
    let cases = FileTest::run(
        "crypto/poly1305/poly1305_tests.txt",
        include_str!("testdata/poly1305_tests.txt"),
        |t| {
            let [key, input, mac] = ["Key", "Input", "MAC"].map(|name| t.get_bytes(name));
            let key = key[..].try_into().expect("a key of 32 bytes");
            for (i, form) in FORMS.into_iter().enumerate() {
                for first in 0..=input.len() / BLOCK_SIZE {
                    assert_eq!(
                        tag(form, key, &input, first),
                        mac[..],
                        "form {i}, the first {first} blocks apart"
                    );
                }
            }
        },
    );
    assert_eq!(cases, 33, "all cases");
}

/// Of keys and messages whose limbs are all full, and of others, at every length.
#[test]
fn implementations_agree() {
    let mixed = |seed: u32| move |i: usize| (seed.wrapping_mul(i as u32 + 77) >> 13) as u8;
    for (key, message) in [
        (std::array::from_fn(|_| 0xff), vec![0xff; 1500]),
        (
            std::array::from_fn(mixed(0x9e37_79b1)),
            (0..1500).map(mixed(0x85eb_ca77)).collect(),
        ),
    ] {
        for length in 0..=message.len() {
            let [portable, made] =
                FORMS.map(|form| tag(form, &key, &message[..length], length % 7));
            assert_eq!(portable, made, "{length} bytes");
        }
    }
}
