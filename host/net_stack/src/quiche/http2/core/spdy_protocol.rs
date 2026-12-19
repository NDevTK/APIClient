//! quiche/http2/core/spdy_protocol.cc at 0b2bc13f: stream ids, SPDY/3 priorities and the HTTP/2 weights they map
//! to, the frame types, the pseudo-header names (RFC 9113 §8.3 HTTP Control Data) and SpdySerializedFrame.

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
