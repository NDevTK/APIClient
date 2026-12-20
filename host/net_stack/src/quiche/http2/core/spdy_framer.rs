//! quiche/http2/core/spdy_framer.cc at 0b2bc13f: serializes frame IRs into frames (RFC 9113 §6 Frame
//! Definitions), HPACK-encoding header blocks (RFC 7541) and continuing a block too large for one frame in
//! CONTINUATION frames (RFC 9113 §6.10 CONTINUATION).
//!
//! The SpdySerializedFrame methods are ported. quiche's ZeroCopyOutputBuffer overloads, its frame iterators
//! (CreateIterator, SpdyFrameSequence), GetSerializedFlags and SerializeDataFrameHeaderWithPaddingLengthField are
//! not: net/spdy, the framer's one user in Chrome, calls none of them.

use super::spdy_alt_svc_wire_format::SpdyAltSvcWireFormat;
use super::spdy_frame_builder::SpdyFrameBuilder;
use super::spdy_protocol::*;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::hpack::hpack_constants::DEFAULT_HEADER_TABLE_SIZE_SETTING;
use crate::quiche::http2::hpack::hpack_encoder::{HpackEncoder, IndexingPolicy};

/// Packs a parent stream id and the exclusive flag as the Stream Dependency field of HEADERS and PRIORITY frames
/// (RFC 9113 §6.3 PRIORITY).
fn pack_stream_dependency_values(exclusive: bool, parent_stream_id: SpdyStreamId) -> u32 {
    let parent = parent_stream_id & 0x7fffffff;
    let e_bit = if exclusive { 0x80000000 } else { 0 };
    parent | e_bit
}

/// No flags in a frame's Flags field.
const NO_FLAGS: u8 = 0;

/// The octets of a Pad Length field.
const PAD_LENGTH_FIELD_SIZE: usize = 1;

/// The octets of one SETTINGS parameter (RFC 9113 §6.5.1 SETTINGS Format).
const ONE_SETTING_PARAMETER_SIZE: usize = 6;

/// The size of `headers` in the SPDY/3 name-value block format, which the debug visitor is told as the header
/// list's uncompressed size: a 32-bit count, then each name and value with a 32-bit length.
fn get_uncompressed_serialized_length(headers: &HttpHeaderBlock) -> usize {
    const NUM_NAME_VALUE_PAIRS_SIZE: usize = size_of::<u32>();
    const LENGTH_OF_NAME_SIZE: usize = NUM_NAME_VALUE_PAIRS_SIZE;
    const LENGTH_OF_VALUE_SIZE: usize = NUM_NAME_VALUE_PAIRS_SIZE;
    let mut total_length = NUM_NAME_VALUE_PAIRS_SIZE;
    for (name, value) in headers.iter() {
        total_length += LENGTH_OF_NAME_SIZE + name.len() + LENGTH_OF_VALUE_SIZE + value.len();
    }
    total_length
}

/// Writes as much of `hpack_encoding` as fits after what `builder` holds, then the padding, into the first frame,
/// and the rest into CONTINUATION frames of at most HTTP2_MAX_CONTROL_FRAME_SEND_SIZE octets, the last with
/// END_HEADERS. `frame_type` is HEADERS or PUSH_PROMISE.
fn write_payload_with_continuation(
    builder: &mut SpdyFrameBuilder,
    hpack_encoding: &[u8],
    stream_id: SpdyStreamId,
    frame_type: SpdyFrameType,
    padding_payload_len: i32,
) -> bool {
    let end_flag = match frame_type {
        SpdyFrameType::HEADERS => HEADERS_FLAG_END_HEADERS,
        SpdyFrameType::PUSH_PROMISE => PUSH_PROMISE_FLAG_END_PUSH_PROMISE,
        _ => {
            debug_assert!(
                false,
                "CONTINUATION frames cannot be used with frame type {}",
                frame_type_to_string(frame_type)
            );
            0
        }
    };
    let mut flags = 0;

    let padding_payload_len = padding_payload_len as usize;
    let mut bytes_remaining = hpack_encoding.len()
        - hpack_encoding
            .len()
            .min(HTTP2_MAX_CONTROL_FRAME_SEND_SIZE - builder.length() - padding_payload_len);
    let mut ret = builder.write_bytes(&hpack_encoding[..hpack_encoding.len() - bytes_remaining]);
    if padding_payload_len > 0 {
        ret &= builder.write_bytes(&vec![0; padding_payload_len]);
    }

    // CONTINUATION frames for the overflow.
    while bytes_remaining > 0 && ret {
        let bytes_to_write = bytes_remaining
            .min(HTTP2_MAX_CONTROL_FRAME_SEND_SIZE - CONTINUATION_FRAME_MINIMUM_SIZE);
        if bytes_remaining == bytes_to_write {
            flags |= end_flag;
        }
        ret &= builder.begin_new_frame_with_length(
            SpdyFrameType::CONTINUATION,
            flags,
            stream_id,
            bytes_to_write,
        );
        let start = hpack_encoding.len() - bytes_remaining;
        ret &= builder.write_bytes(&hpack_encoding[start..start + bytes_to_write]);
        bytes_remaining -= bytes_to_write;
    }
    ret
}

