//! The persistent table from block numbers to units: a radix tree of nodes of 16 entries, each node a unit of 64 bytes
//! and each entry the number of a unit below it, 0 where nothing is. Two worlds share every node neither has written below since they
//! parted. A node or a block may be written when it and every node above it has one holder.

use crate::arena::{Arena, GRAIN, RECORDS, Units, WHOLE, WRITTEN, ZERO};
use crate::packed;
use std::ptr;

pub const BITS: u32 = 4;
pub const ENTRIES: usize = 1 << BITS;
/// The size class of a node.
pub const NODE: usize = ENTRIES * size_of::<u32>() / GRAIN;

#[derive(Default)]
pub struct Table {
    /// The top node, or 0 for a table that holds nothing.
    pub top: u32,
    /// Levels of nodes, at most 11: a table of `height` levels names 16 to the power `height` blocks.
    pub height: u32,
}

fn index(block: u64, level: u32) -> usize {
    (block >> (BITS * level)) as usize % ENTRIES
}

/// Copies the node `unit` of level `level`, which another world also holds, for the caller alone.
#[cold]
fn part_node(arena: &Arena, units: &mut Units, unit: u32, level: u32) -> u32 {
    let own = units.take(arena, NODE, RECORDS);
    // SAFETY: both are nodes; the shared one is not written while it has more than one holder, and `own` is new.
    unsafe {
        ptr::copy_nonoverlapping(arena.unit(unit, NODE), arena.unit(own, NODE), NODE * GRAIN)
    };
    for &below in node(arena, own) {
        if below != ZERO {
            arena.hold(below);
        }
    }
    release(arena, units, unit, Some(level));
    own
}

/// The block `unit` as a whole one of the caller's alone, in place of the shared or packed one.
#[cold]
fn part_block(arena: &Arena, units: &mut Units, unit: u32) -> u32 {
    let own = units.take(arena, WHOLE, arena.state(unit) & !WRITTEN);
    packed::unpack(arena, unit, arena.unit(own, WHOLE));
    release(arena, units, unit, None);
    own
}

/// Lets go of a node (`level` its level) or a block (`None`) and of everything only it held.
pub fn release(arena: &Arena, units: &mut Units, unit: u32, level: Option<u32>) {
    if !arena.release(unit) {
        return;
    }
    if let Some(level) = level {
        // The recursion is as deep as the table is high, at most eleven.
        for &below in node(arena, unit) {
            if below != ZERO {
                release(arena, units, below, level.checked_sub(1));
            }
        }
    }
    units.give(arena, unit);
}

pub fn node(arena: &Arena, unit: u32) -> &[u32; ENTRIES] {
    // SAFETY: a node is a unit of 16 numbers; it is written only by a sole holder with no such reference.
    unsafe { &*arena.unit(unit, NODE).cast() }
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
                let top = new_node(arena, units);
                // SAFETY: `top` is a new node nobody else names.
                unsafe { *arena.unit(top, NODE).cast::<u32>() = self.top };
                self.top = top;
            }
            self.height += 1;
        }
        let mut entry: *mut u32 = &raw mut self.top;
        for level in (0..self.height).rev() {
            // SAFETY: `entry` is the top or an entry of a node this loop made the caller's alone.
            unsafe {
                if *entry == ZERO {
                    *entry = new_node(arena, units);
                } else if !arena.alone(*entry) {
                    *entry = part_node(arena, units, *entry, level);
                }
                entry = arena
                    .unit(*entry, NODE)
                    .cast::<u32>()
                    .add(index(block, level));
            }
        }
        entry
    }

    /// The unit of `block` as a whole one of the caller's alone, and whether it was made so now. An absent block stays
    /// absent.
    pub fn own(&mut self, arena: &Arena, units: &mut Units, block: u64) -> (u32, bool) {
        let entry = self.entry(arena, units, block);
        // SAFETY: `entry` gave the only pointer to it, just now.
        unsafe {
            let ready = *entry == ZERO || arena.alone(*entry) && arena.class(*entry) == WHOLE;
            if !ready {
                *entry = part_block(arena, units, *entry);
            }
            (*entry, !ready)
        }
    }

    /// Packs `block`, which this world alone holds, if it is whole and smaller packed.
    pub fn pack(&mut self, arena: &Arena, units: &mut Units, block: u64) {
        let entry = self.entry(arena, units, block);
        // SAFETY: as in `own`; a whole block's bytes are read while nobody writes them.
        unsafe {
            if *entry == ZERO || arena.class(*entry) != WHOLE || !arena.alone(*entry) {
                return;
            }
            if let Some(packed) =
                packed::pack(arena, units, arena.unit(*entry, WHOLE), arena.state(*entry))
            {
                release(arena, units, *entry, None);
                *entry = packed;
            }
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

/// A node with no entry.
fn new_node(arena: &Arena, units: &mut Units) -> u32 {
    empty(arena, units, NODE, RECORDS)
}

/// A block of zeros.
pub fn new_block(arena: &Arena, units: &mut Units, state: u32) -> u32 {
    empty(arena, units, WHOLE, state)
}

fn empty(arena: &Arena, units: &mut Units, class: usize, state: u32) -> u32 {
    let unit = units.take(arena, class, state);
    // SAFETY: a unit just taken has no other holder.
    unsafe { ptr::write_bytes(arena.unit(unit, class), 0, class * GRAIN) };
    unit
}
