//! quiche/quic/core/quic_framer.cc at 0b2bc13f: the packet number encoding (RFC 9000 §17.1 Packet Number Encoding
//! and Decoding). quiche's static members are this module's functions. GetPacketNumberFlags and
//! ReadAckPacketNumberLength are not ported: only gQUIC's public header and ACK frame read or write those flags.
//! Not yet covered: QuicFramer's frame codec, its readers, writers and frame sizes over QuicFrame, which the next
//! diff builds; until then nothing reads or writes a frame, which shows as quic_framer_test's frame cases absent.

use super::quic_data_writer::QuicDataWriter;
use super::quic_packet_number::QuicPacketNumber;
use super::quic_types::QuicPacketNumberLength;

/// The distance between `a` and `b`.
fn delta(a: u64, b: u64) -> u64 {
    a.abs_diff(b)
}

/// Whichever of `a` and `b` lies nearer `target`; `b` on a tie.
fn closest_to(target: u64, a: u64, b: u64) -> u64 {
    if delta(target, a) < delta(target, b) {
        a
    } else {
        b
    }
}

/// A packet number length's two-bit encoding in an IETF header's first byte.
pub fn packet_number_length_to_on_wire_value(packet_number_length: QuicPacketNumberLength) -> u8 {
    packet_number_length as u8 - 1
}

/// The packet number length a short header's first byte encodes in its low two bits.
pub fn get_short_header_packet_number_length(r#type: u8) -> QuicPacketNumberLength {
    debug_assert!(
        r#type & 0x80 == 0,
        "{type:#04x} is a long header's first byte"
    );
    match r#type & 0x03 {
        0 => QuicPacketNumberLength::PACKET_1BYTE_PACKET_NUMBER,
        1 => QuicPacketNumberLength::PACKET_2BYTE_PACKET_NUMBER,
        2 => QuicPacketNumberLength::PACKET_3BYTE_PACKET_NUMBER,
        _ => QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER,
    }
}

/// IsValidPacketNumberLength: the lengths AppendPacketNumber writes, 3 not among them.
fn is_valid_packet_number_length(packet_number_length: QuicPacketNumberLength) -> bool {
    matches!(packet_number_length as u8, 1 | 2 | 4 | 6 | 8)
}

/// CalculatePacketNumberFromWire: the full packet number whose low `packet_number_length` bytes are
/// `packet_number`, chosen in the epoch of `base_packet_number`, the one before or the one after, whichever lies
/// nearest the next expected number, base + 1 (RFC 9000 §A.3 Sample Packet Number Decoding Algorithm). With no
/// base, the wire value itself. The epoch arithmetic wraps, as quiche's unsigned arithmetic does.
pub fn calculate_packet_number_from_wire(
    packet_number_length: QuicPacketNumberLength,
    base_packet_number: QuicPacketNumber,
    packet_number: u64,
) -> u64 {
    if !base_packet_number.is_initialized() {
        return packet_number;
    }
    let epoch_delta = 1u64 << (8 * packet_number_length as u32);
    let next_packet_number = base_packet_number.to_uint64().wrapping_add(1);
    let epoch = base_packet_number.to_uint64() & !(epoch_delta - 1);
    let prev_epoch = epoch.wrapping_sub(epoch_delta);
    let next_epoch = epoch.wrapping_add(epoch_delta);
    closest_to(
        next_packet_number,
        epoch.wrapping_add(packet_number),
        closest_to(
            next_packet_number,
            prev_epoch.wrapping_add(packet_number),
            next_epoch.wrapping_add(packet_number),
        ),
    )
}

/// GetMinPacketNumberLength: the fewest bytes that hold `packet_number` whole, among 1, 2, 4 and 6.
pub fn get_min_packet_number_length(packet_number: QuicPacketNumber) -> QuicPacketNumberLength {
    debug_assert!(packet_number.is_initialized());
    let n = packet_number.to_uint64();
    if n < 1 << 8 {
        QuicPacketNumberLength::PACKET_1BYTE_PACKET_NUMBER
    } else if n < 1 << 16 {
        QuicPacketNumberLength::PACKET_2BYTE_PACKET_NUMBER
    } else if n < 1 << 32 {
        QuicPacketNumberLength::PACKET_4BYTE_PACKET_NUMBER
    } else {
        QuicPacketNumberLength::PACKET_6BYTE_PACKET_NUMBER
    }
}

/// AppendPacketNumber: the low `packet_number_length` bytes of `packet_number`; false when the writer is full,
/// or for a length AppendPacketNumber does not write.
pub fn append_packet_number(
    packet_number_length: QuicPacketNumberLength,
    packet_number: QuicPacketNumber,
    writer: &mut QuicDataWriter<'_>,
) -> bool {
    debug_assert!(packet_number.is_initialized());
    if !is_valid_packet_number_length(packet_number_length) {
        apiclient_check::dfail!(&format!(
            "Invalid packet_number_length: {packet_number_length:?}"
        ));
        return false;
    }
    writer.write_bytes_to_uint64(packet_number_length as usize, packet_number.to_uint64())
}
