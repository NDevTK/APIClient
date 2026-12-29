//! The storage of blocks and of table nodes, shared by every world and thread of an instance. A unit is a piece of 16 to
//! 256 bytes named by a 32-bit number. How many hold it lies beside the units, so that counting a shared block writes no
//! page of blocks.
//!
//! Everything but `Mem` reads and writes units as rows of atomic words, which no misuse turns into undefined behaviour;
//! relaxed loads and stores of them are the machine's plain ones.

use std::alloc::{Layout, alloc_zeroed, dealloc, handle_alloc_error};
use std::ptr;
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
/// above these bits and its place in the chunk below them. Miri runs every path over smaller sizes.
const PLACE_BITS: u32 = if cfg!(miri) { 8 } else { 15 };
const CHUNK: usize = 1 << PLACE_BITS;
/// Chunks an arena can hold: 64 GiB of units, a floor of the machine and not of a page.
const CHUNKS: usize = if cfg!(miri) {
    1 << 10
} else {
    1 << (32 - PLACE_BITS)
};
/// Chunks that are left for the step that runs when the arena first says it is `short`: one for each class, and as many
/// again for what the step makes.
const LEFT: usize = 2 * WHOLE;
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

#[repr(C, align(4096))]
struct Chunk {
    words: [AtomicU64; CHUNK * GRAIN_WORDS],
    counts: [AtomicU32; CHUNK],
    class: usize,
}

#[derive(Default)]
struct Pool {
    free: [Vec<u32>; WHOLE + 1],
    /// Chunks of each class, the numbers of chunks given back to the system, and the first number never used.
    chunks: [usize; WHOLE + 1],
    vacant: Vec<usize>,
    next: usize,
    /// Bytes that the arena takes from the system at most.
    ceiling: usize,
}

impl Pool {
    /// Bytes taken from the system for units.
    fn taken(&self) -> usize {
        self.chunks.iter().sum::<usize>() * size_of::<Chunk>()
    }

    fn spare(&self) -> usize {
        let spare = self.free[WHOLE].len() * cost(WHOLE);
        assert!(
            spare <= self.taken(),
            "a free block is of a chunk that was taken"
        );
        spare
    }

    /// How many of its bytes it leaves for the steps that run once it is short.
    fn reserve(&self) -> usize {
        LEAST.max(self.ceiling / 16)
    }
}

/// The bytes that steps are left at the least.
const LEAST: usize = LEFT * size_of::<Chunk>();

pub struct Arena {
    chunks: Box<[AtomicPtr<Chunk>]>,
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
        // SAFETY: an `AtomicPtr` of zeros is a null pointer.
        let chunks = unsafe { Box::new_zeroed_slice(CHUNKS).assume_init() };
        let arena = Arena {
            chunks,
            pool: Mutex::new(Pool {
                ceiling,
                ..Pool::default()
            }),
            beside: AtomicUsize::new(0),
        };
        let mut first = Vec::new();
        arena.take(WHOLE, &mut first);
        assert_eq!(
            first.pop(),
            Some(ZERO),
            "the first unit of an arena is the zero unit"
        );
        arena.count(ZERO).store(1, Relaxed);
        arena.pool().free[WHOLE].append(&mut first);
        arena
    }

    fn pool(&self) -> MutexGuard<'_, Pool> {
        self.pool.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[inline(always)]
    fn chunk(&self, unit: u32) -> &Chunk {
        // Relaxed suffices: a thread learns of a unit through the pool's lock or through a root handed to it, and both
        // order the store of its chunk before.
        let chunk = self.chunks[(unit >> PLACE_BITS) as usize].load(Relaxed);
        // SAFETY: a stored chunk is whole and stays until `trim` finds all its units free or the arena goes; the caller
        // names a unit that is held.
        unsafe { chunk.as_ref() }.expect("a unit is named whose chunk is not there")
    }

    /// The size class of `unit`.
    #[inline]
    pub fn class(&self, unit: u32) -> usize {
        self.chunk(unit).class
    }

    /// The words of `unit`.
    #[inline(always)]
    pub fn words(&self, unit: u32) -> &[AtomicU64] {
        let chunk = self.chunk(unit);
        let each = chunk.class * GRAIN_WORDS;
        let first = (unit as usize % CHUNK) * each;
        &chunk.words[first..first + each]
    }

    #[inline(always)]
    fn count(&self, unit: u32) -> &AtomicU32 {
        &self.chunk(unit).counts[unit as usize % CHUNK]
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
            let layout = Layout::new::<Chunk>();
            let taken = pool.taken() + layout.size() + self.beside.load(Relaxed);
            assert!(
                taken <= pool.ceiling,
                "a step made more than the {} bytes left to it: it has to rest sooner",
                pool.reserve()
            );
            short = taken + pool.reserve() > pool.ceiling;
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
            self.chunks[at].store(chunk, Release);
            pool.chunks[class] += 1;
            let first = (at << PLACE_BITS) as u32;
            pool.free[class].extend((first..first + units(class) as u32).rev());
        }
        let from = pool.free[class].len().saturating_sub(BATCH);
        into.extend(pool.free[class].drain(from..));
        short
    }

    /// Whether the steps that run next have what `take` leaves to them, in whole blocks that are free or not taken yet.
    pub fn has_room(&self) -> bool {
        let pool = self.pool();
        pool.taken() + self.beside.load(Relaxed) + pool.reserve() <= pool.ceiling + pool.spare()
    }

    /// Bytes of what is taken that are whole blocks and free, which a chunk keeps that has one in use.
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
            let mut free = vec![0; pool.next];
            for unit in &pool.free[class] {
                free[(unit >> PLACE_BITS) as usize] += 1;
            }
            pool.free[class].retain(|unit| free[(unit >> PLACE_BITS) as usize] < units(class));
            for at in (0..free.len()).filter(|at| free[*at] == units(class)) {
                let chunk = self.chunks[at].swap(ptr::null_mut(), Relaxed);
                // SAFETY: allocated in `take` with this layout. All its units were in the pool, which is locked, so nobody
                // holds one, and their numbers are gone from it.
                unsafe { dealloc(chunk.cast(), Layout::new::<Chunk>()) };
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
        for chunk in &mut self.chunks {
            let chunk = *chunk.get_mut();
            if !chunk.is_null() {
                // SAFETY: allocated in `take` with this layout, and no root outlives the arena it holds.
                unsafe { dealloc(chunk.cast(), Layout::new::<Chunk>()) };
            }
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
        let one = arena.taken();
        let many: Vec<u32> = (0..3 * units(2))
            .map(|_| hands.take(&arena, 2, RECORDS))
            .collect();
        assert_eq!(arena.taken(), 4 * one);
        for unit in &many[1..] {
            assert!(arena.release(*unit));
            hands.give(&arena, *unit);
        }
        hands.give_all(&arena);
        arena.words(many[0])[0].store(7, Relaxed);
        arena.trim();
        assert_eq!(arena.taken(), 2 * one, "the chunk of the first unit stays");
        assert_ne!(hands.take(&arena, 2, RECORDS), many[0]);
        hands.take(&arena, 5, RECORDS);
        assert_eq!(arena.taken(), 3 * one, "a number given back is used again");
        assert_eq!(arena.words(many[0])[0].load(Relaxed), 7);
    }
}
