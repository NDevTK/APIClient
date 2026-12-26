//! css-grid-2 §12.3 Track Sizing Algorithm: how large the tracks along one axis are, for what the items in them ask.
//!
//! Tracks that stand beside each other, that are sized alike and that the same items go over are one set, so a grid of a million rows is
//! as many sets as its items make of it.

use super::placement::{Axis, Between};
use super::style::{Breadth, Grid, Times, Track};
use crate::style::Length;
use crate::unit::LayoutUnit;
use std::ops::Range;

const ZERO: LayoutUnit = LayoutUnit::ZERO;

/// §12.2: a sizing function whose percentages are known, or are `auto`.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Fixed(LayoutUnit),
    Flex(f32),
    Auto,
    MinContent,
    MaxContent,
}

impl Kind {
    fn is_intrinsic(self) -> bool {
        matches!(self, Kind::Auto | Kind::MinContent | Kind::MaxContent)
    }
}

/// So many tracks, whose sizes are those of all of them together.
#[derive(Clone, Debug)]
pub struct Set {
    least: Kind,
    most: Kind,
    /// The argument of `fit-content()`.
    fit: Option<LayoutUnit>,
    pub count: u32,
    pub base: LayoutUnit,
    /// The growth limit: none where it is infinite.
    limit: Option<LayoutUnit>,
    /// "Infinitely growable".
    grows: bool,
}

impl Set {
    fn new(track: &Track, count: u32, whole: Option<LayoutUnit>) -> Set {
        let known = |length: &Length| match (length.asks(), whole) {
            (true, None) => None,
            (_, whole) => Some(length.get(whole.unwrap_or_default()).or_zero()),
        };
        let of = |breadth: &Breadth| match breadth {
            Breadth::Of(length) => known(length).map_or(Kind::Auto, Kind::Fixed),
            Breadth::Flex(factor) => Kind::Flex(factor.get()),
            Breadth::Auto => Kind::Auto,
            Breadth::MinContent => Kind::MinContent,
            Breadth::MaxContent => Kind::MaxContent,
        };
        let (least, most) = (of(&track.least), of(&track.most));
        let base = match least {
            Kind::Fixed(size) => size.of_many(count),
            _ => ZERO,
        };
        let limit = match most {
            Kind::Fixed(size) => Some(size.of_many(count).max(base)),
            _ => None,
        };
        Set {
            least,
            most,
            fit: track.fit.as_ref().and_then(known),
            count,
            base,
            limit,
            grows: false,
        }
    }

    pub fn is_flexible(&self) -> bool {
        matches!(self.most, Kind::Flex(_))
    }

    fn factor(&self) -> f32 {
        match self.most {
            Kind::Flex(factor) => factor * self.count as f32,
            _ => 0.0,
        }
    }

    /// §6.6: whether what is in it may ask for its own least size.
    pub fn is_least_auto(&self) -> bool {
        self.least == Kind::Auto
    }

    /// The size that it cannot grow over, where its style says one.
    pub fn fixed_most(&self) -> Option<LayoutUnit> {
        match self.most {
            Kind::Fixed(size) => Some(size.of_many(self.count)),
            _ => None,
        }
    }

    /// How large it is before anything in it is asked, where that decides it.
    pub fn is_fixed(&self) -> bool {
        matches!((self.least, self.most), (Kind::Fixed(_), Kind::Fixed(_)))
    }

    fn fit_all(&self) -> Option<LayoutUnit> {
        self.fit.map(|fit| fit.of_many(self.count))
    }
}

/// Tracks that the same items go over, between two lines.
pub struct Stretch {
    pub lines: Between,
    /// Their sets: the first track is of the first of these, the next of the next, and so on by turns.
    pub sets: Range<usize>,
    /// §7.2.3.2: `auto-fit` has none of them, since nothing is in them.
    pub is_collapsed: bool,
}

/// The tracks of a grid along an axis.
pub struct Tracks {
    pub stretches: Vec<Stretch>,
    pub sets: Vec<Set>,
    pub gap: LayoutUnit,
    /// How many there are but for the collapsed ones.
    pub count: u32,
}

/// What an item asks of the tracks that it goes over, with its margins.
pub struct Want {
    pub sets: Range<usize>,
    pub count: u32,
    /// §12.5 "minimum contribution", "min-content contribution" and "max-content contribution".
    pub least: LayoutUnit,
    pub content: [LayoutUnit; 2],
}

