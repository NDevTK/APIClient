//! What differs between two pictures, so that only the tiles are drawn again that show some of it.

use super::{
    Clip, Group, Item, List, Node, Paint, Picture, Place, Run, Transform, is_near, near_to,
};
use crate::filter::{Backdrop, Filters};
use crate::path::Area;
use std::ops::{Deref, Range};

/// Runs of one picture and of another, and what of each the other has not in the same place of the order.
pub struct Changes([(Range<usize>, Vec<Changed>); 2]);

/// Some items of a run.
struct Changed {
    run: usize,
    items: Vec<usize>,
}

impl<L: Deref<Target = List>> Picture<L> {
    /// What of some runs is not as some of another picture are.
    pub fn changes(
        &self,
        runs: &Range<usize>,
        (other, others): (&Picture<L>, &Range<usize>),
    ) -> Changes {
        let [own, of] = differ((&*self.list, runs), (&*other.list, others));
        Changes([(runs.clone(), own), (others.clone(), of)])
    }

    /// The same for what is below a group with a backdrop, or none where that makes something else of it.
    pub fn changes_below(
        &self,
        (group, runs): (u32, &Range<usize>),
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
        let ends = [runs.start..own.first, others.start..behind.first];
        let [mine, theirs] = differ((&*self.list, &ends[0]), (&*other.list, &ends[1]));
        let [first, second] = ends.map(|of| of.start..of.end + 1);
        Some(Changes([(first, mine), (second, theirs)]))
    }

    /// Whether any of it may show in an area.
    pub fn is_changed(&self, other: &Picture<L>, changes: &Changes, area: Area) -> bool {
        self.changed_part(other, changes, area).is_some()
    }

    /// The part of an area that all of it lies in which may show there, or none where nothing does: beside that the two are the same.
    pub fn changed_part(&self, other: &Picture<L>, changes: &Changes, area: Area) -> Option<Area> {
        if self.area != other.area {
            return Some(area);
        }
        let Changes([own, of]) = changes;
        let parts = [self.shows(own, area), other.shows(of, area)];
        parts.into_iter().flatten().reduce(Area::with)
    }

    fn shows(&self, (runs, changed): &(Range<usize>, Vec<Changed>), area: Area) -> Option<Area> {
        if changed.is_empty() {
            return None;
        }
        let firsts = self.backdrops.iter().flatten().map(|of| of.first);
        let last = firsts.filter(|first| runs.contains(first)).max();
        let wide = self.drawn_for(runs, area);
        let mut all: Option<Area> = None;
        for Changed { run: at, items } in changed {
            let Run { place, part } = &self.list.runs[*at];
            let group = place.group;
            // What is below a backdrop shows beside itself, and what goes through a filter.
            let is_below = last.is_some_and(|last| *at < last);
            let seen = if is_below { wide } else { area };
            let has_filter = |of: u32| self.filters.get(of as usize).is_some_and(Option::is_some);
            let is_plain = !is_below && !self.list.chain(group).any(has_filter);
            let mut behind = self.list.chain(group).filter_map(|of| self.behind(of));
            if self.fills(group, seen) || behind.any(|of| !of.bounds.meet(seen).is_empty()) {
                return Some(area);
            }
            // A mask changes all that its group is laid on.
            let is_wide = |at: &u32| self.list.groups[*at as usize].mode.reaches_outside();
            if let Some(mask) = self.list.chain(group).filter(is_wide).last() {
                let around = self.list.groups[mask as usize].parent;
                match around.and_then(|around| self.extents[around as usize]) {
                    Some(own) if !is_near(own, self.needed(around, seen)) => {}
                    Some(own) if is_plain => {
                        let own = near_to(own).meet(area);
                        all = Some(all.map_or(own, |all| all.with(own)));
                    }
                    _ => return Some(area),
                }
                continue;
            }
            let needed = self.needed(group, seen);
            if self.bounds[*at].is_some_and(|own| !is_near(own, needed)) {
                continue;
            }
            let matrix = self.list.matrix(place.transform);
            for item in items {
                match part.bounds(*item, &matrix) {
                    Some(own) if !is_near(own, needed) => {}
                    Some(own) if is_plain => {
                        let own = near_to(own).meet(area);
                        all = Some(all.map_or(own, |all| all.with(own)));
                    }
                    _ => return Some(area),
                }
            }
        }
        all.filter(|all| !all.is_empty())
    }
}

