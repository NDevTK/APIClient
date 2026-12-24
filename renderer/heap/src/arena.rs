//! Units of 256 bytes, the storage of blocks and of table nodes, shared by every world and thread of an instance. A unit
//! is named by a 32-bit number. What is counted or marked about a unit lies beside the units, so that counting a shared
//! block or marking a record in it writes no page of blocks.

use std::alloc::{Layout, alloc_zeroed, dealloc, handle_alloc_error};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, AtomicU8, AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};

/// Bytes of a unit.
pub const UNIT: usize = 256;
/// Units of a chunk, the piece the arena takes from the system.
const CHUNK: usize = 4096;
/// Chunks an arena can hold: 64 GiB of units, a floor of the machine and not of a page.
const CHUNKS: usize = 1 << 16;
/// Units a thread takes from the arena or gives back at once.
const BATCH: usize = 256;

/// The unit that is always zero: what an absent block reads as.
pub const ZERO: u32 = 0;

/// What a block holds: records, each with its head; or a part of a run of values or of bytes, which has none.
pub const RECORDS: u8 = 0;
pub const VALUES: u8 = 1;
pub const BYTES: u8 = 2;
/// The block is on its world's list of old blocks written since the last trace.
pub const WRITTEN: u8 = 0x80;

#[repr(C, align(4096))]
struct Chunk {
    units: [[u8; UNIT]; CHUNK],
    counts: [AtomicU32; CHUNK],
    marks: [AtomicU32; CHUNK],
    states: [AtomicU8; CHUNK],
}

struct Pool {
    free: Vec<u32>,
    chunks: usize,
}

pub struct Arena {
    chunks: Box<[AtomicPtr<Chunk>]>,
    pool: Mutex<Pool>,
}

impl Arena {
    pub fn new() -> Arena {
        let chunks = (0..CHUNKS).map(|_| AtomicPtr::new(null_mut())).collect();
        let arena = Arena {
            chunks,
            pool: Mutex::new(Pool {
                free: Vec::new(),
                chunks: 0,
            }),
        };
        let mut first = Vec::new();
        arena.take(&mut first);
        let zero = first.pop();
        assert_eq!(
            zero,
            Some(ZERO),
            "the first unit of an arena is the zero unit"
        );
        arena.count(ZERO).store(1, Ordering::Relaxed);
        arena.give(&mut first, 0);
        arena
    }

    fn chunk(&self, unit: u32) -> *mut Chunk {
        // Relaxed suffices: a thread learns of a unit through the pool's lock or through a root handed to it, and both
        // order the store of its chunk before.
        let chunk = self.chunks[unit as usize / CHUNK].load(Ordering::Relaxed);
        debug_assert!(
            !chunk.is_null(),
            "a unit is named before its chunk was taken"
        );
        chunk
    }

    /// The bytes of `unit`. Who holds the only count of a unit may write it; anyone who holds one may read it.
    #[inline]
    pub fn unit(&self, unit: u32) -> *mut u8 {
        // SAFETY: a unit's number is handed out only by `take`, after its chunk was stored.
        unsafe { (&raw mut (*self.chunk(unit)).units[unit as usize % CHUNK]).cast() }
    }

    #[inline]
    pub fn count(&self, unit: u32) -> &AtomicU32 {
        // SAFETY: as in `unit`; a chunk lives as long as the arena, and its counts are only ever read as atomics.
        unsafe { &(*self.chunk(unit)).counts[unit as usize % CHUNK] }
    }

    /// The live places of a block while a trace runs, zero at any other time.
    #[inline]
    pub fn marks(&self, unit: u32) -> &AtomicU32 {
        // SAFETY: as in `count`.
        unsafe { &(*self.chunk(unit)).marks[unit as usize % CHUNK] }
    }

    #[inline]
    pub fn state(&self, unit: u32) -> &AtomicU8 {
        // SAFETY: as in `count`.
        unsafe { &(*self.chunk(unit)).states[unit as usize % CHUNK] }
    }

    /// Whether the caller, who holds one count of `unit`, holds the only one.
    #[inline]
    pub fn alone(&self, unit: u32) -> bool {
        // Acquire pairs with the release of the holder that let go last, so its reads end before our writes begin.
        self.count(unit).load(Ordering::Acquire) == 1
    }

    pub fn hold(&self, unit: u32) {
        let before = self.count(unit).fetch_add(1, Ordering::Relaxed);
        assert!(
            before != 0 && before < u32::MAX,
            "a unit is held that nobody holds"
        );
    }

    /// Lets go of one count; whether it was the last, after which the unit is the caller's to give back.
    pub fn release(&self, unit: u32) -> bool {
        debug_assert_ne!(unit, ZERO, "the zero unit is nobody's to release");
        if self.alone(unit) {
            self.count(unit).store(0, Ordering::Relaxed);
            return true;
        }
        self.count(unit).fetch_sub(1, Ordering::AcqRel) == 1
    }

    /// Puts free units into `into`, which is empty.
    #[cold]
    pub fn take(&self, into: &mut Vec<u32>) {
        let mut pool = self.pool.lock().unwrap_or_else(PoisonError::into_inner);
        if pool.free.is_empty() {
            let layout = Layout::new::<Chunk>();
            // SAFETY: the layout is not empty.
            let chunk = unsafe { alloc_zeroed(layout) }.cast::<Chunk>();
            if chunk.is_null() {
                handle_alloc_error(layout);
            }
            let at = pool.chunks;
            assert!(at < CHUNKS, "the arena's 64 GiB of units are used up");
            self.chunks[at].store(chunk, Ordering::Release);
            pool.chunks += 1;
            pool.free
                .extend((0..CHUNK).rev().map(|i| (at * CHUNK + i) as u32));
        }
        let from = pool.free.len().saturating_sub(BATCH);
        into.extend(pool.free.drain(from..));
    }

    /// Gives back every unit of `from` past the first `keep`.
    pub fn give(&self, from: &mut Vec<u32>, keep: usize) {
        let mut pool = self.pool.lock().unwrap_or_else(PoisonError::into_inner);
        pool.free.extend(from.drain(keep..));
    }

    /// Units taken and not given back, those in the threads' own hands included.
    pub fn used(&self) -> usize {
        let pool = self.pool.lock().unwrap_or_else(PoisonError::into_inner);
        pool.chunks * CHUNK - pool.free.len()
    }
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
    free: Vec<u32>,
}

impl Units {
    /// A unit with one count, whose bytes are whatever its last holder left.
    #[inline]
    pub fn take(&mut self, arena: &Arena) -> u32 {
        if self.free.is_empty() {
            arena.take(&mut self.free);
        }
        let unit = self
            .free
            .pop()
            .expect("the arena hands out units or ends the process");
        arena.count(unit).store(1, Ordering::Relaxed);
        arena.state(unit).store(RECORDS, Ordering::Relaxed);
        unit
    }

    /// Gives back a unit whose last count was released.
    #[inline]
    pub fn give(&mut self, arena: &Arena, unit: u32) {
        debug_assert_eq!(
            arena.count(unit).load(Ordering::Relaxed),
            0,
            "a held unit is given back"
        );
        self.free.push(unit);
        if self.free.len() > 16 * BATCH {
            arena.give(&mut self.free, BATCH);
        }
    }

    pub fn spare(&self) -> usize {
        self.free.len()
    }

    pub fn give_all(&mut self, arena: &Arena) {
        arena.give(&mut self.free, 0);
    }
}
