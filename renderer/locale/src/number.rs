//! ECMA-402 §16.5 Abstract Operations for NumberFormat Objects: a number as text in parts, by the patterns of UTS #35 Part 3 as ICU
//! applies them.

use crate::data::{ALL, Locale};
use crate::decimal::{Decimal, Mode, Number};
use crate::plural::{self, Operands};

/// A piece of what is formatted: its type, as formatToParts names it, and its text.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Part {
    pub kind: &'static str,
    pub text: String,
}

pub fn part(kind: &'static str, text: impl Into<String>) -> Part {
    Part {
        kind,
        text: text.into(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Priority {
    Auto,
    More,
    Less,
}

/// ECMA-402 §16.1.3 SetNumberFormatDigitOptions: how a number is rounded and how many digits are written.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Digits {
    pub least_whole: u32,
    /// The least and the most digits behind the point.
    pub fraction: Option<(u32, u32)>,
    pub significant: Option<(u32, u32)>,
    pub priority: Priority,
    pub increment: u32,
    pub mode: Mode,
    /// Whether zeros behind the point go where all are zeros.
    pub strips: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Width {
    Short,
    Long,
    Narrow,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shown {
    Code,
    Symbol,
    NarrowSymbol,
    Name,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Style {
    Decimal,
    Percent,
    Currency {
        code: String,
        shown: Shown,
        is_accounting: bool,
    },
    Unit {
        unit: String,
        width: Width,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Notation {
    Standard,
    Scientific,
    Engineering,
    /// With the width of its words: short or long.
    Compact(Width),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grouping {
    Never,
    Auto,
    Always,
    Min2,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sign {
    Auto,
    Always,
    Never,
    ExceptZero,
    Negative,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NumberFormat {
    pub locale: Locale,
    /// The system of its digits.
    pub system: String,
    pub style: Style,
    pub digits: Digits,
    pub notation: Notation,
    pub grouping: Grouping,
    pub sign: Sign,
}

/// A number that was rounded: its digits before the point and behind it.
struct Rounded {
    is_negative: bool,
    is_zero: bool,
    whole: String,
    fraction: String,
}

impl Digits {
    /// The digits that ICU's `FractionSignificantPrecision` chooses between the two: the finer place, or with `Less` the coarser one, and
    /// the zeros of the same.
    fn by_priority(
        &self,
        number: &Decimal,
        (least, most): (u32, u32),
        significant: (u32, u32),
    ) -> (Decimal, i32, u32) {
        let mut rounded = number.clone();
        let magnitude = number.magnitude();
        let by_fraction = -(most as i32);
        let mut by_digits = magnitude + 1 - significant.1 as i32;
        let is_more = self.priority == Priority::More;
        let place = match is_more {
            true => by_fraction.min(by_digits),
            false => by_fraction.max(by_digits),
        };
        rounded.round(place, 1, self.mode);
        if !rounded.is_zero() && rounded.magnitude() != magnitude && by_fraction == by_digits {
            by_digits += 1;
        }
        let least = match (by_digits <= by_fraction) == is_more {
            true => (significant.0 as i32 - 1 - rounded.magnitude()).max(0) as u32,
            false => least,
        };
        (rounded, place, least)
    }

    /// §16.5.3 FormatNumericToString ( intlObject, x ).
    fn round(&self, number: &Decimal) -> Rounded {
        let by_fraction = |(least, most): (u32, u32)| {
            let mut number = number.clone();
            if self.increment != 1 {
                // ICU has 15 digits of a number before it rounds to an increment.
                number.round(number.magnitude() - 14, 1, Mode::HalfEven);
            }
            number.round(-(most as i32), self.increment, self.mode);
            (number, -(most as i32), least)
        };
        let by_digits = |(least, most): (u32, u32)| {
            let mut rounded = number.clone();
            let place = number.magnitude() + 1 - most as i32;
            rounded.round(place, 1, self.mode);
            let least = (least as i32 - 1 - rounded.magnitude()).max(0);
            (rounded, place, least as u32)
        };
        let (rounded, _, least) = match (self.fraction, self.significant, self.priority) {
            (Some(fraction), Some(significant), Priority::More | Priority::Less) => {
                self.by_priority(number, fraction, significant)
            }
            (_, Some(significant), _) => by_digits(significant),
            (Some(fraction), None, _) => by_fraction(fraction),
            (None, None, _) => unreachable!("one of them is given"),
        };
        let (mut whole, mut fraction) = rounded.split();
        let least = if fraction.is_empty() && self.strips {
            0
        } else {
            least
        };
        while fraction.len() < least as usize {
            fraction.push('0');
        }
        while whole.len() < self.least_whole as usize {
            whole.insert(0, '0');
        }
        Rounded {
            is_negative: rounded.is_negative,
            is_zero: rounded.is_zero(),
            whole,
            fraction,
        }
    }
}

/// Where the number of half a pattern lies: from the first of its characters to the last.
fn core(half: &str) -> std::ops::Range<usize> {
    let is_core = |c: char| matches!(c, '#' | '0' | ',' | '.');
    let mut is_quoted = false;
    let mut range = None::<std::ops::Range<usize>>;
    for (at, c) in half.char_indices() {
        if c == '\'' {
            is_quoted = !is_quoted;
        } else if !is_quoted && is_core(c) {
            range = Some(range.map_or(at, |range| range.start)..at + 1);
        }
    }
    range.expect("a pattern has a number")
}

/// The two halves of a pattern, the second for numbers below zero where it has one.
fn halves(pattern: &str) -> (&str, Option<&str>) {
    match pattern.split_once(';') {
        Some((above, below)) => (above, Some(below)),
        None => (pattern, None),
    }
}

/// How many digits the last group has, and those before it.
fn groups(pattern: &str) -> Option<(usize, usize)> {
    let half = halves(pattern).0;
    let whole = half[core(half)].split('.').next().expect("a first");
    let mut commas = whole.rsplit(',');
    let last = commas.next().expect("a last").len();
    let next = commas.next()?.len();
    Some((
        last,
        if whole.matches(',').count() > 1 {
            next
        } else {
            last
        },
    ))
}

/// The words around a number as parts of `kind`, and the white space between them and the number as literals.
fn worded(text: &str, kind: &'static str) -> Vec<Part> {
    let is_space = |c: char| c.is_whitespace() || matches!(c, '\u{200E}' | '\u{200F}' | '\u{61C}');
    let inner = text.trim_matches(is_space);
    let from = text.find(inner).expect("a part of it");
    let pieces = [
        ("literal", &text[..from]),
        (kind, inner),
        ("literal", &text[from + inner.len()..]),
    ];
    let pieces = pieces.into_iter().filter(|(_, text)| !text.is_empty());
    pieces.map(|(kind, text)| part(kind, text)).collect()
}

/// The parts of a pattern with places: `{0}` and `{1}` give what `of` has for them, and what is between is a literal.
pub fn filled(pattern: &str, mut of: impl FnMut(usize) -> Vec<Part>) -> Vec<Part> {
    let mut out = Vec::new();
    let mut rest = pattern;
    while let Some((text, behind)) = rest.split_once('{') {
        if !text.is_empty() {
            out.push(part("literal", text));
        }
        let (place, behind) = behind.split_once('}').expect("a place ends");
        out.append(&mut of(place.parse().expect("a number of a place")));
        rest = behind;
    }
    if !rest.is_empty() {
        out.push(part("literal", rest));
    }
    out
}

/// Stands around a compact number that is put into another pattern.
const COMPACT: char = '\u{1}';

/// A symbol, and the marks of direction beside it as literals.
fn symbol(kind: &'static str, text: &str) -> Vec<Part> {
    let is_mark = |c: char| matches!(c, '\u{200E}' | '\u{200F}' | '\u{61C}');
    let inner = text.trim_matches(is_mark);
    let from = text.find(inner).expect("a part of it");
    let behind = &text[from + inner.len()..];
    let mut parts = vec![
        part("literal", &text[..from]),
        part(kind, inner),
        part("literal", behind),
    ];
    parts.retain(|part| !part.text.is_empty());
    parts
}

/// The parts without empty ones, and what is a literal in one part.
fn joined(parts: Vec<Part>) -> Vec<Part> {
    let mut all: Vec<Part> = Vec::with_capacity(parts.len());
    for part in parts.into_iter().filter(|part| !part.text.is_empty()) {
        match all.last_mut() {
            Some(last) if last.kind == "literal" && part.kind == "literal" => {
                last.text += &part.text
            }
            _ => all.push(part),
        }
    }
    all
}

/// What a sign is shown as.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shows {
    Nothing,
    Minus,
    Plus,
}

impl NumberFormat {
    fn symbol(&self, name: &str) -> &'static str {
        let own = self.locale.text(&format!("symbol/{}/{name}", self.system));
        own.unwrap_or_else(|| self.locale.say(&format!("symbol/latn/{name}")))
    }

    /// One that amounts of money may have for themselves.
    fn mark(&self, name: &str, of_money: &str) -> &'static str {
        let is_money = matches!(self.style, Style::Currency { .. });
        let of = |system: &str| self.locale.text(&format!("symbol/{system}/{of_money}"));
        let own = is_money.then(|| of(&self.system).or_else(|| of("latn")));
        own.flatten().unwrap_or_else(|| self.symbol(name))
    }

    /// A pattern by its name, of the system or of Latin digits.
    fn pattern(&self, name: &str) -> Option<&'static str> {
        let own = self.locale.text(&format!("number/{}/{name}", self.system));
        own.or_else(|| self.locale.text(&format!("number/latn/{name}")))
    }

    /// The digits of the system in the place of Latin ones.
    fn written(&self, digits: &str) -> String {
        written(&self.system, digits)
    }

    /// §16.5.7 ComputeExponentForMagnitude ( numberFormat, magnitude ).
    fn exponent(&self, magnitude: i32) -> i32 {
        match self.notation {
            Notation::Standard => 0,
            Notation::Scientific => magnitude,
            Notation::Engineering => magnitude.div_euclid(3) * 3,
            Notation::Compact(width) => {
                let Some((pattern, magnitude)) = self.compact(width, magnitude, "other") else {
                    return 0;
                };
                let zeros = halves(pattern).0.matches('0').count() as i32;
                match zeros == 0 || pattern == "0" {
                    true => 0,
                    false => magnitude + 1 - zeros,
                }
            }
        }
    }

    /// The pattern of a compact number of this magnitude, and the magnitude it is made for: the largest that there is, for one that is
    /// larger still.
    fn compact(&self, width: Width, magnitude: i32, form: &str) -> Option<(&'static str, i32)> {
        let place = usize::try_from(magnitude - 3).ok()?;
        let of = |name: &str| {
            let all: Vec<&str> = self.pattern(&format!("{name}/other"))?.split('|').collect();
            let place = place.min(all.iter().rposition(|pattern| !pattern.is_empty())?);
            let own = self.pattern(&format!("{name}/{form}"));
            let own = own.and_then(|own| own.split('|').nth(place));
            let own = own
                .filter(|pattern| !pattern.is_empty())
                .unwrap_or(all[place]);
            Some((own, place as i32 + 3)).filter(|(pattern, _)| !pattern.is_empty())
        };
        match (&self.style, width) {
            // A long one of money is written as the short one.
            (Style::Currency { shown, .. }, _) if *shown != Shown::Name => of("currency"),
            (_, Width::Long) => of("long"),
            _ => of("short"),
        }
    }

    /// The number rounded, the power of ten that it is written with, and the magnitude that chose it: §16.5.6 ComputeExponent
    /// ( numberFormat, x ).
    fn rounded(&self, number: &Decimal) -> (Rounded, i32, i32) {
        let magnitude = number.magnitude();
        let exponent = self.exponent(magnitude);
        let rounded = self.digits.round(&number.clone().scaled(-exponent));
        let digits = rounded.whole.trim_start_matches('0').len() as i32;
        if self.notation == Notation::Standard
            || number.is_zero()
            || digits <= magnitude - exponent + 1
        {
            return (rounded, exponent, magnitude);
        }
        // Rounding made it a digit longer.
        let next = self.exponent(magnitude + 1);
        (
            self.digits.round(&number.clone().scaled(-next)),
            next,
            magnitude + 1,
        )
    }

    fn shows(&self, is_negative: bool, is_zero: bool) -> Shows {
        match (self.sign, is_negative) {
            (Sign::Never, _) => Shows::Nothing,
            (Sign::ExceptZero | Sign::Negative, _) if is_zero => Shows::Nothing,
            (_, true) => Shows::Minus,
            (Sign::Always | Sign::ExceptZero, false) => Shows::Plus,
            _ => Shows::Nothing,
        }
    }

    /// The whole part in groups.
    fn whole(&self, digits: &str, pattern: &str) -> Vec<Part> {
        let own = || self.locale.say("grouping").parse().expect("a number");
        let least = match self.grouping {
            Grouping::Never => None,
            Grouping::Auto => Some(own()),
            Grouping::Always => Some(1),
            Grouping::Min2 => Some(own().max(2)),
        };
        let sizes = least.zip(groups(pattern));
        let Some((_, (last, others))) =
            sizes.filter(|(least, (last, _))| digits.len() >= last + least)
        else {
            return vec![part("integer", self.written(digits))];
        };
        let mut parts = vec![part(
            "integer",
            self.written(&digits[digits.len() - last..]),
        )];
        let mut end = digits.len() - last;
        while end > 0 {
            let start = end.saturating_sub(others);
            parts.push(part("group", self.mark("group", "currencyGroup")));
            parts.push(part("integer", self.written(&digits[start..end])));
            end = start;
        }
        parts.reverse();
        parts
    }

    /// The pattern of a number of the style, whose groups all have.
    fn standard(&self) -> &'static str {
        let name = match &self.style {
            _ if self.has_percent_sign() => "percent",
            Style::Percent => "percent",
            Style::Currency {
                shown,
                is_accounting,
                ..
            } if *shown != Shown::Name => match is_accounting {
                true => "accounting",
                false => "standard",
            },
            _ => "decimal",
        };
        self.pattern(name).expect("a pattern of each style")
    }

    /// The number without what stands around it.
    fn bare(&self, number: &Rounded, exponent: i32) -> Vec<Part> {
        let mut parts = self.whole(&number.whole, self.standard());
        if !number.fraction.is_empty() {
            parts.push(part("decimal", self.mark("decimal", "currencyDecimal")));
            parts.push(part("fraction", self.written(&number.fraction)));
        }
        if matches!(self.notation, Notation::Scientific | Notation::Engineering) {
            parts.push(part("exponentSeparator", self.symbol("exponential")));
            if exponent < 0 {
                parts.append(&mut symbol("exponentMinusSign", self.symbol("minusSign")));
            }
            let digits = exponent.unsigned_abs().to_string();
            parts.push(part("exponentInteger", self.written(&digits)));
        }
        parts
    }

    fn currency(&self, code: &str, shown: Shown) -> String {
        let of = |name: &str| self.locale.text(&format!("currency/{code}/{name}"));
        let found = match shown {
            Shown::Code => None,
            Shown::NarrowSymbol => of("narrow").or_else(|| of("symbol")),
            Shown::Symbol | Shown::Name => of("symbol"),
        };
        // The code of no currency stands for itself.
        found.filter(|_| code != "XXX").unwrap_or(code).to_owned()
    }

    /// Text around the number: its signs as their symbols, and its words.
    fn affix(&self, text: &str, is_compact: bool, shows: Shows, currency: &str) -> Vec<Part> {
        let mut kind = match is_compact && !text.ends_with(COMPACT) {
            true => "compact",
            false => "literal",
        };
        let mut parts: Vec<Part> = Vec::new();
        let mut words = String::new();
        for c in text.chars() {
            let next = match c {
                '-' if shows == Shows::Plus => symbol("plusSign", self.symbol("plusSign")),
                '-' => symbol("minusSign", self.symbol("minusSign")),
                '%' if self.style != Style::Percent => symbol("unit", self.symbol("percentSign")),
                '%' => symbol("percentSign", self.symbol("percentSign")),
                '\u{A4}' => symbol("currency", currency),
                COMPACT => {
                    parts.append(&mut worded(&std::mem::take(&mut words), kind));
                    kind = if kind == "compact" {
                        "literal"
                    } else {
                        "compact"
                    };
                    continue;
                }
                '\'' => continue,
                _ => {
                    words.push(c);
                    continue;
                }
            };
            parts.append(&mut worded(&std::mem::take(&mut words), kind));
            parts.extend(next);
        }
        parts.append(&mut worded(&words, kind));
        parts
    }

    /// The operands of a number: one that is written with a power of ten is that times it.
    fn operands(&self, number: &Rounded, exponent: i32) -> Operands {
        let by = usize::try_from(exponent).unwrap_or(0);
        let before = "0".repeat(usize::try_from(-exponent).unwrap_or(0));
        let zeros = "0".repeat(by.saturating_sub(number.fraction.len()));
        let digits = format!("{before}{}{}{zeros}", number.whole, number.fraction);
        let (whole, fraction) = digits.split_at(number.whole.len() + by);
        let is_compact = matches!(self.notation, Notation::Compact(_));
        Operands::of(whole, fraction, if is_compact { by as u32 } else { 0 })
    }

    /// Whether it is an amount of percent that is written with their sign.
    fn has_percent_sign(&self) -> bool {
        let is_compact = matches!(self.notation, Notation::Compact(_));
        matches!(&self.style, Style::Unit { unit, width } if unit == "percent" && *width != Width::Long && !is_compact)
    }

    /// §16.5.4 PartitionNumberPattern ( numberFormat, x ).
    pub fn parts(&self, number: &Number) -> Vec<Part> {
        if let (Style::Percent, Notation::Compact(_)) = (&self.style, self.notation) {
            // ICU has it as an amount of the unit.
            let style = Style::Unit {
                unit: "percent".to_owned(),
                width: Width::Short,
            };
            let number = match number {
                Number::Finite(number) => Number::Finite(number.clone().scaled(2)),
                other => other.clone(),
            };
            return NumberFormat {
                style,
                ..self.clone()
            }
            .parts(&number);
        }
        let mut form = "other";
        let mut compact = None;
        let (shows, body) = match number {
            Number::Nan => (
                self.shows(false, true),
                vec![part("nan", self.symbol("nan"))],
            ),
            Number::Infinite { is_negative } => {
                let text = self.symbol("infinity");
                (
                    self.shows(*is_negative, false),
                    vec![part("infinity", text)],
                )
            }
            Number::Finite(number) => {
                let by = if self.style == Style::Percent { 2 } else { 0 };
                let (rounded, exponent, magnitude) = self.rounded(&number.clone().scaled(by));
                form = plural::form(self.locale, false, self.operands(&rounded, exponent));
                if let Notation::Compact(width) = self.notation
                    && exponent > 0
                {
                    // The word of the power goes by the number before it alone.
                    let own = Operands::of(&rounded.whole, &rounded.fraction, 0);
                    let form = plural::form(self.locale, false, own);
                    compact = self
                        .compact(width, magnitude, form)
                        .map(|compact| compact.0);
                }
                let shows = self.shows(rounded.is_negative, rounded.is_zero);
                (shows, self.bare(&rounded, exponent))
            }
        };
        let currency = match &self.style {
            Style::Currency { code, shown, .. } => self.currency(code, *shown),
            _ => String::new(),
        };
        let pattern = self.around(compact);
        let mut parts = self.placed(&pattern, compact.is_some(), shows, &currency, body);
        self.space(&mut parts);
        joined(self.with_words(parts, form))
    }

    /// The plural form that a number has as it is written: ECMA-402 §17.5.2 ResolvePlural ( pluralRules, n ).
    pub fn form(&self, number: &Number, is_ordinal: bool) -> &'static str {
        let Number::Finite(number) = number else {
            return "other";
        };
        let (rounded, exponent, _) = self.rounded(number);
        plural::form(self.locale, is_ordinal, self.operands(&rounded, exponent))
    }

    /// The pattern whose signs and words stand around the number.
    fn around(&self, compact: Option<&'static str>) -> String {
        let has_own = match &self.style {
            Style::Percent => true,
            Style::Currency { shown, .. } => *shown != Shown::Name,
            Style::Decimal | Style::Unit { .. } => self.has_percent_sign(),
        };
        if !has_own {
            return compact.unwrap_or("0").to_owned();
        }
        let pattern = self.standard();
        let Some(compact) = compact else {
            return pattern.to_owned();
        };
        if compact.contains('\u{A4}') {
            return compact.to_owned();
        }
        let with = |half: &str| {
            let core = core(half);
            let (before, behind) = (&half[..core.start], &half[core.end..]);
            format!("{before}{COMPACT}{compact}{COMPACT}{behind}")
        };
        match halves(pattern) {
            (above, Some(below)) => format!("{};{}", with(above), with(below)),
            (above, None) => with(above),
        }
    }

    /// The number between the affixes of its pattern, as ICU's `PatternStringUtils::patternInfoToStringBuilder` chooses them.
    fn placed(
        &self,
        pattern: &str,
        is_compact: bool,
        shows: Shows,
        currency: &str,
        body: Vec<Part>,
    ) -> Vec<Part> {
        let affix = |text: &str| self.affix(text, is_compact, shows, currency);
        let (above, below) = halves(pattern);
        let has_minus = below.is_some_and(|below| below.contains('-'));
        let below = below.filter(|_| shows == Shows::Minus || shows == Shows::Plus && has_minus);
        let half = below.unwrap_or(above);
        let core = core(half);
        let mut parts = Vec::new();
        if below.is_none() && shows != Shows::Nothing {
            parts.append(&mut affix("-"));
        }
        parts.append(&mut affix(&half[..core.start]));
        parts.extend(body);
        parts.append(&mut affix(&half[core.end..]));
        parts
    }

    /// UTS #35 Part 3 §3.1 currencySpacing: a space between the digits and a currency beside them that ends there in what is neither a
    /// symbol nor a separator.
    fn space(&self, parts: &mut Vec<Part>) {
        let Some(at) = parts.iter().position(|part| part.kind == "currency") else {
            return;
        };
        let is_word = |c: Option<char>| {
            c.is_some_and(|c| c.is_alphanumeric() || matches!(c, '.' | '\'' | '-' | '/'))
        };
        // Digits that are letters of a script are none here.
        let has_digits = self.system != "hanidec";
        let is_digits = |part: &Part| {
            has_digits && matches!(part.kind, "integer" | "fraction" | "exponentInteger")
        };
        let text = &parts[at].text;
        let (first, last) = (text.chars().next(), text.chars().last());
        if is_word(last) && parts.get(at + 1).is_some_and(is_digits) {
            let space = self.pattern("spacing/before").unwrap_or("\u{A0}");
            parts.insert(at + 1, part("literal", space));
        }
        if is_word(first) && at > 0 && is_digits(&parts[at - 1]) {
            let space = self.pattern("spacing/after").unwrap_or("\u{A0}");
            parts.insert(at, part("literal", space));
        }
    }

    /// The number in the pattern of its unit, or of the name of its currency.
    fn with_words(&self, parts: Vec<Part>, form: &str) -> Vec<Part> {
        let of = |name: &str| {
            let own = self.locale.text(&format!("{name}/{form}"));
            own.or_else(|| self.locale.text(&format!("{name}/other")))
        };
        let mut parts = Some(parts);
        let mut number = || parts.take().expect("one place for the number");
        match &self.style {
            Style::Currency {
                code,
                shown: Shown::Name,
                ..
            } => {
                let name = format!("currency/{code}/name");
                let name = of(&name).or_else(|| self.locale.text(&name));
                let name = name.filter(|_| code != "XXX").unwrap_or(code);
                let pattern = self.pattern(&format!("name/{form}"));
                let pattern = pattern.or_else(|| self.pattern("name/other"));
                // The words of the pattern go with the name.
                let pattern = pattern.expect("a pattern of names").replace("{1}", name);
                let Some((before, behind)) = pattern.split_once("{0}") else {
                    return worded(&pattern, "currency");
                };
                let mut out = worded(before, "currency");
                out.append(&mut number());
                out.append(&mut worded(behind, "currency"));
                out
            }
            Style::Unit { unit, width } if !self.has_percent_sign() => {
                let pattern = self.unit(unit, *width, form);
                let kind = "unit";
                let Some((before, behind)) = pattern.split_once("{0}") else {
                    // Some languages say one or two of a thing without the number.
                    return worded(&pattern, kind);
                };
                let mut out = worded(before, kind);
                out.append(&mut number());
                out.append(&mut worded(behind, kind));
                out
            }
            _ => number(),
        }
    }

    /// The pattern of a unit, or of two of which one is for each of the other.
    fn unit(&self, unit: &str, width: Width, form: &str) -> String {
        let width = match width {
            Width::Short => "short",
            Width::Long => "long",
            Width::Narrow => "narrow",
        };
        let of = |unit: &str, form: &str| {
            let own = self.locale.text(&format!("unit/{width}/{unit}/{form}"));
            own.or_else(|| self.locale.text(&format!("unit/{width}/{unit}/other")))
        };
        if let Some(pattern) = of(unit, form) {
            return pattern.to_owned();
        }
        let (unit, by) = unit
            .split_once("-per-")
            .expect("a unit of the table, or two of them");
        let unit = of(unit, form).expect("a unit of the table");
        if let Some(per) = self.locale.text(&format!("unit/{width}/{by}/per")) {
            return per.replace("{0}", unit);
        }
        let by = of(by, "one")
            .expect("a unit of the table")
            .replace("{0}", "");
        let per = self.locale.say(&format!("unit/{width}/per"));
        per.replace("{0}", unit).replace("{1}", by.trim())
    }

    pub fn format(&self, number: &Number) -> String {
        self.parts(number)
            .into_iter()
            .map(|part| part.text)
            .collect()
    }
}

/// Latin digits in another system.
pub fn written(system: &str, digits: &str) -> String {
    if system == "latn" {
        return digits.to_owned();
    }
    let all: Vec<char> = ALL.say(&format!("digits/{system}")).chars().collect();
    let digit = |digit: u8| all[usize::from(digit - b'0')];
    digits.bytes().map(digit).collect()
}