/// What of the runs of each list the other has not.
fn differ(
    (own, runs): (&List, &Range<usize>),
    (other, others): (&List, &Range<usize>),
) -> [Vec<Changed>; 2] {
    let sizes = [own, other].map(|of| [of.transforms.len(), of.clips.len(), of.groups.len()]);
    let begins = Same::new(own, other, [0; 3]);
    let is_same = |of: &Same, one: usize, two: usize| of.run(&own.runs[one], &other.runs[two]);
    let whole = |list: &List, run: usize| Changed {
        run,
        items: (0..list.runs[run].part.len()).collect(),
    };
    if sizes[0] == sizes[1] && runs.len() == others.len() {
        let mut all = [Vec::new(), Vec::new()];
        for (one, two) in runs.clone().zip(others.clone()) {
            let [first, second] = [&own.runs[one], &other.runs[two]];
            if begins.run(first, second) {
                continue;
            }
            let of = match begins.place(first.place, second.place) {
                true => begins.items(&first.part, &second.part),
                false => [whole(own, one), whole(other, two)].map(|of| of.items),
            };
            for ((all, run), items) in all.iter_mut().zip([one, two]).zip(of) {
                all.push(Changed { run, items });
            }
        }
        return all;
    }
    let shift = std::array::from_fn(|at| sizes[1][at] as i64 - sizes[0][at] as i64);
    let ends = Same::new(own, other, shift);
    let of = [runs, others].map(Range::clone);
    let [one, two] = apart(
        of,
        |one, two| is_same(&begins, one, two),
        |one, two| is_same(&ends, one, two),
    );
    [
        one.map(|run| whole(own, run)).collect(),
        two.map(|run| whole(other, run)).collect(),
    ]
}

/// What is left of two rows without what both begin and both end with.
fn apart(
    all: [Range<usize>; 2],
    begins: impl Fn(usize, usize) -> bool,
    ends: impl Fn(usize, usize) -> bool,
) -> [Range<usize>; 2] {
    let [one, two] = all.clone();
    let first = one
        .zip(two)
        .take_while(|(one, two)| begins(*one, *two))
        .count();
    let rest = all.map(|of| of.start + first..of.end);
    let pairs = rest[0].clone().rev().zip(rest[1].clone().rev());
    let last = pairs.take_while(|(one, two)| ends(*one, *two)).count();
    rest.map(|of| of.start..of.end - last)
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

    fn run(&self, own: &Run, of: &Run) -> bool {
        self.place(own.place, of.place)
            && own.is_drawn_as(of)
            && (self.swatches || !own.part.names_swatches())
    }

    fn place(&self, own: Place, of: Place) -> bool {
        self.transform(own.transform, of.transform)
            && self.clip(own.clip, of.clip)
            && self.group(own.group, of.group)
    }

    /// The items of each of two parts in one place that the other has not.
    fn items(&self, own: &[Item], of: &[Item]) -> [Vec<usize>; 2] {
        let is_same = |one: usize, two: usize| {
            own[one] == of[two] && (self.swatches || !matches!(own[one].paint, Paint::Pattern(_)))
        };
        if own.len() == of.len() {
            let others: Vec<usize> = (0..own.len()).filter(|at| !is_same(*at, *at)).collect();
            return [others.clone(), others];
        }
        apart([0..own.len(), 0..of.len()], is_same, is_same).map(Iterator::collect)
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

pub fn zdiffer(
    a: (&List, &Range<usize>),
    b: (&List, &Range<usize>),
) -> [(usize, Vec<(usize, usize)>); 2] {
    differ(a, b).map(|all| {
        (
            all.len(),
            all.iter()
                .take(6)
                .map(|of| (of.run, of.items.len()))
                .collect(),
        )
    })
}
