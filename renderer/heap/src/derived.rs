//! What is derived from a world's records (docs/renderer-design.md §1): an answer for each of some records, which no record
//! names, no park holds and no path can miss. It is a persistent tree from places to answers, so that a fork's side takes
//! it along at once and pays for what it changes.

use crate::mem::Mem;
use crate::record::{Record, Ref};
use crate::world::{Heap, Held};
use std::marker::PhantomData;
use std::sync::Arc;

const BITS: u32 = 6;

/// Answers of type `T` for records of type `K`. A map belongs to one world, as its handles do: a fork's other side takes a
/// clone along, and in a release build a sister world has other records at the same places. Its memory counts against the
/// heap's ceiling, but for what an answer itself points at.
pub struct Derived<K: ?Sized, T> {
    heap: Arc<Heap>,
    top: Option<Arc<Node<T>>>,
    /// The level of the top, a leaf's being 0.
    height: u32,
    of: PhantomData<fn() -> *const K>,
}

/// Up to 64 entries, those that are there in a row, and a bit for each.
struct Node<T> {
    all: u64,
    row: Row<T>,
    held: Held,
}

#[derive(Clone)]
enum Row<T> {
    Inner(Vec<Arc<Node<T>>>),
    /// The answers of 64 places.
    Leaf(Vec<T>),
}

impl<T> Node<T> {
    fn new(heap: &Arc<Heap>, all: u64, row: Row<T>) -> Arc<Node<T>> {
        let held = Held::new(heap, 0);
        let mut node = Node { all, row, held };
        node.count();
        Arc::new(node)
    }

    fn empty(heap: &Arc<Heap>, level: u32) -> Arc<Node<T>> {
        let row = match level {
            0 => Row::Leaf(Vec::new()),
            _ => Row::Inner(Vec::new()),
        };
        Node::new(heap, 0, row)
    }

    fn inner(&mut self) -> &mut Vec<Arc<Node<T>>> {
        match &mut self.row {
            Row::Inner(row) => row,
            Row::Leaf(_) => unreachable!("a leaf above the lowest level"),
        }
    }

    fn leaf(&mut self) -> &mut Vec<T> {
        match &mut self.row {
            Row::Leaf(row) => row,
            Row::Inner(_) => unreachable!("an inner node at the lowest level"),
        }
    }

    fn count(&mut self) {
        let row = match &self.row {
            Row::Inner(row) => row.capacity() * size_of::<Arc<Node<T>>>(),
            Row::Leaf(row) => row.capacity() * size_of::<T>(),
        };
        // The two counts of an `Arc` stand before it.
        self.held
            .resize(2 * size_of::<usize>() + size_of::<Node<T>>() + row);
    }
}

impl<T: Clone> Clone for Node<T> {
    fn clone(&self) -> Self {
        let held = Held::new(self.held.heap(), 0);
        let mut node = Node {
            all: self.all,
            row: self.row.clone(),
            held,
        };
        node.count();
        node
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
            heap: self.heap.clone(),
            top: self.top.clone(),
            height: self.height,
            of: PhantomData,
        }
    }
}

impl<K: Record + ?Sized, T: Clone> Derived<K, T> {
    /// A map of nothing, for a world of the heap.
    pub fn new(heap: &Arc<Heap>) -> Derived<K, T> {
        Derived {
            heap: heap.clone(),
            top: None,
            height: 0,
            of: PhantomData,
        }
    }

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
            let (_, at, there) = entry(node.all, place, level);
            if !there {
                return None;
            }
            match &node.row {
                Row::Inner(row) => node = &row[at],
                Row::Leaf(row) => return Some(&row[at]),
            }
            level -= 1;
        }
    }

    /// The answer for `r` to be changed, which is `new` where there was none.
    pub fn entry(&mut self, r: Ref<K>, new: impl FnOnce() -> T) -> &mut T {
        let place = r.place();
        while !self.covers(place) {
            if let Some(top) = self.top.take() {
                self.top = Some(Node::new(&self.heap, 1, Row::Inner(vec![top])));
                self.height += 1;
            } else {
                self.height = place.max(1).ilog2() / BITS;
                self.top = Some(Node::empty(&self.heap, self.height));
            }
        }
        let mut node = Arc::make_mut(self.top.as_mut().expect("a top"));
        let mut level = self.height;
        while level > 0 {
            let (bit, at, there) = entry(node.all, place, level);
            level -= 1;
            if !there {
                node.all |= bit;
                node.inner().insert(at, Node::empty(&self.heap, level));
                node.count();
            }
            node = Arc::make_mut(&mut node.inner()[at]);
        }
        let (bit, at, there) = entry(node.all, place, 0);
        if !there {
            node.all |= bit;
            node.leaf().insert(at, new());
            node.count();
        }
        &mut node.leaf()[at]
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
            match &node.row {
                Row::Inner(row) => {
                    let each = there(node.all).zip(row);
                    open.extend(
                        each.map(|(i, below)| (below, level - 1, from + (i << (BITS * level)))),
                    );
                }
                Row::Leaf(row) => {
                    let each = there(node.all).map(|i| Ref::at(from + i)).zip(row);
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
        // The lowest node that holds more than the way to this answer.
        let mut last = None;
        let mut node = self.top.as_deref();
        for level in (0..=self.height).rev() {
            let here = node.expect("a way to the answer");
            if here.all.count_ones() > 1 {
                last = Some(level);
            }
            node = match &here.row {
                Row::Inner(row) => Some(&*row[entry(here.all, place, level).1]),
                Row::Leaf(_) => None,
            };
        }
        let Some(last) = last else {
            self.top = None;
            return;
        };
        let mut node = Arc::make_mut(self.top.as_mut().expect("a top"));
        for level in (last + 1..=self.height).rev() {
            let at = entry(node.all, place, level).1;
            node = Arc::make_mut(&mut node.inner()[at]);
        }
        let (bit, at, _) = entry(node.all, place, last);
        node.all &= !bit;
        if last > 0 {
            node.inner().remove(at);
        } else {
            node.leaf().remove(at);
        }
    }
}
