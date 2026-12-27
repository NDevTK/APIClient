//! §7.5.32 to §7.5.39, §5.5.12 to §5.5.14 and §6.5.5 to §6.5.8: what lies between two times, and how long a duration is from a date on.

use crate::calendar::Calendar;
use crate::duration::{Days, Internal, round_time, time_checked};
use crate::iso::{Date, DateTime, valid_instant};
use crate::round::{RoundingMode, Unit, quotient};
use crate::zone::{Disambiguation, TimeZone};
use crate::{Overflow, Result, range};

/// §13.43 GetDifferenceSettings, what it returns.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settings {
    pub largest: Unit,
    pub smallest: Unit,
    pub increment: i64,
    pub mode: RoundingMode,
}

impl Settings {
    fn rounds(&self) -> bool {
        self.smallest != Unit::Nanosecond || self.increment != 1
    }
}

/// What a duration is counted from: a local time, with a zone where its days are as long as that zone's.
#[derive(Clone, Copy)]
pub struct Origin<'a> {
    pub at: DateTime,
    pub epoch: i128,
    pub zone: Option<&'a TimeZone>,
    pub calendar: Calendar,
}

/// §7.5.33 ComputeNudgeWindow: the durations on both sides of one, and where they lead to.
struct Window {
    /// The numbers of the unit.
    steps: [i64; 2],
    durations: [Days; 2],
    epochs: [i128; 2],
}

/// §7.5.32 Duration Nudge Result Records.
struct Nudged {
    duration: Internal,
    epoch: i128,
    expands: bool,
}

/// The days with one unit put to a number, and what is smaller to none.
fn with(of: Days, unit: Unit, number: i64) -> Result<Days> {
    let of = match unit {
        Unit::Year => Days {
            years: number,
            ..Days::default()
        },
        Unit::Month => Days {
            months: number,
            weeks: 0,
            days: 0,
            ..of
        },
        Unit::Week => Days {
            weeks: number,
            days: 0,
            ..of
        },
        _ => Days { days: number, ..of },
    };
    of.checked()
}

