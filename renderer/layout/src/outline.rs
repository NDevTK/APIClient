//! css-ui-4 §3 Outline properties, "the outline may be non-rectangular": what an outline is drawn around, as Blink has it in
//! PhysicalBoxFragment::AddSelfOutlineRects. All lines of an inline box are one outline, with the boxes in them. One with `auto`, a focus
//! ring, has in it what goes over the edge of its box as well, and that of a link what it is the containing block of.
//!
//! Residual. Not covered: the elements of a drawing other than its `svg`. The next diff builds: the bounding box of an element of SVG, by
//! the walk that paints it. Absence shows as: a link in a drawing that has the focus and no ring.

use crate::fragment::{FragmentId, Parts, Point, Shows};
use crate::order::Ringed;
use crate::place::{Area, Laid, Within};
use crate::stacking::{fact, is, is_apart};
use crate::store::BoxId;
use crate::style::{self, Holds, Overflow, Position};
use crate::tree::{Content, Item, ShownId};
use crate::unit::LayoutUnit;
use renderer_base::Work;
use renderer_css::style::Style;
use renderer_css::transform::{self, Flat};
use renderer_dom::{Kind, Node, Space, Tree};
use renderer_heap::Ref;
use std::ops::Range;
use std::rc::Rc;

/// OutlineType.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Reach {
    Plain,
    Ring,
    /// The ring of a link.
    Link,
}

/// A box at its place.
#[derive(Clone, Copy)]
struct Spot {
    of: BoxId,
    fragment: FragmentId,
    shown: ShownId,
    at: Point,
    within: Within,
    /// What the transforms between the element and the box do, if there are any.
    map: Option<Flat>,
    reach: Reach,
}

/// What an item is to the outline.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shares {
    /// Its area is in it.
    Yes,
    /// It is an inline box that adds nothing of its own, or a text in one: the lines around it are thought to cover it.
    No,
}

enum Task {
    Box(Spot),
    /// Those lines of a box from this one on, and what each of the items in the range is.
    Lines(Spot, Rc<[Shares]>, Range<u32>, usize),
    /// Those from this one on that a box holds, of an inline box those which it holds itself.
    Held(Spot, Option<Rc<[u32]>>, usize),
}

/// Goes through what an outline is drawn around.
pub struct Around {
    /// The areas that were found, the first that of the element's box or of its first part.
    pub all: Vec<Area>,
    /// The next one last.
    tasks: Vec<Task>,
    /// What lies in the element's own box needs not be said.
    skips: bool,
}

fn moved(at: Point, by: Point) -> Point {
    [at[0] + by[0], at[1] + by[1]]
}

fn holds([at, size]: Area, [from, inner]: Area) -> bool {
    [0, 1].iter().all(|axis: &usize| {
        at[*axis] <= from[*axis] && from[*axis] + inner[*axis] <= at[*axis] + size[*axis]
    })
}

impl Around {
    /// `is_ring`: the outline is `auto`. `skips`: it goes no further into the areas than their edges, by which one in another says nothing.
    pub fn new(laid: Laid<'_>, of: Ringed, [is_ring, skips]: [bool; 2], work: &mut Work) -> Around {
        let Ringed { unit, item } = of;
        let reach = |shown: ShownId| match is_ring {
            true if is_link(laid, laid.boxes.shown(shown).of) => Reach::Link,
            true => Reach::Ring,
            false => Reach::Plain,
        };
        let spot = Spot {
            of: unit.of,
            fragment: unit.fragment,
            shown: unit.shown,
            at: unit.at,
            within: unit.within,
            map: None,
            reach: reach(unit.shown),
        };
        let mut all = Around {
            all: Vec::new(),
            tasks: Vec::new(),
            skips,
        };
        match item {
            None => all.tasks.push(Task::Box(spot)),
            Some(item) => {
                let shown =
                    unit.shown(laid).kids[item as usize].expect("an inline box shows something");
                let spot = Spot {
                    reach: reach(shown),
                    ..spot
                };
                all.lines(laid, spot, Some(item), work);
            }
        }
        all
    }

