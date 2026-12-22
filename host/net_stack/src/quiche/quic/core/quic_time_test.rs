//! quiche/quic/core/quic_time_test.cc at ac027f30, case for case.

use super::quic_clock::QuicClock;
use super::quic_time::{Delta, QuicTime};
use crate::quiche::quic::test_tools::mock_clock::MockClock;

#[test]
fn delta_zero() {
    assert!(Delta::zero().is_zero());
    assert!(!Delta::zero().is_infinite());
    assert!(!Delta::from_milliseconds(1).is_zero());
}

#[test]
fn delta_infinite() {
    assert!(Delta::infinite().is_infinite());
    assert!(!Delta::zero().is_infinite());
    assert!(!Delta::from_milliseconds(1).is_infinite());
}

#[test]
fn delta_from_to() {
    assert_eq!(Delta::from_milliseconds(1), Delta::from_microseconds(1000));
    assert_eq!(Delta::from_seconds(1), Delta::from_milliseconds(1000));
    assert_eq!(Delta::from_seconds(1), Delta::from_microseconds(1_000_000));
    assert_eq!(1, Delta::from_microseconds(1000).to_milliseconds());
    assert_eq!(2, Delta::from_milliseconds(2000).to_seconds());
    assert_eq!(1000, Delta::from_milliseconds(1).to_microseconds());
    assert_eq!(1, Delta::from_microseconds(1000).to_milliseconds());
    assert_eq!(
        Delta::from_milliseconds(2000).to_microseconds(),
        Delta::from_seconds(2).to_microseconds()
    );
}

#[test]
fn delta_try_from_milliseconds() {
    assert_eq!(Delta::try_from_milliseconds(0), Some(Delta::zero()));
    assert_eq!(
        Delta::try_from_milliseconds(2000),
        Some(Delta::from_microseconds(2000 * 1000))
    );
    const MAX_NUM_MILLISECONDS: i64 = i64::MAX / 1000;
    let max = Delta::try_from_milliseconds(MAX_NUM_MILLISECONDS).expect("in range");
    assert_eq!(max.to_microseconds(), MAX_NUM_MILLISECONDS * 1000);
    // Never infinite.
    assert!(!max.is_infinite());
    // The microseconds would overflow.
    assert_eq!(Delta::try_from_milliseconds(MAX_NUM_MILLISECONDS + 1), None);
    const MIN_NUM_MILLISECONDS: i64 = i64::MIN / 1000;
    let min = Delta::try_from_milliseconds(MIN_NUM_MILLISECONDS).expect("in range");
    assert_eq!(min.to_microseconds(), MIN_NUM_MILLISECONDS * 1000);
    assert!(!min.is_infinite());
    assert_eq!(Delta::try_from_milliseconds(MIN_NUM_MILLISECONDS - 1), None);
}

#[test]
fn delta_add() {
    assert_eq!(
        Delta::from_microseconds(2000),
        Delta::zero() + Delta::from_milliseconds(2)
    );
}

#[test]
fn delta_subtract() {
    assert_eq!(
        Delta::from_microseconds(1000),
        Delta::from_milliseconds(2) - Delta::from_milliseconds(1)
    );
}

#[test]
fn delta_multiply() {
    let i = 2;
    assert_eq!(
        Delta::from_microseconds(4000),
        Delta::from_milliseconds(2) * i
    );
    assert_eq!(
        Delta::from_microseconds(4000),
        i * Delta::from_milliseconds(2)
    );
    let d = 2.0;
    assert_eq!(
        Delta::from_microseconds(4000),
        Delta::from_milliseconds(2) * d
    );
    assert_eq!(
        Delta::from_microseconds(4000),
        d * Delta::from_milliseconds(2)
    );

    // Rounding is right within a single bit of precision.
    assert_eq!(
        Delta::from_microseconds(5),
        Delta::from_microseconds(9) * 0.5
    );
    assert_eq!(
        Delta::from_microseconds(2),
        Delta::from_microseconds(12) * 0.2
    );
}