/// SpdyFramer::CompressionOption: how the HPACK encoder compresses header blocks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CompressionOption {
    EnableCompression,
    /// No dynamic table and no Huffman coding.
    DisableCompression,
    DisableHuffman,
}

pub struct SpdyFramer {
    /// Made on first use, with the compression option applied.
    hpack_encoder: Option<HpackEncoder>,
    debug_visitor: Option<Box<dyn SpdyFramerDebugVisitorInterface>>,
    compression_option: CompressionOption,
}

impl SpdyFramer {
    pub fn new(option: CompressionOption) -> Self {
        const {
            assert!(
                HTTP2_MAX_CONTROL_FRAME_SEND_SIZE <= HTTP2_DEFAULT_FRAME_SIZE_LIMIT as usize,
                "the send limit is at most the receive limit"
            )
        };
        Self {
            hpack_encoder: None,
            debug_visitor: None,
            compression_option: option,
        }
    }

    pub fn set_debug_visitor(
        &mut self,
        debug_visitor: Option<Box<dyn SpdyFramerDebugVisitorInterface>>,
    ) {
        self.debug_visitor = debug_visitor;
    }

    /// A DATA frame with its padding.
    pub fn serialize_data(data_ir: &SpdyDataIR) -> SpdySerializedFrame {
        let mut flags = DATA_FLAG_NONE;
        let mut num_padding_fields = 0;
        if data_ir.fin() {
            flags = DATA_FLAG_FIN;
        }
        if data_ir.padded() {
            flags |= DATA_FLAG_PADDED;
            num_padding_fields += 1;
        }
        let size_with_padding = num_padding_fields
            + data_ir.data_len()
            + data_ir.padding_payload_len() as usize
            + DATA_FRAME_MINIMUM_SIZE;

        let mut builder = SpdyFrameBuilder::new(size_with_padding);
        builder.begin_new_frame(SpdyFrameType::DATA, flags, data_ir.stream_id());
        if data_ir.padded() {
            builder.write_uint8((data_ir.padding_payload_len() & 0xff) as u8);
        }
        builder.write_bytes(data_ir.data());
        if data_ir.padding_payload_len() > 0 {
            builder.write_bytes(&vec![0; data_ir.padding_payload_len() as usize]);
        }
        debug_assert_eq!(size_with_padding, builder.length());
        builder.take()
    }

    pub fn serialize_window_update(window_update: &SpdyWindowUpdateIR) -> SpdySerializedFrame {
        let mut builder = SpdyFrameBuilder::new(WINDOW_UPDATE_FRAME_SIZE);
        builder.begin_new_frame(
            SpdyFrameType::WINDOW_UPDATE,
            NO_FLAGS,
            window_update.stream_id(),
        );
        builder.write_uint32(window_update.delta() as u32);
        debug_assert_eq!(WINDOW_UPDATE_FRAME_SIZE, builder.length());
        builder.take()
    }

    pub fn serialize_rst_stream(&self, rst_stream: &SpdyRstStreamIR) -> SpdySerializedFrame {
        let expected_length = RST_STREAM_FRAME_SIZE;
        let mut builder = SpdyFrameBuilder::new(expected_length);
        builder.begin_new_frame(SpdyFrameType::RST_STREAM, 0, rst_stream.stream_id());
        builder.write_uint32(rst_stream.error_code() as u32);
        debug_assert_eq!(expected_length, builder.length());
        builder.take()
    }

