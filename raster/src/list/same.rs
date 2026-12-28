//! Which runs of two lists are the same, wherever each stands in its own: what a page has more or less of somewhere leaves the others as they
//! were, though the numbers of their transforms, clips and groups are others.

use super::changes::{Changed, Others};
use super::{Clip, Filters, Group, Item, List, Node, Paint, Place, Transform};
use crate::filter::Backdrop;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

/// A number for each node of two lists: those that are alike, with all that is around them, have the same.
struct Classes([Vec<u32>; 2]);

/// The nodes that have a number already, each by its list and its place there: by the number of what is around them, and by a part of what they
/// say, by which few that are not alike are found together.
type Known = HashMap<(Option<u32>, u64), Vec<(u32, [usize; 2])>>;

impl Classes {
    /// `says`: what of a node goes into its key. A node may stand before its parent.
    fn new<T>(
        all: [&[T]; 2],
        parent: impl Fn(&T) -> Node,
        says: impl Fn(usize, &T, &mut DefaultHasher),
        is_alike: impl Fn([(usize, &T); 2]) -> bool,
    ) -> Classes {
        let mut known = Known::new();
        let mut next = 0;
        let mut classes = all.map(|of| vec![None; of.len()]);
        let mut way = Vec::new();
        for (list, nodes) in all.iter().enumerate() {
            for at in 0..nodes.len() {
                let mut above = Some(at);
                let mut around = loop {
                    let Some(at) = above else {
                        break None;
                    };
                    if let Some(own) = classes[list][at] {
                        break Some(own);
                    }
                    way.push(at);
                    above = parent(&nodes[at]).map(|of| of as usize);
                };
                while let Some(at) = way.pop() {
                    let node = &nodes[at];
                    let mut hash = DefaultHasher::new();
                    says(list, node, &mut hash);
                    let same = known.entry((around, hash.finish())).or_default();
                    let is_it = |(_, [of, at]): &&(u32, [usize; 2])| {
                        is_alike([(list, node), (*of, &all[*of][*at])])
                    };
                    let class = same.iter().find(is_it).map(|(class, _)| *class);
                    let class = class.unwrap_or_else(|| {
                        same.push((next, [list, at]));
                        next += 1;
                        next - 1
                    });
                    classes[list][at] = Some(class);
                    around = Some(class);
                }
            }
        }
        Classes(classes.map(|of| {
            let all = of.into_iter();
            all.map(|class| class.expect("each has one by now"))
                .collect()
        }))
    }

    fn of(&self, list: usize, node: Node) -> Option<u32> {
        node.map(|at| self.0[list][at as usize])
    }
}

/// What two lists have, and which of it is the same.
pub(super) struct Same<'l> {
    lists: [&'l List; 2],
    transforms: Classes,
    clips: Classes,
    groups: Classes,
    /// Whether all swatches are.
    swatches: bool,
}

/// Which group of the one list is which of the other, as far as something of theirs is the same.
#[derive(Default)]
struct Pairs([HashMap<u32, u32>; 2]);

impl Pairs {
    /// Whether two groups, and those around them, may be each other. Two that are alike are no one group: what is in one is laid on what is
    /// below it at once.
    fn take(&mut self, lists: [&List; 2], groups: [Node; 2]) -> bool {
        let chains = [0, 1].map(|of| lists[of].chain(groups[of]).collect::<Vec<u32>>());
        let pairs = || chains[0].iter().copied().zip(chains[1].iter().copied());
        let is_free = |(one, other): (u32, u32)| {
            self.0[0].get(&one).is_none_or(|of| *of == other)
                && self.0[1].get(&other).is_none_or(|of| *of == one)
        };
        if chains[0].len() != chains[1].len() || !pairs().all(is_free) {
            return false;
        }
        for (one, other) in pairs() {
            self.0[0].insert(one, other);
            self.0[1].insert(other, one);
        }
        true
    }
}

fn filtered(classes: &Classes, [one, other]: [(usize, &Filters); 2]) -> bool {
    let of = |(list, own): (usize, &Filters)| classes.of(list, own.transform);
    of(one) == of(other) && one.1.steps == other.1.steps
}

fn both<T>(own: Option<T>, of: Option<T>, is_same: impl FnOnce(T, T) -> bool) -> bool {
    match (own, of) {
        (None, None) => true,
        (Some(own), Some(of)) => is_same(own, of),
        _ => false,
    }
}

