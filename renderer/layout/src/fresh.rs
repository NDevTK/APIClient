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
use crate::tree::{Content, Item, Made, ShownId};
use crate::unit::LayoutUnit;
use renderer_base::hash::Seeded;
use renderer_css::style::Style;
use renderer_css::transform::{self, Flat};
use renderer_dom::Node;
use renderer_heap::Ref;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, Hash};
use std::sync::Arc;

/// An element with a box of its own that is not as it was.
#[derive(Clone, Copy, Debug)]
pub struct Fresh {
    pub of: Ref<Node>,
    /// The place among all of them of the element whose box is around.
    pub around: Option<u32>,
    /// The nearest one around that carries it.
    pub carrier: Option<Ref<Node>>,
    /// As if nothing was scrolled, stuck or turned: from the corner of the nearest box around that sticks, or of the page.
    pub at: Point,
    /// It is in a box that sticks, or is one, and it goes with the window.
    pub sticks: bool,
    pub is_fixed: bool,
    /// Something in it is another, and neither its own box nor what has its place there. A build with asserts alone finds these, for who asks
    /// where boxes stand to see that it is so.
    pub is_alike: bool,
}

/// How a box carries what is in it to another place than the one that the layout gave it: it is turned, scrolls or sticks, or cuts it off.
#[derive(Clone, Copy, Debug)]
pub struct Carries {
    /// Its corner, as `Fresh::at`.
    pub at: [f64; 2],
    pub stuck: [f64; 2],
    pub gone: [f64; 2],
    pub map: Flat,
    /// The left, the top, the right and the bottom of what it leaves, from its corner.
    pub port: [f64; 4],
}

/// One that carries, and what carries it. Those around another are before it.
#[derive(Clone, Copy, Debug)]
pub struct Carrier {
    pub of: Ref<Node>,
    pub around: Option<Ref<Node>>,
    pub sticks: bool,
    pub now: Carries,
}

/// What was known of a box, by all that says where it and what is in it stand.
struct Known {
    stamp: u64,
    fragment: Arc<Fragment>,
    at: Point,
    by: u64,
    made: Made,
}

/// What is looked for.
#[derive(Clone, Copy, Debug)]
pub enum Sees {
    /// Boxes that stand elsewhere, as if nothing was scrolled, stuck or turned. By this two styles that are laid out the same are one to who looks.
    Places(fn(&Style, &Style) -> bool),
    /// As well those of which something else can be painted, since a box around was moved or cuts them off elsewhere.
    Painted,
    /// The same with those that are painted fully transparent.
    All,
}

/// The boxes of the last look. A column has a part of a box of its own.
#[derive(Default)]
pub struct Before {
    all: HashMap<(ShownId, u32), Known, Seeded>,
    /// Those that were wholly transparent then.
    clear: HashSet<(ShownId, u32), Seeded>,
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
    carrier: Option<Ref<Node>>,
    sticks: bool,
    is_fixed: bool,
    /// What it is in was not there at the last look, so what was known of it is of long ago.
    is_new: bool,
}

impl Known {
    /// Whether the box stands where it did with all that has its place in it, whatever is in the boxes in it, which are of other elements each:
    /// nothing reaches out of it, and there are no lines, which have a text or an inline box of its own.
    fn stands_as(&self, was: &Known, alike: fn(&Style, &Style) -> bool) -> bool {
        let is_closed = |fragment: &Fragment| {
            let own = Extent::of(fragment.size);
            let has_blocks = matches!(fragment.parts, Parts::Blocks(_) | Parts::Some(_));
            has_blocks && own.with(Point::default(), Some(fragment.whole())) == own
        };
        self.made.is(&was.made, alike)
            && (self.at, self.by) == (was.at, was.by)
            && self.fragment.size == was.fragment.size
            && [self, was].iter().all(|of| is_closed(&of.fragment))
    }
}

/// What is around with one thing more.
fn with(names: Seeded, by: u64, more: impl Hash) -> u64 {
    names.hash_one((by, more))
}

fn moved(at: Point, by: Point) -> Point {
    [at[0] + by[0], at[1] + by[1]]
}

