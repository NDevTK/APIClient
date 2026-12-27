//! §13.31 RFC 9557 / ISO 8601 grammar, and what is read by it: dates and times, durations, offsets and the names of zones and calendars.

use crate::duration::Duration;
use crate::iso::{Clock, Date, SECOND, Time, days_in_month};
use crate::zone::{Offset, TimeZone};
use crate::{Overflow, Result, range};

/// The goals of §13.31 that a text of a date and time is read by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    /// TemporalDateTimeString, with the name of a zone or perhaps without it.
    Zoned,
    DateTime,
    Instant,
    Time,
    MonthDay,
    YearMonth,
}

/// §13.34 ISO Date-Time Parse Records.
#[derive(Clone, Debug, Default)]
pub struct Parsed<'a> {
    /// None where a month and a day are all there is.
    pub year: Option<i64>,
    pub month: u32,
    pub day: u32,
    /// None where the text has no time.
    pub time: Option<Time>,
    pub is_utc: bool,
    pub offset: Option<&'a str>,
    pub zone: Option<&'a str>,
    pub calendar: Option<&'a str>,
}

impl Parsed<'_> {
    pub fn date(&self) -> Date {
        Date::new(self.year.unwrap_or(1972), self.month, self.day)
    }

    /// What the text says of its offset, which matches the zone's to the minute where it has no seconds itself.
    pub fn offset(&self) -> Offset {
        match self.offset {
            _ if self.is_utc => Offset::Exact,
            None => Offset::Wall,
            Some(text) => {
                let (nanoseconds, has_seconds) = offset(text).expect("it was read as one");
                match has_seconds {
                    true => Offset::Of(nanoseconds),
                    false => Offset::About(nanoseconds),
                }
            }
        }
    }
}

/// A place in a text of ASCII, which a rule that does not fit leaves where it was.
#[derive(Clone, Copy)]
struct Cursor<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Cursor<'a> {
    fn new(text: &'a str) -> Cursor<'a> {
        Cursor { text, at: 0 }
    }

    fn next(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn is_at_end(&self) -> bool {
        self.at == self.text.len()
    }

    fn takes(&mut self, of: &[u8]) -> Option<u8> {
        let next = self.next().filter(|next| of.contains(next))?;
        self.at += 1;
        Some(next)
    }

    fn digits(&mut self, count: usize) -> Option<i64> {
        let of = self.text.as_bytes().get(self.at..self.at + count)?;
        let is_number = of.iter().all(u8::is_ascii_digit);
        let of = is_number.then(|| of.iter().fold(0, |sum, d| sum * 10 + i64::from(d - b'0')))?;
        self.at += count;
        Some(of)
    }

    /// Two digits that say at most `most`, and at least `least`.
    fn pair(&mut self, least: i64, most: i64) -> Option<i64> {
        let mut here = *self;
        let of = here.digits(2).filter(|of| (least..=most).contains(of))?;
        *self = here;
        Some(of)
    }

    /// As many as this holds for.
    fn run(&mut self, holds: impl Fn(u8) -> bool) -> &'a str {
        let from = self.at;
        while self.next().is_some_and(&holds) {
            self.at += 1;
        }
        &self.text[from..self.at]
    }

    /// TemporalDecimalFraction, in nanoseconds of a second.
    fn fraction(&mut self) -> Option<i64> {
        let mut here = *self;
        here.takes(b".,")?;
        let digits = here.run(|b| b.is_ascii_digit());
        if digits.is_empty() || digits.len() > 9 {
            return None;
        }
        *self = here;
        format!("{digits:0<9}").parse().ok()
    }

    /// DateYear.
    fn year(&mut self) -> Option<i64> {
        let sign = self.takes(b"+-");
        match sign {
            None => self.digits(4),
            Some(sign) => {
                let of = self.digits(6)?;
                match sign {
                    b'-' if of == 0 => None,
                    b'-' => Some(-of),
                    _ => Some(of),
                }
            }
        }
    }

    /// Date.
    fn date(&mut self) -> Option<(i64, i64, i64)> {
        let mut here = *self;
        let year = here.year()?;
        let is_extended = here.takes(b"-").is_some();
        let month = here.pair(1, 12)?;
        if is_extended {
            here.takes(b"-")?;
        }
        let day = here.pair(1, 31)?;
        if day > days_in_month(year, month as u32).into() {
            return None;
        }
        *self = here;
        Some((year, month, day))
    }

    /// Time, whose second 60 is 59.
    fn time(&mut self) -> Option<Time> {
        let mut of: Clock = [0; 6];
        of[0] = self.pair(0, 23)?;
        let is_extended = self.next() == Some(b':');
        let goes_on = |here: &mut Cursor<'_>| {
            if is_extended {
                here.takes(b":").is_some()
            } else {
                here.next().is_some_and(|b| b.is_ascii_digit())
            }
        };
        let mut nanoseconds = 0;
        if goes_on(self) {
            of[1] = self.pair(0, 59)?;
            if goes_on(self) {
                of[2] = self.pair(0, 60)?.min(59);
                if matches!(self.next(), Some(b'.' | b',')) {
                    nanoseconds = self.fraction()?;
                }
            }
        }
        let time = Time::regulated(of, Overflow::Reject).expect("each part is one of a time");
        Some(Time(time.0 + nanoseconds))
    }

    /// UTCOffset[+SubMinutePrecision]: the nanoseconds, and whether it has seconds.
    fn offset(&mut self) -> Option<(i64, bool)> {
        let sign = self.takes(b"+-")?;
        let from = *self;
        let time = self.time()?;
        let digits = self.text[from.at..self.at].split(['.', ',']).next();
        let digits = digits.map_or(0, |of| of.bytes().filter(u8::is_ascii_digit).count());
        // Its last second is 59, where that of a time may be 60.
        let is_leap = digits == 6 && {
            let mut last = from;
            last.at += if from.text.as_bytes().get(from.at + 2) == Some(&b':') {
                6
            } else {
                4
            };
            last.digits(2) == Some(60)
        };
        if is_leap {
            return None;
        }
        Some((if sign == b'-' { -time.0 } else { time.0 }, digits == 6))
    }

    /// TimeZoneIANAName.
    fn name(&mut self) -> Option<&'a str> {
        let from = self.at;
        loop {
            let first = self.next()?;
            if !(first.is_ascii_alphabetic() || matches!(first, b'.' | b'_')) {
                return None;
            }
            self.run(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'));
            if self.takes(b"/").is_none() {
                return Some(&self.text[from..self.at]);
            }
        }
    }

    /// TimeZoneIdentifier.
    fn zone(&mut self) -> Option<&'a str> {
        let from = self.at;
        if matches!(self.next(), Some(b'+' | b'-')) {
            let (_, has_seconds) = self.offset()?;
            return (!has_seconds).then(|| &self.text[from..self.at]);
        }
        self.name()
    }

    /// AnnotationValue.
    fn value(&mut self) -> Option<&'a str> {
        let of = self.run(|b| b.is_ascii_alphanumeric() || b == b'-');
        let is_one = of.split('-').all(|part| !part.is_empty());
        is_one.then_some(of)
    }
}

