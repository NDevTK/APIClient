//! Numbers that are the code of a unit of an unknown's text, and what operators with known numbers make of one. A unit has 65536
//! values, so whatever is asked of such a number says a set of units, which the operators themselves find, and is asked as a
//! question about the unit.

use crate::object::tag;
use crate::operate::{self, Kind};
use crate::pattern;
use crate::spot::Sort;
use crate::store::Store;
use crate::text;
use crate::unknown::{self, Question, Unknown, as_unknown, known};
use renderer_base::{Shelf, Text};
use renderer_content::code::{Compare, Math};
use renderer_heap::{List, Mem, Ref, Value, record};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

record! {
    /// What an unknown has to do with the code of a unit: it is the code, or made of it, or it is the text of the unit.
    pub struct Code = 153 {
        gap: u16,
        /// In the code itself: 1 and the number of the class of the units that the path left, or 0 for all.
        among: u32,
        /// The text whose only unit it is the code of, or a hole in that text's own.
        unit: Value,
        /// The unknown that is the code itself, or none in its own.
        root: Ref<Unknown>,
        /// What was made of the code, two values for each `Step`.
        steps: List,
    }
}

/// An operator with a known number on one side.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Step {
    math: Math,
    /// Whether the known number is the left operand.
    is_left: bool,
    /// The bits of the known number.
    with: u64,
}

/// The operators in the order of their numbers.
const MATHS: [Math; 12] = [
    Math::Add,
    Math::Sub,
    Math::Mul,
    Math::Div,
    Math::Mod,
    Math::Exp,
    Math::And,
    Math::Or,
    Math::Xor,
    Math::Shl,
    Math::Sar,
    Math::Shr,
];
const _: () = {
    let mut i = 0;
    while i < MATHS.len() {
        assert!(MATHS[i] as usize == i, "an operator is found by its number");
        i += 1;
    }
};

impl Step {
    fn on(self, v: f64) -> f64 {
        let with = f64::from_bits(self.with);
        let made = match self.is_left {
            true => operate::numbers(self.math, with, v),
            false => operate::numbers(self.math, v, with),
        };
        made.as_number().expect("a number of numbers")
    }

    fn kept(self) -> [Value; 2] {
        let how = self.math as i32 * 2 + i32::from(self.is_left);
        [Value::int(how), Value::number(f64::from_bits(self.with))]
    }
}

fn steps(mem: &Mem, code: &Code) -> Vec<Step> {
    let at = |i| code.steps.get(mem, i).expect("steps are kept in twos");
    let step = |i| {
        let how = at(i).as_int().expect("an operator's number");
        Step {
            math: MATHS[how as usize / 2],
            is_left: how % 2 == 1,
            with: at(i + 1).as_number().expect("a known number").to_bits(),
        }
    };
    (0..code.steps.len()).step_by(2).map(step).collect()
}

/// Units from one to another, both included.
type Range = (u16, u16);

/// The sets of units that were asked about.
#[derive(Default)]
pub struct Classes {
    /// The ranges of each in their order, with a unit between two at least.
    all: Shelf<Box<[Range]>>,
    index: Mutex<Index>,
}

type Asked = (Box<[Step]>, Option<u8>, u64);

#[derive(Default)]
struct Index {
    count: u32,
    by_ranges: HashMap<Box<[Range]>, u32>,
    /// The class that an answer of yes leaves, by what was made of the code and what that is compared with.
    by_question: HashMap<Asked, u32>,
    by_pattern: HashMap<u32, u32>,
}

impl Classes {
    fn index(&self) -> MutexGuard<'_, Index> {
        self.index.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn of(&self, ranges: Vec<Range>) -> u32 {
        let mut index = self.index();
        let ranges = ranges.into_boxed_slice();
        if let Some(known) = index.by_ranges.get(&ranges) {
            return *known;
        }
        let id = index.count;
        index.count += 1;
        self.all.put(id, ranges.clone());
        index.by_ranges.insert(ranges, id);
        id
    }
}

/// The units that are in both, or with `without` those of the first that are not in the second.
fn both(a: &[Range], b: &[Range], without: bool) -> Vec<Range> {
    let turned;
    let b = if without {
        turned = others(b);
        &turned
    } else {
        b
    };
    let (mut a, mut b) = (a.iter().peekable(), b.iter().peekable());
    let mut out = Vec::new();
    while let (Some(one), Some(two)) = (a.peek(), b.peek()) {
        let (low, high) = (one.0.max(two.0), one.1.min(two.1));
        if low <= high {
            out.push((low, high));
        }
        if one.1 < two.1 {
            a.next();
        } else {
            b.next();
        }
    }
    out
}

