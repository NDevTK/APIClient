//! Dates as text: UTS #35 Part 4 §8 "Date Format Patterns", as ICU's `SimpleDateFormat` writes them.

use crate::calendar::Calendar;
use crate::data::{ALL, Locale};
use crate::number::{Part, part, written};
use crate::pattern::{Generator, Item, WIDTHS, items};
use crate::tag::Tag;
use crate::zone::{Zone, date};

/// ECMA-402 §11.1.2 CreateDateTimeFormat ( newTarget, locales, options, required, defaults ): how an hour is counted.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HourCycle {
    H11,
    H12,
    H23,
    H24,
}

impl HourCycle {
    pub const ALL: [(&str, HourCycle); 4] = [
        ("h11", HourCycle::H11),
        ("h12", HourCycle::H12),
        ("h23", HourCycle::H23),
        ("h24", HourCycle::H24),
    ];

    pub fn of(name: &str) -> Option<HourCycle> {
        HourCycle::ALL
            .into_iter()
            .find(|(own, _)| *own == name)
            .map(|(_, cycle)| cycle)
    }

    pub fn name(self) -> &'static str {
        let own = HourCycle::ALL.into_iter().find(|(_, cycle)| *cycle == self);
        own.expect("all are named").0
    }

    pub fn is_of_twelve(self) -> bool {
        matches!(self, HourCycle::H11 | HourCycle::H12)
    }

    fn letter(self) -> char {
        match self {
            HourCycle::H11 => 'K',
            HourCycle::H12 => 'h',
            HourCycle::H23 => 'H',
            HourCycle::H24 => 'k',
        }
    }

    fn of_letter(letter: char) -> Option<HourCycle> {
        HourCycle::ALL
            .into_iter()
            .map(|(_, cycle)| cycle)
            .find(|cycle| cycle.letter() == letter)
    }

    /// The one of a locale, by its region or that which its language likely has: UTS #35 Part 4 §4.4 "Time Data".
    pub fn of_locale(language: &str, region: &str) -> HourCycle {
        let of = ALL.text(&format!("hours/{language}-{region}"));
        let of = of.or_else(|| ALL.text(&format!("hours/{region}")));
        let of = of.unwrap_or_else(|| ALL.say("hours/001"));
        of.chars()
            .next()
            .and_then(HourCycle::of_letter)
            .unwrap_or(HourCycle::H23)
    }

    /// The one that `hour12` asks for.
    pub fn of_hour12(is_of_twelve: bool, own: HourCycle, region: &str) -> HourCycle {
        match is_of_twelve {
            _ if own.is_of_twelve() == is_of_twelve => own,
            true if region == "JP" => HourCycle::H11,
            true => HourCycle::H12,
            false => HourCycle::H23,
        }
    }
}

/// What a pattern is asked for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Asked {
    /// The letters of UTS #35 of each field, the hour's of whatever cycle.
    Fields(String),
    /// The places of a date's and of a time's width among `WIDTHS`.
    Styles(Option<usize>, Option<usize>),
}

/// The options of ECMA-402 §11.1.2 that name fields, each with its values and the letters of UTS #35 for them.
const OPTIONS: [(&str, &[(&str, &str)]); 10] = [
    (
        "era",
        &[("narrow", "GGGGG"), ("short", "GGG"), ("long", "GGGG")],
    ),
    ("year", &[("2-digit", "yy"), ("numeric", "y")]),
    (
        "month",
        &[
            ("2-digit", "MM"),
            ("numeric", "M"),
            ("narrow", "MMMMM"),
            ("short", "MMM"),
            ("long", "MMMM"),
        ],
    ),
    (
        "weekday",
        &[("narrow", "EEEEE"), ("short", "EEE"), ("long", "EEEE")],
    ),
    ("day", &[("2-digit", "dd"), ("numeric", "d")]),
    (
        "dayPeriod",
        &[("narrow", "BBBBB"), ("short", "B"), ("long", "BBBB")],
    ),
    ("hour", &[("2-digit", "HH"), ("numeric", "H")]),
    ("minute", &[("2-digit", "mm"), ("numeric", "m")]),
    ("second", &[("2-digit", "ss"), ("numeric", "s")]),
    (
        "timeZoneName",
        &[
            ("short", "z"),
            ("long", "zzzz"),
            ("shortOffset", "O"),
            ("longOffset", "OOOO"),
            ("shortGeneric", "v"),
            ("longGeneric", "vvvv"),
        ],
    ),
];

