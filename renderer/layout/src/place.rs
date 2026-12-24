//! Where the boxes of an element are: cssom-view-1 §6 getClientRects(), found by the way from the root's fragment down to them.

use crate::flow::{Layouter, Run};
use crate::fragment::{Fragment, Parts, Point, Shows};
use crate::store::{BoxId, Contents};
use crate::style::{self, BOTTOM, BoxStyle, LEFT, Outer, RIGHT, TOP};
use crate::tree::{Boxes, Content, Item, Place};
use crate::unit::LayoutUnit;
use renderer_css::style::Style;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, Tree};
use renderer_heap::{Mem, Ref};
use std::sync::Arc;

/// The corner of a box on the page, and its width and height.
pub type Area = [Point; 2];

/// The boxes of a document, laid out.
#[derive(Clone, Copy)]
pub struct Laid<'a> {
    pub mem: &'a Mem,
    pub contents: &'a Contents,
    pub boxes: &'a Boxes,
    pub layouter: &'a Layouter,
    /// The one that laid out these boxes.
    pub run: &'a Run,
    pub style: &'a dyn Fn(Ref<Node>) -> Arc<Style>,
    /// How far what is in an element's box was scrolled, asked of those that scroll.
    pub scrolled: &'a dyn Fn(Ref<Node>) -> Point,
}

/// An element's own box.
#[derive(Clone, Copy)]
pub struct Own<'a> {
    pub area: Area,
    pub style: &'a BoxStyle,
    pub fragment: &'a Fragment,
    /// The content box around it, which percentages are of: its corner from that of the border box, and its size.
    pub around: Area,
}

/// What an element or a text has.
enum Found<'a> {
    Box(Own<'a>),
    Inline(Vec<Area>),
}

impl<'a> Laid<'a> {
    /// The border boxes of an element, one for each line that its inline box goes through, and none where it has no box.
    pub fn areas(self, element: Ref<Node>) -> Vec<Area> {
        let mut all = Vec::new();
        // Those that are next, the first one last.
        let mut open = vec![element];
        while let Some(r) = open.pop() {
            let is_text = self.mem.get(r).is_a(Kind::Text);
            match self.find(r) {
                Some(Found::Inline(_)) if !is_text && !self.has_box(r) => {
                    let start = open.len();
                    open.extend(node::children(self.mem, r));
                    open[start..].reverse();
                }
                Some(Found::Inline(own)) => all.extend(own),
                Some(Found::Box(own)) => all.push(own.area),
                None => {}
            }
        }
        // One without anything in it has a place all the same.
        if all.is_empty()
            && let Some(Found::Inline(own)) = self.find(element)
        {
            return own;
        }
        all
    }

    /// Whether Chrome 159 makes a box for an inline element. One without is where what is in it is.
    fn has_box(self, r: Ref<Node>) -> bool {
        let style = (self.style)(r);
        let mut children =
            node::children(self.mem, r).filter(|r| self.mem.get(*r).is_a(Kind::Element));
        style::shows(&style)
            || children.any(|child| {
                let own = (self.style)(child);
                match self.find(child) {
                    Some(Found::Inline(_)) => style::asks_around(&own, &style),
                    Some(Found::Box(..)) => BoxStyle::of(&own).outer == Outer::Inline,
                    None => false,
                }
            })
    }

    /// An element's box, unless it has none or lies in lines as the text around it does.
    pub fn own(self, element: Ref<Node>) -> Option<Own<'a>> {
        match self.find(element)? {
            Found::Box(own) => Some(own),
            Found::Inline(_) => None,
        }
    }

    /// Whether the element has a box, be it one in lines.
    pub fn is_shown(self, element: Ref<Node>) -> bool {
        self.boxes.places.get(element).is_some()
    }

    fn find(self, r: Ref<Node>) -> Option<Found<'a>> {
        let get = |r: &Ref<Node>| self.boxes.places.get(*r).copied();
        // From its own out to that of the root, which is in none.
        let mut way: Vec<Place> =
            std::iter::successors(Some(get(&r)?), |place| get(&place.of)).collect();
        way.pop();
        let root = self.layouter.get(self.run.fragment());
        let corner = self.run.corner(self.contents, root);
        let mut stand = Stand {
            id: self.boxes.root?,
            fragment: root,
            at: corner,
            around: [Point::default(), self.run.room()],
        };
        for (left, place) in way.iter().enumerate().rev() {
            if let Some(kid) = place.at {
                let (Parts::Blocks(kids), Content::Blocks(ids) | Content::Flex(ids)) =
                    (&stand.fragment.parts, &self.contents.get(stand.id).content)
                else {
                    unreachable!("a child is among blocks");
                };
                let (by, into) = &kids[kid as usize];
                let into = self.layouter.get(*into);
                stand = self.go(stand, place.of, (ids[kid as usize], into), *by);
            }
            let Some((first, last)) = place.items else {
                continue;
            };
            let (Parts::Lines(lines), Content::Lines(inline)) =
                (&stand.fragment.parts, &self.contents.get(stand.id).content)
            else {
                unreachable!("an item is of lines");
            };
            let pieces = lines.iter().flat_map(|line| &line.pieces);
            let mut pieces = pieces
                .filter(|piece| (first..last).contains(&piece.item))
                .peekable();
            let piece = pieces.peek()?;
            if let Shows::Box(into) = &piece.shows {
                let (Item::Atomic(kid) | Item::Aside(kid) | Item::Block(kid)) =
                    &inline.items[first as usize]
                else {
                    unreachable!("only a box is shown as one");
                };
                stand = self.go(stand, place.of, (*kid, self.layouter.get(*into)), piece.at);
                continue;
            }
            assert_eq!(
                left, 0,
                "what is in an inline box is of the box around its lines"
            );
            let origin = self.origin(&stand, place.of);
            let areas = pieces.map(|piece| [moved(origin, piece.at), piece.size]);
            return Some(Found::Inline(areas.collect()));
        }
        Some(Found::Box(Own {
            area: [stand.at, stand.fragment.size],
            style: &self.contents.get(stand.id).style,
            fragment: stand.fragment,
            around: stand.around,
        }))
    }

    /// Where the parts of a box of the element are from.
    fn origin(self, stand: &Stand<'_>, of: Ref<Node>) -> Point {
        let by = match self.contents.get(stand.id).style.scrolls() {
            true => (self.scrolled)(of),
            false => return stand.at,
        };
        [0, 1].map(|axis: usize| stand.at[axis] - by[axis])
    }

    /// From a box of the element to one in it.
    fn go(
        self,
        from: Stand<'a>,
        of: Ref<Node>,
        (id, fragment): (BoxId, &'a Fragment),
        by: Point,
    ) -> Stand<'a> {
        let (style, own) = (&self.contents.get(from.id).style, from.fragment);
        let start = [LEFT, TOP].map(|side| style.border[side] + own.padding[side]);
        let end = [RIGHT, BOTTOM].map(|side| style.border[side] + own.padding[side]);
        let room = |axis: usize| own.size[axis] - start[axis] - end[axis] - own.bars[axis];
        Stand {
            id,
            fragment,
            at: moved(self.origin(&from, of), by),
            around: [start, [room(0), room(1)].map(LayoutUnit::or_zero)],
        }
    }
}

/// A box on the way from the root.
#[derive(Clone, Copy)]
struct Stand<'a> {
    id: BoxId,
    fragment: &'a Fragment,
    at: Point,
    /// As in `Own`.
    around: Area,
}

fn moved(at: Point, by: Point) -> Point {
    [at[0] + by[0], at[1] + by[1]]
}
