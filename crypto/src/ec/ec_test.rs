//! crypto/fipsmodule/ec/ec_test.cc's scalar base mult tests and crypto/ecdh/ecdh_test.cc's vectors at 7968531b, of the curves that are
//! ported, and that `mul_public` gives what the constant-time functions give.

use super::*;
use crate::file_test::FileTest;

fn point<C: Curve<N>, const N: usize>(t: &FileTest, x: &str, y: &str) -> EcPublicKey<C, N> {
    let bytes = [&[4], &t.get_bytes(x)[..], &t.get_bytes(y)].concat();
    let key = EcPublicKey::from_bytes(&bytes).expect("a point of the curve");
    assert_eq!(key.to_bytes(false), bytes);
    assert_eq!(EcPublicKey::from_bytes(&key.to_bytes(true)), Some(key));
    key
}

/// A block of the curve that it names.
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
fn scalar_base_mult() {
    fn case<C: Curve<N>, const N: usize>(t: &FileTest) {
        let scalar = t.get_bytes("N");
        let words = scalar_from_bytes::<C, N>(&scalar);
        let Some(key) = EcPrivateKey::<C, N>::from_bytes(&scalar) else {
            let point = [t.get_bytes("X"), t.get_bytes("Y")].concat();
            assert!(point.iter().all(|byte| *byte == 0));
            assert!(words.is_none_or(|words| {
                Jacobian::mul_base::<C>(&words).is_at_infinity()
                    && C::G.jacobian::<C>().mul::<C>(&words).is_at_infinity()
            }));
            return;
        };
        let expected = point::<C, N>(t, "X", "Y");
        assert_eq!(key.public_key(), expected);
        let words = words.expect("the scalar of a key");
        let by_windows = C::G.jacobian::<C>().mul::<C>(&words).affine::<C>();
        assert_eq!(by_windows, expected.point);
        // Of the two scalars either one, or one of each.
        let zero = [0; N];
        for (g, p) in [(&words, &zero), (&zero, &words)] {
            let public = Jacobian::mul_public::<C>(g, &C::G, p).affine::<C>();
            assert_eq!(public, expected.point);
        }
        let twice = Jacobian::mul_public::<C>(&words, &C::G, &words);
        let sum = by_windows.jacobian::<C>().dbl::<C>();
        assert_eq!(twice.affine::<C>(), sum.affine::<C>());
    }
    let cases = FileTest::run(
        "crypto/fipsmodule/ec/ec_scalar_base_mult_tests.txt",
        include_str!("testdata/ec_scalar_base_mult_tests.txt"),
        |t| by_curve!(t, case),
    );
    assert_eq!(cases, 387, "all cases");
}

#[test]
fn ecdh() {
    fn case<C: Curve<N>, const N: usize>(t: &FileTest) {
        let key = EcPrivateKey::<C, N>::from_bytes(&t.get_bytes("Private")).expect("a scalar");
        assert_eq!(key.public_key(), point(t, "X", "Y"));
        assert_eq!(key.ecdh(&point(t, "PeerX", "PeerY")), t.get_bytes("Z"));
    }
    let cases = FileTest::run(
        "crypto/ecdh/ecdh_tests.txt",
        include_str!("testdata/ecdh_tests.txt"),
        |t| by_curve!(t, case),
    );
    assert_eq!(cases, 75, "all cases");
}

/// Points off the curve, coordinates past the field's prime, and other lengths and forms.
#[test]
fn malformed_points_are_refused() {
    fn case<C: Curve<N>, const N: usize>() {
        let len = field_len::<C, N>();
        let good = EcPublicKey::<C, N>::new(C::G).to_bytes(false);
        let refused = |bytes: &[u8]| EcPublicKey::<C, N>::from_bytes(bytes).is_none();
        assert!(refused(&[]) && refused(&[0]) && refused(&good[..2 * len]));
        assert!(refused(&[&good[..], &[0]].concat()));
        for form in [0, 1, 5, 6, 7] {
            assert!(refused(&[&[form], &good[1..]].concat()), "form {form}");
        }
        let mut off = good.clone();
        off[2 * len] ^= 1;
        assert!(refused(&off));
        let prime = to_be_bytes(C::FIELD.modulus(), len);
        for form in [2, 3] {
            assert!(refused(&[&[form], &prime[..]].concat()), "x is the prime");
        }
        let roots = (0..64).filter(|x| {
            let mut bytes = vec![0; 1 + len];
            (bytes[0], bytes[len]) = (2, *x);
            !refused(&bytes)
        });
        let roots = roots.count();
        assert!((10..54).contains(&roots), "{roots} of 64 have a root");
    }
    case::<P256, 4>();
    case::<P384, 6>();
    case::<P521, 9>();
}
