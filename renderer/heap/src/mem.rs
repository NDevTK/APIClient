//! The records of the world a thread runs: made, read through `get` and written through `edit`. A read finds its block in
//! a small cache of the blocks used last and walks the table where it misses; a write does the same and copies what is
//! shared first. Neither gives out a pointer that outlives the next write, and no caller sees that anything was copied.

use crate::arena::{BLOCK, BYTES, GRAIN, RECORDS, Units, VALUES, WHOLE, WRITTEN, ZERO};
use crate::packed;
use crate::record::{Head, PLACE, Record, Ref};
use crate::table::{ENTRIES, Table, new_block};
use crate::value::Value;
use crate::world::Heap;
use std::cell::UnsafeCell;
use std::marker::PhantomData;
use std::ptr::{self, null_mut};
use std::sync::Arc;

/// Places of a block.
pub(crate) const PLACES: u64 = (BLOCK / PLACE) as u64;
/// Places a world can hand out: a handle has 48 bits, 2 PiB made on one path, a floor of the machine.
const HANDLES_END: u64 = 1 << 48;

/// Blocks whose address a thread remembers.
const WAYS: usize = 512;
/// Bits of a remembered block's tag below its number: that it may be written, that it is packed, and above those which
/// run of a world remembered it.
const RUN_BITS: u32 = 21;
const MAY_WRITE: u64 = 1;
const PACKED: u64 = 2;
const ONE_RUN: u64 = 4;

/// The kinds of the head of a run, above those of records.
pub(crate) const RUN_VALUES: u8 = 255;
pub(crate) const RUN_BYTES: u8 = 254;

/// Blocks a world makes between two traces of its young records.
const YOUNG: usize = 2048;

/// A block's bytes. In the entry of a packed one, whose address is a multiple of 16, the bits below that count the reads.
#[derive(Clone, Copy)]
struct Near {
    tag: u64,
    at: *mut u8,
}

/// Reads of a packed block after which it is worth a whole copy.
const HOT: usize = 8;

/// Whole copies of the packed blocks that this run of the world reads much. A copy stays where it is until the run ends,
/// since references into it may be out; there are no more of them than blocks remembered.
#[derive(Default)]
struct Copies {
    blocks: Option<Box<[Whole; WAYS]>>,
    used: usize,
}

#[repr(align(16))]
struct Whole([u8; BLOCK]);

