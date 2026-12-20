//! quiche/quic/core/frames/quic_ack_frame.cc at 0b2bc13f: ACK (RFC 9000 §19.3 ACK Frames) and the packet number
//! set it acknowledges.

use std::fmt;

use crate::quiche::quic::core::quic_interval::QuicInterval;
use crate::quiche::quic::core::quic_interval_set::QuicIntervalSet;
use crate::quiche::quic::core::quic_packet_number::QuicPacketNumber;
use crate::quiche::quic::core::quic_time::QuicTimeDelta;
use crate::quiche::quic::core::quic_types::{PacketTimeVector, QuicEcnCounts, QuicPacketCount};

/// A set of distinct packet numbers, used as a sliding window: old small numbers are removed and new large ones
/// added, with occasional random access.
#[derive(Clone, Default, PartialEq)]
pub struct PacketNumberQueue {
    packet_number_intervals: QuicIntervalSet<QuicPacketNumber>,
}

impl PacketNumberQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `packet_number`; an uninitialized one adds nothing.
    pub fn add(&mut self, packet_number: QuicPacketNumber) {
        if !packet_number.is_initialized() {
            return;
        }
        self.packet_number_intervals
            .add_optimized_for_append_range(packet_number, packet_number + 1);
    }

    /// Adds [lower, higher); nothing when either is uninitialized or higher is not above lower.
    pub fn add_range(&mut self, lower: QuicPacketNumber, higher: QuicPacketNumber) {
        if !lower.is_initialized() || !higher.is_initialized() || lower >= higher {
            return;
        }
        self.packet_number_intervals
            .add_optimized_for_append_range(lower, higher);
    }

    /// Removes the packet numbers below `higher`; whether any were removed.
    pub fn remove_up_to(&mut self, higher: QuicPacketNumber) -> bool {
        if !higher.is_initialized() || self.empty() {
            return false;
        }
        self.packet_number_intervals.trim_less_than(&higher)
    }

    /// Removes the smallest interval; the queue keeps at least one other.
    pub fn remove_smallest_interval(&mut self) {
        if self.packet_number_intervals.size() < 2 {
            apiclient_check::dfail!(if self.empty() {
                "No intervals to remove."
            } else {
                "Can't remove the last interval."
            });
        }
        self.packet_number_intervals.pop_front();
    }

    pub fn clear(&mut self) {
        self.packet_number_intervals.clear();
    }

    /// Whether `packet_number` is in the queue; never for an uninitialized one.
    pub fn contains(&self, packet_number: QuicPacketNumber) -> bool {
        if !packet_number.is_initialized() {
            return false;
        }
        self.packet_number_intervals.contains(&packet_number)
    }

    pub fn empty(&self) -> bool {
        self.packet_number_intervals.empty()
    }

    /// The smallest packet number; the queue is not empty.
    pub fn min(&self) -> QuicPacketNumber {
        debug_assert!(!self.empty(), "min of an empty PacketNumberQueue");
        *self.first_interval().min()
    }

    /// The largest packet number; the queue is not empty.
    pub fn max(&self) -> QuicPacketNumber {
        debug_assert!(!self.empty(), "max of an empty PacketNumberQueue");
        *self.last_interval().max() - 1
    }

    /// How many packet numbers the queue holds, counted interval by interval.
    pub fn num_packets_slow(&self) -> QuicPacketCount {
        self.packet_number_intervals
            .iter()
            .map(|i| i.length())
            .sum()
    }

    /// How many disjoint intervals the queue holds.
    pub fn num_intervals(&self) -> usize {
        self.packet_number_intervals.size()
    }

    /// The length of the last interval; the queue is not empty.
    pub fn last_interval_length(&self) -> QuicPacketCount {
        debug_assert!(
            !self.empty(),
            "last_interval_length of an empty PacketNumberQueue"
        );
        self.last_interval().length()
    }

    /// The intervals in ascending order; rev() walks them from the last.
    pub fn iter(&self) -> std::slice::Iter<'_, QuicInterval<QuicPacketNumber>> {
        self.packet_number_intervals.iter()
    }

    /// The first interval that holds `packet_number` or lies above it.
    pub fn lower_bound(
        &self,
        packet_number: QuicPacketNumber,
    ) -> Option<&QuicInterval<QuicPacketNumber>> {
        self.packet_number_intervals.lower_bound(&packet_number)
    }

    fn first_interval(&self) -> &QuicInterval<QuicPacketNumber> {
        self.packet_number_intervals
            .iter()
            .next()
            .expect("the queue is not empty")
    }

    fn last_interval(&self) -> &QuicInterval<QuicPacketNumber> {
        self.packet_number_intervals
            .iter()
            .next_back()
            .expect("the queue is not empty")
    }
}

