//! CSS. A sheet's text is a content of the store: what is made of it follows from it alone, holds no copy of it, and names its
//! places, so that who loaded it can tell where a value came from.
#![forbid(unsafe_code)]

pub mod an_plus_b;
pub mod block;
pub mod calc;
pub mod color;
pub mod condition;
pub mod declaration;
pub mod easing;
pub mod grammar;
pub mod keywords;
pub mod matching;
pub mod media;
pub mod memo;
pub mod numeric;
pub mod parser;
pub mod properties;
pub mod pseudo;
pub mod reader;
pub mod rules;
pub mod selector;
pub mod selector_parser;
pub mod serialize;
pub mod sheet;
pub mod shorthand_text;
pub mod supports;
pub mod svg_path;
pub mod token;
pub mod tokenizer;
pub mod types;
pub mod unit;
pub mod value;
pub mod value_text;
