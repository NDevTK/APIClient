//! Where marks stand in a font that has no places for them: over the middle of their letter or below it, as their class has it, each further
//! out than the one before. HarfBuzz's hb-ot-shape-fallback.cc.

use super::buffer::{Buffer, Info, is};
use super::{Font, Scale};
use crate::{Drawing, Piece};
use unicode::character::Category;

/// The values of Canonical_Combining_Class that name a place: UAX #44 Table 15.
mod class {
    pub const ATTACHED_BELOW_LEFT: u8 = 200;
    pub const ATTACHED_BELOW: u8 = 202;
    pub const ATTACHED_ABOVE: u8 = 214;
    pub const ATTACHED_ABOVE_RIGHT: u8 = 216;
    pub const BELOW_LEFT: u8 = 218;
    pub const BELOW: u8 = 220;
    pub const BELOW_RIGHT: u8 = 222;
    pub const ABOVE_LEFT: u8 = 228;
    pub const ABOVE: u8 = 230;
    pub const ABOVE_RIGHT: u8 = 232;
    pub const DOUBLE_BELOW: u8 = 233;
    pub const DOUBLE_ABOVE: u8 = 234;
}

/// The place that a mark has by its class, where that is one of a script's own order: `buffer::class`.
fn placed(info: &Info) -> u8 {
    let own = match (info.class, info.c) {
        (0, 0xE31 | 0xE34..=0xE37 | 0xE47 | 0xE4C..=0xE4E) => class::ABOVE_RIGHT,
        (0, 0xEB1 | 0xEB4..=0xEB7 | 0xEBB | 0xECC | 0xECD) => class::ABOVE,
        (0, 0xEBC) => class::BELOW,
        (_, 0xE3A) => class::BELOW_RIGHT,
        (own, _) => own,
    };
    match own {
        // Hebrew
        15..=25 => class::BELOW,
        13 => class::ATTACHED_ABOVE,
        10 => class::ABOVE_RIGHT,
        11 | 14 => class::ABOVE_LEFT,
        26 => class::ABOVE,
        // Arabic and Syriac
        30 | 33 => class::BELOW,
        27..=36 => class::ABOVE,
        // Thai
        3 => class::BELOW_RIGHT,
        107 => class::ABOVE_RIGHT,
        // Lao
        118 => class::BELOW,
        122 => class::ABOVE,
        // Tibetan
        129 | 131 => class::BELOW,
        132 => class::ABOVE,
        own => own,
    }
}

/// The ink of a glyph in 1/65536 of a pixel, y growing upwards: its left and its upper side, how wide it is, and how far down it goes, which
/// is less than 0.
#[derive(Clone, Copy)]
struct Ink {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}

fn ink(font: &Font<'_>, glyph: u16) -> Option<Ink> {
    let sides = match font.face.drawing(glyph, font.size) {
        Drawing::Outline(pieces) => {
            let mut sides = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            let mut take = |[x, y]: [f32; 2]| {
                sides = [
                    sides[0].min(x),
                    sides[1].min(y),
                    sides[2].max(x),
                    sides[3].max(y),
                ];
            };
            for piece in pieces.iter() {
                match piece {
                    Piece::Move(to) | Piece::Line(to) => take(*to),
                    Piece::Quad(points) => points.iter().for_each(|point| take(*point)),
                    Piece::Cubic(points) => points.iter().for_each(|point| take(*point)),
                    Piece::Close => {}
                }
            }
            sides
        }
        Drawing::Nothing => [0.0; 4],
        Drawing::Picture(_) => return None,
    };
    let [left, top, right, bottom] = sides.map(|side| (side * 65536.0) as i32);
    Some(Ink {
        left,
        top: -top,
        width: right.saturating_sub(left),
        height: top.saturating_sub(bottom),
    })
}

pub fn apply(buffer: &mut Buffer, font: &Font<'_>, scale: Scale, is_rtl: bool) {
    for info in &mut buffer.info {
        if info.category == Category::Mn {
            info.class = placed(info);
        }
    }
    let count = buffer.info.len();
    let mut base = 0;
    while base < count {
        if buffer.info[base].is_mark() {
            base += 1;
            continue;
        }
        let mut end = base + 1;
        while end < count {
            let info = &buffer.info[end];
            if !info.is_mark() && !info.has(is::HIDDEN) && !info.is_ignored() {
                break;
            }
            end += 1;
        }
        if end > base + 1 {
            around(buffer, font, scale, is_rtl, (base, end));
        }
        base = end;
    }
}

