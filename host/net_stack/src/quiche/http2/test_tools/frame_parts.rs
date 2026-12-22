//! quiche/http2/test_tools/frame_parts.cc at ac027f30: FrameParts, a listener that records the calls for one
//! frame, and against which the parts a test expects are compared. Its gtest ASSERTs are panics.

use std::fmt;

use super::http2_structures_test_util::{frame_can_have_hpack_payload, frame_is_padded};
use super::verify_macros::{
    AssertionResult, http2_verify_eq, http2_verify_false, http2_verify_le, http2_verify_success,
    http2_verify_true,
};
use crate::quiche::http2::core::http2_constants::{
    Http2ErrorCode, Http2FrameType, is_supported_http2_frame_type,
};
use crate::quiche::http2::core::http2_structures::{
    Http2FrameHeader, Http2GoAwayFields, Http2PingFields, Http2PriorityFields,
    Http2PriorityUpdateFields, Http2PushPromiseFields, Http2SettingFields, Http2Structure,
};
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

#[derive(Clone, Default, Debug)]
pub struct FrameParts {
    frame_header: Http2FrameHeader,
    payload: Vec<u8>,
    padding: Vec<u8>,
    altsvc_origin: Vec<u8>,
    altsvc_value: Vec<u8>,
    opt_priority: Option<Http2PriorityFields>,
    opt_rst_stream_error_code: Option<Http2ErrorCode>,
    opt_push_promise: Option<Http2PushPromiseFields>,
    opt_ping: Option<Http2PingFields>,
    opt_goaway: Option<Http2GoAwayFields>,
    opt_priority_update: Option<Http2PriorityUpdateFields>,
    opt_pad_length: Option<usize>,
    opt_payload_length: Option<usize>,
    opt_missing_length: Option<usize>,
    opt_altsvc_origin_length: Option<usize>,
    opt_altsvc_value_length: Option<usize>,
    opt_window_update_increment: Option<usize>,
    has_frame_size_error: bool,
    settings: Vec<Http2SettingFields>,
    // Not compared by verify_equals.
    got_start_callback: bool,
    got_end_callback: bool,
}

/// Compares two optionals: both unset, or both set to equal values.
fn verify_optional_eq<T: PartialEq + fmt::Debug>(
    opt_a: &Option<T>,
    opt_b: &Option<T>,
) -> AssertionResult {
    match (opt_a, opt_b) {
        (Some(a), Some(b)) => http2_verify_eq!(a, b),
        (Some(a), None) => return Err(format!("opt_b is not set; opt_a.value()={a:?}")),
        (None, Some(b)) => return Err(format!("opt_a is not set; opt_b.value()={b:?}")),
        (None, None) => {}
    }
    Ok(())
}

#[track_caller]
fn assert_success(r: AssertionResult, parts: &FrameParts) {
    if let Err(e) = r {
        panic!("{e}\n{parts}");
    }
}

impl FrameParts {
    /// The parts of a frame with `header`, as each frame's first call records it.
    pub fn new(header: Http2FrameHeader) -> Self {
        Self {
            frame_header: header,
            ..Self::default()
        }
    }

    /// An expected frame with a variable-size payload.
    pub fn with_payload(header: Http2FrameHeader, payload: &[u8]) -> Self {
        let mut v = Self::new(header);
        v.payload.extend_from_slice(payload);
        v.opt_payload_length = Some(payload.len());
        v
    }

    /// An expected frame with a variable-size payload and `total_pad_length` bytes of padding, the Pad Length
    /// field included.
    pub fn with_payload_and_padding(
        header: Http2FrameHeader,
        payload: &[u8],
        total_pad_length: usize,
    ) -> Self {
        let mut v = Self::with_payload(header, payload);
        v.set_total_pad_length(total_pad_length);
        v
    }

