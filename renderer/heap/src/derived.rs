//! What is derived from a world's records (docs/renderer-design.md §1): an answer for each of some records, which no record
//! names, no park holds and no path can miss. It is a persistent tree from places to answers, so that a fork's side takes
//! it along at once and pays for what it changes.

use crate::mem::Mem;
use crate::record::{Record, Ref};
use std::marker::PhantomData;
use std::sync::Arc;

const BITS: u32 = 6;

/// Answers of type `T` for records of type `K`. A map belongs to one world, as its handles do: a fork's other side takes a
/// clone along, and in a release build a sister world has other records at the same places.
pub struct Derived<K: ?Sized, T> {
    top: Option<Arc<Node<T>>>,
    /// The level of the top, a leaf's being 0.
    height: u32,
    of: PhantomData<fn() -> *const K>,
}

/// Up to 64 entries, those that are there in a row, and a bit for each. A leaf's are the answers of 64 places.
#[derive(Clone)]
enum Node<T> {
    Inner(u64, Vec<Arc<Node<T>>>),
    Leaf(u64, Vec<T>),
}

impl<T> Node<T> {
    fn empty(level: u32) -> Arc<Node<T>> {
        Arc::new(match level {
            0 => Node::Leaf(0, Vec::new()),
            _ => Node::Inner(0, Vec::new()),
        })
    }
}

/// Where the entry of `place` stands in the row of a node of level `level` that holds the entries `all`: its bit, its index,
/// and whether it is there.
fn entry(all: u64, place: u64, level: u32) -> (u64, usize, bool) {
    let bit = 1 << ((place >> (BITS * level)) % 64);
    let index = (all & (bit - 1)).count_ones() as usize;
    (bit, index, all & bit != 0)
}

/// The entries of a node, by their indexes among 64.
fn there(all: u64) -> impl Iterator<Item = u64> {
    (0..64).filter(move |i| all >> i & 1 != 0)
}

impl<K: ?Sized, T> Clone for Derived<K, T> {
    fn clone(&self) -> Self {
        Derived {
            top: self.top.clone(),
            ..*self
        }
    }
}

impl<K: ?Sized, T> Default for Derived<K, T> {
    fn default() -> Self {
        Derived {
            top: None,
            height: 0,
            of: PhantomData,
        }
    }
}

impl<K: Record + ?Sized, T: Clone> Derived<K, T> {
    pub fn is_empty(&self) -> bool {
        self.top.is_none()
    }

    fn covers(&self, place: u64) -> bool {
        self.top.is_some() && place >> (BITS * (self.height + 1)) == 0
    }

    /// The answer for `r`, none where nothing was derived yet.
    pub fn get(&self, r: Ref<K>) -> Option<&T> {
        let place = r.place();
        let mut node = self.top.as_deref().filter(|_| self.covers(place))?;
        let mut level = self.height;
        loop {
            match node {
                Node::Inner(all, row) => {
                    let (_, at, there) = entry(*all, place, level);
                    node = there.then(|| &*row[at])?;
                    level -= 1;
                }
                Node::Leaf(all, row) => {
                    let (_, at, there) = entry(*all, place, 0);
                    return there.then(|| &row[at]);
                }
            }
        }
    }

    /// The answer for `r` to be changed, which is `new` where there was none.
    pub fn entry(&mut self, r: Ref<K>, new: impl FnOnce() -> T) -> &mut T {
        let place = r.place();
        while !self.covers(place) {
            if let Some(top) = self.top.take() {
                self.top = Some(Arc::new(Node::Inner(1, vec![top])));
                self.height += 1;
            } else {
                self.height = place.max(1).ilog2() / BITS;
                self.top = Some(Node::empty(self.height));
            }
        }
        let mut node = self.top.as_mut().expect("a top");
        let mut level = self.height;
        loop {
            match Arc::make_mut(node) {
                Node::Inner(all, row) => {
                    let (bit, at, there) = entry(*all, place, level);
                    level -= 1;
                    if !there {
                        *all |= bit;
                        row.insert(at, Node::empty(level));
                    }
                    node = &mut row[at];
                }
                Node::Leaf(all, row) => {
                    let (bit, at, there) = entry(*all, place, 0);
                    if !there {
                        *all |= bit;
                        row.insert(at, new());
                    }
                    return &mut row[at];
                }
            }
        }
    }

    /// Forgets the answers for records that are dead. Every trace of the world is followed by this, or answers pile up that
    /// nobody can ask for.
    pub fn sweep(&mut self, mem: &Mem) {
        self.keep(|r, _| mem.stands(r));
    }

    /// Forgets the answers that `keep` refuses. What it keeps whole stays shared.
    pub fn keep(&mut self, keep: impl Fn(Ref<K>, &T) -> bool) {
        let mut dead = Vec::new();
        let mut open: Vec<_> = self.top.iter().map(|top| (top, self.height, 0)).collect();
        while let Some((node, level, from)) = open.pop() {
            match &**node {
                Node::Inner(all, row) => {
                    let each = there(*all).zip(row);
                    open.extend(
                        each.map(|(i, below)| (below, level - 1, from + (i << (BITS * level)))),
                    );
                }
                Node::Leaf(all, row) => {
                    let each = there(*all).map(|i| Ref::at(from + i)).zip(row);
                    dead.extend(each.filter(|(r, answer)| !keep(*r, answer)).map(|(r, _)| r));
                }
            }
        }
        for r in dead {
            self.remove(r);
        }
    }

    /// Forgets the answer for `r`, and with it the nodes that hold no other.
    pub fn remove(&mut self, r: Ref<K>) {
        if self.get(r).is_none() {
            return;
        }
        let place = r.place();
        /* The lowest node that holds more than the way to this answer. */
        let mut last = None;
        let mut node = self.top.as_deref();
        for level in (0..=self.height).rev() {
            let (all, below) = match node.expect("a way to the answer") {
                Node::Inner(all, row) => (*all, Some(&*row[entry(*all, place, level).1])),
                Node::Leaf(all, _) => (*all, None),
            };
            if all.count_ones() > 1 {
                last = Some(level);
            }
            node = below;
        }
        let Some(last) = last else {
            self.top = None;
            return;
        };
        let mut node = self.top.as_mut().expect("a top");
        for level in (last..=self.height).rev() {
            match Arc::make_mut(node) {
                Node::Inner(all, row) => {
                    let (bit, at, _) = entry(*all, place, level);
                    if level == last {
                        *all &= !bit;
                        row.remove(at);
                        return;
                    }
                    node = &mut row[at];
                }
                Node::Leaf(all, row) => {
                    let (bit, at, _) = entry(*all, place, 0);
                    *all &= !bit;
                    row.remove(at);
                    return;
                }
            }
        }
    }
}
