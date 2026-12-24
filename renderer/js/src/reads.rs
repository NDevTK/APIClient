//! What a page asks of a text from outside with the native functions of a text: each is a cut of it, a place in it, or a
//! question about one of the two, so that every text answers it by what it holds.

use crate::convert::integer;
use crate::machine::{A, B, C, D, Machine, Next, Operands, Step, operands};
use crate::measure::{self, Negative};
use crate::object::ObjectValue;
use crate::operate;
use crate::pattern;
use crate::realm::Intrinsic;
use crate::store::{Name, Store};
use crate::text;
use crate::unknown::{self, Made, Question, example, known};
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
                None => {
                    let at = example(mem, from).and_then(Value::as_number)?;
                    let to = unknown::derived(mem, &[from], Value::number(at + 1.0));
                    measure::added(mem, to, from, 1);
                    to
                }
            };
            Some(run_slice(this, from, to, Negative::Zero))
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
        // §22.1.3.24 String.prototype.split ( separator, limit ), at a text of one unit.
        Name::SPLIT if argument(2).is_none() => {
            let separator = sought(mem).filter(|v| text::len(store, mem, *v) == 1)?;
            Some(Read::Run(Machine::Split, operands([this, separator])))
        }
        _ => None,
    }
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
        let store = step.interpreter.store;
        let units = example(step.mem, of).map_or(0, |v| text::len(store, step.mem, v));
        let mut length = Value::number(units.into());
        if known(step.mem, of).is_none() {
            length = unknown::derived(step.mem, &[of], length);
            measure::measure(step.mem, length, of, None);
        }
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

/// `split` of an unknown's text at one unit: whether another one stands in what is left is asked of the path before each
/// piece. The operands are what is left, the unit, and its place there once that is known, and the array.
///
/// A text may hold any number of pieces, so the paths have no end: the scheduler ranks them.
pub(crate) fn split(step: &mut Step<'_, '_>) -> Next {
    let store = step.interpreter.store;
    let [left, separator, mut place] = [step.at(A), step.at(B), step.at(C)];
    if place == Value::HOLE {
        if step.at(D) == Value::HOLE {
            let array = step.array(List::default());
            step.set(D, array);
        }
        place = first(store, step.mem, left, separator);
        step.set(C, place);
        step.work.charge(1);
    }
    let array = step.object(D);
    if let Some(question) = measure::before_cut(store, step.mem, left, place) {
        return Next::Ask(question);
    }
    let there = Question::Compare(Compare::GreaterEqual, place, Value::int(0));
    if unknown::fixed(store, step.mem, there) == Some(true) {
        let places = [Value::int(0), place];
        let piece = measure::cut(store, step.mem, left, places, Negative::FromEnd);
        step.interpreter.push(step.mem, array, piece);
        let at = example(step.mem, place)
            .and_then(Value::as_number)
            .expect("a place has its number");
        let mut behind = Value::number(at + 1.0);
        if known(step.mem, place).is_none() {
            behind = unknown::derived(step.mem, &[place], behind);
            measure::added(step.mem, behind, place, 1);
        }
        let places = [behind, Value::double(f64::INFINITY)];
        let left = measure::cut(store, step.mem, left, places, Negative::FromEnd);
        step.set(A, left);
        step.set(C, Value::HOLE);
        return Next::More;
    }
    step.interpreter.push(step.mem, array, left);
    Next::Return(Value::object(array))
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
    let Some(text) = example(step.mem, of).filter(|v| text::is_text(*v)) else {
        return Next::Gap("decodeURIComponent of an unknown that is no text");
    };
    if known(step.mem, of).is_none() {
        let spells = Question::Match(spells(store), of, 0);
        if unknown::fixed(store, step.mem, spells).is_none() {
            return Next::Ask(spells);
        }
        if unknown::fixed(store, step.mem, spells) == Some(false) {
            return malformed(step);
        }
    }
    let decoded = text::decode(store, step.mem, text, false);
    if known(step.mem, of).is_some() {
        return match decoded {
            Some(v) => Next::Return(v),
            None => malformed(step),
        };
    }
    // The path was given that it spells one, where the text at hand does not.
    let decoded = decoded.unwrap_or(Value::HOLE);
    let v = unknown::derived(step.mem, &[of], decoded);
    unknown::made(store, step.mem, v, Made::Decoded(of));
    Next::Return(v)
}

/// URL §5.1 application/x-www-form-urlencoded parsing of a name or a value, which every text has. An unknown's says that it was
/// decoded, so that whoever compares it seeks a text with its escapes.
pub fn form(store: &Store, mem: &mut Mem, of: Value) -> Value {
    let text = example(mem, of).filter(|v| text::is_text(*v));
    let decoded = text.and_then(|text| text::decode(store, mem, text, true));
    if known(mem, of).is_some() {
        return decoded.expect("a name or a value of a form is a text");
    }
    let v = unknown::derived(mem, &[of], decoded.unwrap_or(Value::HOLE));
    unknown::made(store, mem, v, Made::Decoded(of));
    v
}

/// ECMAScript §19.2.6.5 Decode ( string, preserveEscapeSet ), of a text that spells none.
fn malformed(step: &mut Step<'_, '_>) -> Next {
    step.error(Intrinsic::UriErrorPrototype, "URI malformed")
}
