//! ECMAScript §21.4.1 Overview of Date Objects and Definitions of Abstract Operations: time values, their parts, and the texts
//! that are read as one. A text in another format than the standard's is read as V8 does (src/date/dateparser-inl.h).

use renderer_locale::resolve::resolve;
use renderer_locale::tag::Tag;
use renderer_locale::zone::Zone;

/// ECMAScript §21.4.1.1 Time Values and Time Range.
const MOST: f64 = 8.64e15;
pub const DAY: f64 = 86_400_000.0;
const HOUR: f64 = 3_600_000.0;
const MINUTE: f64 = 60_000.0;

pub const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
pub const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// What the person's machine says of them: ECMA-402 §6.4 DefaultLocale ( ) and ECMAScript §21.4.1.25 SystemTimeZoneIdentifier ( ).
#[derive(Debug)]
pub struct Person {
    /// A canonical tag.
    pub language: String,
    pub zone: Zone,
}

impl Default for Person {
    fn default() -> Person {
        Person::of("en-US", "UTC")
    }
}

impl Person {
    /// A language that is no tag is that of Chrome in English, and a zone that the table does not have is UTC, as in ICU.
    pub fn of(language: &str, zone: &str) -> Person {
        let tag = Tag::parse(language).map(|tag| tag.canonical().to_string());
        Person {
            language: tag.unwrap_or_else(|| "en-US".to_owned()),
            zone: Zone::of(zone).unwrap_or_default(),
        }
    }

    /// The milliseconds that the zone is ahead of UTC at a time.
    pub fn offset(&self, utc: f64) -> f64 {
        if !utc.is_finite() {
            return 0.0;
        }
        f64::from(self.zone.ahead((utc / 1000.0).floor() as i64)) * 1000.0
    }

    /// The name of the zone's time then, in the person's language.
    pub fn name(&self, utc: f64) -> String {
        let locale = resolve(&[], &self.language, &[]).locale;
        let second = (utc / 1000.0).floor() as i64;
        self.zone.name_at(locale, "latn", second, 'z', 4)
    }

    /// §21.4.1.26 UTC ( t ): of a local time that was skipped or came twice it is the offset from before.
    pub fn utc(&self, local: f64) -> f64 {
        if !local.is_finite() {
            return f64::NAN;
        }
        let before = self.offset(local - DAY);
        let after = self.offset(local + DAY);
        if before == after || self.offset(local - before) == before {
            return local - before;
        }
        if self.offset(local - after) == after {
            return local - after;
        }
        local - before
    }
}

/// The parts of a time value: the year, the month from 0, the day of it from 1, the day of the week, and the time of day.
#[derive(Clone, Copy, Debug)]
pub struct Parts {
    pub year: i64,
    pub month: usize,
    pub date: i64,
    pub weekday: usize,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub millisecond: i64,
}

/// Days from 1970-01-01 to the first of March of a year, in the proleptic Gregorian calendar.
fn march(year: i64) -> i64 {
    let (era, of_era) = (year.div_euclid(400), year.rem_euclid(400));
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 - 719_468
}

pub fn parts(t: f64) -> Parts {
    let day = (t / DAY).floor();
    let time = (t - day * DAY) as i64;
    let day = day as i64;
    let from_era = day + 719_468;
    let era = from_era.div_euclid(146_097);
    let of_era = from_era.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let year = era * 400 + year;
    let of_year = day - march(year);
    // Months from March on.
    let month = (5 * of_year + 2) / 153;
    let date = of_year - (153 * month + 2) / 5 + 1;
    let (month, year) = if month < 10 {
        (month + 2, year)
    } else {
        (month - 10, year + 1)
    };
    Parts {
        year,
        month: month as usize,
        date,
        weekday: (day + 4).rem_euclid(7) as usize,
        hour: time / 3_600_000,
        minute: time / 60_000 % 60,
        second: time / 1000 % 60,
        millisecond: time % 1000,
    }
}

/// §21.4.1.27 MakeTime ( hour, min, sec, ms ).
pub fn make_time(hour: f64, minute: f64, second: f64, millisecond: f64) -> f64 {
    let all = [hour, minute, second, millisecond];
    if all.iter().any(|v| !v.is_finite()) {
        return f64::NAN;
    }
    let [hour, minute, second, millisecond] = all.map(f64::trunc);
    hour * HOUR + minute * MINUTE + second * 1000.0 + millisecond
}

