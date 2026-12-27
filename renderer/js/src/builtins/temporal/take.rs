//! What the methods of Temporal make of their arguments, each in the order of the standard: `Machine::TakeTemporal` does one of them, and gives
//! an instance, a number, a text, or a `Row` of what was read.

use super::state::{Is, Kind, kind_of};
use crate::assumed::Assumed;
use crate::bigint::{self, BigInt};
use crate::convert::{Hint, Unary};
use crate::machine::{A, B, C, Machine, Next, OWN, Step};
use crate::need;
use crate::object::{ObjectValue, Row, tag};
use crate::property::Key;
use crate::text;
use renderer_heap::{List, Mem, Value};
use renderer_temporal::calendar::{Calendar, Fields};
use renderer_temporal::duration::Duration;
use renderer_temporal::iso::{DateTime, Time, valid_instant};
use renderer_temporal::parse::{self, Format, Parsed};
use renderer_temporal::round::{RoundingMode, Unit};
use renderer_temporal::zone::{Disambiguation, Offset, OffsetOption, TimeZone};
use renderer_temporal::{Overflow, Result, Wrong};
use std::sync::Arc;

/// What an argument is made to be.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Take {
    /// An instance of the class: ToTemporalDate ( item ) and its like, without options.
    Like(Kind),
    /// The same, of which options that are read behind it have a say: an instance, a text that is one, or the fields.
    From(Kind),
    /// §4.5.7 ToTimeRecordOrMidnight ( item ), undefined where nothing is given.
    TimeOrNone,
    /// §13.24 IsPartialTemporalObject ( value ), and the fields of these bits, one at least.
    Partial(u16),
    /// The fields of these bits, where they are there.
    Fields(u16),
    /// §7.5.18 ToTemporalPartialDurationRecord ( temporalDurationLike ).
    Lengths,
    /// §11.1.8 ToTemporalTimeZoneIdentifier ( temporalTimeZoneLike ).
    Zone,
    /// The same where there is one, and else the zone of the person.
    ZoneOrOwn,
    /// An identifier alone, as a constructor has it.
    ZoneName,
    /// §12.3.10 ToTemporalCalendarIdentifier ( temporalCalendarLike ).
    Calendar,
    CalendarName,
    /// §13.40 ToIntegerWithTruncation ( argument ), of undefined this number if one is given.
    Whole(Option<u16>),
    /// §14.5.1.1 ToIntegerIfIntegral ( argument ), of undefined 0.
    Integral,
    /// An instant of a BigInt's nanoseconds or a Number's milliseconds.
    Nanoseconds,
    Milliseconds,
    /// §14.5.2 Operations for Reading Options, and the property that a text stands for, where one may.
    Options(Reads, Option<Asked>),
    /// §13.19 GetTemporalRelativeToOption ( options ), its value: an instance of a date or of a time in a zone, or undefined.
    Relative,
}

/// The options that a method reads, in the order of their names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Reads {
    Overflow,
    Zoned,
    ZonedWith,
    Disambiguation,
    Difference,
    Round,
    RoundDuration,
    Total,
    Calendar,
    Time,
    DateTime,
    ZonedText,
    Instant,
    Relative,
    Direction,
}

/// One of the options.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Asked {
    Overflow,
    Disambiguation,
    Offset,
    OffsetPreferred,
    ShowCalendar,
    ShowOffset,
    ShowZone,
    Direction,
    Digits,
    Increment,
    ModeTrunc,
    ModeHalfExpand,
    Largest,
    Smallest,
    SmallestRequired,
    Unit,
    Relative,
    Zone,
}

const OVERFLOW: [&str; 2] = ["constrain", "reject"];
const DISAMBIGUATION: [&str; 4] = ["compatible", "earlier", "later", "reject"];
const OFFSET: [&str; 4] = ["prefer", "use", "ignore", "reject"];
const SHOW: [&str; 4] = ["auto", "always", "never", "critical"];
/// A unit behind the last is `auto`.
pub const AUTO: i64 = Unit::ALL.len() as i64;

impl Reads {
    const ALL: [Reads; 15] = [
        Reads::Overflow,
        Reads::Zoned,
        Reads::ZonedWith,
        Reads::Disambiguation,
        Reads::Difference,
        Reads::Round,
        Reads::RoundDuration,
        Reads::Total,
        Reads::Calendar,
        Reads::Time,
        Reads::DateTime,
        Reads::ZonedText,
        Reads::Instant,
        Reads::Relative,
        Reads::Direction,
    ];

    fn list(self) -> &'static [Asked] {
        use Asked::{
            Digits, Direction, Increment, Largest, ModeHalfExpand, ModeTrunc, Offset,
            OffsetPreferred, Relative, ShowCalendar, ShowOffset, ShowZone, Smallest,
            SmallestRequired, Unit, Zone,
        };
        match self {
            Reads::Overflow => &[Asked::Overflow],
            Reads::Zoned => &[Asked::Disambiguation, Offset, Asked::Overflow],
            Reads::ZonedWith => &[Asked::Disambiguation, OffsetPreferred, Asked::Overflow],
            Reads::Disambiguation => &[Asked::Disambiguation],
            Reads::Difference => &[Largest, Increment, ModeTrunc, Smallest],
            Reads::Round => &[Increment, ModeHalfExpand, SmallestRequired],
            Reads::RoundDuration => &[Largest, Relative, Increment, ModeHalfExpand, Smallest],
            Reads::Total => &[Relative, Unit],
            Reads::Calendar => &[ShowCalendar],
            Reads::Time => &[Digits, ModeTrunc, Smallest],
            Reads::DateTime => &[ShowCalendar, Digits, ModeTrunc, Smallest],
            Reads::ZonedText => &[
                ShowCalendar,
                Digits,
                ShowOffset,
                ModeTrunc,
                Smallest,
                ShowZone,
            ],
            Reads::Instant => &[Digits, ModeTrunc, Smallest, Zone],
            Reads::Relative => &[Relative],
            Reads::Direction => &[Direction],
        }
    }
}

