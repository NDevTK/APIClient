//! quiche/http2/core/spdy_protocol.cc at ac027f30: stream ids, SPDY/3 priorities and the HTTP/2 weights they map
//! to, the frame types, the pseudo-header names (RFC 9113 §8.3 HTTP Control Data) and SpdySerializedFrame; the
//! protocol's constants, flags, settings and error codes; and the frame IRs SpdyFramer serializes. quiche's
//! StreamPrecedence and WriteSchedulerType are not ported: neither the framer, the deframer nor net/spdy reads
//! them.

use std::collections::BTreeMap;

use super::spdy_alt_svc_wire_format::{
    AlternativeService, AlternativeServiceVector, SpdyAltSvcWireFormat,
};
use super::spdy_bitmasks::STREAM_ID_MASK;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;

/// A stream identifier, 31 bits on the wire (RFC 9113 §5.1.1 Stream Identifiers).
pub type SpdyStreamId = u32;

/// SpdyFrameType: a frame type octet, with the types quiche's framer knows named by their wire values (RFC 9113
/// §6 Frame Definitions, RFC 7838 §4 The ALTSVC HTTP/2 Frame, RFC 9218 §7 The PRIORITY_UPDATE Frame, and
/// ACCEPT_CH). Like quiche's enum class, it holds any octet, so an unknown frame keeps the type the peer sent.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SpdyFrameType(pub u8);

impl SpdyFrameType {
    pub const DATA: Self = Self(0x00);
    pub const HEADERS: Self = Self(0x01);
    pub const PRIORITY: Self = Self(0x02);
    pub const RST_STREAM: Self = Self(0x03);
    pub const SETTINGS: Self = Self(0x04);
    pub const PUSH_PROMISE: Self = Self(0x05);
    pub const PING: Self = Self(0x06);
    pub const GOAWAY: Self = Self(0x07);
    pub const WINDOW_UPDATE: Self = Self(0x08);
    pub const CONTINUATION: Self = Self(0x09);
    pub const ALTSVC: Self = Self(0x0a);
    pub const PRIORITY_UPDATE: Self = Self(0x10);
    pub const ACCEPT_CH: Self = Self(0x89);
}

/// IsDefinedFrameType: whether `frame_type_field` is one of the types SpdyFrameType names.
pub const fn is_defined_frame_type(frame_type_field: u8) -> bool {
    matches!(
        SpdyFrameType(frame_type_field),
        SpdyFrameType::DATA
            | SpdyFrameType::HEADERS
            | SpdyFrameType::PRIORITY
            | SpdyFrameType::RST_STREAM
            | SpdyFrameType::SETTINGS
            | SpdyFrameType::PUSH_PROMISE
            | SpdyFrameType::PING
            | SpdyFrameType::GOAWAY
            | SpdyFrameType::WINDOW_UPDATE
            | SpdyFrameType::CONTINUATION
            | SpdyFrameType::ALTSVC
            | SpdyFrameType::PRIORITY_UPDATE
            | SpdyFrameType::ACCEPT_CH
    )
}

/// A SPDY/3 priority, 0 (highest) to 7 (lowest).
pub type SpdyPriority = u8;

pub const V3_HIGHEST_PRIORITY: SpdyPriority = 0;
pub const V3_LOWEST_PRIORITY: SpdyPriority = 7;

/// HTTP/2 stream weights are 1 to 256 (RFC 7540 §5.3.2 Dependency Weighting).
pub const HTTP2_MIN_STREAM_WEIGHT: i32 = 1;
pub const HTTP2_MAX_STREAM_WEIGHT: i32 = 256;

/// ClampSpdy3Priority: `priority` clamped to [0, 7]. A priority past 7 is a bug in the caller (QUICHE_BUG).
pub fn clamp_spdy3_priority(priority: SpdyPriority) -> SpdyPriority {
    debug_assert!(
        priority <= V3_LOWEST_PRIORITY,
        "Invalid priority: {priority}"
    );
    priority.min(V3_LOWEST_PRIORITY)
}

/// ClampHttp2Weight: `weight` clamped to [1, 256]. A weight outside it is a bug in the caller (QUICHE_BUG).
pub fn clamp_http2_weight(weight: i32) -> i32 {
    debug_assert!(
        (HTTP2_MIN_STREAM_WEIGHT..=HTTP2_MAX_STREAM_WEIGHT).contains(&weight),
        "Invalid weight: {weight}"
    );
    weight.clamp(HTTP2_MIN_STREAM_WEIGHT, HTTP2_MAX_STREAM_WEIGHT)
}

/// The width of one SPDY/3 priority step on the HTTP/2 weight scale, in quiche's single-precision arithmetic.
const STEPS: f32 = 255.9 / 7.0;

/// Spdy3PriorityToHttp2Weight: priority 0 maps to weight 256 and priority 7 to weight 1.
pub fn spdy3_priority_to_http2_weight(priority: SpdyPriority) -> i32 {
    let priority = clamp_spdy3_priority(priority);
    (STEPS * (7.0 - f32::from(priority))) as i32 + 1
}

/// Http2WeightToSpdy3Priority: weight 1 maps to priority 7 and weight 256 to priority 0.
pub fn http2_weight_to_spdy3_priority(weight: i32) -> SpdyPriority {
    let weight = clamp_http2_weight(weight);
    (7.0 - (weight - 1) as f32 / STEPS) as SpdyPriority
}

/// The request pseudo-header fields (RFC 9113 §8.3.1 Request Pseudo-Header Fields, and :protocol from RFC 8441
/// §4 The Extended CONNECT Method).
pub const HTTP2_AUTHORITY_HEADER: &[u8] = b":authority";
pub const HTTP2_METHOD_HEADER: &[u8] = b":method";
pub const HTTP2_PATH_HEADER: &[u8] = b":path";
pub const HTTP2_SCHEME_HEADER: &[u8] = b":scheme";
pub const HTTP2_PROTOCOL_HEADER: &[u8] = b":protocol";

/// The response pseudo-header field (RFC 9113 §8.3.2 Response Pseudo-Header Fields).
pub const HTTP2_STATUS_HEADER: &[u8] = b":status";

/// SpdySerializedFrame: a frame as it goes on the wire, or, for SpdyBuffer, any bytes it holds. The default is
/// the empty frame.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SpdySerializedFrame {
    frame: Vec<u8>,
}

impl SpdySerializedFrame {
    /// Takes the frame's bytes; their length is the frame's size.
    pub fn new(frame: Vec<u8>) -> Self {
        Self { frame }
    }

    pub fn data(&self) -> &[u8] {
        &self.frame
    }

    pub fn size(&self) -> usize {
        self.frame.len()
    }
}

/// A SETTINGS parameter identifier, 16 bits on the wire (RFC 9113 §6.5.1 SETTINGS Format). Any value can arrive;
/// the SETTINGS_* constants name the ones quiche knows.
pub type SpdySettingsId = u16;

