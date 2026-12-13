//! quiche/http2/hpack/huffman: HPACK's Huffman code (RFC 7541 §5.2 String Literal Representation, and Appendix B
//! Huffman Code).

pub mod hpack_huffman_decoder;
pub mod hpack_huffman_encoder;
pub mod huffman_spec_tables;

#[cfg(test)]
mod hpack_huffman_decoder_test;
#[cfg(test)]
mod hpack_huffman_encoder_test;
#[cfg(test)]
mod hpack_huffman_transcoder_test;
