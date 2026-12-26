//! BoringSSL's crypto/fipsmodule/ecdsa/ecdsa_test.cc at 7968531b: its verification and signing vectors, of the curves that are ported.

use super::*;
use crate::ec::{P256, P384, P521};
use crate::file_test::FileTest;

fn public_key<C: Curve<N>, const N: usize>(t: &FileTest) -> EcPublicKey<C, N> {
    let bytes = [&[4], &t.get_bytes("X")[..], &t.get_bytes("Y")].concat();
    EcPublicKey::from_bytes(&bytes).expect("a point of the curve")
}

macro_rules! by_curve {
    ($t:expr, $case:ident) => {
        match &*$t.get("Curve") {
            "P-256" => $case::<P256, 4>($t),
            "P-384" => $case::<P384, 6>($t),
            "P-521" => $case::<P521, 9>($t),
            curve => panic!("the file has no {curve}"),
        }
    };
}

#[test]
fn verify_vectors() {
    fn case<C: Curve<N>, const N: usize>(t: &FileTest) {
        let is_valid = !t.has_attribute("Invalid");
        let [digest, r, s] = ["Digest", "R", "S"].map(|name| t.get_bytes(name));
        assert_eq!(
            ecdsa_verify(&public_key::<C, N>(t), &digest, &r, &s),
            is_valid
        );
    }
    let cases = FileTest::run(
        "crypto/fipsmodule/ecdsa/ecdsa_verify_tests.txt",
        include_str!("testdata/ecdsa_verify_tests.txt"),
        |t| by_curve!(t, case),
    );
    assert_eq!(cases, 258, "all cases");
}

#[test]
fn sign_vectors() {
    fn case<C: Curve<N>, const N: usize>(t: &FileTest) {
        let key = |name| EcPrivateKey::<C, N>::from_bytes(&t.get_bytes(name)).expect("a scalar");
        let private = key("Private");
        let digest = t.get_bytes("Digest");
        assert_eq!(private.public_key(), public_key(t));
        let [r, s] = ecdsa_sign_with_nonce(&private, &digest, &key("K"));
        assert_eq!([&r, &s], [&t.get_bytes("R"), &t.get_bytes("S")]);
        assert!(ecdsa_verify(&private.public_key(), &digest, &r, &s));
        let mut other = digest;
        other[0] ^= 1;
        assert!(!ecdsa_verify(&private.public_key(), &other, &r, &s));
    }
    let cases = FileTest::run(
        "crypto/fipsmodule/ecdsa/ecdsa_sign_tests.txt",
        include_str!("testdata/ecdsa_sign_tests.txt"),
        |t| by_curve!(t, case),
    );
    assert_eq!(cases, 189, "all cases");
}