impl<'a> IntoIterator for &'a PacketNumberQueue {
    type Item = &'a QuicInterval<QuicPacketNumber>;
    type IntoIter = std::slice::Iter<'a, QuicInterval<QuicPacketNumber>>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Each interval as "a" when it holds one packet and "a...b" otherwise, each followed by a space.
impl fmt::Display for PacketNumberQueue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for interval in self {
            debug_assert!(
                interval.min() < interval.max(),
                "Ack Range minimum ({}) not less than max ({})",
                interval.min(),
                interval.max()
            );
            if *interval.min() == *interval.max() - 1 {
                write!(f, "{} ", interval.min())?;
            } else {
                write!(f, "{}...{} ", interval.min(), *interval.max() - 1)?;
            }
        }
        Ok(())
    }
}

impl fmt::Debug for PacketNumberQueue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[derive(Clone, Debug)]
pub struct QuicAckFrame {
    /// The highest packet number observed from the peer; packets.max() whenever `packets` is not empty, which
    /// largest_acked checks.
    pub largest_acked: QuicPacketNumber,
    /// How long after the largest observed packet arrived this ack was sent.
    pub ack_delay_time: QuicTimeDelta,
    /// When packets arrived: outgoing ones in ascending time order, incoming ones in descending order.
    pub received_packet_times: PacketTimeVector,
    pub packets: PacketNumberQueue,
    pub ecn_counters: Option<QuicEcnCounts>,
}

impl Default for QuicAckFrame {
    fn default() -> Self {
        Self {
            largest_acked: QuicPacketNumber::default(),
            ack_delay_time: QuicTimeDelta::infinite(),
            received_packet_times: PacketTimeVector::new(),
            packets: PacketNumberQueue::new(),
            ecn_counters: None,
        }
    }
}

impl QuicAckFrame {
    /// Resets every field but the ECN counts, as quiche's Clear does.
    pub fn clear(&mut self) {
        self.largest_acked.clear();
        self.ack_delay_time = QuicTimeDelta::infinite();
        self.received_packet_times.clear();
        self.packets.clear();
    }
}

/// LargestAcked: the highest acked packet number observed from the peer; uninitialized when none was.
pub fn largest_acked(frame: &QuicAckFrame) -> QuicPacketNumber {
    debug_assert!(
        frame.packets.empty() || frame.packets.max() == frame.largest_acked,
        "largest_acked {} is not the packets' max",
        frame.largest_acked
    );
    frame.largest_acked
}

/// IsAwaitingPacket: whether `packet_number` is not acked yet and not below the peer's least awaited packet.
pub fn is_awaiting_packet(
    ack_frame: &QuicAckFrame,
    packet_number: QuicPacketNumber,
    peer_least_packet_awaiting_ack: QuicPacketNumber,
) -> bool {
    debug_assert!(packet_number.is_initialized());
    (!peer_least_packet_awaiting_ack.is_initialized()
        || packet_number >= peer_least_packet_awaiting_ack)
        && !ack_frame.packets.contains(packet_number)
}

impl fmt::Display for QuicAckFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{{ largest_acked: {}, ack_delay_time: {}, packets: [ {} ], received_packets: [ ",
            largest_acked(self),
            self.ack_delay_time.to_microseconds(),
            self.packets
        )?;
        for (packet_number, time) in &self.received_packet_times {
            write!(f, "{} at {} ", packet_number, time.to_debugging_value())?;
        }
        write!(
            f,
            " ], ecn_counters_populated: {}",
            u8::from(self.ecn_counters.is_some())
        )?;
        if let Some(ecn) = &self.ecn_counters {
            write!(
                f,
                ", ect_0_count: {}, ect_1_count: {}, ecn_ce_count: {}",
                ecn.ect0, ecn.ect1, ecn.ce
            )?;
        }
        writeln!(f, " }}")
    }
}