/// The annotations behind a date and time: that of the zone, and those with a key, of which only the calendar's is known.
struct Annotations<'a> {
    zone: Option<&'a str>,
    calendar: Option<&'a str>,
    /// One is critical that is not known, or the calendar is said twice and one of both is critical.
    is_wrong: bool,
}

fn annotations<'a>(cursor: &mut Cursor<'a>) -> Option<Annotations<'a>> {
    let mut all = Annotations {
        zone: None,
        calendar: None,
        is_wrong: false,
    };
    let (mut is_first, mut was_critical) = (true, false);
    while cursor.takes(b"[").is_some() {
        let is_critical = cursor.takes(b"!").is_some();
        let mut here = *cursor;
        if is_first
            && let Some(zone) = here.zone()
            && here.takes(b"]").is_some()
        {
            (*cursor, all.zone, is_first) = (here, Some(zone), false);
            continue;
        }
        is_first = false;
        let is_key = |b: u8| b.is_ascii_lowercase() || b == b'_';
        cursor.next().filter(|b| is_key(*b))?;
        let key = cursor.run(|b| is_key(b) || b.is_ascii_digit() || b == b'-');
        cursor.takes(b"=")?;
        let value = cursor.value()?;
        cursor.takes(b"]")?;
        match (key, all.calendar) {
            ("u-ca", None) => (all.calendar, was_critical) = (Some(value), is_critical),
            ("u-ca", Some(_)) => all.is_wrong |= is_critical || was_critical,
            _ => all.is_wrong |= is_critical,
        }
    }
    cursor.is_at_end().then_some(all)
}

