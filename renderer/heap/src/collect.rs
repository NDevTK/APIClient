//! Reclaiming dead records of the world a thread runs (docs/renderer-design.md §4). Handles are given out in order and a
//! block another world shares was last written before the two parted, so only blocks this world alone holds, and its
//! stack, can name a record made since. A trace therefore reads those and nothing shared, and it reclaims only records
//! made since the last fork that is still shared, or, for the young ones, since the last trace.
//!
//! No handle moves and nothing is charged: a path cannot tell that a trace ran. What is dead stays as a head of kind 0,
//! and a block with nothing alive leaves the table.

use crate::arena::{Arena, CONTENT, RECORDS, VALUES, WORDS, WRITTEN, ZERO};
use crate::block;
use crate::mem::{Mem, PLACES, RUN_PLAIN, RUN_VALUES, run_blocks};
use crate::record::{Head, Kind, Record, Ref, words_as};
use crate::stack::Stack;
use crate::table::{BITS, ENTRIES, Entry, Near, Table, below, entry, set_entry};
use crate::value::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// The marked places of the blocks, in pages made when one is marked. They lie outside the blocks, or a trace would
/// write what it only reads.
struct Marks {
    pages: Vec<[Met; PAGE]>,
    /// The number of the first page a place can be on. The numbers of a world's blocks may lie far apart, so the pages next
    /// to it are found by a row, each plus one, and the others by their numbers.
    first: u64,
    near: Vec<u32>,
    far: HashMap<u64, u32>,
}

/// What a trace has of a block: its marked places, and once it read one its unit, which the table has some levels down, each somewhere else in memory.
#[derive(Clone, Copy, Default)]
struct Met {
    live: u32,
    unit: u32,
}

const PAGE: usize = 256;
/// Pages the row has at most, 128 KiB of it.
const ROW: usize = 1 << 15;
const _: () = assert!(
    WORDS == u32::BITS as usize,
    "a mark for each place of a block"
);
const _: () = assert!(PAGE.is_multiple_of(ENTRIES), "a page has whole nodes");

impl Marks {
    /// For places from `from` on.
    fn new(from: u64) -> Marks {
        Marks {
            pages: Vec::new(),
            first: from / PLACES / PAGE as u64,
            near: Vec::new(),
            far: HashMap::new(),
        }
    }

    /// Marks `place`; whether it was not marked before.
    #[inline]
    fn mark(&mut self, place: u64) -> bool {
        let block = place / PLACES;
        let at = block / PAGE as u64 - self.first;
        let page = match self.near.get(at as usize) {
            Some(page) if *page != 0 => *page,
            _ => self.page(at),
        };
        let live = &mut self.pages[page as usize - 1][block as usize % PAGE].live;
        let mark = 1 << (place % PLACES);
        let new = *live & mark == 0;
        *live |= mark;
        new
    }

    /// The unit of a block with a marked place.
    #[inline]
    fn unit(&mut self, arena: &Arena, table: &Table, block: u64) -> u32 {
        let at = block / PAGE as u64 - self.first;
        let page = match self.near.get(at as usize) {
            Some(page) => *page,
            None => self.far[&at],
        };
        let (page, at) = (&mut self.pages[page as usize - 1], block as usize % PAGE);
        if page[at].unit == ZERO {
            // What is named together lies together.
            let first = at / ENTRIES * ENTRIES;
            for (met, unit) in page[first..].iter_mut().zip(table.row(arena, block)) {
                met.unit = unit;
            }
        }
        page[at].unit
    }

    /// The page `at`, made if there is none.
    #[cold]
    fn page(&mut self, at: u64) -> u32 {
        let next = self.pages.len() as u32 + 1;
        let page = if at < ROW as u64 {
            if self.near.len() <= at as usize {
                self.near.resize(at as usize + 1, 0);
            }
            self.near[at as usize] = next;
            next
        } else {
            *self.far.entry(at).or_insert(next)
        };
        if page == next {
            self.pages.push([Met::default(); PAGE]);
        }
        page
    }

    /// The blocks with a marked place, the first first.
    fn blocks(&self) -> impl Iterator<Item = (u64, Met)> {
        let near = (0..).zip(&self.near).filter(|(_, page)| **page != 0);
        let near = near.map(|(at, page)| (at, *page));
        let far = self.far.iter().map(|(at, page)| (*at, *page));
        let mut pages: Vec<(u64, u32)> = near.chain(far).collect();
        pages.sort_unstable();
        pages.into_iter().flat_map(move |(at, page)| {
            let blocks = (self.first + at) * PAGE as u64..;
            let all = blocks.zip(self.pages[page as usize - 1]);
            all.filter(|(_, met)| met.live != 0)
        })
    }

    fn of(&self, block: u64) -> u32 {
        let Some(at) = (block / PAGE as u64).checked_sub(self.first) else {
            return 0;
        };
        let page = match self.near.get(at as usize) {
            Some(page) => *page,
            // Most blocks behind the last one that is marked.
            None if at < ROW as u64 => 0,
            None => self.far.get(&at).copied().unwrap_or(0),
        };
        match page.checked_sub(1) {
            Some(page) => self.pages[page as usize][block as usize % PAGE].live,
            None => 0,
        }
    }
}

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
    /// Who names what is reached now, for what a dev build says of it.
    by: &'static str,
}