impl Asked {
    const ALL: [Asked; 18] = [
        Asked::Overflow,
        Asked::Disambiguation,
        Asked::Offset,
        Asked::OffsetPreferred,
        Asked::ShowCalendar,
        Asked::ShowOffset,
        Asked::ShowZone,
        Asked::Direction,
        Asked::Digits,
        Asked::Increment,
        Asked::ModeTrunc,
        Asked::ModeHalfExpand,
        Asked::Largest,
        Asked::Smallest,
        Asked::SmallestRequired,
        Asked::Unit,
        Asked::Relative,
        Asked::Zone,
    ];

    fn property(self) -> &'static str {
        match self {
            Asked::Overflow => "overflow",
            Asked::Disambiguation => "disambiguation",
            Asked::Offset | Asked::OffsetPreferred | Asked::ShowOffset => "offset",
            Asked::ShowCalendar => "calendarName",
            Asked::ShowZone => "timeZoneName",
            Asked::Direction => "direction",
            Asked::Digits => "fractionalSecondDigits",
            Asked::Increment => "roundingIncrement",
            Asked::ModeTrunc | Asked::ModeHalfExpand => "roundingMode",
            Asked::Largest => "largestUnit",
            Asked::Smallest | Asked::SmallestRequired => "smallestUnit",
            Asked::Unit => "unit",
            Asked::Relative => "relativeTo",
            Asked::Zone => "timeZone",
        }
    }

    /// What it is where nobody says it, or none where somebody has to.
    fn default(self) -> Option<Value> {
        let int = |v: i32| Some(Value::int(v));
        match self {
            Asked::Overflow
            | Asked::Disambiguation
            | Asked::OffsetPreferred
            | Asked::ShowCalendar
            | Asked::ShowOffset
            | Asked::ShowZone => int(0),
            Asked::Offset => int(3),
            Asked::Increment => int(1),
            Asked::ModeTrunc => int(RoundingMode::Trunc as i32),
            Asked::ModeHalfExpand => int(RoundingMode::HalfExpand as i32),
            Asked::Digits | Asked::Largest | Asked::Smallest | Asked::Relative | Asked::Zone => {
                Some(Value::UNDEFINED)
            }
            Asked::Direction | Asked::SmallestRequired | Asked::Unit => None,
        }
    }

    /// The number of a word that it may be.
    fn number(self, word: &str) -> Option<usize> {
        let among = |all: &[&str]| all.iter().position(|of| *of == word);
        match self {
            Asked::Overflow => among(&OVERFLOW),
            Asked::Disambiguation => among(&DISAMBIGUATION),
            Asked::Offset | Asked::OffsetPreferred => among(&OFFSET),
            Asked::ShowCalendar => among(&SHOW),
            Asked::ShowZone => among(&SHOW).filter(|at| *at != 1),
            Asked::ShowOffset => among(&SHOW).filter(|at| at % 2 == 0),
            Asked::Direction => among(&["next", "previous"]),
            Asked::ModeTrunc | Asked::ModeHalfExpand => among(&RoundingMode::NAMES),
            _ if word == "auto" => Some(AUTO as usize),
            _ => Unit::of(word).map(|unit| unit as usize),
        }
    }
}

/// The properties of Table 19 "Calendar Fields Record Fields" in the order of their names, by the bits of a `Take`.
const FIELDS: [&str; 14] = [
    "day",
    "era",
    "eraYear",
    "hour",
    "microsecond",
    "millisecond",
    "minute",
    "month",
    "monthCode",
    "nanosecond",
    "offset",
    "second",
    "timeZone",
    "year",
];
const DAY: usize = 0;
const ERA: usize = 1;
const ERA_YEAR: usize = 2;
const MONTH: usize = 7;
const MONTH_CODE: usize = 8;
const OFFSET_TEXT: usize = 10;
const ZONE: usize = 12;
const YEAR: usize = 13;
/// From the hour to the nanosecond.
const CLOCK: [usize; 6] = [3, 6, 11, 5, 4, 9];
/// The calendar stands behind the fields in their `Row`.
const CALENDAR: usize = FIELDS.len();

pub const OF_DAY: u16 = 1 << DAY;
pub const OF_YEAR: u16 = 1 << YEAR;
pub const OF_YEAR_MONTH: u16 = OF_YEAR | 1 << MONTH | 1 << MONTH_CODE;
pub const OF_DATE: u16 = OF_YEAR_MONTH | OF_DAY;
pub const OF_TIME: u16 = {
    let (mut all, mut i) = (0, 0);
    while i < CLOCK.len() {
        all |= 1 << CLOCK[i];
        i += 1;
    }
    all
};
pub const OF_OFFSET: u16 = 1 << OFFSET_TEXT;
const OF_ZONE: u16 = 1 << ZONE;

/// The properties of §7.5.18, in the order of their names, and which unit each is.
const LENGTHS: [(&str, Unit); 10] = [
    ("days", Unit::Day),
    ("hours", Unit::Hour),
    ("microseconds", Unit::Microsecond),
    ("milliseconds", Unit::Millisecond),
    ("minutes", Unit::Minute),
    ("months", Unit::Month),
    ("nanoseconds", Unit::Nanosecond),
    ("seconds", Unit::Second),
    ("weeks", Unit::Week),
    ("years", Unit::Year),
];

