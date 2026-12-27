//! Temporal (tc39.es/proposal-temporal): the objects and their methods. What these compute is `renderer_temporal`'s, and what they make of their
//! arguments before that is `take`'s.

mod dates;
mod durations;
mod getters;
mod instants;
mod now;
mod state;
mod take;
mod times;
mod zoned;

pub use now::of_date;
pub use state::{Is, Kind, kind_of, receiver};
pub use take::{Take, take};

use crate::builtins::{ConstantOf, Native, steps, tag};
use crate::machine::native::{CALLEE, NEW_TARGET, OWN, THIS};
use crate::machine::{Machine, Next, Step};
use crate::object::{ObjectValue, Row};
use crate::realm::Intrinsic::{self, *};
use crate::store::Name;
use crate::text;
use renderer_heap::{List, Value};

use renderer_temporal::relative::Settings;
use renderer_temporal::round::{RoundingMode, Unit};
use renderer_temporal::text::{Precision, Show};
use renderer_temporal::{Result, Wrong};
use take::AUTO;

/// The cells of a method: the `Row` of what its arguments are made to be, and the one that is made now.
const GOT: usize = OWN;
const NOW: usize = OWN + 1;
const CELLS: u8 = 2;

/// What a method gives.
enum Answer {
    Is(Is),
    Value(Value),
    Text(String),
    Number(f64),
    Truth(bool),
}

impl From<Is> for Answer {
    fn from(of: Is) -> Answer {
        Answer::Is(of)
    }
}

const fn method(
    kind: Kind,
    name: &'static str,
    length: u8,
    run: fn(&mut Step<'_, '_>) -> Next,
) -> Native {
    steps(prototype(kind), name, length, CELLS, run)
}

const fn function(
    kind: Kind,
    name: &'static str,
    length: u8,
    run: fn(&mut Step<'_, '_>) -> Next,
) -> Native {
    steps(constructor(kind), name, length, CELLS, run)
}

const fn class(
    kind: Kind,
    name: &'static str,
    length: u8,
    run: fn(&mut Step<'_, '_>) -> Next,
) -> Native {
    steps(Temporal, name, length, CELLS, run).constructor(constructor(kind), prototype(kind))
}

const fn prototype(kind: Kind) -> Intrinsic {
    kind.prototype()
}

const fn constructor(kind: Kind) -> Intrinsic {
    kind.constructor()
}

pub fn natives() -> Vec<Native> {
    let of = [
        instants::NATIVES,
        dates::DATES,
        times::NATIVES,
        dates::DATE_TIMES,
        zoned::NATIVES,
        durations::NATIVES,
        dates::YEAR_MONTHS,
        dates::MONTH_DAYS,
        now::NATIVES,
    ];
    let mut all = of.concat();
    all.extend(getters::natives());
    all
}

pub const CONSTANTS: &[ConstantOf] = &[
    (
        Global,
        "Temporal",
        crate::builtins::Constant::Object(Temporal),
        crate::store::HIDDEN,
    ),
    (
        Temporal,
        "Now",
        crate::builtins::Constant::Object(TemporalNow),
        crate::store::HIDDEN,
    ),
    tag(Temporal, "Temporal"),
    tag(TemporalNow, "Temporal.Now"),
    tag(TemporalInstantPrototype, "Temporal.Instant"),
    tag(TemporalDatePrototype, "Temporal.PlainDate"),
    tag(TemporalTimePrototype, "Temporal.PlainTime"),
    tag(TemporalDateTimePrototype, "Temporal.PlainDateTime"),
    tag(TemporalZonedDateTimePrototype, "Temporal.ZonedDateTime"),
    tag(TemporalDurationPrototype, "Temporal.Duration"),
    tag(TemporalYearMonthPrototype, "Temporal.PlainYearMonth"),
    tag(TemporalMonthDayPrototype, "Temporal.PlainMonthDay"),
];

fn wrong(s: &mut Step<'_, '_>, wrong: Wrong) -> Next {
    Next::Throw(s.interpreter.wrong(s.mem, wrong))
}

fn answered(s: &mut Step<'_, '_>, answer: Answer) -> Value {
    match answer {
        Answer::Is(of) => of.object(s.interpreter, s.mem),
        Answer::Value(v) => v,
        Answer::Text(of) => text::of_str(s.mem, &of),
        Answer::Number(of) => Value::number(of),
        Answer::Truth(of) => Value::boolean(of),
    }
}

