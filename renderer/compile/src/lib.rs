//! ECMA-262 source text to compiled code: a lexer, a parser and a compiler whose result is a content of the store.
#![forbid(unsafe_code)]

pub mod compiler;
pub mod lexer;
mod names;
pub mod parser;
pub mod tree;
