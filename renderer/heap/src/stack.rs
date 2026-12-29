//! The stacks of a world's call frames. They are one table, whose cells are named by their depth, so a frame takes no
//! handle and its place follows from the calls the path made. The thread that runs the world works on the top of a stack
//! in one row of cells, the window, and writes it to the table when the world forks, is switched out or calls past the
//! window's end: the window is bounded, so that costs the same however deep the stack is.
//!
//! Each agent of a world has a stack of its own, a region of the depths, and one of them is the one that runs. Where the
//! others stand is in the table too, in the directory, which has a region for itself.

use crate::arena::{VALUES, ZERO};
use crate::mem::{Mem, PLACES};
use crate::packed;
use crate::table::{Table, entry, new_block, release, set_entry};
use crate::value::Value;
use std::sync::atomic::Ordering::Relaxed;

/// Cells a frame can have.
pub const FRAME: usize = 256;
/// Cells of the window a frame can begin in.
const WINDOW: usize = if cfg!(miri) { 128 } else { 2048 };
/// Cells of frames after which a stack `is_deep`.
///
/// Chrome 159 has 984 KB for a stack, which holds up to some 20,000 calls of a function without arguments and fewer of others. How many
/// depends on what it compiled, so no page counts on it; what one does count on is that a call without end throws. This is more than Chrome
/// has in each case that was measured, and so nothing throws here that does not throw there.
const DEEP: u64 = 1 << 21;
/// The cell of a frame that says how many cells below it the caller's frame begins, 0 for the first frame.
const LINK: usize = 0;

/// The depths that one stack has. That of the agent 0 begins at none, the directory behind it, and then those of the others.
const REGION: u64 = 1 << 32;

/// The first depth of an agent's stack.
fn floor(agent: u32) -> u64 {
    match agent {
        0 => 0,
        agent => (u64::from(agent) + 1) * REGION,
    }
}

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
    /// The agent whose stack it is.
    agent: u32,
    /// What was written to the stacks of others and no trace has read, from one depth to another.
    pub(crate) aside: Vec<(u64, u64)>,
}

/// Where a world's stack stands while no thread runs it: the running frame. Everything else is in its table, which
/// holds nothing past the top.
#[derive(Clone, Copy, Default)]
pub(crate) struct Stood {
    pub base: u64,
    pub top: u64,
}

