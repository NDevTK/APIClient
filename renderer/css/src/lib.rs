//! CSS. A sheet's text is a content of the store: what is made of it follows from it alone, holds no copy of it, and names its
//! places, so that who loaded it can tell where a value came from.
#![forbid(unsafe_code)]

pub mod parser;
pub mod token;
pub mod tokenizer;
pub mod unit;