/// §21.4.1.28 MakeDay ( year, month, date ).
pub fn make_day(year: f64, month: f64, date: f64) -> f64 {
    let all = [year, month, date];
    if all.iter().any(|v| !v.is_finite()) {
        return f64::NAN;
    }
    let [year, month, date] = all.map(f64::trunc);
    let year = year + (month / 12.0).floor();
    // Outside of this no date is a time value whatever is added to it.
    if year.abs() > 400_000.0 {
        return f64::NAN;
    }
    let (year, month) = (year as i64, month.rem_euclid(12.0) as i64);
    let (year, month) = if month < 2 {
        (year - 1, month + 10)
    } else {
        (year, month - 2)
    };
    let day = march(year) + (153 * month + 2) / 5;
    day as f64 + date - 1.0
}

/// §21.4.1.29 MakeDate ( day, time ).
pub fn make_date(day: f64, time: f64) -> f64 {
    let t = day * DAY + time;
    if t.is_finite() { t } else { f64::NAN }
}

/// §21.4.1.30 MakeFullYear ( year ).
pub fn full_year(year: f64) -> f64 {
    let whole = year.trunc();
    if (0.0..=99.0).contains(&whole) {
        whole + 1900.0
    } else {
        whole
    }
}

/// §21.4.1.31 TimeClip ( time ).
pub fn clip(t: f64) -> f64 {
    if t.abs() <= MOST {
        t.trunc() + 0.0
    } else {
        f64::NAN
    }
}

/// A token of V8's date parser.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Token {
    /// Its value by the first nine digits, and how many digits it has.
    Number(i32, usize),
    Symbol(u8),
    /// A word with what it means, and its length.
    Word(Word, i32, usize),
    Space,
    Other,
    End,
    /// No date at all.
    Invalid,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Word {
    Month,
    Half,
    Zone,
    Separator,
    Unknown,
}

const WORDS: [(&str, Word, i32); 27] = [
    ("jan", Word::Month, 1),
    ("feb", Word::Month, 2),
    ("mar", Word::Month, 3),
    ("apr", Word::Month, 4),
    ("may", Word::Month, 5),
    ("jun", Word::Month, 6),
    ("jul", Word::Month, 7),
    ("aug", Word::Month, 8),
    ("sep", Word::Month, 9),
    ("oct", Word::Month, 10),
    ("nov", Word::Month, 11),
    ("dec", Word::Month, 12),
    ("am", Word::Half, 0),
    ("pm", Word::Half, 12),
    ("ut", Word::Zone, 0),
    ("utc", Word::Zone, 0),
    ("z", Word::Zone, 0),
    ("gmt", Word::Zone, 0),
    ("cdt", Word::Zone, -5),
    ("cst", Word::Zone, -6),
    ("edt", Word::Zone, -4),
    ("est", Word::Zone, -5),
    ("mdt", Word::Zone, -6),
    ("mst", Word::Zone, -7),
    ("pdt", Word::Zone, -7),
    ("pst", Word::Zone, -8),
    ("t", Word::Separator, 0),
];

struct Scanner<'t> {
    units: &'t [u16],
    at: usize,
    /// The token that is next.
    peek: Token,
}

