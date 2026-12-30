//! Worlds. A `Root` is a world nobody runs: a value that can be forked, dropped and handed to another thread. A `World` is
//! where a thread runs one, a root at a time.

use crate::arena::{Arena, CONTENT, RECORDS};
use crate::block;
use crate::collect::{self, Reached, collect};
use crate::list::{Plain, Row};
use crate::mem::{Era, Mem, PLACES, RUN_PLAIN, Shared, YOUNG};
use crate::park;
use crate::record::{Kind, Record, Ref, words_as};
use crate::stack::{Stack, Stood};
use crate::table::Table;
use crate::value::Value;
use std::mem::ManuallyDrop;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

/// The store of an instance's worlds, and the record types they are made of.
pub struct Heap {
    pub(crate) arena: Arena,
    pub(crate) kinds: [Option<Kind>; 256],
}

impl Heap {
    /// A heap of the record types `kinds`, which are all it can hold, in at most `ceiling` bytes of the system's memory.
    pub fn new(kinds: &[Kind], ceiling: usize) -> Arc<Heap> {
        let mut all = [None; 256];
        for kind in kinds
            .iter()
            .chain(&[Kind::of::<Row>(), Kind::of::<Plain>()])
        {
            let place = &mut all[kind.kind as usize];
            assert!(
                kind.kind != 0 && kind.kind < RUN_PLAIN,
                "{} has a kind that is the heap's own",
                kind.name
            );
            if let Some(other) = place.replace(*kind) {
                panic!("{} and {} have one kind", kind.name, other.name);
            }
        }
        Arc::new(Heap {
            arena: Arena::new(ceiling),
            kinds: all,
        })
    }

    /// Bytes of blocks and table nodes held, those a thread keeps spare included.
    pub fn held(&self) -> usize {
        self.arena.used()
    }

    /// The bytes that it took from the system for blocks and nodes.
    pub fn taken(&self) -> usize {
        self.arena.taken()
    }

    /// Another ceiling than it was made with. Where it is below what the worlds take, `has_room` says so, and no world is to step before some
    /// went.
    pub fn limit(&self, ceiling: usize) {
        self.arena.limit(ceiling);
    }

    /// Whether there is memory for another step of each world that runs. Where there is none after `Mem::full` made a world
    /// rest and `World::collect` traced it, worlds have to go before any goes on, or the instance ends and says so.
    pub fn has_room(&self) -> bool {
        self.arena.has_room()
    }

    /// Bytes of what [`Heap::taken`] counts that no world has, for the next steps.
    pub fn spare(&self) -> usize {
        self.arena.spare()
    }

    /// Gives memory nobody uses back to the system. Without it the heap keeps what it once took for what it needs next:
    /// the scheduler asks for it after it dropped or parked many worlds at once.
    pub fn trim(&self) {
        self.arena.trim();
    }
}

/// Bytes held outside of the blocks and counted against the heap's ceiling, until it is dropped: what is derived from a world's
/// records has one for each piece of its memory.
pub struct Held {
    heap: Arc<Heap>,
    bytes: usize,
}

impl Held {
    pub fn new(heap: &Arc<Heap>, bytes: usize) -> Held {
        heap.arena.count_beside(bytes, 0);
        Held {
            heap: heap.clone(),
            bytes,
        }
    }

    pub fn heap(&self) -> &Arc<Heap> {
        &self.heap
    }