impl<'a> Origin<'a> {
    pub fn plain(at: DateTime, calendar: Calendar) -> Origin<'a> {
        Origin {
            at,
            epoch: at.epoch(),
            zone: None,
            calendar,
        }
    }

    pub fn zoned(epoch: i128, zone: &'a TimeZone, calendar: Calendar) -> Origin<'a> {
        Origin {
            at: zone.local(epoch),
            epoch,
            zone: Some(zone),
            calendar,
        }
    }

    fn instant(&self, date: Date) -> Result<i128> {
        let at = date.at(self.at.time);
        match self.zone {
            None => Ok(at.epoch()),
            Some(zone) => zone.epoch(at, Disambiguation::Compatible),
        }
    }

    fn after(&self, duration: Days) -> Result<i128> {
        let date = self
            .calendar
            .add(self.at.date, duration, Overflow::Constrain)?;
        self.instant(date)
    }

    fn window(
        &self,
        of: Internal,
        sign: i64,
        (unit, increment): (Unit, i64),
        shifts: bool,
    ) -> Result<Window> {
        let number = match unit {
            Unit::Year => of.date.years,
            Unit::Month => of.date.months,
            Unit::Week => {
                // The years and the months have to lead to a date.
                let whole = with(of.date, Unit::Week, 0)?;
                self.calendar
                    .add(self.at.date, whole, Overflow::Constrain)?;
                of.date.weeks + of.date.days / 7
            }
            _ => of.date.days,
        };
        let step = increment * sign;
        let first = number / increment * increment + if shifts { step } else { 0 };
        let steps = [first, first + step];
        let durations = [
            with(of.date, unit, steps[0])?,
            with(of.date, unit, steps[1])?,
        ];
        let from = match durations[0].sign() {
            0 => self.epoch,
            _ => self.after(durations[0])?,
        };
        Ok(Window {
            steps,
            durations,
            epochs: [from, self.after(durations[1])?],
        })
    }

    /// §7.5.34 NudgeToCalendarUnit: the duration rounded, and how many of the unit it is.
    fn in_calendar_unit(
        &self,
        of: Internal,
        to: i128,
        settings: &Settings,
    ) -> Result<(Nudged, f64)> {
        let sign = if of.sign() < 0 { -1 } else { 1 };
        let unit = (settings.smallest, settings.increment);
        let is_in = |window: &Window| {
            let [from, end] = window.epochs;
            from.min(end) <= to && to <= from.max(end)
        };
        let mut expands = false;
        let mut window = self.window(of, sign, unit, false)?;
        if !is_in(&window) {
            window = self.window(of, sign, unit, true)?;
            expands = true;
            if !is_in(&window) {
                return range("the duration leads out of the range of Temporal");
            }
        }
        let [from, end] = window.epochs;
        let (part, whole) = ((to - from).abs(), (end - from).abs());
        if whole == 0 {
            return range("the duration leads out of the range of Temporal");
        }
        let [first, last] = window.steps;
        let step = i128::from(settings.increment * sign);
        let total = quotient(i128::from(first) * whole + part * step, whole);
        let is_odd = (first / settings.increment) % 2 != 0;
        let is_up = part == whole
            || part != 0
                && settings
                    .mode
                    .is_up(sign < 0, (part * 2).cmp(&whole), is_odd);
        debug_assert!(first.abs() < last.abs(), "the second is behind the first");
        let at = usize::from(is_up);
        let nudged = Nudged {
            duration: Internal {
                date: window.durations[at],
                time: 0,
            },
            epoch: window.epochs[at],
            expands: expands || is_up,
        };
        Ok((nudged, total))
    }

    /// §7.5.35 NudgeToZonedTime: the days are as long as the zone's.
    fn in_zoned_time(&self, of: Internal, settings: &Settings) -> Result<Nudged> {
        let sign = if of.sign() < 0 { -1 } else { 1 };
        let start = self
            .calendar
            .add(self.at.date, of.date, Overflow::Constrain)?;
        let (from, end) = (self.instant(start)?, self.instant(start.plus(sign))?);
        let round = |time| round_time(time, settings.increment, settings.smallest, settings.mode);
        let mut time = round(of.time)?;
        let beyond = time - (end - from);
        let expands = beyond.signum() != -i128::from(sign);
        if expands {
            time = round(beyond)?;
        }
        let days = of.date.days + if expands { sign } else { 0 };
        Ok(Nudged {
            duration: Internal {
                date: with(of.date, Unit::Day, days)?,
                time,
            },
            epoch: time + if expands { end } else { from },
            expands,
        })
    }

    /// §7.5.37 BubbleRelativeDuration: what rounding made a whole of a larger unit is one.
    fn bubbled(&self, mut of: Nudged, sign: i64, settings: &Settings) -> Result<Internal> {
        let from = settings.smallest.min(Unit::Day);
        let units = Unit::ALL.get(settings.largest as usize..from as usize);
        for unit in units.unwrap_or_default().iter().rev() {
            if *unit == Unit::Week && settings.largest != Unit::Week {
                continue;
            }
            let number = match unit {
                Unit::Year => of.duration.date.years,
                Unit::Month => of.duration.date.months,
                _ => of.duration.date.weeks,
            };
            let larger = with(of.duration.date, *unit, number + sign)?;
            let beyond = of.epoch - self.after(larger)?;
            if beyond.signum() == -i128::from(sign) {
                break;
            }
            of.duration = Internal {
                date: larger,
                time: 0,
            };
        }
        Ok(of.duration)
    }

    /// §7.5.38 RoundRelativeDuration, of the duration that leads from here to the instant `to`.
    pub fn rounded(&self, of: Internal, to: i128, settings: &Settings) -> Result<Internal> {
        let sign = if of.sign() < 0 { -1 } else { 1 };
        let is_irregular = settings.smallest.is_calendar()
            || self.zone.is_some() && settings.smallest == Unit::Day;
        let nudged = if is_irregular {
            self.in_calendar_unit(of, to, settings)?.0
        } else if self.zone.is_some() {
            self.in_zoned_time(of, settings)?
        } else {
            in_days_or_time(of, to, settings)?
        };
        if nudged.expands && settings.smallest != Unit::Week {
            return self.bubbled(nudged, sign, settings);
        }
        Ok(nudged.duration)
    }

    /// §7.5.39 TotalRelativeDuration.
    fn total(&self, of: Internal, to: i128, unit: Unit) -> Result<f64> {
        if unit.is_calendar() || self.zone.is_some() && unit == Unit::Day {
            let settings = Settings {
                largest: unit,
                smallest: unit,
                increment: 1,
                mode: RoundingMode::Trunc,
            };
            return Ok(self.in_calendar_unit(of, to, &settings)?.1);
        }
        let day = i128::from(Unit::Day.nanoseconds());
        let time = of.time + i128::from(of.date.days) * day;
        Ok(quotient(time, unit.nanoseconds().into()))
    }
}

/// §7.5.36 NudgeToDayOrTime: every day has 24 hours.
fn in_days_or_time(of: Internal, to: i128, settings: &Settings) -> Result<Nudged> {
    let day = i128::from(Unit::Day.nanoseconds());
    let time = of.time + i128::from(of.date.days) * day;
    let rounded = round_time(time, settings.increment, settings.smallest, settings.mode)?;
    let more = rounded / day - time / day;
    let (days, left) = match settings.largest.is_date() {
        true => ((rounded / day) as i64, rounded % day),
        false => (0, rounded),
    };
    Ok(Nudged {
        duration: Internal {
            date: with(of.date, Unit::Day, days)?,
            time: left,
        },
        epoch: to + rounded - time,
        expands: more.signum() == time.signum(),
    })
}

