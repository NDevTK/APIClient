//! quiche/http2/core/http2_constants.cc at 0b2bc13f: the frame types, flags, error codes and SETTINGS parameters
//! of RFC 9113 (with RFC 7838's ALTSVC and RFC 9218's PRIORITY_UPDATE), and the names that format them.
//!
//! A frame type, error code or settings parameter is a newtype over its wire integer, as quiche's enum classes
//! are, so a value the peer sent that names nothing known is still representable and is refused by the
//! `is_supported_*` predicates rather than at decode.

use std::fmt;

pub const fn uint31_mask() -> u32 {
    0x7fff_ffff
}

pub const fn stream_id_mask() -> u32 {
    uint31_mask()
}

/// The frame type octet (RFC 9113 §4.1 Frame Format).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Http2FrameType(pub u8);

impl Http2FrameType {
    pub const DATA: Self = Self(0); // END_STREAM | PADDED
    pub const HEADERS: Self = Self(1); // END_STREAM | END_HEADERS | PADDED | PRIORITY
    pub const PRIORITY: Self = Self(2);
    pub const RST_STREAM: Self = Self(3);
    pub const SETTINGS: Self = Self(4); // ACK
    pub const PUSH_PROMISE: Self = Self(5); // END_HEADERS | PADDED
    pub const PING: Self = Self(6); // ACK
    pub const GOAWAY: Self = Self(7);
    pub const WINDOW_UPDATE: Self = Self(8);
    pub const CONTINUATION: Self = Self(9); // END_HEADERS
    pub const ALTSVC: Self = Self(10);
    pub const PRIORITY_UPDATE: Self = Self(16);
}

pub fn is_supported_http2_frame_type(v: u32) -> bool {
    v <= u32::from(Http2FrameType::ALTSVC.0) || v == u32::from(Http2FrameType::PRIORITY_UPDATE.0)
}

pub fn http2_frame_type_to_string(v: Http2FrameType) -> String {
    match v {
        Http2FrameType::DATA => "DATA".into(),
        Http2FrameType::HEADERS => "HEADERS".into(),
        Http2FrameType::PRIORITY => "PRIORITY".into(),
        Http2FrameType::RST_STREAM => "RST_STREAM".into(),
        Http2FrameType::SETTINGS => "SETTINGS".into(),
        Http2FrameType::PUSH_PROMISE => "PUSH_PROMISE".into(),
        Http2FrameType::PING => "PING".into(),
        Http2FrameType::GOAWAY => "GOAWAY".into(),
        Http2FrameType::WINDOW_UPDATE => "WINDOW_UPDATE".into(),
        Http2FrameType::CONTINUATION => "CONTINUATION".into(),
        Http2FrameType::ALTSVC => "ALTSVC".into(),
        Http2FrameType::PRIORITY_UPDATE => "PRIORITY_UPDATE".into(),
        Http2FrameType(other) => format!("UnknownFrameType({other})"),
    }
}

impl fmt::Display for Http2FrameType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&http2_frame_type_to_string(*self))
    }
}

/// The flag bits of the frame types that define them; each comment names those types.
pub struct Http2FrameFlag;

impl Http2FrameFlag {
    pub const END_STREAM: u8 = 0x01; // DATA, HEADERS
    pub const ACK: u8 = 0x01; // SETTINGS, PING
    pub const END_HEADERS: u8 = 0x04; // HEADERS, PUSH_PROMISE, CONTINUATION
    pub const PADDED: u8 = 0x08; // DATA, HEADERS, PUSH_PROMISE
    pub const PRIORITY: u8 = 0x20; // HEADERS
}

