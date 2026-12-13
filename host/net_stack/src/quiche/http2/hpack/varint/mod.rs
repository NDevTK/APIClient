//! quiche/http2/hpack/varint: HPACK's prefixed integers (RFC 7541 §5.1 Integer Representation).

pub mod hpack_varint_decoder;
pub mod hpack_varint_encoder;

#[cfg(test)]
mod hpack_varint_decoder_test;
#[cfg(test)]
mod hpack_varint_encoder_test;
#[cfg(test)]
mod hpack_varint_round_trip_test;
