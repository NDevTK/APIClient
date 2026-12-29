//! The records of the world a thread runs: made, read through `get` and written through `edit`. A read finds its block in
//! a small cache of the blocks used last and walks the table where it misses; a write does the same and copies what is
//! shared first. Neither gives out a pointer that outlives the next write, and no caller sees that anything was copied.
//!
//! This is where bytes become records, so all of the heap's `unsafe` but the arena's own stands here and in
//! `record::words_as`. It rests on two facts. Any bytes are a `T` once `sound` has seen that they end inside their block,
//! because a `Field` is any bits. And a reference lives as long as a borrow of `Mem`, whose blocks nobody else writes.

use crate::arena::{CONTENT, PLAIN, RECORDS, Units, VALUES, WHOLE, WORDS, WRITTEN, ZERO};
use crate::packed;
use crate::record::{Head, Record, Ref};
use crate::table::{ENTRIES, Entry, Table, entry, new_block, set_entry};
use crate::world::Heap;
use std::any::Any;
use std::cell::{Cell, OnceCell};
use std::ptr::{null, without_provenance};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Places of a block, one a word.
pub(crate) const PLACES: u64 = WORDS as u64;
/// Places a world can hand out: a handle has 48 bits, 2 PiB made on one path, a floor of the machine.
const HANDLES_END: u64 = 1 << 48;

/// Blocks whose address a thread remembers: a megabyte of records.
const WAYS: usize = if cfg!(miri) { 16 } else { 4096 };
/// The same for what goes over bytes, which has addresses of its own: it reads far more blocks than records lie in.
const BYTE_WAYS: usize = if cfg!(miri) { 16 } else { 2048 };
/// Bits of a remembered block's tag below its number: that it may be written, that it is packed, and above those which
/// run of a world remembered it.
const RUN_BITS: u32 = 21;
const MAY_WRITE: u64 = 1;
const PACKED: u64 = 2;
const ONE_RUN: u64 = 4;
/// How many runs the tags tell apart.
const RUNS: u64 = 1 << (RUN_BITS - ONE_RUN.trailing_zeros());

/// Which one is made next.
static MEMS: AtomicU64 = AtomicU64::new(1);

/// The run of a world, and of which `Mem`: none of any by itself.
#[derive(Clone, Copy, Default)]
pub(crate) struct Seen {
    number: u64,
    run: u64,
}

/// The kinds of the head of a run, above those of records.
pub(crate) const RUN_VALUES: u8 = 255;
pub(crate) const RUN_PLAIN: u8 = 254;

/// The head of a run has its kind, its blocks, and how many blocks before it were its own and are let go of.
const DEAD_SHIFT: u32 = 36;
const MOST_DEAD: u64 = (1 << (48 - DEAD_SHIFT)) - 1;

const fn run_head_word(kind: u8, blocks: u64, dead: u64) -> u64 {
    kind as u64 | blocks << 8 | dead << DEAD_SHIFT
}

/// The blocks of the run that this word is the head of.
pub(crate) const fn run_blocks(head: u64) -> u64 {
    head << (u64::BITS - DEAD_SHIFT) >> (u64::BITS - DEAD_SHIFT + 8)
}

/// What the blocks of a run hold, by the kind in its head.
fn content(kind: u8) -> u32 {
    if kind == RUN_VALUES { VALUES } else { PLAIN }
}

/// Blocks a world makes between two traces of its young records, unless most of what it makes lives.
pub(crate) const YOUNG: usize = 2048;

/// A remembered block and its words. Of a packed one the address is not remembered, only, in its place, how often the
/// block was read: two words an entry are found by a shift.
#[derive(Clone, Copy)]
struct Near {
    tag: u64,
    at: *const AtomicU64,
}

const NONE: Near = Near { tag: 0, at: null() };

/// Copies of packed blocks that a run of the world has.
const COPIES: usize = if cfg!(miri) { 16 } else { 512 };

/// Reads of a packed block after which it is worth a whole copy.
const HOT: usize = 8;

