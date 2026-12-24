//! ECMAScript §21.4 Date Objects.

use crate::builtins::{Call, Constant, ConstantOf, Native, Role, Stop, now, steps};
use crate::convert::{Hint, Unary};
use crate::date::{self, DAYS, MONTHS, Parts, clip, make_date, make_day, make_time, parts};
use crate::interpret::Interpreter;
use crate::machine::native::{A, NEW_TARGET, OWN, THIS};
use crate::machine::{Machine, Next, Step};
use crate::need;
use crate::object::{Class, Object, ObjectValue};
use crate::operate::{self, Kind};
use crate::realm::Intrinsic::*;
use crate::store::{CONFIGURABLE, HIDDEN, Name};
use crate::text;
use crate::unknown::Path;
use renderer_heap::{Mem, Ref, Value};

const HERE: crate::realm::Intrinsic = DatePrototype;

/// Which part of a date is asked for or set, in the order of the arguments of `Date.UTC`.
const YEAR: usize = 0;
const MONTH: usize = 1;
const DATE: usize = 2;
const HOURS: usize = 3;
const MINUTES: usize = 4;
const SECONDS: usize = 5;
const MILLISECONDS: usize = 6;
const PARTS: usize = 7;

pub const NATIVES: &[Native] = &[
    steps(Global, "Date", 7, 10, construct).constructor(DateConstructor, DatePrototype),
    now(DateConstructor, "now", 0, |call| {
        Ok(Value::number(call.interpreter.now(call.mem)))
    }),
    steps(DateConstructor, "parse", 1, 0, |s| match s.stage() {
        0 => s.convert(Unary::Text, A, 1),
        _ => {
            let units = text::units(s.interpreter.store, s.mem, s.at(A));
            Next::Return(Value::number(date::parse(&units, &s.interpreter.zone)))
        }
    }),
    // §21.4.3.4 Date.UTC ( year [ , month [ , date [ , hours [ , minutes [ , seconds [ , ms ] ] ] ] ] ] ).
    steps(DateConstructor, "UTC", 7, 9, |s| match composed(s, 0) {
        Ok(t) => Next::Return(Value::number(clip(t))),
        Err(next) => next,
    }),
    get("getDate", |call| part(call, false, |p| p.date as f64)),
    get("getDay", |call| part(call, false, |p| p.weekday as f64)),
    get("getFullYear", |call| part(call, false, |p| p.year as f64)),
    get("getHours", |call| part(call, false, |p| p.hour as f64)),
    get("getMilliseconds", |call| {
        part(call, false, |p| p.millisecond as f64)
    }),
    get("getMinutes", |call| part(call, false, |p| p.minute as f64)),
    get("getMonth", |call| part(call, false, |p| p.month as f64)),
    get("getSeconds", |call| part(call, false, |p| p.second as f64)),
    get("getUTCDate", |call| part(call, true, |p| p.date as f64)),
    get("getUTCDay", |call| part(call, true, |p| p.weekday as f64)),
    get("getUTCFullYear", |call| part(call, true, |p| p.year as f64)),
    get("getUTCHours", |call| part(call, true, |p| p.hour as f64)),
    get("getUTCMilliseconds", |call| {
        part(call, true, |p| p.millisecond as f64)
    }),
    get("getUTCMinutes", |call| {
        part(call, true, |p| p.minute as f64)
    }),
    get("getUTCMonth", |call| part(call, true, |p| p.month as f64)),
    get("getUTCSeconds", |call| {
        part(call, true, |p| p.second as f64)
    }),
    // §B.2.3.1 Date.prototype.getYear ( ).
    get("getYear", |call| {
        part(call, false, |p| p.year as f64 - 1900.0)
    }),
    get("getTime", |call| Ok(Value::number(time(call)?))),
    get("valueOf", |call| Ok(Value::number(time(call)?))),
    get("getTimezoneOffset", |call| {
        let t = time(call)?;
        let offset = call.interpreter.zone.offset(t);
        Ok(Value::number(if t.is_nan() {
            t
        } else {
            0.0 - offset / 60_000.0
        }))
    }),
    set("setDate", 1, |s| change(s, DATE, 1, false)),
    set("setFullYear", 3, |s| change(s, YEAR, 3, false)),
    set("setHours", 4, |s| change(s, HOURS, 4, false)),
    set("setMilliseconds", 1, |s| change(s, MILLISECONDS, 1, false)),
    set("setMinutes", 3, |s| change(s, MINUTES, 3, false)),
    set("setMonth", 2, |s| change(s, MONTH, 2, false)),
    set("setSeconds", 2, |s| change(s, SECONDS, 2, false)),
    set("setUTCDate", 1, |s| change(s, DATE, 1, true)),
    set("setUTCFullYear", 3, |s| change(s, YEAR, 3, true)),
    set("setUTCHours", 4, |s| change(s, HOURS, 4, true)),
    set("setUTCMilliseconds", 1, |s| {
        change(s, MILLISECONDS, 1, true)
    }),
    set("setUTCMinutes", 3, |s| change(s, MINUTES, 3, true)),
    set("setUTCMonth", 2, |s| change(s, MONTH, 2, true)),
    set("setUTCSeconds", 2, |s| change(s, SECONDS, 2, true)),
    set("setTime", 1, |s| match s.stage() {
        0 if date_of(s.mem, s.frame[THIS]).is_none() => s.type_error(NO_DATE),
        0 => s.convert(Unary::Number, A, 1),
        _ => {
            let t = clip(s.number(A));
            keep(s, t)
        }
    }),
    // §B.2.3.2 Date.prototype.setYear ( year ).
    set("setYear", 1, |s| match s.stage() {
        0 if date_of(s.mem, s.frame[THIS]).is_none() => s.type_error(NO_DATE),
        0 => s.convert(Unary::Number, A, 1),
        _ => {
            let year = s.number(A);
            if year.is_nan() {
                return keep(s, f64::NAN);
            }
            let old = own_time(s.mem, s.frame[THIS]);
            let mut all = local(s, old.unwrap_or(0.0));
            all[YEAR] = date::full_year(year);
            let t = clip(s.interpreter.zone.utc(joined(all)));
            keep(s, t)
        }
    }),
    get("toString", |call| said(call, |t, s| s.whole(t))),
    get("toDateString", |call| said(call, |t, s| s.day(t))),
    get("toTimeString", |call| said(call, |t, s| s.time(t))),
    get("toUTCString", |call| said(call, |t, _| in_utc(t))),
    get("toISOString", |call| {
        let t = time(call)?;
        if t.is_nan() {
            return Err(call.error(RangeErrorPrototype, "Invalid time value"));
        }
        let p = parts(t);
        let year = match p.year {
            year @ 0..=9999 => format!("{year:04}"),
            year if year < 0 => format!("-{:06}", -year),
            year => format!("+{year:06}"),
        };
        let text = format!(
            "{year}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
            p.month + 1,
            p.date,
            p.hour,
            p.minute,
            p.second,
            p.millisecond
        );
        Ok(call.text(&text))
    }),
    get("toLocaleString", |call| said_here(call, true, true)),
    get("toLocaleDateString", |call| said_here(call, true, false)),
    get("toLocaleTimeString", |call| said_here(call, false, true)),
    steps(HERE, "toJSON", 1, 2, |s| match s.stage() {
        0 => {
            let r = need!(s.to_object(s.frame[THIS], "Date.prototype.toJSON"));
            s.set(OWN, Value::object(r));
            s.set(OWN + 1, Value::object(r));
            let given = [s.at(OWN), Value::int(Hint::Number as i32)];
            s.run(Machine::ToPrimitive, given, OWN, 1)
        }
        1 => match s.at(OWN).as_number() {
            Some(v) if !v.is_finite() => Next::Return(Value::NULL),
            _ => s.get_name(s.at(OWN + 1), Name::TO_ISO_STRING, OWN, 2),
        },
        _ => {
            let method = need!(s.callable(s.frame[OWN]));
            super::tail(method, s.at(OWN + 1), crate::call::Args::NONE)
        }
    }),
    // §21.4.4.45 Date.prototype [ %Symbol.toPrimitive% ] ( hint ).
    steps(HERE, "@@toPrimitive", 1, 1, |s| {
        let (this, hint) = (s.at(THIS), s.at(A));
        if s.stage() == 1 {
            return Next::Return(s.at(OWN));
        }
        if this.as_object().is_none() {
            let v = s.show(this);
            let text = format!("Date.prototype[Symbol.toPrimitive] called on non-object {v}");
            return s.type_error(&text);
        }
        let how = [
            ("string", Hint::Text),
            ("default", Hint::Text),
            ("number", Hint::Number),
        ];
        let shown = s.show(hint);
        let how = how.into_iter().find(|(name, _)| *name == shown);
        let Some((_, how)) = how.filter(|_| text::is_text(hint)) else {
            return s.type_error(&format!("Invalid hint: {shown}"));
        };
        let given = [this, Value::int(how as i32), Value::TRUE];
        s.run(Machine::ToPrimitive, given, OWN, 1)
    })
    .role(Role::Fixed(CONFIGURABLE)),
];