impl Scanner<'_> {
    fn next(&mut self) -> Token {
        let token = self.peek;
        self.peek = self.scan();
        token
    }

    fn skip(&mut self, symbol: u8) -> bool {
        let is = self.peek == Token::Symbol(symbol);
        if is {
            self.next();
        }
        is
    }

    /// The value of the next token, if that is a number of so many digits.
    fn fixed(&self, digits: usize) -> Option<i32> {
        match self.peek {
            Token::Number(value, length) if length == digits => Some(value),
            _ => None,
        }
    }

    fn scan(&mut self) -> Token {
        const DIGITS: usize = 9;
        let Some(&unit) = self.units.get(self.at).filter(|unit| **unit != 0) else {
            return Token::End;
        };
        let is_digit = |unit: &u16| (0x30..0x3A).contains(unit);
        let rest = &self.units[self.at..];
        if is_digit(&unit) {
            let length = rest.iter().take_while(|unit| is_digit(unit)).count();
            let zeros = rest.iter().take_while(|unit| **unit == 0x30).count();
            let digits = &rest[zeros.min(length)..length];
            let digits = digits.iter().take(DIGITS);
            self.at += length;
            return Token::Number(
                digits.fold(0, |v, unit| v * 10 + i32::from(unit - 0x30)),
                length,
            );
        }
        if let Some(symbol) = u8::try_from(unit).ok().filter(|b| b":-+.)".contains(b)) {
            self.at += 1;
            return Token::Symbol(symbol);
        }
        let is_letter = |unit: &u16| *unit >= u16::from(b'A') && !crate::number::is_space(*unit);
        if is_letter(&unit) {
            let length = rest.iter().take_while(|unit| is_letter(unit)).count();
            self.at += length;
            let lower = |unit: &u16| match u8::try_from(*unit) {
                Ok(byte) => char::from(byte.to_ascii_lowercase()),
                Err(_) => char::REPLACEMENT_CHARACTER,
            };
            let first: String = rest[..length.min(3)].iter().map(lower).collect();
            // A word longer than three letters is only ever a month.
            let known = |(word, sort, _): &&(&str, Word, i32)| {
                *word == first && (length <= 3 || *sort == Word::Month)
            };
            let (sort, value) = WORDS
                .iter()
                .find(known)
                .map_or((Word::Unknown, 0), |(_, sort, value)| (*sort, *value));
            return Token::Word(sort, value, length);
        }
        self.at += 1;
        if crate::number::is_space(unit) {
            return Token::Space;
        }
        if unit == u16::from(b'(') {
            let mut open = 1;
            while open > 0
                && let Some(unit) = self.units.get(self.at)
            {
                match u8::try_from(*unit) {
                    Ok(b'(') => open += 1,
                    Ok(b')') => open -= 1,
                    Ok(0) => break,
                    _ => {}
                }
                self.at += 1;
            }
        }
        Token::Other
    }
}

/// What was read of a date so far.
#[derive(Default)]
struct Reading {
    days: Vec<i32>,
    month: Option<i32>,
    is_iso: bool,
    times: Vec<i32>,
    half: Option<i32>,
    sign: Option<i32>,
    zone_hour: Option<i32>,
    zone_minute: Option<i32>,
}

fn thousandths(value: i32, length: usize) -> i32 {
    match length {
        1 => value * 100,
        2 => value * 10,
        length => value / 10i32.pow(length.min(9) as u32 - 3),
    }
}

impl Reading {
    fn add_day(&mut self, n: i32) -> bool {
        self.days.len() < 3 && {
            self.days.push(n);
            true
        }
    }

    fn add_time(&mut self, n: i32) -> bool {
        self.times.len() < 4 && {
            self.times.push(n);
            true
        }
    }

    fn add_last_time(&mut self, n: i32) {
        self.add_time(n);
        self.times.resize(4, 0);
    }

    /// Whether the number may be the next part of the time.
    fn expects(&self, n: i32) -> bool {
        match self.times.len() {
            1 | 2 => (0..60).contains(&n),
            3 => (0..1000).contains(&n),
            _ => false,
        }
    }

    fn set_zone(&mut self, hours: i32) {
        self.sign = Some(if hours < 0 { -1 } else { 1 });
        (self.zone_hour, self.zone_minute) = (Some(hours.abs()), Some(0));
    }

