//! OpenType 1.9.1 kern: how much further from each other two glyphs stand, for a font whose GPOS has nothing of it.
//!
//! Residual. Not covered: a subtable of another format than 0. The next diff builds: the classes of format 2. Absence shows as: an old font
//! whose capitals stand further apart than Chrome's.

use super::Scale;
use super::buffer::Buffer;
use crate::table::{Bytes, Tables};

/// The pairs of a horizontal subtable of format 0: "Kerning Subtables".
struct Pairs<'a> {
    rows: Bytes<'a>,
    count: usize,
}

fn read(kern: Bytes<'_>) -> Vec<Pairs<'_>> {
    let mut all = Vec::new();
    let mut at = 4;
    let count = kern.u16(2).filter(|_| kern.u16(0) == Some(0));
    for _ in 0..count.unwrap_or(0) {
        let head = |by: usize| kern.u16(at + by);
        let (Some(len), Some(coverage), Some(count)) = (head(2), head(4), head(6)) else {
            break;
        };
        // Horizontal, no least values, not across, and format 0.
        if coverage & 0xFF07 == 1
            && let Some(rows) = kern.from(at + 14)
        {
            all.push(Pairs {
                rows,
                count: count.into(),
            });
        }
        at += usize::from(len).max(6);
    }
    all
}

impl Pairs<'_> {
    fn of(&self, first: u16, second: u16) -> Option<i16> {
        let wanted = u32::from(first) << 16 | u32::from(second);
        let (mut low, mut high) = (0, self.count);
        while low < high {
            let middle = usize::midpoint(low, high);
            match self.rows.u32(6 * middle)?.cmp(&wanted) {
                std::cmp::Ordering::Less => low = middle + 1,
                std::cmp::Ordering::Greater => high = middle,
                std::cmp::Ordering::Equal => return self.rows.i16(6 * middle + 4),
            }
        }
        None
    }
}

/// Moves the glyphs that have one of the bits, half of it before the second and half behind the first, as HarfBuzz does.
pub fn apply(buffer: &mut Buffer, tables: &Tables, scale: Scale, mask: u32) {
    let all = read(tables.get(b"kern"));
    if all.is_empty() {
        return;
    }
    for pairs in &all {
        let mut last: Option<usize> = None;
        for i in 0..buffer.info.len() {
            let info = &buffer.info[i];
            if info.is_mark_glyph() || info.is_ignored() {
                continue;
            }
            let (glyph, has) = (info.glyph, info.mask & mask != 0);
            let first = last.replace(i).filter(|_| has);
            let Some(first) = first.filter(|first| buffer.info[*first].mask & mask != 0) else {
                continue;
            };
            let by = pairs.of(buffer.info[first].glyph, glyph).unwrap_or(0);
            if by == 0 {
                continue;
            }
            let by = scale.whole(by.into());
            let half = by >> 1;
            buffer.pos[first].advance = buffer.pos[first].advance.saturating_add(half);
            let own = &mut buffer.pos[i];
            own.advance = own.advance.saturating_add(by - half);
            own.offset[0] = own.offset[0].saturating_add(by - half);
            buffer.hold(first, i + 1);
        }
    }
}
