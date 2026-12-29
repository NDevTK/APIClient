//! What the units of a heap are spent on, counted over worlds that share them: a measurement, not a part of the engine.

use crate::arena::{CONTENT, RECORDS, ZERO, cost};
use crate::packed;
use crate::record::{PLACE, Record, words_as};
use crate::table::{Table, below};
use crate::world::{Heap, Root, World};
use std::collections::HashSet;
use std::sync::atomic::AtomicU64;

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

/// For one measurement: bytes of each kind of record, 0 for dead ones, 252 for values, 253 for plain and content, 254 for table nodes.
#[derive(Default)]
pub struct Kinds {
    met: HashSet<u32>,
    pub bytes: std::collections::BTreeMap<u8, usize>,
}

impl Kinds {
    pub fn add(&mut self, heap: &Heap, root: &Root) {
        for table in root.tables() {
            let mut left = vec![(table.top, table.height)];
            while let Some((unit, level)) = left.pop() {
                if unit == ZERO || !self.met.insert(unit) {
                    continue;
                }
                let bytes = cost(heap.arena.class(unit));
                if level > 0 {
                    *self.bytes.entry(254).or_default() += bytes;
                    left.extend(below(&heap.arena, unit).map(|(_, unit)| (unit, level - 1)));
                    continue;
                }
                match heap.arena.state(unit) & CONTENT {
                    RECORDS => {}
                    crate::arena::VALUES => { *self.bytes.entry(252).or_default() += bytes; continue; }
                    _ => { *self.bytes.entry(253).or_default() += bytes; continue; }
                }
                let whole = packed::unpack(&heap.arena, unit);
                let heads: Vec<_> = packed::heads(&whole).collect();
                let all: usize = heads.iter().map(|head| head.2).sum::<usize>().max(1);
                for (_, kind, places) in heads {
                    *self.bytes.entry(kind).or_default() += bytes * places / all;
                }
            }
        }
    }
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
                left.extend(below(&heap.arena, unit).map(|(_, unit)| (unit, level - 1)));
                continue;
            }
            self.blocks += cost(heap.arena.class(unit));
            let whole = packed::unpack(&heap.arena, unit);
            if heap.arena.state(unit) & CONTENT != RECORDS {
                self.runs += whole.iter().filter(|word| **word != 0).count() * PLACE;
                continue;
            }
            let words = whole.map(AtomicU64::new);
            for (offset, kind, places) in packed::heads(&whole).filter(|head| head.1 != 0) {
                let live = kind != T::KIND || lives(words_as::<T>(&words[offset..offset + places]));
                *(if live { &mut self.live } else { &mut self.dead }) += places * PLACE;
            }
        }
    }
}