/// The letters of a field for the value of its option.
pub fn letters(option: &str, value: &str) -> &'static str {
    let (_, values) = OPTIONS
        .iter()
        .find(|(name, _)| *name == option)
        .expect("an option of a field");
    values
        .iter()
        .find(|(name, _)| *name == value)
        .expect("a value of the option")
        .1
}

/// ECMA-402 §11.4: the options that a pattern stands for, in the order that resolvedOptions has them.
pub fn resolved(pattern: &[Item]) -> Vec<(&'static str, &'static str)> {
    let order = [
        "weekday",
        "era",
        "year",
        "month",
        "day",
        "dayPeriod",
        "hour",
        "minute",
        "second",
        "timeZoneName",
    ];
    let value = |option: &&'static str| {
        let (_, values) = OPTIONS.iter().find(|(name, _)| name == option)?;
        pattern.iter().find_map(|item| {
            let Item::Field(letter, len) = item else {
                return None;
            };
            let letter = match letter {
                'L' => 'M',
                'c' => 'E',
                'h' | 'K' | 'k' => 'H',
                letter => *letter,
            };
            // A length that no option has is as the shorter of the kind.
            let of = values
                .iter()
                .filter(|(_, letters)| letters.starts_with(letter));
            let of = of
                .filter(|(_, letters)| letters.len() <= *len)
                .max_by_key(|(_, letters)| letters.len());
            of.map(|(value, _)| (*option, *value))
        })
    };
    order.iter().filter_map(value).collect()
}

/// ECMA-402 §11.4 Properties of Intl.DateTimeFormat Instances.
#[derive(Clone, PartialEq, Debug)]
pub struct DateTimeFormat {
    pub locale: Locale,
    pub calendar: Calendar,
    pub system: String,
    pub zone: Zone,
    pub pattern: Vec<Item>,
}

/// The pattern with its hours counted so: a space comes between a day and the hour behind it, whose digits would be one number.
fn with_cycle(pattern: &str, cycle: HourCycle) -> String {
    let mut out = String::new();
    let (mut is_quoted, mut last) = (false, '\0');
    for c in pattern.chars() {
        is_quoted ^= c == '\'';
        if !is_quoted && matches!(c, 'H' | 'h' | 'K' | 'k') {
            if last == 'd' {
                out.push(' ');
            }
            out.push(cycle.letter());
        } else {
            out.push(c);
        }
        last = c;
    }
    out
}

/// The skeleton with its hours counted so, and without its half of the day.
fn skeleton_with(skeleton: &str, cycle: HourCycle) -> String {
    let letters = skeleton.chars().filter(|c| !matches!(c, 'a' | 'b' | 'B'));
    let letters = letters.map(|c| {
        if matches!(c, 'H' | 'h' | 'K' | 'k') {
            cycle.letter()
        } else {
            c
        }
    });
    letters.collect()
}

/// ECMA-402 §11.5.2 DateTimeStyleFormat ( dateStyle, timeStyle, styles ) and §11.1.2's choice of a format for fields.
pub fn pattern(
    locale: Locale,
    calendar: Calendar,
    system: &str,
    asked: &Asked,
    cycle: HourCycle,
) -> Vec<Item> {
    let generator = || Generator::new(locale, calendar, system);
    let of = match asked {
        Asked::Fields(skeleton) => {
            let letters = skeleton.chars();
            let skeleton: String = letters
                .map(|c| if c == 'H' { cycle.letter() } else { c })
                .collect();
            with_cycle(&generator().best(&skeleton), cycle)
        }
        Asked::Styles(date, time) => {
            let say = |name: &str, width: usize| {
                calendar_text(locale, calendar, &format!("{name}/{}", WIDTHS[width]))
            };
            let time_of = time.map(|time| say("time", time));
            let pattern = match (date, time_of) {
                (Some(date), Some(time)) => {
                    let both = say("at", *date);
                    both.replace("{1}", say("date", *date)).replace("{0}", time)
                }
                (Some(date), None) => say("date", *date).to_owned(),
                (None, time) => time.unwrap_or("").to_owned(),
            };
            match hour_cycle(&items(&pattern)) {
                Some(own) if own != cycle => {
                    let skeleton = crate::pattern::skeleton(&pattern);
                    with_cycle(&generator().best(&skeleton_with(&skeleton, cycle)), cycle)
                }
                _ => pattern,
            }
        }
    };
    items(&of)
}

