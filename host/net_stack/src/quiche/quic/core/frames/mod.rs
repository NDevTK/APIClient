//! quiche/quic/core/frames: the QUIC frames, as Chrome's client builds and reads them under RFCv1.
//! quic_inlined_frame.h has no counterpart: QuicFrame is an enum, whose discriminant is the frame's type.

pub mod quic_ack_frame;
pub mod quic_ack_frequency_frame;
pub mod quic_blocked_frame;
pub mod quic_connection_close_frame;
pub mod quic_crypto_frame;
pub mod quic_datagram_frame;
pub mod quic_frame;
pub mod quic_handshake_done_frame;
pub mod quic_immediate_ack_frame;
pub mod quic_max_streams_frame;
pub mod quic_mtu_discovery_frame;
pub mod quic_new_connection_id_frame;
pub mod quic_new_token_frame;
pub mod quic_padding_frame;
pub mod quic_path_challenge_frame;
pub mod quic_path_response_frame;
pub mod quic_ping_frame;
pub mod quic_reset_stream_at_frame;
pub mod quic_retire_connection_id_frame;
pub mod quic_rst_stream_frame;
pub mod quic_stop_sending_frame;
pub mod quic_stream_frame;
pub mod quic_streams_blocked_frame;
pub mod quic_window_update_frame;

#[cfg(test)]
mod quic_frames_test;

/// absl::BytesToHexString: two lowercase hex digits per byte.
fn bytes_to_hex_string(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
