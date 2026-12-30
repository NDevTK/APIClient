//! What the filters behind a frame's reconstruction are given (AV1 §5.9.11, §5.9.19 and §5.9.20).

use super::super::bits::Bits;
use super::super::sequence::Sequence;

/// loop_filter_params.
#[derive(Clone, Copy, Debug, Default)]
pub struct LoopFilter {
    /// Of the vertical and the horizontal edges of luma, and of the two chroma planes.
    pub levels: [u8; 4],
    pub sharpness: u8,
    /// loop_filter_delta_enabled.
    pub has_deltas: bool,
}

/// loop_filter_ref_deltas and loop_filter_mode_deltas, which a frame has of one before it.
#[derive(Clone, Copy, Debug)]
pub struct Deltas {
    /// By the frame that a block is made from, the first of which is the frame itself.
    pub references: [i8; 8],
    pub modes: [i8; 2],
}

/// What setup_past_independence has.
pub const DELTAS: Deltas = Deltas {
    references: [1, 0, 0, 0, -1, 0, -1, -1],
    modes: [0; 2],
};

impl LoopFilter {
    pub fn read(bits: &mut Bits, is_mono: bool, deltas: &mut Deltas) -> Option<LoopFilter> {
        let mut of = LoopFilter::default();
        of.levels[0] = bits.f(6)? as u8;
        of.levels[1] = bits.f(6)? as u8;
        if !is_mono && of.levels != [0; 4] {
            of.levels[2] = bits.f(6)? as u8;
            of.levels[3] = bits.f(6)? as u8;
        }
        of.sharpness = bits.f(3)? as u8;
        of.has_deltas = bits.flag()?;
        if of.has_deltas && bits.flag()? {
            for delta in deltas.references.iter_mut().chain(&mut deltas.modes) {
                if bits.flag()? {
                    *delta = bits.su(7)? as i8;
                }
            }
        }
        Some(of)
    }
}

/// cdef_params.
#[derive(Clone, Copy, Debug)]
pub struct Cdef {
    pub damping: u8,
    /// How many bits name one of the strengths.
    pub bits: u32,
    /// The primary and the secondary strength of luma and of chroma.
    pub strengths: [[[u8; 2]; 2]; 8],
}

impl Cdef {
    pub fn read(bits: &mut Bits, is_mono: bool) -> Option<Cdef> {
        let mut of = Cdef {
            damping: bits.f(2)? as u8 + 3,
            bits: bits.f(2)?,
            strengths: [[[0; 2]; 2]; 8],
        };
        for strengths in &mut of.strengths[..1 << of.bits] {
            for [primary, secondary] in &mut strengths[..if is_mono { 1 } else { 2 }] {
                *primary = bits.f(4)? as u8;
                *secondary = bits.f(2)? as u8;
                *secondary += u8::from(*secondary == 3);
            }
        }
        Some(of)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestorationKind {
    Wiener,
    SelfGuided,
    /// Each unit says which.
    Switchable,
}

/// A plane's part of lr_params.
#[derive(Clone, Copy, Debug)]
pub struct Restoration {
    pub kind: RestorationKind,
    /// The side of a unit in the plane's samples.
    pub unit: usize,
}

impl Restoration {
    pub fn read(bits: &mut Bits, of: &Sequence) -> Option<[Option<Restoration>; 3]> {
        let mut kinds = [None; 3];
        for kind in &mut kinds[..if of.color.is_mono { 1 } else { 3 }] {
            *kind = match bits.f(2)? {
                0 => None,
                1 => Some(RestorationKind::Switchable),
                2 => Some(RestorationKind::Wiener),
                _ => Some(RestorationKind::SelfGuided),
            };
        }
        if kinds == [None; 3] {
            return Some([None; 3]);
        }
        let shift = match bits.f(1)? {
            0 => u32::from(of.is_large),
            _ if of.is_large => 2,
            _ => 1 + bits.f(1)?,
        };
        let has_chroma = kinds[1..] != [None; 2];
        let chroma = match of.color.subsampling == [1, 1] && has_chroma {
            true => bits.f(1)?,
            false => 0,
        };
        let units = [64 << shift, 64 << shift >> chroma, 64 << shift >> chroma];
        Some(std::array::from_fn(|plane| {
            kinds[plane].map(|kind| Restoration {
                kind,
                unit: units[plane],
            })
        }))
    }
}