/// The stream identifier of frames that apply to the connection, for flow control among them.
pub const SESSION_FLOW_CONTROL_STREAM_ID: SpdyStreamId = 0;

/// 0 is not a valid stream identifier for any other purpose.
pub const INVALID_STREAM_ID: SpdyStreamId = 0;

pub const MAX_STREAM_ID: SpdyStreamId = 0x7fffffff;

/// The largest frame payload the protocol allows (RFC 9113 §4.2 Frame Size).
pub const SPDY_MAX_FRAME_SIZE_LIMIT: u32 = (1 << 24) - 1;

/// The initial SETTINGS_MAX_FRAME_SIZE (RFC 9113 §6.5.2 Defined Settings), the largest control frame payload this
/// framer accepts.
pub const HTTP2_DEFAULT_FRAME_PAYLOAD_LIMIT: u32 = 1 << 14;

/// The largest control frame the framer sends, header included. quiche chose this limit at the framing layer;
/// a larger header block continues in CONTINUATION frames.
pub const HTTP2_MAX_CONTROL_FRAME_SEND_SIZE: usize = HTTP2_DEFAULT_FRAME_PAYLOAD_LIMIT as usize - 1;

/// The octets of a frame header (RFC 9113 §4.1 Frame Format).
pub const FRAME_HEADER_SIZE: usize = 9;

/// The largest control frame this framer accepts, header included.
pub const HTTP2_DEFAULT_FRAME_SIZE_LIMIT: u32 =
    HTTP2_DEFAULT_FRAME_PAYLOAD_LIMIT + FRAME_HEADER_SIZE as u32;

/// The initial SETTINGS_MAX_HEADER_LIST_SIZE, unlimited.
pub const SPDY_INITIAL_HEADER_LIST_SIZE_LIMIT: u32 = 0xFFFFFFFF;

/// The largest flow-control window (RFC 9113 §6.9.1 The Flow-Control Window).
pub const SPDY_MAXIMUM_WINDOW_SIZE: i32 = 0x7FFFFFFF;

/// The most padding, in octets, one DATA, HEADERS or PUSH_PROMISE frame carries: the Pad Length octet and up to
/// 255 octets of padding.
pub const PADDING_SIZE_PER_FRAME: i32 = 256;

/// The client connection preface (RFC 9113 §3.4 HTTP/2 Connection Preface), sent first and followed by a SETTINGS
/// frame.
pub const HTTP2_CONNECTION_HEADER_PREFIX: &[u8; HTTP2_CONNECTION_HEADER_PREFIX_SIZE] =
    b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";
pub const HTTP2_CONNECTION_HEADER_PREFIX_SIZE: usize = 24;

// Flags of DATA frames (RFC 9113 §6.1 DATA).
pub const DATA_FLAG_NONE: u8 = 0x00;
pub const DATA_FLAG_FIN: u8 = 0x01;
pub const DATA_FLAG_PADDED: u8 = 0x08;

// Flags of control frames.
pub const CONTROL_FLAG_NONE: u8 = 0x00;
pub const CONTROL_FLAG_FIN: u8 = 0x01;

pub const PING_FLAG_ACK: u8 = 0x01;

// Flags of HEADERS, PUSH_PROMISE and CONTINUATION frames (RFC 9113 §6.2 HEADERS).
pub const HEADERS_FLAG_END_HEADERS: u8 = 0x04;
pub const HEADERS_FLAG_PADDED: u8 = 0x08;
pub const HEADERS_FLAG_PRIORITY: u8 = 0x20;

pub const PUSH_PROMISE_FLAG_END_PUSH_PROMISE: u8 = 0x04;
pub const PUSH_PROMISE_FLAG_PADDED: u8 = 0x08;

pub const SETTINGS_FLAG_ACK: u8 = 0x01;

// SpdyKnownSettingsId: the SETTINGS parameters quiche knows, by wire value (RFC 9113 §6.5.2 Defined Settings).
pub const SETTINGS_HEADER_TABLE_SIZE: SpdySettingsId = 0x1;
pub const SETTINGS_MIN: SpdySettingsId = SETTINGS_HEADER_TABLE_SIZE;
pub const SETTINGS_ENABLE_PUSH: SpdySettingsId = 0x2;
pub const SETTINGS_MAX_CONCURRENT_STREAMS: SpdySettingsId = 0x3;
pub const SETTINGS_INITIAL_WINDOW_SIZE: SpdySettingsId = 0x4;
pub const SETTINGS_MAX_FRAME_SIZE: SpdySettingsId = 0x5;
pub const SETTINGS_MAX_HEADER_LIST_SIZE: SpdySettingsId = 0x6;
/// RFC 8441 §3 The SETTINGS_ENABLE_CONNECT_PROTOCOL SETTINGS Parameter.
pub const SETTINGS_ENABLE_CONNECT_PROTOCOL: SpdySettingsId = 0x8;
/// RFC 9218 §2.1 Disabling RFC 7540 Stream Priorities.
pub const SETTINGS_DEPRECATE_HTTP2_PRIORITIES: SpdySettingsId = 0x9;
pub const SETTINGS_MAX: SpdySettingsId = SETTINGS_DEPRECATE_HTTP2_PRIORITIES;
/// An experimental setting that configures an alternative write scheduler.
pub const SETTINGS_EXPERIMENT_SCHEDULER: SpdySettingsId = 0xFF45;

pub type SettingsMap = BTreeMap<SpdySettingsId, u32>;

/// SpdyErrorCode: the HTTP/2 error codes (RFC 9113 §7 Error Codes). A peer's unknown code is read as
/// INTERNAL_ERROR (ParseErrorCode), so no other value is held.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u32)]
pub enum SpdyErrorCode {
    ERROR_CODE_NO_ERROR = 0x0,
    ERROR_CODE_PROTOCOL_ERROR = 0x1,
    ERROR_CODE_INTERNAL_ERROR = 0x2,
    ERROR_CODE_FLOW_CONTROL_ERROR = 0x3,
    ERROR_CODE_SETTINGS_TIMEOUT = 0x4,
    ERROR_CODE_STREAM_CLOSED = 0x5,
    ERROR_CODE_FRAME_SIZE_ERROR = 0x6,
    ERROR_CODE_REFUSED_STREAM = 0x7,
    ERROR_CODE_CANCEL = 0x8,
    ERROR_CODE_COMPRESSION_ERROR = 0x9,
    ERROR_CODE_CONNECT_ERROR = 0xa,
    ERROR_CODE_ENHANCE_YOUR_CALM = 0xb,
    ERROR_CODE_INADEQUATE_SECURITY = 0xc,
    ERROR_CODE_HTTP_1_1_REQUIRED = 0xd,
}

pub const ERROR_CODE_MAX: SpdyErrorCode = SpdyErrorCode::ERROR_CODE_HTTP_1_1_REQUIRED;

/// The root of the RFC 7540 stream dependency tree (RFC 7540 §5.3.1 Stream Dependencies).
pub const HTTP2_ROOT_STREAM_ID: SpdyStreamId = 0;

