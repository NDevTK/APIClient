//! CSS 2 Appendix E Elaborate description of Stacking Contexts: in which order the boxes of a stacking context are painted.
//!
//! One walk over the boxes of a context gives its groups. A group is what is painted without anything between: the context's own blocks,
//! or a box that is painted as if it made a context, with what is positioned in it left to the real one. A context among them is walked
//! when its turn comes, so a page is walked once, and no walk is deeper in this machine's own stack than another.

use crate::apart::{self, Apart};
use crate::fragment::{Away, Fragment, FragmentId, Line, Parts, Piece, Point, Shows};
use crate::outline::is_ringed;
use crate::place::{Area, Laid, Within, scrolls_to};
use crate::shape;
use crate::space::{self, Deep};
use crate::stacking::{fact, is, is_decorated, is_out, shows_far, stacks};
use crate::store::BoxId;
use crate::style::{BoxStyle, Overflow, Position};
use crate::tree::{Content, Inline, Item, Shown, ShownId};
use crate::unit::LayoutUnit;
use renderer_base::Work;
use renderer_base::hash::Seeded;
use renderer_content::store::Name;
use renderer_css::transform::{self, Flat, Matrix};
use renderer_dom::{Node, Tree, raised};
use renderer_heap::Ref;
use std::collections::HashMap;
use std::ops::{Index, Range};
use std::rc::Rc;
use std::sync::Arc;

/// A box at its place on the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Unit {
    pub of: BoxId,
    pub fragment: FragmentId,
    pub shown: ShownId,
    pub at: Point,
    /// The clip that it is painted in, by its number among those of the picture.
    pub clip: Option<u32>,
    /// The innermost thing around that is drawn along its text or by it, by its number likewise.
    pub decoration: Option<u32>,
    pub space: Space,
    /// What it is in, for a box that sticks.
    pub within: Within,
    /// It is not the box itself but an inline box in its lines, whose corner and clip are those of what is in the box.
    pub part: Option<Inner>,
}

/// An inline box that is painted by itself, by its number among those of the lines: see `apart`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Inner {
    number: u32,
    shown: ShownId,
}

/// The transform and the group of the picture's list that a stacking context is painted in.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Space {
    pub transform: Option<u32>,
    pub group: Option<u32>,
}

/// What a stacking context's own transform does to the space around it.
#[derive(Clone, PartialEq, Debug)]
pub struct Transform {
    pub parent: Option<u32>,
    /// In the plane.
    pub map: Flat,
    /// None for one that is flat in what is around it, and lets nothing in it be otherwise.
    pub deep: Option<Box<Deep>>,
}

impl Transform {
    fn flat(parent: Option<u32>, map: Flat) -> Transform {
        Transform {
            parent,
            map,
            deep: None,
        }
    }
}

/// What of a box goes along the texts in it, and what is around that.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Decoration {
    pub parent: Option<u32>,
    /// That of the box.
    pub shown: ShownId,
    pub kind: Along,
    /// Whether it is a ground, or one around it is.
    pub has_ground: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Along {
    /// css-text-decor-3 §2.1: its `text-decoration` is drawn along them.
    Lines,
    /// css-backgrounds-4 §2.1 `background-clip: text`: its background is seen through them.
    Ground,
    /// The lines around it end at the box.
    Ends,
}

/// The decorations of a page by their numbers, which each keeps from one walk to the next.
#[derive(Default, Debug)]
pub struct Decorations {
    all: Vec<Decoration>,
    names: HashMap<(Option<u32>, ShownId, Along), u32, Seeded>,
}

impl Index<u32> for Decorations {
    type Output = Decoration;

    fn index(&self, of: u32) -> &Decoration {
        &self.all[of as usize]
    }
}

/// What the walks over a page's contexts find that stands apart from the boxes.
#[derive(Default, Debug)]
pub struct Found {
    /// Those of the contexts that were entered.
    pub transforms: Vec<Transform>,
    /// Whether one of them was deep.
    pub is_deep: bool,
    /// The one among them, from the window's corner to where it stands on the page, that all is in which stands still as the page goes by:
    /// css-position-3 §2.1.
    pub still: Option<u32>,
    /// The boxes that can be scrolled, in which all is in a transform of its own, as Blink's "scroll translation" is: what is in them stands
    /// as if they were not scrolled.
    pub scrolled: Vec<Scrolled>,
    pub stuck: Vec<Stuck>,
    pub clips: Vec<Clip>,
    pub decorations: Decorations,
    /// Of each box with such lines what in them is painted by itself.
    apart: HashMap<(ShownId, FragmentId), Rc<Apart>, Seeded>,
    /// Where the boxes are that are out of the flow, found with what holds them, which is around them. The walk meets each later, where
    /// it is in the tree.
    away: HashMap<ShownId, Placed, Seeded>,
    /// Those of the top layer, the box of each.
    top: Vec<(ShownId, BoxId)>,
    /// How often `away` was asked or told of one.
    met: usize,
    /// The least `Placed::met` of those that were asked for since the last `begins`, or beyond all.
    oldest: usize,
}

/// How much a walk had found as a stacking context was come to.
#[derive(Clone, Copy, Debug)]
pub struct Began {
    pub transforms: usize,
    pub clips: usize,
    moved: [usize; 2],
    met: usize,
    oldest: usize,
}

impl Found {
    pub fn begins(&mut self) -> Began {
        Began {
            transforms: self.transforms.len(),
            clips: self.clips.len(),
            moved: [self.scrolled.len(), self.stuck.len()],
            met: self.met,
            oldest: std::mem::replace(&mut self.oldest, usize::MAX),
        }
    }

    /// All of the context was met. Whether nothing in it is scrolled or sticks, and what is out of the flow in it is held by a box in it.
    pub fn ends(&mut self, began: &Began) -> bool {
        let is_own = self.oldest >= began.met;
        self.oldest = self.oldest.min(began.oldest);
        is_own && [self.scrolled.len(), self.stuck.len()] == began.moved
    }
}

/// A box, and the transform that moves what is in it as it is scrolled.
#[derive(Clone, Copy, Debug)]
pub struct Scrolled {
    pub of: Unit,
    pub transform: u32,
    /// The clip that it is in.
    pub clip: u32,
}

/// A box that sticks, and the transform that moves it and all that is in it from where it would stand: Blink's "sticky translation".
#[derive(Clone, Debug)]
pub struct Stuck {
    pub transform: u32,
    /// The place in `Found::scrolled` of the box whose scroll moves it, or none for the window.
    pub by: Option<u32>,
    /// It is in another that sticks to the same.
    pub is_in_other: bool,
    style: Arc<BoxStyle>,
    at: Point,
    size: Point,
    within: Within,
}

impl Stuck {
    /// How far it is moved once what moves it is scrolled so much further.
    pub fn moved(&self, further: Point) -> Point {
        let [corner, size] = self.within.port;
        let within = Within {
            port: [moved(corner, further), size],
            ..self.within
        };
        let to = within.stuck(&self.style, self.size, self.at);
        [0, 1].map(|axis: usize| (to[axis] - self.at[axis]).round())
    }
}

/// As in its `Unit`.
#[derive(Clone, Copy, Debug)]
struct Placed {
    fragment: FragmentId,
    at: Point,
    clip: Option<u32>,
    within: Within,
    transform: Option<u32>,
    /// `Found::met` as it was told of.
    met: usize,
}

/// The box that leaves a part of what is in it only, in the clip around it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Clip {
    pub parent: Option<u32>,
    pub of: Unit,
    pub to: ClipTo,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClipTo {
    /// What is inside of its borders.
    Port,
    /// The sides that its `clip` gives, from its corner: see `shape::clipped`. The box itself is cut too, and all that is in it, whoever holds
    /// that.
    Sides([LayoutUnit; 4]),
}

/// What a line's box, by its item, is painted as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Atomic {
    Group(u32),
    /// It is painted with what is positioned.
    Elsewhere,
}

/// A box that has lines.
#[derive(Debug)]
pub struct Lines {
    pub unit: Unit,
    /// How each box in them is painted, by its item.
    pub atomics: Vec<(u32, Atomic)>,
    /// The decoration of each item's text, or none at all where all have that of the unit.
    decorations: Vec<Option<u32>>,
    /// Where something in them is painted by itself, what is not or one that is.
    of: Option<(Rc<Apart>, u32)>,
}

impl Lines {
    /// That of the text of an item.
    pub fn decoration(&self, item: u32) -> Option<u32> {
        let all = match &self.of {
            Some((apart, _)) => &apart.decorations,
            None => &self.decorations,
        };
        let own = all.get(item as usize).copied();
        own.unwrap_or(self.unit.decoration)
    }
}

