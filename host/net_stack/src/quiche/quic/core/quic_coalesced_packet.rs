//! quiche/quic/core/quic_coalesced_packet.cc at ac027f30: packets of different encryption levels gathered into
//! one datagram before it is sent (RFC 9000 §12.2 Coalescing Packets). The Initial packet is kept as a copy of
//! its SerializedPacket, frames and all, to be serialized again with the datagram's padding; the other levels'
//! as their encrypted bytes. The copy also owns the Initial packet's bytes, which quiche drops, because
//! SerializedPacket's length here is its buffer's. QuicheBufferAllocator is not taken: a Vec allocates.

use super::quic_packets::{SerializedPacket, copy_serialized_packet};
use super::quic_types::{
    EncryptionLevel, QuicEcnCodepoint, QuicPacketLength, TransmissionType,
    encryption_level_to_string,
};
use crate::quiche::quic::platform::api::quic_socket_address::QuicSocketAddress;

const LEVELS: [EncryptionLevel; EncryptionLevel::NUM_ENCRYPTION_LEVELS] = [
    EncryptionLevel::ENCRYPTION_INITIAL,
    EncryptionLevel::ENCRYPTION_HANDSHAKE,
    EncryptionLevel::ENCRYPTION_ZERO_RTT,
    EncryptionLevel::ENCRYPTION_FORWARD_SECURE,
];

/// QuicCoalescedPacket. `'a` is the frames' borrowed data, as SerializedPacket's.
pub struct QuicCoalescedPacket<'a> {
    /// The datagram's addresses, set by its first packet.
    self_address: QuicSocketAddress,
    peer_address: QuicSocketAddress,
    /// The bytes of the packets gathered, and the most the datagram may take.
    length: QuicPacketLength,
    max_packet_length: QuicPacketLength,
    /// Each level's encrypted packet but the Initial's, empty for none.
    encrypted_buffers: [Vec<u8>; EncryptionLevel::NUM_ENCRYPTION_LEVELS],
    transmission_types: [TransmissionType; EncryptionLevel::NUM_ENCRYPTION_LEVELS],
    initial_packet: Option<SerializedPacket<'a>>,
    /// The ECN codepoint and flow label every packet of the datagram shares.
    ecn_codepoint: QuicEcnCodepoint,
    flow_label: u32,
    max_packet_length_may_increase: bool,
}

impl Default for QuicCoalescedPacket<'_> {
    fn default() -> Self {
        Self {
            self_address: QuicSocketAddress::default(),
            peer_address: QuicSocketAddress::default(),
            length: 0,
            max_packet_length: 0,
            encrypted_buffers: Default::default(),
            transmission_types: [TransmissionType::NOT_RETRANSMISSION;
                EncryptionLevel::NUM_ENCRYPTION_LEVELS],
            initial_packet: None,
            ecn_codepoint: QuicEcnCodepoint::ECN_NOT_ECT,
            flow_label: 0,
            max_packet_length_may_increase: false,
        }
    }
}