/// The HTTP/2 default stream weight (RFC 7540 §5.3.5 Default Priorities).
pub const HTTP2_DEFAULT_STREAM_WEIGHT: i32 = 16;

pub type SpdyPingId = u64;

/// ParseFrameType: the SpdyFrameType of a defined frame type octet. An undefined one is a bug in the caller,
/// which checks is_defined_frame_type first (QUICHE_BUG_IF).
pub fn parse_frame_type(frame_type_field: u8) -> SpdyFrameType {
    debug_assert!(
        is_defined_frame_type(frame_type_field),
        "Frame type not defined: {frame_type_field}"
    );
    SpdyFrameType(frame_type_field)
}

/// SerializeFrameType: the frame type's wire octet.
pub fn serialize_frame_type(frame_type: SpdyFrameType) -> u8 {
    frame_type.0
}

/// IsValidHTTP2FrameStreamId: false when the frame type is known to need a stream identifier and has none, or
/// to need none and has one (RFC 9113 §6 Frame Definitions). WINDOW_UPDATE and the extension types take either.
pub fn is_valid_http2_frame_stream_id(
    current_frame_stream_id: SpdyStreamId,
    frame_type_field: SpdyFrameType,
) -> bool {
    if current_frame_stream_id == 0 {
        !matches!(
            frame_type_field,
            SpdyFrameType::DATA
                | SpdyFrameType::HEADERS
                | SpdyFrameType::PRIORITY
                | SpdyFrameType::RST_STREAM
                | SpdyFrameType::CONTINUATION
                | SpdyFrameType::PUSH_PROMISE
        )
    } else {
        !matches!(
            frame_type_field,
            SpdyFrameType::GOAWAY | SpdyFrameType::SETTINGS | SpdyFrameType::PING
        )
    }
}

/// FrameTypeToString, for logs.
pub fn frame_type_to_string(frame_type: SpdyFrameType) -> &'static str {
    match frame_type {
        SpdyFrameType::DATA => "DATA",
        SpdyFrameType::RST_STREAM => "RST_STREAM",
        SpdyFrameType::SETTINGS => "SETTINGS",
        SpdyFrameType::PING => "PING",
        SpdyFrameType::GOAWAY => "GOAWAY",
        SpdyFrameType::HEADERS => "HEADERS",
        SpdyFrameType::WINDOW_UPDATE => "WINDOW_UPDATE",
        SpdyFrameType::PUSH_PROMISE => "PUSH_PROMISE",
        SpdyFrameType::CONTINUATION => "CONTINUATION",
        SpdyFrameType::PRIORITY => "PRIORITY",
        SpdyFrameType::ALTSVC => "ALTSVC",
        SpdyFrameType::PRIORITY_UPDATE => "PRIORITY_UPDATE",
        SpdyFrameType::ACCEPT_CH => "ACCEPT_CH",
        _ => "UNKNOWN_FRAME_TYPE",
    }
}

/// ParseSettingsId: the known setting `wire_setting_id` names, or None for one quiche does not know.
pub fn parse_settings_id(wire_setting_id: SpdySettingsId) -> Option<SpdySettingsId> {
    match wire_setting_id {
        SETTINGS_HEADER_TABLE_SIZE
        | SETTINGS_ENABLE_PUSH
        | SETTINGS_MAX_CONCURRENT_STREAMS
        | SETTINGS_INITIAL_WINDOW_SIZE
        | SETTINGS_MAX_FRAME_SIZE
        | SETTINGS_MAX_HEADER_LIST_SIZE
        | SETTINGS_ENABLE_CONNECT_PROTOCOL
        | SETTINGS_DEPRECATE_HTTP2_PRIORITIES
        | SETTINGS_EXPERIMENT_SCHEDULER => Some(wire_setting_id),
        _ => None,
    }
}

/// SettingsIdToString, for logs: a known setting's name, else SETTINGS_UNKNOWN_ and the id in lowercase hex.
pub fn settings_id_to_string(id: SpdySettingsId) -> String {
    match parse_settings_id(id) {
        Some(SETTINGS_HEADER_TABLE_SIZE) => "SETTINGS_HEADER_TABLE_SIZE".into(),
        Some(SETTINGS_ENABLE_PUSH) => "SETTINGS_ENABLE_PUSH".into(),
        Some(SETTINGS_MAX_CONCURRENT_STREAMS) => "SETTINGS_MAX_CONCURRENT_STREAMS".into(),
        Some(SETTINGS_INITIAL_WINDOW_SIZE) => "SETTINGS_INITIAL_WINDOW_SIZE".into(),
        Some(SETTINGS_MAX_FRAME_SIZE) => "SETTINGS_MAX_FRAME_SIZE".into(),
        Some(SETTINGS_MAX_HEADER_LIST_SIZE) => "SETTINGS_MAX_HEADER_LIST_SIZE".into(),
        Some(SETTINGS_ENABLE_CONNECT_PROTOCOL) => "SETTINGS_ENABLE_CONNECT_PROTOCOL".into(),
        Some(SETTINGS_DEPRECATE_HTTP2_PRIORITIES) => "SETTINGS_DEPRECATE_HTTP2_PRIORITIES".into(),
        Some(SETTINGS_EXPERIMENT_SCHEDULER) => "SETTINGS_EXPERIMENT_SCHEDULER".into(),
        Some(known) => {
            unreachable!("parse_settings_id answered {known:#x}, which this match does not name")
        }
        None => format!("SETTINGS_UNKNOWN_{id:x}"),
    }
}

/// ParseErrorCode: an unknown code is read as INTERNAL_ERROR, as RFC 9113 §7 Error Codes allows.
pub fn parse_error_code(wire_error_code: u32) -> SpdyErrorCode {
    use SpdyErrorCode::*;
    match wire_error_code {
        0x0 => ERROR_CODE_NO_ERROR,
        0x1 => ERROR_CODE_PROTOCOL_ERROR,
        0x2 => ERROR_CODE_INTERNAL_ERROR,
        0x3 => ERROR_CODE_FLOW_CONTROL_ERROR,
        0x4 => ERROR_CODE_SETTINGS_TIMEOUT,
        0x5 => ERROR_CODE_STREAM_CLOSED,
        0x6 => ERROR_CODE_FRAME_SIZE_ERROR,
        0x7 => ERROR_CODE_REFUSED_STREAM,
        0x8 => ERROR_CODE_CANCEL,
        0x9 => ERROR_CODE_COMPRESSION_ERROR,
        0xa => ERROR_CODE_CONNECT_ERROR,
        0xb => ERROR_CODE_ENHANCE_YOUR_CALM,
        0xc => ERROR_CODE_INADEQUATE_SECURITY,
        0xd => ERROR_CODE_HTTP_1_1_REQUIRED,
        _ => ERROR_CODE_INTERNAL_ERROR,
    }
}

