//! What a page asks of a text from outside with the native functions of a text: each is a cut of it, a place in it, or a
//! question about one of the two, so that every text answers it by what it holds.

use crate::assumed::Assumed;
use crate::builtins::map::among_numbers;
use crate::codes;
use crate::convert::{Unary, integer};
use crate::keys::TEXTS;
use crate::machine::{A, B, C, D, E, Early, Machine, Next, OWN, Operands, Step, operands};
use crate::measure::{self, Negative};
use crate::need;
use crate::object::{Class, ObjectValue, Row};
use crate::operate;
use crate::pattern;
use crate::property::{Got, Key, array_elements, elements};
use crate::realm::Intrinsic;
use crate::spot::{self, Sort, Spot};
use crate::store::{ENUMERABLE, Name, Store};
use crate::text;
use crate::unknown::{self, Made, Question, as_unknown, example, known};
use renderer_content::code::Compare;
use renderer_heap::{List, Mem, Value};

/// What a native function of this name comes to where its text is an unknown whose example is a text. `None` where nothing
/// here says it, and its result says no more than that it was made of these values.
pub enum Read {
    Now(Value),
    Run(Machine, Operands),
}

pub fn read(store: &Store, mem: &mut Mem, name: Name, given: &[Value]) -> Option<Read> {
    let this = given[0];
    example(mem, this).filter(|v| text::is_text(*v))?;
    let argument = |i: usize| given.get(i).copied().filter(|v| *v != Value::UNDEFINED);
    let sought = |mem: &Mem| {
        argument(1)
            .and_then(|v| known(mem, v))
            .filter(|v| text::is_text(*v))
    };
    let whole = Value::double(f64::INFINITY);
    let zero = Value::int(0);
    // A number as `ToIntegerOrInfinity` makes it, where it is known.
    let known_at = |mem: &Mem, i: usize| match argument(i) {
        None => Some(0.0),
        Some(v) => operate::number(store, mem, known(mem, v)?)
            .ok()
            .map(integer),
    };
    match name {
        Name::SLICE => {
            let (from, to) = (argument(1).unwrap_or(zero), argument(2).unwrap_or(whole));
            Some(run_slice(this, from, to, Negative::FromEnd))
        }
        Name::SUBSTRING => {
            let (from, to) = (argument(1).unwrap_or(zero), argument(2).unwrap_or(whole));
            Some(run_slice(this, from, to, Negative::Zero))
        }
        // ECMAScript §B.2.2.1 String.prototype.substr ( start, length ).
        //
        // Residual: of a start that is a place in the text only its rest is cut in a way that holds for every text. The diff
        // that asks on which side of the start the place is, as `slice` does, says the end too; until then a path behind such
        // a cut is one whose answer was given.
        Name::SUBSTR => match (argument(1), argument(2)) {
            (from, None) => Some(run_slice(
                this,
                from.unwrap_or(zero),
                whole,
                Negative::FromEnd,
            )),
            (_, Some(count)) => {
                let from = known_at(mem, 1)?;
                if from == 0.0 {
                    return Some(run_slice(this, zero, count, Negative::Zero));
                }
                let to = from + known_at(mem, 2)?.max(0.0);
                let [first, last] = [from, to].map(Value::number);
                match from < 0.0 {
                    false => Some(run_slice(this, first, last, Negative::Zero)),
                    true if to >= 0.0 => Some(run_slice(this, first, whole, Negative::FromEnd)),
                    true => Some(Read::Run(Machine::Substr, operands([this, first, last]))),
                }
            }
        },
        // §22.1.3.2 String.prototype.charAt ( pos ): the units from there to the next place, of which there are none before
        // the start and behind the end.
        Name::CHAR_AT => {
            let from = argument(1).unwrap_or(zero);
            let to = match known_at(mem, 1) {
                Some(at) => Value::number(at + 1.0),
                None => behind_unit(mem, from)?,
            };
            Some(run_slice(this, from, to, Negative::Zero))
        }
        Name::CHAR_CODE_AT | Name::CODE_POINT_AT => {
            let at = match known_at(mem, 1) {
                Some(at) => Value::number(at),
                None => argument(1).filter(|at| example_number(mem, *at).is_some())?,
            };
            let is_character = Value::boolean(name == Name::CODE_POINT_AT);
            Some(Read::Run(
                Machine::CodeOf,
                operands([this, at, is_character]),
            ))
        }
        // §22.1.3.1 String.prototype.at ( index ).
        Name::AT => {
            let at = known_at(mem, 1).filter(|at| at.is_finite())?;
            Some(Read::Run(
                Machine::UnitOf,
                operands([this, Value::number(at)]),
            ))
        }
        // ECMAScript §22.1.3.9 String.prototype.indexOf ( searchString, position ).
        Name::INDEX_OF if argument(2).is_none() => {
            Some(Read::Now(first(store, mem, this, sought(mem)?)))
        }
        // §22.1.3.8 String.prototype.includes: it stands somewhere.
        Name::INCLUDES if argument(2).is_none() => {
            let place = first(store, mem, this, sought(mem)?);
            let there = Question::Compare(Compare::GreaterEqual, place, Value::int(0));
            Some(Read::Now(unknown::answer(store, mem, there, false)))
        }
        // §22.1.3.24 String.prototype.startsWith: the units there are the text.
        Name::STARTS_WITH if argument(2).is_none() => {
            let sought = sought(mem)?;
            let to = Value::number(text::len(store, mem, sought).into());
            Some(Read::Now(is_cut(
                store,
                mem,
                this,
                [Value::int(0), to],
                sought,
            )))
        }
        // §22.1.3.7 String.prototype.endsWith.
        Name::ENDS_WITH if argument(2).is_none() => {
            let sought = sought(mem)?;
            let from = match text::len(store, mem, sought) {
                0 => return Some(Read::Now(Value::TRUE)),
                units => Value::number(-f64::from(units)),
            };
            Some(Read::Now(is_cut(store, mem, this, [from, whole], sought)))
        }
        // §22.1.3.19 String.prototype.replace ( searchValue, replaceValue ), where the second is a text that names nothing of the first.
        Name::REPLACE_TEXT => {
            let (sought, with) = (sought(mem)?, argument(2)?);
            let units = example(mem, with).filter(|v| text::is_text(*v))?;
            let is_plain = !text::units(store, mem, units).contains(&u16::from(b'$'));
            let is_plain = is_plain && text::len(store, mem, sought) > 0;
            is_plain.then(|| Read::Run(Machine::Replaced, operands([this, sought, with])))
        }
        // §22.1.3.23 String.prototype.split ( separator, limit ).
        Name::SPLIT => {
            let separator = sought(mem)?;
            // Step 7: ToUint32 of the limit.
            let limit = match argument(2) {
                None => Value::HOLE,
                Some(_) => Value::number(known_at(mem, 2)?.rem_euclid(4_294_967_296.0)),
            };
            let given = [this, separator, Value::HOLE, Value::HOLE, limit];
            Some(Read::Run(Machine::Split, given))
        }
        _ => None,
    }
}

