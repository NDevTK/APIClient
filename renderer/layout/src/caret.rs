//! cssom-view-1 §5 caretPositionFromPoint(): the place in a text, or beside a box, that is next to a point in a box, as Chrome 159 finds it.
//!
//! From the box that the point hits it goes down to the first in it that ends below the point, and to the last where none does. Of lines it
//! takes the one that the point is beside, and of that the piece: above the first line it is at the start of that, and below the last at
//! the end.
//!
//! The text of a field has no nodes, so a place in that is asked for apart: `in_field`.

use crate::fragment::{FragmentId, Line, Parts, Piece, Point, Shows};
use crate::justify::widened;
use crate::lines::is_nothing;
use crate::order::Unit;
use crate::place::{Advances, Laid, Lined, text_places};
use crate::store::BoxId;
use crate::tree::{Content, Inline, Item, ShownId};
use renderer_dom::node::Node;
use renderer_dom::ranges::index;
use renderer_dom::{Kind, Tree, shadow};
use renderer_heap::Ref;

/// A node and a place in it, as DOM §5.2 "boundary point" has them.
pub type Caret = (Ref<Node>, u32);

/// Where the box or the lines that are looked at begin, and the point from there.
struct At {
    of: BoxId,
    fragment: FragmentId,
    shown: ShownId,
    point: [f64; 2],
}

/// Which end of a box is asked for, where the point is beside it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    /// By how far across it is.
    Near,
    Start,
    End,
}

/// The place next to the point, which counts from the corner of the page, in this box. None for a box that nothing can be in.
pub fn at(laid: Laid<'_>, unit: Unit, point: [f64; 2], advances: Advances<'_>) -> Option<Caret> {
    let own = |axis: usize| point[axis] - unit.at[axis].pixels();
    let mut at = At {
        of: unit.of,
        fragment: unit.fragment,
        shown: unit.shown,
        point: [own(0), own(1)],
    };
    if let Content::Replaced(..) = laid.contents.get(at.of).content {
        let size = laid.layouter.get(at.fragment).size[0].pixels();
        return Some(beside(laid, at.shown, at.point[0] >= size / 2.0));
    }
    loop {
        let (shown, style) = (laid.boxes.shown(at.shown), &laid.contents.get(at.of).style);
        let fragment = laid.layouter.get(at.fragment);
        if style.scrolls() {
            let by = laid.gone(shown.of, style, fragment);
            at.point = [0, 1].map(|axis: usize| at.point[axis] + by[axis].pixels());
        }
        let within = |of: &BoxId, kid: usize, by: Point, fragment: FragmentId| At {
            of: *of,
            fragment,
            shown: shown.kids[kid].expect("a box says what it shows"),
            point: [0, 1].map(|axis: usize| at.point[axis] - by[axis].pixels()),
        };
        match (laid.content(at.of, fragment), &fragment.parts) {
            (_, Parts::Columns(columns)) => {
                let is_before = |(by, _): &&(Point, FragmentId)| by[0].pixels() <= at.point[0];
                let column = columns.iter().rfind(is_before);
                let (by, id) = column.or(columns.first())?;
                at = At {
                    fragment: *id,
                    point: [0, 1].map(|axis: usize| at.point[axis] - by[axis].pixels()),
                    ..at
                };
            }
            (content, Parts::Blocks(_) | Parts::Some(_)) if content.kids().is_some() => {
                let boxes = content.kids().expect("it was asked");
                let kids = fragment.numbered().filter_map(|(kid, by, fragment)| {
                    let (kid, fragment) = (kid as usize, fragment?);
                    let (of, by) = (&boxes[kid], &by);
                    let style = &laid.contents.get(*of).style;
                    let is_one = !style.is_floating()
                        && !style.is_out_of_flow()
                        && !style.is_marker
                        && !laid.layouter.get(fragment).size[1].is_zero();
                    is_one.then(|| within(of, kid, *by, fragment))
                });
                let ends = |kid: &At| laid.layouter.get(kid.fragment).size[1].pixels();
                let mut last = None;
                for kid in kids {
                    let is_it = kid.point[1] < ends(&kid);
                    last = Some(kid);
                    if is_it {
                        break;
                    }
                }
                match last {
                    Some(kid) => at = kid,
                    None => return Some((shown.of, 0)),
                }
            }
            (Content::Lines(inline), Parts::Lines(lines)) => {
                let Some((row, mut place, mut side)) = nearest(inline, lines, at.point) else {
                    return Some((shown.of, 0));
                };
                let shown_as =
                    |piece: &Piece| shown.kids[piece.item as usize].expect("what is seen says how");
                let piece = row.pieces[place];
                if let (Shows::Box(fragment), Item::Atomic(id), Side::Near) =
                    (piece.shows, &inline.items[piece.item as usize], side)
                {
                    let inner = within(id, piece.item as usize, piece.at, fragment);
                    if !matches!(laid.contents.get(*id).content, Content::Replaced(..)) {
                        let x = inner.point[0];
                        if (0.0..piece.size[0].pixels()).contains(&x) {
                            at = inner;
                            continue;
                        }
                        // Beside it the caret is before all that is in it or behind that.
                        let of = laid.boxes.shown(shown_as(piece)).of;
                        let is_behind = (x < 0.0) == row.is_rtl;
                        let count = shadow::flat_children(laid.store, laid.mem, of).count();
                        return Some((of, if is_behind { count as u32 } else { 0 }));
                    }
                    let is_behind = inner.point[0] >= piece.size[0].pixels() / 2.0;
                    return Some(beside(laid, shown_as(piece), is_behind));
                }
                let mut unit = None;
                if let (Side::Near, Shows::Text(start, end)) = (side, piece.shows) {
                    let found = unit_at(inline, (row.of, piece), at.point[0], advances);
                    match found == start || found == end {
                        true => {
                            (place, side) = row.at_edge(place, (found == start) != piece.is_rtl())
                        }
                        false => unit = Some(found),
                    }
                }
                let piece = row.pieces[place];
                let Shows::Text(start, end) = piece.shows else {
                    return Some(beside(laid, shown_as(piece), side == Side::End));
                };
                let unit = unit.unwrap_or(if side == Side::End { end } else { start });
                let of = laid.boxes.shown(shown_as(piece)).of;
                return in_text(laid, of, (inline, piece), unit);
            }
            _ => return Some((shown.of, 0)),
        }
    }
}

