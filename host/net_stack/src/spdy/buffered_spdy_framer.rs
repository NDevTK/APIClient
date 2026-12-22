//! Chromium net/spdy/buffered_spdy_framer.cc at 159.0.8154.112: quiche's SpdyFramer and Http2DecoderAdapter in one
//! object for SpdySession. It holds a HEADERS or PUSH_PROMISE frame's fields until its header block ends and a
//! GOAWAY frame's until its debug data ends, and hands each to its visitor whole; the block goes through a
//! HeaderCoalescer bound by the SETTINGS_MAX_HEADER_LIST_SIZE this end advertised.
//!
//! Its deframer (the adapter and the fields it holds) and its serializer (SpdyFramer with the HPACK encoder) are
//! separate cells, and its methods take &self, so a visitor callback may serialize, as SpdySession's do while
//! process_input runs; re-entering the deframer from its own callback fails at its borrow. The visitor is
//! borrowed by each process_input call, as the adapter borrows its own. Not ported:
//! MessageFullyRead, state and HasError, which no caller reads (MessageFullyRead compares against
//! SPDY_FRAME_COMPLETE, a state the adapter never enters), header_encoder_table_size, and the NetLog the
//! coalescer would write to.

use std::cell::{Cell, RefCell};

use crate::base::time::{Clock, TimeTicks};
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::core::http2_frame_decoder_adapter::{
    Http2DecoderAdapter, SpdyFramerError, SpdyFramerVisitorInterface,
};
use crate::quiche::http2::core::spdy_alt_svc_wire_format::AlternativeServiceVector;
use crate::quiche::http2::core::spdy_framer::{CompressionOption, SpdyFramer};
use crate::quiche::http2::core::spdy_headers_handler_interface::SpdyHeadersHandlerInterface;
use crate::quiche::http2::core::spdy_protocol::{
    DATA_FLAG_FIN, SettingsMap, SpdyDataIR, SpdyErrorCode, SpdyFrameIR,
    SpdyFramerDebugVisitorInterface, SpdyPingIR, SpdyPingId, SpdyPriorityIR, SpdyRstStreamIR,
    SpdySerializedFrame, SpdySettingsIR, SpdySettingsId, SpdyStreamId, SpdyWindowUpdateIR,
};
use crate::spdy::header_coalescer::HeaderCoalescer;

/// A GOAWAY frame's debug data is kept up to this many bytes.
const GO_AWAY_DEBUG_DATA_MAX_SIZE: usize = 1024;

/// What BufferedSpdyFramer reports: SpdyFramerVisitorInterface's calls, with each header block and GOAWAY frame
/// whole.
pub trait BufferedSpdyFramerVisitorInterface {
    /// A connection error in the frames.
    fn on_error(&mut self, spdy_framer_error: SpdyFramerError);

    /// A stream error: a header block the coalescer refused.
    fn on_stream_error(&mut self, stream_id: SpdyStreamId, description: &str);

    /// A HEADERS frame's header block, whole; `recv_first_byte_time` is when its first frame arrived.
    #[allow(clippy::too_many_arguments)]
    fn on_headers(
        &mut self,
        stream_id: SpdyStreamId,
        has_priority: bool,
        weight: i32,
        parent_stream_id: SpdyStreamId,
        exclusive: bool,
        fin: bool,
        headers: HttpHeaderBlock,
        recv_first_byte_time: TimeTicks,
    );

    fn on_data_frame_header(&mut self, stream_id: SpdyStreamId, length: usize, fin: bool);

    fn on_stream_frame_data(&mut self, stream_id: SpdyStreamId, data: &[u8]);

    /// The peer has finished sending on the stream.
    fn on_stream_end(&mut self, stream_id: SpdyStreamId);

    /// `len` octets of a DATA frame's padding, its Pad Length field counted as one, which flow control counts.
    fn on_stream_padding(&mut self, stream_id: SpdyStreamId, len: usize);

    fn on_settings(&mut self);

    /// One parameter of a SETTINGS frame; `id` need not be one RFC 9113 defines.
    fn on_setting(&mut self, id: SpdySettingsId, value: u32);

    fn on_settings_ack(&mut self);

