//! The storage of blocks and of table nodes, shared by every world and thread of an instance. A unit is a piece of 16 to
//! 256 bytes named by a 32-bit number. How many hold it lies beside the units, so that counting a shared block writes no
//! page of blocks.

use std::alloc::{Layout, alloc_zeroed, dealloc, handle_alloc_error};
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};

/// Bytes of a block, and of the largest unit.
pub const BLOCK: usize = 256;
/// Sizes of units are multiples of this; a size's class is how many.
pub const GRAIN: usize = 16;
/// The class of a whole block.
pub const WHOLE: usize = BLOCK / GRAIN;

/// Units of a chunk, the piece the arena takes from the system for units of one class: a unit's number is its chunk's
/// above these bits and its place in the chunk below them.
const PLACE_BITS: u32 = 15;
const CHUNK: usize = GRAIN << PLACE_BITS;
/// Chunks an arena can hold: 64 GiB of units, a floor of the machine and not of a page.
const CHUNKS: usize = 1 << (32 - PLACE_BITS);
/// Units a thread takes from the arena or gives back at once.
const BATCH: usize = 256;

/// The unit that is always zero: what an absent block reads as.
pub const ZERO: u32 = 0;

/// What a block holds: records, each with its head; or a part of a run of values or of bytes, which has none. It stands
/// above the count of holders.
pub const RECORDS: u32 = 0;
pub const VALUES: u32 = 1 << 28;
pub const BYTES: u32 = 2 << 28;
pub const CONTENT: u32 = 3 << 28;
/// The block is on its world's list of old blocks written since the last trace.
pub const WRITTEN: u32 = 1 << 30;
const HOLDERS: u32 = (1 << 28) - 1;

#[repr(C, align(4096))]
struct Chunk {
    units: [u8; CHUNK],
    counts: [AtomicU32; 1 << PLACE_BITS],
    class: usize,
}

struct Pool {
    free: [Vec<u32>; WHOLE + 1],
    /// Chunks of each class, and of all.
    chunks: [usize; WHOLE + 1],
    all: usize,
}

pub struct Arena {
    chunks: Box<[AtomicPtr<Chunk>]>,
    pool: Mutex<Pool>,
}

impl Arena {
    pub fn new() -> Arena {
        // SAFETY: an `AtomicPtr` of zeros is a null pointer.
        let chunks = unsafe { Box::new_zeroed_slice(CHUNKS).assume_init() };
        let arena = Arena {
            chunks,
            pool: Mutex::new(Pool {
                free: std::array::from_fn(|_| Vec::new()),
                chunks: [0; WHOLE + 1],
                all: 0,
            }),
        };
        let mut first = Vec::new();
        arena.take(WHOLE, &mut first);
        assert_eq!(
            first.pop(),
            Some(ZERO),
            "the first unit of an arena is the zero unit"
        );
        arena.count(ZERO).store(1, Ordering::Relaxed);
        arena.give(WHOLE, &mut first, 0);
        arena
    }

    #[inline(always)]
    fn chunk(&self, unit: u32) -> *mut Chunk {
        // Relaxed suffices: a thread learns of a unit through the pool's lock or through a root handed to it, and both
        // order the store of its chunk before.
        let chunk = self.chunks[(unit >> PLACE_BITS) as usize].load(Ordering::Relaxed);
        debug_assert!(
            !chunk.is_null(),
            "a unit is named before its chunk was taken"
        );
        chunk
    }

    /// The size class of `unit`.
    #[inline]
    pub fn class(&self, unit: u32) -> usize {
        // SAFETY: a unit's number is handed out only by `take`, after its chunk was stored; the class is never written
        // again, and a chunk lives as long as the arena.
        unsafe { (*self.chunk(unit)).class }
    }

    /// The bytes of `unit`, whose class the caller knows. Who holds the only count of a unit may write it; anyone who
    /// holds one may read it.
    #[inline(always)]
    pub fn unit(&self, unit: u32, class: usize) -> *mut u8 {
        debug_assert_eq!(
            class,
            self.class(unit),
            "a unit is taken for one of another size"
        );
        let place = (unit as usize % (1 << PLACE_BITS)) * class * GRAIN;
        // SAFETY: as in `class`, and the unit's place is inside its chunk.
        unsafe { (&raw mut (*self.chunk(unit)).units).cast::<u8>().add(place) }
    }

    #[inline(always)]
    fn count(&self, unit: u32) -> &AtomicU32 {
        // SAFETY: as in `class`; the counts are only ever read and written as atomics.
        unsafe { &(*self.chunk(unit)).counts[unit as usize % (1 << PLACE_BITS)] }
    }

    /// Whether the caller, who holds one count of `unit`, holds the only one.
    #[inline(always)]
    pub fn alone(&self, unit: u32) -> bool {
        // Acquire pairs with the release of the holder that let go last, so its reads end before our writes begin.
        self.count(unit).load(Ordering::Acquire) & HOLDERS == 1
    }