/// What comes next in lines.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Next {
    /// A piece of a text or of an inline box, or the end of a line.
    Some,
    Box,
    End,
}

impl Lines {
    /// What stands at a line and a piece of it.
    fn next(&self, all: &[Line], [line, piece]: [usize; 2]) -> Next {
        let of = match &self.of {
            Some((apart, number)) => {
                let pieces = &apart.all[*number as usize].pieces;
                let Some([line, piece]) = pieces.get(piece) else {
                    return Next::End;
                };
                all[*line as usize].pieces.get(*piece as usize)
            }
            None => match all.get(line) {
                None => return Next::End,
                Some(line) => line.pieces.get(piece),
            },
        };
        match of.map(|of| of.shows) {
            Some(Shows::Box(_) | Shows::Away) => Next::Box,
            _ => Next::Some,
        }
    }

    /// Where the next box is from there on, or the end.
    fn end(&self, all: &[Line], mut at: [usize; 2], work: &mut Work) -> [usize; 2] {
        while self.next(all, at) == Next::Some {
            let is_last = self.of.is_none() && at[1] >= all[at[0]].pieces.len();
            at = if is_last {
                [at[0] + 1, 0]
            } else {
                [at[0], at[1] + 1]
            };
        }
        work.charge(all.len() as u64 / 16);
        at
    }
}

/// What is painted of a box among the blocks.
#[derive(Clone, Debug)]
pub enum Block {
    Own(Unit),
    /// The collapsed borders of a table: css-tables-3 §5.3.3.1.
    Rules(Unit),
    Span(Rc<Span>),
}

#[derive(Default, Debug)]
pub struct Group {
    /// The boxes whose backgrounds are painted, in the order of the tree, the group's own box first.
    pub blocks: Vec<Block>,
    /// The groups of what floats.
    pub floats: Vec<u32>,
    pub contents: Vec<Contents>,
    /// What has an outline, each behind those in it, as PaintPhase::kOutline comes to them.
    pub outlines: Vec<Outlined>,
}

#[derive(Clone, Debug)]
pub enum Outlined {
    One(Ringed),
    Span(Rc<Span>),
}

/// A box with an outline, or by its item an inline box in the lines of one, whose corner is then that of what is in the box.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ringed {
    pub unit: Unit,
    pub item: Option<u32>,
}

impl Ringed {
    /// The one whose style has the outline.
    pub fn shown(self, laid: Laid<'_>) -> ShownId {
        match self.item {
            Some(item) => {
                let kid = self.unit.shown(laid).kids[item as usize];
                kid.expect("an inline box shows something")
            }
            None => self.unit.shown,
        }
    }
}