    /// Ok when the two record the same frame, else the first difference.
    pub fn verify_equals(&self, that: &FrameParts) -> AssertionResult {
        let common = || format!("\n  this: {self}\n  that: {that}");
        http2_verify_eq!(self.frame_header, that.frame_header, "{}", common());
        http2_verify_eq!(self.payload, that.payload, "{}", common());
        http2_verify_eq!(self.padding, that.padding, "{}", common());
        http2_verify_eq!(self.altsvc_origin, that.altsvc_origin, "{}", common());
        http2_verify_eq!(self.altsvc_value, that.altsvc_value, "{}", common());
        http2_verify_eq!(self.settings, that.settings, "{}", common());
        http2_verify_success!(
            verify_optional_eq(
                &self.opt_altsvc_origin_length,
                &that.opt_altsvc_origin_length
            ),
            "{}",
            common()
        );
        http2_verify_success!(
            verify_optional_eq(&self.opt_altsvc_value_length, &that.opt_altsvc_value_length),
            "{}",
            common()
        );
        http2_verify_success!(
            verify_optional_eq(&self.opt_priority_update, &that.opt_priority_update),
            "{}",
            common()
        );
        http2_verify_success!(
            verify_optional_eq(&self.opt_goaway, &that.opt_goaway),
            "{}",
            common()
        );
        http2_verify_success!(
            verify_optional_eq(&self.opt_missing_length, &that.opt_missing_length),
            "{}",
            common()
        );
        http2_verify_success!(
            verify_optional_eq(&self.opt_pad_length, &that.opt_pad_length),
            "{}",
            common()
        );
        http2_verify_success!(
            verify_optional_eq(&self.opt_ping, &that.opt_ping),
            "{}",
            common()
        );
        http2_verify_success!(
            verify_optional_eq(&self.opt_priority, &that.opt_priority),
            "{}",
            common()
        );
        http2_verify_success!(
            verify_optional_eq(&self.opt_push_promise, &that.opt_push_promise),
            "{}",
            common()
        );
        http2_verify_success!(
            verify_optional_eq(
                &self.opt_rst_stream_error_code,
                &that.opt_rst_stream_error_code
            ),
            "{}",
            common()
        );
        http2_verify_success!(
            verify_optional_eq(
                &self.opt_window_update_increment,
                &that.opt_window_update_increment
            ),
            "{}",
            common()
        );
        Ok(())
    }

    /// Sets the total padding length, 0 to 256, the Pad Length field included.
    pub fn set_total_pad_length(&mut self, total_pad_length: usize) {
        self.opt_pad_length = None;
        self.padding.clear();
        if total_pad_length > 0 {
            assert!(total_pad_length <= 256, "{total_pad_length} <= 256");
            assert!(self.frame_header.is_padded(), "{}", self.frame_header);
            self.opt_pad_length = Some(total_pad_length - 1);
            self.padding.resize(total_pad_length - 1, 0);
        }
    }

    /// The origin and value expected in an ALTSVC frame.
    pub fn set_alt_svc_expected(&mut self, origin: &[u8], value: &[u8]) {
        self.altsvc_origin.extend_from_slice(origin);
        self.altsvc_value.extend_from_slice(value);
        self.opt_altsvc_origin_length = Some(origin.len());
        self.opt_altsvc_value_length = Some(value.len());
    }

    pub fn append_setting(&mut self, setting_fields: Http2SettingFields) {
        self.settings.push(setting_fields);
    }

    pub fn get_frame_header(&self) -> &Http2FrameHeader {
        &self.frame_header
    }
    pub fn get_opt_missing_length(&self) -> Option<usize> {
        self.opt_missing_length
    }
    pub fn get_has_frame_size_error(&self) -> bool {
        self.has_frame_size_error
    }
    pub fn set_opt_priority(&mut self, v: Option<Http2PriorityFields>) {
        self.opt_priority = v;
    }
    pub fn set_opt_rst_stream_error_code(&mut self, v: Option<Http2ErrorCode>) {
        self.opt_rst_stream_error_code = v;
    }
    pub fn set_opt_push_promise(&mut self, v: Option<Http2PushPromiseFields>) {
        self.opt_push_promise = v;
    }
    pub fn set_opt_ping(&mut self, v: Option<Http2PingFields>) {
        self.opt_ping = v;
    }
    pub fn set_opt_goaway(&mut self, v: Option<Http2GoAwayFields>) {
        self.opt_goaway = v;
    }
    pub fn set_opt_missing_length(&mut self, v: Option<usize>) {
        self.opt_missing_length = v;
    }
    pub fn set_opt_altsvc_origin_length(&mut self, v: Option<usize>) {
        self.opt_altsvc_origin_length = v;
    }
    pub fn set_opt_altsvc_value_length(&mut self, v: Option<usize>) {
        self.opt_altsvc_value_length = v;
    }
    pub fn set_opt_window_update_increment(&mut self, v: Option<usize>) {
        self.opt_window_update_increment = v;
    }
    pub fn set_opt_priority_update(&mut self, v: Option<Http2PriorityUpdateFields>) {
        self.opt_priority_update = v;
    }
    pub fn set_has_frame_size_error(&mut self, v: bool) {
        self.has_frame_size_error = v;
    }

