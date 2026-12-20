//! quiche/quic/core: the QUIC transport and HTTP/3's shared types.

pub mod crypto;
pub mod frames;
pub mod http;
pub mod quic_bandwidth;
pub mod quic_clock;
pub mod quic_coalesced_packet;
pub mod quic_connection_id;
pub mod quic_constants;
pub mod quic_data_reader;
pub mod quic_data_writer;
pub mod quic_error_codes;
pub mod quic_framer;
pub mod quic_interval;
pub mod quic_interval_set;
pub mod quic_packet_number;
pub mod quic_packets;
pub mod quic_server_id;
pub mod quic_stream_frame_data_producer;
pub mod quic_stream_priority;
pub mod quic_tag;
pub mod quic_time;
pub mod quic_types;
pub mod quic_utils;
pub mod quic_versions;

#[cfg(test)]
mod quic_bandwidth_test;
#[cfg(test)]
mod quic_coalesced_packet_test;
#[cfg(test)]
mod quic_connection_id_test;
#[cfg(test)]
mod quic_data_writer_test;
#[cfg(test)]
mod quic_error_codes_test;
#[cfg(test)]
mod quic_framer_test;
#[cfg(test)]
mod quic_interval_set_test;
#[cfg(test)]
mod quic_interval_test;
#[cfg(test)]
mod quic_packet_number_test;
#[cfg(test)]
mod quic_packets_test;
#[cfg(test)]
mod quic_server_id_test;
#[cfg(test)]
mod quic_stream_priority_test;
#[cfg(test)]
mod quic_tag_test;
#[cfg(test)]
mod quic_time_test;
#[cfg(test)]
mod quic_types_test;
#[cfg(test)]
mod quic_versions_test;