/// DateSpecMonthDay.
fn month_day(cursor: &mut Cursor<'_>) -> Option<(u32, u32)> {
    if cursor.text[cursor.at..].starts_with("--") {
        cursor.at += 2;
    }
    let month = cursor.pair(1, 12)? as u32;
    cursor.takes(b"-");
    let day = cursor.pair(1, 31)? as u32;
    (day <= days_in_month(1972, month)).then_some((month, day))
}

/// DateSpecYearMonth.
fn year_month(cursor: &mut Cursor<'_>) -> Option<(i64, u32)> {
    let year = cursor.year()?;
    cursor.takes(b"-");
    Some((year, cursor.pair(1, 12)? as u32))
}

/// Whether the whole text is this.
fn is_whole<T>(text: &str, of: impl Fn(&mut Cursor<'_>) -> Option<T>) -> bool {
    let mut cursor = Cursor::new(text);
    of(&mut cursor).is_some() && cursor.is_at_end()
}

/// DateTimeUTCOffset, where there is one.
fn offset_into<'a>(cursor: &mut Cursor<'a>, into: &mut Parsed<'a>) -> Option<()> {
    let from = cursor.at;
    if cursor.takes(b"Zz").is_some() {
        into.is_utc = true;
    } else if matches!(cursor.next(), Some(b'+' | b'-')) {
        cursor.offset()?;
        into.offset = Some(&cursor.text[from..cursor.at]);
    }
    Some(())
}

/// The text by one goal, and whether an annotation of it is wrong.
fn by<'a>(text: &'a str, format: Format) -> Option<(Parsed<'a>, bool)> {
    let mut cursor = Cursor::new(text);
    let mut of = Parsed {
        month: 1,
        day: 1,
        ..Parsed::default()
    };
    let short = match format {
        Format::Time => {
            let mut here = cursor;
            let has_letter = here.takes(b"Tt").is_some();
            let from = here.at;
            let time = here
                .time()
                .filter(|_| offset_into(&mut here, &mut of).is_some());
            let read = &text[from..here.at];
            let is_date = !has_letter && (is_whole(read, month_day) || is_whole(read, year_month));
            of.time = time;
            time.filter(|_| !is_date && !of.is_utc).map(|_| here)
        }
        Format::MonthDay => {
            let mut here = cursor;
            month_day(&mut here).map(|(month, day)| {
                (of.month, of.day) = (month, day);
                here
            })
        }
        Format::YearMonth => {
            let mut here = cursor;
            year_month(&mut here).map(|(year, month)| {
                (of.year, of.month) = (Some(year), month);
                here
            })
        }
        _ => None,
    };
    if let Some(mut here) = short
        && let Some(all) = annotations(&mut here)
    {
        let is_other = all
            .calendar
            .is_some_and(|of| !of.eq_ignore_ascii_case("iso8601"));
        let is_wrong = all.is_wrong || is_other && format != Format::Time;
        (of.zone, of.calendar) = (all.zone, all.calendar);
        return Some((of, is_wrong));
    }
    let (year, month, day) = cursor.date()?;
    of = Parsed {
        year: Some(year),
        month: month as u32,
        day: day as u32,
        ..Parsed::default()
    };
    if cursor.takes(b"Tt ").is_some() {
        of.time = Some(cursor.time()?);
        offset_into(&mut cursor, &mut of)?;
    }
    let all = annotations(&mut cursor)?;
    (of.zone, of.calendar) = (all.zone, all.calendar);
    let fits = match format {
        Format::Zoned => of.zone.is_some(),
        Format::Instant => of.time.is_some() && (of.is_utc || of.offset.is_some()),
        Format::Time => of.time.is_some() && !of.is_utc,
        _ => !of.is_utc,
    };
    fits.then_some((of, all.is_wrong))
}

/// §13.35 ParseISODateTime ( isoString, allowedFormats ).
pub fn date_time<'a>(text: &'a str, formats: &[Format]) -> Result<Parsed<'a>> {
    let read = text
        .is_ascii()
        .then(|| formats.iter().find_map(|format| by(text, *format)));
    match read.flatten() {
        Some((of, false)) => Ok(of),
        Some(_) => range("an annotation of the text is wrong"),
        None => range("the text is none that RFC 9557 has for it"),
    }
}

const ANY: [Format; 6] = [
    Format::Zoned,
    Format::DateTime,
    Format::Instant,
    Format::Time,
    Format::MonthDay,
    Format::YearMonth,
];

/// §13.36 ParseTemporalCalendarString ( string ).
pub fn calendar(text: &str) -> Result<&str> {
    if let Ok(of) = date_time(text, &ANY) {
        return Ok(of.calendar.unwrap_or("iso8601"));
    }
    let mut cursor = Cursor::new(text);
    let value = cursor.value().filter(|_| cursor.is_at_end());
    value.map_or_else(|| range("the text names no calendar"), Ok)
}

