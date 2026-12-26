//! Draws display lists into tiles, pixel for pixel as Chrome 159 does without a graphics processor.

pub mod arc;
mod bend;
mod clip;
mod curve;
mod cut;
mod edge;
mod fill;
mod fixed;
pub mod gradient;
mod hair;
pub mod image;
mod lanes;
pub mod list;
pub mod matrix;
pub mod path;
mod rect;
pub mod repeat;
mod root;
mod rounded;
mod rows;
pub mod shadow;
mod sort;
pub mod stroke;
mod text;
mod tile;
pub use tile::{Pixel, Tile};
