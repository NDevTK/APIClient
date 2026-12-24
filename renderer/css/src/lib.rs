//! CSS. A sheet's text is a content of the store: what is made of it follows from it alone, holds no copy of it, and names its
//! places, so that who loaded it can tell where a value came from.
#![forbid(unsafe_code)]

pub mod an_plus_b;
pub mod block;
pub mod browser_sheet;
pub mod calc;
pub mod cascade;
pub mod color;
pub mod color_space;
pub mod compute;
pub mod condition;
pub mod declaration;
pub mod easing;
pub mod forms;
pub mod grammar;
pub mod hints;
mod invalidation;
pub mod keywords;
pub mod matching;
pub mod media;
pub mod memo;
pub mod numeric;
pub mod parser;
pub mod properties;
pub mod pseudo;
pub mod reader;
mod recalc;
pub mod registered;
pub mod resolved;
pub mod resolver;
pub mod rules;
pub mod selector;
pub mod selector_parser;
pub mod serialize;
pub mod sheet;
pub mod shorthand_text;
pub mod style;
pub mod styles;
pub mod supports;
pub mod svg_path;
pub mod token;
pub mod tokenizer;
pub mod types;
pub mod unit;
pub mod value;
pub mod value_text;
pub mod variables;
