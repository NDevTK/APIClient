//! ECMA-402 §11 DateTimeFormat Objects, and §20.4 Properties of the Date Prototype Object.

use super::number::locale;
use super::settings::{Refused, Service, Setting, Settings};
use super::{Formats, bound_settings, joined, own_settings, remember, settle, temporal};
use crate::builtins::date::figured;
use crate::convert::Unary;
use crate::date::{Person, clip};
use crate::machine::native::{A, B, OWN};
use crate::machine::{Next, Step};
use crate::need;
use crate::spot::Sort;
use crate::text;
use renderer_heap::Value;
use renderer_locale::calendar::Calendar;
use renderer_locale::date::{
    Asked, DateTimeFormat, HourCycle, hour_cycle, letters, pattern, resolved,
};
use renderer_locale::pattern::{Item, WIDTHS, items, written};
use renderer_locale::range::{RangeFormat, Source};
use renderer_locale::resolve::{region, resolve};
use renderer_locale::tag::Tag;
use renderer_locale::zone::Zone;
use std::sync::Arc;

pub const DAY: [&str; 4] = ["weekday", "year", "month", "day"];
pub const TIME: [&str; 4] = ["dayPeriod", "hour", "minute", "second"];
pub const FRACTION: &str = "fractionalSecondDigits";

/// §11.1.2 CreateDateTimeFormat ( newTarget, locales, options, required, defaults ), of what was read.
pub fn settled(
    tags: &[&str],
    person: &Person,
    read: &Settings,
    service: Service,
) -> Result<Settings, Refused> {
    let is_of_twelve = read.truth("hour12");
    let mut keys = vec![
        ("ca", read.word("calendar")),
        ("nu", read.word("numberingSystem")),
    ];
    if is_of_twelve.is_none() {
        keys.push(("hc", read.word("hourCycle")));
    }
    let of = resolve(tags, &person.language, &keys);
    let value = |i: usize| of.values.get(i).and_then(|value| value.as_deref());
    let (calendar_name, system) = (
        value(0).expect("every locale has it"),
        value(1).expect("every locale has it"),
    );
    let mut into = Settings::default();
    into.say("locale", &of.tag);
    into.say("calendar", calendar_name);
    into.say("numberingSystem", system);
    into.say(
        "timeZone",
        read.word("timeZone").unwrap_or(&person.zone.name),
    );
    let calendar = Calendar::of(calendar_name).expect("one that Chrome has");
    let asked = asked(read, service)?;
    let own = HourCycle::of_locale(&language(&of.tag), &region(of.locale));
    let cycle = {
        // V8 looks for Japan in the locale's own tag.
        let said = Tag::parse(&of.tag).map_or(String::new(), |tag| tag.language.region);
        let asked = value(2).and_then(HourCycle::of);
        let by_twelve =
            is_of_twelve.map(|is_of_twelve| HourCycle::of_hour12(is_of_twelve, own, &said));
        by_twelve.or(asked).unwrap_or(own)
    };
    let own_cycle = {
        let of_tag = resolve(tags, &person.language, &[("hc", None)]).values;
        let of_tag = of_tag[0].as_deref().and_then(HourCycle::of);
        of_tag.unwrap_or(own)
    };
    // Chrome 159 counts the hour of a Temporal.ZonedDateTime that nobody asked for as the locale does.
    let is_own = service == Service::Zoned && !has(read, &["hour", "timeStyle"]);
    let cycle = if is_own { own_cycle } else { cycle };
    let (pattern, numbers) = pattern(of.locale, calendar, system, &asked, cycle);
    if let Some(cycle) = hour_cycle(&pattern) {
        into.say("hourCycle", cycle.name());
        into.set("hour12", Setting::Truth(cycle.is_of_twelve()));
    }
    match &asked {
        Asked::Styles(date, time) => {
            for (name, width) in [("dateStyle", date), ("timeStyle", time)] {
                if let Some(width) = width {
                    into.say(name, WIDTHS[*width]);
                }
            }
        }
        Asked::Fields(_) => {
            let fraction = pattern.iter().find_map(|item| match item {
                Item::Field('S', len) => Some(*len as i32),
                _ => None,
            });
            let mut fraction = fraction.into_iter();
            let mut say_fraction = |into: &mut Settings| {
                fraction
                    .by_ref()
                    .for_each(|count| into.count_of(FRACTION, count))
            };
            for (name, value) in resolved(&pattern) {
                if name == "timeZoneName" {
                    say_fraction(&mut into);
                }
                into.say(name, value);
            }
            say_fraction(&mut into);
            // What `temporal` makes formats of others of.
            for name in DAY.iter().chain(&TIME).chain(&["era", "timeZoneName"]) {
                if let Some(value) = read.word(name) {
                    into.say(&format!("#{name}"), value);
                }
            }
            if let Some(count) = read.count(FRACTION) {
                into.count_of(&format!("#{FRACTION}"), count);
            }
        }
    }
    into.say("#hourCycle", cycle.name());
    into.say("#ownCycle", own_cycle.name());
    into.say("#pattern", &written(&pattern));
    if let Some(numbers) = numbers {
        into.say("#numbers", numbers);
    }
    Ok(into)
}

