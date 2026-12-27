//! What the instances of Temporal hold, in cells of their own: the days since 1970, the nanoseconds of a day, the number of the calendar and
//! the name of the time zone, each a number or a text that no page changes.

use crate::interpret::Interpreter;
use crate::machine::Step;
use crate::object::{Class, ObjectValue};
use crate::realm::Intrinsic;
use crate::store::Name;
use renderer_heap::{Mem, Value};
use renderer_temporal::Wrong;
use renderer_temporal::calendar::Calendar;
use renderer_temporal::duration::Duration;
use renderer_temporal::iso::{DAY, Date, DateTime, Time};
use renderer_temporal::zone::TimeZone;
use std::sync::Arc;

/// The classes of Temporal, in the order of their numbers in a `Take`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Kind {
    Instant,
    Date,
    Time,
    DateTime,
    Zoned,
    Duration,
    YearMonth,
    MonthDay,
}

impl Kind {
    pub const ALL: [Kind; 8] = [
        Kind::Instant,
        Kind::Date,
        Kind::Time,
        Kind::DateTime,
        Kind::Zoned,
        Kind::Duration,
        Kind::YearMonth,
        Kind::MonthDay,
    ];

    pub const fn class(self) -> Class {
        match self {
            Kind::Instant => Class::TemporalInstant,
            Kind::Date => Class::TemporalDate,
            Kind::Time => Class::TemporalTime,
            Kind::DateTime => Class::TemporalDateTime,
            Kind::Zoned => Class::TemporalZonedDateTime,
            Kind::Duration => Class::TemporalDuration,
            Kind::YearMonth => Class::TemporalYearMonth,
            Kind::MonthDay => Class::TemporalMonthDay,
        }
    }

    pub const fn prototype(self) -> Intrinsic {
        match self {
            Kind::Instant => Intrinsic::TemporalInstantPrototype,
            Kind::Date => Intrinsic::TemporalDatePrototype,
            Kind::Time => Intrinsic::TemporalTimePrototype,
            Kind::DateTime => Intrinsic::TemporalDateTimePrototype,
            Kind::Zoned => Intrinsic::TemporalZonedDateTimePrototype,
            Kind::Duration => Intrinsic::TemporalDurationPrototype,
            Kind::YearMonth => Intrinsic::TemporalYearMonthPrototype,
            Kind::MonthDay => Intrinsic::TemporalMonthDayPrototype,
        }
    }

    pub const fn constructor(self) -> Intrinsic {
        match self {
            Kind::Instant => Intrinsic::TemporalInstantConstructor,
            Kind::Date => Intrinsic::TemporalDateConstructor,
            Kind::Time => Intrinsic::TemporalTimeConstructor,
            Kind::DateTime => Intrinsic::TemporalDateTimeConstructor,
            Kind::Zoned => Intrinsic::TemporalZonedDateTimeConstructor,
            Kind::Duration => Intrinsic::TemporalDurationConstructor,
            Kind::YearMonth => Intrinsic::TemporalYearMonthConstructor,
            Kind::MonthDay => Intrinsic::TemporalMonthDayConstructor,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Kind::Instant => "Temporal.Instant",
            Kind::Date => "Temporal.PlainDate",
            Kind::Time => "Temporal.PlainTime",
            Kind::DateTime => "Temporal.PlainDateTime",
            Kind::Zoned => "Temporal.ZonedDateTime",
            Kind::Duration => "Temporal.Duration",
            Kind::YearMonth => "Temporal.PlainYearMonth",
            Kind::MonthDay => "Temporal.PlainMonthDay",
        }
    }
}

/// An instance, out of its cells.
#[derive(Clone, Debug)]
pub enum Is {
    /// The nanoseconds since 1970.
    Instant(i128),
    Date(Date, Calendar),
    Time(Time),
    DateTime(DateTime, Calendar),
    Zoned(i128, Arc<TimeZone>, Calendar),
    Duration(Duration),
    YearMonth(Date, Calendar),
    MonthDay(Date, Calendar),
}

fn int(v: Value) -> i64 {
    v.as_int().expect("a cell with a whole number").into()
}

fn number(v: Value) -> f64 {
    v.as_number().expect("a cell with a number")
}

fn calendar(v: Value) -> Calendar {
    Calendar::ALL[int(v) as usize]
}

