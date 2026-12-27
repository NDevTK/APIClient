//! Time zones: how far each is ahead of UTC at an instant, as Chrome's tables have it.

use crate::data::{ALL, Locale};
use crate::number::written;

/// A zone of the table by its own name, or one that is always as far from UTC.
#[derive(Clone, PartialEq, Debug)]
pub struct Zone {
    pub name: String,
    /// The seconds ahead of UTC before the first change.
    first: i32,
    changes: Vec<Change>,
    /// What comes back each year after these.
    rules: Vec<Rule>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Change {
    /// The second since 1970.
    at: i64,
    ahead: i32,
    /// Whether a name of the summer is used from then on.
    is_summer: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Rule {
    /// From 1 on, the week 5 being the last of the month, and Sunday 0.
    month: u32,
    week: i64,
    weekday: i64,
    /// Of the local time before the change.
    second: i64,
    ahead: i32,
    is_summer: bool,
}

/// The days from 1970 to a day of the Gregorian calendar, whose months count from 1.
pub fn days(year: i64, month: u32, day: i64) -> i64 {
    // Years that begin in March, whose last day is the leap day.
    let year = if month <= 2 { year - 1 } else { year };
    let of_era = year.rem_euclid(400);
    let of_year = (153 * i64::from((month + 9) % 12) + 2) / 5 + day - 1;
    let of_era = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    year.div_euclid(400) * 146_097 + of_era - 719_468
}

/// The year, the month from 1 on and the day of a day since 1970.
pub fn date(days: i64) -> (i64, u32, u32) {
    let days = days + 719_468;
    let (era, of_era) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = (of_year - (153 * month + 2) / 5 + 1) as u32;
    let month = if month < 10 { month + 3 } else { month - 9 } as u32;
    let year = year + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

impl Rule {
    /// The second since 1970, by the local clock before it, of the change in a year.
    fn local(self, year: i64) -> i64 {
        let first = days(year, self.month, 1);
        let to_first = (self.weekday - (first + 4)).rem_euclid(7);
        let mut day = first + to_first + 7 * (self.week - 1);
        let next = match self.month {
            12 => days(year + 1, 1, 1),
            month => days(year, month + 1, 1),
        };
        while day >= next {
            day -= 7;
        }
        day * 86_400 + self.second
    }
}

impl Default for Zone {
    fn default() -> Zone {
        Zone::of("UTC").expect("the table has it")
    }
}

impl Zone {
    /// The zone of a name of the table, in whatever letters: its own or another that it goes by.
    pub fn of(name: &str) -> Option<Zone> {
        let name = canonical(name)?;
        let text = ALL.text(&format!("zone/at/{name}"))?;
        let mut parts = text.split('|');
        let mut next = || parts.next().expect("cldr.mjs writes three parts");
        let number = |text: &str| i64::from_str_radix(text, 36).expect("a number in base 36");
        let first = number(next()) as i32;
        let mut at = 0;
        let changes = next().split(',').filter(|change| !change.is_empty());
        let changes = changes.map(|change| {
            let mut parts = change.split(' ');
            let mut next = || number(parts.next().expect("two numbers"));
            at += next();
            Change {
                at,
                ahead: next() as i32,
                is_summer: parts.next().is_some(),
            }
        });
        let changes = changes.collect();
        let rules = next()
            .split(',')
            .filter(|rule| !rule.is_empty())
            .map(|rule| {
                let mut all = rule.split(' ').map(|v| v.parse::<i64>().expect("a number"));
                let mut next = || all.next().expect("six numbers");
                Rule {
                    month: next() as u32,
                    week: next(),
                    weekday: next(),
                    second: next(),
                    ahead: next() as i32,
                    is_summer: next() == 1,
                }
            });
        Some(Zone {
            name: name.to_owned(),
            first,
            changes,
            rules: rules.collect(),
        })
    }

    /// The zone that a text names: ECMAScript §21.4.1.33 Time Zone Offset String Format without seconds, or a name of the table.
    pub fn parse(text: &str) -> Option<Zone> {
        let Some(offset) = text.strip_prefix(['+', '-']) else {
            return Zone::of(text);
        };
        let digits = match offset.split_once(':') {
            Some((hours, minutes)) if hours.len() == 2 && minutes.len() == 2 => {
                format!("{hours}{minutes}")
            }
            None if offset.len() == 2 => format!("{offset}00"),
            None if offset.len() == 4 => offset.to_owned(),
            _ => return None,
        };
        let is_number = digits.bytes().all(|b| b.is_ascii_digit());
        let value = digits.parse::<i32>().ok().filter(|_| is_number)?;
        let (hours, minutes) = (value / 100, value % 100);
        let minutes = (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)?;
        Some(Zone::fixed(if text.starts_with('-') {
            -minutes
        } else {
            minutes
        }))
    }

    /// ECMA-402 §11.1.3 FormatOffsetTimeZoneIdentifier ( offsetMinutes ): the zone of so many minutes.
    pub fn fixed(minutes: i32) -> Zone {
        let sign = if minutes < 0 { '-' } else { '+' };
        let of = minutes.abs();
        Zone {
            name: format!("{sign}{:02}:{:02}", of / 60, of % 60),
            first: minutes * 60,
            changes: Vec::new(),
            rules: Vec::new(),
        }
    }

    /// The name of the zone at a second since 1970: UTS #35 Part 4 §7 "Using Time Zone Names", for `z` and `O` of a pattern.
    pub fn name_at(
        &self,
        locale: Locale,
        system: &str,
        second: i64,
        letter: char,
        len: usize,
    ) -> String {
        let width = if len < 4 { "short" } else { "long" };
        let own = (letter == 'z')
            .then(|| self.named_at(locale, second, width))
            .flatten();
        own.map_or_else(
            || offset(locale, system, self.ahead(second), len < 4),
            str::to_owned,
        )
    }

    fn named_at(&self, locale: Locale, second: i64, width: &str) -> Option<&'static str> {
        let time = if self.at(second).1 {
            "daylight"
        } else {
            "standard"
        };
        let name = match self.name.as_str() {
            "UTC" => "Etc/UTC",
            name => name,
        };
        // A zone with names of its own has no others.
        let mut own = locale.all(&format!("zone/of/{name}/"));
        own.retain(|own| !own.text.is_empty());
        if !own.is_empty() {
            let wanted = format!("{width}/{time}");
            return own
                .into_iter()
                .find(|own| own.name == wanted)
                .map(|own| own.text);
        }
        // ICU has the names that zones share from 1970 on.
        if second < 0 {
            return None;
        }
        let of = ALL
            .text(&format!("metazones/{name}"))?
            .split('|')
            .find_map(|of| {
                let mut parts = of.split(',');
                let mut next = || parts.next().expect("cldr.mjs writes a name and two times");
                let (of, from, to) = (next(), next(), next());
                let is_from = from.is_empty() || second >= from.parse().expect("a number");
                (is_from && (to.is_empty() || second < to.parse().expect("a number"))).then_some(of)
            });
        let name = locale.text(&format!("zone/names/{}/{width}/{time}", of?));
        name.filter(|name| !name.is_empty())
    }

    /// The seconds ahead of UTC at a second since 1970.
    pub fn ahead(&self, second: i64) -> i32 {
        self.at(second).0
    }

    /// The same with whether that is by a summer's clock.
    fn at(&self, second: i64) -> (i32, bool) {
        let after = self.changes.partition_point(|change| change.at <= second);
        let last = after.checked_sub(1).map(|i| self.changes[i]);
        let mut now = last.map_or((self.first, false), |change| {
            (change.ahead, change.is_summer)
        });
        if after < self.changes.len() || self.rules.is_empty() {
            return now;
        }
        // From the year before on, for what the turn of a year is behind.
        let year = date(second.div_euclid(86_400)).0;
        let mut rules = self.rules.clone();
        rules.sort_by_key(|rule| rule.month);
        let changes = (year - 1..=year + 1)
            .flat_map(|year| rules.iter().map(move |rule| (rule, rule.local(year))));
        for (rule, local) in changes {
            if last.is_some_and(|last| local - i64::from(now.0) <= last.at) {
                continue;
            }
            if local - i64::from(now.0) > second {
                break;
            }
            now = (rule.ahead, rule.is_summer);
        }
        now
    }

    /// The next change of how far the zone is ahead of UTC behind a second since 1970, or the last one before it.
    pub fn change(&self, second: i64, is_next: bool) -> Option<i64> {
        let mut before = self.first;
        let own = self.changes.iter().filter(|change| {
            let is_other = change.ahead != before;
            before = change.ahead;
            is_other
        });
        let own: Vec<i64> = own.map(|change| change.at).collect();
        let last = self.changes.last().map(|change| change.at);
        // A rule's change is by the clock of the other one.
        let yearly = |year: i64| {
            let of = |i: usize| self.rules[i].local(year) - i64::from(self.rules[1 - i].ahead);
            let mut both = if self.rules.is_empty() {
                Vec::new()
            } else {
                vec![of(0), of(1)]
            };
            both.retain(|at| last.is_none_or(|last| *at > last));
            both.sort_unstable();
            both
        };
        let year = |second: i64| date(second.div_euclid(86_400)).0;
        if is_next {
            let own = own.into_iter().find(|at| *at > second);
            let from = year(last.map_or(second, |last| last.max(second)));
            let mut others = (from - 1..=from + 2).flat_map(yearly);
            return own.or_else(|| others.find(|at| *at > second));
        }
        let from = year(second);
        let mut others = (from - 2..=from + 1).rev();
        let others = others.find_map(|year| yearly(year).into_iter().rfind(|at| *at < second));
        others.or_else(|| own.into_iter().rfind(|at| *at < second))
    }

    /// The seconds ahead of UTC that a local second has: ECMAScript §21.4.1.26 UTC ( t ), where the time before a change is taken for
    /// one that the change skips or repeats.
    pub fn ahead_of_local(&self, local: i64) -> i32 {
        let around = [self.ahead(local - 86_400), self.ahead(local + 86_400)];
        let is_so = |ahead: i32| self.ahead(local - i64::from(ahead)) == ahead;
        match around.into_iter().find(|ahead| is_so(*ahead)) {
            Some(ahead) => ahead,
            None => around[0],
        }
    }
}

/// The name of the table for one in whatever letters.
pub fn canonical(name: &str) -> Option<&'static str> {
    ALL.text(&format!("zone/{}", name.to_ascii_lowercase()))
}

/// The name that a text in whatever letters is, which is a zone's own or another that the zone goes by: ECMA-402 §6.5.1 AvailableNamedTimeZoneIdentifiers, \[\[Identifier]].
pub fn identifier(name: &str) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    ALL.text(&format!("zone/as/{name}"))
        .or_else(|| canonical(&name))
}