/// Whole copies of the packed blocks that this run of the world reads much, so many at most. A copy
/// is written once a run, before anything refers into it.
#[derive(Default)]
struct Copies {
    blocks: OnceCell<Box<[[AtomicU64; WORDS]]>>,
    used: Cell<usize>,
}

pub struct Mem {
    pub(crate) heap: Arc<Heap>,
    pub(crate) units: Units,
    pub(crate) table: Table,
    near: Box<[Cell<Near>; WAYS]>,
    /// Those of `load` and `store`. Where both rows remember a block a write puts the new address into both.
    near_bytes: Box<[Cell<Near>; BYTE_WAYS]>,
    copies: Copies,
    /// Which of all it is.
    number: u64,
    /// The run of a world that is on, and the last one of all. A world that comes back has its own again: see [`Seen`].
    this_run: u64,
    runs: u64,
    /// The least run whose addresses are still those that it remembered.
    since: u64,
    /// `this_run` above `MAY_WRITE`, as far as it has room: the tag of a writable block without its number.
    run: u64,
    /// The next place handed out, its address, and the places left behind it in its block, which are zero. The address
    /// is null while the block may be shared.
    pub(crate) next: u64,
    at: *const AtomicU64,
    left: usize,
    /// The table node the last new block went into, and the number of the first block it holds; none as `at` is.
    leaf: Option<(u32, u64)>,
    /// The first place handed out since the last trace, and the blocks below it written since.
    pub(crate) young: u64,
    pub(crate) written: Vec<u64>,
    /// What the next fork packs: blocks from the first of these on, and older ones that were copied or thinned out since
    /// the last one.
    pub(crate) unpacked: u64,
    pub(crate) loose: Vec<u64>,
    /// Blocks begun since the last trace, and how many call for the next.
    pub(crate) fresh: usize,
    pub(crate) room: usize,
    /// Places said to be alive that make no whole block yet.
    alive: usize,
    pub(crate) derived: Option<Shared>,
}

/// What is derived from the records of a world and stands beside it: worlds share it from a fork on, and a park leaves it behind.
pub(crate) type Shared = Arc<dyn Any + Send + Sync>;

#[cold]
#[inline(never)]
fn not_a(kind: &'static str, place: u64, found: u8) -> ! {
    panic!(
        "the handle {place} of a {kind} names a record of kind {found}: reclaimed (0), of another kind, or of another world"
    );
}

/// Whether `head`, found at the place `offset` of a block, begins a record of type `T` that ends inside the block.
#[inline(always)]
fn sound<T: Record + ?Sized>(head: Head, offset: usize) -> bool {
    let places = head.places as usize;
    head.kind == T::KIND && places >= T::FIELDS && offset + places <= WORDS
}

/// A moment of a path, by the records made before it.
#[derive(Clone, Copy)]
pub struct Moment(u64);

impl Moment {
    /// Whether `r` names a record of this path made since.
    #[inline(always)]
    pub fn is_before<T: ?Sized>(self, r: Ref<T>) -> bool {
        r.place() >= self.0
    }
}

impl Mem {
    pub(crate) fn new(heap: Arc<Heap>) -> Mem {
        Mem {
            heap,
            units: Units::default(),
            table: Table::default(),
            near: Box::new([const { Cell::new(NONE) }; WAYS]),
            near_bytes: Box::new([const { Cell::new(NONE) }; BYTE_WAYS]),
            copies: Copies::default(),
            number: MEMS.fetch_add(1, Relaxed),
            this_run: 1,
            runs: 1,
            since: 1,
            run: ONE_RUN | MAY_WRITE,
            next: PLACES,
            at: null(),
            left: 0,
            leaf: None,
            young: PLACES,
            written: Vec::new(),
            unpacked: 1,
            loose: Vec::new(),
            fresh: 0,
            room: YOUNG,
            alive: 0,
            derived: None,
        }
    }

    /// Forgets every remembered address and every right to write in place: before the table is shared, replaced or swept.
    pub(crate) fn forget(&mut self) {
        self.copies.used.set(0);
        self.begin_run();
        self.since = self.this_run;
    }