/// The unit of a field's text that is next to a point on the page.
pub fn in_field(lined: Lined<'_>, point: [f64; 2], advances: Advances<'_>) -> u32 {
    let (inline, lines) = (lined.inline, lined.lines);
    let point = [0, 1].map(|axis: usize| point[axis] - lined.origin[axis].pixels());
    let is_at =
        |line: &&Line| (line.top.pixels()..(line.top + line.height).pixels()).contains(&point[1]);
    if let Some(line) = lines
        .iter()
        .find(is_at)
        .filter(|line| line.pieces.is_empty())
    {
        return line.unit;
    }
    let Some((row, mut place, mut side)) = nearest(inline, lines, point) else {
        return 0;
    };
    let piece = row.pieces[place];
    if let (Side::Near, Shows::Text(start, end)) = (side, piece.shows) {
        let found = unit_at(inline, (row.of, piece), point[0], advances);
        if found != start && found != end {
            return found;
        }
        (place, side) = row.at_edge(place, (found == start) != piece.is_rtl());
    }
    let piece = row.pieces[place];
    match (piece.shows, &inline.items[piece.item as usize]) {
        (Shows::Text(start, _), Item::Break(_)) => start,
        (Shows::Text(start, end), _) => {
            if side == Side::End {
                end
            } else {
                start
            }
        }
        _ => 0,
    }
}

/// The place before a node, or behind it.
fn beside(laid: Laid<'_>, shown: ShownId, is_behind: bool) -> Caret {
    let of = laid.boxes.shown(shown).of;
    let at = index(laid.mem, of) + u32::from(is_behind);
    (laid.mem.get(of).parent(), at)
}

