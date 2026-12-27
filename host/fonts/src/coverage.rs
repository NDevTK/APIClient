//! A set of characters (fontconfig's FcCharSet): what a font has glyphs for, and what a language is written in.

/// Ranges with both ends in, in order, and at least one character apart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Coverage(Vec<(u32, u32)>);

pub const LAST: u32 = 0x10_FFFF;

impl Coverage {
    /// The union of `ranges`, in any order and overlapping.
    pub fn of(mut ranges: Vec<(u32, u32)>) -> Coverage {
        ranges.sort_unstable();
        let mut out: Vec<(u32, u32)> = Vec::new();
        for (a, b) in ranges {
            debug_assert!(a <= b && b <= LAST, "a range of characters {a:x}-{b:x}");
            match out.last_mut() {
                Some(last) if a <= last.1.saturating_add(1) => last.1 = last.1.max(b),
                _ => out.push((a, b)),
            }
        }
        Coverage(out)
    }

    /// The set of `ranges` where they are in this type's order; None for ranges that are not.
    pub fn checked(ranges: Vec<(u32, u32)>) -> Option<Coverage> {
        let ordered = ranges.iter().all(|&(a, b)| a <= b && b <= LAST)
            && ranges.windows(2).all(|w| w[0].1 + 1 < w[1].0);
        ordered.then_some(Coverage(ranges))
    }

    pub fn ranges(&self) -> &[(u32, u32)] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn has(&self, c: u32) -> bool {
        self.range_at(c).is_some_and(|(a, _)| a <= c)
    }

    /// The first range that ends at `c` or after it.
    fn range_at(&self, c: u32) -> Option<(u32, u32)> {
        self.0.get(self.0.partition_point(|r| r.1 < c)).copied()
    }

    /// Whether every character of `other` is in this one.
    pub fn holds(&self, other: &Coverage) -> bool {
        other
            .0
            .iter()
            .all(|&(a, b)| self.range_at(b).is_some_and(|r| r.0 <= a))
    }

    /// How many characters it holds.
    pub fn count(&self) -> u32 {
        self.0.iter().map(|(a, b)| b - a + 1).sum()
    }

    pub fn with(&self, other: &Coverage) -> Coverage {
        Coverage::of([self.0.as_slice(), &other.0].concat())
    }

    pub fn without(&self, other: &Coverage) -> Coverage {
        let mut out = Vec::new();
        let mut cut = other.0.iter().copied().peekable();
        for &(mut a, b) in &self.0 {
            while a <= b {
                while cut.next_if(|r| r.1 < a).is_some() {}
                match cut.peek() {
                    Some(&(from, to)) if from <= b => {
                        if from > a {
                            out.push((a, from - 1));
                        }
                        a = to + 1;
                    }
                    _ => {
                        out.push((a, b));
                        break;
                    }
                }
            }
        }
        Coverage(out)
    }

    /// How many blocks of 256 characters it reaches into: an FcCharSet's leaves.
    pub fn pages(&self) -> usize {
        let mut last = None;
        let mut n = 0;
        for &(a, b) in &self.0 {
            let (a, b) = (a >> 8, b >> 8);
            n += (b - a + 1) as usize - usize::from(last == Some(a));
            last = Some(b);
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets() {
        let a = Coverage::of(vec![(30, 40), (1, 5), (6, 9), (35, 50)]);
        assert_eq!(a.ranges(), [(1, 9), (30, 50)]);
        assert_eq!(a.count(), 30);
        assert!(a.has(1) && a.has(9) && a.has(30) && !a.has(10) && !a.has(29) && !a.has(51));
        let b = Coverage::of(vec![(4, 6), (8, 31), (49, 60)]);
        assert_eq!(a.without(&b).ranges(), [(1, 3), (7, 7), (32, 48)]);
        assert_eq!(a.without(&a), Coverage::default());
        assert_eq!(a.with(&b).ranges(), [(1, 60)]);
        assert!(a.holds(&Coverage::of(vec![(2, 3), (50, 50)])));
        assert!(!a.holds(&b));
        assert_eq!(
            Coverage::of(vec![(0, 0), (5, 6), (0xff, 0x2ff), (0x400, 0x400)]).pages(),
            4
        );
        assert!(Coverage::checked(vec![(1, 5), (6, 7)]).is_none());
        assert!(Coverage::checked(vec![(5, 1)]).is_none());
        assert!(Coverage::checked(vec![(1, LAST + 1)]).is_none());
        assert!(Coverage::checked(vec![(1, 5), (7, LAST)]).is_some());
    }
}