    /// What is remembered from here on is of a run of its own.
    fn begin_run(&mut self) {
        self.runs += 1;
        if self.runs.is_multiple_of(RUNS) {
            self.near.fill(Cell::new(NONE));
            self.near_bytes.fill(Cell::new(NONE));
            // The tag of none has the number 0.
            self.runs += 1;
            self.since = self.runs;
        }
        self.goes_on(self.runs);
    }

    fn goes_on(&mut self, run: u64) {
        self.this_run = run;
        self.run = (run % RUNS * ONE_RUN) | MAY_WRITE;
        self.at = null();
        self.left = 0;
        self.leaf = None;
    }

    /// Has the world with this table run, which was `seen` so where it ran here before. Until a trace, a fork or too many copies end that its
    /// blocks are where they were, since nothing touches those of a world that nobody runs: a world that is on by turns finds them again.
    pub(crate) fn take_over(&mut self, table: Table, seen: Seen) {
        self.table = table;
        if seen.number == self.number && seen.run >= self.since {
            self.goes_on(seen.run);
        } else if self.copies.used.get() > COPIES / 2 {
            self.forget();
        } else {
            self.begin_run();
        }
    }

    #[inline(always)]
    fn tag(&self, block: u64) -> u64 {
        block << RUN_BITS | self.run
    }

    /// Where a block is remembered, for bytes or for all else. Of bytes the higher bits count too: two arrays that lie far apart are read by
    /// turns, and do not take each other's place.
    #[inline(always)]
    fn row<const BYTES: bool>(&self, block: u64) -> &Cell<Near> {
        if BYTES {
            let folded = block ^ block >> BYTE_WAYS.ilog2();
            &self.near_bytes[folded as usize % BYTE_WAYS]
        } else {
            &self.near[block as usize % WAYS]
        }
    }

    /// The words from `place` on, for reading until the next `&mut self`: at least one, and for a `RECORD` as many as the
    /// head there says, or those of the rest of a whole block.
    #[inline(always)]
    fn read<const RECORD: bool, const BYTES: bool>(&self, place: u64) -> *const AtomicU64 {
        let block = place / PLACES;
        let near = self.row::<BYTES>(block).get();
        if near.tag | MAY_WRITE == self.tag(block) {
            // SAFETY: a remembered block that is not packed has a word for each of its places.
            unsafe { near.at.add((place % PLACES) as usize) }
        } else {
            self.read_far::<RECORD, BYTES>(place)
        }
    }

    #[inline(never)]
    fn read_far<const RECORD: bool, const BYTES: bool>(&self, place: u64) -> *const AtomicU64 {
        let (block, offset) = (place / PLACES, (place % PLACES) as usize);
        let arena = &self.heap.arena;
        let unit = self.table.find(arena, block);
        let near = self.row::<BYTES>(block);
        let mut now = Near {
            tag: self.tag(block) & !MAY_WRITE,
            at: null(),
        };
        let words = if arena.class(unit) == WHOLE {
            arena.words(unit)
        } else {
            now.tag |= PACKED;
            let before = near.get();
            let reads = if before.tag == now.tag {
                before.at.addr() + 1
            } else {
                1
            };
            now.at = without_provenance(reads);
            let copy = (reads >= HOT).then(|| self.copy(unit)).flatten();
            let Some(copy) = copy else {
                near.set(now);
                let found = packed::at(arena, unit, offset);
                // A handle that is not this world's may name a place inside a record, where any bits are the head.
                let needs = match found.first() {
                    Some(head) if RECORD => Head::of(head.load(Relaxed)).places.max(1),
                    _ => 1,
                };
                return if found.len() < usize::from(needs) {
                    arena.words(ZERO).as_ptr()
                } else {
                    found.as_ptr()
                };
            };
            now.tag &= !PACKED;
            copy
        };
        now.at = words.as_ptr();
        near.set(now);
        words[offset..].as_ptr()
    }

