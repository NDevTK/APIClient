//! Durations as text: ECMA-402 §13.5 Abstract Operations for DurationFormat Objects.

use crate::data::Locale;
use crate::decimal::{Mode, Number};
use crate::list::list;
use crate::number::{
    Digits, Grouping, Notation, NumberFormat, Part, Priority, Sign, Style, Width, part,
};

/// The units of Table 24, whose plurals name the options.
pub const UNITS: [&str; 10] = [
    "year",
    "month",
    "week",
    "day",
    "hour",
    "minute",
    "second",
    "millisecond",
    "microsecond",
    "nanosecond",
];
const HOUR: usize = 4;
const MINUTE: usize = 5;
const SECOND: usize = 6;

/// §13.5.6.1 Duration Unit Options Records. A unit below the second that is a number is what the standard calls fractional.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UnitStyle {
    Named(Width),
    Numeric,
    TwoDigit,
}

/// §13.4 Properties of Intl.DurationFormat Instances.
#[derive(Clone, PartialEq, Debug)]
pub struct DurationFormat {
    pub locale: Locale,
    pub system: String,
    pub width: Width,
    /// The style of each unit, and whether it is there where it is zero.
    pub units: [(UnitStyle, bool); 10],
    pub fraction: Option<u32>,
}

/// A piece, and of which unit it is.
pub type Piece = (Part, Option<&'static str>);

impl DurationFormat {
    /// How many of a unit there are, the units below it that are its fraction with it, times ten to the power that comes second.
    fn count(&self, of: &[f64; 10], unit: usize) -> (i128, usize) {
        let has_fraction =
            (SECOND..9).contains(&unit) && self.units[unit + 1].0 == UnitStyle::Numeric;
        if !has_fraction {
            return (of[unit].abs() as i128, 0);
        }
        let all = of[unit..]
            .iter()
            .fold(0, |all, of| all * 1000 + of.abs() as i128);
        (all, 3 * (9 - unit))
    }

    fn number(
        &self,
        (count, power): (i128, usize),
        style: Style,
        two: bool,
        is_negative: bool,
    ) -> Vec<Part> {
        let scale = 10_i128.pow(power as u32);
        let sign = if is_negative { "-" } else { "" };
        let text = format!("{sign}{}.{:0power$}", count / scale, count % scale);
        let fraction = match (power, self.fraction) {
            (0, _) => (0, 0),
            (_, None) => (0, 9),
            (_, Some(digits)) => (digits, digits),
        };
        let numbers = NumberFormat {
            locale: self.locale,
            system: self.system.clone(),
            grouping: if style == Style::Decimal {
                Grouping::Never
            } else {
                Grouping::Auto
            },
            style,
            digits: Digits {
                least_whole: if two { 2 } else { 1 },
                fraction: Some(fraction),
                significant: None,
                priority: Priority::Auto,
                increment: 1,
                mode: Mode::Trunc,
                strips: false,
            },
            notation: Notation::Standard,
            sign: Sign::Auto,
        };
        numbers.parts(&Number::parse(&text))
    }

    /// The text between the hours, the minutes and the seconds of a clock.
    fn separator(&self, unit: usize) -> &'static str {
        let pattern = self.locale.say("unit/hms");
        let (from, to) = if unit == MINUTE {
            ('h', 'm')
        } else {
            ('m', 's')
        };
        let from = pattern.rfind(from).expect("a clock has all three") + 1;
        let to = pattern.find(to).expect("a clock has all three");
        &pattern[from..to]
    }

    /// §13.5.15 PartitionDurationFormatPattern ( durationFormat, duration ), from the years to the nanoseconds.
    pub fn parts(&self, of: &[f64; 10]) -> Vec<Piece> {
        let mut is_negative = of.iter().any(|of| *of < 0.0);
        let mut all: Vec<Vec<Piece>> = Vec::new();
        for unit in 0..UNITS.len() {
            let (style, is_always) = self.units[unit];
            let UnitStyle::Named(width) = style else {
                self.clock(of, unit, is_negative, &mut all);
                break;
            };
            let count = self.count(of, unit);
            if is_always || count.0 != 0 {
                let style = Style::Unit {
                    unit: UNITS[unit].to_owned(),
                    width,
                };
                let parts = self.number(count, style, false, is_negative);
                is_negative = false;
                all.push(
                    parts
                        .into_iter()
                        .map(|part| (part, Some(UNITS[unit])))
                        .collect(),
                );
            }
            if count.1 != 0 {
                break;
            }
        }
        self.listed(all)
    }

    /// §13.5.12 FormatNumericUnits ( durationFormat, duration, firstNumericUnit, signDisplayed ). Chrome 159 puts the seconds, and minutes of
    /// two digits, behind the unit before them as on a clock even where that one is written with its name: `2 min:3`.
    fn clock(
        &self,
        of: &[f64; 10],
        first: usize,
        mut is_negative: bool,
        all: &mut Vec<Vec<Piece>>,
    ) {
        let counts = [HOUR, MINUTE, SECOND].map(|unit| self.count(of, unit));
        let is_there =
            |unit: usize| unit >= first && (counts[unit - HOUR].0 != 0 || self.units[unit].1);
        let (has_hour, has_second) = (is_there(HOUR), is_there(SECOND));
        let has_minute = is_there(MINUTE) || first == HOUR && has_hour && has_second;
        for (unit, is_there) in [(HOUR, has_hour), (MINUTE, has_minute), (SECOND, has_second)] {
            if !is_there {
                continue;
            }
            let two = self.units[unit].0 == UnitStyle::TwoDigit;
            let parts = self.number(counts[unit - HOUR], Style::Decimal, two, is_negative);
            is_negative = false;
            let parts = parts.into_iter().map(|part| (part, Some(UNITS[unit])));
            let is_behind = unit == SECOND || unit == MINUTE && two;
            match all.last_mut().filter(|_| is_behind) {
                Some(last) => {
                    last.push((part("literal", self.separator(unit)), None));
                    last.extend(parts);
                }
                None => all.push(parts.collect()),
            }
        }
    }

    /// §13.5.14 ListFormatParts ( durationFormat, partitionedPartsList ).
    fn listed(&self, all: Vec<Vec<Piece>>) -> Vec<Piece> {
        let kind = match self.width {
            Width::Long => "unit",
            Width::Short => "unit-short",
            Width::Narrow => "unit-narrow",
        };
        let texts: Vec<String> = all
            .iter()
            .map(|of| of.iter().map(|(part, _)| &part.text[..]).collect())
            .collect();
        let mut elements = all.into_iter();
        let parts = list(self.locale, kind, &texts).into_iter();
        parts
            .flat_map(|part| match part.kind {
                "element" => elements.next().expect("each is in the list once"),
                _ => vec![(part, None)],
            })
            .collect()
    }
}
