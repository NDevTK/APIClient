//! From boxes and where they are to what is drawn (docs/renderer-design.md §15): the boxes of a page in the painting order of CSS 2
//! Appendix E Elaborate description of Stacking Contexts, as the display list that `raster` draws.
#![forbid(unsafe_code)]

mod border;
mod corners;
mod decoration;
mod glyphs;
mod order;
mod paint;
mod style;
mod transform;

pub use paint::{Page, Painted, Painter};
