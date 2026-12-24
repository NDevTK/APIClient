//! Values the page's own computing does not give: what comes from outside, and everything made of it. An unknown is a
//! value like any other, a handle to its record. An operation on one runs on its example and makes an unknown that
//! says what it came from; a question whose answer the path has not fixed is asked of the driver, which runs a world for
//! each answer.

use crate::object::{Realm, tag};
use crate::operate;
use crate::store::Name;
use renderer_content::code::Compare;
use renderer_heap::{Mem, Ref, Value, record};

record! {
    /// An unknown as this path knows it. Two paths that share one share the block until one of them learns something.
    pub struct Unknown = 5 {
        /// Whether the path has settled that it is falsy (1) or truthy (2); 0 while it has not.
        truth: u16,
        gap: u32,
        /// The value a question has settled it to be, or a hole.
        settled: Value,
        /// A value it may have, or a hole where none is computed.
        example: Value,
        /// The text of its source, or a hole for one made of others.
        source: Value,
        /// The unknowns it was made of.
        first: Ref<Unknown>,
        second: Ref<Unknown>,
    }
}

record! {
    /// What a path is, beside its realm: the record its world's anchor names.
    pub struct Path = 6 {
        /// The answer the driver gave to the question the path stands at: 1 for no, 2 for yes, 0 for none.
        answer: u16,
        gap: u32,
        pub realm: Ref<Realm>,
    }
}

/// A question an instruction asks of a value.
#[derive(Clone, Copy, Debug)]
pub enum Question {
    /// Is it truthy?
    Truth(Value),
    /// Is it undefined or null?
    Nullish(Value),
    Compare(Compare, Value, Value),
}

impl Question {
    fn of_known(self) -> bool {
        match self {
            Question::Truth(v) => operate::truthy(v),
            Question::Nullish(v) => v == Value::UNDEFINED || v == Value::NULL,
            Question::Compare(compare, a, b) => operate::compare(compare, a, b),
        }
    }

    fn map(self, mut f: impl FnMut(Value) -> Option<Value>) -> Option<Question> {
        Some(match self {
            Question::Truth(v) => Question::Truth(f(v)?),
            Question::Nullish(v) => Question::Nullish(f(v)?),
            Question::Compare(compare, a, b) => Question::Compare(compare, f(a)?, f(b)?),
        })
    }

    /// The answer the examples give, if every value has one.
    pub fn likely(self, mem: &Mem) -> Option<bool> {
        self.map(|v| example(mem, v)).map(Question::of_known)
    }
}

#[inline(always)]
pub fn as_unknown(v: Value) -> Option<Ref<Unknown>> {
    v.as_handle::<{ tag::UNKNOWN }, Unknown>()
}

/// The value itself where it is known or the path has settled it.
pub fn known(mem: &Mem, v: Value) -> Option<Value> {
    match as_unknown(v) {
        None => Some(v),
        Some(r) => Some(mem.get(r).settled).filter(|v| *v != Value::HOLE),
    }
}

/// A value it may have: itself, what it was settled to be, or its example.
pub fn example(mem: &Mem, v: Value) -> Option<Value> {
    known(mem, v).or_else(|| Some(mem.get(as_unknown(v)?).example).filter(|v| *v != Value::HOLE))
}

/// An unknown out of `source`, with an example or a hole.
pub fn from_outside(mem: &mut Mem, source: Name, example: Value) -> Value {
    let (r, unknown) = mem.make::<Unknown>(0);
    unknown.source = Value::name(source.0);
    unknown.example = example;
    Value::handle::<{ tag::UNKNOWN }, _>(r)
}

/// Runs `operation` on the values if the path knows them. Otherwise the result is an unknown made of them, whose example
/// is what the operation gives on theirs.
pub fn operate<const N: usize>(
    mem: &mut Mem,
    of: [Value; N],
    operation: impl Fn(&Mem, [Value; N]) -> Value,
) -> Value {
    let all = |values: [Option<Value>; N]| {
        values
            .iter()
            .all(Option::is_some)
            .then(|| values.map(|v| v.unwrap_or_default()))
    };
    if let Some(values) = all(of.map(|v| known(mem, v))) {
        return operation(mem, values);
    }
    let example =
        all(of.map(|v| example(mem, v))).map_or(Value::HOLE, |values| operation(mem, values));
    let mut from = of
        .into_iter()
        .filter_map(|v| as_unknown(v).filter(|_| known(mem, v).is_none()));
    let (first, second) = (
        from.next().unwrap_or_default(),
        from.next().unwrap_or_default(),
    );
    let (r, unknown) = mem.make::<Unknown>(0);
    unknown.example = example;
    unknown.first = first;
    unknown.second = second;
    Value::handle::<{ tag::UNKNOWN }, _>(r)
}

/// The answer to `question` on this path, if its values or an earlier answer fix it, or the driver just gave one, which
/// the path then holds to.
///
/// Residual: an order (`<`, `>=`) and an equality denied are answered and not kept, so the same question may later get
/// the other answer. The next diff keeps them as an interval and a list of excluded values beside `settled`; until
/// then a page that asks `u < 5` twice shows a world in which it is both.
#[inline(never)]
pub fn ask(mem: &mut Mem, path: Ref<Path>, question: Question) -> Option<bool> {
    if let Some(question) = question.map(|v| known(mem, v)) {
        return Some(question.of_known());
    }
    if let Question::Truth(v) = question {
        let truth = mem.get(as_unknown(v)?).truth;
        if truth != 0 {
            return Some(truth == 2);
        }
    }
    let answer = std::mem::take(&mut mem.edit(path).answer);
    if answer == 0 {
        return None;
    }
    let yes = answer == 2;
    match question {
        Question::Truth(v) => mem.edit(as_unknown(v)?).truth = answer,
        Question::Nullish(_) => {}
        Question::Compare(compare, a, b) => {
            let equal = compare == Compare::StrictEqual && yes
                || compare == Compare::StrictNotEqual && !yes;
            let (unknown, value) = if as_unknown(a).is_some() {
                (a, b)
            } else {
                (b, a)
            };
            if let (true, Some(value), Some(r)) = (equal, known(mem, value), as_unknown(unknown)) {
                mem.edit(r).settled = value;
            }
        }
    }
    Some(yes)
}

impl Path {
    /// Gives the answer the path goes on with.
    pub fn answer(&mut self, yes: bool) {
        assert!(
            self.answer == 0,
            "a path is given one answer to one question"
        );
        self.answer = if yes { 2 } else { 1 };
    }
}

impl Unknown {
    pub fn source(&self) -> Option<Name> {
        self.source.as_name().map(Name)
    }
}
