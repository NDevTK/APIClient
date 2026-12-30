//! Values the page's own computing does not give: what comes from outside, and everything made of it. An unknown is a
//! value like any other, a handle to its record. An operation on one runs on its example and makes an unknown that
//! says what it came from; a question whose answer the path has not fixed is asked of the driver, which runs a world for
//! each answer.

use crate::codes::{self, Code};
use crate::machine::Machine;
use crate::matching;
use crate::measure::{self, Measure};
use crate::number;
use crate::object::{ObjectValue, tag};
use crate::operate::{self, Fault, Kind};
use crate::realm::Realm;
use crate::spot::{self, SORTS, Sort, Spot};
use crate::store::{Name, Store};
use crate::text;
use renderer_base::json;
use renderer_content::code::Compare;
use renderer_heap::{List, Mem, Ref, Value, record};

record! {
    /// An unknown as this path knows it. Two paths that share one share the block until one of them learns something.
    pub struct Unknown = 5 {
        /// Whether the path has settled that it is falsy (1) or truthy (2); 0 while it has not.
        truth: u16,
        /// 1 where [`made`] found that its text says for every text of its sources how it is made of them.
        for_every: u16,
        /// 1 and the number of the `Sort` that its value is of whatever comes from outside, or 0 where that is open.
        always: u16,
        /// The value a question has settled it to be, or a hole.
        pub(crate) settled: Value,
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
        /// What it measures, for a number that is a place in a text.
        pub measure: Ref<Measure>,
        /// What it has to do with the code of a unit, for such a code, what is made of it, and the text of the unit.
        pub code: Ref<Code>,
        /// Where it stands, for a value inside of a JSON text.
        pub spot: Ref<Spot>,
    }
}

record! {
    /// A question whose answer was kept as a value. Never one about another such answer: that is asked as the one behind it,
    /// so what an unknown remembers is one question deep.
    pub struct Asked = 40 {
        /// Whether the value is false where the answer is yes.
        negated: u16,
        /// 0 for `Question::Truth`, 1 and the number of a comparison, `IS` and that of a sort, or `MATCH` and that of a pattern.
        /// `WORD` for what `typeof` says of `a`, which is no answer but a text.
        how: u32,
        a: Value,
        /// What `a` is compared with, or where the match begins.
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
        /// 1 for a path on which nothing is unknown: what it reads from outside is the text that the visit found.
        pub is_plain: u32,
        pub realm: Ref<Realm>,
        /// Symbols and private names the path has made.
        pub symbols: u64,
        /// ECMAScript §9.5 Jobs and Host Operations to Enqueue Jobs: a `Row` of the jobs in their order, and how many of them
        /// have run.
        pub jobs: Ref<crate::object::Row>,
        pub jobs_run: u64,
        /// Milliseconds since 1970 in UTC: what the path's clock shows.
        pub time: f64,
        /// A bit for each `Assumed` that it did.
        pub assumed: u64,
                /// What the next draw of Math.random follows from.
        pub draws: u64,
        /// The key of the draws that no other is to be told from, and how many there were: see `Interpreter::draw_secret`.
        pub secret: [u64; 4],
        pub secrets: u64,
        /// How many modules began to wait: ECMAScript §9.7 [[ModuleAsyncEvaluationCount]].
        pub evaluated: u64,
        /// A `Row` of the `import()`s that the host has not taken yet, or none: see `modules::Wanted`.
        pub imports: Ref<crate::object::Row>,
        /// The modules of the path by the names the host gives them, or none: HTML §8.1.6.7's module map.
                pub modules: Ref<crate::map::Map>,
        /// A `Row` of the promises that were rejected while nobody handled them, or none, and one of those that were handled after the
        /// host had said so: see `Interpreter::take_rejected`.
        pub rejected: Ref<crate::object::Row>,
        pub handled_late: Ref<crate::object::Row>,
        /// A `Row` of the arrays whose elements are being joined, the innermost last.
        pub joining: Ref<crate::object::Row>,
        /// ECMAScript §9.9 AgentCanSuspend ( ): 1 for an agent that may stand still in `Atomics.wait`.
        pub can_suspend: u32,
        /// 1 once the agent is no more, so that nobody wakes what waits there.
        pub is_over: u32,
        /// What was thrown last, the page's own function that ran then, and its instruction: see `Interpreter::thrown_place`.
        pub thrown: Value,
        pub thrown_in: Value,
        pub thrown_at: Value,
        /// The patterns that it asked for, by their numbers in the store, or none: see `Interpreter::pays_for`.
        pub patterns: Ref<crate::map::Map>,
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
    /// Does the pattern of this number in the store, whose program is made, match the text from the unit numbered so on?
    Match(u32, Value, u32),
    /// Is the text one that ECMAScript §25.5.1 JSON.parse reads?
    Json(Value),
    /// Is the value, which stands in a JSON text, one of this sort?
    Is(Value, Sort),
}

/// The first number behind those of the comparisons and 0.
const JSON: u32 = COMPARES.len() as u32 + 1;
const IS: u32 = JSON + 1;
const WORD: u32 = IS + SORTS.len() as u32;
const SAID: u32 = WORD + 1;
const MATCH: u32 = SAID + 1;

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
    /// The answer for values that are known, or why a machine finds it.
    #[track_caller]
    pub fn of_known(self, store: &Store, mem: &Mem) -> Result<bool, Fault> {
        match self {
            Question::Truth(v) => Ok(operate::truthy(store, mem, v).expect("a value")),
            Question::Nullish(v) => Ok(v == Value::UNDEFINED || v == Value::NULL),
            Question::Compare(compare, a, b) => operate::compare(store, mem, compare, a, b),
            Question::Match(pattern, v, at) => {
                let text = text::whole(store, mem, v);
                Ok(matching::at_once(store, pattern, &text, at))
            }
            Question::Json(v) => Ok(json::is_json(text::whole(store, mem, v).units())),
            Question::Is(v, sort) => Ok(sort.is_of(mem, v)),
        }
    }

