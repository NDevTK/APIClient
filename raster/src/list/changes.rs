//! What differs between two pictures, so that only the tiles are drawn again that show some of it.

use super::{Clip, Group, Item, List, Node, Paint, Picture, Transform, is_near};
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
                || self.fills(group, area)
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
    /// Whether all swatches are.
    swatches: bool,
}

/// Which nodes of a tree are as those of another: each by itself, and all that are around it. A node may stand before its parent.
fn within<T>(
    [all, others]: [&[T]; 2],
    shift: i64,
    parent: impl Fn(&T) -> Node,
    is_alike: impl Fn(&T, &T) -> bool,
) -> Vec<bool> {
    let there = |at: usize| others.get(usize::try_from(at as i64 + shift).ok()?);
    let alone = |at: usize| {
        there(at).is_some_and(|of| {
            let is_one = |own: u32, of: u32| i64::from(own) + shift == i64::from(of);
            both(parent(&all[at]), parent(of), is_one) && is_alike(&all[at], of)
        })
    };
    let mut same: Vec<Option<bool>> = vec![None; all.len()];
    let mut way = Vec::new();
    for at in 0..all.len() {
        let mut next = Some(at);
        let mut is_same = loop {
            let Some(at) = next else {
                break true;
            };
            if let Some(known) = same[at] {
                break known;
            }
            way.push(at);
            next = parent(&all[at]).map(|of| of as usize);
        };
        while let Some(at) = way.pop() {
            is_same = is_same && alone(at);
            same[at] = Some(is_same);
        }
    }
    same.into_iter().map(|of| of == Some(true)).collect()
}

impl Same {
    fn new(own: &List, other: &List, shift: [i64; 3]) -> Same {
        let mut same = Same {
            shift,
            transforms: Vec::new(),
            clips: Vec::new(),
            groups: Vec::new(),
            swatches: own.swatches == other.swatches,
        };
        let all = [&own.transforms[..], &other.transforms];
        same.transforms = within(
            all,
            shift[0],
            |of| of.parent,
            |own, of| {
                let Transform { parent: _, matrix } = own;
                *matrix == of.matrix
            },
        );
        let all = [&own.clips[..], &other.clips];
        same.clips = within(
            all,
            shift[1],
            |of| of.parent,
            |own, of| {
                let Clip {
                    parent: _,
                    transform,
                    shape,
                } = own;
                same.transform(*transform, of.transform) && *shape == of.shape
            },
        );
        let all = [&own.groups[..], &other.groups];
        same.groups = within(
            all,
            shift[2],
            |of| of.parent,
            |own, of| same.is_group(own, of),
        );
        same
    }

    fn is_group(&self, own: &Group, of: &Group) -> bool {
        let Group {
            parent: _,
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
        self.clip(*clip, of.clip)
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
            && (std::ptr::eq(own, of)
                || *mode == of.mode && *shape == of.shape && *paint == of.paint)
            && (self.swatches || !matches!(paint, Paint::Pattern(_)))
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

fn node(own: Node, of: Node, shift: i64, same: &[bool]) -> bool {
    both(own, of, |own, of| {
        i64::from(own) + shift == i64::from(of) && same[own as usize]
    })
}
