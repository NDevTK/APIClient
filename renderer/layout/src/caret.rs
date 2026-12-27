//! cssom-view-1 §5 caretPositionFromPoint(): the place in a text, or beside a box, that is next to a point in a box, as Chrome 159 finds it.
//!
//! From the box that the point hits it goes down to the first in it that ends below the point, and to the last where none does. Of lines it
//! takes the one that the point is beside, and of that the piece: above the first line it is at the start of that, and below the last at
//! the end.
//!
//! Residual. Not covered: the text of a control, which has no boxes here. The next diff builds: the shadow tree that Chrome has in an
//! `input`. Absence shows as: a place before or behind an `input` for a point in its text.

use crate::fragment::{FragmentId, Line, Parts, Piece, Point, Shows};
use crate::order::Unit;
use crate::place::{Advances, Laid, text_places};
use crate::store::BoxId;
use crate::style::TextStyle;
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
    if let Content::Replaced(_) = laid.contents.get(at.of).content {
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
                let (piece, side) = nearest(inline, lines, at.point)?;
                let item = &inline.items[piece.item as usize];
                let kid = shown.kids[piece.item as usize].expect("what is seen says how");
                if let (Shows::Box(fragment), Item::Atomic(id)) = (piece.shows, item) {
                    let inner = within(id, piece.item as usize, piece.at, fragment);
                    let is_plain = !matches!(laid.contents.get(*id).content, Content::Replaced(_));
                    if is_plain && side == Side::Near {
                        at = inner;
                        continue;
                    }
                    let is_behind = match side {
                        Side::Near => inner.point[0] >= piece.size[0].pixels() / 2.0,
                        side => side == Side::End,
                    };
                    return Some(beside(laid, kid, is_behind));
                }
                let of = laid.boxes.shown(kid).of;
                return in_text(laid, of, (inline, piece), (at.point[0], side), advances);
            }
            _ => return Some((shown.of, 0)),
        }
    }
}

/// The place before a node, or behind it.
fn beside(laid: Laid<'_>, shown: ShownId, is_behind: bool) -> Caret {
    let of = laid.boxes.shown(shown).of;
    let at = index(laid.mem, of) + u32::from(is_behind);
    (laid.mem.get(of).parent(), at)
}

/// The piece next to the point, and which side of it. Nothing is beside a space that the end of a line took, nor beside what breaks a line
/// that has something else.
fn nearest<'a>(inline: &Inline, lines: &'a [Line], [x, y]: [f64; 2]) -> Option<(&'a Piece, Side)> {
    // What stands beside the lines is none of their text.
    let is_aside = |piece: &Piece| matches!(inline.items[piece.item as usize], Item::Aside(_));
    let is_one = |piece: &&Piece| match piece.shows {
        Shows::Text(start, end) => start != end,
        shows => matches!(shows, Shows::Box(_)) && !is_aside(piece),
    };
    let has_one = |line: &&Line| line.pieces.iter().any(|piece| is_one(&piece));
    let first = lines.iter().find(has_one)?;
    if y < first.top.pixels() {
        return Some((first.pieces.iter().find(is_one)?, Side::Start));
    }
    let of = lines
        .iter()
        .filter(has_one)
        .find(|line| y < (line.top + line.height).pixels());
    let Some(line) = of else {
        let last = lines.iter().rfind(has_one)?;
        return Some((last.pieces.iter().rfind(is_one)?, Side::End));
    };
    let mut last = None;
    let is_break = |piece: &Piece| matches!(inline.items[piece.item as usize], Item::Break(_));
    for piece in line.pieces.iter().filter(is_one) {
        if last.is_some() && is_break(piece) {
            break;
        }
        last = Some((piece, Side::Near));
        if x < (piece.at[0] + piece.size[0]).pixels() {
            break;
        }
    }
    last
}

/// The place in the text that the piece is of, whose element is `of`, or beside an element that ends a line.
fn in_text(
    laid: Laid<'_>,
    of: Ref<Node>,
    (inline, piece): (&Inline, &Piece),
    (x, side): (f64, Side),
    advances: Advances<'_>,
) -> Option<Caret> {
    let mem = laid.mem;
    let Shows::Text(start, end) = piece.shows else {
        unreachable!("a box was looked at before");
    };
    let item = &inline.items[piece.item as usize];
    let items = |r: &Ref<Node>| {
        let lines = laid.lines_of(*r)?;
        let items = laid.boxes.items(*r)?;
        (std::ptr::eq(lines, inline) && items.contains(&piece.item)).then_some(items)
    };
    let mut texts = shadow::flat_children(laid.store, mem, of);
    let found = texts.find(|r| mem.get(*r).is_a(Kind::Text) && items(r).is_some());
    let Some(r) = found else {
        // A `br`.
        return Some((mem.get(of).parent(), index(mem, of)));
    };
    let places = text_places(laid, r, inline, items(&r)?)?;
    let widths = match (item, side) {
        (Item::Text(.., style), Side::Near) => {
            let style: &TextStyle = style;
            advances(style, &inline.units[start as usize..end as usize])
        }
        _ => Vec::new(),
    };
    let mut place = match side {
        Side::End => end,
        _ => start,
    };
    let mut left = piece.at[0].pixels();
    let mut widths = widths.into_iter().map(f64::from).peekable();
    while let Some(width) = widths.next() {
        if x < left + width / 2.0 {
            break;
        }
        (left, place) = (left + width, place + 1);
        // What is of one character stays together.
        while widths.next_if_eq(&0.0).is_some() {
            place += 1;
        }
    }
    // What was taken out before a unit is before the place too.
    let offset = places.iter().rposition(|at| *at <= place)?;
    Some((r, offset as u32))
}
