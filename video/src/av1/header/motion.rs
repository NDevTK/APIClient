//! How a frame goes as a whole against each that it is made from (AV1 §5.9.24 "Global motion params syntax").

use super::super::bits::Bits;
use super::KEPT;

/// The kinds of motion, by the numbers of §3 "Symbols and abbreviated terms".
pub const IDENTITY: u8 = 0;
pub const TRANSLATION: u8 = 1;
const ROTZOOM: u8 = 2;
const AFFINE: u8 = 3;

/// GmType and gm_params.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub kind: u8,
    pub by: [i32; 6],
}

/// WARPEDMODEL_PREC_BITS.
pub const ONE: u32 = 16;

pub const STILL: Motion = Motion {
    kind: IDENTITY,
    by: [0, 0, 1 << ONE, 0, 0, 1 << ONE],
};

impl Motion {
    /// Whether it is more than a step aside.
    pub fn is_warp(&self) -> bool {
        self.kind > TRANSLATION
    }
}

/// global_motion_params of a frame with others. `before`: PrevGmParams.
pub fn read(
    bits: &mut Bits,
    before: Option<&[Motion; KEPT]>,
    is_fine: bool,
) -> Option<[Motion; KEPT]> {
    let mut all = [STILL; KEPT];
    for (reference, of) in all.iter_mut().enumerate().skip(1) {
        if !bits.flag()? {
            continue;
        }
        of.kind = match bits.flag()? {
            true => ROTZOOM,
            false if bits.flag()? => TRANSLATION,
            false => AFFINE,
        };
        let last = before.map_or(STILL, |before| before[reference]).by;
        let mut one = |i: usize| parameter(bits, of.kind, i, last[i], is_fine);
        if of.kind >= ROTZOOM {
            (of.by[2], of.by[3]) = (one(2)?, one(3)?);
            (of.by[4], of.by[5]) = match of.kind {
                AFFINE => (one(4)?, one(5)?),
                _ => (-of.by[3], of.by[2]),
            };
        }
        (of.by[0], of.by[1]) = (one(0)?, one(1)?);
    }
    Some(all)
}

/// read_global_param.
fn parameter(bits: &mut Bits, kind: u8, i: usize, last: i32, is_fine: bool) -> Option<i32> {
    let less = u32::from(!is_fine);
    // GM_ABS_ALPHA_BITS and GM_ALPHA_PREC_BITS, or those of a step aside.
    let (size, precision) = match (i, kind) {
        (0..2, TRANSLATION) => (9 - less, 3 - less),
        (0..2, _) => (12, 6),
        _ => (12, 15),
    };
    let shift = ONE - precision;
    let is_diagonal = i % 3 == 2;
    let whole = if is_diagonal { 1 << precision } else { 0 };
    let most = 1i32 << size;
    let value = near(
        bits,
        (2 * most + 1) as u32,
        ((last >> shift) - whole + most) as u32,
    )?;
    let round = if is_diagonal { 1 << ONE } else { 0 };
    Some(((value as i32 - most) << shift) + round)
}

/// decode_unsigned_subexp_with_ref: one of `count` values, by how far it is from `last`.
fn near(bits: &mut Bits, count: u32, last: u32) -> Option<u32> {
    // decode_subexp.
    let (mut i, mut from) = (0, 0);
    let value = loop {
        let size = if i > 0 { 3 + i - 1 } else { 3 };
        let part = 1 << size;
        if count <= from + 3 * part {
            break from + bits.ns(count - from)?;
        }
        if !bits.flag()? {
            break from + bits.f(size)?;
        }
        i += 1;
        from += part;
    };
    let around = |to: u32| match value {
        v if v > 2 * to => v,
        v if v & 1 == 1 => to - v.div_ceil(2),
        v => to + v / 2,
    };
    Some(match last * 2 <= count {
        true => around(last),
        false => count - 1 - around(count - 1 - last),
    })
}
