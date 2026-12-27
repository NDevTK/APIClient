//! §3 Temporal.PlainDate Objects, §5 Temporal.PlainDateTime Objects, §9 Temporal.PlainYearMonth Objects and §10 Temporal.PlainMonthDay Objects.

use super::instants::duration;
use super::state::{Is, Kind};
use super::take::{
    Asked, Chosen, OF_DATE, OF_DAY, OF_TIME, OF_YEAR, OF_YEAR_MONTH, Reads, Take, date_time_of,
    disambiguation, fields_of, overflow, resolved,
};
use super::{
    Answer, CELLS, GOT, Group, NOW, class, construct, function, go, method, mode, on, precision,
    prototype, read, rounding, settings, show, value_of, whole,
};
use crate::builtins::intl::temporal::to_locale_text;
use crate::builtins::{Native, steps};
use crate::machine::native::{A, THIS};
use crate::machine::{Machine, Next, Step};
use crate::need;
use crate::object::ObjectValue;
use crate::property::Key;
use crate::store::Name;
use renderer_heap::Value;
use renderer_temporal::calendar::{self, Calendar, Fields};
use renderer_temporal::duration::{Duration, Internal};
use renderer_temporal::iso::{Date, DateTime, Time, days_in_month};
use renderer_temporal::relative::{Origin, date_times};
use renderer_temporal::round::Unit;
use renderer_temporal::text::{Precision, calendar as annotation};
use renderer_temporal::zone::Disambiguation;
use renderer_temporal::{Overflow, Result, Wrong};

const DATE: Kind = Kind::Date;
const DATE_TIME: Kind = Kind::DateTime;
const YEAR_MONTH: Kind = Kind::YearMonth;
const MONTH_DAY: Kind = Kind::MonthDay;
const OVERFLOW: Take = Take::Options(Reads::Overflow, None);
const LENGTH: Take = Take::Like(Kind::Duration);
const WHOLE: Take = Take::Whole(None);
const OR_NONE: Take = Take::Whole(Some(0));

/// What the classes of a day have.
struct Of {
    at: DateTime,
    calendar: Calendar,
}

fn of(this: &Is) -> Of {
    let (at, calendar) = match this {
        Is::Date(date, calendar) | Is::YearMonth(date, calendar) | Is::MonthDay(date, calendar) => {
            (date.at(Time::MIDNIGHT), *calendar)
        }
        Is::DateTime(at, calendar) => (*at, *calendar),
        _ => unreachable!("the receiver has a day and a calendar"),
    };
    Of { at, calendar }
}

fn given(s: &mut Step<'_, '_>, v: Value) -> Of {
    of(&s.instance(v).expect("it was made one"))
}

/// The calendar of the number.
fn calendar_of(v: Value) -> Calendar {
    Calendar::ALL[whole(v) as usize]
}

/// An ISO date of three numbers, of which each has to be there: §3.5.8 IsValidISODate ( year, month, day ).
fn iso(year: i64, month: i64, day: i64) -> Result<Date> {
    // The years that are out of the range have a leap day as others do.
    let is_there = (1..=12).contains(&month)
        && (1..=i64::from(days_in_month(year, month.clamp(1, 12) as u32))).contains(&day);
    if is_there && year.abs() < 1 << 32 {
        return Ok(Date::new(year, month as u32, day as u32));
    }
    Err(Wrong::Range("The date is none of the ISO 8601 calendar"))
}

/// `from`: §3.5.4 ToTemporalDate ( item [ , options ] ) and its like.
fn from(s: &mut Step<'_, '_>, kind: Kind) -> Next {
    go(s, None, &[Take::From(kind), OVERFLOW], |s, got| {
        let chosen = Chosen {
            overflow: overflow(read(s, got[1])[0]),
            ..Chosen::default()
        };
        Ok(resolved(s, kind, got[0], &chosen)?.into())
    })
}

fn compare(s: &mut Step<'_, '_>, kind: Kind) -> Next {
    go(s, None, &[Take::Like(kind); 2], |s, got| {
        let [one, two] = [given(s, got[0]).at, given(s, got[1]).at];
        Ok(Answer::Number(f64::from(one.cmp(&two) as i32)))
    })
}