fn language(tag: &str) -> String {
    tag.split('-').next().expect("a first part").to_owned()
}

fn has(read: &Settings, names: &[&str]) -> bool {
    names.iter().any(|name| read.word(name).is_some())
}

/// §11.1.2, steps 33 to 44, and §11.5.1 GetDateTimeFormat ( formats, matcher, options, required, defaults, inherit ).
fn asked(read: &Settings, service: Service) -> Result<Asked, Refused> {
    let invalid = |name: &str| Refused::Type(format!("Invalid option : {name}"));
    let width = |name: &str| {
        let own = read.word(name)?;
        WIDTHS.iter().position(|width| *width == own)
    };
    let (date, time) = (width("dateStyle"), width("timeStyle"));
    let has = |names: &[&str]| has(read, names);
    let has_fraction = read.count(FRACTION).is_some();
    if date.is_some() || time.is_some() {
        if has(&DAY) || has(&TIME) || has(&["era", "timeZoneName"]) || has_fraction {
            return Err(invalid("option"));
        }
        return match service {
            Service::Day if time.is_some() => Err(invalid("timeStyle")),
            Service::Time if date.is_some() => Err(invalid("dateStyle")),
            _ => Ok(Asked::Styles(date, time)),
        };
    }
    if read
        .word("timeZoneName")
        .is_some_and(|name| name.ends_with("Generic"))
    {
        return Err(Refused::Gap(
            "a date with the generic name of its time zone",
        ));
    }
    let mut skeleton = String::new();
    for name in DAY.iter().chain(&TIME).chain(&["era", "timeZoneName"]) {
        if let Some(value) = read.word(name) {
            skeleton += letters(name, value);
        }
    }
    skeleton += &"S".repeat(read.count(FRACTION).unwrap_or(0) as usize);
    let (has_day, has_time) = (has(&DAY), has(&TIME) || has_fraction);
    let needs_default = match service {
        Service::Day => !has_day,
        Service::Time => !has_time,
        _ => !has_day && !has_time,
    };
    if needs_default {
        skeleton += match service {
            Service::Time => "Hms",
            Service::Date | Service::Zoned => "yMdHms",
            _ => "yMd",
        };
        if service == Service::Zoned && read.word("timeZoneName").is_none() {
            skeleton.push('z');
        }
    }
    Ok(Asked::Fields(skeleton))
}

/// The cycle that an hour of the format would have, whether it has one or not.
pub fn cycle(settings: &Settings, name: &str) -> HourCycle {
    let cycle = settings.word(name).and_then(HourCycle::of);
    cycle.expect("every format has it")
}

pub fn made(settings: &Settings) -> DateTimeFormat {
    let word = |name: &str| settings.word(name).expect("every format has it");
    DateTimeFormat {
        locale: locale(settings),
        calendar: Calendar::of(word("calendar")).expect("a calendar that was settled"),
        system: word("numberingSystem").to_owned(),
        zone: Zone::parse(word("timeZone")).expect("a zone that was settled"),
        pattern: items(word("#pattern")),
        numbers: settings.word("#numbers").map(str::to_owned),
    }
}

impl Formats {
    pub fn date(&mut self, settings: &str) -> Arc<DateTimeFormat> {
        remember(&mut self.dates, settings, || {
            Arc::new(made(&Settings::of(settings)))
        })
    }
}

