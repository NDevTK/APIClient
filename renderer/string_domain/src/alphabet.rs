//! The characters a string can hold, and which of them the tests of a search tell apart.

use std::collections::{BTreeMap, HashMap};

/// The characters a source can carry, as ranges of code points in order. A surrogate among them is one that stands alone.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Alphabet(Box<[(u32, u32)]>);

const LAST: u32 = 0x10_FFFF;

impl Alphabet {
    /// Every String of §6.1.4 The String Type.
    pub fn any() -> Alphabet {
        Alphabet([(0, LAST)].into())
    }

    /// The characters of the ranges, first and last, which are in order and apart.
    pub fn of(ranges: impl IntoIterator<Item = (u32, u32)>) -> Alphabet {
        let ranges: Box<[(u32, u32)]> = ranges.into_iter().collect();
        assert!(
            ranges
                .iter()
                .all(|range| range.0 <= range.1 && range.1 <= LAST),
            "a range past the last code point"
        );
        assert!(
            ranges.windows(2).all(|two| two[0].1 < two[1].0),
            "ranges out of order"
        );
        Alphabet(ranges)
    }
}

/// The units of a character.
pub(crate) fn units(c: u32) -> impl Iterator<Item = u16> {
    let pair = c
        .checked_sub(0x1_0000)
        .map(|c| [0xD800 | (c >> 10) as u16, 0xDC00 | (c & 0x3FF) as u16]);
    let one = if pair.is_none() { Some(c as u16) } else { None };
    pair.into_iter().flatten().chain(one)
}

pub(crate) fn is_lead(c: u32) -> bool {
    (0xD800..0xDC00).contains(&c)
}

pub(crate) fn is_trail(c: u32) -> bool {
    (0xDC00..0xE000).contains(&c)
}

/// What a text is made of first where several serve: what a person would write.
const PREFERRED: [(u32, u32); 7] = [
    (0x61, 0x7A),
    (0x30, 0x39),
    (0x41, 0x5A),
    (0x2D, 0x2E),
    (0x5F, 0x5F),
    (0x20, 0x7E),
    (0xA1, 0xD7FF),
];

/// Groups the characters by the sets that hold them. Each set has a number drawn from its place, and a character's group is
/// that of the numbers of its sets taken together, 128 bits, so two groups are never taken for one.
#[derive(Clone, Default, Debug)]
pub(crate) struct Classes {
    /// Where the sets that hold a character change, and by which numbers.
    edges: BTreeMap<u32, u128>,
    sets: u64,
}

/// SplitMix64's mixing of a counter.
fn mix(n: u64) -> u64 {
    let mut z = n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Classes {
    fn name(&mut self) -> u128 {
        self.sets += 1;
        u128::from(mix(self.sets * 2)) << 64 | u128::from(mix(self.sets * 2 + 1))
    }

    fn edge(&mut self, at: u32, name: u128) {
        *self.edges.entry(at).or_default() ^= name;
    }

    /// Adds a set of code points.
    pub fn characters(&mut self, ranges: impl IntoIterator<Item = (u32, u32)>) {
        let name = self.name();
        for (first, last) in ranges {
            self.edge(first, name);
            self.edge(last + 1, name);
        }
    }

    /// Adds a set of units, which holds a character past the BMP by its two units, each for itself.
    pub fn units(&mut self, ranges: impl IntoIterator<Item = (u32, u32)>) {
        let (own, lead, trail) = (self.name(), self.name(), self.name());
        for (first, last) in ranges {
            self.edge(first, own);
            self.edge(last + 1, own);
            let (from, to) = (first.max(0xD800), last.min(0xDBFF));
            if from <= to {
                self.edge(0x1_0000 + ((from - 0xD800) << 10), lead);
                self.edge(0x1_0000 + ((to + 1 - 0xD800) << 10), lead);
            }
            let (from, to) = (first.max(0xDC00), last.min(0xDFFF));
            match from <= to {
                true if (from, to) == (0xDC00, 0xDFFF) => {
                    self.edge(0x1_0000, trail);
                    self.edge(LAST + 1, trail);
                }
                true => (0..0x400)
                    .map(|block| 0x1_0000 + (block << 10))
                    .for_each(|block| {
                        self.edge(block + (from - 0xDC00), trail);
                        self.edge(block + (to + 1 - 0xDC00), trail);
                    }),
                false => {}
            }
        }
    }

    /// Whether no set tells these characters apart.
    pub fn is_one(&self, characters: impl IntoIterator<Item = u32>) -> bool {
        let group = |c: u32| {
            self.edges
                .range(..=c)
                .fold(0, |group, (_, name)| group ^ name)
        };
        let mut groups = characters.into_iter().map(group);
        let first = groups.next();
        groups.all(|group| Some(group) == first)
    }

    /// One character of each group the alphabet has, the preferred first.
    pub fn representatives(&self, alphabet: &Alphabet) -> Vec<u32> {
        let mut best: HashMap<u128, (usize, u32)> = HashMap::new();
        let mut take = |group: u128, first: u32, last: u32| {
            let after = alphabet.0.partition_point(|range| range.1 < first);
            for &(from, to) in alphabet.0[after..]
                .iter()
                .take_while(|range| range.0 <= last)
            {
                let (from, to) = (from.max(first), to.min(last));
                let found = PREFERRED
                    .iter()
                    .enumerate()
                    .find(|(_, p)| p.0.max(from) <= p.1.min(to));
                let choice =
                    found.map_or((PREFERRED.len(), from), |(rank, p)| (rank, p.0.max(from)));
                best.entry(group)
                    .and_modify(|old| *old = choice.min(*old))
                    .or_insert(choice);
            }
        };
        // A lead and a trail that stand alone are read apart from every other character, so no group holds both.
        let surrogates = [(0xD800, 1), (0xDC00, 3), (0xE000, 2)];
        let (mut group, mut at) = (0_u128, 0);
        let mut edges = self.edges.clone();
        for (edge, name) in surrogates {
            *edges.entry(edge).or_default() ^= name;
        }
        for (edge, name) in edges {
            if edge > at {
                take(group, at, edge - 1);
            }
            (group, at) = (group ^ name, edge);
        }
        if at <= LAST {
            take(group, at, LAST);
        }
        let mut all: Vec<_> = best.into_values().collect();
        all.sort_unstable();
        all.into_iter().map(|(_, c)| c).collect()
    }
}