fn equals(s: &mut Step<'_, '_>, kind: Kind) -> Next {
    on(s, kind, "equals", &[Take::Like(kind)], |s, this, got| {
        let (one, two) = (of(&this), given(s, got[0]));
        Ok(Answer::Truth(
            one.at == two.at && one.calendar == two.calendar,
        ))
    })
}

fn with_calendar(s: &mut Step<'_, '_>, kind: Kind) -> Next {
    on(
        s,
        kind,
        "withCalendar",
        &[Take::Calendar],
        |_, this, got| {
            let (at, calendar) = (of(&this).at, calendar_of(got[0]));
            Ok(match this {
                Is::Date(..) => Is::Date(at.date, calendar),
                _ => Is::DateTime(at, calendar),
            }
            .into())
        },
    )
}

/// The fields of a day, a month or a day of any year, as they are before `with` changes them.
fn fields(this: &Is) -> Fields {
    let Of { at, calendar } = of(this);
    let kind = match this {
        Is::YearMonth(..) => calendar::Kind::YearMonth,
        Is::MonthDay(..) => calendar::Kind::MonthDay,
        _ => calendar::Kind::Date,
    };
    let mut fields = calendar.fields(at.date, kind);
    if let Is::DateTime(..) = this {
        fields.clock = at.time.clock().map(Some);
    }
    fields
}

/// `with`: the fields that are given in the place of the instance's own.
fn with(s: &mut Step<'_, '_>, kind: Kind) -> Next {
    let mask = match kind {
        Kind::YearMonth => OF_YEAR_MONTH,
        Kind::DateTime => OF_DATE | OF_TIME,
        _ => OF_DATE,
    };
    on(
        s,
        kind,
        "with",
        &[Take::Partial(mask), OVERFLOW],
        |s, this, got| {
            let (more, calendar) = fields_of(s, got[0]);
            let overflow = overflow(read(s, got[1])[0]);
            let of = calendar.merged(fields(&this), more);
            Ok(match kind {
                Kind::YearMonth => Is::YearMonth(calendar.year_month(of, overflow)?, calendar),
                Kind::MonthDay => Is::MonthDay(calendar.month_day(of, overflow)?, calendar),
                Kind::DateTime => {
                    let at = date_time_of(calendar, of, overflow)?;
                    Is::DateTime(at.checked()?, calendar)
                }
                _ => Is::Date(calendar.date(of, overflow)?, calendar),
            }
            .into())
        },
    )
}

/// §3.5.15 AddDurationToDate, §5.5.16 AddDurationToDateTime and §9.5.8 AddDurationToYearMonth.
fn add(s: &mut Step<'_, '_>, kind: Kind, member: &str, sign: i32) -> Next {
    on(s, kind, member, &[LENGTH, OVERFLOW], |s, this, got| {
        let more = duration(s, got[0], sign);
        let overflow = overflow(read(s, got[1])[0]);
        let Of { at, calendar } = of(&this);
        Ok(match kind {
            Kind::Date => {
                let days = more.date_without_time();
                Is::Date(calendar.add(at.date, days, overflow)?, calendar)
            }
            Kind::DateTime => {
                let more = more.internal_with_days();
                let (days, time) = at.time.plus(more.time);
                let mut date = more.date;
                date.days = days;
                let date = calendar.add(at.date, date.checked()?, overflow)?;
                Is::DateTime(date.at(time).checked()?, calendar)
            }
            _ => {
                let Internal { date, time } = more.internal();
                if date.weeks != 0 || date.days != 0 || time != 0 {
                    return Err(Wrong::Range("A month has no days to add to"));
                }
                let first = first_day(&this)?;
                let date = calendar.add(first, date, overflow)?;
                let of = calendar.fields(date, calendar::Kind::YearMonth);
                Is::YearMonth(calendar.year_month(of, overflow)?, calendar)
            }
        }
        .into())
    })
}

/// The first day of a month, as a date.
fn first_day(this: &Is) -> Result<Date> {
    let Of { at, calendar } = of(this);
    let mut fields = calendar.fields(at.date, calendar::Kind::YearMonth);
    fields.day = Some(1);
    calendar.date(fields, Overflow::Constrain)
}

