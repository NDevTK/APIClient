//! The stack of a world's call frames. It is a table of its own, whose cells are named by their depth, so a frame takes no
//! handle and its place follows from the calls the path made. The thread that runs the world works on the top of the stack
//! in one row of cells, the window, and writes it to the table when the world forks, is switched out or calls past the
//! window's end: the window is bounded, so that costs the same however deep the stack is.

use crate::arena::{BLOCK, VALUES, WHOLE, ZERO};
use crate::mem::{Mem, PLACES};
use crate::packed;
use crate::table::{Table, new_block};
use crate::value::Value;

/// Cells a frame can have.
pub const FRAME: usize = 256;
/// Cells of the window a frame can begin in.
const WINDOW: usize = 2048;
/// The cell of a frame that says how many cells below it the caller's frame begins, 0 for the first frame.
const LINK: usize = 0;

pub struct Stack {
    cells: Box<[Value; WINDOW + FRAME]>,
    /// The depth of the window's first cell.
    low: u64,
    /// The running frame's first cell in the window, and the first cell past it.
    base: usize,
    top: usize,
    /// Below this cell the window holds what the table holds.
    clean: usize,
    /// Below this depth no cell was written since the last trace.
    pub(crate) traced: u64,
    /// The depth above which the table holds nothing.
    high: u64,
    pub(crate) table: Table,
    /// The least block written since the last fork, from which on blocks may be packed.
    whole: Option<u64>,
}

/// Where a world's stack stands while no thread runs it: the running frame. Everything else is in its table, which
/// holds nothing past the top.
#[derive(Clone, Copy, Default)]
pub(crate) struct Stood {
    pub base: u64,
    pub top: u64,
}

impl Stack {
    pub(crate) fn new() -> Stack {
        Stack {
            cells: Box::new([Value::HOLE; WINDOW + FRAME]),
            low: 0,
            base: 0,
            top: 0,
            clean: 0,
            traced: 0,
            high: 0,
            table: Table::default(),
            whole: None,
        }
    }

    /// The running frame. Its first cell is the stack's own.
    #[inline(always)]
    pub fn frame(&mut self) -> &mut [Value; FRAME] {
        let cells = &mut self.cells[self.base..self.base + FRAME];
        cells.try_into().expect("a slice of FRAME cells")
    }

    /// Cells of the running frame; 0 when no frame is left.
    #[inline(always)]
    pub fn size(&self) -> usize {
        self.top - self.base
    }

    /// Whether the running frame is the first.
    #[inline(always)]
    pub fn at_first(&self) -> bool {
        self.cells[self.base + LINK] == Value::int(0)
    }

    /// Calls: puts a frame of `size` cells on the running one, each `fill` but for the `count` copied from the running
    /// frame's `from` on to the new one's `to` on.
    #[inline(always)]
    pub fn push(
        &mut self,
        mem: &mut Mem,
        size: usize,
        fill: Value,
        from: usize,
        count: usize,
        to: usize,
    ) {
        assert!(
            size <= FRAME && to + count <= size && to > LINK,
            "a frame larger than its place"
        );
        let mut base = self.top;
        let mut from = self.base + from;
        if base > WINDOW {
            from = self.spill(mem, from, count);
            base = self.top;
        }
        let link = if base == 0 {
            0
        } else {
            (base - self.base) as i32
        };
        // The caller's frame ends where the new one begins, so its size is the link.
        let (below, frame) = self.cells.split_at_mut(base);
        let frame = &mut frame[..size];
        frame.fill(fill);
        frame[to..to + count].copy_from_slice(&below[from..from + count]);
        frame[LINK] = Value::int(link);
        self.base = base;
        self.top = base + size;
    }

    /// Writes the window's frames to the table and begins the window anew at the running frame's end, keeping the
    /// `count` cells at `from` just below it. Returns where they are.
    #[cold]
    #[inline(never)]
    fn spill(&mut self, mem: &mut Mem, from: usize, count: usize) -> usize {
        self.save(mem, self.top);
        // The window goes on with the running frame, which the new one then finds its arguments and its link in.
        self.cells.copy_within(self.base..self.top, 0);
        self.low += self.base as u64;
        let from = from - self.base;
        debug_assert!(
            from + count <= self.top - self.base,
            "arguments past the running frame"
        );
        self.top -= self.base;
        self.base = 0;
        self.clean = 0;
        from
    }

    /// Returns: the caller's frame runs again. The first frame leaves an empty stack.
    #[inline(always)]
    pub fn pop(&mut self, mem: &Mem) {
        let link = self.cells[self.base + LINK]
            .as_int()
            .expect("a frame's link is its caller's size") as usize;
        if link <= self.base {
            self.top = self.base;
            self.base -= link;
        } else {
            self.reload(mem, link);
        }
        self.clean = self.clean.min(self.base);
        self.traced = self.traced.min(self.low + self.base as u64);
    }

