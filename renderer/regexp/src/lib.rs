//! ECMAScript's regular expressions, ECMA-262 §22.2.1 Patterns with Annex B.1.2 Regular Expressions Patterns.
//!
//! A pattern and its flags are content and no path state: whoever holds the two reads the program out of the store, or makes
//! it with a [`Compiler`] and charges what that charged. The charge follows from the pattern and the flags alone, so a path
//! that finds the program is charged the same.
#![forbid(unsafe_code)]

mod class;
mod compiler;
mod emit;
mod error;
mod flags;
mod groups;
mod matcher;
mod program;
mod set;
mod syntax;
mod tree;

pub use compiler::{Checker, Compiler, Step};
pub use error::{Reason, SyntaxError};
pub use flags::Flags;
pub use matcher::{Match, Matcher, Outcome, PARTS, Space};
pub use program::{Instruction, Program};
pub use set::Set;
