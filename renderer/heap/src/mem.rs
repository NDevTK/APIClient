//! The records of the world a thread runs: made, read through `get` and written through `edit`. A read finds its block in
//! a small cache of the blocks used last and walks the table where it misses; a write does the same and copies what is
//! shared first. Neither gives out a pointer that outlives the next write, and no caller sees that anything was copied.

use crate::arena::{RECORDS, UNIT, Units, VALUES, WRITTEN, ZERO};
use crate::record::{Head, PLACE, Record, Ref};
use crate::table::{ENTRIES, Table, empty};
use crate::value::Value;
use crate::world::Heap;
use std::cell::UnsafeCell;
use std::marker::PhantomData;
use std::ptr::{self, null_mut};
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// Places of a block.
pub(crate) const PLACES: u64 = (UNIT / PLACE) as u64;
/// Places a world can hand out: a handle has 48 bits, 2 PiB made on one path, a floor of the machine.
const HANDLES_END: u64 = 1 << 48;

/// Blocks whose address a thread remembers.
const WAYS: usize = 512;
/// Bits of a remembered block's tag below its number: the lowest says that the block may be written, the rest which run
/// of a world remembered it.
const RUN_BITS: u32 = 21;

/// The kinds of the head of a run, above those of records.
pub(crate) const RUN_VALUES: u8 = 255;
pub(crate) const RUN_BYTES: u8 = 254;

/// Blocks a world makes between two traces of its young records.
const YOUNG: usize = 2048;

#[derive(Clone, Copy)]
struct Near {
    tag: u64,
    at: *mut u8,
}

pub struct Mem {
    pub(crate) heap: Arc<Heap>,
    pub(crate) units: Units,
    pub(crate) table: Table,
    near: Box<UnsafeCell<[Near; WAYS]>>,
    /// The run number above the write bit, which is set: the tag of a writable block without its number.
    run: u64,
    /// The next place handed out, its address, and the places left behind it in its block. The address is null while the
    /// block may be shared.
    pub(crate) next: u64,
    at: *mut u8,
    left: usize,
    /// The table node the last new block went into, and the number of the first block it holds; null as `at` is.
    leaf: *mut u32,
    leaf_block: u64,
    /// The first place handed out since the last trace, and the blocks below it written since.
    pub(crate) young: u64,
    pub(crate) written: Vec<u64>,
    /// Blocks begun since the last trace.
    pub(crate) fresh: usize,
}

#[cold]
#[inline(never)]
fn not_a(kind: &'static str, place: u64, found: u8) -> ! {
    panic!(
        "the handle {place} of a {kind} names a record of kind {found}: reclaimed (0), of another kind, or of another world"
    );
}

/// Whether `head`, found at the place `offset` of a block, begins a record of type `T` that ends inside the block.
#[inline(always)]
fn sound<T: Record + ?Sized>(head: Head, offset: usize) -> bool {
    head.kind == T::KIND && offset + T::span(head.places as usize) <= PLACES as usize
}

impl Mem {
    pub(crate) fn new(heap: Arc<Heap>) -> Mem {
        Mem {
            heap,
            units: Units::default(),
            table: Table::default(),
            near: Box::new(UnsafeCell::new(
                [Near {
                    tag: 0,
                    at: null_mut(),
                }; WAYS],
            )),
            run: 0b11,
            next: PLACES,
            at: null_mut(),
            left: 0,
            leaf: null_mut(),
            leaf_block: 0,
            young: PLACES,
            written: Vec::new(),
            fresh: 0,
        }
    }

    /// Forgets every remembered address and every right to write in place: before the table is shared, replaced or swept.
    pub(crate) fn forget(&mut self) {
        self.run += 2;
        if self.run >> RUN_BITS != 0 {
            self.run = 0b11;
            self.near.get_mut().fill(Near {
                tag: 0,
                at: null_mut(),
            });
        }
        self.at = null_mut();
        self.left = 0;
        self.leaf = null_mut();
    }

    #[inline(always)]
    fn tag(&self, block: u64) -> u64 {
        block << RUN_BITS | self.run
    }

    /// The bytes of `block` for reading, valid until the next `&mut self`.
    #[inline(always)]
    fn read(&self, block: u64) -> *const u8 {
        // SAFETY: the cache is reached through `&self` here and in `read_far`, neither of which keeps a reference into
        // it, and `Mem` is not `Sync`.
        let near = unsafe { (*self.near.get())[block as usize % WAYS] };
        if near.tag | 1 == self.tag(block) {
            near.at
        } else {
            self.read_far(block)
        }
    }

    #[inline(never)]
    fn read_far(&self, block: u64) -> *const u8 {
        let at = self
            .heap
            .arena
            .unit(self.table.find(&self.heap.arena, block));
        // SAFETY: as in `read`.
        unsafe {
            (*self.near.get())[block as usize % WAYS] = Near {
                tag: self.tag(block) & !1,
                at,
            }
        };
        at
    }

