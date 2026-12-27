//! The accessors of the classes, whose getters are one function: `Native::data` says of which class and which property.

use super::milliseconds;
use super::state::{Is, Kind, receiver};
use crate::bigint;
use crate::builtins::{Call, Native, Stop, now};
use crate::text;
use renderer_heap::Value;
use renderer_temporal::calendar::{Calendar, month_code};
use renderer_temporal::iso::{DateTime, Time};
use renderer_temporal::round::Unit;
use renderer_temporal::text::offset;

const ALL: [&str; 29] = [
    "calendarId",
    "timeZoneId",
    "era",
    "eraYear",
    "year",
    "month",
    "monthCode",
    "day",
    "hour",
    "minute",
    "second",
    "millisecond",
    "microsecond",
    "nanosecond",
    "epochMilliseconds",
    "epochNanoseconds",
    "dayOfWeek",
    "dayOfYear",
    "weekOfYear",
    "yearOfWeek",
    "hoursInDay",
    "daysInWeek",
    "daysInMonth",
    "daysInYear",
    "monthsInYear",
    "inLeapYear",
    "offsetNanoseconds",
    "offset",
    "sign",
];
const DATES: [&str; 16] = [
    "calendarId",
    "era",
    "eraYear",
    "year",
    "month",
    "monthCode",
    "day",
    "dayOfWeek",
    "dayOfYear",
    "weekOfYear",
    "yearOfWeek",
    "daysInWeek",
    "daysInMonth",
    "daysInYear",
    "monthsInYear",
    "inLeapYear",
];
const TIMES: [&str; 6] = [
    "hour",
    "minute",
    "second",
    "millisecond",
    "microsecond",
    "nanosecond",
];
const LENGTHS: [&str; 10] = [
    "years",
    "months",
    "weeks",
    "days",
    "hours",
    "minutes",
    "seconds",
    "milliseconds",
    "microseconds",
    "nanoseconds",
];
/// The numbers from here on are those of a duration's parts, and then `blank`.
const FROM_LENGTHS: u16 = 64;

pub fn natives() -> Vec<Native> {
    let mut all = Vec::new();
    let mut add = |kind: Kind, names: &[&'static str]| {
        for name in names {
            let at = ALL.iter().position(|of| of == name);
            let part = LENGTHS.iter().position(|of| of == name);
            let number = match (at, part) {
                (Some(at), _) => at as u16,
                (_, Some(part)) => FROM_LENGTHS + part as u16,
                _ => FROM_LENGTHS + LENGTHS.len() as u16,
            };
            let data = (kind as u16) << 8 | number;
            all.push(now(kind.prototype(), name, 0, shown).getter().data(data));
        }
    };
    add(Kind::Instant, &["epochMilliseconds", "epochNanoseconds"]);
    add(Kind::Date, &DATES);
    add(Kind::Time, &TIMES);
    add(Kind::DateTime, &DATES);
    add(Kind::DateTime, &TIMES);
    add(Kind::Zoned, &DATES);
    add(Kind::Zoned, &TIMES);
    add(
        Kind::Zoned,
        &[
            "timeZoneId",
            "epochMilliseconds",
            "epochNanoseconds",
            "hoursInDay",
            "offsetNanoseconds",
            "offset",
        ],
    );
    add(Kind::Duration, &LENGTHS);
    add(Kind::Duration, &["sign", "blank"]);
    add(
        Kind::YearMonth,
        &[
            "calendarId",
            "era",
            "eraYear",
            "year",
            "month",
            "monthCode",
            "daysInYear",
            "daysInMonth",
            "monthsInYear",
            "inLeapYear",
        ],
    );
    add(Kind::MonthDay, &["calendarId", "monthCode", "day"]);
    all
}