/// The units that are in none of these.
fn others(of: &[Range]) -> Vec<Range> {
    let mut out = Vec::new();
    let mut from = Some(0);
    for (low, high) in of {
        if let Some(from) = from.filter(|from| from < low) {
            out.push((from, low - 1));
        }
        from = high.checked_add(1);
    }
    out.extend(from.map(|from| (from, u16::MAX)));
    out
}

/// The units that `is_in` says yes to.
fn ranges(is_in: impl Fn(u16) -> bool) -> Vec<Range> {
    let mut out: Vec<Range> = Vec::new();
    for unit in (0..=u16::MAX).filter(|unit| is_in(*unit)) {
        match out.last_mut() {
            Some(last) if last.1 + 1 == unit => last.1 = unit,
            _ => out.push((unit, unit)),
        }
    }
    out
}

/// The only unit of a class, if it has one alone.
fn only(ranges: &[Range]) -> Option<u16> {
    match ranges {
        [(low, high)] if low == high => Some(*low),
        _ => None,
    }
}

fn text_of(store: &Store, unit: u16) -> Value {
    Value::name(store.intern(Text::from_units(&[unit])).0)
}

/// The record of a number that is a code or was made of one.
fn code(mem: &Mem, v: Value) -> Option<&Code> {
    let code = mem.get(mem.get(as_unknown(v)?).code.some()?);
    (code.unit != Value::HOLE).then_some(code)
}

/// The code that a text of one unit has the record of.
fn root_of(mem: &Mem, unit: Value) -> Option<Ref<Unknown>> {
    let code = mem.get(mem.get(as_unknown(unit)?).code.some()?);
    (code.unit == Value::HOLE).then_some(code.root)
}

/// The code of the only unit of a text.
pub fn of_unit(store: &Store, mem: &mut Mem, unit: Value) -> Value {
    let number = |mem: &Mem, text| {
        let mut unit = [0];
        text::read(store, mem, text, 0, &mut unit);
        Value::int(unit[0].into())
    };
    if let Some(text) = known(mem, unit) {
        return number(mem, text);
    }
    if let Some(root) = root_of(mem, unit) {
        return Value::handle::<{ tag::UNKNOWN }, _>(root);
    }
    let example = unknown::example(mem, unit).filter(|v| text::len(store, mem, *v) == 1);
    let example = example.map_or(Value::HOLE, |text| number(mem, text));
    let v = unknown::derived(mem, &[unit], example);
    unknown::always(mem, v, Sort::Number);
    let (code, new) = mem.make::<Code>(0);
    new.unit = unit;
    let root = as_unknown(v).expect("just made");
    mem.edit(root).code = code;
    let (code, new) = mem.make::<Code>(0);
    (new.unit, new.root) = (Value::HOLE, root);
    let unit = as_unknown(unit).expect("a text that is not known");
    mem.edit(unit).code = code;
    v
}

/// The text of the unit that `v` is the code of.
pub fn unit_of(mem: &Mem, v: Value) -> Option<Value> {
    let code = code(mem, v)?;
    code.steps.is_empty().then_some(code.unit)
}

/// Says of `v`, which the operator gave for `a` and a known number, that it was made of the code that `a` was made of.
///
/// Residual: a number that many operators had a part in, one after the other, is an unknown of which nothing more is known, since
/// each question runs them all for each unit. The diff that keeps the value of each unit in place of the operators lifts that;
/// until then a comparison of such a number is asked of the text at hand alone.
pub fn stepped(mem: &mut Mem, v: Value, a: Value, math: Math, with: f64, is_left: bool) {
    const MOST: u32 = 16;
    let (Some(r), Some(root), Some(from)) = (as_unknown(v), as_unknown(a), code(mem, a)) else {
        return;
    };
    if from.steps.len() / 2 == MOST {
        return;
    }
    let step = Step {
        math,
        is_left,
        with: with.to_bits(),
    };
    let (unit, root) = (from.unit, from.root.some().unwrap_or(root));
    let steps: Vec<_> = from.steps.iter(mem).chain(step.kept()).collect();
    let steps = List::default().extend(mem, steps);
    unknown::always(mem, v, Sort::Number);
    let (code, new) = mem.make::<Code>(0);
    (new.unit, new.root, new.steps) = (unit, root, steps);
    mem.edit(r).code = code;
}