    /// The bytes of `block` as this world's alone. An absent block of the run `run` is made, of zeros; any other stays
    /// the zero unit, whose kind no record has.
    #[inline(always)]
    fn write(&mut self, block: u64, run: Option<u64>) -> *mut u8 {
        let near = self.near.get_mut()[block as usize % WAYS];
        if near.tag == block << RUN_BITS | self.run {
            near.at
        } else {
            self.write_far(block, run)
        }
    }

    #[inline(never)]
    fn write_far(&mut self, block: u64, run: Option<u64>) -> *mut u8 {
        let mut unit = self.table.own(&self.heap.arena, &mut self.units, block);
        if unit == ZERO {
            let Some(run) = run else {
                return self.heap.arena.unit(ZERO);
            };
            let (kind, blocks) = self.run_head(run);
            let first = run / PLACES;
            assert!(
                kind == RUN_VALUES && (first..first + blocks).contains(&block),
                "a write to block {block} of a list whose room was reclaimed or is another world's"
            );
            let arena = &self.heap.arena;
            unit = empty(arena, &mut self.units);
            arena.state(unit).store(VALUES, Ordering::Relaxed);
            // SAFETY: the entry is this world's alone and nothing touched the table since.
            unsafe { *self.table.entry(arena, &mut self.units, block) = unit };
        }
        let arena = &self.heap.arena;
        if block <= self.young / PLACES {
            let state = arena.state(unit).load(Ordering::Relaxed);
            if state & WRITTEN == 0 {
                arena.state(unit).store(state | WRITTEN, Ordering::Relaxed);
                self.written.push(block);
            }
        }
        let at = arena.unit(unit);
        let tag = self.tag(block);
        self.near.get_mut()[block as usize % WAYS] = Near { tag, at };
        at
    }

    /// The record `r` names.
    #[inline(always)]
    pub fn get<T: Record + ?Sized>(&self, r: Ref<T>) -> &T {
        let place = r.place();
        let offset = (place % PLACES) as usize;
        // SAFETY: `sound` holds the record inside the block, whatever bytes stand there, and every pattern of bytes is a
        // `T` (`Field`). The block stays as it is until a `&mut self`.
        unsafe {
            let at = self.read(place / PLACES).add(offset * PLACE);
            let head = *at.cast::<Head>();
            if !sound::<T>(head, offset) {
                not_a(T::NAME, place, head.kind);
            }
            &*T::cast(at.cast_mut(), head.places as usize)
        }
    }

    /// The record `r` names, to be written.
    #[inline(always)]
    pub fn edit<T: Record + ?Sized>(&mut self, r: Ref<T>) -> &mut T {
        let place = r.place();
        let offset = (place % PLACES) as usize;
        // SAFETY: as in `get`, and `write` made the block this world's alone, so nobody else reads it.
        unsafe {
            let at = self.write(place / PLACES, None).add(offset * PLACE);
            let head = *at.cast::<Head>();
            if !sound::<T>(head, offset) {
                not_a(T::NAME, place, head.kind);
            }
            &mut *T::cast(at, head.places as usize)
        }
    }

    /// Whether `r` names a record of its type that is alive: what a memo that outlives a trace asks before it uses one.
    pub fn stands<T: Record + ?Sized>(&self, r: Ref<T>) -> bool {
        let place = r.place();
        // SAFETY: a head is two bytes of the block.
        unsafe {
            (*self
                .read(place / PLACES)
                .add((place % PLACES) as usize * PLACE)
                .cast::<Head>())
            .kind
                == T::KIND
        }
    }

    /// A new record, every field and the `tail` elements of its row zero.
    #[inline(always)]
    pub fn make<T: Record + ?Sized>(&mut self, tail: usize) -> (Ref<T>, &mut T) {
        let places = T::places(tail);
        if places > self.left {
            self.open(places);
        }
        let at = self.at;
        let place = self.next;
        self.left -= places;
        self.next += places as u64;
        // SAFETY: `open` left room for the record behind `at` in a block this world alone holds, whose bytes past the
        // last record are zero.
        unsafe {
            self.at = at.add(places * PLACE);
            *at.cast::<Head>() = Head {
                kind: T::KIND,
                places: places as u8,
            };
            (Ref::at(place), &mut *T::cast(at, places))
        }
    }

    /// Makes room for a record of `places` places behind `next`: in its block if that is only shared, or in a new one.
    #[cold]
    #[inline(never)]
    fn open(&mut self, places: usize) {
        assert!(
            places as u64 <= PLACES,
            "a record of {places} places does not fit a block: put its row in a run"
        );
        let used = self.next % PLACES;
        if used != 0 && self.at.is_null() {
            let at = self.write(self.next / PLACES, None);
            // SAFETY: `used` is less than the block's places.
            self.at = unsafe { at.add(used as usize * PLACE) };
            self.left = (PLACES - used) as usize;
            if places <= self.left {
                return;
            }
        }
        self.next = self.next.next_multiple_of(PLACES);
        self.at = self.begin(self.next / PLACES, RECORDS);
        self.left = PLACES as usize;
    }