    /// What `unit` holds, and whether it is `WRITTEN`.
    #[inline]
    pub fn state(&self, unit: u32) -> u32 {
        self.count(unit).load(Ordering::Relaxed) & !HOLDERS
    }

    /// Says what `unit`, which the caller holds alone, holds.
    #[inline]
    pub fn set_state(&self, unit: u32, state: u32) {
        debug_assert!(self.alone(unit), "a shared unit's state is written");
        self.count(unit).store(state | 1, Ordering::Relaxed);
    }

    #[inline]
    pub fn hold(&self, unit: u32) {
        let before = self.count(unit).fetch_add(1, Ordering::Relaxed) & HOLDERS;
        assert!(
            before != 0 && before < HOLDERS,
            "a unit is held that nobody holds"
        );
    }

    /// Lets go of one count; whether it was the last, after which the unit is the caller's to give back.
    #[inline]
    pub fn release(&self, unit: u32) -> bool {
        debug_assert_ne!(unit, ZERO, "the zero unit is nobody's to release");
        self.alone(unit) || self.count(unit).fetch_sub(1, Ordering::AcqRel) & HOLDERS == 1
    }

    /// Puts free units of `class` into `into`, which is empty.
    #[cold]
    fn take(&self, class: usize, into: &mut Vec<u32>) {
        let mut pool = self.pool.lock().unwrap_or_else(PoisonError::into_inner);
        if pool.free[class].is_empty() {
            let layout = Layout::new::<Chunk>();
            // SAFETY: the layout is not empty.
            let chunk = unsafe { alloc_zeroed(layout) }.cast::<Chunk>();
            if chunk.is_null() {
                handle_alloc_error(layout);
            }
            // SAFETY: a new chunk, which nobody else knows of yet.
            unsafe { (*chunk).class = class };
            let at = pool.all;
            assert!(at < CHUNKS, "the arena's 64 GiB of units are used up");
            self.chunks[at].store(chunk, Ordering::Release);
            pool.all += 1;
            pool.chunks[class] += 1;
            let first = (at as u32) << PLACE_BITS;
            pool.free[class].extend((first..first + units(class) as u32).rev());
        }
        let from = pool.free[class].len().saturating_sub(BATCH);
        into.extend(pool.free[class].drain(from..));
    }

    /// Gives back every unit of `from`, which are of `class`, past the first `keep`.
    fn give(&self, class: usize, from: &mut Vec<u32>, keep: usize) {
        let mut pool = self.pool.lock().unwrap_or_else(PoisonError::into_inner);
        pool.free[class].extend(from.drain(keep..));
    }

    /// Bytes of units taken and not given back, those in the threads' own hands and their counts included.
    pub fn used(&self) -> usize {
        let pool = self.pool.lock().unwrap_or_else(PoisonError::into_inner);
        let each = (1..=WHOLE).map(|class| {
            (pool.chunks[class] * units(class) - pool.free[class].len()) * cost(class)
        });
        each.sum()
    }
}

/// Units of `class` in a chunk.
fn units(class: usize) -> usize {
    CHUNK / (class * GRAIN)
}

/// Bytes a unit of `class` takes with its count.
pub fn cost(class: usize) -> usize {
    class * GRAIN + size_of::<AtomicU32>()
}

impl Drop for Arena {
    fn drop(&mut self) {
        for chunk in &mut self.chunks {
            let chunk = *chunk.get_mut();
            if chunk.is_null() {
                break;
            }
            // SAFETY: every chunk was allocated in `take` with this layout, and no root outlives the arena it holds.
            unsafe { dealloc(chunk.cast(), Layout::new::<Chunk>()) };
        }
    }
}

/// A thread's own free units, so that taking one needs no lock.
#[derive(Default)]
pub struct Units {
    free: [Vec<u32>; WHOLE + 1],
}

impl Units {
    /// A unit of `class` with one holder, whose bytes are whatever its last one left.
    #[inline]
    pub fn take(&mut self, arena: &Arena, class: usize, state: u32) -> u32 {
        let free = &mut self.free[class];
        if free.is_empty() {
            arena.take(class, free);
        }
        let unit = free
            .pop()
            .expect("the arena hands out units or ends the process");
        arena.count(unit).store(state | 1, Ordering::Relaxed);
        unit
    }

    /// Gives back a unit whose last count was released.
    #[inline]
    pub fn give(&mut self, arena: &Arena, unit: u32) {
        let class = arena.class(unit);
        let free = &mut self.free[class];
        free.push(unit);
        if free.len() > 16 * BATCH {
            arena.give(class, free, BATCH);
        }
    }

    /// Bytes of the units at hand.
    pub fn spare(&self) -> usize {
        (1..=WHOLE)
            .map(|class| self.free[class].len() * cost(class))
            .sum()
    }

    pub fn give_all(&mut self, arena: &Arena) {
        for class in 1..=WHOLE {
            arena.give(class, &mut self.free[class], 0);
        }
    }
}
