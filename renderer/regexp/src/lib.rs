//! ECMAScript's regular expressions, ECMA-262 §22.2.1 Patterns with Annex B.1.2 Regular Expressions Patterns.
//!
//! A pattern and its flags are content and no path state: whoever holds the two reads the program out of the store, or makes
//! it with a [`Compiler`] and charges what that charged. The charge follows from the pattern and the flags alone, so a path
//! that finds the program is charged the same.
#![forbid(unsafe_code)]

mod error;
mod flags;
mod syntax;
#[expect(
    dead_code,
    reason = "the program's instructions are made from the tree, which is the next diff"
)]
mod tree;

pub use error::{Reason, SyntaxError};
pub use flags::Flags;
pub use syntax::{Compiler, Step};

use renderer_base::Text;

/// What a pattern and its flags compile to.
///
/// Named residual. Not covered: the pattern's instructions, so nothing can be matched yet. Next diff builds: the compiler from
/// the tree and the matcher. Absence shows as: a program that has no way to run.
#[derive(Debug, PartialEq, Eq)]
pub struct Program {
    pub flags: Flags,
    /// The capturing groups, the whole match not among them.
    pub groups: u32,
    /// The named groups in the pattern's order, each with its number from 1 on. Groups of one name stand in different
    /// alternatives.
    pub names: Box<[(Text, u32)]>,
}
