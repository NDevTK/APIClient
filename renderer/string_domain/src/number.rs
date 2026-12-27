//! The number a string converts to, ECMA-262 §7.1.4.1 ToNumber Applied to the String Type, asked to lie in an interval: an
//! automaton over the ways a person writes one.
//!
//! It holds the empty string, which is 0, decimals of at most [`DIGITS`] digits, and texts that begin with a small letter,
//! which are NaN. Two such decimals are the same double only where they are the same number, and lie as the doubles do, so
//! comparing the digits compares the values. The other spellings (white space, exponents, hexadecimal, `Infinity`) are left
//! out: the search finds no text of theirs, and what it does not find is no proof.

use crate::test::State;
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

/// Every decimal of so many digits has a double of its own (IEEE 754 binary64).
const DIGITS: u32 = 15;

/// The numbers from `low` to `high`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Interval {
    pub low: f64,
    pub high: f64,
    /// Whether the ends belong to it.
    pub low_in: bool,
    pub high_in: bool,
}

impl Hash for Interval {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // The two zeros are equal.
        let bits = |end: f64| (end + 0.0).to_bits();
        (bits(self.low), bits(self.high), self.low_in, self.high_in).hash(state);
    }
}

/// The digits of a finite bound's magnitude: before the point, without leading zeros, and behind it.
#[derive(Debug)]
struct Bound {
    whole: Box<[u8]>,
    part: Box<[u8]>,
}

impl Bound {
    /// `None` for an infinite one, which every decimal lies on one side of.
    fn new(value: f64) -> Option<Bound> {
        assert!(!value.is_nan(), "an interval ends at a number");
        // Rust writes the shortest decimal that is read back as the same double, and no exponent.
        let text = value.is_finite().then(|| format!("{}", value.abs()))?;
        let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
        let digits = |text: &str| text.bytes().map(|b| b - b'0').collect();
        Some(Bound {
            whole: digits(whole.trim_start_matches('0')),
            part: digits(part),
        })
    }
}

/// How a magnitude's digits so far lie to a bound's in the same places, two bits a bound.
const LESS: u32 = 0;
const SAME: u32 = 1;
const MORE: u32 = 2;
const BOTH_SAME: u32 = SAME | SAME << 2;

#[derive(Debug)]
pub(crate) struct Number {
    interval: Interval,
    nan: bool,
    bounds: [Option<Bound>; 2],
}

/// A state's first number: what was read last, whether a minus and a digit but 0 were, and from bit 5 on how many digits.
const EMPTY: u32 = 0;
const SIGN: u32 = 1;
const ZERO: u32 = 2;
const WHOLE: u32 = 3;
const POINT: u32 = 4;
const PART: u32 = 5;
const NAN: u32 = 6;
const OUTSIDE: u32 = 7;
const NEGATIVE: u32 = 8;
const NONZERO: u32 = 16;

impl Number {
    pub fn new(interval: Interval, nan: bool) -> Number {
        let bounds = [Bound::new(interval.low), Bound::new(interval.high)];
        Number {
            interval,
            nan,
            bounds,
        }
    }

    pub fn begin() -> State {
        (EMPTY, BOTH_SAME)
    }

    /// The second number is how the digits lie to the bounds, and from bit 4 on how many stand on this side of the point,
    /// leading zeros aside.
    pub fn step(&self, (first, second): State, unit: u16) -> State {
        let (phase, flags, digits) = (first & 7, first & (NEGATIVE | NONZERO), first >> 5);
        let c = u8::try_from(unit).unwrap_or(0);
        let next = match (phase, c) {
            (NAN, _) | (EMPTY, b'a'..=b'z') => return (NAN, 0),
            (EMPTY, b'-') => return (SIGN | NEGATIVE, second),
            (EMPTY | SIGN, b'0') => ZERO,
            (EMPTY | SIGN, b'1'..=b'9') | (WHOLE, b'0'..=b'9') => WHOLE,
            (ZERO | WHOLE, b'.') => return (POINT | flags | digits << 5, self.at_point(second)),
            (POINT | PART, b'0'..=b'9') => PART,
            _ => return (OUTSIDE, 0),
        };
        if digits == DIGITS {
            return (OUTSIDE, 0);
        }
        let digit = c - b'0';
        let first = next | flags | if digit > 0 { NONZERO } else { 0 } | (digits + 1) << 5;
        if next == ZERO {
            return (first, second);
        }
        let place = second >> 4;
        let lies = self.bounds.iter().enumerate().fold(0, |lies, (i, bound)| {
            let so_far = second >> (2 * i) & 3;
            let theirs = bound.as_ref().and_then(|bound| {
                let digits = if next == WHOLE {
                    &bound.whole
                } else {
                    &bound.part
                };
                digits.get(place as usize).copied()
            });
            let lie = match digit.cmp(&theirs.unwrap_or(0)) {
                _ if so_far != SAME => so_far,
                Ordering::Less => LESS,
                Ordering::Equal => SAME,
                Ordering::Greater => MORE,
            };
            lies | lie << (2 * i)
        });
        (first, lies | (place + 1) << 4)
    }

    /// The whole part has ended: a longer one is more, a shorter one less.
    fn at_point(&self, second: u32) -> u32 {
        let length = (second >> 4) as usize;
        self.bounds.iter().enumerate().fold(0, |lies, (i, bound)| {
            let whole = bound.as_ref().map_or(0, |bound| bound.whole.len());
            let lie = match length.cmp(&whole) {
                Ordering::Less => LESS,
                Ordering::Equal => second >> (2 * i) & 3,
                Ordering::Greater => MORE,
            };
            lies | lie << (2 * i)
        })
    }

    /// Whether the text that ends here is a number of the interval; `None` for one of another form.
    pub fn answer(&self, (first, second): State) -> Option<bool> {
        let (lies, place) = match first & 7 {
            NAN => return Some(self.nan),
            SIGN | POINT | OUTSIDE => return None,
            PART => (second, (second >> 4) as usize),
            _ => (self.at_point(second), 0),
        };
        // -0 is 0 to every comparison.
        let negative = first & NEGATIVE != 0 && first & NONZERO != 0;
        let order = |i: usize, value: f64| {
            let Some(bound) = &self.bounds[i] else {
                return if value > 0.0 {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
            };
            // The bound's digits past the text's last count too.
            let more = bound.part.iter().skip(place).any(|&digit| digit > 0);
            let magnitude = match lies >> (2 * i) & 3 {
                LESS => Ordering::Less,
                SAME if more => Ordering::Less,
                SAME => Ordering::Equal,
                _ => Ordering::Greater,
            };
            match (negative, value < 0.0) {
                (false, false) => magnitude,
                (true, true) => magnitude.reverse(),
                (false, true) => Ordering::Greater,
                (true, false) => Ordering::Less,
            }
        };
        let (low, high) = (order(0, self.interval.low), order(1, self.interval.high));
        let above = low == Ordering::Greater || low == Ordering::Equal && self.interval.low_in;
        Some(above && (high == Ordering::Less || high == Ordering::Equal && self.interval.high_in))
    }

    /// Whether no text that goes on from here has the form.
    pub fn is_outside((first, _): State) -> bool {
        first & 7 == OUTSIDE
    }
}