/// The number, where the path has settled the code that it was made of.
pub fn settled(mem: &Mem, r: Ref<Unknown>) -> Option<Value> {
    let code = mem.get(mem.get(r).code.some()?);
    let root = code.root.some().filter(|_| code.unit != Value::HOLE)?;
    let root = unknown::settled_number(mem, root)?;
    let made = steps(mem, code)
        .into_iter()
        .fold(root, |v, step| step.on(v));
    Some(Value::number(made))
}

/// The question about the unit, and whether its answer is the other one; or `None` where the question is no comparison of such a
/// number with a known one, and none of two codes.
pub fn behind(store: &Store, mem: &Mem, question: Question) -> Option<(Question, bool)> {
    let (compare, a, b) = match question {
        Question::Truth(v) => (None, v, Value::int(0)),
        Question::Compare(compare, a, b) => (Some(compare), a, b),
        Question::Nullish(_) | Question::Match(..) | Question::Json(_) | Question::Is(..) => {
            return None;
        }
    };
    let equal = |a, b| Question::Compare(Compare::StrictEqual, a, b);
    let (compare, code, other) = match (code(mem, a), code(mem, b)) {
        (Some(code), None) => (compare, code, b),
        (None, Some(code)) => (compare.map(unknown::turned), code, a),
        (Some(_), Some(_)) => {
            let negated = match compare {
                Some(Compare::Equal | Compare::StrictEqual) => false,
                Some(Compare::NotEqual | Compare::StrictNotEqual) => true,
                _ => return None,
            };
            return Some((equal(unit_of(mem, a)?, unit_of(mem, b)?), negated));
        }
        (None, None) => return None,
    };
    let with = match (known(mem, other)?, compare) {
        (v, _) if v.as_number().is_some() => v.as_number()?,
        // §7.2.14 IsStrictlyEqual and §7.2.13 IsLooselyEqual: what is equal to no number is told by the sort of the values.
        (_, Some(Compare::StrictEqual | Compare::StrictNotEqual)) => return None,
        (Value::NULL | Value::UNDEFINED, Some(Compare::Equal | Compare::NotEqual)) => return None,
        (v, _) if matches!(operate::kind(v), Kind::Text(_) | Kind::Boolean(_)) => {
            operate::number(store, mem, v).ok()?
        }
        (Value::NULL, _) => 0.0,
        (Value::UNDEFINED, _) => f64::NAN,
        _ => return None,
    };
    let class = class(store, mem, code, compare, with);
    let units = store.classes.all.get(class);
    let apart = others(units);
    Some(match (only(units), only(&apart)) {
        _ if units.is_empty() => (equal(Value::UNDEFINED, Value::NULL), false),
        _ if apart.is_empty() => (equal(Value::NULL, Value::NULL), false),
        (Some(unit), _) => (equal(code.unit, text_of(store, unit)), false),
        (_, Some(unit)) => (equal(code.unit, text_of(store, unit)), true),
        // A class and the units apart from it are one question, whichever the page asks.
        _ if units[0].0 == 0 => {
            let class = store.classes.of(apart);
            (
                Question::Match(pattern_of(store, class), code.unit, 0),
                true,
            )
        }
        _ => (
            Question::Match(pattern_of(store, class), code.unit, 0),
            false,
        ),
    })
}

/// The class of the units of which the comparison is true, or that give a truth. It is found by the operators themselves.
fn class(store: &Store, mem: &Mem, code: &Code, compare: Option<Compare>, with: f64) -> u32 {
    let steps = steps(mem, code).into_boxed_slice();
    let key = (steps, compare.map(|compare| compare as u8), with.to_bits());
    if let Some(known) = store.classes.index().by_question.get(&key) {
        return *known;
    }
    let is_in = |unit: u16| {
        let made = key.0.iter().fold(f64::from(unit), |v, step| step.on(v));
        match compare {
            None => made != 0.0 && !made.is_nan(),
            Some(compare) => {
                let [a, b] = [made, with].map(Value::number);
                operate::compare(store, mem, compare, a, b).expect("numbers are compared")
            }
        }
    };
    let class = store.classes.of(ranges(is_in));
    store.classes.index().by_question.insert(key, class);
    class
}