/// §11.1.8 ToTemporalTimeZoneIdentifier ( temporalTimeZoneLike ) of a text: §13.38 ParseTemporalTimeZoneString ( timeZoneString ), and the
/// zone of the name.
pub fn zone(text: &str) -> Result<TimeZone> {
    if let Some(zone) = identifier(text) {
        return zone;
    }
    let of = date_time(text, &ANY)?;
    let name = match (of.zone, of.offset) {
        (Some(zone), _) => zone,
        _ if of.is_utc => "UTC",
        (None, Some(offset)) => offset,
        _ => return range("the text names no time zone"),
    };
    identifier(name).unwrap_or_else(|| range("the offset of a time zone has no seconds"))
}

/// The zone of a TimeZoneIdentifier, and none for a text that is no such.
pub fn identifier(text: &str) -> Option<Result<TimeZone>> {
    let mut cursor = Cursor::new(text);
    cursor.zone().filter(|_| cursor.is_at_end())?;
    if text.starts_with(['+', '-']) {
        let (nanoseconds, _) = offset(text).expect("it was read as one");
        return Some(Ok(TimeZone::of_minutes(
            (nanoseconds / (60 * SECOND)) as i32,
        )));
    }
    Some(TimeZone::named(text).map_or_else(|| range("there is no such time zone"), Ok))
}

/// ECMAScript §21.4.1.33.2 ParseTimeZoneOffsetString ( offsetString ) of a whole text, and whether it has seconds.
pub fn offset(text: &str) -> Option<(i64, bool)> {
    let mut cursor = Cursor::new(text);
    let of = cursor.offset()?;
    cursor.is_at_end().then_some(of)
}

/// §12.2.1 ParseMonthCode ( argument ) of a text: the number, and whether the month is a leap month.
pub fn month_code(text: &str) -> Option<(u32, bool)> {
    let rest = text.strip_prefix('M')?;
    let is_leap = rest.len() == 3 && rest.ends_with('L');
    let digits = rest.strip_suffix('L').unwrap_or(rest);
    let number = Cursor::new(digits)
        .digits(2)
        .filter(|_| digits.len() == 2)? as u32;
    (number > 0 || is_leap).then_some((number, is_leap))
}

/// §13.37 ParseTemporalDurationString ( isoString ).
pub fn duration(text: &str) -> Result<Duration> {
    const NONE: &str = "the text is no duration of ISO 8601";
    let read = text.is_ascii().then(|| parts(&mut Cursor::new(text)));
    read.flatten()
        .map_or_else(|| range(NONE), Duration::checked)
}

fn parts(cursor: &mut Cursor<'_>) -> Option<[f64; 10]> {
    let is_negative = cursor.takes(b"+-") == Some(b'-');
    cursor.takes(b"Pp")?;
    let mut of = [0.0; 10];
    let (mut next, mut is_empty) = (0, true);
    // The unit of a letter, and behind which it stands.
    let mut letters: &[u8] = b"YMWD";
    loop {
        if letters.len() == 4 && cursor.takes(b"Tt").is_some() {
            (letters, next, is_empty) = (b"HMS", 0, true);
        }
        let digits = cursor.run(|b| b.is_ascii_digit());
        if digits.is_empty() {
            break;
        }
        let fraction = match cursor.next() {
            Some(b'.' | b',') if letters.len() == 3 => Some(cursor.fraction()?),
            _ => None,
        };
        let letter = cursor.next()?.to_ascii_uppercase();
        cursor.at += 1;
        let at = next + letters[next..].iter().position(|of| *of == letter)?;
        (next, is_empty) = (at + 1, false);
        let unit = if letters.len() == 4 { at } else { at + 4 };
        of[unit] = digits.parse().ok()?;
        if let Some(fraction) = fraction {
            // Of the unit in nanoseconds: each smaller unit has its part of it.
            let mut left = fraction * [3600, 60, 1][at];
            let lengths = [60 * SECOND, SECOND, 1_000_000, 1000, 1];
            for (part, length) in of[5..].iter_mut().zip(lengths).skip(at) {
                *part = (left / length) as f64;
                left %= length;
            }
            break;
        }
    }
    if is_empty || !cursor.is_at_end() {
        return None;
    }
    Some(of.map(|v| if is_negative { 0.0 - v } else { v }))
}
