//! Lists and times relative to now: UTS #35 Part 2 §8 List Patterns, and Part 4 §3.5 Calendar Fields, as ICU applies them.

use crate::data::Locale;
use crate::decimal::Number;
use crate::number::{NumberFormat, Part, filled, part};

/// ECMA-402 §13.5.2 CreatePartsFromList ( listFormat, list ): what stands between the elements is a literal. The kind is that of
/// UTS #35, as `standard-short`.
pub fn list(locale: Locale, kind: &str, elements: &[String]) -> Vec<Part> {
    let say = |place: &str| locale.say(&format!("list/{kind}/{place}"));
    let Some(last) = elements.len().checked_sub(1) else {
        return Vec::new();
    };
    let mut out = vec![part("element", &elements[0][..])];
    for (i, element) in elements.iter().enumerate().skip(1) {
        let pattern = match i {
            1 if last == 1 => say("2"),
            1 => say("start"),
            i if i == last => say("end"),
            _ => say("middle"),
        };
        let pattern = match i == last {
            true => before(locale, pattern, element),
            false => pattern.to_owned(),
        };
        let mut own = Some(std::mem::take(&mut out));
        out = filled(&pattern, |place| match place {
            0 => own.take().unwrap_or_default(),
            _ => vec![part("element", &element[..])],
        });
    }
    out
}

/// The last pattern before a word that changes the one for "and" or "or": ICU's `ListFormatter`, createPatternHandler.
fn before(locale: Locale, pattern: &str, next: &str) -> String {
    let next = next.to_lowercase();
    let language = locale.tag().split('-').next().unwrap_or("");
    let begins = |all: &[&str]| all.iter().any(|with| next.starts_with(with));
    match language {
        // "e" before the sound of i but not before a diphthong.
        "es" if begins(&["i", "hi"]) && !begins(&["hia", "hie"]) => {
            pattern.replace("{0} y {1}", "{0} e {1}")
        }
        "es" => {
            // Eight, and eleven with what it begins, are said with an o.
            let is_eleven = next == "11" || next.starts_with("11 ");
            match begins(&["o", "ho", "8"]) || is_eleven {
                true => pattern.replace("{0} o {1}", "{0} u {1}"),
                false => pattern.to_owned(),
            }
        }
        "he" | "iw" => {
            let is_hebrew = next
                .chars()
                .next()
                .is_some_and(|c| matches!(c, '\u{591}'..='\u{5F4}' | '\u{FB1D}'..='\u{FB4F}'));
            match is_hebrew {
                true => pattern.to_owned(),
                false => pattern.replace("\u{5D5}{1}", "\u{5D5}-{1}"),
            }
        }
        _ => pattern.to_owned(),
    }
}

/// The units of ECMA-402 §18.5.1 SingularRelativeTimeUnit ( unit ).
pub const UNITS: [&str; 8] = [
    "second", "minute", "hour", "day", "week", "month", "quarter", "year",
];

/// ECMA-402 §18.5.2 PartitionRelativeTimePattern ( relativeTimeFormat, value, unit ): the parts, and of each whether it is of the number.
/// The style is empty for the long one, or `-short` or `-narrow`; `is_auto` asks for words as "tomorrow".
pub fn relative(
    numbers: &NumberFormat,
    style: &str,
    is_auto: bool,
    value: &Number,
    unit: &str,
) -> Vec<(Part, bool)> {
    let field = format!("field/{unit}{style}");
    let locale = numbers.locale;
    let (is_past, mut size) = match value {
        Number::Finite(value) => (value.is_negative, value.clone()),
        _ => unreachable!("the caller refuses what is not finite"),
    };
    if is_auto {
        let (whole, fraction) = size.split();
        let sign = if is_past && !size.is_zero() { "-" } else { "" };
        let word = locale
            .text(&format!("{field}/{sign}{whole}"))
            .filter(|_| fraction.is_empty());
        if let Some(word) = word {
            return vec![(part("literal", word), false)];
        }
    }
    size.is_negative = false;
    let size = Number::Finite(size);
    let direction = if is_past { "past" } else { "future" };
    let form = numbers.form(&size, false);
    let pattern = locale.text(&format!("{field}/{direction}/{form}"));
    let pattern = pattern.unwrap_or_else(|| locale.say(&format!("{field}/{direction}/other")));
    let Some((before, behind)) = pattern.split_once("{0}") else {
        return vec![(part("literal", pattern), false)];
    };
    let literal = |text: &str| (!text.is_empty()).then(|| (part("literal", text), false));
    let mut out: Vec<_> = literal(before).into_iter().collect();
    out.extend(numbers.parts(&size).into_iter().map(|part| (part, true)));
    out.extend(literal(behind));
    out
}
