//! quiche/http2/hpack: HPACK (RFC 7541), the header compression of HTTP/2.

pub mod decoder;
pub mod hpack_constants;
pub mod hpack_decoder_adapter;
pub mod hpack_encoder;
pub mod hpack_entry;
pub mod hpack_header_table;
pub mod hpack_output_stream;
pub mod hpack_static_table;
pub mod http2_hpack_constants;
pub mod huffman;
pub mod varint;

#[cfg(test)]
mod hpack_decoder_adapter_test;
#[cfg(test)]
mod hpack_encoder_test;
#[cfg(test)]
mod hpack_entry_test;
#[cfg(test)]
mod hpack_header_table_test;
#[cfg(test)]
mod hpack_output_stream_test;
#[cfg(test)]
mod hpack_round_trip_test;
#[cfg(test)]
mod hpack_static_table_test;
#[cfg(test)]
mod http2_hpack_constants_test;
