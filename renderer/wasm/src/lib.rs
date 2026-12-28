//! WebAssembly's modules: from their bytes to instructions over registers (webassembly.github.io/spec/core, §5 Binary Format and §3
//! Validation in one pass). A module is a content of the store and holds nothing of a path.
#![forbid(unsafe_code)]

mod atomic;
mod body;
mod compiler;
mod defined;
mod emit;
mod js_string;
mod module;
mod numeric;
mod op;
mod reader;
pub mod simd;
mod types;

pub use atomic::{Access, Does};
pub use compiler::{Compiler, Step};
pub use defined::{Composite, Field, Storage, Types};
pub use js_string::{Builtin, Given, Options, SET};
pub use module::{
    Catch, Caught, Constant, Data, Element, Function, Handler, Init, Items, Kind, Mode, Module,
};
pub use numeric::{Cell, Trap, demoted, max32, max64, min32, min64, promoted, quiet32, quiet64};
pub use op::{Op, Row, What};
pub use reader::Invalid;
pub use types::{External, GlobalType, Heap, Limits, Signature, TableType, Type};