/// The pattern of the texts that are one unit of the class.
fn pattern_of(store: &Store, class: u32) -> u32 {
    let mut source = "^[".to_owned();
    for (low, high) in store.classes.all.get(class) {
        source += &format!("\\u{low:04x}");
        if low != high {
            source += &format!("-\\u{high:04x}");
        }
    }
    source += "]$";
    let pattern = pattern::ready(store, &source, "");
    store.classes.index().by_pattern.insert(pattern, class);
    pattern
}

/// The code and the units that a question about a text of one unit says yes to, if it is one.
fn said(store: &Store, mem: &Mem, question: Question) -> Option<(Ref<Unknown>, Vec<Range>)> {
    match question {
        Question::Match(pattern, v, 0) => {
            let root = root_of(mem, v)?;
            let class = *store.classes.index().by_pattern.get(&pattern)?;
            Some((root, store.classes.all.get(class).to_vec()))
        }
        Question::Compare(Compare::StrictEqual, a, b) => {
            let (root, other) = match (root_of(mem, a), root_of(mem, b)) {
                (Some(root), None) => (root, b),
                (None, Some(root)) => (root, a),
                _ => return None,
            };
            let other = known(mem, other).filter(|v| text::is_text(*v))?;
            let is_one = text::len(store, mem, other) == 1;
            let mut unit = [0];
            text::read(store, mem, other, 0, &mut unit[..usize::from(is_one)]);
            Some((
                root,
                is_one.then_some((unit[0], unit[0])).into_iter().collect(),
            ))
        }
        _ => None,
    }
}

/// The units that the path left of a code.
fn left(store: &Store, mem: &Mem, root: Ref<Unknown>) -> Vec<Range> {
    let code = mem
        .get(root)
        .code
        .some()
        .expect("a code says of which unit");
    match mem.get(code).among {
        0 => vec![(0, u16::MAX)],
        class => store.classes.all.get(class - 1).to_vec(),
    }
}

/// The answer to a question about a text of one unit, where the units that the path left have the same.
pub fn fixed(store: &Store, mem: &Mem, question: Question) -> Option<bool> {
    let (root, units) = said(store, mem, question)?;
    let left = left(store, mem, root);
    match (both(&left, &units, false), both(&left, &units, true)) {
        (yes, _) if yes.is_empty() => Some(false),
        (_, no) if no.is_empty() => Some(true),
        _ => None,
    }
}

/// Keeps what an answer of the path leaves of a unit, where the question is about one that has a code: the only unit that is left
/// settles the text and the code.
pub fn learned(store: &Store, mem: &mut Mem, question: Question, yes: bool) -> bool {
    let Some((root, units)) = said(store, mem, question) else {
        return false;
    };
    let left = both(&left(store, mem, root), &units, !yes);
    assert!(
        !left.is_empty(),
        "an answer that the path had already was asked for: {question:?}"
    );
    let code = mem.get(root).code;
    if let Some(unit) = only(&left) {
        let (of, text) = (mem.get(code).unit, text_of(store, unit));
        let of = as_unknown(of).expect("a text that was not known");
        unknown::settles_text(store, mem, of, text);
        mem.edit(root).settled = Value::int(unit.into());
    }
    let class = store.classes.of(left);
    mem.edit(code).among = class + 1;
    true
}

#[cfg(test)]
mod tests {
    use super::{both, others, ranges};

    #[test]
    fn sets_of_units_are_cut_and_turned() {
        let digits = ranges(|unit| (48..58).contains(&unit));
        assert_eq!(digits, [(48, 57)]);
        assert_eq!(others(&digits), [(0, 47), (58, u16::MAX)]);
        assert_eq!(others(&[]), [(0, u16::MAX)]);
        assert_eq!(others(&[(0, u16::MAX)]), []);
        assert_eq!(others(&others(&digits)), digits);
        let few = [(0, 3), (50, 51), (57, 60)];
        assert_eq!(both(&few, &digits, false), [(50, 51), (57, 57)]);
        assert_eq!(both(&few, &digits, true), [(0, 3), (58, 60)]);
        assert_eq!(both(&digits, &few, true), [(48, 49), (52, 56)]);
    }
}