    /// The first call for a frame of `expected_frame_type`, with no call before it.
    fn start_frame_of_type(
        &mut self,
        header: &Http2FrameHeader,
        expected_frame_type: Http2FrameType,
    ) -> AssertionResult {
        http2_verify_eq!(header.r#type, expected_frame_type);
        http2_verify_false!(self.got_start_callback);
        http2_verify_false!(self.got_end_callback);
        http2_verify_eq!(self.frame_header, *header);
        self.got_start_callback = true;
        Ok(())
    }

    /// A call inside a started, unended frame of `expected_frame_type`.
    fn in_frame_of_type(&self, expected_frame_type: Http2FrameType) -> AssertionResult {
        http2_verify_true!(self.got_start_callback);
        http2_verify_false!(self.got_end_callback);
        http2_verify_eq!(self.frame_header.r#type, expected_frame_type);
        Ok(())
    }

    fn end_frame_of_type(&mut self, expected_frame_type: Http2FrameType) -> AssertionResult {
        http2_verify_success!(self.in_frame_of_type(expected_frame_type));
        self.got_end_callback = true;
        Ok(())
    }

    fn in_padded_frame(&self) -> AssertionResult {
        http2_verify_true!(self.got_start_callback);
        http2_verify_false!(self.got_end_callback);
        http2_verify_true!(frame_is_padded(&self.frame_header));
        Ok(())
    }

    /// Appends `source` to the field `target` names, which must not grow past its length once that is known.
    fn append_string(&mut self, source: &[u8], target: Target) -> AssertionResult {
        let (buf, opt_length) = match target {
            Target::Payload => (&mut self.payload, Some(self.opt_payload_length)),
            Target::Padding => (&mut self.padding, Some(self.opt_pad_length)),
            Target::AltSvcOrigin => (&mut self.altsvc_origin, Some(self.opt_altsvc_origin_length)),
            Target::AltSvcValue => (&mut self.altsvc_value, Some(self.opt_altsvc_value_length)),
            Target::PayloadUnchecked => (&mut self.payload, None),
        };
        buf.extend_from_slice(source);
        let size = buf.len();
        if let Some(opt_length) = opt_length {
            http2_verify_true!(opt_length.is_some(), "Length is not set yet\n{self}");
            http2_verify_le!(
                size,
                opt_length.unwrap(),
                "String too large; source.size() = {}\n{self}",
                source.len()
            );
        }
        Ok(())
    }
}

enum Target {
    Payload,
    Padding,
    AltSvcOrigin,
    AltSvcValue,
    PayloadUnchecked,
}

impl Http2FrameDecoderListener for FrameParts {
    fn on_frame_header(&mut self, _header: &Http2FrameHeader) -> bool {
        panic!("OnFrameHeader: {self}");
    }
    fn on_data_start(&mut self, header: &Http2FrameHeader) {
        let r = self.start_frame_of_type(header, Http2FrameType::DATA);
        assert_success(r, self);
        self.opt_payload_length = Some(header.payload_length as usize);
    }
    fn on_data_payload(&mut self, data: &[u8]) {
        assert_success(self.in_frame_of_type(Http2FrameType::DATA), self);
        let r = self.append_string(data, Target::Payload);
        assert_success(r, self);
    }
    fn on_data_end(&mut self) {
        let r = self.end_frame_of_type(Http2FrameType::DATA);
        assert_success(r, self);
    }
    fn on_headers_start(&mut self, header: &Http2FrameHeader) {
        let r = self.start_frame_of_type(header, Http2FrameType::HEADERS);
        assert_success(r, self);
        self.opt_payload_length = Some(header.payload_length as usize);
    }
    fn on_headers_priority(&mut self, priority: &Http2PriorityFields) {
        assert_success(self.in_frame_of_type(Http2FrameType::HEADERS), self);
        assert!(self.opt_priority.is_none(), "{self}");
        self.opt_priority = Some(*priority);
        let payload_length = self
            .opt_payload_length
            .expect("OnHeadersStart set the payload length");
        self.opt_payload_length = Some(payload_length - Http2PriorityFields::ENCODED_SIZE);
    }
    fn on_hpack_fragment(&mut self, data: &[u8]) {
        assert!(self.got_start_callback, "{self}");
        assert!(!self.got_end_callback, "{self}");
        assert!(frame_can_have_hpack_payload(&self.frame_header), "{self}");
        let r = self.append_string(data, Target::Payload);
        assert_success(r, self);
    }
    fn on_headers_end(&mut self) {
        let r = self.end_frame_of_type(Http2FrameType::HEADERS);
        assert_success(r, self);
    }
    fn on_priority_frame(&mut self, header: &Http2FrameHeader, priority: &Http2PriorityFields) {
        let r = self.start_frame_of_type(header, Http2FrameType::PRIORITY);
        assert_success(r, self);
        assert!(self.opt_priority.is_none(), "{self}");
        self.opt_priority = Some(*priority);
        let r = self.end_frame_of_type(Http2FrameType::PRIORITY);
        assert_success(r, self);
    }
    fn on_continuation_start(&mut self, header: &Http2FrameHeader) {
        let r = self.start_frame_of_type(header, Http2FrameType::CONTINUATION);
        assert_success(r, self);
        self.opt_payload_length = Some(header.payload_length as usize);
    }
    fn on_continuation_end(&mut self) {
        let r = self.end_frame_of_type(Http2FrameType::CONTINUATION);
        assert_success(r, self);
    }
    fn on_pad_length(&mut self, trailing_length: usize) {
        assert_success(self.in_padded_frame(), self);
        assert!(self.opt_pad_length.is_none(), "{self}");
        let payload_length = self
            .opt_payload_length
            .expect("the frame's start set the payload length");
        let total_padding_length = trailing_length + 1;
        assert!(
            payload_length >= total_padding_length,
            "{payload_length} >= {total_padding_length}"
        );
        self.opt_payload_length = Some(payload_length - total_padding_length);
        self.opt_pad_length = Some(trailing_length);
    }
    fn on_padding(&mut self, pad: &[u8]) {
        assert_success(self.in_padded_frame(), self);
        assert!(self.opt_pad_length.is_some(), "{self}");
        let r = self.append_string(pad, Target::Padding);
        assert_success(r, self);
    }
    fn on_rst_stream(&mut self, header: &Http2FrameHeader, error_code: Http2ErrorCode) {
        let r = self.start_frame_of_type(header, Http2FrameType::RST_STREAM);
        assert_success(r, self);
        assert!(self.opt_rst_stream_error_code.is_none(), "{self}");
        self.opt_rst_stream_error_code = Some(error_code);
        let r = self.end_frame_of_type(Http2FrameType::RST_STREAM);
        assert_success(r, self);
    }
    fn on_settings_start(&mut self, header: &Http2FrameHeader) {
        let r = self.start_frame_of_type(header, Http2FrameType::SETTINGS);
        assert_success(r, self);
        assert_eq!(0, self.settings.len());
        assert!(!header.is_ack(), "{header}");
    }
    fn on_setting(&mut self, setting_fields: &Http2SettingFields) {
        assert_success(self.in_frame_of_type(Http2FrameType::SETTINGS), self);
        self.settings.push(*setting_fields);
    }
    fn on_settings_end(&mut self) {
        let r = self.end_frame_of_type(Http2FrameType::SETTINGS);
        assert_success(r, self);
    }
    fn on_settings_ack(&mut self, header: &Http2FrameHeader) {
        let r = self.start_frame_of_type(header, Http2FrameType::SETTINGS);
        assert_success(r, self);
        assert_eq!(0, self.settings.len());
        assert!(header.is_ack(), "{header}");
        let r = self.end_frame_of_type(Http2FrameType::SETTINGS);
        assert_success(r, self);
    }
    fn on_push_promise_start(
        &mut self,
        header: &Http2FrameHeader,
        promise: &Http2PushPromiseFields,
        total_padding_length: usize,
    ) {
        let r = self.start_frame_of_type(header, Http2FrameType::PUSH_PROMISE);
        assert_success(r, self);
        let payload_length = header.payload_length as usize;
        assert!(
            payload_length >= Http2PushPromiseFields::ENCODED_SIZE,
            "{header}"
        );
        self.opt_payload_length = Some(payload_length - Http2PushPromiseFields::ENCODED_SIZE);
        assert!(self.opt_push_promise.is_none(), "{self}");
        self.opt_push_promise = Some(*promise);
        if total_padding_length > 0 {
            assert!(
                self.opt_payload_length.unwrap() >= total_padding_length,
                "{self}"
            );
            self.on_pad_length(total_padding_length - 1);
        } else {
            assert!(!header.is_padded(), "{header}");
        }
    }
    fn on_push_promise_end(&mut self) {
        let r = self.end_frame_of_type(Http2FrameType::PUSH_PROMISE);
        assert_success(r, self);
    }
    fn on_ping(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields) {
        let r = self.start_frame_of_type(header, Http2FrameType::PING);
        assert_success(r, self);
        assert!(!header.is_ack(), "{header}");
        assert!(self.opt_ping.is_none(), "{self}");
        self.opt_ping = Some(*ping);
        let r = self.end_frame_of_type(Http2FrameType::PING);
        assert_success(r, self);
    }
    fn on_ping_ack(&mut self, header: &Http2FrameHeader, ping: &Http2PingFields) {
        let r = self.start_frame_of_type(header, Http2FrameType::PING);
        assert_success(r, self);
        assert!(header.is_ack(), "{header}");
        assert!(self.opt_ping.is_none(), "{self}");
        self.opt_ping = Some(*ping);
        let r = self.end_frame_of_type(Http2FrameType::PING);
        assert_success(r, self);
    }
    fn on_go_away_start(&mut self, header: &Http2FrameHeader, goaway: &Http2GoAwayFields) {
        let r = self.start_frame_of_type(header, Http2FrameType::GOAWAY);
        assert_success(r, self);
        assert!(self.opt_goaway.is_none(), "{self}");
        self.opt_goaway = Some(*goaway);
        self.opt_payload_length =
            Some(header.payload_length as usize - Http2GoAwayFields::ENCODED_SIZE);
    }
    fn on_go_away_opaque_data(&mut self, data: &[u8]) {
        assert_success(self.in_frame_of_type(Http2FrameType::GOAWAY), self);
        let r = self.append_string(data, Target::Payload);
        assert_success(r, self);
    }
    fn on_go_away_end(&mut self) {
        let r = self.end_frame_of_type(Http2FrameType::GOAWAY);
        assert_success(r, self);
    }
    fn on_window_update(&mut self, header: &Http2FrameHeader, increment: u32) {
        let r = self.start_frame_of_type(header, Http2FrameType::WINDOW_UPDATE);
        assert_success(r, self);
        assert!(self.opt_window_update_increment.is_none(), "{self}");
        self.opt_window_update_increment = Some(increment as usize);
        let r = self.end_frame_of_type(Http2FrameType::WINDOW_UPDATE);
        assert_success(r, self);
    }
    fn on_alt_svc_start(
        &mut self,
        header: &Http2FrameHeader,
        origin_length: usize,
        value_length: usize,
    ) {
        let r = self.start_frame_of_type(header, Http2FrameType::ALTSVC);
        assert_success(r, self);
        assert!(self.opt_altsvc_origin_length.is_none(), "{self}");
        self.opt_altsvc_origin_length = Some(origin_length);
        assert!(self.opt_altsvc_value_length.is_none(), "{self}");
        self.opt_altsvc_value_length = Some(value_length);
    }
    fn on_alt_svc_origin_data(&mut self, data: &[u8]) {
        assert_success(self.in_frame_of_type(Http2FrameType::ALTSVC), self);
        let r = self.append_string(data, Target::AltSvcOrigin);
        assert_success(r, self);
    }
    fn on_alt_svc_value_data(&mut self, data: &[u8]) {
        assert_success(self.in_frame_of_type(Http2FrameType::ALTSVC), self);
        let r = self.append_string(data, Target::AltSvcValue);
        assert_success(r, self);
    }
    fn on_alt_svc_end(&mut self) {
        let r = self.end_frame_of_type(Http2FrameType::ALTSVC);
        assert_success(r, self);
    }
    fn on_priority_update_start(
        &mut self,
        header: &Http2FrameHeader,
        priority_update: &Http2PriorityUpdateFields,
    ) {
        let r = self.start_frame_of_type(header, Http2FrameType::PRIORITY_UPDATE);
        assert_success(r, self);
        assert!(self.opt_priority_update.is_none(), "{self}");
        self.opt_priority_update = Some(*priority_update);
        self.opt_payload_length =
            Some(header.payload_length as usize - Http2PriorityUpdateFields::ENCODED_SIZE);
    }
    fn on_priority_update_payload(&mut self, data: &[u8]) {
        assert_success(self.in_frame_of_type(Http2FrameType::PRIORITY_UPDATE), self);
        let r = self.append_string(data, Target::PayloadUnchecked);
        assert_success(r, self);
    }
    fn on_priority_update_end(&mut self) {
        let r = self.end_frame_of_type(Http2FrameType::PRIORITY_UPDATE);
        assert_success(r, self);
    }
    fn on_unknown_start(&mut self, header: &Http2FrameHeader) {
        assert!(
            !is_supported_http2_frame_type(u32::from(header.r#type.0)),
            "{header}"
        );
        assert!(!self.got_start_callback, "{self}");
        assert_eq!(self.frame_header, *header);
        self.got_start_callback = true;
        self.opt_payload_length = Some(header.payload_length as usize);
    }
    fn on_unknown_payload(&mut self, data: &[u8]) {
        assert!(
            !is_supported_http2_frame_type(u32::from(self.frame_header.r#type.0)),
            "{self}"
        );
        assert!(self.got_start_callback, "{self}");
        assert!(!self.got_end_callback, "{self}");
        let r = self.append_string(data, Target::Payload);
        assert_success(r, self);
    }
    fn on_unknown_end(&mut self) {
        assert!(
            !is_supported_http2_frame_type(u32::from(self.frame_header.r#type.0)),
            "{self}"
        );
        assert!(self.got_start_callback, "{self}");
        assert!(!self.got_end_callback, "{self}");
        self.got_end_callback = true;
    }
    fn on_padding_too_long(&mut self, header: &Http2FrameHeader, missing_length: usize) {
        assert_eq!(self.frame_header, *header);
        assert!(!self.got_end_callback, "{self}");
        assert!(frame_is_padded(header), "{header}");
        assert!(self.opt_pad_length.is_none(), "{self}");
        assert!(self.opt_missing_length.is_none(), "{self}");
        self.opt_missing_length = Some(missing_length);
        self.got_start_callback = true;
        self.got_end_callback = true;
    }
    fn on_frame_size_error(&mut self, header: &Http2FrameHeader) {
        assert_eq!(self.frame_header, *header);
        assert!(!self.got_end_callback, "{self}");
        assert!(!self.has_frame_size_error, "{self}");
        self.has_frame_size_error = true;
        self.got_end_callback = true;
    }
}

fn c_hex_escape(s: &[u8]) -> String {
    s.iter()
        .flat_map(|&b| std::ascii::escape_default(b))
        .map(char::from)
        .collect()
}

impl fmt::Display for FrameParts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "FrameParts{{\n  frame_header_: {}", self.frame_header)?;
        for (name, v) in [
            ("payload_", &self.payload),
            ("padding_", &self.padding),
            ("altsvc_origin_", &self.altsvc_origin),
            ("altsvc_value_", &self.altsvc_value),
        ] {
            if !v.is_empty() {
                writeln!(f, "  {name}=\"{}\"", c_hex_escape(v))?;
            }
        }
        if let Some(v) = &self.opt_priority {
            writeln!(f, "  priority={v}")?;
        }
        if let Some(v) = &self.opt_rst_stream_error_code {
            writeln!(f, "  rst_stream={v}")?;
        }
        if let Some(v) = &self.opt_push_promise {
            writeln!(f, "  push_promise={v}")?;
        }
        if let Some(v) = &self.opt_ping {
            writeln!(f, "  ping={v}")?;
        }
        if let Some(v) = &self.opt_goaway {
            writeln!(f, "  goaway={v}")?;
        }
        for (name, v) in [
            ("window_update", self.opt_window_update_increment),
            ("payload_length", self.opt_payload_length),
            ("pad_length", self.opt_pad_length),
            ("missing_length", self.opt_missing_length),
            ("origin_length", self.opt_altsvc_origin_length),
            ("value_length", self.opt_altsvc_value_length),
        ] {
            if let Some(v) = v {
                writeln!(f, "  {name}={v}")?;
            }
        }
        if let Some(v) = &self.opt_priority_update {
            writeln!(f, "  prioritized_stream_id_={v}")?;
        }
        if self.has_frame_size_error {
            writeln!(f, "  has_frame_size_error")?;
        }
        if self.got_start_callback {
            writeln!(f, "  got_start_callback")?;
        }
        if self.got_end_callback {
            writeln!(f, "  got_end_callback")?;
        }
        for (ndx, s) in self.settings.iter().enumerate() {
            write!(f, "  setting[{ndx}]={s}")?;
        }
        write!(f, "}}")
    }
}