/// ErrorCodeToString, for logs and net/spdy's GOAWAY descriptions.
pub fn error_code_to_string(error_code: SpdyErrorCode) -> &'static str {
    use SpdyErrorCode::*;
    match error_code {
        ERROR_CODE_NO_ERROR => "NO_ERROR",
        ERROR_CODE_PROTOCOL_ERROR => "PROTOCOL_ERROR",
        ERROR_CODE_INTERNAL_ERROR => "INTERNAL_ERROR",
        ERROR_CODE_FLOW_CONTROL_ERROR => "FLOW_CONTROL_ERROR",
        ERROR_CODE_SETTINGS_TIMEOUT => "SETTINGS_TIMEOUT",
        ERROR_CODE_STREAM_CLOSED => "STREAM_CLOSED",
        ERROR_CODE_FRAME_SIZE_ERROR => "FRAME_SIZE_ERROR",
        ERROR_CODE_REFUSED_STREAM => "REFUSED_STREAM",
        ERROR_CODE_CANCEL => "CANCEL",
        ERROR_CODE_COMPRESSION_ERROR => "COMPRESSION_ERROR",
        ERROR_CODE_CONNECT_ERROR => "CONNECT_ERROR",
        ERROR_CODE_ENHANCE_YOUR_CALM => "ENHANCE_YOUR_CALM",
        ERROR_CODE_INADEQUATE_SECURITY => "INADEQUATE_SECURITY",
        ERROR_CODE_HTTP_1_1_REQUIRED => "HTTP_1_1_REQUIRED",
    }
}

// The smallest size of each frame type, mandatory fields included, or the size of a fixed-size frame, in
// octets (RFC 9113 §6 Frame Definitions).
pub const FRAME_MINIMUM_SIZE: usize = FRAME_HEADER_SIZE;
pub const DATA_FRAME_MINIMUM_SIZE: usize = FRAME_HEADER_SIZE;
pub const HEADERS_FRAME_MINIMUM_SIZE: usize = FRAME_HEADER_SIZE;
/// Stream Dependency (4 octets) and Weight (1 octet).
pub const PRIORITY_FRAME_SIZE: usize = FRAME_HEADER_SIZE + 5;
/// Error Code (4 octets).
pub const RST_STREAM_FRAME_SIZE: usize = FRAME_HEADER_SIZE + 4;
pub const SETTINGS_FRAME_MINIMUM_SIZE: usize = FRAME_HEADER_SIZE;
pub const SETTINGS_ONE_SETTING_SIZE: usize = size_of::<u32>() + size_of::<SpdySettingsId>();
/// Promised Stream ID (4 octets).
pub const PUSH_PROMISE_FRAME_MINIMUM_SIZE: usize = FRAME_HEADER_SIZE + 4;
/// Opaque Data (8 octets).
pub const PING_FRAME_SIZE: usize = FRAME_HEADER_SIZE + 8;
/// Last-Stream-ID (4 octets) and Error Code (4 octets).
pub const GOAWAY_FRAME_MINIMUM_SIZE: usize = FRAME_HEADER_SIZE + 8;
/// Window Size Increment (4 octets).
pub const WINDOW_UPDATE_FRAME_SIZE: usize = FRAME_HEADER_SIZE + 4;
pub const CONTINUATION_FRAME_MINIMUM_SIZE: usize = FRAME_HEADER_SIZE;
/// Origin-Len (2 octets) (RFC 7838 §4 The ALTSVC HTTP/2 Frame).
pub const GET_ALT_SVC_FRAME_MINIMUM_SIZE: usize = FRAME_HEADER_SIZE + 2;
/// Prioritized Stream ID (4 octets) (RFC 9218 §7.1 HTTP/2 PRIORITY_UPDATE Frame).
pub const PRIORITY_UPDATE_FRAME_MINIMUM_SIZE: usize = FRAME_HEADER_SIZE + 4;
/// An ACCEPT_CH frame's payload may be empty.
pub const ACCEPT_CH_FRAME_MINIMUM_SIZE: usize = FRAME_HEADER_SIZE;
/// Each ACCEPT_CH entry's 16-bit origin length and 16-bit value length.
pub const ACCEPT_CH_FRAME_PER_ENTRY_OVERHEAD: usize = 4;

/// The largest frame, header included, a peer can configure.
pub const MAX_FRAME_SIZE_LIMIT: usize = SPDY_MAX_FRAME_SIZE_LIMIT as usize + FRAME_HEADER_SIZE;
/// The size of a header block size field.
pub const SIZE_OF_SIZE_FIELD: usize = size_of::<u32>();
/// The initial flow-control window of a stream and of the connection (RFC 9113 §6.9.2 Initial Flow-Control
/// Window Size).
pub const INITIAL_STREAM_WINDOW_SIZE: i32 = 64 * 1024 - 1;
pub const INITIAL_SESSION_WINDOW_SIZE: i32 = 64 * 1024 - 1;
/// An estimate of the HPACK overhead of one header field, no smaller than the actual overhead of a literal
/// field (RFC 7541 §6.2 Literal Header Field Representation): 1 octet of opcode, 2 of name length and 3 of value
/// length.
pub const PER_HEADER_HPACK_OVERHEAD: usize = 6;

/// GetNumberRequiredContinuationFrames: the CONTINUATION frames a HEADERS or PUSH_PROMISE frame of `size` octets
/// needs past the HTTP2_MAX_CONTROL_FRAME_SEND_SIZE its first frame holds.
pub fn get_number_required_continuation_frames(size: usize) -> usize {
    debug_assert!(
        size > HTTP2_MAX_CONTROL_FRAME_SEND_SIZE,
        "{size} fits one frame"
    );
    let overflow = size - HTTP2_MAX_CONTROL_FRAME_SEND_SIZE;
    let payload_size = HTTP2_MAX_CONTROL_FRAME_SEND_SIZE - CONTINUATION_FRAME_MINIMUM_SIZE;
    (overflow - 1) / payload_size + 1
}

/// SpdyFrameIR: a frame's intermediate representation, which SpdyFramer serializes.
pub trait SpdyFrameIR {
    /// Calls the visitor's method for this frame type.
    fn visit(&self, visitor: &mut dyn SpdyFrameVisitor);
    fn frame_type(&self) -> SpdyFrameType;
    fn stream_id(&self) -> SpdyStreamId;
    fn fin(&self) -> bool {
        false
    }
    /// An estimate of the serialized frame's size before compression; the same for an unchanged frame.
    fn size(&self) -> usize;
    /// The flow-control window the frame consumes on the wire.
    fn flow_control_window_consumed(&self) -> i32 {
        0
    }
}

/// A DATA frame (RFC 9113 §6.1 DATA).
pub struct SpdyDataIR {
    stream_id: SpdyStreamId,
    fin: bool,
    data: Vec<u8>,
    padded: bool,
    /// The padding's length, without the Pad Length octet.
    padding_payload_len: i32,
}

