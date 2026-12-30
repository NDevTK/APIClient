//! Where the boxes of an element are: cssom-view-1 §6 getClientRects(), found by the way from the root's fragment down to them.
//!
//! Residual. Not covered: an inline box that sticks, which stays in its line. The next diff builds: `Within::stuck` for the parts of it.
//! Absence shows as: a `span` with `position: sticky` that scrolls out of sight.

use crate::flow::{Layouter, Run};
use crate::fragment::{Away, Extent, Fragment, FragmentId, Line, Parts, Piece, Point, Shows};
use crate::justify::widened;
use crate::lines::Units;
use crate::space::{self, Deep, Scene};
use crate::stood::{Known, Passed, Stand, Stood};
use crate::store::{BoxId, Contents};
use crate::style::{self, BOTTOM, BoxStyle, Holds, LEFT, Outer, Position, RIGHT, TOP, TextStyle};
use crate::tree::{self, Boxes, Content, Inline, InnerSize, Item, Natural, Path, Place, letter};
use crate::unit::LayoutUnit;
use renderer_base::hash::Seeded;
use renderer_css::style::Style;
use renderer_css::transform::{self, Flat, Matrix};
use renderer_dom::node::Node;
use renderer_dom::{Kind, Tree, shadow};
use renderer_heap::{Mem, Ref};
use renderer_js::store::Store;
use renderer_js::text;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

/// The corner of a box on the page, and its width and height.
pub type Area = [Point; 2];

/// The same as pixels: left, top, width and height.
pub type Rect = [f64; 4];

/// What says the style that an element would have in one with another style.
pub type StyleIn<'a> = dyn Fn(Ref<Node>, &Arc<Style>) -> Arc<Style> + 'a;

/// What finds the element of an id in the tree of another.
pub type Named<'a> = dyn Fn(Ref<Node>, &str) -> Option<Ref<Node>> + 'a;

/// What says where a `foreignObject` stands in the content box of its drawing, which is so large: `renderer-svg` does. None where nothing of
/// it is there.
pub type Drawn = fn(Laid<'_>, Ref<Node>, Point) -> Option<Flat>;

/// The boxes of a document, laid out.
#[derive(Clone, Copy)]
pub struct Laid<'a> {
    pub store: &'a Store,
    pub mem: &'a Mem,
    pub contents: &'a Contents,
    pub boxes: &'a Boxes,
    pub layouter: &'a Layouter,
    /// The one that laid out these boxes.
    pub run: &'a Run,
    pub style: &'a dyn Fn(Ref<Node>) -> Arc<Style>,
    /// The style that an element would have in one with this style.
    pub style_in: &'a StyleIn<'a>,
    pub drawn: Drawn,
    /// The document of the file that a `use` names, once it is there.
    pub file: &'a dyn Fn(Ref<Node>) -> Option<Ref<Node>>,
    /// The element of an id in the tree of another.
    pub named: &'a Named<'a>,
    /// What an `image` in a drawing shows, once it is there.
    pub natural: &'a dyn Fn(Ref<Node>) -> Option<Natural>,
    /// How far what is in an element's box was scrolled, asked of those that scroll.
    pub scrolled: &'a dyn Fn(Ref<Node>) -> Point,
    /// How much further right and down all of it stands than on the page: the left end of a page that goes to the left is the picture's.
    pub base: Point,
    /// Places are asked for as if nothing were scrolled, but for how far a box that sticks was moved by it.
    pub is_resting: bool,
    /// What the looks before found, of the same `base` and as much at rest.
    pub known: &'a Known,
}

/// An element's own box.
#[derive(Clone, Copy)]
pub struct Own<'a> {
    pub id: BoxId,
    pub area: Area,
    pub style: &'a BoxStyle,
    pub fragment: &'a Fragment,
    /// Its containing block, which percentages are of: its corner from that of the border box around, and its size.
    pub around: Area,
    /// Where it is from the same corner.
    pub by: Point,
    /// Of one that sticks, what its insets are shares of.
    pub port: Point,
    /// How far it was moved to stick.
    pub stuck: Point,
}

/// What moves a box that sticks: css-position-3 §3.4 Scroll Position of Sticky Positioned Boxes. All of it is on the page.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Within {
    /// "Nearest scrollport", without the paddings of what scrolls, as Chrome 159 has it.
    pub port: Area,
    /// The containing block.
    pub block: Area,
}

impl Within {
    /// For the children of a box, which are from an `origin` and scrolled so far.
    pub fn child(self, style: &BoxStyle, own: &Fragment, origin: Point, by: Point) -> Within {
        let ([start, size], scrolls) = (inner(style, own), style.scrolls());
        // css-position-3 §2.1: of a box that scrolls it is all that it scrolls.
        let whole = match scrolls {
            true => {
                let area = own.area(style);
                let [from, to] =
                    [[LEFT, TOP], [RIGHT, BOTTOM]].map(|sides| sides.map(|side| own.padding[side]));
                let first = [0, 1].map(|axis: usize| start[axis].min(area.from[axis] + from[axis]));
                let last = |axis: usize| (start[axis] + size[axis]).max(area.to[axis] - to[axis]);
                [first, [0, 1].map(|axis: usize| last(axis) - first[axis])]
            }
            false => [start, size],
        };
        Within {
            port: if scrolls {
                [moved(moved(origin, by), start), size]
            } else {
                self.port
            },
            block: if style.is_anonymous {
                self.block
            } else {
                [moved(origin, whole[0]), whole[1]]
            },
        }
    }

    /// Where a box is that would be `at` a place.
    pub fn stuck(self, style: &BoxStyle, size: Point, at: Point) -> Point {
        if style.position != Position::Sticky {
            return at;
        }
        let by = self.held(style, size, at);
        [0, 1].map(|axis: usize| at[axis] + by[axis].moved(LayoutUnit::ZERO))
    }

    /// What holds a box, which would be `at` a place, along each axis.
    pub fn held(self, style: &BoxStyle, size: Point, at: Point) -> [Held; 2] {
        let ([port, seen], [block, whole]) = (self.port, self.block);
        let zero = LayoutUnit::ZERO;
        let inset = |side: usize, axis: usize| {
            let inset = style.inset[side].as_ref();
            inset.map(|inset| inset.get(seen[axis]))
        };
        let margin = |side: usize| {
            let margin = style.margin[side].as_ref();
            margin.map_or(zero, |margin| margin.get(whole[0]))
        };
        [(LEFT, RIGHT), (TOP, BOTTOM)].map(|(start, end)| {
            let axis = usize::from(start == TOP);
            let at = at[axis];
            Held {
                end: inset(end, axis).map(|inset| {
                    let over = port[axis] + seen[axis] - inset - size[axis] - at;
                    [over, block[axis] + margin(start) - at]
                }),
                start: inset(start, axis).map(|inset| {
                    let room = block[axis] + whole[axis] - margin(end) - size[axis] - at;
                    [port[axis] + inset - at, room]
                }),
            }
        })
    }
}

