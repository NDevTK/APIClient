//! quiche/quic/core/quic_packets_test.cc at 0b2bc13f, case for case. header_to_string is the port's own: the
//! header's operator<<, which quiche's file does not reach.

use std::borrow::Cow;

use super::frames::quic_frame::QuicFrame;
use super::frames::quic_padding_frame::QuicPaddingFrame;
use super::frames::quic_stream_frame::QuicStreamFrame;
use super::frames::quic_window_update_frame::QuicWindowUpdateFrame;
use super::quic_connection_id::QuicConnectionIdIncluded;
use super::quic_packet_number::QuicPacketNumber;
use super::quic_packets::*;
use super::quic_time::QuicTime;
use super::quic_types::{
    Perspective, QuicEcnCodepoint, QuicFrameType, QuicLongHeaderType, QuicPacketNumberLength,
};
use super::quic_versions::ParsedQuicVersion;
use crate::quiche::common::quiche_endian::QuicheVariableLengthIntegerLength;
use crate::quiche::quic::test_tools::quic_test_utils::{init_ack_frame, test_connection_id};

fn create_fake_packet_header() -> QuicPacketHeader<'static> {
    QuicPacketHeader {
        destination_connection_id: test_connection_id(1),
        destination_connection_id_included: QuicConnectionIdIncluded::CONNECTION_ID_PRESENT,
        source_connection_id: test_connection_id(2),
        source_connection_id_included: QuicConnectionIdIncluded::CONNECTION_ID_ABSENT,
        ..QuicPacketHeader::default()
    }
}

#[test]
fn get_server_connection_id_as_recipient_test() {
    let header = create_fake_packet_header();
    assert_eq!(
        &test_connection_id(1),
        get_server_connection_id_as_recipient(&header, Perspective::IS_SERVER)
    );
    assert_eq!(
        &test_connection_id(2),
        get_server_connection_id_as_recipient(&header, Perspective::IS_CLIENT)
    );
}

#[test]
fn get_server_connection_id_as_sender_test() {
    let header = create_fake_packet_header();
    assert_eq!(
        &test_connection_id(2),
        get_server_connection_id_as_sender(&header, Perspective::IS_SERVER)
    );
    assert_eq!(
        &test_connection_id(1),
        get_server_connection_id_as_sender(&header, Perspective::IS_CLIENT)
    );
}

#[test]
fn get_server_connection_id_included_as_sender_test() {
    let header = create_fake_packet_header();
    assert_eq!(
        QuicConnectionIdIncluded::CONNECTION_ID_ABSENT,
        get_server_connection_id_included_as_sender(&header, Perspective::IS_SERVER)
    );
    assert_eq!(
        QuicConnectionIdIncluded::CONNECTION_ID_PRESENT,
        get_server_connection_id_included_as_sender(&header, Perspective::IS_CLIENT)
    );
}

#[test]
fn get_client_connection_id_included_as_sender_test() {
    let header = create_fake_packet_header();
    assert_eq!(
        QuicConnectionIdIncluded::CONNECTION_ID_PRESENT,
        get_client_connection_id_included_as_sender(&header, Perspective::IS_SERVER)
    );
    assert_eq!(
        QuicConnectionIdIncluded::CONNECTION_ID_ABSENT,
        get_client_connection_id_included_as_sender(&header, Perspective::IS_CLIENT)
    );
}

#[test]
fn get_client_connection_id_as_recipient_test() {
    let header = create_fake_packet_header();
    assert_eq!(
        &test_connection_id(2),
        get_client_connection_id_as_recipient(&header, Perspective::IS_SERVER)
    );
    assert_eq!(
        &test_connection_id(1),
        get_client_connection_id_as_recipient(&header, Perspective::IS_CLIENT)
    );
}

#[test]
fn get_client_connection_id_as_sender_test() {
    let header = create_fake_packet_header();
    assert_eq!(
        &test_connection_id(1),
        get_client_connection_id_as_sender(&header, Perspective::IS_SERVER)
    );
    assert_eq!(
        &test_connection_id(2),
        get_client_connection_id_as_sender(&header, Perspective::IS_CLIENT)
    );
}

#[test]
fn copy_quic_packet_header() {
    let header = QuicPacketHeader::default();
    let header2 = create_fake_packet_header();
    assert_ne!(header, header2);
    let header3 = header2.clone();
    assert_eq!(header2, header3);
}