const OF_DATES: Group = Group {
    dates: true,
    times: false,
    last: Unit::Day,
    smallest: Unit::Day,
    largest: Unit::Day,
};
const OF_MONTHS: Group = Group {
    last: Unit::Month,
    smallest: Unit::Month,
    largest: Unit::Year,
    ..OF_DATES
};
const OF_DATE_TIMES: Group = Group {
    dates: true,
    times: true,
    last: Unit::Nanosecond,
    smallest: Unit::Nanosecond,
    largest: Unit::Day,
};

/// §3.5.14 DifferenceTemporalPlainDate, §5.5.15 DifferenceTemporalPlainDateTime and §9.5.7 DifferenceTemporalPlainYearMonth.
fn difference(s: &mut Step<'_, '_>, kind: Kind, member: &str, is_since: bool) -> Next {
    let takes = [Take::Like(kind), Take::Options(Reads::Difference, None)];
    on(s, kind, member, &takes, |s, this, got| {
        let other = s.instance(got[0]).expect("it was made one");
        let (one, two) = (of(&this), of(&other));
        if one.calendar != two.calendar {
            return Err(Wrong::Range("The calendars are not the same"));
        }
        let group = match kind {
            Kind::Date => &OF_DATES,
            Kind::DateTime => &OF_DATE_TIMES,
            _ => &OF_MONTHS,
        };
        let settings = settings(got[1], s, group, is_since)?;
        let calendar = one.calendar;
        let between = if one.at == two.at {
            Internal::default()
        } else if kind == Kind::DateTime {
            date_times(one.at, two.at, calendar, &settings)?
        } else {
            let (from, to) = match kind {
                Kind::Date => (one.at.date, two.at.date),
                _ => (first_day(&this)?, first_day(&other)?),
            };
            let mut date = calendar.until(from, to, settings.largest);
            if kind == Kind::YearMonth {
                (date.weeks, date.days) = (0, 0);
            }
            let of = Internal { date, time: 0 };
            if settings.smallest == group.smallest && settings.increment == 1 {
                of
            } else {
                let [from, to] = [from, to].map(|date| date.at(Time::MIDNIGHT));
                Origin::plain(from, calendar).rounded(of, to.epoch(), &settings)?
            }
        };
        let largest = match kind {
            Kind::DateTime => settings.largest,
            _ => Unit::Day,
        };
        let made = Duration::of_internal(between, largest)?;
        Ok(Is::Duration(if is_since { made.negated() } else { made }).into())
    })
}

/// `toString`, of a class whose only option is `calendarName`, and `toJSON`.
fn to_text(s: &mut Step<'_, '_>, kind: Kind, member: &str) -> Next {
    let takes = [Take::Options(Reads::Calendar, None)];
    let takes = if member == "toJSON" { &[][..] } else { &takes };
    on(s, kind, member, takes, |s, this, got| {
        let Of { at, calendar } = of(&this);
        let show = show(got.first().map_or(Value::UNDEFINED, |of| read(s, *of)[0]));
        let id = calendar.id();
        Ok(Answer::Text(match kind {
            Kind::YearMonth => at.date.month_text(id, show),
            Kind::MonthDay => at.date.day_text(id, show),
            Kind::DateTime => at.text(Precision::Auto) + &annotation(id, show),
            _ => at.date.text() + &annotation(id, show),
        }))
    })
}

/// `toPlainDate` of a month and of a day of any year, with the field that is missing.
fn to_date(s: &mut Step<'_, '_>, kind: Kind, mask: u16) -> Next {
    on(
        s,
        kind,
        "toPlainDate",
        &[Take::Fields(mask)],
        |s, this, got| {
            let (more, calendar) = fields_of(s, got[0]);
            let of = calendar.merged(fields(&this), more);
            Ok(Is::Date(calendar.date(of, Overflow::Constrain)?, calendar).into())
        },
    )
}