pub struct Mem {
    pub(crate) heap: Arc<Heap>,
    pub(crate) units: Units,
    pub(crate) table: Table,
    near: Box<UnsafeCell<[Near; WAYS]>>,
    copies: UnsafeCell<Copies>,
    /// The run number above `MAY_WRITE`: the tag of a writable block without its number.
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
    /// What the next fork packs: blocks from the first of these on, and older ones that were copied or thinned out since
    /// the last one.
    pub(crate) unpacked: u64,
    pub(crate) loose: Vec<u64>,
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
    let places = head.places as usize;
    head.kind == T::KIND && places >= T::FIELDS && offset + places <= PLACES as usize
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
            copies: UnsafeCell::default(),
            run: ONE_RUN | MAY_WRITE,
            next: PLACES,
            at: null_mut(),
            left: 0,
            leaf: null_mut(),
            leaf_block: 0,
            young: PLACES,
            written: Vec::new(),
            unpacked: 1,
            loose: Vec::new(),
            fresh: 0,
        }
    }

    /// Forgets every remembered address and every right to write in place: before the table is shared, replaced or swept.
    pub(crate) fn forget(&mut self) {
        self.run += ONE_RUN;
        self.copies.get_mut().used = 0;
        if self.run >> RUN_BITS != 0 {
            self.run = ONE_RUN | MAY_WRITE;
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

    /// The bytes at `place` for reading, valid until the next `&mut self`: a whole record's if one begins there, and
    /// otherwise eight.
    #[inline(always)]
    fn read(&self, place: u64) -> *const u8 {
        let block = place / PLACES;
        // SAFETY: the cache is reached through `&self` here and in `read_far`, neither of which keeps a reference into
        // it, and `Mem` is not `Sync`. The offset is inside the block.
        unsafe {
            let near = (*self.near.get())[block as usize % WAYS];
            if near.tag | MAY_WRITE == self.tag(block) {
                near.at.add((place % PLACES) as usize * PLACE)
            } else {
                self.read_far(place)
            }
        }
    }

    #[inline(never)]
    fn read_far(&self, place: u64) -> *const u8 {
        let (block, offset) = (place / PLACES, (place % PLACES) as usize);
        let tag = self.tag(block) & !MAY_WRITE;
        // SAFETY: as in `read`.
        let near = unsafe { &mut (*self.near.get())[block as usize % WAYS] };
        if near.tag == tag | PACKED {
            let reads = near.at.addr() % GRAIN;
            // SAFETY: the count is less than the grain a unit's address is a multiple of.
            let bytes = unsafe { near.at.sub(reads) };
            // SAFETY: as for `near`.
            let copies = unsafe { &mut *self.copies.get() };
            if reads + 1 < HOT || copies.used == WAYS {
                near.at = near.at.map_addr(|at| at - reads + (reads + 1).min(HOT));
                return packed::in_packed(bytes, offset);
            }
            let blocks = copies
                .blocks
                .get_or_insert_with(|| Box::new([const { Whole([0; BLOCK]) }; WAYS]));
            let arena = &self.heap.arena;
            let copy = blocks[copies.used].0.as_mut_ptr();
            copies.used += 1;
            packed::unpack(arena, self.table.find(arena, block), copy);
            *near = Near { tag, at: copy };
            // SAFETY: the offset is inside the copy.
            return unsafe { copy.add(offset * PLACE) };
        }
        let arena = &self.heap.arena;
        let unit = self.table.find(arena, block);
        let class = arena.class(unit);
        let at = arena.unit(unit, class);
        *near = Near {
            tag: if class == WHOLE { tag } else { tag | PACKED },
            at,
        };
        packed::at(arena, unit, offset)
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
        let (mut unit, copied) = self.table.own(&self.heap.arena, &mut self.units, block);
        if unit == ZERO {
            let Some(run) = run else {
                return self.heap.arena.unit(ZERO, WHOLE);
            };
            let (kind, blocks) = self.run_head(run);
            let first = run / PLACES;
            assert!(
                kind == RUN_VALUES && (first..first + blocks).contains(&block),
                "a write to block {block} of a list whose room was reclaimed or is another world's"
            );
            let arena = &self.heap.arena;
            unit = new_block(arena, &mut self.units, VALUES);
            // SAFETY: the entry is this world's alone and nothing touched the table since.
            unsafe { *self.table.entry(arena, &mut self.units, block) = unit };
        }
        if copied {
            self.loose.push(block);
        }
        let arena = &self.heap.arena;
        if block <= self.young / PLACES {
            let state = arena.state(unit);
            if state & WRITTEN == 0 {
                arena.set_state(unit, state | WRITTEN);
                self.written.push(block);
            }
        }
        let at = arena.unit(unit, WHOLE);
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
            let at = self.read(place);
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
        // SAFETY: a head is two bytes of the eight.
        let head = unsafe { *self.read(place).cast::<Head>() };
        sound::<T>(head, (place % PLACES) as usize)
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
            // SAFETY: a whole block of this world's alone. A packed one kept nothing of the dead records before `next`,
            // which the next record's head has to be reached over.
            unsafe {
                let end = Heads::new(at)
                    .map(|(offset, _, places)| offset + places)
                    .last();
                let end = end.unwrap_or(0);
                if end < used as usize {
                    *at.add(end * PLACE).cast::<Head>() = Head {
                        kind: 0,
                        places: (used as usize - end) as u8,
                    };
                }
                self.at = at.add(used as usize * PLACE);
            }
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
    fn begin(&mut self, block: u64, state: u32) -> *mut u8 {
        assert!(
            (block + 1) * PLACES < HANDLES_END,
            "a path's 2^48 places are used up"
        );
        let arena = &self.heap.arena;
        let unit = new_block(arena, &mut self.units, state);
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
        let at = arena.unit(unit, WHOLE);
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
        let state = if kind == RUN_VALUES { VALUES } else { BYTES };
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
        unsafe { *self.read(place).cast::<Value>() }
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
        let head = unsafe { *self.read(place - 1).cast::<u64>() };
        (head as u8, head >> 8)
    }

    /// Packs what this world made, copied or lost records of since the last fork, for the next one to share.
    pub(crate) fn pack(&mut self) {
        let loose = std::mem::take(&mut self.loose);
        let made = self.unpacked..self.next.div_ceil(PLACES);
        for block in loose.into_iter().chain(made) {
            self.table.pack(&self.heap.arena, &mut self.units, block);
        }
        self.unpacked = self.next / PLACES;
        self.forget();
    }

    /// Bytes of units in use, without the spare ones of this thread.
    pub(crate) fn held(&self) -> usize {
        self.heap.held() - self.units.spare()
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
    of: PhantomData<&'a [u8; BLOCK]>,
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