/// What holds a box that sticks along one axis: for an inset of its end and of its start how far it would have to be moved to be inside of
/// that, and how far it may be, by its containing block. The first is more by as much as what it sticks to is scrolled.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Held {
    pub end: Option<[LayoutUnit; 2]>,
    pub start: Option<[LayoutUnit; 2]>,
}

impl Held {
    /// How far the box is moved once that is scrolled so much further.
    pub fn moved(self, further: LayoutUnit) -> LayoutUnit {
        let zero = LayoutUnit::ZERO;
        let back = self.end.map_or(zero, |[over, room]| {
            (over + further).min(zero).max(room.min(zero))
        });
        let on = self.start.map_or(zero, |[over, room]| {
            let [over, room] = [over + further - back, room - back];
            over.or_zero().min(room.or_zero())
        });
        back + on
    }

    /// The same said of what is scrolled so much less.
    pub fn before(self, further: LayoutUnit) -> Held {
        let of = |of: Option<[LayoutUnit; 2]>| of.map(|[over, room]| [over - further, room]);
        Held {
            end: of(self.end),
            start: of(self.start),
        }
    }
}

/// cssom-view-1 §3 "scrolling area": how far what is in a box goes at the least and at the most, in whole pixels, by its padding box without
/// its bars. It is less than nothing where the content goes to the left or upwards.
pub fn scrolls_to(area: Extent, start: Point, size: Point) -> [Point; 2] {
    let over = |axis: usize| {
        let whole = area.to[axis] - area.from[axis];
        (whole.round() - size[axis].round()).or_zero()
    };
    let zero = LayoutUnit::ZERO;
    let is_turned = |axis: usize| area.from[axis] < start[axis];
    [
        [0, 1].map(|axis: usize| {
            if is_turned(axis) {
                zero - over(axis)
            } else {
                zero
            }
        }),
        [0, 1].map(|axis: usize| if is_turned(axis) { zero } else { over(axis) }),
    ]
}

/// The content box of a box, from the corner of its border.
pub(crate) fn inner(style: &BoxStyle, own: &Fragment) -> Area {
    let [corner, port] = own.port(style);
    let [start, end] = [[LEFT, TOP], [RIGHT, BOTTOM]].map(|of| of.map(|side| own.padding[side]));
    let size = |axis: usize| (port[axis] - start[axis] - end[axis]).or_zero();
    [moved(corner, start), [size(0), size(1)]]
}

/// The transform of a box on the way from the page to one in it.
#[derive(Clone, Copy)]
pub(crate) struct Stage {
    /// From its own corner to that of the box around.
    map: Flat,
    /// Where the two are without any transform.
    at: Point,
    around: Point,
    /// The same map in space, where that is more: see `order::Transform`.
    deep: Option<Deep>,
}

/// Each stage of one plane, from the innermost on, with those that it stands in the same space as put together to one.
fn planes(stages: &[Stage]) -> impl Iterator<Item = Stage> {
    let mut left = stages.iter().rev().peekable();
    std::iter::from_fn(move || {
        let mut own = *left.next()?;
        while let Some(deep) = own.deep
            && deep.joins
        {
            let outer = left.next().expect("it joins what is there");
            let by = [0, 1].map(|axis: usize| (own.around[axis] - outer.at[axis]).pixels());
            let around = outer.deep.map_or(outer.map.in_space(), |deep| deep.matrix);
            let whole = around.after(&Matrix::shift([by[0], by[1], 0.0]));
            let whole = whole.after(&deep.matrix);
            own = Stage {
                map: whole.flat(),
                at: own.at,
                around: outer.around,
                deep: outer.deep.map(|outer| Deep {
                    matrix: whole,
                    ..outer
                }),
            };
        }
        Some(own)
    })
}

/// The rectangle around what transforms make of one, the innermost last, from a corner on the page. Each makes single floats of it, as in
/// Chrome 159, which a page sees in the last digit.
fn staged([at, size]: Area, stages: &[Stage], corner: Point) -> Rect {
    let float = |from: Point, to: Point| [0, 1].map(|axis: usize| (from[axis] - to[axis]).float());
    let size = size.map(LayoutUnit::float);
    let corners = [[0.0, 0.0], [size[0], 0.0], [0.0, size[1]], size];
    let moved = |p: [f32; 2], by: [f32; 2]| [p[0] + by[0], p[1] + by[1]];
    let mut from = at;
    let mut corners = corners.map(|p| moved(p, [0.0; 2]));
    for stage in planes(stages) {
        let by = float(from, stage.at);
        let map = |p: [f32; 2]| stage.map.point(moved(p, by).map(f64::from));
        corners = corners.map(|p| map(p).map(|side| side as f32));
        from = stage.around;
    }
    let by = float(from, corner);
    let corners = corners.map(|p| moved(p, by));
    let ends = |axis: usize| {
        let sides = corners.iter().map(|p| (p[axis], p[axis]));
        let ends = sides.reduce(|was, new| (was.0.min(new.0), was.1.max(new.1)));
        ends.expect("four corners")
    };
    let ((left, right), (top, bottom)) = (ends(0), ends(1));
    [left, top, right - left, bottom - top].map(f64::from)
}

/// What an element or a text has, with the transforms around it.
enum Found<'a> {
    Box(Own<'a>, Vec<Stage>),
    Inline(Vec<Area>, Vec<Stage>, Texts<'a>),
}

/// What `Laid::finds` is asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asks {
    /// The boxes of a node, or its parts of the lines that it is in.
    Own,
    /// Only these of the items that it has there.
    Items(u32, u32),
    /// The parts of the lines, for one with a box of its own in them too.
    Lines,
}

/// The lines that a node is in, as one column has them.
#[derive(Clone, Copy)]
pub struct Lined<'a> {
    pub inline: &'a Inline,
    pub lines: &'a [Line],
    /// From where on the page the lines are, and the box that has them with how wide it is.
    pub origin: Point,
    pub within: (BoxId, LayoutUnit),
}

/// What is in an inline box: a child, or items of what it generates itself, where only the first counts if that has a box.
enum Inside {
    Node(Ref<Node>),
    Own(Ref<Node>, (u32, u32)),
}

/// The text that a node in lines is of, its items there without a first letter that floats, and the pieces whose areas were found.
struct Texts<'a> {
    of: &'a Inline,
    items: (u32, u32),
    pieces: Vec<&'a Piece>,
    lines: &'a [Line],
    within: (BoxId, LayoutUnit),
}