    /// The piece has another size now.
    pub fn resize(&mut self, bytes: usize) {
        if self.bytes != bytes {
            self.heap.arena.count_beside(bytes, self.bytes);
            self.bytes = bytes;
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.heap.arena.count_beside(0, self.bytes);
    }
}

/// A fork: both sides point at it, so it says by its count whether the other side still stands.
struct Parted {
    /// The first place each side made after it.
    at: u64,
    /// Blocks kept between the fork before and this one.
    kept: u32,
    /// Dropped by `Parted::drop` alone: a chain is as long as the page made it.
    before: ManuallyDrop<Option<Arc<Parted>>>,
}

impl Drop for Parted {
    fn drop(&mut self) {
        let mut before = self.before.take();
        while let Some(parted) = before.and_then(Arc::into_inner) {
            before = ManuallyDrop::new(parted).before.take();
        }
    }
}

/// What a trace and a fork have still to look at of what a world did in its last turns.
#[derive(Default, PartialEq, Eq)]
struct Turn {
    young: u64,
    fresh: usize,
    /// The depth of the stack below which nothing was written since the last trace.
    traced: u64,
    written: Vec<u64>,
    /// `Stack::aside`.
    aside: Vec<(u64, u64)>,
}

/// The same of one that ran, with what is remembered of its blocks.
struct Ran {
    turn: Turn,
    seen: Era,
}

impl Turn {
    /// That of a world that did nothing since a fork at the place `next`.
    fn none(next: u64, stood: Stood) -> Turn {
        Turn {
            young: next,
            traced: stood.base,
            ..Turn::default()
        }
    }
}

/// What a root holds beside its two tables. Most roots are the side of a fork that has not run yet, and hold no turn.
#[derive(Default)]
struct Rest {
    next: u64,
    stood: Stood,
    anchor: u64,
    parted: Option<Arc<Parted>>,
    kept: u32,
    whole: u32,
    turn: Option<Box<Ran>>,
}

/// A world nobody runs.
pub struct Root {
    heap: Arc<Heap>,
    records: Table,
    stack: Table,
    derived: Option<Shared>,
    rest: Rest,
}

impl Root {
    pub(crate) fn tables(&self) -> [&Table; 2] {
        [&self.records, &self.stack]
    }
}

impl Root {
    /// The world as bytes, on the baseline: the world it is resumed on, of the same heap and here still. What the two share is
    /// not written, so a park costs what the world wrote since it left the baseline.
    pub fn park(&self, baseline: &Root) -> Vec<u8> {
        assert!(
            Arc::ptr_eq(&self.heap, &baseline.heap),
            "a world of another heap"
        );
        let (arena, rest) = (&self.heap.arena, &self.rest);
        let mut out = Vec::new();
        park::begin(&mut out);
        let words = [
            baseline.rest.next,
            rest.next,
            rest.stood.base,
            rest.stood.top,
            rest.anchor,
        ];
        words.into_iter().for_each(|word| park::put(&mut out, word));
        park::write(arena, &baseline.records, &self.records, &mut out);
        park::write(arena, &baseline.stack, &self.stack, &mut out);
        out
    }
}

impl Root {
    /// Another world that stands where this one does, as `World::fork` of it gives, with no thread to run this one. `None` for one that did
    /// anything since it parted from another: what it made then is its own by its last fork, and would be that of two.
    #[must_use]
    pub fn beside(&self) -> Option<Root> {
        let (arena, rest) = (&self.heap.arena, &self.rest);
        let made_none = |parted: &Arc<Parted>| [parted.at, apart(parted.at)].contains(&rest.next);
        let is_new = rest.turn.is_none() && rest.parted.as_ref().is_some_and(made_none);
        is_new.then(|| Root {
            heap: self.heap.clone(),
            records: self.records.share(arena),
            stack: self.stack.share(arena),
            derived: self.derived.clone(),
            rest: Rest {
                next: apart(rest.next),
                stood: rest.stood,
                anchor: rest.anchor,
                parted: rest.parted.clone(),
                kept: 0,
                whole: rest.whole,
                turn: None,
            },
        })
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let mut units = crate::arena::Units::default();
        self.records.release(&self.heap.arena, &mut units);
        self.stack.release(&self.heap.arena, &mut units);
        units.give_all(&self.heap.arena);
    }
}

/// Whether the two sides of a fork hand out places far apart, as they do in a dev build: a handle of one side then names
/// nothing on the other, and a use of it there ends the run. A park says which its places were made with, since a build
/// of the other kind would give the replayed records other places.
pub const APART: bool = cfg!(debug_assertions);

/// The first place that the new side of a fork at the place `next` hands out. It follows from the path like any other.
fn apart(next: u64) -> u64 {
    if !APART {
        return next;
    }
    let far = next.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 44;
    (next / PLACES + 1 + far) * PLACES
}

/// Blocks a world holds alone before all of them are traced for the first time.
const WHOLE: u32 = 4 * 1024;

/// A thread's place to run worlds, with the world it runs. A step is given `mem` and `stack`; only who holds the `World`
/// can trace, so no step can have a handle in its hands while records are reclaimed.
pub struct World {
    pub mem: Mem,
    pub stack: Stack,
    anchor: u64,
    parted: Option<Arc<Parted>>,
    /// Blocks the traces since the last fork kept, and how many call for the next trace of all of them.
    kept: u32,
    whole: u32,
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

