//! BoringSSL crypto/fipsmodule/bn/bn_test.cc at b780f192, for the operations ported here: the Product, Square,
//! Quotient, LShift, LShift1, RShift, ModMul, ModSquare and ModExp file tests, over the test/ files checked in
//! beside this module. The files' signed operands are run as their magnitudes, which is what BN_div, BN_mul and
//! the shifts compute on before they apply signs; a modular test reduces a negative operand to its residue first,
//! as the original does with BN_nnmod, and runs only where M is odd, the Montgomery half of the original.

use std::cmp::Ordering;

use super::div::{bn_div, bn_mod};
use super::exponentiation::bn_mod_exp_mont;
use super::montgomery::BnMontCtx;
use super::mul::{bn_mul_consttime, bn_sqr_consttime};
use super::shift::{bn_lshift, bn_rshift};
use super::{Bignum, ucmp};
use crate::test::file_test::FileTest;

/// BIGNUMFileTest::GetBIGNUM: BN_hex2bn's sign and magnitude.
fn get_bignum(t: &FileTest, key: &str) -> (bool, Bignum) {
    let value = t.get(key);
    let (neg, hex) = match value.strip_prefix('-') {
        Some(hex) => (true, hex),
        None => (false, value),
    };
    let padded = if hex.len() % 2 == 1 {
        format!("0{hex}")
    } else {
        hex.to_owned()
    };
    let bytes: Vec<u8> = (0..padded.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&padded[i..i + 2], 16).expect("hex"))
        .collect();
    let bn = Bignum::bin2bn(&bytes);
    (neg && !bn.is_zero(), bn)
}

/// BIGNUMFileTest::GetInt: a non-negative hex value that fits a word.
fn get_int(t: &FileTest, key: &str) -> usize {
    let (neg, bn) = get_bignum(t, key);
    assert!(
        !neg && bn.minimal_width() <= 1,
        "{key} is a small non-negative number"
    );
    usize::try_from(bn.words().first().copied().unwrap_or(0)).expect("a shift count")
}

fn magnitude(t: &FileTest, key: &str) -> Bignum {
    get_bignum(t, key).1
}

/// EXPECT_BIGNUMS_EQUAL over values, whatever their widths.
fn assert_bn_eq(what: &str, want: &Bignum, got: &Bignum) {
    assert_eq!(
        ucmp(want, got),
        Ordering::Equal,
        "{what}: {want:?} != {got:?}"
    );
}

/// BN_nnmod: the residue of a signed value mod `m`.
fn nnmod(neg: bool, a: &Bignum, m: &Bignum) -> Bignum {
    let r = bn_mod(a, m).expect("a non-zero modulus");
    if !neg || r.is_zero() {
        return r;
    }
    let mut d = vec![0; m.d.len()];
    let mut r = r;
    assert!(r.resize_words(m.d.len()));
    super::generic::bn_sub_words(&mut d, &m.d, &r.d);
    let mut out = Bignum { d };
    out.set_minimal_width();
    out
}