/// The flags `type` defines by name, then any other set bits as one hex value; empty when `flags` is 0.
pub fn http2_frame_flags_to_string(r#type: Http2FrameType, mut flags: u8) -> String {
    fn append_and_clear(s: &mut String, flags: &mut u8, v: &str, bit: u8) {
        if !s.is_empty() {
            s.push('|');
        }
        s.push_str(v);
        *flags ^= bit;
    }
    let mut s = String::new();
    if flags & 0x01 != 0 {
        if r#type == Http2FrameType::DATA || r#type == Http2FrameType::HEADERS {
            append_and_clear(&mut s, &mut flags, "END_STREAM", Http2FrameFlag::END_STREAM);
        } else if r#type == Http2FrameType::SETTINGS || r#type == Http2FrameType::PING {
            append_and_clear(&mut s, &mut flags, "ACK", Http2FrameFlag::ACK);
        }
    }
    if flags & 0x04 != 0
        && (r#type == Http2FrameType::HEADERS
            || r#type == Http2FrameType::PUSH_PROMISE
            || r#type == Http2FrameType::CONTINUATION)
    {
        append_and_clear(
            &mut s,
            &mut flags,
            "END_HEADERS",
            Http2FrameFlag::END_HEADERS,
        );
    }
    if flags & 0x08 != 0
        && (r#type == Http2FrameType::DATA
            || r#type == Http2FrameType::HEADERS
            || r#type == Http2FrameType::PUSH_PROMISE)
    {
        append_and_clear(&mut s, &mut flags, "PADDED", Http2FrameFlag::PADDED);
    }
    if flags & 0x20 != 0 && r#type == Http2FrameType::HEADERS {
        append_and_clear(&mut s, &mut flags, "PRIORITY", Http2FrameFlag::PRIORITY);
    }
    if flags != 0 {
        let rest = flags;
        append_and_clear(&mut s, &mut flags, &format!("0x{rest:02x}"), rest);
    }
    debug_assert_eq!(flags, 0, "every set flag bit of {type} is named", type = r#type);
    s
}

/// The error code of RST_STREAM and GOAWAY (RFC 9113 §7 Error Codes).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Http2ErrorCode(pub u32);

impl Http2ErrorCode {
    pub const HTTP2_NO_ERROR: Self = Self(0x0);
    pub const PROTOCOL_ERROR: Self = Self(0x1);
    pub const INTERNAL_ERROR: Self = Self(0x2);
    pub const FLOW_CONTROL_ERROR: Self = Self(0x3);
    pub const SETTINGS_TIMEOUT: Self = Self(0x4);
    pub const STREAM_CLOSED: Self = Self(0x5);
    pub const FRAME_SIZE_ERROR: Self = Self(0x6);
    pub const REFUSED_STREAM: Self = Self(0x7);
    pub const CANCEL: Self = Self(0x8);
    pub const COMPRESSION_ERROR: Self = Self(0x9);
    pub const CONNECT_ERROR: Self = Self(0xa);
    pub const ENHANCE_YOUR_CALM: Self = Self(0xb);
    pub const INADEQUATE_SECURITY: Self = Self(0xc);
    pub const HTTP_1_1_REQUIRED: Self = Self(0xd);
}

pub fn is_supported_http2_error_code(v: Http2ErrorCode) -> bool {
    v.0 <= Http2ErrorCode::HTTP_1_1_REQUIRED.0
}

pub fn http2_error_code_to_string(v: u32) -> String {
    match v {
        0x0 => "NO_ERROR".into(),
        0x1 => "PROTOCOL_ERROR".into(),
        0x2 => "INTERNAL_ERROR".into(),
        0x3 => "FLOW_CONTROL_ERROR".into(),
        0x4 => "SETTINGS_TIMEOUT".into(),
        0x5 => "STREAM_CLOSED".into(),
        0x6 => "FRAME_SIZE_ERROR".into(),
        0x7 => "REFUSED_STREAM".into(),
        0x8 => "CANCEL".into(),
        0x9 => "COMPRESSION_ERROR".into(),
        0xa => "CONNECT_ERROR".into(),
        0xb => "ENHANCE_YOUR_CALM".into(),
        0xc => "INADEQUATE_SECURITY".into(),
        0xd => "HTTP_1_1_REQUIRED".into(),
        _ => format!("UnknownErrorCode(0x{v:x})"),
    }
}

impl fmt::Display for Http2ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&http2_error_code_to_string(self.0))
    }
}

/// A SETTINGS parameter identifier (RFC 9113 §6.5.2 Defined Settings, without RFC 9113's own additions).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Http2SettingsParameter(pub u16);

impl Http2SettingsParameter {
    pub const HEADER_TABLE_SIZE: Self = Self(0x1);
    pub const ENABLE_PUSH: Self = Self(0x2);
    pub const MAX_CONCURRENT_STREAMS: Self = Self(0x3);
    pub const INITIAL_WINDOW_SIZE: Self = Self(0x4);
    pub const MAX_FRAME_SIZE: Self = Self(0x5);
    pub const MAX_HEADER_LIST_SIZE: Self = Self(0x6);
}

pub fn is_supported_http2_settings_parameter(v: Http2SettingsParameter) -> bool {
    0 < v.0 && v.0 <= Http2SettingsParameter::MAX_HEADER_LIST_SIZE.0
}

pub fn http2_settings_parameter_to_string(v: u32) -> String {
    match v {
        0x1 => "HEADER_TABLE_SIZE".into(),
        0x2 => "ENABLE_PUSH".into(),
        0x3 => "MAX_CONCURRENT_STREAMS".into(),
        0x4 => "INITIAL_WINDOW_SIZE".into(),
        0x5 => "MAX_FRAME_SIZE".into(),
        0x6 => "MAX_HEADER_LIST_SIZE".into(),
        _ => format!("UnknownSettingsParameter(0x{v:x})"),
    }
}

impl fmt::Display for Http2SettingsParameter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&http2_settings_parameter_to_string(u32::from(self.0)))
    }
}

/// The initial, minimum and maximum values RFC 9113 §6.5.2 gives the settings that have them.
pub struct Http2SettingsInfo;

impl Http2SettingsInfo {
    pub const fn default_header_table_size() -> u32 {
        4096
    }
    pub const fn default_enable_push() -> bool {
        true
    }
    pub const fn default_initial_window_size() -> u32 {
        65535
    }
    /// Also the largest connection and stream flow-control window.
    pub const fn maximum_window_size() -> u32 {
        uint31_mask()
    }
    pub const fn default_max_frame_size() -> u32 {
        16384
    }
    pub const fn minimum_max_frame_size() -> u32 {
        16384
    }
    pub const fn maximum_max_frame_size() -> u32 {
        (1 << 24) - 1
    }
}

/// The connection-specific header names RFC 9113 §8.2.2 Connection-Specific Header Fields refuses, and the
/// empty name, compared ignoring ASCII case.
pub struct InvalidHeaderSet(&'static [&'static str]);

impl InvalidHeaderSet {
    pub fn contains(&self, name: &str) -> bool {
        self.0.iter().any(|n| n.eq_ignore_ascii_case(name))
    }
}

const HTTP2_INVALID_HEADER_NAMES: &[&str] = &[
    "connection",
    "host",
    "keep-alive",
    "proxy-connection",
    "transfer-encoding",
    "",
];

pub fn get_invalid_http2_header_set() -> &'static InvalidHeaderSet {
    static SET: InvalidHeaderSet = InvalidHeaderSet(HTTP2_INVALID_HEADER_NAMES);
    &SET
}
