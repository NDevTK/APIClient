//! quiche/http2/core/http2_frame_decoder_adapter.cc at 0b2bc13f: SpdyFramer's deframing interface over
//! Http2FrameDecoder. It decodes frames (RFC 9113 §4 HTTP Frames) and their HPACK blocks, checks what the frame
//! decoder leaves unchecked (stream ids, CONTINUATION order, DATA flags), and reports each frame to a
//! SpdyFramerVisitorInterface.
//!
//! The visitor is borrowed by each process_input call and names the extension and debug visitors, which quiche's
//! adapter keeps from set_extension_visitor and set_debug_visitor. So a visitor cannot reach the adapter during a
//! call: stop_processing is called between calls. In error, the adapter ignores the rest of the decoder's calls,
//! as quiche's does by swapping in the no-op listener.
//!
//! on_frame_header refuses each frame type's wrong stream ids and an unexpected type before any other call for
//! the frame, so the per-frame calls assert those facts where quiche tests them again; only PRIORITY_UPDATE's
//! stream ids are theirs to check.

use super::http2_constants::{
    Http2ErrorCode, Http2FrameFlag, Http2FrameType, is_supported_http2_frame_type,
};
use super::http2_structures::{
    Http2FrameHeader, Http2GoAwayFields, Http2PingFields, Http2PriorityFields,
    Http2PriorityUpdateFields, Http2PushPromiseFields, Http2SettingFields, Http2Structure,
};
use super::spdy_alt_svc_wire_format::{AlternativeServiceVector, SpdyAltSvcWireFormat};
use super::spdy_headers_handler_interface::SpdyHeadersHandlerInterface;
use super::spdy_protocol::{
    HTTP2_DEFAULT_FRAME_PAYLOAD_LIMIT, SpdyErrorCode, SpdyFramerDebugVisitorInterface, SpdyPingId,
    SpdySettingsId, SpdyStreamId, is_valid_http2_frame_stream_id, parse_error_code,
    parse_frame_type, parse_settings_id,
};
use crate::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use crate::quiche::http2::decoder::decode_status::DecodeStatus;
use crate::quiche::http2::decoder::http2_frame_decoder::Http2FrameDecoder;
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;
use crate::quiche::http2::hpack::decoder::hpack_decoding_error::HpackDecodingError;
use crate::quiche::http2::hpack::hpack_decoder_adapter::HpackDecoderAdapter;

/// Http2DecoderAdapter::SpdyState, the states SpdyFramer had. The adapter enters ERROR, READY_FOR_FRAME,
/// READING_COMMON_HEADER, CONTROL_FRAME_PAYLOAD, READ_DATA_FRAME_PADDING_LENGTH, CONSUME_PADDING and
/// FORWARD_STREAM_FRAME; the rest keep their numbers, which state_to_string reads.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpdyState {
    SPDY_ERROR,
    /// Ready for the next frame.
    SPDY_READY_FOR_FRAME,
    SPDY_FRAME_COMPLETE,
    SPDY_READING_COMMON_HEADER,
    SPDY_CONTROL_FRAME_PAYLOAD,
    SPDY_READ_DATA_FRAME_PADDING_LENGTH,
    SPDY_CONSUME_PADDING,
    SPDY_IGNORE_REMAINING_PAYLOAD,
    SPDY_FORWARD_STREAM_FRAME,
    SPDY_CONTROL_FRAME_BEFORE_HEADER_BLOCK,
    SPDY_CONTROL_FRAME_HEADER_BLOCK,
    SPDY_GOAWAY_FRAME_PAYLOAD,
    SPDY_SETTINGS_FRAME_HEADER,
    SPDY_SETTINGS_FRAME_PAYLOAD,
    SPDY_ALTSVC_FRAME_PAYLOAD,
    SPDY_EXTENSION_FRAME_PAYLOAD,
}

/// Http2DecoderAdapter::SpdyFramerError: why decoding stopped. The HPACK ones mirror HpackDecodingError.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpdyFramerError {
    SPDY_NO_ERROR,
    /// A stream id a frame type does not allow.
    SPDY_INVALID_STREAM_ID,
    /// A malformed control frame.
    SPDY_INVALID_CONTROL_FRAME,
    /// A control frame's payload past the maximum frame size.
    SPDY_CONTROL_PAYLOAD_TOO_LARGE,
    SPDY_DECOMPRESS_FAILURE,
    /// A HEADERS or DATA frame's padding is longer than its payload.
    SPDY_INVALID_PADDING,
    SPDY_INVALID_DATA_FRAME_FLAGS,
    /// A frame out of order: a frame other than CONTINUATION inside a header block, or a stray CONTINUATION.
    SPDY_UNEXPECTED_FRAME,
    /// The framer was used incorrectly.
    SPDY_INTERNAL_FRAMER_ERROR,
    /// A control frame of a size its type does not allow.
    SPDY_INVALID_CONTROL_FRAME_SIZE,
    /// A DATA frame's payload past the maximum frame size.
    SPDY_OVERSIZED_PAYLOAD,
    SPDY_HPACK_INDEX_VARINT_ERROR,
    SPDY_HPACK_NAME_LENGTH_VARINT_ERROR,
    SPDY_HPACK_VALUE_LENGTH_VARINT_ERROR,
    SPDY_HPACK_NAME_TOO_LONG,
    SPDY_HPACK_VALUE_TOO_LONG,
    SPDY_HPACK_NAME_HUFFMAN_ERROR,
    SPDY_HPACK_VALUE_HUFFMAN_ERROR,
    SPDY_HPACK_MISSING_DYNAMIC_TABLE_SIZE_UPDATE,
    SPDY_HPACK_INVALID_INDEX,
    SPDY_HPACK_INVALID_NAME_INDEX,
    SPDY_HPACK_DYNAMIC_TABLE_SIZE_UPDATE_NOT_ALLOWED,
    SPDY_HPACK_INITIAL_DYNAMIC_TABLE_SIZE_UPDATE_IS_ABOVE_LOW_WATER_MARK,
    SPDY_HPACK_DYNAMIC_TABLE_SIZE_UPDATE_IS_ABOVE_ACKNOWLEDGED_SETTING,
    SPDY_HPACK_TRUNCATED_BLOCK,
    SPDY_HPACK_FRAGMENT_TOO_LONG,
    SPDY_HPACK_COMPRESSED_HEADER_SIZE_EXCEEDS_LIMIT,
    /// The visitor no longer wishes to receive events for this connection.
    SPDY_STOP_PROCESSING,
    /// Past the last error.
    LAST_ERROR,
}

/// The visitor the adapter reports decoded frames to. A frame that carries a header block (HEADERS,
/// PUSH_PROMISE) is reported with on_headers or on_push_promise; then on_header_frame_start, after which the
/// block's fields go to headers_handler, whose block ends before on_header_frame_end.
pub trait SpdyFramerVisitorInterface {
    /// Decoding stopped for `error`.
    fn on_error(&mut self, error: SpdyFramerError, detailed_error: &str);

