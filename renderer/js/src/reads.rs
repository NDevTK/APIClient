//! What a page asks of a text from outside with the native functions of a text: each is a cut of it, a place in it, or a
//! question about one of the two, so that every text answers it by what it holds.

use crate::interpret::push;
use crate::machine::{Machine, Next, Step};
use crate::measure::{self, Negative};
use crate::object::ObjectValue;
use crate::pattern;
use crate::store::{Name, Store};
use crate::text;
use crate::unknown::{self, Made, Question, example, known};
use renderer_content::code::Compare;
use renderer_heap::{Mem, Value};

/// What a native function of this name comes to where its text is an unknown whose example is a text. `None` where nothing
/// here says it, and its result says no more than that it was made of these values.
pub enum Read {
    Now(Value),
    Run(Machine, [Value; 3]),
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
    match name {
        Name::SLICE => {
            let (from, to) = (
                argument(1).unwrap_or(Value::int(0)),
                argument(2).unwrap_or(whole),
            );
            Some(Read::Run(Machine::Slice, [this, from, to]))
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
            Some(Read::Run(Machine::Split, [this, separator, Value::HOLE]))
        }
        _ => None,
    }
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

/// `slice` of an unknown's text: the path is asked on which side of the start each place is, then it is cut.
pub(crate) fn slice(step: &mut Step<'_, '_>) -> Next {
    let store = step.interpreter.store;
    let [of, from, to] = step.operands();
    let asks = [from, to]
        .into_iter()
        .find_map(|v| measure::before_cut(store, step.mem, of, v));
    match asks {
        Some(question) => Next::Ask(question),
        None => Next::Return(measure::cut(
            store,
            step.mem,
            of,
            [from, to],
            Negative::FromEnd,
        )),
    }
}

/// `split` of an unknown's text at one unit: whether another one stands in what is left is asked of the path before each
/// piece. The operands are what is left, the unit, and its place there once that is known; the cell behind them is the array.
///
/// A text may hold any number of pieces, so the paths have no end: the scheduler ranks them.
pub(crate) fn split(step: &mut Step<'_, '_>) -> Next {
    let store = step.interpreter.store;
    let [left, separator, mut place] = step.operands();
    if place == Value::HOLE {
        if *step.own() == Value::HOLE {
            let array = step.interpreter.array(step.mem, step.path);
            *step.own() = Value::object(array);
        }
        place = first(store, step.mem, left, separator);
        step.set_operand(2, place);
        step.work.charge(1);
    }
    let array = step.own().as_object().expect("made before the first piece");
    if let Some(question) = measure::before_cut(store, step.mem, left, place) {
        return Next::Ask(question);
    }
    let there = Question::Compare(Compare::GreaterEqual, place, Value::int(0));
    if unknown::fixed(store, step.mem, there) == Some(true) {
        let places = [Value::int(0), place];
        let piece = measure::cut(store, step.mem, left, places, Negative::FromEnd);
        push(step.mem, array, piece);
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
        step.set_operand(0, left);
        step.set_operand(2, Value::HOLE);
        return Next::More;
    }
    push(step.mem, array, left);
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
    let pattern = store.pattern_of(store.name(SPELLS), store.name("i"));
    if store.pattern(pattern).made().is_none() {
        pattern::make(store, pattern, u32::MAX >> 1);
    }
    pattern
}

/// ECMAScript §19.2.6.2 decodeURIComponent of a text: whether it spells one is asked of the path, which throws where it does
/// not.
pub(crate) fn decode(step: &mut Step<'_, '_>) -> Next {
    let store = step.interpreter.store;
    let [of, ..] = step.operands();
    let Some(text) = example(step.mem, of).filter(|v| text::is_text(*v)) else {
        // Residual: a value that is no text is decoded once ToString is a machine; until then it comes back as it is.
        return Next::Return(of);
    };
    if known(step.mem, of).is_none() {
        let spells = Question::Match(spells(store), of, 0);
        if unknown::fixed(store, step.mem, spells).is_none() {
            return Next::Ask(spells);
        }
        if unknown::fixed(store, step.mem, spells) == Some(false) {
            return Next::Throw(Value::name(Name::EMPTY.0));
        }
    }
    let decoded = text::decode(store, step.mem, text, false);
    if known(step.mem, of).is_some() {
        // Residual: §19.2.6.5 throws a URIError, which the realm does not have yet. A page that looks at what it caught sees an
        // empty text until the realm has all errors.
        return decoded.map_or(Next::Throw(Value::name(Name::EMPTY.0)), Next::Return);
    }
    // The path was given that it spells one, where the text at hand does not.
    let decoded = decoded.unwrap_or(Value::HOLE);
    let v = unknown::derived(step.mem, &[of], decoded);
    unknown::made(store, step.mem, v, Made::Decoded(of));
    Next::Return(v)
}