    /// The question with what the path has settled in the place of the unknowns, if it has settled all.
    pub fn known(self, mem: &Mem) -> Option<Question> {
        self.map(|v| known(mem, v))
    }

    /// The same question about other values, if there is one for each.
    pub fn map(self, mut f: impl FnMut(Value) -> Option<Value>) -> Option<Question> {
        Some(match self {
            Question::Truth(v) => Question::Truth(f(v)?),
            Question::Nullish(v) => Question::Nullish(f(v)?),
            Question::Compare(compare, a, b) => Question::Compare(compare, f(a)?, f(b)?),
            Question::Match(pattern, v, at) => Question::Match(pattern, f(v)?, at),
            Question::Json(v) => Question::Json(f(v)?),
            Question::Is(v, sort) => Question::Is(f(v)?, sort),
        })
    }

    /// Panics for a machine that asks for the units of what is no text.
    pub fn check(self, mem: &Mem, by: Machine) {
        if let Question::Match(_, v, _) | Question::Json(v) = self {
            let is_text = example(mem, v).is_none_or(text::is_text);
            assert!(
                is_text,
                "{by:?} asks for the units of what is no text: {self:?}"
            );
        }
    }

    /// The answer the examples give, if every value has one.
    #[track_caller]
    pub fn likely(self, store: &Store, mem: &Mem) -> Option<bool> {
        let question = self.map(|v| example(mem, v))?;
        question.of_known(store, mem).ok()
    }
}

#[inline(always)]
pub fn as_unknown(v: Value) -> Option<Ref<Unknown>> {
    v.as_handle::<{ tag::UNKNOWN }, Unknown>()
}

/// The text that the path settled the unknown to be, which goes on saying where it came from.
fn text_from(store: &Store, mem: &mut Mem, unknown: Ref<Unknown>, is: Value) -> Value {
    let example = mem.get(unknown).example;
    let same =
        |example| operate::compare(store, mem, Compare::StrictEqual, example, is) == Ok(true);
    match text::is_text(example) && same(example) {
        true => example,
        false => text::in_place_of(store, mem, unknown, is),
    }
}

/// Says of the unknown that it is this text on the path.
pub(crate) fn settles_text(store: &Store, mem: &mut Mem, unknown: Ref<Unknown>, is: Value) {
    let text = text_from(store, mem, unknown, is);
    mem.edit(unknown).settled = text;
    measure::settles(mem, unknown, text::len(store, mem, is));
}

/// The value itself where it is known or the path has settled it.
pub fn known(mem: &Mem, v: Value) -> Option<Value> {
    let Some(r) = as_unknown(v) else {
        return Some(v);
    };
    match mem.get(r).settled {
        Value::HOLE => measure::settled(mem, r).or_else(|| codes::settled(mem, r)),
        settled => Some(settled),
    }
}

/// A value it may have: itself, what it was settled to be, or its example.
pub fn example(mem: &Mem, v: Value) -> Option<Value> {
    known(mem, v).or_else(|| Some(mem.get(as_unknown(v)?).example).filter(|v| *v != Value::HOLE))
}

/// A value of the sort that an unknown without an example has, where the path's answers put it: a path that needs one goes on with that.
pub fn stand_in(mem: &Mem, v: Value) -> Option<Value> {
    match sort(mem, v)? {
        Sort::Boolean => Some(Value::TRUE),
        Sort::Number => {
            let of = mem.get(as_unknown(v)?).domain.some().map(|r| mem.get(r));
            let (low, high) = of.map_or((f64::NEG_INFINITY, f64::INFINITY), |of| (of.low, of.high));
            let is_in = |v: &f64| low < *v && *v < high;
            let near = [
                1.0,
                low.floor() + 1.0,
                high.ceil() - 1.0,
                (low + high) / 2.0,
                low,
            ];
            near.into_iter()
                .find(is_in)
                .or(Some(low))
                .map(Value::number)
        }
        _ => None,
    }
}