pub const DATES: &[Native] = &[
    class(DATE, "PlainDate", 3, |s| {
        let takes = [WHOLE, WHOLE, WHOLE, Take::CalendarName];
        construct(s, DATE, &takes, |_, got| {
            let date = iso(whole(got[0]), whole(got[1]), whole(got[2]))?;
            Ok(Is::Date(date.checked()?, calendar_of(got[3])))
        })
    }),
    function(DATE, "from", 1, |s| from(s, DATE)),
    function(DATE, "compare", 2, |s| compare(s, DATE)),
    method(DATE, "toPlainYearMonth", 0, |s| {
        on(s, DATE, "toPlainYearMonth", &[], |_, this, _| {
            let calendar = of(&this).calendar;
            let date = calendar.year_month(fields(&this), Overflow::Constrain)?;
            Ok(Is::YearMonth(date, calendar).into())
        })
    }),
    method(DATE, "toPlainMonthDay", 0, |s| {
        on(s, DATE, "toPlainMonthDay", &[], |_, this, _| {
            let calendar = of(&this).calendar;
            let date = calendar.month_day(fields(&this), Overflow::Constrain)?;
            Ok(Is::MonthDay(date, calendar).into())
        })
    }),
    method(DATE, "add", 1, |s| add(s, DATE, "add", 1)),
    method(DATE, "subtract", 1, |s| add(s, DATE, "subtract", -1)),
    method(DATE, "with", 1, |s| with(s, DATE)),
    method(DATE, "withCalendar", 1, |s| with_calendar(s, DATE)),
    method(DATE, "until", 1, |s| difference(s, DATE, "until", false)),
    method(DATE, "since", 1, |s| difference(s, DATE, "since", true)),
    method(DATE, "equals", 1, |s| equals(s, DATE)),
    method(DATE, "toPlainDateTime", 0, |s| {
        on(
            s,
            DATE,
            "toPlainDateTime",
            &[Take::TimeOrNone],
            |s, this, got| {
                let Of { at, calendar } = of(&this);
                let at = at.date.at(time_of(s, got[0]).unwrap_or(Time::MIDNIGHT));
                Ok(Is::DateTime(at.checked()?, calendar).into())
            },
        )
    }),
    steps(prototype(DATE), "toZonedDateTime", 1, CELLS, to_zoned),
    method(DATE, "toString", 0, |s| to_text(s, DATE, "toString")),
    method(DATE, "toLocaleString", 0, |s| to_locale_text(s, DATE)),
    method(DATE, "toJSON", 0, |s| to_text(s, DATE, "toJSON")),
    method(DATE, "valueOf", 0, |s| value_of(s, DATE)),
];

/// The time that an argument was made, if one was given.
pub fn time_of(s: &mut Step<'_, '_>, v: Value) -> Option<Time> {
    match s.instance(v) {
        Some(Is::Time(time)) => Some(time),
        _ => None,
    }
}

/// §3.3.29 Temporal.PlainDate.prototype.toZonedDateTime ( item ).
fn to_zoned(s: &mut Step<'_, '_>) -> Next {
    const MEMBER: &str = "toZonedDateTime";
    let this = s.at(THIS);
    let Some(Is::Date(date, calendar)) = s.instance(this) else {
        let shown = s.show(this);
        return s.type_error(&super::receiver(&shown, DATE, MEMBER));
    };
    let item = s.at(A);
    let zone = |s: &mut Step<'_, '_>, of: Value| {
        s.run(Machine::TakeTemporal, [of, Take::Zone.value()], GOT, 3)
    };
    match s.stage() {
        0 if item.as_object().is_some() => {
            let key = Key::Name(s.interpreter.store.name("timeZone"));
            s.get(item, key, NOW, 1)
        }
        0 => zone(s, item),
        1 if s.at(NOW) == Value::UNDEFINED => zone(s, item),
        1 => s.run(
            Machine::TakeTemporal,
            [s.at(NOW), Take::Zone.value()],
            GOT,
            2,
        ),
        2 => {
            let key = Key::Name(s.interpreter.store.name("plainTime"));
            s.get(item, key, NOW, 4)
        }
        3 => s.give(NOW, Value::UNDEFINED, 5),
        4 => s.run(
            Machine::TakeTemporal,
            [s.at(NOW), Take::TimeOrNone.value()],
            NOW,
            5,
        ),
        _ => {
            let zone = Name(s.at(GOT).as_name().expect("the name of a time zone"));
            let zone = s.interpreter.zone(zone);
            let epoch = match time_of(s, s.at(NOW)) {
                None => zone.start_of_day(date),
                Some(time) => {
                    let at = date.at(time).checked();
                    at.and_then(|at| zone.epoch(at, Disambiguation::Compatible))
                }
            };
            let epoch = need!(epoch.map_err(|of| super::wrong(s, of)));
            let made = Is::Zoned(epoch, zone, calendar);
            Next::Return(made.object(s.interpreter, s.mem))
        }
    }
}