impl<'l> Same<'l> {
    pub(super) fn new(own: &'l List, other: &'l List) -> Same<'l> {
        let transforms = Classes::new(
            [&own.transforms, &other.transforms],
            |of: &Transform| of.parent,
            |_, of, hash| {
                let of = of.matrix;
                [of.a, of.b, of.c, of.d, of.e, of.f]
                    .map(f32::to_bits)
                    .hash(hash);
            },
            |[(_, one), (_, other)]| one.matrix == other.matrix,
        );
        let clips = Classes::new(
            [&own.clips, &other.clips],
            |of: &Clip| of.parent,
            |list, of, hash| {
                transforms.of(list, of.transform).hash(hash);
                let around = of.shape.bounds();
                around
                    .map(|of| [of.left, of.top, of.right, of.bottom].map(f32::to_bits))
                    .hash(hash);
            },
            |[(list, one), (of, other)]| {
                transforms.of(list, one.transform) == transforms.of(of, other.transform)
                    && one.shape == other.shape
            },
        );
        let groups = Classes::new(
            [&own.groups, &other.groups],
            |of: &Group| of.parent,
            |list, of, hash| {
                clips.of(list, of.clip).hash(hash);
                of.opacity.to_bits().hash(hash);
            },
            |[(list, one), (of, other)]| {
                let Group {
                    parent: _,
                    opacity,
                    begins_below,
                    mode,
                    clip,
                    is_light,
                    filters,
                    backdrop,
                } = one;
                let is_filtered = |one: &Filters, other: &Filters| {
                    filtered(&transforms, [(list, one), (of, other)])
                };
                clips.of(list, *clip) == clips.of(of, other.clip)
                    && (*opacity, *begins_below, *mode, *is_light)
                        == (
                            other.opacity,
                            other.begins_below,
                            other.mode,
                            other.is_light,
                        )
                    && both(filters.as_deref(), other.filters.as_deref(), is_filtered)
                    && both(backdrop.as_deref(), other.backdrop.as_deref(), |own, of| {
                        let Backdrop { filters, shape } = own;
                        is_filtered(filters, &of.filters) && *shape == of.shape
                    })
            },
        );
        Same {
            lists: [own, other],
            transforms,
            clips,
            groups,
            swatches: own.swatches == other.swatches,
        }
    }

    fn place(&self, list: usize, of: Place) -> [Option<u32>; 3] {
        [
            self.transforms.of(list, of.transform),
            self.clips.of(list, of.clip),
            self.groups.of(list, of.group),
        ]
    }

    fn is_place(&self, [one, other]: [usize; 2]) -> bool {
        let [own, of] = self.lists;
        self.place(0, own.runs[one].place) == self.place(1, of.runs[other].place)
    }

    /// Whether two runs show the same, but for which of the groups that are alike they are in.
    fn is_run(&self, pair: [usize; 2]) -> bool {
        let [one, other] = [0, 1].map(|of| &self.lists[of].runs[pair[of]]);
        self.is_place(pair)
            && one.is_drawn_as(other)
            && (self.swatches || !one.part.names_swatches())
    }

    fn key(&self, list: usize, run: usize) -> u64 {
        let run = &self.lists[list].runs[run];
        let mut hash = DefaultHasher::new();
        self.place(list, run.place).hash(&mut hash);
        run.part.len().hash(&mut hash);
        let around = run.part.first().and_then(|of| of.shape.bounds());
        around
            .map(|of| [of.left, of.top, of.right, of.bottom].map(f32::to_bits))
            .hash(&mut hash);
        hash.finish()
    }

    /// The pairs of runs that are the same, both lists in their order: those that both begin and end with, between them those that each has
    /// once, as many as are in one order in both, and what is the same beside each of these.
    fn pairs(&self, all: &[Range<usize>; 2]) -> Vec<[usize; 2]> {
        let mut pairs = Vec::new();
        let [own, of] = self.ends(all.clone(), &mut pairs);
        // Of each key how many there are in both lists, and the last of them.
        let mut keys: HashMap<u64, [(u32, usize); 2]> = HashMap::new();
        for (list, runs) in [own.clone(), of.clone()].into_iter().enumerate() {
            for run in runs {
                let known = &mut keys.entry(self.key(list, run)).or_default()[list];
                *known = (known.0 + 1, run);
            }
        }
        let once = keys
            .into_values()
            .filter(|of| of.map(|of| of.0) == [1; 2])
            .map(|of| of.map(|of| of.1));
        let mut once: Vec<[usize; 2]> = once.filter(|pair| self.is_run(*pair)).collect();
        once.sort_unstable();
        let mut begins = [own.start, of.start];
        let end = [own.end, of.end];
        for [one, other] in ascending(&once).into_iter().chain([end]) {
            self.ends([begins[0]..one, begins[1]..other], &mut pairs);
            if [one, other] != end {
                pairs.push([one, other]);
                begins = [one + 1, other + 1];
            }
        }
        pairs.sort_unstable();
        pairs
    }

    /// Takes what two rows both begin and both end with, and gives what is left of them.
    fn ends(&self, all: [Range<usize>; 2], to: &mut Vec<[usize; 2]>) -> [Range<usize>; 2] {
        let count = to.len();
        let left = apart(all.clone(), |one, two| self.is_run([one, two]));
        let first = all[0].clone().zip(all[1].clone());
        to.extend(
            first
                .take(left[0].start - all[0].start)
                .map(|(one, two)| [one, two]),
        );
        let last = (left[0].end..all[0].end).zip(left[1].end..all[1].end);
        to.extend(last.map(|(one, two)| [one, two]));
        debug_assert!(to.len() - count <= all[0].len(), "each is of one pair");
        left
    }

    /// What of the runs of each list the other has not.
    pub(super) fn differ(&self, all: [&Range<usize>; 2]) -> Others {
        let all = all.map(Range::clone);
        let mut groups = Pairs::default();
        let mut pairs = self.pairs(&all);
        let group_of = |list: usize, run: usize| self.lists[list].runs[run].place.group;
        pairs.retain(|[one, two]| groups.take(self.lists, [group_of(0, *one), group_of(1, *two)]));
        let whole = |list: usize, run: usize| Changed {
            run,
            items: (0..self.lists[list].runs[run].part.len()).collect(),
        };
        let mut changed = [Vec::new(), Vec::new()];
        let mut begins = [all[0].start, all[1].start];
        let end = [all[0].end, all[1].end];
        for [one, other] in pairs.into_iter().chain([end]) {
            let [own, of] = [begins[0]..one, begins[1]..other];
            // As many in the place of others are those, of which some items are others.
            if own.len() == of.len() {
                for pair in own.zip(of) {
                    let [first, second] = [pair.0, pair.1];
                    let is_one = self.is_place([first, second])
                        && groups.take(self.lists, [group_of(0, first), group_of(1, second)]);
                    let items = is_one.then(|| {
                        let parts = [(0, first), (1, second)]
                            .map(|(list, run): (usize, usize)| &self.lists[list].runs[run].part);
                        self.items(parts[0], parts[1])
                    });
                    let [mine, others] = match items {
                        Some(items) => {
                            [(first, 0), (second, 1)].map(|(run, list): (usize, usize)| Changed {
                                run,
                                items: items[list].clone(),
                            })
                        }
                        None => [whole(0, first), whole(1, second)],
                    };
                    changed[0].push(mine);
                    changed[1].push(others);
                }
            } else {
                changed[0].extend(own.map(|run| whole(0, run)));
                changed[1].extend(of.map(|run| whole(1, run)));
            }
            begins = [one + 1, other + 1];
        }
        let is_paired = [0, 1].map(|list: usize| {
            let count = self.lists[list].groups.len() as u32;
            (0..count)
                .map(|at| groups.0[list].contains_key(&at))
                .collect()
        });
        Others { changed, is_paired }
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
        apart([0..own.len(), 0..of.len()], is_same).map(Iterator::collect)
    }
}