    fn on_settings_end(&mut self);

    fn on_ping(&mut self, unique_id: SpdyPingId, is_ack: bool);

    fn on_rst_stream(&mut self, stream_id: SpdyStreamId, error_code: SpdyErrorCode);

    /// A GOAWAY frame, with its first GO_AWAY_DEBUG_DATA_MAX_SIZE bytes of debug data.
    fn on_go_away(
        &mut self,
        last_accepted_stream_id: SpdyStreamId,
        error_code: SpdyErrorCode,
        debug_data: &[u8],
    );

    fn on_window_update(&mut self, stream_id: SpdyStreamId, delta_window_size: i32);

    /// A PUSH_PROMISE frame's header block, whole.
    fn on_push_promise(
        &mut self,
        stream_id: SpdyStreamId,
        promised_stream_id: SpdyStreamId,
        headers: HttpHeaderBlock,
    );

    fn on_alt_svc(
        &mut self,
        stream_id: SpdyStreamId,
        origin: &[u8],
        altsvc_vector: &AlternativeServiceVector,
    );

    /// A frame of a type the decoder does not know: true when its stream id is valid, so it is skipped.
    fn on_unknown_frame(&mut self, stream_id: SpdyStreamId, frame_type: u8) -> bool;

    /// The deframer's half of Chromium's set_debug_visitor: what is told each received header block frame's
    /// size, or None.
    fn debug_visitor(&mut self) -> Option<&mut dyn SpdyFramerDebugVisitorInterface> {
        None
    }
}

/// The fields of a HEADERS or PUSH_PROMISE frame, held until its header block ends.
struct ControlFrameFields {
    stream_id: SpdyStreamId,
    kind: ControlFrameKind,
}

enum ControlFrameKind {
    /// Without priority, `weight` and `parent_stream_id` are 0 and `exclusive` false.
    Headers {
        has_priority: bool,
        weight: i32,
        parent_stream_id: SpdyStreamId,
        exclusive: bool,
        fin: bool,
        recv_first_byte_time: TimeTicks,
    },
    PushPromise {
        promised_stream_id: SpdyStreamId,
    },
}

/// A GOAWAY frame's fields, held until its debug data ends.
struct GoAwayFields {
    last_accepted_stream_id: SpdyStreamId,
    error_code: SpdyErrorCode,
    debug_data: Vec<u8>,
}

/// What the deframer's visitor reads and writes, apart from the frame count.
struct Buffered {
    control_frame_fields: Option<ControlFrameFields>,
    goaway_fields: Option<GoAwayFields>,
    /// The current header block's coalescer, from on_header_frame_start to on_header_frame_end.
    coalescer: Option<HeaderCoalescer>,
    max_header_list_size: u32,
    /// Where a HEADERS frame's arrival time is read (Chromium's TimeFunc).
    clock: Box<dyn Clock>,
}

/// The deframer's visitor for one process_input call: BufferedSpdyFramer's SpdyFramerVisitorInterface methods.
struct DeframerVisitor<'a> {
    b: &'a mut Buffered,
    frames_received: &'a Cell<i32>,
    visitor: &'a mut dyn BufferedSpdyFramerVisitorInterface,
}