// §B.2.3.3 Date.prototype.toGMTString ( ).
pub const CONSTANTS: &[ConstantOf] = &[(
    HERE,
    "toGMTString",
    Constant::Same(HERE, "toUTCString"),
    HIDDEN,
)];

const NO_DATE: &str = "this is not a Date object.";

const fn get(name: &'static str, run: super::Now) -> Native {
    now(HERE, name, 0, run)
}

const fn set(name: &'static str, length: u8, run: fn(&mut Step<'_, '_>) -> Next) -> Native {
    steps(HERE, name, length, 5, run)
}

impl Interpreter<'_> {
    /// The time of the path.
    ///
    /// Residual: it moves with each time it is asked for, and by what the event loop adds, and not by the work between. The
    /// diff that gives the path its count of work adds that; until then two times around a long computation are nearly one.
    pub fn now(&self, mem: &mut Mem) -> f64 {
        const EACH: f64 = 1.0 / 64.0;
        let path: &mut Path = mem.edit(self.path);
        path.time += EACH;
        path.time.floor()
    }
}

fn date_of(mem: &Mem, v: Value) -> Option<Ref<Object>> {
    v.as_object().filter(|r| mem.get(*r).is(Class::Date))
}

/// The time value of a Date, if it is one.
fn own_time(mem: &Mem, v: Value) -> Option<f64> {
    let r = date_of(mem, v)?;
    let t = mem.get(r).own_cell(0).as_number();
    t.filter(|t| !t.is_nan())
}

