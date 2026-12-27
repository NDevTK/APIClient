//! OpenType 1.9.1 GPOS: where one subtable puts the glyph in turn, and those beside it.

use super::apply::{Apply, Did};
use super::buffer::{Info, Position, props};
use super::layout::{class, covered, flag};
use crate::table::Bytes;
use crate::variations;

/// How deep one glyph may stand on another. That of HarfBuzz.
const DEEPEST: u32 = 64;

pub fn apply<'a>(on: &mut Apply<'a, '_>, kind: u16, table: Bytes<'a>) -> Option<Did> {
    let glyph = on.buffer.now().glyph;
    let own = covered(table.at_u16(2)?, glyph)?;
    match kind {
        1 => {
            let format = table.u16(4)?;
            let at = match table.u16(0)? {
                1 => 6,
                2 if own < usize::from(table.u16(6)?) => 8 + own * size(format),
                _ => return None,
            };
            let at_glyph = on.buffer.at;
            value(on, table, format, table.from(at)?, at_glyph);
            on.buffer.at += 1;
        }
        2 => pair(on, table, own)?,
        3 => cursive(on, table, own)?,
        4 | 5 => {
            let row = on_base(on, table, kind == 5)?;
            stands(on, table, own, row)?;
        }
        6 => {
            let row = on_mark(on, table)?;
            stands(on, table, own, row)?;
        }
        _ => return None,
    }
    Some(Did::Done)
}

/// "ValueRecord": how long one of this format is.
fn size(format: u16) -> usize {
    2 * (format & 0xFF).count_ones() as usize
}

/// Moves a glyph by a value. `base`: what its offsets are from. Whether it says anything.
fn value(
    on: &mut Apply<'_, '_>,
    base: Bytes<'_>,
    format: u16,
    own: Bytes<'_>,
    glyph: usize,
) -> bool {
    let numbers = (0..8).filter(|bit| format & 1 << bit != 0);
    let (mut is_any, mut at) = (false, 0);
    for bit in numbers {
        let by = match bit {
            0..4 => own.i16(at).map(|v| (v != 0, on.scale.whole(v.into()))),
            _ => {
                let offset = own.u16(at).filter(|to| *to != 0);
                let device = offset.and_then(|to| base.from(to.into()));
                offset.map(|_| (true, device.map_or(0, |device| varies(on, device))))
            }
        };
        at += 2;
        let Some((is_own, by)) = by else {
            continue;
        };
        is_any |= is_own;
        let to = &mut on.buffer.pos[glyph];
        // The last is of vertical text.
        match bit % 4 {
            axis @ (0 | 1) => to.offset[axis] = to.offset[axis].saturating_add(by),
            2 => to.advance = to.advance.saturating_add(by),
            _ => {}
        }
    }
    is_any
}

/// "VariationIndex table": what a number changes by where the font is taken. A device's own table is for a screen that nobody has.
fn varies(on: &Apply<'_, '_>, device: Bytes<'_>) -> i32 {
    let of = || {
        (device.u16(4)? == 0x8000).then_some(())?;
        let row = (device.u16(0)?, device.u16(2)?);
        variations::change(on.gdef.store, row, on.place)
    };
    let change = of().unwrap_or(0) as f64 / 65536.0;
    on.scale.part(change as f32).round() as i32
}

