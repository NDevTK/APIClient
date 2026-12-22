//! quiche/quic/core/quic_coalesced_packet_test.cc at ac027f30. A case that expects a QUIC_BUG and goes on after
//! it runs to the DFAIL under debug assertions and whole on the release arm.

use super::frames::quic_frame::QuicFrame;
use super::frames::quic_padding_frame::QuicPaddingFrame;
use super::frames::quic_stream_frame::QuicStreamFrame;
use super::quic_coalesced_packet::QuicCoalescedPacket;
use super::quic_packet_number::QuicPacketNumber;
use super::quic_packets::SerializedPacket;
use super::quic_types::{
    EncryptionLevel, QuicEcnCodepoint, QuicPacketNumberLength, TransmissionType,
};
use crate::quiche::common::quiche_ip_address::QuicheIpAddress;
use crate::quiche::quic::platform::api::quic_socket_address::QuicSocketAddress;
use crate::quiche::quic::test_tools::quic_test_utils::init_ack_frame;

fn address(port: u16) -> QuicSocketAddress {
    QuicSocketAddress::new(QuicheIpAddress::loopback4(), port)
}

/// SerializedPacket(packet_number, PACKET_4BYTE_PACKET_NUMBER, buffer, length, false, false).
fn packet(packet_number: u64, buffer: &[u8]) -> SerializedPacket<'_> {
    SerializedPacket::new(
        QuicPacketNumber::new(packet_number),
        QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER,
        buffer,
        false,
    )
}

/// The Initial packet the cases start with: 500 bytes, a PTO retransmission, with an ACK frame and a STREAM
/// frame.
fn initial_packet(buffer: &[u8]) -> SerializedPacket<'_> {
    let mut packet1 = packet(1, &buffer[..500]);
    packet1.transmission_type = TransmissionType::PTO_RETRANSMISSION;
    packet1
        .nonretransmittable_frames
        .push(QuicFrame::Ack(Box::new(init_ack_frame(1))));
    packet1
        .retransmittable_frames
        .push(QuicFrame::Stream(QuicStreamFrame::new(1, true, 0, 100)));
    packet1
}

