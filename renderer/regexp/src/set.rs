//! Sets of characters: as they are made, member by member, and as a program holds them.

use std::collections::{BTreeMap, BTreeSet};
use unicode::Case;

/// A set that grows, as ranges with a gap between any two: the first of each, with its last.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub(crate) struct Ranges(BTreeMap<u32, u32>);

/// Ends the code points a range may reach.
const LAST: u32 = unicode::END - 1;

impl Ranges {
    pub fn of(ranges: impl IntoIterator<Item = (u32, u32)>) -> Ranges {
        let mut set = Ranges::default();
        ranges
            .into_iter()
            .for_each(|(first, last)| set.insert(first, last));
        set
    }

    pub fn iter(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.0.iter().map(|(&first, &last)| (first, last))
    }

    /// How many ranges it is.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// The range that holds `c` or ends last before it.
    fn before(&self, c: u32) -> Option<(u32, u32)> {
        self.0
            .range(..=c)
            .next_back()
            .map(|(&first, &last)| (first, last))
    }

    #[cfg(test)]
    pub fn has(&self, c: u32) -> bool {
        self.before(c).is_some_and(|(_, last)| c <= last)
    }

    pub fn insert(&mut self, mut first: u32, mut last: u32) {
        debug_assert!(first <= last && last <= LAST);
        if let Some((begins, ends)) = self
            .before(first)
            .filter(|range| range.1 >= first.saturating_sub(1))
        {
            if ends >= last {
                return;
            }
            first = begins;
        }
        while let Some((&begins, &ends)) = self.0.range(first..=last.saturating_add(1)).next() {
            self.0.remove(&begins);
            last = last.max(ends);
        }
        self.0.insert(first, last);
    }

    fn remove(&mut self, first: u32, last: u32) {
        if let Some((begins, ends)) = self.before(first).filter(|range| range.1 >= first) {
            self.0.remove(&begins);
            if begins < first {
                self.0.insert(begins, first - 1);
            }
            if ends > last {
                self.0.insert(last + 1, ends);
            }
        }
        while let Some((&begins, &ends)) = self.0.range(first..=last).next() {
            self.0.remove(&begins);
            if ends > last {
                self.0.insert(last + 1, ends);
            }
        }
    }

    /// Adds the other's members, the shorter list to the longer.
    pub fn unite(&mut self, mut other: Ranges) {
        if other.len() > self.len() {
            std::mem::swap(self, &mut other);
        }
        other
            .iter()
            .for_each(|(first, last)| self.insert(first, last));
    }

    pub fn subtract(&mut self, other: &Ranges) {
        other
            .iter()
            .for_each(|(first, last)| self.remove(first, last));
    }

    /// Keeps what the other has too, in the time of the shorter list and the result.
    pub fn intersect(&mut self, other: Ranges) {
        let (short, long) = if other.len() < self.len() {
            (&other, &*self)
        } else {
            (&*self, &other)
        };
        let mut both = Ranges::default();
        for (first, last) in short.iter() {
            let from = long.before(first).map_or(first, |range| range.0);
            for (&begins, &ends) in long.0.range(from..=last).filter(|range| *range.1 >= first) {
                both.0.insert(begins.max(first), ends.min(last));
            }
        }
        *self = both;
    }

    pub fn complement(&self) -> Ranges {
        let mut rest = Ranges::default();
        let mut at = 0;
        for (first, last) in self.iter() {
            if first > at {
                rest.0.insert(at, first - 1);
            }
            at = last + 1;
        }
        if at <= LAST {
            rest.0.insert(at, LAST);
        }
        rest
    }

    /// Adds the characters that are one with some member where case is ignored: §22.2.2.7.1 CharacterSetMatcher compares what
    /// §22.2.2.7.3 Canonicalize makes of both. Returns how many it looked at.
    pub fn close(&mut self, case: Case) -> usize {
        let (moved, arrived) = (case.moved(), case.arrived());
        let mut forms = Vec::new();
        for (first, last) in self.iter() {
            let from = moved.partition_point(|pair| pair.0 < first);
            forms.extend(
                moved[from..]
                    .iter()
                    .take_while(|pair| pair.0 <= last)
                    .map(|pair| pair.1),
            );
            let to = arrived.partition_point(|pair| pair.1 < first);
            forms.extend(
                arrived[to..]
                    .iter()
                    .take_while(|pair| pair.1 <= last)
                    .map(|pair| pair.1),
            );
        }
        forms.sort_unstable();
        forms.dedup();
        for &form in &forms {
            self.insert(form, form);
            let from = arrived.partition_point(|pair| pair.1 < form);
            let alike = arrived[from..].iter().take_while(|pair| pair.1 == form);
            alike.for_each(|pair| self.insert(pair.0, pair.0));
        }
        forms.len()
    }
}

/// §22.2.2.9 CompileToCharSet's CharSet: characters, and with `v` strings that are not one character long.
#[derive(Default, Debug)]
pub(crate) struct Members {
    pub characters: Ranges,
    pub strings: BTreeSet<Box<[u32]>>,
}

impl Members {
    pub fn unite(&mut self, mut other: Members) {
        self.characters.unite(other.characters);
        if other.strings.len() > self.strings.len() {
            std::mem::swap(&mut self.strings, &mut other.strings);
        }
        self.strings.extend(other.strings);
    }