/// "Pair adjustment positioning"
fn pair<'a>(on: &mut Apply<'a, '_>, table: Bytes<'a>, own: usize) -> Option<()> {
    let at = on.buffer.at;
    let next = on.after(at, false, on.flags, None)?;
    let formats = [table.u16(4)?, table.u16(6)?];
    let sizes = formats.map(size);
    let (first, second) = (on.buffer.info[at].glyph, on.buffer.info[next].glyph);
    let (base, values) = match table.u16(0)? {
        1 => {
            (own < usize::from(table.u16(8)?)).then_some(())?;
            let set = table.at_u16(10 + 2 * own)?;
            let wide = 2 + sizes[0] + sizes[1];
            let (mut low, mut high) = (0, usize::from(set.u16(0)?));
            let found = loop {
                (low < high).then_some(())?;
                let middle = usize::midpoint(low, high);
                match set.u16(2 + wide * middle)?.cmp(&second) {
                    std::cmp::Ordering::Less => low = middle + 1,
                    std::cmp::Ordering::Greater => high = middle,
                    std::cmp::Ordering::Equal => break middle,
                }
            };
            (set, set.from(4 + wide * found)?)
        }
        2 => {
            let of = |at: usize, glyph: u16| table.at_u16(at).map_or(0, |of| class(of, glyph));
            let (row, column) = (of(8, first), of(10, second));
            let counts = [table.u16(12)?, table.u16(14)?];
            (row < counts[0] && column < counts[1]).then_some(())?;
            let at = usize::from(row) * usize::from(counts[1]) + usize::from(column);
            (table, table.from(16 + at * (sizes[0] + sizes[1]))?)
        }
        _ => return None,
    };
    let mut is_any = value(on, base, formats[0], values, at);
    if formats[1] != 0 {
        let values = values.from(sizes[0])?;
        is_any |= value(on, base, formats[1], values, next);
    }
    if is_any {
        on.buffer.hold(at, next + 1);
    }
    on.buffer.at = next;
    if formats[1] != 0 {
        // The second is no first of another pair.
        on.buffer.hold(at, next + 2);
        on.buffer.at += 1;
    }
    Some(())
}

/// "Anchor table": the place of a point of a glyph.
fn anchor(on: &Apply<'_, '_>, table: Bytes<'_>) -> Option<[f32; 2]> {
    let format = table.u16(0)?;
    let own = |at: usize| Some(on.scale.part(table.i16(at)?.into()));
    let mut point = [own(2)?, own(4)?];
    if format == 3 && !on.place.is_empty() {
        for (axis, at) in point.iter_mut().enumerate() {
            let device = table.at_u16(6 + 2 * axis);
            *at += device.map_or(0, |device| varies(on, device)) as f32;
        }
    }
    (1..=3).contains(&format).then_some(point)
}

/// "Cursive attachment positioning": the letter in turn begins where the one before it ends.
fn cursive<'a>(on: &mut Apply<'a, '_>, table: Bytes<'a>, own: usize) -> Option<()> {
    let record = |own: usize, side: usize| {
        (own < usize::from(table.u16(4)?)).then_some(())?;
        table.at_u16(6 + 4 * own + 2 * side)
    };
    let entry = record(own, 0)?;
    let now = on.buffer.at;
    let last = on.before(now, false, on.flags, None)?;
    let before = covered(table.at_u16(2)?, on.buffer.info[last].glyph)?;
    let exit = record(before, 1)?;
    on.buffer.hold(last, now + 1);
    let (exit, entry) = (anchor(on, exit)?, anchor(on, entry)?);
    let pos = &mut on.buffer.pos;
    if on.is_rtl {
        let by = (exit[0].round() as i32).saturating_add(pos[last].offset[0]);
        pos[last].advance = pos[last].advance.saturating_sub(by);
        pos[last].offset[0] = pos[last].offset[0].saturating_sub(by);
        pos[now].advance = (entry[0].round() as i32).saturating_add(pos[now].offset[0]);
    } else {
        pos[last].advance = (exit[0].round() as i32).saturating_add(pos[last].offset[0]);
        let by = (entry[0].round() as i32).saturating_add(pos[now].offset[0]);
        pos[now].advance = pos[now].advance.saturating_sub(by);
        pos[now].offset[0] = pos[now].offset[0].saturating_sub(by);
    }
    let (mut child, mut parent) = (last, now);
    let mut up = (entry[1] - exit[1]).round() as i32;
    if on.flags & flag::FROM_RIGHT == 0 {
        (child, parent, up) = (parent, child, -up);
    }
    turn(pos, child, parent);
    pos[child].chain = parent as i32 - child as i32;
    pos[child].is_on = false;
    pos[child].offset[1] = up;
    if pos[parent].chain == -pos[child].chain {
        pos[parent].chain = 0;
        pos[parent].offset[1] = 0;
    }
    on.buffer.at += 1;
    Some(())
}

