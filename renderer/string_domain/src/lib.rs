//! The string domain of the solver: a string question about an unknown is answered by proposing a text for each answer, which
//! the page's own operation then runs on.
//!
//! A path's questions about one string are tests, each with the answer it took. Every test is an automaton over a text's units,
//! and a search through all of them at once finds a text of the fewest characters that has every answer, or proves that there
//! is none. The set of tests is content: who asks for the same set reads the same answer, and is charged the same. A test no
//! automaton can hold, one of a back reference, counts as any text in both its answers, so "no text" stays a proof.
//!
//! Where a page tests a part of what it read, that part alone is sought, with what stands around it ([`Question::around`]). A
//! text says which of its units came from which units of which unknown, and never by which operation (../../README.md, Where a
//! text came from): what the part would be of another whole is found by running the page on it.
#![forbid(unsafe_code)]

mod alphabet;
mod json;
mod number;
mod pattern;
mod search;
mod test;

pub use alphabet::Alphabet;
pub use number::Interval;
pub use search::{Answer, Question, Search};
pub use test::{Place, Test};