thread_local! {
    pub static NOTES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn note(what: String) {
    NOTES.with_borrow_mut(|all| {
        if all.len() < 30 {
            all.push(what.chars().take(230).collect())
        }
    });
}

/// What it is and was made of.
pub fn shown(store: &Store, mem: &Mem, v: Value) -> String {
    let mut out = String::new();
    let mut at = as_unknown(v);
    for _ in 0..5 {
        let Some(r) = at else { break };
        let of = mem.get(r);
        let source = if of.source == Value::HOLE {
            String::new()
        } else {
            text::whole(store, mem, of.source).to_string()
        };
        let example = if of.example == Value::HOLE {
            "-".to_owned()
        } else if text::is_text(of.example) {
            format!(
                "{:?}",
                text::whole(store, mem, of.example)
                    .to_string()
                    .chars()
                    .take(24)
                    .collect::<String>()
            )
        } else {
            format!("{:?}", of.example)
        };
        out += &format!(
            "[{source} ex {example} set {:?} t{} al{} sp{} as{}]",
            of.settled,
            of.truth,
            of.always,
            !of.spot.is_none(),
            !of.asked.is_none()
        );
        at = of.first.some();
    }
    out
}

/// An unknown out of `source`, with an example or a hole.
pub fn from_outside(store: &Store, mem: &mut Mem, source: Name, example: Value) -> Value {
    let (r, unknown) = mem.make::<Unknown>(0);
    unknown.source = Value::name(source.0);
    unknown.example = example;
    let v = Value::handle::<{ tag::UNKNOWN }, _>(r);
    if text::is_text(example) {
        always(mem, v, Sort::Text);
        // Whatever is made of this text says so of each unit.
        let part = text::part(store, mem, r, example);
        mem.edit(r).example = part;
        made(store, mem, v, Made::Read);
    }
    v
}

/// An unknown of the sort that is made of others, and of which no example is at hand. A text goes on with the least of them, whose units say
/// that it is of one that nobody knows.
#[track_caller]
pub fn without_example(store: &Store, mem: &mut Mem, of: &[Value], sort: Sort) -> Value {
    let by = std::panic::Location::caller();
    note(format!(
        "without at {}:{} {}",
        by.file().rsplit('/').next().unwrap_or(""),
        by.line(),
        of.first().map_or(String::new(), |v| shown(store, mem, *v))
    ));
    let v = derived(mem, of, Value::HOLE);
    always(mem, v, sort);
    match sort {
        Sort::Text => as_text(store, mem, v, Value::name(Name::EMPTY.0)),
        _ => v,
    }
}

/// The text of the unknown `v`, which is none itself, with the units that its example has as one.
pub fn as_text(store: &Store, mem: &mut Mem, v: Value, units: Value) -> Value {
    let text = derived(mem, &[v], Value::HOLE);
    always(mem, text, Sort::Text);
    let r = as_unknown(text).expect("just made");
    let part = text::part(store, mem, r, units);
    mem.edit(r).example = part;
    text
}

/// Says that the value of an unknown, of which nothing is known yet, is of a primitive sort whatever comes from outside. An example of another
/// sort, as the null of an item that is not there, is none then.
pub fn always(mem: &mut Mem, v: Value, sort: Sort) {
    if let Some(r) = as_unknown(v) {
        let example = mem.get(r).example;
        if example != Value::HOLE && !sort.is_of(mem, example) {
            mem.edit(r).example = Value::HOLE;
        }
        mem.edit(r).always = sort as u16 + 1;
    }
}

/// Says that an unknown text has units, whatever comes from outside.
pub fn is_never_empty(mem: &mut Mem, v: Value) {
    if let Some(r) = as_unknown(v) {
        mem.edit(r).truth = 2;
    }
}

/// A value of the sort that an unknown is of on this path, its example where it has one, for whoever does the same with each of that
/// sort; `None` where the sort is open.
pub fn of_sort(mem: &Mem, v: Value) -> Option<Value> {
    let sort = sort(mem, v)?;
    let example = example(mem, v).filter(|v| sort.is_of(mem, *v));
    example.or(sort.least())
}

/// The primitive sort that a value is of on this path, or none where that is open or the value is an object. A value in a JSON text has
/// one once the path was asked.
pub fn sort(mem: &Mem, v: Value) -> Option<Sort> {
    let primitive = [Sort::Text, Sort::Number, Sort::Boolean, Sort::Nothing];
    if let Some(known) = known(mem, v) {
        return primitive.into_iter().find(|sort| sort.is_of(mem, known));
    }
    match mem.get(as_unknown(v)?).always {
        0 => primitive
            .into_iter()
            .find(|sort| settled(mem, Question::Is(v, *sort)) == Some(true)),
        always => Some(SORTS[usize::from(always) - 1]),
    }
}

/// Whether an operator on the value gives a number for sure: it is of a primitive sort, or a source, which holds a text or null, or stands in
/// a text of JSON, which has no BigInt.
pub fn is_no_bigint(mem: &Mem, v: Value) -> bool {
    let is_source = as_unknown(v).is_some_and(|r| mem.get(r).source().is_some());
    is_source || spot::of(mem, v).is_some() || sort(mem, v).is_some()
}

/// The unknown whose whole text `v` is, what the path knows it to be, or `v` itself. One that need not be a text is not its own text:
/// the path may still settle it to be something else, and a text that was made of it before stays one.
pub fn of_text(mem: &Mem, v: Value) -> Value {
    let of = text::unknown_of(mem, v).map(Value::handle::<{ tag::UNKNOWN }, _>);
    let of = of.filter(|of| sort(mem, *of) == Some(Sort::Text));
    of.map_or(v, |of| known(mem, of).unwrap_or(of))
}

/// Runs `operation` on the values if the path knows them. Otherwise the result is an unknown made of them, whose example
/// is what the operation gives on theirs, if they have some and it gives anything.
pub fn operate<const N: usize>(
    mem: &mut Mem,
    of: [Value; N],
    operation: impl Fn(&mut Mem, [Value; N]) -> Result<Value, Fault>,
) -> Result<Value, Fault> {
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
    let example = examples.map_or(Value::HOLE, |values| {
        operation(mem, values).unwrap_or(Value::HOLE)
    });
    Ok(derived(mem, &of, example))
}

/// An unknown with this example, made of the values that the path does not know.
pub fn derived(mem: &mut Mem, of: &[Value], example: Value) -> Value {
    let from = of.iter().filter(|v| known(mem, **v).is_none());
    let mut from = from.filter_map(|v| as_unknown(*v));
    let (first, second) = (
        from.next().unwrap_or_default(),
        from.next().unwrap_or_default(),
    );
    // An example is a value the path could have, and no unknown.
    let example = match as_unknown(example) {
        Some(_) => Value::HOLE,
        None => example,
    };
    let (r, unknown) = mem.make::<Unknown>(0);
    unknown.example = example;
    unknown.first = first;
    unknown.second = second;
    Value::handle::<{ tag::UNKNOWN }, _>(r)
}

/// The same of what is a text whatever comes from outside, so that no path settles it to be anything else.
pub fn derived_text(mem: &mut Mem, of: &[Value], example: Value) -> Value {
    let v = derived(mem, of, example);
    always(mem, v, Sort::Text);
    v
}

/// What a question about a value says of the texts from outside.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Holds {
    /// It is asked so of the text at hand. Another may be asked something else, and nothing is proven by it.
    #[default]
    AtHand,
    /// Every text is asked the same, with its own units in the place of these.
    ForEvery,
}

