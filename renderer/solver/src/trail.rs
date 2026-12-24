//! What a path gathers as it goes on. A fork's two sides share what both have.

use std::rc::Rc;

/// A list that grows at its end, the last first.
#[derive(Debug)]
pub(crate) struct Trail<T>(Option<Rc<Node<T>>>);

#[derive(Debug)]
struct Node<T> {
    value: T,
    before: Trail<T>,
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
    #[must_use]
    pub fn with(&self, value: T) -> Trail<T> {
        let before = self.clone();
        Trail(Some(Rc::new(Node { value, before })))
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        let mut at = self;
        std::iter::from_fn(move || {
            let node = at.0.as_deref()?;
            at = &node.before;
            Some(&node.value)
        })
    }
}

/// The nodes are dropped one by one: as a list of lists it would take the stack its length.
impl<T> Drop for Trail<T> {
    fn drop(&mut self) {
        let mut next = self.0.take();
        while let Some(mut node) = next.and_then(Rc::into_inner) {
            next = node.before.0.take();
        }
    }
}