/// MaybeCoalescePacket up to its QUIC_BUG.
fn maybe_coalesce_packet_until_bug(buffer: &[u8]) {
    let mut coalesced = QuicCoalescedPacket::new();
    assert_eq!(
        "total_length: 0 padding_size: 0 packets: {}",
        coalesced.to_string(0)
    );
    assert_eq!(0, coalesced.length());
    assert_eq!(0, coalesced.number_of_packets());
    let (self_address, peer_address) = (address(1), address(2));
    let packet1 = initial_packet(buffer);
    assert!(coalesced.maybe_coalesce_packet(
        &packet1,
        &self_address,
        &peer_address,
        1500,
        QuicEcnCodepoint::ECN_NOT_ECT,
        0
    ));
    assert_eq!(
        TransmissionType::PTO_RETRANSMISSION,
        coalesced.transmission_type_of_packet(EncryptionLevel::ENCRYPTION_INITIAL)
    );
    assert_eq!(1500, coalesced.max_packet_length());
    assert_eq!(500, coalesced.length());
    assert_eq!(1, coalesced.number_of_packets());
    assert_eq!(
        "total_length: 1500 padding_size: 1000 packets: {ENCRYPTION_INITIAL}",
        coalesced.to_string(1500)
    );
    assert_eq!(QuicEcnCodepoint::ECN_NOT_ECT, coalesced.ecn_codepoint());

    // A packet of the same encryption level does not coalesce.
    let packet2 = packet(2, &buffer[..500]);
    assert!(!coalesced.maybe_coalesce_packet(
        &packet2,
        &self_address,
        &peer_address,
        1500,
        QuicEcnCodepoint::ECN_NOT_ECT,
        0
    ));
    assert_eq!(QuicEcnCodepoint::ECN_NOT_ECT, coalesced.ecn_codepoint());

    let mut packet3 = packet(3, &buffer[..500]);
    packet3
        .nonretransmittable_frames
        .push(QuicFrame::Padding(QuicPaddingFrame::new(100)));
    packet3.encryption_level = EncryptionLevel::ENCRYPTION_ZERO_RTT;
    packet3.transmission_type = TransmissionType::LOSS_RETRANSMISSION;
    assert!(coalesced.maybe_coalesce_packet(
        &packet3,
        &self_address,
        &peer_address,
        1500,
        QuicEcnCodepoint::ECN_NOT_ECT,
        0
    ));
    assert_eq!(1500, coalesced.max_packet_length());
    assert_eq!(1000, coalesced.length());
    assert_eq!(2, coalesced.number_of_packets());
    assert_eq!(
        TransmissionType::LOSS_RETRANSMISSION,
        coalesced.transmission_type_of_packet(EncryptionLevel::ENCRYPTION_ZERO_RTT)
    );
    assert_eq!(
        "total_length: 1500 padding_size: 500 packets: {ENCRYPTION_INITIAL, ENCRYPTION_ZERO_RTT}",
        coalesced.to_string(1500)
    );
    assert_eq!(QuicEcnCodepoint::ECN_NOT_ECT, coalesced.ecn_codepoint());

    // A packet of another self or peer address does not coalesce.
    let mut packet4 = packet(4, &buffer[..500]);
    packet4.encryption_level = EncryptionLevel::ENCRYPTION_FORWARD_SECURE;
    assert!(!coalesced.maybe_coalesce_packet(
        &packet4,
        &address(3),
        &peer_address,
        1500,
        QuicEcnCodepoint::ECN_NOT_ECT,
        0
    ));

    // A packet that does not fit.
    let mut packet5 = packet(5, &buffer[..501]);
    packet5.encryption_level = EncryptionLevel::ENCRYPTION_FORWARD_SECURE;
    assert!(!coalesced.maybe_coalesce_packet(
        &packet5,
        &self_address,
        &peer_address,
        1500,
        QuicEcnCodepoint::ECN_NOT_ECT,
        0
    ));
    assert_eq!(1500, coalesced.max_packet_length());
    assert_eq!(1000, coalesced.length());
    assert_eq!(2, coalesced.number_of_packets());
    assert_eq!(QuicEcnCodepoint::ECN_NOT_ECT, coalesced.ecn_codepoint());

    // The maximum packet length shrinks.
    let mut packet6 = packet(6, &buffer[..100]);
    packet6.encryption_level = EncryptionLevel::ENCRYPTION_FORWARD_SECURE;
    assert!(!coalesced.maybe_coalesce_packet(
        &packet6,
        &self_address,
        &peer_address,
        1000,
        QuicEcnCodepoint::ECN_NOT_ECT,
        0
    ));
    assert_eq!(1500, coalesced.max_packet_length());
    assert_eq!(1000, coalesced.length());
    assert_eq!(2, coalesced.number_of_packets());
    assert_eq!(QuicEcnCodepoint::ECN_NOT_ECT, coalesced.ecn_codepoint());
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "Max packet length shrinks in the middle of the write path")]
fn maybe_coalesce_packet() {
    maybe_coalesce_packet_until_bug(&[0u8; 1000]);
}

#[test]
#[cfg(not(debug_assertions))]
fn maybe_coalesce_packet() {
    maybe_coalesce_packet_until_bug(&[0u8; 1000]);
}

#[test]
fn copy_encrypted_buffers() {
    let mut coalesced = QuicCoalescedPacket::new();
    let (self_address, peer_address) = (address(1), address(2));
    let buffer = vec![b'a'; 500];
    let buffer2 = vec![b'b'; 500];
    let mut packet1 = packet(1, &buffer);
    packet1.encryption_level = EncryptionLevel::ENCRYPTION_ZERO_RTT;
    let mut packet2 = packet(2, &buffer2);
    packet2.encryption_level = EncryptionLevel::ENCRYPTION_FORWARD_SECURE;

    for packet in [&packet1, &packet2] {
        assert!(coalesced.maybe_coalesce_packet(
            packet,
            &self_address,
            &peer_address,
            1500,
            QuicEcnCodepoint::ECN_NOT_ECT,
            0
        ));
    }
    assert_eq!(1000, coalesced.length());
    assert_eq!(QuicEcnCodepoint::ECN_NOT_ECT, coalesced.ecn_codepoint());

    let mut copy_buffer = [0u8; 1000];
    assert_eq!(
        None,
        coalesced.copy_encrypted_buffers(&mut copy_buffer[..900])
    );
    assert_eq!(
        Some(1000),
        coalesced.copy_encrypted_buffers(&mut copy_buffer)
    );
    let expected = [buffer, buffer2].concat();
    assert_eq!(expected, copy_buffer, "copied buffers");
}

