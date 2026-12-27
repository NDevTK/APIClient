//! What differs between two pictures, so that only the tiles are drawn again that show some of it.

use super::{Clip, Group, Item, List, Node, Picture, Transform, is_near};
use crate::filter::{Backdrop, Filters};
use crate::path::Area;
use std::ops::{Deref, Range};

/// Items of one picture and of another, and those of each that the other has not in the same place of the order.
pub struct Changes([(Range<usize>, Vec<usize>); 2]);

impl<L: Deref<Target = List>> Picture<L> {
    /// What of some items is not as some of another picture are.
    pub fn changes(
        &self,
        items: &Range<usize>,
        (other, others): (&Picture<L>, &Range<usize>),
    ) -> Changes {
        let [own, of] = differ((&*self.list, items), (&*other.list, others));
        Changes([(items.clone(), own), (others.clone(), of)])
    }

    /// The same for what is below a group with a backdrop, or none where that makes something else of it.
    pub fn changes_below(
        &self,
        (group, items): (u32, &Range<usize>),
        (other, of, others): (&Picture<L>, u32, &Range<usize>),
    ) -> Option<Changes> {
        let [own, behind] = [self.behind(group)?, other.behind(of)?];
        let [one, two] = [
            &self.list.groups[group as usize],
            &other.list.groups[of as usize],
        ]
        .map(|group| {
            let backdrop = group.backdrop.as_ref();
            let backdrop = backdrop.map(|of| (&of.shape, &of.filters.steps));
            (backdrop, group.begins_below)
        });
        if one != two || own.matrix != behind.matrix || own.bounds != behind.bounds {
            return None;
        }
        // With the first of the group, by which its backdrop counts.
        let ends = [items.start..own.first, others.start..behind.first];
        let [mine, theirs] = differ((&*self.list, &ends[0]), (&*other.list, &ends[1]));
        let [first, second] = ends.map(|of| of.start..of.end + 1);
        Some(Changes([(first, mine), (second, theirs)]))
    }

    /// Whether any of it may show in an area.
    pub fn is_changed(&self, other: &Picture<L>, changes: &Changes, area: Area) -> bool {
        let Changes([own, of]) = changes;
        self.area != other.area || self.shows(own, area) || other.shows(of, area)
    }

    fn shows(&self, (items, changed): &(Range<usize>, Vec<usize>), area: Area) -> bool {
        if changed.is_empty() {
            return false;
        }
        let firsts = self.backdrops.iter().flatten().map(|of| of.first);
        let last = firsts.filter(|first| items.contains(first)).max();
        let wide = self.drawn_for(items, area);
        changed.iter().any(|&at| {
            let group = self.list.items[at].group;
            // What is below a backdrop shows beside itself.
            let area = match last {
                Some(last) if at < last => wide,
                _ => area,
            };
            let is_in = |bounds| is_near(bounds, self.needed(group, area));
            let mut behind = self.list.chain(group).filter_map(|of| self.behind(of));
            self.bounds[at].is_none_or(is_in)
                || self.list.reaches_outside(group)
                || behind.any(|of| !of.bounds.meet(area).is_empty())
        })
    }
}

/// The items of each list that the other has not.
fn differ(
    (own, items): (&List, &Range<usize>),
    (other, others): (&List, &Range<usize>),
) -> [Vec<usize>; 2] {
    let sizes = [own, other].map(|of| [of.transforms.len(), of.clips.len(), of.groups.len()]);
    let begins = Same::new(own, other, [0; 3]);
    if sizes[0] == sizes[1] && items.len() == others.len() {
        let pairs = items.clone().zip(others.clone());
        return pairs
            .filter(|(one, two)| !begins.item(&own.items[*one], &other.items[*two]))
            .unzip::<_, _, Vec<_>, Vec<_>>()
            .into();
    }
    let pairs = items.clone().zip(others.clone());
    let as_before =
        |of: &Same, (one, two): (usize, usize)| of.item(&own.items[one], &other.items[two]);
    let first = pairs.take_while(|pair| as_before(&begins, *pair)).count();
    let shift = std::array::from_fn(|at| sizes[1][at] as i64 - sizes[0][at] as i64);
    let ends = Same::new(own, other, shift);
    let rest = [items, others].map(|of| of.start + first..of.end);
    let pairs = rest[0].clone().rev().zip(rest[1].clone().rev());
    let last = pairs.take_while(|pair| as_before(&ends, *pair)).count();
    rest.map(|of| (of.start..of.end - last).collect())
}

