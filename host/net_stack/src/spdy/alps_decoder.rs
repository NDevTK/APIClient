//! Chromium net/spdy/alps_decoder.cc at 155.0.8059.84: the HTTP/2 frames in the ALPS TLS extension's
//! extension_data, which carry the server's SETTINGS and its ACCEPT_CH entries. The connection preface is not in
//! the input, and the rule that the first frame is SETTINGS does not apply to ALPS data.
//!
//! Not ported: the Net.SpdySession.AlpsDecoderStatus.Bypassed histogram, whose value a malformed ACCEPT_CH
//! payload sets and which nothing else reads.

use crate::base::features;
use crate::quiche::http2::core::http2_constants::Http2FrameType;
use crate::quiche::http2::core::http2_frame_decoder_adapter::{
    ExtensionVisitorInterface, Http2DecoderAdapter, SpdyFramerError, SpdyFramerVisitorInterface,
    SpdyState,
};
use crate::quiche::http2::core::spdy_alt_svc_wire_format::AlternativeServiceVector;
use crate::quiche::http2::core::spdy_headers_handler_interface::SpdyHeadersHandlerInterface;
use crate::quiche::http2::core::spdy_no_op_visitor::SpdyNoOpVisitor;
use crate::quiche::http2::core::spdy_protocol::{
    AcceptChOriginValuePair, SettingsMap, SpdyErrorCode, SpdyFrameType, SpdyPingId, SpdySettingsId,
    SpdyStreamId,
};

/// AlpsDecoder::Error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    NoError = 0,
    /// A framing error the adapter detected.
    FramingError = 1,
    /// A frame type ALPS data may not carry.
    ForbiddenFrame = 2,
    /// The input does not end on a frame boundary.
    NotOnFrameBoundary = 3,
    SettingsWithAck = 4,
    /// ACCEPT_CH on a stream other than 0.
    AcceptChInvalidStream = 5,
    AcceptChWithFlags = 6,
}

/// AlpsDecoder::SettingsParser: the deframer's visitor, which collects SETTINGS and flags forbidden frames.
#[derive(Default)]
struct SettingsParser {
    forbidden_frame_received: bool,
    settings_ack_received: bool,
    settings_frame_count: i32,
    settings: SettingsMap,
    /// SpdyNoOpVisitor's part: the headers handler for a forbidden frame's header block.
    no_op: SpdyNoOpVisitor,
}

/// AlpsDecoder::AcceptChParser: the extension visitor, which parses ACCEPT_CH frames.
#[derive(Default)]
struct AcceptChParser {
    accept_ch: Vec<AcceptChOriginValuePair>,
    error: Option<Error>,
}

/// The deframer's visitor for one Decode: the settings parser, with the ACCEPT_CH parser as its extension
/// visitor.
struct Parsers<'a> {
    settings_parser: &'a mut SettingsParser,
    accept_ch_parser: &'a mut AcceptChParser,
}

pub struct AlpsDecoder {
    settings_parser: SettingsParser,
    accept_ch_parser: AcceptChParser,
    decoder_adapter: Http2DecoderAdapter,
}

impl Default for AlpsDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl AlpsDecoder {
    pub fn new() -> Self {
        Self {
            settings_parser: SettingsParser::default(),
            accept_ch_parser: AcceptChParser::default(),
            decoder_adapter: Http2DecoderAdapter::new(),
        }
    }

    /// Decode: decodes the whole extension_data, once. Frames other than SETTINGS and ACCEPT_CH are ignored once
    /// their framing is checked.
    #[must_use]
    pub fn decode(&mut self, data: &[u8]) -> Error {
        let mut parsers = Parsers {
            settings_parser: &mut self.settings_parser,
            accept_ch_parser: &mut self.accept_ch_parser,
        };
        self.decoder_adapter.process_input(data, &mut parsers);
        if self.decoder_adapter.has_error() {
            return Error::FramingError;
        }
        if self.settings_parser.forbidden_frame_received {
            return Error::ForbiddenFrame;
        }
        if self.settings_parser.settings_ack_received {
            return Error::SettingsWithAck;
        }
        if self.decoder_adapter.state() != SpdyState::SPDY_READY_FOR_FRAME {
            return Error::NotOnFrameBoundary;
        }
        self.accept_ch_parser.error.unwrap_or(Error::NoError)
    }

    /// The SETTINGS frames received.
    pub fn settings_frame_count(&self) -> i32 {
        self.settings_parser.settings_frame_count
    }

    /// GetSettings: the setting parameters decoded.
    pub fn get_settings(&self) -> &SettingsMap {
        &self.settings_parser.settings
    }

    /// GetAcceptCh: the origins and Accept-CH values decoded
    /// (draft-davidben-http-client-hint-reliability-02).
    pub fn get_accept_ch(&self) -> &[AcceptChOriginValuePair] {
        &self.accept_ch_parser.accept_ch
    }
}

/// Reads a 16-bit big-endian length and that many bytes from the front of `payload`.
fn read_uint16_prefixed<'a>(payload: &mut &'a [u8]) -> Option<&'a [u8]> {
    let (&[high, low], rest) = payload.split_first_chunk::<2>()?;
    let length = usize::from(u16::from_be_bytes([high, low]));
    if rest.len() < length {
        return None;
    }
    let (output, rest) = rest.split_at(length);
    *payload = rest;
    Some(output)
}

impl ExtensionVisitorInterface for AcceptChParser {
    /// Settings are read by the settings parser, which also sees an empty SETTINGS frame.
    fn on_setting(&mut self, _id: SpdySettingsId, _value: u32) {}

