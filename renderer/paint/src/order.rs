//! CSS 2 Appendix E Elaborate description of Stacking Contexts: in which order the boxes of a stacking context are painted.
//!
//! One walk over the boxes of a context gives its groups. A group is what is painted without anything between: the context's own blocks,
//! or a box that is painted as if it made a context, with what is positioned in it left to the real one. A context among them is walked
//! when its turn comes, so a page is walked once, and no walk is deeper in this machine's own stack than another.

use crate::style::{is_decorated, is_out, stacks};
use renderer_layout::fragment::{Fragment, FragmentId, Parts, Point, Shows};
use renderer_layout::place::Laid;
use renderer_layout::store::BoxId;
use renderer_layout::style::{BoxStyle, Overflow, Position};
use renderer_layout::tree::{Content, Inline, Item, Shown};

/// A box at its place on the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Unit {
    pub of: BoxId,
    pub fragment: FragmentId,
    /// Its number in `Boxes::shown`.
    pub shown: u32,
    pub at: Point,
    /// The clip that it is painted in, by its number among those of the picture.
    pub clip: Option<u32>,
    /// The innermost decoration of its text, by its number likewise.
    pub decoration: Option<u32>,
    pub space: Space,
}

/// The transform and the group of the picture's list that a stacking context is painted in.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Space {
    pub transform: Option<u32>,
    pub group: Option<u32>,
}

/// css-text-decor-3 §2.1: a box whose `text-decoration` is drawn along the texts in it, and the decoration around it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Decoration {
    pub parent: Option<u32>,
    /// The box's number in `Boxes::shown`.
    pub shown: u32,
}

/// What the walks over a page's contexts find that stands apart from the boxes.
#[derive(Default, Debug)]
pub struct Found {
    pub clips: Vec<Clip>,
    pub decorations: Vec<Decoration>,
}

/// The box that leaves of what is in it only what is inside of its borders, in the clip around it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Clip {
    pub parent: Option<u32>,
    pub of: Unit,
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
    pub decorations: Vec<Option<u32>>,
}

#[derive(Default, Debug)]
pub struct Group {
    /// The boxes whose backgrounds are painted, in the order of the tree, the group's own box first.
    pub blocks: Vec<Unit>,
    /// The groups of what floats.
    pub floats: Vec<u32>,
    pub contents: Vec<Contents>,
}