/// A frame of the stack while no call is made: the depth of its first cell.
#[derive(Clone, Copy, Debug)]
pub struct Frame(u64);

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
            agent: 0,
            aside: Vec::new(),
        }
    }

    /// The agent whose stack this is now.
    pub fn agent(&self) -> u32 {
        self.agent
    }

    /// Goes over to the stack of another agent, which is empty for one that has had no frames. The one that was stays as it is.
    ///
    /// Agents are numbered from 0 on, and one comes before the next has a stack.
    pub fn turn_to(&mut self, mem: &mut Mem, agent: u32) {
        if agent == self.agent {
            return;
        }
        assert!(
            agent == 0 || self.is_known(mem, agent - 1),
            "the agent {agent} has a stack before the one ahead of it"
        );
        let stood = self.settle(mem);
        self.pack(mem);
        if self.traced < stood.top {
            self.aside.push((self.traced, stood.top));
        }
        self.enter(mem, self.agent, stood);
        let at = self.stood(mem, agent);
        let its = floor(agent)..floor(agent) + REGION;
        let unread = self.aside.extract_if(.., |(from, _)| its.contains(from));
        let traced = unread.map(|(from, _)| from).min().unwrap_or(at.top);
        self.stand(mem, at, traced);
    }

    /// Cells of the last frame of an agent's stack, running or not; 0 when it has none.
    pub fn size_of(&self, mem: &Mem, agent: u32) -> usize {
        if agent == self.agent {
            return self.size();
        }
        let at = self.stood(mem, agent);
        (at.top - at.base) as usize
    }

    /// Whether the agent has a stack.
    fn is_known(&self, mem: &Mem, agent: u32) -> bool {
        let entered = REGION + u64::from(agent) * 2;
        agent == self.agent || self.saved(mem, entered).as_number().is_some()
    }

    /// Where the stack of an agent stands that does not run.
    fn stood(&self, mem: &Mem, agent: u32) -> Stood {
        let entered = REGION + u64::from(agent) * 2;
        let depth = |cell| {
            let above = self.saved(mem, entered + cell).as_number();
            floor(agent) + above.map_or(0, |above| above as u64)
        };
        Stood {
            base: depth(0),
            top: depth(1),
        }
    }

    /// Writes that to the directory.
    fn enter(&mut self, mem: &mut Mem, agent: u32, stood: Stood) {
        let entered = REGION + u64::from(agent) * 2;
        let block = entered / PLACES;
        let unit = self.own_alone(mem, block);
        let words = &mem.heap.arena.words(unit)[(entered % PLACES) as usize..];
        for (into, depth) in words.iter().zip([stood.base, stood.top]) {
            let above = Value::number((depth - floor(agent)) as f64);
            into.store(above.word(), Relaxed);
        }
        self.table.pack(&mem.heap.arena, &mut mem.units, block);
    }

    /// The stacks of the agents that do not run, each from its first depth to its last.
    pub(crate) fn others(&self, mem: &Mem) -> Vec<(u64, u64)> {
        let known = (0..).take_while(|agent| self.is_known(mem, *agent));
        let others = known.filter(|agent| *agent != self.agent);
        others
            .map(|agent| (floor(agent), self.stood(mem, agent).top))
            .collect()
    }

    /// The running frame. Its first cell is the stack's own.
    #[inline(always)]
    pub fn frame(&mut self) -> &mut [Value; FRAME] {
        let cells = &mut self.cells[self.base..self.base + FRAME];
        cells.try_into().expect("a slice of FRAME cells")
    }

    /// The running frame as far as it reaches: what stands behind it is no cell of it, and no trace reads that.
    #[inline(always)]
    pub fn cells(&mut self) -> &mut [Value] {
        &mut self.cells[self.base..self.top]
    }

    /// Cells of the running frame; 0 when no frame is left.
    #[inline(always)]
    pub fn size(&self) -> usize {
        self.top - self.base
    }

    pub fn running(&self) -> Frame {
        Frame(self.low + self.base as u64)
    }

    /// The frame that waits for this one to return.
    pub fn caller(&self, mem: &Mem, frame: Frame) -> Option<Frame> {
        let link = self.cell(mem, frame, LINK).as_int();
        let size = link.expect("a frame's link is its caller's size");
        (size != 0).then(|| Frame(frame.0 - size as u64))
    }

    /// A cell of a frame that is on the stack.
    pub fn cell(&self, mem: &Mem, frame: Frame, index: usize) -> Value {
        let depth = frame.0 + index as u64;
        if depth >= self.low {
            return self.cells[(depth - self.low) as usize];
        }
        self.saved(mem, depth)
    }

    /// What the table holds of a cell below the window.
    fn saved(&self, mem: &Mem, depth: u64) -> Value {
        let unit = self.table.find(&mem.heap.arena, depth / PLACES);
        let at = (depth % PLACES) as usize;
        Value::of(packed::word(&mem.heap.arena, unit, at))
    }

    /// Whether the running frame is the first.
    #[inline(always)]
    pub fn at_first(&self) -> bool {
        self.cells[self.base + LINK] == Value::int(0)
    }

    /// Whether there are so many frames that a further call throws: see `DEEP`.
    #[inline(always)]
    pub fn is_deep(&self) -> bool {
        self.low % REGION >= DEEP
    }

    /// Whether the window is written to the table for the next call, after which the heap may be short of memory and the stack deep.
    #[inline(always)]
    pub fn is_at_end(&self) -> bool {
        self.top > WINDOW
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
        let arena = &mem.heap.arena;
        let (mut depth, mut rest) = (base, &mut self.cells[..self.top]);
        while !rest.is_empty() {
            let from = (depth % PLACES) as usize;
            let count = rest.len().min(PLACES as usize - from);
            let unit = self.table.find(arena, depth / PLACES);
            let (cells, behind) = rest.split_at_mut(count);
            for (at, cell) in (from..).zip(cells) {
                *cell = Value::of(packed::word(arena, unit, at));
            }
            (depth, rest) = (depth + count as u64, behind);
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
            let cells = &self.cells[at..at + count];
            for (into, cell) in mem.heap.arena.words(into)[offset..].iter().zip(cells) {
                into.store(cell.word(), Relaxed);
            }
            at += count;
        }
        self.high = self.high.max(self.low + end as u64);
    }

    /// The unit of `block` of this stack, whole and this world's alone.
    fn own(&mut self, mem: &mut Mem, block: u64) -> u32 {
        self.whole = Some(self.whole.map_or(block, |least| least.min(block)));
        self.own_alone(mem, block)
    }

    fn own_alone(&mut self, mem: &mut Mem, block: u64) -> u32 {
        let arena = &mem.heap.arena;
        let (mut unit, _) = self.table.own(arena, &mut mem.units, block);
        if unit == ZERO {
            unit = new_block(arena, &mut mem.units, VALUES);
            let at = self.table.entry(arena, &mut mem.units, block);
            set_entry(arena, at, unit);
        }
        mem.heed();
        unit
    }

    /// Writes the window to the table, which then holds the whole stack and nothing above it.
    pub(crate) fn settle(&mut self, mem: &mut Mem) -> Stood {
        self.save(mem, self.top);
        self.clean = self.base;
        let top = self.low + self.top as u64;
        let arena = &mem.heap.arena;
        for block in top.div_ceil(PLACES)..self.high.div_ceil(PLACES) {
            let at = self.table.entry(arena, &mut mem.units, block);
            let unit = entry(arena, at.node, at.index);
            if unit != ZERO {
                set_entry(arena, at, ZERO);
                release(arena, &mut mem.units, unit, None);
            }
        }
        if !top.is_multiple_of(PLACES) {
            let last = self.own(mem, top / PLACES);
            for word in &mem.heap.arena.words(last)[(top % PLACES) as usize..] {
                word.store(0, Relaxed);
            }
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
        self.agent = (at.base / REGION).saturating_sub(1) as u32;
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

    /// The window's cells, and what of the stack is below them.
    pub(crate) fn window(&self) -> (&[Value], std::ops::Range<u64>) {
        (&self.cells[..self.top], floor(self.agent)..self.low)
    }

    pub(crate) fn mark_traced(&mut self) {
        self.aside.clear();
        self.traced = self.low + self.base as u64;
    }
}
