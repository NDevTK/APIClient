//! ECMA-402 §13 DurationFormat Objects, and proposal-temporal §15.11.1 Properties of the Temporal.Duration Prototype Object.

use super::number::locale;
use super::settings::{Refused, Service, Settings};
use super::{own_settings, settle};
use crate::builtins::temporal::{Is, Kind, Take, receiver};
use crate::date::Person;
use crate::machine::native::{A, OWN, THIS};
use crate::machine::{Machine, Next, Step};
use crate::need;
use crate::text;
use renderer_heap::{List, Value};
use renderer_locale::duration::{DurationFormat, Piece, UNITS, UnitStyle};
use renderer_locale::number::Width;
use renderer_locale::resolve::resolve;
use renderer_temporal::duration::Duration;

const HOUR: usize = 4;
const MINUTE: usize = 5;
const SECOND: usize = 6;
const FRACTION: &str = "fractionalDigits";

fn width(name: &str) -> Width {
    match name {
        "long" => Width::Long,
        "narrow" => Width::Narrow,
        _ => Width::Short,
    }
}

/// §13.5.6 GetDurationUnitOptions ( unit, options, baseStyle, stylesList, digitalBase, prevStyle, twoDigitHours ) of the first units.
fn units(read: &Settings, count: usize) -> Option<Vec<(UnitStyle, bool)>> {
    use UnitStyle::{Named, Numeric, TwoDigit};
    let base = read.word("style").unwrap_or("short");
    let mut all: Vec<(UnitStyle, bool)> = Vec::new();
    for (i, unit) in UNITS.iter().enumerate().take(count) {
        let before = match i {
            0..=HOUR => Named(Width::Short),
            _ => all[i - 1].0,
        };
        let follows = !matches!(before, Named(_));
        let is_of_clock = i == MINUTE || i == SECOND;
        let (mut style, mut is_always) = match read.word(&format!("{unit}s")) {
            Some("numeric") => (Numeric, true),
            Some("2-digit") => (TwoDigit, true),
            Some(name) => (Named(width(name)), true),
            None if base == "digital" && i < HOUR => (Named(Width::Short), false),
            None if base == "digital" => (Numeric, i <= SECOND),
            None if follows => (Numeric, is_of_clock),
            None => (Named(width(base)), false),
        };
        let is_fraction = i > SECOND && style == Numeric;
        is_always &= !is_fraction;
        if let Some(display) = read.word(&format!("{unit}sDisplay")) {
            is_always = display == "always";
        }
        // §13.5.6.2 ValidateDurationUnitStyle ( unit, style, display, prevStyle ).
        if is_always && is_fraction || follows && matches!(style, Named(_)) {
            return None;
        }
        if is_of_clock && follows {
            style = TwoDigit;
        }
        all.push((style, is_always));
    }
    Some(all)
}

/// Whether what was read up to an option goes together: the standard asks after each unit.
pub fn is_valid(read: &Settings, option: &str) -> bool {
    let unit = option.strip_suffix("sDisplay");
    let at = unit.and_then(|unit| UNITS.iter().position(|own| *own == unit));
    at.is_none_or(|at| units(read, at + 1).is_some())
}

/// §13.1.1 Intl.DurationFormat ( [ locales [ , options ] ] ), of what was read.
pub fn settled(tags: &[&str], person: &Person, read: &Settings) -> Result<Settings, Refused> {
    let system = [("nu", read.word("numberingSystem"))];
    let of = resolve(tags, &person.language, &system);
    let mut into = Settings::default();
    into.say("locale", &of.tag);
    let system = of.values[0].as_deref();
    into.say("numberingSystem", system.expect("every locale has digits"));
    into.say("style", read.word("style").unwrap_or("short"));
    let units = units(read, UNITS.len()).expect("each unit was asked for when it was read");
    for (unit, (style, is_always)) in UNITS.iter().zip(units) {
        let style = match style {
            UnitStyle::Named(Width::Long) => "long",
            UnitStyle::Named(Width::Short) => "short",
            UnitStyle::Named(Width::Narrow) => "narrow",
            UnitStyle::Numeric => "numeric",
            UnitStyle::TwoDigit => "2-digit",
        };
        into.say(&format!("{unit}s"), style);
        into.say(
            &format!("{unit}sDisplay"),
            if is_always { "always" } else { "auto" },
        );
    }
    if let Some(digits) = read.count(FRACTION) {
        into.count_of(FRACTION, digits);
    }
    Ok(into)
}

/// The text or the parts of a duration.
fn formatted(s: &mut Step<'_, '_>, settings: &str, of: &Duration, has_parts: bool) -> Next {
    let settings = Settings::of(settings);
    let word = |name: &str| settings.word(name).expect("every DurationFormat has it");
    let format = DurationFormat {
        locale: locale(&settings),
        system: word("numberingSystem").to_owned(),
        width: width(word("style")),
        units: UNITS.map(|unit| {
            let style = match word(&format!("{unit}s")) {
                "numeric" => UnitStyle::Numeric,
                "2-digit" => UnitStyle::TwoDigit,
                name => UnitStyle::Named(width(name)),
            };
            (style, word(&format!("{unit}sDisplay")) == "always")
        }),
        fraction: settings.count(FRACTION).map(|digits| digits as u32),
    };
    s.work.charge(UNITS.len() as u64);
    let pieces = format.parts(&of.0);
    if !has_parts {
        let all: String = pieces.iter().map(|(part, _)| &part.text[..]).collect();
        return Next::Return(text::of_str(s.mem, &all));
    }
    let mut all = List::default();
    for (part, unit) in pieces as Vec<Piece> {
        let (kind, value) = (
            text::of_str(s.mem, part.kind),
            text::of_str(s.mem, &part.text),
        );
        let mut of = vec![("type", kind), ("value", value)];
        if let Some(unit) = unit {
            of.push(("unit", text::of_str(s.mem, unit)));
        }
        let part = s.interpreter.record(s.mem, &of);
        all = all.push(s.mem, part);
    }
    Next::Return(s.array(all))
}

/// §13.3.3 Intl.DurationFormat.prototype.format ( duration ), and formatToParts where `data` is 1, with the argument that
/// proposal-temporal §15.10 has it take.
pub fn format(s: &mut Step<'_, '_>) -> Next {
    let has_parts = s.data() == 1;
    let name = if has_parts { "formatToParts" } else { "format" };
    let settings = need!(own_settings(s, Service::DurationFormat, name));
    if s.stage() == 0 {
        let given = [s.at(A), Take::Like(Kind::Duration).value(), Value::int(0)];
        return s.run(Machine::TakeTemporal, given, OWN, 1);
    }
    let Some(Is::Duration(of)) = s.instance(s.at(OWN)) else {
        unreachable!("a duration was made of the argument");
    };
    formatted(s, &settings, &of, has_parts)
}

/// §15.11.1.1 Temporal.Duration.prototype.toLocaleString ( [ locales [ , options ] ] ).
pub fn to_locale_text(s: &mut Step<'_, '_>) -> Next {
    let this = s.at(THIS);
    let Some(Is::Duration(of)) = s.instance(this) else {
        let shown = s.show(this);
        return s.type_error(&receiver(&shown, Kind::Duration, "toLocaleString"));
    };
    if s.stage() == 0 {
        let given = [s.argument(0), s.argument(1)];
        return settle(s, Service::DurationFormat, given, OWN, 1);
    }
    let settings = s.string(OWN);
    formatted(s, &settings, &of, false)
}
