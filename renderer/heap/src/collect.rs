//! Reclaiming dead records of the world a thread runs (docs/renderer-design.md §4). Handles are given out in order and a
//! block another world shares was last written before the two parted, so only blocks this world alone holds, and its
//! stack, can name a record made since. A trace therefore reads those and nothing shared, and it reclaims only records
//! made since the last fork that is still shared, or, for the young ones, since the last trace.
//!
//! No handle moves and nothing is charged: a path cannot tell that a trace ran. What is dead stays as a head of kind 0,
//! and a block with nothing alive leaves the table.

use crate::arena::{Arena, RECORDS, UNIT, VALUES, WRITTEN, ZERO};
use crate::mem::{Heads, Mem, PLACES, RUN_BYTES, RUN_VALUES};
use crate::record::{Head, Kind, PLACE};
use crate::stack::Stack;
use crate::table::{BITS, ENTRIES, Table, node};
use crate::value::Value;
use std::sync::atomic::Ordering;

/// Finds what is alive from what names it.
pub struct Tracer<'a> {
    arena: &'a Arena,
    kinds: &'a [Option<Kind>; 256],
    table: &'a Table,
    /// Records before this place are taken as alive and not looked into.
    from: u64,
    /// Marked records whose fields were not read yet.
    left: Vec<u64>,
}

impl Tracer<'_> {
    /// The record at `place` is named by a live one.
    #[inline]
    pub(crate) fn reach(&mut self, place: u64) {
        if place < self.from {
            return;
        }
        let unit = self.table.find(self.arena, place / PLACES);
        assert!(
            unit != ZERO,
            "a live record names the place {place}, which was reclaimed"
        );
        let marks = self.arena.marks(unit);
        let old = marks.load(Ordering::Relaxed);
        let mark = 1 << (place % PLACES);
        if old & mark == 0 {
            marks.store(old | mark, Ordering::Relaxed);
            self.left.push(place);
        }
    }

    fn finish(&mut self) {
        while let Some(place) = self.left.pop() {
            let block = place / PLACES;
            let unit = self.table.find(self.arena, block);
            // SAFETY: a unit's bytes, of which the head's two or eight are read and the record at them, whose size keeps
            // it inside the block.
            unsafe {
                let at = self.arena.unit(unit).cast_const();
                let head = *at.add((place % PLACES) as usize * PLACE).cast::<Head>();
                match head.kind {
                    RUN_VALUES => {
                        let blocks = *at.cast::<u64>() >> 8;
                        for block in block..block + blocks {
                            let unit = self.table.find(self.arena, block);
                            if unit != ZERO {
                                self.cells(unit, PLACES);
                            }
                        }
                    }
                    RUN_BYTES => {}
                    _ => self.record(at, (place % PLACES) as usize, head),
                }
            }
        }
    }

    /// # Safety
    /// `at` is a block, and `head` was read at its place `offset`.
    unsafe fn record(&mut self, at: *const u8, offset: usize, head: Head) {
        let Some(kind) = self.kinds[head.kind as usize] else {
            panic!(
                "a live record names one of kind {} (0 is reclaimed), which the heap was not told of",
                head.kind
            );
        };
        let places = head.places as usize;
        assert!(
            offset + places <= PLACES as usize,
            "a {} reaches past its block",
            kind.name
        );
        // SAFETY: the record is inside its block, and the kind's own trace reads it.
        unsafe { (kind.trace)(at.add(offset * PLACE), places, self) };
    }

    fn cells(&mut self, unit: u32, count: u64) {
        // SAFETY: a block is 32 values, whatever its bytes; nothing is written while a trace reads.
        let cells = unsafe {
            std::slice::from_raw_parts(self.arena.unit(unit).cast::<Value>(), count as usize)
        };
        for cell in cells {
            if let Some(place) = cell.place() {
                self.reach(place);
            }
        }
    }

    /// Reads every record of `unit`, block `block`, that lies before the traced places, as alive.
    fn whole(&mut self, unit: u32, block: u64) {
        let state = self.arena.state(unit).load(Ordering::Relaxed) & !WRITTEN;
        if state == VALUES {
            self.cells(unit, PLACES);
        } else if state == RECORDS {
            let at = self.arena.unit(unit).cast_const();
            // SAFETY: a block of records, which nobody writes while a trace reads.
            for (offset, kind, places) in unsafe { Heads::new(at) } {
                if kind != 0 && block * PLACES + (offset as u64) < self.from {
                    let head = Head {
                        kind,
                        places: places as u8,
                    };
                    // SAFETY: as found by the walk.
                    unsafe { self.record(at, offset, head) };
                }
            }
        }
    }

    /// Reads every block before the traced places that this world alone holds, below `unit` of `level` nodes, whose first
    /// block is `first`.
    fn own(&mut self, unit: u32, level: u32, first: u64) {
        if first * PLACES >= self.from || !self.arena.alone(unit) {
            return;
        }
        if level == 0 {
            return self.whole(unit, first);
        }
        for (i, &below) in node(self.arena, unit).iter().enumerate() {
            if below != ZERO {
                self.own(
                    below,
                    level - 1,
                    first + ((i as u64) << (BITS * (level - 1))),
                );
            }
        }
    }
}

