//! Chromium //net/socket: the TLS client socket over a transport the network process hands it.

pub mod socket_bio_adapter;
pub mod socket_tag;
#[cfg(test)]
pub mod socket_test_util;
pub mod ssl_client_socket_impl;
pub mod stream_socket;
pub mod stream_socket_handle;
