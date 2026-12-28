//! What a constructor of `Intl` is given, read in the order of the standard, and what it makes of it: ECMA-402 §9.2 Abstract
//! Operations, §11.1.2 CreateDateTimeFormat, §16.1.2 SetNumberFormatUnitOptions and §16.1.3 SetNumberFormatDigitOptions.

use crate::assumed::Assumed;
use crate::convert::Unary;
use crate::date::Person;
use crate::machine::native::{A, B, C, D, OWN};
use crate::machine::{Next, Step};
use crate::need;
use crate::object::{Class, ObjectValue};
use crate::property::Key;
use crate::realm::key_of;
use crate::store::Name;
use crate::text;
use renderer_heap::Value;
use renderer_locale::calendar::HOUR_CYCLES;
use renderer_locale::info::DAYS;
use renderer_locale::resolve;
use renderer_locale::tag::{self, Tag};
use renderer_locale::zone::Zone;

/// Whose settings are read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Service {
    NumberFormat,
    PluralRules,
    DateTimeFormat,
    Collator,
    ListFormat,
    RelativeTimeFormat,
    Locale,
    Segmenter,
    DisplayNames,
    DurationFormat,
    /// ECMA-402 §20.4 Properties of the Date Prototype Object: toLocaleString, toLocaleDateString and toLocaleTimeString.
    Date,
    Day,
    Time,
    /// The same of a Temporal.ZonedDateTime, which has a time zone.
    Zoned,
}

impl Service {
    const ALL: [Service; 14] = [
        Service::NumberFormat,
        Service::PluralRules,
        Service::DateTimeFormat,
        Service::Collator,
        Service::ListFormat,
        Service::RelativeTimeFormat,
        Service::Locale,
        Service::Segmenter,
        Service::DisplayNames,
        Service::DurationFormat,
        Service::Date,
        Service::Day,
        Service::Time,
        Service::Zoned,
    ];

    pub fn of(v: Value) -> Service {
        Service::ALL[v.as_int().expect("the number of a service") as usize]
    }

    pub fn value(self) -> Value {
        Value::int(self as i32)
    }

    pub fn name(self) -> &'static str {
        match self {
            Service::NumberFormat => "Intl.NumberFormat",
            Service::PluralRules => "Intl.PluralRules",
            Service::Collator => "Intl.Collator",
            Service::ListFormat => "Intl.ListFormat",
            Service::RelativeTimeFormat => "Intl.RelativeTimeFormat",
            Service::Locale => "Intl.Locale",
            Service::Segmenter => "Intl.Segmenter",
            Service::DisplayNames => "Intl.DisplayNames",
            Service::DurationFormat => "Intl.DurationFormat",
            _ => "Intl.DateTimeFormat",
        }
    }

    /// Whether its options are an object or nothing.
    fn wants_object(self) -> bool {
        matches!(
            self,
            Service::ListFormat
                | Service::Segmenter
                | Service::DisplayNames
                | Service::DurationFormat
        )
    }

    fn reads(self) -> &'static [Read] {
        match self {
            Service::NumberFormat => NUMBER,
            Service::PluralRules => PLURAL,
            Service::Collator => COLLATOR,
            Service::ListFormat => LIST,
            Service::RelativeTimeFormat => RELATIVE,
            Service::Locale => LOCALE,
            Service::Segmenter => SEGMENTER,
            Service::DisplayNames => NAMES,
            Service::DurationFormat => DURATION,
            _ => DATE,
        }
    }
}

/// What the value of an option becomes.
#[derive(Clone, Copy)]
enum Want {
    Word(&'static [&'static str]),
    Truth,
    /// ECMA-402 §9.2.15 GetNumberOption ( options, property, minimum, maximum, fallback ).
    Count(f64, f64),
    /// A `type` of UTS #35.
    Type,
    /// The number of a day of the week, or a `type`: ECMA-402 §15.5.15 WeekdayToString ( fw ).
    Day,
    /// A part of a tag that this holds for.
    Part(fn(&str) -> bool),
    Currency,
    Unit,
    /// ECMA-402 §9.2.14 GetBooleanOrStringNumberFormatOption ( options, property, stringValues, fallback ).
    Grouping,
    Zone,
    /// Kept as it is, and converted later by a `Digits` of its number.
    Raw(usize),
    /// ECMA-402 §9.2.16 DefaultNumberOption ( value, minimum, maximum, fallback ).
    Digits(usize),
}

