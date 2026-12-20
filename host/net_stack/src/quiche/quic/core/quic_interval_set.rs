//! quiche/quic/core/quic_interval_set.h at 0b2bc13f: a set of values held as the fewest half-open intervals,
//! sorted by min, each non-empty, and no two intersecting or adjacent. Chrome backs it with base::flat_set
//! (net/third_party/quiche/overrides/quiche_platform_impl/quiche_containers_impl.h), a sorted vector, which the
//! Vec here is; so an interval's bounds can change in place where quiche needs a const_cast.
//!
//! quiche's iterator-returning lookups (Find, LowerBound, UpperBound) return the interval, or None for end().

use std::cmp::Ordering;
use std::fmt;

use super::quic_interval::QuicInterval;

#[derive(Clone)]
pub struct QuicIntervalSet<T> {
    /// Non-empty, pairwise disjoint, non-adjacent, ascending by min.
    intervals: Vec<QuicInterval<T>>,
}

impl<T> Default for QuicIntervalSet<T> {
    fn default() -> Self {
        Self {
            intervals: Vec::new(),
        }
    }
}

impl<T: PartialOrd + Clone + Default> QuicIntervalSet<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// The set holding `interval`, or the empty set when the interval is empty.
    pub fn from_interval(interval: QuicInterval<T>) -> Self {
        let mut set = Self::new();
        set.add(interval);
        set
    }

    /// The set holding [min, max).
    pub fn from_range(min: T, max: T) -> Self {
        Self::from_interval(QuicInterval::new(min, max))
    }

    pub fn clear(&mut self) {
        self.intervals.clear();
    }

    /// The number of disjoint intervals.
    pub fn size(&self) -> usize {
        self.intervals.len()
    }

    pub fn empty(&self) -> bool {
        self.intervals.is_empty()
    }

    /// The smallest interval holding every interval in the set; the empty interval T() for the empty set.
    pub fn spanning_interval(&self) -> QuicInterval<T> {
        let mut result = QuicInterval::default();
        if let (Some(first), Some(last)) = (self.intervals.first(), self.intervals.last()) {
            result.set_min(first.min().clone());
            result.set_max(last.max().clone());
        }
        result
    }

    /// Adds `interval`, coalescing every interval it touches; the empty interval adds nothing.
    pub fn add(&mut self, interval: QuicInterval<T>) {
        if interval.empty() {
            return;
        }
        let mut it = self.lower_bound_index(interval.min());
        let mut the_union = interval;
        if it != 0 {
            it -= 1;
            if self.intervals[it].separated(&the_union) {
                it += 1;
            }
        }
        // Every interval from `start` up to `it` merges; those before stay below the union and those from `it`
        // on stay above it, so the union takes their place at `start`.
        let start = it;
        while it != self.intervals.len() && !self.intervals[it].separated(&the_union) {
            the_union.spanning_union(&self.intervals[it]);
            it += 1;
        }
        self.intervals.splice(start..it, std::iter::once(the_union));
        debug_assert!(
            self.valid(),
            "add left the intervals unsorted, empty or adjacent"
        );
    }

    pub fn add_range(&mut self, min: T, max: T) {
        self.add(QuicInterval::new(min, max));
    }

    /// add, extending the last interval in place when `interval` starts within it or at its max. The
    /// quic_interval_set_enable_add_optimization protocol flag is fixed at its external value, true.
    pub fn add_optimized_for_append(&mut self, interval: QuicInterval<T>) {
        let Some(last_interval) = self.intervals.last_mut() else {
            self.add(interval);
            return;
        };
        if interval.min() < last_interval.min() || interval.min() > last_interval.max() {
            self.add(interval);
            return;
        }
        if interval.max() <= last_interval.max() {
            // The last interval holds `interval`.
            return;
        }
        last_interval.set_max(interval.max().clone());
    }

    pub fn add_optimized_for_append_range(&mut self, min: T, max: T) {
        self.add_optimized_for_append(QuicInterval::new(min, max));
    }

    /// Removes the first interval; the set must not be empty.
    pub fn pop_front(&mut self) {
        debug_assert!(!self.empty(), "pop_front on an empty set");
        self.intervals.remove(0);
    }

    /// Removes every value below `value`: an interval wholly below goes, and one that straddles it starts at it.
    /// Whether any interval was trimmed. The maxes ascend, so those wholly below are a prefix.
    pub fn trim_less_than(&mut self, value: &T) -> bool {
        let below = self.intervals.partition_point(|i| i.max() <= value);
        self.intervals.drain(..below);
        let mut trimmed = below != 0;
        if let Some(first_interval) = self.intervals.first_mut()
            && first_interval.min() < value
        {
            first_interval.set_min(value.clone());
            trimmed = true;
        }
        trimmed
    }

    /// Whether some interval holds `value`.
    pub fn contains(&self, value: &T) -> bool {
        self.find(value).is_some()
    }

    /// Whether one interval wholly holds `interval`; never for the empty interval, as QuicInterval's
    /// contains_interval says.
    pub fn contains_interval(&self, interval: &QuicInterval<T>) -> bool {
        self.find_interval(interval).is_some()
    }

    /// Whether each interval of `other` lies wholly within some interval here; never for an empty `other`.
    pub fn contains_set(&self, other: &QuicIntervalSet<T>) -> bool {
        if !self
            .spanning_interval()
            .contains_interval(&other.spanning_interval())
        {
            return false;
        }
        other.intervals.iter().all(|i| self.contains_interval(i))
    }

    pub fn contains_range(&self, min: T, max: T) -> bool {
        self.contains_interval(&QuicInterval::new(min, max))
    }

    /// Whether some interval here intersects some interval of `other`, in O(n + m).
    pub fn intersects(&self, other: &QuicIntervalSet<T>) -> bool {
        let (mut mine, mut theirs) = (0, 0);
        while mine != self.intervals.len() && theirs != other.intervals.len() {
            let (m, t) = (&self.intervals[mine], &other.intervals[theirs]);
            if m.intersects(t) {
                return true;
            } else if m.less_than(t) {
                mine += 1;
            } else {
                theirs += 1;
            }
        }
        false
    }

    /// The interval holding `value`. Only the interval with the largest min not above `value` can.
    pub fn find(&self, value: &T) -> Option<&QuicInterval<T>> {
        let it = self.upper_bound_index(value);
        if it == 0 {
            return None;
        }
        let candidate = &self.intervals[it - 1];
        candidate.contains(value).then_some(candidate)
    }

    /// The interval wholly holding `probe`; None for an empty probe.
    pub fn find_interval(&self, probe: &QuicInterval<T>) -> Option<&QuicInterval<T>> {
        let it = self.upper_bound_index(probe.min());
        if it == 0 {
            return None;
        }
        let candidate = &self.intervals[it - 1];
        candidate.contains_interval(probe).then_some(candidate)
    }

    pub fn find_range(&self, min: T, max: T) -> Option<&QuicInterval<T>> {
        self.find_interval(&QuicInterval::new(min, max))
    }

    /// The first interval that holds `value` or lies above it.
    pub fn lower_bound(&self, value: &T) -> Option<&QuicInterval<T>> {
        let mut it = self.lower_bound_index(value);
        // lower_bound_index compares mins alone, so the interval before may still hold `value`.
        if it != 0 && self.intervals[it - 1].contains(value) {
            it -= 1;
        }
        self.intervals.get(it)
    }

    /// The first interval lying above `value`.
    pub fn upper_bound(&self, value: &T) -> Option<&QuicInterval<T>> {
        self.intervals.get(self.upper_bound_index(value))
    }

    /// Whether no value of `interval` is in the set; always for the empty interval.
    pub fn is_disjoint(&self, interval: &QuicInterval<T>) -> bool {
        if interval.empty() {
            return true;
        }
        let it = self.upper_bound_index(interval.min());
        if it != self.intervals.len() && interval.max() > self.intervals[it].min() {
            return false;
        }
        if it == 0 {
            return true;
        }
        self.intervals[it - 1].max() <= interval.min()
    }

    /// Adds every value of `other`.
    pub fn union(&mut self, other: &QuicIntervalSet<T>) {
        for interval in &other.intervals {
            self.add(interval.clone());
        }
    }

    /// Keeps only the values also in `other`.
    pub fn intersection(&mut self, other: &QuicIntervalSet<T>) {
        if !self
            .spanning_interval()
            .intersects(&other.spanning_interval())
        {
            self.intervals.clear();
            return;
        }
        // No interval before the candidate can intersect any of `other`'s.
        let candidate = self.find_intersection_candidate(&other.intervals[0]);
        self.intervals.drain(..candidate);
        let mut mine = 0;
        let mut theirs = other.find_intersection_candidate(&self.intervals[0]);

        while self.find_next_intersecting_pair_and_erase_holes(other, &mut mine, &mut theirs) {
            // `mine` gives way to its intersections with the run of `other`'s intervals from `theirs` that meet
            // it. The last of that run may also meet the next of mine, so `theirs` steps back onto it.
            let i = self.intervals.remove(mine);
            let mut last_inserted = None;
            while let Some(intersection) =
                other.intervals.get(theirs).and_then(|t| i.intersection(t))
            {
                last_inserted = Some(self.insert(intersection));
                theirs += 1;
            }
            let Some(last_inserted) = last_inserted else {
                unreachable!("an intersecting pair yielded no intersection");
            };
            theirs -= 1;
            mine = last_inserted + 1;
        }
        debug_assert!(
            self.valid(),
            "intersection left the intervals unsorted, empty or adjacent"
        );
    }

    /// Removes the values of `interval`.
    pub fn difference_interval(&mut self, interval: &QuicInterval<T>) {
        if !self.spanning_interval().intersects(interval) {
            return;
        }
        self.difference(&QuicIntervalSet::from_interval(interval.clone()));
    }

    pub fn difference_range(&mut self, min: T, max: T) {
        self.difference_interval(&QuicInterval::new(min, max));
    }

    /// Removes the values of `other`, in O(n + m): the result is built in order, never edited in place.
    pub fn difference(&mut self, other: &QuicIntervalSet<T>) {
        if self.empty() {
            return;
        }
        let mut result = Vec::new();
        let mut mine = 0;
        let mut myinterval = self.intervals[0].clone();
        let mut theirs = 0;
        while mine != self.intervals.len() {
            // `myinterval` is a non-empty suffix of the interval at `mine`.
            debug_assert!(!myinterval.empty());
            debug_assert!(myinterval.max() == self.intervals[mine].max());
            match other.intervals.get(theirs) {
                // Wholly below theirs (or theirs are spent): keep it.
                None => {
                    result.push(myinterval.clone());
                    myinterval.clear();
                }
                Some(t) if myinterval.max() <= t.min() => {
                    result.push(myinterval.clone());
                    myinterval.clear();
                }
                // Wholly above theirs: that one cannot touch anything of mine again.
                Some(t) if t.max() <= myinterval.min() => theirs += 1,
                // Starts below theirs: keep the prefix, cut the rest.
                Some(t) if myinterval.min() < t.min() => {
                    result.push(QuicInterval::new(myinterval.min().clone(), t.min().clone()));
                    myinterval.set_min(t.max().clone());
                }
                // Starts within theirs: cut.
                Some(t) => myinterval.set_min(t.max().clone()),
            }
            if myinterval.empty() {
                mine += 1;
                if let Some(next) = self.intervals.get(mine) {
                    myinterval = next.clone();
                }
            }
        }
        self.intervals = result;
        debug_assert!(
            self.valid(),
            "difference left the intervals unsorted, empty or adjacent"
        );
    }

    /// Makes the set hold the values of [min, max) that it does not hold now.
    pub fn complement(&mut self, min: T, max: T) {
        let mut span = QuicIntervalSet::from_range(min, max);
        span.difference(self);
        std::mem::swap(&mut self.intervals, &mut span.intervals);
    }

    /// The intervals in ascending order; rev() walks them from the last.
    pub fn iter(&self) -> std::slice::Iter<'_, QuicInterval<T>> {
        self.intervals.iter()
    }

    /// Replaces the set with the union of `intervals`.
    pub fn assign<I: IntoIterator<Item = QuicInterval<T>>>(&mut self, intervals: I) {
        self.clear();
        for interval in intervals {
            self.add(interval);
        }
    }

    /// The first interval whose min is not below `point`: base::flat_set's lower_bound under IntervalLess.
    fn lower_bound_index(&self, point: &T) -> usize {
        self.intervals.partition_point(|a| a.min() < point)
    }

    /// The first interval whose min is above `point`: base::flat_set's upper_bound under IntervalLess.
    fn upper_bound_index(&self, point: &T) -> usize {
        self.intervals
            .partition_point(|a| !matches!(point.partial_cmp(a.min()), Some(Ordering::Less)))
    }

    /// base::flat_set's insert under IntervalLess, of an interval no member shares a min with; its index.
    fn insert(&mut self, interval: QuicInterval<T>) -> usize {
        let at = self.lower_bound_index(interval.min());
        debug_assert!(
            self.intervals
                .get(at)
                .is_none_or(|next| interval.min() < next.min()),
            "an interval with the same min is already in the set"
        );
        self.intervals.insert(at, interval);
        at
    }

    /// The last interval whose min is not above `interval`'s, or the first: none before it can intersect
    /// `interval` or anything after it. The set must not be empty.
    fn find_intersection_candidate(&self, interval: &QuicInterval<T>) -> usize {
        self.upper_bound_index(interval.min()).saturating_sub(1)
    }

    /// Advances `mine` and `theirs` to the next pair that intersects, erasing the intervals of mine it passes
    /// (the holes) and, when theirs run out, every interval of mine from `mine` on. Whether a pair was found.
    fn find_next_intersecting_pair_and_erase_holes(
        &mut self,
        y: &QuicIntervalSet<T>,
        mine: &mut usize,
        theirs: &mut usize,
    ) -> bool {
        if *mine == self.intervals.len() || *theirs == y.intervals.len() {
            return false;
        }
        while !self.intervals[*mine].intersects(&y.intervals[*theirs]) {
            let erase_first = *mine;
            // Skip mine that end before theirs starts.
            while *mine != self.intervals.len()
                && self.intervals[*mine].max() <= y.intervals[*theirs].min()
            {
                *mine += 1;
            }
            self.intervals.drain(erase_first..*mine);
            *mine = erase_first;
            if *mine == self.intervals.len() {
                return false;
            }
            // Skip theirs that end before mine starts.
            while *theirs != y.intervals.len()
                && y.intervals[*theirs].max() <= self.intervals[*mine].min()
            {
                *theirs += 1;
            }
            if *theirs == y.intervals.len() {
                self.intervals.truncate(*mine);
                return false;
            }
        }
        true
    }

    /// Whether every interval is non-empty and each lies below the next with a gap.
    fn valid(&self) -> bool {
        self.intervals.iter().all(|i| i.min() < i.max())
            && self
                .intervals
                .windows(2)
                .all(|pair| pair[0].max() < pair[1].min())
    }
}