impl Before {
    /// Those that are another than at the last look, which was for the same, each behind the one around it, and those of them and around them that
    /// carry. For places one that is wholly transparent from now on is among them, and nothing that is in it. That a box was scrolled is not found where nothing else of it is another.
    pub fn fresh(&mut self, laid: Laid<'_>, sees: Sees) -> (Vec<Fresh>, Vec<Carrier>) {
        let alike = match sees {
            Sees::Places(alike) => Some(alike),
            Sees::Painted | Sees::All => None,
        };
        let is_seen = alike.is_none();
        if self.all.len() > 2 * self.whole + 64 {
            // Much of it is of boxes that are gone.
            *self = Before::default();
        }
        let is_first = self.all.is_empty();
        let (mut found, mut numbers) = (Vec::new(), HashMap::<Ref<Node>, u32, Seeded>::default());
        let mut carriers = Vec::new();
        let mut open = Vec::new();
        self.begin(laid, is_seen, &mut open);
        while let Some(next) = open.pop() {
            let shown = laid.boxes.shown(next.shown);
            let is_clear = |style: &Arc<Style>| {
                let opacity = style.named("opacity").number();
                opacity.is_some_and(|of| of.0 == 0.0)
            };
            let key = (next.shown, next.column);
            let is_own = shown.style.is_some() && next.shown.part == 0;
            if !matches!(sees, Sees::All) && shown.style.as_ref().is_some_and(is_clear) {
                // It stands nowhere from now on, nor does what is in it.
                self.all.remove(&key);
                if self.clear.insert(key) && alike.is_some() && is_own && next.column == 0 {
                    found.push(Fresh {
                        of: shown.of,
                        around: next.around,
                        carrier: next.carrier,
                        at: next.at,
                        sticks: next.sticks,
                        is_fixed: next.is_fixed,
                        is_alike: false,
                    });
                }
                continue;
            }
            self.clear.remove(&key);
            let fragment = laid.layouter.get(next.fragment);
            let known = Known {
                stamp: laid.boxes.stamp(shown.of),
                fragment: fragment.clone(),
                at: next.at,
                by: next.by,
                made: laid.boxes.made(shown.of),
            };
            let is_as_before = |was: &Known| {
                was.stamp == known.stamp
                    && Arc::ptr_eq(&was.fragment, &known.fragment)
                    && (was.at, was.by) == (known.at, known.by)
            };
            let was = self.all.get(&key).filter(|_| !next.is_new);
            if was.is_some_and(is_as_before) {
                continue;
            }
            let style = &laid.contents.get(next.of).style;
            let cuts = style.overflow != [Overflow::Visible; 2];
            let is_plain = !cuts && style.position == Position::Static;
            let is_alike = is_plain
                && next.column == 0
                && shown
                    .kids
                    .iter()
                    .all(|kid| kid.is_some_and(|kid| kid.of != shown.of))
                && was
                    .zip(alike)
                    .is_some_and(|(was, alike)| known.stands_as(was, alike))
                && laid.turned(shown.of, style, fragment).is_none();
            let is_new = was.is_none();
            self.all.insert(key, known);
            let is_stuck = style.position == Position::Sticky;
            let sticks = next.sticks || is_stuck;
            let is_first_of = is_own && !numbers.contains_key(&shown.of);
            let around = match is_own && (!is_alike || cfg!(debug_assertions)) {
                true => Some(*numbers.entry(shown.of).or_insert_with(|| {
                    found.push(Fresh {
                        of: shown.of,
                        around: next.around,
                        carrier: next.carrier,
                        at: next.at,
                        sticks,
                        is_fixed: next.is_fixed,
                        is_alike,
                    });
                    found.len() as u32 - 1
                })),
                // What stands as it did moves nothing in it.
                false if is_own => None,
                false => next.around,
            };
            let map = laid.turned(shown.of, style, fragment);
            let carries = is_own && (map.is_some() || is_stuck || cuts);
            if carries && is_first_of {
                carriers.push(Carrier {
                    of: shown.of,
                    around: next.carrier,
                    sticks: is_stuck,
                    now: Carries {
                        at: next.at.map(LayoutUnit::pixels),
                        stuck: match is_stuck {
                            true => stuck(laid, shown.of),
                            false => [0.0; 2],
                        },
                        gone: gone(laid, shown.of, style, fragment),
                        map: map.unwrap_or(Flat::IDENTITY),
                        port: port(style, fragment),
                    },
                });
            }
            let by = match (is_seen, carries) {
                (true, _) => inside(self.names, laid, &next, style, fragment),
                // Which box carries them, and not whereto.
                (false, true) => with(self.names, next.by, shown.of),
                (false, false) => next.by,
            };
            let inner = Open {
                at: if is_stuck { Point::default() } else { next.at },
                carrier: if carries {
                    Some(shown.of)
                } else {
                    next.carrier
                },
                around,
                sticks,
                by,
                is_new,
                ..next
            };
            let from = open.len();
            goes_in(laid, &inner, fragment, &mut open);
            open[from..].reverse();
        }
        if is_first {
            self.whole = self.all.len();
        }
        (found, carriers)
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
            carrier: None,
            sticks: false,
            is_fixed: away.is_fixed,
            is_new: false,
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
            carrier: None,
            sticks: false,
            is_fixed: false,
            is_new: false,
        });
    }
}

