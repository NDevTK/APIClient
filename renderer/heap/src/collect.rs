//! Reclaiming dead records of the world a thread runs (docs/renderer-design.md §4). Handles are given out in order and a
//! block another world shares was last written before the two parted, so only blocks this world alone holds, and its
//! stack, can name a record made since. A trace therefore reads those and nothing shared, and it reclaims only records
//! made since the last fork that is still shared, or, for the young ones, since the last trace.
//!
//! No handle moves and nothing is charged: a path cannot tell that a trace ran. What is dead stays as a head of kind 0,
//! and a block with nothing alive leaves the table.

use crate::arena::{Arena, BLOCK, CONTENT, RECORDS, VALUES, WHOLE, WRITTEN, ZERO};
use crate::mem::{Heads, Mem, PLACES, RUN_BYTES, RUN_VALUES};
use crate::packed;
use crate::record::{Head, Kind, PLACE};
use crate::stack::Stack;
use crate::table::{BITS, ENTRIES, NODE, Table, node};
use crate::value::Value;

/// The places marked in each block from the first traced one on, in pages made when one is marked. They lie outside the
/// blocks, or a trace would write what it only reads.
struct Marks {
    first: u64,
    pages: Vec<Option<Box<[u32; PAGE]>>>,
}

const PAGE: usize = 1024;
const _: () = assert!(
    PLACES == u32::BITS as u64,
    "a mark for each place of a block"
);

impl Marks {
    /// Marks `place`; whether it was not marked before.
    fn mark(&mut self, place: u64) -> bool {
        let at = (place / PLACES - self.first) as usize;
        if at / PAGE >= self.pages.len() {
            self.pages.resize_with(at / PAGE + 1, || None);
        }
        let page = self.pages[at / PAGE].get_or_insert_with(|| Box::new([0; PAGE]));
        let mark = 1 << (place % PLACES);
        let new = page[at % PAGE] & mark == 0;
        page[at % PAGE] |= mark;
        new
    }

    fn of(&self, block: u64) -> u32 {
        let at = (block - self.first) as usize;
        let page = self.pages.get(at / PAGE).and_then(Option::as_ref);
        page.map_or(0, |page| page[at % PAGE])
    }
}

/// Room for a packed block in whole form.
#[repr(align(8))]
struct Unpacked([u8; BLOCK]);

/// Finds what is alive from what names it.
pub struct Tracer<'a> {
    arena: &'a Arena,
    kinds: &'a [Option<Kind>; 256],
    table: &'a Table,
    /// Records before this place are taken as alive and not looked into.
    from: u64,
    marks: Marks,
    /// Marked records whose fields were not read yet.
    left: Vec<u64>,
}

