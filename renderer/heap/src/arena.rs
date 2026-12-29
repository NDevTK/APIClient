//! The storage of blocks and of table nodes, shared by every world and thread of an instance. A unit is a piece of 16 to
//! 256 bytes named by a 32-bit number. How many hold it lies beside the units, so that counting a shared block writes no
//! page of blocks.
//!
//! Everything but `Mem` reads and writes units as rows of atomic words, which no misuse turns into undefined behaviour;
//! relaxed loads and stores of them are the machine's plain ones.

use std::alloc::{Layout, alloc_zeroed, dealloc, handle_alloc_error};
use std::cmp::Reverse;
use std::ptr::{self, NonNull};
use std::slice;
use std::sync::atomic::{AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, Ordering::*};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Bytes and words of a block, the largest unit.
pub const BLOCK: usize = 256;
pub const WORDS: usize = BLOCK / size_of::<u64>();
/// Sizes of units are multiples of this; a size's class is how many.
pub const GRAIN: usize = 16;
const GRAIN_WORDS: usize = GRAIN / size_of::<u64>();
/// The class of a whole block.
pub const WHOLE: usize = BLOCK / GRAIN;

/// Units of a chunk, the piece the arena takes from the system for units of one class: a unit's number is its chunk's
/// above these bits and its place in the chunk below them. A chunk goes back to the system once none of its units is held, and among those of
/// worlds that went stand some that the visit or a station has still, so a chunk is as small as the system's own pages.
const PLACE_BITS: u32 = 8;
const CHUNK: usize = 1 << PLACE_BITS;
/// Chunks an arena can hold: 64 GiB of units, a floor of the machine and not of a page.
const CHUNKS: usize = 1 << (32 - PLACE_BITS);
/// Chunks that the first table of an arena has room for. Each further one has twice as many.
const FIRST: usize = 1 << 10;
/// Bytes that are left at the least for the step that runs when the arena first says it is `short`: what a step makes, of which no page says how
/// much.
const LEAST: usize = if cfg!(miri) { 1 << 18 } else { 20 << 20 };
/// Units a thread takes from the arena or gives back at once.
const BATCH: usize = if cfg!(miri) { 8 } else { 256 };

/// The unit that is always zero: what an absent block reads as.
pub const ZERO: u32 = 0;

/// What a block holds: records, each with its head; or a part of a run of values or of plain
/// numbers, which has none. It stands
/// above the count of holders.
pub const RECORDS: u32 = 0;
pub const VALUES: u32 = 1 << 28;
pub const PLAIN: u32 = 2 << 28;
pub const CONTENT: u32 = 3 << 28;
/// The block is on its world's list of old blocks written since the last trace.
pub const WRITTEN: u32 = 1 << 30;
const HOLDERS: u32 = (1 << 28) - 1;

/// The head of a chunk. Its units stand behind it at `WORDS_AT`, and at `COUNTS_AT` how many hold each: as many as a chunk of its class has.
#[repr(C, align(64))]
struct Chunk {
    class: usize,
}

const WORDS_AT: usize = size_of::<Chunk>();
const COUNTS_AT: usize = WORDS_AT + CHUNK * GRAIN;

impl Chunk {
    /// What a chunk of this class takes.
    fn layout(class: usize) -> Layout {
        let size = COUNTS_AT + units(class) * size_of::<AtomicU32>();
        Layout::from_size_align(size, align_of::<Chunk>()).expect("the size of a chunk")
    }
}

/// The chunks by their numbers, null where none is.
type Chunks = Vec<AtomicPtr<Chunk>>;

#[derive(Default)]
struct Pool {
    free: [Vec<u32>; WHOLE + 1],
    /// Chunks of each class, the numbers of chunks given back to the system, and the first number never used.
    chunks: [usize; WHOLE + 1],
    vacant: Vec<usize>,
    next: usize,
    /// The tables of chunks before the last, each a `Box`: a thread may be reading one of them.
    tables: Vec<AtomicPtr<Chunks>>,
    /// Bytes that the arena takes from the system at most.
    ceiling: usize,
}

impl Pool {
    /// Bytes taken from the system for units.
    fn taken(&self) -> usize {
        let of = |class| self.chunks[class] * Chunk::layout(class).size();
        (1..=WHOLE).map(of).sum()
    }

