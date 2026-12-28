//! From styles to places: boxes from the tree and its styles, and fragments from boxes (docs/renderer-design.md §15).
#![forbid(unsafe_code)]

mod apart;
mod away;
mod breaks;
pub mod caret;
pub mod caret_flow;
pub mod caret_steps;
pub mod columns;
mod counters;
pub mod drawing;
pub mod ellipsis;
mod features;
pub mod fields;
mod fieldset;
mod flex;
pub mod floats;
pub mod flow;
mod form;
pub mod fragment;
pub mod grid;
pub mod hit;
pub mod justify;
pub mod lines;
pub mod lists;
pub mod order;
pub mod outline;
pub mod place;
pub mod scrolls;
pub mod shape;
pub mod stacking;
pub mod stops;
pub mod store;
pub mod style;
pub mod table;
pub mod tree;
pub mod unit;
pub mod visual;