    /// A frame's common header, before it is checked.
    fn on_common_header(
        &mut self,
        _stream_id: SpdyStreamId,
        _length: usize,
        _frame_type: u8,
        _flags: u8,
    ) {
    }

    /// A DATA frame's header: `length` counts its payload and padding, `fin` is its END_STREAM flag. Its payload
    /// follows in on_stream_frame_data.
    fn on_data_frame_header(&mut self, stream_id: SpdyStreamId, length: usize, fin: bool);

    fn on_stream_frame_data(&mut self, stream_id: SpdyStreamId, data: &[u8]);

    /// The peer has finished sending on the stream.
    fn on_stream_end(&mut self, stream_id: SpdyStreamId);

    /// A DATA frame's Pad Length field.
    fn on_stream_pad_length(&mut self, _stream_id: SpdyStreamId, _value: usize) {}

    /// `len` octets of a DATA frame's padding, the Pad Length field not among them.
    fn on_stream_padding(&mut self, stream_id: SpdyStreamId, len: usize);

    /// A header block for `stream_id` begins: the visitor picks the handler headers_handler returns until
    /// on_header_frame_end.
    fn on_header_frame_start(&mut self, stream_id: SpdyStreamId);

    /// The handler on_header_frame_start picked, which receives the block. quiche's OnHeaderFrameStart returns
    /// it; the port asks for it at each fragment, since the adapter does not keep the visitor.
    fn headers_handler(&mut self) -> &mut dyn SpdyHeadersHandlerInterface;

    /// The header block ended and decoded.
    fn on_header_frame_end(&mut self, stream_id: SpdyStreamId);

    fn on_rst_stream(&mut self, stream_id: SpdyStreamId, error_code: SpdyErrorCode);

    /// A SETTINGS frame without ACK begins.
    fn on_settings(&mut self) {}

    /// One parameter of a SETTINGS frame; `id` need not be one RFC 9113 defines.
    fn on_setting(&mut self, id: SpdySettingsId, value: u32);

    /// A SETTINGS frame with ACK.
    fn on_settings_ack(&mut self) {}

    /// A SETTINGS frame without ACK ended.
    fn on_settings_end(&mut self);

    fn on_ping(&mut self, unique_id: SpdyPingId, is_ack: bool);

    /// A GOAWAY frame's fixed fields; its debug data follows in on_go_away_frame_data.
    fn on_go_away(&mut self, last_accepted_stream_id: SpdyStreamId, error_code: SpdyErrorCode);

    /// A HEADERS frame: `payload_length` counts its block fragment and padding. Without priority, `weight` and
    /// `parent_stream_id` are 0 and `exclusive` false; `end` is its END_HEADERS flag.
    #[allow(clippy::too_many_arguments)]
    fn on_headers(
        &mut self,
        stream_id: SpdyStreamId,
        payload_length: usize,
        has_priority: bool,
        weight: i32,
        parent_stream_id: SpdyStreamId,
        exclusive: bool,
        fin: bool,
        end: bool,
    );

    fn on_window_update(&mut self, stream_id: SpdyStreamId, delta_window_size: i32);

    /// A chunk of a GOAWAY frame's debug data; an empty one ends it. The adapter ignores the result, which says
    /// whether the visitor accepted the chunk.
    fn on_go_away_frame_data(&mut self, _goaway_data: &[u8]) -> bool {
        true
    }

    /// A PUSH_PROMISE frame; `end` is its END_HEADERS flag.
    fn on_push_promise(
        &mut self,
        stream_id: SpdyStreamId,
        promised_stream_id: SpdyStreamId,
        end: bool,
    );

    /// A CONTINUATION frame; `end` is its END_HEADERS flag.
    fn on_continuation(&mut self, stream_id: SpdyStreamId, payload_length: usize, end: bool);

    /// An ALTSVC frame whose value parsed (RFC 7838 §4 The ALTSVC HTTP/2 Frame). Ignoring a frame whose origin
    /// is wrong for its stream is the visitor's job.
    fn on_alt_svc(
        &mut self,
        _stream_id: SpdyStreamId,
        _origin: &[u8],
        _altsvc_vector: &AlternativeServiceVector,
    ) {
    }

    /// A PRIORITY frame; `weight` is 1 to 256.
    fn on_priority(
        &mut self,
        stream_id: SpdyStreamId,
        parent_stream_id: SpdyStreamId,
        weight: i32,
        exclusive: bool,
    );

    /// A PRIORITY_UPDATE frame on stream 0 (RFC 9218 §7.1 HTTP/2 PRIORITY_UPDATE Frame).
    fn on_priority_update(
        &mut self,
        prioritized_stream_id: SpdyStreamId,
        priority_field_value: &[u8],
    );

    /// A frame of a type the decoder does not know, when no extension visitor takes it: true when the stream
    /// id is valid, so the frame is skipped; false refuses it.
    fn on_unknown_frame(&mut self, stream_id: SpdyStreamId, frame_type: u8) -> bool;

    /// The header of a frame of a type the decoder does not know; its payload follows in
    /// on_unknown_frame_payload, in non-empty chunks.
    fn on_unknown_frame_start(
        &mut self,
        stream_id: SpdyStreamId,
        length: usize,
        frame_type: u8,
        flags: u8,
    );

    fn on_unknown_frame_payload(&mut self, stream_id: SpdyStreamId, payload: &[u8]);

    /// quiche's set_extension_visitor: what also receives unknown frames and settings, or None.
    fn extension_visitor(&mut self) -> Option<&mut dyn ExtensionVisitorInterface> {
        None
    }

    /// quiche's set_debug_visitor: what is told each header block frame's size, or None.
    fn debug_visitor(&mut self) -> Option<&mut dyn SpdyFramerDebugVisitorInterface> {
        None
    }
}

/// Receives the settings and frame types the decoder does not know.
pub trait ExtensionVisitorInterface {
    fn on_setting(&mut self, id: SpdySettingsId, value: u32);

    /// A frame of a type the decoder does not know; true takes its payload, which follows in on_frame_payload.
    fn on_frame_header(
        &mut self,
        stream_id: SpdyStreamId,
        length: usize,
        frame_type: u8,
        flags: u8,
    ) -> bool;

    fn on_frame_payload(&mut self, data: &[u8]);
}

fn is_paddable(frame_type: Http2FrameType) -> bool {
    frame_type == Http2FrameType::DATA
        || frame_type == Http2FrameType::HEADERS
        || frame_type == Http2FrameType::PUSH_PROMISE
}

fn to_spdy_ping_id(ping: &Http2PingFields) -> SpdyPingId {
    u64::from_be_bytes(ping.opaque_bytes)
}