    /// The time value, or `None` for no date.
    fn time(mut self, person: &Person) -> Option<f64> {
        if self.days.is_empty() {
            return None;
        }
        self.days.resize(3, 1);
        let [a, b, c] = [self.days[0], self.days[1], self.days[2]];
        let is_day = |n: i32| (1..=31).contains(&n);
        let (mut year, month, day) = match self.month {
            None if self.is_iso || !is_day(a) => (a, b, c),
            None => (c, a, b),
            Some(month) if !is_day(a) => (a, month, b),
            Some(month) => (b, month, a),
        };
        if !self.is_iso {
            year += match year {
                0..50 => 2000,
                50..100 => 1900,
                _ => 0,
            };
        }
        if year.unsigned_abs() >= 1 << 30 || !(1..=12).contains(&month) || !is_day(day) {
            return None;
        }
        self.times.resize(4, 0);
        let [mut hour, minute, second, millisecond] =
            [self.times[0], self.times[1], self.times[2], self.times[3]];
        if let Some(half) = self.half {
            if !(0..=12).contains(&hour) {
                return None;
            }
            hour = hour % 12 + half;
        }
        let is_time = (0..24).contains(&hour)
            && (0..60).contains(&minute)
            && (0..60).contains(&second)
            && (0..1000).contains(&millisecond);
        if !is_time && (hour, minute, second, millisecond) != (24, 0, 0, 0) {
            return None;
        }
        let day = make_day(f64::from(year), f64::from(month - 1), f64::from(day));
        let [hour, minute, second, millisecond] =
            [hour, minute, second, millisecond].map(f64::from);
        let local = make_date(day, make_time(hour, minute, second, millisecond));
        let Some(sign) = self.sign else {
            return Some(person.utc(local));
        };
        let seconds = f64::from(self.zone_hour.unwrap_or(0)) * 3600.0
            + f64::from(self.zone_minute.unwrap_or(0)) * 60.0;
        Some(local - f64::from(sign) * seconds * 1000.0)
    }
}

/// §21.4.3.2 Date.parse ( string ): the time value, or NaN.
pub fn parse(units: &[u16], person: &Person) -> f64 {
    let mut scanner = Scanner {
        units,
        at: 0,
        peek: Token::End,
    };
    scanner.next();
    let mut read = Reading::default();
    let time = match standard(&mut scanner, &mut read) {
        Token::Invalid => None,
        token => others(&mut scanner, &mut read, token),
    };
    time.and_then(|()| read.time(person)).map_or(f64::NAN, clip)
}

/// §21.4.1.32 Date Time String Format, as far as the text has it: `End` where that is all, or the first token that is not of
/// it.
fn standard(scanner: &mut Scanner<'_>, read: &mut Reading) -> Token {
    let is_month = |n: &i32| (1..=12).contains(n);
    let is_day = |n: &i32| (1..=31).contains(n);
    let is_sixtieth = |n: &i32| (0..60).contains(n);
    if let Token::Symbol(sign @ (b'+' | b'-')) = scanner.peek {
        let token = scanner.next();
        let Some(year) = scanner.fixed(6) else {
            return token;
        };
        scanner.next();
        if sign == b'-' && year == 0 {
            return token;
        }
        read.add_day(if sign == b'-' { -year } else { year });
    } else if let Some(year) = scanner.fixed(4) {
        scanner.next();
        read.add_day(year);
    } else {
        return scanner.next();
    }
    if scanner.skip(b'-') {
        let Some(month) = scanner.fixed(2).filter(is_month) else {
            return scanner.next();
        };
        scanner.next();
        read.add_day(month);
        if scanner.skip(b'-') {
            let Some(day) = scanner.fixed(2).filter(is_day) else {
                return scanner.next();
            };
            scanner.next();
            read.add_day(day);
        }
    }
    if !matches!(scanner.peek, Token::Word(Word::Separator, ..)) {
        if scanner.peek != Token::End {
            return scanner.next();
        }
    } else {
        scanner.next();
        if standard_time(scanner, read, is_sixtieth).is_none() || scanner.peek != Token::End {
            return Token::Invalid;
        }
    }
    if read.sign.is_none() && read.times.is_empty() {
        read.set_zone(0);
    }
    read.is_iso = true;
    Token::End
}

