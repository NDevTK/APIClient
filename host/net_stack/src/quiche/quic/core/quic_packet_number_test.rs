//! quiche/quic/core/quic_packet_number_test.cc at ac027f30, case for case.

use super::quic_packet_number::QuicPacketNumber;

#[test]
fn basic_test() {
    let num = QuicPacketNumber::default();
    assert!(!num.is_initialized());

    let mut num2 = QuicPacketNumber::new(10);
    assert!(num2.is_initialized());
    assert_eq!(10, num2.to_uint64());
    assert_eq!(10, num2.hash());
    num2.update_max(num);
    assert_eq!(10, num2.to_uint64());
    num2.update_max(QuicPacketNumber::new(9));
    assert_eq!(10, num2.to_uint64());
    num2.update_max(QuicPacketNumber::new(11));
    assert_eq!(11, num2.to_uint64());
    num2.clear();
    assert!(!num2.is_initialized());
    num2.update_max(QuicPacketNumber::new(9));
    assert_eq!(9, num2.to_uint64());

    let mut num4 = QuicPacketNumber::new(0);
    assert!(num4.is_initialized());
    assert_eq!(0, num4.to_uint64());
    assert_eq!(0, num4.hash());
    num4.clear();
    assert!(!num4.is_initialized());
}

#[test]
fn operators() {
    let mut num = QuicPacketNumber::new(100);
    assert_eq!(QuicPacketNumber::new(100), num.post_increment());
    assert_eq!(QuicPacketNumber::new(101), num);
    assert_eq!(QuicPacketNumber::new(101), num.post_decrement());
    assert_eq!(QuicPacketNumber::new(100), num);

    assert_eq!(QuicPacketNumber::new(101), num.pre_increment());
    assert_eq!(QuicPacketNumber::new(100), num.pre_decrement());

    let mut num3 = QuicPacketNumber::new(0);
    assert_eq!(QuicPacketNumber::new(0), num3.post_increment());
    assert_eq!(QuicPacketNumber::new(1), num3);
    assert_eq!(QuicPacketNumber::new(2), num3.pre_increment());

    assert_eq!(QuicPacketNumber::new(2), num3.post_decrement());
    assert_eq!(QuicPacketNumber::new(1), num3);
    assert_eq!(QuicPacketNumber::new(0), num3.pre_decrement());
}
