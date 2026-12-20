//! quiche's Http2DecoderAdapter over a server's HTTP/2 frames, as quiche's http2_frame_decoder_adapter_fuzzer
//! drives it with SpdyNoOpVisitor, and then with a recording visitor. The first byte is the number of cuts
//! (mod 16); the second picks the maximum frame size (even: the default 16384; odd: that byte halved); the third
//! sets options (bit 0: an extension visitor takes unknown frames; bit 1: the visitor calls an unknown frame's
//! stream valid); then two bytes per cut give its offset into the rest, which is the frame stream.
//!
//! Nothing panics, with the adapter's assertions on. The stream decoded whole, at the cuts, and a byte at a time
//! reaches the same outcome: the same visitor, handler, extension and debug calls, a chunked payload's bytes
//! joined across calls; the same state, error and HTTP/1 guess; all of the input consumed unless an error
//! stopped it. An error is reported once, as the last call. Which HPACK error is not compared: as the
//! hpack_decoder target says, quiche's HpackDecoder can report a later error in the same fragment over the one
//! HpackDecoderState detected first, so a cut between the two changes the code. SpdySession maps every HPACK
//! code to the same GOAWAY error and net error.

#![no_main]

use apiclient_net_stack::quiche::http2::core::http2_frame_decoder_adapter::{
    ExtensionVisitorInterface, Http2DecoderAdapter, SpdyFramerError, SpdyFramerVisitorInterface,
    SpdyState,
};
use apiclient_net_stack::quiche::http2::core::spdy_alt_svc_wire_format::AlternativeServiceVector;
use apiclient_net_stack::quiche::http2::core::spdy_headers_handler_interface::SpdyHeadersHandlerInterface;
use apiclient_net_stack::quiche::http2::core::spdy_no_op_visitor::SpdyNoOpVisitor;
use apiclient_net_stack::quiche::http2::core::spdy_protocol::{
    SpdyErrorCode, SpdyFrameType, SpdyFramerDebugVisitorInterface, SpdyPingId, SpdySettingsId,
    SpdyStreamId,
};

use libfuzzer_sys::fuzz_target;

/// The calls the adapter made, a chunked payload's bytes joined and empty chunks dropped. An unknown frame's
/// payload goes to the extension and the visitor chunk by chunk, so each kind of chunk is joined apart.
#[derive(Default)]
struct Recorder {
    with_extension: bool,
    unknown_frames_valid: bool,
    events: Vec<String>,
    chunks: Vec<(String, Vec<u8>)>,
}

impl Recorder {
    fn event(&mut self, e: String) {
        self.flush();
        self.events.push(e);
    }

    fn chunk(&mut self, kind: String, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        match self.chunks.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, bytes)) => bytes.extend_from_slice(data),
            None => self.chunks.push((kind, data.to_vec())),
        }
    }

    fn flush(&mut self) {
        for (kind, bytes) in std::mem::take(&mut self.chunks) {
            self.events.push(format!("{kind} {bytes:02x?}"));
        }
    }
}

