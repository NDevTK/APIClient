//! Values the page's own computing does not give: what comes from outside, and everything made of it. An unknown is a
//! value like any other, a handle to its record. An operation on one runs on its example and makes an unknown that
//! says what it came from; a question whose answer the path has not fixed is asked of the driver, which runs a world for
//! each answer.

use crate::object::{Realm, tag};
use crate::operate;
use crate::store::{Name, Store};
use crate::text;
use renderer_content::code::Compare;
use renderer_heap::{List, Mem, Ref, Value, record};

record! {
    /// An unknown as this path knows it. Two paths that share one share the block until one of them learns something.
    pub struct Unknown = 5 {
        /// Whether the path has settled that it is falsy (1) or truthy (2); 0 while it has not.
        truth: u16,
        /// Whether it is its source's text, or joined of known texts and such, whatever that text is. Any other unknown may
        /// have been made another way from another text: a cut, say, that took all there was.
        whole: u16,
        gap: u16,
        /// The value a question has settled it to be, or a hole.
        settled: Value,
        /// A value it may have, or a hole where none is computed.
        example: Value,
        /// The text of its source, or a hole for one made of others.
        source: Value,
        /// The unknowns it was made of.
        first: Ref<Unknown>,
        second: Ref<Unknown>,
        /// What the path has settled of it beyond `truth` and `settled`, if anything.
        domain: Ref<Domain>,
        /// The question whose answer it is, for a true or false that a comparison or a `!` gave.
        asked: Ref<Asked>,
    }
}

record! {
    /// A question whose answer was kept as a value. Never one about another such answer: that is asked as the one behind it,
    /// so what an unknown remembers is one question deep.
    pub struct Asked = 16 {
        /// Whether the value is false where the answer is yes.
        negated: u16,
        /// 0 for `Question::Truth`, or 1 and the number of the comparison.
        how: u32,
        a: Value,
        b: Value,
    }
}