/// Which nodes of a list are as those of another that stand so many places further there: transforms, clips and groups.
struct Same {
    shift: [i64; 3],
    transforms: Vec<bool>,
    clips: Vec<bool>,
    groups: Vec<bool>,
}

impl Same {
    fn new(own: &List, other: &List, shift: [i64; 3]) -> Same {
        fn there<T>(all: &[T], at: usize, shift: i64) -> Option<&T> {
            all.get(usize::try_from(at as i64 + shift).ok()?)
        }
        let mut same = Same {
            shift,
            transforms: Vec::with_capacity(own.transforms.len()),
            clips: Vec::with_capacity(own.clips.len()),
            groups: Vec::with_capacity(own.groups.len()),
        };
        for (at, Transform { parent, matrix }) in own.transforms.iter().enumerate() {
            let is_same = there(&other.transforms, at, shift[0])
                .is_some_and(|of| same.transform(*parent, of.parent) && *matrix == of.matrix);
            same.transforms.push(is_same);
        }
        for (at, own) in own.clips.iter().enumerate() {
            let Clip {
                parent,
                transform,
                shape,
            } = own;
            let is_same = there(&other.clips, at, shift[1]).is_some_and(|of| {
                same.clip(*parent, of.parent)
                    && same.transform(*transform, of.transform)
                    && *shape == of.shape
            });
            same.clips.push(is_same);
        }
        for (at, own) in own.groups.iter().enumerate() {
            let is_same =
                there(&other.groups, at, shift[2]).is_some_and(|of| same.is_group(own, of));
            same.groups.push(is_same);
        }
        same
    }

    fn is_group(&self, own: &Group, of: &Group) -> bool {
        let Group {
            parent,
            opacity,
            begins_below,
            mode,
            clip,
            is_light,
            filters,
            backdrop,
        } = own;
        let filtered = |own: &Filters, of: &Filters| {
            let Filters { transform, steps } = own;
            self.transform(*transform, of.transform) && *steps == of.steps
        };
        self.group(*parent, of.parent)
            && self.clip(*clip, of.clip)
            && (*opacity, *begins_below, *mode, *is_light)
                == (of.opacity, of.begins_below, of.mode, of.is_light)
            && both(filters.as_deref(), of.filters.as_deref(), filtered)
            && both(backdrop.as_deref(), of.backdrop.as_deref(), |own, of| {
                let Backdrop { filters, shape } = own;
                filtered(filters, &of.filters) && *shape == of.shape
            })
    }

    fn item(&self, own: &Item, of: &Item) -> bool {
        let Item {
            transform,
            clip,
            group,
            shape,
            paint,
            mode,
        } = own;
        self.transform(*transform, of.transform)
            && self.clip(*clip, of.clip)
            && self.group(*group, of.group)
            && *mode == of.mode
            && *shape == of.shape
            && *paint == of.paint
    }

    fn transform(&self, own: Node, of: Node) -> bool {
        node(own, of, self.shift[0], &self.transforms)
    }

    fn clip(&self, own: Node, of: Node) -> bool {
        node(own, of, self.shift[1], &self.clips)
    }

    fn group(&self, own: Node, of: Node) -> bool {
        node(own, of, self.shift[2], &self.groups)
    }
}

fn both<T>(own: Option<T>, of: Option<T>, is_same: impl FnOnce(T, T) -> bool) -> bool {
    match (own, of) {
        (None, None) => true,
        (Some(own), Some(of)) => is_same(own, of),
        _ => false,
    }
}

/// One whose parent stands behind it in its list is taken for another, since that was not compared yet: more is drawn again than has to be.
fn node(own: Node, of: Node, shift: i64, same: &[bool]) -> bool {
    both(own, of, |own, of| {
        i64::from(own) + shift == i64::from(of) && same.get(own as usize) == Some(&true)
    })
}