    /// Goes on by one box or one line. Whether there is more.
    pub fn step(&mut self, laid: Laid<'_>, work: &mut Work) -> bool {
        if let Some(task) = self.tasks.pop() {
            work.charge(1);
            match task {
                Task::Box(spot) => self.of_box(laid, spot, work),
                Task::Lines(spot, items, range, line) => {
                    self.line(laid, spot, (items, range), line, work);
                }
                Task::Held(spot, own, next) => self.held(laid, spot, own, next),
            }
        }
        !self.tasks.is_empty()
    }

    fn add(&mut self, area: Area, map: Option<Flat>) {
        let area = match map {
            None => area,
            Some(map) => {
                let [[left, top], [wide, high]] = area.map(|of| of.map(LayoutUnit::pixels));
                let corners = [
                    [left, top],
                    [left + wide, top],
                    [left, top + high],
                    [left + wide, top + high],
                ]
                .map(|corner| map.point(corner));
                let end = |axis: usize, of: fn(f64, f64) -> f64| {
                    let all = corners.iter().map(|corner| corner[axis]);
                    all.reduce(of).expect("it has corners") as f32
                };
                let from = [0, 1].map(|axis| LayoutUnit::of(end(axis, f64::min)));
                let to = [0, 1].map(|axis| LayoutUnit::of(end(axis, f64::max)));
                [from, [to[0] - from[0], to[1] - from[1]]]
            }
        };
        let is_known = self.skips && self.all.first().is_some_and(|first| holds(*first, area));
        if !is_known {
            self.all.push(area);
        }
    }

    /// AddOutlineRects of a box.
    fn of_box(&mut self, laid: Laid<'_>, mut spot: Spot, work: &mut Work) {
        let own = &laid.contents.get(spot.of).style;
        let fragment = laid.layouter.get(spot.fragment);
        let shown = laid.boxes.shown(spot.shown);
        if !own.is_anonymous {
            let is_static = own.position == Position::Static;
            if spot.reach == Reach::Ring && is_static && is_link(laid, shown.of) {
                spot.reach = Reach::Link;
            }
            self.add([spot.at, fragment.size], spot.map);
        }
        if spot.reach == Reach::Plain || own.overflow != [Overflow::Visible; 2] || own.skips {
            return;
        }
        spot.within = spot.within.child(own, fragment, spot.at, Point::default());
        if spot.reach == Reach::Link && !fragment.away.is_empty() {
            self.tasks.push(Task::Held(spot, None, 0));
        }
        let content = laid.content(spot.of, fragment);
        match &fragment.parts {
            Parts::Lines(_) => self.lines(laid, spot, None, work),
            Parts::Columns(all) => {
                let columns = all.iter().rev().map(|(by, fragment)| {
                    Task::Box(Spot {
                        fragment: *fragment,
                        at: moved(spot.at, *by),
                        ..spot
                    })
                });
                self.tasks.extend(columns);
            }
            Parts::Blocks(_) | Parts::Some(_) => {
                let Some(boxes) = content.kids() else {
                    return;
                };
                let start = self.tasks.len();
                for (kid, by, fragment) in fragment.numbered() {
                    work.charge(1);
                    let Some(fragment) = fragment else {
                        continue;
                    };
                    let next = (boxes[kid as usize], fragment, shown.kids[kid as usize]);
                    self.tasks
                        .extend(inner(laid, spot, next, by).map(Task::Box));
                }
                self.tasks[start..].reverse();
            }
        }
    }