/// Makes of each argument what its `Take` says, one after the other, and then the answer.
fn go(
    s: &mut Step<'_, '_>,
    this: Option<&Is>,
    takes: &[Take],
    make: impl FnOnce(&mut Step<'_, '_>, &[Value]) -> Result<Answer>,
) -> Next {
    if s.stage() == 0 {
        let cells = List::default().extend(s.mem, vec![Value::UNDEFINED; takes.len()]);
        let row = Row::of(s.mem, cells);
        s.set(GOT, Row::value(row));
        s.enter(1);
    }
    let at = s.stage() as usize - 1;
    let cells = *s.mem.get(s.row(GOT)).cells;
    if let Some(before) = at.checked_sub(1) {
        cells.set(s.mem, before as u32, s.frame[NOW]);
    }
    let Some(take) = takes.get(at) else {
        s.work.charge(1);
        let got: Vec<Value> = cells.iter(s.mem).collect();
        return match make(s, &got) {
            Ok(answer) => {
                let v = answered(s, answer);
                Next::Return(v)
            }
            Err(of) => wrong(s, of),
        };
    };
    let calendar = match this {
        Some(
            Is::Date(_, of)
            | Is::DateTime(_, of)
            | Is::Zoned(_, _, of)
            | Is::YearMonth(_, of)
            | Is::MonthDay(_, of),
        ) => *of as i32,
        _ => 0,
    };
    let given = [s.argument(at), take.value(), Value::int(calendar)];
    s.run(Machine::TakeTemporal, given, NOW, at as i32 + 2)
}

/// A method of the class: `go` for the instance that it is called on.
fn on(
    s: &mut Step<'_, '_>,
    kind: Kind,
    member: &str,
    takes: &[Take],
    make: impl FnOnce(&mut Step<'_, '_>, Is, &[Value]) -> Result<Answer>,
) -> Next {
    let this = s.at(THIS);
    let Some(of) = s.instance(this).filter(|of| of.kind() == kind) else {
        let shown = s.show(this);
        return s.type_error(&receiver(&shown, kind, member));
    };
    go(s, Some(&of.clone()), takes, |s, got| make(s, of, got))
}

/// A constructor: `go`, and then the prototype of new.target for the object.
fn construct(
    s: &mut Step<'_, '_>,
    kind: Kind,
    takes: &[Take],
    make: impl FnOnce(&mut Step<'_, '_>, &[Value]) -> Result<Is>,
) -> Next {
    /// Behind the stages of `go`.
    const ABOVE: i32 = 100;
    if s.stage() == ABOVE {
        let above = s.class_above(NOW);
        let made = s.object(GOT);
        s.mem.edit(made).prototype = above;
        return Next::Return(Value::object(made));
    }
    let new_target = s.at(NEW_TARGET);
    if new_target == Value::UNDEFINED {
        let name = kind.name();
        return s.type_error(&format!("Constructor {name} requires 'new'"));
    }
    match go(s, None, takes, |s, got| make(s, got).map(Answer::Is)) {
        Next::Return(made) if new_target != s.at(CALLEE) => {
            debug_assert!(made.as_object().is_some(), "a constructor makes an object");
            s.set(GOT, made);
            s.get_name(new_target, Name::PROTOTYPE, NOW, ABOVE)
        }
        next => next,
    }
}

/// An option that is a unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum UnitOption {
    Unset,
    Auto,
    Is(Unit),
}

fn unit(v: Value) -> UnitOption {
    match v.as_int().map(i64::from) {
        None => UnitOption::Unset,
        Some(AUTO) => UnitOption::Auto,
        Some(of) => UnitOption::Is(Unit::ALL[of as usize]),
    }
}

fn mode(v: Value) -> RoundingMode {
    let of = v.as_int().expect("the number of a rounding mode");
    RoundingMode::of(RoundingMode::NAMES[of as usize]).expect("one of them")
}

fn whole(v: Value) -> i64 {
    v.as_number().expect("a whole number") as i64
}

fn digits(v: Value) -> Option<u8> {
    v.as_int().map(|of| of as u8)
}

const SMALLEST: &str = "The unit is none that is allowed here";

/// §13.18 ValidateTemporalUnitValue ( value, unitGroup [ , extraValues ] ): whether units of dates and of times are allowed.
fn validated(of: UnitOption, (dates, times): (bool, bool)) -> Result<Option<Unit>> {
    match of {
        UnitOption::Unset => Ok(None),
        UnitOption::Is(unit) if if unit.is_date() { dates } else { times } => Ok(Some(unit)),
        _ => Err(Wrong::Range(SMALLEST)),
    }
}