    pub(crate) fn tables(&self) -> [&Table; 2] {
        [&self.mem.table, &self.stack.table]
    }

    pub fn heap(&self) -> &Arc<Heap> {
        &self.mem.heap
    }

    /// Bytes a world nobody runs takes beside its blocks and nodes.
    pub const ROOT: usize = size_of::<Root>() + size_of::<Parted>();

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
        self.collect_holding(&|_| Vec::new());
    }

    /// Reclaims every dead record this world alone holds.
    pub fn collect_all(&mut self) {
        let from = self.own_from();
        self.collect_from(from, &|_| Vec::new());
    }

    /// `collect`, with records that live though nothing in the world names them: for the replay of a recording that
    /// says when a record died and not what named it. `held` is asked for them, all of them or the young ones.
    #[doc(hidden)]
    pub fn collect_holding(&mut self, held: &dyn Fn(bool) -> Vec<Value>) {
        let from = self.own_from();
        if self.kept as usize + self.mem.fresh > self.whole as usize {
            return self.collect_from(from, held);
        }
        let (young, fresh) = (self.mem.young, self.mem.fresh);
        let roots = self.roots(held(false));
        let kept = collect(&mut self.mem, &mut self.stack, &roots, young, false);
        self.kept += kept;
        // A world that builds something, such as a document, would pay for traces that find nothing dead.
        self.mem.room = if kept as usize * 2 > fresh {
            fresh.max(YOUNG) * 2
        } else {
            YOUNG
        };
    }

    fn collect_from(&mut self, from: u64, held: &dyn Fn(bool) -> Vec<Value>) {
        let roots = self.roots(held(true));
        self.kept = collect(&mut self.mem, &mut self.stack, &roots, from, true);
        self.whole = self.kept.saturating_mul(2).max(WHOLE);
    }

    /// Shows every record of the type `T` that the world can reach, in the order in which they were made. How many it reached of any type.
    pub fn each<T: Record + ?Sized>(&self, show: &mut dyn FnMut(Ref<T>, &T)) -> usize {
        self.each_of(&self.reached(0, None), show)
    }

    /// Those records of the world that it can reach which were made since it gave this for [`World::now`], where `before` is what was forked from it then.
    /// Without that what the world wrote before it was forked again into a record that is older is not looked at.
    #[must_use]
    pub fn reached(&self, from: u64, before: Option<&Root>) -> Reached {
        let before = before.map(|before| &before.records);
        let roots = self.roots(Vec::new());
        collect::reached(&self.mem, &self.stack, &roots, from, before)
    }

    /// The same as `each`, of what this world reached as it is now.
    pub fn each_of<T: Record + ?Sized>(
        &self,
        reached: &Reached,
        show: &mut dyn FnMut(Ref<T>, &T),
    ) -> usize {
        collect::each(&self.mem, reached, show)
    }

    /// Whether such a record of the type `T` was made since then, alive or not: what is cheap to ask before `reached`. And how many blocks were
    /// looked at for that.
    pub fn may_have_since<T: Record + ?Sized>(
        &self,
        from: u64,
        is_it: &dyn Fn(&T) -> bool,
    ) -> (bool, usize) {
        let arena = &self.mem.heap.arena;
        let (mut found, mut looked) = (false, 0);
        self.mem
            .table
            .each_from(arena, from / PLACES, &mut |block, unit| {
                looked += 1;
                if arena.state(unit) & CONTENT == RECORDS {
                    let whole = block::copy(arena, unit);
                    let words = whole.map(AtomicU64::new);
                    found = block::heads(&whole).any(|(at, kind, places)| {
                        let is_its = kind == T::KIND && block * PLACES + at as u64 >= from;
                        is_its && is_it(words_as(&words[at..at + places]))
                    });
                }
                !found
            });
        (found, looked)
    }

    /// Records are made in an order: what is behind all that were made so far.
    pub fn now(&self) -> u64 {
        self.mem.next
    }

    fn roots(&self, held: Vec<Value>) -> Vec<u64> {
        let anchor = (self.anchor != 0).then_some(self.anchor);
        anchor
            .into_iter()
            .chain(held.into_iter().filter_map(Value::place))
            .collect()
    }