impl SpdyFramerVisitorInterface for DeframerVisitor<'_> {
    fn on_error(&mut self, error: SpdyFramerError, _detailed_error: &str) {
        self.visitor.on_error(error);
    }

    fn on_headers(
        &mut self,
        stream_id: SpdyStreamId,
        _payload_length: usize,
        has_priority: bool,
        weight: i32,
        parent_stream_id: SpdyStreamId,
        exclusive: bool,
        fin: bool,
        _end: bool,
    ) {
        self.frames_received.set(self.frames_received.get() + 1);
        debug_assert!(
            self.b.control_frame_fields.is_none(),
            "a header block begins while another is held"
        );
        let (weight, parent_stream_id, exclusive) = if has_priority {
            (weight, parent_stream_id, exclusive)
        } else {
            (0, 0, false)
        };
        self.b.control_frame_fields = Some(ControlFrameFields {
            stream_id,
            kind: ControlFrameKind::Headers {
                has_priority,
                weight,
                parent_stream_id,
                exclusive,
                fin,
                recv_first_byte_time: self.b.clock.now_ticks(),
            },
        });
    }

    fn on_data_frame_header(&mut self, stream_id: SpdyStreamId, length: usize, fin: bool) {
        self.frames_received.set(self.frames_received.get() + 1);
        self.visitor.on_data_frame_header(stream_id, length, fin);
    }

    fn on_stream_frame_data(&mut self, stream_id: SpdyStreamId, data: &[u8]) {
        self.visitor.on_stream_frame_data(stream_id, data);
    }

    fn on_stream_end(&mut self, stream_id: SpdyStreamId) {
        self.visitor.on_stream_end(stream_id);
    }

    /// The Pad Length octet counts against flow control.
    fn on_stream_pad_length(&mut self, stream_id: SpdyStreamId, _value: usize) {
        self.visitor.on_stream_padding(stream_id, 1);
    }

    fn on_stream_padding(&mut self, stream_id: SpdyStreamId, len: usize) {
        self.visitor.on_stream_padding(stream_id, len);
    }

    fn on_header_frame_start(&mut self, _stream_id: SpdyStreamId) {
        self.b.coalescer = Some(HeaderCoalescer::new(self.b.max_header_list_size));
    }

    fn headers_handler(&mut self) -> &mut dyn SpdyHeadersHandlerInterface {
        self.b
            .coalescer
            .as_mut()
            .expect("on_header_frame_start made the block's coalescer")
    }

    fn on_header_frame_end(&mut self, stream_id: SpdyStreamId) {
        let mut coalescer = self
            .b
            .coalescer
            .take()
            .expect("on_header_frame_start made the block's coalescer");
        let fields = self.b.control_frame_fields.take();
        if coalescer.error_seen() {
            self.visitor
                .on_stream_error(stream_id, "Could not parse Spdy Control Frame Header.");
            return;
        }
        let fields = fields.expect("on_headers or on_push_promise began the block");
        match fields.kind {
            ControlFrameKind::Headers {
                has_priority,
                weight,
                parent_stream_id,
                exclusive,
                fin,
                recv_first_byte_time,
            } => self.visitor.on_headers(
                fields.stream_id,
                has_priority,
                weight,
                parent_stream_id,
                exclusive,
                fin,
                coalescer.release_headers(),
                recv_first_byte_time,
            ),
            ControlFrameKind::PushPromise { promised_stream_id } => self.visitor.on_push_promise(
                fields.stream_id,
                promised_stream_id,
                coalescer.release_headers(),
            ),
        }
    }

    fn on_rst_stream(&mut self, stream_id: SpdyStreamId, error_code: SpdyErrorCode) {
        self.visitor.on_rst_stream(stream_id, error_code);
    }

    fn on_settings(&mut self) {
        self.visitor.on_settings();
    }

    fn on_setting(&mut self, id: SpdySettingsId, value: u32) {
        self.visitor.on_setting(id, value);
    }

    fn on_settings_ack(&mut self) {
        self.visitor.on_settings_ack();
    }

    fn on_settings_end(&mut self) {
        self.visitor.on_settings_end();
    }

    fn on_ping(&mut self, unique_id: SpdyPingId, is_ack: bool) {
        self.visitor.on_ping(unique_id, is_ack);
    }

    fn on_go_away(&mut self, last_accepted_stream_id: SpdyStreamId, error_code: SpdyErrorCode) {
        debug_assert!(
            self.b.goaway_fields.is_none(),
            "a GOAWAY frame begins inside another"
        );
        self.b.goaway_fields = Some(GoAwayFields {
            last_accepted_stream_id,
            error_code,
            debug_data: Vec::new(),
        });
    }

    /// Keeps the debug data up to GO_AWAY_DEBUG_DATA_MAX_SIZE bytes; the empty chunk that ends it reports the
    /// frame.
    fn on_go_away_frame_data(&mut self, goaway_data: &[u8]) -> bool {
        let fields = self
            .b
            .goaway_fields
            .as_mut()
            .expect("on_go_away began the frame");
        if !goaway_data.is_empty() {
            let room = GO_AWAY_DEBUG_DATA_MAX_SIZE.saturating_sub(fields.debug_data.len());
            fields
                .debug_data
                .extend_from_slice(&goaway_data[..goaway_data.len().min(room)]);
            return true;
        }
        let fields = self
            .b
            .goaway_fields
            .take()
            .expect("on_go_away began the frame");
        self.visitor.on_go_away(
            fields.last_accepted_stream_id,
            fields.error_code,
            &fields.debug_data,
        );
        true
    }

    fn on_window_update(&mut self, stream_id: SpdyStreamId, delta_window_size: i32) {
        self.visitor.on_window_update(stream_id, delta_window_size);
    }

    fn on_push_promise(
        &mut self,
        stream_id: SpdyStreamId,
        promised_stream_id: SpdyStreamId,
        _end: bool,
    ) {
        self.frames_received.set(self.frames_received.get() + 1);
        debug_assert!(
            self.b.control_frame_fields.is_none(),
            "a header block begins while another is held"
        );
        self.b.control_frame_fields = Some(ControlFrameFields {
            stream_id,
            kind: ControlFrameKind::PushPromise { promised_stream_id },
        });
    }

    fn on_continuation(&mut self, _stream_id: SpdyStreamId, _payload_length: usize, _end: bool) {}

    fn on_alt_svc(
        &mut self,
        stream_id: SpdyStreamId,
        origin: &[u8],
        altsvc_vector: &AlternativeServiceVector,
    ) {
        self.visitor.on_alt_svc(stream_id, origin, altsvc_vector);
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

    fn on_unknown_frame(&mut self, stream_id: SpdyStreamId, frame_type: u8) -> bool {
        self.visitor.on_unknown_frame(stream_id, frame_type)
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

    fn debug_visitor(&mut self) -> Option<&mut dyn SpdyFramerDebugVisitorInterface> {
        self.visitor.debug_visitor()
    }
}

/// The deframer's cell: the adapter and the frame fields it holds, which process_input borrows whole.
struct Deframer {
    adapter: Http2DecoderAdapter,
    b: Buffered,
}

pub struct BufferedSpdyFramer {
    /// The serializer, borrowed for each frame it writes.
    spdy_framer: RefCell<SpdyFramer>,
    deframer: RefCell<Deframer>,
    /// The HEADERS, PUSH_PROMISE and DATA frames received.
    frames_received: Cell<i32>,
}

impl BufferedSpdyFramer {
    /// `max_header_list_size` is the SETTINGS_MAX_HEADER_LIST_SIZE this end advertises; `clock` stamps each
    /// HEADERS frame's arrival.
    pub fn new(max_header_list_size: u32, clock: Box<dyn Clock>) -> Self {
        let mut adapter = Http2DecoderAdapter::new();
        // A string past the limit is not worth decoding.
        adapter
            .get_hpack_decoder()
            .set_max_decode_buffer_size_bytes(max_header_list_size as usize);
        Self {
            spdy_framer: RefCell::new(SpdyFramer::new(CompressionOption::EnableCompression)),
            deframer: RefCell::new(Deframer {
                adapter,
                b: Buffered {
                    control_frame_fields: None,
                    goaway_fields: None,
                    coalescer: None,
                    max_header_list_size,
                    clock,
                },
            }),
            frames_received: Cell::new(0),
        }
    }

    /// The serializing framer's half of Chromium's set_debug_visitor, told the size of each header block frame
    /// it writes. The framer owns it, since it serializes outside any call that could lend one; the deframer's
    /// half is the visitor's debug_visitor, lent with it. SpdySession, Chromium's debug visitor for both, records
    /// a compression histogram on this side and the received block's compressed length on the other.
    pub fn set_debug_visitor(
        &self,
        debug_visitor: Option<Box<dyn SpdyFramerDebugVisitorInterface>>,
    ) {
        self.spdy_framer
            .borrow_mut()
            .set_debug_visitor(debug_visitor);
    }

    /// Decodes as much of `data` as it can, reporting to `visitor`; the bytes consumed.
    pub fn process_input(
        &self,
        data: &[u8],
        visitor: &mut dyn BufferedSpdyFramerVisitorInterface,
    ) -> usize {
        let mut deframer = self.deframer();
        let Deframer { adapter, b } = &mut *deframer;
        let mut deframer_visitor = DeframerVisitor {
            b,
            frames_received: &self.frames_received,
            visitor,
        };
        adapter.process_input(data, &mut deframer_visitor)
    }

    /// Notes the acknowledgement of the SETTINGS_HEADER_TABLE_SIZE this end sent.
    pub fn update_header_decoder_table_size(&self, value: u32) {
        self.deframer()
            .adapter
            .get_hpack_decoder()
            .apply_header_table_size_setting(value);
    }

    pub fn spdy_framer_error(&self) -> SpdyFramerError {
        self.deframer().adapter.spdy_framer_error()
    }

    /// The deframer, which no callback of its own reaches.
    fn deframer(&self) -> std::cell::RefMut<'_, Deframer> {
        self.deframer
            .try_borrow_mut()
            .expect("a deframer callback does not re-enter the deframer")
    }

    pub fn create_rst_stream(
        &self,
        stream_id: SpdyStreamId,
        error_code: SpdyErrorCode,
    ) -> SpdySerializedFrame {
        self.spdy_framer
            .borrow()
            .serialize_rst_stream(&SpdyRstStreamIR::new(stream_id, error_code))
    }

    pub fn create_settings(&self, values: &SettingsMap) -> SpdySerializedFrame {
        let mut settings_ir = SpdySettingsIR::new();
        for (&id, &value) in values {
            settings_ir.add_setting(id, value);
        }
        self.spdy_framer.borrow().serialize_settings(&settings_ir)
    }

    pub fn create_ping_frame(&self, unique_id: SpdyPingId, is_ack: bool) -> SpdySerializedFrame {
        let mut ping_ir = SpdyPingIR::new(unique_id);
        ping_ir.set_is_ack(is_ack);
        self.spdy_framer.borrow().serialize_ping(&ping_ir)
    }

    /// `delta_window_size` is at most the largest window (RFC 9113 §6.9.1 The Flow-Control Window).
    pub fn create_window_update(
        &self,
        stream_id: SpdyStreamId,
        delta_window_size: u32,
    ) -> SpdySerializedFrame {
        let delta = i32::try_from(delta_window_size)
            .expect("a window update is at most the largest window, 2^31 - 1");
        SpdyFramer::serialize_window_update(&SpdyWindowUpdateIR::new(stream_id, delta))
    }

    /// A DATA frame; `flags` is DATA_FLAG_NONE or DATA_FLAG_FIN.
    pub fn create_data_frame(
        &self,
        stream_id: SpdyStreamId,
        data: &[u8],
        flags: u8,
    ) -> SpdySerializedFrame {
        let mut data_ir = SpdyDataIR::new(stream_id, data);
        data_ir.set_fin(flags & DATA_FLAG_FIN != 0);
        SpdyFramer::serialize_data(&data_ir)
    }

    pub fn create_priority(
        &self,
        stream_id: SpdyStreamId,
        dependency_id: SpdyStreamId,
        weight: i32,
        exclusive: bool,
    ) -> SpdySerializedFrame {
        self.spdy_framer
            .borrow()
            .serialize_priority(&SpdyPriorityIR::new(
                stream_id,
                dependency_id,
                weight,
                exclusive,
            ))
    }

    pub fn serialize_frame(&self, frame: &dyn SpdyFrameIR) -> SpdySerializedFrame {
        self.spdy_framer.borrow_mut().serialize_frame(frame)
    }

    /// The HEADERS, PUSH_PROMISE and DATA frames received.
    pub fn frames_received(&self) -> i32 {
        self.frames_received.get()
    }

    /// Applies the peer's SETTINGS_HEADER_TABLE_SIZE to the encoder.
    pub fn update_header_encoder_table_size(&self, value: u32) {
        self.spdy_framer
            .borrow_mut()
            .update_header_encoder_table_size(value);
    }

    /// The encoder's header table size setting.
    pub fn header_encoder_table_size(&self) -> u32 {
        u32::try_from(self.spdy_framer.borrow().header_encoder_table_size())
            .expect("a table size setting is a SETTINGS value")
    }
}