/// The pieces of a line that a caret may be beside, and which one the point is next to at which side. Nothing is beside a space that the
/// end of a line took.
fn nearest<'a>(
    inline: &Inline,
    lines: &'a [Line],
    [x, y]: [f64; 2],
) -> Option<(Row<'a>, usize, Side)> {
    let row = |line: &'a Line| Row::of(inline, line);
    let place = |at: &usize, row: &Row<'_>| row.pieces[*at].item_and_unit();
    let first = lines.iter().find_map(|line| Some((line, row(line)?)))?;
    if y < first.0.top.pixels() {
        let row = first.1;
        let at = (0..row.pieces.len()).min_by_key(|at| place(at, &row))?;
        return Some((row, at, Side::Start));
    }
    let mut rows = lines
        .iter()
        .filter(|line| y < (line.top + line.height).pixels());
    let Some(row) = rows.find_map(row) else {
        let row = lines.iter().rev().find_map(row)?;
        let at = (0..row.pieces.len()).max_by_key(|at| place(at, &row))?;
        return Some((row, at, Side::End));
    };
    let at = row.beside(x)?;
    Some((row, at, Side::Near))
}

/// What a caret in a line may be beside, from the left on.
struct Row<'a> {
    of: &'a Line,
    pieces: Vec<&'a Piece>,
    is_rtl: bool,
}

impl<'a> Row<'a> {
    /// None for a line in which a caret is beside nothing.
    fn of(inline: &Inline, line: &'a Line) -> Option<Row<'a>> {
        let is_one = |piece: &&Piece| match (piece.shows, &inline.items[piece.item as usize]) {
            (Shows::Text(start, end), _) => start != end,
            // What stands beside the lines is none of their text.
            (shows, item) => matches!(shows, Shows::Box(_)) && !matches!(item, Item::Aside(_)),
        };
        let pieces: Vec<&Piece> = line.pieces.iter().filter(is_one).collect();
        let is_rtl = line.is_rtl;
        (!pieces.is_empty()).then_some(Row {
            of: line,
            pieces,
            is_rtl,
        })
    }

    /// The piece that a point is in, or else the next one in the direction of the paragraph, or the last. Of those that end or begin at one
    /// place Chrome 159 takes the leftmost.
    fn beside(&self, x: f64) -> Option<usize> {
        let along = |x: f64| if self.is_rtl { -x } else { x };
        let x = along(x);
        let mut behind: Option<(f64, usize)> = None;
        let mut before: Option<(f64, usize)> = None;
        for (at, piece) in self.pieces.iter().enumerate() {
            let ends = [piece.at[0], piece.at[0] + piece.size[0]].map(|x| along(x.pixels()));
            let (start, end) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
            if x < start {
                if behind.is_none_or(|(least, _)| start < least) {
                    behind = Some((start, at));
                }
            } else if x < end {
                return Some(at);
            } else if before.is_none_or(|(most, _)| end > most) {
                before = Some((end, at));
            }
        }
        behind.or(before).map(|(_, at)| at)
    }

    /// Where texts that go one way and the other meet, two places are one to the eye. Blink's BidiAdjustment::AdjustForHitTest has the caret
    /// at the left or the right edge of a piece be at the end of this one, or at its beginning.
    fn at_edge(&self, at: usize, is_left: bool) -> (usize, Side) {
        let level = |at: usize| self.pieces[at].level;
        let is_rtl = |at: usize| level(at) & 1 == 1;
        // What a piece has at its left and at its right.
        let side = |at: usize, is_left: bool| match is_rtl(at) == is_left {
            true => Side::End,
            false => Side::Start,
        };
        let next = |at: usize, is_left: bool| match is_left {
            true => at.checked_sub(1),
            false => Some(at + 1).filter(|at| *at < self.pieces.len()),
        };
        let own = level(at);
        let beside = next(at, is_left).map(level);
        if beside == Some(own) || self.is_rtl == is_rtl(at) {
            return (at, side(at, is_left));
        }
        let is_inner = beside.is_some_and(|beside| beside > own);
        // Over what lies deeper there, or to the other end of what is as deep.
        let way = is_left == is_inner;
        let mut to = at;
        while let Some(further) = next(to, way) {
            let goes_on = match is_inner {
                true => level(further) > own,
                false => level(further) >= own,
            };
            if !goes_on {
                break;
            }
            to = further;
        }
        match is_inner {
            true => (to, side(to, !is_left)),
            false => (to, side(at, !is_left)),
        }
    }
}

/// Beside which piece of a line a caret is drawn that is at the left or the right edge of one, and at which edge of it: Blink's
/// BidiAdjustment::AdjustForInlineCaretPositionResolution.
pub(crate) fn edge<'a>(
    inline: &Inline,
    line: &'a Line,
    piece: &'a Piece,
    is_left: bool,
) -> (&'a Piece, bool) {
    let Some(row) = Row::of(inline, line) else {
        return (piece, is_left);
    };
    let Some(at) = row.pieces.iter().position(|of| std::ptr::eq(*of, piece)) else {
        return (piece, is_left);
    };
    let level = |at: usize| row.pieces[at].level;
    let is_rtl = |at: usize| level(at) & 1 == 1;
    // `Forward` leads away from the edge, over the piece.
    let next = |at: usize, is_forward: bool| match is_forward == is_left {
        true => Some(at + 1).filter(|at| *at < row.pieces.len()),
        false => at.checked_sub(1),
    };
    let last = |is_forward: bool, holds: &dyn Fn(u8) -> bool| {
        let all = std::iter::successors(Some(at), |at| next(*at, is_forward));
        let mut all = all
            .enumerate()
            .take_while(|(i, at)| *i == 0 || holds(level(*at)));
        all.by_ref().last().expect("it is one itself").1
    };
    let own = level(at);
    let back = next(at, false);
    let (to, is_left) = if is_rtl(at) == row.is_rtl {
        let begins = back.is_none_or(|back| match is_left {
            true => is_rtl(back) == is_rtl(at) || level(back) > own,
            false => level(back) >= own,
        });
        match back.filter(|_| !begins).map(level) {
            None => (at, is_left),
            Some(outer) => {
                let mut on = std::iter::successors(next(at, true), |at| next(*at, true));
                let found = on.find(|at| level(*at) <= outer);
                match found.is_some_and(|at| level(at) == outer) {
                    true => (at, is_left),
                    false => (last(false, &|level| level >= outer), is_left),
                }
            }
        }
    } else {
        match back.map(level) {
            Some(beside) if beside == own => (at, is_left),
            Some(beside) if beside > own => (last(false, &|level| level > own), is_left),
            _ => (last(true, &|level| level >= own), !is_left),
        }
    };
    (row.pieces[to], is_left)
}