impl Take {
    /// As a cell has it.
    pub fn value(self) -> Value {
        let (sort, more) = match self {
            Take::Like(kind) => (0, kind as i32),
            Take::From(kind) => (1, kind as i32),
            Take::TimeOrNone => (2, 0),
            Take::Partial(fields) => (3, fields.into()),
            Take::Fields(fields) => (4, fields.into()),
            Take::Lengths => (5, 0),
            Take::Zone => (6, 0),
            Take::ZoneOrOwn => (7, 0),
            Take::ZoneName => (8, 0),
            Take::Calendar => (9, 0),
            Take::CalendarName => (10, 0),
            Take::Whole(default) => (11, default.map_or(0, |of| i32::from(of) + 1)),
            Take::Integral => (12, 0),
            Take::Nanoseconds => (13, 0),
            Take::Milliseconds => (14, 0),
            Take::Options(reads, text) => {
                let text = text.map_or(0, |text| text as i32 + 1);
                (15, reads as i32 | text << 8)
            }
            Take::Relative => (16, 0),
        };
        Value::int(sort << 17 | more)
    }

    fn of(v: Value) -> Take {
        let of = v.as_int().expect("the number of a `Take`");
        let (sort, more) = (of >> 17, of & 0x1_FFFF);
        let kind = || Kind::ALL[more as usize];
        match sort {
            0 => Take::Like(kind()),
            1 => Take::From(kind()),
            2 => Take::TimeOrNone,
            3 => Take::Partial(more as u16),
            4 => Take::Fields(more as u16),
            5 => Take::Lengths,
            6 => Take::Zone,
            7 => Take::ZoneOrOwn,
            8 => Take::ZoneName,
            9 => Take::Calendar,
            10 => Take::CalendarName,
            11 => Take::Whole((more != 0).then(|| (more - 1) as u16)),
            12 => Take::Integral,
            13 => Take::Nanoseconds,
            14 => Take::Milliseconds,
            15 => {
                let text = (more >> 8).checked_sub(1).filter(|text| *text >= 0);
                let text = text.map(|text| Asked::ALL[text as usize]);
                Take::Options(Reads::ALL[(more & 0xFF) as usize], text)
            }
            16 => Take::Relative,
            _ => unreachable!("no `Take` of the number {of}"),
        }
    }

    /// The class of what it gives, with the fields that are read of an object that is no instance, and which it has to have.
    fn like(self) -> Option<(Kind, u16, u16)> {
        let (Take::Like(kind) | Take::From(kind)) = self else {
            return match self {
                Take::TimeOrNone => Some((Kind::Time, OF_TIME, 0)),
                Take::Relative => {
                    let fields = OF_DATE | OF_TIME | OF_OFFSET | OF_ZONE;
                    Some((Kind::Zoned, fields, 0))
                }
                _ => None,
            };
        };
        let (fields, required) = match kind {
            Kind::Instant | Kind::Duration => (0, 0),
            Kind::Date | Kind::MonthDay => (OF_DATE, 0),
            Kind::Time => (OF_TIME, 0),
            Kind::DateTime => (OF_DATE | OF_TIME, 0),
            Kind::Zoned => (OF_DATE | OF_TIME | OF_OFFSET | OF_ZONE, OF_ZONE),
            Kind::YearMonth => (OF_YEAR_MONTH, 0),
        };
        Some((kind, fields, required))
    }
}

/// The cells of the machine behind the value, its `Take` and the calendar: what was read so far, what is read now, and how far it is.
const ROW: usize = OWN;
const NOW: usize = OWN + 1;
const INDEX: usize = OWN + 2;
const MASK: usize = OWN + 3;

const FIELD: i32 = 10;
const LENGTH: i32 = 20;
const OPTION: i32 = 30;
const DONE: i32 = 40;

fn string(s: &Step<'_, '_>, v: Value) -> String {
    text::whole(s.interpreter.store, s.mem, v).to_string()
}

fn wrong(s: &mut Step<'_, '_>, wrong: Wrong) -> Next {
    Next::Throw(s.interpreter.wrong(s.mem, wrong))
}

macro_rules! right {
    ($s:expr, $result:expr) => {
        match $result {
            Ok(of) => of,
            Err(of) => return wrong($s, of),
        }
    };
}

fn row(s: &mut Step<'_, '_>, count: usize) -> Value {
    let cells = List::default().extend(s.mem, vec![Value::UNDEFINED; count]);
    Row::value(Row::of(s.mem, cells))
}

fn note(s: &mut Step<'_, '_>, at: usize, v: Value) {
    let cells = *s.mem.get(s.row(ROW)).cells;
    cells.set(s.mem, at as u32, v);
}

fn noted(mem: &Mem, row: Value) -> Vec<Value> {
    mem.get(Row::at(row)).cells.iter(mem).collect()
}

pub fn take(s: &mut Step<'_, '_>) -> Next {
    let take = Take::of(s.at(B));
    match s.stage() {
        0 => begin(s, take),
        1 => converted(s, take),
        FIELD..LENGTH => fields(s, take),
        LENGTH..OPTION => lengths(s, take),
        OPTION..DONE => options(s, take),
        _ => {
            let given = s.at(ROW);
            finished(s, take, given)
        }
    }
}