#[test]
fn copy_serialized_packet_test() {
    let buffer = vec![b'a'; 1000];
    let mut packet = SerializedPacket::new(
        QuicPacketNumber::new(1),
        QuicPacketNumberLength::PACKET_1BYTE_PACKET_NUMBER,
        &buffer[..],
        /*has_ack=*/ false,
    );
    packet
        .retransmittable_frames
        .push(QuicFrame::WindowUpdate(QuicWindowUpdateFrame::default()));
    packet
        .retransmittable_frames
        .push(QuicFrame::Stream(QuicStreamFrame::default()));

    let ack_frame = init_ack_frame(1);
    packet
        .nonretransmittable_frames
        .push(QuicFrame::Ack(Box::new(ack_frame)));
    packet
        .nonretransmittable_frames
        .push(QuicFrame::Padding(QuicPaddingFrame::new(-1)));

    let copy = copy_serialized_packet(&packet, /*copy_buffer=*/ true);
    assert_eq!(QuicPacketNumber::new(1), copy.packet_number);
    assert_eq!(
        QuicPacketNumberLength::PACKET_1BYTE_PACKET_NUMBER,
        copy.packet_number_length
    );
    assert_eq!(2, copy.retransmittable_frames.len());
    assert_eq!(
        QuicFrameType::WINDOW_UPDATE_FRAME,
        copy.retransmittable_frames[0].frame_type()
    );
    assert_eq!(
        QuicFrameType::STREAM_FRAME,
        copy.retransmittable_frames[1].frame_type()
    );

    assert_eq!(2, copy.nonretransmittable_frames.len());
    assert_eq!(
        QuicFrameType::ACK_FRAME,
        copy.nonretransmittable_frames[0].frame_type()
    );
    assert_eq!(
        QuicFrameType::PADDING_FRAME,
        copy.nonretransmittable_frames[1].frame_type()
    );
    assert_eq!(1000, copy.encrypted_length());
    assert_eq!(&packet.encrypted_buffer[..], &copy.encrypted_buffer[..]);

    let copy2 = copy_serialized_packet(&packet, /*copy_buffer=*/ false);
    assert!(std::ptr::eq(
        packet.encrypted_buffer.as_ptr(),
        copy2.encrypted_buffer.as_ptr()
    ));
    assert_eq!(1000, copy2.encrypted_length());
}

#[test]
fn clone_received_packet() {
    let header = b"bar";
    let packet = QuicReceivedPacket::with_ecn(
        &b"foo"[..],
        QuicTime::zero(),
        0,
        true,
        Some(Cow::Borrowed(&header[..])),
        QuicEcnCodepoint::ECN_ECT1,
    );
    let copy = packet.clone_owned();
    assert_eq!(packet.ecn_codepoint(), copy.ecn_codepoint());
}

#[test]
fn no_tos_by_default() {
    let header = b"bar";
    let packet = QuicReceivedPacket::with_tos(
        &b"foo"[..],
        QuicTime::zero(),
        0,
        true,
        Some(Cow::Borrowed(&header[..])),
        QuicEcnCodepoint::ECN_ECT1,
        /*tos=*/ None,
        42,
    );
    assert!(packet.tos().is_none());
}

#[test]
fn explicit_tos() {
    let header = b"bar";
    let tos = 0xc | QuicEcnCodepoint::ECN_ECT1 as u8;
    let packet = QuicReceivedPacket::with_tos(
        &b"foo"[..],
        QuicTime::zero(),
        0,
        true,
        Some(Cow::Borrowed(&header[..])),
        QuicEcnCodepoint::ECN_ECT1,
        Some(tos),
        42,
    );
    assert_eq!(Some(tos), packet.tos());
}

#[test]
fn no_flow_label_by_default() {
    let header = b"bar";
    let packet = QuicReceivedPacket::with_ecn(
        &b"foo"[..],
        QuicTime::zero(),
        0,
        true,
        Some(Cow::Borrowed(&header[..])),
        QuicEcnCodepoint::ECN_ECT1,
    );
    assert_eq!(0, packet.ipv6_flow_label());
}

#[test]
fn explicit_flow_label() {
    let header = b"bar";
    let packet = QuicReceivedPacket::with_tos(
        &b"foo"[..],
        QuicTime::zero(),
        0,
        true,
        Some(Cow::Borrowed(&header[..])),
        QuicEcnCodepoint::ECN_ECT1,
        /*tos=*/ None,
        42,
    );
    assert_eq!(42, packet.ipv6_flow_label());
}

#[test]
fn header_to_string() {
    let token = b"token";
    let header = QuicPacketHeader {
        version_flag: true,
        version: ParsedQuicVersion::rfc_v1(),
        long_packet_type: QuicLongHeaderType::INITIAL,
        retry_token_length_length:
            QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_1,
        retry_token: token,
        length_length: QuicheVariableLengthIntegerLength::VARIABLE_LENGTH_INTEGER_LENGTH_2,
        packet_number: QuicPacketNumber::new(7),
        ..create_fake_packet_header()
    };
    assert_eq!(
        "{ destination_connection_id: 0000000000000001 (present), source_connection_id: 0000000000000002 \
         (absent), packet_number_length: 4, version_flag: 1, version: RFCv1, long_packet_type: INITIAL, \
         retry_token_length_length: 1, retry_token_length: 5, length_length: 2, packet_number: 7, spin_bit: 0 }\n",
        header.to_string()
    );
    assert_eq!(
        "{ destination_connection_id: 0 (present), source_connection_id: 0 (absent), packet_number_length: 4, \
         version_flag: 0, packet_number: uninitialized, spin_bit: 0 }\n",
        QuicPacketHeader::default().to_string()
    );
}
