//! A frame's quantizers and its segments (AV1 §5.9.12 "Quantization params syntax", §5.9.14 "Segmentation params syntax").

use super::super::bits::Bits;
use super::super::sequence::Color;

#[derive(Clone, Copy, Debug)]
pub struct Quantizer {
    /// base_q_idx.
    pub base: i32,
    /// What is added to it for each plane's first and for its other coefficients.
    pub deltas: [[i32; 2]; 3],
    /// Each plane's level of quantizer matrices, where the frame uses them.
    pub matrices: Option<[u8; 3]>,
}

impl Quantizer {
    pub fn read(bits: &mut Bits, color: &Color) -> Option<Quantizer> {
        let base = bits.f(8)? as i32;
        let mut deltas = [[0; 2]; 3];
        deltas[0][0] = delta(bits)?;
        if !color.is_mono {
            let is_apart = color.separate_uv_delta_q && bits.flag()?;
            deltas[1] = [delta(bits)?, delta(bits)?];
            deltas[2] = match is_apart {
                true => [delta(bits)?, delta(bits)?],
                false => deltas[1],
            };
        }
        let mut matrices = None;
        if bits.flag()? {
            let [y, u] = [bits.f(4)? as u8, bits.f(4)? as u8];
            let v = match color.separate_uv_delta_q {
                true => bits.f(4)? as u8,
                false => u,
            };
            matrices = Some([y, u, v]);
        }
        Some(Quantizer {
            base,
            deltas,
            matrices,
        })
    }

    pub fn has_no_deltas(&self) -> bool {
        self.deltas == [[0; 2]; 3]
    }
}

/// read_delta_q.
fn delta(bits: &mut Bits) -> Option<i32> {
    match bits.flag()? {
        true => bits.su(7),
        false => Some(0),
    }
}

/// SEG_LVL_ALT_Q, SEG_LVL_ALT_LF_Y_V, SEG_LVL_REF_FRAME and SEG_LVL_SKIP: what a segment can say.
const QUANTIZER: usize = 0;
const LOOP_FILTER: usize = 1;
const FIRST_OF_MODE: usize = 5;
const SKIP: usize = 6;

/// The bits of a feature's value, whether it has a sign, and its limit.
const FEATURES: [(u32, bool, i32); 8] = [
    (8, true, 255),
    (6, true, 63),
    (6, true, 63),
    (6, true, 63),
    (6, true, 63),
    (3, false, 7),
    (0, false, 0),
    (0, false, 0),
];

#[derive(Clone, Debug, Default)]
pub struct Segmentation {
    pub is_enabled: bool,
    /// Each segment's features.
    features: [[Option<i32>; 8]; 8],
    /// SegIdPreSkip.
    pub is_before_skip: bool,
    /// LastActiveSegId.
    pub last: usize,
}

impl Segmentation {
    pub fn read(bits: &mut Bits) -> Option<Segmentation> {
        let mut of = Segmentation::default();
        if !bits.flag()? {
            return Some(of);
        }
        of.is_enabled = true;
        for (segment, features) in of.features.iter_mut().enumerate() {
            for (i, (length, is_signed, limit)) in FEATURES.into_iter().enumerate() {
                if !bits.flag()? {
                    continue;
                }
                let value = match is_signed {
                    true => bits.su(1 + length)?,
                    false => bits.f(length)? as i32,
                };
                features[i] = Some(value.clamp(-limit, limit));
                of.last = segment;
                of.is_before_skip |= i >= FIRST_OF_MODE;
            }
        }
        Some(of)
    }

    /// get_qindex of a segment, over the index of the frame or of the block.
    pub fn quantizer_index(&self, segment: usize, index: i32) -> i32 {
        match self.features[segment][QUANTIZER] {
            Some(more) => (index + more).clamp(0, 255),
            None => index,
        }
    }

    /// What the segment adds to the level of a loop filter, `which` being its place in `LoopFilter::levels`.
    pub fn loop_filter(&self, segment: usize, which: usize) -> i32 {
        self.features[segment][LOOP_FILTER + which].unwrap_or(0)
    }

    pub fn skips(&self, segment: usize) -> bool {
        self.features[segment][SKIP].is_some()
    }
}
