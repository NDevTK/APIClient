//! What layout keeps, each value once and flat: a box names its children by their numbers, so it is found by its content however deep
//! it is, and nothing that lets go of a tree goes down in it (docs/renderer-design.md §15).

use crate::style::Styles;
use crate::tree::BoxNode;
use renderer_base::hash::Seeded;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::Arc;

/// A value that there is once, so its place in memory says which it is.
#[derive(Debug)]
pub struct One<T>(Arc<T>);

impl<T> One<T> {
    fn place(&self) -> usize {
        Arc::as_ptr(&self.0) as usize
    }
}

impl<T> One<T> {
    pub(crate) fn share(&self) -> Arc<T> {
        self.0.clone()
    }
}

impl<T> Clone for One<T> {
    fn clone(&self) -> One<T> {
        One(self.0.clone())
    }
}

impl<T> Deref for One<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> PartialEq for One<T> {
    fn eq(&self, other: &One<T>) -> bool {
        self.place() == other.place()
    }
}

impl<T> Eq for One<T> {}

impl<T> Hash for One<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.place().hash(state);
    }
}

/// Values of one type, each once.
#[derive(Debug)]
pub struct Ones<T>(HashMap<Arc<T>, (), Seeded>);

impl<T> Default for Ones<T> {
    fn default() -> Ones<T> {
        Ones(HashMap::default())
    }
}

impl<T: Eq + Hash> Ones<T> {
    pub fn put(&mut self, new: T) -> One<T> {
        if let Some((old, ())) = self.0.get_key_value(&new) {
            return One(old.clone());
        }
        let new = Arc::new(new);
        self.0.insert(new.clone(), ());
        One(new)
    }

    /// The same value where it was put first.
    pub fn share(&mut self, new: Arc<T>) -> Arc<T> {
        if let Some((old, ())) = self.0.get_key_value(&new) {
            return old.clone();
        }
        self.0.insert(new.clone(), ());
        new
    }
}

/// The number of a box in its `Contents`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct BoxId(u32);

/// All boxes of any tree that was made. Those that no tree has any more stay as long as the whole does, so who keeps it begins another
/// where it has grown far over the tree.
#[derive(Default)]
pub struct Contents {
    nodes: Vec<Arc<BoxNode>>,
    numbers: HashMap<Arc<BoxNode>, BoxId, Seeded>,
    pub styles: Styles,
    /// How many stamps were given: see `By::Page`.
    stamps: u64,
}

impl Contents {
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// A number that no other has.
    pub fn stamp(&mut self) -> u64 {
        self.stamps += 1;
        self.stamps
    }

    pub fn get(&self, id: BoxId) -> &Arc<BoxNode> {
        &self.nodes[id.0 as usize]
    }

    /// The number of the box that says the same.
    pub fn put(&mut self, new: BoxNode) -> BoxId {
        if let Some(id) = self.numbers.get(&new) {
            return *id;
        }
        let (new, id) = (Arc::new(new), BoxId(self.nodes.len() as u32));
        self.nodes.push(new.clone());
        self.numbers.insert(new, id);
        id
    }
}