impl Tracer<'_> {
    /// The record at `place` is named by a live one.
    #[inline]
    pub(crate) fn reach(&mut self, place: u64) {
        if place >= self.from && self.marks.mark(place) {
            self.left.push(place);
        }
    }

    fn finish(&mut self) {
        while let Some(place) = self.left.pop() {
            let block = place / PLACES;
            let offset = (place % PLACES) as usize;
            let at = packed::at(self.arena, self.table.find(self.arena, block), offset);
            // SAFETY: eight bytes of a block, whose first two are a head.
            let head = unsafe { *at.cast::<Head>() };
            match head.kind {
                RUN_VALUES => {
                    // SAFETY: as above; a run's head is a number of 64 bits.
                    let blocks = unsafe { *at.cast::<u64>() } >> 8;
                    for block in block..block + blocks {
                        let unit = self.table.find(self.arena, block);
                        if unit != ZERO {
                            self.cells(unit, PLACES);
                        }
                    }
                }
                RUN_BYTES => {}
                // SAFETY: `head` was read at `at`, where a whole record stands.
                _ => unsafe { self.record(at, offset, head) },
            }
        }
    }

    /// # Safety
    /// `head` was read at `at`, the place `offset` of a block.
    unsafe fn record(&mut self, at: *const u8, offset: usize, head: Head) {
        let Some(kind) = self.kinds[head.kind as usize] else {
            let place = head.kind;
            panic!(
                "a live record names one of kind {place} (0 is reclaimed), which the heap was not told of"
            );
        };
        let places = head.places as usize;
        assert!(
            offset + places <= PLACES as usize,
            "a {} reaches past its block",
            kind.name
        );
        // SAFETY: the record is inside its block, and the kind's own trace reads it.
        unsafe { (kind.trace)(at, places, self) };
    }

    /// The first `count` values of `unit`.
    fn cells(&mut self, unit: u32, count: u64) {
        for offset in 0..count as usize {
            // SAFETY: any eight bytes of a block are a value.
            let cell = unsafe { *packed::at(self.arena, unit, offset).cast::<Value>() };
            if let Some(place) = cell.place() {
                self.reach(place);
            }
        }
    }

    /// Reads every record of `unit`, block `block`, that lies before the traced places, as alive.
    fn whole(&mut self, unit: u32, block: u64) {
        let content = self.arena.state(unit) & CONTENT;
        if content == VALUES {
            self.cells(unit, PLACES);
        } else if content == RECORDS {
            let mut whole = Unpacked([0; BLOCK]);
            packed::unpack(self.arena, unit, whole.0.as_mut_ptr());
            let at = whole.0.as_ptr();
            // SAFETY: a whole block of records.
            for (offset, kind, places) in unsafe { Heads::new(at) } {
                if kind != 0 && block * PLACES + (offset as u64) < self.from {
                    let head = Head {
                        kind,
                        places: places as u8,
                    };
                    // SAFETY: as found by the walk.
                    unsafe { self.record(at.add(offset * PLACE), offset, head) };
                }
            }
        }
    }

    /// Reads every block before the traced places that this world alone holds, below `unit` of `level` levels, whose
    /// first block is `first`.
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
    marks: Marks,
    from: u64,
    /// The block records are being made in.
    open: Option<u64>,
    /// The first block past the run passed last, and whether that run is alive.
    run: (u64, bool),
    kept: u32,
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
            let now = if level == 1 {
                self.block(below, block)
            } else if self.node(below, level - 1, block) {
                ZERO
            } else {
                below
            };
            left += usize::from(now != ZERO);
            if now != below {
                // Everything from `from` on is this world's alone, so its nodes and blocks are too.
                let arena = &self.mem.heap.arena;
                assert!(
                    arena.release(below),
                    "a block made since the last fork is shared"
                );
                self.mem.units.give(arena, below);
                // SAFETY: a node this world alone holds, to which no reference stands.
                unsafe { *arena.unit(unit, NODE).cast::<u32>().add(i) = now };
            }
        }
        left == 0
    }

    /// Sweeps `unit`, the block `block`. Returns the unit that holds what is left, a new one where a packed block lost
    /// records, or none.
    fn block(&mut self, unit: u32, block: u64) -> u32 {
        let arena = &self.mem.heap.arena;
        let live = self.marks.of(block);
        if arena.state(unit) & CONTENT != RECORDS {
            if block >= self.run.0 {
                // SAFETY: the first block of a run begins with its head.
                let head = unsafe { *packed::at(arena, unit, 0).cast::<u64>() };
                self.run = (block + (head >> 8), live != 0);
            }
            self.kept += u32::from(self.run.1);
            return if self.run.1 { unit } else { ZERO };
        }
        let start = self.from.saturating_sub(block * PLACES) as usize;
        if live == 0 && start == 0 && self.open != Some(block) {
            return ZERO;
        }
        self.kept += 1;
        let whole = arena.class(unit) == WHOLE;
        let mut copy = Unpacked([0; BLOCK]);
        let at = if whole {
            arena.unit(unit, WHOLE)
        } else {
            packed::unpack(arena, unit, copy.0.as_mut_ptr());
            copy.0.as_mut_ptr()
        };
        let mut died = false;
        // SAFETY: a whole block of records this world alone holds, or a copy of one.
        for (offset, kind, places) in unsafe { Heads::new(at) } {
            if offset >= start && kind != 0 && live >> offset & 1 == 0 {
                died = true;
                // SAFETY: the record is inside the block, and the walk has read its head.
                unsafe {
                    let dead = at.add(offset * PLACE);
                    dead.write_bytes(0, places * PLACE);
                    (*dead.cast::<Head>()).places = places as u8;
                }
            }
        }
        if whole && died && block < self.mem.unpacked {
            self.mem.loose.push(block);
        }
        if whole || !died {
            return unit;
        }
        let state = arena.state(unit);
        let packed = packed::pack(arena, &mut self.mem.units, at, state);
        packed.expect("a packed block with less in it fits a class it fitted before")
    }
}

/// Traces from what the world itself holds and reclaims the dead among the records made from `from` on: the young ones,
/// or with `all` every one that no other world shares. `roots` are the places of the records the host holds. Returns the
/// blocks left from `from` on.
pub(crate) fn collect(
    mem: &mut Mem,
    stack: &mut Stack,
    roots: &[u64],
    from: u64,
    all: bool,
) -> u32 {
    let mut tracer = Tracer {
        arena: &mem.heap.arena,
        kinds: &mem.heap.kinds,
        table: &mem.table,
        from,
        marks: Marks {
            first: from / PLACES,
            pages: Vec::new(),
        },
        left: Vec::new(),
    };
    for &place in roots {
        tracer.reach(place);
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
    let marks = tracer.marks;

    for block in std::mem::take(&mut mem.written) {
        let arena = &mem.heap.arena;
        let unit = mem.table.find(arena, block);
        arena.set_state(unit, arena.state(unit) & !WRITTEN);
    }
    let open = (!mem.next.is_multiple_of(PLACES)).then_some(mem.next / PLACES);
    let mut kept = 0;
    let (top, height) = (mem.table.top, mem.table.height);
    if from < mem.next && top != ZERO {
        let mut sweep = Sweep {
            mem: &mut *mem,
            marks,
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
