//! quiche/http2/test_tools/http2_structure_decoder_test_util.cc at ac027f30: Http2StructureDecoderPeer, which
//! overwrites a decoder's state with random values, so a test sees whether a decoding depends on an earlier one.

use super::http2_random::Http2Random;
use crate::quiche::http2::decoder::http2_structure_decoder::Http2StructureDecoder;

pub fn randomize(p: &mut Http2StructureDecoder, rng: &mut Http2Random) {
    p.offset = rng.rand32();
    for b in &mut p.buffer {
        *b = rng.rand8();
    }
}