/// A text with its areas and what moves them, and its `text_places`.
type Placed<'a> = (Vec<Area>, Vec<Stage>, Texts<'a>, Vec<u32>);

/// How many units stand in the lines before each unit of a node's text, and behind its last, by its items there. None where it has none.
pub fn text_places(
    laid: Laid<'_>,
    r: Ref<Node>,
    inline: &Inline,
    items: Range<u32>,
) -> Option<Vec<u32>> {
    let start = items.start as usize;
    let items = &inline.items[start..items.end as usize];
    let units = text::units(laid.store, laid.mem, laid.mem.get(r).data());
    let is_text = |item: &&Item| matches!(item, Item::Text(..));
    let Some(Item::Text(.., style)) = items.iter().find(is_text) else {
        return feeds(&inline.items[..start], items, &units);
    };
    let count = letter::count(items, &units, style);
    let (letter, rest) = match count {
        0 => (&[][..], items),
        _ => {
            let end = items
                .iter()
                .position(|of| matches!(of, Item::Close | Item::Aside(_)));
            items.split_at(end.expect("a first letter is in a box") + 1)
        }
    };
    let (own, behind) = (
        places(letter, &units[..count]),
        places(rest, &units[count..]),
    );
    let mut own = own.unwrap_or_else(|| vec![behind.as_ref().map_or(0, |all| all[0]); count + 1]);
    match behind {
        Some(behind) => {
            own.truncate(count);
            own.extend(behind);
        }
        None => own.extend(vec![own[count]; units.len() - count]),
    }
    Some(own)
}

/// The same of a text that has nothing but line feeds, by the items before its own.
fn feeds(before: &[Item], items: &[Item], units: &[u16]) -> Option<Vec<u32>> {
    const LINE_FEED: u16 = 0x0A;
    let is_break = |item: &&Item| matches!(item, Item::Break(_));
    let mut left = items.iter().filter(is_break).count() as u32;
    if left == 0 {
        return None;
    }
    let mut at = 0;
    for item in before.iter().rev() {
        match item {
            Item::Text(_, end, _) => {
                at += end;
                break;
            }
            Item::Open(..) | Item::Close | Item::Aside(_) => {}
            Item::Atomic(_) | Item::Block(_) | Item::Break(_) | Item::Mark(..) => at += 1,
        }
    }
    let mut places = vec![at];
    for unit in units {
        if *unit == LINE_FEED && left > 0 {
            (at, left) = (at + 1, left - 1);
        }
        places.push(at);
    }
    Some(places)
}

/// The same of a part of the text whose items are these.
fn places(items: &[Item], units: &[u16]) -> Option<Vec<u32>> {
    let texts = items.iter().filter_map(|item| match item {
        Item::Text(start, end, style) => Some((*start, *end, style)),
        _ => None,
    });
    let (first, _, style) = texts.clone().next()?;
    let is_break = |item: &&Item| matches!(item, Item::Break(_));
    let breaks = items.iter().filter(is_break).count() as u32;
    let count = texts.map(|(start, end, _)| end - start).sum::<u32>() + breaks;
    // Those before its first text are breaks.
    let begins = first - items.iter().take_while(is_break).count() as u32;
    let places = tree::places(units, style, count).into_iter();
    Some(places.map(|at| begins + at).collect())
}

/// How wide the units of a text are, each character's width with its first.
pub type Advances<'a> = &'a mut dyn FnMut(&TextStyle, &[u16], Units) -> Vec<f32>;

impl<'a> Laid<'a> {
    /// The one whose boxes these are.
    pub fn document(self) -> Ref<Node> {
        let first = self.boxes.shown(self.boxes.first_shown).of;
        self.mem.get(first).owner()
    }

