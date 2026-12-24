//! JavaScript (ECMA-262) on the renderer's heap: objects, and an interpreter whose whole state is the world's records and frames.
#![forbid(unsafe_code)]

pub mod interpret;
pub mod machine;
pub mod object;
pub mod operate;
pub mod store;
pub mod text;
pub mod unknown;

use renderer_base::Work;
use renderer_heap::{Heap, Kind, World};
use std::sync::Arc;

/// A heap of the records of this crate.
pub fn heap() -> Arc<Heap> {
    Heap::new(&[
        Kind::of::<object::Object>(),
        Kind::of::<object::More>(),
        Kind::of::<object::Environment>(),
        Kind::of::<object::Realm>(),
        Kind::of::<unknown::Unknown>(),
        Kind::of::<unknown::Path>(),
        Kind::of::<unknown::Domain>(),
        Kind::of::<text::Leaf>(),
        Kind::of::<text::Flat>(),
        Kind::of::<text::Join>(),
        Kind::of::<text::Pieces>(),
        Kind::of::<text::Cut>(),
        Kind::of::<text::Part>(),
        Kind::of::<text::Laying>(),
    ])
}

/// Runs the world's script to its end, `quantum` instructions at a time, tracing where it asks.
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
            end => return end,
        }
    }
}