    /// Brings the caller's frame of `size` cells, which lies below the window, into it.
    #[cold]
    #[inline(never)]
    fn reload(&mut self, mem: &Mem, size: usize) {
        assert!(size <= FRAME, "a frame's link is its caller's size");
        let top = self.low + self.base as u64;
        self.load(mem, top - size as u64, top);
    }

    fn load(&mut self, mem: &Mem, base: u64, top: u64) {
        self.low = base;
        self.base = 0;
        self.top = (top - base) as usize;
        self.clean = 0;
        for (i, cell) in self.cells[..self.top].iter_mut().enumerate() {
            let depth = base + i as u64;
            let unit = self.table.find(&mem.heap.arena, depth / PLACES);
            let at = packed::at(&mem.heap.arena, unit, (depth % PLACES) as usize);
            // SAFETY: any eight bytes of a block are a value.
            *cell = unsafe { *at.cast::<Value>() };
        }
    }

    /// Writes the window's cells from `clean` to `end` to the table.
    fn save(&mut self, mem: &mut Mem, end: usize) {
        let mut at = self.clean;
        while at < end {
            let depth = self.low + at as u64;
            let offset = (depth % PLACES) as usize;
            let count = (PLACES as usize - offset).min(end - at);
            let into = self.own(mem, depth / PLACES);
            // SAFETY: `count` cells from `offset` on stay inside the block, which `own` made this world's alone.
            let into =
                unsafe { std::slice::from_raw_parts_mut(into.cast::<Value>().add(offset), count) };
            into.copy_from_slice(&self.cells[at..at + count]);
            at += count;
        }
        self.high = self.high.max(self.low + end as u64);
    }

    /// The bytes of `block`, whole and this world's alone.
    fn own(&mut self, mem: &mut Mem, block: u64) -> *mut u8 {
        let arena = &mem.heap.arena;
        let (mut unit, _) = self.table.own(arena, &mut mem.units, block);
        if unit == ZERO {
            unit = new_block(arena, &mut mem.units, VALUES);
            // SAFETY: the entry is this world's alone and nothing touched the table since.
            unsafe { *self.table.entry(arena, &mut mem.units, block) = unit };
        }
        self.whole = Some(self.whole.map_or(block, |least| least.min(block)));
        arena.unit(unit, WHOLE)
    }

    /// Writes the window to the table, which then holds the whole stack and nothing above it.
    pub(crate) fn settle(&mut self, mem: &mut Mem) -> Stood {
        self.save(mem, self.top);
        self.clean = self.base;
        let top = self.low + self.top as u64;
        let arena = &mem.heap.arena;
        for block in top.div_ceil(PLACES)..self.high.div_ceil(PLACES) {
            let entry = self.table.entry(arena, &mut mem.units, block);
            // SAFETY: the entry is this world's alone.
            let unit = unsafe { std::mem::take(&mut *entry) };
            if unit != ZERO {
                crate::table::release(arena, &mut mem.units, unit, None);
            }
        }
        if !top.is_multiple_of(PLACES) {
            let block = self.own(mem, top / PLACES);
            // SAFETY: the bytes from the top to the block's end.
            unsafe {
                block
                    .add((top % PLACES) as usize * 8)
                    .write_bytes(0, BLOCK - (top % PLACES) as usize * 8)
            };
        }
        self.high = top;
        Stood {
            base: self.low + self.base as u64,
            top,
        }
    }

    /// Packs what was written since the last fork, for the next one to share.
    pub(crate) fn pack(&mut self, mem: &mut Mem) {
        let Some(least) = self.whole.take() else {
            return;
        };
        for block in least..self.high.div_ceil(PLACES) {
            self.table.pack(&mem.heap.arena, &mut mem.units, block);
        }
    }

    /// Takes over the stack a root holds, whose table the caller put in place.
    pub(crate) fn stand(&mut self, mem: &Mem, at: Stood, traced: u64) {
        self.high = at.top;
        self.whole = Some(at.base / PLACES);
        self.traced = traced.min(at.base);
        self.load(mem, at.base, at.top);
    }

    /// The window's cells the last trace did not read or that were written since, and the depth of the first cell below
    /// the window it has to read in the table, if there is one.
    pub(crate) fn unread(&self) -> (&[Value], std::ops::Range<u64>) {
        let from = self.traced.saturating_sub(self.low) as usize;
        (
            &self.cells[from.min(self.top)..self.top],
            self.traced.min(self.low)..self.low,
        )
    }

    /// The window's cells, and the depth it begins at.
    pub(crate) fn window(&self) -> (&[Value], u64) {
        (&self.cells[..self.top], self.low)
    }

    pub(crate) fn mark_traced(&mut self) {
        self.traced = self.low + self.base as u64;
    }
}