fn hpack_decoding_error_to_spdy_framer_error(error: HpackDecodingError) -> SpdyFramerError {
    match error {
        HpackDecodingError::Ok => SpdyFramerError::SPDY_NO_ERROR,
        HpackDecodingError::IndexVarintError => SpdyFramerError::SPDY_HPACK_INDEX_VARINT_ERROR,
        HpackDecodingError::NameLengthVarintError => {
            SpdyFramerError::SPDY_HPACK_NAME_LENGTH_VARINT_ERROR
        }
        HpackDecodingError::ValueLengthVarintError => {
            SpdyFramerError::SPDY_HPACK_VALUE_LENGTH_VARINT_ERROR
        }
        HpackDecodingError::NameTooLong => SpdyFramerError::SPDY_HPACK_NAME_TOO_LONG,
        HpackDecodingError::ValueTooLong => SpdyFramerError::SPDY_HPACK_VALUE_TOO_LONG,
        HpackDecodingError::NameHuffmanError => SpdyFramerError::SPDY_HPACK_NAME_HUFFMAN_ERROR,
        HpackDecodingError::ValueHuffmanError => SpdyFramerError::SPDY_HPACK_VALUE_HUFFMAN_ERROR,
        HpackDecodingError::MissingDynamicTableSizeUpdate => {
            SpdyFramerError::SPDY_HPACK_MISSING_DYNAMIC_TABLE_SIZE_UPDATE
        }
        HpackDecodingError::InvalidIndex => SpdyFramerError::SPDY_HPACK_INVALID_INDEX,
        HpackDecodingError::InvalidNameIndex => SpdyFramerError::SPDY_HPACK_INVALID_NAME_INDEX,
        HpackDecodingError::DynamicTableSizeUpdateNotAllowed => {
            SpdyFramerError::SPDY_HPACK_DYNAMIC_TABLE_SIZE_UPDATE_NOT_ALLOWED
        }
        HpackDecodingError::InitialDynamicTableSizeUpdateIsAboveLowWaterMark => {
            SpdyFramerError::SPDY_HPACK_INITIAL_DYNAMIC_TABLE_SIZE_UPDATE_IS_ABOVE_LOW_WATER_MARK
        }
        HpackDecodingError::DynamicTableSizeUpdateIsAboveAcknowledgedSetting => {
            SpdyFramerError::SPDY_HPACK_DYNAMIC_TABLE_SIZE_UPDATE_IS_ABOVE_ACKNOWLEDGED_SETTING
        }
        HpackDecodingError::TruncatedBlock => SpdyFramerError::SPDY_HPACK_TRUNCATED_BLOCK,
        HpackDecodingError::FragmentTooLong => SpdyFramerError::SPDY_HPACK_FRAGMENT_TOO_LONG,
        HpackDecodingError::CompressedHeaderSizeExceedsLimit => {
            SpdyFramerError::SPDY_HPACK_COMPRESSED_HEADER_SIZE_EXCEEDS_LIMIT
        }
    }
}

/// What the listener calls read and write: all of the adapter but the frame decoder, which is borrowed while
/// it calls them.
struct AdapterState {
    /// The current frame's header, from the first of its calls that needs it to the frame's end. Some frames
    /// (PING, RST_STREAM, PRIORITY, WINDOW_UPDATE, SETTINGS with ACK) have one call and never record it.
    frame_header: Option<Http2FrameHeader>,
    /// The HEADERS or PUSH_PROMISE header whose block continues in CONTINUATION frames.
    hpack_first_frame_header: Option<Http2FrameHeader>,
    /// The current DATA or HEADERS frame's Pad Length, once read.
    opt_pad_length: Option<usize>,
    alt_svc_origin: Vec<u8>,
    alt_svc_value: Vec<u8>,
    prioritized_stream_id: u32,
    priority_field_value: Vec<u8>,
    hpack_decoder: HpackDecoderAdapter,
    /// The type the next frame must have: CONTINUATION, inside a header block.
    expected_frame_type: Option<Http2FrameType>,
    /// The state when not in error; state() reads SPDY_ERROR whenever spdy_framer_error is set.
    spdy_state: SpdyState,
    spdy_framer_error: SpdyFramerError,
    /// SETTINGS_MAX_FRAME_SIZE as advertised to the peer.
    max_frame_size: usize,
    /// Whether on_frame_header has been called for the current frame.
    decoded_frame_header: bool,
    /// Whether on_headers has been called for the current HEADERS frame; read between on_headers_start and
    /// on_headers_priority.
    on_headers_called: bool,
    /// Whether the current block has had a fragment; a HEADERS or PUSH_PROMISE frame without block bytes (only
    /// padding, say) still hands the HPACK decoder an empty one, as SpdyFramer did.
    on_hpack_fragment_called: bool,
    /// Whether a frame header has looked like the start of an HTTP/1 response.
    latched_probable_http_response: bool,
    /// Whether the current unknown frame's payload goes to the extension visitor.
    handling_extension_payload: bool,
}

impl AdapterState {
    fn has_error(&self) -> bool {
        self.spdy_framer_error != SpdyFramerError::SPDY_NO_ERROR
    }

    fn frame_header(&self) -> Http2FrameHeader {
        self.frame_header
            .expect("the current frame's header was recorded by its first call")
    }

    fn set_spdy_state(&mut self, v: SpdyState) {
        debug_assert!(!self.has_error(), "{:?}", self.spdy_framer_error);
        debug_assert_ne!(v, SpdyState::SPDY_ERROR, "an error is set with its code");
        self.spdy_state = v;
    }

    /// Records `error` and tells the visitor, unless an error is already recorded.
    fn set_spdy_error_and_notify(
        &mut self,
        visitor: &mut dyn SpdyFramerVisitorInterface,
        error: SpdyFramerError,
        detailed_error: &str,
    ) {
        if self.has_error() {
            return;
        }
        debug_assert_ne!(error, SpdyFramerError::SPDY_NO_ERROR);
        self.spdy_framer_error = error;
        visitor.on_error(error, detailed_error);
    }
}

/// The frame decoder's listener for one call: the adapter's state and the call's visitor. In error it ignores
/// every call, as quiche's Http2FrameDecoderNoOpListener does.
struct Listener<'a> {
    a: &'a mut AdapterState,
    visitor: &'a mut dyn SpdyFramerVisitorInterface,
}

