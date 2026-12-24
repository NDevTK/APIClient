//! The units a token is made of, while they are read. Most lie in a row in the text that is parsed and are named by where:
//! only what a character reference or a line break changed, or what goes over the end of a text, is copied.

use crate::unit::Unit;
use renderer_content::store::Name;
use renderer_heap::{Mem, Value};
use renderer_js::store::Store;
use renderer_js::text;

/// The text the tokenizer reads: `units` are those of `text` from `base` on.
#[derive(Clone, Copy)]
pub struct Source<'t, U> {
    pub text: Value,
    pub base: u32,
    pub units: &'t [U],
    /// Whether `text` is a content of the store, which outlives what is cut from it.
    pub content: bool,
    /// Whether an unknown gave some of its units: then whatever is made of them says so.
    pub marked: bool,
    /// The length of `text`.
    pub length: u32,
}

/// The units so far: those of `rope`, then `units`, then the run from `start` to `end` of the text that is parsed.
#[derive(Default)]
pub struct Gather {
    pub rope: Value,
    pub start: u32,
    pub end: u32,
    units: Vec<u16>,
    rope_length: u32,
}

/// Bytes up to which a piece of a content is copied: a cut would take no less.
const COPIED: u32 = 16;

impl Gather {
    /// The state of a gather that rested, whose units are all in its rope and its run.
    pub fn resumed(store: &Store, mem: &Mem, rope: Value, start: u32, end: u32) -> Gather {
        let rope_length = if rope == Value::HOLE {
            0
        } else {
            text::len(store, mem, rope)
        };
        Gather {
            rope,
            start,
            end,
            units: Vec::new(),
            rope_length,
        }
    }

    pub fn len(&self) -> u32 {
        self.rope_length + self.units.len() as u32 + (self.end - self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn clear(&mut self) {
        self.units.clear();
        (self.rope, self.rope_length) = (Value::HOLE, 0);
        (self.start, self.end) = (0, 0);
    }

    /// The units, if they all lie in a row in the source.
    pub fn run<'t, U: Unit>(&self, source: Source<'t, U>) -> Option<&'t [U]> {
        let is_run = self.rope_length == 0 && self.units.is_empty();
        is_run.then(|| &source.units[self.start as usize..self.end as usize])
    }

    /// Adds the source's units from `from` to `to`.
    #[inline]
    pub fn add<U: Unit>(
        &mut self,
        store: &Store,
        mem: &mut Mem,
        source: Source<'_, U>,
        from: usize,
        to: usize,
    ) {
        if self.end as usize != from {
            if self.start != self.end {
                self.spill(store, mem, source);
            }
            self.start = from as u32;
        }
        self.end = to as u32;
    }

    /// Adds units that are not the source's own.
    pub fn push<U: Unit>(
        &mut self,
        store: &Store,
        mem: &mut Mem,
        source: Source<'_, U>,
        units: &[u16],
    ) {
        self.spill(store, mem, source);
        self.units.extend_from_slice(units);
    }

    /// Makes the units independent of where they lie in the source: before it ends or is left, or before others follow.
    pub fn spill<U: Unit>(&mut self, store: &Store, mem: &mut Mem, source: Source<'_, U>) {
        if self.start == self.end {
            return;
        }
        if source.marked {
            self.settle(store, mem);
            let (at, len) = (source.base + self.start, self.end - self.start);
            let cut = text::cut(store, mem, source.text, at, len);
            self.join(store, mem, cut);
        } else {
            let run = &source.units[self.start as usize..self.end as usize];
            self.units.extend(run.iter().map(|unit| unit.unit()));
        }
        (self.start, self.end) = (0, 0);
    }

    /// Puts the copied units into the rope: before a rest, so that what was gathered lies in the world.
    pub fn settle(&mut self, store: &Store, mem: &mut Mem) {
        if !self.units.is_empty() {
            let units = text::of_units(mem, &self.units);
            self.units.clear();
            self.join(store, mem, units);
        }
    }

    fn join(&mut self, store: &Store, mem: &mut Mem, more: Value) {
        self.rope = if self.rope_length == 0 {
            more
        } else {
            text::join(store, mem, self.rope, more)
                .expect("a document shorter than the longest text")
        };
        self.rope_length = text::len(store, mem, self.rope);
    }

    /// The units from `from` to `to` as a text of the heap.
    pub fn value<U: Unit>(
        &mut self,
        store: &Store,
        mem: &mut Mem,
        source: Source<'_, U>,
        from: u32,
        to: u32,
    ) -> Value {
        let length = to - from;
        if length == 0 {
            return Value::name(Name::EMPTY.0);
        }
        if self.rope_length == 0 && self.units.is_empty() {
            let start = self.start + from;
            // What a piece keeps alive of a text that script made is at most four times its own length.
            let is_cut = source.marked
                || if source.content {
                    length > COPIED
                } else {
                    u64::from(length) * 4 >= u64::from(source.length)
                };
            if is_cut && source.content && !source.marked {
                let name = Name(source.text.as_name().expect("a content is a name"));
                return text::cut_name(mem, name, source.base + start, length, U::WIDE);
            }
            if is_cut {
                return text::cut(store, mem, source.text, source.base + start, length);
            }
            let run = &source.units[start as usize..(start + length) as usize];
            return U::text(mem, run);
        }
        self.spill(store, mem, source);
        if self.rope_length == 0 {
            return text::of_units(mem, &self.units[from as usize..to as usize]);
        }
        self.settle(store, mem);
        text::cut(store, mem, self.rope, from, length)
    }

    /// Reads units from `at` on into `into` and returns how many: as many as lie in one place, at most the room.
    pub fn read<U: Unit>(
        &self,
        store: &Store,
        mem: &Mem,
        source: Source<'_, U>,
        at: u32,
        into: &mut [u16; text::PIECE],
    ) -> usize {
        if at < self.rope_length {
            let count = into.len().min((self.rope_length - at) as usize);
            text::read(store, mem, self.rope, at, &mut into[..count]);
            return count;
        }
        let at = (at - self.rope_length) as usize;
        if at < self.units.len() {
            let count = into.len().min(self.units.len() - at);
            into[..count].copy_from_slice(&self.units[at..at + count]);
            return count;
        }
        let from = self.start as usize + at - self.units.len();
        let run = &source.units[from..self.end as usize];
        for (into, unit) in into.iter_mut().zip(run) {
            *into = unit.unit();
        }
        run.len().min(into.len())
    }

    /// All units, for a name.
    pub fn all<U: Unit>(&self, store: &Store, mem: &Mem, source: Source<'_, U>) -> Vec<u16> {
        let mut all = Vec::with_capacity(self.len() as usize);
        let mut piece = [0; text::PIECE];
        while all.len() < self.len() as usize {
            let count = self.read(store, mem, source, all.len() as u32, &mut piece);
            all.extend_from_slice(&piece[..count]);
        }
        all
    }
}
