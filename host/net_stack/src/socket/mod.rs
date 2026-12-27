//! Chromium //net/socket: the TCP and UDP client sockets over a connection the zone handed a network process, the
//! transport pool over those connections, and the TLS client socket and the SOCKS5 tunnel over a transport.

pub mod client_socket_factory;
pub mod datagram_client_socket;
pub mod socket_bio_adapter;
pub mod socket_pool_additional_capacity;
pub mod socket_tag;
#[cfg(test)]
pub mod socket_test_util;
pub mod socks5_client_socket;
#[cfg(test)]
mod socks5_client_socket_unittest;
pub mod ssl_client_socket_impl;
pub mod stream_socket;
pub mod stream_socket_handle;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub mod tcp_client_socket;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub mod tcp_socket;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod tcp_socket_posix;
#[cfg(windows)]
pub mod tcp_socket_win;
pub mod transport_client_socket;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub mod transport_client_socket_pool;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod udp_socket_posix;
