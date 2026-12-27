//! The objects of Temporal in a DateTimeFormat: ECMA-402 as proposal-temporal changes it, §15.6 "Abstract Operations for DateTimeFormat
//! Objects" and §15.11 "Locale Sensitive Functions of the ECMAScript Language Specification".

use super::date::{DAY, FRACTION, TIME, cycle, made};
use super::settings::{Service, Setting, Settings};
use super::{Formats, joined, settle};
use crate::builtins::temporal::{Is, Kind, kind_of, milliseconds, receiver};
use crate::machine::native::{OWN, THIS};
use crate::machine::{Next, Step};
use renderer_heap::Value;
use renderer_locale::date::{Asked, DateTimeFormat, letters, pattern};
use renderer_locale::pattern::{Item, skeleton};
use renderer_locale::zone::Zone;
use renderer_temporal::iso::{Date, Time};
use std::sync::Arc;

/// Whose fields of a date and of a time there are of a class: §15.6.1 GetDateTimeFormat, steps 1 to 5, in the letters of UTS #35.
fn fields(kind: Kind) -> &'static str {
    match kind {
        Kind::Date => "EyMd",
        Kind::YearMonth => "yM",
        Kind::MonthDay => "Md",
        Kind::Time => "BHmsS",
        _ => "EyMdBHmsS",
    }
}

/// §15.6.1, steps 6 to 10.
fn defaults(kind: Kind) -> &'static str {
    match kind {
        Kind::Date => "yMd",
        Kind::YearMonth => "yM",
        Kind::MonthDay => "Md",
        Kind::Time => "Hms",
        _ => "yMdHms",
    }
}

/// The letter by which `fields` names the field of one in a pattern.
fn field(letter: char) -> char {
    match letter {
        'e' | 'c' => 'E',
        'Y' | 'u' | 'r' | 'U' => 'y',
        'L' => 'M',
        'a' | 'b' => 'B',
        'h' | 'K' | 'k' => 'H',
        letter => letter,
    }
}

fn kept(skeleton: &str, is_kept: impl Fn(char) -> bool) -> String {
    skeleton
        .chars()
        .filter(|letter| is_kept(field(*letter)))
        .collect()
}

/// §15.6.1 GetDateTimeFormat ( formats, matcher, options, required, defaults, inherit ) of the fields that were asked for. Chrome 159 has
/// them as the format of all of them has them: with a time beside it, a short month is a number in Japanese.
fn of_fields(settings: &Settings, kind: Kind) -> Option<Option<Asked>> {
    let mut given = String::new();
    for name in DAY.iter().chain(&TIME).chain(&["era", "timeZoneName"]) {
        if let Some(value) = settings.word(&format!("#{name}")) {
            given += letters(name, value);
        }
    }
    given += &"S".repeat(settings.count(&format!("#{FRACTION}")).unwrap_or(0) as usize);
    let is_given = |letter: char| match field(letter) {
        'z' | 'O' | 'v' => given.contains(['z', 'O', 'v']),
        field => given.contains(field),
    };
    let of = skeleton(settings.word("#pattern").expect("every format has it"));
    let asked: String = of
        .chars()
        .filter(|letter| is_given(*letter))
        .map(|letter| if field(letter) == 'H' { 'H' } else { letter })
        .collect();
    let own = kept(&asked, |field| fields(kind).contains(field));
    let mut all = match kind {
        Kind::Instant => asked,
        Kind::Time | Kind::MonthDay => own.clone(),
        _ => own.clone() + &kept(&asked, |field| field == 'G'),
    };
    if own.is_empty() {
        if !kept(&given, |field| fields(Kind::DateTime).contains(field)).is_empty() {
            return None;
        }
        all += defaults(kind);
    } else if all.len() == of.replace(['a', 'b'], "").len() {
        return Some(None);
    }
    Some(Some(Asked::Fields(all)))
}

/// §15.4.1 CreateDateTimeFormat, step 45, with §15.6.2 AdjustDateTimeStyleFormat ( formats, baseFormat, matcher, allowedOptions ), of a
/// pattern that a style of the date or of the time gave.
fn of_styles(settings: &Settings, own: &[Item], kind: Kind) -> Option<Option<Asked>> {
    let has = |name: &str| settings.word(name).is_some();
    match kind {
        Kind::Date | Kind::YearMonth | Kind::MonthDay if !has("dateStyle") => return None,
        Kind::Time if !has("timeStyle") => return None,
        _ => {}
    }
    let with_era = !matches!(kind, Kind::Time | Kind::MonthDay);
    let is_kept = |letter: char| fields(kind).contains(letter) || with_era && letter == 'G';
    let is_whole = own.iter().all(|item| match item {
        Item::Field(letter, _) => is_kept(field(*letter)),
        Item::Text(_) => true,
    });
    if is_whole || kind == Kind::Instant {
        return Some(None);
    }
    let of = skeleton(settings.word("#pattern").expect("every format has it"));
    // The hour says by itself which halves of the day it has.
    let letters = kept(&of, is_kept);
    let letters = letters
        .chars()
        .filter(|letter| !matches!(letter, 'a' | 'b' | 'B'));
    let letters = letters.map(|letter| match field(letter) {
        'H' => 'H',
        _ => letter,
    });
    Some(Some(Asked::Fields(letters.collect())))
}