/// What stands before the blocks and floats.
#[derive(Debug)]
pub enum Contents {
    Lines(Lines),
    /// What a replaced element shows, in front of all backgrounds: Appendix E.2 7.1.
    Whole(Unit),
    /// The group of an item of a flex container, which is painted as one in a line is: css-flexbox-1 §4.3 Flex Item Z-Ordering.
    Item(u32),
    Span(Rc<Span>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Positioned {
    /// One that makes no context: what is positioned in it is of the context around it.
    Group(u32),
    Context(Unit),
}

/// A stacking context, or what a span has of one.
#[derive(Default, Debug)]
pub struct Context {
    /// The first is that of its own box, or what the group around a span has of that.
    pub groups: Vec<Group>,
    is_span: bool,
    /// With the level of each, in the order of the levels and then of the tree.
    pub positioned: Vec<(i32, Positioned)>,
}

/// The walk over one context.
pub struct Walk {
    context: Context,
    /// The boxes that are next, the first one last.
    open: Vec<(Unit, Of)>,
    marks: Vec<Mark>,
}

/// What a box is to a group.
#[derive(Clone, Copy)]
enum Of {
    /// Its own.
    Own(u32),
    /// A child of one of its blocks.
    Child(u32),
    /// One in a line, by the place of the lines in the group and the item.
    Item(u32, u32, u32),
    /// An item of a flex container.
    Flexed(u32),
    /// A table, behind what is in it: its collapsed borders lie on the backgrounds of its cells.
    Rules(u32),
    /// An inline box that is painted by itself.
    Part,
    /// One whose outline lies on those of all that is in it.
    Outline(u32),
    /// One that may be a span ends: all that is in it was met.
    Ends(u32),
}

impl Inner {
    pub fn number(self) -> u32 {
        self.number
    }
}

impl Unit {
    pub fn fragment(self, laid: Laid<'_>) -> &Fragment {
        laid.layouter.get(self.fragment)
    }

    pub fn shown(self, laid: Laid<'_>) -> &Shown {
        laid.boxes.shown(self.shown)
    }

    /// What makes the context that the unit is of.
    pub fn own_shown(self, laid: Laid<'_>) -> &Shown {
        laid.boxes
            .shown(self.part.map_or(self.shown, |part| part.shown))
    }

    pub fn style(self, laid: Laid<'_>) -> &BoxStyle {
        &laid.contents.get(self.of).style
    }

    pub fn inline(self, laid: Laid<'_>) -> &Inline {
        match laid.content(self.of, self.fragment(laid)) {
            Content::Lines(inline) => inline,
            _ => unreachable!("a box with lines has a text"),
        }
    }
}

fn moved(at: Point, by: Point) -> Point {
    [at[0] + by[0], at[1] + by[1]]
}

impl Walk {
    /// Begins with the box that makes the context.
    pub fn new(root: Unit) -> Walk {
        let context = Context {
            groups: vec![Group::default()],
            ..Context::default()
        };
        Walk {
            context,
            open: vec![(root, Of::Own(0))],
            marks: Vec::new(),
        }
    }

    /// Goes on by one box. Ready with the context once there is none.
    pub fn step(
        &mut self,
        laid: Laid<'_>,
        found: &mut Found,
        spans: Option<(&mut Spans, u32)>,
    ) -> Option<Context> {
        let Some((unit, of)) = self.open.pop() else {
            let mut context = std::mem::take(&mut self.context);
            context.positioned.sort_by_key(|(level, _)| *level);
            return Some(context);
        };
        if let Of::Rules(group) = of {
            let blocks = &mut self.context.groups[group as usize].blocks;
            blocks.push(Block::Rules(unit));
            return None;
        }
        if let Of::Part = of {
            self.part(laid, found, unit);
            return None;
        }
        if let Of::Outline(group) = of {
            let outlines = &mut self.context.groups[group as usize].outlines;
            outlines.push(Outlined::One(Ringed { unit, item: None }));
            return None;
        }
        if let Of::Ends(group) = of {
            self.ends_span(laid, found, (unit, group), spans);
            return None;
        }
        if unit.part.is_some() {
            self.lines(laid, found, unit, 0);
            return None;
        }
        let group = self.group(laid, unit, of)?;
        // One that is in the flow of a block.
        if let Some((spans, within)) = spans
            && matches!(of, Of::Child(around) if around == group)
        {
            if let Some(span) = spans.get(laid, unit, within) {
                self.context.groups[group as usize].has_span(&span);
                return None;
            }
            self.marks.push(self.mark(found, group));
            self.open.push((unit, Of::Ends(group)));
        }
        let unit = found.sided(laid, unit);
        let unit = found.clipped(laid, unit);
        let blocks = &mut self.context.groups[group as usize].blocks;
        blocks.push(Block::Own(unit));
        if is_ringed(laid, unit.shown) {
            self.open.push((unit, Of::Outline(group)));
        }
        let (style, fragment) = (unit.style(laid), unit.fragment(laid));
        if style.skips {
            return None;
        }
        let clip = match style.overflow {
            [Overflow::Visible, Overflow::Visible] => unit.clip,
            _ => {
                let parent = unit.clip;
                found.clips.push(Clip {
                    parent,
                    of: unit,
                    to: ClipTo::Port,
                });
                Some(found.clips.len() as u32 - 1)
            }
        };
        let decoration = found.decorate(laid, unit.decoration, unit.shown);
        let kids = &unit.shown(laid).kids;
        // cssom-view-1 §4 "scrolled": what is in it stands so much higher and more to the left.
        let (by, transform) = match style.scrolls() {
            true => {
                let by = laid.gone(unit.shown(laid).of, style, fragment);
                let clip = clip.expect("what is scrolled is cut off");
                (by, found.scroll(laid, unit, by, clip))
            }
            false => (Point::default(), unit.space.transform),
        };
        let within = unit.within.child(style, fragment, unit.at, by);
        let space = Space {
            transform,
            ..unit.space
        };
        found.hold(
            laid,
            unit.shown,
            &fragment.away,
            |_| (unit.at, false),
            (clip, within, transform),
        );
        // For what is in it.
        let around = Unit {
            clip,
            space,
            decoration,
            within,
            ..unit
        };
        match (laid.content(unit.of, fragment), &fragment.parts) {
            // css-break-3 §2: the parts of the box itself, one in each column.
            (_, Parts::Columns(parts)) => {
                let columns = parts.iter().rev().map(|(by, fragment)| Unit {
                    fragment: *fragment,
                    at: moved(unit.at, *by),
                    decoration,
                    space,
                    ..unit
                });
                self.open
                    .extend(columns.map(|column| (column, Of::Child(group))));
            }
            (
                content @ (Content::Blocks(_)
                | Content::Table(_)
                | Content::Part(_)
                | Content::Columns(_)
                | Content::Fieldset(_)),
                Parts::Blocks(_) | Parts::Some(_),
            ) => {
                let boxes = content.kids().expect("they are boxes");
                if fragment.slots.is_some() {
                    self.open.push((unit, Of::Rules(group)));
                }
                let start = self.open.len();
                self.open
                    .extend(fragment.numbered().filter_map(|(kid, by, fragment)| {
                        let of = (boxes[kid as usize], fragment, kid as usize);
                        let kid = found.kid(laid, &around, of, by)?;
                        let style = kid.style(laid);
                        // Not to what floats or is out of the flow.
                        let is_aside = style.is_floating() || style.is_marker;
                        let decoration = match style.is_out_of_flow() {
                            true => None,
                            false if is_aside => found.ended(decoration, kid.shown),
                            false => decoration,
                        };
                        Some((Unit { decoration, ..kid }, Of::Child(group)))
                    }));
                self.open[start..].reverse();
            }
            (Content::Flex(boxes) | Content::Grid(boxes), Parts::Blocks(_) | Parts::Some(_)) => {
                let start = self.open.len();
                self.open
                    .extend(fragment.numbered().filter_map(|(kid, by, fragment)| {
                        let of = (boxes[kid as usize], fragment, kid as usize);
                        let kid = found.kid(laid, &around, of, by)?;
                        let is_in_flow = !kid.style(laid).is_out_of_flow();
                        let decoration = decoration.filter(|_| is_in_flow);
                        Some((Unit { decoration, ..kid }, Of::Flexed(group)))
                    }));
                let kids = &mut self.open[start..];
                kids.sort_by_key(|(kid, _)| {
                    let style = kid.style(laid);
                    // css-flexbox-1 §5.4: what is out of the flow stands as with `order: 0`.
                    if style.is_out_of_flow() {
                        0
                    } else {
                        style.item.order
                    }
                });
                kids.reverse();
            }
            (Content::Lines(inline), Parts::Lines(lines)) => {
                let decorations = found.decorate_items(laid, inline, kids, decoration);
                match apart::divided(laid, inline, kids, lines) {
                    None => {
                        let contents = &mut self.context.groups[group as usize].contents;
                        contents.push(Contents::Lines(Lines {
                            unit: around,
                            atomics: Vec::new(),
                            decorations,
                            of: None,
                        }));
                        let pieces = || lines.iter().flat_map(|line| &line.pieces);
                        self.outlines(laid, around, group, pieces());
                        self.boxes(laid, found, &around, group, pieces());
                    }
                    Some(all) => {
                        let apart = Apart { all, decorations };
                        found
                            .apart
                            .insert((unit.shown, unit.fragment), Rc::new(apart));
                        self.lines(laid, found, around, group);
                    }
                }
            }
            (Content::Replaced(..), _) => {
                let contents = &mut self.context.groups[group as usize].contents;
                contents.push(Contents::Whole(unit));
            }
            // One without anything in it.
            _ => {}
        }
        None
    }

    /// The lines of a box as far as they are of its part, or of none.
    fn lines(&mut self, laid: Laid<'_>, found: &mut Found, unit: Unit, group: u32) {
        let number = unit.part.map_or(0, |part| part.number);
        let apart = found.apart[&(unit.shown, unit.fragment)].clone();
        let own = &apart.all[number as usize];
        self.context.groups[group as usize]
            .contents
            .push(Contents::Lines(Lines {
                unit,
                atomics: Vec::new(),
                decorations: Vec::new(),
                of: Some((apart.clone(), number)),
            }));
        let Parts::Lines(lines) = &unit.fragment(laid).parts else {
            unreachable!("a box with a text has lines");
        };
        let start = self.open.len();
        let piece = |[line, piece]: &[u32; 2]| &lines[*line as usize].pieces[*piece as usize];
        self.outlines(laid, unit, group, own.pieces.iter().map(piece));
        self.boxes(laid, found, &unit, group, own.pieces.iter().map(piece));
        let kids = &unit.shown(laid).kids;
        self.open.extend(own.within.iter().map(|number| {
            let item = apart.all[*number as usize].item;
            let part = Inner {
                number: *number,
                shown: kids[item as usize].expect("an inline box shows something"),
            };
            let part = Some(part);
            (Unit { part, ..unit }, Of::Part)
        }));
        // In the order of the document, the last one first.
        self.open[start..].sort_by_key(|(unit, of)| {
            let item = match (of, unit.part) {
                (Of::Item(.., item), _) => *item,
                (_, Some(part)) => apart.all[part.number as usize].item,
                _ => unreachable!("each is of an item"),
            };
            std::cmp::Reverse(item)
        });
    }

    /// Puts those inline boxes into the group that have an outline and a part among these pieces.
    fn outlines<'a>(
        &mut self,
        laid: Laid<'_>,
        unit: Unit,
        group: u32,
        pieces: impl Iterator<Item = &'a Piece>,
    ) {
        let kids = &unit.shown(laid).kids;
        let is_one = |item: &u32| {
            let kid = kids[*item as usize];
            is_ringed(laid, kid.expect("an inline box shows something"))
        };
        let parts = pieces.filter(|piece| matches!(piece.shows, Shows::Inline(_)));
        let mut own: Vec<u32> = parts.map(|piece| piece.item).filter(is_one).collect();
        if own.is_empty() {
            return;
        }
        own.sort_unstable();
        own.dedup();
        // One that began earlier than another and has not ended is around it.
        let mut open = Vec::new();
        let mut next = own.into_iter().peekable();
        let first = *next.peek().expect("there is one");
        let outlines = &mut self.context.groups[group as usize].outlines;
        for (at, item) in (first..).zip(&unit.inline(laid).items[first as usize..]) {
            match item {
                Item::Open(..) => open.push(next.next_if_eq(&at)),
                Item::Close => {
                    let ended = open.pop().flatten();
                    outlines.extend(ended.map(|item| {
                        Outlined::One(Ringed {
                            unit,
                            item: Some(item),
                        })
                    }));
                    if open.is_empty() && next.peek().is_none() {
                        return;
                    }
                }
                _ => {}
            }
        }
    }

    /// Opens those of the pieces of the lines that were put into the group last that are boxes.
    fn boxes<'a>(
        &mut self,
        laid: Laid<'_>,
        found: &mut Found,
        unit: &Unit,
        group: u32,
        pieces: impl Iterator<Item = &'a Piece>,
    ) {
        let inline = unit.inline(laid);
        let contents = &self.context.groups[group as usize].contents;
        let own = contents.len() as u32 - 1;
        let Some(Contents::Lines(lines)) = contents.last() else {
            unreachable!("they were put there");
        };
        let decorations = match &lines.of {
            Some((apart, _)) => &apart.decorations,
            None => &lines.decorations,
        };
        let start = self.open.len();
        for piece in pieces {
            let fragment = match piece.shows {
                Shows::Box(fragment) => Some(fragment),
                Shows::Away => None,
                Shows::Text(..) | Shows::Hyphen(_) | Shows::Inline(_) => continue,
            };
            let item = &inline.items[piece.item as usize];
            let (Item::Atomic(of) | Item::Aside(of) | Item::Block(of)) = item else {
                unreachable!("a box in a line is of an item that is one");
            };
            let of = (*of, fragment, piece.item as usize);
            let Some(mut kid) = found.kid(laid, unit, of, piece.at) else {
                continue;
            };
            let style = kid.shown(laid).style.as_deref();
            let is_inline = style.is_some_and(|style| is(style.named("display"), "inline"));
            let around = decorations.get(piece.item as usize).copied();
            let around = around.unwrap_or(unit.decoration);
            // css-text-decor-3 §2.1: lines end at an inline block, and not at an image that is missing, which is none in its style.
            kid.decoration = match item {
                Item::Aside(_) if kid.style(laid).is_out_of_flow() => None,
                Item::Block(_) => around,
                _ if is_inline => around,
                _ => found.ended(around, kid.shown),
            };
            self.open.push((kid, Of::Item(group, own, piece.item)));
        }
        self.open[start..].reverse();
    }