impl SpdyDataIR {
    pub fn new(stream_id: SpdyStreamId, data: impl Into<Vec<u8>>) -> Self {
        Self {
            stream_id,
            fin: false,
            data: data.into(),
            padded: false,
            padding_payload_len: 0,
        }
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn data_len(&self) -> usize {
        self.data.len()
    }

    pub fn padded(&self) -> bool {
        self.padded
    }

    pub fn padding_payload_len(&self) -> i32 {
        self.padding_payload_len
    }

    pub fn set_fin(&mut self, fin: bool) {
        self.fin = fin;
    }

    /// Pads the frame to `padding_len` octets, the Pad Length octet included.
    pub fn set_padding_len(&mut self, padding_len: i32) {
        debug_assert!(padding_len > 0, "padding_len is {padding_len}");
        debug_assert!(
            padding_len <= PADDING_SIZE_PER_FRAME,
            "padding_len is {padding_len}"
        );
        self.padded = true;
        self.padding_payload_len = padding_len - 1;
    }
}

impl SpdyFrameIR for SpdyDataIR {
    fn visit(&self, visitor: &mut dyn SpdyFrameVisitor) {
        visitor.visit_data(self)
    }
    fn frame_type(&self) -> SpdyFrameType {
        SpdyFrameType::DATA
    }
    fn stream_id(&self) -> SpdyStreamId {
        self.stream_id
    }
    fn fin(&self) -> bool {
        self.fin
    }
    fn size(&self) -> usize {
        FRAME_HEADER_SIZE + self.flow_controlled_len()
    }
    fn flow_control_window_consumed(&self) -> i32 {
        i32::try_from(self.flow_controlled_len())
            .expect("a DATA frame's payload is under 2^31 octets")
    }
}

impl SpdyDataIR {
    /// The payload's length: the data, and the Pad Length octet and padding when padded.
    fn flow_controlled_len(&self) -> usize {
        if self.padded {
            1 + self.padding_payload_len as usize + self.data.len()
        } else {
            self.data.len()
        }
    }
}

/// A RST_STREAM frame (RFC 9113 §6.4 RST_STREAM).
pub struct SpdyRstStreamIR {
    stream_id: SpdyStreamId,
    error_code: SpdyErrorCode,
}

impl SpdyRstStreamIR {
    pub fn new(stream_id: SpdyStreamId, error_code: SpdyErrorCode) -> Self {
        Self {
            stream_id,
            error_code,
        }
    }

    pub fn error_code(&self) -> SpdyErrorCode {
        self.error_code
    }

    pub fn set_error_code(&mut self, error_code: SpdyErrorCode) {
        self.error_code = error_code;
    }
}

impl SpdyFrameIR for SpdyRstStreamIR {
    fn visit(&self, visitor: &mut dyn SpdyFrameVisitor) {
        visitor.visit_rst_stream(self)
    }
    fn frame_type(&self) -> SpdyFrameType {
        SpdyFrameType::RST_STREAM
    }
    fn stream_id(&self) -> SpdyStreamId {
        self.stream_id
    }
    fn size(&self) -> usize {
        RST_STREAM_FRAME_SIZE
    }
}

/// A SETTINGS frame (RFC 9113 §6.5 SETTINGS), on stream 0.
#[derive(Default)]
pub struct SpdySettingsIR {
    values: SettingsMap,
    is_ack: bool,
}

impl SpdySettingsIR {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn values(&self) -> &SettingsMap {
        &self.values
    }

    /// Sets the parameter `id`, replacing an earlier value.
    pub fn add_setting(&mut self, id: SpdySettingsId, value: u32) {
        self.values.insert(id, value);
    }

    pub fn is_ack(&self) -> bool {
        self.is_ack
    }

    pub fn set_is_ack(&mut self, is_ack: bool) {
        self.is_ack = is_ack;
    }
}

impl SpdyFrameIR for SpdySettingsIR {
    fn visit(&self, visitor: &mut dyn SpdyFrameVisitor) {
        visitor.visit_settings(self)
    }
    fn frame_type(&self) -> SpdyFrameType {
        SpdyFrameType::SETTINGS
    }
    fn stream_id(&self) -> SpdyStreamId {
        0
    }
    fn size(&self) -> usize {
        FRAME_HEADER_SIZE + self.values.len() * SETTINGS_ONE_SETTING_SIZE
    }
}

/// A PING frame (RFC 9113 §6.7 PING), on stream 0.
pub struct SpdyPingIR {
    id: SpdyPingId,
    is_ack: bool,
}

impl SpdyPingIR {
    pub fn new(id: SpdyPingId) -> Self {
        Self { id, is_ack: false }
    }

    pub fn id(&self) -> SpdyPingId {
        self.id
    }

    pub fn is_ack(&self) -> bool {
        self.is_ack
    }

    pub fn set_is_ack(&mut self, is_ack: bool) {
        self.is_ack = is_ack;
    }
}

impl SpdyFrameIR for SpdyPingIR {
    fn visit(&self, visitor: &mut dyn SpdyFrameVisitor) {
        visitor.visit_ping(self)
    }
    fn frame_type(&self) -> SpdyFrameType {
        SpdyFrameType::PING
    }
    fn stream_id(&self) -> SpdyStreamId {
        0
    }
    fn size(&self) -> usize {
        PING_FRAME_SIZE
    }
}

/// A GOAWAY frame (RFC 9113 §6.8 GOAWAY), on stream 0, owning its debug data.
pub struct SpdyGoAwayIR {
    last_good_stream_id: SpdyStreamId,
    error_code: SpdyErrorCode,
    description: Vec<u8>,
}

impl SpdyGoAwayIR {
    pub fn new(
        last_good_stream_id: SpdyStreamId,
        error_code: SpdyErrorCode,
        description: impl Into<Vec<u8>>,
    ) -> Self {
        let mut goaway = Self {
            last_good_stream_id: 0,
            error_code,
            description: description.into(),
        };
        goaway.set_last_good_stream_id(last_good_stream_id);
        goaway
    }

    pub fn last_good_stream_id(&self) -> SpdyStreamId {
        self.last_good_stream_id
    }

    pub fn set_last_good_stream_id(&mut self, last_good_stream_id: SpdyStreamId) {
        debug_assert_eq!(
            last_good_stream_id & !STREAM_ID_MASK,
            0,
            "last_good_stream_id {last_good_stream_id:#x} has the reserved bit"
        );
        self.last_good_stream_id = last_good_stream_id;
    }

    pub fn error_code(&self) -> SpdyErrorCode {
        self.error_code
    }

    pub fn set_error_code(&mut self, error_code: SpdyErrorCode) {
        self.error_code = error_code;
    }