fn example_number(mem: &Mem, v: Value) -> Option<f64> {
    example(mem, v).and_then(Value::as_number)
}

/// The place behind the unit at a place that is not known.
fn behind_unit(mem: &mut Mem, at: Value) -> Option<Value> {
    let example = integer(example_number(mem, at)?);
    let to = unknown::derived(mem, &[at], Value::number(example + 1.0));
    measure::added(mem, to, at, 1);
    Some(to)
}

fn run_slice(of: Value, from: Value, to: Value, negative: Negative) -> Read {
    let zero = Value::boolean(negative == Negative::Zero);
    Read::Run(Machine::Slice, operands([of, from, to, zero]))
}

/// The first place of a known text in an unknown's.
///
/// Residual: it is looked for in one go, as `measure::cut` does; the diff that gives that a machine gives it to this.
fn first(store: &Store, mem: &mut Mem, of: Value, sought: Value) -> Value {
    let units = |v| text::whole(store, mem, v).units().collect::<Vec<u16>>();
    let (whole, part) = (example(mem, of).map_or(Vec::new(), units), units(sought));
    let last = whole.len().checked_sub(part.len());
    let at = last.and_then(|last| (0..=last).find(|at| whole[*at..].starts_with(&part)));
    let at = at.map_or(Value::int(-1), |at| Value::number(at as f64));
    if known(mem, of).is_some() {
        return at;
    }
    let v = unknown::derived(mem, &[of], at);
    measure::measure(mem, v, of, Some(sought));
    v
}

fn is_cut(store: &Store, mem: &mut Mem, of: Value, places: [Value; 2], sought: Value) -> Value {
    let cut = measure::cut(store, mem, of, places, Negative::FromEnd);
    let same = Question::Compare(Compare::StrictEqual, cut, sought);
    unknown::answer(store, mem, same, false)
}

/// ECMAScript §22.1.3.4 String.prototype.concat ( ...args ), which is what a template comes to in older code: each value that is an unknown is asked for
/// its text, as a template asks it.
pub(crate) fn concat(step: &mut Step<'_, '_>) -> Next {
    const AT: usize = OWN;
    const ONE: usize = OWN + 1;
    match step.stage() {
        0 => step.give(AT, Value::int(0), 4),
        4 => step.text_of(A, 1),
        1 => {
            let at = step.number(AT);
            let all = *step.mem.get(step.row(B)).cells;
            let Some(next) = all.get(step.mem, at as u32) else {
                return Next::Return(step.at(A));
            };
            step.set_number(AT, at + 1.0);
            step.give(ONE, next, 2)
        }
        2 => step.text_of(ONE, 3),
        _ => {
            let both = need!(step.join(step.frame[A], step.frame[ONE]));
            step.give(A, both, 1)
        }
    }
}

