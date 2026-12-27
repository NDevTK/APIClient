//! What dates, times and durations say of themselves: RFC 9557.

use crate::duration::Duration;
use crate::iso::{Date, DateTime, SECOND, Time};
use crate::round::{RoundingMode, Unit, round};

/// §13.16 ToSecondsStringPrecisionRecord: how much of a time is said.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Precision {
    /// The seconds with the digits that say something.
    Auto,
    Minute,
    Digits(u8),
}

impl Precision {
    /// §13.16 ToSecondsStringPrecisionRecord ( smallestUnit, fractionalDigitCount ), with the unit and the increment to round by.
    pub fn of(smallest: Option<Unit>, digits: Option<u8>) -> (Precision, Unit, i64) {
        match (smallest, digits) {
            (Some(Unit::Minute), _) => (Precision::Minute, Unit::Minute, 1),
            (Some(unit @ Unit::Second), _) => (Precision::Digits(0), unit, 1),
            (Some(unit @ Unit::Millisecond), _) => (Precision::Digits(3), unit, 1),
            (Some(unit @ Unit::Microsecond), _) => (Precision::Digits(6), unit, 1),
            (Some(_), _) => (Precision::Digits(9), Unit::Nanosecond, 1),
            (None, None) => (Precision::Auto, Unit::Nanosecond, 1),
            (None, Some(0)) => (Precision::Digits(0), Unit::Second, 1),
            (None, Some(count)) => {
                let unit = match count {
                    1..=3 => Unit::Millisecond,
                    4..=6 => Unit::Microsecond,
                    _ => Unit::Nanosecond,
                };
                let zeros = (9 - count) % 3;
                (Precision::Digits(count), unit, 10_i64.pow(zeros.into()))
            }
        }
    }
}

/// How much of an annotation is said: §13.10 GetTemporalShowCalendarNameOption and §13.11 GetTemporalShowTimeZoneNameOption.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Show {
    Auto,
    Always,
    Never,
    Critical,
}

/// §13.25 FormatFractionalSeconds ( subSecondNanoseconds, precision ).
fn fraction(nanoseconds: i64, precision: Precision) -> String {
    let digits = format!("{nanoseconds:09}");
    let digits = match precision {
        Precision::Auto => digits.trim_end_matches('0'),
        Precision::Digits(count) => &digits[..count.into()],
        Precision::Minute => unreachable!("a time without its seconds has no fraction"),
    };
    match digits {
        "" => String::new(),
        _ => format!(".{digits}"),
    }
}

/// §3.5.10 PadISOYear ( y ).
fn year(of: i64) -> String {
    match of {
        0..=9999 => format!("{of:04}"),
        _ => {
            let sign = if of < 0 { '-' } else { '+' };
            format!("{sign}{:06}", of.abs())
        }
    }
}

/// §12.3.15 FormatCalendarAnnotation ( id, showCalendar ).
pub fn calendar(id: &str, show: Show) -> String {
    match show {
        Show::Never => String::new(),
        Show::Auto if id == "iso8601" => String::new(),
        Show::Critical => format!("[!u-ca={id}]"),
        _ => format!("[u-ca={id}]"),
    }
}

/// §6.5.4 TemporalZonedDateTimeToString, the annotation of the zone.
pub fn zone(id: &str, show: Show) -> String {
    match show {
        Show::Never => String::new(),
        Show::Critical => format!("[!{id}]"),
        _ => format!("[{id}]"),
    }
}

impl Date {
    pub fn text(self) -> String {
        format!("{}-{:02}-{:02}", year(self.year), self.month, self.day)
    }

    /// §9.5.6 TemporalYearMonthToString ( yearMonth, showCalendar ).
    pub fn month_text(self, id: &str, show: Show) -> String {
        let is_whole = matches!(show, Show::Always | Show::Critical) || id != "iso8601";
        let of = if is_whole {
            self.text()
        } else {
            format!("{}-{:02}", year(self.year), self.month)
        };
        of + &calendar(id, show)
    }

    /// §10.5.3 TemporalMonthDayToString ( monthDay, showCalendar ).
    pub fn day_text(self, id: &str, show: Show) -> String {
        let is_whole = matches!(show, Show::Always | Show::Critical) || id != "iso8601";
        let of = if is_whole {
            self.text()
        } else {
            format!("{:02}-{:02}", self.month, self.day)
        };
        of + &calendar(id, show)
    }
}

impl Time {
    /// §13.26 FormatTimeString.
    pub fn text(self, precision: Precision) -> String {
        let [hour, minute, second, ..] = self.clock();
        let of = format!("{hour:02}:{minute:02}");
        if precision == Precision::Minute {
            return of;
        }
        format!("{of}:{second:02}{}", fraction(self.0 % SECOND, precision))
    }
}

impl DateTime {
    pub fn text(self, precision: Precision) -> String {
        format!("{}T{}", self.date.text(), self.time.text(precision))
    }
}

/// §11.1.6 FormatUTCOffsetNanoseconds ( offsetNanoseconds ).
pub fn offset(nanoseconds: i64) -> String {
    let sign = if nanoseconds < 0 { '-' } else { '+' };
    let of = Time(nanoseconds.abs());
    let precision = match of.0 % (60 * SECOND) {
        0 => Precision::Minute,
        _ => Precision::Auto,
    };
    format!("{sign}{}", of.text(precision))
}

/// §11.1.7 FormatDateTimeUTCOffsetRounded ( offsetNanoseconds ).
pub fn offset_rounded(nanoseconds: i64) -> String {
    let minute = i128::from(60 * SECOND);
    offset(round(nanoseconds.into(), minute, RoundingMode::HalfExpand) as i64)
}

impl Duration {
    /// §7.5.40 TemporalDurationToString ( duration, precision ).
    pub fn text(&self, precision: Precision) -> String {
        // A part is a whole number of at most 2^53 of its unit, or as many as a number of 64 bits has exactly.
        let part = |at: usize, letter: char| match self.0[at].abs() {
            0.0 => String::new(),
            of => format!("{of:.0}{letter}"),
        };
        let date = [(0, 'Y'), (1, 'M'), (2, 'W'), (3, 'D')].map(|(at, letter)| part(at, letter));
        let mut time = part(4, 'H') + &part(5, 'M');
        let below = {
            let mut of = [0.0; 10];
            of[6..].copy_from_slice(&self.0[6..]);
            Duration(of).time().unsigned_abs()
        };
        if below != 0 || self.largest() >= Unit::Second || precision != Precision::Auto {
            let second = u128::from(SECOND.unsigned_abs());
            let fraction = fraction((below % second) as i64, precision);
            time += &format!("{}{fraction}S", below / second);
        }
        let sign = if self.sign() < 0 { "-" } else { "" };
        let before = if time.is_empty() { "" } else { "T" };
        format!("{sign}P{}{before}{time}", date.concat())
    }
}