    /// The whole block that the packed `unit` holds, if there is room for one more copy.
    fn copy(&self, unit: u32) -> Option<&[AtomicU64]> {
        let Copies { blocks, used } = &self.copies;
        let blocks = blocks.get_or_init(|| {
            (0..COPIES)
                .map(|_| [const { AtomicU64::new(0) }; WORDS])
                .collect()
        });
        let copy = blocks.get(used.get())?;
        used.set(used.get() + 1);
        for (into, word) in copy.iter().zip(packed::unpack(&self.heap.arena, unit)) {
            into.store(word, Relaxed);
        }
        Some(copy)
    }

    /// The first word of `block` as this world's alone. An absent block of the run `run` is made, of zeros; any other
    /// stays the zero unit, whose kind no record has.
    #[inline(always)]
    fn write<const BYTES: bool>(&mut self, block: u64, run: Option<u64>) -> *const AtomicU64 {
        let near = self.row::<BYTES>(block).get();
        if near.tag == self.tag(block) {
            near.at
        } else {
            self.write_far::<BYTES>(block, run)
        }
    }

    #[inline(never)]
    fn write_far<const BYTES: bool>(&mut self, block: u64, run: Option<u64>) -> *const AtomicU64 {
        let (mut unit, copied) = self.table.own(&self.heap.arena, &mut self.units, block);
        if unit == ZERO {
            let Some(run) = run else {
                return self.heap.arena.words(ZERO).as_ptr();
            };
            let (kind, blocks) = self.run_head(run);
            // The head of a run whose first values were let go may be the last word of its block.
            let first = (run - 1) / PLACES;
            assert!(
                kind >= RUN_PLAIN && (first..first + blocks).contains(&block),
                "a write to block {block} of a list whose room was reclaimed or is another world's"
            );
            let arena = &self.heap.arena;
            unit = new_block(arena, &mut self.units, content(kind));
            let at = self.table.entry(arena, &mut self.units, block);
            set_entry(arena, at, unit);
        }
        if copied {
            self.loose.push(block);
        }
        let arena = &self.heap.arena;
        let state = arena.state(unit);
        if block <= self.young / PLACES && state & WRITTEN == 0 {
            arena.set_state(unit, state | WRITTEN);
            self.written.push(block);
        }
        self.remember::<BYTES>(block, unit)
    }

    /// Has the world rest soon where the heap is short of memory: called wherever a step may have taken some.
    #[inline(always)]
    pub(crate) fn heed(&mut self) {
        if self.units.short {
            self.room = 0;
        }
    }

    /// Remembers `block`, whose unit is whole and this world's alone, as one that may be written.
    fn remember<const BYTES: bool>(&mut self, block: u64, unit: u32) -> *const AtomicU64 {
        self.heed();
        let at = self.heap.arena.words(unit).as_ptr();
        let tag = self.tag(block);
        self.row::<BYTES>(block).set(Near { tag, at });
        let other = if BYTES {
            self.row::<false>(block)
        } else {
            self.row::<true>(block)
        };
        if other.get().tag >> RUN_BITS == block {
            other.set(Near { tag, at });
        }
        at
    }

    /// The record `r` names.
    ///
    /// No place is handed out twice in a world, so a handle from before a trace is always caught. One of another world is
    /// caught where this world has nothing of the kind at its place. In a dev build the sides of a fork hand out places
    /// far apart (`world::apart`), so there it is caught too; in release it may read a wrong record, never wrong memory.
    #[inline(always)]
    pub fn get<T: Record + ?Sized>(&self, r: Ref<T>) -> &T {
        let place = r.place();
        let at = self.read::<true, false>(place);
        // SAFETY: `read` gives as many words as the first says as a head, or those up to the end of a block, past which
        // `sound` lets no record reach. Any bits are a `T`, and nobody writes the block until a `&mut self`.
        unsafe {
            let head = Head::of(*at.cast::<u64>());
            if !sound::<T>(head, (place % PLACES) as usize) {
                not_a(T::NAME, place, head.kind);
            }
            &*T::cast(at.cast_mut().cast(), head.places as usize)
        }
    }