record! {
    /// What a path has settled of an unknown by the questions it asked.
    pub struct Domain = 7 {
        /// Whether the number it converts to may still be NaN.
        may_be_nan: u16,
        /// Whether the ends belong to the interval.
        low_open: u16,
        high_open: u16,
        /// Where the number it converts to lies, if it is one.
        low: f64,
        high: f64,
        /// Questions no other field answers: the comparison, the other value and the answer, in threes.
        asked: List,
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
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Question {
    /// Is it truthy?
    Truth(Value),
    /// Is it undefined or null?
    Nullish(Value),
    Compare(Compare, Value, Value),
}

/// The comparisons in the order of their numbers.
const COMPARES: [Compare; 8] = [
    Compare::Less,
    Compare::LessEqual,
    Compare::Greater,
    Compare::GreaterEqual,
    Compare::Equal,
    Compare::NotEqual,
    Compare::StrictEqual,
    Compare::StrictNotEqual,
];
const _: () = {
    let mut i = 0;
    while i < COMPARES.len() {
        assert!(
            COMPARES[i] as usize == i,
            "a comparison is found by its number"
        );
        i += 1;
    }
};

impl Question {
    fn of_known(self, store: &Store, mem: &Mem) -> bool {
        match self {
            Question::Truth(v) => operate::truthy(store, mem, v),
            Question::Nullish(v) => v == Value::UNDEFINED || v == Value::NULL,
            Question::Compare(compare, a, b) => operate::compare(store, mem, compare, a, b),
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
    pub fn likely(self, store: &Store, mem: &Mem) -> Option<bool> {
        self.map(|v| example(mem, v))
            .map(|question| question.of_known(store, mem))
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

/// Puts what the path has settled in the place of each unknown. Whether none is left.
pub fn take_known(mem: &Mem, values: &mut [Value]) -> bool {
    for v in values.iter_mut() {
        *v = known(mem, *v).unwrap_or(*v);
    }
    values.iter().all(|v| as_unknown(*v).is_none())
}

/// A value it may have: itself, what it was settled to be, or its example.
pub fn example(mem: &Mem, v: Value) -> Option<Value> {
    known(mem, v).or_else(|| Some(mem.get(as_unknown(v)?).example).filter(|v| *v != Value::HOLE))
}

/// An unknown out of `source`, with an example or a hole.
pub fn from_outside(store: &Store, mem: &mut Mem, source: Name, example: Value) -> Value {
    let (r, unknown) = mem.make::<Unknown>(0);
    unknown.source = Value::name(source.0);
    unknown.example = example;
    if text::is_text(example) {
        // Whatever is made of this text says so of each unit.
        let part = text::part(store, mem, r, example);
        let unknown = mem.edit(r);
        unknown.example = part;
        unknown.whole = 1;
    }
    Value::handle::<{ tag::UNKNOWN }, _>(r)
}

/// Runs `operation` on the values if the path knows them. Otherwise the result is an unknown made of them, whose example
/// is what the operation gives on theirs.
pub fn operate<const N: usize>(
    mem: &mut Mem,
    of: [Value; N],
    operation: impl Fn(&mut Mem, [Value; N]) -> Value,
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
    let examples = all(of.map(|v| example(mem, v)));
    let example = examples.map_or(Value::HOLE, |values| operation(mem, values));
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

/// Whether a value is the same text, or the same but for its source's units, whatever its source holds.
pub fn is_whole(mem: &Mem, v: Value) -> bool {
    known(mem, v).is_some() || as_unknown(v).is_some_and(|r| mem.get(r).whole != 0)
}

/// Says of `joined`, the text `a` with `b` behind it, that it is as whole as they are.
pub fn joined(mem: &mut Mem, joined: Value, a: Value, b: Value) {
    if is_whole(mem, a)
        && is_whole(mem, b)
        && let Some(r) = as_unknown(joined)
    {
        mem.edit(r).whole = 1;
    }
}

/// The question to ask for `question`, and whether its answer is the other one: where it is about a true or false that is
/// itself an answer, the question behind that.
pub fn behind(mem: &Mem, question: Question) -> (Question, bool) {
    let (v, negated) = match question {
        Question::Truth(v) => (v, false),
        Question::Compare(compare, a, b) => {
            let unequal = match compare {
                Compare::Equal | Compare::StrictEqual => false,
                Compare::NotEqual | Compare::StrictNotEqual => true,
                _ => return (question, false),
            };
            match (known(mem, a), known(mem, b)) {
                (None, Some(k)) if k == Value::TRUE || k == Value::FALSE => {
                    (a, unequal != (k == Value::FALSE))
                }
                (Some(k), None) if k == Value::TRUE || k == Value::FALSE => {
                    (b, unequal != (k == Value::FALSE))
                }
                _ => return (question, false),
            }
        }
        Question::Nullish(_) => return (question, false),
    };
    let asked = as_unknown(v).and_then(|r| mem.get(r).asked.some());
    let Some(asked) = asked.map(|r| mem.get(r)) else {
        return (question, false);
    };
    let behind = match asked.how.checked_sub(1) {
        None => Question::Truth(asked.a),
        Some(how) => Question::Compare(COMPARES[how as usize], asked.a, asked.b),
    };
    (behind, negated != (asked.negated != 0))
}

/// The answer to `question` where the path knows its values or was asked it before.
fn fixed(store: &Store, mem: &Mem, question: Question) -> Option<bool> {
    match question.map(|v| known(mem, v)) {
        Some(known) => Some(known.of_known(store, mem)),
        None => settled(mem, question),
    }
}

/// The answer to `question` as a value, or with `negated` the other one: true or false where the path knows it, or else an
/// unknown that remembers the question.
pub fn answer(store: &Store, mem: &mut Mem, question: Question, negated: bool) -> Value {
    let (question, turned) = behind(mem, question);
    let negated = negated != turned;
    if let Some(answer) = fixed(store, mem, question) {
        return Value::boolean(answer != negated);
    }
    let (how, a, b) = match question {
        Question::Truth(v) => (0, v, Value::HOLE),
        Question::Nullish(_) => unreachable!("no operator gives this answer as a value"),
        Question::Compare(compare, a, b) => (compare as u32 + 1, a, b),
    };
    let example = question.likely(store, mem);
    let mut of = [a, b].into_iter().filter(|v| known(mem, *v).is_none());
    let (first, second) = (
        of.next().and_then(as_unknown).unwrap_or_default(),
        of.next().and_then(as_unknown).unwrap_or_default(),
    );
    let (asked, new) = mem.make::<Asked>(0);
    (new.negated, new.how, new.a, new.b) = (u16::from(negated), how, a, b);
    let (r, unknown) = mem.make::<Unknown>(0);
    unknown.example = example.map_or(Value::HOLE, |yes| Value::boolean(yes != negated));
    (unknown.first, unknown.second, unknown.asked) = (first, second, asked);
    Value::handle::<{ tag::UNKNOWN }, _>(r)
}

/// The answer to `question` on this path, if its values or an earlier answer fix it, or the driver just gave one, which
/// the path then holds to.
#[inline(never)]
pub fn ask(store: &Store, mem: &mut Mem, path: Ref<Path>, question: Question) -> Option<bool> {
    let (question, negated) = behind(mem, question);
    if let Some(answer) = fixed(store, mem, question) {
        return Some(answer != negated);
    }
    let answer = std::mem::take(&mut mem.edit(path).answer);
    if answer == 0 {
        return None;
    }
    let yes = answer == 2;
    settle(mem, question, yes != negated);
    Some(yes)
}

/// The question with the unknown first and without a negation, whether its answer is the negated one, and the unknown.
fn normal(mem: &Mem, question: Question) -> (Ref<Unknown>, Compare, Value, bool) {
    let (compare, a, b) = match question {
        Question::Truth(_) => unreachable!("an unknown's own field answers whether it is truthy"),
        // §7.2.14 IsLooselyEqual: undefined and null are equal to themselves and each other alone.
        Question::Nullish(v) => (Compare::Equal, v, Value::NULL),
        Question::Compare(compare, a, b) => (compare, a, b),
    };
    let (compare, negated) = match compare {
        Compare::StrictNotEqual => (Compare::StrictEqual, true),
        Compare::NotEqual => (Compare::Equal, true),
        compare => (compare, false),
    };
    if let (Some(r), None) = (as_unknown(a), known(mem, a)) {
        return (r, compare, b, negated);
    }
    let turned = match compare {
        Compare::Less => Compare::Greater,
        Compare::LessEqual => Compare::GreaterEqual,
        Compare::Greater => Compare::Less,
        Compare::GreaterEqual => Compare::LessEqual,
        same => same,
    };
    (
        as_unknown(b).expect("a question of known values is answered before"),
        turned,
        a,
        negated,
    )
}

/// The number an order compares an unknown with, if the question is one that an interval answers.
fn bound(mem: &Mem, compare: Compare, other: Value) -> Option<f64> {
    let order = !matches!(compare, Compare::Equal | Compare::StrictEqual);
    known(mem, other)
        .filter(|_| order)
        .and_then(Value::as_number)
}

/// What the path has settled already.
///
/// Residual: the questions in `asked` are looked through one by one, so an unknown compared with many different values
/// costs their number at each. The diff that builds the heap's map looks them up; until then a `switch` of n cases
/// over one unknown takes n^2 steps that nobody is charged for.
fn settled(mem: &Mem, question: Question) -> Option<bool> {
    if let Question::Truth(v) = question {
        let truth = mem.get(as_unknown(v)?).truth;
        return (truth != 0).then_some(truth == 2);
    }
    let (unknown, compare, other, negated) = normal(mem, question);
    let domain = mem.get(mem.get(unknown).domain.some()?);
    if let Some(k) = bound(mem, compare, other) {
        let nan = domain.may_be_nan != 0;
        let (low, high) = (domain.low, domain.high);
        let (low_open, high_open) = (domain.low_open != 0, domain.high_open != 0);
        let (all, none) = match compare {
            Compare::Less => (high < k || high == k && high_open, low >= k),
            Compare::LessEqual => (high <= k, low > k || low == k && low_open),
            Compare::Greater => (low > k || low == k && low_open, high <= k),
            _ => (low >= k, high < k || high == k && high_open),
        };
        return if none || k.is_nan() {
            Some(false)
        } else {
            (all && !nan).then_some(true)
        };
    }
    let asked = domain.asked;
    let at = |i| asked.get(mem, i).expect("questions are kept in threes");
    let same = |i: &u32| at(*i) == Value::int(compare as i32) && at(*i + 1) == other;
    let found = (0..asked.len()).step_by(3).find(same)?;
    Some((at(found + 2) == Value::TRUE) != negated)
}

fn settle(mem: &mut Mem, question: Question, yes: bool) {
    if let Question::Truth(v) = question {
        let r = as_unknown(v).expect("a question of known values is answered before");
        mem.edit(r).truth = if yes { 2 } else { 1 };
        return;
    }
    let (unknown, compare, other, negated) = normal(mem, question);
    let yes = yes != negated;
    if let (Compare::StrictEqual, true, Some(value)) = (compare, yes, known(mem, other)) {
        mem.edit(unknown).settled = value;
        return;
    }
    let domain = mem.get(unknown).domain.some().unwrap_or_else(|| {
        let (r, new) = mem.make::<Domain>(0);
        (new.may_be_nan, new.low, new.high) = (1, f64::NEG_INFINITY, f64::INFINITY);
        mem.edit(unknown).domain = r;
        r
    });
    if let Some(k) = bound(mem, compare, other) {
        let d = mem.edit(domain);
        if yes {
            d.may_be_nan = 0;
        }
        // A denied order leaves the other side of the bound, or NaN, which `may_be_nan` keeps.
        let (from_above, open) = match (compare, yes) {
            (Compare::Less, true) | (Compare::GreaterEqual, false) => (true, true),
            (Compare::LessEqual, true) | (Compare::Greater, false) => (true, false),
            (Compare::Greater, true) | (Compare::LessEqual, false) => (false, true),
            _ => (false, false),
        };
        if from_above && k <= d.high {
            d.high_open = u16::from(open || k == d.high && d.high_open != 0);
            d.high = k;
        } else if !from_above && k >= d.low {
            d.low_open = u16::from(open || k == d.low && d.low_open != 0);
            d.low = k;
        }
        return;
    }
    let mut asked = mem.get(domain).asked;
    for v in [Value::int(compare as i32), other, Value::boolean(yes)] {
        asked = asked.push(mem, v);
    }
    mem.edit(domain).asked = asked;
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