    /// A SETTINGS frame; an ACK has no parameters.
    pub fn serialize_settings(&self, settings: &SpdySettingsIR) -> SpdySerializedFrame {
        let mut flags = 0;
        if settings.is_ack() {
            flags |= SETTINGS_FLAG_ACK;
        }
        let values = settings.values();
        let size = SETTINGS_FRAME_MINIMUM_SIZE + values.len() * ONE_SETTING_PARAMETER_SIZE;
        let mut builder = SpdyFrameBuilder::new(size);
        builder.begin_new_frame(SpdyFrameType::SETTINGS, flags, 0);

        if settings.is_ack() {
            return builder.take();
        }

        debug_assert_eq!(SETTINGS_FRAME_MINIMUM_SIZE, builder.length());
        for (&setting_id, &value) in values {
            builder.write_uint16(setting_id);
            builder.write_uint32(value);
        }
        debug_assert_eq!(size, builder.length());
        builder.take()
    }

    pub fn serialize_ping(&self, ping: &SpdyPingIR) -> SpdySerializedFrame {
        let mut builder = SpdyFrameBuilder::new(PING_FRAME_SIZE);
        let mut flags = 0;
        if ping.is_ack() {
            flags |= PING_FLAG_ACK;
        }
        builder.begin_new_frame(SpdyFrameType::PING, flags, 0);
        builder.write_uint64(ping.id());
        debug_assert_eq!(PING_FRAME_SIZE, builder.length());
        builder.take()
    }

    /// A GOAWAY frame with its debug data.
    pub fn serialize_go_away(&self, goaway: &SpdyGoAwayIR) -> SpdySerializedFrame {
        let expected_length = GOAWAY_FRAME_MINIMUM_SIZE + goaway.description().len();
        let mut builder = SpdyFrameBuilder::new(expected_length);
        builder.begin_new_frame(SpdyFrameType::GOAWAY, 0, 0);
        builder.write_uint32(goaway.last_good_stream_id());
        builder.write_uint32(goaway.error_code() as u32);
        if !goaway.description().is_empty() {
            builder.write_bytes(goaway.description());
        }
        debug_assert_eq!(expected_length, builder.length());
        builder.take()
    }

    /// A HEADERS frame and the CONTINUATION frames its encoded block needs past
    /// HTTP2_MAX_CONTROL_FRAME_SEND_SIZE. The encoder's dynamic table advances.
    pub fn serialize_headers(&mut self, headers: &SpdyHeadersIR) -> SpdySerializedFrame {
        let mut flags = 0;
        if headers.fin() {
            flags |= CONTROL_FLAG_FIN;
        }
        // Cleared below when the block continues in a CONTINUATION frame.
        flags |= HEADERS_FLAG_END_HEADERS;
        if headers.has_priority() {
            flags |= HEADERS_FLAG_PRIORITY;
        }
        if headers.padded() {
            flags |= HEADERS_FLAG_PADDED;
        }

        let mut size = HEADERS_FRAME_MINIMUM_SIZE;
        if headers.padded() {
            size += PAD_LENGTH_FIELD_SIZE;
            size += headers.padding_payload_len() as usize;
        }
        let mut weight = 0;
        if headers.has_priority() {
            weight = clamp_http2_weight(headers.weight());
            size += 5;
        }

        let hpack_encoding = self
            .get_hpack_encoder()
            .encode_header_block(headers.header_block());
        size += hpack_encoding.len();
        if size > HTTP2_MAX_CONTROL_FRAME_SEND_SIZE {
            size += get_number_required_continuation_frames(size) * CONTINUATION_FRAME_MINIMUM_SIZE;
            flags &= !HEADERS_FLAG_END_HEADERS;
        }

        // The first frame's Length field; the rest of the block goes in CONTINUATION frames.
        let mut length_field = 0;
        if headers.padded() {
            length_field += PAD_LENGTH_FIELD_SIZE;
        }
        if headers.has_priority() {
            // The Stream Dependency field.
            length_field += 4;
            // The Weight field.
            length_field += 1;
        }
        length_field += headers.padding_payload_len() as usize;
        length_field += hpack_encoding.len();
        length_field = length_field.min(HTTP2_MAX_CONTROL_FRAME_SEND_SIZE - FRAME_HEADER_SIZE);

        let mut builder = SpdyFrameBuilder::new(size);
        builder.begin_new_frame_with_length(
            SpdyFrameType::HEADERS,
            flags,
            headers.stream_id(),
            length_field,
        );
        debug_assert_eq!(HEADERS_FRAME_MINIMUM_SIZE, builder.length());

        let mut padding_payload_len = 0;
        if headers.padded() {
            builder.write_uint8(headers.padding_payload_len() as u8);
            padding_payload_len = headers.padding_payload_len();
        }
        if headers.has_priority() {
            builder.write_uint32(pack_stream_dependency_values(
                headers.exclusive(),
                headers.parent_stream_id(),
            ));
            // The Weight field is the weight less one (RFC 7540 §6.2 HEADERS).
            builder.write_uint8((weight - 1) as u8);
        }
        write_payload_with_continuation(
            &mut builder,
            &hpack_encoding,
            headers.stream_id(),
            SpdyFrameType::HEADERS,
            padding_payload_len,
        );

        if let Some(debug_visitor) = self.debug_visitor.as_mut() {
            let header_list_size = get_uncompressed_serialized_length(headers.header_block());
            debug_visitor.on_send_compressed_frame(
                headers.stream_id(),
                SpdyFrameType::HEADERS,
                header_list_size,
                builder.length(),
            );
        }

        builder.take()
    }

