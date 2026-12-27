//! §7.5 Abstract Operations for Temporal.Duration Objects, those that need no date to count from.

use crate::iso::DAY;
use crate::round::{RoundingMode, Unit, round};
use crate::{Result, range};
use std::cmp::Ordering;

/// §7.4 Properties of Temporal.Duration Instances: whole numbers in the order of the units, as numbers of ECMAScript have them.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Duration(pub [f64; 10]);

/// §7.5.1 Date Duration Records.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Days {
    pub years: i64,
    pub months: i64,
    pub weeks: i64,
    pub days: i64,
}

/// §7.5.3 Internal Duration Records: the time in nanoseconds.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Internal {
    pub date: Days,
    pub time: i128,
}

const LENGTHS: [i128; 7] = [
    DAY as i128,
    3_600_000_000_000,
    60_000_000_000,
    1_000_000_000,
    1_000_000,
    1000,
    1,
];
/// §7.5.3: maxTimeDuration, and one more.
const TOO_LONG: i128 = (1 << 53) * 1_000_000_000;
const OUTSIDE: &str = "the duration is longer than Temporal has any";

/// §7.5.22 AddTimeDuration ( one, two ) and its like, of the sum.
pub fn time_checked(time: i128) -> Result<i128> {
    if time.abs() < TOO_LONG {
        return Ok(time);
    }
    range(OUTSIDE)
}

/// §7.5.30 RoundTimeDuration ( timeDuration, increment, unit, roundingMode ).
pub fn round_time(time: i128, increment: i64, unit: Unit, mode: RoundingMode) -> Result<i128> {
    let increment = i128::from(increment) * i128::from(unit.nanoseconds());
    time_checked(round(time, increment, mode))
}

impl Days {
    /// §7.5.9 CreateDateDurationRecord ( years, months, weeks, days ).
    pub fn checked(self) -> Result<Days> {
        let of = [self.years, self.months, self.weeks, self.days].map(|v| v as f64);
        let mut all = [0.0; 10];
        all[..4].copy_from_slice(&of);
        Duration::checked(all).map(|_| self)
    }

    /// §7.5.14 DateDurationSign ( dateDuration ).
    pub fn sign(self) -> i64 {
        let of = [self.years, self.months, self.weeks, self.days];
        of.into_iter().find(|v| *v != 0).map_or(0, i64::signum)
    }

    pub fn negated(self) -> Days {
        Days {
            years: -self.years,
            months: -self.months,
            weeks: -self.weeks,
            days: -self.days,
        }
    }
}

impl Internal {
    /// §7.5.15 InternalDurationSign ( internalDuration ).
    pub fn sign(self) -> i64 {
        match self.date.sign() {
            0 => self.time.signum() as i64,
            sign => sign,
        }
    }
}

impl Duration {
    /// §7.5.16 IsValidDuration, whose numbers are whole.
    pub fn checked(of: [f64; 10]) -> Result<Duration> {
        if of.iter().any(|v| *v > 0.0) && of.iter().any(|v| *v < 0.0) {
            return range("the parts of a duration have one sign");
        }
        if of[..3].iter().any(|v| v.abs() >= 4_294_967_296.0) {
            return range(OUTSIDE);
        }
        // Each is less than the sum may be, before they are added.
        let is_too_long =
            |(v, length): (&f64, i128)| v.abs() >= TOO_LONG as f64 / length as f64 * 2.0;
        if of[3..].iter().zip(LENGTHS).any(is_too_long) {
            return range(OUTSIDE);
        }
        let made = Duration(of.map(|v| v + 0.0));
        time_checked(made.time_with_days())?;
        Ok(made)
    }

    fn part(&self, unit: Unit) -> i64 {
        self.0[unit as usize] as i64
    }

    /// §7.5.21 TimeDurationFromComponents of the hours and what is below them.
    pub fn time(&self) -> i128 {
        let of = self.0[4..].iter().zip(&LENGTHS[1..]);
        of.map(|(v, length)| *v as i128 * length).sum()
    }

    /// The same with the days, each of 24 hours.
    pub fn time_with_days(&self) -> i128 {
        self.time() + self.0[3] as i128 * LENGTHS[0]
    }

    pub fn date(&self) -> Days {
        Days {
            years: self.part(Unit::Year),
            months: self.part(Unit::Month),
            weeks: self.part(Unit::Week),
            days: self.part(Unit::Day),
        }
    }

    /// §7.5.5 ToInternalDurationRecord ( duration ).
    pub fn internal(&self) -> Internal {
        Internal {
            date: self.date(),
            time: self.time(),
        }
    }

    /// §7.5.6 ToInternalDurationRecordWith24HourDays ( duration ).
    pub fn internal_with_days(&self) -> Internal {
        Internal {
            date: Days {
                days: 0,
                ..self.date()
            },
            time: self.time_with_days(),
        }
    }

    /// §7.5.7 ToDateDurationRecordWithoutTime ( duration ).
    pub fn date_without_time(&self) -> Days {
        Days {
            days: (self.time_with_days() / LENGTHS[0]) as i64,
            ..self.date()
        }
    }

    /// §7.5.8 TemporalDurationFromInternal ( internalDuration, largestUnit ).
    pub fn of_internal(of: Internal, largest: Unit) -> Result<Duration> {
        let mut parts = [0.0; 10];
        let Days {
            years,
            months,
            weeks,
            days,
        } = of.date;
        for (part, v) in parts.iter_mut().zip([years, months, weeks, days]) {
            *part = v as f64;
        }
        let first = largest.max(Unit::Day) as usize;
        let mut left = of.time;
        for (at, length) in (first..).zip(&LENGTHS[first - 3..]) {
            let whole = left / length;
            left -= whole * length;
            parts[at] = match at {
                3 => (i128::from(days) + whole) as f64,
                _ => whole as f64,
            };
        }
        Duration::checked(parts)
    }

    pub fn negated(&self) -> Duration {
        Duration(self.0.map(|v| 0.0 - v))
    }

    /// §7.5.13 DurationSign ( duration ).
    pub fn sign(&self) -> i32 {
        let first = self.0.iter().find(|v| **v != 0.0);
        first.map_or(0, |v| if *v < 0.0 { -1 } else { 1 })
    }

    /// §7.5.17 DefaultTemporalLargestUnit ( duration ).
    pub fn largest(&self) -> Unit {
        let first = self.0[..9].iter().position(|v| *v != 0.0);
        Unit::ALL[first.unwrap_or(9)]
    }

    /// §7.5.41 AddDurations ( operation, duration, other ).
    pub fn plus(&self, other: &Duration) -> Result<Duration> {
        let largest = self.largest().min(other.largest());
        if largest.is_calendar() {
            return range("years, months and weeks are added to a date only");
        }
        let time = time_checked(self.time_with_days() + other.time_with_days())?;
        let date = Days::default();
        Duration::of_internal(Internal { date, time }, largest)
    }
}

/// §7.5.25 CompareTimeDuration ( one, two ), as a script has it.
pub fn order(of: Ordering) -> i32 {
    of as i32
}
