//! css-text-3 §5 Line Breaking: where a line of text may end.
//!
//! Residual. Not covered: `line-break`, and languages whose words stand without spaces, which are cut nowhere. The next diffs build: the
//! classes that `strict` and `loose` move; and a dictionary for Thai, Lao, Khmer and Burmese. Absence shows as: a Thai paragraph that
//! is one line.

use crate::stops::TAB;
use crate::style::{Collapse, TextStyle};
use crate::tree::{Inline, Item, OBJECT};
use unicode::line_break;

/// For each unit whether a line may end before it, and once more for the end of the text.
pub fn opportunities(inline: &Inline) -> Vec<bool> {
    let units = &inline.units;
    let mut may_end = vec![false; units.len() + 1];
    may_end[units.len()] = true;
    let is_plain = units.iter().all(|unit| *unit < 0x7F);
    let standard = if is_plain {
        Vec::new()
    } else {
        standard(units)
    };
    // Between two texts, and at a box, the style of what stands first decides.
    let mut last: Option<&TextStyle> = None;
    for item in &inline.items {
        let (range, style) = match item {
            Item::Text(start, end, style) => (*start as usize..*end as usize, style),
            _ => continue,
        };
        for (at, may_end) in range.clone().zip(&mut may_end[range.clone()]) {
            let own = if at == range.start {
                last.unwrap_or(style)
            } else {
                style
            };
            *may_end = at > 0 && own.wraps && between(units, at, (own, style), &standard);
        }
        last = Some(style);
    }
    for (at, unit) in units.iter().enumerate().skip(1) {
        if *unit == OBJECT {
            may_end[at] = last.is_none_or(|style| style.wraps) && standard[at];
        }
    }
    may_end
}

/// The same by UAX #14, for each unit.
fn standard(units: &[u16]) -> Vec<bool> {
    let mut text = Vec::with_capacity(units.len());
    for c in char::decode_utf16(units.iter().copied()) {
        text.push(c.map_or(0xFFFD, u32::from));
    }
    let mut all = Vec::with_capacity(units.len());
    for (may_end, c) in line_break::opportunities(&text).into_iter().zip(&text) {
        all.push(may_end);
        if *c >= 0x1_0000 {
            all.push(false);
        }
    }
    all
}

/// Whether a line may end between the unit at `at` and the one before it, by the styles of that one and of this.
fn between(
    units: &[u16],
    at: usize,
    (own, style): (&TextStyle, &TextStyle),
    standard: &[bool],
) -> bool {
    let (before, behind) = (units[at - 1], units[at]);
    if before == 0xAD && !own.is_hyphened {
        return false;
    }
    let is_blank = |unit: u16| matches!(unit, 0x20 | TAB);
    if is_blank(behind) {
        return is_blank(before) && style.collapse == Collapse::BreakSpaces;
    }
    if is_blank(before) && behind < 0x7F {
        return true;
    }
    let is_text = |unit: u16| char::from_u32(unit.into()).is_none_or(char::is_alphanumeric);
    let by_rule = match (u8::try_from(before), u8::try_from(behind)) {
        (Ok(a @ 0x21..0x7F), Ok(b @ 0x21..0x7F)) => {
            let first = at
                .checked_sub(2)
                .and_then(|at| u8::try_from(units[at]).ok());
            plain(first, a, b)
        }
        _ => standard.get(at).copied().unwrap_or(false),
    };
    match style.word_break {
        "break-all" => {
            by_rule || is_text(before) && is_text(behind) && !(0xDC00..0xE000).contains(&behind)
        }
        "keep-all" => by_rule && !(is_text(before) && is_text(behind)),
        _ => by_rule,
    }
}

/// Between two characters of ASCII Chrome 159 goes by a table of its own: every pair was asked, behind a letter, a digit and nothing.
fn plain(first: Option<u8>, a: u8, b: u8) -> bool {
    match a {
        b'-' if b.is_ascii_digit() => first.is_some_and(|first| first.is_ascii_alphanumeric()),
        b'-' => !b"!$),./:;?]}".contains(&b),
        b'?' => !b"!\"'),./:;?]}".contains(&b),
        _ => b"(<[{".contains(&b) && b"!\"#%&)*+,.:;=>\\]|}~".contains(&a),
    }
}
