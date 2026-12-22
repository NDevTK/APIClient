//! quiche/quic/core/quic_bandwidth_test.cc at ac027f30, case for case.

use super::quic_bandwidth::QuicBandwidth;
use super::quic_time::QuicTimeDelta;

#[test]
fn from_to() {
    assert_eq!(
        QuicBandwidth::from_k_bits_per_second(1),
        QuicBandwidth::from_bits_per_second(1000)
    );
    assert_eq!(
        QuicBandwidth::from_k_bytes_per_second(1),
        QuicBandwidth::from_bytes_per_second(1000)
    );
    assert_eq!(
        QuicBandwidth::from_bits_per_second(8000),
        QuicBandwidth::from_bytes_per_second(1000)
    );
    assert_eq!(
        QuicBandwidth::from_k_bits_per_second(8),
        QuicBandwidth::from_k_bytes_per_second(1)
    );

    assert_eq!(0, QuicBandwidth::zero().to_bits_per_second());
    assert_eq!(0, QuicBandwidth::zero().to_k_bits_per_second());
    assert_eq!(0, QuicBandwidth::zero().to_bytes_per_second());
    assert_eq!(0, QuicBandwidth::zero().to_k_bytes_per_second());

    assert_eq!(
        1,
        QuicBandwidth::from_bits_per_second(1000).to_k_bits_per_second()
    );
    assert_eq!(
        1000,
        QuicBandwidth::from_k_bits_per_second(1).to_bits_per_second()
    );
    assert_eq!(
        1,
        QuicBandwidth::from_bytes_per_second(1000).to_k_bytes_per_second()
    );
    assert_eq!(
        1000,
        QuicBandwidth::from_k_bytes_per_second(1).to_bytes_per_second()
    );
}

#[test]
fn add() {
    let bandwidht_1 = QuicBandwidth::from_k_bits_per_second(1);
    let bandwidht_2 = QuicBandwidth::from_k_bytes_per_second(1);

    assert_eq!(9000, (bandwidht_1 + bandwidht_2).to_bits_per_second());
    assert_eq!(9000, (bandwidht_2 + bandwidht_1).to_bits_per_second());
}

#[test]
fn subtract() {
    let bandwidht_1 = QuicBandwidth::from_k_bits_per_second(1);
    let bandwidht_2 = QuicBandwidth::from_k_bytes_per_second(1);

    assert_eq!(7000, (bandwidht_2 - bandwidht_1).to_bits_per_second());
}

#[test]
fn time_delta() {
    assert_eq!(
        QuicBandwidth::from_k_bytes_per_second(1000),
        QuicBandwidth::from_bytes_and_time_delta(1000, QuicTimeDelta::from_milliseconds(1))
    );
    assert_eq!(
        QuicBandwidth::from_k_bytes_per_second(10),
        QuicBandwidth::from_bytes_and_time_delta(1000, QuicTimeDelta::from_milliseconds(100))
    );
    assert_eq!(
        QuicBandwidth::zero(),
        QuicBandwidth::from_bytes_and_time_delta(0, QuicTimeDelta::from_seconds(9))
    );
    assert_eq!(
        QuicBandwidth::from_bits_per_second(1),
        QuicBandwidth::from_bytes_and_time_delta(1, QuicTimeDelta::from_seconds(9))
    );
}

#[test]
fn scale() {
    assert_eq!(
        QuicBandwidth::from_k_bytes_per_second(500),
        QuicBandwidth::from_k_bytes_per_second(1000) * 0.5
    );
    assert_eq!(
        QuicBandwidth::from_k_bytes_per_second(750),
        0.75 * QuicBandwidth::from_k_bytes_per_second(1000)
    );
    assert_eq!(
        QuicBandwidth::from_k_bytes_per_second(1250),
        QuicBandwidth::from_k_bytes_per_second(1000) * 1.25
    );

    // Rounding within 1 bit per second.
    assert_eq!(
        QuicBandwidth::from_bits_per_second(5),
        QuicBandwidth::from_bits_per_second(9) * 0.5
    );
    assert_eq!(
        QuicBandwidth::from_bits_per_second(2),
        QuicBandwidth::from_bits_per_second(12) * 0.2
    );
}

#[test]
fn bytes_per_period() {
    let rate = QuicBandwidth::from_k_bytes_per_second(2000);
    assert_eq!(
        2000,
        rate.to_bytes_per_period(QuicTimeDelta::from_milliseconds(1))
    );
    assert_eq!(
        2,
        rate.to_k_bytes_per_period(QuicTimeDelta::from_milliseconds(1))
    );
    assert_eq!(
        200000,
        rate.to_bytes_per_period(QuicTimeDelta::from_milliseconds(100))
    );
    assert_eq!(
        200,
        rate.to_k_bytes_per_period(QuicTimeDelta::from_milliseconds(100))
    );

    // 1599 * 1001 = 1600599 bits/ms = 200.074875 bytes/s.
    assert_eq!(
        200,
        QuicBandwidth::from_bits_per_second(1599)
            .to_bytes_per_period(QuicTimeDelta::from_milliseconds(1001))
    );
    assert_eq!(
        200,
        QuicBandwidth::from_bits_per_second(1599)
            .to_k_bytes_per_period(QuicTimeDelta::from_seconds(1001))
    );
}

#[test]
fn transfer_time() {
    assert!(
        QuicTimeDelta::from_seconds(1)
            == QuicBandwidth::from_k_bytes_per_second(1).transfer_time(1000)
    );
    assert!(QuicTimeDelta::zero() == QuicBandwidth::zero().transfer_time(1000));
}

#[test]
#[allow(clippy::eq_op, reason = "RelOps compares a bandwidth with itself")]
fn rel_ops() {
    let b1 = QuicBandwidth::from_k_bits_per_second(1);
    let b2 = QuicBandwidth::from_k_bytes_per_second(2);
    assert!(b1 == b1);
    assert!(b1 != b2);
    assert!(b1 < b2);
    assert!(b2 > b1);
    assert!(b1 <= b1);
    assert!(b1 <= b2);
    assert!(b1 >= b1);
    assert!(b2 >= b1);
}

#[test]
fn debugging_value() {
    assert_eq!(
        "128 bits/s (16 bytes/s)",
        QuicBandwidth::from_bytes_per_second(16).to_debugging_value()
    );
    assert_eq!(
        "4096 bits/s (512 bytes/s)",
        QuicBandwidth::from_bytes_per_second(512).to_debugging_value()
    );

    let mut bandwidth = QuicBandwidth::from_bytes_per_second(1000 * 50);
    assert_eq!(
        "400.00 kbits/s (50.00 kbytes/s)",
        bandwidth.to_debugging_value()
    );

    bandwidth = bandwidth * 1000.0;
    assert_eq!(
        "400.00 Mbits/s (50.00 Mbytes/s)",
        bandwidth.to_debugging_value()
    );

    bandwidth = bandwidth * 1000.0;
    assert_eq!(
        "400.00 Gbits/s (50.00 Gbytes/s)",
        bandwidth.to_debugging_value()
    );
}

#[test]
fn special_values() {
    assert_eq!(0, QuicBandwidth::zero().to_bits_per_second());
    assert_eq!(i64::MAX, QuicBandwidth::infinite().to_bits_per_second());

    assert!(QuicBandwidth::zero().is_zero());
    assert!(!QuicBandwidth::zero().is_infinite());

    assert!(QuicBandwidth::infinite().is_infinite());
    assert!(!QuicBandwidth::infinite().is_zero());
}
