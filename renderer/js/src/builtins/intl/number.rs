//! ECMA-402 §16 NumberFormat Objects.

use super::settings::{Refused, Service, Settings, settle_digits};
use super::{Formats, bound_settings, joined, own_settings, remember, settle, to_primitive};
use crate::assumed::Assumed;
use crate::bigint;
use crate::convert::Unary;
use crate::date::Person;
use crate::machine::native::{A, OWN, THIS};
use crate::machine::{Next, Step};
use crate::need;
use crate::number;
use crate::operate::{self, Kind};
use crate::text;
use renderer_heap::Value;
use renderer_locale::data::{ALL, Locale};
use renderer_locale::decimal::{Mode, Number};
use renderer_locale::number::{
    Digits, Grouping, Notation, NumberFormat, Priority, Shown, Sign, Style, Width,
};
use renderer_locale::resolve::resolve;
use std::sync::Arc;

/// §16.1.1 Intl.NumberFormat ( [ locales [ , options ] ] ), steps 5 to 32, of what was read.
pub fn settled(tags: &[&str], person: &Person, read: &Settings) -> Result<Settings, Refused> {
    let of = resolve(
        tags,
        &person.language,
        &[("nu", read.word("numberingSystem"))],
    );
    let mut into = Settings::default();
    into.say("locale", &of.tag);
    into.say(
        "numberingSystem",
        of.values[0].as_deref().expect("every locale has digits"),
    );
    let style = read.word("style").unwrap_or("decimal");
    let notation = read.word("notation").unwrap_or("standard");
    into.say("style", style);
    let mut digits = if style == "percent" { (0, 0) } else { (0, 3) };
    if style == "currency" {
        let code = read.word("currency").expect("its option was asked for");
        into.say("currency", code);
        into.say(
            "currencyDisplay",
            read.word("currencyDisplay").unwrap_or("symbol"),
        );
        into.say(
            "currencySign",
            read.word("currencySign").unwrap_or("standard"),
        );
        // §16.5.1 CurrencyDigits ( currency ).
        let own = ALL.text(&format!("fraction/{code}"));
        let own = own.map_or(2, |own| own.parse().expect("a number of digits"));
        digits = if notation == "standard" {
            (own, own)
        } else {
            (0, 3)
        };
    }
    if style == "unit" {
        into.say("unit", read.word("unit").expect("its option was asked for"));
        into.say("unitDisplay", read.word("unitDisplay").unwrap_or("short"));
    }
    let behind = settle_digits(&mut into, read, digits)?;
    let is_compact = notation == "compact";
    match read.truth_or_word("useGrouping") {
        Some(Err(false)) => into.set("useGrouping", super::Setting::Truth(false)),
        Some(Ok(word)) => into.say("useGrouping", word),
        _ => into.say("useGrouping", if is_compact { "min2" } else { "auto" }),
    }
    into.say("notation", notation);
    if is_compact {
        into.say(
            "compactDisplay",
            read.word("compactDisplay").unwrap_or("short"),
        );
    }
    into.say("signDisplay", read.word("signDisplay").unwrap_or("auto"));
    into.append(behind);
    Ok(into)
}

pub fn locale(settings: &Settings) -> Locale {
    let tag = settings.word("locale").expect("every object has it");
    let tag = tag.split("-u-").next().expect("a first part");
    Locale::of(tag).expect("a locale that was resolved")
}

pub fn digits(settings: &Settings) -> Digits {
    let count = |name: &str| settings.count(name).map(|count| count as u32);
    Digits {
        least_whole: count("minimumIntegerDigits").expect("every format has it"),
        fraction: count("minimumFractionDigits").zip(count("maximumFractionDigits")),
        significant: count("minimumSignificantDigits").zip(count("maximumSignificantDigits")),
        priority: match settings.word("roundingPriority") {
            Some("morePrecision") => Priority::More,
            Some("lessPrecision") => Priority::Less,
            _ => Priority::Auto,
        },
        increment: count("roundingIncrement").expect("every format has it"),
        mode: match settings.word("roundingMode").expect("every format has it") {
            "ceil" => Mode::Ceil,
            "floor" => Mode::Floor,
            "expand" => Mode::Expand,
            "trunc" => Mode::Trunc,
            "halfCeil" => Mode::HalfCeil,
            "halfFloor" => Mode::HalfFloor,
            "halfTrunc" => Mode::HalfTrunc,
            "halfEven" => Mode::HalfEven,
            _ => Mode::HalfExpand,
        },
        strips: settings.word("trailingZeroDisplay") == Some("stripIfInteger"),
    }
}

fn width(name: Option<&str>) -> Width {
    match name {
        Some("long") => Width::Long,
        Some("narrow") => Width::Narrow,
        _ => Width::Short,
    }
}

pub fn notation(settings: &Settings) -> Notation {
    match settings.word("notation") {
        Some("scientific") => Notation::Scientific,
        Some("engineering") => Notation::Engineering,
        Some("compact") => Notation::Compact(width(settings.word("compactDisplay"))),
        _ => Notation::Standard,
    }
}