    pub fn intersect(&mut self, other: Members) {
        self.characters.intersect(other.characters);
        self.strings.retain(|string| other.strings.contains(string));
    }

    pub fn subtract(&mut self, other: &Members) {
        self.characters.subtract(&other.characters);
        other.strings.iter().for_each(|string| {
            self.strings.remove(string);
        });
    }
}

/// A set that is asked of one character at a time: a bit for each unit of Latin-1, and the ranges above it. One of many ranges has a
/// bit for each unit of the others too.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Set {
    latin1: [u64; 4],
    above: Box<[(u32, u32)]>,
    units: Option<Units>,
}

/// Ranges that a search among them finds as fast as `Units` does.
const FEW: usize = 8;

/// A bit for each unit: which of the different pages each 256 of them are, and the pages.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Units {
    of: Box<[u8; 256]>,
    pages: Box<[[u64; 4]]>,
}

impl Units {
    fn new(ranges: &[(u32, u32)]) -> Units {
        let mut all = vec![[0_u64; 4]; 256];
        for &(first, last) in ranges.iter().take_while(|range| range.0 <= 0xFFFF) {
            let last = last.min(0xFFFF);
            for word in first / 64..=last / 64 {
                let from = first.max(word * 64) % 64;
                let to = last.min(word * 64 + 63) % 64;
                all[word as usize / 4][word as usize % 4] |=
                    u64::MAX << from & u64::MAX >> (63 - to);
            }
        }
        let mut numbers = BTreeMap::new();
        let mut pages = Vec::new();
        let of = std::array::from_fn(|page| {
            *numbers.entry(all[page]).or_insert_with(|| {
                pages.push(all[page]);
                u8::try_from(pages.len() - 1).expect("no more pages than there are")
            })
        });
        Units {
            of: Box::new(of),
            pages: pages.into(),
        }
    }

    #[inline]
    fn has(&self, unit: u16) -> bool {
        let page = &self.pages[usize::from(self.of[usize::from(unit >> 8)])];
        page[usize::from(unit >> 6 & 3)] >> (unit % 64) & 1 != 0
    }
}

impl Set {
    pub(crate) fn new(ranges: &Ranges) -> Set {
        let mut latin1 = [0; 4];
        for (first, last) in ranges.iter().take_while(|range| range.0 < 256) {
            for c in first..=last.min(255) {
                latin1[c as usize / 64] |= 1 << (c % 64);
            }
        }
        let above = ranges.iter().filter(|range| range.1 >= 256);
        let above: Box<[_]> = above.map(|(first, last)| (first.max(256), last)).collect();
        let units = (above.len() > FEW).then(|| Units::new(&above));
        Set {
            latin1,
            above,
            units,
        }
    }

    #[inline]
    pub fn has(&self, c: u32) -> bool {
        if c < 256 {
            return self.latin1[c as usize / 64] >> (c % 64) & 1 != 0;
        }
        if let (Some(units), Ok(unit)) = (&self.units, u16::try_from(c)) {
            return units.has(unit);
        }
        let after = self.above.partition_point(|range| range.0 <= c);
        after > 0 && c <= self.above[after - 1].1
    }

    /// Its characters as ranges, first and last, in order.
    pub fn ranges(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        let mut at = 0;
        let latin1 = std::iter::from_fn(move || {
            let first = (at..256).find(|&c| self.has(c))?;
            at = (first..256).find(|&c| !self.has(c)).unwrap_or(256);
            Some((first, at - 1))
        });
        latin1.chain(self.above.iter().copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two sets of small numbers, their operations beside the same ones on lists of members.
    #[test]
    fn the_operations_are_those_of_sets() {
        let mut seed = 7_u32;
        let mut below = |n: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 8) % n
        };
        for _ in 0..2000 {
            let mut make = || {
                let ranges: Vec<_> = (0..below(6))
                    .map(|_| (below(300), below(30)))
                    .map(|(a, n)| (a, a + n))
                    .collect();
                let members: BTreeSet<u32> = ranges.iter().flat_map(|&(a, b)| a..=b).collect();
                (Ranges::of(ranges), members)
            };
            let ((a, of_a), (b, of_b)) = (make(), make());
            let same = |set: &Ranges, members: BTreeSet<u32>| {
                assert_eq!(
                    (0..400).filter(|&c| set.has(c)).collect::<BTreeSet<_>>(),
                    members
                );
                let gaps = set
                    .iter()
                    .zip(set.iter().skip(1))
                    .all(|(x, y)| x.1 + 1 < y.0);
                assert!(gaps, "{set:?}: two ranges touch");
                let asked = Set::new(set);
                assert!((0..400).all(|c| asked.has(c) == set.has(c)));
                assert_eq!(Ranges::of(asked.ranges()), *set);
            };
            let mut out = a.clone();
            out.unite(b.clone());
            same(&out, &of_a | &of_b);
            let mut out = a.clone();
            out.intersect(b.clone());
            same(&out, &of_a & &of_b);
            let mut out = a.clone();
            out.subtract(&b);
            same(&out, &of_a - &of_b);
            assert!((0..400).all(|c| a.complement().has(c) != a.has(c)));
            assert_eq!(a.complement().complement(), a);
        }
    }
}