    /// Bytes of these that are free.
    fn spare(&self) -> usize {
        let spare = (1..=WHOLE)
            .map(|class| self.free[class].len() * cost(class))
            .sum();
        assert!(
            spare <= self.taken(),
            "a free unit is of a chunk that was taken"
        );
        spare
    }

    /// How many of its bytes it leaves for the steps that run once it is short.
    fn reserve(&self) -> usize {
        LEAST.max(self.ceiling / 16)
    }
}

pub struct Arena {
    /// The table of chunks, a `Box`.
    chunks: AtomicPtr<Chunks>,
    pool: Mutex<Pool>,
    /// Bytes that `Held`s hold beside the units, which count against the ceiling like them.
    beside: AtomicUsize,
}

impl Arena {
    pub fn new(ceiling: usize) -> Arena {
        assert!(
            LEAST < ceiling,
            "a heap needs a ceiling above {LEAST} bytes"
        );
        let table: Chunks = (0..FIRST).map(|_| AtomicPtr::default()).collect();
        let arena = Arena {
            chunks: AtomicPtr::new(Box::into_raw(Box::new(table))),
            pool: Mutex::new(Pool {
                ceiling,
                ..Pool::default()
            }),
            beside: AtomicUsize::new(0),
        };
        let mut first = Vec::new();
        arena.take(WHOLE, &mut first);
        first.retain(|unit| *unit != ZERO);
        arena.count(ZERO).store(1, Relaxed);
        arena.pool().free[WHOLE].append(&mut first);
        arena
    }

    /// Has a table with twice as many entries from now on.
    fn widens(&self, pool: &mut Pool) {
        let known = self.chunks();
        let mut table = Vec::with_capacity(2 * known.len());
        table.extend(
            known
                .iter()
                .map(|chunk| AtomicPtr::new(chunk.load(Relaxed))),
        );
        table.resize_with(2 * known.len(), AtomicPtr::default);
        let table = Box::into_raw(Box::new(table));
        pool.tables.push(self.chunks.swap(table, Release).into());
    }

    fn chunks(&self) -> &Chunks {
        // SAFETY: a table that was stored here stays until the arena goes, and none but its entries, which are atomic, changes. Relaxed suffices as in
        // `chunk`: who learned of a unit sees the table that has its chunk, or one after that.
        unsafe { &*self.chunks.load(Relaxed) }
    }

    fn pool(&self) -> MutexGuard<'_, Pool> {
        self.pool.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[inline(always)]
    fn chunk(&self, unit: u32) -> (NonNull<Chunk>, usize) {
        // Relaxed suffices: a thread learns of a unit through the pool's lock or through a root handed to it, and both
        // order the store of its chunk before.
        let chunk = self.chunks()[(unit >> PLACE_BITS) as usize].load(Relaxed);
        let chunk = NonNull::new(chunk).expect("a unit is named whose chunk is not there");
        // SAFETY: a stored chunk is whole and stays until `trim` finds all its units free or the arena goes; the caller
        // names a unit that is held.
        let class = unsafe { chunk.as_ref() }.class;
        let place = unit as usize % CHUNK;
        assert!((place + 1) * class <= CHUNK, "a chunk has no such unit");
        (chunk, place)
    }

    /// The size class of `unit`.
    #[inline]
    pub fn class(&self, unit: u32) -> usize {
        // SAFETY: as in `chunk`.
        unsafe { self.chunk(unit).0.as_ref() }.class
    }

    /// The words of `unit`.
    #[inline(always)]
    pub fn words(&self, unit: u32) -> &[AtomicU64] {
        let (chunk, place) = self.chunk(unit);
        // SAFETY: the chunk was made with the layout of its class, which has the words of this place behind `WORDS_AT`, zeros at first and atomic
        // ever since. It stays as long as the unit is held, and as `chunk` says no longer is asked for.
        unsafe {
            let each = chunk.as_ref().class * GRAIN_WORDS;
            let words = chunk.byte_add(WORDS_AT).cast::<AtomicU64>();
            slice::from_raw_parts(words.add(place * each).as_ptr(), each)
        }
    }