fn made(settings: &Settings) -> NumberFormat {
    let word = |name: &str| settings.word(name);
    NumberFormat {
        locale: locale(settings),
        system: word("numberingSystem")
            .expect("every format has it")
            .to_owned(),
        style: match word("style") {
            Some("percent") => Style::Percent,
            Some("currency") => Style::Currency {
                code: word("currency").expect("settled with the style").to_owned(),
                shown: match word("currencyDisplay") {
                    Some("code") => Shown::Code,
                    Some("narrowSymbol") => Shown::NarrowSymbol,
                    Some("name") => Shown::Name,
                    _ => Shown::Symbol,
                },
                is_accounting: word("currencySign") == Some("accounting"),
            },
            Some("unit") => Style::Unit {
                unit: word("unit").expect("settled with the style").to_owned(),
                width: width(word("unitDisplay")),
            },
            _ => Style::Decimal,
        },
        digits: digits(settings),
        notation: notation(settings),
        grouping: match settings.truth_or_word("useGrouping") {
            Some(Ok("always")) => Grouping::Always,
            Some(Ok("min2")) => Grouping::Min2,
            Some(Ok(_)) => Grouping::Auto,
            _ => Grouping::Never,
        },
        sign: match word("signDisplay") {
            Some("always") => Sign::Always,
            Some("never") => Sign::Never,
            Some("exceptZero") => Sign::ExceptZero,
            Some("negative") => Sign::Negative,
            _ => Sign::Auto,
        },
    }
}

impl Formats {
    pub fn number(&mut self, settings: &str) -> Arc<NumberFormat> {
        remember(&mut self.numbers, settings, || {
            Arc::new(made(&Settings::of(settings)))
        })
    }
}

/// The number of a value: §16.5.16 ToIntlMathematicalValue ( value ), of which a text is as long as it is written.
pub fn numeral(s: &mut Step<'_, '_>, v: Value) -> Number {
    match operate::kind(v) {
        Kind::BigInt(r) => Number::parse(&bigint::text(s.mem, r, 10)),
        Kind::Text(v) => {
            let units = text::units(s.interpreter.store, s.mem, v);
            let near = number::of_units(&units);
            let given = String::from_utf16_lossy(number::trimmed(&units));
            let digits = given.trim_start_matches(['+', '-']);
            let is_decimal = digits.starts_with(|c: char| c.is_ascii_digit() || c == '.');
            let has_base = digits.len() > 1
                && digits.as_bytes()[1].is_ascii_alphabetic()
                && !digits[1..].starts_with(['e', 'E']);
            match near.is_finite() && near != 0.0 && is_decimal && !has_base {
                true => Number::parse(given.trim_start_matches('+')),
                false => of_double(near),
            }
        }
        _ => of_double(v.as_number().expect("a value that was converted")),
    }
}

pub fn of_double(v: f64) -> Number {
    if v == 0.0 && v.is_sign_negative() {
        return Number::parse("-0");
    }
    Number::parse(&number::text(v))
}

/// Converts the argument for `numeral`, from stage 0 on, and goes on at stage 2.
pub fn to_numeral(s: &mut Step<'_, '_>, cell: usize) -> Next {
    match s.stage() {
        0 => {
            // An unknown is the number of its example.
            let v = need!(s.assume(s.at(cell), Assumed::Looked));
            s.set(cell, v);
            to_primitive(s, cell, 1)
        }
        _ => {
            let v = need!(s.assume(s.at(cell), Assumed::Looked));
            s.set(cell, v);
            match operate::kind(v) {
                Kind::BigInt(_) | Kind::Text(_) => s.to(2),
                _ => s.convert(Unary::Number, cell, 2),
            }
        }
    }
}

/// §16.3.5 Intl.NumberFormat.prototype.formatToParts ( value ).
pub fn parts(s: &mut Step<'_, '_>) -> Next {
    let settings = need!(own_settings(s, Service::NumberFormat, "formatToParts"));
    if s.stage() < 2 {
        return to_numeral(s, A);
    }
    let number = numeral(s, s.at(A));
    let parts = s.interpreter.formats.number(&settings).parts(&number);
    Next::Return(s.interpreter.parts(s.mem, &parts))
}

/// §16.5.2 Number Format Functions.
pub fn format(s: &mut Step<'_, '_>) -> Next {
    if s.stage() < 2 {
        return to_numeral(s, A);
    }
    let settings = bound_settings(s);
    let number = numeral(s, s.at(A));
    let parts = s.interpreter.formats.number(&settings).parts(&number);
    joined(s, &parts)
}

/// §20.2.1 Number.prototype.toLocaleString ( [ locales [ , options ] ] ) and §20.3.1 of BigInt, with the value in the cell behind.
pub fn to_locale_text(s: &mut Step<'_, '_>, value: Value) -> Next {
    match s.stage() {
        0 => {
            let given = [s.at(A), s.at(A + 1)];
            settle(s, Service::NumberFormat, given, OWN, 1)
        }
        _ => {
            debug_assert!(
                s.at(THIS) != Value::UNDEFINED,
                "the caller has the value of `this`"
            );
            let settings = s.string(OWN);
            let number = numeral(s, value);
            let parts = s.interpreter.formats.number(&settings).parts(&number);
            joined(s, &parts)
        }
    }
}