impl SpdyFramerVisitorInterface for Recorder {
    fn on_error(&mut self, error: SpdyFramerError, detailed_error: &str) {
        self.event(format!("Error {} {detailed_error}", error_class(error)));
    }
    fn on_common_header(
        &mut self,
        stream_id: SpdyStreamId,
        length: usize,
        frame_type: u8,
        flags: u8,
    ) {
        self.event(format!(
            "CommonHeader {stream_id} {length} {frame_type} {flags}"
        ));
    }
    fn on_data_frame_header(&mut self, stream_id: SpdyStreamId, length: usize, fin: bool) {
        self.event(format!("DataFrameHeader {stream_id} {length} {fin}"));
    }
    fn on_stream_frame_data(&mut self, stream_id: SpdyStreamId, data: &[u8]) {
        self.chunk(format!("StreamFrameData {stream_id}"), data);
    }
    fn on_stream_end(&mut self, stream_id: SpdyStreamId) {
        self.event(format!("StreamEnd {stream_id}"));
    }
    fn on_stream_pad_length(&mut self, stream_id: SpdyStreamId, value: usize) {
        self.event(format!("StreamPadLength {stream_id} {value}"));
    }
    fn on_stream_padding(&mut self, stream_id: SpdyStreamId, len: usize) {
        // Padding comes as a length; its count is joined like any other chunk's bytes.
        self.chunk(format!("StreamPadding {stream_id}"), &vec![0; len]);
    }
    fn on_header_frame_start(&mut self, stream_id: SpdyStreamId) {
        self.event(format!("HeaderFrameStart {stream_id}"));
    }
    fn headers_handler(&mut self) -> &mut dyn SpdyHeadersHandlerInterface {
        self
    }
    fn on_header_frame_end(&mut self, stream_id: SpdyStreamId) {
        self.event(format!("HeaderFrameEnd {stream_id}"));
    }
    fn on_rst_stream(&mut self, stream_id: SpdyStreamId, error_code: SpdyErrorCode) {
        self.event(format!("RstStream {stream_id} {error_code:?}"));
    }
    fn on_settings(&mut self) {
        self.event("Settings".into());
    }
    fn on_setting(&mut self, id: SpdySettingsId, value: u32) {
        self.event(format!("Setting {id} {value}"));
    }
    fn on_settings_ack(&mut self) {
        self.event("SettingsAck".into());
    }
    fn on_settings_end(&mut self) {
        self.event("SettingsEnd".into());
    }
    fn on_ping(&mut self, unique_id: SpdyPingId, is_ack: bool) {
        self.event(format!("Ping {unique_id} {is_ack}"));
    }
    fn on_go_away(&mut self, last_accepted_stream_id: SpdyStreamId, error_code: SpdyErrorCode) {
        self.event(format!("GoAway {last_accepted_stream_id} {error_code:?}"));
    }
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
    ) {
        self.event(format!(
            "Headers {stream_id} {payload_length} {has_priority} {weight} {parent_stream_id} {exclusive} {fin} {end}"
        ));
    }
    fn on_window_update(&mut self, stream_id: SpdyStreamId, delta_window_size: i32) {
        self.event(format!("WindowUpdate {stream_id} {delta_window_size}"));
    }
    fn on_go_away_frame_data(&mut self, goaway_data: &[u8]) -> bool {
        if goaway_data.is_empty() {
            self.event("GoAwayFrameDataEnd".into());
        } else {
            self.chunk("GoAwayFrameData".into(), goaway_data);
        }
        true
    }
    fn on_push_promise(
        &mut self,
        stream_id: SpdyStreamId,
        promised_stream_id: SpdyStreamId,
        end: bool,
    ) {
        self.event(format!(
            "PushPromise {stream_id} {promised_stream_id} {end}"
        ));
    }
    fn on_continuation(&mut self, stream_id: SpdyStreamId, payload_length: usize, end: bool) {
        self.event(format!("Continuation {stream_id} {payload_length} {end}"));
    }
    fn on_alt_svc(
        &mut self,
        stream_id: SpdyStreamId,
        origin: &[u8],
        altsvc_vector: &AlternativeServiceVector,
    ) {
        self.event(format!(
            "AltSvc {stream_id} {origin:02x?} {altsvc_vector:?}"
        ));
    }
    fn on_priority(
        &mut self,
        stream_id: SpdyStreamId,
        parent_stream_id: SpdyStreamId,
        weight: i32,
        exclusive: bool,
    ) {
        self.event(format!(
            "Priority {stream_id} {parent_stream_id} {weight} {exclusive}"
        ));
    }
    fn on_priority_update(
        &mut self,
        prioritized_stream_id: SpdyStreamId,
        priority_field_value: &[u8],
    ) {
        self.event(format!(
            "PriorityUpdate {prioritized_stream_id} {priority_field_value:02x?}"
        ));
    }
    fn on_unknown_frame(&mut self, stream_id: SpdyStreamId, frame_type: u8) -> bool {
        self.event(format!("UnknownFrame {stream_id} {frame_type}"));
        self.unknown_frames_valid
    }
    fn on_unknown_frame_start(
        &mut self,
        stream_id: SpdyStreamId,
        length: usize,
        frame_type: u8,
        flags: u8,
    ) {
        self.event(format!(
            "UnknownFrameStart {stream_id} {length} {frame_type} {flags}"
        ));
    }
    fn on_unknown_frame_payload(&mut self, stream_id: SpdyStreamId, payload: &[u8]) {
        self.chunk(format!("UnknownFramePayload {stream_id}"), payload);
    }
    fn extension_visitor(&mut self) -> Option<&mut dyn ExtensionVisitorInterface> {
        if self.with_extension {
            Some(self)
        } else {
            None
        }
    }
    fn debug_visitor(&mut self) -> Option<&mut dyn SpdyFramerDebugVisitorInterface> {
        Some(self)
    }
}

