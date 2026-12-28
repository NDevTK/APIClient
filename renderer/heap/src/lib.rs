//! The heap of the renderer (docs/renderer-design.md §1 and §4). A record is named by a handle, its place in a space of
//! places of eight bytes. Places lie in blocks of 256 bytes, and a world is the root of a persistent table from block
//! numbers to blocks: a fork shares the root, a write copies the block and the table nodes above it that another world
//! shares, and nothing else in the renderer knows that a write was captured.

mod arena;
mod census;
mod collect;
mod counting;
mod derived;
mod list;
mod mem;
mod packed;
mod park;
mod record;
#[cfg(doctest)]
mod refused;
mod stack;
mod table;
mod value;
mod world;
#[allow(missing_docs)]
pub mod zz {
    #[used]
    pub static ZZALLOC: [std::sync::atomic::AtomicU64; 260] = [const { std::sync::atomic::AtomicU64::new(0) }; 260];
}

pub use census::Census;
pub use counting::{Counting, taken};
pub use derived::Derived;
pub use list::{Cells, Item, List};
pub use mem::{Mem, Moment};
pub use record::{Field, Head, Kind, Record, Ref, Tail};
pub use stack::{FRAME, Frame, Stack};
pub use value::Value;
pub use world::{APART, Heap, Held, Root, World};

pub use collect::Tracer;