impl Tracer<'_> {
    /// The record at `place` is named by a live one.
    #[inline]
    pub(crate) fn reach(&mut self, place: u64) {
        if place >= self.from && self.marks.mark(place) {
            debug_assert!(
                self.is_head(place),
                "{} names the place {place}, where nothing begins",
                self.by
            );
            self.left.push(place);
        }
    }

    /// The run or the row with the head at `place` is that of a live list. Of two that name one the first that lets go of values, or has
    /// others before them, would leave the other with a place inside of the run.
    #[inline]
    pub(crate) fn reach_list(&mut self, place: u64) {
        debug_assert!(
            place < self.from || self.marks.of(place / PLACES) >> (place % PLACES) & 1 == 0,
            "a list of {} has the places of another list, at {place}",
            self.by
        );
        self.reach(place);
    }

    /// Whether a record that stands, or a run, begins at `place`.
    fn is_head(&self, place: u64) -> bool {
        let unit = self.table.find(self.arena, place / PLACES);
        let offset = (place % PLACES) as usize;
        if self.arena.state(unit) & CONTENT == RECORDS {
            let whole = block::copy(self.arena, unit);
            return block::heads(&whole).any(|(at, kind, _)| at == offset && kind != 0);
        }
        let head = block::word(self.arena, unit, offset);
        // A sweep goes by the first word of the block.
        let first = block::word(self.arena, unit, 0);
        let of = |head: u64| (head as u8, run_blocks(head));
        head as u8 >= RUN_PLAIN && of(first) == of(head)
    }

    fn finish(&mut self) {
        let mut near = Near::default();
        while let Some(place) = self.left.pop() {
            let block = place / PLACES;
            let offset = (place % PLACES) as usize;
            let unit = self.marks.unit(self.arena, self.table, block);
            let words = &self.arena.words(unit)[offset..];
            let head = words[0].load(Relaxed);
            match head as u8 {
                RUN_VALUES => {
                    self.by = "a list";
                    for block in block..block + run_blocks(head) {
                        let unit = self.table.find_near(self.arena, block, &mut near);
                        if unit != ZERO {
                            self.cells(unit, PLACES);
                        }
                    }
                }
                RUN_PLAIN => {}
                _ => self.record(words, Head::of(head)),
            }
        }
    }

    /// Reads the record that begins with `words` and has the head `head`.
    fn record(&mut self, words: &[AtomicU64], head: Head) {
        let Some(kind) = self.kinds[head.kind as usize] else {
            let kind = head.kind;
            panic!(
                "a live record names one of kind {kind} (0 is reclaimed), which the heap was not told of"
            );
        };
        self.by = kind.name;
        (kind.trace)(&words[..head.places as usize], self);
    }

    /// The first `count` values of `unit`.
    fn cells(&mut self, unit: u32, count: u64) {
        for offset in 0..count as usize {
            if let Some(place) = Value::of(block::word(self.arena, unit, offset)).place() {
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
            let whole = block::copy(self.arena, unit);
            let words = whole.map(AtomicU64::new);
            for (offset, kind, places) in block::heads(&whole) {
                if kind != 0 && block * PLACES + (offset as u64) < self.from {
                    let head = Head {
                        kind,
                        places: places as u8,
                    };
                    self.record(&words[offset..], head);
                }
            }
        }
    }

    /// Reads every block before the traced places that is another than in the table `before`, `unit` of `level` levels being the top of what is
    /// looked at and `first` its first block. What two tables share is passed over whole.
    fn changed(&mut self, unit: u32, level: u32, first: u64, before: (u32, u32)) {
        if first * PLACES >= self.from || (unit, level) == before {
            return;
        }
        if level == 0 {
            return self.whole(unit, first);
        }
        let (top, height) = before;
        for (i, below) in below(self.arena, unit) {
            let there = match (height == level, i) {
                (true, _) if top != ZERO => (entry(self.arena, top, i), level - 1),
                (false, 0) => before,
                _ => (ZERO, 0),
            };
            let first = first + ((i as u64) << (BITS * (level - 1)));
            self.changed(below, level - 1, first, there);
        }
    }

    /// The same of those that this world alone holds.
    fn own(&mut self, unit: u32, level: u32, first: u64) {
        if first * PLACES >= self.from || !self.arena.alone(unit) {
            return;
        }
        if level == 0 {
            return self.whole(unit, first);
        }
        for (i, below) in below(self.arena, unit) {
            self.own(
                below,
                level - 1,
                first + ((i as u64) << (BITS * (level - 1))),
            );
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
        let mut entries = [ZERO; ENTRIES];
        for (index, below) in below(&self.mem.heap.arena, unit) {
            entries[index] = below;
        }
        for (index, below) in entries.into_iter().enumerate() {
            if below == ZERO {
                continue;
            }
            let block = first + index as u64 * each;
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
                set_entry(arena, Entry { node: unit, index }, now);
            }
        }
        left == 0
    }

    /// Sweeps `unit`, the block `block`. Returns the unit, or none where nothing is left in it.
    fn block(&mut self, unit: u32, block: u64) -> u32 {
        let arena = &self.mem.heap.arena;
        let live = self.marks.of(block);
        if arena.state(unit) & CONTENT != RECORDS {
            if block >= self.run.0 {
                // The first block of a run begins with its head.
                let head = block::word(arena, unit, 0);
                self.run = (block + run_blocks(head), live != 0);
            }
            self.kept += u32::from(self.run.1);
            return if self.run.1 { unit } else { ZERO };
        }
        let start = self.from.saturating_sub(block * PLACES) as usize;
        if live == 0 && start == 0 && self.open != Some(block) {
            return ZERO;
        }
        self.kept += 1;
        let mut whole = block::copy(arena, unit);
        let (mut at, mut has_dead) = (0, false);
        while let Some((_, kind, places)) = block::head(&whole, at) {
            if at >= start && kind != 0 && live >> at & 1 == 0 {
                whole[at..at + places].fill(0);
                whole[at] = Head::dead(places).word();
                has_dead = true;
            }
            at += places;
        }
        if !has_dead {
            return unit;
        }
        for (into, word) in arena.words(unit).iter().zip(whole) {
            into.store(word, Relaxed);
        }
        unit
    }
}

