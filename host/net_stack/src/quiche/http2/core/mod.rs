//! quiche/http2/core: the constants and fixed-size structures of HTTP/2 frames, and the Alt-Svc wire format.

pub mod http2_constants;
pub mod http2_structures;
pub mod spdy_alt_svc_wire_format;

#[cfg(test)]
mod http2_constants_test;
#[cfg(test)]
mod http2_structures_test;
#[cfg(test)]
mod spdy_alt_svc_wire_format_test;
