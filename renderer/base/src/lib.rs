//! What every part of the renderer uses and no part owns.
#![forbid(unsafe_code)]

pub mod check;
pub mod decode;
pub mod hash;
pub mod json;
pub mod math;
pub mod number;
pub mod shelf;
pub mod text;
pub mod work;

pub use hash::{NumberHasher, Numbered};
pub use shelf::Shelf;
pub use text::Text;
pub use work::Work;
