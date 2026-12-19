//! quiche/http2/core: the constants and fixed-size structures of HTTP/2 frames, the Alt-Svc wire format, and the
//! interface that accepts decoded field blocks.

pub mod http2_constants;
pub mod http2_structures;
pub mod recording_headers_handler;
pub mod spdy_alt_svc_wire_format;
pub mod spdy_headers_handler_interface;

#[cfg(test)]
mod http2_constants_test;
#[cfg(test)]
mod http2_structures_test;
#[cfg(test)]
mod spdy_alt_svc_wire_format_test;
