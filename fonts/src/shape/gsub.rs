//! OpenType 1.9.1 GSUB: what one subtable makes of the glyph in turn, and of those behind it.

use super::apply::{Apply, Did, Match, Row};
use super::buffer::props;
use super::layout::covered;
use crate::table::Bytes;
use unicode::character::Category;

/// The lookup type whose lookups go from the end of the run to its beginning.
pub const REVERSED: u16 = 8;

pub fn apply<'a>(on: &mut Apply<'a, '_>, kind: u16, table: Bytes<'a>) -> Option<Did> {
    let glyph = on.buffer.now().glyph;
    let own = covered(table.at_u16(2)?, glyph)?;
    match kind {
        1 => {
            let new = match table.u16(0)? {
                1 => glyph.wrapping_add(table.u16(4)?),
                2 if own < usize::from(table.u16(4)?) => table.u16(6 + 2 * own)?,
                _ => return None,
            };
            replaces(on, new);
        }
        2 => {
            (table.u16(0)? == 1 && own < usize::from(table.u16(4)?)).then_some(())?;
            several(on, table.at_u16(6 + 2 * own)?)?;
        }
        3 => {
            (table.u16(0)? == 1 && own < usize::from(table.u16(4)?)).then_some(())?;
            let set = table.at_u16(6 + 2 * own)?;
            // The value of the feature says which.
            let mask = on.mask();
            let which = (on.buffer.now().mask & mask) >> mask.trailing_zeros();
            (1..=u32::from(set.u16(0)?))
                .contains(&which)
                .then_some(())?;
            replaces(on, set.u16(2 * which as usize)?);
        }
        4 => {
            (table.u16(0)? == 1 && own < usize::from(table.u16(4)?)).then_some(())?;
            let set = table.at_u16(6 + 2 * own)?;
            let mut all = (0..usize::from(set.u16(0)?)).filter_map(|i| set.at_u16(2 + 2 * i));
            all.find(|of| ligature(on, *of) == Some(()))?;
        }
        REVERSED => reversed(on, table, own)?,
        _ => return None,
    }
    Some(Did::Done)
}

fn replaces(on: &mut Apply<'_, '_>, glyph: u16) {
    on.becomes(glyph, 0, 0);
    on.buffer.replace(glyph);
}

/// "Multiple substitution": the font may have nothing for a glyph, whatever the specification says of it.
fn several(on: &mut Apply<'_, '_>, sequence: Bytes<'_>) -> Option<()> {
    let count = usize::from(sequence.u16(0)?);
    let glyph = |i: usize| sequence.u16(2 + 2 * i);
    match count {
        0 => on.buffer.delete(),
        1 => replaces(on, glyph(0)?),
        _ => {
            glyph(count - 1)?;
            let now = *on.buffer.now();
            let guess = match now.props & props::LIGATURE {
                0 => 0,
                _ => props::BASE,
            };
            for i in 0..count {
                if now.lig_id() == 0 {
                    on.buffer.now().set_part(0, i as u8);
                }
                let glyph = glyph(i)?;
                on.becomes(glyph, props::MULTIPLIED, guess);
                on.buffer.put(glyph);
            }
            on.buffer.at += 1;
        }
    }
    Some(())
}

/// "Ligature table"
fn ligature<'a>(on: &mut Apply<'a, '_>, table: Bytes<'a>) -> Option<()> {
    let (glyph, count) = (table.u16(0)?, usize::from(table.u16(2)?));
    if count == 1 {
        replaces(on, glyph);
        return Some(());
    }
    let row = Row {
        numbers: table.from(4)?,
        count: count.checked_sub(1)?,
        of: Match::Glyph,
    };
    let (end, parts) = on.input(row)?;
    let matched = std::mem::take(&mut on.matched);
    joins(on, &matched, end, glyph, parts);
    on.matched = matched;
    Some(())
}

/// Puts one glyph for those that were matched. What stands between them stands on the part of the ligature that it stood on.
fn joins(on: &mut Apply<'_, '_>, matched: &[usize], end: usize, glyph: u16, parts: usize) {
    let buffer = &mut *on.buffer;
    buffer.merge(buffer.at, end);
    let first = buffer.info[matched[0]];
    let are_marks = matched[1..]
        .iter()
        .all(|at| buffer.info[*at].is_mark_glyph());
    // A letter with its marks is a letter still, and a mark of several is a mark, which keeps what it stands on.
    let is_same = are_marks && first.props & (props::BASE | props::MARK) != 0;
    let id = if is_same { 0 } else { buffer.number() };
    let (mut last, mut last_parts) = (first.lig_id(), usize::from(first.lig_parts()));
    let mut so_far = last_parts;
    if !is_same {
        let now = buffer.now();
        now.set_ligature(id, parts as u8);
        if now.category == Category::Mn {
            now.category = Category::Lo;
        }
    }
    on.becomes(
        glyph,
        props::LIGATED,
        if is_same { 0 } else { props::LIGATURE },
    );
    let buffer = &mut *on.buffer;
    buffer.replace(glyph);
    let part = |own: u8, so_far: usize, last_parts: usize| {
        let own = match own {
            0 => last_parts,
            own => usize::from(own).min(last_parts),
        };
        (so_far - last_parts + own) as u8
    };
    for at in &matched[1..] {
        while buffer.at < *at {
            if !is_same {
                let now = buffer.now();
                now.set_part(id, part(now.lig_part(), so_far, last_parts));
            }
            buffer.next();
        }
        let now = buffer.now();
        (last, last_parts) = (now.lig_id(), usize::from(now.parts_in_ligature()));
        so_far += last_parts;
        buffer.at += 1;
    }
    let is_mark = is_same && first.is_mark_glyph();
    if !is_mark && last != 0 {
        for info in &mut buffer.info[buffer.at..] {
            if info.lig_id() != last || info.lig_part() == 0 {
                break;
            }
            info.set_part(id, part(info.lig_part(), so_far, last_parts));
        }
    }
}

/// "Reverse chained contexts single substitution", which no context asks for.
fn reversed<'a>(on: &mut Apply<'a, '_>, table: Bytes<'a>, own: usize) -> Option<()> {
    (table.u16(0)? == 1 && !on.is_within()).then_some(())?;
    let mut from = table.from(4)?;
    let mut row = || {
        let (count, numbers) = (usize::from(from.u16(0)?), from.from(2)?);
        from = numbers.from(2 * count)?;
        Some(Row {
            numbers,
            count,
            of: Match::Covered(table),
        })
    };
    let (before, after) = (row()?, row()?);
    (own < usize::from(from.u16(0)?)).then_some(())?;
    let glyph = from.u16(2 + 2 * own)?;
    let start = on.backtrack(before)?;
    let end = on.lookahead(on.buffer.at + 1, after)?;
    on.buffer.hold(start, end);
    on.becomes(glyph, 0, 0);
    on.buffer.now().glyph = glyph;
    Some(())
}