/// What the letter went on from goes on from it now, all along the chain, unless that is where it goes to.
fn turn(pos: &mut [Position], from: usize, to: usize) {
    let mut now = from;
    let mut chain = std::mem::take(&mut pos[now].chain);
    let mut up = pos[now].offset[1];
    while chain != 0 && !pos[now].is_on {
        let next = (now as i32 + chain) as usize;
        if next == to || next >= pos.len() {
            break;
        }
        let further = (pos[next].chain, pos[next].offset[1], pos[next].is_on);
        pos[next].offset[1] = up.saturating_neg();
        pos[next].chain = -chain;
        pos[next].is_on = false;
        (now, chain, up) = (next, further.0, further.1);
        if further.2 {
            break;
        }
    }
}

/// Whether a mark may stand on it: of the glyphs that one became it is the first, or the one behind a mark among them.
fn may_hold(info: &[Info], at: usize) -> bool {
    let own = &info[at];
    if own.props & props::MULTIPLIED == 0 || own.lig_part() == 0 || at == 0 {
        return true;
    }
    let last = &info[at - 1];
    last.is_mark_glyph()
        || last.props & props::MULTIPLIED == 0
        || own.lig_id() != last.lig_id()
        || own.lig_part() != last.lig_part() + 1
}

/// A glyph that a mark stands on: its place, the row of anchors that is its own, and how many classes of them there are.
struct Held<'a> {
    at: usize,
    anchors: Bytes<'a>,
    row: usize,
}

/// "Mark-to-base" and "Mark-to-ligature attachment positioning": the last glyph before the mark that is no mark.
fn on_base<'a>(on: &mut Apply<'a, '_>, table: Bytes<'a>, is_ligature: bool) -> Option<Held<'a>> {
    (table.u16(0)? == 1).then_some(())?;
    let bases = table.at_u16(4)?;
    let now = on.buffer.at;
    if on.base.1 > now {
        on.base = (None, 0);
    }
    for at in (on.base.1..now).rev() {
        let info = &on.buffer.info[at];
        if on.meets(info, false, flag::IGNORES_MARKS, None) == Some(true)
            && (may_hold(&on.buffer.info, at) || covered(bases, info.glyph).is_some())
        {
            on.base.0 = Some(at);
            break;
        }
        on.work += 1;
    }
    on.base.1 = now;
    let at = on.base.0?;
    let own = covered(bases, on.buffer.info[at].glyph)?;
    let anchors = table.at_u16(10)?;
    if !is_ligature {
        return Some(Held {
            at,
            anchors,
            row: own,
        });
    }
    (own < usize::from(anchors.u16(0)?)).then_some(())?;
    let anchors = anchors.at_u16(2 + 2 * own)?;
    let parts = usize::from(anchors.u16(0)?);
    let last = parts.checked_sub(1)?;
    let (base, mark) = (&on.buffer.info[at], &on.buffer.info[now]);
    let is_own = base.lig_id() != 0 && base.lig_id() == mark.lig_id() && mark.lig_part() > 0;
    let row = match is_own {
        true => last.min(usize::from(mark.lig_part()) - 1),
        false => last,
    };
    Some(Held { at, anchors, row })
}