fn time(call: &mut Call<'_, '_>) -> Result<f64, Stop> {
    if date_of(call.mem, call.this).is_none() {
        return Err(call.type_error(NO_DATE));
    }
    Ok(own_time(call.mem, call.this).unwrap_or(f64::NAN))
}

fn part(call: &mut Call<'_, '_>, utc: bool, of: fn(Parts) -> f64) -> Result<Value, Stop> {
    let mut t = time(call)?;
    if t.is_nan() {
        return Ok(Value::number(t));
    }
    if !utc {
        t += call.interpreter.zone.offset(t);
    }
    Ok(Value::number(of(parts(t))))
}

/// Gives the Date a time value, which is the result.
fn keep(s: &mut Step<'_, '_>, t: f64) -> Next {
    let (r, t) = (s.object(THIS), Value::number(t));
    s.mem.edit(r).set_own_cell(0, t);
    Next::Return(t)
}

fn split(p: Parts) -> [f64; PARTS] {
    let day = [p.year as f64, p.month as f64, p.date as f64];
    let time = [p.hour, p.minute, p.second, p.millisecond].map(|v| v as f64);
    std::array::from_fn(|i| if i < 3 { day[i] } else { time[i - 3] })
}

fn local(s: &Step<'_, '_>, t: f64) -> [f64; PARTS] {
    split(parts(t + s.interpreter.zone.offset(t)))
}