/// `replace` of a known text in an unknown's by another: the path is asked whether it stands there, and then what is before and behind the first
/// place where it does is cut as `slice` does it.
pub(crate) fn replaced(step: &mut Step<'_, '_>) -> Next {
    const PLACE: usize = OWN;
    const BEFORE: usize = OWN + 1;
    const BEHIND: usize = OWN + 2;
    let store = step.interpreter.store;
    let [of, sought, with] = [step.at(A), step.at(B), step.at(C)];
    let zero = Value::int(0);
    match step.stage() {
        0 => {
            let place = first(store, step.mem, of, sought);
            step.give(PLACE, place, 1)
        }
        1 => {
            let place = step.at(PLACE);
            let is_there = Question::Compare(Compare::GreaterEqual, place, zero);
            if !need!(step.ask_whether(is_there)) {
                return Next::Return(of);
            }
            match example_number(step.mem, place) {
                // Where nothing lies before it, no text has a place there: what stands there is what was sought.
                Some(0.0) => step.give(BEFORE, Value::name(Name::EMPTY.0), 2),
                Some(at) if at > 0.0 => {
                    let given = [of, zero, place, Value::TRUE];
                    step.run(Machine::Slice, given, BEFORE, 2)
                }
                _ => {
                    let all = [of, with];
                    Next::Return(unknown::without_example(store, step.mem, &all, Sort::Text))
                }
            }
        }
        2 => {
            let place = step.at(PLACE);
            let at = example_number(step.mem, place).expect("just seen");
            let count = text::len(store, step.mem, sought);
            let to = unknown::derived(step.mem, &[place], Value::number(at + f64::from(count)));
            measure::added(step.mem, to, place, count as i32);
            let whole = Value::double(f64::INFINITY);
            step.run(Machine::Slice, [of, to, whole, Value::TRUE], BEHIND, 3)
        }
        _ => {
            let before = need!(step.join(step.frame[BEFORE], with));
            Next::Return(need!(step.join(before, step.frame[BEHIND])))
        }
    }
}

/// `slice` or `substring` of an unknown's text: the path is asked on which side of the start each place is, then it is cut.
pub(crate) fn slice(step: &mut Step<'_, '_>) -> Next {
    let store = step.interpreter.store;
    let [of, from, to] = [step.at(A), step.at(B), step.at(C)];
    let negative = match step.at(D) == Value::TRUE {
        true => Negative::Zero,
        false => Negative::FromEnd,
    };
    let asks = [from, to]
        .into_iter()
        .find_map(|v| measure::before_cut(store, step.mem, of, v))
        .or_else(|| match negative {
            Negative::Zero => measure::before_order(store, step.mem, of, [from, to]),
            Negative::FromEnd => None,
        });
    match asks {
        Some(question) => Next::Ask(question),
        None => Next::Return(measure::cut(store, step.mem, of, [from, to], negative)),
    }
}

/// `substr` of an unknown's text from a place counted from the end to another, both negative: a text that is not so long begins
/// before it.
pub(crate) fn substr(step: &mut Step<'_, '_>) -> Next {
    let store = step.interpreter.store;
    let [of, from, to] = [step.at(A), step.at(B), step.at(C)];
    let number = |v: Value| v.as_number().expect("a place is a number");
    let long = is_as_long(step, D, -number(from));
    let places = match unknown::fixed(store, step.mem, long) {
        None => return Next::Ask(long),
        Some(true) => [from, to],
        Some(false) => [Value::int(0), Value::number(number(to) - number(from))],
    };
    Next::Return(measure::cut(store, step.mem, of, places, Negative::FromEnd))
}

/// Whether the text in the first cell has so many units. Its length stays in `cell`.
fn is_as_long(step: &mut Step<'_, '_>, cell: usize, least: f64) -> Question {
    let of = step.at(A);
    if step.at(cell) == Value::HOLE {
        let length = measure::length(step.interpreter.store, step.mem, of);
        step.set(cell, length);
    }
    Question::Compare(Compare::GreaterEqual, step.at(cell), Value::number(least))
}

/// The unit of an unknown's text at a known place, counted from the end where that is negative, or `undefined` where the path
/// says that the text is not so long. The operands are the text, the place, and the text's length once it was read.
pub(crate) fn unit(step: &mut Step<'_, '_>) -> Next {
    let store = step.interpreter.store;
    let [of, at] = [step.at(A), step.at(B)];
    let place = at.as_number().expect("a place is a number");
    let long = is_as_long(step, C, if place < 0.0 { -place } else { place + 1.0 });
    match unknown::fixed(store, step.mem, long) {
        None => Next::Ask(long),
        Some(false) => Next::Return(Value::UNDEFINED),
        Some(true) => {
            let to = match place == -1.0 {
                true => f64::INFINITY,
                false => place + 1.0,
            };
            let places = [at, Value::number(to)];
            Next::Return(measure::cut(store, step.mem, of, places, Negative::FromEnd))
        }
    }
}

