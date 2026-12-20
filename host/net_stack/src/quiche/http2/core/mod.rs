//! quiche/http2/core: the constants and fixed-size structures of HTTP/2 frames, spdy_protocol's types and frame
//! IRs, the Alt-Svc wire format, the frame builder and the framer that serializes frames, the adapter that
//! deframes them, and the interface that accepts decoded field blocks.

pub mod http2_constants;
pub mod http2_frame_decoder_adapter;
pub mod http2_structures;
pub mod recording_headers_handler;
pub mod spdy_alt_svc_wire_format;
pub mod spdy_bitmasks;
pub mod spdy_frame_builder;
pub mod spdy_framer;
pub mod spdy_headers_handler_interface;
pub mod spdy_no_op_visitor;
pub mod spdy_protocol;

#[cfg(test)]
mod http2_constants_test;
#[cfg(test)]
mod http2_structures_test;
#[cfg(test)]
mod spdy_alt_svc_wire_format_test;
#[cfg(test)]
mod spdy_frame_builder_test;
#[cfg(test)]
mod spdy_framer_test;
#[cfg(test)]
mod spdy_protocol_test;