    fn on_frame_header(
        &mut self,
        stream_id: SpdyStreamId,
        _length: usize,
        frame_type: u8,
        flags: u8,
    ) -> bool {
        // Data after an error is ignored.
        if self.error.is_some() || !features::ALPS_PARSING {
            return false;
        }
        if frame_type != SpdyFrameType::ACCEPT_CH.0 || !features::ALPS_CLIENT_HINT_PARSING {
            return false;
        }
        if stream_id != 0 {
            self.error = Some(Error::AcceptChInvalidStream);
            return false;
        }
        if flags != 0 {
            self.error = Some(Error::AcceptChWithFlags);
            return false;
        }
        true
    }

    /// A malformed entry ends the frame's parse; the entries before it are kept.
    fn on_frame_payload(&mut self, data: &[u8]) {
        debug_assert!(self.error.is_none(), "a payload follows an accepted header");
        let mut payload = data;
        while !payload.is_empty() {
            let Some(origin) = read_uint16_prefixed(&mut payload) else {
                return;
            };
            let Some(value) = read_uint16_prefixed(&mut payload) else {
                return;
            };
            self.accept_ch.push(AcceptChOriginValuePair {
                origin: origin.to_vec(),
                value: value.to_vec(),
            });
        }
    }
}

impl SpdyFramerVisitorInterface for Parsers<'_> {
    /// Every frame type RFC 9113 defines but SETTINGS is forbidden in ALPS data.
    fn on_common_header(
        &mut self,
        _stream_id: SpdyStreamId,
        _length: usize,
        frame_type: u8,
        _flags: u8,
    ) {
        if [
            Http2FrameType::DATA,
            Http2FrameType::HEADERS,
            Http2FrameType::PRIORITY,
            Http2FrameType::RST_STREAM,
            Http2FrameType::PUSH_PROMISE,
            Http2FrameType::PING,
            Http2FrameType::GOAWAY,
            Http2FrameType::WINDOW_UPDATE,
            Http2FrameType::CONTINUATION,
        ]
        .iter()
        .any(|t| t.0 == frame_type)
        {
            self.settings_parser.forbidden_frame_received = true;
        }
    }

    fn on_settings(&mut self) {
        self.settings_parser.settings_frame_count += 1;
    }

    fn on_setting(&mut self, id: SpdySettingsId, value: u32) {
        self.settings_parser.settings.insert(id, value);
    }

    fn on_settings_ack(&mut self) {
        self.settings_parser.settings_ack_received = true;
    }

    fn extension_visitor(&mut self) -> Option<&mut dyn ExtensionVisitorInterface> {
        Some(self.accept_ch_parser)
    }

    // SpdyNoOpVisitor's: every other call is ignored.
    fn on_error(&mut self, _error: SpdyFramerError, _detailed_error: &str) {}
    fn on_header_frame_start(&mut self, _stream_id: SpdyStreamId) {}
    fn headers_handler(&mut self) -> &mut dyn SpdyHeadersHandlerInterface {
        &mut self.settings_parser.no_op
    }
    fn on_header_frame_end(&mut self, _stream_id: SpdyStreamId) {}
    fn on_data_frame_header(&mut self, _stream_id: SpdyStreamId, _length: usize, _fin: bool) {}
    fn on_stream_frame_data(&mut self, _stream_id: SpdyStreamId, _data: &[u8]) {}
    fn on_stream_end(&mut self, _stream_id: SpdyStreamId) {}
    fn on_stream_padding(&mut self, _stream_id: SpdyStreamId, _len: usize) {}
    fn on_rst_stream(&mut self, _stream_id: SpdyStreamId, _error_code: SpdyErrorCode) {}
    fn on_ping(&mut self, _unique_id: SpdyPingId, _is_ack: bool) {}
    fn on_settings_end(&mut self) {}
    fn on_go_away(&mut self, _last_accepted_stream_id: SpdyStreamId, _error_code: SpdyErrorCode) {}
    fn on_headers(
        &mut self,
        _stream_id: SpdyStreamId,
        _payload_length: usize,
        _has_priority: bool,
        _weight: i32,
        _parent_stream_id: SpdyStreamId,
        _exclusive: bool,
        _fin: bool,
        _end: bool,
    ) {
    }
    fn on_window_update(&mut self, _stream_id: SpdyStreamId, _delta_window_size: i32) {}
    fn on_push_promise(
        &mut self,
        _stream_id: SpdyStreamId,
        _promised_stream_id: SpdyStreamId,
        _end: bool,
    ) {
    }
    fn on_continuation(&mut self, _stream_id: SpdyStreamId, _payload_size: usize, _end: bool) {}
    fn on_alt_svc(
        &mut self,
        _stream_id: SpdyStreamId,
        _origin: &[u8],
        _altsvc_vector: &AlternativeServiceVector,
    ) {
    }
    fn on_priority(
        &mut self,
        _stream_id: SpdyStreamId,
        _parent_stream_id: SpdyStreamId,
        _weight: i32,
        _exclusive: bool,
    ) {
    }
    fn on_priority_update(
        &mut self,
        _prioritized_stream_id: SpdyStreamId,
        _priority_field_value: &[u8],
    ) {
    }
    fn on_unknown_frame(&mut self, _stream_id: SpdyStreamId, _frame_type: u8) -> bool {
        true
    }
    fn on_unknown_frame_start(
        &mut self,
        _stream_id: SpdyStreamId,
        _length: usize,
        _frame_type: u8,
        _flags: u8,
    ) {
    }
    fn on_unknown_frame_payload(&mut self, _stream_id: SpdyStreamId, _payload: &[u8]) {}
}
