//! quiche/http2/decoder: reading HTTP/2 frames from bytes.

pub mod decode_buffer;
pub mod decode_http2_structures;
pub mod decode_status;
pub mod frame_decoder_state;
pub mod http2_frame_decoder;
pub mod http2_frame_decoder_listener;
pub mod http2_structure_decoder;
pub mod payload_decoders;

#[cfg(test)]
mod decode_buffer_test;
#[cfg(test)]
mod decode_http2_structures_test;
#[cfg(test)]
mod http2_frame_decoder_test;
#[cfg(test)]
mod http2_structure_decoder_remaining_payload_test;
#[cfg(test)]
mod http2_structure_decoder_test;