fn begin(s: &mut Step<'_, '_>, take: Take) -> Next {
    let v = need!(s.assume(s.at(A), Assumed::Looked));
    s.set(A, v);
    let is_object = v.as_object().is_some();
    let is_none = v == Value::UNDEFINED;
    match take {
        Take::Like(Kind::Duration) if !is_object => duration_of_text(s, v),
        Take::Like(Kind::Duration) if kind_of(s.mem, v) == Some(Kind::Duration) => {
            let of = s.instance(v).expect("it is one");
            Next::Return(of.object(s.interpreter, s.mem))
        }
        Take::Like(Kind::Duration) => lengths_begin(s),
        Take::Like(Kind::Instant) => match s.instance(v) {
            Some(of @ Is::Instant(_)) => Next::Return(of.object(s.interpreter, s.mem)),
            Some(Is::Zoned(epoch, ..)) => {
                Next::Return(Is::Instant(epoch).object(s.interpreter, s.mem))
            }
            _ => s.run(
                Machine::ToPrimitive,
                [v, Value::int(Hint::Text as i32)],
                A,
                1,
            ),
        },
        Take::Like(_) | Take::From(_) | Take::TimeOrNone | Take::Relative => like(s, take, v),
        Take::Partial(_) | Take::Fields(_) | Take::Lengths if !is_object => {
            s.type_error("Invalid argument: an object is expected")
        }
        Take::Partial(_)
            if kind_of(s.mem, v)
                .is_some_and(|kind| kind != Kind::Duration && kind != Kind::Instant) =>
        {
            s.type_error(
                "Invalid argument: an object without a calendar and a time zone is expected",
            )
        }
        Take::Partial(_) => {
            let key = Key::Name(s.interpreter.store.name("calendar"));
            s.get(v, key, NOW, FIELD)
        }
        Take::Fields(mask) => {
            let calendar = s.at(C);
            fields_begin(s, mask, calendar)
        }
        Take::Lengths => lengths_begin(s),
        Take::ZoneOrOwn if is_none => {
            let own = s.interpreter.person.zone.name.clone();
            Next::Return(Value::name(s.interpreter.store.name(&own).0))
        }
        Take::Zone | Take::ZoneOrOwn => {
            let zone = right!(s, zone(s, v));
            Next::Return(zone)
        }
        Take::ZoneName if text::is_text(v) => {
            let of = parse::identifier(&string(s, v));
            let of = of.unwrap_or(Err(Wrong::Range("Invalid time zone identifier")));
            let of = right!(s, of);
            Next::Return(Value::name(s.interpreter.store.name(&of.id).0))
        }
        Take::ZoneName => s.type_error("The time zone is no text"),
        Take::Calendar => {
            let calendar = right!(s, calendar(s, v));
            Next::Return(Value::int(calendar as i32))
        }
        Take::CalendarName if is_none => Next::Return(Value::int(Calendar::Iso as i32)),
        Take::CalendarName if text::is_text(v) => {
            let of = right!(s, Calendar::of(&string(s, v)));
            Next::Return(Value::int(of as i32))
        }
        Take::CalendarName => s.type_error("The calendar is no text"),
        Take::Whole(Some(default)) if is_none => Next::Return(Value::int(default.into())),
        Take::Integral if is_none => Next::Return(Value::int(0)),
        Take::Whole(_) | Take::Integral | Take::Milliseconds => s.convert(Unary::Number, A, 1),
        Take::Nanoseconds => s.convert(Unary::BigInt, A, 1),
        Take::Options(reads, text) => {
            if let Some(text) = text.filter(|_| text::is_text(v)) {
                // The text is the value of the one option, and the others are not there.
                let all = reads.list();
                let made = row(s, all.len());
                s.set(ROW, made);
                for (i, of) in all.iter().enumerate() {
                    let value = if *of == text {
                        Ok(v)
                    } else {
                        of.default().ok_or(())
                    };
                    note(
                        s,
                        i,
                        value.expect("the one that has to be given is the text's"),
                    );
                }
                let at = all.iter().position(|of| *of == text).expect("one of them");
                s.set(NOW, v);
                s.set(INDEX, Value::int(at as i32));
                s.set(MASK, Value::TRUE);
                return s.to(OPTION + 2);
            }
            if is_none && text.is_some() || !is_none && !is_object {
                return s.type_error("The options are no object");
            }
            let made = row(s, reads.list().len());
            s.set(ROW, made);
            s.set(INDEX, Value::int(0));
            s.set(MASK, Value::FALSE);
            s.to(OPTION)
        }
    }
}

/// Goes on once the argument is a number, a BigInt or a primitive value.
fn converted(s: &mut Step<'_, '_>, take: Take) -> Next {
    let v = need!(s.assume(s.at(A), Assumed::Conversion));
    match take {
        Take::Like(Kind::Instant) => {
            if !text::is_text(v) {
                return s.type_error("An instant is made of a text");
            }
            let epoch = right!(s, instant(&string(s, v)));
            Next::Return(Is::Instant(epoch).object(s.interpreter, s.mem))
        }
        Take::Nanoseconds => {
            let of = v.as_handle::<{ tag::BIGINT }, BigInt>();
            let of = bigint::wide(s.mem, of.expect("just converted"));
            let epoch = valid_instant(of.unwrap_or(i128::MAX / 2));
            let epoch = right!(s, epoch);
            Next::Return(Is::Instant(epoch).object(s.interpreter, s.mem))
        }
        _ => {
            let number = v.as_number().expect("just converted");
            match take {
                Take::Milliseconds if number.fract() == 0.0 => {
                    // One outside of the range is far from the end of these numbers.
                    let epoch = valid_instant((number as i128).saturating_mul(1_000_000) / 2 * 2);
                    let epoch = right!(s, epoch);
                    Next::Return(Is::Instant(epoch).object(s.interpreter, s.mem))
                }
                Take::Whole(_) if number.is_finite() => {
                    Next::Return(Value::number(number.trunc() + 0.0))
                }
                Take::Integral if number.fract() == 0.0 => {
                    Next::Return(Value::number(number + 0.0))
                }
                _ => s.range_error("The number is no whole number"),
            }
        }
    }
}

fn duration_of_text(s: &mut Step<'_, '_>, v: Value) -> Next {
    if !text::is_text(v) {
        return s.type_error("A duration is made of a text or an object");
    }
    let of = right!(s, parse::duration(&string(s, v)));
    Next::Return(Is::Duration(of).object(s.interpreter, s.mem))
}

/// §8.5.3 ToTemporalInstant ( item ) of a text.
fn instant(text: &str) -> Result<i128> {
    let of = parse::date_time(text, &[Format::Instant])?;
    let offset = match of.offset() {
        Offset::Of(nanoseconds) | Offset::About(nanoseconds) => nanoseconds,
        _ => 0,
    };
    let at = of.date().at(of.time.expect("the format has one"));
    valid_instant(at.epoch() - i128::from(offset))
}