fn shown(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let data = call.data();
    let (kind, number) = (Kind::ALL[usize::from(data >> 8)], data & 0xFF);
    let of = Is::of(call.interpreter, call.mem, call.this).filter(|of| of.kind() == kind);
    let name = match number.checked_sub(FROM_LENGTHS) {
        None => ALL[usize::from(number)],
        Some(part) => LENGTHS.get(usize::from(part)).copied().unwrap_or("blank"),
    };
    let Some(of) = of else {
        let shown = call.interpreter.show(call.mem, call.this);
        return Err(call.type_error(&receiver(&shown, kind, name)));
    };
    let int = |v: u32| Value::int(v as i32);
    let whole = |v: i64| Value::number(v as f64);
    let (epoch, zone, at, calendar) = match &of {
        Is::Instant(epoch) => (*epoch, None, None, Calendar::Iso),
        Is::Date(date, calendar) | Is::YearMonth(date, calendar) | Is::MonthDay(date, calendar) => {
            (0, None, Some(date.at(Time::MIDNIGHT)), *calendar)
        }
        Is::Time(time) => {
            let day = renderer_temporal::iso::Date::new(1970, 1, 1);
            (0, None, Some(day.at(*time)), Calendar::Iso)
        }
        Is::DateTime(at, calendar) => (0, None, Some(*at), *calendar),
        Is::Zoned(epoch, zone, calendar) => {
            (*epoch, Some(zone), Some(zone.local(*epoch)), *calendar)
        }
        Is::Duration(of) => {
            return Ok(match name {
                "sign" => Value::int(of.sign()),
                "blank" => Value::boolean(of.sign() == 0),
                _ => Value::number(of.0[usize::from(number - FROM_LENGTHS)]),
            });
        }
    };
    let local = || -> DateTime { at.expect("the class has a local time") };
    Ok(match name {
        "calendarId" => text::of_str(call.mem, calendar.id()),
        "timeZoneId" => text::of_str(call.mem, &zone.expect("the class has a zone").id),
        "epochMilliseconds" => Value::number(milliseconds(epoch)),
        "epochNanoseconds" => bigint::of_wide(call.mem, epoch),
        "offsetNanoseconds" => whole(zone.expect("the class has a zone").offset(epoch)),
        "offset" => {
            let of = offset(zone.expect("the class has a zone").offset(epoch));
            text::of_str(call.mem, &of)
        }
        "hoursInDay" => {
            let (zone, date) = (zone.expect("the class has a zone"), local().date);
            let from = zone.start_of_day(date);
            let of = from.and_then(|from| Ok(zone.start_of_day(date.plus(1))? - from));
            match of {
                Ok(of) => Value::number(renderer_temporal::relative::total(of, Unit::Hour)),
                Err(of) => return Err(Stop::Throw(call.interpreter.wrong(call.mem, of))),
            }
        }
        "dayOfWeek" => int(local().date.day_of_week()),
        "weekOfYear" | "yearOfWeek" if calendar != Calendar::Iso => Value::UNDEFINED,
        "weekOfYear" => int(local().date.week().0),
        "yearOfWeek" => whole(local().date.week().1),
        "daysInWeek" => Value::int(7),
        _ => {
            if let Some(at) = TIMES.iter().position(|of| *of == name) {
                return Ok(whole(local().time.clock()[at]));
            }
            let of = calendar.show(local().date);
            match name {
                "era" => match of.era {
                    Some((era, _)) => text::of_str(call.mem, era),
                    None => Value::UNDEFINED,
                },
                "eraYear" => of.era.map_or(Value::UNDEFINED, |(_, year)| whole(year)),
                "year" => whole(of.year),
                "month" => int(of.month),
                "monthCode" => text::of_str(call.mem, &month_code(of.code)),
                "day" => int(of.day),
                "dayOfYear" => int(of.day_of_year),
                "daysInMonth" => int(of.days_in_month),
                "daysInYear" => int(of.days_in_year),
                "monthsInYear" => int(of.months_in_year),
                "inLeapYear" => Value::boolean(of.is_leap),
                _ => unreachable!("no property {name}"),
            }
        }
    })
}