fn joined(all: [f64; PARTS]) -> f64 {
    let [year, month, date, hour, minute, second, millisecond] = all;
    make_date(
        make_day(year, month, date),
        make_time(hour, minute, second, millisecond),
    )
}

/// §21.4.4.20 Date.prototype.setDate ( date ) and the like: `count` parts from `first` on, as far as they are given.
fn change(s: &mut Step<'_, '_>, first: usize, count: usize, utc: bool) -> Next {
    const TIME: usize = OWN + 4;
    let stage = s.stage() as usize;
    if stage == 0 {
        if date_of(s.mem, s.frame[THIS]).is_none() {
            return s.type_error(NO_DATE);
        }
        let t = own_time(s.mem, s.frame[THIS]).unwrap_or(f64::NAN);
        s.set(TIME, Value::number(t));
    }
    let given = s.count().clamp(1, count);
    if stage < given {
        let v = s.argument(stage);
        s.set(OWN + stage, v);
        return s.convert(Unary::Number, OWN + stage, stage as i32 + 1);
    }
    let mut t = s.at(TIME).as_number().expect("a time value");
    if t.is_nan() {
        if first != YEAR {
            return Next::Return(Value::double(f64::NAN));
        }
        t = 0.0;
        if !utc {
            t -= s.interpreter.zone.offset(0.0);
        }
    }
    let mut all = if utc { split(parts(t)) } else { local(s, t) };
    for i in 0..given {
        all[first + i] = s.number(OWN + i);
    }
    let t = joined(all);
    let t = if utc { t } else { s.interpreter.zone.utc(t) };
    keep(s, clip(t))
}

/// Converts what a constructor or `Date.UTC` is given, from the stage on, and makes a time of it.
fn composed(s: &mut Step<'_, '_>, from: i32) -> Result<f64, Next> {
    let i = (s.stage() - from) as usize;
    let count = s.count().clamp(1, PARTS);
    if i < count {
        let v = s.argument(i);
        s.set(OWN + i, v);
        return Err(s.convert(Unary::Number, OWN + i, s.stage() + 1));
    }
    let mut all = [f64::NAN, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
    for (i, part) in all.iter_mut().enumerate().take(count) {
        *part = s.number(OWN + i);
    }
    all[YEAR] = date::full_year(all[YEAR]);
    Ok(joined(all))
}

/// §21.4.2.1 Date ( ...values ).
fn construct(s: &mut Step<'_, '_>) -> Next {
    const NOW: usize = OWN + PARTS;
    const TIME: usize = OWN + PARTS + 1;
    /// The first stage of several arguments.
    const SEVERAL: i32 = 10;
    match s.stage() {
        0 if s.at(NEW_TARGET) == Value::UNDEFINED => {
            let t = s.interpreter.now(s.mem);
            let text = Said::of(s.interpreter).whole(t);
            Next::Return(text::of_str(s.mem, &text))
        }
        0 if s.count() > 1 => s.to(SEVERAL),
        0 if s.count() == 0 => {
            let t = s.interpreter.now(s.mem);
            s.give(TIME, Value::number(t), 5)
        }
        0 if date_of(s.mem, s.frame[A]).is_some() => {
            let t = own_time(s.mem, s.frame[A]).unwrap_or(f64::NAN);
            s.give(TIME, Value::number(t), 5)
        }
        0 => {
            let given = [s.at(A), Value::int(Hint::Default as i32)];
            s.run(Machine::ToPrimitive, given, A, 1)
        }
        1 => match operate::kind(s.at(A)) {
            Kind::Text(v) => {
                let units = text::units(s.interpreter.store, s.mem, v);
                let t = date::parse(&units, &s.interpreter.zone);
                s.give(TIME, Value::number(t), 5)
            }
            _ => s.convert(Unary::Number, A, 2),
        },
        2 => {
            let t = clip(s.number(A));
            s.give(TIME, Value::number(t), 5)
        }
        5 => s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, NOW, 6),
        6 => {
            let above = s.at(NOW).as_object();
            let above = above.unwrap_or(s.interpreter.intrinsic(s.mem, DatePrototype));
            let own = [s.at(TIME)];
            let r = s.interpreter.object_of(s.mem, Class::Date, above, &own);
            Next::Return(Value::object(r))
        }
        _ => match composed(s, SEVERAL) {
            Ok(t) => {
                let t = clip(s.interpreter.zone.utc(t));
                s.give(TIME, Value::number(t), 5)
            }
            Err(next) => next,
        },
    }
}

