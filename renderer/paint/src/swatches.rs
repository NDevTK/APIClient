//! What the patterns of a page show, which is painted into its list as groups of their own, each in a transform of its own, and then taken out.

use crate::svg::Aside;
use raster::list::{List, Node, Swatch};
use renderer_base::hash::Seeded;
use renderer_dom::Node as Dom;
use renderer_heap::Ref;
use std::collections::{HashMap, VecDeque};

/// The patterns that were met in a drawing.
#[derive(Default)]
pub struct Swatches {
    /// Those whose elements are not painted yet. All are before the drawing ends, so those in others are behind them.
    waits: VecDeque<Aside>,
    known: HashMap<Key, u32, Seeded>,
    /// The group and the transform of each.
    roots: Vec<(u32, u32)>,
}

/// What a pattern shows is the same where these are.
#[derive(PartialEq, Eq, Hash)]
struct Key {
    of: Ref<Dom>,
    map: [u64; 9],
    sizes: [u32; 4],
    /// What it is in, of which none is painted in it again.
    within: Vec<Ref<Dom>>,
}

impl Swatches {
    /// The number of one.
    pub fn number(&mut self, of: Aside) -> u32 {
        let within = std::iter::successors(of.within.as_deref(), |used| used.outer.as_deref());
        let ([x, y], [width, height]) = (of.port, of.size);
        let key = Key {
            of: of.of,
            map: std::array::from_fn(|at| of.map.0[at / 3][at % 3].to_bits()),
            sizes: [x, y, width, height].map(f32::to_bits),
            within: within.map(|used| used.of).collect(),
        };
        let next = (self.roots.len() + self.waits.len()) as u32;
        *self.known.entry(key).or_insert_with(|| {
            self.waits.push_back(of);
            next
        })
    }

    pub fn next(&mut self) -> Option<Aside> {
        let next = self.waits.pop_front();
        if next.is_none() {
            self.known.clear();
        }
        next
    }

    /// Whether it is the transform of the one that is being painted.
    pub fn is_root(&self, transform: u32) -> bool {
        self.roots
            .last()
            .is_some_and(|(_, root)| *root == transform)
    }

    /// The last one that `next` gave is painted in this group and this transform.
    pub fn begin(&mut self, group: u32, transform: u32) {
        self.roots.push((group, transform));
    }

    /// Takes them out of the list. `to`: the number that a transform has there.
    pub fn split(self, list: &mut List, to: impl Fn(u32) -> u32) -> Taken {
        debug_assert!(self.waits.is_empty(), "a drawing ends behind its patterns");
        if self.roots.is_empty() {
            return Taken::default();
        }
        let roots = self.roots.iter().zip(1..);
        let of_groups = roots.clone().map(|((group, _), number)| (*group, number));
        let of_transforms = roots.map(|((_, transform), number)| (to(*transform), number));
        taken_out(list, &of_groups.collect(), &of_transforms.collect())
    }
}

/// Which runs were taken out of a list, and the numbers that its transforms, clips and groups had, by which each has another.
#[derive(Default)]
pub struct Taken {
    runs: Vec<usize>,
    transforms: HashMap<u32, u32, Seeded>,
    clips: HashMap<u32, u32, Seeded>,
    groups: HashMap<u32, u32, Seeded>,
}

impl Taken {
    pub fn transform(&self, of: Node) -> Node {
        of.map(|of| self.transforms.get(&of).copied().unwrap_or(of))
    }

    pub fn clip(&self, of: Node) -> Node {
        of.map(|of| self.clips.get(&of).copied().unwrap_or(of))
    }

    pub fn group(&self, of: Node) -> Node {
        of.map(|of| self.groups.get(&of).copied().unwrap_or(of))
    }

    /// How many runs stand before one that had so many before it.
    pub fn before(&self, at: usize) -> usize {
        at - self.runs.partition_point(|own| *own < at)
    }
}