    /// A PUSH_PROMISE frame and the CONTINUATION frames its encoded block needs.
    pub fn serialize_push_promise(
        &mut self,
        push_promise: &SpdyPushPromiseIR,
    ) -> SpdySerializedFrame {
        // Cleared below when the block continues in a CONTINUATION frame.
        let mut flags = PUSH_PROMISE_FLAG_END_PUSH_PROMISE;
        let mut size = PUSH_PROMISE_FRAME_MINIMUM_SIZE;
        if push_promise.padded() {
            flags |= PUSH_PROMISE_FLAG_PADDED;
            size += PAD_LENGTH_FIELD_SIZE;
            size += push_promise.padding_payload_len() as usize;
        }

        let hpack_encoding = self
            .get_hpack_encoder()
            .encode_header_block(push_promise.header_block());
        size += hpack_encoding.len();
        if size > HTTP2_MAX_CONTROL_FRAME_SEND_SIZE {
            size += get_number_required_continuation_frames(size) * CONTINUATION_FRAME_MINIMUM_SIZE;
            flags &= !PUSH_PROMISE_FLAG_END_PUSH_PROMISE;
        }

        let mut builder = SpdyFrameBuilder::new(size);
        let length = size.min(HTTP2_MAX_CONTROL_FRAME_SEND_SIZE) - FRAME_HEADER_SIZE;
        builder.begin_new_frame_with_length(
            SpdyFrameType::PUSH_PROMISE,
            flags,
            push_promise.stream_id(),
            length,
        );
        let mut padding_payload_len = 0;
        if push_promise.padded() {
            builder.write_uint8(push_promise.padding_payload_len() as u8);
            builder.write_uint32(push_promise.promised_stream_id());
            debug_assert_eq!(
                PUSH_PROMISE_FRAME_MINIMUM_SIZE + PAD_LENGTH_FIELD_SIZE,
                builder.length()
            );
            padding_payload_len = push_promise.padding_payload_len();
        } else {
            builder.write_uint32(push_promise.promised_stream_id());
            debug_assert_eq!(PUSH_PROMISE_FRAME_MINIMUM_SIZE, builder.length());
        }

        write_payload_with_continuation(
            &mut builder,
            &hpack_encoding,
            push_promise.stream_id(),
            SpdyFrameType::PUSH_PROMISE,
            padding_payload_len,
        );

        if let Some(debug_visitor) = self.debug_visitor.as_mut() {
            let header_list_size = get_uncompressed_serialized_length(push_promise.header_block());
            debug_visitor.on_send_compressed_frame(
                push_promise.stream_id(),
                SpdyFrameType::PUSH_PROMISE,
                header_list_size,
                builder.length(),
            );
        }

        builder.take()
    }