/// Writes a time in the zone: ECMAScript §21.4.4.41.4 ToDateString ( tv ).
struct Said<'a>(&'a date::Zone);

fn year_of(year: i64) -> String {
    let sign = if year < 0 { "-" } else { "" };
    format!("{sign}{:04}", year.abs())
}

impl Said<'_> {
    fn of<'a>(interpreter: &'a Interpreter<'_>) -> Said<'a> {
        Said(&interpreter.zone)
    }

    fn day(&self, t: f64) -> String {
        let p = parts(t + self.0.offset(t));
        let (day, month) = (DAYS[p.weekday], MONTHS[p.month]);
        format!("{day} {month} {:02} {}", p.date, year_of(p.year))
    }

    fn time(&self, t: f64) -> String {
        let offset = self.0.offset(t);
        let p = parts(t + offset);
        let minutes = (offset / 60_000.0) as i64;
        let sign = if minutes < 0 { '-' } else { '+' };
        let (hours, minutes) = (minutes.abs() / 60, minutes.abs() % 60);
        let name = self.0.name(t);
        format!(
            "{:02}:{:02}:{:02} GMT{sign}{hours:02}{minutes:02} ({name})",
            p.hour, p.minute, p.second
        )
    }

    fn whole(&self, t: f64) -> String {
        if t.is_nan() {
            return "Invalid Date".to_owned();
        }
        format!("{} {}", self.day(t), self.time(t))
    }
}

fn in_utc(t: f64) -> String {
    let p = parts(t);
    let (day, month) = (DAYS[p.weekday], MONTHS[p.month]);
    let year = year_of(p.year);
    format!(
        "{day}, {:02} {month} {year} {:02}:{:02}:{:02} GMT",
        p.date, p.hour, p.minute, p.second
    )
}

fn said(call: &mut Call<'_, '_>, how: fn(f64, Said<'_>) -> String) -> Result<Value, Stop> {
    let t = time(call)?;
    let text = if t.is_nan() {
        "Invalid Date".to_owned()
    } else {
        how(t, Said::of(call.interpreter))
    };
    Ok(call.text(&text))
}

/// ECMA-402 §20.4 Properties of the Date Prototype Object in the locale `en-US` without options.
fn said_here(call: &mut Call<'_, '_>, day: bool, time_of_day: bool) -> Result<Value, Stop> {
    if [0, 1].iter().any(|i| call.argument(*i) != Value::UNDEFINED) {
        return Err(Stop::Gap(
            "a date in a locale or with options: Intl.DateTimeFormat",
        ));
    }
    let t = time(call)?;
    if t.is_nan() {
        return Ok(call.text("Invalid Date"));
    }
    let p = parts(t + call.interpreter.zone.offset(t));
    let mut text = String::new();
    if day {
        text += &format!("{}/{}/{}", p.month + 1, p.date, p.year);
    }
    if day && time_of_day {
        text += ", ";
    }
    if time_of_day {
        let half = if p.hour < 12 { "AM" } else { "PM" };
        let hour = (p.hour + 11) % 12 + 1;
        text += &format!("{hour}:{:02}:{:02} {half}", p.minute, p.second);
    }
    Ok(call.text(&text))
}