#[test]
fn delta_max() {
    assert_eq!(
        Delta::from_microseconds(2000),
        std::cmp::max(
            Delta::from_microseconds(1000),
            Delta::from_microseconds(2000)
        )
    );
}

#[test]
fn delta_not_equal() {
    let (zero, zero_again, one) = (
        Delta::from_seconds(0),
        Delta::from_seconds(0),
        Delta::from_seconds(1),
    );
    assert!(zero != one);
    assert!(zero == zero_again);
}

#[test]
fn delta_debugging_value() {
    let one_us = Delta::from_microseconds(1);
    let one_ms = Delta::from_milliseconds(1);
    let one_s = Delta::from_seconds(1);

    assert_eq!("1s", one_s.to_debugging_value());
    assert_eq!("3s", (3 * one_s).to_debugging_value());

    assert_eq!("1ms", one_ms.to_debugging_value());
    assert_eq!("3ms", (3 * one_ms).to_debugging_value());

    assert_eq!("1us", one_us.to_debugging_value());
    assert_eq!("3us", (3 * one_us).to_debugging_value());

    assert_eq!("3001us", (3 * one_ms + one_us).to_debugging_value());
    assert_eq!("3001ms", (3 * one_s + one_ms).to_debugging_value());
    assert_eq!("3000001us", (3 * one_s + one_us).to_debugging_value());
}

#[test]
fn time_initialized() {
    assert!(!QuicTime::zero().is_initialized());
    assert!((QuicTime::zero() + Delta::from_microseconds(1)).is_initialized());
}

#[test]
fn time_copy_construct() {
    let time_1 = QuicTime::zero() + Delta::from_milliseconds(1234);
    assert_ne!(time_1, QuicTime::zero());
    let copy = time_1;
    assert_eq!(time_1, copy);
}

#[test]
fn time_copy_assignment() {
    let time_1 = QuicTime::zero() + Delta::from_milliseconds(1234);
    let mut time_2 = QuicTime::zero();
    assert_ne!(time_1, time_2);
    time_2 = time_1;
    assert_eq!(time_1, time_2);
}

#[test]
fn time_add() {
    let time_1 = QuicTime::zero() + Delta::from_milliseconds(1);
    let time_2 = QuicTime::zero() + Delta::from_milliseconds(2);

    let diff = time_2 - time_1;

    assert_eq!(Delta::from_milliseconds(1), diff);
    assert_eq!(1000, diff.to_microseconds());
    assert_eq!(1, diff.to_milliseconds());
}

#[test]
fn time_subtract() {
    let time_1 = QuicTime::zero() + Delta::from_milliseconds(1);
    let time_2 = QuicTime::zero() + Delta::from_milliseconds(2);

    assert_eq!(Delta::from_milliseconds(1), time_2 - time_1);
}

#[test]
fn time_subtract_delta() {
    let time = QuicTime::zero() + Delta::from_milliseconds(2);
    assert_eq!(
        QuicTime::zero() + Delta::from_milliseconds(1),
        time - Delta::from_milliseconds(1)
    );
}

#[test]
fn time_max() {
    let time_1 = QuicTime::zero() + Delta::from_milliseconds(1);
    let time_2 = QuicTime::zero() + Delta::from_milliseconds(2);

    assert_eq!(time_2, std::cmp::max(time_1, time_2));
}

#[test]
fn time_mock_clock() {
    let clock = MockClock::default();
    clock.advance_time(Delta::from_milliseconds(1));

    let mut now = clock.approximate_now();
    let mut time = QuicTime::zero() + Delta::from_microseconds(1000);

    assert_eq!(now, time);

    clock.advance_time(Delta::from_milliseconds(1));
    now = clock.approximate_now();

    assert_ne!(now, time);

    time = time + Delta::from_milliseconds(1);
    assert_eq!(now, time);
}

#[test]
fn time_le() {
    let zero = QuicTime::zero();
    let one = zero + Delta::from_seconds(1);
    let (zero_again, one_again) = (zero, one);
    assert!(zero <= zero_again);
    assert!(zero <= one);
    assert!(one <= one_again);
    assert!(one > zero);
}