/// Chrome writes the narrow spaces of CLDR as wide ones: V8's `JSDateTimeFormat`, FormatDateTime.
fn plain(text: &str) -> String {
    text.replace(['\u{202F}', '\u{2009}'], " ")
}

/// The cycle that a pattern counts its hours by.
pub fn hour_cycle(pattern: &[Item]) -> Option<HourCycle> {
    pattern.iter().find_map(|item| match item {
        Item::Field(letter, _) => HourCycle::of_letter(*letter),
        Item::Text(_) => None,
    })
}

/// A text of a calendar in a locale: its own, one that all calendars but the Gregorian share, or the Gregorian one's.
pub fn calendar_text(locale: Locale, calendar: Calendar, name: &str) -> &'static str {
    let own = calendar.name().and_then(|own| {
        let own = locale.text(&format!("{own}/{name}"));
        own.or_else(|| locale.text(&format!("generic/{name}")))
    });
    own.or_else(|| locale.text(name))
        .unwrap_or_else(|| panic!("{} has {name}", locale.tag()))
}

impl DateTimeFormat {
    /// ECMA-402 §11.5.5 FormatDateTimePattern ( dateTimeFormat, format, pattern, epochNanoseconds ), of milliseconds since 1970.
    pub fn parts(&self, time: i64) -> Vec<Part> {
        let second = time.div_euclid(1000);
        let ahead = self.zone.ahead(second);
        let local = second + i64::from(ahead);
        let day = self.calendar.day(local.div_euclid(86_400));
        let of_day = local.rem_euclid(86_400);
        let (hour, minute, second) = (of_day / 3600, of_day / 60 % 60, of_day % 60);
        let minus = self
            .locale
            .text(&format!("symbol/{}/minusSign", self.system));
        let minus = minus.unwrap_or_else(|| self.locale.say("symbol/latn/minusSign"));
        let number = |value: i64, len: usize| {
            let digits = format!("{:0len$}", value.abs());
            let sign = if value < 0 { minus } else { "" };
            format!("{sign}{}", written(&self.system, &digits))
        };
        let name = |name: &str, len: usize, at: usize| {
            let width = match len {
                0..=3 => "abbreviated",
                4 => "wide",
                5 => "narrow",
                _ => "short",
            };
            let all = calendar_text(self.locale, self.calendar, &format!("{name}/{width}"));
            all.split('|').nth(at).expect("a name of each").to_owned()
        };
        let has = |letter: char| {
            self.pattern
                .iter()
                .any(|item| matches!(item, Item::Field(c, _) if *c == letter))
        };
        let mut out: Vec<Part> = Vec::new();
        for item in &self.pattern {
            let (letter, len) = match item {
                Item::Text(text) => {
                    out.push(part("literal", plain(text)));
                    continue;
                }
                Item::Field(letter, len) => (*letter, *len),
            };
            let (kind, text) = match letter {
                'G' => {
                    let width = match len {
                        4 => "long",
                        5 => "narrow",
                        _ => "short",
                    };
                    let of = format!("era/{width}/{}", day.era);
                    (
                        "era",
                        calendar_text(self.locale, self.calendar, &of).to_owned(),
                    )
                }
                'y' if len == 2 => ("year", number(day.year % 100, 2)),
                'y' => ("year", number(day.year, len)),
                'Y' => (
                    "year",
                    number(self.week_year(local.div_euclid(86_400)), len),
                ),
                'M' | 'L' if len < 3 => ("month", number(i64::from(day.month), len)),
                'M' => ("month", name("months/format", len, day.month as usize - 1)),
                'L' => (
                    "month",
                    name("months/stand-alone", len, day.month as usize - 1),
                ),
                'd' => ("day", number(i64::from(day.day), len)),
                'E' => ("weekday", name("days/format", len, day.weekday)),
                'c' if len >= 3 => ("weekday", name("days/stand-alone", len, day.weekday)),
                'a' | 'b' | 'B' => {
                    let is_exact = (!has('m') || minute == 0) && (!has('s') || second == 0);
                    ("dayPeriod", self.period(letter, len, hour, is_exact))
                }
                'H' => ("hour", number(hour, len)),
                'k' => ("hour", number((hour + 23) % 24 + 1, len)),
                'K' => ("hour", number(hour % 12, len)),
                'h' => ("hour", number((hour + 11) % 12 + 1, len)),
                'm' => ("minute", number(minute, len)),
                's' => ("second", number(second, len)),
                'S' => {
                    let digits = format!("{:03}", time.rem_euclid(1000));
                    (
                        "fractionalSecond",
                        written(&self.system, &digits[..len.min(3)]),
                    )
                }
                'z' | 'O' | 'v' => {
                    let second = time.div_euclid(1000);
                    (
                        "timeZoneName",
                        self.zone
                            .name_at(self.locale, &self.system, second, letter, len),
                    )
                }
                _ => unreachable!("no pattern for the fields of a DateTimeFormat has {letter}"),
            };
            out.push(part(kind, plain(&text)));
        }
        out
    }