    /// An inline box that is painted by itself, with all that is positioned or as a context of its own.
    fn part(&mut self, laid: Laid<'_>, found: &mut Found, unit: Unit) {
        let part = unit.part.expect("it is one");
        let item = found.apart[&(unit.shown, unit.fragment)].all[part.number as usize].item;
        let Item::Open(own, _) = &unit.inline(laid).items[item as usize] else {
            unreachable!("an inline box begins there");
        };
        let is_positioned = own.position != Position::Static;
        let style = unit.own_shown(laid).style.as_deref();
        let style = style.expect("an inline box has a style");
        let of = match stacks(laid.store, style, is_positioned, is_out(own.position)) {
            Some(level) => (level, Positioned::Context(unit)),
            None => {
                let new = self.context.groups.len() as u32;
                self.context.groups.push(Group::default());
                self.lines(laid, found, unit, new);
                (0, Positioned::Group(new))
            }
        };
        self.context.positioned.push(of);
    }

    /// The group that a box is painted in, or none where it makes a context.
    fn group(&mut self, laid: Laid<'_>, unit: Unit, of: Of) -> Option<u32> {
        let (Of::Own(group)
        | Of::Child(group)
        | Of::Item(group, ..)
        | Of::Flexed(group)
        | Of::Rules(group)) = of
        else {
            unreachable!("an inline box is no box of its own");
        };
        if matches!(of, Of::Own(_)) {
            return Some(group);
        }
        // One of the top layer is painted behind all else: see `Order::new`.
        if unit.style(laid).is_top {
            let contents = &mut self.context.groups[group as usize].contents;
            if let Of::Item(_, lines, item) = of {
                let Contents::Lines(lines) = &mut contents[lines as usize] else {
                    unreachable!("the box is in lines");
                };
                lines.atomics.push((item, Atomic::Elsewhere));
            }
            return None;
        }
        let position = unit.style(laid).position;
        let style = unit.shown(laid).style.as_deref();
        let is_positioned = position != Position::Static;
        // css-flexbox-1 §4.3 Flex Item Z-Ordering: a `z-index` applies to an item that is not positioned as well.
        let has_level = is_positioned || matches!(of, Of::Flexed(_));
        let level = style.and_then(|style| stacks(laid.store, style, has_level, is_out(position)));
        let new = self.context.groups.len() as u32;
        let (inside, atomic) = match level {
            Some(level) => {
                let context = Positioned::Context(unit);
                self.context.positioned.push((level, context));
                (None, Atomic::Elsewhere)
            }
            None if is_positioned => {
                self.context.positioned.push((0, Positioned::Group(new)));
                (Some(new), Atomic::Elsewhere)
            }
            None => (Some(new), Atomic::Group(new)),
        };
        let contents = &mut self.context.groups[group as usize].contents;
        if let Of::Item(_, lines, item) = of {
            let Contents::Lines(lines) = &mut contents[lines as usize] else {
                unreachable!("the box is in lines");
            };
            lines.atomics.push((item, atomic));
        } else if let (Of::Flexed(_), Atomic::Group(item)) = (of, atomic) {
            contents.push(Contents::Item(item));
        } else if inside.is_some() && !is_positioned {
            if !unit.style(laid).is_floating() {
                return Some(group);
            }
            self.context.groups[group as usize].floats.push(new);
        }
        self.context.groups.extend(inside.map(|_| Group::default()));
        inside
    }
}

/// How much there was of everything where a box began.
struct Mark {
    blocks: usize,
    contents: usize,
    outlines: usize,
    groups: usize,
    others: [usize; 9],
}

impl Walk {
    fn mark(&self, found: &Found, group: u32) -> Mark {
        let Context {
            groups, positioned, ..
        } = &self.context;
        let own = &groups[group as usize];
        Mark {
            blocks: own.blocks.len(),
            contents: own.contents.len(),
            outlines: own.outlines.len(),
            groups: groups.len(),
            others: [
                own.floats.len(),
                positioned.len(),
                found.transforms.len(),
                found.clips.len(),
                found.scrolled.len(),
                found.stuck.len(),
                found.apart.len(),
                found.top.len(),
                found.met,
            ],
        }
    }

    /// Makes a span of a box and all in it, if there is nothing of it but what stands in the rows of its group and in groups in these.
    fn ends_span(
        &mut self,
        laid: Laid<'_>,
        found: &Found,
        (unit, group): (Unit, u32),
        spans: Option<(&mut Spans, u32)>,
    ) {
        let was = self.marks.pop().expect("it was made as the box began");
        if self.mark(found, group).others != was.others {
            return;
        }
        let inside = self.context.groups.split_off(was.groups);
        let own = &mut self.context.groups[group as usize];
        let rows = Group {
            blocks: own.blocks.split_off(was.blocks),
            contents: own.contents.split_off(was.contents),
            outlines: own.outlines.split_off(was.outlines),
            floats: Vec::new(),
        };
        let mut groups = vec![rows];
        groups.extend(inside);
        let to = |of: u32| of - was.groups as u32 + 1;
        groups.iter_mut().for_each(|group| group.renumber(to));
        let blocks = groups.iter().flat_map(|group| &group.blocks);
        let size = blocks.map(|of| match of {
            Block::Span(span) => span.size,
            _ => 1,
        });
        let size = size.sum();
        let context = Rc::new(Context {
            groups,
            is_span: true,
            ..Context::default()
        });
        let is_asked = size <= Span::LARGEST;
        let area = is_asked.then(|| context.area(laid, unit)).flatten();
        let span = Rc::new(Span {
            unit,
            context,
            size,
            area,
        });
        own.has_span(&span);
        let (spans, within) = spans.expect("it began with them");
        spans.put(laid, span, within);
    }
}

impl Group {
    /// Has the groups that it names have other numbers.
    fn renumber(&mut self, to: impl Fn(u32) -> u32) {
        self.floats.iter_mut().for_each(|of| *of = to(*of));
        for contents in &mut self.contents {
            match contents {
                Contents::Item(of) => *of = to(*of),
                Contents::Lines(lines) => {
                    for (_, atomic) in &mut lines.atomics {
                        if let Atomic::Group(of) = atomic {
                            *of = to(*of);
                        }
                    }
                }
                Contents::Whole(_) | Contents::Span(_) => {}
            }
        }
    }

    fn has_span(&mut self, span: &Rc<Span>) {
        let rows = &span.context.groups[0];
        if !rows.blocks.is_empty() {
            self.blocks.push(Block::Span(span.clone()));
        }
        if !rows.contents.is_empty() {
            self.contents.push(Contents::Span(span.clone()));
        }
        if !rows.outlines.is_empty() {
            self.outlines.push(Outlined::Span(span.clone()));
        }
    }
}

/// A block and all that is in it, where nothing in it floats in the flow around it, is positioned, scrolls, cuts or makes a context: what it
/// has in each row of the group around it, and the groups in these. It is the same one in the next walk as long as nothing in it changes.
#[derive(Debug)]
pub struct Span {
    pub unit: Unit,
    context: Rc<Context>,
    size: usize,
    /// From where to where it goes, but for what is drawn a little beyond the boxes. None where it may go far, or has what shows another
    /// document.
    area: Option<[Point; 2]>,
}

impl Span {
    /// So many boxes at most are asked for as one: a change in one has all of them looked at.
    const LARGEST: usize = 256;

    /// Whether nothing of it is so near to a window at this corner of the page: Blink's "cull rect".
    pub fn is_beyond(&self, [corner, size]: Area, near: LayoutUnit) -> bool {
        self.area.is_some_and(|[from, to]| {
            [0, 1].iter().any(|axis: &usize| {
                to[*axis] < corner[*axis] - near || from[*axis] > corner[*axis] + size[*axis] + near
            })
        })
    }
}