/// ECMAScript §22.1.3.3 String.prototype.charCodeAt ( pos ) and §22.1.3.4 String.prototype.codePointAt ( pos ) of an unknown's text:
/// the code of the unit there, where the path says that the text is so long.
///
/// Residual: a character of two units is an unknown of which nothing more is known. The diff that has codes of characters beside
/// those of units says what a comparison asks of both; until then such a question is asked of the text at hand alone.
pub(crate) fn code(step: &mut Step<'_, '_>) -> Next {
    const NEXT: usize = OWN + 1;
    let (of, at) = (step.at(A), step.at(B));
    let (is_character, known_at) = (step.at(C) == Value::TRUE, at.as_number());
    let none = match is_character {
        true => Value::UNDEFINED,
        false => Value::double(f64::NAN),
    };
    let store = step.interpreter.store;
    match (step.stage(), known_at) {
        (0, Some(at)) if at < 0.0 || at.is_infinite() => return Next::Return(none),
        (0, Some(at)) => return step.run(Machine::UnitOf, [of, Value::number(at)], OWN, 1),
        (0, None) => {
            let to = behind_unit(step.mem, at).expect("a place with a number at hand");
            return step.run(Machine::Slice, [of, at, to, Value::TRUE], OWN, 1);
        }
        _ => {}
    }
    let unit = step.at(OWN);
    if step.stage() == 1 {
        if unit == Value::UNDEFINED || !need!(step.ask_whether(Question::Truth(unit))) {
            return Next::Return(none);
        }
        let leads = Question::Match(pattern::ready(store, "^[\\ud800-\\udbff]", ""), unit, 0);
        if !is_character || !need!(step.ask_whether(leads)) {
            return Next::Return(codes::of_unit(store, step.mem, unit));
        }
        let Some(at) = known_at else {
            return Next::Return(unknown::without_example(
                store,
                step.mem,
                &[unit],
                Sort::Number,
            ));
        };
        return step.run(Machine::UnitOf, [of, Value::number(at + 1.0)], NEXT, 2);
    }
    let next = step.at(NEXT);
    let trails = Question::Match(pattern::ready(store, "^[\\udc00-\\udfff]", ""), next, 0);
    if next == Value::UNDEFINED || !need!(step.ask_whether(trails)) {
        return Next::Return(codes::of_unit(store, step.mem, unit));
    }
    Next::Return(unknown::without_example(
        store,
        step.mem,
        &[unit, next],
        Sort::Number,
    ))
}

/// What stands before the first `separator`, a text that is known, in `left`, and what behind it; `None` if the path has none there.
/// It is asked of the path, and `cell`, a hole at first, holds the place meanwhile.
pub fn parted(
    step: &mut Step<'_, '_>,
    left: Value,
    separator: Value,
    cell: usize,
) -> Early<Option<[Value; 2]>> {
    let Some((before, place)) = up_to(step, left, separator, cell)? else {
        return Ok(None);
    };
    let at = example(step.mem, place).and_then(Value::as_number);
    let units = text::len(step.interpreter.store, step.mem, separator);
    let mut behind = Value::number(at.expect("a place has its number") + f64::from(units));
    if known(step.mem, place).is_none() {
        behind = unknown::derived(step.mem, &[place], behind);
        measure::added(step.mem, behind, place, units as i32);
    }
    Ok(Some([before, from(step, left, behind)]))
}

/// The same, where the separator goes with what is behind it.
pub fn parted_before(
    step: &mut Step<'_, '_>,
    left: Value,
    separator: Value,
    cell: usize,
) -> Early<Option<[Value; 2]>> {
    let parts = up_to(step, left, separator, cell)?;
    Ok(parts.map(|(before, place)| [before, from(step, left, place)]))
}

/// What a text holds from a place on.
fn from(step: &mut Step<'_, '_>, left: Value, place: Value) -> Value {
    let places = [place, Value::double(f64::INFINITY)];
    let store = step.interpreter.store;
    measure::cut(store, step.mem, left, places, Negative::FromEnd)
}

/// What stands before the first `separator`, and its place.
fn up_to(
    step: &mut Step<'_, '_>,
    left: Value,
    separator: Value,
    cell: usize,
) -> Early<Option<(Value, Value)>> {
    let store = step.interpreter.store;
    if step.at(cell) == Value::HOLE {
        let place = first(store, step.mem, left, separator);
        step.set(cell, place);
        step.work.charge(1);
    }
    let place = step.at(cell);
    let there = Question::Compare(Compare::GreaterEqual, place, Value::int(0));
    let asks = measure::before_cut(store, step.mem, left, place);
    if let Some(question) = asks {
        return Err(Next::Ask(question));
    }
    step.set(cell, Value::HOLE);
    if unknown::fixed(store, step.mem, there) != Some(true) {
        return Ok(None);
    }
    let places = [Value::int(0), place];
    let before = measure::cut(store, step.mem, left, places, Negative::FromEnd);
    Ok(Some((before, place)))
}

