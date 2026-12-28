//! Which elements have a box that is not as it was: what a frame changed, found by the fragments, of which a box that nothing changed has the very
//! same one. So a look goes into no box that is as before at its place, as Blink's pre-paint goes into none that needs no update.
//!
//! What it knows of the look before stands in no record, so it says no more than what may be passed over. Without it all elements are fresh, and
//! who asks comes to the same.
//!
//! Residual. Not covered: what is in a `foreignObject`, which no fragment of the page holds, and a rest within the walk. The next diff builds: the
//! boxes of a drawing as those of the one around it. Absence shows as: a text in a drawing that moves and is told of to nobody.

use crate::fragment::{Extent, Fragment, FragmentId, Parts, Point, Shows};
use crate::place::{Laid, Own};
use crate::store::BoxId;
use crate::style::{BoxStyle, Overflow, Position, word};
use crate::tree::{Content, Item, ShownId};
use crate::unit::LayoutUnit;
use renderer_base::hash::Seeded;
use renderer_css::style::Style;
use renderer_css::transform;
use renderer_dom::Node;
use renderer_heap::Ref;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hash, Hasher};
use std::sync::Arc;

/// An element with a box of its own that is not as it was.
#[derive(Clone, Copy, Debug)]
pub struct Fresh {
    pub of: Ref<Node>,
    /// The place among all of them of the element whose box is around.
    pub around: Option<u32>,
    /// It is in a box that sticks, or is one, and it goes with the window.
    pub sticks: bool,
    pub is_fixed: bool,
}

/// What was known of a box, by all that says where it and what is in it stand.
struct Known {
    stamp: u64,
    fragment: Arc<Fragment>,
    at: Point,
    by: u64,
}

/// The boxes of the last look. A column has a part of a box of its own.
#[derive(Default)]
pub struct Before {
    all: HashMap<(ShownId, u32), Known, Seeded>,
    /// How many there were behind the last look that knew of none.
    whole: usize,
    names: Seeded,
}

struct Open {
    shown: ShownId,
    of: BoxId,
    fragment: FragmentId,
    column: u32,
    /// From the corner of the page, as if nothing was scrolled or moved.
    at: Point,
    /// All that moves or cuts it off beside its place.
    by: u64,
    around: Option<u32>,
    sticks: bool,
    is_fixed: bool,
}

/// What is around with one thing more.
fn with(names: Seeded, by: u64, more: impl Hash) -> u64 {
    let mut state = names.build_hasher();
    (by, more).hash(&mut state);
    state.finish()
}

fn moved(at: Point, by: Point) -> Point {
    [at[0] + by[0], at[1] + by[1]]
}

impl Before {
    /// Those that are another than at the last look, each behind the one around it. `is_seen`: as well those of which something else can be
    /// seen, since a box around was scrolled, moved or cuts them off elsewhere.
    pub fn fresh(&mut self, laid: Laid<'_>, is_seen: bool) -> Vec<Fresh> {
        if self.all.len() > 2 * self.whole + 64 {
            // Much of it is of boxes that are gone.
            *self = Before::default();
        }
        let is_first = self.all.is_empty();
        let (mut found, mut numbers) = (Vec::new(), HashMap::<Ref<Node>, u32, Seeded>::default());
        let mut open = Vec::new();
        self.begin(laid, is_seen, &mut open);
        while let Some(next) = open.pop() {
            let shown = laid.boxes.shown(next.shown);
            let is_clear = |style: &Arc<Style>| {
                let opacity = style.named("opacity").number();
                opacity.is_some_and(|of| of.0 == 0.0)
            };
            if shown.style.as_ref().is_some_and(is_clear) {
                continue;
            }
            let fragment = laid.layouter.get(next.fragment);
            let known = Known {
                stamp: laid.boxes.stamp(shown.of),
                fragment: fragment.clone(),
                at: next.at,
                by: next.by,
            };
            let key = (next.shown, next.column);
            let is_as_before = |was: &Known| {
                was.stamp == known.stamp
                    && Arc::ptr_eq(&was.fragment, &known.fragment)
                    && (was.at, was.by) == (known.at, known.by)
            };
            if self.all.get(&key).is_some_and(is_as_before) {
                continue;
            }
            self.all.insert(key, known);
            let style = &laid.contents.get(next.of).style;
            let sticks = next.sticks || style.position == Position::Sticky;
            let is_own = shown.style.is_some() && next.shown.part == 0;
            let around = match is_own {
                true => Some(*numbers.entry(shown.of).or_insert_with(|| {
                    found.push(Fresh {
                        of: shown.of,
                        around: next.around,
                        sticks,
                        is_fixed: next.is_fixed,
                    });
                    found.len() as u32 - 1
                })),
                false => next.around,
            };
            let by = match is_seen {
                true => inside(self.names, laid, &next, style, fragment),
                false => next.by,
            };
            let inner = Open {
                around,
                sticks,
                by,
                ..next
            };
            let from = open.len();
            goes_in(laid, &inner, fragment, &mut open);
            open[from..].reverse();
        }
        if is_first {
            self.whole = self.all.len();
        }
        found
    }

