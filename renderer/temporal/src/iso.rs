//! §3.5 Abstract Operations for Temporal.PlainDate Objects, §4.5 for Temporal.PlainTime Objects and §5.5 for Temporal.PlainDateTime
//! Objects: the days of the ISO 8601 calendar, the times of a day, and how far both reach.

use crate::round::{RoundingMode, Unit, round};
use crate::{Overflow, Result, range};
use renderer_locale::zone;

pub const SECOND: i64 = 1_000_000_000;
pub const DAY: i64 = 86_400 * SECOND;
/// ECMAScript §21.4.1.1 Time Values and Time Range, in nanoseconds: 10^8 days on both sides of 1970.
pub const MOST_INSTANT: i128 = 100_000_000 * DAY as i128;

/// §3.5.1 ISO Date Records. The year may be any that a duration leads to.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Date {
    pub year: i64,
    pub month: u32,
    pub day: u32,
}

/// §4.5.1 Time Records, without the days: the nanoseconds since midnight.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Time(pub i64);

/// §5.5.1 ISO Date-Time Records.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct DateTime {
    pub date: Date,
    pub time: Time,
}

pub fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// §12.3.17 ISODaysInMonth ( year, month ).
pub fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 => 28 + u32::from(is_leap(year)),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// §9.5.4 BalanceISOYearMonth ( year, month ), whose month counts from 1.
pub fn balance_year_month(year: i64, month: i64) -> (i64, u32) {
    let month = month - 1;
    (year + month.div_euclid(12), month.rem_euclid(12) as u32 + 1)
}

impl Date {
    pub fn new(year: i64, month: u32, day: u32) -> Date {
        debug_assert!(
            (1..=12).contains(&month) && (1..=days_in_month(year, month)).contains(&day),
            "a day that is there: {year}-{month}-{day}"
        );
        Date { year, month, day }
    }

    /// §3.5.7 RegulateISODate ( year, month, day, overflow ).
    pub fn regulated(year: i64, month: i64, day: i64, overflow: Overflow) -> Result<Date> {
        let near = month.clamp(1, 12);
        let last = i64::from(days_in_month(year, near as u32));
        let of = (near, day.clamp(1, last));
        if overflow == Overflow::Reject && of != (month, day) {
            return range("the date is none of the calendar");
        }
        Ok(Date::new(year, of.0 as u32, of.1 as u32))
    }

    pub fn of_days(days: i64) -> Date {
        let (year, month, day) = zone::date(days);
        Date { year, month, day }
    }

    /// §13.1 ISODateToEpochDays ( year, month, date ): the days since 1970.
    pub fn days(self) -> i64 {
        zone::days(self.year, self.month, self.day.into())
    }

    /// §3.5.9 AddDaysToISODate ( isoDate, days ).
    pub fn plus(self, days: i64) -> Date {
        Date::of_days(self.days() + days)
    }

    /// §12.3.20 ISODayOfWeek ( isoDate ): Monday is 1.
    pub fn day_of_week(self) -> u32 {
        (self.days() + 3).rem_euclid(7) as u32 + 1
    }

    /// §12.3.19 ISODayOfYear ( isoDate ).
    pub fn day_of_year(self) -> u32 {
        (self.days() - zone::days(self.year, 1, 1)) as u32 + 1
    }

    /// §12.3.18 ISOWeekOfYear ( isoDate ): the week, and the year that it is of, which is that of its Thursday.
    pub fn week(self) -> (u32, i64) {
        let thursday = self.plus(4 - i64::from(self.day_of_week()));
        ((thursday.day_of_year() - 1) / 7 + 1, thursday.year)
    }

    /// §3.5.12 ISODateWithinLimits ( isoDate ).
    pub fn is_within(self) -> bool {
        self.at(Time::NOON).is_within()
    }

    pub fn checked(self) -> Result<Date> {
        if self.is_within() {
            return Ok(self);
        }
        range("the date is outside of the range of Temporal")
    }

    /// §9.5.3 ISOYearMonthWithinLimits ( isoDate ).
    pub fn is_month_within(self) -> bool {
        let of = (self.year, self.month);
        ((-271_821, 4)..=(275_760, 9)).contains(&of)
    }