/// §13.14 ValidateTemporalRoundingIncrement ( increment, dividend, inclusive ).
fn divides(increment: i64, dividend: i64, is_inclusive: bool) -> Result<()> {
    let most = if is_inclusive { dividend } else { dividend - 1 };
    if increment <= most && dividend % increment == 0 {
        return Ok(());
    }
    Err(Wrong::Range("The rounding increment is none of the unit"))
}

/// What §13.43 GetDifferenceSettings has of a class: whether units of dates and of times are allowed, the smallest one that is, and the
/// default of both.
struct Group {
    dates: bool,
    times: bool,
    last: Unit,
    smallest: Unit,
    largest: Unit,
}

/// §13.43 GetDifferenceSettings of what `Reads::Difference` read, and whether the difference is the other way round.
fn settings(got: Value, s: &Step<'_, '_>, group: &Group, is_since: bool) -> Result<Settings> {
    let got: Vec<Value> = s.mem.get(Row::at(got)).cells.iter(s.mem).collect();
    let units = (group.dates, group.times);
    let largest = match unit(got[0]) {
        UnitOption::Auto => None,
        of => validated(of, units)?,
    };
    let is_allowed =
        |unit: Option<Unit>| unit.is_none_or(|unit| !group.dates || unit <= group.last);
    let smallest = if is_allowed(largest) {
        validated(unit(got[3]), units)?
    } else {
        return Err(Wrong::Range(SMALLEST));
    };
    if !is_allowed(smallest) {
        return Err(Wrong::Range(SMALLEST));
    }
    let smallest = smallest.unwrap_or(group.smallest);
    let largest = largest.unwrap_or(group.largest.min(smallest));
    if largest > smallest {
        return Err(Wrong::Range(
            "The largest unit is smaller than the smallest one",
        ));
    }
    let increment = whole(got[1]);
    if let Some(most) = smallest.most() {
        divides(increment, most, false)?;
    }
    let mode = mode(got[2]);
    Ok(Settings {
        largest,
        smallest,
        increment,
        mode: if is_since { mode.negated() } else { mode },
    })
}

/// The unit, the increment and the mode of what `Reads::Round` read, for a time of the day or a day.
fn rounding(s: &Step<'_, '_>, got: Value, with_day: bool) -> Result<(Unit, i64, RoundingMode)> {
    let got: Vec<Value> = s.mem.get(Row::at(got)).cells.iter(s.mem).collect();
    let increment = whole(got[0]);
    let unit = match unit(got[2]) {
        UnitOption::Is(Unit::Day) if with_day => Unit::Day,
        of => validated(of, (false, true))?.expect("it has to be given"),
    };
    match unit.most() {
        Some(most) => divides(increment, most, false)?,
        None => divides(increment, 1, true)?,
    }
    Ok((unit, increment, mode(got[1])))
}

/// The digits and the unit that `Reads::Time` and its like read, as §13.16 ToSecondsStringPrecisionRecord has them.
fn precision(digits_: Value, smallest: Value) -> Result<(Precision, Unit, i64)> {
    let smallest = validated(unit(smallest), (false, true))?;
    if smallest == Some(Unit::Hour) {
        return Err(Wrong::Range(SMALLEST));
    }
    Ok(Precision::of(smallest, digits(digits_)))
}

fn show(v: Value) -> Show {
    match v.as_int() {
        Some(1) => Show::Always,
        Some(2) => Show::Never,
        Some(3) => Show::Critical,
        _ => Show::Auto,
    }
}

/// The values that were read of options.
fn read(s: &Step<'_, '_>, got: Value) -> Vec<Value> {
    s.mem.get(Row::at(got)).cells.iter(s.mem).collect()
}

/// `valueOf`, which gives nothing: a comparison with `<` would be one of texts.
fn value_of(s: &mut Step<'_, '_>, kind: Kind) -> Next {
    let name = kind.name();
    s.type_error(&format!(
        "Do not use {name}.prototype.valueOf; use {name}.prototype.compare for comparison."
    ))
}

/// Milliseconds since 1970, of nanoseconds.
pub fn milliseconds(epoch: i128) -> f64 {
    epoch.div_euclid(1_000_000) as f64
}
