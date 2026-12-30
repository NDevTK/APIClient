//! The persistent table from block numbers to units: a radix tree of nodes of 16 entries, each node a unit of 64 bytes
//! and each entry the number of a unit below it, 0 where nothing is. Two worlds share every node neither has written
//! below since they parted. A node or a block may be written when it and every node above it has one holder.

use crate::arena::{Arena, GRAIN, RECORDS, Units, WHOLE, WRITTEN, ZERO};
use std::sync::atomic::Ordering::Relaxed;

pub const BITS: u32 = 4;
pub const ENTRIES: usize = 1 << BITS;
/// The size class of a node.
const NODE: usize = ENTRIES * size_of::<u32>() / GRAIN;

#[derive(Default)]
pub struct Table {
    /// The top node, or 0 for a table that holds nothing.
    pub top: u32,
    /// Levels of nodes, at most 11: a table of `height` levels names 16 to the power `height` blocks.
    pub height: u32,
}

/// The place of an entry: its node, which one world alone holds, and its index there.
#[derive(Clone, Copy)]
pub struct Entry {
    pub node: u32,
    pub index: usize,
}

/// The node of a table that has the entry of a block, and the first number of those blocks over `ENTRIES`. It stands as long as nobody writes the table.
#[derive(Default)]
pub struct Near {
    first: u64,
    node: u32,
}

fn index(block: u64, level: u32) -> usize {
    (block >> (BITS * level)) as usize % ENTRIES
}

/// The entry `index` of `node`. A word holds two.
#[inline(always)]
pub fn entry(arena: &Arena, node: u32, index: usize) -> u32 {
    (arena.words(node)[index / 2].load(Relaxed) >> (index % 2 * 32)) as u32
}

pub fn set_entry(arena: &Arena, at: Entry, unit: u32) {
    assert!(arena.alone(at.node), "a shared node is written");
    let word = &arena.words(at.node)[at.index / 2];
    let shift = at.index % 2 * 32;
    word.store(
        word.load(Relaxed) & !(0xFFFF_FFFF << shift) | u64::from(unit) << shift,
        Relaxed,
    );
}

/// The entries of `node` that name something, each with its index.
pub fn below(arena: &Arena, node: u32) -> impl Iterator<Item = (usize, u32)> {
    let words = arena.words(node);
    (0..ENTRIES).filter_map(move |i| {
        let unit = (words[i / 2].load(Relaxed) >> (i % 2 * 32)) as u32;
        (unit != ZERO).then_some((i, unit))
    })
}

/// Copies the node `unit` of level `level`, which another world also holds, for the caller alone.
#[cold]
fn part_node(arena: &Arena, units: &mut Units, unit: u32, level: u32) -> u32 {
    let own = units.take(arena, NODE, RECORDS);
    arena.copy(unit, own);
    for (_, below) in below(arena, own) {
        arena.hold(below);
    }
    release(arena, units, unit, Some(level));
    own
}

/// A copy of the block `unit`, which another world also holds, for the caller alone.
#[cold]
fn part_block(arena: &Arena, units: &mut Units, unit: u32) -> u32 {
    let own = units.take(arena, WHOLE, arena.state(unit) & !WRITTEN);
    arena.copy(unit, own);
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
        for (_, below) in below(arena, unit) {
            release(arena, units, below, level.checked_sub(1));
        }
    }
    units.give(arena, unit);
}

/// A node with no entry.
fn new_node(arena: &Arena, units: &mut Units) -> u32 {
    let unit = units.take(arena, NODE, RECORDS);
    arena.clear(unit);
    unit
}

/// A block of zeros.
pub fn new_block(arena: &Arena, units: &mut Units, state: u32) -> u32 {
    let unit = units.take(arena, WHOLE, state);
    arena.clear(unit);
    unit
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
            at = entry(arena, at, index(block, level));
        }
        at
    }

    /// The node that has the entry of `block`, or the zero unit.
    pub fn lowest(&self, arena: &Arena, block: u64) -> u32 {
        if !self.covers(block) {
            return ZERO;
        }
        (1..self.height).rev().fold(self.top, |at, level| match at {
            ZERO => ZERO,
            at => entry(arena, at, index(block, level)),
        })
    }

    /// The units of the `ENTRIES` blocks one of which is `block`.
    pub fn row(&self, arena: &Arena, block: u64) -> [u32; ENTRIES] {
        let node = self.lowest(arena, block);
        std::array::from_fn(|i| match node {
            ZERO => ZERO,
            node => entry(arena, node, i),
        })
    }

    /// The same as `find` for who asks for blocks that lie together: `near` keeps the node that has the entry of the last one.
    #[inline]
    pub fn find_near(&self, arena: &Arena, block: u64, near: &mut Near) -> u32 {
        let first = block >> BITS;
        if near.first != first || near.node == ZERO {
            (near.first, near.node) = (first, self.lowest(arena, block));
        }
        match near.node {
            ZERO => ZERO,
            node => entry(arena, node, index(block, 0)),
        }
    }

    /// Makes it so many levels high, if it is lower.
    pub fn raise(&mut self, arena: &Arena, units: &mut Units, height: u32) {
        while self.height < height {
            if self.top != ZERO {
                let node = new_node(arena, units);
                set_entry(arena, Entry { node, index: 0 }, self.top);
                self.top = node;
            }
            self.height += 1;
        }
    }

    /// The entry of `block`, with every node above it the caller's alone. It may be written until the table is next
    /// shared, swept or released.
    pub fn entry(&mut self, arena: &Arena, units: &mut Units, block: u64) -> Entry {
        while !self.covers(block) {
            self.raise(arena, units, self.height + 1);
        }
        let own = |units: &mut Units, unit, level| match unit {
            ZERO => new_node(arena, units),
            unit if arena.alone(unit) => unit,
            unit => part_node(arena, units, unit, level),
        };
        self.top = own(units, self.top, self.height - 1);
        let mut at = Entry {
            node: self.top,
            index: index(block, self.height - 1),
        };
        for level in (0..self.height - 1).rev() {
            let unit = entry(arena, at.node, at.index);
            let node = own(units, unit, level);
            if node != unit {
                set_entry(arena, at, node);
            }
            at = Entry {
                node,
                index: index(block, level),
            };
        }
        at
    }

    /// The unit of `block` as one of the caller's alone. An absent block stays absent.
    pub fn own(&mut self, arena: &Arena, units: &mut Units, block: u64) -> u32 {
        let at = self.entry(arena, units, block);
        let unit = entry(arena, at.node, at.index);
        if unit == ZERO || arena.alone(unit) {
            return unit;
        }
        let own = part_block(arena, units, unit);
        set_entry(arena, at, own);
        own
    }

    /// Shows the blocks that are there from this number on, each with its unit, until it is told to stop. A run names far more blocks than it
    /// has.
    pub fn each_from(&self, arena: &Arena, from: u64, show: &mut dyn FnMut(u64, u32) -> bool) {
        let mut left = Vec::new();
        if self.height > 0 && self.top != ZERO {
            left.push((self.top, self.height - 1, 0));
        }
        while let Some((node, level, first)) = left.pop() {
            for (index, unit) in below(arena, node) {
                let block = first + ((index as u64) << (BITS * level));
                if block + (1 << (BITS * level)) <= from {
                    continue;
                }
                match level {
                    0 if show(block, unit) => {}
                    0 => return,
                    _ => left.push((unit, level - 1, block)),
                }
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