/// "Mark-to-mark attachment positioning": the mark before it, of the same letter or the same part of a ligature.
fn on_mark<'a>(on: &mut Apply<'a, '_>, table: Bytes<'a>) -> Option<Held<'a>> {
    (table.u16(0)? == 1).then_some(())?;
    let now = on.buffer.at;
    let at = on.before(now, false, on.flags & !flag::IGNORES, None)?;
    let (own, last) = (&on.buffer.info[now], &on.buffer.info[at]);
    last.is_mark_glyph().then_some(())?;
    let (ids, parts) = (
        [own.lig_id(), last.lig_id()],
        [own.lig_part(), last.lig_part()],
    );
    let is_beside = match ids[0] == ids[1] {
        true => ids[0] == 0 || parts[0] == parts[1],
        // One of them is a ligature of marks.
        false => ids[0] > 0 && parts[0] == 0 || ids[1] > 0 && parts[1] == 0,
    };
    is_beside.then_some(())?;
    let row = covered(table.at_u16(4)?, last.glyph)?;
    let anchors = table.at_u16(10)?;
    Some(Held { at, anchors, row })
}

/// How far above the baseline a glyph is with all that it goes on from.
fn above(pos: &[Position], mut at: usize) -> i32 {
    let mut above = pos[at].offset[1];
    for _ in 0..DEEPEST {
        if pos[at].chain == 0 || pos[at].is_on {
            break;
        }
        at = (at as i32 + pos[at].chain) as usize;
        above = above.saturating_add(pos[at].offset[1]);
    }
    above
}

/// Gives each glyph that stands on another, or goes on from it, the place of that as well.
pub fn settle(pos: &mut [Position], is_rtl: bool) {
    let mut open = Vec::new();
    let mut one = |pos: &mut [Position], first: usize| {
        let mut now = first;
        while pos[now].chain != 0 {
            let to = now as i32 + std::mem::take(&mut pos[now].chain);
            open.push((now, to as usize));
            now = to as usize;
        }
        while let Some((own, to)) = open.pop() {
            let base = pos[to].offset;
            if !pos[own].is_on {
                pos[own].offset[1] = pos[own].offset[1].saturating_add(base[1]);
                continue;
            }
            // From the origin of the other glyph to its own.
            let between = match is_rtl {
                false => pos[to..own].iter().map(|pos| -i64::from(pos.advance)).sum(),
                true => pos[to + 1..=own]
                    .iter()
                    .map(|pos| i64::from(pos.advance))
                    .sum::<i64>(),
            };
            let across = i64::from(pos[own].offset[0]) + i64::from(base[0]) + between;
            pos[own].offset[0] = across.clamp(i32::MIN.into(), i32::MAX.into()) as i32;
        }
    };
    if is_rtl {
        (0..pos.len()).rev().for_each(|at| one(pos, at));
    } else {
        (0..pos.len()).for_each(|at| one(pos, at));
    }
}

/// "MarkArray table": puts the mark in turn on another glyph, by the anchors that both have for its class.
fn stands<'a>(on: &mut Apply<'a, '_>, table: Bytes<'a>, own: usize, held: Held<'a>) -> Option<()> {
    let (classes, marks) = (usize::from(table.u16(6)?), table.at_u16(8)?);
    (own < usize::from(marks.u16(0)?)).then_some(())?;
    let class = usize::from(marks.u16(2 + 4 * own)?);
    let mark = marks.at_u16(4 + 4 * own);
    (class < classes && held.row < usize::from(held.anchors.u16(0)?)).then_some(())?;
    let base = held.anchors.at_u16(2 + 2 * (held.row * classes + class))?;
    let now = on.buffer.at;
    on.buffer.hold(held.at, now + 1);
    let of = |table: Option<Bytes<'_>>| {
        table
            .and_then(|table| anchor(on, table))
            .unwrap_or_default()
    };
    let (mark, base) = (of(mark), of(Some(base)));
    let above = above(&on.buffer.pos, held.at);
    let pos = &mut on.buffer.pos[now];
    pos.chain = held.at as i32 - now as i32;
    pos.is_on = true;
    pos.offset = [0, 1].map(|axis: usize| (base[axis] - mark[axis]).round() as i32);
    pos.offset[1] = pos.offset[1].saturating_add(above);
    on.buffer.at += 1;
    Some(())
}