    pub fn description(&self) -> &[u8] {
        &self.description
    }
}

impl SpdyFrameIR for SpdyGoAwayIR {
    fn visit(&self, visitor: &mut dyn SpdyFrameVisitor) {
        visitor.visit_go_away(self)
    }
    fn frame_type(&self) -> SpdyFrameType {
        SpdyFrameType::GOAWAY
    }
    fn stream_id(&self) -> SpdyStreamId {
        0
    }
    fn size(&self) -> usize {
        GOAWAY_FRAME_MINIMUM_SIZE + self.description.len()
    }
}

/// A HEADERS frame (RFC 9113 §6.2 HEADERS), with its header block and, when has_priority, the RFC 7540
/// priority fields.
pub struct SpdyHeadersIR {
    stream_id: SpdyStreamId,
    fin: bool,
    header_block: HttpHeaderBlock,
    has_priority: bool,
    weight: i32,
    parent_stream_id: SpdyStreamId,
    exclusive: bool,
    padded: bool,
    padding_payload_len: i32,
}

impl SpdyHeadersIR {
    pub fn new(stream_id: SpdyStreamId) -> Self {
        Self::with_header_block(stream_id, HttpHeaderBlock::new())
    }

    pub fn with_header_block(stream_id: SpdyStreamId, header_block: HttpHeaderBlock) -> Self {
        Self {
            stream_id,
            fin: false,
            header_block,
            has_priority: false,
            weight: HTTP2_DEFAULT_STREAM_WEIGHT,
            parent_stream_id: 0,
            exclusive: false,
            padded: false,
            padding_payload_len: 0,
        }
    }

    pub fn set_fin(&mut self, fin: bool) {
        self.fin = fin;
    }

    pub fn header_block(&self) -> &HttpHeaderBlock {
        &self.header_block
    }

    pub fn set_header_block(&mut self, header_block: HttpHeaderBlock) {
        self.header_block = header_block;
    }

    pub fn set_header(&mut self, name: &[u8], value: &[u8]) {
        self.header_block.value_proxy(name).assign(value);
    }

    pub fn has_priority(&self) -> bool {
        self.has_priority
    }

    pub fn set_has_priority(&mut self, has_priority: bool) {
        self.has_priority = has_priority;
    }

    pub fn weight(&self) -> i32 {
        self.weight
    }

    pub fn set_weight(&mut self, weight: i32) {
        self.weight = weight;
    }

    pub fn parent_stream_id(&self) -> SpdyStreamId {
        self.parent_stream_id
    }

    pub fn set_parent_stream_id(&mut self, id: SpdyStreamId) {
        self.parent_stream_id = id;
    }

    pub fn exclusive(&self) -> bool {
        self.exclusive
    }

    pub fn set_exclusive(&mut self, exclusive: bool) {
        self.exclusive = exclusive;
    }

    pub fn padded(&self) -> bool {
        self.padded
    }

    pub fn padding_payload_len(&self) -> i32 {
        self.padding_payload_len
    }

    /// Pads the frame to `padding_len` octets, the Pad Length octet included.
    pub fn set_padding_len(&mut self, padding_len: i32) {
        debug_assert!(padding_len > 0, "padding_len is {padding_len}");
        debug_assert!(
            padding_len <= PADDING_SIZE_PER_FRAME,
            "padding_len is {padding_len}"
        );
        self.padded = true;
        self.padding_payload_len = padding_len - 1;
    }
}

impl SpdyFrameIR for SpdyHeadersIR {
    fn visit(&self, visitor: &mut dyn SpdyFrameVisitor) {
        visitor.visit_headers(self)
    }
    fn frame_type(&self) -> SpdyFrameType {
        SpdyFrameType::HEADERS
    }
    fn stream_id(&self) -> SpdyStreamId {
        self.stream_id
    }
    fn fin(&self) -> bool {
        self.fin
    }
    /// The size with no HPACK compression: each field's name and value and PER_HEADER_HPACK_OVERHEAD, plus the
    /// CONTINUATION frame headers that size needs.
    fn size(&self) -> usize {
        let mut size = HEADERS_FRAME_MINIMUM_SIZE;
        if self.padded {
            // The Pad Length octet.
            size += 1;
            size += self.padding_payload_len as usize;
        }
        if self.has_priority {
            size += 5;
        }
        size += self.header_block.total_bytes_used()
            + self.header_block.len() * PER_HEADER_HPACK_OVERHEAD;
        if size > HTTP2_MAX_CONTROL_FRAME_SEND_SIZE {
            size += get_number_required_continuation_frames(size) * CONTINUATION_FRAME_MINIMUM_SIZE;
        }
        size
    }
}

/// A WINDOW_UPDATE frame (RFC 9113 §6.9 WINDOW_UPDATE).
pub struct SpdyWindowUpdateIR {
    stream_id: SpdyStreamId,
    delta: i32,
}

impl SpdyWindowUpdateIR {
    pub fn new(stream_id: SpdyStreamId, delta: i32) -> Self {
        let mut window_update = Self {
            stream_id,
            delta: 0,
        };
        window_update.set_delta(delta);
        window_update
    }

    pub fn delta(&self) -> i32 {
        self.delta
    }

    pub fn set_delta(&mut self, delta: i32) {
        debug_assert!(delta >= 0, "delta is {delta}");
        self.delta = delta;
    }
}

impl SpdyFrameIR for SpdyWindowUpdateIR {
    fn visit(&self, visitor: &mut dyn SpdyFrameVisitor) {
        visitor.visit_window_update(self)
    }
    fn frame_type(&self) -> SpdyFrameType {
        SpdyFrameType::WINDOW_UPDATE
    }
    fn stream_id(&self) -> SpdyStreamId {
        self.stream_id
    }
    fn size(&self) -> usize {
        WINDOW_UPDATE_FRAME_SIZE
    }
}

/// A PUSH_PROMISE frame (RFC 9113 §6.6 PUSH_PROMISE).
pub struct SpdyPushPromiseIR {
    stream_id: SpdyStreamId,
    fin: bool,
    header_block: HttpHeaderBlock,
    promised_stream_id: SpdyStreamId,
    padded: bool,
    padding_payload_len: i32,
}

impl SpdyPushPromiseIR {
    pub fn new(stream_id: SpdyStreamId, promised_stream_id: SpdyStreamId) -> Self {
        Self::with_header_block(stream_id, promised_stream_id, HttpHeaderBlock::new())
    }

    pub fn with_header_block(
        stream_id: SpdyStreamId,
        promised_stream_id: SpdyStreamId,
        header_block: HttpHeaderBlock,
    ) -> Self {
        Self {
            stream_id,
            fin: false,
            header_block,
            promised_stream_id,
            padded: false,
            padding_payload_len: 0,
        }
    }

    pub fn set_fin(&mut self, fin: bool) {
        self.fin = fin;
    }

    pub fn header_block(&self) -> &HttpHeaderBlock {
        &self.header_block
    }

    pub fn set_header_block(&mut self, header_block: HttpHeaderBlock) {
        self.header_block = header_block;
    }

    pub fn set_header(&mut self, name: &[u8], value: &[u8]) {
        self.header_block.value_proxy(name).assign(value);
    }