impl<'a> QuicCoalescedPacket<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    /// MaybeCoalescePacket: adds `packet` when it fits within the datagram, its level holds none yet, and its
    /// addresses, ECN codepoint and flow label are the datagram's; the first packet sets them and the datagram's
    /// maximum length. A packet with no bytes is the caller's bug, as is the maximum shrinking, or growing
    /// before AllowMaxPacketLengthToIncrease.
    pub fn maybe_coalesce_packet(
        &mut self,
        packet: &SerializedPacket<'a>,
        self_address: &QuicSocketAddress,
        peer_address: &QuicSocketAddress,
        current_max_packet_length: QuicPacketLength,
        ecn_codepoint: QuicEcnCodepoint,
        flow_label: u32,
    ) -> bool {
        if packet.encrypted_length() == 0 {
            apiclient_check::dfail!("Trying to coalesce an empty packet");
            return true;
        }
        if self.length == 0 {
            debug_assert!(
                self.encrypted_buffers.iter().all(Vec::is_empty),
                "an empty datagram holds no packet"
            );
            debug_assert!(
                self.initial_packet.is_none(),
                "an empty datagram holds no Initial"
            );
            self.max_packet_length = current_max_packet_length;
            self.self_address = *self_address;
            self.peer_address = *peer_address;
        } else {
            if self.self_address != *self_address || self.peer_address != *peer_address {
                return false;
            }
            if self.max_packet_length > current_max_packet_length {
                apiclient_check::dfail!(
                    "Max packet length shrinks in the middle of the write path"
                );
                return false;
            }
            if self.max_packet_length < current_max_packet_length {
                if !self.max_packet_length_may_increase {
                    apiclient_check::dfail!(
                        "Max packet length increases in the middle of the write path"
                    );
                }
                self.max_packet_length = current_max_packet_length;
            }
            if self.contains_packet_of_encryption_level(packet.encryption_level)
                || ecn_codepoint != self.ecn_codepoint
                || flow_label != self.flow_label
            {
                return false;
            }
        }
        if u32::from(self.length) + u32::from(packet.encrypted_length())
            > u32::from(self.max_packet_length)
        {
            return false;
        }
        self.ecn_codepoint = ecn_codepoint;
        self.flow_label = flow_label;
        self.length += packet.encrypted_length();
        self.transmission_types[packet.encryption_level as usize] = packet.transmission_type;
        if packet.encryption_level == EncryptionLevel::ENCRYPTION_INITIAL {
            self.initial_packet = Some(copy_serialized_packet(packet, true));
            return true;
        }
        self.encrypted_buffers[packet.encryption_level as usize] = packet.encrypted_buffer.to_vec();
        true
    }

    /// Clear: no packet gathered.
    pub fn clear(&mut self) {
        *self = Self {
            max_packet_length_may_increase: self.max_packet_length_may_increase,
            ecn_codepoint: self.ecn_codepoint,
            flow_label: self.flow_label,
            ..Self::default()
        };
    }

    /// NeuterInitialPacket: the Initial packet dropped, as when the Initial keys are; the datagram cleared when it
    /// held nothing else. A length below the Initial packet's is a bug.
    pub fn neuter_initial_packet(&mut self) {
        let Some(initial_packet) = &self.initial_packet else {
            return;
        };
        let initial_length = initial_packet.encrypted_length();
        if self.length < initial_length {
            apiclient_check::dfail!(&format!(
                "length_: {}, is less than initial packet length: {initial_length}",
                self.length
            ));
            self.clear();
            return;
        }
        self.length -= initial_length;
        if self.length == 0 {
            self.clear();
            return;
        }
        self.transmission_types[EncryptionLevel::ENCRYPTION_INITIAL as usize] =
            TransmissionType::NOT_RETRANSMISSION;
        self.initial_packet = None;
    }

    /// CopyEncryptedBuffers: the packets but the Initial, in level order, copied to the start of `buffer`; their
    /// length, or None when one does not fit.
    pub fn copy_encrypted_buffers(&self, buffer: &mut [u8]) -> Option<usize> {
        let mut length_copied = 0;
        for packet in self
            .encrypted_buffers
            .iter()
            .filter(|packet| !packet.is_empty())
        {
            buffer
                .get_mut(length_copied..length_copied + packet.len())?
                .copy_from_slice(packet);
            length_copied += packet.len();
        }
        Some(length_copied)
    }

    /// ToString: the datagram's `serialized_length`, its padding and its packets' levels.
    pub fn to_string(&self, serialized_length: usize) -> String {
        let levels: Vec<&str> = LEVELS
            .iter()
            .filter(|&&level| self.contains_packet_of_encryption_level(level))
            .map(|&level| encryption_level_to_string(level))
            .collect();
        format!(
            "total_length: {serialized_length} padding_size: {} packets: {{{}}}",
            serialized_length - usize::from(self.length),
            levels.join(", ")
        )
    }

    pub fn contains_packet_of_encryption_level(&self, level: EncryptionLevel) -> bool {
        !self.encrypted_buffers[level as usize].is_empty()
            || (level == EncryptionLevel::ENCRYPTION_INITIAL && self.initial_packet.is_some())
    }

    /// TransmissionTypeOfPacket: asking of a level the datagram does not hold is a bug, NOT_RETRANSMISSION on the
    /// release arm.
    pub fn transmission_type_of_packet(&self, level: EncryptionLevel) -> TransmissionType {
        if !self.contains_packet_of_encryption_level(level) {
            apiclient_check::dfail!(&format!(
                "Coalesced packet does not contain packet of encryption level: {}",
                encryption_level_to_string(level)
            ));
            return TransmissionType::NOT_RETRANSMISSION;
        }
        self.transmission_types[level as usize]
    }

    pub fn number_of_packets(&self) -> usize {
        LEVELS
            .iter()
            .filter(|&&level| self.contains_packet_of_encryption_level(level))
            .count()
    }

    pub fn initial_packet(&self) -> Option<&SerializedPacket<'a>> {
        self.initial_packet.as_ref()
    }

    pub fn self_address(&self) -> &QuicSocketAddress {
        &self.self_address
    }

    pub fn peer_address(&self) -> &QuicSocketAddress {
        &self.peer_address
    }

    pub fn length(&self) -> QuicPacketLength {
        self.length
    }

    pub fn max_packet_length(&self) -> QuicPacketLength {
        self.max_packet_length
    }

    /// The length of each level's packet, 0 for none.
    pub fn packet_lengths(&self) -> Vec<usize> {
        LEVELS
            .iter()
            .map(|&level| match level {
                EncryptionLevel::ENCRYPTION_INITIAL => self
                    .initial_packet
                    .as_ref()
                    .map_or(0, |packet| usize::from(packet.encrypted_length())),
                _ => self.encrypted_buffers[level as usize].len(),
            })
            .collect()
    }

    pub fn ecn_codepoint(&self) -> QuicEcnCodepoint {
        self.ecn_codepoint
    }

    pub fn flow_label(&self) -> u32 {
        self.flow_label
    }

    pub fn allow_max_packet_length_to_increase(&mut self) {
        self.max_packet_length_may_increase = true;
    }
}