pub const DATE_TIMES: &[Native] = &[
    class(DATE_TIME, "PlainDateTime", 3, |s| {
        let mut takes = [OR_NONE; 10];
        (takes[0], takes[1], takes[2]) = (WHOLE, WHOLE, WHOLE);
        takes[9] = Take::CalendarName;
        construct(s, DATE_TIME, &takes, |_, got| {
            let date = iso(whole(got[0]), whole(got[1]), whole(got[2]))?;
            let clock = std::array::from_fn(|i| whole(got[3 + i]));
            let at = date.at(Time::regulated(clock, Overflow::Reject)?);
            Ok(Is::DateTime(at.checked()?, calendar_of(got[9])))
        })
    }),
    function(DATE_TIME, "from", 1, |s| from(s, DATE_TIME)),
    function(DATE_TIME, "compare", 2, |s| compare(s, DATE_TIME)),
    method(DATE_TIME, "with", 1, |s| with(s, DATE_TIME)),
    method(DATE_TIME, "withPlainTime", 0, |s| {
        on(
            s,
            DATE_TIME,
            "withPlainTime",
            &[Take::TimeOrNone],
            |s, this, got| {
                let Of { at, calendar } = of(&this);
                let at = at.date.at(time_of(s, got[0]).unwrap_or(Time::MIDNIGHT));
                Ok(Is::DateTime(at.checked()?, calendar).into())
            },
        )
    }),
    method(DATE_TIME, "withCalendar", 1, |s| {
        with_calendar(s, DATE_TIME)
    }),
    method(DATE_TIME, "add", 1, |s| add(s, DATE_TIME, "add", 1)),
    method(DATE_TIME, "subtract", 1, |s| {
        add(s, DATE_TIME, "subtract", -1)
    }),
    method(DATE_TIME, "until", 1, |s| {
        difference(s, DATE_TIME, "until", false)
    }),
    method(DATE_TIME, "since", 1, |s| {
        difference(s, DATE_TIME, "since", true)
    }),
    method(DATE_TIME, "round", 1, |s| {
        let takes = [Take::Options(Reads::Round, Some(Asked::SmallestRequired))];
        on(s, DATE_TIME, "round", &takes, |s, this, got| {
            let (unit, increment, mode) = rounding(s, got[0], true)?;
            let Of { at, calendar } = of(&this);
            let at = at.rounded(increment, unit, mode).checked()?;
            Ok(Is::DateTime(at, calendar).into())
        })
    }),
    method(DATE_TIME, "equals", 1, |s| equals(s, DATE_TIME)),
    method(DATE_TIME, "toString", 0, |s| {
        let takes = [Take::Options(Reads::DateTime, None)];
        on(s, DATE_TIME, "toString", &takes, |s, this, got| {
            let got = read(s, got[0]);
            let (precision, unit, increment) = precision(got[1], got[3])?;
            let Of { at, calendar } = of(&this);
            let at = at.rounded(increment, unit, mode(got[2])).checked()?;
            let behind = annotation(calendar.id(), show(got[0]));
            Ok(Answer::Text(at.text(precision) + &behind))
        })
    }),
    method(DATE_TIME, "toLocaleString", 0, |s| {
        to_locale_text(s, DATE_TIME)
    }),
    method(DATE_TIME, "toJSON", 0, |s| to_text(s, DATE_TIME, "toJSON")),
    method(DATE_TIME, "valueOf", 0, |s| value_of(s, DATE_TIME)),
    method(DATE_TIME, "toZonedDateTime", 1, |s| {
        let takes = [Take::Zone, Take::Options(Reads::Disambiguation, None)];
        on(s, DATE_TIME, "toZonedDateTime", &takes, |s, this, got| {
            let zone = Name(got[0].as_name().expect("the name of a time zone"));
            let zone = s.interpreter.zone(zone);
            let which = disambiguation(read(s, got[1])[0]);
            let Of { at, calendar } = of(&this);
            Ok(Is::Zoned(zone.epoch(at, which)?, zone, calendar).into())
        })
    }),
    method(DATE_TIME, "toPlainDate", 0, |s| {
        on(s, DATE_TIME, "toPlainDate", &[], |_, this, _| {
            let Of { at, calendar } = of(&this);
            Ok(Is::Date(at.date, calendar).into())
        })
    }),
    method(DATE_TIME, "toPlainTime", 0, |s| {
        on(s, DATE_TIME, "toPlainTime", &[], |_, this, _| {
            Ok(Is::Time(of(&this).at.time).into())
        })
    }),
];