/// How a text was made of others, as far as `made` has to know it.
pub enum Made {
    Read,
    Joined(Value, Value),
    /// A cut, and whether `measure::cut` found both places counted the same way in every text.
    Cut(Value, bool),
    /// What the text spells, of which the path knows that it spells one.
    Decoded(Value),
}

/// Finds whether the unknown `v`, whose example was just made so, holds for every text. Nothing else says that it does: what
/// is not listed here holds for the text at hand alone.
pub fn made(store: &Store, mem: &mut Mem, v: Value, how: Made) {
    let is_text = |v| sort(mem, v) == Some(Sort::Text);
    if !matches!(how, Made::Joined(a, b) if !is_text(a) && !is_text(b)) {
        always(mem, v, Sort::Text);
    }
    let holds = |v| holds(mem, v) == Holds::ForEvery;
    let example = example(mem, v).filter(|v| text::is_text(*v));
    let (Some(r), Some(example)) = (as_unknown(v), example) else {
        return;
    };
    let every = match how {
        // Whatever the source holds is what is read.
        Made::Read => true,
        // A join has all units of both, in order.
        Made::Joined(a, b) => holds(a) && holds(b),
        // The same places of a text that is itself so, if the cut says them: the units between them depend on nothing else.
        Made::Cut(of, every) => holds(of) && every && text::says_places(store, mem, example),
        // Every text that spells one has one, and it depends on nothing else.
        Made::Decoded(of) => holds(of),
    };
    mem.edit(r).for_every = u16::from(every);
}

/// A text with units from outside as the unknown whose example it is, so that what is asked of it is asked of the path. Any other
/// text is given back.
pub fn whole(store: &Store, mem: &mut Mem, v: Value) -> Value {
    if !text::has_parts(store, mem, v) {
        return v;
    }
    let one = of_text(mem, v);
    if one != v {
        return one;
    }
    let mut of: Vec<Value> = Vec::new();
    for run in text::runs(store, mem, v, 0, text::len(store, mem, v)) {
        let unknown = Value::handle::<{ tag::UNKNOWN }, _>(run.of);
        // One that the path has settled to be a text has a part in known units.
        if known(mem, unknown).is_none() && !of.contains(&unknown) {
            of.push(unknown);
        }
    }
    if of.is_empty() {
        return v;
    }
    let (mut left, mut every) = (vec![v], true);
    while let Some(v) = left.pop() {
        match text::pieces(store, mem, v) {
            text::Made::Known => {}
            text::Made::Of(part) => {
                let part = Value::handle::<{ tag::UNKNOWN }, _>(part);
                every &= holds(mem, part) == Holds::ForEvery;
            }
            text::Made::Other(part) => {
                let part = Value::handle::<{ tag::UNKNOWN }, _>(part);
                every &= known(mem, part).is_some();
            }
            text::Made::Join(one, two) => left.extend([two, one]),
            text::Made::Cut(from, _) => {
                every &= text::says_places(store, mem, v);
                left.push(from);
            }
            text::Made::Decoded(from, _) => left.push(from),
        }
    }
    let whole = derived(mem, &of, v);
    if let Some(r) = as_unknown(whole) {
        always(mem, whole, Sort::Text);
        mem.edit(r).for_every = u16::from(every);
    }
    whole
}

/// What a question about the value says. A value the path knows is the same on every path with the same answers.
pub fn holds(mem: &Mem, v: Value) -> Holds {
    if known(mem, v).is_some() || as_unknown(v).is_some_and(|r| mem.get(r).for_every != 0) {
        Holds::ForEvery
    } else {
        Holds::AtHand
    }
}