    /// What is in a box that has this fragment.
    pub fn content(self, id: BoxId, fragment: &Fragment) -> &'a Content {
        let grown = fragment.grown.map_or(id, |grown| grown.id);
        &self.contents.get(grown).content
    }

    /// The border boxes of an element, one for each line that its inline box goes through, and none where it has no box: the rectangles
    /// around what the transforms make of them, from a corner on the page. At rest there are no transforms.
    pub fn rects(self, element: Ref<Node>, corner: Point) -> Vec<Rect> {
        let mut all = Vec::new();
        let rect = |area: Area, stages: &[Stage]| match stages.is_empty() || self.is_resting {
            true => {
                let [at, size] = area;
                let side = |axis: usize| (at[axis] - corner[axis]).pixels();
                [side(0), side(1), size[0].pixels(), size[1].pixels()]
            }
            false => staged(area, stages, corner),
        };
        let mut lines = None;
        // Those that are next, the first one last.
        let mut open = vec![Inside::Node(element)];
        while let Some(next) = open.pop() {
            let r = match next {
                Inside::Node(r) => r,
                Inside::Own(r, items) => {
                    for found in self.finds(r, Asks::Items(items.0, items.1)) {
                        let Found::Inline(own, stages, texts) = found else {
                            continue;
                        };
                        let is_text = |piece: &Piece| match piece.shows {
                            Shows::Text(from, to) => from < to,
                            shows => matches!(shows, Shows::Hyphen(_)),
                        };
                        let has_text = texts.pieces.iter().any(|piece| is_text(piece));
                        let own = own.into_iter().zip(texts.pieces);
                        let own = own.filter(|(_, piece)| is_text(piece) == has_text);
                        all.extend(own.map(|(area, _)| rect(area, &stages)));
                    }
                    continue;
                }
            };
            let begins = |texts: &Texts<'_>| {
                matches!(texts.of.items[texts.items.0 as usize], Item::Open(..))
            };
            let mut finds = self.finds(r, Asks::Own);
            let found = finds.next();
            match found {
                Some(Found::Inline(_, _, texts)) if begins(&texts) && !self.has_box(r) => {
                    let start = open.len();
                    open.extend(self.in_lines(r, &texts));
                    open[start..].reverse();
                }
                Some(found @ Found::Inline(..)) => {
                    for found in [found].into_iter().chain(finds) {
                        if let Found::Inline(own, stages, _) = found {
                            all.extend(own.into_iter().map(|area| rect(area, &stages)));
                        }
                    }
                }
                // What is out of the lines is no part of an inline box around it.
                Some(Found::Box(Own { style, .. }, _))
                    if r != element && (style.is_floating() || style.is_out_of_flow()) => {}
                // A block in an inline box is in a line of its own, which the box goes through from side to side.
                Some(Found::Box(own, stages))
                    if r != element && own.style.outer != Outer::Inline =>
                {
                    // Both go from the first to the last.
                    let lines = lines.get_or_insert_with(|| {
                        let lines = self
                            .finds(element, Asks::Own)
                            .flat_map(|found| match found {
                                Found::Inline(lines, ..) => lines,
                                Found::Box(..) => Vec::new(),
                            });
                        lines.collect::<Vec<Area>>().into_iter()
                    });
                    let end = |[at, size]: Area| at[1] + size[1];
                    let line = lines
                        .find(|line| end(*line) == end(own.area) && line[0][1] <= own.area[0][1]);
                    all.push(rect(line.unwrap_or(own.area), &stages));
                }
                Some(found @ Found::Box(..)) => {
                    for found in [found].into_iter().chain(finds) {
                        if let Found::Box(own, mut stages) = found {
                            let stage = self.stage(&own, r, stages.last());
                            stages.extend(stage);
                            all.push(rect(own.area, &stages));
                        }
                    }
                }
                None => {}
            }
        }
        // One without anything in it has a place all the same.
        if all.is_empty()
            && let Some(Found::Inline(own, stages, _)) = self.find(element)
        {
            return own.into_iter().map(|area| rect(area, &stages)).collect();
        }
        all
    }

    /// The map from the corner of an element's border box to a corner on the page, with all transforms: that of the first of its boxes, none
    /// where it has none.
    pub fn map(self, element: Ref<Node>, corner: Point) -> Option<Flat> {
        let Found::Box(own, mut stages) = self.find(element)? else {
            return None;
        };
        let own_stage = self.stage(&own, element, stages.last());
        stages.extend(own_stage);
        let far = |from: Point, to: Point| {
            Flat::shift([0, 1].map(|axis: usize| (from[axis] - to[axis]).pixels()))
        };
        let (mut map, mut from) = (Flat::IDENTITY, own.area[0]);
        for stage in planes(&stages) {
            map = stage.map.after(&far(from, stage.at)).after(&map);
            from = stage.around;
        }
        Some(far(from, corner).after(&map))
    }

    /// The lines that a node is in, of each column, or none for one that is in no lines.
    pub fn lined(self, r: Ref<Node>) -> Vec<Lined<'a>> {
        let finds = self.finds(r, Asks::Lines).filter_map(|found| {
            let Found::Inline(areas, _, texts) = found else {
                return None;
            };
            let (corner, piece) = (areas[0][0], texts.pieces[0]);
            Some(Lined {
                inline: texts.of,
                lines: texts.lines,
                origin: [0, 1].map(|axis: usize| corner[axis] - piece.at[axis]),
                within: texts.within,
            })
        });
        finds.collect()
    }

    /// From where to where on the page the line goes that the box of an element stands in, or none for one that is in no line.
    pub fn line_of(self, r: Ref<Node>) -> Option<[LayoutUnit; 2]> {
        let found = self.finds(r, Asks::Lines).next()?;
        let Found::Inline(areas, _, texts) = found else {
            return None;
        };
        let (corner, piece) = (areas[0][0], texts.pieces[0]);
        let has = |line: &&Line| line.pieces.iter().any(|of| std::ptr::eq(of, piece));
        let line = texts.lines.iter().find(has)?;
        let top = corner[1] - piece.at[1] + line.top;
        Some([top, top + line.height])
    }

    /// The lines of the text that a field shows, or none for an element that is no field.
    pub fn field_lines(self, field: Ref<Node>) -> Option<Lined<'a>> {
        let own = self.own(field)?;
        self.contents.get(own.id).field.as_ref()?;
        let (mut id, mut fragment, mut at) = (own.id, own.fragment, own.area[0]);
        loop {
            let style = &self.contents.get(id).style;
            if style.scrolls() {
                let by = self.gone(field, style, fragment);
                at = [0, 1].map(|axis: usize| at[axis] - by[axis]);
            }
            let content = self.content(id, fragment);
            if let (Content::Lines(inline), Parts::Lines(lines)) = (content, &fragment.parts) {
                return Some(Lined {
                    inline,
                    lines,
                    origin: at,
                    within: (id, fragment.size[0]),
                });
            }
            let mut kids = fragment.numbered();
            let (kid, by, into) = kids.find_map(|(kid, by, into)| Some((kid, by, into?)))?;
            (id, at) = (content.kids()?[kid as usize], moved(at, by));
            fragment = self.layouter.get(into);
        }
    }

    /// What the lines have that a text is in.
    pub fn lines_of(self, r: Ref<Node>) -> Option<&'a Inline> {
        match self.find(r)? {
            Found::Inline(.., texts) => Some(texts.of),
            Found::Box(..) => None,
        }
    }

    /// Which units of its lines these are of a text or of a field's, or none where they stand in no lines any more.
    pub fn units_of(self, r: Ref<Node>, part: [u32; 2]) -> Option<(&'a Inline, [u32; 2])> {
        if self.mem.get(r).is_a(Kind::Element) {
            let inline = self.field_lines(r)?.inline;
            let most = inline.units.len() as u32;
            return Some((inline, part.map(|at| at.min(most))));
        }
        let inline = self.lines_of(r)?;
        let places = text_places(self, r, inline, self.boxes.items(r)?)?;
        let last = places.len().checked_sub(1)?;
        Some((inline, part.map(|at| places[(at as usize).min(last)])))
    }

    /// cssom-view-1 §8 of a Range: the rectangles of a text's units from the one to before the other, one for each line that they go through,
    /// from a corner on the page. As Chrome 159 has it, pieces that the units only touch count where they are in none, and a part of a
    /// piece goes from the 64th of a pixel before its first unit.
    pub fn text_rects(
        self,
        r: Ref<Node>,
        [from, to]: [u32; 2],
        corner: Point,
        advances: Advances<'_>,
    ) -> Vec<Rect> {
        let (mut full, mut touched) = (Vec::new(), Vec::new());
        let is_whole = [from, to] == [0, u32::MAX];
        let finds = self.finds(r, Asks::Own).map_while(|found| {
            let Found::Inline(areas, stages, texts) = found else {
                return None;
            };
            let items = self.boxes.items(r)?;
            let places = || text_places(self, r, texts.of, items.clone());
            // Every piece of it is in all of it.
            if is_whole {
                let all = &texts.of.items[items.start as usize..items.end as usize];
                let is_own = |item: &Item| matches!(item, Item::Text(..) | Item::Break(_));
                let is_there = all.iter().any(is_own);
                debug_assert_eq!(
                    is_there,
                    places().is_some(),
                    "a text has places by its items"
                );
                return is_there.then(|| (areas, stages, texts, vec![0, u32::MAX]));
            }
            let places = places()?;
            Some((areas, stages, texts, places))
        });
        let finds: Vec<Placed<'a>> = finds.collect();
        // Its item stands where the text begins. A text that has no other is in no line.
        let first = self.boxes.items(r).map_or(0, |items| items.start as usize);
        let is_aside = |of: &Placed<'a>| matches!(of.2.of.items.get(first), Some(Item::Aside(_)));
        let may_float = finds.first().is_none_or(is_aside);
        // Behind the letter a range does not touch it.
        let own = (may_float && from < to).then(|| self.floating_letter(r));
        let own = own.flatten();
        let own = own.filter(|(.., places)| (from as usize) + 1 < places.len());
        for (areas, stages, texts, places) in own.into_iter().chain(finds) {
            let place = |at: u32| places[(at as usize).min(places.len() - 1)];
            let (from, to) = (place(from), place(to));
            let rect = |area: Area| match stages.is_empty() || self.is_resting {
                true => {
                    let side = |axis: usize| (area[0][axis] - corner[axis]).pixels();
                    [side(0), side(1), area[1][0].pixels(), area[1][1].pixels()]
                }
                false => staged(area, &stages, corner),
            };
            for (piece, [at, size]) in texts.pieces.iter().zip(areas) {
                let (start, end, style) = match (piece.shows, &texts.of.items[piece.item as usize])
                {
                    (Shows::Text(start, end), Item::Text(.., style)) => (start, end, style),
                    (Shows::Hyphen(behind), _) => {
                        if (from..=to).contains(&behind) {
                            full.push(rect([at, size]));
                        }
                        continue;
                    }
                    (Shows::Text(own, _), Item::Break(_)) => {
                        if (from..to).contains(&own) {
                            full.push(rect([at, size]));
                        }
                        continue;
                    }
                    _ => continue,
                };
                // A space that the end of a line took has no place.
                if from > end || to < start || start == end {
                    continue;
                }
                // All of it is where the line has it, however wide its letters are.
                if from <= start && to >= end && from < to {
                    full.push(rect([at, size]));
                    continue;
                }
                let (from, to) = (from.max(start), to.min(end));
                let widths = advances(style, &texts.of.units, piece.units());
                let widths = widened(texts.lines, start, widths);
                let (before, behind) = (&widths[..(from - start) as usize], (to - start) as usize);
                let sum = |widths: &[f32]| widths.iter().sum::<f32>();
                let (first, last, is_all) = match piece.is_rtl() {
                    true => (
                        &widths[behind..],
                        sum(&widths[before.len()..]),
                        from == start,
                    ),
                    false => (before, sum(&widths[..behind]), to == end),
                };
                let left = LayoutUnit::floor_of(sum(first));
                let right = if last == sum(first) {
                    left
                } else if is_all {
                    size[0]
                } else {
                    LayoutUnit::ceil_of(last)
                };
                let area = |right: LayoutUnit| [[at[0] + left, at[1]], [right - left, size[1]]];
                match from < to {
                    true => full.push(rect(area(right))),
                    false => touched.push(rect(area(left))),
                }
            }
        }
        match full.is_empty() {
            true => touched,
            false => full,
        }
    }

    /// From where to where across the page each unit of a text goes, as `Rect` has it, and whether that is from the right. A letter's whole width
    /// is with the first of its units, and nothing with one that the lines leave out.
    pub fn letters(self, r: Ref<Node>, advances: Advances<'_>) -> Vec<([f64; 2], bool)> {
        let mut all = Vec::new();
        for found in self.finds(r, Asks::Own) {
            let Found::Inline(areas, _, texts) = found else {
                continue;
            };
            let items = self.boxes.items(r);
            let Some(places) = items.and_then(|items| text_places(self, r, texts.of, items)) else {
                continue;
            };
            let (first, last) = (places[0], places[places.len() - 1]);
            // By the units of the lines, of which several of the text may be one.
            let mut there = vec![([0.0; 2], false); (last - first) as usize];
            for (piece, [at, _]) in texts.pieces.iter().zip(areas) {
                let item = &texts.of.items[piece.item as usize];
                let (Shows::Text(start, _), Item::Text(.., style)) = (piece.shows, item) else {
                    continue;
                };
                let widths = advances(style, &texts.of.units, piece.units());
                let widths = widened(texts.lines, start, widths);
                let is_rtl = piece.is_rtl();
                let whole: f32 = widths.iter().sum();
                let mut pen = 0.0;
                for (width, unit) in widths.iter().zip(start - first..) {
                    let ends = [pen, pen + width];
                    let [left, right] = match is_rtl {
                        true => [whole - ends[1], whole - ends[0]],
                        false => ends,
                    };
                    pen += width;
                    if let Some(own) = there.get_mut(unit as usize) {
                        let on_page = |side: f32| at[0].pixels() + f64::from(side);
                        *own = ([on_page(left), on_page(right)], is_rtl);
                    }
                }
            }
            all.extend(places.windows(2).map(|ends| match ends[0] < ends[1] {
                true => there[(ends[0] - first) as usize],
                false => Default::default(),
            }));
        }
        all
    }

    /// The first letter of a text where that floats, as `Found::Inline` and `text_places` have what is in the lines.
    fn floating_letter(self, r: Ref<Node>) -> Option<Placed<'a>> {
        let first = self.boxes.items(r).map(|items| items.start);
        let asks = first.map_or(Asks::Own, |at| Asks::Items(at, at + 1));
        let found = self.finds(r, asks).next()?;
        let Found::Box(own, stages) = found else {
            return None;
        };
        let units = text::units(self.store, self.mem, self.mem.get(r).data());
        // Of a text of punctuation alone it is all.
        let count = match letter::begins(&units, false) {
            letter::Begins::Letter(count) => count,
            _ => units.len(),
        };
        let content = self.content(own.id, own.fragment);
        let (Parts::Lines(lines), Content::Lines(of)) = (&own.fragment.parts, content) else {
            unreachable!("the box of a letter has lines");
        };
        let pieces: Vec<&Piece> = lines.iter().flat_map(|line| &line.pieces).collect();
        let areas = pieces.iter();
        let areas = areas.map(|piece| [moved(own.area[0], piece.at), piece.size]);
        let texts = Texts {
            of,
            items: (0, of.items.len() as u32),
            pieces: pieces.clone(),
            lines,
            within: (own.id, own.fragment.size[0]),
        };
        Some((
            areas.collect(),
            stages,
            texts,
            places(&of.items, &units[..count])?,
        ))
    }

    /// What an inline box has in its lines, in their order.
    fn in_lines(self, r: Ref<Node>, texts: &Texts<'_>) -> Vec<Inside> {
        let children = |r: Ref<Node>| shadow::flat_children(self.store, self.mem, r);
        let mut kids: HashMap<u32, Ref<Node>, Seeded> = HashMap::default();
        let mut open: Vec<Ref<Node>> = children(r).collect();
        while let Some(kid) = open.pop() {
            if let Some(items) = self.boxes.items(kid) {
                kids.insert(items.start, kid);
            } else if self.mem.get(kid).is_a(Kind::Element)
                && BoxStyle::of(&(self.style)(kid)).outer == Outer::Contents
            {
                // What is in it stands in the lines all the same.
                open.extend(children(kid));
            }
        }
        let shown = self.boxes.shown_in_lines(r);
        let items = &texts.of.items;
        // Behind the end of the inline box that begins at an item.
        let end = |at: u32| {
            let mut depth = 0;
            let ends = |item: &Item| {
                match item {
                    Item::Open(..) => depth += 1,
                    Item::Close => depth -= 1,
                    _ => {}
                }
                depth == 0
            };
            let count = items[at as usize..].iter().position(ends);
            at + 1 + count.expect("what begins ends") as u32
        };
        let mut all = Vec::new();
        let mut at = texts.items.0 + 1;
        loop {
            let kid = kids.get(&at);
            all.extend(kid.map(|kid| Inside::Node(*kid)));
            let next = match &items[at as usize] {
                Item::Close => return all,
                Item::Open(..) => end(at),
                _ => kid.map_or(at + 1, |kid| {
                    self.boxes.items(*kid).expect("it has some").end
                }),
            };
            if kid.is_none() && next > at + 1 {
                let shown = shown[at as usize].expect("an inline box shows something");
                let style = self.boxes.shown(shown).style.as_deref();
                let has_box = style::shows(style.expect("it has a style of its own"));
                let last = if has_box { at + 1 } else { next };
                all.push(Inside::Own(r, (at, last)));
            }
            at = next;
        }
    }

    /// Whether Chrome 159 makes a box for an inline element. One without is where what is in it is.
    fn has_box(self, r: Ref<Node>) -> bool {
        let style = (self.style)(r);
        let children = shadow::flat_children(self.store, self.mem, r);
        let mut children = children.filter(|r| self.mem.get(*r).is_a(Kind::Element));
        style::shows(&style)
            || children.any(|child| {
                let own = (self.style)(child);
                match self.find(child) {
                    Some(Found::Inline(..)) => style::asks_around(&own, &style),
                    Some(Found::Box(..)) => {
                        let own = BoxStyle::of(&own);
                        !own.is_floating() && !own.is_out_of_flow()
                    }
                    None => false,
                }
            })
    }

    /// An element's box, unless it has none or lies in lines as the text around it does.
    pub fn own(self, element: Ref<Node>) -> Option<Own<'a>> {
        match self.find(element)? {
            Found::Box(own, _) => Some(own),
            Found::Inline(..) => None,
        }
    }

    /// The style of the box of `inside_of`, where that is known without a look for its place, which takes as long as the element is deep.
    pub fn style_inside(self, element: Ref<Node>) -> Option<&'a BoxStyle> {
        let own = self.contents.get(self.boxes.own(element)?);
        (!matches!(own.content, Content::Fieldset(_))).then_some(&own.style)
    }

    /// The box that scrolls or cuts off what is in an element, if one does, and its corner from that of the element's own, which it is but
    /// for a fieldset: see `Content::Fieldset`.
    pub fn inside_of(self, element: Ref<Node>) -> Option<(Own<'a>, Point)> {
        let own = self.own(element)?;
        let Content::Fieldset(kids) = self.content(own.id, own.fragment) else {
            return Some((own, Point::default()));
        };
        let last = kids.len() - 1;
        let (by, into) = own.fragment.kid_of(last as u32)?;
        let fragment = self.layouter.get(into?);
        let content = Own {
            id: kids[last],
            area: [moved(own.area[0], by), fragment.size],
            style: &self.contents.get(kids[last]).style,
            fragment,
            around: inner(own.style, own.fragment),
            by,
            port: own.port,
            stuck: Point::default(),
        };
        Some((content, by))
    }

    /// The box of the `::backdrop` of an element of the top layer.
    pub fn backdrop(self, element: Ref<Node>) -> Option<Own<'a>> {
        let root = self
            .boxes
            .root
            .is_some()
            .then_some(self.boxes.first_shown)?;
        let away = self.run.away.iter().find(|away| {
            let shown = away.is_top.then(|| self.boxes.shown_at(root, &away.way));
            shown.is_some_and(|shown| shown.of == element && shown.part > 0)
        })?;
        let document = self.mem.get(element).owner();
        let corner = self.window(away, document);
        let fragment = self.layouter.get(away.fragment);
        Some(Own {
            id: away.id,
            area: [moved(corner, away.at), fragment.size],
            style: &self.contents.get(away.id).style,
            fragment,
            around: away.around,
            by: away.at,
            port: self.run.room(),
            stuck: Point::default(),
        })
    }

    /// Whether the element has a box, be it one in lines.
    pub fn is_shown(self, element: Ref<Node>) -> bool {
        let last = self.boxes.way(element).last();
        last.is_some_and(|place| place.of.is_none())
    }

    /// What the first column has of an element or a text that has any.
    fn find(self, r: Ref<Node>) -> Option<Found<'a>> {
        self.finds(r, Asks::Own).next()
    }

    /// What each column has of it, or all in one where no columns are around it.
    fn finds(self, r: Ref<Node>, asks: Asks) -> impl Iterator<Item = Found<'a>> {
        // The column that is next in each of the containers around, the innermost last, none where all were seen.
        let mut next = Some(Vec::new());
        std::iter::from_fn(move || {
            loop {
                let mut seen = Vec::new();
                let found = self.find_in((r, asks), &next.take()?, &mut seen);
                while let Some((column, count)) = seen.pop() {
                    if column + 1 < count {
                        let mut columns: Vec<usize> =
                            seen.iter().map(|(column, _)| *column).collect();
                        columns.push(column + 1);
                        next = Some(columns);
                        break;
                    }
                }
                match found {
                    Some(found) => return Some(found),
                    None if next.is_none() => return None,
                    None => {}
                }
            }
        })
    }

    /// The part of a box that one of its columns has, if it is a strip. `columns`: which ones, and the first of any further. `seen`: notes
    /// them, and how many there are.
    fn column(
        self,
        mut stand: Stand,
        of: Ref<Node>,
        columns: &[usize],
        seen: &mut Vec<(usize, usize)>,
    ) -> Stand {
        while let Parts::Columns(all) = &self.layouter.get(stand.fragment).parts {
            let column = columns.get(seen.len()).copied().unwrap_or(0);
            seen.push((column, all.len()));
            let (by, id) = all[column];
            stand = self.go(stand, of, (stand.id, id), by, stand.stages);
        }
        stand
    }

    /// The root's box, which no other has.
    fn first(self, document: Ref<Node>) -> Option<Stood> {
        let fragment = self.run.fragment();
        let root = self.layouter.get(fragment);
        let corner = moved(self.base, self.run.corner(self.contents, root));
        let stand = Stand {
            id: self.boxes.root?,
            fragment,
            at: corner,
            around: self.run.port(),
            by: corner,
            stuck: Point::default(),
            within: self.outside(document),
            stages: None,
        };
        Some(Stood { stand, path: None })
    }

    fn find_in(
        self,
        (r, asks): (Ref<Node>, Asks),
        columns: &[usize],
        seen: &mut Vec<(usize, usize)>,
    ) -> Option<Found<'a>> {
        self.known.is_of(self.base, self.is_resting);
        // From its own out to the first in one whose box is known, or in the root's.
        let mut way: Vec<(Ref<Node>, &Place)> = Vec::new();
        let mut next = r;
        let from = loop {
            let is_whole = next != r || asks == Asks::Own;
            if is_whole && let Some(known) = self.known.stood(next) {
                break known;
            }
            let place = self.boxes.place_of(next)?;
            if place.of.is_none() {
                break self.first(self.mem.get(r).owner())?;
            }
            way.push((next, place));
            next = place.of;
        };
        let Stood {
            mut stand,
            mut path,
        } = from;
        for (left, (own, place)) in way.iter().enumerate().rev() {
            for kid in place.at.iter().flat_map(Path::steps).copied() {
                stand = self.column(stand, place.of, columns, seen);
                stand = self.child(stand, (place.of, kid), &mut path)?;
            }
            if let Some((first, last)) = place.items {
                let fragment = self.layouter.get(stand.fragment);
                let (Parts::Lines(lines), Content::Lines(inline)) =
                    (&fragment.parts, self.content(stand.id, fragment))
                else {
                    unreachable!("an item is of lines");
                };
                // A text is where its lines are, and not where its first letter floats.
                let has_letter = matches!(inline.items[first as usize], Item::Aside(_));
                let is_text = left == 0 && self.mem.get(r).is_a(Kind::Text);
                let first = first + u32::from(has_letter && is_text);
                let (first, last) = match asks {
                    Asks::Items(first, last) if left == 0 => (first, last),
                    _ => (first, last),
                };
                let is_asked = left == 0 && asks == Asks::Lines;
                let pieces = lines.iter().flat_map(|line| &line.pieces);
                let mut pieces = pieces
                    .filter(|piece| (first..last).contains(&piece.item))
                    .peekable();
                let piece = pieces.peek()?;
                if is_asked
                    || matches!(
                        piece.shows,
                        Shows::Text(..) | Shows::Hyphen(_) | Shows::Inline(_)
                    )
                {
                    assert_eq!(
                        left, 0,
                        "what is in an inline box is of the box around its lines"
                    );
                    let stages = self.known.stages(self.enter(&stand, place.of));
                    let (origin, _) = self.inside(&stand, place.of);
                    let pieces: Vec<&Piece> = pieces.collect();
                    let areas = pieces.iter();
                    let areas = areas.map(|piece| [moved(origin, piece.at), piece.size]);
                    let texts = Texts {
                        of: inline,
                        items: (first, last),
                        pieces: pieces.clone(),
                        lines,
                        within: (stand.id, fragment.size[0]),
                    };
                    return Some(Found::Inline(areas.collect(), stages, texts));
                }
                let (Item::Atomic(kid) | Item::Aside(kid) | Item::Block(kid)) =
                    &inline.items[first as usize]
                else {
                    unreachable!("only a box is shown as one");
                };
                let inner = self.passes(stand, (place.of, first), &mut path);
                stand = match piece.shows {
                    Shows::Box(into) => self.go(stand, place.of, (*kid, into), piece.at, inner),
                    _ => self.away(path)?,
                };
                for kid in place.inner.iter().flat_map(Path::steps).copied() {
                    stand = self.column(stand, place.of, columns, seen);
                    stand = self.child(stand, (place.of, kid), &mut path)?;
                }
            }
            if seen.is_empty() && (left > 0 || asks == Asks::Own) {
                self.known.stands(*own, Stood { stand, path });
            }
        }
        let stages = self.known.stages(stand.stages);
        Some(Found::Box(self.own_of(&stand), stages))
    }

    fn own_of(self, stand: &Stand) -> Own<'a> {
        let fragment = self.layouter.get(stand.fragment);
        Own {
            id: stand.id,
            area: [stand.at, fragment.size],
            style: &self.contents.get(stand.id).style,
            fragment,
            around: stand.around,
            by: stand.by,
            port: stand.within.port[1],
            stuck: stand.stuck,
        }
    }

    /// How far what is in a box that scrolls is moved: no further than there is anything, whatever a script or a person left it at.
    pub fn gone(self, of: Ref<Node>, style: &BoxStyle, fragment: &Fragment) -> Point {
        let at = (self.scrolled)(of);
        let ([_, size], area) = (fragment.port(style), fragment.area(style));
        let [first, last] = scrolls_to(area, fragment.port(style)[0], size);
        [0, 1].map(|axis: usize| at[axis].max(first[axis]).min(last[axis]))
    }

    /// From where one that the window holds stands on the page: css-position-3 §2.1, what is fixed goes with the window.
    pub fn window(self, away: &Away, document: Ref<Node>) -> Point {
        match away.is_fixed && !self.is_resting {
            true => self.window_at(document),
            false => self.base,
        }
    }

    /// The box at the end of a path, which is out of the flow: the nearest one on it that holds it has it. None where that has it
    /// in another column.
    fn away(self, path: Option<u32>) -> Option<Stand> {
        // What leads to it from the box that is asked, the last step first.
        let mut steps = Vec::new();
        let is_at = |away: &&Away, steps: &[u32]| away.way.steps().eq(steps.iter().rev().copied());
        let mut next = path;
        let mut outermost = None;
        let held = loop {
            let Some(at) = next else {
                break None;
            };
            let passed = self.known.passed(at);
            steps.push(passed.kid);
            let all = &self.layouter.get(passed.stand.fragment).away;
            if let Some(away) = all.iter().find(|away| is_at(away, &steps)) {
                let inside = self.inside(&passed.stand, passed.of);
                break Some((away, inside, passed.inner));
            }
            (next, outermost) = (passed.before, Some(passed.of));
        };
        let in_window = || {
            let away = self.run.away.iter().find(|away| is_at(away, &steps))?;
            let document = self.mem.get(outermost?).owner();
            let origin = self.window(away, document);
            Some((away, (origin, self.outside(document)), None))
        };
        let (away, (origin, within), stages) = held.or_else(in_window)?;
        Some(Stand {
            id: away.id,
            fragment: away.fragment,
            at: moved(origin, away.at),
            around: away.around,
            by: away.at,
            stuck: Point::default(),
            within,
            stages,
        })
    }

    /// Where the window's corner is.
    fn window_at(self, document: Ref<Node>) -> Point {
        moved(self.base, (self.scrolled)(document))
    }

    /// For a box that is in no other.
    pub fn outside(self, document: Ref<Node>) -> Within {
        let [start, room] = self.run.port();
        let window = [moved(self.window_at(document), start), room];
        Within {
            port: window,
            block: window,
        }
    }

    /// What the styles of an element turn its box by, from its corner. An anonymous one has none, and one in a drawing has another.
    pub fn turned(self, of: Ref<Node>, style: &BoxStyle, fragment: &Fragment) -> Option<Flat> {
        Some(self.matrix(of, style, fragment)?.flat())
    }

    fn matrix(self, of: Ref<Node>, style: &BoxStyle, fragment: &Fragment) -> Option<Matrix> {
        if style.is_anonymous || style.is_drawn || style.holds != Holds::All {
            return None;
        }
        transform::of(&(self.style)(of), fragment.size.map(LayoutUnit::pixels))
    }

    /// The transform of an element's own box, which stands `by` so far from what is around it, in those of which `last` is the innermost. An
    /// anonymous one has none.
    fn stage(self, own: &Own<'_>, of: Ref<Node>, last: Option<&Stage>) -> Option<Stage> {
        let Own {
            style, fragment, ..
        } = own;
        if self.is_resting {
            return None;
        }
        let is_drawn = style.is_drawn && !style.is_anonymous && style.holds == Holds::All;
        let (map, deep) = match is_drawn {
            true => ((self.drawn)(self, of, own.around[1])?, None),
            false => {
                let shares = self.scene(own, of).is_some_and(|scene| scene.shares);
                let matrix = self.matrix(of, style, fragment);
                let matrix = matrix.or(shares.then_some(Matrix::IDENTITY))?;
                let around = last.and_then(|last| last.deep?.of);
                let joins = around.is_some_and(|around| space::joins(self, (of, false), around));
                let deep = Deep {
                    matrix,
                    joins,
                    shares,
                    is_one_sided: false,
                    of: shares.then_some(of),
                };
                (matrix.flat(), (joins || shares).then_some(deep))
            }
        };
        let (at, by) = (own.area[0], own.by.map(LayoutUnit::pixels));
        let from = Matrix::shift([by[0], by[1], 0.0]);
        Some(Stage {
            map: Flat::shift(by).after(&map),
            at,
            around: [0, 1].map(|axis: usize| at[axis] - LayoutUnit::of(by[axis] as f32)),
            deep: deep.map(|deep| Deep {
                matrix: from.after(&deep.matrix),
                ..deep
            }),
        })
    }

    /// Goes from a box on the way to that of the element `of` to the child of this number, or to none where another column has
    /// that.
    fn child(
        self,
        stand: Stand,
        (of, kid): (Ref<Node>, u32),
        path: &mut Option<u32>,
    ) -> Option<Stand> {
        let fragment = self.layouter.get(stand.fragment);
        let ids = self.content(stand.id, fragment).kids();
        let ids = ids.expect("a child is among blocks");
        let (by, into) = fragment.kid_of(kid)?;
        let inner = self.passes(stand, (of, kid), path);
        let Some(into) = into else {
            return self.away(*path);
        };
        let drawn = fragment.drawn.as_ref();
        let area = drawn.map(|drawn| drawn.areas[kid as usize]);
        let own = self.go(stand, of, (ids[kid as usize], into), by, inner);
        Some(Stand {
            around: area.unwrap_or(own.around),
            ..own
        })
    }

    /// The transforms around what is in a box of the element.
    fn enter(self, stand: &Stand, of: Ref<Node>) -> Option<u32> {
        let own = self.own_of(stand);
        let mut stages = stand.stages;
        let last = stages.map(|at| self.known.last_of(at));
        if let Some(own) = self.stage(&own, of, last.as_ref()) {
            stages = Some(self.known.stage(own, stages));
        }
        if let Some(scene) = self.scene(&own, of)
            && let Some(matrix) = scene.perspective
        {
            let deep = Deep {
                matrix,
                joins: scene.shares,
                shares: scene.shares,
                is_one_sided: false,
                of: Some(of),
            };
            let own = Stage {
                map: Flat::IDENTITY,
                at: stand.at,
                around: stand.at,
                deep: Some(deep),
            };
            stages = Some(self.known.stage(own, stages));
        }
        stages
    }

    fn scene(self, own: &Own<'_>, of: Ref<Node>) -> Option<Scene> {
        if self.is_resting {
            return None;
        }
        let size = own.fragment.size.map(LayoutUnit::pixels);
        space::scene(self, &(self.style)(of), own.style, size)
    }

    /// Notes that a way goes through a box of the element to the next of this number, and says the transforms around that.
    fn passes(
        self,
        stand: Stand,
        (of, kid): (Ref<Node>, u32),
        path: &mut Option<u32>,
    ) -> Option<u32> {
        let inner = self.enter(&stand, of);
        *path = Some(self.known.passes(Passed {
            stand,
            of,
            kid,
            inner,
            before: *path,
        }));
        inner
    }

    /// Where the parts of a box of the element are from, and what sticks among them goes by.
    fn inside(self, stand: &Stand, of: Ref<Node>) -> (Point, Within) {
        let fragment = self.layouter.get(stand.fragment);
        let style = &self.contents.get(stand.id).style;
        let by = match style.scrolls() {
            true => self.gone(of, style, fragment),
            false => Point::default(),
        };
        let origin = match self.is_resting {
            true => stand.at,
            false => [0, 1].map(|axis: usize| stand.at[axis] - by[axis]),
        };
        let within = stand.within.child(style, fragment, origin, by);
        (origin, within)
    }

    /// From a box of the element to one in it.
    fn go(
        self,
        from: Stand,
        of: Ref<Node>,
        (id, fragment): (BoxId, FragmentId),
        by: Point,
        stages: Option<u32>,
    ) -> Stand {
        let (origin, within) = self.inside(&from, of);
        let style = &self.contents.get(id).style;
        let flows = moved(origin, by);
        let at = within.stuck(style, self.layouter.get(fragment).size, flows);
        let around = &self.contents.get(from.id).style;
        Stand {
            id,
            fragment,
            at,
            around: inner(around, self.layouter.get(from.fragment)),
            by: [at[0] - origin[0], at[1] - origin[1]],
            stuck: [at[0] - flows[0], at[1] - flows[1]],
            within,
            stages,
        }
    }
}

/// The box of an element that is a container for size queries, and the size that this has, unless it is none by now.
pub fn container(laid: Laid<'_>, r: Ref<Node>) -> Option<(BoxId, InnerSize)> {
    let (id, _) = laid.boxes.container(r)?;
    let grown = laid.own(r)?.fragment.grown?;
    Some((id, grown.size))
}

fn moved(at: Point, by: Point) -> Point {
    [at[0] + by[0], at[1] + by[1]]
}