impl Listener<'_> {
    fn set_spdy_error_and_notify(&mut self, error: SpdyFramerError) {
        self.a.set_spdy_error_and_notify(self.visitor, error, "");
    }

    /// quiche's IsOkToStartFrame: each frame's first call after on_frame_header, which refused a frame with an
    /// earlier frame still open or of a type other than the expected one.
    fn start_frame(&self, header: &Http2FrameHeader) {
        debug_assert!(
            self.a.frame_header.is_none(),
            "{header} starts inside {:?}",
            self.a.frame_header
        );
        debug_assert!(
            self.a
                .expected_frame_type
                .is_none_or(|t| t == header.r#type),
            "{header} where {:?} is expected",
            self.a.expected_frame_type
        );
    }

    /// quiche's HasRequiredStreamId, for a stream id on_frame_header has not checked.
    fn has_required_stream_id(&mut self, stream_id: u32) -> bool {
        if stream_id != 0 {
            return true;
        }
        self.set_spdy_error_and_notify(SpdyFramerError::SPDY_INVALID_STREAM_ID);
        false
    }

    /// quiche's HasRequiredStreamIdZero, for a stream id on_frame_header has not checked.
    fn has_required_stream_id_zero(&mut self, stream_id: u32) -> bool {
        if stream_id == 0 {
            return true;
        }
        self.set_spdy_error_and_notify(SpdyFramerError::SPDY_INVALID_STREAM_ID);
        false
    }

    fn report_receive_compressed_frame(&mut self, header: &Http2FrameHeader) {
        if let Some(debug_visitor) = self.visitor.debug_visitor() {
            let total = header.payload_length as usize + Http2FrameHeader::ENCODED_SIZE;
            debug_visitor.on_receive_compressed_frame(
                header.stream_id,
                parse_frame_type(header.r#type.0),
                total,
            );
        }
    }

    fn common_start_hpack_block(&mut self) {
        debug_assert!(self.a.hpack_first_frame_header.is_none());
        let header = self.a.frame_header();
        if !header.is_end_headers() {
            self.a.hpack_first_frame_header = Some(header);
        }
        self.a.on_hpack_fragment_called = false;
        self.visitor.on_header_frame_start(header.stream_id);
        self.a.hpack_decoder.handle_control_frame_headers_start();
    }

    /// A frame whose block fragment is empty still hands the HPACK decoder one, as SpdyFramer did.
    fn maybe_announce_empty_first_hpack_fragment(&mut self) {
        if !self.a.on_hpack_fragment_called {
            self.on_hpack_fragment(&[]);
            debug_assert!(self.a.on_hpack_fragment_called);
        }
    }

    fn common_hpack_fragment_end(&mut self) {
        self.maybe_announce_empty_first_hpack_fragment();
        let header = self.a.frame_header();
        if header.is_end_headers() {
            debug_assert_eq!(
                self.a.hpack_first_frame_header.is_some(),
                header.r#type == Http2FrameType::CONTINUATION,
                "{header}"
            );
            self.a.expected_frame_type = None;
            let handler = self.visitor.headers_handler();
            if !self
                .a
                .hpack_decoder
                .handle_control_frame_headers_complete(handler)
            {
                let error = hpack_decoding_error_to_spdy_framer_error(self.a.hpack_decoder.error());
                self.set_spdy_error_and_notify(error);
                return;
            }
            self.visitor.on_header_frame_end(header.stream_id);
            let first = if header.r#type == Http2FrameType::CONTINUATION {
                self.a
                    .hpack_first_frame_header
                    .expect("a block in CONTINUATION frames recorded its first frame")
            } else {
                header
            };
            if first.r#type == Http2FrameType::HEADERS && first.is_end_stream() {
                self.visitor.on_stream_end(first.stream_id);
            }
            self.a.hpack_first_frame_header = None;
        } else {
            debug_assert!(self.a.hpack_first_frame_header.is_some(), "{header}");
            self.a.expected_frame_type = Some(Http2FrameType::CONTINUATION);
        }
    }
}