/// `split` of an unknown's text at a known one: whether that stands once more in what is left is asked of the path before each piece, and at
/// an empty one whether there is another unit. The operands are what is left, the separator, its place there once that is known, the array
/// and the limit or a hole.
///
/// A text may hold any number of pieces, so the paths have no end: the scheduler ranks them.
pub(crate) fn split(step: &mut Step<'_, '_>) -> Next {
    if step.at(D) == Value::HOLE {
        let array = step.array(List::default());
        step.set(D, array);
    }
    let array = step.object(D);
    let [left, separator] = [step.at(A), step.at(B)];
    let count = step.mem.get(array_elements(step.mem.get(array))).length;
    if step.at(E) != Value::HOLE && step.number(E) <= f64::from(count) {
        return Next::Return(Value::object(array));
    }
    if text::len(step.interpreter.store, step.mem, separator) == 0 {
        if step.stage() == 0 {
            let given = [left, Value::number(f64::from(count))];
            return step.run(Machine::UnitOf, given, OWN, 1);
        }
        let unit = step.at(OWN);
        if unit == Value::UNDEFINED {
            return Next::Return(Value::object(array));
        }
        step.interpreter.push(step.mem, array, unit);
        return step.to(0);
    }
    match need!(parted(step, left, separator, C)) {
        Some([piece, left]) => {
            step.interpreter.push(step.mem, array, piece);
            step.set(A, left);
            Next::More
        }
        None => {
            step.interpreter.push(step.mem, array, left);
            Next::Return(Value::object(array))
        }
    }
}

/// Which of the texts `names` an unknown text is on this path, or none of them. Some of those may be unknown themselves.
pub(crate) fn among(step: &mut Step<'_, '_>, v: Value, names: &[Value]) -> Early<Option<Value>> {
    let store = step.interpreter.store;
    if let Some(number) = unknown::number_of(step.mem, v).filter(|_| known(step.mem, v).is_none()) {
        return among_said(step, (v, number), names);
    }
    let (open, names): (Vec<Value>, Vec<Value>) =
        names.iter().partition(|name| as_unknown(**name).is_some());
    for name in open {
        if name == v || step.ask_whether(Question::Compare(Compare::StrictEqual, v, name))? {
            return Ok(Some(name));
        }
    }
    let names: Vec<Name> = names.iter().map(|v| name(store, step.mem, *v)).collect();
    for block in blocks(&names) {
        let mut asked = block;
        let mut is_there = asks_for(step, v, asked)?;
        // Half of what is left at a time, whatever the text at hand is: a path that another text leads here is asked the same.
        while known(step.mem, v).is_none() && is_there && asked.len() > 1 {
            let (low, high) = asked.split_at(asked.len().div_ceil(2));
            asked = if asks_for(step, v, low)? { low } else { high };
            is_there = asked.len() > 1 || asks_for(step, v, asked)?;
        }
        if let Some(known) = known(step.mem, v) {
            return Ok(Some(known));
        }
    }
    Ok(None)
}

