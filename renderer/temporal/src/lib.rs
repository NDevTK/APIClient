//! Temporal (tc39.es/proposal-temporal) without a page: what its objects hold and what is computed of it. The objects themselves are the
//! JavaScript engine's (js/src/builtins/temporal).

pub mod calendar;
pub mod duration;
pub mod iso;
pub mod parse;
pub mod relative;
pub mod round;
pub mod text;
pub mod zone;

/// What a page is told that asks for something there is not: the words of a RangeError or of a TypeError.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wrong {
    Range(&'static str),
    Type(&'static str),
}

pub type Result<T> = std::result::Result<T, Wrong>;

pub(crate) fn range<T>(why: &'static str) -> Result<T> {
    Err(Wrong::Range(why))
}

/// §13.6 GetTemporalOverflowOption: what becomes of a day that a month has not.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Overflow {
    Constrain,
    Reject,
}
