//! quiche/common/quiche_random_test.cc at ac027f30, case for case.

use super::quiche_random::get_instance;

#[test]
fn rand_bytes() {
    let mut buf1 = [0xafu8; 16];
    let buf2 = [0xafu8; 16];
    assert_eq!(buf1, buf2);

    let rng = get_instance();
    rng.rand_bytes(&mut buf1);
    assert_ne!(buf1, buf2);
}

#[test]
fn rand_uint64() {
    let rng = get_instance();
    let value1 = rng.rand_uint64();
    let value2 = rng.rand_uint64();
    assert_ne!(value1, value2);
}

#[test]
fn insecure_rand_bytes() {
    let mut buf1 = [0xafu8; 16];
    let buf2 = [0xafu8; 16];
    assert_eq!(buf1, buf2);

    let rng = get_instance();
    rng.insecure_rand_bytes(&mut buf1);
    assert_ne!(buf1, buf2);
}

#[test]
fn insecure_rand_uint64() {
    let rng = get_instance();
    let value1 = rng.insecure_rand_uint64();
    let value2 = rng.insecure_rand_uint64();
    assert_ne!(value1, value2);
}

// xoshiro256++'s first three outputs from the state {1, 2, 3, 4}, as a separate transcription of quiche's
// recurrence computes them: 41943041 = rotl(1 + 4, 23) + 1, then 58720359 and 3588806011781223.
#[test]
fn xoshiro256_plus_plus_reference_outputs() {
    use super::quiche_random::xoshiro256_plus_plus_from;
    let mut s = [1u64, 2, 3, 4];
    assert_eq!(41_943_041, xoshiro256_plus_plus_from(&mut s));
    assert_eq!(58_720_359, xoshiro256_plus_plus_from(&mut s));
    assert_eq!(3_588_806_011_781_223, xoshiro256_plus_plus_from(&mut s));
}
