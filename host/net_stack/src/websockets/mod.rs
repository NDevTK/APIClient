//! Chromium //net/websockets at 159.0.8154.112: the WebSocket protocol (RFC 6455, and RFC 7692's
//! permessage-deflate) over a connection of the pool's. `websocket_stream`'s request runs the opening handshake as
//! an HTTP transaction, and the channel it ends in carries the messages; the network process holds both
//! (net_process/src/websocket.rs).

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub mod websocket_basic_handshake_stream;
pub mod websocket_basic_stream;
pub mod websocket_channel;
pub mod websocket_chunk_assembler;
pub mod websocket_deflate_parameters;
pub mod websocket_deflate_stream;
pub mod websocket_deflater;
pub mod websocket_errors;
pub mod websocket_extension;
pub mod websocket_extension_parser;
pub mod websocket_frame;
pub mod websocket_frame_parser;
pub mod websocket_handshake_stream_base;
pub mod websocket_http2_handshake_stream;
pub mod websocket_inflater;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub mod websocket_stream;

#[cfg(test)]
mod websocket_unittest;