    /// The record `r` names, to be written.
    #[inline(always)]
    pub fn edit<T: Record + ?Sized>(&mut self, r: Ref<T>) -> &mut T {
        let place = r.place();
        let offset = (place % PLACES) as usize;
        let at = self.write::<false>(place / PLACES, None);
        // SAFETY: `write` gives the first word of a whole block that this world alone holds, or of the zero unit, whose
        // zeros `sound` refuses. The rest is as in `get`.
        unsafe {
            let at = at.add(offset).cast_mut();
            let head = Head::of(*at.cast::<u64>());
            if !sound::<T>(head, offset) {
                not_a(T::NAME, place, head.kind);
            }
            &mut *T::cast(at.cast(), head.places as usize)
        }
    }

    /// Whether `r` names a record of its type that is alive: what a memo that outlives a trace asks before it uses one.
    pub fn stands<T: Record + ?Sized>(&self, r: Ref<T>) -> bool {
        sound::<T>(
            Head::of(self.word(r.place())),
            (r.place() % PLACES) as usize,
        )
    }

    /// The same of a handle that was made in another world, which may name any place of this one: whether a record of the type begins there.
    pub fn begins<T: Record + ?Sized>(&self, r: Ref<T>) -> bool {
        if !self.stands(r) {
            return false;
        }
        let arena = &self.heap.arena;
        let unit = self.table.find(arena, r.place() / PLACES);
        let offset = (r.place() % PLACES) as usize;
        let whole = packed::unpack(arena, unit);
        arena.state(unit) & CONTENT == RECORDS && packed::heads(&whole).any(|head| head.0 == offset)
    }

    /// The kind of the record `r` names, whatever `T` says; 0 for one that was reclaimed.
    #[inline(always)]
    pub fn kind_of<T: ?Sized>(&self, r: Ref<T>) -> u8 {
        self.word(r.place()) as u8
    }

    /// A new record, every field and the `tail` elements of its row zero.
    #[inline(always)]
    pub fn make<T: Record + ?Sized>(&mut self, tail: usize) -> (Ref<T>, &mut T) {
        debug_assert!(
            self.heap.kinds[T::KIND as usize].is_some(),
            "{} is in no crate's KINDS of those that the heap was made with",
            std::any::type_name::<T>()
        );
        let places = T::places(tail);
        if places > self.left {
            self.open(places);
        }
        let (at, place) = (self.at, self.next);
        self.left -= places;
        self.next += places as u64;
        // SAFETY: `open` left room for the record behind `at` in a block this world alone holds, whose words from there on
        // are zero and named by nobody.
        unsafe {
            self.at = at.add(places);
            let at = at.cast_mut();
            *at.cast::<Head>() = Head {
                kind: T::KIND,
                places: places as u8,
            };
            (Ref::at(place), &mut *T::cast(at.cast(), places))
        }
    }

    /// Makes room for a record of `places` places behind `next`: in its block if that is only shared, or in a new one.
    #[cold]
    #[inline(never)]
    fn open(&mut self, places: usize) {
        assert!(
            places <= WORDS,
            "a record of {places} places does not fit a block: put its row in a run"
        );
        let used = (self.next % PLACES) as usize;
        if used != 0 && self.at.is_null() {
            let block = self.next / PLACES;
            self.write::<false>(block, None);
            let arena = &self.heap.arena;
            let unit = self.table.find(arena, block);
            // A packed block kept nothing of the dead records before `next`, which the walk to the next one goes over.
            let whole = packed::unpack(arena, unit);
            let end = packed::heads(&whole)
                .map(|(offset, _, places)| offset + places)
                .last()
                .unwrap_or(0);
            let words = arena.words(unit);
            if end < used {
                words[end].store(Head::dead(used - end).word(), Relaxed);
            }
            self.at = words[used..].as_ptr();
            self.left = WORDS - used;
            if places <= self.left {
                return;
            }
        }
        self.next = self.next.next_multiple_of(PLACES);
        self.at = self.begin(self.next / PLACES, RECORDS);
        self.left = WORDS;
    }