    /// The root's box, and those that the window holds.
    fn begin(&self, laid: Laid<'_>, is_seen: bool, open: &mut Vec<Open>) {
        let Some(root) = laid.boxes.root else {
            return;
        };
        let (shown, fragment) = (laid.boxes.first_shown, laid.run.fragment());
        let document = laid.document();
        let ([corner, room], at) = (laid.run.port(), (laid.scrolled)(document));
        let window = |at: Point| match is_seen {
            true => with(self.names, 0, [corner, room, at]),
            false => 0,
        };
        let away = laid.run.away.iter().rev().map(|away| Open {
            shown: laid.boxes.shown_at(shown, &away.way),
            of: away.id,
            fragment: away.fragment,
            column: 0,
            at: away.at,
            by: window(if away.is_fixed { Point::default() } else { at }),
            around: None,
            sticks: false,
            is_fixed: away.is_fixed,
        });
        open.extend(away);
        open.push(Open {
            shown,
            of: root,
            fragment,
            column: 0,
            at: laid.run.corner(laid.contents, laid.layouter.get(fragment)),
            by: window(at),
            around: None,
            sticks: false,
            is_fixed: false,
        });
    }
}

/// What moves and cuts off what is in a box.
fn inside(names: Seeded, laid: Laid<'_>, own: &Open, style: &BoxStyle, fragment: &Fragment) -> u64 {
    let mut by = own.by;
    let shown = laid.boxes.shown(own.shown);
    if let Some(of) = shown.style.as_ref().filter(|_| !style.is_anonymous)
        && let Some(matrix) = transform::of(of, fragment.size.map(LayoutUnit::pixels))
    {
        let map = matrix.flat().0;
        by = with(names, by, (own.at, map.map(|row| row.map(f64::to_bits))));
    }
    if style.overflow != [Overflow::Visible; 2] {
        by = with(names, by, (own.at, fragment.port(style)));
    }
    if style.scrolls() {
        by = with(names, by, laid.gone(shown.of, style, fragment));
    }
    by
}

/// How far an element's box goes with what is painted with it, from its corner: not what is positioned, turned or lets what is below be seen, which
/// is an element's own to say. It goes into no box that does not reach out of what was found.
pub fn joined(laid: Laid<'_>, element: Ref<Node>, own: &Own<'_>) -> Extent {
    let mut all = Extent::of(own.fragment.size);
    let zero = [LayoutUnit::ZERO; 2];
    let lets = |style: &BoxStyle| style.overflow == [Overflow::Visible; 2];
    let is_in = |all: &Extent, at: Point, of: Option<Extent>| all.with(at, of) == *all;
    if !lets(own.style) || is_in(&all, zero, Some(own.fragment.whole())) {
        return all;
    }
    let shown = ShownId {
        of: element,
        part: 0,
    };
    let first = Open {
        shown,
        of: own.id,
        fragment: FragmentId(0),
        column: 0,
        at: zero,
        by: 0,
        around: None,
        sticks: false,
        is_fixed: false,
    };
    let mut open = Vec::new();
    goes_in(laid, &first, own.fragment, &mut open);
    texts(own.fragment, zero, &mut all);
    while let Some(next) = open.pop() {
        let (style, fragment) = (
            &laid.contents.get(next.of).style,
            laid.layouter.get(next.fragment),
        );
        let shown = laid.boxes.shown(next.shown);
        if style.position != Position::Static || shown.style.as_deref().is_some_and(is_apart) {
            continue;
        }
        all = all.with(next.at, Some(Extent::of(fragment.size)));
        if lets(style) && !is_in(&all, next.at, Some(fragment.whole())) {
            texts(fragment, next.at, &mut all);
            goes_in(laid, &next, fragment, &mut open);
        }
    }
    all
}

/// Whether an element is painted apart from the box around it by one of these.
pub fn is_apart(style: &Style) -> bool {
    let opacity = style.named("opacity").number();
    word(style, "transform") != "none" || opacity.is_some_and(|of| of.0 < 1.0)
}

fn texts(fragment: &Fragment, at: Point, all: &mut Extent) {
    if let Parts::Lines(lines) = &fragment.parts {
        for piece in lines.iter().flat_map(|line| &line.pieces) {
            if matches!(piece.shows, Shows::Text(..)) {
                *all = all.with(moved(at, piece.at), Some(Extent::of(piece.size)));
            }
        }
    }
}

/// The boxes in one, in their order.
fn goes_in(laid: Laid<'_>, own: &Open, fragment: &Fragment, open: &mut Vec<Open>) {
    let kids = &laid.boxes.shown(own.shown).kids;
    let has = |open: &mut Vec<Open>, of, fragment, shown, by| {
        open.push(Open {
            shown,
            of,
            fragment,
            at: moved(own.at, by),
            ..*own
        });
    };
    let shown = |kid: u32| kids[kid as usize].expect("a box says what it shows");
    let content = laid.content(own.of, fragment);
    match &fragment.parts {
        Parts::Columns(all) => {
            for (at, (by, part)) in (1..).zip(all) {
                open.push(Open {
                    fragment: *part,
                    column: own.column.wrapping_mul(64) + at,
                    at: moved(own.at, *by),
                    ..*own
                });
            }
        }
        Parts::Lines(lines) => {
            let Content::Lines(inline) = content else {
                unreachable!("what has lines has a text");
            };
            for piece in lines.iter().flat_map(|line| &line.pieces) {
                let Shows::Box(into) = piece.shows else {
                    continue;
                };
                let (Item::Atomic(kid) | Item::Aside(kid) | Item::Block(kid)) =
                    &inline.items[piece.item as usize]
                else {
                    unreachable!("only a box is shown as one");
                };
                has(open, *kid, into, shown(piece.item), piece.at);
            }
        }
        Parts::Blocks(_) | Parts::Some(_) => {
            let ids = content.kids().unwrap_or_default();
            for (kid, by, into) in fragment.numbered() {
                if let Some(into) = into {
                    has(open, ids[kid as usize], into, shown(kid), by);
                }
            }
        }
    }
    for away in &fragment.away {
        let shown = laid.boxes.shown_at(own.shown, &away.way);
        has(open, away.id, away.fragment, shown, away.at);
    }
}
