//! From boxes and where they are to what is drawn (docs/renderer-design.md §15): the boxes of a page in the painting order of CSS 2
//! Appendix E Elaborate description of Stacking Contexts, as the display list that `raster` draws.
#![forbid(unsafe_code)]

mod background;
mod bars;
mod border;
mod broken;
mod columns;
mod control;
mod corners;
mod decoration;
mod filter;
mod filter_element;
mod glyphs;
mod gradient;
mod image;
mod line;
mod marks;
mod outline;
mod paint;
mod parts;
mod planes;
mod reach;
mod scrolls;
mod selected;
mod server;
mod shadow;
mod style;
pub mod svg;
mod swatches;
mod table;
mod through;

pub use bars::{OwnBars, Seen, Thumb, colors as bar_colors};
pub use paint::{Canvases, Changing, Filled, Hole, Moving, NEAR, Page, Painted, Painter};
pub use parts::Parts;
pub use scrolls::{Area, Scrolls};
pub use selected::{Caret, Chosen, Highlight, Place, Selected};
pub use style::color;