    /// Puts a new block of zeros at the number `block`, which the world never used.
    fn begin(&mut self, block: u64, state: u32) -> *const AtomicU64 {
        assert!(
            (block + 1) * PLACES < HANDLES_END,
            "a path's 2^48 places are used up"
        );
        let arena = &self.heap.arena;
        let unit = new_block(arena, &mut self.units, state);
        let index = block as usize % ENTRIES;
        let first = block - index as u64;
        let node = match self.leaf {
            Some((node, of)) if of == first => node,
            _ => self.table.entry(arena, &mut self.units, first).node,
        };
        self.leaf = Some((node, first));
        assert_eq!(
            entry(arena, node, index),
            ZERO,
            "a block number is used twice"
        );
        set_entry(arena, Entry { node, index }, unit);
        self.fresh += 1;
        self.remember::<false>(block, unit)
    }

    /// The heap it is a world of, for what is derived from its records.
    pub fn heap(&self) -> &Arc<Heap> {
        &self.heap
    }

    /// What was derived from the world's records last, if it is of this type. Who keeps it says in it at which change of the records
    /// it was made: another world of the same fork may have the same one, so it is replaced where they change, and never altered.
    pub fn derived<T: Any + Send + Sync>(&self) -> Option<Arc<T>> {
        self.derived.clone()?.downcast().ok()
    }

    pub fn keep_derived<T: Any + Send + Sync>(&mut self, new: Arc<T>) {
        self.derived = Some(new);
    }

    /// Runs what may derive other answers, and has those of before again behind it.
    pub fn without_trace<R>(&mut self, run: impl FnOnce(&mut Mem) -> R) -> R {
        let derived = self.derived.clone();
        let result = run(self);
        self.derived = derived;
        result
    }

    /// What was derived went by what is no longer so.
    pub fn forget_derived(&mut self) {
        self.derived = None;
    }

    /// The moment the path is at: what is made later is told apart from what was there.
    #[inline(always)]
    pub fn now(&self) -> Moment {
        Moment(self.next)
    }

    /// Whether enough was made since the last trace for the driver to trace the young records before the next step, or the
    /// heap is close to its ceiling: `Heap::has_room` says after the trace whether anything may go on.
    #[inline(always)]
    pub fn full(&self) -> bool {
        self.fresh >= self.room
    }

    /// Says that `places` places made since the last trace are alive for certain, so that the next one waits for as many
    /// others: who builds a tree knows that a trace of it would find next to nothing dead.
    #[inline(always)]
    pub fn lives(&mut self, places: usize) {
        self.alive += places;
        if self.alive >= WORDS {
            self.room += self.alive / WORDS;
            self.alive %= WORDS;
            self.heed();
        }
    }

    /// A new run of zeros, of values or of plain numbers, with room for `places` places behind its head, and the place of the first of them. Only its
    /// first block takes memory until the others are written.
    pub(crate) fn make_run(&mut self, kind: u8, places: u64) -> u64 {
        let blocks = (places + 1).div_ceil(PLACES);
        let first = self.next.div_ceil(PLACES);
        assert!(
            blocks < 1 << (DEAD_SHIFT - 8) && (first + blocks) * PLACES < HANDLES_END,
            "a run past a path's 2^48 places"
        );
        self.begin(first, content(kind));
        // The head as a value is none that names a record.
        self.set_word(first * PLACES, None, run_head_word(kind, blocks, 0));
        self.next = (first + blocks) * PLACES;
        self.at = null();
        self.left = 0;
        first * PLACES + 1
    }

    /// The word at `place`, zero where a run has none yet.
    #[inline(always)]
    pub(crate) fn word(&self, place: u64) -> u64 {
        // SAFETY: `read` gives at least one word, of a block that stays until a `&mut self`.
        unsafe { (*self.read::<false, false>(place)).load(Relaxed) }
    }

