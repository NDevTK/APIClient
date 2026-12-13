//! quiche/http2/core/http2_structures.cc at 0b2bc13f: the fixed-size structures of RFC 9113's frames, the
//! frame header (§4.1 Frame Format) and each frame's fixed fields, decoded by decoder/decode_http2_structures.
//!
//! Every structure is named Http2<X>Fields after the frame that always carries it, except the frame header;
//! HEADERS may also carry the PRIORITY frame's fields. Each states its encoded size through `Http2Structure`.

use std::fmt;

use super::http2_constants::{
    Http2ErrorCode, Http2FrameFlag, Http2FrameType, Http2SettingsParameter,
    http2_frame_flags_to_string, is_supported_http2_error_code,
    is_supported_http2_settings_parameter, stream_id_mask,
};

/// A fixed-size HTTP/2 structure: the number of octets its encoding occupies.
pub trait Http2Structure: Default {
    const ENCODED_SIZE: usize;
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Http2FrameHeader {
    /// The 24-bit length of the payload after the header, padding included. First field in the encoding.
    pub payload_length: u32,
    /// The 31-bit stream id; the reserved high bit is cleared by decoding. Fourth field in the encoding.
    pub stream_id: u32,
    /// Second field in the encoding.
    pub r#type: Http2FrameType,
    /// The flag bits, whose meaning depends on the type. Third field in the encoding.
    pub flags: u8,
}

impl Http2Structure for Http2FrameHeader {
    const ENCODED_SIZE: usize = 9;
}

impl Http2FrameHeader {
    pub fn new(payload_length: u32, r#type: Http2FrameType, flags: u8, stream_id: u32) -> Self {
        let v = Self {
            payload_length,
            stream_id,
            r#type,
            flags,
        };
        debug_assert!(
            payload_length < 1 << 24,
            "payload_length {payload_length} < 1 << 24: Payload Length is only a 24 bit field\n{v}"
        );
        v
    }

    /// Keeps the flags that are in `valid_flags` and clears the others.
    pub fn retain_flags(&mut self, valid_flags: u8) {
        self.flags &= valid_flags;
    }

    pub fn has_any_flags(&self, flag_mask: u8) -> bool {
        self.flags & flag_mask != 0
    }

    pub fn is_end_stream(&self) -> bool {
        debug_assert!(
            self.r#type == Http2FrameType::DATA || self.r#type == Http2FrameType::HEADERS,
            "END_STREAM is a flag of DATA and HEADERS only: {self}"
        );
        self.flags & Http2FrameFlag::END_STREAM != 0
    }

    pub fn is_ack(&self) -> bool {
        debug_assert!(
            self.r#type == Http2FrameType::SETTINGS || self.r#type == Http2FrameType::PING,
            "ACK is a flag of SETTINGS and PING only: {self}"
        );
        self.flags & Http2FrameFlag::ACK != 0
    }

    pub fn is_end_headers(&self) -> bool {
        debug_assert!(
            self.r#type == Http2FrameType::HEADERS
                || self.r#type == Http2FrameType::PUSH_PROMISE
                || self.r#type == Http2FrameType::CONTINUATION,
            "END_HEADERS is a flag of HEADERS, PUSH_PROMISE and CONTINUATION only: {self}"
        );
        self.flags & Http2FrameFlag::END_HEADERS != 0
    }

    pub fn is_padded(&self) -> bool {
        debug_assert!(
            self.r#type == Http2FrameType::DATA
                || self.r#type == Http2FrameType::HEADERS
                || self.r#type == Http2FrameType::PUSH_PROMISE,
            "PADDED is a flag of DATA, HEADERS and PUSH_PROMISE only: {self}"
        );
        self.flags & Http2FrameFlag::PADDED != 0
    }

    pub fn has_priority(&self) -> bool {
        debug_assert_eq!(
            self.r#type,
            Http2FrameType::HEADERS,
            "PRIORITY is a flag of HEADERS only: {self}"
        );
        self.flags & Http2FrameFlag::PRIORITY != 0
    }

    /// Whether the header's nine octets begin "HTTP/", as an HTTP/1 reply from a server that does not speak
    /// HTTP/2 would.
    pub fn is_probable_http_response(&self) -> bool {
        self.payload_length == 0x48_5454 && self.r#type.0 == b'P' && self.flags == b'/'
    }

