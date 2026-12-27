//! OpenType 1.9.1 cmap: which glyph a character has.

use crate::table::Bytes;

/// The place in `cmap` of the subtable that Chromium would take: of all of Unicode, or else of its first plane.
pub fn chosen(cmap: Bytes<'_>) -> Option<usize> {
    let count = usize::from(cmap.u16(2)?);
    let row = |i: usize| {
        let at = 4 + 8 * i;
        let (platform, encoding) = (cmap.u16(at)?, cmap.u16(at + 2)?);
        let place = cmap.u32(at + 4)? as usize;
        let format = cmap.u16(place)?;
        let rank = match (platform, encoding, format) {
            (3, 10, 12) | (0, _, 12) => 4,
            (0, _, 4 | 6) => 3,
            (3, 1, 4) => 3,
            (3, 0, 4) => 2,
            (1, 0, 0 | 6) => 1,
            _ => return None,
        };
        Some((rank, place))
    };
    let rows = (0..count).filter_map(row);
    // Of two alike the first.
    let best = rows.reduce(|best, row| if row.0 > best.0 { row } else { best });
    best.map(|(_, place)| place)
}

/// The glyph of a character by the subtable, or none.
pub fn glyph(table: Bytes<'_>, c: u32) -> Option<u16> {
    let glyph = match table.u16(0)? {
        0 => table
            .u8(6 + usize::try_from(c).ok().filter(|c| *c < 256)?)?
            .into(),
        4 => segmented(table, u16::try_from(c).ok()?)?,
        6 => {
            let at = c.checked_sub(table.u16(6)?.into())?;
            (at < u32::from(table.u16(8)?)).then_some(())?;
            table.u16(10 + 2 * at as usize)?
        }
        12 => grouped(table, c)?,
        _ => return None,
    };
    (glyph != 0).then_some(glyph)
}

/// What a font has for a character with a variation selector behind it.
pub enum Selected {
    /// The glyph that the character has without one.
    Same,
    Other(u16),
}

/// Format 14: Unicode variation sequences. None where the font has nothing of both.
pub fn selected(cmap: Bytes<'_>, c: u32, selector: u32) -> Option<Selected> {
    let count = usize::from(cmap.u16(2)?);
    let row = (0..count).map(|i| 4 + 8 * i).find(|at| {
        let place = cmap.u32(at + 4).map(|place| place as usize);
        (cmap.u16(*at), cmap.u16(at + 2)) == (Some(0), Some(5))
            && place.and_then(|place| cmap.u16(place)) == Some(14)
    })?;
    let table = cmap.from(cmap.u32(row + 4)? as usize)?;
    let three = |of: Bytes<'_>, at: usize| {
        let [a, b, c] = *of.0.get(at..)?.first_chunk()?;
        Some(u32::from_be_bytes([0, a, b, c]))
    };
    let find = |of: Bytes<'_>, from: usize, count: u32, wide: usize, wanted: u32| {
        let (mut low, mut high) = (0, count as usize);
        // The last row that does not begin behind it.
        while low < high {
            let middle = usize::midpoint(low, high);
            if three(of, from + wide * middle)? <= wanted {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        Some(from + wide * low.checked_sub(1)?)
    };
    let own = find(table, 10, table.u32(6)?, 11, selector)?;
    (three(table, own)? == selector).then_some(())?;
    if let Some(ranges) = table.at_u32(own + 3)
        && let Some(at) = find(ranges, 4, ranges.u32(0)?, 4, c)
        && c - three(ranges, at)? <= u32::from(ranges.u8(at + 3)?)
    {
        return Some(Selected::Same);
    }
    let others = table.at_u32(own + 7)?;
    let at = find(others, 4, others.u32(0)?, 5, c)?;
    (three(others, at)? == c).then_some(())?;
    Some(Selected::Other(others.u16(at + 3)?))
}

/// Format 4: Segment mapping to delta values.
fn segmented(table: Bytes<'_>, c: u16) -> Option<u16> {
    let count = usize::from(table.u16(6)? / 2);
    let (ends, starts) = (14, 16 + 2 * count);
    let (deltas, offsets) = (starts + 2 * count, starts + 4 * count);
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = usize::midpoint(low, high);
        if table.u16(ends + 2 * middle)? < c {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    let start = table.u16(starts + 2 * low)?;
    let within = usize::from(c.checked_sub(start)?);
    let delta = table.u16(deltas + 2 * low)?;
    let at = offsets + 2 * low;
    match table.u16(at)? {
        0 => Some(c.wrapping_add(delta)),
        offset => {
            let glyph = table.u16(at + usize::from(offset) + 2 * within)?;
            Some(if glyph == 0 {
                0
            } else {
                glyph.wrapping_add(delta)
            })
        }
    }
}

/// Format 12: Segmented coverage.
fn grouped(table: Bytes<'_>, c: u32) -> Option<u16> {
    let (mut low, mut high) = (0, table.u32(12)? as usize);
    while low < high {
        let middle = usize::midpoint(low, high);
        let at = middle.checked_mul(12)?.checked_add(16)?;
        let (start, end) = (table.u32(at)?, table.u32(at + 4)?);
        if c < start {
            high = middle;
        } else if c > end {
            low = middle + 1;
        } else {
            return u16::try_from(table.u32(at + 8)?.checked_add(c - start)?).ok();
        }
    }
    None
}
