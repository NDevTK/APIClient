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

/// SEG_LVL_ALT_Q, SEG_LVL_ALT_LF_Y_V, SEG_LVL_REF_FRAME, SEG_LVL_SKIP and SEG_LVL_GLOBALMV: what a segment can say.
const QUANTIZER: usize = 0;
const LOOP_FILTER: usize = 1;
const REFERENCE: usize = 5;
const SKIP: usize = 6;
const GLOBAL: usize = 7;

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

/// FeatureData of each segment where it is enabled, which a frame may have of one before it.
pub type Features = [[Option<i16>; 8]; 8];

#[derive(Clone, Debug, Default)]
pub struct Segmentation {
    pub is_enabled: bool,
    /// segmentation_update_map and segmentation_temporal_update.
    pub has_map: bool,
    pub is_predicted: bool,
    pub features: Features,
    /// SegIdPreSkip.
    pub is_before_skip: bool,
    /// LastActiveSegId.
    pub last: usize,
}

impl Segmentation {
    /// `before`: the features of the frame that this one goes on from, where it does.
    pub fn read(bits: &mut Bits, before: Option<&Features>) -> Option<Segmentation> {
        let mut of = Segmentation::default();
        if !bits.flag()? {
            return Some(of);
        }
        of.is_enabled = true;
        of.has_map = before.is_none() || bits.flag()?;
        of.is_predicted = before.is_some() && of.has_map && bits.flag()?;
        match before {
            Some(before) if !bits.flag()? => of.features = *before,
            _ => {
                for features in &mut of.features {
                    for (to, (length, is_signed, limit)) in features.iter_mut().zip(FEATURES) {
                        if !bits.flag()? {
                            continue;
                        }
                        let value = match is_signed {
                            true => bits.su(1 + length)?,
                            false => bits.f(length)? as i32,
                        };
                        *to = Some(value.clamp(-limit, limit) as i16);
                    }
                }
            }
        }
        for (segment, features) in of.features.iter().enumerate() {
            if features.iter().any(Option::is_some) {
                of.last = segment;
            }
            of.is_before_skip |= features[REFERENCE..].iter().any(Option::is_some);
        }
        Some(of)
    }

    /// get_qindex of a segment, over the index of the frame or of the block.
    pub fn quantizer_index(&self, segment: usize, index: i32) -> i32 {
        match self.features[segment][QUANTIZER] {
            Some(more) => (index + i32::from(more)).clamp(0, 255),
            None => index,
        }
    }

    /// What the segment adds to the level of a loop filter, `which` being its place in `LoopFilter::levels`.
    pub fn loop_filter(&self, segment: usize, which: usize) -> i32 {
        self.features[segment][LOOP_FILTER + which].map_or(0, i32::from)
    }

    pub fn skips(&self, segment: usize) -> bool {
        self.features[segment][SKIP].is_some()
    }

    /// The frame that all blocks of the segment are made from, 0 for its own.
    pub fn reference(&self, segment: usize) -> Option<i8> {
        self.features[segment][REFERENCE].map(|of| of as i8)
    }

    /// Whether its blocks go as the frame does.
    pub fn is_global(&self, segment: usize) -> bool {
        self.features[segment][GLOBAL].is_some()
    }
}