/// Whether an unknown text is one of these on this path.
pub(crate) fn is_one_of(step: &mut Step<'_, '_>, v: Value, all: &[Value]) -> Early<bool> {
    let store = step.interpreter.store;
    let names: Vec<Name> = all.iter().map(|v| name(store, step.mem, *v)).collect();
    for block in blocks(&names) {
        if asks_for(step, v, block)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn name(store: &Store, mem: &Mem, v: Value) -> Name {
    let whole = || text::name(store, mem, v);
    v.as_name().map_or_else(whole, Name)
}

/// The texts that one question is about: of many a power of two, so that a table that grows leaves most of the questions as they were,
/// with their patterns and the answers that the path has.
fn blocks(names: &[Name]) -> impl Iterator<Item = &[Name]> {
    const FEW: usize = 64;
    let mut left = names;
    std::iter::from_fn(move || {
        let count = match left.len() {
            0 => return None,
            few @ ..=FEW => few,
            many => 1 << many.ilog2(),
        };
        let (block, rest) = left.split_at(count);
        left = rest;
        Some(block)
    })
}

fn asks_for(step: &mut Step<'_, '_>, v: Value, names: &[Name]) -> Early<bool> {
    step.work.charge(names.len() as u64);
    step.ask_whether(match names {
        [name] => Question::Compare(Compare::StrictEqual, v, Value::name(name.0)),
        names => Question::Match(pattern::one_of(step.interpreter.store, names), v, 0),
    })
}

/// The same of the text of an unknown number: which of the numbers that the texts say.
fn among_said(
    step: &mut Step<'_, '_>,
    (text, number): (Value, Value),
    names: &[Value],
) -> Early<Option<Value>> {
    let store = step.interpreter.store;
    let mut numbers = Vec::new();
    for name in names {
        if as_unknown(*name).is_none() {
            numbers.extend(unknown::canonical(store, step.mem, *name));
        } else if step.ask_whether(Question::Compare(Compare::StrictEqual, text, *name))? {
            return Ok(Some(*name));
        }
    }
    step.work.charge(names.len() as u64);
    let found = among_numbers(step, number, numbers)?;
    let found = found.map(|v| operate::text_of(step.mem, v));
    Ok(found.map(|text| text.expect("a number has a text")))
}

/// `object[key]` where the key is an unknown text, as pages look up a route or an action: whether the object, or one above it, has
/// such a property is asked of the path, and only then which one it is. An unknown number is asked for among the elements. The object and the
/// key, and then the cells of `named`.
pub(crate) fn member(step: &mut Step<'_, '_>) -> Next {
    let (from, key) = (step.at(A), step.at(B));
    // The path may know by now which one it is.
    if step.stage() == 0
        && let Some(v) = known(step.mem, key)
    {
        return Next::Become(Machine::GetValue, operands([from, v]));
    }
    if step.stage() == 0 && spot::of(step.mem, key).is_some() {
        let sort = need!(step.ask_sort(key));
        let is_named = matches!(sort, Some(Sort::Text | Sort::Number));
        if !is_named {
            let v = known(step.mem, key).or_else(|| unknown::of_sort(step.mem, key));
            return match v {
                Some(v) => Next::Become(Machine::GetValue, operands([from, v])),
                None => Next::Return(step.interpreter.item_by_example(step.mem, from, key)),
            };
        }
    }
    let is_number = unknown::sort(step.mem, key) == Some(Sort::Number);
    if step.stage() == 0
        && (is_number || example(step.mem, key).is_some_and(|v| v.as_number().is_some()))
    {
        let sort = need!(step.ask_sort(key));
        let elements = from.as_object().and_then(|r| elements(step.mem, r));
        let elements = elements.filter(|of| step.mem.get(*of).sparse.is_none());
        if let (Some(Sort::Number), Some(elements)) = (sort, elements) {
            let list = *step.mem.get(elements).list;
            let is_there = |i: &u32| list.get(step.mem, *i).is_some_and(|v| v != Value::HOLE);
            let numbers: Vec<f64> = (0..list.len()).filter(is_there).map(f64::from).collect();
            step.work.charge(numbers.len() as u64);
            return match need!(among_numbers(step, key, numbers)) {
                Some(index) => Next::Become(Machine::GetValue, operands([from, index])),
                None => Next::Return(Value::UNDEFINED),
            };
        }
        if !example(step.mem, key).is_some_and(text::is_text) {
            // Only its names are left, and the value as a text.
            match step.interpreter.unary(step.mem, Unary::Text, key) {
                Ok(text) => step.set(B, text),
                Err(fault) => return step.fault(fault),
            }
        }
    }
    match need!(named(step, false)) {
        // It stands in the object under the unknown itself, where only a value was put.
        Some(name) if known(step.mem, name).is_none() => {
            match step.interpreter.get_of(step.mem, from, Key::Open(name)) {
                Got::Value(v) => Next::Return(v),
                _ => Next::Gap("a property under an unknown name that is no value"),
            }
        }
        Some(name) => Next::Become(Machine::GetValue, operands([from, name])),
        None => Next::Return(Value::UNDEFINED),
    }
}

/// Which property of an object, or of one above it, an unknown text names on this path: its name, or a hole for none.
pub(crate) fn name_in(step: &mut Step<'_, '_>) -> Next {
    let name = need!(named(step, false));
    Next::Return(name.unwrap_or(Value::HOLE))
}

/// The same of the object's own properties.
pub(crate) fn own_name_in(step: &mut Step<'_, '_>) -> Next {
    let name = need!(named(step, true));
    Next::Return(name.unwrap_or(Value::HOLE))
}

/// The name of the property. The cells hold the object, the key, a `Row` of the names so far, the object that is looked at, and its
/// own names. One that is asked for last stands behind a hole there: see [`Asks`].
fn named(step: &mut Step<'_, '_>, own_only: bool) -> Early<Option<Value>> {
    let key = step.at(B);
    if step.stage() == 0 {
        let names = Row::of(step.mem, List::default());
        step.set(C, Row::value(names));
        step.set(D, step.at(A));
        step.enter(1);
    }
    if step.stage() == 1 {
        if step.at(E) != Value::HOLE {
            let own = *step.mem.get(step.row(E)).cells;
            let is_built_in = is_built_in(step);
            for i in 0..own.len() {
                let name = Key::from_kept(own.get(step.mem, i).expect("a key"));
                let asks = match is_built_in {
                    true => asks_built_in(step, name),
                    false => Asks::First,
                };
                let (names, name) = (step.row(C), name.value(step.mem));
                match asks {
                    Asks::First => Row::push(step.mem, names, name),
                    Asks::Last => {
                        Row::push(step.mem, names, Value::HOLE);
                        Row::push(step.mem, names, name);
                    }
                    Asks::Never => {}
                }
            }
            let above = step.mem.get(step.object(D)).prototype;
            let above = above.some().filter(|_| !own_only);
            step.set(D, above.map_or(Value::HOLE, Value::object));
            step.set(E, Value::HOLE);
        }
        if step.at(D) != Value::HOLE {
            if step.mem.get(step.object(D)).is(Class::Proxy) {
                return step.assume(key, Assumed::Property).map(Some);
            }
            let which = Value::int(i32::from(TEXTS));
            return Err(step.run(Machine::Keys, [step.at(D), which], E, 1));
        }
        step.enter(2);
    }
    let names = *step.mem.get(step.row(C)).cells;
    let mut names = (0..names.len()).map(|i| names.get(step.mem, i).expect("a name"));
    let (mut first, mut last) = (Vec::new(), Vec::new());
    while let Some(name) = names.next() {
        match name {
            Value::HOLE => last.push(names.next().expect("behind its hole")),
            name => first.push(name),
        }
    }
    last.dedup();
    match among(step, key, &first)? {
        Some(name) => Ok(Some(name)),
        None => among(step, key, &last),
    }
}

/// Whether what `named` looks at now is above the object, and a prototype of the engine's and not of the page's: a function of the engine's makes such
/// objects.
fn is_built_in(step: &mut Step<'_, '_>) -> bool {
    let (of, constructor) = (step.object(D), Key::Name(Name::CONSTRUCTOR));
    let makes = step.interpreter.own(step.mem, of, constructor);
    let makes = makes.and_then(|own| own.value.as_object());
    step.at(D) != step.at(A) && makes.is_some_and(|r| step.mem.get(r).is(Class::Native))
}

/// When a path is asked whether a key is this name.
enum Asks {
    First,
    /// Behind all that are asked first, by itself.
    Last,
    Never,
}

/// The same of a name of such a prototype. A page looks an action or a route up in a table and does not mean what every object has, so two stand for
/// the rest, a function and the prototype, and are asked for last. What the page put there is its own.
///
/// Residual: not covered: a page that has a use of its own for `toString` or `hasOwnProperty` where its table has none of that name. The next diff asks
/// for each once all else of the page is seen. It would show as an arm behind such a name that no path runs.
fn asks_built_in(step: &mut Step<'_, '_>, name: Key) -> Asks {
    let of = step.object(D);
    let own = step.interpreter.own(step.mem, of, name);
    match name {
        _ if own.is_some_and(|own| own.has(ENUMERABLE)) => Asks::First,
        Key::Name(Name::CONSTRUCTOR | Name::PROTO) => Asks::Last,
        _ => Asks::Never,
    }
}

/// A property of a value in a JSON text that has none there: whether the value is of the sort that has it is asked of the path, and
/// then the page goes on as with any value of that sort. The value and the key.
pub(crate) fn of_spot(step: &mut Step<'_, '_>) -> Next {
    let (from, key) = (step.at(A), step.key(B));
    let mut sort = step.interpreter.expected(step.mem, key);
    let is_it = Question::Is(from, sort);
    let Some(mut is_it) = unknown::fixed(step.interpreter.store, step.mem, is_it) else {
        return Next::Ask(is_it);
    };
    // Where no list stands, an object may have a member of its own that is called as one of a list is: `sort`, `filter`.
    if !is_it && sort == Sort::List && matches!(key, Key::Name(name) if name != Name::LENGTH) {
        sort = Sort::Members;
        let has_own = Question::Is(from, sort);
        let Some(has_own) = unknown::fixed(step.interpreter.store, step.mem, has_own) else {
            return Next::Ask(has_own);
        };
        is_it = has_own;
    }
    let example = example(step.mem, from);
    let nothing = example.filter(|v| *v == Value::UNDEFINED || *v == Value::NULL);
    if let Some(nothing) = nothing.filter(|_| !is_it) {
        let error = step.interpreter.nothing_read(step.mem, nothing, key);
        return Next::Throw(error);
    }
    if !is_it {
        return Next::Return(Value::UNDEFINED);
    }
    let example = example.filter(|_| nothing.is_none());
    if example.is_none() && matches!(sort, Sort::List | Sort::Members) {
        let made = spot::container(step.interpreter, step.mem, from, sort);
        return Next::Become(Machine::GetValue, operands([made, step.at(B)]));
    }
    let one = example.or(sort.least()).expect("no list and no object");
    let v = match step.interpreter.get_of(step.mem, one, key) {
        Got::Value(v) => v,
        _ => Value::HOLE,
    };
    if v.as_object().is_some_and(|r| step.mem.get(r).is_callable()) {
        // A method, which every value of the sort has.
        return Next::Return(v);
    }
    let above = spot::of(step.mem, from).expect("only asked of a value in JSON");
    let at = Spot::member(step.mem, above, key.kept());
    let v = if example.is_some() { v } else { Value::HOLE };
    Next::Return(spot::held(step.mem, at, v))
}

/// The texts that spell one with escapes: `%XX` alone or in Unicode §3.9 UTF-8's well-formed sequences, and anything else.
const SPELLS: &str = concat!(
    "^(?:[^%]|%[0-7][\\dA-F]|%(?:C[2-9A-F]|D[\\dA-F])%[89AB][\\dA-F]",
    "|%(?:E0%[AB]|E[1-9A-CEF]%[89AB]|ED%[89])[\\dA-F]%[89AB][\\dA-F]",
    "|%(?:F0%[9AB]|F[1-3]%[89AB]|F4%8)[\\dA-F](?:%[89AB][\\dA-F]){2})*$"
);

/// The pattern of the texts that spell one: whoever is asked it learns that the text has a decoding.
pub fn spells(store: &Store) -> u32 {
    pattern::ready(store, SPELLS, "i")
}

/// ECMAScript §19.2.6.2 decodeURIComponent of a text: whether it spells one is asked of the path, which throws where it does
/// not.
pub(crate) fn decode(step: &mut Step<'_, '_>) -> Next {
    let store = step.interpreter.store;
    let of = step.at(A);
    let text = example(step.mem, of);
    if text.is_some_and(|v| !text::is_text(v)) {
        return Next::Gap("decodeURIComponent of an unknown that is no text");
    }
    if known(step.mem, of).is_none() {
        let spells = Question::Match(spells(store), of, 0);
        if unknown::fixed(store, step.mem, spells).is_none() {
            return Next::Ask(spells);
        }
        if unknown::fixed(store, step.mem, spells) == Some(false) {
            return malformed(step);
        }
    }
    let decoded = text.and_then(|text| text::decode(store, step.mem, text, false));
    if known(step.mem, of).is_some() {
        return match decoded {
            Some(v) => Next::Return(v),
            None => malformed(step),
        };
    }
    // The path was given that it spells one, where the text at hand does not.
    Next::Return(decoded_of(store, step.mem, of, decoded))
}

/// The text that an unknown spells, which has units at hand where the path's own text spells one.
fn decoded_of(store: &Store, mem: &mut Mem, of: Value, decoded: Option<Value>) -> Value {
    let v = match decoded {
        Some(decoded) => unknown::derived_text(mem, &[of], decoded),
        None => unknown::without_example(store, mem, &[of], Sort::Text),
    };
    unknown::made(store, mem, v, Made::Decoded(of));
    unknown::always(mem, v, Sort::Text);
    v
}

/// The units of a text from one place to another: of an unknown's, an unknown that
/// knows them as they lie in the text at hand.
pub(crate) fn piece(store: &Store, mem: &mut Mem, of: Value, from: u32, to: u32) -> Value {
    let Some(whole) = unknown::example(mem, of) else {
        return unknown::without_example(store, mem, &[of], Sort::Text);
    };
    let v = text::cut(store, mem, whole, from, to - from);
    if unknown::known(mem, of).is_some() {
        return v;
    }
    unknown::derived_text(mem, &[of], v)
}

/// URL §5.1 application/x-www-form-urlencoded parsing of a name or a value, which every text has. An unknown's says that it was
/// decoded, so that whoever compares it seeks a text with its escapes.
pub fn form(store: &Store, mem: &mut Mem, of: Value) -> Value {
    let text = example(mem, of).filter(|v| text::is_text(*v));
    let decoded = text.and_then(|text| text::decode(store, mem, text, true));
    if known(mem, of).is_some() {
        return decoded.expect("a name or a value of a form is a text");
    }
    decoded_of(store, mem, of, decoded)
}

/// ECMAScript §19.2.6.5 Decode ( string, preserveEscapeSet ), of a text that spells none.
fn malformed(step: &mut Step<'_, '_>) -> Next {
    step.error(Intrinsic::UriErrorPrototype, "URI malformed")
}

#[cfg(test)]
mod tests {
    use super::blocks;
    use crate::store::{Name, Store};

    #[test]
    fn a_table_that_grows_asks_little_again() {
        let store = Store::new();
        let names: Vec<Name> = (0..1000).map(|i| store.name(&format!("k{i}"))).collect();
        let sizes = |count| {
            blocks(&names[..count])
                .map(<[Name]>::len)
                .collect::<Vec<_>>()
        };
        assert_eq!(sizes(0), []);
        assert_eq!(sizes(64), [64]);
        assert_eq!(sizes(999), [512, 256, 128, 64, 39]);
        assert_eq!(sizes(1000), [512, 256, 128, 64, 40]);
        assert_eq!(blocks(&names).flatten().count(), 1000);
    }
}
