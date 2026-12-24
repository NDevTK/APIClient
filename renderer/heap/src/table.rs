//! The persistent table from block numbers to units: a radix tree of nodes of 64 entries, each node a unit and each entry
//! the number of a unit below it, 0 where nothing is. Two worlds share every node neither has written below since they
//! parted. A node or a block may be written when it and every node above it has one holder.

use crate::arena::{Arena, RECORDS, UNIT, Units, ZERO};
use std::ptr;
use std::sync::atomic::Ordering;

pub const BITS: u32 = 6;
pub const ENTRIES: usize = 1 << BITS;
const _: () = assert!(ENTRIES * size_of::<u32>() == UNIT, "a node fills its unit");

#[derive(Default)]
pub struct Table {
    /// The top node, or 0 for a table that holds nothing.
    pub top: u32,
    /// Levels of nodes, at most 8: a table of `height` levels names 64 to the power `height` blocks.
    pub height: u32,
}

fn index(block: u64, level: u32) -> usize {
    (block >> (BITS * level)) as usize % ENTRIES
}

/// Copies `unit`, which another world also holds, for the caller alone, and lets go of the shared one. `level` is the
/// level of a node, or `None` for a block.
#[cold]
fn part(arena: &Arena, units: &mut Units, unit: u32, level: Option<u32>) -> u32 {
    let own = units.take(arena);
    // SAFETY: both are whole units; the shared one is not written while it has more than one holder, and `own` is new.
    unsafe { ptr::copy_nonoverlapping(arena.unit(unit), arena.unit(own), UNIT) };
    let state = arena.state(unit).load(Ordering::Relaxed);
    arena
        .state(own)
        .store(state & !crate::arena::WRITTEN, Ordering::Relaxed);
    if level.is_some() {
        for &below in node(arena, own) {
            if below != ZERO {
                arena.hold(below);
            }
        }
    }
    release(arena, units, unit, level);
    own
}

/// Lets go of a node (`level` its level) or a block (`None`) and of everything only it held.
pub fn release(arena: &Arena, units: &mut Units, unit: u32, level: Option<u32>) {
    if !arena.release(unit) {
        return;
    }
    if let Some(level) = level {
        // The recursion is as deep as the table is high, at most eight.
        for &below in node(arena, unit) {
            if below != ZERO {
                release(arena, units, below, level.checked_sub(1));
            }
        }
    }
    units.give(arena, unit);
}

pub fn node(arena: &Arena, unit: u32) -> &[u32; ENTRIES] {
    // SAFETY: a node is a unit of 64 numbers, aligned to 256; it is written only by a sole holder with no such reference.
    unsafe { &*arena.unit(unit).cast() }
}

impl Table {
    pub fn covers(&self, block: u64) -> bool {
        self.height != 0 && block >> (self.height * BITS) == 0
    }

    /// The unit of `block`, or the zero unit.
    pub fn find(&self, arena: &Arena, block: u64) -> u32 {
        if !self.covers(block) {
            return ZERO;
        }
        let mut at = self.top;
        for level in (0..self.height).rev() {
            if at == ZERO {
                return ZERO;
            }
            at = node(arena, at)[index(block, level)];
        }
        at
    }

    /// The entry of `block`, with every node above it the caller's alone. It stays writable until the table is next
    /// shared, swept or released.
    pub fn entry(&mut self, arena: &Arena, units: &mut Units, block: u64) -> *mut u32 {
        while !self.covers(block) {
            if self.top != ZERO {
                let top = empty(arena, units);
                // SAFETY: `top` is a new node nobody else names.
                unsafe { *arena.unit(top).cast::<u32>() = self.top };
                self.top = top;
            }
            self.height += 1;
        }
        let mut entry: *mut u32 = &raw mut self.top;
        for level in (0..self.height).rev() {
            // SAFETY: `entry` is the top or an entry of a node this loop made the caller's alone.
            unsafe {
                if *entry == ZERO {
                    *entry = empty(arena, units);
                } else if !arena.alone(*entry) {
                    *entry = part(arena, units, *entry, Some(level));
                }
                entry = arena.unit(*entry).cast::<u32>().add(index(block, level));
            }
        }
        entry
    }

    /// The unit of `block` as the caller's alone, copied if it was shared. An absent block stays absent.
    pub fn own(&mut self, arena: &Arena, units: &mut Units, block: u64) -> u32 {
        let entry = self.entry(arena, units, block);
        // SAFETY: `entry` gave the only pointer to it, just now.
        unsafe {
            if *entry != ZERO && !arena.alone(*entry) {
                *entry = part(arena, units, *entry, None);
            }
            *entry
        }
    }

    /// Another holder of the same table.
    pub fn share(&self, arena: &Arena) -> Table {
        if self.top != ZERO {
            arena.hold(self.top);
        }
        Table {
            top: self.top,
            height: self.height,
        }
    }

    pub fn release(&mut self, arena: &Arena, units: &mut Units) {
        if self.top != ZERO {
            release(arena, units, self.top, self.height.checked_sub(1));
        }
        *self = Table::default();
    }
}

/// A node with no entry, or a block of zeros.
pub fn empty(arena: &Arena, units: &mut Units) -> u32 {
    let unit = units.take(arena);
    debug_assert_eq!(arena.state(unit).load(Ordering::Relaxed), RECORDS);
    // SAFETY: a unit just taken has no other holder.
    unsafe { ptr::write_bytes(arena.unit(unit), 0, UNIT) };
    unit
}