    pub fn flags_to_string(&self) -> String {
        http2_frame_flags_to_string(self.r#type, self.flags)
    }
}

impl PartialEq for Http2FrameHeader {
    fn eq(&self, b: &Self) -> bool {
        self.payload_length == b.payload_length
            && self.stream_id == b.stream_id
            && self.r#type == b.r#type
            && self.flags == b.flags
    }
}

impl fmt::Display for Http2FrameHeader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "length={}, type={}, flags={}, stream={}",
            self.payload_length,
            self.r#type,
            self.flags_to_string(),
            self.stream_id
        )
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Http2PriorityFields {
    /// The 31-bit id of the stream this one depends on.
    pub stream_dependency: u32,
    /// 1 to 256, encoded as one octet holding the weight minus one.
    pub weight: u32,
    /// The high bit of the encoded stream dependency.
    pub is_exclusive: bool,
}

impl Http2Structure for Http2PriorityFields {
    const ENCODED_SIZE: usize = 5;
}

impl Http2PriorityFields {
    pub fn new(stream_dependency: u32, weight: u32, is_exclusive: bool) -> Self {
        let v = Self {
            stream_dependency,
            weight,
            is_exclusive,
        };
        // The high bit of the encoded dependency is the EXCLUSIVE flag, so the id cannot use it.
        debug_assert_eq!(
            stream_dependency,
            stream_dependency & stream_id_mask(),
            "Stream Dependency is only a 31-bit field.\n{v}"
        );
        debug_assert!(1 <= weight, "Weight is too small.");
        debug_assert!(weight <= 256, "Weight is too large.");
        v
    }
}

/// Equality as quiche defines it: the dependency and the weight, not the EXCLUSIVE flag.
impl PartialEq for Http2PriorityFields {
    fn eq(&self, b: &Self) -> bool {
        self.stream_dependency == b.stream_dependency && self.weight == b.weight
    }
}

impl fmt::Display for Http2PriorityFields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "E={}, stream={}, weight={}",
            self.is_exclusive, self.stream_dependency, self.weight
        )
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Http2RstStreamFields {
    pub error_code: Http2ErrorCode,
}

impl Http2Structure for Http2RstStreamFields {
    const ENCODED_SIZE: usize = 4;
}

impl Http2RstStreamFields {
    pub fn is_supported_error_code(&self) -> bool {
        is_supported_http2_error_code(self.error_code)
    }
}

impl fmt::Display for Http2RstStreamFields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "error_code={}", self.error_code)
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Http2SettingFields {
    pub parameter: Http2SettingsParameter,
    pub value: u32,
}

impl Http2Structure for Http2SettingFields {
    const ENCODED_SIZE: usize = 6;
}

impl Http2SettingFields {
    pub fn new(parameter: Http2SettingsParameter, value: u32) -> Self {
        Self { parameter, value }
    }

    pub fn is_supported_parameter(&self) -> bool {
        is_supported_http2_settings_parameter(self.parameter)
    }
}

impl fmt::Display for Http2SettingFields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "parameter={}, value={}", self.parameter, self.value)
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Http2PushPromiseFields {
    pub promised_stream_id: u32,
}

impl Http2Structure for Http2PushPromiseFields {
    const ENCODED_SIZE: usize = 4;
}

impl fmt::Display for Http2PushPromiseFields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "promised_stream_id={}", self.promised_stream_id)
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Http2PingFields {
    pub opaque_bytes: [u8; 8],
}

impl Http2Structure for Http2PingFields {
    const ENCODED_SIZE: usize = 8;
}

impl fmt::Display for Http2PingFields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("opaque_bytes=0x")?;
        self.opaque_bytes
            .iter()
            .try_for_each(|b| write!(f, "{b:02x}"))
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Http2GoAwayFields {
    pub last_stream_id: u32,
    pub error_code: Http2ErrorCode,
}

impl Http2Structure for Http2GoAwayFields {
    const ENCODED_SIZE: usize = 8;
}

impl Http2GoAwayFields {
    pub fn new(last_stream_id: u32, error_code: Http2ErrorCode) -> Self {
        Self {
            last_stream_id,
            error_code,
        }
    }

    pub fn is_supported_error_code(&self) -> bool {
        is_supported_http2_error_code(self.error_code)
    }
}

impl fmt::Display for Http2GoAwayFields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "last_stream_id={}, error_code={}",
            self.last_stream_id, self.error_code
        )
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Http2WindowUpdateFields {
    /// The 31-bit increase of the window; zero is a value the peer can send and the session refuses.
    pub window_size_increment: u32,
}

impl Http2Structure for Http2WindowUpdateFields {
    const ENCODED_SIZE: usize = 4;
}

impl fmt::Display for Http2WindowUpdateFields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "window_size_increment={}", self.window_size_increment)
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Http2AltSvcFields {
    /// The one fixed-size part of the ALTSVC payload (RFC 7838 §4 The ALTSVC HTTP/2 Frame).
    pub origin_length: u16,
}

impl Http2Structure for Http2AltSvcFields {
    const ENCODED_SIZE: usize = 2;
}

impl fmt::Display for Http2AltSvcFields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "origin_length={}", self.origin_length)
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Http2PriorityUpdateFields {
    /// The 31-bit id of the stream whose priority is updated (RFC 9218 §7.1 HTTP/2 PRIORITY_UPDATE Frame).
    pub prioritized_stream_id: u32,
}

impl Http2Structure for Http2PriorityUpdateFields {
    const ENCODED_SIZE: usize = 4;
}

impl Http2PriorityUpdateFields {
    pub fn new(prioritized_stream_id: u32) -> Self {
        Self {
            prioritized_stream_id,
        }
    }
}

impl fmt::Display for Http2PriorityUpdateFields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "prioritized_stream_id={}", self.prioritized_stream_id)
    }
}
