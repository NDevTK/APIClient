//! Chromium net/http/http_network_session.cc at 159.0.8154.112: the HTTP/2 settings HttpNetworkSession gives its
//! SpdySessionPool, at HttpNetworkSessionParams' defaults, which Chrome's network service keeps where no field
//! trial or switch sets them (components/network_session_configurator's ConfigureHttp2Params and
//! ConfigureQuicParams).
//!
//! Not ported: the rest of HttpNetworkSession (its socket pools, stream factory and QUIC pool), which the network
//! process holds as its own objects.

use std::rc::Rc;

use crate::http::http_server_properties::HttpServerPropertiesWriter;
use crate::quic::quic_context::default_supported_quic_versions;
use crate::quiche::http2::core::spdy_protocol::{
    SETTINGS_ENABLE_PUSH, SETTINGS_HEADER_TABLE_SIZE, SETTINGS_INITIAL_WINDOW_SIZE,
    SETTINGS_MAX_HEADER_LIST_SIZE, SettingsMap,
};
use crate::spdy::spdy_session::{SPDY_SESSION_MAX_QUEUED_CAPPED_FRAMES, SpdySessionParams};

/// kSpdyMaxHeaderTableSize and kSpdyMaxHeaderListSize (http_network_session.h).
pub const SPDY_MAX_HEADER_TABLE_SIZE: u32 = 64 * 1024;
pub const SPDY_MAX_HEADER_LIST_SIZE: u32 = 256 * 1024;
/// kSpdySessionMaxRecvWindowSize: the connection's receive window, 15 MB.
pub const SPDY_SESSION_MAX_RECV_WINDOW_SIZE: i32 = 15 * 1024 * 1024;
/// kSpdyStreamMaxRecvWindowSize: each stream's receive window, 6 MB.
pub const SPDY_STREAM_MAX_RECV_WINDOW_SIZE: u32 = 6 * 1024 * 1024;
/// kSpdyDisablePush.
const SPDY_DISABLE_PUSH: u32 = 0;

/// AddDefaultHttp2Settings: push off, and the header table size, the initial window and the header list size
/// where `http2_settings` sets none.
pub fn add_default_http2_settings(mut http2_settings: SettingsMap) -> SettingsMap {
    http2_settings.insert(SETTINGS_ENABLE_PUSH, SPDY_DISABLE_PUSH);
    http2_settings
        .entry(SETTINGS_HEADER_TABLE_SIZE)
        .or_insert(SPDY_MAX_HEADER_TABLE_SIZE);
    http2_settings
        .entry(SETTINGS_INITIAL_WINDOW_SIZE)
        .or_insert(SPDY_STREAM_MAX_RECV_WINDOW_SIZE);
    http2_settings
        .entry(SETTINGS_MAX_HEADER_LIST_SIZE)
        .or_insert(SPDY_MAX_HEADER_LIST_SIZE);
    http2_settings
}

/// The SpdySessionPool members HttpNetworkSession's constructor sets from default HttpNetworkSessionParams, with
/// the pool's own enable_sending_initial_data_ (true), its sessions' learnt server properties written to
/// `http_server_properties`.
pub fn default_spdy_session_params(
    http_server_properties: Rc<dyn HttpServerPropertiesWriter>,
) -> SpdySessionParams {
    SpdySessionParams {
        enable_sending_initial_data: true,
        enable_ping_based_connection_checking: true,
        session_max_recv_window_size: SPDY_SESSION_MAX_RECV_WINDOW_SIZE,
        session_max_queued_capped_frames: SPDY_SESSION_MAX_QUEUED_CAPPED_FRAMES,
        initial_settings: add_default_http2_settings(SettingsMap::new()),
        enable_http2_settings_grease: false,
        greased_http2_frame: None,
        http2_end_stream_with_data_frame: false,
        enable_priority_update: false,
        http_server_properties,
        quic_supported_versions: default_supported_quic_versions(),
        is_http2_enabled: true,
        is_quic_enabled: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The SETTINGS a session built from the defaults sends, Chrome 155's in docs/net-stack-design.md §4 step 6's
    /// capture: 1:65536 2:0 4:6291456 6:262144.
    #[test]
    fn default_settings_are_chromes() {
        let settings = add_default_http2_settings(SettingsMap::new());
        assert_eq!(
            settings.into_iter().collect::<Vec<_>>(),
            [
                (SETTINGS_HEADER_TABLE_SIZE, 65536),
                (SETTINGS_ENABLE_PUSH, 0),
                (SETTINGS_INITIAL_WINDOW_SIZE, 6291456),
                (SETTINGS_MAX_HEADER_LIST_SIZE, 262144),
            ]
        );
    }
}