/// The unit of a text before which a point is that is so far across the line.
fn unit_at(inline: &Inline, (row, piece): (&Line, &Piece), x: f64, advances: Advances<'_>) -> u32 {
    let Shows::Text(start, _) = piece.shows else {
        unreachable!("a box was looked at before");
    };
    let Item::Text(.., style) = &inline.items[piece.item as usize] else {
        return start;
    };
    let widths = advances(style, &inline.units, piece.units());
    let widths = widened(std::slice::from_ref(row), start, widths);
    // From the end that the text begins at.
    let left = x - piece.at[0].pixels();
    let x = match piece.is_rtl() {
        true => widths.iter().copied().map(f64::from).sum::<f64>() - left,
        false => left,
    };
    let (mut unit, mut left) = (start, 0.0);
    let mut widths = widths.into_iter().map(f64::from).peekable();
    while let Some(width) = widths.next() {
        if x < left + width / 2.0 {
            break;
        }
        (left, unit) = (left + width, unit + 1);
        // What is of one character stays together.
        while widths.peek() == Some(&0.0) && !is_nothing(inline.units[unit as usize]) {
            widths.next();
            unit += 1;
        }
    }
    unit
}

/// The place in the text that the piece is of, whose element is `of`, before a unit, or beside an element that ends a line.
fn in_text(
    laid: Laid<'_>,
    of: Ref<Node>,
    (inline, piece): (&Inline, &Piece),
    unit: u32,
) -> Option<Caret> {
    let mem = laid.mem;
    let items = |r: &Ref<Node>| {
        let lines = laid.lines_of(*r)?;
        let items = laid.boxes.items(*r)?;
        (std::ptr::eq(lines, inline) && items.contains(&piece.item)).then_some(items)
    };
    let mut texts = shadow::flat_children(laid.store, mem, of);
    let found = texts.find(|r| mem.get(*r).is_a(Kind::Text) && items(r).is_some());
    let Some(r) = found else {
        // A line that stands in a box with nothing in it, or a `br`.
        if laid.own(of).is_some() {
            return Some((of, 0));
        }
        return Some((mem.get(of).parent(), index(mem, of)));
    };
    let places = text_places(laid, r, inline, items(&r)?)?;
    // What was taken out before a unit is before the place too.
    let offset = places.iter().rposition(|at| *at <= unit)?;
    Some((r, offset as u32))
}
