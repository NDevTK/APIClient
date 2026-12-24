//! What a path knows of the texts it read: each question it was asked of one, with the answer it went on with.

use renderer_base::Text;
use renderer_content::code::Compare;
use renderer_heap::{Mem, Value};
use renderer_js::measure::{self, Measured};
use renderer_js::origin::{self, Cutting};
use renderer_js::reads;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::{self, Holds, Question};
use renderer_string_domain::{Interval, Place, Test};
use std::hash::{DefaultHasher, Hash, Hasher};

/// What makes the text a question was about, in the order in which it is put together: see [`origin::Step`].
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Step {
    Known(Text),
    /// What the source holds.
    Of(Name),
    /// Units made of a source's, which another text of it would not have.
    Made(Text),
    Join,
    Cut(Cutting),
    /// The text that it spells with escapes, where a `+` is a space if so.
    Decode {
        plus: bool,
    },
}

/// A question a test of the string domain asks, and its answer.
#[derive(Clone, Debug)]
pub(crate) struct Fact {
    pub test: Test,
    pub yes: bool,
    /// Whether the path was given the answer: the texts it holds do not have it. `Way::with` says so.
    pub given: bool,
    /// `ForEvery` only where [`unknown::made`] found it of the text, and the value it is compared with is known.
    pub holds: Holds,
    pub steps: Vec<Step>,
    /// The number of its question on the path, or `None` for what holds before any. `Way::with` says so.
    pub number: Option<u32>,
    /// The number of the pattern that the question is about.
    pub pattern: Option<u32>,
}

impl Fact {
    pub fn sources(&self) -> impl Iterator<Item = Name> {
        self.steps.iter().filter_map(|step| match step {
            Step::Of(source) => Some(*source),
            _ => None,
        })
    }

    /// Whether both ask the same and have the same answer.
    pub fn is_same(&self, other: &Fact) -> bool {
        self.yes == other.yes && self.test == other.test && self.steps == other.steps
    }

    /// The digest of a path's facts, which it had before this one.
    pub fn digest(&self, before: u64) -> u64 {
        let mut hasher = DefaultHasher::new();
        // Residual: a fact is hashed by how it is printed, which costs its known units at each. The diff that names a long
        // text by its content hashes names.
        (
            before,
            self.yes,
            format!("{:?} {:?}", self.test, self.steps),
        )
            .hash(&mut hasher);
        hasher.finish()
    }

    pub fn is_about(&self, source: Name) -> bool {
        self.sources().any(|of| of == source)
    }
}

/// What a question with that answer says of a text from outside.
pub(crate) enum Said {
    /// Nothing: it is about no such text, or its answer is the same for every text.
    Nothing,
    Fact(Fact),
    /// Something no test of the string domain says yet.
    Untold,
}

/// The numbers `x` with `x compare k`.
fn interval(compare: Compare, k: f64) -> Interval {
    let below = |high_in| Interval {
        low: f64::NEG_INFINITY,
        high: k,
        low_in: true,
        high_in,
    };
    let above = |low_in| Interval {
        low: k,
        high: f64::INFINITY,
        low_in,
        high_in: true,
    };
    match compare {
        Compare::Less => below(false),
        Compare::LessEqual => below(true),
        Compare::Greater => above(false),
        Compare::GreaterEqual => above(true),
        _ => Interval {
            low: k,
            high: k,
            low_in: true,
            high_in: true,
        },
    }
}

/// What it says of a text that a place in it is one of these numbers, and whether that is said by the other answer; or `None`
/// where no test says it.
fn placed(
    store: &Store,
    mem: &Mem,
    of: Measured,
    compare: Compare,
    k: f64,
) -> Option<(Test, bool)> {
    let of_root = k - f64::from(of.plus);
    let all = (f64::NEG_INFINITY, f64::INFINITY);
    let ((low, high), yes) = match compare {
        Compare::Less => ((all.0, of_root.ceil() - 1.0), true),
        Compare::LessEqual => ((all.0, of_root.floor()), true),
        Compare::Greater => ((of_root.floor() + 1.0, all.1), true),
        Compare::GreaterEqual => ((of_root.ceil(), all.1), true),
        Compare::Equal | Compare::StrictEqual => ((of_root.ceil(), of_root.floor()), true),
        Compare::NotEqual | Compare::StrictNotEqual => ((of_root.ceil(), of_root.floor()), false),
    };
    let Some(sought) = of.sought else {
        let (least, most) = (low.max(0.0) as u32, high as u32);
        // None is more than all there are.
        let (least, most) = if high < 0.0 { (1, 0) } else { (least, most) };
        return Some((Test::Length { least, most }, yes));
    };
    let text = text::whole(store, mem, sought);
    let first = |least, most| Test::Holds {
        text: text.clone(),
        place: Place::First {
            from: 0,
            least,
            most,
        },
    };
    if high < -1.0 {
        return Some((first(1, 0), yes));
    }
    if low > -1.0 {
        return Some((first(low as u32, high as u32), yes));
    }
    // Nowhere, or no later than that.
    Some((first((high + 1.0) as u32, u32::MAX), !yes))
}