/// Reclaims what a trace left unmarked.
struct Sweep<'a> {
    mem: &'a mut Mem,
    from: u64,
    /// The block records are being made in.
    open: Option<u64>,
    /// The first block past the run passed last, and whether that run is alive.
    run: (u64, bool),
    kept: usize,
}

impl Sweep<'_> {
    /// Sweeps below `unit`, a node of `level` levels whose first block is `first`; whether nothing is left in it.
    fn node(&mut self, unit: u32, level: u32, first: u64) -> bool {
        let each = 1 << (BITS * (level - 1));
        let from = self.from / PLACES;
        let mut left = 0;
        for i in 0..ENTRIES {
            let block = first + i as u64 * each;
            let below = node(&self.mem.heap.arena, unit)[i];
            if below == ZERO {
                continue;
            }
            if block + each <= from {
                left += 1;
                continue;
            }
            let empty = if level == 1 {
                self.block(below, block)
            } else {
                self.node(below, level - 1, block)
            };
            if empty {
                // Everything from `from` on is this world's alone, so its nodes and blocks are too.
                let arena = &self.mem.heap.arena;
                assert!(
                    arena.release(below),
                    "a block made since the last fork is shared"
                );
                self.mem.units.give(arena, below);
                // SAFETY: a node this world alone holds, to which no reference stands.
                unsafe { *arena.unit(unit).cast::<u32>().add(i) = ZERO };
            } else {
                left += 1;
            }
        }
        left == 0
    }

    fn block(&mut self, unit: u32, block: u64) -> bool {
        let arena = &self.mem.heap.arena;
        let marks = arena.marks(unit);
        let live = marks.load(Ordering::Relaxed);
        if live != 0 {
            marks.store(0, Ordering::Relaxed);
        }
        let at = arena.unit(unit);
        if arena.state(unit).load(Ordering::Relaxed) & !WRITTEN != RECORDS {
            if block >= self.run.0 {
                // SAFETY: the first block of a run begins with its head.
                self.run = (block + (unsafe { *at.cast::<u64>() } >> 8), live != 0);
            }
            self.kept += usize::from(self.run.1);
            return !self.run.1;
        }
        let start = self.from.saturating_sub(block * PLACES) as usize;
        if live == 0 && start == 0 && self.open != Some(block) {
            return true;
        }
        // SAFETY: a block of records this world alone holds.
        for (offset, kind, places) in unsafe { Heads::new(at) } {
            if offset >= start && kind != 0 && live >> offset & 1 == 0 {
                // SAFETY: the record is inside the block, and the walk has read its head.
                unsafe {
                    let dead = at.add(offset * PLACE);
                    dead.write_bytes(0, places * PLACE);
                    (*dead.cast::<Head>()).places = places as u8;
                }
            }
        }
        self.kept += 1;
        false
    }
}

const _: () = assert!(
    UNIT == PLACES as usize * PLACE,
    "a mark for each place of a block"
);

/// Traces from what the world itself holds and reclaims the dead among the records made from `from` on: the young ones,
/// or with `all` every one that no other world shares. `anchor` is the place of the record that names what the host
/// holds. Returns the blocks left from `from` on.
pub(crate) fn collect(
    mem: &mut Mem,
    stack: &mut Stack,
    anchor: u64,
    from: u64,
    all: bool,
) -> usize {
    let mut tracer = Tracer {
        arena: &mem.heap.arena,
        kinds: &mem.heap.kinds,
        table: &mem.table,
        from,
        left: Vec::new(),
    };
    if anchor != 0 {
        tracer.reach(anchor);
    }
    let (cells, below) = if all {
        let (cells, low) = stack.window();
        (cells, 0..low)
    } else {
        stack.unread()
    };
    for place in cells.iter().filter_map(|cell| cell.place()) {
        tracer.reach(place);
    }
    for block in below.start / PLACES..below.end.div_ceil(PLACES) {
        let unit = stack.table.find(tracer.arena, block);
        // A block of the stack that another world shares was written before the two parted.
        if unit != ZERO && tracer.arena.alone(unit) {
            tracer.cells(unit, (below.end - block * PLACES).min(PLACES));
        }
    }
    if all {
        if mem.table.top != ZERO {
            tracer.own(mem.table.top, mem.table.height, 0);
        }
    } else {
        for &block in &mem.written {
            tracer.whole(mem.table.find(tracer.arena, block), block);
        }
    }
    tracer.finish();

    for block in std::mem::take(&mut mem.written) {
        let unit = mem.table.find(&mem.heap.arena, block);
        let state = mem.heap.arena.state(unit);
        state.store(state.load(Ordering::Relaxed) & !WRITTEN, Ordering::Relaxed);
    }
    let open = (!mem.next.is_multiple_of(PLACES)).then_some(mem.next / PLACES);
    let mut kept = 0;
    let (top, height) = (mem.table.top, mem.table.height);
    if from < mem.next && top != ZERO {
        let mut sweep = Sweep {
            mem: &mut *mem,
            from,
            open,
            run: (0, false),
            kept: 0,
        };
        let empty = sweep.node(top, height, 0);
        kept = sweep.kept;
        if empty {
            mem.table.release(&mem.heap.arena, &mut mem.units);
        }
    }
    mem.forget();
    mem.young = mem.next;
    mem.fresh = 0;
    stack.mark_traced();
    kept
}
