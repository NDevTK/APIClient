//! What a 2D canvas draws (HTML §4.12.5.1 The 2D rendering context), as Chrome 159 has it without a graphics processor: the paths that its
//! methods make, and the pixels that come of what it was asked to draw. It knows no page: `renderer-web` has the interfaces.
#![forbid(unsafe_code)]

mod arcs;
pub mod data;
mod draw;
pub mod path;
pub mod png;
pub mod text;

pub use draw::{Cast, Drawing, Ink, Line, Look, rows, straight};