/// §11.1.8 ToTemporalTimeZoneIdentifier ( temporalTimeZoneLike ), as the name of the identifier.
fn zone(s: &mut Step<'_, '_>, v: Value) -> Result<Value> {
    if let Some(Is::Zoned(_, zone, _)) = s.instance(v) {
        return Ok(Value::name(s.interpreter.store.name(&zone.id).0));
    }
    if !text::is_text(v) {
        return Err(Wrong::Type("The time zone is no text"));
    }
    let zone = parse::zone(&string(s, v))?;
    Ok(Value::name(s.interpreter.store.name(&zone.id).0))
}

/// §12.3.10 ToTemporalCalendarIdentifier ( temporalCalendarLike ).
fn calendar(s: &mut Step<'_, '_>, v: Value) -> Result<Calendar> {
    match s.instance(v) {
        Some(
            Is::Date(_, of)
            | Is::DateTime(_, of)
            | Is::Zoned(_, _, of)
            | Is::YearMonth(_, of)
            | Is::MonthDay(_, of),
        ) => Ok(of),
        _ if text::is_text(v) => Calendar::named(&string(s, v)),
        _ => Err(Wrong::Type("The calendar is no text")),
    }
}

/// ToTemporalDate ( item ) and its like: of an instance, a text or the fields of an object.
fn like(s: &mut Step<'_, '_>, take: Take, v: Value) -> Next {
    let (kind, mask, _) = take.like().expect("it is of a class");
    if v == Value::UNDEFINED && matches!(take, Take::TimeOrNone | Take::Relative) {
        return Next::Return(v);
    }
    let is_one = match (take, kind_of(s.mem, v)) {
        (_, None) => false,
        (Take::Relative, Some(of)) => matches!(of, Kind::Date | Kind::DateTime | Kind::Zoned),
        (_, Some(of)) => match kind {
            Kind::Date | Kind::DateTime => {
                matches!(of, Kind::Date | Kind::DateTime | Kind::Zoned)
            }
            Kind::Time => matches!(of, Kind::Time | Kind::DateTime | Kind::Zoned),
            _ => of == kind,
        },
    };
    if is_one {
        return finished(s, take, v);
    }
    if v.as_object().is_some() {
        if kind == Kind::Time {
            return fields_begin(s, mask, Value::int(Calendar::Iso as i32));
        }
        let key = Key::Name(s.interpreter.store.name("calendar"));
        s.set(MASK, Value::int(mask.into()));
        return s.get(v, key, NOW, FIELD + 5);
    }
    if !text::is_text(v) {
        return s.type_error("A text or an object is expected");
    }
    finished(s, take, v)
}

fn fields_begin(s: &mut Step<'_, '_>, mask: u16, calendar: Value) -> Next {
    let made = row(s, FIELDS.len() + 1);
    s.set(ROW, made);
    note(s, CALENDAR, calendar);
    let of = Calendar::ALL[calendar.as_int().expect("the number of a calendar") as usize];
    // §12.3.27 CalendarExtraFields ( calendar, fields ).
    let more = if mask & OF_YEAR != 0 && of.has_eras() {
        1 << ERA | 1 << ERA_YEAR
    } else {
        0
    };
    s.set(MASK, Value::int((mask | more).into()));
    s.set(INDEX, Value::int(0));
    s.to(FIELD + 2)
}

/// §12.3.3 PrepareCalendarFields ( calendar, fields, calendarFieldNames, nonCalendarFieldNames, requiredFieldNames ).
fn fields(s: &mut Step<'_, '_>, take: Take) -> Next {
    let index = s.at(INDEX).as_int().unwrap_or(0) as usize;
    let mask = s.at(MASK).as_int().unwrap_or(0) as u16;
    match s.stage() - FIELD {
        // §13.24 IsPartialTemporalObject ( value ).
        of @ (0 | 1) => {
            if s.at(NOW) != Value::UNDEFINED {
                return s.type_error("The object has a calendar or a time zone");
            }
            if of == 0 {
                let key = Key::Name(s.interpreter.store.name("timeZone"));
                return s.get(s.at(A), key, NOW, FIELD + 1);
            }
            let Take::Partial(mask) = take else {
                unreachable!("only a part has none of both");
            };
            let calendar = s.at(C);
            fields_begin(s, mask, calendar)
        }
        // §12.3.11 GetTemporalCalendarIdentifierWithISODefault ( item ).
        5 => {
            let v = need!(s.assume(s.at(NOW), Assumed::Looked));
            let of = match v {
                Value::UNDEFINED => Calendar::Iso,
                v => right!(s, calendar(s, v)),
            };
            fields_begin(s, mask, Value::int(of as i32))
        }
        2 => {
            let Some(at) = (index..FIELDS.len()).find(|at| mask >> at & 1 != 0) else {
                let given = noted(s.mem, s.frame[ROW]);
                let is_empty = given[..FIELDS.len()].iter().all(|v| *v == Value::UNDEFINED);
                let wants_one = matches!(take, Take::Partial(_))
                    || take.like().is_some_and(|like| like.0 == Kind::Time);
                if is_empty && wants_one {
                    return s.type_error("The object has none of the properties that are read");
                }
                return s.to(DONE);
            };
            s.set(INDEX, Value::int(at as i32));
            let key = Key::Name(s.interpreter.store.name(FIELDS[at]));
            s.get(s.at(A), key, NOW, FIELD + 3)
        }
        3 => {
            let v = need!(s.assume(s.at(NOW), Assumed::Looked));
            s.set(NOW, v);
            if v == Value::UNDEFINED {
                let required = take.like().map_or(0, |like| like.2);
                if required >> index & 1 != 0 {
                    return s.type_error("The object has no time zone");
                }
                s.set(INDEX, Value::int(index as i32 + 1));
                return s.to(FIELD + 2);
            }
            match index {
                ZONE => {
                    let zone = right!(s, zone(s, v));
                    s.give(NOW, zone, FIELD + 4)
                }
                ERA => s.convert(Unary::Text, NOW, FIELD + 4),
                MONTH_CODE | OFFSET_TEXT => {
                    let given = [v, Value::int(Hint::Text as i32)];
                    s.run(Machine::ToPrimitive, given, NOW, FIELD + 4)
                }
                _ => s.convert(Unary::Number, NOW, FIELD + 4),
            }
        }
        _ => {
            let v = need!(s.assume(s.at(NOW), Assumed::Conversion));
            let v = match index {
                ZONE | ERA => v,
                MONTH_CODE | OFFSET_TEXT if !text::is_text(v) => {
                    return s.type_error("The month code and the offset are texts");
                }
                MONTH_CODE => {
                    let Some((number, is_leap)) = parse::month_code(&string(s, v)) else {
                        return s.range_error("The text is no month code");
                    };
                    Value::int((number * 2 + u32::from(is_leap)) as i32)
                }
                OFFSET_TEXT => {
                    if parse::offset(&string(s, v)).is_none() {
                        return s.range_error("The text is no offset from UTC");
                    }
                    v
                }
                _ => {
                    // §13.40 ToIntegerWithTruncation and §13.39 ToPositiveIntegerWithTruncation.
                    let number = v.as_number().expect("just converted").trunc();
                    let is_positive = matches!(index, DAY | MONTH);
                    if !number.is_finite() || is_positive && number <= 0.0 {
                        return s.range_error("The number is none of a date or a time");
                    }
                    Value::number(number + 0.0)
                }
            };
            note(s, index, v);
            s.set(INDEX, Value::int(index as i32 + 1));
            s.to(FIELD + 2)
        }
    }
}