impl Formats {
    /// The format of a DateTimeFormat for the objects of a class, if it has one: the slots [[TemporalPlainDateFormat]] and so on.
    fn temporal(&mut self, settings: &str, kind: Kind) -> Option<Arc<DateTimeFormat>> {
        let key = format!("{kind:?}\n{settings}");
        if let Some(found) = self.dates.get(&key) {
            return Some(found.clone());
        }
        let of = Settings::of(settings);
        let mut format = made(&of);
        let is_styled = ["dateStyle", "timeStyle"]
            .iter()
            .any(|name| of.word(name).is_some());
        let asked = match is_styled {
            true => of_styles(&of, &format.pattern, kind)?,
            false => of_fields(&of, kind)?,
        };
        if let Some(asked) = asked {
            // Chrome 159 counts an hour that nobody asked for as the locale does.
            let is_asked = is_styled || of.word("#hour").is_some();
            let cycle = cycle(&of, if is_asked { "#hourCycle" } else { "#ownCycle" });
            format.numbers = None;
            (format.pattern, _) = pattern(
                format.locale,
                format.calendar,
                &format.system,
                &asked,
                cycle,
            );
        }
        if kind != Kind::Instant {
            format.zone = Zone::parse("UTC").expect("there is such a zone");
        }
        Some(super::remember(&mut self.dates, &key, || Arc::new(format)))
    }
}

/// §15.6.12 IsTemporalObject ( value ).
pub fn is_temporal(s: &Step<'_, '_>, v: Value) -> bool {
    kind_of(s.mem, v).is_some_and(|kind| kind != Kind::Duration)
}

/// The error of a value that the format has nothing for.
pub fn unfit(s: &mut Step<'_, '_>, v: Value) -> Next {
    let shown = match kind_of(s.mem, v) {
        Some(kind) => format!("[object {}]", kind.name()),
        None => s.show(v),
    };
    s.type_error(&format!("Invalid argument for Temporal {shown}"))
}

/// The time of the day of a date in a format that has none.
const NOON: Time = Time(43_200_000_000_000);

/// §15.6.22 HandleDateTimeValue ( dateTimeFormat, x ) of an object of Temporal: the format, and the milliseconds since 1970.
pub fn handled(
    s: &mut Step<'_, '_>,
    settings: &str,
    v: Value,
) -> Result<(Arc<DateTimeFormat>, i64), Next> {
    let of = s.instance(v).expect("an object of Temporal");
    let kind = of.kind();
    let calendar = match &of {
        Is::Date(_, of) | Is::DateTime(_, of) if of.id() == "iso8601" => None,
        Is::Date(_, of) | Is::DateTime(_, of) | Is::YearMonth(_, of) | Is::MonthDay(_, of) => {
            Some(of.id())
        }
        _ => None,
    };
    let own = Settings::of(settings);
    if calendar.is_some_and(|calendar| own.word("calendar") != Some(calendar)) {
        return Err(s.range_error("Mismatched calendars."));
    }
    let format = match kind {
        Kind::Zoned => None,
        _ => s.interpreter.formats.temporal(settings, kind),
    };
    let Some(format) = format else {
        return Err(unfit(s, v));
    };
    let epoch = match of {
        Is::Instant(epoch) => epoch,
        Is::Date(date, _) | Is::YearMonth(date, _) | Is::MonthDay(date, _) => date.at(NOON).epoch(),
        Is::Time(time) => Date::new(1970, 1, 1).at(time).epoch(),
        Is::DateTime(at, _) => at.epoch(),
        Is::Zoned(..) | Is::Duration(_) => unreachable!("it has no format"),
    };
    Ok((format, milliseconds(epoch) as i64))
}

/// §15.11 toLocaleString of the classes that a DateTimeFormat formats.
pub fn to_locale_text(s: &mut Step<'_, '_>, kind: Kind) -> Next {
    let this = s.at(THIS);
    let Some(of) = s.instance(this).filter(|of| of.kind() == kind) else {
        let shown = s.show(this);
        return s.type_error(&receiver(&shown, kind, "toLocaleString"));
    };
    if s.stage() == 0 {
        let service = match kind {
            Kind::Date | Kind::YearMonth | Kind::MonthDay => Service::Day,
            Kind::Time => Service::Time,
            Kind::Zoned => Service::Zoned,
            _ => Service::Date,
        };
        let given = [s.argument(0), s.argument(1)];
        if let Is::Zoned(_, zone, _) = &of {
            let settings = s
                .interpreter
                .loose(s.mem, "intl settings", Value::UNDEFINED);
            let zone = crate::text::of_str(s.mem, &zone.id);
            let given = [given[0], given[1], service.value(), zone];
            return s.call(settings, Value::UNDEFINED, &given, OWN, 1);
        }
        return settle(s, service, given, OWN, 1);
    }
    let settings = s.string(OWN);
    let (format, time) = match &of {
        Is::Zoned(epoch, zone, calendar) => {
            let own = Settings::of(&settings);
            if calendar.id() != "iso8601" && own.word("calendar") != Some(calendar.id()) {
                return s.range_error("Mismatched calendars.");
            }
            let own = own.with("timeZone", Setting::Word(zone.id.clone()));
            let format = s.interpreter.formats.date(&own.text());
            (format, milliseconds(*epoch) as i64)
        }
        _ => crate::need!(handled(s, &settings, this)),
    };
    let parts = format.parts(time);
    joined(s, &parts)
}