    #[inline(always)]
    fn set_word(&mut self, place: u64, run: Option<u64>, word: u64) {
        let at = self.write::<false>(place / PLACES, run);
        // SAFETY: `write` gives the first word of a whole block that this world alone holds: a run of `run`, or one the
        // caller has just begun.
        unsafe { (*at.add((place % PLACES) as usize)).store(word, Relaxed) };
    }

    /// Writes the word `index` places behind `first`, the first place of a run or a row behind its head.
    #[inline(always)]
    pub(crate) fn set_run_word(&mut self, first: u64, index: u32, word: u64) {
        self.set_word(first + u64::from(index), Some(first), word);
    }

    /// The word `index` places behind `first`, as `set_run_word` has it, for who goes over many.
    #[inline(always)]
    pub(crate) fn far_word(&self, first: u64, index: u32) -> u64 {
        let at = self.read::<false, true>(first + u64::from(index));
        // SAFETY: as in `word`.
        unsafe { (*at).load(Relaxed) }
    }

    /// Writes these bits of that word.
    #[inline(always)]
    pub(crate) fn set_far_bits(&mut self, first: u64, index: u32, mask: u64, bits: u64) {
        let place = first + u64::from(index);
        let at = self.write::<true>(place / PLACES, Some(first));
        // SAFETY: as in `set_word`.
        unsafe {
            let word = &*at.add((place % PLACES) as usize);
            word.store(word.load(Relaxed) & !mask | bits & mask, Relaxed);
        }
    }

    /// The kind and the size in blocks of the run whose first place behind the head is `place`; anything else where that
    /// stands no more.
    pub(crate) fn run_head(&self, place: u64) -> (u8, u64) {
        let head = self.word(place - 1);
        (head as u8, run_blocks(head))
    }

    /// Lets go of the first `count` places of a run of values, whose first place is `first` and which has more: the last of them is its head
    /// from now on. A sweep finds the head of a run in the first word of its first block, so that word says it too, there and
    /// where the blocks begin that nobody names any more.
    pub(crate) fn trim_run(&mut self, first: u64, count: u32) {
        let (old, new) = (first - 1, first - 1 + u64::from(count));
        let (kind, blocks) = self.run_head(first);
        let (from, to) = (old / PLACES, new / PLACES);
        assert!(
            kind == RUN_VALUES && to - from < blocks,
            "a run of kind {kind} with {blocks} blocks lets go of {count} places"
        );
        let before = self.dead_before(first);
        for index in 0..count - 1 {
            if self.word(first + u64::from(index)) != 0 {
                self.set_run_word(first, index, 0);
            }
        }
        // What was let go of before is one run with this, so that it can be taken back as one.
        let dead = Some(before + to - from).filter(|dead| *dead <= MOST_DEAD);
        let left = run_head_word(kind, blocks - (to - from), dead.unwrap_or(0));
        self.set_run_word(first, count - 1, left);
        if from != to {
            self.set_word(to * PLACES, Some(first), left);
            self.set_word(from * PLACES, None, run_head_word(kind, to - from, 0));
            if let Some(dead) = dead.filter(|_| before > 0) {
                self.set_word((from - before) * PLACES, None, run_head_word(kind, dead, 0));
            }
        }
    }

    /// The blocks right before a run that it let go of and that no sweep has reclaimed yet.
    fn dead_before(&self, first: u64) -> u64 {
        let head = self.word(first - 1);
        let (block, before) = ((first - 1) / PLACES, head >> DEAD_SHIFT);
        let is_there = before > 0
            && self.word((block - before) * PLACES) == run_head_word(head as u8, before, 0);
        if is_there { before } else { 0 }
    }

