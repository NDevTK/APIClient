//! §7 Temporal.Duration Objects.

use super::instants::duration;
use super::state::{Is, Kind};
use super::take::{Asked, Reads, Take, with_lengths};
use super::{
    Answer, UnitOption, class, construct, divides, function, go, method, mode, on, precision, read,
    unit, validated, value_of, whole,
};
use crate::builtins::Native;
use crate::builtins::intl::duration::to_locale_text;
use crate::machine::{Next, Step};
use renderer_heap::Value;
use renderer_temporal::calendar::Calendar;
use renderer_temporal::duration::{Days, Duration, Internal, round_time, time_checked};
use renderer_temporal::iso::{DAY, Date, DateTime, Time};
use renderer_temporal::relative::{
    Origin, Settings, add_zoned, date_times, date_times_total, total, zoned, zoned_total,
};
use renderer_temporal::round::Unit;
use renderer_temporal::text::Precision;
use renderer_temporal::{Overflow, Result, Wrong};

const HERE: Kind = Kind::Duration;
const LIKE: Take = Take::Like(HERE);

pub const NATIVES: &[Native] = &[
    class(HERE, "Duration", 0, |s| {
        construct(s, HERE, &[Take::Integral; 10], |_, got| {
            let parts = std::array::from_fn(|i| got[i].as_number().expect("a whole number"));
            Ok(Is::Duration(Duration::checked(parts)?))
        })
    }),
    function(HERE, "from", 1, |s| {
        go(s, None, &[LIKE], |_, got| Ok(Answer::Value(got[0])))
    }),
    function(HERE, "compare", 2, compare),
    method(HERE, "with", 1, |s| {
        on(s, HERE, "with", &[Take::Lengths], |s, this, got| {
            Ok(Is::Duration(with_lengths(s.mem, got[0], &of(&this))?).into())
        })
    }),
    method(HERE, "negated", 0, |s| {
        on(s, HERE, "negated", &[], |_, this, _| {
            Ok(Is::Duration(of(&this).negated()).into())
        })
    }),
    method(HERE, "abs", 0, |s| {
        on(s, HERE, "abs", &[], |_, this, _| {
            Ok(Is::Duration(Duration(of(&this).0.map(f64::abs))).into())
        })
    }),
    method(HERE, "add", 1, |s| add(s, "add", 1)),
    method(HERE, "subtract", 1, |s| add(s, "subtract", -1)),
    method(HERE, "round", 1, round),
    method(HERE, "total", 1, total_of),
    method(HERE, "toString", 0, |s| {
        let takes = [Take::Options(Reads::Time, None)];
        on(s, HERE, "toString", &takes, |s, this, got| {
            let got = read(s, got[0]);
            if unit(got[2]) == UnitOption::Is(Unit::Minute) {
                return Err(Wrong::Range("A duration is said to the second"));
            }
            let (precision, unit, increment) = precision(got[0], got[2])?;
            let this = of(&this);
            if unit == Unit::Nanosecond && increment == 1 {
                return Ok(Answer::Text(this.text(precision)));
            }
            let Internal { date, time } = this.internal();
            let time = round_time(time, increment, unit, mode(got[1]))?;
            let largest = this.largest().min(Unit::Second);
            let of = Duration::of_internal(Internal { date, time }, largest)?;
            Ok(Answer::Text(of.text(precision)))
        })
    }),
    method(HERE, "toLocaleString", 0, to_locale_text),
    method(HERE, "toJSON", 0, |s| {
        on(s, HERE, "toJSON", &[], |_, this, _| {
            Ok(Answer::Text(of(&this).text(Precision::Auto)))
        })
    }),
    method(HERE, "valueOf", 0, |s| value_of(s, HERE)),
];

fn of(this: &Is) -> Duration {
    match this {
        Is::Duration(of) => *of,
        _ => unreachable!("the receiver is a duration"),
    }
}

fn add(s: &mut Step<'_, '_>, member: &str, sign: i32) -> Next {
    on(s, HERE, member, &[LIKE], |s, this, got| {
        let other = duration(s, got[0], sign);
        Ok(Is::Duration(of(&this).plus(&other)?).into())
    })
}

/// §7.5.29 DateDurationDays ( dateDuration, plainRelativeTo ).
fn days_from(of: Days, from: Date, calendar: Calendar) -> Result<i64> {
    let whole = Days { days: 0, ..of };
    if whole.sign() == 0 {
        return Ok(of.days);
    }
    let later = calendar.add(from, whole, Overflow::Constrain)?;
    Ok(of.days + later.days() - from.days())
}

