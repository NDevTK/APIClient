//! What a frame's film grain is made from (AV1 §5.9.30 "Film grain params syntax").

use super::super::bits::Bits;
use super::super::sequence::Color;

#[derive(Clone, Debug, Default)]
pub struct Grain {
    pub seed: u16,
    /// The points of each plane's scaling function: a value and what it is scaled by.
    pub points: [Vec<[u8; 2]>; 3],
    pub chroma_from_luma: bool,
    /// grain_scaling_minus_8 + 8.
    pub scaling_shift: u32,
    /// ar_coeff_lag, and each plane's coefficients.
    pub lag: usize,
    pub coefficients: [Vec<i32>; 3],
    /// ar_coeff_shift_minus_6 + 6.
    pub coefficient_shift: u32,
    /// grain_scale_shift.
    pub scale_shift: u32,
    /// Of the two chroma planes: what the sample, the luma beside it and one are weighed by.
    pub mixes: [[i32; 3]; 2],
    pub overlaps: bool,
    /// clip_to_restricted_range.
    pub is_restricted: bool,
}

impl Grain {
    /// Behind its seed.
    pub fn read(bits: &mut Bits, seed: u16, color: &Color) -> Option<Grain> {
        let mut of = Grain {
            seed,
            ..Grain::default()
        };
        of.points[0] = points(bits, 14)?;
        of.chroma_from_luma = !color.is_mono && bits.flag()?;
        let has_luma = !of.points[0].is_empty();
        let has_none = color.subsampling == [1, 1] && !has_luma;
        if !color.is_mono && !of.chroma_from_luma && !has_none {
            of.points[1] = points(bits, 10)?;
            of.points[2] = points(bits, 10)?;
            // Of planes that are halved both ways, both have grain or none has.
            if color.subsampling == [1, 1] && of.points[1].is_empty() != of.points[2].is_empty() {
                return None;
            }
        }
        of.scaling_shift = bits.f(2)? + 8;
        of.lag = bits.f(2)? as usize;
        let count = 2 * of.lag * (of.lag + 1);
        let counts = [
            count,
            count + usize::from(has_luma),
            count + usize::from(has_luma),
        ];
        for (plane, count) in counts.into_iter().enumerate() {
            if of.has(plane) {
                for _ in 0..count {
                    of.coefficients[plane].push(bits.f(8)? as i32 - 128);
                }
            }
        }
        of.coefficient_shift = bits.f(2)? + 6;
        of.scale_shift = bits.f(2)?;
        for plane in 1..3 {
            if !of.points[plane].is_empty() {
                let [own, luma] = [bits.f(8)? as i32 - 128, bits.f(8)? as i32 - 128];
                of.mixes[plane - 1] = [own, luma, bits.f(9)? as i32 - 256];
            }
        }
        of.overlaps = bits.flag()?;
        of.is_restricted = bits.flag()?;
        Some(of)
    }

    /// Whether a plane has grain.
    pub fn has(&self, plane: usize) -> bool {
        !self.points[plane].is_empty() || plane > 0 && self.chroma_from_luma
    }
}

/// The values have to grow (§6.8.20 "Film grain params semantics").
fn points(bits: &mut Bits, most: u32) -> Option<Vec<[u8; 2]>> {
    let count = bits.f(4)?;
    let mut points: Vec<[u8; 2]> = Vec::new();
    for _ in 0..count {
        let point = [bits.f(8)? as u8, bits.f(8)? as u8];
        if points.last().is_some_and(|last| last[0] >= point[0]) {
            return None;
        }
        points.push(point);
    }
    (count <= most).then_some(points)
}
