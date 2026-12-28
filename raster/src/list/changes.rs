//! What differs between two pictures, so that only the tiles are drawn again that show some of it.

use super::same::Same;
use super::{List, Node, Picture, Run, near_to};
use crate::path::{Area, Rect};
use std::ops::{Deref, Range};

/// Where a picture and another may differ, or none for anywhere.
pub struct Changes(Option<Vec<Rect>>);

/// Some items of a run.
pub(super) struct Changed {
    pub run: usize,
    pub items: Vec<usize>,
}

/// What each of two lists has that the other has not.
pub(super) struct Others {
    pub changed: [Vec<Changed>; 2],
    /// Which groups are one of the other list too.
    pub is_paired: [Vec<bool>; 2],
}

impl<L: Deref<Target = List>> Picture<L> {
    /// What of some runs is not as some of another picture are.
    pub fn changes(
        &self,
        runs: &Range<usize>,
        (other, others): (&Picture<L>, &Range<usize>),
    ) -> Changes {
        let changed = Same::new(&self.list, &other.list).differ([runs, others]);
        self.places(other, [runs, others], changed)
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
        let changed = Same::new(&self.list, &other.list).differ([&ends[0], &ends[1]]);
        let [first, second] = ends.map(|of| of.start..of.end + 1);
        Some(self.places(other, [&first, &second], changed))
    }

    fn places(
        &self,
        other: &Picture<L>,
        [runs, others]: [&Range<usize>; 2],
        of: Others,
    ) -> Changes {
        let [own, theirs] = [0, 1].map(|at| (&of.changed[at][..], &of.is_paired[at][..]));
        let places = || {
            let mut all = self.shows(runs, own)?;
            all.extend(other.shows(others, theirs)?);
            Some(all)
        };
        Changes((self.area == other.area).then(places).flatten())
    }

    /// Where these are seen, or none for anywhere.
    fn shows(
        &self,
        runs: &Range<usize>,
        (changed, is_paired): (&[Changed], &[bool]),
    ) -> Option<Vec<Rect>> {
        let behind = self.backdrops.iter().enumerate();
        let behind = behind.filter_map(|(at, of)| Some((of.as_ref()?.first, at as u32)));
        let mut behind: Vec<(usize, u32)> = behind.filter(|(at, _)| runs.contains(at)).collect();
        behind.sort_unstable();
        let mut all = Vec::with_capacity(changed.len());
        for Changed { run, items } in changed {
            let Run { place, part } = &self.list.runs[*run];
            let matrix = self.list.matrix(place.transform);
            let mut own = Rect::NOTHING;
            for item in items {
                own = own.with(part.bounds(*item, &matrix)?);
            }
            if items.is_empty() {
                continue;
            }
            // Of a group that is another its backdrop is, too.
            let others = self.list.chain(place.group);
            let others = others.filter(|at| !is_paired[*at as usize]);
            let others = others.filter_map(|at| self.behind(at));
            let own = others.fold(own, |own, of| own.with(of.bounds.into()));
            let own = self.shown_through(place.group, own)?;
            let later = behind.partition_point(|(first, _)| first <= run);
            all.push(self.shown_behind(&behind[later..], own)?);
        }
        Some(all)
    }

    /// Where something in a group may be seen that is in a rectangle, by all that its groups do with it. None where that is anywhere.
    fn shown_through(&self, group: Node, own: Rect) -> Option<Rect> {
        let mut own = own;
        for at in self.list.chain(group) {
            let of = &self.list.groups[at as usize];
            // A mask changes all that its group is laid on.
            if of.mode.reaches_outside() {
                own = self.extents[of.parent? as usize]?;
                continue;
            }
            if let Some(Some(filter)) = self.filters.get(at as usize) {
                own = filter.shows(own)?;
            }
        }
        Some(own)
    }

    /// The same with all that is seen by it through these backdrops, each behind the one before it.
    fn shown_behind(&self, backdrops: &[(usize, u32)], own: Rect) -> Option<Rect> {
        let mut own = own;
        for (_, at) in backdrops {
            let behind = self.behind(*at).expect("it has a backdrop");
            let below = near_to(own).meet(behind.bounds);
            if !below.is_empty() {
                let seen = below.wider(behind.made.reach()).meet(behind.bounds);
                own = own.with(self.shown_through(Some(*at), seen.into())?);
            }
        }
        Some(own)
    }
}

impl Changes {
    /// Whether any of it may show in an area.
    pub fn is_in(&self, area: Area) -> bool {
        self.part(area).is_some()
    }

    /// The part of an area that all of it lies in which may show there, or none where nothing does: beside that the two are the same.
    pub fn part(&self, area: Area) -> Option<Area> {
        let Some(all) = &self.0 else {
            return Some(area);
        };
        let all = all.iter().map(|own| near_to(*own).meet(area));
        all.filter(|own| !own.is_empty()).reduce(Area::with)
    }
}