/// The two cells of an instant.
fn split(epoch: i128) -> [Value; 2] {
    let day = i128::from(DAY);
    [
        Value::int(epoch.div_euclid(day) as i32),
        Value::number(epoch.rem_euclid(day) as f64),
    ]
}

/// What a value is an instance of.
pub fn kind_of(mem: &Mem, v: Value) -> Option<Kind> {
    let of = mem.get(v.as_object()?).class();
    Kind::ALL.into_iter().find(|kind| kind.class() == of)
}

impl Is {
    pub fn of(interpreter: &mut Interpreter<'_>, mem: &Mem, v: Value) -> Option<Is> {
        let kind = kind_of(mem, v)?;
        let object = mem.get(v.as_object()?);
        let cell = |i: u32| object.own_cell(i);
        let date = |i: u32| Date::of_days(int(cell(i)));
        let time = |i: u32| Time(number(cell(i)) as i64);
        let epoch = || i128::from(int(cell(0))) * i128::from(DAY) + number(cell(1)) as i128;
        Some(match kind {
            Kind::Instant => Is::Instant(epoch()),
            Kind::Date => Is::Date(date(0), calendar(cell(1))),
            Kind::Time => Is::Time(time(0)),
            Kind::DateTime => Is::DateTime(date(0).at(time(1)), calendar(cell(2))),
            Kind::Zoned => {
                let name = Name(cell(2).as_name().expect("the name of a time zone"));
                let zone = interpreter.zone(name);
                Is::Zoned(epoch(), zone, calendar(cell(3)))
            }
            Kind::Duration => {
                Is::Duration(Duration(std::array::from_fn(|i| number(cell(i as u32)))))
            }
            Kind::YearMonth => Is::YearMonth(date(0), calendar(cell(1))),
            Kind::MonthDay => Is::MonthDay(date(0), calendar(cell(1))),
        })
    }

    pub fn kind(&self) -> Kind {
        match self {
            Is::Instant(_) => Kind::Instant,
            Is::Date(..) => Kind::Date,
            Is::Time(_) => Kind::Time,
            Is::DateTime(..) => Kind::DateTime,
            Is::Zoned(..) => Kind::Zoned,
            Is::Duration(_) => Kind::Duration,
            Is::YearMonth(..) => Kind::YearMonth,
            Is::MonthDay(..) => Kind::MonthDay,
        }
    }

    /// A new object for it.
    pub fn object(&self, interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Value {
        let days = |date: &Date| Value::int(date.days() as i32);
        let of = |calendar: &Calendar| Value::int(*calendar as i32);
        let cells = match self {
            Is::Instant(epoch) => split(*epoch).to_vec(),
            Is::Date(date, calendar)
            | Is::YearMonth(date, calendar)
            | Is::MonthDay(date, calendar) => vec![days(date), of(calendar)],
            Is::Time(time) => vec![Value::number(time.0 as f64)],
            Is::DateTime(at, calendar) => {
                let time = Value::number(at.time.0 as f64);
                vec![days(&at.date), time, of(calendar)]
            }
            Is::Zoned(epoch, zone, calendar) => {
                let [days, time] = split(*epoch);
                let zone = Value::name(interpreter.store.name(&zone.id).0);
                vec![days, time, zone, of(calendar)]
            }
            Is::Duration(of) => of.0.map(Value::number).to_vec(),
        };
        let kind = self.kind();
        let above = interpreter.intrinsic(mem, kind.prototype());
        let new = interpreter.object_of(mem, kind.class(), above, &cells);
        Value::object(new)
    }
}

impl Interpreter<'_> {
    /// The zone that an instance has the name of.
    pub fn zone(&mut self, name: Name) -> Arc<TimeZone> {
        let id = self.store.text(name).to_string();
        self.formats.zone(&id)
    }

    pub fn wrong(&mut self, mem: &mut Mem, wrong: Wrong) -> Value {
        match wrong {
            Wrong::Range(why) => self.range_error(mem, why),
            Wrong::Type(why) => self.type_error(mem, why),
        }
    }
}

impl Step<'_, '_> {
    /// The instance that a value is, if it is one.
    pub fn instance(&mut self, v: Value) -> Option<Is> {
        Is::of(self.interpreter, self.mem, v)
    }
}

/// The instance that a method of a class is called on, or V8's words for another receiver.
pub fn receiver(shown: &str, kind: Kind, member: &str) -> String {
    let class = kind.name();
    format!("Method {class}.prototype.{member} called on incompatible receiver {shown}")
}