fn lengths_begin(s: &mut Step<'_, '_>) -> Next {
    let made = row(s, LENGTHS.len());
    s.set(ROW, made);
    s.set(INDEX, Value::int(0));
    s.to(LENGTH)
}

/// §7.5.18 ToTemporalPartialDurationRecord ( temporalDurationLike ), by the units in the `Row`.
fn lengths(s: &mut Step<'_, '_>, _: Take) -> Next {
    let index = s.at(INDEX).as_int().expect("how far it is") as usize;
    match s.stage() - LENGTH {
        0 => {
            let Some((name, _)) = LENGTHS.get(index) else {
                let given = noted(s.mem, s.frame[ROW]);
                if given.iter().all(|v| *v == Value::UNDEFINED) {
                    return s.type_error("The object has no property of a duration");
                }
                return s.to(DONE);
            };
            let key = Key::Name(s.interpreter.store.name(name));
            s.get(s.at(A), key, NOW, LENGTH + 1)
        }
        1 => {
            let v = need!(s.assume(s.at(NOW), Assumed::Looked));
            s.set(NOW, v);
            if v == Value::UNDEFINED {
                s.set(INDEX, Value::int(index as i32 + 1));
                return s.to(LENGTH);
            }
            s.convert(Unary::Number, NOW, LENGTH + 2)
        }
        _ => {
            let v = need!(s.assume(s.at(NOW), Assumed::Conversion));
            let number = v.as_number().expect("just converted");
            if number.fract() != 0.0 || !number.is_finite() {
                return s.range_error("A part of a duration is a whole number");
            }
            note(s, LENGTHS[index].1 as usize, Value::number(number + 0.0));
            s.set(INDEX, Value::int(index as i32 + 1));
            s.to(LENGTH)
        }
    }
}

/// §14.5.2.1 GetOption ( options, property, type, values, default ) of each, and those that are no words.
fn options(s: &mut Step<'_, '_>, take: Take) -> Next {
    let Take::Options(reads, _) = take else {
        unreachable!("only options are read as such");
    };
    let index = s.at(INDEX).as_int().expect("how far it is") as usize;
    let Some(asked) = reads.list().get(index).copied() else {
        return Next::Return(s.at(ROW));
    };
    let goes_on = |s: &mut Step<'_, '_>, v: Value| {
        note(s, index, v);
        let is_text = s.at(MASK) == Value::TRUE;
        let next = if is_text {
            reads.list().len()
        } else {
            index + 1
        };
        s.set(INDEX, Value::int(next as i32));
        s.to(OPTION)
    };
    match s.stage() - OPTION {
        0 if s.at(A) == Value::UNDEFINED => s.give(NOW, Value::UNDEFINED, OPTION + 1),
        0 => {
            let key = Key::Name(s.interpreter.store.name(asked.property()));
            s.get(s.at(A), key, NOW, OPTION + 1)
        }
        1 => {
            let v = need!(s.assume(s.at(NOW), Assumed::Looked));
            s.set(NOW, v);
            if v == Value::UNDEFINED {
                let Some(default) = asked.default() else {
                    return s.range_error("An option that is needed is missing");
                };
                return goes_on(s, default);
            }
            match asked {
                Asked::Increment => s.convert(Unary::Number, NOW, OPTION + 2),
                Asked::Relative => {
                    let given = [v, Take::Relative.value()];
                    s.run(Machine::TakeTemporal, given, NOW, OPTION + 2)
                }
                Asked::Zone => {
                    let zone = right!(s, zone(s, v));
                    goes_on(s, zone)
                }
                Asked::Digits if v.as_number().is_some() => s.to(OPTION + 2),
                _ => s.convert(Unary::Text, NOW, OPTION + 2),
            }
        }
        _ => {
            let v = need!(s.assume(s.at(NOW), Assumed::Conversion));
            let of = match (asked, v.as_number()) {
                (Asked::Relative, _) => Some(v),
                (Asked::Increment, Some(number)) => {
                    let of = number.trunc();
                    (1.0..=1e9).contains(&of).then(|| Value::int(of as i32))
                }
                (Asked::Digits, Some(number)) => {
                    let of = number.floor();
                    (0.0..=9.0).contains(&of).then(|| Value::int(of as i32))
                }
                (Asked::Digits, None) => {
                    let is_auto = string(s, v) == "auto";
                    is_auto.then_some(Value::UNDEFINED)
                }
                _ => {
                    let number = asked.number(&string(s, v));
                    number.map(|number| Value::int(number as i32))
                }
            };
            match of {
                Some(of) => goes_on(s, of),
                None => {
                    let shown = s.show(v);
                    let name = asked.property();
                    s.range_error(&format!(
                        "Value {shown} out of range for Temporal options property {name}"
                    ))
                }
            }
        }
    }
}

