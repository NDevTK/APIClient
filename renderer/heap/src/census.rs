//! What the units of a heap are spent on, counted over worlds that share them: a measurement, not a part of the engine.

use crate::arena::{BLOCK, CONTENT, RECORDS, ZERO, cost};
use crate::mem::Heads;
use crate::packed;
use crate::record::{PLACE, Record};
use crate::table::{Table, node};
use crate::world::{Heap, Root, World};
use std::collections::HashSet;

#[repr(align(8))]
struct Whole([u8; BLOCK]);

/// Bytes, each unit counted once.
#[derive(Default, Debug, Clone, Copy)]
pub struct Census {
    pub nodes: usize,
    pub blocks: usize,
    /// Of the blocks: records that live, records that are dead and not reclaimed, and the values of runs and stacks.
    pub live: usize,
    pub dead: usize,
    pub runs: usize,
}

impl Census {
    /// Counts `world` and `roots`. A record of type `T` lives if `lives` says so, any other if it was not reclaimed.
    pub fn of<'a, T: Record + ?Sized>(
        world: &'a World,
        roots: impl Iterator<Item = &'a Root>,
        lives: &dyn Fn(&T) -> bool,
    ) -> Census {
        let mut census = Census::default();
        let mut met = HashSet::new();
        let heap = world.heap();
        for table in world
            .tables()
            .into_iter()
            .chain(roots.flat_map(Root::tables))
        {
            census.table(heap, table, &mut met, lives);
        }
        census
    }

    fn table<T: Record + ?Sized>(
        &mut self,
        heap: &Heap,
        table: &Table,
        met: &mut HashSet<u32>,
        lives: &dyn Fn(&T) -> bool,
    ) {
        let mut left = vec![(table.top, table.height)];
        while let Some((unit, level)) = left.pop() {
            if unit == ZERO || !met.insert(unit) {
                continue;
            }
            if level > 0 {
                self.nodes += cost(heap.arena.class(unit));
                left.extend(
                    node(&heap.arena, unit)
                        .iter()
                        .map(|below| (*below, level - 1)),
                );
                continue;
            }
            self.blocks += cost(heap.arena.class(unit));
            let mut whole = Whole([0; BLOCK]);
            packed::unpack(&heap.arena, unit, whole.0.as_mut_ptr());
            if heap.arena.state(unit) & CONTENT != RECORDS {
                self.runs += whole
                    .0
                    .chunks(PLACE)
                    .filter(|cell| cell.iter().any(|b| *b != 0))
                    .count()
                    * PLACE;
                continue;
            }
            let at = whole.0.as_mut_ptr();
            // SAFETY: a whole block of records.
            for (offset, kind, places) in unsafe { Heads::new(at) }.filter(|head| head.1 != 0) {
                // SAFETY: the walk has checked that the record ends inside the block.
                let of = |at: *mut u8| lives(unsafe { &*T::cast(at.add(offset * PLACE), places) });
                let live = kind != T::KIND || of(at);
                *(if live { &mut self.live } else { &mut self.dead }) += places * PLACE;
            }
        }
    }
}