/// §12.2 "available grid space".
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Room {
    Of(LayoutUnit),
    /// The height goes by what is in the grid.
    Open,
    /// The grid is sized under a min-content or a max-content constraint.
    Least,
    Most,
}

/// Which of the sizes of a set grows.
#[derive(Clone, Copy, PartialEq)]
enum Grows {
    Base,
    Limit,
}

/// One round of §12.5.1: which contribution of the items is made room for, in which sets, and which of those go beyond their limits first.
struct Round<'a> {
    grows: Grows,
    wants: &'a dyn Fn(&Want) -> LayoutUnit,
    affects: &'a dyn Fn(&Set) -> bool,
    beyond: &'a dyn Fn(&Set) -> bool,
    by_factor: bool,
}

/// A set, its weight, and how much it can take if that is not anything.
type Taker = (usize, f64, Option<LayoutUnit>);

/// Splits what there is by weights, and has none take more than it can: those that can take least come first.
fn split(
    space: LayoutUnit,
    takers: &mut Vec<Taker>,
    mut give: impl FnMut(usize, LayoutUnit),
) -> LayoutUnit {
    let share =
        |(_, weight, most): &Taker| most.map_or(f64::INFINITY, |most| most.pixels() / weight);
    takers.retain(|(_, weight, most)| *weight > 0.0 && *most != Some(ZERO));
    takers.sort_by(|a, b| share(a).total_cmp(&share(b)));
    let mut weights: f64 = takers.iter().map(|(_, weight, _)| weight).sum();
    let mut left = space;
    for (at, weight, most) in takers.iter() {
        let own = LayoutUnit::cut(left.pixels() * weight / weights);
        let own = own.min(most.unwrap_or(LayoutUnit::MAX));
        weights -= weight;
        left -= own;
        give(*at, own);
    }
    left
}

impl Tracks {
    /// `there` are the lines that the grid goes from and to, and `items` those of what is in it.
    pub fn new(
        grid: &Grid,
        own: &Axis<'_>,
        axis: usize,
        there: Between,
        items: &[Between],
        whole: Option<LayoutUnit>,
    ) -> Tracks {
        let mut cuts: Vec<i32> = items.iter().flatten().copied().chain(there).collect();
        cuts.sort_unstable();
        cuts.dedup();
        let mut full: Vec<Between> = items.to_vec();
        full.sort_unstable();
        full.dedup();
        let mut tracks = Tracks {
            stretches: Vec::new(),
            sets: Vec::new(),
            gap: ZERO,
            count: 0,
        };
        // Whether an item is in the tracks from a line on: `most` is how far those before go.
        let (mut next, mut most) = (0, i32::MIN);
        let mut is_filled = |line: i32| {
            while let Some([start, end]) = full.get(next).filter(|own| own[0] <= line) {
                debug_assert!(start < end, "an item is in a track");
                most = most.max(*end);
                next += 1;
            }
            most > line
        };
        let auto = &grid.auto[axis];
        let mut put = |lines: Between, pattern: &[Track], first: i32, is_fit: bool| {
            let mut at = lines[0];
            while at < lines[1] {
                let cut = cuts.partition_point(|cut| *cut <= at);
                let end = cuts.get(cut).copied().unwrap_or(lines[1]).min(lines[1]);
                let is_collapsed = is_fit && !is_filled(at);
                let begins = tracks.sets.len();
                let (long, size) = ((end - at) as u32, pattern.len() as u32);
                if !is_collapsed {
                    for step in 0..size.min(long) {
                        let place = (at - first).rem_euclid(size as i32) as u32 + step;
                        let track = &pattern[(place % size) as usize];
                        let count = (long - step).div_ceil(size);
                        tracks.sets.push(Set::new(track, count, whole));
                    }
                    tracks.count += long;
                }
                tracks.stretches.push(Stretch {
                    lines: [at, end],
                    sets: begins..tracks.sets.len(),
                    is_collapsed,
                });
                at = end;
            }
        };
        put([there[0], 0], auto, 0, false);
        let mut last = 0;
        for (first, times, run) in own.runs() {
            let first = first as i32;
            last = first + (times * run.tracks.len() as u32) as i32;
            put([first, last], &run.tracks, first, run.times == Times::Fit);
        }
        put([last, there[1]], auto, last, false);
        if whole.is_some() || !grid.gaps[axis].asks() {
            tracks.gap = grid.gaps[axis].get(whole.unwrap_or_default()).or_zero();
        }
        tracks
    }