/// What was taken is there: an instance, a text or a `Row`.
fn finished(s: &mut Step<'_, '_>, take: Take, given: Value) -> Next {
    let made = match take {
        Take::Partial(_) | Take::Fields(_) | Take::Lengths => return Next::Return(given),
        Take::Like(Kind::Duration) => {
            let parts = noted(s.mem, given);
            let parts = std::array::from_fn(|i| parts[i].as_number().unwrap_or(0.0));
            Duration::checked(parts).map(Is::Duration)
        }
        Take::From(kind) => {
            if let Err(of) = is_read(s, kind, given) {
                return wrong(s, of);
            }
            return Next::Return(given);
        }
        Take::Relative => relative(s, given),
        _ => {
            let (kind, ..) = take.like().expect("it is of a class");
            resolved(s, kind, given, &Chosen::default())
        }
    };
    let made = right!(s, made);
    Next::Return(made.object(s.interpreter, s.mem))
}

/// What options say of how a date is made of its fields.
#[derive(Clone, Copy, Debug)]
pub struct Chosen {
    pub overflow: Overflow,
    pub disambiguation: Disambiguation,
    pub offset: OffsetOption,
}

impl Default for Chosen {
    fn default() -> Chosen {
        Chosen {
            overflow: Overflow::Constrain,
            disambiguation: Disambiguation::Compatible,
            offset: OffsetOption::Reject,
        }
    }
}

pub fn overflow(v: Value) -> Overflow {
    match v.as_int() {
        Some(1) => Overflow::Reject,
        _ => Overflow::Constrain,
    }
}

pub fn disambiguation(v: Value) -> Disambiguation {
    match v.as_int() {
        Some(1) => Disambiguation::Earlier,
        Some(2) => Disambiguation::Later,
        Some(3) => Disambiguation::Reject,
        _ => Disambiguation::Compatible,
    }
}

impl Chosen {
    /// Of what `Reads::Zoned` or `Reads::ZonedWith` read.
    pub fn of(given: &[Value]) -> Chosen {
        let offset = match given[1].as_int() {
            Some(0) => OffsetOption::Prefer,
            Some(1) => OffsetOption::Use,
            Some(2) => OffsetOption::Ignore,
            _ => OffsetOption::Reject,
        };
        Chosen {
            overflow: overflow(given[2]),
            disambiguation: disambiguation(given[0]),
            offset,
        }
    }
}

/// The fields in the `Row`, and the calendar that they are of.
pub fn fields_of(s: &mut Step<'_, '_>, given: Value) -> (Fields, Calendar) {
    let all = noted(s.mem, given);
    let whole = |at: usize| all[at].as_number().map(|v| v as i64);
    let said = |s: &Step<'_, '_>, at: usize| {
        let v = Some(all[at]).filter(|v| *v != Value::UNDEFINED);
        v.map(|v| string(s, v))
    };
    let zone = all[ZONE].as_name().map(|name| {
        let zone = s.interpreter.zone(crate::store::Name(name));
        TimeZone::clone(&zone)
    });
    let of = Fields {
        era: said(s, ERA),
        era_year: whole(ERA_YEAR),
        year: whole(YEAR),
        month: whole(MONTH),
        code: whole(MONTH_CODE).map(|code| ((code / 2) as u32, code % 2 != 0)),
        day: whole(DAY),
        clock: CLOCK.map(whole),
        offset: said(s, OFFSET_TEXT),
        zone,
    };
    let calendar = all[CALENDAR].as_int().expect("the number of a calendar");
    (of, Calendar::ALL[calendar as usize])
}

/// The parts in the `Row` of `Take::Lengths`, or those of the duration.
pub fn with_lengths(mem: &Mem, given: Value, of: &Duration) -> Result<Duration> {
    let more = noted(mem, given);
    Duration::checked(std::array::from_fn(|i| {
        more[i].as_number().unwrap_or(of.0[i])
    }))
}

pub fn clock_of(of: &Fields) -> [i64; 6] {
    of.clock.map(|v| v.unwrap_or(0))
}

/// §5.5.5 InterpretTemporalDateTimeFields ( calendar, fields, overflow ).
pub fn date_time_of(calendar: Calendar, of: Fields, overflow: Overflow) -> Result<DateTime> {
    let clock = clock_of(&of);
    let date = calendar.date(of, overflow)?;
    Ok(date.at(Time::regulated(clock, overflow)?))
}

fn format_of(kind: Kind) -> Format {
    match kind {
        Kind::Time => Format::Time,
        Kind::Zoned => Format::Zoned,
        Kind::YearMonth => Format::YearMonth,
        Kind::MonthDay => Format::MonthDay,
        _ => Format::DateTime,
    }
}

/// Whether a text is one that the class is made of, with a calendar and a zone that are there, before options are read.
fn is_read(s: &Step<'_, '_>, kind: Kind, given: Value) -> Result<()> {
    if !text::is_text(given) {
        return Ok(());
    }
    let text = string(s, given);
    let of = parse::date_time(&text, &[format_of(kind)])?;
    if kind == Kind::Zoned {
        parse::zone(of.zone.expect("the format has one"))?;
    }
    if kind != Kind::Time {
        Calendar::annotated(of.calendar)?;
    }
    Ok(())
}