struct Read {
    name: &'static str,
    want: Want,
}

const fn read(name: &'static str, want: Want) -> Read {
    Read { name, want }
}

const MATCHER: Read = read("localeMatcher", Want::Word(&["lookup", "best fit"]));
const DIGITS: [&str; 4] = [
    "minimumFractionDigits",
    "maximumFractionDigits",
    "minimumSignificantDigits",
    "maximumSignificantDigits",
];
const INCREMENTS: [f64; 15] = [
    1.0, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 250.0, 500.0, 1000.0, 2000.0, 2500.0,
    5000.0,
];
const MODES: &[&str] = &[
    "ceil",
    "floor",
    "expand",
    "trunc",
    "halfCeil",
    "halfFloor",
    "halfExpand",
    "halfTrunc",
    "halfEven",
];

const NOTATION: Read = read(
    "notation",
    Want::Word(&["standard", "scientific", "engineering", "compact"]),
);
const COMPACT: Read = read("compactDisplay", Want::Word(&["short", "long"]));
const WHOLE: Read = read("minimumIntegerDigits", Want::Count(1.0, 21.0));
const INCREMENT: Read = read("roundingIncrement", Want::Count(1.0, 5000.0));
const MODE: Read = read("roundingMode", Want::Word(MODES));
const PRIORITY: Read = read(
    "roundingPriority",
    Want::Word(&["auto", "morePrecision", "lessPrecision"]),
);
const ZEROS: Read = read(
    "trailingZeroDisplay",
    Want::Word(&["auto", "stripIfInteger"]),
);

const NUMBER: &[Read] = &[
    MATCHER,
    read("numberingSystem", Want::Type),
    read(
        "style",
        Want::Word(&["decimal", "percent", "currency", "unit"]),
    ),
    read("currency", Want::Currency),
    read(
        "currencyDisplay",
        Want::Word(&["code", "symbol", "narrowSymbol", "name"]),
    ),
    read("currencySign", Want::Word(&["standard", "accounting"])),
    read("unit", Want::Unit),
    read("unitDisplay", Want::Word(&["short", "narrow", "long"])),
    NOTATION,
    WHOLE,
    read(DIGITS[0], Want::Raw(0)),
    read(DIGITS[1], Want::Raw(1)),
    read(DIGITS[2], Want::Raw(2)),
    read(DIGITS[3], Want::Raw(3)),
    INCREMENT,
    MODE,
    PRIORITY,
    ZEROS,
    read(DIGITS[2], Want::Digits(2)),
    read(DIGITS[3], Want::Digits(3)),
    read(DIGITS[0], Want::Digits(0)),
    read(DIGITS[1], Want::Digits(1)),
    COMPACT,
    read("useGrouping", Want::Grouping),
    read(
        "signDisplay",
        Want::Word(&["auto", "never", "always", "exceptZero", "negative"]),
    ),
];

const PLURAL: &[Read] = &[
    MATCHER,
    read("type", Want::Word(&["cardinal", "ordinal"])),
    NOTATION,
    COMPACT,
    WHOLE,
    read(DIGITS[0], Want::Raw(0)),
    read(DIGITS[1], Want::Raw(1)),
    read(DIGITS[2], Want::Raw(2)),
    read(DIGITS[3], Want::Raw(3)),
    INCREMENT,
    MODE,
    PRIORITY,
    ZEROS,
    read(DIGITS[2], Want::Digits(2)),
    read(DIGITS[3], Want::Digits(3)),
    read(DIGITS[0], Want::Digits(0)),
    read(DIGITS[1], Want::Digits(1)),
];

const WORDS: Want = Want::Word(&["narrow", "short", "long"]);
const NUMBERS: Want = Want::Word(&["2-digit", "numeric"]);
const WIDTHS: Want = Want::Word(&["full", "long", "medium", "short"]);

