//! quiche/quic/core/quic_interval.h at 0b2bc13f: the half-open interval [min, max) over an ordered type. An
//! interval whose max is not above its min is empty, and all empty intervals are equal.

use std::cmp::Ordering;
use std::fmt;
use std::ops::Sub;

#[derive(Clone, Copy, Default)]
pub struct QuicInterval<T> {
    /// Inclusive lower bound.
    min: T,
    /// Exclusive upper bound.
    max: T,
}

impl<T: PartialOrd + Clone> QuicInterval<T> {
    pub fn new(min: T, max: T) -> Self {
        Self { min, max }
    }

    pub fn min(&self) -> &T {
        &self.min
    }

    pub fn max(&self) -> &T {
        &self.max
    }

    pub fn set_min(&mut self, t: T) {
        self.min = t;
    }

    pub fn set_max(&mut self, t: T) {
        self.max = t;
    }

    pub fn set(&mut self, min: T, max: T) {
        self.set_min(min);
        self.set_max(max);
    }

    pub fn empty(&self) -> bool {
        self.min >= self.max
    }

    /// max - min, or 0 (T's zero difference) for an empty interval.
    pub fn length<D>(&self) -> D
    where
        T: Sub<Output = D>,
    {
        let top = if self.empty() {
            self.min.clone()
        } else {
            self.max.clone()
        };
        top - self.min.clone()
    }

    pub fn contains(&self, t: &T) -> bool {
        self.min <= *t && self.max > *t
    }

    /// Whether `i` lies within this interval; never for an empty one on either side.
    pub fn contains_interval(&self, i: &QuicInterval<T>) -> bool {
        !self.empty() && !i.empty() && self.min <= i.min && self.max >= i.max
    }

    pub fn intersects(&self, i: &QuicInterval<T>) -> bool {
        !self.empty() && !i.empty() && self.min < i.max && self.max > i.min
    }

    /// The intersection, when the two intersect.
    pub fn intersection(&self, i: &QuicInterval<T>) -> Option<QuicInterval<T>> {
        if !self.intersects(i) {
            return None;
        }
        let min = if self.min >= i.min {
            self.min.clone()
        } else {
            i.min.clone()
        };
        let max = if self.max <= i.max {
            self.max.clone()
        } else {
            i.max.clone()
        };
        Some(QuicInterval::new(min, max))
    }

    /// Narrows this interval to its intersection with `i`; whether it changed. An empty interval stays as it is.
    pub fn intersect_with(&mut self, i: &QuicInterval<T>) -> bool {
        if self.empty() {
            return false;
        }
        let mut modified = false;
        if i.min > self.min {
            self.set_min(i.min.clone());
            modified = true;
        }
        if i.max < self.max {
            self.set_max(i.max.clone());
            modified = true;
        }
        modified
    }

    /// Whether the two are empty or apart with a gap: adjacent intervals are not separated.
    pub fn separated(&self, other: &QuicInterval<T>) -> bool {
        if self.empty() || other.empty() {
            return true;
        }
        other.max < self.min || self.max < other.min
    }

    /// Widens this interval to cover `i` as well; whether it changed.
    pub fn spanning_union(&mut self, i: &QuicInterval<T>) -> bool {
        if i.empty() {
            return false;
        }
        if self.empty() {
            *self = i.clone();
            return true;
        }
        let mut modified = false;
        if i.min < self.min {
            self.set_min(i.min.clone());
            modified = true;
        }
        if i.max > self.max {
            self.set_max(i.max.clone());
            modified = true;
        }
        modified
    }
}

impl<T: PartialOrd + Clone + Default> QuicInterval<T> {
    /// Makes the interval [T(), T()).
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The parts of this interval outside `i`, appended to `difference`; whether the two intersect.
    pub fn difference_into(
        &self,
        i: &QuicInterval<T>,
        difference: &mut Vec<QuicInterval<T>>,
    ) -> bool {
        let (lo, hi, intersects) = self.difference(i);
        difference.extend([lo, hi].into_iter().filter(|part| !part.empty()));
        intersects
    }

    /// The parts of this interval below and above `i`, each empty when there is none, and whether the two
    /// intersect.
    pub fn difference(&self, i: &QuicInterval<T>) -> (QuicInterval<T>, QuicInterval<T>, bool) {
        let none = QuicInterval::default;
        if self.empty() {
            return (none(), none(), false);
        }
        if i.empty() {
            return (self.clone(), none(), false);
        }
        if self.min < i.max && self.min >= i.min && self.max > i.max {
            return (
                none(),
                QuicInterval::new(i.max.clone(), self.max.clone()),
                true,
            );
        }
        if self.max > i.min && self.max <= i.max && self.min < i.min {
            return (
                QuicInterval::new(self.min.clone(), i.min.clone()),
                none(),
                true,
            );
        }
        if self.min < i.min && self.max > i.max {
            return (
                QuicInterval::new(self.min.clone(), i.min.clone()),
                QuicInterval::new(i.max.clone(), self.max.clone()),
                true,
            );
        }
        if self.min >= i.min && self.max <= i.max {
            // This interval lies within `i`.
            return (none(), none(), true);
        }
        // No intersection.
        (self.clone(), none(), false)
    }
}

/// MakeQuicInterval.
pub fn make_quic_interval<T: PartialOrd + Clone>(lhs: T, rhs: T) -> QuicInterval<T> {
    QuicInterval::new(lhs, rhs)
}

impl<T: PartialOrd + Clone> PartialEq for QuicInterval<T> {
    fn eq(&self, other: &Self) -> bool {
        let (ae, be) = (self.empty(), other.empty());
        if ae && be {
            return true;
        }
        if ae != be {
            return false;
        }
        self.min == other.min && self.max == other.max
    }
}

impl<T: PartialOrd + Clone> QuicInterval<T> {
    /// quiche's operator<: by min, then the longer interval first. It reads only T's `<`, so it orders intervals
    /// of a type without `==` too.
    pub fn less_than(&self, other: &Self) -> bool {
        self.min < other.min
            || (!matches!(other.min.partial_cmp(&self.min), Some(Ordering::Less))
                && other.max < self.max)
    }
}

impl<T: fmt::Display> fmt::Display for QuicInterval<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}, {})", self.min, self.max)
    }
}

impl<T: fmt::Debug> fmt::Debug for QuicInterval<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{:?}, {:?})", self.min, self.max)
    }
}
