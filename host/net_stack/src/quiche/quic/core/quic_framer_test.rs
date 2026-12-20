//! quiche/quic/core/quic_framer_test.cc at 0b2bc13f: the packet number encoding's cases, run over RFCv1. The
//! frame codec's cases land with it.

use super::quic_framer::calculate_packet_number_from_wire;
use super::quic_packet_number::QuicPacketNumber;
use super::quic_types::QuicPacketNumberLength;

const EPOCH: u64 = 1 << 32;
const MASK: u64 = EPOCH - 1;

/// The wire's four low bytes of `expected_packet_number`, read after `last_packet_number`, give it back.
fn check_calculate_packet_number(
    expected_packet_number: u64,
    last_packet_number: QuicPacketNumber,
) {
    let wire_packet_number = expected_packet_number & MASK;
    assert_eq!(
        expected_packet_number,
        calculate_packet_number_from_wire(
            QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER,
            last_packet_number,
            wire_packet_number
        ),
        "last_packet_number: {last_packet_number} wire_packet_number: {wire_packet_number}"
    );
}

#[test]
fn calculate_packet_number_from_wire_near_epoch_start() {
    // A few quick manual sanity checks.
    check_calculate_packet_number(1, QuicPacketNumber::default());
    check_calculate_packet_number(EPOCH + 1, QuicPacketNumber::new(MASK));
    check_calculate_packet_number(EPOCH, QuicPacketNumber::new(MASK));
    for j in 0..10 {
        check_calculate_packet_number(j, QuicPacketNumber::default());
        check_calculate_packet_number(EPOCH - 1 - j, QuicPacketNumber::default());
    }

    // The last number was close to the start of the range.
    for last in 1..10 {
        let last = QuicPacketNumber::new(last);
        // Small numbers do not wrap, even out of order.
        for j in 0..10 {
            check_calculate_packet_number(j, last);
        }
        // Large numbers do not wrap either, being near 0 already.
        for j in 0..10 {
            check_calculate_packet_number(EPOCH - 1 - j, last);
        }
    }
}

#[test]
fn calculate_packet_number_from_wire_near_epoch_end() {
    // The last number was close to the end of the range.
    for i in 0..10 {
        let last = QuicPacketNumber::new(EPOCH - i);
        // Small numbers wrap.
        for j in 0..10 {
            check_calculate_packet_number(EPOCH + j, last);
        }
        // Large numbers do not, even out of order.
        for j in 0..10 {
            check_calculate_packet_number(EPOCH - 1 - j, last);
        }
    }
}

/// In a non-zero epoch, reverse wrapping too.
#[test]
fn calculate_packet_number_from_wire_near_prev_epoch() {
    let prev_epoch = EPOCH;
    let cur_epoch = 2 * EPOCH;
    // The last number was close to the start of the range.
    for i in 0..10 {
        let last = QuicPacketNumber::new(cur_epoch + i);
        // Small numbers do not wrap, even out of order.
        for j in 0..10 {
            check_calculate_packet_number(cur_epoch + j, last);
        }
        // Large numbers reverse wrap.
        for j in 0..10 {
            let num = EPOCH - 1 - j;
            check_calculate_packet_number(prev_epoch + num, last);
        }
    }
}

#[test]
fn calculate_packet_number_from_wire_near_next_epoch() {
    let cur_epoch = 2 * EPOCH;
    let next_epoch = 3 * EPOCH;
    // The last number was close to the end of the range.
    for i in 0..10 {
        let last = QuicPacketNumber::new(next_epoch - 1 - i);
        // Small numbers wrap.
        for j in 0..10 {
            check_calculate_packet_number(next_epoch + j, last);
        }
        // Large numbers do not, even out of order.
        for j in 0..10 {
            let num = EPOCH - 1 - j;
            check_calculate_packet_number(cur_epoch + num, last);
        }
    }
}

#[test]
fn calculate_packet_number_from_wire_near_next_max() {
    let max_number = u64::MAX;
    let max_epoch = max_number & !MASK;
    // The last number was close to the end of the range.
    for i in 0..10 {
        // Less 1, since the next expected packet number is the last plus 1.
        let last = QuicPacketNumber::new(max_number - i - 1);
        // Small numbers do not wrap, having nowhere to go.
        for j in 0..10 {
            check_calculate_packet_number(max_epoch + j, last);
        }
        // Large numbers do not wrap either.
        for j in 0..10 {
            let num = EPOCH - 1 - j;
            check_calculate_packet_number(max_epoch + num, last);
        }
    }
}
