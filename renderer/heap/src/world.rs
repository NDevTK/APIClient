//! Worlds. A `Root` is a world nobody runs: a value that can be forked, dropped and handed to another thread. A `World` is
//! where a thread runs one, a root at a time.

use crate::arena::Arena;
use crate::collect::collect;
use crate::list::Row;
use crate::mem::{Mem, PLACES, RUN_BYTES};
use crate::record::{Kind, Record, Ref};
use crate::stack::{Stack, Stood};
use crate::table::Table;
use std::sync::Arc;

/// The store of an instance's worlds, and the record types they are made of.
pub struct Heap {
    pub(crate) arena: Arena,
    pub(crate) kinds: [Option<Kind>; 256],
}

impl Heap {
    /// A heap of the record types `kinds`, which are all it can hold.
    pub fn new(kinds: &[Kind]) -> Arc<Heap> {
        let mut all = [None; 256];
        for kind in kinds.iter().chain(&[Kind::of::<Row>()]) {
            let place = &mut all[kind.kind as usize];
            assert!(
                kind.kind != 0 && kind.kind < RUN_BYTES,
                "{} has a kind that is the heap's own",
                kind.name
            );
            if let Some(other) = place.replace(*kind) {
                panic!("{} and {} have one kind", kind.name, other.name);
            }
        }
        Arc::new(Heap {
            arena: Arena::new(),
            kinds: all,
        })
    }

    /// Bytes of blocks and table nodes held, those a thread keeps spare included.
    pub fn held(&self) -> usize {
        self.arena.used() * crate::arena::UNIT
    }
}

/// A fork: both sides point at it, so it says by its count whether the other side still stands.
struct Parted {
    /// The first place each side made after it.
    at: u64,
    /// Blocks kept between the fork before and this one.
    kept: usize,
    before: Option<Arc<Parted>>,
}

impl Drop for Parted {
    fn drop(&mut self) {
        // A chain is as long as the page made it, so it is dropped in a loop.
        let mut before = self.before.take();
        while let Some(mut parted) = before.and_then(Arc::into_inner) {
            before = parted.before.take();
        }
    }
}

/// What a root holds beside its two tables.
#[derive(Default)]
struct Rest {
    next: u64,
    young: u64,
    written: Vec<u64>,
    fresh: usize,
    stood: Stood,
    anchor: u64,
    parted: Option<Arc<Parted>>,
    kept: usize,
    whole: usize,
}

/// A world nobody runs.
pub struct Root {
    heap: Arc<Heap>,
    records: Table,
    stack: Table,
    rest: Rest,
}

impl Drop for Root {
    fn drop(&mut self) {
        let mut units = crate::arena::Units::default();
        self.records.release(&self.heap.arena, &mut units);
        self.stack.release(&self.heap.arena, &mut units);
        units.give_all(&self.heap.arena);
    }
}

/// Blocks a world holds alone before all of them are traced for the first time.
const WHOLE: usize = 4 * 1024;

/// A thread's place to run worlds, with the world it runs. A step is given `mem` and `stack`; only who holds the `World`
/// can trace, so no step can have a handle in its hands while records are reclaimed.
pub struct World {
    pub mem: Mem,
    pub stack: Stack,
    anchor: u64,
    parted: Option<Arc<Parted>>,
    /// Blocks the traces since the last fork kept, and how many call for the next trace of all of them.
    kept: usize,
    whole: usize,
}

impl World {
    /// The baseline of `heap`: a world with no record.
    pub fn new(heap: &Arc<Heap>) -> World {
        World {
            mem: Mem::new(heap.clone()),
            stack: Stack::new(),
            anchor: 0,
            parted: None,
            kept: 0,
            whole: WHOLE,
        }
    }

    /// Bytes of blocks and table nodes the heap holds for every world.
    pub fn held(&self) -> usize {
        self.mem.held()
    }

    /// The record that names what the host holds of this world: no other handle outlives a step.
    pub fn anchor<T: Record + ?Sized>(&self) -> Ref<T> {
        Ref::at(self.anchor)
    }

    pub fn set_anchor<T: Record + ?Sized>(&mut self, r: Ref<T>) {
        self.anchor = r.place();
    }

    /// The first place made since the last fork whose other side still stands. A fork the other side of which is gone is
    /// undone: what it shared is this world's own again.
    fn own_from(&mut self) -> u64 {
        while let Some(parted) = &mut self.parted {
            let Some(last) = Arc::get_mut(parted) else {
                return parted.at;
            };
            self.kept += last.kept;
            self.parted = last.before.take();
        }
        PLACES
    }

    /// Reclaims dead records: the young ones, and every one this world alone holds when those have doubled.
    pub fn collect(&mut self) {
        let from = self.own_from();
        if self.kept + self.mem.fresh > self.whole {
            self.collect_from(from);
            return;
        }
        let young = self.mem.young;
        self.kept += collect(&mut self.mem, &mut self.stack, self.anchor, young, false);
    }

    /// Reclaims every dead record this world alone holds.
    pub fn collect_all(&mut self) {
        let from = self.own_from();
        self.collect_from(from);
    }

    fn collect_from(&mut self, from: u64) {
        self.kept = collect(&mut self.mem, &mut self.stack, self.anchor, from, true);
        self.whole = (self.kept * 2).max(WHOLE);
    }

    /// Another world that stands where this one does. Neither sees what the other does from here on.
    pub fn fork(&mut self) -> Root {
        self.collect();
        let stood = self.stack.settle(&mut self.mem);
        self.mem.forget();
        let parted = Arc::new(Parted {
            at: self.mem.next,
            kept: std::mem::take(&mut self.kept),
            before: self.parted.take(),
        });
        self.parted = Some(parted.clone());
        let arena = &self.mem.heap.arena;
        Root {
            heap: self.mem.heap.clone(),
            records: self.mem.table.share(arena),
            stack: self.stack.table.share(arena),
            rest: Rest {
                next: self.mem.next,
                young: self.mem.next,
                written: Vec::new(),
                fresh: 0,
                stood,
                anchor: self.anchor,
                parted: Some(parted),
                kept: 0,
                whole: self.whole,
            },
        }
    }

    /// Runs `root` from here on. Returns the world that ran.
    pub fn switch(&mut self, mut root: Root) -> Root {
        assert!(
            Arc::ptr_eq(&self.mem.heap, &root.heap),
            "a world of another heap"
        );
        let stood = self.stack.settle(&mut self.mem);
        let was = Root {
            heap: self.mem.heap.clone(),
            records: self.mem.hand_over(),
            stack: std::mem::take(&mut self.stack.table),
            rest: Rest {
                next: self.mem.next,
                young: self.mem.young,
                written: std::mem::take(&mut self.mem.written),
                fresh: self.mem.fresh,
                stood,
                anchor: self.anchor,
                parted: self.parted.take(),
                kept: self.kept,
                whole: self.whole,
            },
        };
        self.mem.table = std::mem::take(&mut root.records);
        self.stack.table = std::mem::take(&mut root.stack);
        let rest = std::mem::take(&mut root.rest);
        self.mem.next = rest.next;
        self.mem.young = rest.young;
        self.mem.written = rest.written;
        self.mem.fresh = rest.fresh;
        self.anchor = rest.anchor;
        self.parted = rest.parted;
        self.kept = rest.kept;
        self.whole = rest.whole;
        self.stack.stand(&self.mem, rest.stood);
        was
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.stack
            .table
            .release(&self.mem.heap.arena, &mut self.mem.units);
    }
}