fn stuck(laid: Laid<'_>, of: Ref<Node>) -> [f64; 2] {
    let own = laid.own(of);
    own.map_or([0.0; 2], |own| own.stuck.map(LayoutUnit::pixels))
}

fn gone(laid: Laid<'_>, of: Ref<Node>, style: &BoxStyle, fragment: &Fragment) -> [f64; 2] {
    match style.scrolls() {
        true => laid.gone(of, style, fragment).map(LayoutUnit::pixels),
        false => [0.0; 2],
    }
}

fn port(style: &BoxStyle, fragment: &Fragment) -> [f64; 4] {
    let ([start, size], mut all) = (fragment.port(style), [f64::NEG_INFINITY; 4]);
    for axis in 0..2 {
        let is_cut = style.overflow[axis] != Overflow::Visible;
        let sides = [start[axis], start[axis] + size[axis]].map(LayoutUnit::pixels);
        [all[axis], all[axis + 2]] = match is_cut {
            true => sides,
            false => [f64::NEG_INFINITY, f64::INFINITY],
        };
    }
    all
}

/// How far a box that carries is stuck and scrolled now, which no change of it says.
pub fn goes(laid: Laid<'_>, of: Ref<Node>) -> Option<[[f64; 2]; 2]> {
    let own = laid.own(of)?;
    let gone = gone(laid, of, own.style, own.fragment);
    Some([own.stuck.map(LayoutUnit::pixels), gone])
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
    if style.position == Position::Sticky {
        by = with(names, by, own.at);
    }
    if style.overflow != [Overflow::Visible; 2] {
        by = with(names, by, (own.at, fragment.port(style)));
    }
    if style.scrolls() {
        by = with(names, by, laid.gone(shown.of, style, fragment));
    }
    // css-masking-1 §6.2: of these alone `clip` cuts off what is in them, and the stamp is another with any change of its style.
    if style.is_out_of_flow() && shown.style.as_ref().is_some_and(is_clipped) {
        by = with(names, by, laid.boxes.stamp(shown.of));
    }
    by
}

fn is_clipped(style: &Arc<Style>) -> bool {
    word(style, "clip") != "auto"
}

/// How far an element's box goes with what is painted with it, from its corner: not what is positioned, turned or lets what is below be seen, which
/// is an element's own to say. It goes into no box that does not reach out of what was found.
pub fn joined(laid: Laid<'_>, element: Ref<Node>, own: &Own<'_>) -> Extent {
    let mut all = Extent::of(own.fragment.size);
    let zero = [LayoutUnit::ZERO; 2];
    let lets = |style: &BoxStyle| style.overflow == [Overflow::Visible; 2];
    let is_in = |all: &Extent, at: Point, of: Option<Extent>| all.with(at, of) == *all;
    let is_cut = own.style.overflow.map(|of| of != Overflow::Visible);
    if is_cut == [true; 2] || is_in(&all, zero, Some(own.fragment.whole())) {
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
        carrier: None,
        sticks: false,
        is_fixed: false,
        is_new: false,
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
    for axis in (0..2).filter(|axis| is_cut[*axis]) {
        (all.from[axis], all.to[axis]) = (LayoutUnit::ZERO, own.fragment.size[axis]);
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