/// What is left of two rows without what both begin and both end with.
fn apart(all: [Range<usize>; 2], is_same: impl Fn(usize, usize) -> bool) -> [Range<usize>; 2] {
    let [one, two] = all.clone();
    let first = one
        .zip(two)
        .take_while(|(one, two)| is_same(*one, *two))
        .count();
    let rest = all.map(|of| of.start + first..of.end);
    let pairs = rest[0].clone().rev().zip(rest[1].clone().rev());
    let last = pairs.take_while(|(one, two)| is_same(*one, *two)).count();
    rest.map(|of| of.start..of.end - last)
}

/// The most of some pairs, which stand by their first, that stand by their second as well.
fn ascending(pairs: &[[usize; 2]]) -> Vec<[usize; 2]> {
    // Of the rows of each length the one that ends lowest, by the place of its last pair, and before each pair the one that it stands behind.
    let mut ends: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = Vec::with_capacity(pairs.len());
    for (at, [_, other]) in pairs.iter().enumerate() {
        let length = ends.partition_point(|end| pairs[*end][1] < *other);
        before.push(length.checked_sub(1).map(|shorter| ends[shorter]));
        match ends.get_mut(length) {
            Some(end) => *end = at,
            None => ends.push(at),
        }
    }
    let mut row: Vec<[usize; 2]> = std::iter::successors(ends.last().copied(), |at| before[*at])
        .map(|at| pairs[at])
        .collect();
    row.reverse();
    row
}
