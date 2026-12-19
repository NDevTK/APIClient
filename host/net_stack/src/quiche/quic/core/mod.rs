//! quiche/quic/core: the QUIC transport.

pub mod crypto;
pub mod quic_connection_id;
pub mod quic_data_reader;
pub mod quic_data_writer;
pub mod quic_packet_number;
pub mod quic_tag;

#[cfg(test)]
mod quic_connection_id_test;
#[cfg(test)]
mod quic_data_writer_test;
#[cfg(test)]
mod quic_packet_number_test;
#[cfg(test)]
mod quic_tag_test;