    pub fn promised_stream_id(&self) -> SpdyStreamId {
        self.promised_stream_id
    }

    pub fn padded(&self) -> bool {
        self.padded
    }

    pub fn padding_payload_len(&self) -> i32 {
        self.padding_payload_len
    }

    /// Pads the frame to `padding_len` octets, the Pad Length octet included.
    pub fn set_padding_len(&mut self, padding_len: i32) {
        debug_assert!(padding_len > 0, "padding_len is {padding_len}");
        debug_assert!(
            padding_len <= PADDING_SIZE_PER_FRAME,
            "padding_len is {padding_len}"
        );
        self.padded = true;
        self.padding_payload_len = padding_len - 1;
    }
}

impl SpdyFrameIR for SpdyPushPromiseIR {
    fn visit(&self, visitor: &mut dyn SpdyFrameVisitor) {
        visitor.visit_push_promise(self)
    }
    fn frame_type(&self) -> SpdyFrameType {
        SpdyFrameType::PUSH_PROMISE
    }
    fn stream_id(&self) -> SpdyStreamId {
        self.stream_id
    }
    fn fin(&self) -> bool {
        self.fin
    }
    /// The size with the header block's bytes and no HPACK overhead, plus the CONTINUATION frame headers that
    /// size needs.
    fn size(&self) -> usize {
        let mut size = PUSH_PROMISE_FRAME_MINIMUM_SIZE;
        if self.padded {
            // The Pad Length octet.
            size += 1;
            size += self.padding_payload_len as usize;
        }
        size += self.header_block.total_bytes_used();
        if size > HTTP2_MAX_CONTROL_FRAME_SEND_SIZE {
            size += get_number_required_continuation_frames(size) * CONTINUATION_FRAME_MINIMUM_SIZE;
        }
        size
    }
}

/// A CONTINUATION frame (RFC 9113 §6.10 CONTINUATION) carrying an already encoded piece of a header block.
pub struct SpdyContinuationIR {
    stream_id: SpdyStreamId,
    encoding: Vec<u8>,
    end_headers: bool,
}

impl SpdyContinuationIR {
    pub fn new(stream_id: SpdyStreamId) -> Self {
        Self {
            stream_id,
            encoding: Vec::new(),
            end_headers: false,
        }
    }

    pub fn end_headers(&self) -> bool {
        self.end_headers
    }

    pub fn set_end_headers(&mut self, end_headers: bool) {
        self.end_headers = end_headers;
    }

    pub fn encoding(&self) -> &[u8] {
        &self.encoding
    }

    pub fn take_encoding(&mut self, encoding: Vec<u8>) {
        self.encoding = encoding;
    }
}

impl SpdyFrameIR for SpdyContinuationIR {
    fn visit(&self, visitor: &mut dyn SpdyFrameVisitor) {
        visitor.visit_continuation(self)
    }
    fn frame_type(&self) -> SpdyFrameType {
        SpdyFrameType::CONTINUATION
    }
    fn stream_id(&self) -> SpdyStreamId {
        self.stream_id
    }
    /// A CONTINUATION frame's size is counted in its HEADERS or PUSH_PROMISE frame's, so it has none of its
    /// own.
    fn size(&self) -> usize {
        debug_assert!(false, "size() is not asked of a CONTINUATION frame");
        0
    }
}

/// An ALTSVC frame (RFC 7838 §4 The ALTSVC HTTP/2 Frame).
pub struct SpdyAltSvcIR {
    stream_id: SpdyStreamId,
    origin: Vec<u8>,
    altsvc_vector: AlternativeServiceVector,
}

impl SpdyAltSvcIR {
    pub fn new(stream_id: SpdyStreamId) -> Self {
        Self {
            stream_id,
            origin: Vec::new(),
            altsvc_vector: AlternativeServiceVector::new(),
        }
    }

    pub fn origin(&self) -> &[u8] {
        &self.origin
    }

    pub fn altsvc_vector(&self) -> &AlternativeServiceVector {
        &self.altsvc_vector
    }

    pub fn set_origin(&mut self, origin: impl Into<Vec<u8>>) {
        self.origin = origin.into();
    }

    pub fn add_altsvc(&mut self, altsvc: AlternativeService) {
        self.altsvc_vector.push(altsvc);
    }
}

impl SpdyFrameIR for SpdyAltSvcIR {
    fn visit(&self, visitor: &mut dyn SpdyFrameVisitor) {
        visitor.visit_alt_svc(self)
    }
    fn frame_type(&self) -> SpdyFrameType {
        SpdyFrameType::ALTSVC
    }
    fn stream_id(&self) -> SpdyStreamId {
        self.stream_id
    }
    fn size(&self) -> usize {
        GET_ALT_SVC_FRAME_MINIMUM_SIZE
            + self.origin.len()
            + SpdyAltSvcWireFormat::serialize_header_field_value(&self.altsvc_vector).len()
    }
}

/// A PRIORITY frame (RFC 9113 §6.3 PRIORITY), with RFC 7540's priority fields.
pub struct SpdyPriorityIR {
    stream_id: SpdyStreamId,
    parent_stream_id: SpdyStreamId,
    weight: i32,
    exclusive: bool,
}

impl SpdyPriorityIR {
    pub fn new(
        stream_id: SpdyStreamId,
        parent_stream_id: SpdyStreamId,
        weight: i32,
        exclusive: bool,
    ) -> Self {
        Self {
            stream_id,
            parent_stream_id,
            weight,
            exclusive,
        }
    }

    pub fn parent_stream_id(&self) -> SpdyStreamId {
        self.parent_stream_id
    }

    pub fn weight(&self) -> i32 {
        self.weight
    }

    pub fn exclusive(&self) -> bool {
        self.exclusive
    }
}

impl SpdyFrameIR for SpdyPriorityIR {
    fn visit(&self, visitor: &mut dyn SpdyFrameVisitor) {
        visitor.visit_priority(self)
    }
    fn frame_type(&self) -> SpdyFrameType {
        SpdyFrameType::PRIORITY
    }
    fn stream_id(&self) -> SpdyStreamId {
        self.stream_id
    }
    fn size(&self) -> usize {
        PRIORITY_FRAME_SIZE
    }
}

/// A PRIORITY_UPDATE frame (RFC 9218 §7.1 HTTP/2 PRIORITY_UPDATE Frame).
pub struct SpdyPriorityUpdateIR {
    stream_id: SpdyStreamId,
    prioritized_stream_id: SpdyStreamId,
    priority_field_value: Vec<u8>,
}

impl SpdyPriorityUpdateIR {
    pub fn new(
        stream_id: SpdyStreamId,
        prioritized_stream_id: SpdyStreamId,
        priority_field_value: impl Into<Vec<u8>>,
    ) -> Self {
        Self {
            stream_id,
            prioritized_stream_id,
            priority_field_value: priority_field_value.into(),
        }
    }

    pub fn prioritized_stream_id(&self) -> SpdyStreamId {
        self.prioritized_stream_id
    }