impl Http2FrameDecoderListener for Listener<'_> {
    fn on_frame_header(&mut self, header: &Http2FrameHeader) -> bool {
        debug_assert!(
            !self.a.has_error(),
            "process_input decodes no frame in error"
        );
        self.a.decoded_frame_header = true;
        if !self.a.latched_probable_http_response {
            self.a.latched_probable_http_response = header.is_probable_http_response();
        }
        let raw_frame_type = header.r#type.0;
        self.visitor.on_common_header(
            header.stream_id,
            header.payload_length as usize,
            raw_frame_type,
            header.flags,
        );
        if let Some(expected) = self.a.expected_frame_type
            && header.r#type != expected
        {
            // A header block continues only in CONTINUATION frames (RFC 9113 §6.10 CONTINUATION), known or not.
            self.set_spdy_error_and_notify(SpdyFramerError::SPDY_UNEXPECTED_FRAME);
            return false;
        }
        if !is_supported_http2_frame_type(u32::from(raw_frame_type)) {
            if self.visitor.extension_visitor().is_some() {
                return true;
            }
            // Unknown types are ignored for extensibility (RFC 9113 §5.5 Extending HTTP/2); whether the stream
            // id is valid is the visitor's to say.
            if self
                .visitor
                .on_unknown_frame(header.stream_id, raw_frame_type)
            {
                return true;
            }
            self.set_spdy_error_and_notify(SpdyFramerError::SPDY_INVALID_CONTROL_FRAME);
            return false;
        }
        if !is_valid_http2_frame_stream_id(header.stream_id, parse_frame_type(raw_frame_type)) {
            self.set_spdy_error_and_notify(SpdyFramerError::SPDY_INVALID_STREAM_ID);
            return false;
        }
        if self.a.expected_frame_type.is_none() && header.r#type == Http2FrameType::CONTINUATION {
            self.set_spdy_error_and_notify(SpdyFramerError::SPDY_UNEXPECTED_FRAME);
            return false;
        }
        if header.r#type == Http2FrameType::DATA {
            // RFC 9113 §4.1 Frame Format has unused flags ignored; SpdyFramer refused them on DATA, and Chrome
            // still does through this check.
            let valid_flags = Http2FrameFlag::PADDED | Http2FrameFlag::END_STREAM;
            if header.has_any_flags(!valid_flags) {
                self.set_spdy_error_and_notify(SpdyFramerError::SPDY_INVALID_DATA_FRAME_FLAGS);
                return false;
            }
        }
        true
    }

    fn on_data_start(&mut self, header: &Http2FrameHeader) {
        if self.a.has_error() {
            return;
        }
        self.start_frame(header);
        debug_assert_ne!(
            header.stream_id, 0,
            "on_frame_header refuses DATA on stream 0"
        );
        self.a.frame_header = Some(*header);
        self.visitor.on_data_frame_header(
            header.stream_id,
            header.payload_length as usize,
            header.is_end_stream(),
        );
    }

    fn on_data_payload(&mut self, data: &[u8]) {
        if self.a.has_error() {
            return;
        }
        let header = self.a.frame_header();
        debug_assert_eq!(header.r#type, Http2FrameType::DATA);
        self.visitor.on_stream_frame_data(header.stream_id, data);
    }

    fn on_data_end(&mut self) {
        if self.a.has_error() {
            return;
        }
        let header = self.a.frame_header();
        debug_assert_eq!(header.r#type, Http2FrameType::DATA);
        if header.is_end_stream() {
            self.visitor.on_stream_end(header.stream_id);
        }
        self.a.opt_pad_length = None;
    }

    fn on_headers_start(&mut self, header: &Http2FrameHeader) {
        if self.a.has_error() {
            return;
        }
        self.start_frame(header);
        debug_assert_ne!(
            header.stream_id, 0,
            "on_frame_header refuses HEADERS on stream 0"
        );
        self.a.frame_header = Some(*header);
        if header.has_priority() {
            // The frame is reported once its priority fields are decoded.
            self.a.on_headers_called = false;
            return;
        }
        self.a.on_headers_called = true;
        self.report_receive_compressed_frame(header);
        self.visitor.on_headers(
            header.stream_id,
            header.payload_length as usize,
            false,
            0,
            0,
            false,
            header.is_end_stream(),
            header.is_end_headers(),
        );
        self.common_start_hpack_block();
    }

    fn on_headers_priority(&mut self, priority: &Http2PriorityFields) {
        if self.a.has_error() {
            return;
        }
        let header = self.a.frame_header();
        debug_assert_eq!(header.r#type, Http2FrameType::HEADERS, "{header}");
        debug_assert!(header.has_priority());
        debug_assert!(!self.a.on_headers_called);
        self.a.on_headers_called = true;
        self.report_receive_compressed_frame(&header);
        self.visitor.on_headers(
            header.stream_id,
            header.payload_length as usize,
            true,
            priority.weight as i32,
            priority.stream_dependency,
            priority.is_exclusive,
            header.is_end_stream(),
            header.is_end_headers(),
        );
        self.common_start_hpack_block();
    }

    fn on_hpack_fragment(&mut self, data: &[u8]) {
        if self.a.has_error() {
            return;
        }
        self.a.on_hpack_fragment_called = true;
        let handler = self.visitor.headers_handler();
        if !self
            .a
            .hpack_decoder
            .handle_control_frame_headers_data(data, handler)
        {
            let error = hpack_decoding_error_to_spdy_framer_error(self.a.hpack_decoder.error());
            self.set_spdy_error_and_notify(error);
        }
    }

    fn on_headers_end(&mut self) {
        if self.a.has_error() {
            return;
        }
        self.common_hpack_fragment_end();
        self.a.opt_pad_length = None;
    }

    fn on_priority_frame(&mut self, header: &Http2FrameHeader, priority: &Http2PriorityFields) {
        if self.a.has_error() {
            return;
        }
        self.start_frame(header);
        debug_assert_ne!(
            header.stream_id, 0,
            "on_frame_header refuses PRIORITY on stream 0"
        );
        self.visitor.on_priority(
            header.stream_id,
            priority.stream_dependency,
            priority.weight as i32,
            priority.is_exclusive,
        );
    }

    fn on_continuation_start(&mut self, header: &Http2FrameHeader) {
        if self.a.has_error() {
            return;
        }
        self.start_frame(header);
        debug_assert_ne!(
            header.stream_id, 0,
            "on_frame_header refuses CONTINUATION on stream 0"
        );
        let first = self
            .a
            .hpack_first_frame_header
            .expect("on_frame_header refuses a CONTINUATION outside a header block");
        if header.stream_id != first.stream_id {
            self.set_spdy_error_and_notify(SpdyFramerError::SPDY_UNEXPECTED_FRAME);
            return;
        }
        self.a.frame_header = Some(*header);
        self.report_receive_compressed_frame(header);
        self.visitor.on_continuation(
            header.stream_id,
            header.payload_length as usize,
            header.is_end_headers(),
        );
    }

    fn on_continuation_end(&mut self) {
        if self.a.has_error() {
            return;
        }
        self.common_hpack_fragment_end();
    }

    fn on_pad_length(&mut self, trailing_length: usize) {
        if self.a.has_error() {
            return;
        }
        self.a.opt_pad_length = Some(trailing_length);
        debug_assert!(trailing_length < 256);
        let header = self.a.frame_header();
        if header.r#type == Http2FrameType::DATA {
            self.visitor
                .on_stream_pad_length(header.stream_id, trailing_length);
        }
    }

    fn on_padding(&mut self, padding: &[u8]) {
        if self.a.has_error() {
            return;
        }
        let header = self.a.frame_header();
        if header.r#type == Http2FrameType::DATA {
            self.visitor
                .on_stream_padding(header.stream_id, padding.len());
        } else {
            self.maybe_announce_empty_first_hpack_fragment();
        }
    }

    fn on_rst_stream(&mut self, header: &Http2FrameHeader, error_code: Http2ErrorCode) {
        if self.a.has_error() {
            return;
        }
        self.start_frame(header);
        debug_assert_ne!(
            header.stream_id, 0,
            "on_frame_header refuses RST_STREAM on stream 0"
        );
        self.visitor
            .on_rst_stream(header.stream_id, parse_error_code(error_code.0));
    }

    fn on_settings_start(&mut self, header: &Http2FrameHeader) {
        if self.a.has_error() {
            return;
        }
        self.start_frame(header);
        debug_assert_eq!(
            header.stream_id, 0,
            "on_frame_header refuses SETTINGS off stream 0"
        );
        self.a.frame_header = Some(*header);
        self.visitor.on_settings();
    }

    fn on_setting(&mut self, setting_fields: &Http2SettingFields) {
        if self.a.has_error() {
            return;
        }
        let parameter: SpdySettingsId = setting_fields.parameter.0;
        self.visitor.on_setting(parameter, setting_fields.value);
        if parse_settings_id(parameter).is_none()
            && let Some(extension) = self.visitor.extension_visitor()
        {
            extension.on_setting(parameter, setting_fields.value);
        }
    }

    fn on_settings_end(&mut self) {
        if self.a.has_error() {
            return;
        }
        self.visitor.on_settings_end();
    }

    fn on_settings_ack(&mut self, header: &Http2FrameHeader) {
        if self.a.has_error() {
            return;
        }
        self.start_frame(header);
        debug_assert_eq!(
            header.stream_id, 0,
            "on_frame_header refuses SETTINGS off stream 0"
        );
        self.visitor.on_settings_ack();
    }

    fn on_push_promise_start(
        &mut self,
        header: &Http2FrameHeader,
        promise: &Http2PushPromiseFields,
        _total_padding_length: usize,
    ) {
        if self.a.has_error() {
            return;
        }
        self.start_frame(header);
        debug_assert_ne!(
            header.stream_id, 0,
            "on_frame_header refuses PUSH_PROMISE on stream 0"
        );
        if promise.promised_stream_id == 0 {
            self.set_spdy_error_and_notify(SpdyFramerError::SPDY_INVALID_CONTROL_FRAME);
            return;
        }
        self.a.frame_header = Some(*header);
        self.report_receive_compressed_frame(header);
        self.visitor.on_push_promise(
            header.stream_id,
            promise.promised_stream_id,
            header.is_end_headers(),
        );
        self.common_start_hpack_block();
    }

    fn on_push_promise_end(&mut self) {
        if self.a.has_error() {
            return;
        }
        self.common_hpack_fragment_end();
        self.a.opt_pad_length = None;
    }

    fn on_ping(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields) {
        if self.a.has_error() {
            return;
        }
        self.start_frame(header);
        debug_assert_eq!(
            header.stream_id, 0,
            "on_frame_header refuses PING off stream 0"
        );
        self.visitor.on_ping(to_spdy_ping_id(ping), false);
    }

    fn on_ping_ack(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields) {
        if self.a.has_error() {
            return;
        }
        self.start_frame(header);
        debug_assert_eq!(
            header.stream_id, 0,
            "on_frame_header refuses PING off stream 0"
        );
        self.visitor.on_ping(to_spdy_ping_id(ping), true);
    }

    fn on_go_away_start(&mut self, header: &Http2FrameHeader, goaway: &Http2GoAwayFields) {
        if self.a.has_error() {
            return;
        }
        self.start_frame(header);
        debug_assert_eq!(
            header.stream_id, 0,
            "on_frame_header refuses GOAWAY off stream 0"
        );
        self.a.frame_header = Some(*header);
        self.visitor
            .on_go_away(goaway.last_stream_id, parse_error_code(goaway.error_code.0));
    }

    fn on_go_away_opaque_data(&mut self, data: &[u8]) {
        if self.a.has_error() {
            return;
        }
        self.visitor.on_go_away_frame_data(data);
    }

    fn on_go_away_end(&mut self) {
        if self.a.has_error() {
            return;
        }
        self.visitor.on_go_away_frame_data(&[]);
    }

    fn on_window_update(&mut self, header: &Http2FrameHeader, increment: u32) {
        if self.a.has_error() {
            return;
        }
        self.start_frame(header);
        let delta_window_size = i32::try_from(increment)
            .expect("the decoder clears the increment's reserved bit, so it is 31 bits");
        self.visitor
            .on_window_update(header.stream_id, delta_window_size);
    }

    fn on_alt_svc_start(
        &mut self,
        header: &Http2FrameHeader,
        _origin_length: usize,
        _value_length: usize,
    ) {
        if self.a.has_error() {
            return;
        }
        self.start_frame(header);
        self.a.frame_header = Some(*header);
        self.a.alt_svc_origin.clear();
        self.a.alt_svc_value.clear();
    }

    fn on_alt_svc_origin_data(&mut self, data: &[u8]) {
        if self.a.has_error() {
            return;
        }
        self.a.alt_svc_origin.extend_from_slice(data);
    }

    /// The Alt-Svc-Field-Value, uninterpreted until on_alt_svc_end.
    fn on_alt_svc_value_data(&mut self, data: &[u8]) {
        if self.a.has_error() {
            return;
        }
        self.a.alt_svc_value.extend_from_slice(data);
    }

    fn on_alt_svc_end(&mut self) {
        if self.a.has_error() {
            return;
        }
        let Some(altsvc_vector) =
            SpdyAltSvcWireFormat::parse_header_field_value(&self.a.alt_svc_value)
        else {
            self.set_spdy_error_and_notify(SpdyFramerError::SPDY_INVALID_CONTROL_FRAME);
            return;
        };
        let stream_id = self.a.frame_header().stream_id;
        self.visitor
            .on_alt_svc(stream_id, &self.a.alt_svc_origin, &altsvc_vector);
        // ALTSVC frames are rare, so the buffers are freed.
        self.a.alt_svc_origin = Vec::new();
        self.a.alt_svc_value = Vec::new();
    }

    fn on_priority_update_start(
        &mut self,
        header: &Http2FrameHeader,
        priority_update: &Http2PriorityUpdateFields,
    ) {
        if self.a.has_error() {
            return;
        }
        self.start_frame(header);
        if self.has_required_stream_id_zero(header.stream_id)
            && self.has_required_stream_id(priority_update.prioritized_stream_id)
        {
            self.a.frame_header = Some(*header);
            self.a.prioritized_stream_id = priority_update.prioritized_stream_id;
        }
    }

    fn on_priority_update_payload(&mut self, data: &[u8]) {
        if self.a.has_error() {
            return;
        }
        self.a.priority_field_value.extend_from_slice(data);
    }

    fn on_priority_update_end(&mut self) {
        if self.a.has_error() {
            return;
        }
        self.visitor
            .on_priority_update(self.a.prioritized_stream_id, &self.a.priority_field_value);
        self.a.priority_field_value.clear();
    }

    fn on_unknown_start(&mut self, header: &Http2FrameHeader) {
        if self.a.has_error() {
            return;
        }
        self.start_frame(header);
        self.a.frame_header = Some(*header);
        let length = header.payload_length as usize;
        if let Some(extension) = self.visitor.extension_visitor() {
            self.a.handling_extension_payload =
                extension.on_frame_header(header.stream_id, length, header.r#type.0, header.flags);
        }
        self.visitor.on_unknown_frame_start(
            header.stream_id,
            length,
            header.r#type.0,
            header.flags,
        );
    }

    fn on_unknown_payload(&mut self, data: &[u8]) {
        if self.a.has_error() {
            return;
        }
        if self.a.handling_extension_payload {
            self.visitor
                .extension_visitor()
                .expect("the extension visitor that took the frame's header takes its payload")
                .on_frame_payload(data);
        }
        let stream_id = self.a.frame_header().stream_id;
        self.visitor.on_unknown_frame_payload(stream_id, data);
    }

    fn on_unknown_end(&mut self) {
        if self.a.has_error() {
            return;
        }
        self.a.handling_extension_payload = false;
    }

    fn on_padding_too_long(&mut self, header: &Http2FrameHeader, missing_length: usize) {
        if self.a.has_error() {
            return;
        }
        if header.r#type == Http2FrameType::DATA {
            if header.payload_length == 0 {
                // PADDED with no room for the Pad Length field.
                debug_assert_eq!(1, missing_length);
                self.set_spdy_error_and_notify(SpdyFramerError::SPDY_INVALID_DATA_FRAME_FLAGS);
                return;
            }
            self.visitor.on_stream_padding(header.stream_id, 1);
        }
        self.set_spdy_error_and_notify(SpdyFramerError::SPDY_INVALID_PADDING);
    }

    fn on_frame_size_error(&mut self, header: &Http2FrameHeader) {
        if self.a.has_error() {
            return;
        }
        let error = if header.payload_length as usize > self.a.max_frame_size {
            if header.r#type == Http2FrameType::DATA {
                SpdyFramerError::SPDY_OVERSIZED_PAYLOAD
            } else {
                SpdyFramerError::SPDY_CONTROL_PAYLOAD_TOO_LARGE
            }
        } else if header.r#type == Http2FrameType::GOAWAY || header.r#type == Http2FrameType::ALTSVC
        {
            SpdyFramerError::SPDY_INVALID_CONTROL_FRAME
        } else {
            SpdyFramerError::SPDY_INVALID_CONTROL_FRAME_SIZE
        };
        self.set_spdy_error_and_notify(error);
    }
}

