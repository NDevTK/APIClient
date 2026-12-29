//! The functions of a page that read what one reads which led to a request: docs/scheduler-policy.md. A page has few ways to a server, and who
//! asks holds one, by a name of a scope around it or as the object that it is a member of. Nothing says beforehand which of the things that a
//! function reads that is, so each is a kind of its own in [`Tally`], by what the calls of its readers brought.
//!
//! Residual: a function that is given its way to the server, or takes it from a member of what it reads, reads nothing that the others do. The next
//! diff follows a value through the member that is read. Absence shows as: a page whose services each hold a client of their own, whose functions are
//! called in no order.

use crate::tally::{Stage, Tally, read_of, reads_of};
use crate::uncalled::Place;
use renderer_content::source::Source;
use renderer_content::tree::{Meaning, Node};
use renderer_heap::Value;
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

/// The names of scopes around a function that its own code reads, and those that one within it does and it does not.
#[derive(Clone, Default)]
pub(crate) struct Names([Vec<u32>; 2]);

/// How a function reads something: by itself, or one within it.
const HOWS: [usize; 2] = [0, 1];

/// What some function reads.
#[derive(Default)]
struct Read {
    /// Those that wait to be called, by how they read it, each behind the number that spreads them.
    readers: [BTreeSet<(u32, Place)>; 2],
    /// Whether one that led to a request reads it.
    is_way: bool,
    /// Where it stands among the others: what `Readers::best` has for it.
    values: [Option<u64>; 2],
}

#[derive(Default)]
pub(crate) struct Readers {
    /// Of each script, by its first code, those of each function.
    scripts: HashMap<u32, Rc<[Names]>>,
    /// The number of each value.
    numbers: HashMap<Value, u32>,
    reads: Vec<Read>,
    /// What each function reads by itself, by the numbers.
    of: HashMap<Place, Rc<[u32]>>,
    /// The ways that somebody waits for, the one first of which most is expected: [`Tally::value`], which is never less than nothing, so that its bits
    /// have its order.
    best: BTreeSet<(Reverse<u64>, u32, usize)>,
}

impl Names {
    pub fn of(&self, how: usize) -> &[u32] {
        &self.0[how]
    }
}

/// The names that each function of a script reads.
fn names(source: &Source) -> Rc<[Names]> {
    let tree = &source.tree;
    let functions = (0..).zip(&tree.functions).skip(1);
    let functions = functions.map(|(i, of)| (of.from, Reverse(of.to), i));
    let mut functions: Vec<(u32, Reverse<u32>, usize)> = functions.collect();
    functions.sort_unstable();
    let mut functions = functions.into_iter().peekable();
    let mut read: Vec<(u32, u32)> = Vec::new();
    for (at, node) in tree.nodes.iter().enumerate() {
        if let Node::Identifier {
            meaning: Meaning::Binding(binding) | Meaning::AskedBinding(binding),
            ..
        } = node
        {
            read.push((tree.places[at], *binding));
        }
    }
    read.sort_unstable();
    let mut all = vec![Names::default(); tree.functions.len()];
    let mut inside: Vec<(u32, u32, usize)> = Vec::new();
    for (at, binding) in read {
        while let Some((from, Reverse(to), function)) = functions.next_if(|of| of.0 <= at) {
            inside.truncate(
                inside
                    .iter()
                    .rposition(|of| of.1 > from)
                    .map_or(0, |i| i + 1),
            );
            inside.push((from, to, function));
        }
        inside.truncate(inside.iter().rposition(|of| of.1 > at).map_or(0, |i| i + 1));
        let opens = tree.scopes[tree.bindings[binding as usize].scope as usize].function;
        // Those between the one that has the name for itself and the one that reads it.
        let outer = inside.iter().rposition(|of| of.2 == opens as usize);
        let around = &inside[outer.map_or(0, |i| i + 1)..];
        for (i, (.., function)) in around.iter().rev().enumerate() {
            all[*function].0[usize::from(i > 0)].push(binding);
        }
    }
    for of in &mut all {
        let Names([own, within]) = of;
        for names in [&mut *own, &mut *within] {
            names.sort_unstable();
            names.dedup();
        }
        within.retain(|name| own.binary_search(name).is_err());
    }
    all.into()
}

