//! UTS #35 Part 3 §5 Language Plural Rules: the form of a number that its written digits ask for.

use crate::data::{ALL, Locale};

/// §5.1.1 Operands of a number as it is written, after it was rounded.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Operands {
    /// The whole part, of which ICU has the last 18 digits.
    pub i: u64,
    /// How many digits are written behind the point, and how many without the zeros at their end.
    pub v: u32,
    pub w: u32,
    /// Those digits as a number, and without the zeros at their end.
    pub f: u64,
    pub t: u64,
    /// The power of ten that a compact form leaves out.
    pub e: u32,
}

const FORMS: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

impl Operands {
    /// Of the digits before the point and behind it.
    pub fn of(whole: &str, fraction: &str, e: u32) -> Operands {
        let number = |digits: &str| {
            digits[digits.len().saturating_sub(18)..]
                .parse()
                .unwrap_or(0)
        };
        let short = fraction.trim_end_matches('0');
        Operands {
            i: number(whole),
            v: fraction.len() as u32,
            w: short.len() as u32,
            f: number(fraction),
            t: number(short),
            e,
        }
    }

    /// The value of an operand, or none where it is no whole number.
    fn get(&self, name: &str) -> Option<u64> {
        match name {
            "n" => (self.t == 0).then_some(self.i),
            "i" => Some(self.i),
            "v" => Some(self.v.into()),
            "w" => Some(self.w.into()),
            "f" => Some(self.f),
            "t" => Some(self.t),
            "e" | "c" => Some(self.e.into()),
            _ => panic!("no operand is called {name}"),
        }
    }

    /// One relation: `n % 10 = 3..4,9`.
    fn holds(&self, relation: &str) -> bool {
        let (left, right, is_equal) = match relation.split_once("!=") {
            Some((left, right)) => (left, right, false),
            None => {
                let (left, right) = relation.split_once('=').expect("a relation");
                (left, right, true)
            }
        };
        let (name, by) = match left.split_once('%') {
            Some((name, by)) => (name, by.trim().parse().ok()),
            None => (left, None::<u64>),
        };
        let value = self.get(name.trim());
        let value = value.map(|value| by.map_or(value, |by| value % by));
        let is_in = |range: &str| {
            let (from, to) = range.split_once("..").unwrap_or((range, range));
            let number = |text: &str| text.trim().parse::<u64>().expect("a number");
            value.is_some_and(|value| (number(from)..=number(to)).contains(&value))
        };
        right.split(',').any(is_in) == is_equal
    }
}

/// The rules of a language by the longest part of the locale's tag that has any.
fn rules(kind: &str, locale: Locale) -> &'static str {
    let mut tag = locale.tag();
    loop {
        if let Some(rules) = ALL.text(&format!("{kind}/{tag}")) {
            return rules;
        }
        match tag.rfind('-') {
            Some(end) => tag = &tag[..end],
            None => return "",
        }
    }
}

fn kind(is_ordinal: bool) -> &'static str {
    if is_ordinal { "ordinal" } else { "cardinal" }
}

/// The form's name: `other` where no rule holds.
pub fn form(locale: Locale, is_ordinal: bool, of: Operands) -> &'static str {
    for rule in rules(kind(is_ordinal), locale)
        .split("; ")
        .filter(|rule| !rule.is_empty())
    {
        let (name, condition) = rule.split_once(": ").expect("a rule has a name");
        let is_met = |all: &str| all.split(" and ").all(|relation| of.holds(relation));
        if condition.split(" or ").any(is_met) {
            return name;
        }
    }
    "other"
}

/// All that the language has, in CLDR's order.
pub fn forms(locale: Locale, is_ordinal: bool) -> Vec<&'static str> {
    let rules = rules(kind(is_ordinal), locale);
    let has = |name: &&str| {
        *name == "other"
            || rules
                .split("; ")
                .any(|rule| rule.split(": ").next() == Some(*name))
    };
    FORMS.into_iter().filter(has).collect()
}

/// §5.1.4 Plural Ranges: the form of a range by those of its ends.
pub fn of_range(locale: Locale, start: &str, end: &'static str) -> &'static str {
    let language = locale.tag().split('-').next().expect("a first");
    ALL.text(&format!("range/{language}/{start}/{end}"))
        .unwrap_or(end)
}