    /// The stretch that begins at a line, or the end of them all.
    fn at(&self, line: i32) -> usize {
        self.stretches.partition_point(|own| own.lines[0] < line)
    }

    /// The sets between two lines.
    pub fn between(&self, [start, end]: Between) -> Range<usize> {
        let (first, last) = (self.at(start), self.at(end));
        match self.stretches.get(first..last) {
            Some([one, .., other]) => one.sets.start..other.sets.end,
            Some([one]) => one.sets.clone(),
            _ => 0..0,
        }
    }

    fn gaps(&self, count: u32) -> LayoutUnit {
        self.gap.of_many(count.saturating_sub(1))
    }

    /// The whole grid with its gutters.
    pub fn sum(&self) -> LayoutUnit {
        let sizes = self.sets.iter().map(|set| set.base);
        sizes.fold(self.gaps(self.count), |a, b| a + b)
    }

    /// §12.5.1 Distributing Extra Space Across Spanned Tracks.
    fn distribute(&mut self, wants: &[&Want], round: &Round<'_>) {
        let size = |set: &Set| match round.grows {
            Grows::Base => set.base,
            Grows::Limit => set.limit.unwrap_or(set.base),
        };
        let mut planned: Vec<Option<LayoutUnit>> = vec![None; self.sets.len()];
        for want in wants {
            let sets = &self.sets[want.sets.clone()];
            if !sets.iter().any(|set| (round.affects)(set)) {
                continue;
            }
            let used = sets.iter().map(size);
            let used = used.fold(self.gaps(want.count), |a, b| a + b);
            let mut left = ((round.wants)(want) - used).or_zero();
            let mut taken = vec![ZERO; sets.len()];
            // With all factors less than 1 together a part of the space goes by them, and the rest to each alike.
            let factors: f32 = sets
                .iter()
                .filter(|set| (round.affects)(set))
                .map(Set::factor)
                .sum();
            let takers =
                |affects: &dyn Fn(&Set) -> bool,
                 by_factor: bool,
                 most: &dyn Fn(usize, &Set) -> Option<LayoutUnit>| {
                    let own = sets.iter().enumerate().filter(|(_, set)| affects(set));
                    own.map(|(at, set)| {
                        let weight = match by_factor {
                            true => f64::from(set.factor()),
                            false => f64::from(set.count),
                        };
                        (at, weight, most(at, set))
                    })
                    .collect::<Vec<_>>()
                };
            let within = |set: &Set| match round.grows {
                Grows::Base => {
                    let limit = match (set.limit, set.fit_all()) {
                        (Some(limit), Some(fit)) => Some(limit.min(fit)),
                        (limit, fit) => limit.or(fit),
                    };
                    limit.map(|limit| (limit - set.base).or_zero())
                }
                Grows::Limit if set.limit.is_some() && !set.grows => Some(ZERO),
                Grows::Limit => set.fit_all().map(|fit| (fit - size(set)).or_zero()),
            };
            let rounds: &[(LayoutUnit, bool)] = &match round.by_factor && factors > 0.0 {
                true if factors < 1.0 => {
                    let part = LayoutUnit::cut(left.pixels() * f64::from(factors));
                    [(part, true), (left - part, false)]
                }
                true => [(left, true), (ZERO, false)],
                false => [(left, false), (ZERO, false)],
            };
            left = ZERO;
            for (space, by_factor) in rounds.iter().filter(|(space, _)| *space > ZERO) {
                let mut own = takers(round.affects, *by_factor, &|at, set| {
                    within(set).map(|most| (most - taken[at]).or_zero())
                });
                let rest = split(*space, &mut own, |at, own| taken[at] += own);
                if rest == ZERO {
                    continue;
                }
                // "Distribute space to non-affected tracks" is not done in Chrome 159. Beyond the limits.
                let is_first = |set: &Set| (round.affects)(set) && (round.beyond)(set);
                let mut own = takers(&is_first, *by_factor, &|_, _| None);
                if own.is_empty() && round.grows == Grows::Base {
                    own = takers(round.affects, *by_factor, &|_, _| None);
                }
                left += split(rest, &mut own, |at, own| taken[at] += own);
            }
            for (at, taken) in taken.into_iter().enumerate() {
                if (round.affects)(&sets[at]) {
                    let planned = &mut planned[want.sets.start + at];
                    *planned = Some(planned.unwrap_or_default().max(taken));
                }
            }
        }
        for (set, planned) in self.sets.iter_mut().zip(planned) {
            let Some(planned) = planned else {
                continue;
            };
            match round.grows {
                Grows::Base => set.base += planned,
                Grows::Limit => set.limit = Some(set.limit.unwrap_or(set.base) + planned),
            }
        }
    }

