//! quiche's Http2FrameDecoder over a server's HTTP/2 frames. The first byte is the number of cuts (mod 16), the
//! second picks the maximum payload size (even: the default 16384; odd: that byte halved), then two bytes per cut
//! give its offset into the rest, which is the frame stream.
//!
//! Nothing panics, and every call given bytes consumes some or ends a frame. The stream decoded whole, at the
//! cuts, and a byte at a time reaches the same outcome: the same listener calls with the same arguments, a
//! chunked field's bytes joined across calls, and the same DecodeDone and DecodeError results in order. An empty
//! chunk is dropped, since quiche itself reports one where a cut falls: PushPromisePayloadDecoder's
//! kReadPayload calls OnHpackFragment without the `avail > 0` test the other decoders make, and
//! AltSvcPayloadDecoder::DecodeStrings calls OnAltSvcOriginData with whatever of the origin the buffer holds.

#![no_main]

use apiclient_net_stack::quiche::http2::core::http2_constants::Http2ErrorCode;
use apiclient_net_stack::quiche::http2::core::http2_structures::{
    Http2FrameHeader, Http2GoAwayFields, Http2PingFields, Http2PriorityFields,
    Http2PriorityUpdateFields, Http2PushPromiseFields, Http2SettingFields,
};
use apiclient_net_stack::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use apiclient_net_stack::quiche::http2::decoder::decode_status::DecodeStatus;
use apiclient_net_stack::quiche::http2::decoder::http2_frame_decoder::Http2FrameDecoder;
use apiclient_net_stack::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

use libfuzzer_sys::fuzz_target;

/// The calls a listener received, a chunked field's bytes joined and empty chunks dropped.
#[derive(Default, PartialEq, Debug)]
struct Recorder {
    events: Vec<String>,
    chunk: Option<(&'static str, Vec<u8>)>,
}

impl Recorder {
    fn event(&mut self, e: String) {
        self.flush();
        self.events.push(e);
    }

    fn chunk(&mut self, kind: &'static str, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        match &mut self.chunk {
            Some((k, bytes)) if *k == kind => bytes.extend_from_slice(data),
            _ => {
                self.flush();
                self.chunk = Some((kind, data.to_vec()));
            }
        }
    }

    fn flush(&mut self) {
        if let Some((kind, bytes)) = self.chunk.take() {
            self.events.push(format!("{kind} {bytes:02x?}"));
        }
    }
}

impl Http2FrameDecoderListener for Recorder {
    fn on_frame_header(&mut self, header: &Http2FrameHeader) -> bool {
        self.event(format!("FrameHeader {header:?}"));
        true
    }
    fn on_data_start(&mut self, header: &Http2FrameHeader) {
        self.event(format!("DataStart {header:?}"));
    }
    fn on_data_payload(&mut self, data: &[u8]) {
        self.chunk("DataPayload", data);
    }
    fn on_data_end(&mut self) {
        self.event("DataEnd".into());
    }
    fn on_headers_start(&mut self, header: &Http2FrameHeader) {
        self.event(format!("HeadersStart {header:?}"));
    }
    fn on_headers_priority(&mut self, priority_fields: &Http2PriorityFields) {
        self.event(format!("HeadersPriority {priority_fields:?}"));
    }
    fn on_hpack_fragment(&mut self, data: &[u8]) {
        self.chunk("HpackFragment", data);
    }
    fn on_headers_end(&mut self) {
        self.event("HeadersEnd".into());
    }
    fn on_priority_frame(
        &mut self,
        header: &Http2FrameHeader,
        priority_fields: &Http2PriorityFields,
    ) {
        self.event(format!("PriorityFrame {header:?} {priority_fields:?}"));
    }
    fn on_continuation_start(&mut self, header: &Http2FrameHeader) {
        self.event(format!("ContinuationStart {header:?}"));
    }
    fn on_continuation_end(&mut self) {
        self.event("ContinuationEnd".into());
    }
    fn on_pad_length(&mut self, pad_length: usize) {
        self.event(format!("PadLength {pad_length}"));
    }
    fn on_padding(&mut self, padding: &[u8]) {
        self.chunk("Padding", padding);
    }
    fn on_rst_stream(&mut self, header: &Http2FrameHeader, error_code: Http2ErrorCode) {
        self.event(format!("RstStream {header:?} {error_code:?}"));
    }
    fn on_settings_start(&mut self, header: &Http2FrameHeader) {
        self.event(format!("SettingsStart {header:?}"));
    }
    fn on_setting(&mut self, setting_fields: &Http2SettingFields) {
        self.event(format!("Setting {setting_fields:?}"));
    }
    fn on_settings_end(&mut self) {
        self.event("SettingsEnd".into());
    }
    fn on_settings_ack(&mut self, header: &Http2FrameHeader) {
        self.event(format!("SettingsAck {header:?}"));
    }
    fn on_push_promise_start(
        &mut self,
        header: &Http2FrameHeader,
        promise: &Http2PushPromiseFields,
        total_padding_length: usize,
    ) {
        self.event(format!(
            "PushPromiseStart {header:?} {promise:?} {total_padding_length}"
        ));
    }
    fn on_push_promise_end(&mut self) {
        self.event("PushPromiseEnd".into());
    }
    fn on_ping(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields) {
        self.event(format!("Ping {header:?} {ping:?}"));
    }
    fn on_ping_ack(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields) {
        self.event(format!("PingAck {header:?} {ping:?}"));
    }
    fn on_go_away_start(&mut self, header: &Http2FrameHeader, goaway: &Http2GoAwayFields) {
        self.event(format!("GoAwayStart {header:?} {goaway:?}"));
    }
    fn on_go_away_opaque_data(&mut self, data: &[u8]) {
        self.chunk("GoAwayOpaqueData", data);
    }
    fn on_go_away_end(&mut self) {
        self.event("GoAwayEnd".into());
    }
    fn on_window_update(&mut self, header: &Http2FrameHeader, window_size_increment: u32) {
        self.event(format!("WindowUpdate {header:?} {window_size_increment}"));
    }
    fn on_alt_svc_start(
        &mut self,
        header: &Http2FrameHeader,
        origin_length: usize,
        value_length: usize,
    ) {
        self.event(format!(
            "AltSvcStart {header:?} {origin_length} {value_length}"
        ));
    }
    fn on_alt_svc_origin_data(&mut self, data: &[u8]) {
        self.chunk("AltSvcOriginData", data);
    }
    fn on_alt_svc_value_data(&mut self, data: &[u8]) {
        self.chunk("AltSvcValueData", data);
    }
    fn on_alt_svc_end(&mut self) {
        self.event("AltSvcEnd".into());
    }
    fn on_priority_update_start(
        &mut self,
        header: &Http2FrameHeader,
        priority_update: &Http2PriorityUpdateFields,
    ) {
        self.event(format!(
            "PriorityUpdateStart {header:?} {priority_update:?}"
        ));
    }
    fn on_priority_update_payload(&mut self, data: &[u8]) {
        self.chunk("PriorityUpdatePayload", data);
    }
    fn on_priority_update_end(&mut self) {
        self.event("PriorityUpdateEnd".into());
    }
    fn on_unknown_start(&mut self, header: &Http2FrameHeader) {
        self.event(format!("UnknownStart {header:?}"));
    }
    fn on_unknown_payload(&mut self, data: &[u8]) {
        self.chunk("UnknownPayload", data);
    }
    fn on_unknown_end(&mut self) {
        self.event("UnknownEnd".into());
    }
    fn on_padding_too_long(&mut self, header: &Http2FrameHeader, missing_length: usize) {
        self.event(format!("PaddingTooLong {header:?} {missing_length}"));
    }
    fn on_frame_size_error(&mut self, header: &Http2FrameHeader) {
        self.event(format!("FrameSizeError {header:?}"));
    }
}

