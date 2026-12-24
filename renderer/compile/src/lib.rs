//! ECMA-262 source text to compiled code: a lexer, a parser and a compiler whose result is a content of the store.
#![forbid(unsafe_code)]

mod around;
pub mod compiler;
mod emit;
pub mod lexer;
mod names;
pub mod parser;
mod plan;
