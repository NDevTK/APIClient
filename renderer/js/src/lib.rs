//! JavaScript (ECMA-262) on the renderer's heap: objects, and an interpreter whose whole state is the world's records and frames.
#![forbid(unsafe_code)]

pub mod interpret;
pub mod machine;
pub mod matching;
pub mod measure;
pub mod object;
pub mod operate;
pub mod origin;
pub mod pattern;
pub mod reads;
pub mod store;
pub mod text;
pub mod unknown;

use renderer_base::Work;
use renderer_compile::compiler::{Compiler, Step};
use renderer_heap::{Heap, Kind, World};
use std::sync::Arc;

/// The records of this crate.
pub const KINDS: &[Kind] = &[
    Kind::of::<object::Object>(),
    Kind::of::<object::More>(),
    Kind::of::<object::Environment>(),
    Kind::of::<object::Realm>(),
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
];

/// A heap of the records of this crate.
pub fn heap() -> Arc<Heap> {
    Heap::new(KINDS)
}

/// Runs the world's script to its end, `quantum` units of work at a time, tracing where it asks and making the code of
/// each function that is called for the first time.
///
/// Panics where a function needs what the compiler does not build.
pub fn finish(
    interpreter: &mut interpret::Interpreter<'_>,
    world: &mut World,
    quantum: u32,
) -> interpret::Rest {
    loop {
        let mut work = Work::new(quantum);
        let path = world.anchor();
        match interpreter.run(&mut world.mem, &mut world.stack, path, &mut work) {
            interpret::Rest::Quantum => {}
            interpret::Rest::Full => world.collect(),
            interpret::Rest::Missing(code) => make(interpreter.store, code, quantum),
            end => return end,
        }
    }
}

/// Makes the code of a function, which its text was read for.
pub fn make(store: &store::Store, code: u32, quantum: u32) {
    let mut compiler = Compiler::function(store, code);
    loop {
        match compiler.step(store, &mut Work::new(quantum)) {
            Step::More => {}
            Step::Done(_) => return,
            step => panic!("a function that was read is not compiled: {step:?}"),
        }
    }
}