/// Decodes `stream` in the pieces `cuts` (sorted offsets) make, then once more with no bytes; returns the
/// recorded calls and results, and whether the decoder is left discarding a payload.
fn decode(stream: &[u8], cuts: &[usize], maximum_payload_size: usize) -> (Vec<String>, bool) {
    let mut decoder = Http2FrameDecoder::new();
    decoder.set_maximum_payload_size(maximum_payload_size);
    let mut recorder = Recorder::default();
    let mut start = 0;
    for end in cuts.iter().copied().chain([stream.len(), stream.len()]) {
        let mut db = DecodeBuffer::new(&stream[start..end]);
        let mut idle_calls = 0;
        loop {
            let offset = db.offset();
            let had_data = db.has_data();
            let status = decoder.decode_frame(&mut db, &mut recorder);
            if status != DecodeStatus::DecodeInProgress {
                recorder.event(format!("{status}"));
            }
            if had_data && db.offset() == offset {
                // Without progress a call ends a frame (a discarded payload already skipped), and the next one
                // decodes the next frame.
                assert_ne!(
                    status,
                    DecodeStatus::DecodeInProgress,
                    "a call given bytes consumed none"
                );
                idle_calls += 1;
                assert!(idle_calls < 2, "two calls given bytes consumed none");
            } else {
                idle_calls = 0;
            }
            if !db.has_data() {
                break;
            }
        }
        start = end;
    }
    recorder.flush();
    (recorder.events, decoder.is_discarding_payload())
}

fuzz_target!(|input: &[u8]| {
    let [ncuts, max, rest @ ..] = input else {
        return;
    };
    let ncuts = usize::from(*ncuts % 16);
    if rest.len() < 2 * ncuts {
        return;
    }
    let (cut_bytes, stream) = rest.split_at(2 * ncuts);
    let maximum_payload_size = if max % 2 == 0 {
        16384
    } else {
        usize::from(max / 2)
    };
    let mut cuts: Vec<usize> = cut_bytes
        .chunks(2)
        .map(|c| usize::from(u16::from_be_bytes([c[0], c[1]])) % (stream.len() + 1))
        .collect();
    cuts.sort_unstable();

    let whole = decode(stream, &[], maximum_payload_size);
    let pieces = decode(stream, &cuts, maximum_payload_size);
    assert_eq!(whole, pieces, "cuts {cuts:?}");
    let every_byte: Vec<usize> = (1..stream.len()).collect();
    let bytes = decode(stream, &every_byte, maximum_payload_size);
    assert_eq!(whole, bytes);
});