const DATE: &[Read] = &[
    MATCHER,
    read("calendar", Want::Type),
    read("numberingSystem", Want::Type),
    read("hour12", Want::Truth),
    read("hourCycle", Want::Word(&HOUR_CYCLES)),
    read("timeZone", Want::Zone),
    read("weekday", WORDS),
    read("era", WORDS),
    read("year", NUMBERS),
    read(
        "month",
        Want::Word(&["2-digit", "numeric", "narrow", "short", "long"]),
    ),
    read("day", NUMBERS),
    read("dayPeriod", WORDS),
    read("hour", NUMBERS),
    read("minute", NUMBERS),
    read("second", NUMBERS),
    read("fractionalSecondDigits", Want::Count(1.0, 3.0)),
    read(
        "timeZoneName",
        Want::Word(&[
            "short",
            "long",
            "shortOffset",
            "longOffset",
            "shortGeneric",
            "longGeneric",
        ]),
    ),
    read("formatMatcher", Want::Word(&["basic", "best fit"])),
    read("dateStyle", WIDTHS),
    read("timeStyle", WIDTHS),
];

const COLLATOR: &[Read] = &[
    read("usage", Want::Word(&["sort", "search"])),
    MATCHER,
    read("collation", Want::Type),
    read("numeric", Want::Truth),
    read("caseFirst", Want::Word(&["upper", "lower", "false"])),
    read(
        "sensitivity",
        Want::Word(&["base", "accent", "case", "variant"]),
    ),
    read("ignorePunctuation", Want::Truth),
];

const STYLE: Want = Want::Word(&["long", "short", "narrow"]);

const LIST: &[Read] = &[
    MATCHER,
    read("type", Want::Word(&["conjunction", "disjunction", "unit"])),
    read("style", STYLE),
];

const SEGMENTER: &[Read] = &[
    MATCHER,
    read("granularity", Want::Word(&["grapheme", "word", "sentence"])),
];

const NAMES: &[Read] = &[
    MATCHER,
    read("style", Want::Word(&["narrow", "short", "long"])),
    read(
        "type",
        Want::Word(&[
            "language",
            "region",
            "script",
            "currency",
            "calendar",
            "dateTimeField",
        ]),
    ),
    read("fallback", Want::Word(&["code", "none"])),
    read("languageDisplay", Want::Word(&["dialect", "standard"])),
];

const NAMED: Want = STYLE;
const FRACTIONS: Want = Want::Word(&["long", "short", "narrow", "numeric"]);
const CLOCK: Want = Want::Word(&["long", "short", "narrow", "numeric", "2-digit"]);
const DISPLAY: Want = Want::Word(&["auto", "always"]);

const DURATION: &[Read] = &[
    MATCHER,
    read("numberingSystem", Want::Type),
    read("style", Want::Word(&["long", "short", "narrow", "digital"])),
    read("years", NAMED),
    read("yearsDisplay", DISPLAY),
    read("months", NAMED),
    read("monthsDisplay", DISPLAY),
    read("weeks", NAMED),
    read("weeksDisplay", DISPLAY),
    read("days", NAMED),
    read("daysDisplay", DISPLAY),
    read("hours", CLOCK),
    read("hoursDisplay", DISPLAY),
    read("minutes", CLOCK),
    read("minutesDisplay", DISPLAY),
    read("seconds", CLOCK),
    read("secondsDisplay", DISPLAY),
    read("milliseconds", FRACTIONS),
    read("millisecondsDisplay", DISPLAY),
    read("microseconds", FRACTIONS),
    read("microsecondsDisplay", DISPLAY),
    read("nanoseconds", FRACTIONS),
    read("nanosecondsDisplay", DISPLAY),
    read("fractionalDigits", Want::Count(0.0, 9.0)),
];

const RELATIVE: &[Read] = &[
    MATCHER,
    read("numberingSystem", Want::Type),
    read("style", STYLE),
    read("numeric", Want::Word(&["always", "auto"])),
];

/// ECMA-402 §15.1.2 UpdateLanguageId ( tag, options ), then §15.1.1 Intl.Locale ( tag [ , options ] ).
const LOCALE: &[Read] = &[
    read("language", Want::Part(tag::is_language)),
    read("script", Want::Part(tag::is_script)),
    read("region", Want::Part(tag::is_region)),
    read(
        "variants",
        Want::Part(|given| given.split('-').all(tag::is_variant)),
    ),
    read("calendar", Want::Type),
    read("collation", Want::Type),
    read("firstDayOfWeek", Want::Day),
    read("hourCycle", Want::Word(&HOUR_CYCLES)),
    read("caseFirst", Want::Word(&["upper", "lower", "false"])),
    read("numeric", Want::Truth),
    read("numberingSystem", Want::Type),
];

