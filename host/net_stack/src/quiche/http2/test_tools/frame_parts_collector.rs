//! quiche/http2/test_tools/frame_parts_collector.cc at ac027f30: FramePartsCollector, which records each frame a
//! listener is told of in a FrameParts. A listener built on it implements FailingHttp2FrameDecoderListener for
//! the calls it expects and forwards each to the FrameParts these methods return; any other call fails the test.
//! Its gtest EXPECTs are panics.

use super::frame_parts::FrameParts;
use super::http2_frame_decoder_listener_test_util::FailingListener;
use super::http2_structures_test_util::scrub_flags_of_header;
use crate::quiche::http2::core::http2_structures::Http2FrameHeader;
use crate::quiche::http2::decoder::http2_frame_decoder_listener::Http2FrameDecoderListener;

#[derive(Default)]
pub struct FramePartsCollector {
    current_frame: Option<Box<FrameParts>>,
    collected_frames: Vec<FrameParts>,
    failing_listener: FailingListener,
    expected_header: Http2FrameHeader,
    expected_header_set: bool,
}

impl FramePartsCollector {
    /// Discards what has been collected.
    pub fn reset(&mut self) {
        self.current_frame = None;
        self.collected_frames.clear();
        self.expected_header_set = false;
    }

    /// Whether a frame has been started and not yet finished.
    pub fn is_in_progress(&self) -> bool {
        self.current_frame.is_some()
    }

    /// The frame being recorded, if one is in progress.
    pub fn current_frame(&self) -> Option<&FrameParts> {
        self.current_frame.as_deref()
    }

    /// The number of completely collected frames.
    pub fn size(&self) -> usize {
        self.collected_frames.len()
    }

    /// The n'th frame, oldest first; n == size() is the frame in progress, if there is one.
    pub fn frame(&self, n: usize) -> Option<&FrameParts> {
        if n < self.size() {
            return Some(&self.collected_frames[n]);
        }
        assert_eq!(n, self.size());
        self.current_frame()
    }

    /// The header the next frame's calls must carry, for on_frame_header. That call sees the header before the
    /// decoder clears its undefined flags and the later calls after, so the expectation is cleared of them.
    pub fn expect_frame_header(&mut self, header: &Http2FrameHeader) {
        assert!(!self.is_in_progress());
        assert!(
            !self.expected_header_set,
            "expected_header_: {}",
            self.expected_header
        );
        self.expected_header = *header;
        self.expected_header_set = true;
        scrub_flags_of_header(&mut self.expected_header);
    }

    /// For an on_*_start call: a new FrameParts, recording into which the call is forwarded.
    pub fn start_frame(&mut self, header: &Http2FrameHeader) -> &mut dyn Http2FrameDecoderListener {
        self.test_expected_header(header);
        assert!(!self.is_in_progress());
        self.current_frame
            .get_or_insert_with(|| Box::new(FrameParts::new(*header)))
            .as_mut()
    }

    /// For a call that is a frame's only one, such as on_ping_ack: a new FrameParts, already collected.
    pub fn start_and_end_frame(
        &mut self,
        header: &Http2FrameHeader,
    ) -> &mut dyn Http2FrameDecoderListener {
        self.test_expected_header(header);
        assert!(!self.is_in_progress());
        let frame = self
            .current_frame
            .take()
            .unwrap_or_else(|| Box::new(FrameParts::new(*header)));
        self.collected_frames.push(*frame);
        self.collected_frames.last_mut().unwrap()
    }

    /// quiche's CurrentFrame: the frame in progress, or the failing listener when there is none.
    pub fn current(&mut self) -> &mut dyn Http2FrameDecoderListener {
        assert!(self.is_in_progress());
        match &mut self.current_frame {
            Some(frame) => frame.as_mut(),
            None => &mut self.failing_listener,
        }
    }

    /// For an on_*_end call: collects the frame in progress and returns it, or the failing listener when there
    /// is none.
    pub fn end_frame(&mut self) -> &mut dyn Http2FrameDecoderListener {
        assert!(self.is_in_progress());
        match self.current_frame.take() {
            Some(frame) => {
                self.collected_frames.push(*frame);
                self.collected_frames.last_mut().unwrap()
            }
            None => &mut self.failing_listener,
        }
    }

    /// For on_padding_too_long and on_frame_size_error, which may come before or after the frame's other calls:
    /// end_frame when a frame is in progress, else start_and_end_frame.
    pub fn frame_error(&mut self, header: &Http2FrameHeader) -> &mut dyn Http2FrameDecoderListener {
        self.test_expected_header(header);
        match &self.current_frame {
            None => self.current_frame = Some(Box::new(FrameParts::new(*header))),
            Some(frame) => assert_eq!(header, frame.get_frame_header()),
        }
        let frame = self.current_frame.take().unwrap();
        self.collected_frames.push(*frame);
        self.collected_frames.last_mut().unwrap()
    }

    /// If a header is expected, checks that `header` is it.
    fn test_expected_header(&mut self, header: &Http2FrameHeader) {
        if self.expected_header_set {
            assert_eq!(*header, self.expected_header);
            self.expected_header_set = false;
        }
    }
}
