//! Chromium net/http/http_connection_info.h at 159.0.8154.112: the protocol a response came over, with Chrome's
//! numbering, which the reply reports.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum HttpConnectionInfo {
    #[default]
    Unknown = 0,
    Http1_1 = 1,
    Http2 = 4,
    Http0_9 = 8,
    Http1_0 = 9,
}

/// HttpConnectionInfoToString: the protocol's name, which ALPN's identifier is for the ones ALPN negotiates.
pub fn http_connection_info_to_string(connection_info: HttpConnectionInfo) -> &'static str {
    match connection_info {
        HttpConnectionInfo::Unknown => "unknown",
        HttpConnectionInfo::Http1_1 => "http/1.1",
        HttpConnectionInfo::Http2 => "h2",
        HttpConnectionInfo::Http0_9 => "http/0.9",
        HttpConnectionInfo::Http1_0 => "http/1.0",
    }
}