    /// §12.5: the steps for items that are taken together.
    fn accommodate(&mut self, wants: &[&Want], room: Room, is_flexible: bool) {
        let is_ours = |set: &Set| !is_flexible || set.is_flexible();
        let is_limited = matches!(room, Room::Least | Room::Most);
        // "Limited min-content contribution" and the one of max-content.
        let limits: Vec<Option<LayoutUnit>> = {
            let of = |want: &&Want| {
                let sets = self.sets[want.sets.clone()].iter();
                let sum = sets
                    .map(|set| set.fixed_most().or(set.fit_all()))
                    .try_fold(self.gaps(want.count), |sum, own| Some(sum + own?));
                sum.filter(|_| is_limited)
            };
            wants.iter().map(of).collect()
        };
        let limited = |want: &Want, which: usize| {
            let at = wants.iter().position(|own| std::ptr::eq(*own, want));
            let limit = limits[at.expect("one of them")].unwrap_or(LayoutUnit::MAX);
            want.content[which].min(limit).max(want.least)
        };
        let most_is_intrinsic = |set: &Set| set.most.is_intrinsic();
        let most_is_content = |set: &Set| matches!(set.most, Kind::MaxContent | Kind::Auto);
        let base = |own: &mut Tracks,
                    wants_of: &dyn Fn(&Want) -> LayoutUnit,
                    affects: &dyn Fn(&Set) -> bool,
                    beyond: &dyn Fn(&Set) -> bool| {
            let round = Round {
                grows: Grows::Base,
                wants: wants_of,
                affects: &|set| is_ours(set) && affects(set),
                beyond,
                by_factor: is_flexible,
            };
            own.distribute(wants, &round);
        };
        let least = |want: &Want| match is_limited {
            true => limited(want, 0),
            false => want.least,
        };
        base(
            self,
            &least,
            &|set| set.least.is_intrinsic(),
            &most_is_intrinsic,
        );
        let is_content = |set: &Set| matches!(set.least, Kind::MinContent | Kind::MaxContent);
        base(
            self,
            &|want| want.content[0],
            &is_content,
            &most_is_intrinsic,
        );
        if room == Room::Most {
            let affects = |set: &Set| matches!(set.least, Kind::Auto | Kind::MaxContent);
            base(self, &|want| limited(want, 1), &affects, &most_is_content);
        }
        let is_most = |set: &Set| set.least == Kind::MaxContent;
        base(self, &|want| want.content[1], &is_most, &most_is_content);
        for set in &mut self.sets {
            set.limit = set.limit.map(|limit| limit.max(set.base));
        }
        if is_flexible {
            return;
        }
        for (which, affects) in [
            (0, &most_is_intrinsic as &dyn Fn(&Set) -> bool),
            (1, &most_is_content),
        ] {
            let was: Vec<bool> = self.sets.iter().map(|set| set.limit.is_none()).collect();
            let round = Round {
                grows: Grows::Limit,
                wants: &|want| want.content[which],
                affects,
                // One that has reached what `fit-content()` says is a fixed one.
                beyond: &|set| {
                    let size = set.limit.unwrap_or(set.base);
                    set.fit_all().is_none_or(|fit| size < fit)
                },
                by_factor: false,
            };
            self.distribute(wants, &round);
            for (set, was) in self.sets.iter_mut().zip(was) {
                set.grows = which == 0 && was && set.limit.is_some();
                if let (Some(limit), Some(fit)) = (set.limit, set.fit_all()) {
                    set.limit = Some(limit.min(fit).max(set.base));
                }
            }
        }
    }