impl Context {
    /// See `Span::area`.
    fn area(&self, laid: Laid<'_>, unit: Unit) -> Option<[Point; 2]> {
        let holds = |of: Unit| {
            let of = laid.mem.get(of.shown(laid).of).name();
            let all = [Name::IFRAME, Name::OBJECT, Name::EMBED, Name::FRAME];
            of.is_html() && all.contains(&of.local())
        };
        let is_near = |group: &Group| {
            let blocks = group.blocks.iter().all(|of| match of {
                Block::Own(of) | Block::Rules(of) => !shows_far(laid, of.shown),
                Block::Span(span) => span.area.is_some(),
            });
            blocks
                && group.contents.iter().all(|of| match of {
                    Contents::Whole(of) => !holds(*of),
                    Contents::Span(span) => span.area.is_some(),
                    Contents::Lines(_) | Contents::Item(_) => true,
                })
        };
        let all = unit.fragment(laid).whole();
        let area = || [all.from, all.to].map(|of| moved(unit.at, of));
        self.groups.iter().all(is_near).then(area)
    }
}

/// The spans of a page and its frames, from one walk to the next.
#[derive(Default)]
pub struct Spans {
    all: HashMap<(ShownId, FragmentId), Known, Seeded>,
    walk: u32,
    /// Their numbers are in the spans.
    decorations: Decorations,
}

struct Known {
    /// The last walk that had it, and the context that it was in then: see `Eye::context`.
    walk: u32,
    within: u32,
    /// See `Boxes::stamp`.
    stamp: u64,
    fragment: Arc<Fragment>,
    span: Rc<Span>,
}

impl Spans {
    /// The page was walked as a whole: what it has not is let go. `is_kept`: whether nothing of a context came, which has it still.
    pub fn turn(&mut self, is_kept: impl Fn(u32) -> bool) {
        /// So many decorations are more than any page has, but for one that changes all the time.
        const MOST: usize = 1 << 16;
        let own = self.walk;
        self.all
            .retain(|_, known| known.walk == own || is_kept(known.within));
        self.walk = own.wrapping_add(1);
        if self.decorations.all.len() > MOST {
            *self = Spans::default();
        }
    }

    fn get(&mut self, laid: Laid<'_>, unit: Unit, within: u32) -> Option<Rc<Span>> {
        let known = self.all.get_mut(&(unit.shown, unit.fragment))?;
        let was = Unit {
            within: unit.within,
            ..known.span.unit
        };
        let is_it = was == unit
            && Arc::ptr_eq(&known.fragment, laid.layouter.get(unit.fragment))
            && known.stamp == laid.boxes.stamp(unit.shown(laid).of);
        is_it.then(|| {
            (known.walk, known.within) = (self.walk, within);
            known.span.clone()
        })
    }

    fn put(&mut self, laid: Laid<'_>, span: Rc<Span>, within: u32) {
        let unit = span.unit;
        let known = Known {
            walk: self.walk,
            within,
            stamp: laid.boxes.stamp(unit.shown(laid).of),
            fragment: laid.layouter.get(unit.fragment).clone(),
            span,
        };
        self.all.insert((unit.shown, unit.fragment), known);
    }
}

impl Found {
    /// A box in another, or in the lines of that. `around` stands where what is in it does, with the clip for that.
    fn kid(
        &mut self,
        laid: Laid<'_>,
        around: &Unit,
        (of, fragment, kid): (BoxId, Option<FragmentId>, usize),
        by: Point,
    ) -> Option<Unit> {
        let shown = around.shown(laid).kids[kid].expect("a box says what it shows");
        let placed = match fragment {
            Some(fragment) => {
                let at = moved(around.at, by);
                let size = laid.layouter.get(fragment).size;
                let style = &laid.contents.get(of).style;
                let (transform, within) = match style.position {
                    Position::Sticky => self.stick(around, style, [at, size]),
                    _ => (around.space.transform, around.within),
                };
                Placed {
                    fragment,
                    at,
                    clip: around.clip,
                    within,
                    transform,
                    met: self.met,
                }
            }
            // It is met in each column that has a part of what is around it.
            None => {
                self.met += 1;
                let placed = self.away.remove(&shown)?;
                self.oldest = self.oldest.min(placed.met);
                let clip = self.clip_of_away(placed.clip, around.clip);
                Placed { clip, ..placed }
            }
        };
        Some(Unit {
            of,
            fragment: placed.fragment,
            shown,
            at: placed.at,
            clip: placed.clip,
            decoration: None,
            space: Space {
                transform: placed.transform,
                ..around.space
            },
            within: placed.within,
            part: None,
        })
    }

    /// Has `still` be there.
    pub fn still(&mut self, laid: Laid<'_>) -> u32 {
        *self.still.get_or_insert_with(|| {
            let [corner, _] = laid.outside(laid.document()).port;
            let map = Flat::shift(corner.map(LayoutUnit::pixels));
            self.transforms.push(Transform::flat(None, map));
            self.transforms.len() as u32 - 1
        })
    }

    fn moves(&mut self, parent: Option<u32>, map: Flat, deep: Option<Box<Deep>>) -> u32 {
        self.is_deep |= deep.is_some();
        self.transforms.push(Transform { parent, map, deep });
        self.transforms.len() as u32 - 1
    }

    /// A box that makes no context, in a plane of its own where its back is not seen among others in one space.
    fn sided(&mut self, laid: Laid<'_>, unit: Unit) -> Unit {
        let is_one_sided = || {
            let style = unit.shown(laid).style.as_deref();
            style.is_some_and(space::is_one_sided) && self.joins(laid, unit)
        };
        if !self.is_deep || !is_one_sided() {
            return unit;
        }
        let deep = Deep {
            matrix: Matrix::IDENTITY,
            joins: true,
            shares: false,
            is_one_sided: true,
            of: None,
        };
        let number = self.moves(unit.space.transform, Flat::IDENTITY, Some(Box::new(deep)));
        let space = Space {
            transform: Some(number),
            ..unit.space
        };
        Unit { space, ..unit }
    }

    /// Whether a box that makes a context stands in the space of the element that it is a child of: see `space`.
    pub fn joins(&self, laid: Laid<'_>, unit: Unit) -> bool {
        if !self.is_deep || unit.part.is_some() {
            return false;
        }
        // One of a drawing around is none of these.
        let of = |at: &u32| self.transforms.get(*at as usize);
        let mut around = std::iter::successors(unit.space.transform, |at| of(at)?.parent);
        let deep = around.find_map(|at| Some(of(&at)?.deep.as_deref()?.of));
        let shown = unit.shown(laid);
        deep.flatten()
            .is_some_and(|deep| space::joins(laid, (shown.of, shown.number != 0), deep))
    }

    /// The transform that what is in a box is in which was scrolled so far, or that around it where nothing in it can be scrolled.
    fn scroll(&mut self, laid: Laid<'_>, unit: Unit, by: Point, clip: u32) -> Option<u32> {
        let parent = unit.space.transform;
        let (style, fragment) = (unit.style(laid), unit.fragment(laid));
        let [start, size] = fragment.port(style);
        if scrolls_to(fragment.area(style), start, size) == [Point::default(); 2] {
            return parent;
        }
        let transform = self.transforms.len() as u32;
        let map = Flat::shift(by.map(|side| (LayoutUnit::ZERO - side).pixels()));
        self.transforms.push(Transform::flat(parent, map));
        self.scrolled.push(Scrolled {
            of: unit,
            transform,
            clip,
        });
        Some(transform)
    }

    /// The transform that a box which sticks is in, and what boxes in it stick to.
    fn stick(
        &mut self,
        around: &Unit,
        style: &BoxStyle,
        [at, size]: Area,
    ) -> (Option<u32>, Within) {
        let parent = around.space.transform;
        // One of a drawing around is none of these: what is in it scrolls nothing here.
        let of = |at: u32| self.transforms.get(at as usize)?.parent;
        let mut is_in_other = false;
        let by = std::iter::successors(parent, |at| of(*at)).find_map(|at| {
            is_in_other |= self.stuck.iter().any(|of| of.transform == at);
            self.scrolled.iter().position(|of| of.transform == at)
        });
        let transform = self.transforms.len() as u32;
        let stuck = Stuck {
            transform,
            by: by.map(|at| at as u32),
            is_in_other,
            style: Arc::new(style.clone()),
            at,
            size,
            within: around.within,
        };
        let by = stuck.moved(Point::default());
        let map = Flat::shift(by.map(LayoutUnit::pixels));
        self.transforms.push(Transform::flat(parent, map));
        self.stuck.push(stuck);
        // In its own space the window of what scrolls it is the other way.
        let [corner, room] = around.within.port;
        let port = [[0, 1].map(|axis: usize| corner[axis] - by[axis]), room];
        let within = Within {
            port,
            ..around.within
        };
        (Some(transform), within)
    }