/// What stands before the blocks and floats.
#[derive(Debug)]
pub enum Contents {
    Lines(Lines),
    /// The group of an item of a flex container, which is painted as one in a line is: css-flexbox-1 §4.3 Flex Item Z-Ordering.
    Item(u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Positioned {
    /// One that makes no context: what is positioned in it is of the context around it.
    Group(u32),
    Context(Unit),
}

/// A stacking context.
#[derive(Default, Debug)]
pub struct Context {
    /// The first is that of its own box.
    pub groups: Vec<Group>,
    /// With the level of each, in the order of the levels and then of the tree.
    pub positioned: Vec<(i32, Positioned)>,
}

/// The walk over one context.
pub struct Walk {
    context: Context,
    /// The boxes that are next, the first one last.
    open: Vec<(Unit, Of)>,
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
}

impl Unit {
    pub fn fragment(self, laid: Laid<'_>) -> &Fragment {
        laid.layouter.get(self.fragment)
    }

    pub fn shown(self, laid: Laid<'_>) -> &Shown {
        &laid.boxes.shown[self.shown as usize]
    }

    pub fn style(self, laid: Laid<'_>) -> &BoxStyle {
        &laid.contents.get(self.of).style
    }

    pub fn inline(self, laid: Laid<'_>) -> &Inline {
        match &laid.contents.get(self.of).content {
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
            positioned: Vec::new(),
        };
        Walk {
            context,
            open: vec![(root, Of::Own(0))],
        }
    }

    /// Goes on by one box. Ready with the context once there is none.
    pub fn step(&mut self, laid: Laid<'_>, found: &mut Found) -> Option<Context> {
        let Some((unit, of)) = self.open.pop() else {
            let mut context = std::mem::take(&mut self.context);
            context.positioned.sort_by_key(|(level, _)| *level);
            return Some(context);
        };
        let group = self.group(laid, unit, of)?;
        self.context.groups[group as usize].blocks.push(unit);
        let (style, fragment) = (unit.style(laid), unit.fragment(laid));
        let clip = match style.overflow {
            [Overflow::Visible, Overflow::Visible] => unit.clip,
            _ => {
                let parent = unit.clip;
                found.clips.push(Clip { parent, of: unit });
                Some(found.clips.len() as u32 - 1)
            }
        };
        let decoration = found.decorate(laid, unit.decoration, unit.shown);
        let kids = &unit.shown(laid).kids;
        // cssom-view-1 §4 "scrolled": what is in it stands so much higher and more to the left.
        let by = match style.scrolls() {
            true => (laid.scrolled)(unit.shown(laid).of),
            false => Point::default(),
        };
        let origin = [0, 1].map(|axis: usize| unit.at[axis] - by[axis]);
        let inside = |of: BoxId, fragment: FragmentId, kid: usize, by: Point| Unit {
            of,
            fragment,
            shown: kids[kid].expect("a box says what it shows"),
            at: moved(origin, by),
            clip,
            decoration: None,
            space: unit.space,
        };
        match (&laid.contents.get(unit.of).content, &fragment.parts) {
            (Content::Blocks(boxes), Parts::Blocks(parts)) => {
                debug_assert_eq!(boxes.len(), parts.len(), "each box has its fragment");
                let start = self.open.len();
                let kids = boxes.iter().zip(parts).enumerate();
                self.open.extend(kids.map(|(kid, (of, (by, fragment)))| {
                    let kid = inside(*of, *fragment, kid, *by);
                    let style = kid.style(laid);
                    // Not to what floats or is out of the flow.
                    let is_in_flow = !style.is_floating() && !style.is_out_of_flow();
                    let decoration = decoration.filter(|_| is_in_flow);
                    (Unit { decoration, ..kid }, Of::Child(group))
                }));
                self.open[start..].reverse();
            }
            (Content::Flex(boxes), Parts::Blocks(parts)) => {
                debug_assert_eq!(boxes.len(), parts.len(), "each item has its fragment");
                let start = self.open.len();
                let kids = boxes.iter().zip(parts).enumerate();
                self.open.extend(kids.map(|(kid, (of, (by, fragment)))| {
                    let kid = inside(*of, *fragment, kid, *by);
                    let is_in_flow = !kid.style(laid).is_out_of_flow();
                    let decoration = decoration.filter(|_| is_in_flow);
                    (Unit { decoration, ..kid }, Of::Flexed(group))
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
                let of_group = &mut self.context.groups[group as usize].contents;
                let own = of_group.len() as u32;
                of_group.push(Contents::Lines(Lines {
                    unit: Unit {
                        at: origin,
                        clip,
                        decoration,
                        ..unit
                    },
                    atomics: Vec::new(),
                    decorations: found.decorate_items(laid, inline, kids, decoration),
                }));
                let start = self.open.len();
                for piece in lines.iter().flat_map(|line| &line.pieces) {
                    let Shows::Box(fragment) = piece.shows else {
                        continue;
                    };
                    let item = &inline.items[piece.item as usize];
                    let (Item::Atomic(of) | Item::Aside(of) | Item::Block(of)) = item else {
                        unreachable!("a box in a line is of an item that is one");
                    };
                    let kid = inside(*of, fragment, piece.item as usize, piece.at);
                    self.open.push((kid, Of::Item(group, own, piece.item)));
                }
                self.open[start..].reverse();
            }
            // One without anything in it, or a picture.
            _ => {}
        }
        None
    }

    /// The group that a box is painted in, or none where it makes a context.
    fn group(&mut self, laid: Laid<'_>, unit: Unit, of: Of) -> Option<u32> {
        let (Of::Own(group) | Of::Child(group) | Of::Item(group, ..) | Of::Flexed(group)) = of;
        if matches!(of, Of::Own(_)) {
            return Some(group);
        }
        let position = unit.style(laid).position;
        let style = unit.shown(laid).style.as_deref();
        let is_positioned = position != Position::Static;
        // css-flexbox-1 §4.3 Flex Item Z-Ordering: a `z-index` applies to an item that is not positioned as well.
        let has_level = is_positioned || matches!(of, Of::Flexed(_));
        let level = style.and_then(|style| stacks(style, has_level, is_out(position)));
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

impl Found {
    /// The decoration of the texts in a box: one of its own, or that around it.
    fn decorate(&mut self, laid: Laid<'_>, around: Option<u32>, shown: u32) -> Option<u32> {
        let style = &laid.boxes.shown[shown as usize].style;
        if !style.as_deref().is_some_and(is_decorated) {
            return around;
        }
        self.decorations.push(Decoration {
            parent: around,
            shown,
        });
        Some(self.decorations.len() as u32 - 1)
    }

    fn decorate_items(
        &mut self,
        laid: Laid<'_>,
        inline: &Inline,
        kids: &[Option<u32>],
        around: Option<u32>,
    ) -> Vec<Option<u32>> {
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