/// The question to ask for `question`, and whether its answer is the other one: where it is about a true or false that is
/// itself an answer, the question behind that.
pub fn behind(store: &Store, mem: &Mem, question: Question) -> (Question, bool) {
    if let Some(behind) = of_part(store, mem, question) {
        return behind;
    }
    let (v, negated) = match question {
        Question::Truth(v) => (v, false),
        Question::Compare(compare, a, b) => {
            let unequal = match compare {
                Compare::Equal | Compare::StrictEqual => false,
                Compare::NotEqual | Compare::StrictNotEqual => true,
                _ => return (question, false),
            };
            if let Some(question) = of_word(mem, a, b).or_else(|| of_word(mem, b, a)) {
                return (question, unequal);
            }
            if let Some(question) = of_number(store, mem, a, b) {
                let (question, turned) = of_part(store, mem, question).unwrap_or((question, false));
                return (question, unequal != turned);
            }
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
        Question::Nullish(_) | Question::Match(..) | Question::Json(_) | Question::Is(..) => {
            return (question, false);
        }
    };
    let asked = as_unknown(v).and_then(|r| mem.get(r).asked.some());
    let Some(asked) = asked.map(|r| mem.get(r)) else {
        return (question, false);
    };
    let behind = match asked.how {
        0 => Question::Truth(asked.a),
        JSON => Question::Json(asked.a),
        IS..WORD => Question::Is(asked.a, SORTS[(asked.how - IS) as usize]),
        WORD | SAID => return (question, false),
        MATCH.. => {
            let at = asked.b.as_int().expect("a match begins at a unit");
            Question::Match(asked.how - MATCH, asked.a, at as u32)
        }
        how => Question::Compare(COMPARES[how as usize - 1], asked.a, asked.b),
    };
    // The path may know more of a place by now than when it was asked.
    let (behind, turned) = of_part(store, mem, behind).unwrap_or((behind, false));
    (behind, (negated != (asked.negated != 0)) != turned)
}

/// The question about a text that is behind one about its length, a place in it or the code of a unit.
fn of_part(store: &Store, mem: &Mem, question: Question) -> Option<(Question, bool)> {
    measure::behind(store, mem, question).or_else(|| codes::behind(store, mem, question))
}

/// What it asks to compare `word`, which `typeof` said of a value in JSON, with a known one.
fn of_word(mem: &Mem, word: Value, with: Value) -> Option<Question> {
    let asked = mem.get(mem.get(as_unknown(word)?).asked.some()?);
    let sort = Sort::of_word(Name(known(mem, with)?.as_name()?))?;
    (asked.how == WORD).then_some(Question::Is(asked.a, sort))
}

/// Whether the text is one that `typeof` says of no value that JSON has, as `function`, and the word what it says of such a one.
fn is_no_word(mem: &Mem, word: Value, with: Value) -> bool {
    let asked = as_unknown(word).and_then(|r| mem.get(r).asked.some());
    let is_word = asked.is_some_and(|r| mem.get(r).how == WORD);
    let with = known(mem, with).filter(|_| is_word);
    let name = with.and_then(|with| with.as_name());
    name.is_some_and(|name| Sort::of_word(Name(name)).is_none())
}

/// Whether the one is a value in JSON that nobody knows, and the other a symbol, or an object that the page has: another than any that comes of
/// the text. A loose comparison may still find what the object is made a primitive to.
fn is_no_json(mem: &Mem, v: Value, with: Value, is_strict: bool) -> bool {
    let with = known(mem, with).filter(|_| spot::of(mem, v).is_some());
    with.is_some_and(|with| with.as_symbol().is_some() || is_strict && with.as_object().is_some())
}

/// The unknown number that a text was made of by ToString, if it was.
pub fn number_of(mem: &Mem, text: Value) -> Option<Value> {
    let asked = mem.get(mem.get(as_unknown(text)?).asked.some()?);
    (asked.how == SAID).then_some(asked.a)
}

/// Says of a text that it is what ToString gives for an unknown number, so that a comparison with it asks for the number.
pub fn is_said_of(mem: &mut Mem, text: Value, number: Value) {
    if let Some(r) = as_unknown(text) {
        let (asked, new) = mem.make::<Asked>(0);
        (new.how, new.a, new.b) = (SAID, number, Value::HOLE);
        mem.edit(r).asked = asked;
    }
}

/// The number that a text says as ToString does, or none.
pub fn canonical(store: &Store, mem: &Mem, text: Value) -> Option<f64> {
    let number = number::of_text(store, mem, text);
    let is_said = number::text(number) == text::whole(store, mem, text).to_string();
    is_said.then_some(number)
}

/// What it asks to compare the text of an unknown number with another text: the numbers are the same, or never are.
fn of_number(store: &Store, mem: &Mem, a: Value, b: Value) -> Option<Question> {
    let equal = |a, b| Question::Compare(Compare::StrictEqual, a, b);
    let (number, other) = match (number_of(mem, a), number_of(mem, b)) {
        (Some(a), Some(b)) if a == b => return Some(equal(Value::NULL, Value::NULL)),
        (Some(a), Some(b)) => return Some(equal(a, b)),
        (Some(number), None) => (number, b),
        (None, Some(number)) => (number, a),
        (None, None) => return None,
    };
    let other = known(mem, other).filter(|v| text::is_text(*v))?;
    match canonical(store, mem, other) {
        // No comparison finds NaN.
        Some(other) if other.is_nan() => None,
        Some(other) => Some(equal(number, Value::number(other))),
        None => Some(equal(Value::NULL, Value::UNDEFINED)),
    }
}

/// ECMAScript §13.5.3 The typeof Operator.
pub fn type_of(mem: &mut Mem, v: Value) -> Value {
    if as_unknown(v).is_none() {
        return operate::type_of(mem, v);
    }
    if let Some(word) = sort(mem, v).and_then(Sort::word) {
        return Value::name(word.0);
    }
    let word = operate(mem, [v], |mem, [v]| Ok(operate::type_of(mem, v)));
    let word = word.expect("every value has a type");
    if let (Some(r), true) = (as_unknown(word), spot::of(mem, v).is_some()) {
        let (asked, new) = mem.make::<Asked>(0);
        (new.how, new.a, new.b) = (WORD, v, Value::HOLE);
        mem.edit(r).asked = asked;
    }
    word
}

/// The answer to `question` where the path knows its values or was asked it before.
#[track_caller]
pub fn fixed(store: &Store, mem: &Mem, question: Question) -> Option<bool> {
    if let Some(known) = question.map(|v| known(mem, v)) {
        // An answer that was kept is one that did not throw, whatever the path learned of its values since.
        return Some(known.of_known(store, mem).unwrap_or(false));
    }
    let of = match question {
        Question::Is(v, _) | Question::Nullish(v) => sort(mem, v),
        _ => None,
    };
    if let Question::Compare(compare @ (Compare::Equal | Compare::NotEqual), a, b) = question {
        // §7.2.13 IsLooselyEqual ( x, y ): undefined and null are equal to themselves and each other alone.
        let is_nullish = |v: Value| match known(mem, v) {
            Some(v) if v.as_object().is_some() => None,
            Some(v) => Some(v == Value::UNDEFINED || v == Value::NULL),
            None => sort(mem, v).map(|of| of == Sort::Nothing),
        };
        if let (Some(a), Some(b)) = (is_nullish(a), is_nullish(b))
            && (a || b)
        {
            return Some((a && b) == (compare == Compare::Equal));
        }
    }
    if let Question::Compare(compare, a, b) = question
        && [(a, b), (b, a)].into_iter().any(|(v, with)| {
            let is_strict = matches!(compare, Compare::StrictEqual | Compare::StrictNotEqual);
            is_no_word(mem, v, with) || is_no_json(mem, v, with, is_strict)
        })
    {
        match compare {
            Compare::Equal | Compare::StrictEqual => return Some(false),
            Compare::NotEqual | Compare::StrictNotEqual => return Some(true),
            _ => {}
        }
    }
    if let Question::Compare(Compare::StrictEqual | Compare::StrictNotEqual, a, b) = question {
        // §7.2.14 IsStrictlyEqual ( x, y ): values of two types are never equal.
        let is_plain =
            |v: Value| known(mem, v).is_some() && !matches!(operate::kind(v), Kind::Unknown(_));
        let differ = match (sort(mem, a), sort(mem, b)) {
            (Some(a), Some(b)) => a != b,
            (None, Some(_)) => is_plain(a),
            (Some(_), None) => is_plain(b),
            (None, None) => false,
        };
        if differ {
            return Some(matches!(
                question,
                Question::Compare(Compare::StrictNotEqual, ..)
            ));
        }
    }
    match (question, of) {
        (Question::Is(_, sort), Some(of)) if of.says(sort).is_some() => return of.says(sort),
        (Question::Nullish(_), Some(of)) => return Some(of == Sort::Nothing),
        _ => {}
    }
    // What was asked and kept is the question behind it.
    let (question, negated) = behind(store, mem, question);
    let answer = match question.map(|v| known(mem, v)) {
        Some(known) => known.of_known(store, mem).unwrap_or(false),
        None => codes::fixed(store, mem, question)
            .or_else(|| differs(store, mem, question))
            .or_else(|| settled(mem, question))?,
    };
    Some(answer != negated)
}

/// The answer where an unknown is compared with a value that it cannot be, by what the path settled of its truth or that something is there.
fn differs(store: &Store, mem: &Mem, question: Question) -> Option<bool> {
    if !matches!(question, Question::Compare(..) | Question::Nullish(_)) {
        return None;
    }
    let (unknown, compare, other, negated) = normal(mem, question);
    let v = Value::handle::<{ tag::UNKNOWN }, _>(unknown);
    let other = known(mem, other)?;
    let is_none = matches!(other, Value::UNDEFINED | Value::NULL);
    let is_other = match (compare, mem.get(unknown).truth) {
        (Compare::StrictEqual, truth) if truth != 0 => {
            operate::truthy(store, mem, other)? != (truth == 2)
        }
        (Compare::Equal, 2) => is_none,
        _ => false,
    };
    let is_there = || settled(mem, Question::Is(v, Sort::Nothing)) == Some(false);
    let is_other =
        is_other || compare == Compare::StrictEqual && other == Value::UNDEFINED && is_there();
    is_other.then_some(negated)
}

/// The answer to `question` as a value, or with `negated` the other one: true or false where the path knows it, or else an
/// unknown that remembers the question.
#[track_caller]
pub fn answer(store: &Store, mem: &mut Mem, question: Question, negated: bool) -> Value {
    let (question, turned) = behind(store, mem, question);
    let negated = negated != turned;
    if let Some(answer) = fixed(store, mem, question) {
        return Value::boolean(answer != negated);
    }
    let (how, a, b) = match question {
        Question::Truth(v) => (0, v, Value::HOLE),
        Question::Nullish(_) => unreachable!("no operator gives this answer as a value"),
        Question::Compare(compare, a, b) => (compare as u32 + 1, a, b),
        Question::Match(pattern, v, at) => (MATCH + pattern, v, Value::int(at as i32)),
        Question::Json(v) => (JSON, v, Value::HOLE),
        Question::Is(v, sort) => (IS + sort as u32, v, Value::HOLE),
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
    unknown.always = Sort::Boolean as u16 + 1;
    Value::handle::<{ tag::UNKNOWN }, _>(r)
}

/// The answer to `question` on this path, if its values or an earlier answer fix it, or the driver just gave one, which
/// the path then holds to.
#[track_caller]
#[inline(never)]
pub fn ask(store: &Store, mem: &mut Mem, path: Ref<Path>, question: Question) -> Option<bool> {
    let (question, negated) = behind(store, mem, question);
    if let Some(answer) = fixed(store, mem, question) {
        if question
            .likely(store, mem)
            .is_some_and(|likely| likely != answer)
        {
            let v = match question {
                Question::Truth(v)
                | Question::Nullish(v)
                | Question::Match(_, v, _)
                | Question::Json(v)
                | Question::Is(v, _)
                | Question::Compare(_, v, _) => v,
            };
            let of = if let Question::Match(p, ..) = question {
                text::whole(store, mem, Value::name(store.pattern(p).source.0))
                    .to_string()
                    .chars()
                    .take(40)
                    .collect()
            } else {
                format!("{question:?}").chars().take(50).collect::<String>()
            };
            note(format!(
                "fixed {answer} unlike it {of} {}",
                shown(store, mem, v)
            ));
        }
        return Some(answer != negated);
    }
    let answer = std::mem::take(&mut mem.edit(path).answer);
    if answer == 0 {
        return None;
    }
    let yes = answer == 2;
    settle(store, mem, question, yes != negated);
    Some(yes)
}

/// The question with the unknown first and without a negation, whether its answer is the negated one, and the unknown.
fn normal(mem: &Mem, question: Question) -> (Ref<Unknown>, Compare, Value, bool) {
    let (compare, a, b) = match question {
        Question::Truth(_) | Question::Match(..) | Question::Json(_) | Question::Is(..) => {
            unreachable!("a question that compares nothing")
        }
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
    (
        as_unknown(b).expect("a question of known values is answered before"),
        turned(compare),
        a,
        negated,
    )
}

/// `b compare a` for `a compare b`.
pub fn turned(compare: Compare) -> Compare {
    match compare {
        Compare::Less => Compare::Greater,
        Compare::LessEqual => Compare::GreaterEqual,
        Compare::Greater => Compare::Less,
        Compare::GreaterEqual => Compare::LessEqual,
        same => same,
    }
}

/// Between which numbers a place in a text lies, both included.
pub(crate) fn ends(mem: &Mem, r: Ref<Unknown>) -> (f64, f64) {
    let unknown = mem.get(r);
    if let Some(number) = unknown.settled.as_number() {
        return (number, number);
    }
    let domain = unknown.domain.some().map(|r| mem.get(r));
    let domain = domain.expect("a place begins with its least number");
    (domain.low, domain.high)
}

/// Makes the unknown a place in a text, which is `least` or more.
pub(crate) fn at_least(mem: &mut Mem, r: Ref<Unknown>, least: f64) {
    let domain = domain(mem, r);
    let domain = mem.edit(domain);
    (domain.may_be_nan, domain.low, domain.high) = (0, least, f64::from(u32::MAX));
}

/// The number that the path has settled the unknown to be.
pub(crate) fn settled_number(mem: &Mem, r: Ref<Unknown>) -> Option<f64> {
    mem.get(r).settled.as_number()
}

/// The number an order compares an unknown with, if the question is one that an interval answers.
fn bound(mem: &Mem, compare: Compare, other: Value) -> Option<f64> {
    let order = !matches!(compare, Compare::Equal | Compare::StrictEqual);
    known(mem, other)
        .filter(|_| order)
        .and_then(Value::as_number)
}

/// The answer to a question that `asked` holds under these two.
///
/// Residual: the questions in `asked` are looked through one by one, so an unknown compared with many different values
/// costs their number at each. The diff that builds the heap's map looks them up; until then a `switch` of n cases
/// over one unknown takes n^2 steps that nobody is charged for.
fn found(mem: &Mem, unknown: Ref<Unknown>, how: u32, other: Value) -> Option<bool> {
    let asked = *mem.get(mem.get(unknown).domain.some()?).asked;
    let at = |i| asked.get(mem, i).expect("questions are kept in threes");
    let same = |i: &u32| at(*i) == Value::int(how as i32) && at(*i + 1) == other;
    let found = (0..asked.len()).step_by(3).find(same)?;
    Some(at(found + 2) == Value::TRUE)
}

/// Keeps the answer for `found`.
fn keep(mem: &mut Mem, unknown: Ref<Unknown>, how: u32, other: Value, yes: bool) {
    let domain = domain(mem, unknown);
    let mut asked = std::mem::take(&mut mem.edit(domain).asked);
    for v in [Value::int(how as i32), other, Value::boolean(yes)] {
        asked = asked.push(mem, v);
    }
    mem.edit(domain).asked = asked;
}

/// Says that an unknown number is none outside of these, both ends included, whatever comes from outside.
pub fn lies(mem: &mut Mem, v: Value, low: f64, high: f64) {
    if let Some(r) = as_unknown(v) {
        let domain = domain(mem, r);
        let of = mem.edit(domain);
        (of.may_be_nan, of.low, of.high) = (0, low, high);
    }
}

fn domain(mem: &mut Mem, unknown: Ref<Unknown>) -> Ref<Domain> {
    mem.get(unknown).domain.some().unwrap_or_else(|| {
        let (r, new) = mem.make::<Domain>(0);
        (new.may_be_nan, new.low, new.high) = (1, f64::NEG_INFINITY, f64::INFINITY);
        mem.edit(unknown).domain = r;
        r
    })
}

/// What the path has settled already.
fn settled(mem: &Mem, question: Question) -> Option<bool> {
    if let Question::Truth(v) = question {
        let of = mem.get(as_unknown(v)?);
        // Every value that is no truth is 0 as a number, or none.
        let is_beyond = |of: Ref<Domain>| {
            let of = mem.get(of);
            of.may_be_nan == 0 && (of.low > 0.0 || of.high < 0.0)
        };
        let has_truth = of.truth != 0 || of.domain.some().is_some_and(is_beyond);
        return has_truth.then_some(of.truth != 1);
    }
    if let Question::Match(pattern, v, at) = question {
        return found(mem, as_unknown(v)?, MATCH + pattern, Value::int(at as i32));
    }
    if let Question::Json(v) = question {
        return found(mem, as_unknown(v)?, JSON, Value::HOLE);
    }
    if let Question::Is(v, sort) = question {
        let answer = |sort: Sort| found(mem, as_unknown(v)?, IS + sort as u32, Value::HOLE);
        let is = SORTS.into_iter().filter(|is| answer(*is) == Some(true));
        let by_another = is.filter_map(|is| is.says(sort)).next();
        let is_left_out = |r| leaves_out(mem, r, sort).then_some(false);
        return answer(sort)
            .or(by_another)
            .or_else(|| is_left_out(as_unknown(v)?));
    }
    let (unknown, compare, other, negated) = normal(mem, question);
    if let Some(k) = bound(mem, compare, other) {
        let domain = mem.get(mem.get(unknown).domain.some()?);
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
    Some(found(mem, unknown, compare as u32 + 1, other)? != negated)
}

/// Whether what the path settled of a value in a JSON text by other questions leaves this sort out.
fn leaves_out(mem: &Mem, r: Ref<Unknown>, sort: Sort) -> bool {
    let of = mem.get(r);
    let equals = |compare: Compare, other| found(mem, r, compare as u32 + 1, other);
    let is_nullish = equals(Compare::Equal, Value::NULL);
    match sort {
        Sort::Nothing => {
            // The whole text has a value.
            let is_whole = |spot: Ref<Spot>| mem.get(spot).above.is_none();
            of.truth == 2
                || is_nullish == Some(false)
                || equals(Compare::StrictEqual, Value::UNDEFINED) == Some(false)
                || of.spot.some().is_some_and(is_whole)
        }
        Sort::Object => is_nullish == Some(false) && of.truth == 1,
        Sort::List | Sort::Members => {
            let is_object = found(mem, r, IS + Sort::Object as u32, Value::HOLE);
            of.truth == 1 || is_nullish == Some(true) || is_object == Some(false)
        }
        Sort::Text | Sort::Number | Sort::Boolean => is_nullish == Some(true),
    }
}

/// Whether nothing that the path settled of a value in a JSON text says that it is not null.
pub fn may_be_null(store: &Store, mem: &Mem, v: Value) -> bool {
    let is = |question| fixed(store, mem, question) != Some(false);
    is(Question::Compare(Compare::StrictEqual, v, Value::NULL))
        && is(Question::Nullish(v))
        && is(Question::Is(v, Sort::Object))
        && as_unknown(v).is_some_and(|r| mem.get(r).truth != 2)
}

/// Every other value was left out by what the path settled of it.
pub fn settles_null(mem: &mut Mem, v: Value) {
    let r = as_unknown(v).expect("a question of known values is answered before");
    mem.edit(r).settled = Value::NULL;
}

/// A place is a whole number, so the ends of what it may be are too, and where they meet it is known.
fn whole_number(mem: &mut Mem, r: Ref<Unknown>, domain: Ref<Domain>) {
    let d = mem.edit(domain);
    if std::mem::take(&mut d.high_open) != 0 {
        d.high -= 1.0;
    }
    if std::mem::take(&mut d.low_open) != 0 {
        d.low += 1.0;
    }
    let (low, high) = (d.low, d.high);
    debug_assert!(low <= high, "a path that no text takes: {low} to {high}");
    if low == high {
        mem.edit(r).settled = Value::number(low);
    }
}

/// Gives an unknown whose example an answer contradicts that the path was given the least value that has all which was settled of it.
fn stands_in(store: &Store, mem: &mut Mem, v: Value, r: Ref<Unknown>) {
    let is = |sort: &Sort| settled(mem, Question::Is(v, *sort)) == Some(true);
    // One with members is an object, and not null.
    let sort = SORTS.into_iter().rev().find(is);
    let truth = mem.get(r).truth;
    let least = match (sort, truth) {
        (Some(Sort::Text), 2) => Value::name(store.name("a").0),
        (Some(Sort::Number), 2) => Value::int(1),
        (Some(Sort::Boolean), 1) => Value::FALSE,
        (Some(sort), _) => sort.least().unwrap_or(Value::HOLE),
        (None, 1) => Value::NULL,
        (None, _) => Value::HOLE,
    };
    let least = match sort {
        Some(Sort::Text) => text::part(store, mem, r, least),
        _ => least,
    };
    mem.edit(r).example = least;
}

pub(crate) fn settle(store: &Store, mem: &mut Mem, question: Question, yes: bool) {
    if codes::learned(store, mem, question, yes) {
        return;
    }
    if let Question::Truth(v) = question {
        let r = as_unknown(v).expect("a question of known values is answered before");
        mem.edit(r).truth = if yes { 2 } else { 1 };
        let shown = spot::of(mem, v).and_then(|_| example(mem, v));
        if shown.is_some_and(|v| operate::truthy(store, mem, v) != Some(yes)) {
            stands_in(store, mem, v, r);
        }
        return;
    }
    if let Question::Match(pattern, v, at) = question {
        let r = as_unknown(v).expect("a question of known values is answered before");
        keep(mem, r, MATCH + pattern, Value::int(at as i32), yes);
        return;
    }
    if let Question::Json(v) = question {
        let r = as_unknown(v).expect("a question of known values is answered before");
        keep(mem, r, JSON, Value::HOLE, yes);
        return;
    }
    if let Question::Is(v, sort) = question {
        let r = as_unknown(v).expect("a question of known values is answered before");
        keep(mem, r, IS + sort as u32, Value::HOLE, yes);
        if yes && sort == Sort::Nothing {
            mem.edit(r).settled = Value::UNDEFINED;
        } else if yes && example(mem, v).is_some_and(|v| !sort.is_of(mem, v)) {
            stands_in(store, mem, v, r);
        } else if sort == Sort::Nothing && mem.get(r).example == Value::UNDEFINED {
            // Something is there of which nothing is at hand.
            mem.edit(r).example = Value::HOLE;
        }
        return;
    }
    let (unknown, compare, other, negated) = normal(mem, question);
    let yes = yes != negated;
    if let (Compare::StrictEqual, true, Some(value)) = (compare, yes, known(mem, other)) {
        match text::is_text(value) {
            true => settles_text(store, mem, unknown, value),
            false => mem.edit(unknown).settled = value,
        }
        return;
    }
    if let Some(k) = bound(mem, compare, other) {
        let domain = domain(mem, unknown);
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
        if mem.get(unknown).measure.some().is_some() {
            whole_number(mem, unknown, domain);
        }
        return;
    }
    keep(mem, unknown, compare as u32 + 1, other, yes);
    let example = mem.get(unknown).example;
    let is_loose = compare == Compare::Equal;
    let is_none = |v| matches!(v, Value::UNDEFINED | Value::NULL);
    let is_same = other == example || is_loose && is_none(other);
    if !yes && is_none(example) && is_same {
        mem.edit(unknown).example = Value::HOLE;
    }
}

impl Path {
    /// Whether an answer was given that no step has taken.
    pub fn is_answered(&self) -> bool {
        self.answer != 0
    }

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
    /// Gives it the text that says of its units that they are the unknown's.
    pub(crate) fn show(&mut self, example: Value) {
        self.example = example;
    }

    /// The value that its own operations gave it, whatever the path has settled it to be since.
    pub fn computed(&self) -> Option<Value> {
        Some(self.example).filter(|v| *v != Value::HOLE)
    }

    /// The unknowns it was made of, the last first, where it has no source.
    ///
    /// Residual: two of them. An operation on more values that a page has a third of outside in names those once `derived` keeps
    /// a list; until then such a value says of the first two alone that they had a part in it.
    pub fn made_of(&self) -> impl Iterator<Item = Ref<Unknown>> {
        [self.second, self.first].into_iter().filter_map(Ref::some)
    }

    pub fn source(&self) -> Option<Name> {
        self.source.as_name().map(Name)
    }
}