/// Names with values, in an order: what was read, and what an object of `Intl` has in its slots. Its text is what the heap keeps.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Settings(Vec<(String, Setting)>);

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Setting {
    Word(String),
    Count(i32),
    Truth(bool),
}

impl Settings {
    /// Each value is behind a letter that says what it is.
    pub fn text(&self) -> String {
        let line = |(name, value): &(String, Setting)| match value {
            Setting::Word(word) => format!("{name}\tw{word}\n"),
            Setting::Count(count) => format!("{name}\tc{count}\n"),
            Setting::Truth(truth) => format!("{name}\tt{truth}\n"),
        };
        self.0.iter().map(line).collect()
    }

    pub fn of(text: &str) -> Settings {
        let of = text.lines().map(|line| {
            let (name, value) = line.split_once('\t').expect("a name and a value");
            let value = match value.split_at(1) {
                ("w", word) => Setting::Word(word.to_owned()),
                ("c", count) => Setting::Count(count.parse().expect("a number")),
                (_, truth) => Setting::Truth(truth == "true"),
            };
            (name.to_owned(), value)
        });
        Settings(of.collect())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Setting)> {
        self.0.iter().map(|(name, value)| (&name[..], value))
    }

    pub fn set(&mut self, name: &str, value: Setting) {
        self.0.push((name.to_owned(), value));
    }

    /// The same with another value.
    pub fn with(mut self, name: &str, value: Setting) -> Settings {
        let own = self.0.iter_mut().find(|(own, _)| own == name);
        own.expect("a setting that there is").1 = value;
        self
    }

    pub fn say(&mut self, name: &str, word: &str) {
        self.set(name, Setting::Word(word.to_owned()));
    }

    pub fn count_of(&mut self, name: &str, count: i32) {
        self.set(name, Setting::Count(count));
    }

    fn find(&self, name: &str) -> Option<&Setting> {
        self.0
            .iter()
            .find(|(own, _)| own == name)
            .map(|(_, value)| value)
    }

    pub fn word(&self, name: &str) -> Option<&str> {
        self.find(name).map(|value| match value {
            Setting::Word(word) => &word[..],
            _ => unreachable!("{name} is a word"),
        })
    }

    pub fn count(&self, name: &str) -> Option<i32> {
        self.find(name).map(|value| match value {
            Setting::Count(count) => *count,
            _ => unreachable!("{name} is a number"),
        })
    }

    /// Of a setting that is false or a word.
    pub fn truth_or_word(&self, name: &str) -> Option<Result<&str, bool>> {
        self.find(name).map(|value| match value {
            Setting::Word(word) => Ok(&word[..]),
            Setting::Truth(truth) => Err(*truth),
            Setting::Count(_) => unreachable!("{name} is no number"),
        })
    }

    pub fn append(&mut self, mut other: Settings) {
        self.0.append(&mut other.0);
    }

    pub fn truth(&self, name: &str) -> Option<bool> {
        self.find(name).map(|value| match value {
            Setting::Truth(truth) => *truth,
            _ => unreachable!("{name} is true or false"),
        })
    }

    /// Whether the digits behind the point, and the significant ones, are asked for: §16.1.3, steps 14 to 18.
    pub fn needs_digits(&self, given: [bool; 4]) -> (bool, bool) {
        if self.word("roundingPriority").unwrap_or("auto") != "auto" {
            return (true, true);
        }
        let has_significant = given[2] || given[3];
        let has_fraction = given[0] || given[1];
        let is_compact = self.word("notation") == Some("compact");
        (
            !has_significant && (has_fraction || !is_compact),
            has_significant,
        )
    }
}

/// Why a constructor throws.
pub enum Refused {
    Type(String),
    Range(String),
    /// What is not built.
    Gap(&'static str),
}

impl Step<'_, '_> {
    pub fn refused(&mut self, why: Refused) -> Next {
        match why {
            Refused::Type(text) => self.type_error(&text),
            Refused::Range(text) => self.range_error(&text),
            Refused::Gap(gap) => Next::Gap(gap),
        }
    }

