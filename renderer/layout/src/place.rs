//! Where the boxes of an element are: cssom-view-1 §6 getClientRects(), found by the way from the root's fragment down to them.

use crate::flow::Layouter;
use crate::fragment::{Fragment, FragmentId, Parts, Point, Shows};
use crate::store::Contents;
use crate::style::{self, BoxStyle, Outer};
use crate::tree::{Boxes, Place};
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
    pub root: FragmentId,
    pub style: &'a dyn Fn(Ref<Node>) -> Arc<Style>,
}

/// What an element or a text has.
enum Own<'a> {
    Box(Area, &'a Fragment),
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
            match self.own(r) {
                Some(Own::Inline(_)) if !is_text && !self.has_box(r) => {
                    let start = open.len();
                    open.extend(node::children(self.mem, r));
                    open[start..].reverse();
                }
                Some(Own::Inline(own)) => all.extend(own),
                Some(Own::Box(area, _)) => all.push(area),
                None => {}
            }
        }
        // One without anything in it has a place all the same.
        if all.is_empty()
            && let Some(Own::Inline(own)) = self.own(element)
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
                match self.own(child) {
                    Some(Own::Inline(_)) => style::asks_around(&own, &style),
                    Some(Own::Box(..)) => BoxStyle::of(&own).outer == Outer::Inline,
                    None => false,
                }
            })
    }

    /// The fragment of an element's box and where it is, unless it has none or lies in lines.
    pub fn fragment(self, element: Ref<Node>) -> Option<(Area, &'a Fragment)> {
        match self.own(element)? {
            Own::Box(area, fragment) => Some((area, fragment)),
            Own::Inline(_) => None,
        }
    }

    fn own(self, r: Ref<Node>) -> Option<Own<'a>> {
        let get = |r: &Ref<Node>| self.boxes.places.get(*r).copied();
        // From its own out to that of the root, which is in none.
        let mut way: Vec<Place> =
            std::iter::successors(Some(get(&r)?), |place| get(&place.of)).collect();
        way.pop();
        let mut at = self.corner();
        let mut fragment: &Fragment = self.layouter.get(self.root);
        for (left, place) in way.iter().enumerate().rev() {
            if let Some(kid) = place.at {
                let Parts::Blocks(kids) = &fragment.parts else {
                    unreachable!("a child is among blocks");
                };
                let (by, kid) = &kids[kid as usize];
                at = moved(at, *by);
                fragment = self.layouter.get(*kid);
            }
            let Some((first, last)) = place.items else {
                continue;
            };
            let Parts::Lines(lines) = &fragment.parts else {
                unreachable!("an item is of lines");
            };
            let pieces = lines.iter().flat_map(|line| &line.pieces);
            let mut pieces = pieces
                .filter(|piece| (first..last).contains(&piece.item))
                .peekable();
            match pieces.peek()?.shows {
                Shows::Box(ref kid) => {
                    at = moved(at, pieces.peek()?.at);
                    fragment = self.layouter.get(*kid);
                }
                _ => {
                    assert_eq!(
                        left, 0,
                        "what is in an inline box is of the box around its lines"
                    );
                    let areas = pieces.map(|piece| [moved(at, piece.at), piece.size]);
                    return Some(Own::Inline(areas.collect()));
                }
            }
        }
        Some(Own::Box([at, fragment.size], fragment))
    }

    /// The root's own margins keep it off the window's edge.
    fn corner(self) -> Point {
        let style = self.boxes.root.map(|root| &self.contents.get(root).style);
        let left = style.and_then(|style| style.margin[crate::style::LEFT].as_ref());
        let left = left.map_or(LayoutUnit::ZERO, |left| left.get(LayoutUnit::ZERO));
        [left, self.layouter.get(self.root).before.sum()]
    }
}

fn moved(at: Point, by: Point) -> Point {
    [at[0] + by[0], at[1] + by[1]]
}