    /// §5.5.3 CombineISODateAndTimeRecord ( isoDate, time ).
    pub fn at(self, time: Time) -> DateTime {
        DateTime { date: self, time }
    }
}

/// The hour, the minute, the second, the millisecond, the microsecond and the nanosecond.
pub type Clock = [i64; 6];
const MOST: Clock = [23, 59, 59, 999, 999, 999];
const LENGTHS: Clock = [3600 * SECOND, 60 * SECOND, SECOND, 1_000_000, 1000, 1];

impl Time {
    pub const MIDNIGHT: Time = Time(0);
    pub const NOON: Time = Time(DAY / 2);

    /// §4.5.8 RegulateTime ( hour, minute, second, millisecond, microsecond, nanosecond, overflow ).
    pub fn regulated(of: Clock, overflow: Overflow) -> Result<Time> {
        let mut time = 0;
        for ((of, most), length) in of.iter().zip(MOST).zip(LENGTHS) {
            let near = (*of).clamp(0, most);
            if near != *of && overflow == Overflow::Reject {
                return range("the time is none of a day");
            }
            time += near * length;
        }
        Ok(Time(time))
    }

    pub fn clock(self) -> Clock {
        let mut left = self.0;
        LENGTHS.map(|length| {
            let of = left / length;
            left %= length;
            of
        })
    }

    /// §4.5.15 AddTime ( time, timeDuration ): the time, and how many days later it is.
    pub fn plus(self, nanoseconds: i128) -> (i64, Time) {
        let sum = i128::from(self.0) + nanoseconds;
        let day = i128::from(DAY);
        (sum.div_euclid(day) as i64, Time(sum.rem_euclid(day) as i64))
    }

    /// §4.5.16 RoundTime ( time, increment, unit, roundingMode ): the time, and how many days later it is.
    pub fn rounded(self, increment: i64, unit: Unit, mode: RoundingMode) -> (i64, Time) {
        // What is above the unit stays, and a half is even among those of the next larger one.
        let above = match unit {
            Unit::Day | Unit::Hour => DAY,
            _ => unit.larger().nanoseconds(),
        };
        let (whole, part) = (self.0 / above * above, self.0 % above);
        let part = round(
            part.into(),
            i128::from(increment) * i128::from(unit.nanoseconds()),
            mode,
        );
        Time(whole).plus(part)
    }
}

impl DateTime {
    /// §11.1.2 GetISOPartsFromEpoch ( epochNanoseconds ), of any number of them.
    pub fn of_epoch(nanoseconds: i128) -> DateTime {
        let day = i128::from(DAY);
        DateTime {
            date: Date::of_days(nanoseconds.div_euclid(day) as i64),
            time: Time(nanoseconds.rem_euclid(day) as i64),
        }
    }

    /// ECMAScript §21.4.1.20 GetUTCEpochNanoseconds ( isoDateTime ).
    pub fn epoch(self) -> i128 {
        i128::from(self.date.days()) * i128::from(DAY) + i128::from(self.time.0)
    }

    /// §5.5.4 ISODateTimeWithinLimits ( isoDateTime ).
    pub fn is_within(self) -> bool {
        self.epoch().abs() < MOST_INSTANT + i128::from(DAY)
    }

    pub fn checked(self) -> Result<DateTime> {
        if self.is_within() {
            return Ok(self);
        }
        range("the date and time are outside of the range of Temporal")
    }

    pub fn plus(self, nanoseconds: i128) -> DateTime {
        DateTime::of_epoch(self.epoch() + nanoseconds)
    }

    /// §5.5.11 RoundISODateTime ( isoDateTime, increment, unit, roundingMode ).
    pub fn rounded(self, increment: i64, unit: Unit, mode: RoundingMode) -> DateTime {
        let (days, time) = self.time.rounded(increment, unit, mode);
        self.date.plus(days).at(time)
    }
}

/// §8.5.1 IsValidEpochNanoseconds ( epochNanoseconds ).
pub fn valid_instant(nanoseconds: i128) -> Result<i128> {
    if nanoseconds.abs() <= MOST_INSTANT {
        return Ok(nanoseconds);
    }
    range("the instant is outside of the range of Temporal")
}