    /// Puts a new block of zeros at the number `block`, which the world never used.
    fn begin(&mut self, block: u64, state: u8) -> *mut u8 {
        assert!(
            (block + 1) * PLACES < HANDLES_END,
            "a path's 2^48 places are used up"
        );
        let arena = &self.heap.arena;
        let unit = empty(arena, &mut self.units);
        arena.state(unit).store(state, Ordering::Relaxed);
        let first = block - block % ENTRIES as u64;
        if self.leaf.is_null() || self.leaf_block != first {
            self.leaf = self.table.entry(arena, &mut self.units, first);
            self.leaf_block = first;
        }
        // SAFETY: `leaf` is the first entry of a node this world has held alone since `entry` gave it.
        unsafe {
            let entry = self.leaf.add((block - first) as usize);
            debug_assert_eq!(*entry, ZERO, "a block number is used twice");
            *entry = unit;
        }
        self.fresh += 1;
        let at = arena.unit(unit);
        let tag = self.tag(block);
        self.near.get_mut()[block as usize % WAYS] = Near { tag, at };
        at
    }

    /// Whether enough was made since the last trace for the driver to trace the young records before the next step.
    #[inline(always)]
    pub fn full(&self) -> bool {
        self.fresh >= YOUNG
    }

    /// A new run of zeros with room for `places` places behind its head, and the place of the first of them. Only its
    /// first block takes memory until the others are written.
    pub(crate) fn make_run(&mut self, kind: u8, places: u64) -> u64 {
        let blocks = (places + 1).div_ceil(PLACES);
        let first = self.next.div_ceil(PLACES);
        assert!(
            blocks < 1 << 40 && (first + blocks) * PLACES < HANDLES_END,
            "a run past a path's 2^48 places"
        );
        let state = if kind == RUN_VALUES {
            VALUES
        } else {
            crate::arena::BYTES
        };
        let at = self.begin(first, state);
        // SAFETY: a block holds 32 numbers of 64 bits. The head as a value is none that names a record.
        unsafe { *at.cast::<u64>() = u64::from(kind) | blocks << 8 };
        self.next = (first + blocks) * PLACES;
        self.at = null_mut();
        self.left = 0;
        first * PLACES + 1
    }

    /// The value at `place` of a run of values; a hole where none was written.
    #[inline(always)]
    pub(crate) fn cell(&self, place: u64) -> Value {
        // SAFETY: any eight bytes of a block are a `Value`.
        unsafe {
            *self
                .read(place / PLACES)
                .cast::<Value>()
                .add((place % PLACES) as usize)
        }
    }

    /// The value `index` places behind `first`, the first place of a run's or a row's values, to be written.
    #[inline(always)]
    pub(crate) fn cell_mut(&mut self, first: u64, index: u32) -> &mut Value {
        let place = first + u64::from(index);
        let at = self.write(place / PLACES, Some(first));
        // SAFETY: as in `cell`, in a block this world alone holds.
        unsafe { &mut *at.cast::<Value>().add((place % PLACES) as usize) }
    }

    /// The kind and the size in blocks of the run whose first place behind the head is `place`; anything else where that stands no more.
    pub(crate) fn run_head(&self, place: u64) -> (u8, u64) {
        // SAFETY: as in `cell`.
        let head = unsafe { *self.read(place / PLACES).cast::<u64>() };
        (head as u8, head >> 8)
    }

    /// Bytes of units in use, without the spare ones of this thread.
    pub(crate) fn held(&self) -> usize {
        self.heap.held() - self.units.spare() * UNIT
    }

    /// Lets go of the table and everything the last trace knew, for a root that takes it over.
    pub(crate) fn hand_over(&mut self) -> Table {
        self.forget();
        std::mem::take(&mut self.table)
    }
}

impl Drop for Mem {
    fn drop(&mut self) {
        self.table.release(&self.heap.arena, &mut self.units);
        self.units.give_all(&self.heap.arena);
    }
}

/// The records in one block, walked by their heads: their first place, kind and size.
pub(crate) struct Heads<'a> {
    at: *const u8,
    place: usize,
    of: PhantomData<&'a [u8; UNIT]>,
}

impl Heads<'_> {
    /// # Safety
    /// `at` is a block of records that nobody makes records in while the walk lasts.
    pub(crate) unsafe fn new<'a>(at: *const u8) -> Heads<'a> {
        Heads {
            at,
            place: 0,
            of: PhantomData,
        }
    }
}

impl Iterator for Heads<'_> {
    type Item = (usize, u8, usize);

    fn next(&mut self) -> Option<Self::Item> {
        if self.place as u64 == PLACES {
            return None;
        }
        // SAFETY: the place is inside the block.
        let head = unsafe { ptr::read(self.at.add(self.place * PLACE).cast::<Head>()) };
        if head.places == 0 {
            return None;
        }
        let found = (self.place, head.kind, head.places as usize);
        self.place += head.places as usize;
        assert!(
            self.place as u64 <= PLACES,
            "a record's size reaches past its block"
        );
        Some(found)
    }
}