impl Readers {
    pub fn names(&mut self, source: &Source) -> Rc<[Names]> {
        let all = self.scripts.entry(source.first_code);
        all.or_insert_with(|| names(source)).clone()
    }

    fn number(&mut self, value: Value) -> u32 {
        let next = self.reads.len() as u32;
        let number = *self.numbers.entry(value).or_insert(next);
        if number == next {
            self.reads.push(Read::default());
        }
        number
    }

    /// The function waits to be called, and reads these by itself and by one within it.
    pub fn waits(&mut self, place: Place, spread: u32, read: [Vec<Value>; 2], tally: &Tally) {
        for (how, values) in read.into_iter().enumerate() {
            let numbers: BTreeSet<u32> = values.into_iter().map(|v| self.number(v)).collect();
            for number in &numbers {
                let readers = &mut self.reads[*number as usize].readers[how];
                readers.insert((spread, place));
                self.stands(*number, tally);
            }
            if how == 0 {
                self.of.insert(place, numbers.into_iter().collect());
            }
        }
    }

    /// The kinds that a call of the function is one of, whatever it is called for: each thing that it reads by itself.
    pub fn kinds(&self, place: Place) -> impl Iterator<Item = usize> {
        let own = self.of.get(&place).into_iter().flat_map(|of| of.iter());
        own.map(|number| reads_of(*number, 0))
    }

    /// The same of those that are ways.
    pub fn ways(&self, place: Place) -> impl Iterator<Item = usize> {
        let is_way = |kind: &usize| read_of(*kind).is_some_and(|of| self.reads[of as usize].is_way);
        self.kinds(place).filter(is_way)
    }

    /// The function led to a request.
    pub fn has_asked(&mut self, place: Place) {
        for number in self.of.get(&place).into_iter().flat_map(|of| of.iter()) {
            self.reads[*number as usize].is_way = true;
        }
    }

    /// These kinds were counted for once more.
    pub fn stand(&mut self, kinds: &[usize], tally: &Tally) {
        for number in kinds.iter().filter_map(|kind| read_of(*kind)) {
            self.stands(number, tally);
        }
    }

    /// The value takes its place among the others.
    fn stands(&mut self, number: u32, tally: &Tally) {
        let of = &mut self.reads[number as usize];
        for how in HOWS {
            let is_there = of.is_way && !of.readers[how].is_empty();
            let value = tally.value(Stage::of(reads_of(number, how), false, 0));
            let is = is_there.then_some(value.to_bits());
            let was = std::mem::replace(&mut of.values[how], is);
            if was != is {
                was.map(|was| self.best.remove(&(Reverse(was), number, how)));
                is.map(|is| self.best.insert((Reverse(is), number, how)));
            }
        }
    }

    /// The first that waits of the way of which most is expected, and that as the kind of its calls. What is expected of all falls as others bring
    /// nothing, so the first is looked at again until it stays that.
    pub fn next(
        &mut self,
        waits: impl Fn(&Place) -> bool,
        tally: &Tally,
    ) -> Option<(usize, Place)> {
        while let Some((value, number, how)) = self.best.first().copied() {
            let of = &mut self.reads[number as usize];
            while of.readers[how]
                .first()
                .is_some_and(|(_, place)| !waits(place))
            {
                of.readers[how].pop_first();
            }
            let first = of.readers[how].first().copied();
            self.stands(number, tally);
            if self.best.first() == Some(&(value, number, how)) {
                let (_, place) = first.expect("one without is none of these");
                return Some((reads_of(number, how), place));
            }
        }
        None
    }
}
