//! How much memory the frames of all decoders of a process may have together, whatever a film says of its size.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How many bytes there are yet. That of `default` has none.
#[derive(Clone, Default)]
pub struct Budget(Arc<AtomicUsize>);

impl Budget {
    pub fn new(bytes: usize) -> Budget {
        Budget(Arc::new(AtomicUsize::new(bytes)))
    }

    pub fn left(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }

    /// So many of them, or none where there are not as many.
    pub fn takes(&self, bytes: usize) -> Option<Taken> {
        let less = |left: usize| left.checked_sub(bytes);
        let taken = (self.0).try_update(Ordering::Relaxed, Ordering::Relaxed, less);
        taken.is_ok().then(|| Taken {
            of: self.clone(),
            bytes,
        })
    }
}

/// What somebody has of it, until they let go of this.
pub struct Taken {
    of: Budget,
    bytes: usize,
}

impl Drop for Taken {
    fn drop(&mut self) {
        self.of.0.fetch_add(self.bytes, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_let_go_is_there_again() {
        let budget = Budget::new(10);
        let one = budget.takes(6);
        assert!(one.is_some() && budget.takes(5).is_none());
        let other = budget.takes(4);
        assert!(other.is_some() && budget.takes(1).is_none());
        drop(one);
        assert!(budget.takes(7).is_none() && budget.takes(6).is_some());
    }
}
