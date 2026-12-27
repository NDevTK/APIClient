//! The tables that give a code point a sequence of others, and The Unicode Standard §3.13 Default Case Algorithms.

use crate::{Numbers, asked, names};
use std::sync::OnceLock;

/// What each code point of a table becomes; the others stay.
pub(crate) struct Texts {
    from: Box<[u32]>,
    /// Where each one's sequence begins in `to`, and where the last one's ends.
    starts: Box<[u32]>,
    to: Box<[u32]>,
}

impl Texts {
    pub(crate) fn new(at: u32) -> Texts {
        let mut numbers = Numbers(at as usize);
        let count = numbers.next();
        let (mut from, mut starts, mut to) = (Vec::new(), vec![0], Vec::new());
        let mut last = 0;
        for _ in 0..count {
            last += numbers.next();
            from.push(last);
            let length = numbers.next();
            to.extend((0..length).map(|_| numbers.next()));
            starts.push(to.len() as u32);
        }
        Texts {
            from: from.into(),
            starts: starts.into(),
            to: to.into(),
        }
    }

    pub(crate) fn get(&self, code_point: u32) -> Option<&[u32]> {
        let at = self.from.binary_search(&code_point).ok()?;
        let [first, end] = [self.starts[at], self.starts[at + 1]];
        Some(&self.to[first as usize..end as usize])
    }
}

/// toUppercase ( X ): the sequence that a code point becomes, or none where it stays.
pub fn uppercase(code_point: u32) -> Option<&'static [u32]> {
    static UPPER: OnceLock<Texts> = OnceLock::new();
    UPPER
        .get_or_init(|| Texts::new(names::UPPER))
        .get(code_point)
}

/// toTitlecase ( X ), likewise.
pub fn titlecase(code_point: u32) -> Option<&'static [u32]> {
    static TITLE: OnceLock<Texts> = OnceLock::new();
    let own = TITLE.get_or_init(|| Texts::new(names::TITLE));
    own.get(code_point).or_else(|| uppercase(code_point))
}

/// toLowercase ( X ), but for a capital sigma, whose small form is `FINAL_SIGMA` at the end of a word.
pub fn lowercase(code_point: u32) -> Option<&'static [u32]> {
    static LOWER: OnceLock<Texts> = OnceLock::new();
    LOWER
        .get_or_init(|| Texts::new(names::LOWER))
        .get(code_point)
}

pub const SIGMA: u32 = 0x3A3;
pub const FINAL_SIGMA: u32 = 0x3C2;

/// What a code point is to a sigma beside it: Table 3-17, Context Specification for Casing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Beside {
    /// It is passed over.
    Ignored,
    Cased,
    Other,
}

pub fn beside(code_point: u32) -> Beside {
    if asked!("Case_Ignorable").has(code_point) {
        Beside::Ignored
    } else if asked!("Cased").has(code_point) {
        Beside::Cased
    } else {
        Beside::Other
    }
}
