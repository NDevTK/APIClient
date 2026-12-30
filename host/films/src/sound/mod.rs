//! The sound of the films of a page: decoded, brought to one pace, and mixed ahead of the page's clock into the memory that the zone hears it from.

mod mixer;
mod stretcher;
mod track;

pub use mixer::{Heard, mixes};

use sound::Pair;