/// The format and the time value that the first argument is formatted by: §11.5.11 ToDateTimeFormattable ( value ), and now where there is
/// none.
fn time(s: &mut Step<'_, '_>, settings: &str) -> Result<(Arc<DateTimeFormat>, i64), Next> {
    let v = s.at(A);
    if temporal::is_temporal(s, v) {
        return temporal::handled(s, settings, v);
    }
    let format = s.interpreter.formats.date(settings);
    if s.stage() == 0 {
        if s.at(A) == Value::UNDEFINED {
            let now = s.interpreter.now(s.mem);
            return Ok((format, now as i64));
        }
        return Err(s.convert(Unary::Number, A, 1));
    }
    let t = clip(s.number(A));
    match t.is_nan() {
        true => Err(s.range_error("Invalid time value")),
        false => Ok((format, t as i64)),
    }
}

/// §11.3.5 Intl.DateTimeFormat.prototype.formatRange ( startDate, endDate ), and formatRangeToParts where `data` is 1.
pub fn range(s: &mut Step<'_, '_>) -> Next {
    let has_parts = s.data() == 1;
    let name = if has_parts {
        "formatRangeToParts"
    } else {
        "formatRange"
    };
    let settings = need!(own_settings(s, Service::DateTimeFormat, name));
    let given = [s.at(A), s.at(B)];
    match s.stage() {
        0 if given.contains(&Value::UNDEFINED) => return s.type_error("Invalid time value"),
        0 if !temporal::is_temporal(s, given[0]) => return s.convert(Unary::Number, A, 1),
        0 | 1 if !temporal::is_temporal(s, given[1]) => return s.convert(Unary::Number, B, 2),
        _ => {}
    }
    // §11.5.13 SameTemporalType ( x, y ).
    let kinds = given.map(|v| crate::builtins::temporal::kind_of(s.mem, v));
    if kinds[0] != kinds[1] {
        return temporal::unfit(s, given[1]);
    }
    let handled = given.map(|v| match kinds[0] {
        Some(_) => temporal::handled(s, &settings, v),
        None => {
            let t = clip(v.as_number().expect("it was converted"));
            match t.is_nan() {
                true => Err(s.range_error("Invalid time value")),
                false => Ok((s.interpreter.formats.date(&settings), t as i64)),
            }
        }
    });
    let [from, to] = handled;
    let ((format, from), (_, to)) = (need!(from), need!(to));
    let cycle = cycle(&Settings::of(&settings), "#hourCycle");
    let ranges = RangeFormat::new(DateTimeFormat::clone(&format), cycle);
    s.work.charge(8);
    let parts = ranges.parts(from, to).unwrap_or_else(|| {
        let parts = format.parts(from).into_iter();
        parts.map(|part| (part, Source::Shared)).collect()
    });
    super::ranged(s, parts, has_parts)
}

/// §11.3.4 Intl.DateTimeFormat.prototype.formatToParts ( date ).
pub fn parts(s: &mut Step<'_, '_>) -> Next {
    let settings = need!(own_settings(s, Service::DateTimeFormat, "formatToParts"));
    let (format, time) = need!(time(s, &settings));
    let parts = format.parts(time);
    Next::Return(s.interpreter.parts(s.mem, &parts))
}

/// §11.5.3 DateTime Format Functions.
pub fn format(s: &mut Step<'_, '_>) -> Next {
    let settings = bound_settings(s);
    let (format, time) = need!(time(s, &settings));
    let parts = format.parts(time);
    joined(s, &parts)
}

/// §20.4.1 Date.prototype.toLocaleString ( [ locales [ , options ] ] ) and its like, of a time value.
pub fn to_locale_text(s: &mut Step<'_, '_>, service: Service, time: Value) -> Next {
    if time.as_number().is_some_and(f64::is_nan) {
        return Next::Return(text::of_str(s.mem, "Invalid Date"));
    }
    match s.stage() {
        0 => {
            let given = [s.at(A), s.at(A + 1)];
            settle(s, service, given, OWN, 1)
        }
        _ => {
            let settings = s.string(OWN);
            let format = s.interpreter.formats.date(&settings);
            s.work.charge(1);
            Next::Return(figured(s.mem, &[time], Sort::Text, |mem, t| {
                let text = match t[0].is_nan() {
                    true => "Invalid Date".to_owned(),
                    false => format.format(t[0] as i64),
                };
                text::of_str(mem, &text)
            }))
        }
    }
}
