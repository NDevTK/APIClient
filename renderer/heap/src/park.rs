//! A park: a world that stands aside, as bytes. It has the blocks that another world of the heap, its baseline, does not hold, as
//! they are, because they hold no address, and what a root has beside its tables. Resumed on the baseline it is the same world to
//! the last handle, whatever ran in between.
//!
//! Residual: it is of one session, since names, shapes and code are written as the store's numbers. A park for another session has
//! what those numbers mean beside it, which comes when every field that names a content has a type of its own.

use crate::arena::{Arena, CONTENT, RECORDS, Units, WHOLE, WORDS, ZERO};
use crate::packed;
use crate::table::{BITS, ENTRIES, Table, entry, release, set_entry};
use crate::world::APART;
use std::sync::atomic::Ordering::Relaxed;

/// The first word of a park: its form, and which of the two ways its build hands out places after a fork.
const FORM: u64 = 0x31_4B52_4150 << 8 | APART as u64;

/// A park is written and read as words.
pub(crate) struct Words<'a>(pub &'a [u8]);

impl Words<'_> {
    pub fn next(&mut self) -> u64 {
        let (word, rest) = self.0.split_first_chunk().expect("a park has all it names");
        self.0 = rest;
        u64::from_le_bytes(*word)
    }
}

pub(crate) fn put(out: &mut Vec<u8>, word: u64) {
    out.extend(word.to_le_bytes());
}

pub(crate) fn begin(out: &mut Vec<u8>) {
    put(out, FORM);
}

pub(crate) fn check(from: &mut Words<'_>) {
    assert_eq!(from.next(), FORM, "a park of another build");
}

/// A block that is gone: no block has this map.
const GONE: u64 = 0;

/// The units of two nodes of one level, or blocks, that are not the same, by the numbers of their blocks. A node that is not there
/// has none.
fn differ(
    arena: &Arena,
    [base, own]: [u32; 2],
    level: Option<u32>,
    block: u64,
    found: &mut Vec<(u64, u32)>,
) {
    if base == own {
        return;
    }
    let Some(level) = level else {
        return found.push((block, own));
    };
    let below = |node: u32, i| {
        if node == ZERO {
            ZERO
        } else {
            entry(arena, node, i)
        }
    };
    for i in 0..ENTRIES {
        let next = [below(base, i), below(own, i)];
        let block = block | (i as u64) << (BITS * level);
        // The recursion is as deep as the table is high, at most eleven.
        differ(arena, next, level.checked_sub(1), block, found);
    }
}

/// The node of a table as high as `height` that stands for it: a lower table is the first entry of what stands above it.
fn raised(arena: &Arena, units: &mut Units, table: &Table, height: u32) -> Table {
    let mut table = table.share(arena);
    table.raise(arena, units, height);
    table
}

/// Writes the blocks of `own` that are not those of `base`.
pub(crate) fn write(arena: &Arena, base: &Table, own: &Table, out: &mut Vec<u8>) {
    let height = base.height.max(own.height);
    let mut units = Units::default();
    let mut both = [base, own].map(|table| raised(arena, &mut units, table, height));
    let mut found = Vec::new();
    if height > 0 {
        let tops = [both[0].top, both[1].top];
        differ(arena, tops, Some(height - 1), 0, &mut found);
    }
    put(out, found.len() as u64);
    for (block, unit) in found {
        put(out, block);
        if unit == ZERO {
            put(out, GONE);
            continue;
        }
        let state = arena.state(unit) & CONTENT;
        let whole = packed::unpack(arena, unit);
        let map = packed::map_of(&whole, state);
        // A block with nothing in it is said to be there: its map has no bit, and what it holds stands above it.
        put(out, u64::from(map) | u64::from(state) << 32 | 1 << 63);
        for offset in (0..WORDS).filter(|offset| map >> offset & 1 != 0) {
            put(out, whole[offset]);
        }
    }
    both.iter_mut()
        .for_each(|table| table.release(arena, &mut units));
    units.give_all(arena);
}

/// Puts the blocks that `write` wrote into the table.
pub(crate) fn read(
    arena: &Arena,
    units: &mut Units,
    table: &mut Table,
    from: &mut Words<'_>,
) -> u32 {
    let count = from.next();
    for _ in 0..count {
        let (block, said) = (from.next(), from.next());
        let unit = if said == GONE {
            ZERO
        } else {
            let (map, state) = (said as u32, (said >> 32) as u32 & CONTENT);
            let whole = packed::spread(map, state == RECORDS, || from.next());
            packed::pack(arena, units, &whole, state).unwrap_or_else(|| {
                let unit = units.take(arena, WHOLE, state);
                for (into, word) in arena.words(unit).iter().zip(whole) {
                    into.store(word, Relaxed);
                }
                unit
            })
        };
        let at = table.entry(arena, units, block);
        let old = entry(arena, at.node, at.index);
        set_entry(arena, at, unit);
        if old != ZERO {
            release(arena, units, old, None);
        }
    }
    count as u32
}