/// The instance of what `Take::From` gave.
pub fn resolved(s: &mut Step<'_, '_>, kind: Kind, given: Value, chosen: &Chosen) -> Result<Is> {
    if let Some(of) = s.instance(given) {
        return Ok(as_kind(of, kind));
    }
    if text::is_text(given) {
        let text = string(s, given);
        let of = parse::date_time(&text, &[format_of(kind)])?;
        return of_text(kind, &of, chosen);
    }
    let (of, calendar) = fields_of(s, given);
    Ok(match kind {
        Kind::Date => Is::Date(calendar.date(of, chosen.overflow)?, calendar),
        Kind::Time => Is::Time(Time::regulated(clock_of(&of), chosen.overflow)?),
        Kind::DateTime => {
            let at = date_time_of(calendar, of, chosen.overflow)?;
            Is::DateTime(at.checked()?, calendar)
        }
        Kind::YearMonth => Is::YearMonth(calendar.year_month(of, chosen.overflow)?, calendar),
        Kind::MonthDay => Is::MonthDay(calendar.month_day(of, chosen.overflow)?, calendar),
        Kind::Zoned => {
            let (zone, offset) = zone_of(&of);
            let zone = zone.expect("the field is required");
            let at = date_time_of(calendar, of, chosen.overflow)?;
            zoned(zone, at, offset, calendar, chosen)?
        }
        Kind::Instant | Kind::Duration => unreachable!("they are made of no fields"),
    })
}

/// An instance of another class that has what this one has.
fn as_kind(of: Is, kind: Kind) -> Is {
    let (at, calendar) = match &of {
        Is::Zoned(epoch, zone, calendar) if kind != Kind::Zoned => (zone.local(*epoch), *calendar),
        Is::DateTime(at, calendar) => (*at, *calendar),
        Is::Date(date, calendar) if kind == Kind::DateTime => (date.at(Time::MIDNIGHT), *calendar),
        _ => return of,
    };
    match kind {
        Kind::Date => Is::Date(at.date, calendar),
        Kind::Time => Is::Time(at.time),
        _ => Is::DateTime(at, calendar),
    }
}

/// The zone of the fields, and what they say of its offset.
fn zone_of(of: &Fields) -> (Option<TimeZone>, Offset) {
    let offset = of.offset.as_deref().map(|text| {
        let (nanoseconds, _) = parse::offset(text).expect("it was read as one");
        Offset::Of(nanoseconds)
    });
    (of.zone.clone(), offset.unwrap_or(Offset::Wall))
}

fn zoned(
    zone: TimeZone,
    at: DateTime,
    offset: Offset,
    calendar: Calendar,
    chosen: &Chosen,
) -> Result<Is> {
    let epoch = zone.interpreted(at, offset, chosen.disambiguation, chosen.offset)?;
    Ok(Is::Zoned(epoch, Arc::new(zone), calendar))
}

fn of_text(kind: Kind, of: &Parsed<'_>, chosen: &Chosen) -> Result<Is> {
    if kind == Kind::Time {
        return Ok(Is::Time(of.time.expect("the format has one")));
    }
    let calendar = Calendar::annotated(of.calendar)?;
    let date = of.date();
    Ok(match kind {
        Kind::Date => Is::Date(date.checked()?, calendar),
        Kind::DateTime => {
            let at = date.at(of.time.unwrap_or(Time::MIDNIGHT));
            Is::DateTime(at.checked()?, calendar)
        }
        Kind::YearMonth => {
            if !date.is_month_within() {
                return Err(Wrong::Range(
                    "The month is outside of the range of Temporal",
                ));
            }
            let kind = renderer_temporal::calendar::Kind::YearMonth;
            let of = calendar.fields(date, kind);
            Is::YearMonth(calendar.year_month(of, Overflow::Constrain)?, calendar)
        }
        Kind::MonthDay if calendar == Calendar::Iso => {
            let date = renderer_temporal::iso::Date::new(1972, date.month, date.day);
            Is::MonthDay(date, calendar)
        }
        Kind::MonthDay => {
            let kind = renderer_temporal::calendar::Kind::MonthDay;
            let of = calendar.fields(date.checked()?, kind);
            Is::MonthDay(calendar.month_day(of, Overflow::Constrain)?, calendar)
        }
        _ => {
            let zone = parse::zone(of.zone.expect("the format has one"))?;
            let Some(time) = of.time else {
                let epoch = zone.start_of_day(date)?;
                return Ok(Is::Zoned(epoch, Arc::new(zone), calendar));
            };
            zoned(zone, date.at(time), of.offset(), calendar, chosen)?
        }
    })
}

/// §13.19 GetTemporalRelativeToOption ( options ), of a value that is there.
fn relative(s: &mut Step<'_, '_>, given: Value) -> Result<Is> {
    if let Some(of) = s.instance(given) {
        return Ok(match of {
            Is::DateTime(at, calendar) => Is::Date(at.date, calendar),
            of => of,
        });
    }
    let chosen = Chosen::default();
    if text::is_text(given) {
        let text = string(s, given);
        let of = parse::date_time(&text, &[Format::Zoned, Format::DateTime])?;
        let kind = if of.zone.is_some() {
            Kind::Zoned
        } else {
            Kind::Date
        };
        return of_text(kind, &of, &chosen);
    }
    let (of, calendar) = fields_of(s, given);
    let (zone, offset) = zone_of(&of);
    let at = date_time_of(calendar, of, Overflow::Constrain)?;
    match zone {
        None => Ok(Is::Date(at.date.checked()?, calendar)),
        Some(zone) => zoned(zone, at, offset, calendar, &chosen),
    }
}