    /// Another world that stands where this one does. Neither sees what the other does from here on, and a handle made on
    /// one side means nothing on the other.
    pub fn fork(&mut self) -> Root {
        self.fork_holding(&|_| Vec::new())
    }

    /// `fork` for a replay: see `collect_holding`.
    #[doc(hidden)]
    pub fn fork_holding(&mut self, held: &dyn Fn(bool) -> Vec<Value>) -> Root {
        self.collect_holding(held);
        self.part()
    }

    fn part(&mut self) -> Root {
        let stood = self.stack.settle(&mut self.mem);
        self.mem.forget();
        let parted = Arc::new(Parted {
            at: self.mem.next,
            kept: std::mem::take(&mut self.kept),
            before: ManuallyDrop::new(self.parted.take()),
        });
        self.parted = Some(parted.clone());
        let arena = &self.mem.heap.arena;
        Root {
            heap: self.mem.heap.clone(),
            records: self.mem.table.share(arena),
            stack: self.stack.table.share(arena),
            derived: self.mem.derived.clone(),
            rest: Rest {
                next: apart(self.mem.next),
                stood,
                anchor: self.anchor,
                parted: Some(parted),
                kept: 0,
                whole: self.whole,
                turn: None,
            },
        }
    }

    /// The world of a park whose baseline is the world that runs.
    pub fn resume(&mut self, parked: &[u8]) -> Root {
        let mut from = park::Words(parked);
        park::check(&mut from);
        assert_eq!(from.next(), self.mem.next, "a park of another baseline");
        let mut root = self.fork();
        let heap = self.mem.heap.clone();
        let (arena, units) = (&heap.arena, &mut self.mem.units);
        let [next, base, top, anchor] = [(); 4].map(|()| from.next());
        let kept = park::read(arena, units, &mut root.records, &mut from);
        park::read(arena, units, &mut root.stack, &mut from);
        assert!(from.0.is_empty(), "a park ends with its last block");
        root.derived = None;
        let rest = &mut root.rest;
        (rest.next, rest.stood, rest.anchor, rest.kept) = (next, Stood { base, top }, anchor, kept);
        root
    }

    /// Runs `root` from here on. Returns the world that ran.
    pub fn switch(&mut self, mut root: Root) -> Root {
        assert!(
            Arc::ptr_eq(&self.mem.heap, &root.heap),
            "a world of another heap"
        );
        let stood = self.stack.settle(&mut self.mem);
        let turn = Turn {
            young: self.mem.young,
            fresh: self.mem.fresh,
            traced: self.stack.traced.min(stood.base),
            written: std::mem::take(&mut self.mem.written),
            aside: std::mem::take(&mut self.stack.aside),
        };
        let (records, seen) = self.mem.hand_over();
        let was = Root {
            heap: self.mem.heap.clone(),
            records,
            stack: std::mem::take(&mut self.stack.table),
            derived: self.mem.derived.take(),
            rest: Rest {
                next: self.mem.next,
                stood,
                anchor: self.anchor,
                parted: self.parted.take(),
                kept: self.kept,
                whole: self.whole,
                turn: (turn != Turn::none(self.mem.next, stood))
                    .then(|| Box::new(Ran { turn, seen })),
            },
        };
        self.stack.table = std::mem::take(&mut root.stack);
        self.mem.derived = root.derived.take();
        let rest = std::mem::take(&mut root.rest);
        let none = || (Turn::none(rest.next, rest.stood), Era::default());
        let ran = rest.turn.map(|ran| (ran.turn, ran.seen));
        let (turn, seen) = ran.unwrap_or_else(none);
        self.mem.take_over(std::mem::take(&mut root.records), seen);
        self.mem.next = rest.next;
        self.mem.young = turn.young;
        self.mem.fresh = turn.fresh;
        self.mem.room = YOUNG;
        self.mem.written = turn.written;
        self.stack.aside = turn.aside;
        self.anchor = rest.anchor;
        self.parted = rest.parted;
        self.kept = rest.kept;
        self.whole = rest.whole;
        self.stack.stand(&self.mem, rest.stood, turn.traced);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_root_that_has_not_run_is_small() {
        assert_eq!(
            size_of::<Root>(),
            96,
            "beside its nodes a world that waits holds only this"
        );
    }
}