    /// A CONTINUATION frame carrying an encoding made elsewhere.
    pub fn serialize_continuation(&self, continuation: &SpdyContinuationIR) -> SpdySerializedFrame {
        let encoding = continuation.encoding();
        let frame_size = CONTINUATION_FRAME_MINIMUM_SIZE + encoding.len();
        let mut builder = SpdyFrameBuilder::new(frame_size);
        let flags = if continuation.end_headers() {
            HEADERS_FLAG_END_HEADERS
        } else {
            0
        };
        builder.begin_new_frame(SpdyFrameType::CONTINUATION, flags, continuation.stream_id());
        debug_assert_eq!(FRAME_HEADER_SIZE, builder.length());
        builder.write_bytes(encoding);
        builder.take()
    }

    /// An ALTSVC frame (RFC 7838 §4 The ALTSVC HTTP/2 Frame): Origin-Len, Origin and the Alt-Svc field value.
    pub fn serialize_alt_svc(&self, altsvc_ir: &SpdyAltSvcIR) -> SpdySerializedFrame {
        let value = SpdyAltSvcWireFormat::serialize_header_field_value(altsvc_ir.altsvc_vector());
        let size = GET_ALT_SVC_FRAME_MINIMUM_SIZE + altsvc_ir.origin().len() + value.len();
        let mut builder = SpdyFrameBuilder::new(size);
        builder.begin_new_frame(SpdyFrameType::ALTSVC, NO_FLAGS, altsvc_ir.stream_id());
        builder.write_uint16(altsvc_ir.origin().len() as u16);
        builder.write_bytes(altsvc_ir.origin());
        builder.write_bytes(&value);
        debug_assert!(GET_ALT_SVC_FRAME_MINIMUM_SIZE < builder.length());
        builder.take()
    }

    pub fn serialize_priority(&self, priority: &SpdyPriorityIR) -> SpdySerializedFrame {
        let mut builder = SpdyFrameBuilder::new(PRIORITY_FRAME_SIZE);
        builder.begin_new_frame(SpdyFrameType::PRIORITY, NO_FLAGS, priority.stream_id());
        builder.write_uint32(pack_stream_dependency_values(
            priority.exclusive(),
            priority.parent_stream_id(),
        ));
        // The Weight field is the weight less one (RFC 7540 §6.3 PRIORITY).
        builder.write_uint8((priority.weight() - 1) as u8);
        debug_assert_eq!(PRIORITY_FRAME_SIZE, builder.length());
        builder.take()
    }

    pub fn serialize_priority_update(
        &self,
        priority_update: &SpdyPriorityUpdateIR,
    ) -> SpdySerializedFrame {
        let total_size =
            PRIORITY_UPDATE_FRAME_MINIMUM_SIZE + priority_update.priority_field_value().len();
        let mut builder = SpdyFrameBuilder::new(total_size);
        builder.begin_new_frame(
            SpdyFrameType::PRIORITY_UPDATE,
            NO_FLAGS,
            priority_update.stream_id(),
        );
        builder.write_uint32(priority_update.prioritized_stream_id());
        builder.write_bytes(priority_update.priority_field_value());
        debug_assert_eq!(total_size, builder.length());
        builder.take()
    }

    pub fn serialize_accept_ch(&self, accept_ch: &SpdyAcceptChIR) -> SpdySerializedFrame {
        let total_size = accept_ch.size();
        let mut builder = SpdyFrameBuilder::new(total_size);
        builder.begin_new_frame(SpdyFrameType::ACCEPT_CH, NO_FLAGS, accept_ch.stream_id());
        for entry in accept_ch.entries() {
            builder.write_uint16(entry.origin.len() as u16);
            builder.write_bytes(&entry.origin);
            builder.write_uint16(entry.value.len() as u16);
            builder.write_bytes(&entry.value);
        }
        debug_assert_eq!(total_size, builder.length());
        builder.take()
    }

    /// A frame of any type octet with the IR's length, flags and payload as given.
    pub fn serialize_unknown(&self, unknown: &SpdyUnknownIR) -> SpdySerializedFrame {
        let total_size = FRAME_HEADER_SIZE + unknown.payload().len();
        let mut builder = SpdyFrameBuilder::new(total_size);
        builder.begin_new_unchecked_frame(
            unknown.type_(),
            unknown.flags(),
            unknown.stream_id(),
            unknown.length(),
        );
        builder.write_bytes(unknown.payload());
        builder.take()
    }