/// §7.2.3 Temporal.Duration.compare ( one, two [ , options ] ).
fn compare(s: &mut Step<'_, '_>) -> Next {
    let takes = [LIKE, LIKE, Take::Options(Reads::Relative, None)];
    go(s, None, &takes, |s, got| {
        let of = [duration(s, got[0], 1), duration(s, got[1], 1)];
        let relative = read(s, got[2])[0];
        let order = |of: [i128; 2]| Ok(Answer::Number(f64::from(of[0].cmp(&of[1]) as i32)));
        if of[0] == of[1] {
            return Ok(Answer::Number(0.0));
        }
        let largest = of[0].largest().min(of[1].largest());
        let relative = s.instance(relative);
        if let Some(Is::Zoned(epoch, zone, calendar)) = &relative
            && largest.is_date()
        {
            let after = |of: Duration| {
                let overflow = Overflow::Constrain;
                add_zoned(*epoch, zone, *calendar, of.internal(), overflow)
            };
            return order([after(of[0])?, after(of[1])?]);
        }
        let days = |of: &Duration| match &relative {
            _ if !largest.is_calendar() => Ok(of.date().days),
            Some(Is::Date(date, calendar)) => days_from(of.date(), *date, *calendar),
            _ => Err(Wrong::Range("A date is needed to compare the durations")),
        };
        let time =
            |of: &Duration| time_checked(of.time() + i128::from(days(of)?) * i128::from(DAY));
        order([time(&of[0])?, time(&of[1])?])
    })
}

const NEEDS_DATE: &str = "A date is needed for years, months and weeks";

/// Where a duration leads to from the midnight of a day.
fn target(of: &Duration, from: Date, calendar: Calendar) -> Result<DateTime> {
    let Internal { mut date, time } = of.internal_with_days();
    let (days, time) = Time::MIDNIGHT.plus(time);
    date.days = days;
    Ok(calendar.add(from, date, Overflow::Constrain)?.at(time))
}

/// §7.3.20 Temporal.Duration.prototype.round ( roundTo ).
fn round(s: &mut Step<'_, '_>) -> Next {
    let takes = [Take::Options(Reads::RoundDuration, Some(Asked::Smallest))];
    on(s, HERE, "round", &takes, |s, this, got| {
        let this = of(&this);
        let got = read(s, got[0]);
        let smallest = validated(unit(got[4]), (true, true))?;
        let own = this.largest().min(smallest.unwrap_or(Unit::Nanosecond));
        let largest = match unit(got[0]) {
            UnitOption::Unset if smallest.is_none() => {
                return Err(Wrong::Range("The largest or the smallest unit is needed"));
            }
            UnitOption::Is(unit) => unit,
            _ => own,
        };
        let settings = Settings {
            largest,
            smallest: smallest.unwrap_or(Unit::Nanosecond),
            increment: whole(got[2]),
            mode: mode(got[3]),
        };
        let made = rounded(&this, &settings, s.instance(got[1]))?;
        Ok(Is::Duration(made).into())
    })
}

fn rounded(this: &Duration, settings: &Settings, relative: Option<Is>) -> Result<Duration> {
    let Settings {
        largest,
        smallest,
        increment,
        mode,
    } = *settings;
    if largest > smallest {
        return Err(Wrong::Range(
            "The largest unit is smaller than the smallest one",
        ));
    }
    if let Some(most) = smallest.most() {
        divides(increment, most, false)?;
    }
    if increment > 1 && largest != smallest && smallest.is_date() {
        return Err(Wrong::Range("Days are rounded to a multiple alone"));
    }
    match relative {
        Some(Is::Zoned(epoch, zone, calendar)) => {
            let overflow = Overflow::Constrain;
            let to = add_zoned(epoch, &zone, calendar, this.internal(), overflow)?;
            let origin = Origin::zoned(epoch, &zone, calendar);
            Duration::of_internal(zoned(&origin, to, settings)?, largest.max(Unit::Hour))
        }
        Some(Is::Date(date, calendar)) => {
            let to = target(this, date, calendar)?;
            let of = date_times(date.at(Time::MIDNIGHT), to, calendar, settings)?;
            Duration::of_internal(of, largest)
        }
        _ if this.largest().is_calendar() || largest.is_calendar() => Err(Wrong::Range(NEEDS_DATE)),
        _ => {
            let time = round_time(this.time_with_days(), increment, smallest, mode)?;
            let date = Days::default();
            Duration::of_internal(Internal { date, time }, largest)
        }
    }
}

/// §7.3.21 Temporal.Duration.prototype.total ( totalOf ).
fn total_of(s: &mut Step<'_, '_>) -> Next {
    let takes = [Take::Options(Reads::Total, Some(Asked::Unit))];
    on(s, HERE, "total", &takes, |s, this, got| {
        let this = of(&this);
        let got = read(s, got[0]);
        let unit = validated(unit(got[1]), (true, true))?.expect("it has to be given");
        let number = match s.instance(got[0]) {
            Some(Is::Zoned(epoch, zone, calendar)) => {
                let overflow = Overflow::Constrain;
                let to = add_zoned(epoch, &zone, calendar, this.internal(), overflow)?;
                zoned_total(&Origin::zoned(epoch, &zone, calendar), to, unit)?
            }
            Some(Is::Date(date, calendar)) => {
                let to = target(&this, date, calendar)?;
                date_times_total(date.at(Time::MIDNIGHT), to, calendar, unit)?
            }
            _ if this.largest().is_calendar() || unit.is_calendar() => {
                return Err(Wrong::Range(NEEDS_DATE));
            }
            _ => total(this.time_with_days(), unit),
        };
        Ok(Answer::Value(Value::number(number)))
    })
}