impl<T: PartialOrd + Clone + Default> FromIterator<QuicInterval<T>> for QuicIntervalSet<T> {
    fn from_iter<I: IntoIterator<Item = QuicInterval<T>>>(intervals: I) -> Self {
        let mut set = Self::new();
        set.assign(intervals);
        set
    }
}

impl<'a, T> IntoIterator for &'a QuicIntervalSet<T> {
    type Item = &'a QuicInterval<T>;
    type IntoIter = std::slice::Iter<'a, QuicInterval<T>>;
    fn into_iter(self) -> Self::IntoIter {
        self.intervals.iter()
    }
}

/// Member-wise, since no member is empty.
impl<T: PartialOrd + Clone> PartialEq for QuicIntervalSet<T> {
    fn eq(&self, other: &Self) -> bool {
        self.intervals.len() == other.intervals.len()
            && self
                .intervals
                .iter()
                .zip(&other.intervals)
                .all(|(a, b)| a.min() == b.min() && a.max() == b.max())
    }
}

/// "{ [a1, b1) [a2, b2) }", in ascending order; "{ }" for the empty set.
impl<T: fmt::Display> fmt::Display for QuicIntervalSet<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("{")?;
        for interval in &self.intervals {
            write!(f, " {interval}")?;
        }
        f.write_str(" }")
    }
}

impl<T: fmt::Debug> fmt::Debug for QuicIntervalSet<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("{")?;
        for interval in &self.intervals {
            write!(f, " {interval:?}")?;
        }
        f.write_str(" }")
    }
}