    /// All of §12.3. `fills`: the content of the axis is aligned as `normal` or `stretch`.
    pub fn size(&mut self, wants: &[Want], room: Room, fills: bool) {
        let is_flexible = |want: &Want| {
            let mut sets = self.sets[want.sets.clone()].iter();
            sets.any(Set::is_flexible)
        };
        let (flexible, mut stiff): (Vec<&Want>, Vec<&Want>) =
            wants.iter().partition(|want| is_flexible(want));
        stiff.sort_by_key(|want| want.count);
        for wants in stiff.chunk_by(|a, b| a.count == b.count) {
            self.accommodate(wants, room, false);
        }
        if !flexible.is_empty() {
            self.accommodate(&flexible, room, true);
        }
        for set in &mut self.sets {
            set.limit.get_or_insert(set.base);
        }
        // §12.6 Maximize Tracks.
        match room {
            Room::Of(all) => {
                let free = (all - self.sum()).or_zero();
                let own = self.sets.iter().enumerate();
                let mut takers: Vec<_> = own
                    .map(|(at, set)| {
                        let limit = set.limit.expect("each has one");
                        (at, f64::from(set.count), Some((limit - set.base).or_zero()))
                    })
                    .collect();
                let sets = &mut self.sets;
                split(free, &mut takers, |at, own| sets[at].base += own);
            }
            Room::Open | Room::Most => {
                for set in &mut self.sets {
                    set.base = set.limit.expect("each has one").max(set.base);
                }
            }
            Room::Least => {}
        }
        self.flex(wants, room);
        if let (true, Room::Of(all)) = (fills, room) {
            self.stretch(all);
        }
    }

    /// §12.7 Expand Flexible Tracks.
    fn flex(&mut self, wants: &[Want], room: Room) {
        if !self.sets.iter().any(Set::is_flexible) {
            return;
        }
        let fraction = match room {
            Room::Least => return,
            Room::Of(all) => {
                let all = all - self.gaps(self.count);
                fraction(&self.sets, all)
            }
            Room::Open | Room::Most => {
                let of_set = |set: &Set| {
                    let factor = set.factor() / set.count as f32;
                    set.base.float() * 64.0 / set.count as f32 / factor.max(1.0)
                };
                let flexible = self.sets.iter().filter(|set| set.is_flexible());
                let own = flexible.map(of_set).fold(0.0, f32::max);
                let of_want = |want: &Want| {
                    let sets = &self.sets[want.sets.clone()];
                    let is_one = sets.iter().any(Set::is_flexible);
                    let space = want.content[1] - self.gaps(want.count);
                    if is_one { fraction(sets, space) } else { 0.0 }
                };
                wants.iter().map(of_want).fold(own, f32::max)
            }
        };
        // What a size loses to a whole number of 1/64 goes to the next one, in single floats as Chrome 159 has them.
        let mut rest = 0.0;
        for set in self.sets.iter_mut().filter(|set| set.is_flexible()) {
            let share = fraction * set.factor() + rest;
            let size = LayoutUnit::of(share / 64.0);
            if size >= set.base {
                set.base = size;
                rest = (share - size.float() * 64.0).max(0.0);
            }
        }
    }

    /// §12.8 Stretch auto Tracks.
    fn stretch(&mut self, all: LayoutUnit) {
        let free = (all - self.sum()).or_zero();
        let autos = self.sets.iter().enumerate();
        let autos = autos.filter(|(_, set)| set.most == Kind::Auto && set.fit.is_none());
        let mut takers: Vec<_> = autos
            .map(|(at, set)| (at, f64::from(set.count), None))
            .collect();
        let sets = &mut self.sets;
        split(free, &mut takers, |at, own| sets[at].base += own);
    }

    /// How far it is between two lines, where the style alone says it.
    pub fn said(&self, lines: Between) -> Option<LayoutUnit> {
        let sets = &self.sets[self.between(lines)];
        let gaps = self.gaps((lines[1] - lines[0]) as u32);
        let is_fixed = sets.iter().all(Set::is_fixed);
        is_fixed.then(|| sets.iter().map(|set| set.base).fold(gaps, |a, b| a + b))
    }
}

/// §12.7.1 Find the Size of an fr, in 1/64 of a pixel.
fn fraction(sets: &[Set], space: LayoutUnit) -> f32 {
    let mut is_stiff: Vec<bool> = sets.iter().map(|set| !set.is_flexible()).collect();
    loop {
        let own = sets.iter().zip(&is_stiff);
        let used: LayoutUnit = own
            .filter(|(_, stiff)| **stiff)
            .map(|(set, _)| set.base)
            .sum();
        let own = sets.iter().zip(&is_stiff);
        let factors: f32 = own
            .filter(|(_, stiff)| !**stiff)
            .map(|(set, _)| set.factor())
            .sum();
        let left = (space - used).or_zero();
        let found = left.float() * 64.0 / factors.max(1.0);
        let mut changed = false;
        for (set, is_stiff) in sets.iter().zip(&mut is_stiff) {
            if !*is_stiff && found * set.factor() < set.base.float() * 64.0 {
                (*is_stiff, changed) = (true, true);
            }
        }
        if !changed {
            return found;
        }
    }
}