/// The records that a world can reach, found once for all who go through them: it stands as long as nobody writes the world.
pub struct Reached {
    marks: Marks,
    /// None before this place is one of them.
    from: u64,
}

impl Reached {
    /// Whether no record is left out for its age.
    #[must_use]
    pub fn is_whole(&self) -> bool {
        self.from == 0
    }
}

/// Finds every record that the world can reach. `roots` are the places of the records the host holds.
///
/// `from`: only those made from this place on, as far as the stack, the roots, one another or a block that is another than in `before` names them,
/// or without that one that no other world shares.
pub(crate) fn reached(
    mem: &Mem,
    stack: &Stack,
    roots: &[u64],
    from: u64,
    before: Option<&Table>,
) -> Reached {
    let arena = &mem.heap.arena;
    let mut tracer = Tracer {
        arena,
        kinds: &mem.heap.kinds,
        table: &mem.table,
        from,
        marks: Marks::new(from),
        left: Vec::new(),
        by: "the host",
    };
    for &place in roots {
        tracer.reach(place);
    }
    let (cells, below) = stack.window();
    tracer.by = "a frame";
    for place in cells.iter().filter_map(|cell| cell.place()) {
        tracer.reach(place);
    }
    let Table { top, height } = mem.table;
    if from > 0 && top != ZERO {
        match before {
            Some(before) => tracer.changed(top, height, 0, (before.top, before.height)),
            None => tracer.own(top, height, 0),
        }
    }
    let others = stack.others(mem);
    for (from, to) in std::iter::once((below.start, below.end)).chain(others) {
        for block in from / PLACES..to.div_ceil(PLACES) {
            let unit = stack.table.find(arena, block);
            if unit != ZERO {
                tracer.cells(unit, (to - block * PLACES).min(PLACES));
            }
        }
    }
    tracer.finish();
    let marks = tracer.marks;
    Reached { marks, from }
}

/// Shows those of the type `T`, in the order in which they were made. How many of any type there are.
pub(crate) fn each<T: Record + ?Sized>(
    mem: &Mem,
    reached: &Reached,
    show: &mut dyn FnMut(Ref<T>, &T),
) -> usize {
    let mut count = 0;
    for (block, Met { live, unit }) in reached.marks.blocks() {
        count += live.count_ones() as usize;
        // The head of a run has a kind of its own, which is that of no record.
        let words = mem.heap.arena.words(unit);
        let mut left = live;
        while left != 0 {
            let at = left.trailing_zeros() as usize;
            left &= left - 1;
            let head = Head::of(words[at].load(Relaxed));
            if head.kind == T::KIND {
                let of = words_as(&words[at..at + head.places as usize]);
                show(Ref::at(block * PLACES + at as u64), of);
            }
        }
    }
    count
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
        marks: Marks::new(from),
        left: Vec::new(),
        by: "the host",
    };
    for &place in roots {
        tracer.reach(place);
    }
    let ((cells, below), others) = if all {
        (stack.window(), stack.others(mem))
    } else {
        (stack.unread(), stack.aside.clone())
    };
    tracer.by = "a frame";
    for place in cells.iter().filter_map(|cell| cell.place()) {
        tracer.reach(place);
    }
    for (from, to) in std::iter::once((below.start, below.end)).chain(others) {
        for block in from / PLACES..to.div_ceil(PLACES) {
            let unit = stack.table.find(tracer.arena, block);
            // A block of the stack that another world shares was written before the two parted.
            if unit != ZERO && tracer.arena.alone(unit) {
                tracer.cells(unit, (to - block * PLACES).min(PLACES));
            }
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
    mem.units.short = false;
    stack.mark_traced();
    kept
}