/// §5.5.12 DifferenceISODateTime ( isoDateTime1, isoDateTime2, calendar, largestUnit ).
fn between_date_times(one: DateTime, two: DateTime, calendar: Calendar, largest: Unit) -> Internal {
    let day = i128::from(Unit::Day.nanoseconds());
    let mut time = i128::from(two.time.0 - one.time.0);
    let mut date = two.date;
    let sign = time.signum() as i64;
    if sign != 0 && sign == one.date.cmp(&date) as i64 {
        date = date.plus(sign);
        time -= i128::from(sign) * day;
    }
    let mut days = calendar.until(one.date, date, largest.min(Unit::Day));
    if largest > Unit::Day {
        time += i128::from(days.days) * day;
        days.days = 0;
    }
    Internal { date: days, time }
}

const NOT_WITHIN: &str = "the date and time are outside of the range of Temporal";

/// §5.5.13 DifferencePlainDateTimeWithRounding.
pub fn date_times(
    one: DateTime,
    two: DateTime,
    calendar: Calendar,
    settings: &Settings,
) -> Result<Internal> {
    if one == two {
        return Ok(Internal::default());
    }
    if !one.is_within() || !two.is_within() {
        return range(NOT_WITHIN);
    }
    let of = between_date_times(one, two, calendar, settings.largest);
    if !settings.rounds() {
        return Ok(of);
    }
    Origin::plain(one, calendar).rounded(of, two.epoch(), settings)
}

/// §5.5.14 DifferencePlainDateTimeWithTotal.
pub fn date_times_total(
    one: DateTime,
    two: DateTime,
    calendar: Calendar,
    unit: Unit,
) -> Result<f64> {
    if one == two {
        return Ok(0.0);
    }
    if !one.is_within() || !two.is_within() {
        return range(NOT_WITHIN);
    }
    let of = between_date_times(one, two, calendar, unit);
    Origin::plain(one, calendar).total(of, two.epoch(), unit)
}

/// §8.5.6 DifferenceInstant.
pub fn instants(one: i128, two: i128, settings: &Settings) -> Result<Internal> {
    let time = round_time(
        two - one,
        settings.increment,
        settings.smallest,
        settings.mode,
    )?;
    let date = Days::default();
    Ok(Internal { date, time })
}

/// §6.5.6 DifferenceZonedDateTime ( ns1, ns2, timeZone, calendar, largestUnit ).
fn between_zoned(origin: &Origin<'_>, two: i128, largest: Unit) -> Result<Internal> {
    let zone = origin.zone.expect("it is of a zone");
    let (from, to) = (origin.at, zone.local(two));
    if from.date == to.date {
        let (date, time) = (Days::default(), two - origin.epoch);
        return Ok(Internal { date, time });
    }
    let sign = if two < origin.epoch { 1 } else { -1 };
    let most = if sign < 0 { 2 } else { 1 };
    let first = i64::from((to.time.0 - from.time.0).signum() == sign);
    for more in first..=most {
        let date = to.date.plus(more * sign);
        let instant = zone.epoch(date.at(from.time), Disambiguation::Compatible)?;
        let time = two - instant;
        if time.signum() != i128::from(sign) {
            let date = origin
                .calendar
                .until(from.date, date, largest.min(Unit::Day));
            return Ok(Internal { date, time });
        }
    }
    range("the days between two times of the zone are none")
}

/// §6.5.7 DifferenceZonedDateTimeWithRounding.
pub fn zoned(origin: &Origin<'_>, two: i128, settings: &Settings) -> Result<Internal> {
    if !settings.largest.is_date() {
        return instants(origin.epoch, two, settings);
    }
    let of = between_zoned(origin, two, settings.largest)?;
    if !settings.rounds() {
        return Ok(of);
    }
    origin.rounded(of, two, settings)
}

/// §6.5.8 DifferenceZonedDateTimeWithTotal.
pub fn zoned_total(origin: &Origin<'_>, two: i128, unit: Unit) -> Result<f64> {
    if !unit.is_date() {
        return Ok(quotient(two - origin.epoch, unit.nanoseconds().into()));
    }
    let of = between_zoned(origin, two, unit)?;
    origin.total(of, two, unit)
}

/// §6.5.5 AddZonedDateTime ( epochNanoseconds, timeZone, calendar, duration, overflow ).
pub fn add_zoned(
    epoch: i128,
    zone: &TimeZone,
    calendar: Calendar,
    more: Internal,
    overflow: Overflow,
) -> Result<i128> {
    let from = match more.date.sign() {
        0 => epoch,
        _ => {
            let local = zone.local(epoch);
            let date = calendar.add(local.date, more.date, overflow)?;
            let at = date.at(local.time).checked()?;
            zone.epoch(at, Disambiguation::Compatible)?
        }
    };
    valid_instant(from + time_checked(more.time)?)
}

/// §8.5.7 RoundTemporalInstant ( ns, increment, unit, roundingMode ).
pub fn round_instant(epoch: i128, increment: i64, unit: Unit, mode: RoundingMode) -> i128 {
    let increment = i128::from(increment) * i128::from(unit.nanoseconds());
    crate::round::round_as_positive(epoch, increment, mode)
}

/// §7.3.23 Temporal.Duration.prototype.total ( totalOf ) and §7.3.20 Temporal.Duration.prototype.round, without a date.
pub fn total(time: i128, unit: Unit) -> f64 {
    quotient(time, unit.nanoseconds().into())
}