#[test]
fn neuter_initial_packet() {
    let mut coalesced = QuicCoalescedPacket::new();
    assert_eq!(
        "total_length: 0 padding_size: 0 packets: {}",
        coalesced.to_string(0)
    );
    // Neutering the Initial packet of an empty coalescer does nothing.
    coalesced.neuter_initial_packet();
    assert_eq!(
        "total_length: 0 padding_size: 0 packets: {}",
        coalesced.to_string(0)
    );
    assert_eq!(0, coalesced.length());

    let buffer = [0u8; 1000];
    let (self_address, peer_address) = (address(1), address(2));
    let packet1 = initial_packet(&buffer);
    assert!(coalesced.maybe_coalesce_packet(
        &packet1,
        &self_address,
        &peer_address,
        1500,
        QuicEcnCodepoint::ECN_NOT_ECT,
        0
    ));
    assert_eq!(
        TransmissionType::PTO_RETRANSMISSION,
        coalesced.transmission_type_of_packet(EncryptionLevel::ENCRYPTION_INITIAL)
    );
    assert_eq!(1500, coalesced.max_packet_length());
    assert_eq!(500, coalesced.length());
    assert_eq!(
        "total_length: 1500 padding_size: 1000 packets: {ENCRYPTION_INITIAL}",
        coalesced.to_string(1500)
    );
    assert_eq!(QuicEcnCodepoint::ECN_NOT_ECT, coalesced.ecn_codepoint());

    coalesced.neuter_initial_packet();
    assert_eq!(0, coalesced.max_packet_length());
    assert_eq!(0, coalesced.length());
    assert_eq!(
        "total_length: 0 padding_size: 0 packets: {}",
        coalesced.to_string(0)
    );
    assert_eq!(QuicEcnCodepoint::ECN_NOT_ECT, coalesced.ecn_codepoint());

    // The Initial packet coalesces again.
    assert!(coalesced.maybe_coalesce_packet(
        &packet1,
        &self_address,
        &peer_address,
        1500,
        QuicEcnCodepoint::ECN_NOT_ECT,
        0
    ));
    let mut packet2 = packet(3, &buffer[..500]);
    packet2
        .nonretransmittable_frames
        .push(QuicFrame::Padding(QuicPaddingFrame::new(100)));
    packet2.encryption_level = EncryptionLevel::ENCRYPTION_ZERO_RTT;
    packet2.transmission_type = TransmissionType::LOSS_RETRANSMISSION;
    assert!(coalesced.maybe_coalesce_packet(
        &packet2,
        &self_address,
        &peer_address,
        1500,
        QuicEcnCodepoint::ECN_NOT_ECT,
        0
    ));
    assert_eq!(1500, coalesced.max_packet_length());
    assert_eq!(1000, coalesced.length());
    assert_eq!(
        TransmissionType::LOSS_RETRANSMISSION,
        coalesced.transmission_type_of_packet(EncryptionLevel::ENCRYPTION_ZERO_RTT)
    );
    assert_eq!(
        "total_length: 1500 padding_size: 500 packets: {ENCRYPTION_INITIAL, ENCRYPTION_ZERO_RTT}",
        coalesced.to_string(1500)
    );
    assert_eq!(QuicEcnCodepoint::ECN_NOT_ECT, coalesced.ecn_codepoint());

    // The Initial packet neutered.
    coalesced.neuter_initial_packet();
    assert_eq!(1500, coalesced.max_packet_length());
    assert_eq!(500, coalesced.length());
    assert_eq!(
        "total_length: 1500 padding_size: 1000 packets: {ENCRYPTION_ZERO_RTT}",
        coalesced.to_string(1500)
    );
    assert_eq!(QuicEcnCodepoint::ECN_NOT_ECT, coalesced.ecn_codepoint());

    let mut packet3 = packet(5, &buffer[..501]);
    packet3.encryption_level = EncryptionLevel::ENCRYPTION_FORWARD_SECURE;
    assert!(coalesced.maybe_coalesce_packet(
        &packet3,
        &self_address,
        &peer_address,
        1500,
        QuicEcnCodepoint::ECN_NOT_ECT,
        0
    ));
    assert_eq!(1500, coalesced.max_packet_length());
    assert_eq!(1001, coalesced.length());
    assert_eq!(QuicEcnCodepoint::ECN_NOT_ECT, coalesced.ecn_codepoint());
    // Neutering again, with no Initial packet, does nothing.
    coalesced.neuter_initial_packet();
    assert_eq!(1500, coalesced.max_packet_length());
    assert_eq!(1001, coalesced.length());
    assert_eq!(QuicEcnCodepoint::ECN_NOT_ECT, coalesced.ecn_codepoint());
}