    #[inline(always)]
    fn count(&self, unit: u32) -> &AtomicU32 {
        let (chunk, place) = self.chunk(unit);
        // SAFETY: as in `words`, of the counts at `COUNTS_AT`.
        unsafe {
            let counts = chunk.byte_add(COUNTS_AT).cast::<AtomicU32>();
            counts.add(place).as_ref()
        }
    }

    /// Writes zeros over `unit`, which the caller holds alone.
    #[inline]
    pub fn clear(&self, unit: u32) {
        assert!(self.alone(unit) && unit != ZERO, "a shared unit is cleared");
        let words = self.words(unit);
        // SAFETY: nobody else holds the unit, so nobody reads or writes it; atomic words may be written through `&`.
        unsafe { ptr::write_bytes(words.as_ptr().cast_mut(), 0, words.len()) };
    }

    /// Writes the bytes of `from`, which the caller holds, over `to`, of the same class, which it holds alone.
    #[inline]
    pub fn copy(&self, from: u32, to: u32) {
        assert!(self.alone(to) && to != ZERO, "a shared unit is copied over");
        let (from, to) = (self.words(from), self.words(to));
        assert_eq!(
            from.len(),
            to.len(),
            "a unit is copied over one of another size"
        );
        // SAFETY: as in `clear`; `from` is written by nobody, since the caller holds it and does not write now.
        unsafe { ptr::copy_nonoverlapping(from.as_ptr(), to.as_ptr().cast_mut(), from.len()) };
    }

    /// Whether the caller, who holds one count of `unit`, holds the only one.
    #[inline(always)]
    pub fn alone(&self, unit: u32) -> bool {
        // Acquire pairs with the release of the holder that let go last, so its reads end before our writes begin.
        self.count(unit).load(Acquire) & HOLDERS == 1
    }

    /// What `unit` holds, and whether it is `WRITTEN`.
    #[inline]
    pub fn state(&self, unit: u32) -> u32 {
        self.count(unit).load(Relaxed) & !HOLDERS
    }

    /// Says what `unit`, which the caller holds alone, holds.
    #[inline]
    pub fn set_state(&self, unit: u32, state: u32) {
        assert!(self.alone(unit), "a shared unit's state is written");
        self.count(unit).store(state | 1, Relaxed);
    }

    #[inline]
    pub fn hold(&self, unit: u32) {
        let before = self.count(unit).fetch_add(1, Relaxed) & HOLDERS;
        assert!(
            before != 0 && before < HOLDERS,
            "a unit is held that nobody holds"
        );
    }

    /// Lets go of one count; whether it was the last, after which the unit is the caller's to give back.
    #[inline]
    pub fn release(&self, unit: u32) -> bool {
        assert_ne!(unit, ZERO, "the zero unit is nobody's to release");
        let count = self.count(unit);
        if count.load(Acquire) & HOLDERS == 1 {
            count.store(0, Relaxed);
            return true;
        }
        let before = count.fetch_sub(1, AcqRel) & HOLDERS;
        assert_ne!(before, 0, "a unit is released that nobody holds");
        before == 1
    }

    /// Puts free units of `class` into `into`, which is empty. Whether the arena is short of memory from here on.
    #[cold]
    fn take(&self, class: usize, into: &mut Vec<u32>) -> bool {
        let mut pool = self.pool();
        let mut short = false;
        if pool.free[class].is_empty() {
            let layout = Chunk::layout(class);
            // As many as a thread takes at once, so that it asks no more often than it had to of large ones.
            let count = BATCH.div_ceil(units(class));
            // What is free of other sizes is none that a step makes: it is less than what those that went had.
            let used = pool.taken() - pool.spare() + self.beside.load(Relaxed);
            let taken = used + count * layout.size();
            assert!(
                taken <= pool.ceiling,
                "a step made more than the {} bytes left to it: it has to rest sooner",
                pool.reserve()
            );
            short = taken + pool.reserve() > pool.ceiling;
            for _ in 0..count {
                // SAFETY: the layout is not empty, and zeros are a chunk of class 0, which is written before others see it.
                let chunk = unsafe {
                    let chunk = alloc_zeroed(layout).cast::<Chunk>();
                    if chunk.is_null() {
                        handle_alloc_error(layout);
                    }
                    (*chunk).class = class;
                    chunk
                };
                let at = pool.vacant.pop().unwrap_or(pool.next);
                pool.next = pool.next.max(at + 1);
                assert!(at < CHUNKS, "the arena's 64 GiB of units are used up");
                if at == self.chunks().len() {
                    self.widens(&mut pool);
                }
                self.chunks()[at].store(chunk, Release);
                let first = (at << PLACE_BITS) as u32;
                pool.free[class].extend((first..first + units(class) as u32).rev());
            }
            pool.chunks[class] += count;
        }
        let from = pool.free[class].len().saturating_sub(BATCH);
        into.extend(pool.free[class].drain(from..));
        short
    }

