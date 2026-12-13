//! quiche/http2/decoder/payload_decoders: one decoder per frame type, each decoding the payload after the
//! common frame header, given a buffer that does not extend beyond the payload.

pub mod altsvc_payload_decoder;
pub mod continuation_payload_decoder;
pub mod data_payload_decoder;
pub mod goaway_payload_decoder;
pub mod headers_payload_decoder;
pub mod ping_payload_decoder;
pub mod priority_payload_decoder;
pub mod priority_update_payload_decoder;
pub mod push_promise_payload_decoder;
pub mod rst_stream_payload_decoder;
pub mod settings_payload_decoder;
pub mod unknown_payload_decoder;
pub mod window_update_payload_decoder;

#[cfg(test)]
mod altsvc_payload_decoder_test;
#[cfg(test)]
mod continuation_payload_decoder_test;
#[cfg(test)]
mod data_payload_decoder_test;
#[cfg(test)]
mod goaway_payload_decoder_test;
#[cfg(test)]
mod headers_payload_decoder_test;
#[cfg(test)]
mod ping_payload_decoder_test;
#[cfg(test)]
mod priority_payload_decoder_test;
#[cfg(test)]
mod priority_update_payload_decoder_test;
#[cfg(test)]
mod push_promise_payload_decoder_test;
#[cfg(test)]
mod rst_stream_payload_decoder_test;
#[cfg(test)]
mod settings_payload_decoder_test;
#[cfg(test)]
mod unknown_payload_decoder_test;
#[cfg(test)]
mod window_update_payload_decoder_test;