    /// The frame `frame` is, serialized by its type's method.
    pub fn serialize_frame(&mut self, frame: &dyn SpdyFrameIR) -> SpdySerializedFrame {
        let mut visitor = FrameSerializationVisitor {
            framer: self,
            frame: SpdySerializedFrame::default(),
        };
        frame.visit(&mut visitor);
        visitor.frame
    }

    pub fn compression_option(&self) -> CompressionOption {
        self.compression_option
    }

    pub fn set_hpack_indexing_policy(&mut self, policy: IndexingPolicy) {
        self.get_hpack_encoder().set_indexing_policy(policy);
    }

    /// Applies a peer's SETTINGS_HEADER_TABLE_SIZE to the encoder.
    pub fn update_header_encoder_table_size(&mut self, value: u32) {
        self.get_hpack_encoder()
            .apply_header_table_size_setting(value);
    }

    /// The encoder's table size setting, or the protocol's default before the encoder is made.
    pub fn header_encoder_table_size(&self) -> usize {
        match &self.hpack_encoder {
            None => DEFAULT_HEADER_TABLE_SIZE_SETTING as usize,
            Some(hpack_encoder) => hpack_encoder.current_header_table_size_setting(),
        }
    }

    /// The HPACK encoder, made on first use with the compression option applied.
    pub fn get_hpack_encoder(&mut self) -> &mut HpackEncoder {
        let compression_option = self.compression_option;
        self.hpack_encoder.get_or_insert_with(|| {
            let mut hpack_encoder = HpackEncoder::new();
            match compression_option {
                CompressionOption::DisableCompression => hpack_encoder.disable_compression(),
                CompressionOption::DisableHuffman => hpack_encoder.disable_huffman(),
                CompressionOption::EnableCompression => {}
            }
            hpack_encoder
        })
    }

    /// The encoder if one is made.
    pub fn hpack_encoder(&self) -> Option<&HpackEncoder> {
        self.hpack_encoder.as_ref()
    }
}

/// Serializes the frame it visits with its framer.
struct FrameSerializationVisitor<'f> {
    framer: &'f mut SpdyFramer,
    frame: SpdySerializedFrame,
}

impl SpdyFrameVisitor for FrameSerializationVisitor<'_> {
    fn visit_data(&mut self, data: &SpdyDataIR) {
        self.frame = SpdyFramer::serialize_data(data);
    }
    fn visit_rst_stream(&mut self, rst_stream: &SpdyRstStreamIR) {
        self.frame = self.framer.serialize_rst_stream(rst_stream);
    }
    fn visit_settings(&mut self, settings: &SpdySettingsIR) {
        self.frame = self.framer.serialize_settings(settings);
    }
    fn visit_ping(&mut self, ping: &SpdyPingIR) {
        self.frame = self.framer.serialize_ping(ping);
    }
    fn visit_go_away(&mut self, goaway: &SpdyGoAwayIR) {
        self.frame = self.framer.serialize_go_away(goaway);
    }
    fn visit_headers(&mut self, headers: &SpdyHeadersIR) {
        self.frame = self.framer.serialize_headers(headers);
    }
    fn visit_window_update(&mut self, window_update: &SpdyWindowUpdateIR) {
        self.frame = SpdyFramer::serialize_window_update(window_update);
    }
    fn visit_push_promise(&mut self, push_promise: &SpdyPushPromiseIR) {
        self.frame = self.framer.serialize_push_promise(push_promise);
    }
    fn visit_continuation(&mut self, continuation: &SpdyContinuationIR) {
        self.frame = self.framer.serialize_continuation(continuation);
    }
    fn visit_alt_svc(&mut self, altsvc: &SpdyAltSvcIR) {
        self.frame = self.framer.serialize_alt_svc(altsvc);
    }
    fn visit_priority(&mut self, priority: &SpdyPriorityIR) {
        self.frame = self.framer.serialize_priority(priority);
    }
    fn visit_priority_update(&mut self, priority_update: &SpdyPriorityUpdateIR) {
        self.frame = self.framer.serialize_priority_update(priority_update);
    }
    fn visit_accept_ch(&mut self, accept_ch: &SpdyAcceptChIR) {
        self.frame = self.framer.serialize_accept_ch(accept_ch);
    }
    fn visit_unknown(&mut self, unknown: &SpdyUnknownIR) {
        self.frame = self.framer.serialize_unknown(unknown);
    }
}
