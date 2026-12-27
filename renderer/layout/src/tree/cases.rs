//! css-text-3 §2.1 Case Transforms: the `text-transform` property.
//!
//! Residual. Not covered: the cases of a language, as a Turkish `i` and a Dutch `ij` have them; `math-auto`; and the text of an inline block that
//! a letter follows, which Chrome 159 has begin no word. The next diffs build: the language of an element with its style; and the last
//! letter of a box with what is kept of it. Absence shows as: a heading in capitals whose dots are missing in Turkish.

use unicode::character::{Category, category};
use unicode::segment::{Kind, Segment};
use unicode::texts::{lowercase, titlecase, uppercase};

/// A text as the first word of `text-transform` has it. `before`: what stands before it in the lines, by which it begins within a word or not.
pub fn transformed(units: &[u16], to: Option<&str>, before: u16) -> Vec<u16> {
    let mut out = Vec::with_capacity(units.len());
    each(units, to, before, &mut |_, own| {
        out.extend_from_slice(own);
    });
    out
}

/// Tells of each character how many units it has, and those that it becomes.
pub(super) fn each(
    units: &[u16],
    to: Option<&str>,
    before: u16,
    put: &mut dyn FnMut(usize, &[u16]),
) {
    type Case = fn(u32) -> Option<&'static [u32]>;
    let same: Case = |_| None;
    let (case, heads) = match to {
        Some("uppercase") => (uppercase as Case, Vec::new()),
        Some("lowercase") => (lowercase as Case, Vec::new()),
        Some("capitalize") => (same, heads(units, before)),
        _ => (same, Vec::new()),
    };
    let mut heads = heads.into_iter().peekable();
    let (mut at, mut own) = (0, Vec::new());
    for c in char::decode_utf16(units.iter().copied()) {
        let c = match c {
            Ok(c) => c,
            Err(half) => {
                put(1, &[half.unpaired_surrogate()]);
                at += 1;
                continue;
            }
        };
        let case = match heads.next_if_eq(&at) {
            Some(_) => titlecase,
            None => case,
        };
        own.clear();
        for c in case(c.into()).unwrap_or(&[c.into()]) {
            let c = char::from_u32(*c).expect("a case of a character is one");
            own.extend_from_slice(c.encode_utf16(&mut [0; 2]));
        }
        put(c.len_utf16(), &own);
        at += c.len_utf16();
    }
}

/// Where the first letter of each word is, the words as ICU parts them: the first character that is a letter, a number or a symbol, as in
/// Chrome 159. A word that begins before the text has none in it.
fn heads(units: &[u16], before: u16) -> Vec<usize> {
    let all: Vec<u16> = std::iter::once(before)
        .chain(units.iter().copied())
        .collect();
    let (mut heads, mut start) = (Vec::new(), 0);
    while start < all.len() {
        let mut word = Segment::new(Kind::Word, false);
        let mut first = None;
        let mut end = None;
        for c in char::decode_utf16(all[start..].iter().copied()) {
            let c = c.map_or_else(|half| half.unpaired_surrogate().into(), u32::from);
            let at = start + word.units() as usize;
            // Between two characters of a dictionary's words it takes each for one: none of them has cases.
            end = match word.push(c) {
                Ok(end) => end,
                Err(_) => Some(word.end()),
            };
            if end.is_some() {
                break;
            }
            if first.is_none() && is_head(c) {
                first = Some(at);
            }
        }
        let end = start + end.unwrap_or(word.end()) as usize;
        heads.extend(first.filter(|at| (1..end).contains(at)).map(|at| at - 1));
        start = end;
    }
    heads
}

fn is_head(c: u32) -> bool {
    use Category::*;
    matches!(
        category(c),
        Lu | Ll | Lt | Lm | Lo | Nd | Nl | No | Sm | Sc | Sk | So | Co
    )
}