    /// A box with what its `clip` leaves of it.
    fn clipped(&mut self, laid: Laid<'_>, unit: Unit) -> Unit {
        if !unit.style(laid).is_out_of_flow() {
            return unit;
        }
        let style = unit.shown(laid).style.as_deref();
        let sides = style.and_then(|style| shape::clipped(style, unit.fragment(laid).size));
        let Some(sides) = sides else {
            return unit;
        };
        self.clips.push(Clip {
            parent: unit.clip,
            of: unit,
            to: ClipTo::Sides(sides),
        });
        Unit {
            clip: Some(self.clips.len() as u32 - 1),
            ..unit
        }
    }

    /// The clip of what is out of the flow, from that of the box that holds it: what the `clip` of any box between the two leaves, as far as
    /// the clips on the way are of this walk and not of its `Eye`.
    fn clip_of_away(&mut self, holder: Option<u32>, around: Option<u32>) -> Option<u32> {
        let own = |at: u32| self.clips.get(at as usize);
        let chain = |from: Option<u32>| std::iter::successors(from, |at| own(*at)?.parent);
        let is_cut = |at: &u32| own(*at).is_some_and(|of| matches!(of.to, ClipTo::Sides(_)));
        let cuts = chain(around).filter(is_cut);
        let between: Vec<u32> = cuts
            .filter(|at| !chain(holder).any(|of| of == *at))
            .collect();
        between.into_iter().rev().fold(holder, |parent, at| {
            let own = self.clips[at as usize];
            self.clips.push(Clip { parent, ..own });
            Some(self.clips.len() as u32 - 1)
        })
    }

    /// Notes those that a box holds, or the window by the root, each from a corner of its own and with whether it stands still.
    pub fn hold(
        &mut self,
        laid: Laid<'_>,
        shown: ShownId,
        all: &[Away],
        origin: impl Fn(&Away) -> (Point, bool),
        (clip, within, transform): (Option<u32>, Within, Option<u32>),
    ) {
        for away in all {
            let shown = laid.boxes.shown_at(shown, &away.way);
            let (corner, is_still) = origin(away);
            // Such a one is in the space of the window, whose corner is that of its port.
            let within = match is_still {
                true => Within {
                    port: [Point::default(), within.port[1]],
                    block: [Point::default(), within.block[1]],
                },
                false => within,
            };
            let placed = Placed {
                fragment: away.fragment,
                at: moved(corner, away.at),
                clip,
                within,
                transform: if is_still { self.still } else { transform },
                met: self.met,
            };
            self.met += 1;
            let was = self.away.insert(shown, placed);
            // Each part of a box that columns cut has all that the box holds.
            if away.is_top && was.is_none() {
                self.top.push((shown, away.id));
            }
        }
    }

    /// The decoration of the texts in a box: one of its own, or that around it.
    fn decorate(&mut self, laid: Laid<'_>, around: Option<u32>, shown: ShownId) -> Option<u32> {
        let Some(style) = laid.boxes.shown(shown).style.as_deref() else {
            return around;
        };
        let mut around = around;
        if is_decorated(style) {
            around = Some(self.goes_along(around, shown, Along::Lines));
        }
        let is_ground = || style.has("background-clip", "text");
        if style.facts.ask(fact::GROUND, is_ground) {
            around = Some(self.goes_along(around, shown, Along::Ground));
        }
        around
    }

    fn goes_along(&mut self, parent: Option<u32>, shown: ShownId, kind: Along) -> u32 {
        let has_ground = kind == Along::Ground || self.has_ground(parent);
        let Decorations { all, names } = &mut self.decorations;
        *names.entry((parent, shown, kind)).or_insert_with(|| {
            all.push(Decoration {
                parent,
                shown,
                kind,
                has_ground,
            });
            all.len() as u32 - 1
        })
    }

    fn has_ground(&self, of: Option<u32>) -> bool {
        of.is_some_and(|of| self.decorations[of].has_ground)
    }

    /// That of a box at which lines end, and grounds do not.
    fn ended(&mut self, around: Option<u32>, shown: ShownId) -> Option<u32> {
        let has_ground = self.has_ground(around);
        has_ground.then(|| self.goes_along(around, shown, Along::Ends))
    }

    fn decorate_items(
        &mut self,
        laid: Laid<'_>,
        inline: &Inline,
        kids: &[Option<ShownId>],
        around: Option<u32>,
    ) -> Vec<Option<u32>> {
        let is_one = |(item, kid): (&Item, &Option<ShownId>)| {
            let kid = kid.filter(|_| matches!(item, Item::Open(..)));
            let style = kid.and_then(|kid| laid.boxes.shown(kid).style.as_deref());
            style.is_some_and(|style| {
                let is_ground = || style.has("background-clip", "text");
                is_decorated(style) || style.facts.ask(fact::GROUND, is_ground)
            })
        };
        if !inline.items.iter().zip(kids).any(is_one) {
            return Vec::new();
        }
        let mut open = vec![around];
        let all = inline.items.iter().zip(kids).map(|(item, kid)| {
            let around = *open.last().expect("the lines' own stays");
            match (item, kid) {
                (Item::Open(..), Some(kid)) => open.push(self.decorate(laid, around, *kid)),
                (Item::Close, _) => {
                    open.pop();
                }
                _ => {}
            }
            around
        });
        let all: Vec<Option<u32>> = all.collect();
        match all.iter().all(|of| *of == around) {
            true => Vec::new(),
            false => all,
        }
    }
}

/// Who a page's boxes are shown to, in the order in which they are painted.
pub trait Eye {
    /// A stacking context is next. The number that the spans in it are kept by, or none where nothing of it is to come.
    fn context(&mut self, _: Laid<'_>, _: &mut Found, _: Unit) -> Option<u32> {
        Some(0)
    }