    /// The lines of a box, or what an inline box that begins at an item has of them.
    fn lines(&mut self, laid: Laid<'_>, spot: Spot, item: Option<u32>, work: &mut Work) {
        let fragment = laid.layouter.get(spot.fragment);
        let Content::Lines(inline) = laid.content(spot.of, fragment) else {
            unreachable!("a box with lines has a text");
        };
        let shown = &laid.boxes.shown(spot.shown).kids;
        let first = item.unwrap_or(0) as usize;
        let items = match item {
            Some(_) => &inline.items[first..end_of(&inline.items, first)],
            None => &inline.items[..],
        };
        work.charge(items.len() as u64);
        let style = |at: usize| {
            let shown = shown[first + at].expect("an inline box shows something");
            let style = laid.boxes.shown(shown).style.as_deref();
            style.expect("an inline box has a style")
        };
        let boxed = boxed(items, style);
        let of_text = match spot.reach {
            Reach::Plain => Shares::No,
            Reach::Ring | Reach::Link => Shares::Yes,
        };
        let (mut shares, mut held) = (Vec::with_capacity(items.len()), Vec::new());
        // Of each inline box that is open what the texts in it are, and what it holds.
        let mut open: Vec<(usize, Shares, Holds)> = Vec::new();
        for (at, of) in items.iter().enumerate() {
            let around = open.last().map_or(of_text, |(_, inner, _)| *inner);
            shares.push(match of {
                Item::Open(own, _) => {
                    let is_own = item.is_some() && at == 0;
                    let is_one = is_own || is_apart(laid.store, style(at), own.position);
                    let inner = match (is_one, boxed[at]) {
                        (true, _) => of_text,
                        (false, true) => Shares::No,
                        (false, false) => around,
                    };
                    open.push((at, inner, own.holds));
                    if is_one { Shares::Yes } else { Shares::No }
                }
                Item::Close => {
                    open.pop();
                    Shares::No
                }
                Item::Text(..) | Item::Mark(..) | Item::Break(_) => around,
                Item::Aside(id) => {
                    let mut holders = open.iter().rev();
                    let holder = holders.find(|(.., holds)| *holds != Holds::None);
                    let is_own = item.is_some() && holder.is_some_and(|(at, ..)| *at == 0);
                    if is_own && laid.contents.get(*id).style.is_out_of_flow() {
                        held.push((first + at) as u32);
                    }
                    Shares::Yes
                }
                Item::Atomic(_) | Item::Block(_) => Shares::Yes,
            });
        }
        if spot.reach == Reach::Link && !held.is_empty() {
            self.tasks.push(Task::Held(spot, Some(held.into()), 0));
        }
        let range = first as u32..(first + shares.len()) as u32;
        self.tasks.push(Task::Lines(spot, shares.into(), range, 0));
    }

    fn line(
        &mut self,
        laid: Laid<'_>,
        spot: Spot,
        (shares, range): (Rc<[Shares]>, Range<u32>),
        line: usize,
        work: &mut Work,
    ) {
        let fragment = laid.layouter.get(spot.fragment);
        let (Parts::Lines(lines), Content::Lines(inline)) =
            (&fragment.parts, laid.content(spot.of, fragment))
        else {
            unreachable!("a box with a text has lines");
        };
        let Some(own) = lines.get(line) else {
            return;
        };
        work.charge(own.pieces.len() as u64);
        let next = Task::Lines(spot, shares.clone(), range.clone(), line + 1);
        self.tasks.push(next);
        let kids = &laid.boxes.shown(spot.shown).kids;
        // CSS 2 §9.2.1.1: a block breaks the inline boxes around it, which have no part beside it.
        let item = |at: u32| &inline.items[at as usize];
        let has_block = own
            .pieces
            .iter()
            .any(|of| matches!(item(of.item), Item::Block(_)));
        let start = self.tasks.len();
        for piece in own
            .pieces
            .iter()
            .filter(|piece| range.contains(&piece.item))
        {
            let shares = shares[(piece.item - range.start) as usize];
            match piece.shows {
                Shows::Text(..) | Shows::Hyphen(_) | Shows::Inline(_) if shares == Shares::No => {}
                Shows::Inline(_) if has_block => {}
                Shows::Text(..) | Shows::Hyphen(_) | Shows::Inline(_) => {
                    if piece.size != Point::default() {
                        self.add([moved(spot.at, piece.at), piece.size], spot.map);
                    }
                }
                Shows::Box(fragment) => {
                    let id = match item(piece.item) {
                        Item::Block(_) if spot.reach == Reach::Plain => continue,
                        Item::Atomic(id) | Item::Aside(id) | Item::Block(id) => *id,
                        _ => unreachable!("a box in a line is of an item that is one"),
                    };
                    let next = (id, fragment, kids[piece.item as usize]);
                    self.tasks
                        .extend(inner(laid, spot, next, piece.at).map(Task::Box));
                }
                Shows::Away => {}
            }
        }
        self.tasks[start..].reverse();
    }