    pub fn format(&self, time: i64) -> String {
        self.parts(time).into_iter().map(|part| part.text).collect()
    }

    /// The common year that the week of a day since 1970 is counted to: UTS #35 Part 4 §4.3 "Week Data".
    fn week_year(&self, day: i64) -> i64 {
        let of = Tag::parse(self.locale.tag()).and_then(|tag| tag.language.maximized());
        let region = of.map_or_else(String::new, |of| of.region);
        let say = |name: &str| {
            let own = ALL.text(&format!("week/{name}/{region}"));
            own.unwrap_or_else(|| ALL.say(&format!("week/{name}/001")))
        };
        let first = say("firstDay");
        let names = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
        let first = names
            .iter()
            .position(|name| *name == first)
            .expect("a name of a weekday") as i64;
        let least: i64 = say("minDays").parse().expect("a number of days");
        // A week is of the later year where that has so many of its days.
        let start = day - (day + 4 - first).rem_euclid(7);
        date(start + 7 - least).0
    }

    /// The part of the day: UTS #35 Part 4 §4.4.1 "Day Period Rule Sets". ICU has the word for noon only at noon and never the one for
    /// midnight.
    fn period(&self, letter: char, len: usize, hour: i64, is_exact: bool) -> String {
        let width = match len {
            0..=3 => "abbreviated",
            5 => "narrow",
            _ => "wide",
        };
        let find = |period: &str| {
            let name = format!("period/format/{width}/{period}");
            self.locale.text(&name).filter(|text| !text.is_empty())
        };
        let half = || {
            let name = if hour < 12 { "am" } else { "pm" };
            self.locale
                .say(&format!("period/format/{width}/{name}"))
                .to_owned()
        };
        let Some(rules) = self.rules().filter(|_| letter != 'a') else {
            return half();
        };
        let at = format!("{hour:02}:00");
        let mut general = None;
        for rule in rules.split('|') {
            let (period, when) = rule
                .split_once(' ')
                .expect("cldr.mjs writes a name and a time");
            let is_now = match when.split_once('-') {
                None => {
                    if is_exact
                        && when == at
                        && period == "noon"
                        && let Some(name) = find(period)
                    {
                        return name.to_owned();
                    }
                    false
                }
                Some((from, to)) if from < to => from <= at.as_str() && at.as_str() < to,
                Some((from, to)) => from <= at.as_str() || at.as_str() < to,
            };
            if is_now {
                general = Some(period);
            }
        }
        let general = general.filter(|_| letter == 'B');
        general.and_then(find).map_or_else(half, str::to_owned)
    }

    /// The parts of the day in the language, or in the one that it is of.
    fn rules(&self) -> Option<&'static str> {
        let mut tag = self.locale.tag();
        loop {
            if let Some(rules) = ALL.text(&format!("periods/{tag}")) {
                return Some(rules);
            }
            tag = &tag[..tag.rfind('-')?];
        }
    }
}