pub(crate) fn said(store: &Store, mem: &Mem, question: Question, yes: bool) -> Said {
    let (question, negated) = unknown::behind(mem, question);
    let yes = yes != negated;
    // The text asked about, if the value is a text that some unknown has a part in.
    let of_outside = |v: Value| {
        if unknown::known(mem, v).is_some() {
            return None;
        }
        let example = unknown::example(mem, v).filter(|v| text::is_text(*v))?;
        let holds = unknown::holds(mem, v);
        let steps: Vec<_> = steps(store, mem, example);
        let outside = steps
            .iter()
            .any(|step| matches!(step, Step::Of(_) | Step::Made(_)));
        outside.then_some((steps, holds))
    };
    let about = |v, test| {
        of_outside(v).map_or(Said::Nothing, |(steps, holds)| {
            Said::Fact(Fact {
                test,
                yes,
                given: false,
                holds,
                steps,
                number: None,
                pattern: None,
            })
        })
    };
    if let Question::Compare(compare, a, b) = question {
        let (compare, of, other) = match (measure::measured(mem, a), measure::measured(mem, b)) {
            (Some(of), None) => (compare, Some(of), b),
            (None, Some(of)) => (unknown::turned(compare), Some(of), a),
            (None, None) => (compare, None, a),
            (Some(_), Some(_)) => return Said::Untold,
        };
        if let Some(of) = of {
            let k = unknown::known(mem, other).and_then(renderer_heap::Value::as_number);
            let said = k.and_then(|k| placed(store, mem, of, compare, k));
            let Some((test, same)) = said else {
                return Said::Untold;
            };
            return match about(of.of, test) {
                Said::Fact(fact) => Said::Fact(Fact {
                    yes: yes == same,
                    ..fact
                }),
                other => other,
            };
        }
    }
    let (compare, (steps, holds), other) = match question {
        // ECMAScript §7.1.2 ToBoolean: every text but the empty one is true.
        Question::Truth(v) => {
            let test = Test::Length {
                least: 1,
                most: u32::MAX,
            };
            return about(v, test);
        }
        Question::Nullish(_) => return Said::Nothing,
        Question::Match(_, _, 1..) => return Said::Untold,
        Question::Json(v) => return about(v, Test::Json),
        // A text that has a decoding: the stage that decodes holds that by itself, whatever the decoding is.
        Question::Match(pattern, v, 0) if yes && pattern == reads::spells(store) => {
            let any = Test::Length {
                least: 0,
                most: u32::MAX,
            };
            return match about(v, any) {
                Said::Fact(mut fact) => {
                    fact.steps.push(Step::Decode { plus: false });
                    fact.pattern = Some(pattern);
                    Said::Fact(fact)
                }
                other => other,
            };
        }
        Question::Match(pattern, v, 0) => {
            let made = store.pattern(pattern).made().map(|made| &made.program);
            let Some(Ok(program)) = made else {
                unreachable!("a match is asked of a pattern that has a program")
            };
            return match about(v, Test::Pattern(program.clone())) {
                Said::Fact(fact) => Said::Fact(Fact {
                    pattern: Some(pattern),
                    ..fact
                }),
                other => other,
            };
        }
        Question::Compare(compare, a, b) => match (of_outside(a), of_outside(b)) {
            (Some(of), None) => (compare, of, b),
            (None, Some(of)) => (unknown::turned(compare), of, a),
            (None, None) => return Said::Nothing,
            (Some(_), Some(_)) => return Said::Untold,
        },
    };
    let holds = match unknown::known(mem, other) {
        Some(_) => holds,
        None => Holds::AtHand,
    };
    let Some(other) = unknown::example(mem, other) else {
        return Said::Untold;
    };
    let equal = matches!(compare, Compare::Equal | Compare::StrictEqual);
    let unequal = matches!(compare, Compare::NotEqual | Compare::StrictNotEqual);
    if text::is_text(other) {
        // ECMAScript §7.2.13 IsLessThan of two texts asks for their order.
        if !(equal || unequal) {
            return Said::Untold;
        }
        let test = Test::Equal(text::whole(store, mem, other));
        return Said::Fact(Fact {
            test,
            yes: yes == equal,
            given: false,
            holds,
            steps,
            number: None,
            pattern: None,
        });
    }
    let strict = matches!(compare, Compare::StrictEqual | Compare::StrictNotEqual);
    let Some(k) = other.as_number().filter(|k| !strict && !k.is_nan()) else {
        // A text is never a number, `undefined` or `null`, and nothing compares with NaN.
        return Said::Nothing;
    };
    let interval = interval(compare, k);
    Said::Fact(Fact {
        test: Test::Number {
            interval,
            nan: false,
        },
        yes: yes != unequal,
        given: false,
        holds,
        steps,
        number: None,
        pattern: None,
    })
}

pub(crate) fn steps(store: &Store, mem: &Mem, v: Value) -> Vec<Step> {
    let steps = origin::steps(store, mem, v).into_iter();
    steps
        .map(|step| match step {
            origin::Step::Known(text) => Step::Known(text),
            origin::Step::Of(source) => Step::Of(source),
            origin::Step::Made(text) => Step::Made(text),
            origin::Step::Join => Step::Join,
            origin::Step::Cut(places) => Step::Cut(places),
            origin::Step::Decode { plus } => Step::Decode { plus },
        })
        .collect()
}
