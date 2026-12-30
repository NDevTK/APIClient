//! What a path gathers as it goes on. A fork's two sides share what both have.

use std::cell::Cell;
use std::rc::Rc;

/// A list that grows at its end, the last first.
#[derive(Debug)]
pub(crate) struct Trail<T>(Option<Rc<Node<T>>>);

#[derive(Debug)]
struct Node<T> {
    value: T,
    before: Trail<T>,
    /// One further before it, so that each place is found from the end in as many steps as the logarithm of their count: E. W. Myers,
    /// "An applicative random-access stack".
    far: Trail<T>,
    /// How many stand before it.
    at: u32,
}

thread_local! {
    static WALKED: Cell<u64> = const { Cell::new(0) };
}

/// How many steps the trails of this thread were walked since this was asked last, in a build with checks.
pub(crate) fn walked() -> u64 {
    WALKED.take()
}

impl<T> Default for Trail<T> {
    fn default() -> Trail<T> {
        Trail(None)
    }
}

impl<T> Clone for Trail<T> {
    fn clone(&self) -> Trail<T> {
        Trail(self.0.clone())
    }
}

impl<T> Trail<T> {
    pub fn len(&self) -> u32 {
        self.0.as_ref().map_or(0, |last| last.at + 1)
    }

    /// The trail that the last of this one skips to.
    fn far(&self) -> &Trail<T> {
        self.0.as_ref().map_or(self, |last| &last.far)
    }

    #[must_use]
    pub fn with(&self, value: T) -> Trail<T> {
        let before = self.clone();
        let (one, two) = (self.far(), self.far().far());
        // Two skips of the same length become one over both.
        let far = match self.len() - one.len() == one.len() - two.len() {
            true => two.clone(),
            false => before.clone(),
        };
        let at = self.len();
        Trail(Some(Rc::new(Node {
            value,
            before,
            far,
            at,
        })))
    }

    /// Whether it is the very same list, and not one that has the same in it.
    pub fn is_same(&self, other: &Trail<T>) -> bool {
        match (&self.0, &other.0) {
            (Some(one), Some(other)) => Rc::ptr_eq(one, other),
            (one, other) => one.is_none() && other.is_none(),
        }
    }

    /// The list as it was when it had so many.
    pub fn first(&self, count: u32) -> Trail<T> {
        let mut last = self;
        while let Some(node) = last.0.as_deref().filter(|node| node.at >= count) {
            last = match node.far.len() >= count {
                true => &node.far,
                false => &node.before,
            };
        }
        last.clone()
    }

    /// The one that so many stand before.
    pub fn get(&self, at: u32) -> Option<&T> {
        let mut last = self.0.as_deref()?;
        if at > last.at {
            return None;
        }
        while last.at > at {
            let next = match last.far.len() > at {
                true => &last.far,
                false => &last.before,
            };
            last = next.0.as_deref().expect("so many stand before it");
        }
        Some(&last.value)
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        let mut at = self;
        std::iter::from_fn(move || {
            let node = at.0.as_deref()?;
            if cfg!(debug_assertions) {
                WALKED.set(WALKED.get() + 1);
            }
            at = &node.before;
            Some(&node.value)
        })
    }
}

/// The nodes are dropped one by one: as a list of lists it would take the stack its length. What one skips to is held by those before it.
impl<T> Drop for Trail<T> {
    fn drop(&mut self) {
        let mut next = self.0.take();
        while let Some(mut node) = next.and_then(Rc::into_inner) {
            next = node.before.0.take();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Trail;

    #[test]
    fn each_place_is_found() {
        let mut all = Trail::default();
        for i in 0..300 {
            assert_eq!((all.len(), all.get(i)), (i, None));
            all = all.with(i);
            assert!((0..=i).all(|at| all.get(at) == Some(&at)));
            let mut parts = (0..=i + 1).map(|count| (count, all.first(count)));
            assert!(
                parts.all(|(count, part)| part.len() == count && all.first(count).is_same(&part))
            );
        }
        assert!(all.iter().copied().eq((0..300).rev()));
    }

    #[test]
    fn a_long_one_goes_without_its_length_of_stack() {
        let all = (0..1_000_000).fold(Trail::default(), |all, i| all.with(i));
        let other = all.clone();
        drop(all);
        assert_eq!(other.get(500_000), Some(&500_000));
    }
}