    /// Whether the steps that run next have what `take` leaves to them, in units that are free or not taken yet.
    pub fn has_room(&self) -> bool {
        let pool = self.pool();
        pool.taken() + self.beside.load(Relaxed) + pool.reserve() <= pool.ceiling + pool.spare()
    }

    /// Bytes of what is taken that are free, which a chunk keeps that has one unit in use.
    pub fn spare(&self) -> usize {
        self.pool().spare()
    }

    /// Bytes taken from the system for units.
    pub fn taken(&self) -> usize {
        self.pool().taken()
    }

    /// Has another ceiling from now on, which may be below what is taken: `has_room` says so, and nothing steps until worlds went.
    pub fn limit(&self, ceiling: usize) {
        self.pool().ceiling = ceiling.max(2 * LEAST);
    }

    /// Counts `more` bytes beside the units, and `less` no more.
    pub fn count_beside(&self, more: usize, less: usize) {
        self.beside.fetch_add(more, Relaxed);
        let before = self.beside.fetch_sub(less, Relaxed);
        debug_assert!(before >= less, "bytes are given back that nobody held");
    }

    /// Gives back to the system every chunk none of whose units is held or in a thread's hands: for after many worlds
    /// went at once. A chunk with one unit in use stays.
    pub fn trim(&self) {
        let mut pool = self.pool();
        for class in 1..=WHOLE {
            if pool.chunks[class] == 0 {
                continue;
            }
            let mut free = vec![0; pool.next];
            for unit in &pool.free[class] {
                free[(unit >> PLACE_BITS) as usize] += 1;
            }
            pool.free[class].retain(|unit| free[(unit >> PLACE_BITS) as usize] < units(class));
            // Those of the fullest chunks are taken first, at the end, so that the others come to have none in use.
            pool.free[class].sort_by_key(|unit| Reverse(free[(unit >> PLACE_BITS) as usize]));
            for at in (0..free.len()).filter(|at| free[*at] == units(class)) {
                let chunk = self.chunks()[at].swap(ptr::null_mut(), Relaxed);
                // SAFETY: allocated in `take` with this layout. All its units were in the pool, which is locked, so nobody
                // holds one, and their numbers are gone from it.
                unsafe { dealloc(chunk.cast(), Chunk::layout(class)) };
                pool.vacant.push(at);
                pool.chunks[class] -= 1;
            }
        }
    }

    /// Bytes of units taken and not given back, those in the threads' own hands and their counts included.
    pub fn used(&self) -> usize {
        let pool = self.pool();
        let used =
            |class| (pool.chunks[class] * units(class) - pool.free[class].len()) * cost(class);
        (1..=WHOLE).map(used).sum()
    }
}

/// Units of `class` in a chunk.
fn units(class: usize) -> usize {
    CHUNK / class
}

/// Bytes a unit of `class` takes with its count.
pub fn cost(class: usize) -> usize {
    class * GRAIN + size_of::<AtomicU32>()
}

impl Drop for Arena {
    fn drop(&mut self) {
        for chunk in self.chunks() {
            let chunk = chunk.load(Relaxed);
            if !chunk.is_null() {
                // SAFETY: allocated in `take` with this layout, and no root outlives the arena it holds.
                unsafe { dealloc(chunk.cast(), Chunk::layout((*chunk).class)) };
            }
        }
        let last = std::mem::take(&mut self.chunks);
        for table in self.pool().tables.drain(..).chain([last]) {
            // SAFETY: each is a `Box` that `new` or `widens` gave up, and nobody reads the arena any more.
            drop(unsafe { Box::from_raw(table.into_inner()) });
        }
    }
}

