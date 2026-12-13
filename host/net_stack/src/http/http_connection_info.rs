//! Chromium net/http/http_connection_info.h at 155.0.8059.84: the protocol a response came over, with Chrome's
//! numbering, which the reply reports.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum HttpConnectionInfo {
    #[default]
    Unknown = 0,
    Http1_1 = 1,
    Http0_9 = 8,
    Http1_0 = 9,
}