    /// Takes back so many of the places that a run let go of, right before its first place `first`: whether they were still there. The place
    /// of its head is one of them, and they say anything.
    pub(crate) fn widen_run(&mut self, first: u64, count: u32) -> bool {
        let (kind, blocks) = self.run_head(first);
        let (old, before) = (first - 1, self.dead_before(first));
        let start = (old / PLACES - before) * PLACES;
        let Some(new) = old.checked_sub(count.into()).filter(|new| *new >= start) else {
            return false;
        };
        debug_assert!(kind == RUN_VALUES, "a run of numbers lets go of nothing");
        let taken = old / PLACES - new / PLACES;
        let head = run_head_word(kind, blocks + taken, before - taken);
        // Until now the block that it begins in is one of the run of what was let go of.
        let run = if taken > 0 { start + 1 } else { first };
        self.set_word(new / PLACES * PLACES, Some(run), head);
        self.set_word(new, Some(run), head);
        if taken > 0 {
            if before > taken {
                self.set_word(start, None, run_head_word(kind, before - taken, 0));
            }
            // The block that the run began with is one among its others.
            self.set_word(old / PLACES * PLACES, None, 0);
        }
        true
    }

    /// Packs what this world made, copied or lost records of since the last fork, for the next one to share.
    pub(crate) fn pack(&mut self) {
        let loose = std::mem::take(&mut self.loose);
        let end = self.next.div_ceil(PLACES);
        let made = self.table.those_there(&self.heap.arena, self.unpacked, end);
        for block in loose.into_iter().chain(made) {
            self.table.pack(&self.heap.arena, &mut self.units, block);
        }
        self.unpacked = self.next / PLACES;
        self.forget();
    }

    /// Bytes of units in use, without the spare ones of this thread.
    pub(crate) fn held(&self) -> usize {
        self.heap.held() - self.units.spare()
    }

    /// Lets go of the table, for a root that takes it over until another `take_over`.
    pub(crate) fn hand_over(&mut self) -> (Table, Seen) {
        let seen = Seen {
            number: self.number,
            run: self.this_run,
        };
        (std::mem::take(&mut self.table), seen)
    }
}

impl Drop for Mem {
    fn drop(&mut self) {
        self.table.release(&self.heap.arena, &mut self.units);
        self.units.give_all(&self.heap.arena);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;
    use crate::{Kind, List, Value};

    crate::record! {
        struct Pair = 1 {
            gap: u16,
            count: u32,
            cells: [Value; 3],
        }
    }
    crate::record! {
        struct Wide = 2 {
            gap: u16,
            count: u32,
            cells: [Value],
        }
    }
    crate::record! {
        struct Kept = 3 {
            gap: u16,
            count: u32,
            list: List,
        }
    }

    /// A handle that is not this world's may name any place, also one whose bits say that a long record begins there. What is
    /// read of a packed block then ends where the block does.
    #[test]
    fn any_place_is_read_as_a_record_inside_its_block() {
        let heap = Heap::new(
            &[Kind::of::<Pair>(), Kind::of::<Wide>(), Kind::of::<Kept>()],
            1 << 32,
        );
        let mut world = World::new(&heap);
        let mut list = List::default();
        for i in 0..200 {
            let head = Head {
                kind: Wide::KIND,
                places: 1 + (i % 31) as u8,
            };
            let (r, pair) = world.mem.make::<Pair>(0);
            pair.cells = [Value::of(head.word()); 3];
            list = list.push(&mut world.mem, Value::handle::<1, _>(r));
            world.mem.make::<Pair>(0);
        }
        let (r, kept) = world.mem.make::<Kept>(0);
        kept.list = list;
        world.set_anchor(r);
        let end = world.mem.next;
        let _other = world.fork();
        let (mut packed, mut found, mut sum) = (0, 0, 0u64);
        for place in PLACES..end {
            let unit = world.mem.table.find(&heap.arena, place / PLACES);
            packed += usize::from(heap.arena.class(unit) < WHOLE);
            let r = Ref::<Wide>::at(place);
            // SAFETY: `read` gives at least one word.
            let head = Head::of(unsafe { (*world.mem.read::<true, false>(place)).load(Relaxed) });
            if sound::<Wide>(head, (place % PLACES) as usize) {
                found += 1;
                let cells = &world.mem.get(r).cells;
                sum = cells.iter().fold(sum, |sum, v| sum.wrapping_add(v.word()));
            }
        }
        assert!(packed > 0 && found > 0 && sum != 0, "{packed} {found}");
    }
}