/// FileTestGTest with BIGNUMFileTest's dispatch on the case's result key: for each key, its cases and how many
/// of them ran (a modular test runs where M is odd).
/// A result key and the test its cases run, which answers whether the case ran.
type KeyedTest = (&'static str, fn(&FileTest) -> bool);

fn run(file_path: &str, file: &str, tests: &[KeyedTest]) -> Vec<(usize, usize)> {
    let mut counts = vec![(0, 0); tests.len()];
    FileTest::run(file_path, file, |t| {
        let (i, (_, test)) = tests
            .iter()
            .enumerate()
            .find(|(_, (key, _))| t.has_attribute(key))
            .unwrap_or_else(|| panic!("{file_path}: a case of no known test"));
        let ran = test(t);
        counts[i].0 += 1;
        counts[i].1 += usize::from(ran);
    });
    counts
}

fn test_product(t: &FileTest) -> bool {
    let (a, b, product) = (
        magnitude(t, "A"),
        magnitude(t, "B"),
        magnitude(t, "Product"),
    );
    assert_bn_eq("A * B", &product, &bn_mul_consttime(&a, &b));
    for (x, y, name) in [(&a, &b, "A"), (&b, &a, "B")] {
        if !x.is_zero() {
            let (q, r) = bn_div(&product, x).expect("a non-zero divisor");
            assert_bn_eq(&format!("Product / {name}"), y, &q);
            assert!(r.is_zero(), "Product % {name}");
        }
    }
    true
}

fn test_square(t: &FileTest) -> bool {
    let (a, square) = (magnitude(t, "A"), magnitude(t, "Square"));
    assert_bn_eq("A^2", &square, &bn_sqr_consttime(&a));
    assert_bn_eq("A * A", &square, &bn_mul_consttime(&a, &a.clone()));
    if !a.is_zero() {
        let (q, r) = bn_div(&square, &a).expect("a non-zero divisor");
        assert_bn_eq("Square / A", &a, &q);
        assert!(r.is_zero(), "Square % A");
    }
    true
}

fn test_quotient(t: &FileTest) -> bool {
    let (a, b) = (magnitude(t, "A"), magnitude(t, "B"));
    let (quotient, remainder) = (magnitude(t, "Quotient"), magnitude(t, "Remainder"));
    let (q, r) = bn_div(&a, &b).expect("a non-zero divisor");
    assert_bn_eq("A / B", &quotient, &q);
    assert_bn_eq("A % B", &remainder, &r);
    assert_bn_eq("A mod B", &remainder, &bn_mod(&a, &b).expect("non-zero"));
    true
}

fn test_lshift1(t: &FileTest) -> bool {
    let (a, lshift1) = (magnitude(t, "A"), magnitude(t, "LShift1"));
    assert_bn_eq("A << 1", &lshift1, &bn_lshift(&a, 1));
    assert_bn_eq("LShift1 >> 1", &a, &bn_rshift(&lshift1, 1));
    // With the low bit set, the shift still rounds it away.
    let mut odd = lshift1.clone();
    odd.set_bit(0);
    assert_bn_eq("(LShift1 | 1) >> 1", &a, &bn_rshift(&odd, 1));
    let two = Bignum::from_word(2);
    assert_bn_eq(
        "(LShift1 | 1) / 2",
        &a,
        &bn_div(&odd, &two).expect("non-zero").0,
    );
    true
}

fn test_lshift(t: &FileTest) -> bool {
    let (a, lshift) = (magnitude(t, "A"), magnitude(t, "LShift"));
    let n = get_int(t, "N");
    assert_bn_eq("A << N", &lshift, &bn_lshift(&a, n));
    assert_bn_eq("A << N >> N", &a, &bn_rshift(&lshift, n));
    true
}

fn test_rshift(t: &FileTest) -> bool {
    let (a, rshift) = (magnitude(t, "A"), magnitude(t, "RShift"));
    let n = get_int(t, "N");
    assert_bn_eq("A >> N", &rshift, &bn_rshift(&a, n));
    true
}

fn test_mod_mul(t: &FileTest) -> bool {
    let ((a_neg, a), (b_neg, b), m) = (get_bignum(t, "A"), get_bignum(t, "B"), magnitude(t, "M"));
    let mod_mul = magnitude(t, "ModMul");
    if !m.is_odd() {
        return false;
    }
    let mont = BnMontCtx::new_for_modulus(&m).expect("an odd modulus");
    let (a, b) = (nnmod(a_neg, &a, &m), nnmod(b_neg, &b, &m));
    let (a_tmp, b_tmp) = (mont.to_montgomery(&a), mont.to_montgomery(&b));
    let ret = mont.from_montgomery(&mont.mod_mul_montgomery(&a_tmp, &b_tmp));
    assert_bn_eq("A * B (mod M) (Montgomery)", &mod_mul, &ret);
    true
}

fn test_mod_square(t: &FileTest) -> bool {
    let ((a_neg, a), m) = (get_bignum(t, "A"), magnitude(t, "M"));
    let mod_square = magnitude(t, "ModSquare");
    if !m.is_odd() {
        return false;
    }
    let mont = BnMontCtx::new_for_modulus(&m).expect("an odd modulus");
    let a_tmp = mont.to_montgomery(&nnmod(a_neg, &a, &m));
    let ret = mont.from_montgomery(&mont.mod_mul_montgomery(&a_tmp, &a_tmp));
    assert_bn_eq("A * A (mod M) (Montgomery)", &mod_square, &ret);
    let a_copy = a_tmp.clone();
    let ret = mont.from_montgomery(&mont.mod_mul_montgomery(&a_tmp, &a_copy));
    assert_bn_eq("A * A_copy (mod M) (Montgomery)", &mod_square, &ret);
    true
}

fn test_mod_exp(t: &FileTest) -> bool {
    let ((a_neg, a), e, m) = (get_bignum(t, "A"), magnitude(t, "E"), magnitude(t, "M"));
    let mod_exp = magnitude(t, "ModExp");
    if !m.is_odd() {
        return false;
    }
    let mont = BnMontCtx::new_for_modulus(&m).expect("an odd modulus");
    let a = nnmod(a_neg, &a, &m);
    let ret = bn_mod_exp_mont(&a, &e, &mont).expect("a reduced base");
    assert_bn_eq("A ^ E (mod M) (Montgomery)", &mod_exp, &ret);
    true
}

#[test]
fn product_test_vectors() {
    let counts = run(
        "crypto/fipsmodule/bn/test/product_tests.txt",
        include_str!("test/product_tests.txt"),
        &[("Square", test_square), ("Product", test_product)],
    );
    assert_eq!(counts, [(107, 107), (170, 170)]);
}

#[test]
fn quotient_test_vectors() {
    let counts = run(
        "crypto/fipsmodule/bn/test/quotient_tests.txt",
        include_str!("test/quotient_tests.txt"),
        &[("Quotient", test_quotient)],
    );
    assert_eq!(counts, [(367, 367)]);
}

#[test]
fn shift_test_vectors() {
    let counts = run(
        "crypto/fipsmodule/bn/test/shift_tests.txt",
        include_str!("test/shift_tests.txt"),
        &[
            ("LShift1", test_lshift1),
            ("LShift", test_lshift),
            ("RShift", test_rshift),
        ],
    );
    assert_eq!(counts, [(401, 401), (200, 200), (100, 100)]);
}

#[test]
fn mod_mul_test_vectors() {
    let counts = run(
        "crypto/fipsmodule/bn/test/mod_mul_tests.txt",
        include_str!("test/mod_mul_tests.txt"),
        &[("ModMul", test_mod_mul), ("ModSquare", test_mod_square)],
    );
    assert_eq!(counts, [(434, 234), (3, 3)]);
}

#[test]
fn mod_exp_test_vectors() {
    let counts = run(
        "crypto/fipsmodule/bn/test/mod_exp_tests.txt",
        include_str!("test/mod_exp_tests.txt"),
        &[("ModExp", test_mod_exp)],
    );
    assert_eq!(counts, [(140, 125)]);
}