    pub fn priority_field_value(&self) -> &[u8] {
        &self.priority_field_value
    }
}

impl SpdyFrameIR for SpdyPriorityUpdateIR {
    fn visit(&self, visitor: &mut dyn SpdyFrameVisitor) {
        visitor.visit_priority_update(self)
    }
    fn frame_type(&self) -> SpdyFrameType {
        SpdyFrameType::PRIORITY_UPDATE
    }
    fn stream_id(&self) -> SpdyStreamId {
        self.stream_id
    }
    fn size(&self) -> usize {
        PRIORITY_UPDATE_FRAME_MINIMUM_SIZE + self.priority_field_value.len()
    }
}

/// One origin and its Accept-CH value in an ACCEPT_CH frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcceptChOriginValuePair {
    pub origin: Vec<u8>,
    pub value: Vec<u8>,
}

/// An ACCEPT_CH frame, on stream 0.
pub struct SpdyAcceptChIR {
    entries: Vec<AcceptChOriginValuePair>,
}

impl SpdyAcceptChIR {
    pub fn new(entries: Vec<AcceptChOriginValuePair>) -> Self {
        Self { entries }
    }

    pub fn entries(&self) -> &[AcceptChOriginValuePair] {
        &self.entries
    }
}

impl SpdyFrameIR for SpdyAcceptChIR {
    fn visit(&self, visitor: &mut dyn SpdyFrameVisitor) {
        visitor.visit_accept_ch(self)
    }
    fn frame_type(&self) -> SpdyFrameType {
        SpdyFrameType::ACCEPT_CH
    }
    fn stream_id(&self) -> SpdyStreamId {
        0
    }
    fn size(&self) -> usize {
        ACCEPT_CH_FRAME_MINIMUM_SIZE
            + self
                .entries
                .iter()
                .map(|entry| {
                    entry.origin.len() + entry.value.len() + ACCEPT_CH_FRAME_PER_ENTRY_OVERHEAD
                })
                .sum::<usize>()
    }
}

/// A frame of any type, the unrecognized ones included, given as its header fields and payload.
pub struct SpdyUnknownIR {
    stream_id: SpdyStreamId,
    type_: u8,
    flags: u8,
    /// The Length field written, the payload's length unless a test sets it otherwise.
    length: usize,
    payload: Vec<u8>,
}

impl SpdyUnknownIR {
    pub fn new(stream_id: SpdyStreamId, type_: u8, flags: u8, payload: impl Into<Vec<u8>>) -> Self {
        let payload = payload.into();
        Self {
            stream_id,
            type_,
            flags,
            length: payload.len(),
            payload,
        }
    }

    pub fn type_(&self) -> u8 {
        self.type_
    }

    pub fn flags(&self) -> u8 {
        self.flags
    }

    pub fn length(&self) -> usize {
        self.length
    }

    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    /// quiche's protected set_length, which its framer test reaches through a subclass.
    #[cfg(test)]
    pub(crate) fn set_length(&mut self, length: usize) {
        self.length = length;
    }
}

impl SpdyFrameIR for SpdyUnknownIR {
    fn visit(&self, visitor: &mut dyn SpdyFrameVisitor) {
        visitor.visit_unknown(self)
    }
    fn frame_type(&self) -> SpdyFrameType {
        SpdyFrameType(self.type_)
    }
    fn stream_id(&self) -> SpdyStreamId {
        self.stream_id
    }
    fn size(&self) -> usize {
        FRAME_HEADER_SIZE + self.payload.len()
    }
    /// A frame of type DATA consumes its payload's length.
    fn flow_control_window_consumed(&self) -> i32 {
        if self.frame_type() == SpdyFrameType::DATA {
            i32::try_from(self.payload.len()).expect("a frame's payload is under 2^31 octets")
        } else {
            0
        }
    }
}

/// SpdyFrameVisitor: told the type of a SpdyFrameIR by its visit().
pub trait SpdyFrameVisitor {
    fn visit_rst_stream(&mut self, rst_stream: &SpdyRstStreamIR);
    fn visit_settings(&mut self, settings: &SpdySettingsIR);
    fn visit_ping(&mut self, ping: &SpdyPingIR);
    fn visit_go_away(&mut self, goaway: &SpdyGoAwayIR);
    fn visit_headers(&mut self, headers: &SpdyHeadersIR);
    fn visit_window_update(&mut self, window_update: &SpdyWindowUpdateIR);
    fn visit_push_promise(&mut self, push_promise: &SpdyPushPromiseIR);
    fn visit_continuation(&mut self, continuation: &SpdyContinuationIR);
    fn visit_alt_svc(&mut self, altsvc: &SpdyAltSvcIR);
    fn visit_priority(&mut self, priority: &SpdyPriorityIR);
    fn visit_data(&mut self, data: &SpdyDataIR);
    fn visit_priority_update(&mut self, priority_update: &SpdyPriorityUpdateIR);
    fn visit_accept_ch(&mut self, accept_ch: &SpdyAcceptChIR);
    fn visit_unknown(&mut self, _unknown: &SpdyUnknownIR) {}
}

/// SpdyFramerDebugVisitorInterface: told the sizes of the frames the framer serializes and the deframer reads.
pub trait SpdyFramerDebugVisitorInterface {
    /// A frame was serialized: `payload_len` is the header list's uncompressed size, `frame_len` the frame's.
    fn on_send_compressed_frame(
        &mut self,
        _stream_id: SpdyStreamId,
        _frame_type: SpdyFrameType,
        _payload_len: usize,
        _frame_len: usize,
    ) {
    }

    /// A frame's header block was read: `frame_len` is its compressed size.
    fn on_receive_compressed_frame(
        &mut self,
        _stream_id: SpdyStreamId,
        _frame_type: SpdyFrameType,
        _frame_len: usize,
    ) {
    }
}

/// The octets of a Pad Length field.
const PAD_LENGTH_FIELD_SIZE: usize = 1;

/// GetHeaderFrameSizeSansBlock: a HEADERS frame's size without its header block.
pub fn get_header_frame_size_sans_block(header_ir: &SpdyHeadersIR) -> usize {
    let mut min_size = FRAME_HEADER_SIZE;
    if header_ir.padded() {
        min_size += PAD_LENGTH_FIELD_SIZE;
        min_size += header_ir.padding_payload_len() as usize;
    }
    if header_ir.has_priority() {
        min_size += 5;
    }
    min_size
}

/// GetPushPromiseFrameSizeSansBlock: a PUSH_PROMISE frame's size without its header block.
pub fn get_push_promise_frame_size_sans_block(push_promise_ir: &SpdyPushPromiseIR) -> usize {
    let mut min_size = PUSH_PROMISE_FRAME_MINIMUM_SIZE;
    if push_promise_ir.padded() {
        min_size += PAD_LENGTH_FIELD_SIZE;
        min_size += push_promise_ir.padding_payload_len() as usize;
    }
    min_size
}