    /// One of those that are out of the flow. `own`: the items of them that an inline box holds.
    fn held(&mut self, laid: Laid<'_>, spot: Spot, own: Option<Rc<[u32]>>, next: usize) {
        let Some(away) = laid.layouter.get(spot.fragment).away.get(next) else {
            return;
        };
        self.tasks.push(Task::Held(spot, own.clone(), next + 1));
        let first = away.way.steps().next().expect("it is in the box");
        if own.is_none_or(|own| own.binary_search(&first).is_ok()) {
            let shown = laid.boxes.shown_at(spot.shown, &away.way);
            let of = (away.id, away.fragment, Some(shown));
            self.tasks
                .extend(inner(laid, spot, of, away.at).map(Task::Box));
        }
    }
}

/// A box in another, or in its lines.
fn inner(
    laid: Laid<'_>,
    around: Spot,
    (of, fragment, shown): (BoxId, FragmentId, Option<ShownId>),
    by: Point,
) -> Option<Spot> {
    let own = &laid.contents.get(of).style;
    if own.is_marker {
        return None;
    }
    let size = laid.layouter.get(fragment).size;
    let at = around.within.stuck(own, size, moved(around.at, by));
    let shown = shown.expect("a box says what it shows");
    let style = laid.boxes.shown(shown).style.as_deref();
    let map = style.and_then(|style| transform::of(style, size.map(LayoutUnit::pixels)));
    let map = map.map(|map| map.flat().at(at.map(LayoutUnit::pixels)));
    Some(Spot {
        of,
        fragment,
        shown,
        at,
        map: match (around.map, map) {
            (Some(outer), Some(own)) => Some(outer.after(&own)),
            (outer, own) => outer.or(own),
        },
        ..around
    })
}

/// Whether an outline is drawn around what is shown so.
pub(crate) fn is_ringed(laid: Laid<'_>, shown: ShownId) -> bool {
    let style = laid.boxes.shown(shown).style.as_deref();
    style.is_some_and(|style| {
        let is_so = || !is(style.named("outline-style"), "none");
        style.facts.ask(fact::RINGED, is_so)
    })
}

/// HTMLAnchorElement.
fn is_link(laid: Laid<'_>, r: Ref<Node>) -> bool {
    let of = laid.mem.get(r);
    of.is_a(Kind::Element)
        && of.name().space() == Space::Html
        && laid.store.text(of.name().local()).to_string() == "a"
}

/// Behind the end of the inline box that begins at an item.
fn end_of(items: &[Item], first: usize) -> usize {
    let mut depth = 0;
    let ends = |item: &Item| {
        match item {
            Item::Open(..) => depth += 1,
            Item::Close => depth -= 1,
            _ => {}
        }
        depth == 0
    };
    let count = items[first..].iter().position(ends);
    first + 1 + count.expect("what begins ends")
}

/// Which inline boxes Chrome 159 makes a box for, as `shows` and what is directly in them have it: ShouldCreateBoxFragment. The items from
/// this one on.
fn boxed<'a>(items: &[Item], style: impl Fn(usize) -> &'a Style) -> Vec<bool> {
    let mut all = vec![false; items.len()];
    let mut open: Vec<usize> = Vec::new();
    for (at, item) in items.iter().enumerate() {
        match item {
            Item::Open(..) => {
                all[at] = style::shows(style(at));
                if let Some(around) = open.last() {
                    all[*around] |= style::asks_around(style(at), style(*around));
                }
                open.push(at);
            }
            Item::Atomic(_) | Item::Block(_) => {
                if let Some(around) = open.last() {
                    all[*around] = true;
                }
            }
            Item::Close => {
                open.pop();
            }
            _ => {}
        }
    }
    all
}