    /// All of one was shown that `context` had come, be it that `enter` saw nothing of it.
    fn context_ends(&mut self, _: Laid<'_>, _: &mut Found) {}

    /// A stacking context begins, in the space of its own transform. The unit as it is to be gone through, or none where nothing of it is
    /// seen.
    fn enter(&mut self, laid: Laid<'_>, found: &mut Found, unit: Unit) -> Option<Unit>;

    /// All that is in it was shown. The unit as `enter` gave it.
    fn leave(&mut self, _: Laid<'_>, _: Unit) {}

    /// All that `Order::begin_drawn` began was shown.
    fn back(&mut self) {}

    /// A box, before the lines in it.
    fn block(&mut self, laid: Laid<'_>, found: &Found, unit: Unit);

    /// What a replaced element shows in its box.
    fn whole(&mut self, laid: Laid<'_>, found: &Found, unit: Unit);

    /// The collapsed borders of a table, behind its cells.
    fn rules(&mut self, _laid: Laid<'_>, _unit: Unit) {}

    /// A line, below what stands in it.
    fn line(&mut self, _laid: Laid<'_>, _unit: Unit, _line: &Line) {}

    /// A piece of a line that is no box of its own.
    fn piece(&mut self, laid: Laid<'_>, found: &Found, of: PieceOf<'_>, work: &mut Work);

    /// The pieces from this line and this piece of it on up to the next that is a box come one by one, with the signs at the ends of these lines,
    /// and then `text_ends`: unless it answers that it needs none of them.
    fn text(&mut self, _laid: Laid<'_>, _found: &Found, _own: &Lines, _from: [usize; 2]) -> bool {
        false
    }

    fn text_ends(&mut self) {}

    /// All that a box with lines paints of these by itself was shown.
    fn lines_end(&mut self, _laid: Laid<'_>, _found: &Found, _unit: Unit) {}

    /// The boxes of a span come, each with `block`, or its lines and what is replaced in it, and then `span_ends`: unless it answers that it
    /// needs none of them.
    fn span(&mut self, _: Laid<'_>, _: &Found, _: &Rc<Span>, _is_contents: bool) -> bool {
        false
    }

    fn span_ends(&mut self) {}

    /// The sign at the end of a line that is cut, above its pieces.
    fn ellipsis(&mut self, _laid: Laid<'_>, _found: &Found, _own: &Lines, _line: &Line) {}

    /// An outline, above all else that is in the group and is not positioned: css-ui-4 §3.
    fn outline(&mut self, _laid: Laid<'_>, _of: Ringed, _work: &mut Work) {}
}

#[derive(Clone, Copy)]
pub struct PieceOf<'a> {
    pub own: &'a Lines,
    /// All lines of the box, and the one that it is in.
    pub lines: &'a [Line],
    pub line: usize,
    pub piece: &'a Piece,
}

/// Where what is next is from.
#[derive(Clone)]
struct Row {
    context: Rc<Context>,
    group: u32,
}

impl Row {
    fn group(&self) -> &Group {
        &self.context.groups[self.group as usize]
    }

    fn of_span(span: &Span) -> Row {
        let context = span.context.clone();
        Row { context, group: 0 }
    }
}

/// What is next, one box or one piece of a line at a time.
enum Task {
    Walk(Box<Walk>),
    /// The stacking context of a box ends.
    Leave(Box<Unit>),
    /// And all that belongs to it, with `Order::within` of what is around it.
    ContextEnds(u32),
    /// The blocks of a group from the one to before the other.
    Blocks(Row, Range<usize>),
    Floats(Rc<Context>, u32, usize),
    /// Of a group the box with lines, the line and the piece, and whether some of a text were shown before it: see `Eye::text`.
    Lines(Row, [usize; 3], bool),
    Outlines(Row, usize),
    /// All of a span was shown that `Eye::span` was told of.
    SpanEnds,
    Positioned(Rc<Context>, Range<usize>),
    /// The root, one of the top layer, or one that a drawing has.
    Context(Unit),
    /// All that is in one that a drawing has was gone through.
    Back,
}

/// Goes through a page's boxes in the order in which they are painted, and rests between any two.
pub struct Order {
    pub found: Found,
    /// Those of the walks before, if they are asked for.
    spans: Option<Spans>,
    /// The next one last.
    tasks: Vec<Task>,
    /// What `Eye::context` gave for the innermost context.
    within: u32,
}

/// The box of the root element.
pub fn root(laid: Laid<'_>) -> Option<Unit> {
    let (of, shown) = (laid.boxes.root?, laid.boxes.first_shown);
    let root = laid.layouter.get(laid.run.fragment());
    Some(Unit {
        of,
        fragment: laid.run.fragment(),
        shown,
        at: moved(laid.base, laid.run.corner(laid.contents, root)),
        clip: None,
        decoration: None,
        space: Space::default(),
        within: laid.outside(laid.document()),
        part: None,
    })
}

/// The box of a `foreignObject` of the drawing whose box is `around`, with its corner at a place in a space of its own. None for one that has
/// none.
pub fn drawn(
    laid: Laid<'_>,
    around: Unit,
    r: Ref<Node>,
    (at, space, clip): (Point, Space, Option<u32>),
) -> Option<Unit> {
    let Content::Replaced(_, kids) = laid.content(around.of, around.fragment(laid)) else {
        return None;
    };
    let is_it = |of: &Option<ShownId>| of.is_some_and(|of| of.of == r);
    let shown = &around.shown(laid).kids;
    let kid = shown.iter().position(is_it)?;
    let (_, fragment) = around.fragment(laid).kid_of(kid as u32)?;
    let fragment = fragment.expect("it is no part of any flow");
    let port = [at, laid.layouter.get(fragment).size];
    Some(Unit {
        of: kids[kid],
        fragment,
        shown: shown[kid].expect("it was found"),
        at,
        clip,
        decoration: None,
        space,
        within: Within { port, block: port },
        part: None,
    })
}

impl Order {
    /// Of one box that `drawn` gave.
    pub fn of(unit: Unit) -> Order {
        Order {
            found: Found::default(),
            spans: None,
            tasks: vec![Task::Context(unit)],
            within: 0,
        }
    }

    pub fn new(laid: Laid<'_>) -> Order {
        let mut found = Found::default();
        let mut tasks = Vec::new();
        if let Some(root) = root(laid) {
            if laid.run.away.iter().any(|away| away.is_fixed) {
                found.still(laid);
            }
            // What is fixed stands in the space of the window, which begins behind a bar at its left.
            let start = laid.run.port()[0].map(|side| LayoutUnit::ZERO - side);
            let origin = |away: &Away| match away.is_fixed {
                true => (start, true),
                false => (laid.base, false),
            };
            let around = (None, root.within, None);
            found.hold(laid, root.shown, &laid.run.away, origin, around);
            // css-position-4 §3: each is a stacking context over all before it, in no clip and no space but that of the window. The box that
            // was made second is that of the backdrop.
            let document = laid.document();
            for r in raised::top(laid.mem, document).into_iter().rev() {
                let mut boxes: Vec<_> = found.top.iter().filter(|(of, _)| of.of == r).collect();
                boxes.sort_by_key(|(of, _)| of.part);
                for (shown, of) in boxes {
                    let placed = found.away[shown];
                    tasks.push(Task::Context(Unit {
                        of: *of,
                        fragment: placed.fragment,
                        shown: *shown,
                        at: placed.at,
                        clip: placed.clip,
                        decoration: None,
                        space: Space {
                            transform: placed.transform,
                            group: None,
                        },
                        within: placed.within,
                        part: None,
                    }));
                }
            }
            tasks.push(Task::Context(root));
        }
        Order {
            found,
            spans: None,
            tasks,
            within: 0,
        }
    }

    /// Has the box of a `foreignObject` gone through next, as its drawing meets it.
    pub fn begin_drawn(&mut self, unit: Unit) {
        self.tasks.extend([Task::Back, Task::Context(unit)]);
    }

    /// Has the walk take over spans, or give them back as they are now.
    pub fn exchange(&mut self, spans: &mut Option<Spans>) {
        let own = [&mut self.spans, &mut *spans].into_iter().flatten();
        own.for_each(|own| std::mem::swap(&mut own.decorations, &mut self.found.decorations));
        std::mem::swap(&mut self.spans, spans);
    }

    /// Goes on by one step. Whether there is another.
    pub fn step(&mut self, laid: Laid<'_>, eye: &mut impl Eye, work: &mut Work) -> bool {
        if let Some(task) = self.tasks.pop() {
            work.charge(1);
            self.go(laid, task, eye, work);
        }
        !self.tasks.is_empty()
    }

    fn go(&mut self, laid: Laid<'_>, task: Task, eye: &mut impl Eye, work: &mut Work) {
        match task {
            Task::Walk(mut walk) => {
                let spans = self.spans.as_mut().map(|spans| (spans, self.within));
                match walk.step(laid, &mut self.found, spans) {
                    None => self.tasks.push(Task::Walk(walk)),
                    Some(context) => self.begin(context.into()),
                }
            }
            Task::Leave(unit) => eye.leave(laid, *unit),
            Task::ContextEnds(around) => {
                self.within = around;
                eye.context_ends(laid, &mut self.found);
            }
            Task::Back => eye.back(),
            Task::Blocks(row, mut range) => {
                let Some(block) = range.next() else {
                    return;
                };
                let block = row.group().blocks[block].clone();
                self.tasks.push(Task::Blocks(row, range));
                match block {
                    Block::Own(unit) => eye.block(laid, &self.found, unit),
                    Block::Rules(unit) => eye.rules(laid, unit),
                    Block::Span(span) => {
                        let count = span.context.groups[0].blocks.len();
                        self.span(laid, (&span, false), eye, |row| Task::Blocks(row, 0..count));
                    }
                }
            }
            Task::SpanEnds => eye.span_ends(),
            Task::Context(unit) => self.context(laid, unit, eye),
            Task::Floats(context, group, float) => {
                let floats = &context.groups[group as usize].floats;
                if let Some(of) = floats.get(float).copied() {
                    self.tasks
                        .push(Task::Floats(context.clone(), group, float + 1));
                    self.group(context, of);
                }
            }
            Task::Outlines(row, outline) => {
                let Some(of) = row.group().outlines.get(outline).cloned() else {
                    return;
                };
                self.tasks.push(Task::Outlines(row, outline + 1));
                match of {
                    Outlined::One(of) => eye.outline(laid, of, work),
                    Outlined::Span(span) => {
                        self.tasks.push(Task::Outlines(Row::of_span(&span), 0));
                    }
                }
            }
            Task::Positioned(context, mut range) => {
                let Some(next) = range.next() else {
                    return;
                };
                let (_, of) = context.positioned[next];
                self.tasks.push(Task::Positioned(context.clone(), range));
                match of {
                    Positioned::Group(group) => self.group(context, group),
                    Positioned::Context(unit) => self.context(laid, unit, eye),
                }
            }
            Task::Lines(row, [lines, line, piece], is_open) => {
                let own = match row.group().contents.get(lines) {
                    None => return,
                    Some(Contents::Lines(own)) => own,
                    Some(others) => {
                        let next = Task::Lines(row.clone(), [lines + 1, 0, 0], false);
                        self.tasks.push(next);
                        return match others {
                            Contents::Lines(_) => unreachable!("they were met above"),
                            Contents::Whole(unit) => eye.whole(laid, &self.found, *unit),
                            Contents::Item(item) => self.group(row.context.clone(), *item),
                            Contents::Span(span) => {
                                self.span(laid, (span, true), eye, |row| {
                                    Task::Lines(row, [0; 3], false)
                                });
                            }
                        };
                    }
                };
                let Parts::Lines(all) = &own.unit.fragment(laid).parts else {
                    unreachable!("a box with a text has lines");
                };
                let is_first = [line, piece] == [0; 2] && own.unit.part.is_none();
                // Those of a box that is painted by itself are no more than the box, which Chrome 159 hits last of all.
                let is_apart = || {
                    let of = &row.context;
                    let first = of.groups[0].blocks.first().filter(|_| !of.is_span);
                    let of = |block: &Block| matches!(block, Block::Own(of) if of.shown == own.unit.shown);
                    own.unit.style(laid).position != Position::Static || first.is_some_and(of)
                };
                if is_first && !is_apart() {
                    work.charge(all.len() as u64);
                    all.iter().for_each(|line| eye.line(laid, own.unit, line));
                }
                let next = own.next(all, [line, piece]);
                match (next, is_open) {
                    (Next::Box, true) => eye.text_ends(),
                    (Next::End, true) => eye.text_ends(),
                    (Next::Some, false) => {
                        if eye.text(laid, &self.found, own, [line, piece]) {
                            let end = own.end(all, [line, piece], work);
                            let next = [lines, end[0], end[1]];
                            self.tasks.push(Task::Lines(row, next, false));
                            return;
                        }
                    }
                    _ => {}
                }
                if next == Next::End && own.unit.part.is_none() {
                    eye.lines_end(laid, &self.found, own.unit);
                }
                let is_open = next == Next::Some;
                if let Some((apart, number)) = &own.of {
                    // Those of a part stand in one row.
                    let pieces = &apart.all[*number as usize].pieces;
                    let of = pieces.get(piece).copied();
                    let next = of.map_or([lines + 1, 0, 0], |_| [lines, 0, piece + 1]);
                    self.tasks.push(Task::Lines(row.clone(), next, is_open));
                    if let Some(of) = of {
                        let at = of.map(|of| of as usize);
                        self.piece(laid, (&row, own, all), at, eye, work);
                    } else if own.unit.part.is_none() {
                        work.charge(all.len() as u64 / 16);
                        let cut = all.iter().filter(|line| line.ellipsis.is_some());
                        cut.for_each(|line| eye.ellipsis(laid, &self.found, own, line));
                    }
                    return;
                }
                let next = match all.get(line) {
                    None => [lines + 1, 0, 0],
                    Some(of) if piece >= of.pieces.len() => [lines, line + 1, 0],
                    Some(_) => [lines, line, piece + 1],
                };
                self.tasks.push(Task::Lines(row.clone(), next, is_open));
                match all.get(line) {
                    Some(of) if piece < of.pieces.len() => {
                        self.piece(laid, (&row, own, all), [line, piece], eye, work);
                    }
                    Some(of) if of.ellipsis.is_some() => {
                        eye.ellipsis(laid, &self.found, own, of);
                    }
                    _ => {}
                }
            }
        }
    }

    fn context(&mut self, laid: Laid<'_>, unit: Unit, eye: &mut impl Eye) {
        let Some(number) = eye.context(laid, &mut self.found, unit) else {
            return;
        };
        self.tasks.push(Task::ContextEnds(self.within));
        if number != 0 {
            self.within = number;
        }
        if let Some(unit) = self.enter(laid, unit, eye) {
            self.tasks.push(Task::Leave(Box::new(unit)));
            self.tasks.push(Task::Walk(Box::new(Walk::new(unit))));
        }
    }

    /// Has the boxes of a span come, or the contents of these.
    fn span(
        &mut self,
        laid: Laid<'_>,
        (span, is_contents): (&Rc<Span>, bool),
        eye: &mut impl Eye,
        next: impl FnOnce(Row) -> Task,
    ) {
        if span.size <= Span::LARGEST {
            if eye.span(laid, &self.found, span, is_contents) {
                return;
            }
            self.tasks.push(Task::SpanEnds);
        }
        self.tasks.push(next(Row::of_span(span)));
    }

    fn piece(
        &mut self,
        laid: Laid<'_>,
        (row, own, lines): (&Row, &Lines, &[Line]),
        [line, piece]: [usize; 2],
        eye: &mut impl Eye,
        work: &mut Work,
    ) {
        let whole = &lines[line].pieces[piece];
        let ellipsis = lines[line].ellipsis.as_deref();
        let left = ellipsis.map_or(Some(*whole), |cut| cut.left_of(piece, whole));
        let Some(piece) = &left else {
            return;
        };
        if let Shows::Box(_) | Shows::Away = piece.shows {
            let atomic = own.atomics.iter().find(|(item, _)| *item == piece.item);
            // One that is out of the flow may stand in another column.
            if let Some((_, Atomic::Group(group))) = atomic.copied() {
                self.group(row.context.clone(), group);
            }
            return;
        }
        let of = PieceOf {
            own,
            lines,
            line,
            piece,
        };
        eye.piece(laid, &self.found, of, work);
    }

    /// Appendix E.2: the context's own box, what is below it, its blocks, floats and lines, and what is above.
    fn begin(&mut self, context: Rc<Context>) {
        let below = context.positioned.partition_point(|(level, _)| *level < 0);
        let (blocks, all) = (context.groups[0].blocks.len(), context.positioned.len());
        let row = Row {
            context: context.clone(),
            group: 0,
        };
        self.tasks.extend([
            Task::Positioned(context.clone(), below..all),
            Task::Outlines(row.clone(), 0),
            Task::Lines(row.clone(), [0; 3], false),
            Task::Floats(context.clone(), 0, 0),
            Task::Blocks(row.clone(), 1..blocks),
            Task::Positioned(context, 0..below),
            // An inline box has none.
            Task::Blocks(row, 0..blocks.min(1)),
        ]);
    }

    fn group(&mut self, context: Rc<Context>, group: u32) {
        let row = Row {
            context: context.clone(),
            group,
        };
        let blocks = row.group().blocks.len();
        self.tasks.extend([
            Task::Outlines(row.clone(), 0),
            Task::Lines(row.clone(), [0; 3], false),
            Task::Floats(context, group, 0),
            Task::Blocks(row, 0..blocks),
        ]);
    }

    /// css-transforms-2 §3: a context stands in the space of its own transform. There its box begins at a whole pixel, as
    /// PaintPropertyTreeBuilder has it (CanPropagateSubpixelAccumulation), unless the transform only moves it.
    fn enter(&mut self, laid: Laid<'_>, mut unit: Unit, eye: &mut impl Eye) -> Option<Unit> {
        if unit.part.is_some() {
            return eye.enter(laid, &mut self.found, unit);
        }
        let shown = unit.shown(laid).style.as_deref();
        let style = shown.expect("a box that makes a context has a style");
        let size = unit.fragment(laid).size.map(LayoutUnit::pixels);
        // Where a box of a drawing stands is said by that.
        let is_drawn = unit.style(laid).is_drawn;
        let own = transform::of(style, size).filter(|_| !is_drawn);
        let mut space = unit.space;
        let joins = self.found.joins(laid, unit);
        let scene = space::scene(laid, style, unit.style(laid), size);
        let shares = scene.is_some_and(|scene| scene.shares);
        let is_one_sided = space::is_one_sided(style);
        if own.is_some() || shares || joins && is_one_sided {
            let own = own.unwrap_or(Matrix::IDENTITY);
            let flat = own.flat();
            if !flat.is_shift() {
                unit.at = unit.at.map(LayoutUnit::round);
            }
            let at = unit.at.map(LayoutUnit::pixels);
            let is_deep = joins || shares || is_one_sided && own.shows_back() || !flat.is_even();
            let deep = Deep {
                matrix: own.at([at[0], at[1], 0.0]),
                joins,
                shares,
                is_one_sided,
                of: shares.then(|| unit.shown(laid).of),
            };
            let deep = is_deep.then(|| Box::new(deep));
            space.transform = Some(self.found.moves(space.transform, flat.at(at), deep));
        }
        let mut inner = eye.enter(laid, &mut self.found, Unit { space, ..unit })?;
        if let Some(own) = scene.and_then(|scene| scene.perspective) {
            let [x, y] = inner.at.map(LayoutUnit::pixels);
            // It is that of the plane of the box, which has the same side as before.
            let deep = Deep {
                matrix: own.at([x, y, 0.0]),
                joins: shares,
                shares,
                is_one_sided: shares && is_one_sided,
                of: Some(unit.shown(laid).of),
            };
            let around = inner.space.transform;
            let number = self
                .found
                .moves(around, Flat::IDENTITY, Some(Box::new(deep)));
            inner.space.transform = Some(number);
        }
        Some(inner)
    }
}