fn around(
    buffer: &mut Buffer,
    font: &Font<'_>,
    scale: Scale,
    is_rtl: bool,
    (base, end): (usize, usize),
) {
    buffer.hold(base, end);
    let own = buffer.info[base];
    let Some(ink_of_base) = ink(font, own.glyph) else {
        for i in base + 1..end {
            if buffer.info[i].category == Category::Mn {
                buffer.pos[i].advance = 0;
            }
        }
        return;
    };
    // Its width counts for that of its ink, which a space has none of.
    let whole = Ink {
        left: 0,
        top: ink_of_base.top.saturating_add(buffer.pos[base].offset[1]),
        width: font.advance(own.glyph),
        height: ink_of_base.height,
    };
    let parts = i32::from(own.lig_parts());
    let mut across = if is_rtl { 0 } else { -buffer.pos[base].advance };
    let (mut part, mut last) = (whole, (-1, 255));
    let mut now = whole;
    for i in base + 1..end {
        let info = buffer.info[i];
        if info.class == 0 {
            let by = buffer.pos[i].advance;
            across = if is_rtl {
                across.saturating_add(by)
            } else {
                across.saturating_sub(by)
            };
            continue;
        }
        if parts > 1 {
            let mut of = i32::from(info.lig_part()) - 1;
            if own.lig_id() == 0 || own.lig_id() != info.lig_id() || of >= parts || of < 0 {
                of = parts - 1;
            }
            if last.0 != of {
                last = (of, 255);
                let at = if is_rtl { parts - 1 - of } else { of };
                part = Ink {
                    left: (i64::from(at) * i64::from(whole.width) / i64::from(parts)) as i32,
                    width: whole.width / parts,
                    ..whole
                };
            }
        }
        if last.1 != info.class {
            last.1 = info.class;
            now = part;
        }
        if let Some(mark) = ink(font, info.glyph) {
            buffer.pos[i].offset = stands(&mut now, mark, info.class, scale, is_rtl);
        }
        let pos = &mut buffer.pos[i];
        pos.advance = 0;
        pos.offset[0] = pos.offset[0].saturating_add(across);
    }
}

/// Where a mark is put on a letter, which has it for a part of its own from then on.
fn stands(base: &mut Ink, mark: Ink, own: u8, scale: Scale, is_rtl: bool) -> [i32; 2] {
    let gap = scale.size / 16;
    let left = base.left.saturating_sub(mark.left);
    let x = match own {
        class::DOUBLE_BELOW | class::DOUBLE_ABOVE => {
            let edge = if is_rtl {
                left
            } else {
                left.saturating_add(base.width)
            };
            edge.saturating_sub(mark.width / 2)
        }
        class::ATTACHED_BELOW_LEFT | class::BELOW_LEFT | class::ABOVE_LEFT => left,
        class::ATTACHED_ABOVE_RIGHT | class::BELOW_RIGHT | class::ABOVE_RIGHT => {
            left.saturating_add(base.width.saturating_sub(mark.width))
        }
        _ => left.saturating_add(base.width.saturating_sub(mark.width) / 2),
    };
    let mut y = 0;
    match own {
        class::DOUBLE_BELOW
        | class::BELOW_LEFT
        | class::BELOW
        | class::BELOW_RIGHT
        | class::ATTACHED_BELOW_LEFT
        | class::ATTACHED_BELOW => {
            if !matches!(own, class::ATTACHED_BELOW_LEFT | class::ATTACHED_BELOW) {
                base.height = base.height.saturating_sub(gap);
            }
            y = base
                .top
                .saturating_add(base.height)
                .saturating_sub(mark.top);
            // Never up.
            if (gap > 0) == (y > 0) {
                base.height = base.height.saturating_sub(y);
                y = 0;
            }
            base.height = base.height.saturating_add(mark.height);
        }
        class::DOUBLE_ABOVE
        | class::ABOVE_LEFT
        | class::ABOVE
        | class::ABOVE_RIGHT
        | class::ATTACHED_ABOVE
        | class::ATTACHED_ABOVE_RIGHT => {
            if !matches!(own, class::ATTACHED_ABOVE | class::ATTACHED_ABOVE_RIGHT) {
                base.top = base.top.saturating_add(gap);
                base.height = base.height.saturating_sub(gap);
            }
            y = base
                .top
                .saturating_sub(mark.top)
                .saturating_sub(mark.height);
            // Not far down.
            if (gap > 0) != (y > 0) {
                let by = -(y / 2);
                base.top = base.top.saturating_add(by);
                base.height = base.height.saturating_sub(by);
                y = y.saturating_add(by);
            }
            base.top = base.top.saturating_sub(mark.height);
            base.height = base.height.saturating_add(mark.height);
        }
        _ => {}
    }
    [x, y]
}