/// The places that the nodes of a list have in others: the page's, which is the first, and those of the swatches.
struct Moved(Vec<(usize, u32)>);

impl Moved {
    /// The numbers of those that stay the page's.
    fn numbers(&self) -> HashMap<u32, u32, Seeded> {
        let own = (0..)
            .zip(&self.0)
            .filter(|(at, (list, to))| *list == 0 && at != to);
        own.map(|(at, (_, to))| (at, *to)).collect()
    }

    fn list(&self, of: Node) -> usize {
        of.map_or(0, |of| self.0[of as usize].0)
    }

    fn node(&self, of: Node) -> Node {
        of.map(|of| self.0[of as usize].1)
    }
}

fn taken_out(
    list: &mut List,
    groups: &HashMap<u32, usize>,
    transforms: &HashMap<u32, usize>,
) -> Taken {
    let mut all = vec![List::default(); groups.len() + 1];
    let mut moved = Moved(Vec::with_capacity(list.transforms.len()));
    for (at, mut of) in (0..).zip(std::mem::take(&mut list.transforms)) {
        let root = transforms.get(&at).copied();
        debug_assert!(root.is_none() || of.parent.is_none(), "it is in no other");
        let own = root.unwrap_or_else(|| moved.list(of.parent));
        of.parent = moved.node(of.parent);
        let to = &mut all[own].transforms;
        moved.0.push((own, to.len() as u32));
        to.push(of);
    }
    let mut cut = Moved(Vec::with_capacity(list.clips.len()));
    for mut of in std::mem::take(&mut list.clips) {
        let own = moved.list(of.transform);
        debug_assert!(
            of.parent.is_none() || cut.list(of.parent) == own,
            "it cuts its own"
        );
        (of.parent, of.transform) = (cut.node(of.parent), moved.node(of.transform));
        let to = &mut all[own].clips;
        cut.0.push((own, to.len() as u32));
        to.push(of);
    }
    // The group of a swatch is all of its list, and none there.
    let mut grouped: Vec<(usize, Node)> = Vec::with_capacity(list.groups.len());
    let place =
        |grouped: &[(usize, Node)], of: Node| of.map_or((0, None), |of| grouped[of as usize]);
    for (at, mut of) in (0..).zip(std::mem::take(&mut list.groups)) {
        if let Some(own) = groups.get(&at) {
            grouped.push((*own, None));
            continue;
        }
        let (own, parent) = place(&grouped, of.parent);
        (of.parent, of.clip) = (parent, cut.node(of.clip));
        if let Some(filters) = &mut of.filters {
            filters.transform = moved.node(filters.transform);
        }
        if let Some(backdrop) = &mut of.backdrop {
            backdrop.filters.transform = moved.node(backdrop.filters.transform);
        }
        let to = &mut all[own].groups;
        grouped.push((own, Some(to.len() as u32)));
        to.push(of);
    }
    let mut taken = Vec::new();
    for (at, mut run) in std::mem::take(&mut list.runs).into_iter().enumerate() {
        let of = &mut run.place;
        let (own, group) = place(&grouped, of.group);
        debug_assert_eq!(moved.list(of.transform), own, "each stands in its own");
        (of.transform, of.clip) = (moved.node(of.transform), cut.node(of.clip));
        of.group = group;
        if own > 0 {
            taken.push(at);
        }
        all[own].runs.push(run);
    }
    let mut all = all.into_iter();
    *list = all.next().expect("the page's is the first");
    list.swatches = all
        .map(|of| Swatch {
            transforms: of.transforms,
            clips: of.clips,
            groups: of.groups,
            runs: of.runs,
        })
        .collect();
    let groups = (0..).zip(&grouped);
    let groups = groups.filter_map(|(at, (own, to))| Some((at, to.filter(|_| *own == 0)?)));
    Taken {
        runs: taken,
        transforms: moved.numbers(),
        clips: cut.numbers(),
        groups: groups.collect(),
    }
}