fn standard_time(
    scanner: &mut Scanner<'_>,
    read: &mut Reading,
    is_sixtieth: impl Fn(&i32) -> bool,
) -> Option<()> {
    let hour = scanner.fixed(2).filter(|n| (0..=24).contains(n))?;
    // The last hour ends a day and has no other time.
    let allowed = |n: &i32| hour < 24 || *n == 0;
    scanner.next();
    read.add_time(hour);
    let part = |scanner: &mut Scanner<'_>| {
        let n = scanner.fixed(2).filter(&is_sixtieth).filter(allowed)?;
        scanner.next();
        Some(n)
    };
    scanner.skip(b':').then_some(())?;
    let minute = part(scanner)?;
    read.add_time(minute);
    if scanner.skip(b':') {
        let second = part(scanner)?;
        read.add_time(second);
        if scanner.skip(b'.') {
            let Token::Number(value, length) = scanner.next() else {
                return None;
            };
            Some(value).filter(allowed)?;
            read.add_time(thousandths(value, length));
        }
    }
    match scanner.peek {
        Token::Word(Word::Zone, _, 1) => {
            scanner.next();
            read.set_zone(0);
        }
        Token::Symbol(sign @ (b'+' | b'-')) => {
            scanner.next();
            read.sign = Some(if sign == b'+' { 1 } else { -1 });
            let is_hour = |n: &i32| (0..24).contains(n);
            let (hour, minute) = if let Some(both) = scanner.fixed(4) {
                scanner.next();
                (both / 100, both % 100)
            } else {
                let hour = scanner.fixed(2)?;
                scanner.next();
                scanner.skip(b':').then_some(())?;
                let minute = scanner.fixed(2)?;
                scanner.next();
                (hour, minute)
            };
            read.zone_hour = Some(Some(hour).filter(is_hour)?);
            read.zone_minute = Some(Some(minute).filter(&is_sixtieth)?);
        }
        _ => {}
    }
    Some(())
}

/// The other texts that V8 reads as a date, from this token on. `None` for no date.
fn others(scanner: &mut Scanner<'_>, read: &mut Reading, first: Token) -> Option<()> {
    let mut has_number = !read.days.is_empty();
    let mut token = first;
    while token != Token::End {
        match token {
            Token::Number(n, _) => {
                has_number = true;
                if scanner.skip(b':') {
                    if scanner.skip(b':') {
                        read.times.is_empty().then_some(())?;
                        read.add_time(n);
                        read.add_time(0);
                    } else {
                        read.add_time(n).then_some(())?;
                        scanner.skip(b'.');
                    }
                } else if scanner.skip(b'.') && read.expects(n) {
                    read.add_time(n);
                    let Token::Number(value, length) = scanner.next() else {
                        return None;
                    };
                    read.add_last_time(thousandths(value, length));
                } else if read.zone_hour.is_some()
                    && read.zone_minute.is_none()
                    && (0..60).contains(&n)
                {
                    read.zone_minute = Some(n);
                } else if read.expects(n) {
                    read.add_last_time(n);
                    let ends = matches!(
                        scanner.peek,
                        Token::End
                            | Token::Space
                            | Token::Word(Word::Zone, _, 1)
                            | Token::Symbol(b'+' | b'-')
                    );
                    ends.then_some(())?;
                } else {
                    read.add_day(n).then_some(())?;
                    scanner.skip(b'-');
                }
            }
            Token::Word(Word::Half, value, _) if !read.times.is_empty() => {
                read.half = Some(value);
            }
            Token::Word(Word::Month, value, _) => {
                read.month = Some(value);
                scanner.skip(b'-');
            }
            Token::Word(Word::Zone, value, _) if has_number => read.set_zone(value),
            Token::Word(..) => {
                // Other words stand before the first number, and not right before it.
                let stuck = matches!(scanner.peek, Token::Number(..));
                (!has_number && !stuck).then_some(())?;
            }
            Token::Symbol(sign @ (b'+' | b'-'))
                if (read.zone_hour, read.zone_minute) == (Some(0), Some(0))
                    || !read.times.is_empty() =>
            {
                read.sign = Some(if sign == b'+' { 1 } else { -1 });
                let (mut n, mut length) = (0, 0);
                if let Token::Number(value, digits) = scanner.peek {
                    scanner.next();
                    (n, length) = (value, digits);
                }
                has_number = true;
                (read.zone_hour, read.zone_minute) = match length {
                    _ if scanner.peek == Token::Symbol(b':') => (Some(n), None),
                    1 | 2 => (Some(n), Some(0)),
                    3 | 4 => (Some(n / 100), Some(n % 100)),
                    _ => return None,
                };
            }
            Token::Symbol(b'+' | b'-' | b')') if has_number => return None,
            _ => {}
        }
        token = scanner.next();
    }
    Some(())
}