/// Http2DecoderAdapter: decodes the frames a peer sent, in pieces of any size.
pub struct Http2DecoderAdapter {
    frame_decoder: Http2FrameDecoder,
    a: AdapterState,
}

impl Default for Http2DecoderAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl Http2DecoderAdapter {
    pub fn new() -> Self {
        Self {
            frame_decoder: Http2FrameDecoder::new(),
            a: AdapterState {
                frame_header: None,
                hpack_first_frame_header: None,
                opt_pad_length: None,
                alt_svc_origin: Vec::new(),
                alt_svc_value: Vec::new(),
                prioritized_stream_id: 0,
                priority_field_value: Vec::new(),
                hpack_decoder: HpackDecoderAdapter::new(),
                expected_frame_type: None,
                spdy_state: SpdyState::SPDY_READY_FOR_FRAME,
                spdy_framer_error: SpdyFramerError::SPDY_NO_ERROR,
                max_frame_size: HTTP2_DEFAULT_FRAME_PAYLOAD_LIMIT as usize,
                decoded_frame_header: false,
                on_headers_called: false,
                on_hpack_fragment_called: false,
                latched_probable_http_response: false,
                handling_extension_payload: false,
            },
        }
    }

    /// StateToString, for logs; takes a number so that one past the last state reads UNKNOWN_STATE.
    pub fn state_to_string(state: i32) -> &'static str {
        const STATES: [(SpdyState, &str); 15] = [
            (SpdyState::SPDY_ERROR, "ERROR"),
            (SpdyState::SPDY_FRAME_COMPLETE, "FRAME_COMPLETE"),
            (SpdyState::SPDY_READY_FOR_FRAME, "READY_FOR_FRAME"),
            (
                SpdyState::SPDY_READING_COMMON_HEADER,
                "READING_COMMON_HEADER",
            ),
            (
                SpdyState::SPDY_CONTROL_FRAME_PAYLOAD,
                "CONTROL_FRAME_PAYLOAD",
            ),
            (
                SpdyState::SPDY_READ_DATA_FRAME_PADDING_LENGTH,
                "SPDY_READ_DATA_FRAME_PADDING_LENGTH",
            ),
            (SpdyState::SPDY_CONSUME_PADDING, "SPDY_CONSUME_PADDING"),
            (
                SpdyState::SPDY_IGNORE_REMAINING_PAYLOAD,
                "IGNORE_REMAINING_PAYLOAD",
            ),
            (SpdyState::SPDY_FORWARD_STREAM_FRAME, "FORWARD_STREAM_FRAME"),
            (
                SpdyState::SPDY_CONTROL_FRAME_BEFORE_HEADER_BLOCK,
                "SPDY_CONTROL_FRAME_BEFORE_HEADER_BLOCK",
            ),
            (
                SpdyState::SPDY_CONTROL_FRAME_HEADER_BLOCK,
                "SPDY_CONTROL_FRAME_HEADER_BLOCK",
            ),
            (
                SpdyState::SPDY_GOAWAY_FRAME_PAYLOAD,
                "SPDY_GOAWAY_FRAME_PAYLOAD",
            ),
            (
                SpdyState::SPDY_SETTINGS_FRAME_HEADER,
                "SPDY_SETTINGS_FRAME_HEADER",
            ),
            (
                SpdyState::SPDY_SETTINGS_FRAME_PAYLOAD,
                "SPDY_SETTINGS_FRAME_PAYLOAD",
            ),
            (
                SpdyState::SPDY_ALTSVC_FRAME_PAYLOAD,
                "SPDY_ALTSVC_FRAME_PAYLOAD",
            ),
        ];
        STATES
            .iter()
            .find(|(s, _)| *s as i32 == state)
            .map_or("UNKNOWN_STATE", |(_, name)| name)
    }

    /// SpdyFramerErrorToString, for logs.
    pub fn spdy_framer_error_to_string(spdy_framer_error: SpdyFramerError) -> &'static str {
        match spdy_framer_error {
            SpdyFramerError::SPDY_NO_ERROR => "NO_ERROR",
            SpdyFramerError::SPDY_INVALID_STREAM_ID => "INVALID_STREAM_ID",
            SpdyFramerError::SPDY_INVALID_CONTROL_FRAME => "INVALID_CONTROL_FRAME",
            SpdyFramerError::SPDY_CONTROL_PAYLOAD_TOO_LARGE => "CONTROL_PAYLOAD_TOO_LARGE",
            SpdyFramerError::SPDY_DECOMPRESS_FAILURE => "DECOMPRESS_FAILURE",
            SpdyFramerError::SPDY_INVALID_PADDING => "INVALID_PADDING",
            SpdyFramerError::SPDY_INVALID_DATA_FRAME_FLAGS => "INVALID_DATA_FRAME_FLAGS",
            SpdyFramerError::SPDY_UNEXPECTED_FRAME => "UNEXPECTED_FRAME",
            SpdyFramerError::SPDY_INTERNAL_FRAMER_ERROR => "INTERNAL_FRAMER_ERROR",
            SpdyFramerError::SPDY_INVALID_CONTROL_FRAME_SIZE => "INVALID_CONTROL_FRAME_SIZE",
            SpdyFramerError::SPDY_OVERSIZED_PAYLOAD => "OVERSIZED_PAYLOAD",
            SpdyFramerError::SPDY_HPACK_INDEX_VARINT_ERROR => "HPACK_INDEX_VARINT_ERROR",
            SpdyFramerError::SPDY_HPACK_NAME_LENGTH_VARINT_ERROR => "HPACK_NAME_LENGTH_VARINT_ERROR",
            SpdyFramerError::SPDY_HPACK_VALUE_LENGTH_VARINT_ERROR => {
                "HPACK_VALUE_LENGTH_VARINT_ERROR"
            }
            SpdyFramerError::SPDY_HPACK_NAME_TOO_LONG => "HPACK_NAME_TOO_LONG",
            SpdyFramerError::SPDY_HPACK_VALUE_TOO_LONG => "HPACK_VALUE_TOO_LONG",
            SpdyFramerError::SPDY_HPACK_NAME_HUFFMAN_ERROR => "HPACK_NAME_HUFFMAN_ERROR",
            SpdyFramerError::SPDY_HPACK_VALUE_HUFFMAN_ERROR => "HPACK_VALUE_HUFFMAN_ERROR",
            SpdyFramerError::SPDY_HPACK_MISSING_DYNAMIC_TABLE_SIZE_UPDATE => {
                "HPACK_MISSING_DYNAMIC_TABLE_SIZE_UPDATE"
            }
            SpdyFramerError::SPDY_HPACK_INVALID_INDEX => "HPACK_INVALID_INDEX",
            SpdyFramerError::SPDY_HPACK_INVALID_NAME_INDEX => "HPACK_INVALID_NAME_INDEX",
            SpdyFramerError::SPDY_HPACK_DYNAMIC_TABLE_SIZE_UPDATE_NOT_ALLOWED => {
                "HPACK_DYNAMIC_TABLE_SIZE_UPDATE_NOT_ALLOWED"
            }
            SpdyFramerError::SPDY_HPACK_INITIAL_DYNAMIC_TABLE_SIZE_UPDATE_IS_ABOVE_LOW_WATER_MARK => {
                "HPACK_INITIAL_DYNAMIC_TABLE_SIZE_UPDATE_IS_ABOVE_LOW_WATER_MARK"
            }
            SpdyFramerError::SPDY_HPACK_DYNAMIC_TABLE_SIZE_UPDATE_IS_ABOVE_ACKNOWLEDGED_SETTING => {
                "HPACK_DYNAMIC_TABLE_SIZE_UPDATE_IS_ABOVE_ACKNOWLEDGED_SETTING"
            }
            SpdyFramerError::SPDY_HPACK_TRUNCATED_BLOCK => "HPACK_TRUNCATED_BLOCK",
            SpdyFramerError::SPDY_HPACK_FRAGMENT_TOO_LONG => "HPACK_FRAGMENT_TOO_LONG",
            SpdyFramerError::SPDY_HPACK_COMPRESSED_HEADER_SIZE_EXCEEDS_LIMIT => {
                "HPACK_COMPRESSED_HEADER_SIZE_EXCEEDS_LIMIT"
            }
            SpdyFramerError::SPDY_STOP_PROCESSING => "STOP_PROCESSING",
            SpdyFramerError::LAST_ERROR => "UNKNOWN_ERROR",
        }
    }

    /// Decodes as much of `data` as it can, reporting to `visitor`, and returns the bytes consumed: all of them
    /// unless an error stops it. A DATA payload, GOAWAY debug data or unknown payload that `data` holds whole is
    /// reported in one call.
    pub fn process_input(
        &mut self,
        mut data: &[u8],
        visitor: &mut dyn SpdyFramerVisitorInterface,
    ) -> usize {
        let mut total_processed = 0;
        while !data.is_empty() && !self.a.has_error() {
            // One frame at a time, so that the state is set between frames.
            let processed = self.process_input_frame(data, visitor);
            // Bytes given outside an error are consumed, at least one, even when they cause one.
            debug_assert!(
                processed > 0,
                "state {:?}, error {:?}",
                self.a.spdy_state,
                self.a.spdy_framer_error
            );
            data = &data[processed..];
            total_processed += processed;
            if processed == 0 {
                break;
            }
        }
        total_processed
    }

    pub fn state(&self) -> SpdyState {
        if self.a.has_error() {
            SpdyState::SPDY_ERROR
        } else {
            self.a.spdy_state
        }
    }

    /// SPDY_NO_ERROR unless the state is SPDY_ERROR.
    pub fn spdy_framer_error(&self) -> SpdyFramerError {
        self.a.spdy_framer_error
    }

    /// Whether any frame header has looked like the start of an HTTP/1 response, as a server that answered a
    /// request in HTTP/1.1 or earlier would send.
    pub fn probable_http_response(&self) -> bool {
        self.a.latched_probable_http_response
    }

    pub fn get_hpack_decoder(&mut self) -> &mut HpackDecoderAdapter {
        &mut self.a.hpack_decoder
    }

    pub fn has_error(&self) -> bool {
        self.a.has_error()
    }

    /// The visitor no longer wishes to receive events for this connection: an error it is told of.
    pub fn stop_processing(&mut self, visitor: &mut dyn SpdyFramerVisitorInterface) {
        self.a.set_spdy_error_and_notify(
            visitor,
            SpdyFramerError::SPDY_STOP_PROCESSING,
            "Ignoring further events on this connection.",
        );
    }

    /// Bounds received frame payloads: SETTINGS_MAX_FRAME_SIZE as advertised to the peer.
    pub fn set_max_frame_size(&mut self, max_frame_size: usize) {
        self.a.max_frame_size = max_frame_size;
        self.frame_decoder.set_maximum_payload_size(max_frame_size);
    }

    /// Decodes `data` up to the next frame boundary, at most one frame, stopping early at an error.
    fn process_input_frame(
        &mut self,
        data: &[u8],
        visitor: &mut dyn SpdyFramerVisitorInterface,
    ) -> usize {
        debug_assert!(!self.a.has_error());
        let mut db = DecodeBuffer::new(data);
        let mut listener = Listener {
            a: &mut self.a,
            visitor: &mut *visitor,
        };
        let status = self.frame_decoder.decode_frame(&mut db, &mut listener);
        if !self.a.has_error() {
            self.determine_spdy_state(status, visitor);
        } else if self.a.spdy_framer_error == SpdyFramerError::SPDY_INVALID_PADDING
            && let Some(header) = self.a.frame_header
            && header.r#type != Http2FrameType::DATA
        {
            // The rest of a HEADERS or PUSH_PROMISE frame whose padding is too long is consumed, as SpdyFramer
            // did.
            let total = self.remaining_total_payload();
            debug_assert!(
                total <= header.payload_length as usize,
                "remaining {total} past the payload length; {header}"
            );
            if total <= header.payload_length as usize {
                let avail = db.min_length_remaining(total);
                db.advance_cursor(avail);
            }
        }
        db.offset()
    }

    /// Sets the state after a frame decoder call that recorded no error.
    fn determine_spdy_state(
        &mut self,
        status: DecodeStatus,
        visitor: &mut dyn SpdyFramerVisitorInterface,
    ) {
        debug_assert!(!self.a.has_error());
        // The frame decoder returns DecodeError, and discards a payload, only after on_frame_header returned
        // false, on_frame_size_error or on_padding_too_long; each records an error.
        debug_assert!(
            status != DecodeStatus::DecodeError && !self.frame_decoder.is_discarding_payload(),
            "{status}"
        );
        match status {
            DecodeStatus::DecodeDone => self.reset_between_frames(),
            DecodeStatus::DecodeInProgress => {
                let state = if !self.a.decoded_frame_header {
                    SpdyState::SPDY_READING_COMMON_HEADER
                } else if let Some(header) = self.a.frame_header
                    && header.r#type == Http2FrameType::DATA
                {
                    if header.is_padded() && self.a.opt_pad_length.is_none() {
                        SpdyState::SPDY_READ_DATA_FRAME_PADDING_LENGTH
                    } else if header.is_padded()
                        && self.frame_decoder.remaining_payload() == 0
                        && self.frame_decoder.remaining_padding() > 0
                    {
                        SpdyState::SPDY_CONSUME_PADDING
                    } else {
                        SpdyState::SPDY_FORWARD_STREAM_FRAME
                    }
                } else {
                    SpdyState::SPDY_CONTROL_FRAME_PAYLOAD
                };
                self.a.set_spdy_state(state);
            }
            DecodeStatus::DecodeError => {
                // quiche's arm for a frame the decoder refused without telling the listener.
                self.a.set_spdy_error_and_notify(
                    visitor,
                    SpdyFramerError::SPDY_INVALID_CONTROL_FRAME,
                    "",
                );
            }
        }
    }

    fn reset_between_frames(&mut self) {
        self.a.frame_header = None;
        self.a.decoded_frame_header = false;
        self.a.set_spdy_state(SpdyState::SPDY_READY_FOR_FRAME);
    }

    /// The current frame's payload and padding left to decode.
    fn remaining_total_payload(&self) -> usize {
        let header = self.a.frame_header();
        let mut remaining = self.frame_decoder.remaining_payload();
        if is_paddable(header.r#type) && header.is_padded() {
            remaining += self.frame_decoder.remaining_padding() as usize;
        }
        remaining
    }
}