pub const YEAR_MONTHS: &[Native] = &[
    class(YEAR_MONTH, "PlainYearMonth", 2, |s| {
        let takes = [WHOLE, WHOLE, Take::CalendarName, Take::Whole(Some(1))];
        construct(s, YEAR_MONTH, &takes, |_, got| {
            let date = iso(whole(got[0]), whole(got[1]), whole(got[3]))?;
            if !date.is_month_within() {
                return Err(Wrong::Range(
                    "The month is outside of the range of Temporal",
                ));
            }
            Ok(Is::YearMonth(date, calendar_of(got[2])))
        })
    }),
    function(YEAR_MONTH, "from", 1, |s| from(s, YEAR_MONTH)),
    function(YEAR_MONTH, "compare", 2, |s| compare(s, YEAR_MONTH)),
    method(YEAR_MONTH, "with", 1, |s| with(s, YEAR_MONTH)),
    method(YEAR_MONTH, "add", 1, |s| add(s, YEAR_MONTH, "add", 1)),
    method(YEAR_MONTH, "subtract", 1, |s| {
        add(s, YEAR_MONTH, "subtract", -1)
    }),
    method(YEAR_MONTH, "until", 1, |s| {
        difference(s, YEAR_MONTH, "until", false)
    }),
    method(YEAR_MONTH, "since", 1, |s| {
        difference(s, YEAR_MONTH, "since", true)
    }),
    method(YEAR_MONTH, "equals", 1, |s| equals(s, YEAR_MONTH)),
    method(YEAR_MONTH, "toString", 0, |s| {
        to_text(s, YEAR_MONTH, "toString")
    }),
    method(YEAR_MONTH, "toLocaleString", 0, |s| {
        to_locale_text(s, YEAR_MONTH)
    }),
    method(YEAR_MONTH, "toJSON", 0, |s| {
        to_text(s, YEAR_MONTH, "toJSON")
    }),
    method(YEAR_MONTH, "valueOf", 0, |s| value_of(s, YEAR_MONTH)),
    method(YEAR_MONTH, "toPlainDate", 1, |s| {
        to_date(s, YEAR_MONTH, OF_DAY)
    }),
];

pub const MONTH_DAYS: &[Native] = &[
    class(MONTH_DAY, "PlainMonthDay", 2, |s| {
        let takes = [WHOLE, WHOLE, Take::CalendarName, Take::Whole(Some(1972))];
        construct(s, MONTH_DAY, &takes, |_, got| {
            let date = iso(whole(got[3]), whole(got[0]), whole(got[1]))?;
            Ok(Is::MonthDay(date.checked()?, calendar_of(got[2])))
        })
    }),
    function(MONTH_DAY, "from", 1, |s| from(s, MONTH_DAY)),
    method(MONTH_DAY, "with", 1, |s| with(s, MONTH_DAY)),
    method(MONTH_DAY, "equals", 1, |s| equals(s, MONTH_DAY)),
    method(MONTH_DAY, "toString", 0, |s| {
        to_text(s, MONTH_DAY, "toString")
    }),
    method(MONTH_DAY, "toLocaleString", 0, |s| {
        to_locale_text(s, MONTH_DAY)
    }),
    method(MONTH_DAY, "toJSON", 0, |s| to_text(s, MONTH_DAY, "toJSON")),
    method(MONTH_DAY, "valueOf", 0, |s| value_of(s, MONTH_DAY)),
    method(MONTH_DAY, "toPlainDate", 1, |s| {
        to_date(s, MONTH_DAY, OF_YEAR)
    }),
];