#[test]
fn do_not_coalesce_different_ecn() {
    let mut coalesced = QuicCoalescedPacket::new();
    assert_eq!(
        "total_length: 0 padding_size: 0 packets: {}",
        coalesced.to_string(0)
    );
    assert_eq!(0, coalesced.length());
    assert_eq!(0, coalesced.number_of_packets());
    let buffer = [0u8; 1000];
    let (self_address, peer_address) = (address(1), address(2));
    let packet1 = initial_packet(&buffer);
    assert!(coalesced.maybe_coalesce_packet(
        &packet1,
        &self_address,
        &peer_address,
        1500,
        QuicEcnCodepoint::ECN_ECT1,
        0
    ));
    assert_eq!(QuicEcnCodepoint::ECN_ECT1, coalesced.ecn_codepoint());

    let mut packet2 = packet(2, &buffer[..500]);
    packet2
        .nonretransmittable_frames
        .push(QuicFrame::Padding(QuicPaddingFrame::new(100)));
    packet2.encryption_level = EncryptionLevel::ENCRYPTION_ZERO_RTT;
    packet2.transmission_type = TransmissionType::LOSS_RETRANSMISSION;
    assert!(!coalesced.maybe_coalesce_packet(
        &packet2,
        &self_address,
        &peer_address,
        1500,
        QuicEcnCodepoint::ECN_NOT_ECT,
        0
    ));
    assert_eq!(QuicEcnCodepoint::ECN_ECT1, coalesced.ecn_codepoint());
}

/// AllowMaxPacketLengthToIncrease up to its QUIC_BUG, then on when the release arm returns.
fn allow_max_packet_length_to_increase_body() {
    let mut coalesced = QuicCoalescedPacket::new();
    let buffer = [0u8; 1000];
    let (self_address, peer_address) = (address(1), address(2));
    let packet1 = packet(1, &buffer[..500]);
    assert!(coalesced.maybe_coalesce_packet(
        &packet1,
        &self_address,
        &peer_address,
        1500,
        QuicEcnCodepoint::ECN_NOT_ECT,
        0
    ));
    assert_eq!(1500, coalesced.max_packet_length());

    // The maximum packet length increases.
    let mut packet2 = packet(2, &buffer[..500]);
    packet2.encryption_level = EncryptionLevel::ENCRYPTION_ZERO_RTT;
    coalesced.maybe_coalesce_packet(
        &packet2,
        &self_address,
        &peer_address,
        1600,
        QuicEcnCodepoint::ECN_NOT_ECT,
        0,
    );
    assert_eq!(1600, coalesced.max_packet_length());

    // Allowed to increase.
    coalesced.allow_max_packet_length_to_increase();
    let mut packet3 = packet(3, &buffer[..500]);
    packet3.encryption_level = EncryptionLevel::ENCRYPTION_FORWARD_SECURE;
    assert!(coalesced.maybe_coalesce_packet(
        &packet3,
        &self_address,
        &peer_address,
        1700,
        QuicEcnCodepoint::ECN_NOT_ECT,
        0
    ));
    assert_eq!(1700, coalesced.max_packet_length());
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "Max packet length increases in the middle of the write path")]
fn allow_max_packet_length_to_increase() {
    allow_max_packet_length_to_increase_body();
}

#[test]
#[cfg(not(debug_assertions))]
fn allow_max_packet_length_to_increase() {
    allow_max_packet_length_to_increase_body();
}