impl SpdyHeadersHandlerInterface for Recorder {
    fn on_header_block_start(&mut self) {
        self.event("HeaderBlockStart".into());
    }
    fn on_header(&mut self, key: &[u8], value: &[u8]) {
        self.event(format!("Header {key:02x?} {value:02x?}"));
    }
    fn on_header_block_end(
        &mut self,
        uncompressed_header_bytes: usize,
        compressed_header_bytes: usize,
    ) {
        self.event(format!(
            "HeaderBlockEnd {uncompressed_header_bytes} {compressed_header_bytes}"
        ));
    }
}

impl ExtensionVisitorInterface for Recorder {
    fn on_setting(&mut self, id: SpdySettingsId, value: u32) {
        self.event(format!("ExtensionSetting {id} {value}"));
    }
    fn on_frame_header(
        &mut self,
        stream_id: SpdyStreamId,
        length: usize,
        frame_type: u8,
        flags: u8,
    ) -> bool {
        self.event(format!(
            "ExtensionFrameHeader {stream_id} {length} {frame_type} {flags}"
        ));
        true
    }
    fn on_frame_payload(&mut self, data: &[u8]) {
        self.chunk("ExtensionFramePayload".into(), data);
    }
}

impl SpdyFramerDebugVisitorInterface for Recorder {
    fn on_receive_compressed_frame(
        &mut self,
        stream_id: SpdyStreamId,
        frame_type: SpdyFrameType,
        frame_len: usize,
    ) {
        self.event(format!(
            "ReceiveCompressedFrame {stream_id} {frame_type:?} {frame_len}"
        ));
    }
}

/// The error's name, or HPACK for every HPACK error.
fn error_class(error: SpdyFramerError) -> String {
    let name = format!("{error:?}");
    if name.starts_with("SPDY_HPACK_") {
        "HPACK".into()
    } else {
        name
    }
}

/// What a decode ended with: the recorded calls, the state, the error and the HTTP/1 guess.
type Outcome = (Vec<String>, SpdyState, String, bool);

/// Decodes `stream` in the pieces `cuts` (sorted offsets) make.
fn decode(stream: &[u8], cuts: &[usize], maximum_frame_size: usize, options: u8) -> Outcome {
    let mut deframer = Http2DecoderAdapter::new();
    deframer.set_max_frame_size(maximum_frame_size);
    let mut recorder = Recorder {
        with_extension: options & 1 != 0,
        unknown_frames_valid: options & 2 != 0,
        ..Default::default()
    };
    let mut start = 0;
    for end in cuts.iter().copied().chain([stream.len()]) {
        let piece = &stream[start..end];
        let had_error = deframer.has_error();
        let processed = deframer.process_input(piece, &mut recorder);
        if had_error {
            assert_eq!(processed, 0, "bytes consumed after an error");
        } else if !deframer.has_error() {
            assert_eq!(processed, piece.len(), "bytes left over without an error");
        }
        start = end;
    }
    recorder.flush();
    let errors = recorder
        .events
        .iter()
        .filter(|e| e.starts_with("Error "))
        .count();
    assert_eq!(
        errors,
        usize::from(deframer.has_error()),
        "{:?}",
        recorder.events
    );
    if deframer.has_error() {
        assert!(
            recorder
                .events
                .last()
                .is_some_and(|e| e.starts_with("Error ")),
            "a call after the error"
        );
        assert_eq!(deframer.state(), SpdyState::SPDY_ERROR);
    }
    (
        recorder.events,
        deframer.state(),
        error_class(deframer.spdy_framer_error()),
        deframer.probable_http_response(),
    )
}

fuzz_target!(|input: &[u8]| {
    let [ncuts, max, options, rest @ ..] = input else {
        return;
    };
    let ncuts = usize::from(*ncuts % 16);
    if rest.len() < 2 * ncuts {
        return;
    }
    let (cut_bytes, stream) = rest.split_at(2 * ncuts);
    let maximum_frame_size = if max % 2 == 0 {
        16384
    } else {
        usize::from(max / 2)
    };
    let mut cuts: Vec<usize> = cut_bytes
        .chunks(2)
        .map(|c| usize::from(u16::from_be_bytes([c[0], c[1]])) % (stream.len() + 1))
        .collect();
    cuts.sort_unstable();

    // quiche's DecoderFuzzTest.
    let mut deframer = Http2DecoderAdapter::new();
    deframer.process_input(stream, &mut SpdyNoOpVisitor);

    let whole = decode(stream, &[], maximum_frame_size, *options);
    let pieces = decode(stream, &cuts, maximum_frame_size, *options);
    assert_eq!(whole, pieces, "cuts {cuts:?}");
    let every_byte: Vec<usize> = (1..stream.len()).collect();
    let bytes = decode(stream, &every_byte, maximum_frame_size, *options);
    assert_eq!(whole, bytes);
});
