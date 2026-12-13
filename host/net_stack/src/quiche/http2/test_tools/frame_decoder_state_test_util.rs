//! quiche/http2/test_tools/frame_decoder_state_test_util.cc at 0b2bc13f: FrameDecoderStatePeer, which injects the
//! frame header a payload decoder test decodes the payload of, as the frame decoder would have just decoded it.
//! Randomize is ported with its first user.

use crate::quiche::http2::core::http2_structures::Http2FrameHeader;
use crate::quiche::http2::decoder::frame_decoder_state::FrameDecoderState;

pub fn set_frame_header(header: &Http2FrameHeader, p: &mut FrameDecoderState) {
    p.frame_header = *header;
}
