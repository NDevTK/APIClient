//! JavaScript (ECMA-262) on the renderer's heap: objects, and an interpreter whose whole state is the world's records and frames.
#![forbid(unsafe_code)]

pub mod access;
pub mod assumed;
pub mod bigint;
pub mod builtins;
pub mod bytes;
pub mod call;
pub mod callee;
pub mod closures;
pub mod codes;
pub mod convert;
pub mod date;
pub mod environment;
pub mod generator;
pub mod inside;
pub mod interpret;
pub mod iterate;
pub mod keys;
pub mod machine;
pub mod map;
pub mod matching;
pub mod measure;
pub mod modules;
pub mod number;
pub mod object;
pub mod operate;
pub mod origin;
pub mod pattern;
pub mod property;
pub mod proxy;
pub mod questions;
pub mod reads;
pub mod realm;
pub mod said;
pub mod show;
pub mod spot;
pub mod state;
pub mod store;
pub mod text;
pub mod trace;
pub mod unknown;
pub mod wasm;
mod ways;

use crate::object::Row;
use renderer_base::{Text, Work};
use renderer_compile::compiler::{Compiler, Step};
use renderer_content::source::{self, Entry};
use renderer_heap::{Heap, Kind, List, Value, World};
use std::sync::Arc;
use std::task::Poll;

/// The records of this crate.
pub const KINDS: &[Kind] = &[
    Kind::of::<object::Object>(),
    Kind::of::<object::More>(),
    Kind::of::<object::Environment>(),
    Kind::of::<realm::Realm>(),
    Kind::of::<unknown::Unknown>(),
    Kind::of::<unknown::Path>(),
    Kind::of::<unknown::Domain>(),
    Kind::of::<unknown::Asked>(),
    Kind::of::<text::Leaf>(),
    Kind::of::<text::Flat>(),
    Kind::of::<text::Join>(),
    Kind::of::<text::Pieces>(),
    Kind::of::<text::Cut>(),
    Kind::of::<text::Part>(),
    Kind::of::<text::Laying>(),
    Kind::of::<text::Decoded>(),
    Kind::of::<origin::Window>(),
    Kind::of::<matching::Matching>(),
    Kind::of::<measure::Measure>(),
    Kind::of::<codes::Code>(),
    Kind::of::<spot::Spot>(),
    Kind::of::<trace::Trace>(),
    Kind::of::<object::Row>(),
    Kind::of::<object::Elements>(),
    Kind::of::<object::Accessor>(),
    Kind::of::<map::Map>(),
    Kind::of::<access::Lexical>(),
    Kind::of::<bigint::BigInt>(),
    Kind::of::<bytes::Bytes>(),
    Kind::of::<said::Said>(),
    Kind::of::<modules::Module>(),
    Kind::of::<wasm::Instance>(),
    Kind::of::<wasm::Function>(),
    Kind::of::<wasm::Memory>(),
    Kind::of::<wasm::Table>(),
    Kind::of::<wasm::Global>(),
    Kind::of::<wasm::Activation>(),
    Kind::of::<wasm::Tag>(),
    Kind::of::<wasm::Exception>(),
    Kind::of::<wasm::Struct>(),
    Kind::of::<wasm::Array>(),
    Kind::of::<builtins::atomics::Waiter>(),
];

/// A heap of the records of this crate, of so many bytes at most.
pub fn heap(ceiling: usize) -> Arc<Heap> {
    Heap::new(KINDS, ceiling)
}

/// Runs the world's script to its end and the jobs it left, `quantum` units of work at a time, tracing where it asks and
/// making the code of each function that is called for the first time.
pub fn finish(
    interpreter: &mut interpret::Interpreter<'_>,
    world: &mut World,
    quantum: u32,
) -> interpret::Rest {
    loop {
        if let Some(end) = finish_within(interpreter, world, quantum, u32::MAX) {
            return end;
        }
    }
}

/// The same as far as `quanta` turns of `quantum` go, whatever it rests for within one; `None` where it has not ended then.
pub fn finish_within(
    interpreter: &mut interpret::Interpreter<'_>,
    world: &mut World,
    quantum: u32,
    quanta: u32,
) -> Option<interpret::Rest> {
    let mut left = quanta;
    while left > 0 {
        let mut work = Work::new(quantum);
        let path = world.anchor();
        match interpreter.run(&mut world.mem, &mut world.stack, path, &mut work) {
            interpret::Rest::Quantum => left -= 1,
            interpret::Rest::Full => world.collect(),
            interpret::Rest::Missing(code) => {
                if let Err(gap) = make(interpreter.store, code, quantum) {
                    return Some(interpret::Rest::Gap(gap));
                }
            }
            interpret::Rest::Pattern(id) => pattern::make(interpreter.store, id, quantum),
            interpret::Rest::Read { text, entry, .. } => {
                if let Err(gap) = read(interpreter.store, world, text, entry, quantum) {
                    return Some(interpret::Rest::Gap(gap));
                }
            }
            interpret::Rest::Done(_)
                if interpreter.enter_job(&mut world.mem, &mut world.stack, path) => {}
            end => return Some(end),
        }
    }
    None
}

/// Reads the text that the path evaluates and gives the machine that rests there what came of it, or names what of the text is
/// not built.
pub fn read(
    store: &store::Store,
    world: &mut World,
    text: Arc<Text>,
    entry: Entry,
    quantum: u32,
) -> Result<(), &'static str> {
    let mut reading = Reading::of(text, entry);
    loop {
        if let Poll::Ready(read) = reading.goes_on(store, world, &mut Work::new(quantum)) {
            return read;
        }
    }
}

/// A text that is read, which rests between two pieces.
pub struct Reading {
    text: Arc<Text>,
    compiler: Compiler,
}

impl Reading {
    pub fn of(text: Arc<Text>, entry: Entry) -> Reading {
        Reading {
            compiler: Compiler::text(Arc::clone(&text), entry),
            text,
        }
    }

    /// Goes on for as much work, and at its end gives the machine that rests on the path what came of the text: see [`read`].
    pub fn goes_on(
        &mut self,
        store: &store::Store,
        world: &mut World,
        work: &mut Work,
    ) -> Poll<Result<(), &'static str>> {
        let made = match self.compiler.step(store, work) {
            Step::More => return Poll::Pending,
            Step::Done(code) => Value::int(code as i32),
            Step::Gap(gap) => return Poll::Ready(Err(gap.what)),
            Step::Wrong(error) => {
                let (line, column) = source::position(&source::lines(&self.text), error.at as u32);
                let reason = text::of_str(&mut world.mem, &error.reason);
                let place = [line, column].map(|of| Value::int(of as i32));
                let made = List::default().extend(&mut world.mem, [reason, place[0], place[1]]);
                Row::value(Row::of(&mut world.mem, made))
            }
        };
        machine::give_code(&mut world.stack, made);
        Poll::Ready(Ok(()))
    }
}

/// Makes the code of a function, which its text was read for, or names what of it is not built.
pub fn make(store: &store::Store, code: u32, quantum: u32) -> Result<(), &'static str> {
    let mut compiler = Compiler::function(store, code);
    loop {
        match compiler.step(store, &mut Work::new(quantum)) {
            Step::More => {}
            Step::Done(_) => return Ok(()),
            Step::Gap(gap) => return Err(gap.what),
            Step::Wrong(error) => unreachable!("a text that was read is wrong: {error:?}"),
        }
    }
}