/// A thread's own free units, so that taking one needs no lock.
#[derive(Default)]
pub struct Units {
    free: [Vec<u32>; WHOLE + 1],
    /// Whether the arena was short of memory when it last had to take some for this thread.
    pub short: bool,
}

impl Units {
    /// A unit of `class` with one holder, whose bytes are whatever its last one left.
    #[inline]
    pub fn take(&mut self, arena: &Arena, class: usize, state: u32) -> u32 {
        let free = &mut self.free[class];
        if free.is_empty() {
            self.short |= arena.take(class, free);
        }
        let unit = free
            .pop()
            .expect("the arena hands out units or ends the process");
        let count = arena.count(unit);
        assert_eq!(count.load(Relaxed) & HOLDERS, 0, "a free unit is held");
        count.store(state | 1, Relaxed);
        unit
    }

    /// Gives back a unit whose last count was released.
    #[inline]
    pub fn give(&mut self, arena: &Arena, unit: u32) {
        let class = arena.class(unit);
        let free = &mut self.free[class];
        free.push(unit);
        if free.len() > 16 * BATCH {
            arena.pool().free[class].extend(free.drain(BATCH..));
        }
    }

    /// Bytes of the units at hand.
    pub fn spare(&self) -> usize {
        (1..=WHOLE)
            .map(|class| self.free[class].len() * cost(class))
            .sum()
    }

    pub fn give_all(&mut self, arena: &Arena) {
        let mut pool = arena.pool();
        for (class, free) in self.free.iter_mut().enumerate() {
            pool.free[class].append(free);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_goes_back_to_the_system_once_none_of_its_units_is_held() {
        let arena = Arena::new(1 << 30);
        let mut hands = Units::default();
        let size = |class| Chunk::layout(class).size();
        let at_once = |class| BATCH.div_ceil(units(class)) * size(class);
        let first = arena.taken();
        assert_eq!(first, at_once(WHOLE));
        let of_two = BATCH.div_ceil(units(2)) * units(2);
        let many: Vec<u32> = (0..of_two + 1)
            .map(|_| hands.take(&arena, 2, RECORDS))
            .collect();
        assert_eq!(arena.taken(), first + 2 * at_once(2));
        for unit in &many[1..] {
            assert!(arena.release(*unit));
            hands.give(&arena, *unit);
        }
        hands.give_all(&arena);
        arena.words(many[0])[0].store(7, Relaxed);
        arena.trim();
        assert_eq!(
            arena.taken(),
            size(WHOLE) + size(2),
            "the chunk of the first unit stays, and that of the zero unit"
        );
        assert_ne!(hands.take(&arena, 2, RECORDS), many[0]);
        hands.take(&arena, 5, RECORDS);
        assert_eq!(arena.taken(), size(WHOLE) + size(2) + at_once(5));
        assert!(arena.pool().next <= 3 * BATCH, "a number is used again");
        assert_eq!(arena.words(many[0])[0].load(Relaxed), 7);
    }

    #[test]
    fn what_is_left_of_many_worlds_comes_together() {
        let arena = Arena::new(1 << 30);
        let mut hands = Units::default();
        let all: Vec<u32> = (0..16 * units(WHOLE))
            .map(|_| hands.take(&arena, WHOLE, RECORDS))
            .collect();
        let give = |hands: &mut Units, unit: u32| {
            assert!(arena.release(unit));
            hands.give(&arena, unit);
        };
        // The first half keeps seven units of eight, and the second one of them.
        let is_kept = |at: usize| match at < all.len() / 2 {
            true => at % 8 != 0,
            false => at % 8 == 0,
        };
        let (mut full, mut thin) = (Vec::new(), Vec::new());
        for (at, unit) in all.iter().enumerate() {
            match is_kept(at) {
                false => give(&mut hands, *unit),
                true if at < all.len() / 2 => full.push(*unit),
                true => thin.push(*unit),
            }
        }
        hands.give_all(&arena);
        arena.trim();
        let taken = arena.taken();
        full.extend(thin.iter().map(|_| hands.take(&arena, WHOLE, RECORDS)));
        thin.into_iter().for_each(|unit| give(&mut hands, unit));
        hands.give_all(&arena);
        arena.trim();
        assert!(
            arena.taken() < taken * 5 / 8,
            "{} of {taken}",
            arena.taken()
        );
    }
}
