//! A list that only grows and never moves what is on it, so that threads read it without a lock while one adds.

use std::sync::OnceLock;

/// Slots of the first segment; each later one is twice the one before.
const FIRST: usize = 64;
const SEGMENTS: usize = 26;

pub struct Shelf<T> {
    segments: [OnceLock<Box<[OnceLock<T>]>>; SEGMENTS],
}

fn place(index: u32) -> (usize, usize) {
    let at = index as usize + FIRST;
    let segment = (at.ilog2() - FIRST.ilog2()) as usize;
    (segment, at - (FIRST << segment))
}

impl<T> Default for Shelf<T> {
    fn default() -> Shelf<T> {
        Shelf::new()
    }
}

impl<T> Shelf<T> {
    pub fn new() -> Shelf<T> {
        Shelf {
            segments: [const { OnceLock::new() }; SEGMENTS],
        }
    }

    #[inline]
    pub fn get(&self, index: u32) -> &T {
        let (segment, at) = place(index);
        self.segments[segment]
            .get()
            .and_then(|s| s[at].get())
            .expect("a store number was given out before its content stood")
    }

    /// The value at `index`, if one was put there.
    #[inline]
    pub fn find(&self, index: u32) -> Option<&T> {
        let (segment, at) = place(index);
        self.segments[segment].get().and_then(|s| s[at].get())
    }

    /// Puts `value` at `index`, the first free one; who adds holds the lock of the index that gave the number out.
    pub fn put(&self, index: u32, value: T) {
        let (segment, at) = place(index);
        let slots = self.segments[segment]
            .get_or_init(|| (0..FIRST << segment).map(|_| OnceLock::new()).collect());
        assert!(
            slots[at].set(value).is_ok(),
            "a store number is given out twice"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::Shelf;

    #[test]
    fn what_was_put_stays_where_it_is_across_segments() {
        let shelf = Shelf::new();
        shelf.put(0, 0);
        let first: *const u32 = shelf.get(0);
        (1..1000).for_each(|i| shelf.put(i, i * 3));
        assert!((0..1000).all(|i| *shelf.get(i) == i * 3));
        assert!(std::ptr::eq(first, shelf.get(0)));
    }
}