/// UTS #35 Part 4 §7.1 "Time Zone Format Terminology", the localized GMT format.
fn offset(locale: Locale, system: &str, ahead: i32, is_short: bool) -> String {
    let (more, less) = locale
        .say("zone/hours")
        .split_once(';')
        .expect("a pattern for each sign");
    let pattern = if ahead < 0 { less } else { more };
    let hours = pattern.find('H').expect("hours of a pattern");
    let minutes = pattern.find("mm").expect("minutes of a pattern");
    let between = pattern[..minutes].rfind('H').expect("hours before minutes") + 1;
    let of = ahead.unsigned_abs();
    let (hour, minute, second) = (of / 3600, of / 60 % 60, of % 60);
    let number = |value: u32, len: usize| written(system, &format!("{value:0len$}"));
    let mut out = pattern[..hours].to_owned();
    out += &number(hour, if is_short { 1 } else { 2 });
    let between = &pattern[between..minutes];
    if !is_short || minute != 0 || second != 0 {
        out += &format!("{between}{}", number(minute, 2));
    }
    if second != 0 {
        out += &format!("{between}{}", number(second, 2));
    }
    if !is_short || minute != 0 || second != 0 {
        out += &pattern[minutes + 2..];
    }
    locale.say("zone/gmt").replace("{0}", &out)
}
