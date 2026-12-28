//! ECMAScript §21.4 Date Objects.

use crate::assumed::Assumed;
use crate::builtins::intl::{self, settings::Service};
use crate::builtins::{Call, Constant, ConstantOf, Native, Role, Stop, now, steps};
use crate::convert::{self, Hint, Unary};
use crate::date::{self, DAYS, MONTHS, Parts, clip, make_date, make_day, make_time, parts};
use crate::interpret::Interpreter;
use crate::machine::native::{A, NEW_TARGET, OWN, THIS};
use crate::machine::{Machine, Next, Step};
use crate::need;
use crate::object::{Class, Object, ObjectValue};
use crate::realm::Intrinsic::*;
use crate::spot::Sort;
use crate::store::{CONFIGURABLE, HIDDEN, Name};
use crate::text;
use crate::unknown::{self, Path};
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
        0 if unknown::sort(s.mem, s.at(A)) == Some(Sort::Text) => s.to(1),
        0 => s.convert(Unary::Text, A, 1),
        _ => {
            let t = parsed(s, s.at(A));
            Next::Return(t)
        }
    }),
    // §21.4.3.4 Date.UTC ( year [ , month [ , date [ , hours [ , minutes [ , seconds [ , ms ] ] ] ] ] ] ).
    steps(DateConstructor, "UTC", 7, 9, |s| match composed(s, 0) {
        Ok(t) => Next::Return(t),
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
    get("getTime", time),
    get("valueOf", time),
    get("getTimezoneOffset", |call| {
        let of = time(call)?;
        let person = &call.interpreter.person;
        Ok(figured(call.mem, &[of], Sort::Number, |_, t| {
            Value::number(match t[0].is_nan() {
                true => f64::NAN,
                false => 0.0 - person.offset(t[0]) / 60_000.0,
            })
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
        0 => number_of(s, A, 1),
        _ => {
            let t = figured(s.mem, &[s.at(A)], Sort::Number, |_, t| {
                Value::number(clip(t[0]))
            });
            keep(s, t)
        }
    }),
    // §B.2.3.2 Date.prototype.setYear ( year ).
    set("setYear", 1, |s| match s.stage() {
        0 if date_of(s.mem, s.frame[THIS]).is_none() => s.type_error(NO_DATE),
        0 => number_of(s, A, 1),
        _ => {
            let old = s.mem.get(s.object(THIS)).own_cell(0);
            let person = &s.interpreter.person;
            let t = figured(s.mem, &[old, s.at(A)], Sort::Number, |_, given| {
                let old = if given[0].is_nan() { 0.0 } else { given[0] };
                let mut all = split(parts(old + person.offset(old)));
                all[YEAR] = date::full_year(given[1]);
                Value::number(clip(person.utc(joined(all))))
            });
            keep(s, t)
        }
    }),
    get("toString", |call| said(call, |t, s| s.whole(t))),
    get("toDateString", |call| said(call, |t, s| s.day(t))),
    get("toTimeString", |call| said(call, |t, s| s.time(t))),
    get("toUTCString", |call| said(call, |t, _| in_utc(t))),
    get("toISOString", |call| {
        let of = time(call)?;
        // Residual: a time from outside is taken for one of a day. The diff that lets a built-in without steps ask puts the question
        // here; until then no path goes on where such a text of a date throws.
        if of.as_number().is_some_and(f64::is_nan) {
            return Err(call.error(RangeErrorPrototype, "Invalid time value"));
        }
        Ok(figured(call.mem, &[of], Sort::Text, |mem, t| {
            if t[0].is_nan() {
                return Value::HOLE;
            }
            text::of_str(mem, &in_iso(t[0]))
        }))
    }),
    // tc39.es/proposal-temporal §14.9.1 Date.prototype.toTemporalInstant ( ).
    steps(HERE, "toTemporalInstant", 0, 0, |s| {
        let Some(r) = date_of(s.mem, s.at(THIS)) else {
            return s.type_error(NO_DATE);
        };
        let of = need!(s.assume(s.mem.get(r).own_cell(0), Assumed::Looked));
        match of.as_number().filter(|t| !t.is_nan()) {
            Some(t) => Next::Return(crate::builtins::temporal::of_date(s, t)),
            None => s.range_error("Invalid time value"),
        }
    }),
    steps(HERE, "toLocaleString", 0, 1, |s| {
        in_locale(s, Service::Date)
    }),
    steps(HERE, "toLocaleDateString", 0, 1, |s| {
        in_locale(s, Service::Day)
    }),
    steps(HERE, "toLocaleTimeString", 0, 1, |s| {
        in_locale(s, Service::Time)
    }),
    steps(HERE, "toJSON", 1, 2, |s| match s.stage() {
        0 => {
            let r = need!(s.to_object(s.frame[THIS]));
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
    /// The time of the path, which on a person's visit is the person's (`real`).
    ///
    /// Residual, elsewhere: it moves with each time it is asked for, and by what the event loop adds, and not by the work between. The
    /// diff that gives the path its count of work adds that; until then two times around a long computation are nearly one.
    pub fn now(&self, mem: &mut Mem) -> f64 {
        (self.clock(mem) + self.skew).floor()
    }

    /// The same with what is below a millisecond.
    pub fn clock(&self, mem: &mut Mem) -> f64 {
        const EACH: f64 = 1.0 / 64.0;
        let path: &mut Path = mem.edit(self.path);
        path.time = match self.real.is_finite() {
            true => path.time.max(self.real),
            false => path.time + EACH,
        };
        path.time
    }
}

fn date_of(mem: &Mem, v: Value) -> Option<Ref<Object>> {
    v.as_object().filter(|r| mem.get(*r).is(Class::Date))
}

/// The time value of the Date that a method is called on, which may be an unknown.
fn time(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    match date_of(call.mem, call.this) {
        Some(r) => Ok(call.mem.get(r).own_cell(0)),
        None => Err(call.type_error(NO_DATE)),
    }
}

/// What is made of numbers, any of which may be an unknown: what comes of it is then one of the sort, whose example is made of theirs.
pub fn figured(
    mem: &mut Mem,
    of: &[Value],
    sort: Sort,
    make: impl FnOnce(&mut Mem, &[f64]) -> Value,
) -> Value {
    let numbers = of
        .iter()
        .map(|v| unknown::example(mem, *v)?.as_number())
        .collect::<Option<Vec<f64>>>();
    let made = numbers.map_or(Value::HOLE, |numbers| make(mem, &numbers));
    if of.iter().all(|v| unknown::known(mem, *v).is_some()) {
        return made;
    }
    let v = unknown::derived(mem, of, made);
    unknown::always(mem, v, sort);
    v
}

/// ECMAScript §7.1.4 ToNumber ( argument ) of a cell, in the cell itself: of an unknown another one.
pub fn number_of(s: &mut Step<'_, '_>, cell: usize, then: i32) -> Next {
    let v = s.at(cell);
    if unknown::known(s.mem, v).is_some() || unknown::sort(s.mem, v).is_none() {
        return s.convert(Unary::Number, cell, then);
    }
    let example = unknown::example(s.mem, v);
    let number = example.and_then(|example| {
        convert::at_once(s.interpreter.store, s.mem, Unary::Number, example).ok()
    });
    let made = unknown::derived(s.mem, &[v], number.unwrap_or(Value::HOLE));
    unknown::always(s.mem, made, Sort::Number);
    s.give(cell, made, then)
}

/// §21.4.1.32.1 ToTime of what a text says: ECMAScript §21.4.3.2 Date.parse ( string ), of an unknown text too.
fn parsed(s: &mut Step<'_, '_>, v: Value) -> Value {
    let of = |s: &Step<'_, '_>, v| {
        let units = text::units(s.interpreter.store, s.mem, v);
        Value::number(date::parse(&units, &s.interpreter.person))
    };
    if let Some(known) = unknown::known(s.mem, v) {
        return of(s, known);
    }
    let example = unknown::example(s.mem, v).filter(|v| text::is_text(*v));
    let example = example.map_or(Value::HOLE, |v| of(s, v));
    let t = unknown::derived(s.mem, &[v], example);
    unknown::always(s.mem, t, Sort::Number);
    t
}

fn part(call: &mut Call<'_, '_>, utc: bool, of: fn(Parts) -> f64) -> Result<Value, Stop> {
    let t = time(call)?;
    let person = &call.interpreter.person;
    Ok(figured(call.mem, &[t], Sort::Number, |_, t| {
        let t = t[0];
        if t.is_nan() {
            return Value::number(t);
        }
        let offset = if utc { 0.0 } else { person.offset(t) };
        Value::number(of(parts(t + offset)))
    }))
}

/// Gives the Date a time value, which is the result.
fn keep(s: &mut Step<'_, '_>, t: Value) -> Next {
    let r = s.object(THIS);
    s.mem.edit(r).set_own_cell(0, t);
    Next::Return(t)
}

fn split(p: Parts) -> [f64; PARTS] {
    let day = [p.year as f64, p.month as f64, p.date as f64];
    let time = [p.hour, p.minute, p.second, p.millisecond].map(|v| v as f64);
    std::array::from_fn(|i| if i < 3 { day[i] } else { time[i - 3] })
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
        let Some(r) = date_of(s.mem, s.frame[THIS]) else {
            return s.type_error(NO_DATE);
        };
        s.set(TIME, s.mem.get(r).own_cell(0));
    }
    let given = s.count().clamp(1, count);
    if stage < given {
        let v = s.argument(stage);
        s.set(OWN + stage, v);
        return number_of(s, OWN + stage, stage as i32 + 1);
    }
    let of: Vec<Value> = std::iter::once(TIME)
        .chain(OWN..OWN + given)
        .map(|cell| s.at(cell))
        .collect();
    let person = &s.interpreter.person;
    let t = figured(s.mem, &of, Sort::Number, |_, given| {
        let (mut t, given) = (given[0], &given[1..]);
        if t.is_nan() {
            if first != YEAR {
                return Value::number(t);
            }
            t = if utc { 0.0 } else { -person.offset(0.0) };
        }
        let offset = if utc { 0.0 } else { person.offset(t) };
        let mut all = split(parts(t + offset));
        all[first..first + given.len()].copy_from_slice(given);
        let t = joined(all);
        Value::number(clip(if utc { t } else { person.utc(t) }))
    });
    // One that the arguments' code has given another time stays with that where there was none before.
    if first != YEAR && s.at(TIME).as_number().is_some_and(f64::is_nan) {
        return Next::Return(t);
    }
    keep(s, t)
}

/// Converts what a constructor or `Date.UTC` is given, from the stage on, and makes a time value of it, in the zone for the former.
fn composed(s: &mut Step<'_, '_>, from: i32) -> Result<Value, Next> {
    let i = (s.stage() - from) as usize;
    let count = s.count().clamp(1, PARTS);
    if i < count {
        let v = s.argument(i);
        s.set(OWN + i, v);
        return Err(number_of(s, OWN + i, s.stage() + 1));
    }
    let of: Vec<Value> = (0..count).map(|i| s.at(OWN + i)).collect();
    let person = &s.interpreter.person;
    Ok(figured(s.mem, &of, Sort::Number, |_, given| {
        let mut all = [f64::NAN, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
        all[..given.len()].copy_from_slice(given);
        all[YEAR] = date::full_year(all[YEAR]);
        let t = joined(all);
        Value::number(clip(if from == 0 { t } else { person.utc(t) }))
    }))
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
            let of = s.mem.get(s.object(A));
            s.give(TIME, of.own_cell(0), 5)
        }
        0 => {
            let given = [s.at(A), Value::int(Hint::Default as i32)];
            s.run(Machine::ToPrimitive, given, A, 1)
        }
        1 => {
            // A date from outside is a text or a number, which are read otherwise.
            if need!(s.ask_sort(s.at(A))).is_none() {
                let v = need!(s.assume(s.at(A), Assumed::Conversion));
                s.set(A, v);
            }
            if unknown::sort(s.mem, s.at(A)) == Some(Sort::Text) {
                let t = parsed(s, s.at(A));
                return s.give(TIME, t, 5);
            }
            number_of(s, A, 2)
        }
        2 => {
            let t = figured(s.mem, &[s.at(A)], Sort::Number, |_, t| {
                Value::number(clip(t[0]))
            });
            s.give(TIME, t, 5)
        }
        5 => s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, NOW, 6),
        6 => {
            let above = s.class_above(NOW);
            let own = [s.at(TIME)];
            let r = s.interpreter.object_of(s.mem, Class::Date, above, &own);
            Next::Return(Value::object(r))
        }
        _ => match composed(s, SEVERAL) {
            Ok(t) => s.give(TIME, t, 5),
            Err(next) => next,
        },
    }
}

/// Writes a time in the zone: ECMAScript §21.4.4.41.4 ToDateString ( tv ).
struct Said<'a>(&'a date::Person);

fn year_of(year: i64) -> String {
    let sign = if year < 0 { "-" } else { "" };
    format!("{sign}{:04}", year.abs())
}

impl Said<'_> {
    fn of<'a>(interpreter: &'a Interpreter<'_>) -> Said<'a> {
        Said(&interpreter.person)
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

/// §21.4.4.36 Date.prototype.toISOString ( ) of a day.
fn in_iso(t: f64) -> String {
    let p = parts(t);
    let year = match p.year {
        year @ 0..=9999 => format!("{year:04}"),
        year if year < 0 => format!("-{:06}", -year),
        year => format!("+{year:06}"),
    };
    format!(
        "{year}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        p.month + 1,
        p.date,
        p.hour,
        p.minute,
        p.second,
        p.millisecond
    )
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
    let of = time(call)?;
    let said = Said::of(call.interpreter);
    Ok(figured(call.mem, &[of], Sort::Text, |mem, t| {
        let text = if t[0].is_nan() {
            "Invalid Date".to_owned()
        } else {
            how(t[0], said)
        };
        text::of_str(mem, &text)
    }))
}

/// ECMA-402 §20.4 Properties of the Date Prototype Object.
fn in_locale(s: &mut Step<'_, '_>, service: Service) -> Next {
    let Some(r) = date_of(s.mem, s.frame[THIS]) else {
        return s.type_error(NO_DATE);
    };
    let t = s.mem.get(r).own_cell(0);
    intl::date::to_locale_text(s, service, t)
}
