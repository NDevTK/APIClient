//! The string domain of the solver: a string question about an unknown is answered by proposing a text for each answer, which
//! the page's own operation then runs on.
//!
//! A path's questions about one string are tests, each with the answer it took. Every test is an automaton over a text's units,
//! and a search through all of them at once finds a text of the fewest characters that has every answer, or proves that there
//! is none. The set of tests is content: who asks for the same set reads the same answer, and is charged the same. A test no
//! automaton can hold, one of a back reference, counts as any text in both its answers, so "no text" stays a proof.
//!
//! Where the text sought is a part of the string a question was about, or that string is a part of it, the stages between the
//! two say which ([`Question::stages`]): what stands around it, between which places a cut lies, counted
//! from an end or by the units that part the text, and which group of a match it is.
#![forbid(unsafe_code)]

mod alphabet;
mod capture;
mod number;
mod pattern;
mod search;
mod stage;
mod test;

pub use alphabet::Alphabet;
pub use capture::Capture;
pub use number::Interval;
pub use search::{Answer, Question, Search};
pub use stage::{Cut, Split, Stage, is_counted};
pub use test::{Place, Test};