    /// The characters of a cell's text.
    pub fn string(&self, cell: usize) -> String {
        String::from_utf16_lossy(&text::units(
            self.interpreter.store,
            self.mem,
            self.at(cell),
        ))
    }

    pub fn set_string(&mut self, cell: usize, string: &str) {
        let v = text::of_str(self.mem, string);
        self.set(cell, v);
    }
}

/// ECMA-402 §9.2.1 CanonicalizeLocaleList ( locales ), as a text with a line for each.
pub fn locales(s: &mut Step<'_, '_>) -> Next {
    const TAGS: usize = OWN;
    const OF: usize = OWN + 1;
    const LENGTH: usize = OWN + 2;
    const AT: usize = OWN + 3;
    const NOW: usize = OWN + 4;
    /// The stage of one that is no list.
    const ONE: i32 = 10;
    match s.stage() {
        0 => {
            s.set(TAGS, Value::name(Name::EMPTY.0));
            let given = s.at(A);
            if given == Value::UNDEFINED {
                return Next::Return(s.at(TAGS));
            }
            if text::is_text(given) {
                return s.give(NOW, given, ONE);
            }
            if let Some(own) = super::tag_of(s.mem, given) {
                return s.give(NOW, own, ONE);
            }
            if given == Value::NULL {
                return s.type_error("Cannot convert undefined or null to object");
            }
            let of = need!(s.to_object(given));
            if s.mem.get(of).is(Class::Text) {
                return s.give(NOW, given, ONE);
            }
            s.set(OF, Value::object(of));
            s.get_name(Value::object(of), Name::LENGTH, LENGTH, 1)
        }
        1 => {
            s.set(AT, Value::int(0));
            s.convert(Unary::Length, LENGTH, 2)
        }
        2 if s.number(AT) >= s.number(LENGTH) => Next::Return(s.at(TAGS)),
        2 => {
            let key = s.key_at(s.number(AT));
            s.work.charge(1);
            s.has(s.object(OF), key, NOW, 3)
        }
        3 if s.at(NOW) != Value::TRUE => s.to(5),
        3 => {
            let key = s.key_at(s.number(AT));
            s.get(s.at(OF), key, NOW, 4)
        }
        4 => {
            let v = need!(s.assume(s.at(NOW), Assumed::Looked));
            if let Some(own) = super::tag_of(s.mem, v) {
                return s.give(NOW, own, ONE + 1);
            }
            if !text::is_text(v) && v.as_object().is_none() {
                return s.type_error("Language ID should be string or object.");
            }
            s.convert(Unary::Text, NOW, ONE + 1)
        }
        5 => {
            let next = s.number(AT) + 1.0;
            s.set_number(AT, next);
            s.to(2)
        }
        ONE => s.convert(Unary::Text, NOW, ONE + 1),
        _ => {
            let given = s.string(NOW);
            let Some(tag) = Tag::parse(&given) else {
                return s.range_error(&format!("Invalid language tag: {given}"));
            };
            let tag = tag.canonical().to_string();
            let mut tags = s.string(TAGS);
            s.work.charge(tags.len() as u64);
            if !tags.lines().any(|other| other == tag) {
                tags += &tag;
                tags.push('\n');
                s.set_string(TAGS, &tags);
            }
            // What is no list has no object.
            match s.frame[OF].as_object() {
                Some(_) => s.to(5),
                None => Next::Return(s.at(TAGS)),
            }
        }
    }
}

/// Reads the options of a service, the third argument, and gives the text of the `Settings` that hold for the locales and the options
/// before it. The fourth one is the time zone of a `Service::Zoned`.
pub fn settings(s: &mut Step<'_, '_>) -> Next {
    const TAGS: usize = OWN;
    const OF: usize = OWN + 1;
    const AT: usize = OWN + 2;
    const NOW: usize = OWN + 3;
    const RAW: usize = OWN + 4;
    const READ: usize = OWN + 8;
    let service = Service::of(s.at(C));
    match s.stage() {
        0 => {
            for i in 0..4 {
                s.set(RAW + i, Value::UNDEFINED);
            }
            s.set(READ, Value::name(Name::EMPTY.0));
            let locales = s.interpreter.loose(s.mem, "intl locales", Value::UNDEFINED);
            let given = [s.at(A)];
            s.call(locales, Value::UNDEFINED, &given, TAGS, 1)
        }
        1 if s.at(B) == Value::UNDEFINED && service != Service::DisplayNames => s.to(9),
        // ECMA-402 §9.2.11 GetOptionsObject ( options ).
        1 if service.wants_object() && s.at(B).as_object().is_none() => {
            s.type_error("invalid_argument")
        }
        1 if s.at(B) == Value::NULL => {
            s.type_error(&format!("{} called on null or undefined", service.name()))
        }
        1 => {
            let of = need!(s.to_object(s.at(B)));
            s.set(OF, Value::object(of));
            s.give(AT, Value::int(0), 2)
        }
        2 => {
            let at = s.number(AT) as usize;
            let Some(read) = service.reads().get(at) else {
                return s.to(9);
            };
            if let Want::Digits(i) = read.want {
                let given = [0, 1, 2, 3].map(|i| s.at(RAW + i) != Value::UNDEFINED);
                let (fraction, significant) = Settings::of(&s.string(READ)).needs_digits(given);
                let is_needed = if i < 2 { fraction } else { significant };
                return match is_needed && given[i] {
                    true => s.convert(Unary::Number, RAW + i, 4),
                    false => s.to(5),
                };
            }
            let key = Key::Name(key_of(s.interpreter.store, read.name));
            s.get(s.at(OF), key, NOW, 3)
        }
        3 => {
            let v = s.at(NOW);
            let read = &service.reads()[s.number(AT) as usize];
            if v == Value::UNDEFINED {
                return missing(s, READ, read, service);
            }
            match read.want {
                // ECMA-402 §15.4.1 CreateDateTimeFormat of proposal-temporal, step 29.
                Want::Zone if service == Service::Zoned => {
                    let own = s.string(D);
                    s.type_error(&format!("Invalid time zone specified: {own}"))
                }
                Want::Raw(i) => {
                    s.set(RAW + i, v);
                    s.to(5)
                }
                Want::Truth | Want::Grouping => {
                    let v = need!(s.assume(v, Assumed::Looked));
                    let is_true = need!(s.truth(v));
                    if matches!(read.want, Want::Grouping) && is_true && v != Value::TRUE {
                        return s.convert(Unary::Text, NOW, 4);
                    }
                    let value = match read.want {
                        Want::Grouping if is_true => Setting::Word("always".to_owned()),
                        _ => Setting::Truth(is_true),
                    };
                    keep(s, READ, read.name, value)
                }
                Want::Count(..) => s.convert(Unary::Number, NOW, 4),
                _ => s.convert(Unary::Text, NOW, 4),
            }
        }
        4 => {
            let read = &service.reads()[s.number(AT) as usize];
            let value = match read.want {
                Want::Digits(i) => digits(&Settings::of(&s.string(READ)), i, s.number(RAW + i)),
                Want::Count(least, most) => counted(read.name, s.number(NOW), least, most),
                _ => chosen(read, &s.string(NOW), service),
            };
            match value {
                Ok(Some(value)) => keep(s, READ, read.name, value),
                Ok(None) => s.to(5),
                Err(why) => s.refused(why),
            }
        }
        5 => {
            let at = s.number(AT);
            if service == Service::DurationFormat {
                let read = Settings::of(&s.string(READ));
                if !super::duration::is_valid(&read, service.reads()[at as usize].name) {
                    let shown = s.show(s.at(OF));
                    return s.range_error(&format!("Invalid object : {shown}"));
                }
            }
            s.set_number(AT, at + 1.0);
            s.to(2)
        }
        _ => {
            let (tags, read) = (s.string(TAGS), s.string(READ));
            let key = format!("{service:?}\n{tags}\n{read}");
            if let Some(settled) = s.interpreter.formats.settled.get(&key) {
                return Next::Return(text::of_str(s.mem, settled));
            }
            let tags: Vec<&str> = tags.lines().collect();
            let person = &s.interpreter.person;
            let read = Settings::of(&read);
            match settled(service, &tags, person, &read) {
                Ok(settings) => {
                    let settled = &mut s.interpreter.formats.settled;
                    let text = super::remember(settled, &key, || settings.text());
                    Next::Return(text::of_str(s.mem, &text))
                }
                Err(why) => s.refused(why),
            }
        }
    }
}

/// What holds for the canonical tags of locales and what was read of the options.
pub fn settled(
    service: Service,
    tags: &[&str],
    person: &Person,
    read: &Settings,
) -> Result<Settings, Refused> {
    match service {
        Service::NumberFormat => super::number::settled(tags, person, read),
        Service::PluralRules => super::plural::settled(tags, person, read),
        Service::Collator => super::collator::settled(tags, person, read),
        Service::ListFormat => super::list::settled(tags, person, read),
        Service::RelativeTimeFormat => super::relative::settled(tags, person, read),
        Service::Segmenter => super::segmenter::settled(tags, person, read),
        Service::DisplayNames => super::names::settled(tags, person, read),
        Service::DurationFormat => super::duration::settled(tags, person, read),
        Service::Locale => super::locale::settled(tags[0], read),
        _ => super::date::settled(tags, person, read, service),
    }
}

fn keep(s: &mut Step<'_, '_>, into: usize, name: &str, value: Setting) -> Next {
    let mut read = Settings::of(&s.string(into));
    read.set(name, value);
    s.set_string(into, &read.text());
    s.to(5)
}

/// An option that is not given, though the style needs it.
fn missing(s: &mut Step<'_, '_>, read: usize, option: &Read, service: Service) -> Next {
    let style = Settings::of(&s.string(read));
    let needs = |name: &str| service == Service::NumberFormat && style.word("style") == Some(name);
    match option.want {
        Want::Currency if needs("currency") => {
            s.type_error("Currency code is required with currency style.")
        }
        Want::Unit if needs("unit") => {
            s.type_error("Invalid unit argument for Intl.NumberFormat() ''")
        }
        _ if service == Service::DisplayNames && option.name == "type" => {
            s.type_error("invalid_argument")
        }
        _ => s.to(5),
    }
}

/// ECMA-402 §9.2.13 GetOption ( options, property, type, values, default ) of a text, and what the option asks of it besides.
fn chosen(read: &Read, given: &str, service: Service) -> Result<Option<Setting>, Refused> {
    let name = read.name;
    let word = |word: &str| Ok(Some(Setting::Word(word.to_owned())));
    match read.want {
        Want::Word(all) => match all.contains(&given) {
            true => word(given),
            false => Err(out_of_range(given, service, name)),
        },
        Want::Grouping => match given {
            "true" | "false" => Ok(None),
            "min2" | "auto" | "always" => word(given),
            _ => Err(out_of_range(given, service, name)),
        },
        Want::Type if tag::is_type(given) => {
            let key = match name {
                "calendar" => "ca",
                "collation" => "co",
                _ => "nu",
            };
            word(&tag::canonical_type(key, given))
        }
        Want::Type if service == Service::Locale => Err(super::locale::refused()),
        Want::Type => Err(Refused::Range(format!("Invalid {name} : {given}"))),
        Want::Day => {
            let given = match given {
                "0" | "7" => "sun",
                "1" | "2" | "3" | "4" | "5" | "6" => DAYS[usize::from(given.as_bytes()[0] - b'1')],
                _ => given,
            };
            match tag::is_type(given) {
                true => word(given),
                false => Err(super::locale::refused()),
            }
        }
        Want::Part(is_it) if is_it(given) => word(given),
        Want::Part(_) => Err(super::locale::refused()),
        Want::Currency if given.len() == 3 && given.bytes().all(|b| b.is_ascii_alphabetic()) => {
            word(&given.to_ascii_uppercase())
        }
        Want::Currency => Err(Refused::Range(format!("Invalid currency code : {given}"))),
        Want::Unit => match is_unit(given) {
            true => word(given),
            false => {
                let text = format!("Invalid unit argument for Intl.NumberFormat() '{given}'");
                Err(Refused::Range(text))
            }
        },
        Want::Zone => match Zone::parse(given) {
            Some(zone) => word(&zone.name),
            None => Err(Refused::Range(format!(
                "Invalid time zone specified: {given}"
            ))),
        },
        _ => unreachable!("{name} is no text"),
    }
}

/// ECMA-402 §6.6.1 IsWellFormedUnitIdentifier ( unitIdentifier ).
fn is_unit(given: &str) -> bool {
    let is_known = |unit: &str| resolve::list("units").any(|other| other == unit);
    match given.split_once("-per-") {
        _ if is_known(given) => true,
        Some((of, per)) => is_known(of) && is_known(per),
        None => false,
    }
}

fn out_of_range(given: &str, service: Service, name: &str) -> Refused {
    let service = match service {
        Service::Locale => "locale",
        _ => service.name(),
    };
    Refused::Range(format!(
        "Value {given} out of range for {service} options property {name}"
    ))
}

fn counted(name: &str, given: f64, least: f64, most: f64) -> Result<Option<Setting>, Refused> {
    let is_within = given >= least && given <= most;
    let count = given.floor();
    if !is_within || name == "roundingIncrement" && !INCREMENTS.contains(&count) {
        return Err(Refused::Range(format!("{name} value is out of range.")));
    }
    Ok(Some(Setting::Count(count as i32)))
}

/// One of `DIGITS`, the later of the significant ones being no less than the earlier.
fn digits(read: &Settings, i: usize, given: f64) -> Result<Option<Setting>, Refused> {
    let (least, most) = match i {
        0 | 1 => (0.0, 100.0),
        2 => (1.0, 21.0),
        _ => (read.count(DIGITS[2]).map_or(1.0, f64::from), 21.0),
    };
    counted(DIGITS[i], given, least, most)
}

/// §16.1.3 SetNumberFormatDigitOptions ( intlObj, options, mnfdDefault, mxfdDefault, notation ), steps 11 to 28: puts the digits
/// into the settings and gives what comes behind them.
pub fn settle_digits(
    into: &mut Settings,
    read: &Settings,
    defaults: (i32, i32),
) -> Result<Settings, Refused> {
    let increment = read.count("roundingIncrement").unwrap_or(1);
    // Chrome 159 has the default of the most digits stay where there is an increment, so that it is refused below, where step 9 lowers
    // it.
    let (least, most) = defaults;
    into.count_of(
        "minimumIntegerDigits",
        read.count("minimumIntegerDigits").unwrap_or(1),
    );
    let given = DIGITS.map(|name| read.count(name));
    let mut priority = read.word("roundingPriority").unwrap_or("auto");
    let (needs_fraction, needs_significant) = read.needs_digits(given.map(|count| count.is_some()));
    let mut fraction = needs_fraction.then_some((least, most));
    let mut significant =
        needs_significant.then(|| (given[2].unwrap_or(1), given[3].unwrap_or(21)));
    let too_few = || Refused::Range(format!("{} value is out of range.", DIGITS[1]));
    if needs_fraction {
        fraction = match (given[0], given[1]) {
            (None, None) => fraction,
            (Some(own), None) => Some((own, most.max(own))),
            (None, Some(own)) => Some((least.min(own), own)),
            (Some(own), Some(other)) if own <= other => Some((own, other)),
            _ => return Err(too_few()),
        };
    }
    if fraction.is_none() && significant.is_none() {
        (fraction, significant, priority) = (Some((0, 0)), Some((1, 2)), "morePrecision");
    }
    if increment != 1 {
        if priority != "auto" || significant.is_some() {
            return Err(Refused::Type(
                "RoundingType is not fractionDigits".to_owned(),
            ));
        }
        if fraction.is_some_and(|(least, most)| least != most) {
            return Err(too_few());
        }
    }
    for (names, count) in [(&DIGITS[..2], fraction), (&DIGITS[2..], significant)] {
        if let Some((least, most)) = count {
            into.count_of(names[0], least);
            into.count_of(names[1], most);
        }
    }
    let mut behind = Settings::default();
    behind.count_of("roundingIncrement", increment);
    behind.say(
        "roundingMode",
        read.word("roundingMode").unwrap_or("halfExpand"),
    );
    behind.say("roundingPriority", priority);
    behind.say(
        "trailingZeroDisplay",
        read.word("trailingZeroDisplay").unwrap_or("auto"),
    );
    Ok(behind)
}
