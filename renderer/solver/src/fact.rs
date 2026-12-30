//! What a path knows of the texts it read: each question it was asked of one, with the answer it went on with.

use renderer_base::{Text, json};
use renderer_content::code::Compare;
use renderer_heap::{Mem, Ref, Value};
use renderer_js::measure::{self, Measured};
use renderer_js::operate::{self, Kind};
use renderer_js::origin::{self, Cutting};
use renderer_js::reads;
use renderer_js::spot::{self, Sort, Spot};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::{self, Holds, Question};
use renderer_string_domain::{Interval, Place, Test};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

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

/// The value at a place of a JSON text. Where it is a text the solver has a source for it, whose text goes into the JSON when it is
/// found: so a long reply is no part of what is asked of its members.
#[derive(Clone, Debug)]
pub(crate) struct Held {
    pub name: Name,
    /// What makes the JSON.
    pub steps: Rc<[Step]>,
    /// RFC 6901 JSON Pointer.
    pub pointer: String,
    /// Whether it is a member that the page asked for by no name, as one more than those that it knows.
    pub is_further: bool,
}

impl Held {
    /// Whether its JSON is what this source holds.
    pub fn is_of(&self, is: impl Fn(Name) -> bool) -> bool {
        matches!(&self.steps[..], [Step::Of(source)] if is(*source))
    }

    pub fn sources(&self) -> impl Iterator<Item = Name> {
        sources(&self.steps)
    }
}

/// A question about a value in JSON that no test of a text says, and its answer.
#[derive(Clone, Debug)]
pub(crate) struct Wanted {
    pub held: Rc<Held>,
    /// The values whose text its JSON is made of, those that others stand in first.
    pub around: Box<[Rc<Held>]>,
    pub what: Asks,
    pub yes: bool,
    pub given: bool,
    pub number: Option<u32>,
    /// What stands there on the path, as JSON, or `None` where nothing does.
    pub is: Option<Text>,
}

/// What is asked of a value in JSON.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Asks {
    Truth,
    Nullish,
    Is(Sort),
    /// Compared with a value that is no text, or that is one where none stands there: as JSON, or `None` for undefined.
    Compare(Compare, Option<Text>),
}

impl Wanted {
    /// Whether the value is one that the page has, and not none.
    pub fn is_literal(&self) -> bool {
        let Asks::Compare(compare, Some(other)) = &self.what else {
            return false;
        };
        let equal = matches!(compare, Compare::Equal | Compare::StrictEqual);
        let unequal = matches!(compare, Compare::NotEqual | Compare::StrictNotEqual);
        (self.yes && equal || !self.yes && unequal) && *other != Text::from("null")
    }
}

/// What a path learns from an answer.
#[derive(Clone, Debug)]
pub(crate) enum Learned {
    Text(Fact),
    Value(Wanted),
}

impl Learned {
    /// The values in JSON whose texts it is about, those that others stand in first. A value that is no text has no source of its own: a path asks
    /// one at each round of a loop, and what it learned of it is all that it knows.
    pub fn held(&self) -> &[Rc<Held>] {
        match self {
            Learned::Text(fact) => &fact.held,
            Learned::Value(wanted) => &wanted.around,
        }
    }

    /// The value in JSON that it is about.
    pub fn member(&self) -> Option<Name> {
        match self {
            Learned::Text(fact) => fact.held.last().map(|of| of.name),
            Learned::Value(wanted) => Some(wanted.held.name),
        }
    }
}

fn sources(steps: &[Step]) -> impl Iterator<Item = Name> {
    steps.iter().filter_map(|step| match step {
        Step::Of(source) => Some(*source),
        _ => None,
    })
}

impl Wanted {
    /// The same as [`Fact::is_sought`] for a value that is no text.
    pub fn is_found(&self) -> bool {
        let equals = matches!(
            self.what,
            Asks::Compare(Compare::Equal | Compare::StrictEqual, _)
        );
        let differs = matches!(
            self.what,
            Asks::Compare(Compare::NotEqual | Compare::StrictNotEqual, _)
        );
        !self.given && (equals && self.yes || differs && !self.yes)
    }

    pub fn digest(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        (self.yes, self.held.name).hash(&mut hasher);
        match &self.what {
            Asks::Truth => 0u8.hash(&mut hasher),
            Asks::Nullish => 1u8.hash(&mut hasher),
            Asks::Is(sort) => (2u8, sort).hash(&mut hasher),
            Asks::Compare(compare, with) => (3u8, *compare as u8, with).hash(&mut hasher),
        }
        hasher.finish()
    }

    /// The status that has the answer, of those that servers give most and then of all, the first before the next. None where none has it.
    pub fn status(&self) -> Option<Option<Text>> {
        const USUAL: [u16; 6] = [200, 401, 403, 404, 500, 302];
        let has = |status: &u16| {
            let status = &f64::from(*status);
            let (compare, with) = match &self.what {
                Asks::Truth | Asks::Is(Sort::Number) => return self.yes,
                Asks::Nullish | Asks::Is(_) => return !self.yes,
                Asks::Compare(compare, with) => (compare, with),
            };
            let with = with.as_ref().map(ToString::to_string);
            let k = with.and_then(|with| with.parse::<f64>().ok());
            let k = k.unwrap_or(f64::NAN);
            let is = match compare {
                Compare::Less => *status < k,
                Compare::LessEqual => *status <= k,
                Compare::Greater => *status > k,
                Compare::GreaterEqual => *status >= k,
                Compare::Equal | Compare::StrictEqual => *status == k,
                Compare::NotEqual | Compare::StrictNotEqual => *status != k,
            };
            is == self.yes
        };
        let status = USUAL.into_iter().chain(200..600).find(has)?;
        Some(Some(Text::from(&status.to_string()[..])))
    }

    /// The answer to that of one of [`OPEN`], as JSON, or `None` where this does not say it.
    fn answer(&self, one: &str) -> Option<bool> {
        let sort = match one {
            "\"\"" => Sort::Text,
            "true" => Sort::Boolean,
            "null" => Sort::Object,
            "{}" => Sort::Members,
            "[null]" => Sort::List,
            _ => Sort::Number,
        };
        Some(match &self.what {
            Asks::Truth => !matches!(one, "\"\"" | "null"),
            Asks::Nullish => one == "null",
            Asks::Is(of) => sort == *of || *of == Sort::Object && one.starts_with(['{', '[']),
            Asks::Compare(Compare::Equal | Compare::StrictEqual, with) => {
                with.as_ref().is_some_and(|with| *with == Text::from(one))
            }
            Asks::Compare(Compare::NotEqual | Compare::StrictNotEqual, with) => {
                with.as_ref().is_none_or(|with| *with != Text::from(one))
            }
            Asks::Compare(..) => return None,
        })
    }

    /// The same as [`Wanted::literal`] where the page asks only that the value is none of a kind: the first of [`OPEN`] that has all answers which the path
    /// gave of it. `before`: what it was asked before.
    pub fn open_literal<'a>(
        &'a self,
        before: impl Iterator<Item = &'a Wanted>,
    ) -> Option<&'static str> {
        let null = Text::from("null");
        let is_open = match &self.what {
            // JSON's own code asks whether anything stands there, and what it writes is no use of the value.
            Asks::Is(Sort::Nothing) => false,
            Asks::Nullish | Asks::Is(_) => !self.yes,
            Asks::Compare(Compare::Equal | Compare::StrictEqual, with) => {
                !self.yes && with.as_ref().is_none_or(|with| *with == null)
            }
            Asks::Compare(Compare::NotEqual | Compare::StrictNotEqual, with) => {
                self.yes && with.as_ref().is_none_or(|with| *with == null)
            }
            Asks::Truth | Asks::Compare(..) => false,
        };
        let all = before.filter(|of| of.held.name == self.held.name);
        let all: Vec<&Wanted> = all.chain([self]).filter(|_| is_open).collect();
        let has = |one: &&str| {
            let mut all = all.iter();
            all.all(|of| of.answer(one).is_none_or(|answer| answer == of.yes))
        };
        OPEN.into_iter().find(|one| is_open && has(one))
    }

    /// A value that has the answer, as JSON, `Some(None)` for none at all; or `None` where nothing of JSON has it. `is_far`: of the numbers above one
    /// that is as far from zero again.
    pub fn literal(&self, is_far: bool) -> Option<Option<Text>> {
        let json = |text: &str| Some(Some(Text::from(text)));
        let is = self.is.as_ref().map(ToString::to_string);
        let number = is.as_deref().and_then(|is| is.parse::<f64>().ok());
        match &self.what {
            Asks::Truth if self.yes => json("true"),
            Asks::Truth if number.is_some() => json("0"),
            Asks::Truth => json("false"),
            Asks::Nullish if self.yes => json("null"),
            Asks::Nullish => json("{}"),
            Asks::Is(sort) if self.yes => match sort {
                Sort::Text => json("\"\""),
                Sort::Number => json("1"),
                Sort::Boolean => json("true"),
                Sort::Nothing => Some(None),
                Sort::Object | Sort::Members => json("{}"),
                Sort::List => json("[null]"),
            },
            Asks::Is(_) => json("null"),
            Asks::Compare(compare, with) => {
                let (compare, yes) = match compare {
                    Compare::NotEqual | Compare::StrictNotEqual => (Compare::Equal, !self.yes),
                    Compare::StrictEqual => (Compare::Equal, self.yes),
                    compare => (*compare, self.yes),
                };
                let of = with.as_ref().map(ToString::to_string);
                let k = of.as_deref().and_then(|of| of.parse::<f64>().ok());
                let near = |by: f64| k.and_then(|k| json(&renderer_js::number::text(k + by)));
                let above = |k: f64| match is_far && k > f64::from(NEAR) {
                    true => 2.0 * k,
                    false => k,
                };
                let from =
                    |by: f64| k.and_then(|k| json(&renderer_js::number::text(above(k + by))));
                match (compare, yes) {
                    (Compare::Equal, true) => Some(with.clone()),
                    (Compare::Equal, false) if k.is_some() => near(1.0),
                    (Compare::Equal, false) if of.as_deref() == Some("null") => json("{}"),
                    (Compare::Equal, false) if of.is_none() => json("null"),
                    (Compare::Equal, false) => json("null"),
                    (Compare::Less, true) | (Compare::GreaterEqual, false) => near(-1.0),
                    (Compare::Greater, true) | (Compare::LessEqual, false) => from(1.0),
                    (Compare::GreaterEqual, true) | (Compare::Less, false) => from(0.0),
                    _ => near(0.0),
                }
            }
        }
    }
}

/// What a value is taken for of which the page knows that it is none of a kind, the first before the next. A number has no member that a page may ask for
/// and is no text, so whatever the page does with it next asks what else it may be, while an object of JSON is one for good.
const OPEN: [&str; 6] = ["1", "\"\"", "true", "null", "{}", "[null]"];

/// How many units or numbers of a row are each sought by itself where a question is asked again and again: behind them each is twice as far as the one
/// before.
///
/// A placeholder.
const NEAR: u32 = 8;

/// A question a test of the string domain asks, and its answer.
#[derive(Clone, Debug)]
pub(crate) struct Fact {
    pub test: Test,
    pub yes: bool,
    /// Whether the path was given the answer: the texts it holds do not have it. `Way::with` says so.
    pub given: bool,
    /// `ForEvery` only where [`unknown::made`] found it of the text, and the value it is compared with is known.
    pub holds: Holds,
    pub steps: Rc<[Step]>,
    /// The number of its question on the path, or `None` for what holds before any. `Way::with` says so.
    pub number: Option<u32>,
    /// The number of the pattern that the question is about.
    pub pattern: Option<u32>,
    /// The values in JSON among its sources, those that others stand in first.
    pub held: Vec<Rc<Held>>,
}

impl Fact {
    /// Whether the text is one that the page has.
    pub fn is_literal(&self) -> bool {
        self.yes && matches!(self.test, Test::Equal(_))
    }

    /// Whether it asks for a text in another, and by where that is from the start: what comes behind it says nothing of that.
    pub fn is_first(&self) -> bool {
        let place = match &self.test {
            Test::Holds { place, .. } => place,
            _ => return false,
        };
        self.yes && matches!(place, Place::At(_) | Place::First { .. })
    }

    /// Whether no text of any source has the answer, since the page's own units that the text begins with decide it.
    pub fn is_refuted(&self) -> bool {
        let answer = |begins: &Text| self.test.decided_by(begins);
        let begins = begins_with(&self.steps);
        begins.is_some_and(|begins| answer(&begins).is_some_and(|answer| answer != self.yes))
    }

    /// That what the steps make has this text there, which is sought and no page asked.
    pub fn holding(text: Text, place: Place, steps: Rc<[Step]>) -> Fact {
        Fact {
            test: Test::Holds { text, place },
            yes: true,
            given: true,
            holds: Holds::AtHand,
            steps,
            number: None,
            pattern: None,
            held: Vec::new(),
        }
    }

    pub fn sources(&self) -> impl Iterator<Item = Name> {
        sources(&self.steps)
    }

    /// Of a fact that asks for so many units at the least, the same for twice as many.
    pub fn farther(&self) -> Option<Fact> {
        let least = match self.test {
            Test::Length {
                least,
                most: u32::MAX,
            } if self.yes => least,
            Test::Length { least: 0, most } if !self.yes => most.checked_add(1)?,
            Test::Unit { index, .. } => index.checked_add(1)?,
            _ => return None,
        };
        let least = least.checked_mul(2).filter(|_| least > NEAR)?;
        Some(Fact {
            test: Test::Length {
                least,
                most: u32::MAX,
            },
            yes: true,
            given: true,
            number: None,
            ..self.clone()
        })
    }

    /// Whether both ask the same and have the same answer.
    pub fn is_same(&self, other: &Fact) -> bool {
        self.yes == other.yes && self.test == other.test && self.steps == other.steps
    }

    /// Those each once, in their order.
    pub fn each_source(&self) -> Vec<Name> {
        let mut seen = HashSet::new();
        self.sources().filter(|of| seen.insert(*of)).collect()
    }

    /// Whether the page asked for the text that the source holds: a value that it has a use for.
    pub fn is_sought(&self) -> bool {
        let asks_for = match &self.test {
            Test::Equal(_) | Test::Holds { .. } | Test::Number { .. } | Test::Pattern(_) => true,
            Test::Length { .. } | Test::Unit { .. } | Test::Json => false,
        };
        asks_for && self.yes && !self.given && self.number.is_some()
    }

    pub fn digest(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        (self.yes, &self.test, self.pattern, &self.steps).hash(&mut hasher);
        hasher.finish()
    }
}

/// The page's own units that what the steps make begins with whatever the sources hold, if there are any.
fn begins_with(steps: &[Step]) -> Option<Text> {
    // Of each text so far those units, and whether they are all that it has.
    let mut texts: Vec<(Vec<u16>, bool)> = Vec::new();
    for step in steps {
        let next = match step {
            Step::Known(text) => (text.units().collect(), true),
            Step::Of(_) | Step::Made(_) => (Vec::new(), false),
            Step::Join => {
                let (right, left) = (texts.pop()?, texts.pop()?);
                match left {
                    (begins, true) => ([begins, right.0].concat(), right.1),
                    left => left,
                }
            }
            Step::Cut(cutting) => {
                let (begins, is_all) = texts.pop()?;
                match is_all {
                    true => {
                        let (from, count) = cutting.of(&begins);
                        (
                            begins[from as usize..(from + count) as usize].to_vec(),
                            true,
                        )
                    }
                    false => {
                        let (begins, is_all) = cutting.beginning(&begins);
                        (begins.to_vec(), is_all)
                    }
                }
            }
            Step::Decode { .. } => {
                texts.pop()?;
                (Vec::new(), false)
            }
        };
        texts.push(next);
    }
    let (begins, _) = texts.pop()?;
    (!begins.is_empty()).then(|| Text::from_units(&begins))
}

/// The digest of what a source was asked, with one more question behind those that had this digest.
pub(crate) fn digest(before: u64, next: u64) -> u64 {
    let mut hasher = DefaultHasher::new();
    (before, next).hash(&mut hasher);
    hasher.finish()
}

/// What a question with that answer says of a text from outside.
pub(crate) enum Said {
    /// Nothing: it is about no such text, or its answer is the same for every text.
    Nothing,
    Fact(Fact),
    Value(Wanted),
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

/// What makes the texts that a question is about: found once for both of its answers.
#[derive(Default)]
pub(crate) struct Outside(Vec<(Value, Option<From>)>);

/// The steps that make a text some unknown has a part in, the values in JSON among its sources, and of which texts what is asked of it
/// holds.
type From = (Rc<[Step]>, Vec<Rc<Held>>, Holds);

impl Outside {
    /// The text that is asked about, or `None` where the path knows the value or no unknown has a part in it.
    fn of(&mut self, store: &Store, mem: &Mem, v: Value) -> Option<From> {
        if let Some((_, from)) = self.0.iter().find(|(of, _)| *of == v) {
            return from.clone();
        }
        let from = || {
            if unknown::known(mem, v).is_some() {
                return None;
            }
            let example = unknown::example(mem, v).filter(|v| text::is_text(*v))?;
            let (steps, held) = steps(store, mem, example);
            let is_outside = |step: &Step| matches!(step, Step::Of(_) | Step::Made(_));
            let holds = unknown::holds(mem, v);
            (steps.iter().any(is_outside)).then_some((steps, held, holds))
        };
        let from = from();
        self.0.push((v, from.clone()));
        from
    }
}

/// `outside`: what the same question found with the other answer.
pub(crate) fn said(
    store: &Store,
    mem: &Mem,
    question: Question,
    yes: bool,
    outside: &mut Outside,
) -> Said {
    let (question, negated) = unknown::behind(store, mem, question);
    let yes = yes != negated;
    if let Some(wanted) = wanted(store, mem, question, yes) {
        return Said::Value(wanted);
    }
    let mut of_outside = |v| outside.of(store, mem, v);
    let mut about = |v, test| {
        of_outside(v).map_or(Said::Nothing, |(steps, held, holds)| {
            Said::Fact(Fact {
                test,
                yes,
                given: false,
                holds,
                steps,
                number: None,
                pattern: None,
                held,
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
    let (compare, (steps, held, holds), other) = match question {
        // ECMAScript §7.1.2 ToBoolean: every text but the empty one is true.
        Question::Truth(v) => {
            let test = Test::Length {
                least: 1,
                most: u32::MAX,
            };
            return about(v, test);
        }
        Question::Nullish(_) | Question::Is(..) => return Said::Nothing,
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
                    let decode = Step::Decode { plus: false };
                    fact.steps = fact.steps.iter().cloned().chain([decode]).collect();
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
            held,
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
        held,
    })
}

/// What is asked of a value in JSON, where no test of a text says it.
fn wanted(store: &Store, mem: &Mem, question: Question, yes: bool) -> Option<Wanted> {
    let text = |v: Value| unknown::example(mem, v).is_some_and(text::is_text);
    let (v, what) = match question {
        Question::Truth(v) if !text(v) => (v, Asks::Truth),
        Question::Nullish(v) => (v, Asks::Nullish),
        Question::Is(v, sort) => (v, Asks::Is(sort)),
        Question::Compare(compare, a, b) => {
            let (compare, v, other) = match spot::of(mem, a) {
                Some(_) => (compare, a, b),
                None => (unknown::turned(compare), b, a),
            };
            let other = unknown::known(mem, other)?;
            if text(v) && text::is_text(other) {
                return None;
            }
            (v, Asks::Compare(compare, literal(store, mem, other)?))
        }
        _ => return None,
    };
    let spot = spot::of(mem, v)?;
    let is = unknown::example(mem, v).and_then(|v| literal(store, mem, v));
    let mut all = Named::default();
    all.name(store, mem, spot);
    let held = all.all.pop().expect("it is named last");
    Some(Wanted {
        held,
        around: all.all.into(),
        what,
        yes,
        given: false,
        number: None,
        is: is.flatten(),
    })
}

/// A value as JSON, `Some(None)` for undefined, which has none; `None` for one that JSON does not have.
fn literal(store: &Store, mem: &Mem, v: Value) -> Option<Option<Text>> {
    if text::is_text(v) {
        let quoted = json::quoted(&text::units(store, mem, v));
        return Some(Some(Text::from_units(&quoted)));
    }
    Some(match operate::kind(v) {
        Kind::Undefined => None,
        Kind::Null => Some(Text::from("null")),
        Kind::Boolean(v) => Some(Text::from(if v { "true" } else { "false" })),
        Kind::Number(v) if v.is_finite() => Some(Text::from(&renderer_js::number::text(v)[..])),
        _ => return None,
    })
}

/// The values in JSON that texts are made of, each by the place it stands at.
#[derive(Default)]
pub(crate) struct Named {
    pub of: HashMap<Ref<Spot>, Rc<Held>>,
    /// Those that others stand in first.
    pub all: Vec<Rc<Held>>,
}

impl Named {
    /// Names a place, and those that its JSON is made of.
    pub fn name(&mut self, store: &Store, mem: &Mem, spot: Ref<Spot>) {
        let mut left = vec![spot];
        while let Some(spot) = left.last().copied() {
            if self.of.contains_key(&spot) {
                left.pop();
                continue;
            }
            let (whole, pointer) = Spot::place(store, mem, spot);
            let steps = origin::steps_of(store, mem, whole);
            let open: Vec<_> = steps.iter().filter_map(|step| self.is_open(step)).collect();
            if !open.is_empty() {
                left.extend(open);
                continue;
            }
            let steps = self.steps(steps);
            let of = match &steps[..] {
                [Step::Of(source)] => store.text(*source).to_string(),
                steps => {
                    let mut hasher = DefaultHasher::new();
                    format!("{steps:?}").hash(&mut hasher);
                    format!("JSON {:x}", hasher.finish())
                }
            };
            let held = Rc::new(Held {
                name: store.name(&format!("{of} {pointer}")),
                steps,
                pointer,
                is_further: unknown::as_unknown(mem.get(spot).key).is_some()
                    && !mem.get(spot).above.is_none(),
            });
            self.all.push(held.clone());
            self.of.insert(spot, held);
            left.pop();
        }
    }

    fn is_open(&self, step: &origin::Step) -> Option<Ref<Spot>> {
        match step {
            origin::Step::At(spot) if !self.of.contains_key(spot) => Some(*spot),
            _ => None,
        }
    }

    /// Known texts that a page put one behind the other are one here: some make a text of thousands, and each fact about it has these steps.
    fn steps(&self, steps: Vec<origin::Step>) -> Rc<[Step]> {
        enum Made {
            Known(Vec<u16>),
            Join,
            Other(Step),
        }
        let mut all: Vec<Made> = Vec::new();
        for step in steps {
            let step = match step {
                origin::Step::Known(text) => {
                    all.push(Made::Known(text.units().collect()));
                    continue;
                }
                origin::Step::Join => {
                    let known = match all.pop() {
                        Some(Made::Known(units)) => units,
                        last => {
                            all.extend(last);
                            all.push(Made::Join);
                            continue;
                        }
                    };
                    match &mut all[..] {
                        [.., Made::Known(before)] | [.., Made::Known(before), Made::Join] => {
                            before.extend(known);
                        }
                        _ => all.extend([Made::Known(known), Made::Join]),
                    }
                    continue;
                }
                origin::Step::Of(source) => Step::Of(source),
                origin::Step::At(spot) => Step::Of(self.of[&spot].name),
                origin::Step::Made(text) => Step::Made(text),
                origin::Step::Cut(places) => Step::Cut(places),
                origin::Step::Decode { plus } => Step::Decode { plus },
            };
            all.push(Made::Other(step));
        }
        let all = all.into_iter().map(|made| match made {
            Made::Known(units) => Step::Known(Text::from_units(&units)),
            Made::Join => Step::Join,
            Made::Other(step) => step,
        });
        all.collect()
    }
}

/// The steps that make a text, and the values in JSON among its sources.
pub(crate) fn steps(store: &Store, mem: &Mem, v: Value) -> (Rc<[Step]>, Vec<Rc<Held>>) {
    let steps = origin::steps(store, mem, v);
    let mut named = Named::default();
    for step in &steps {
        if let origin::Step::At(spot) = step {
            named.name(store, mem, *spot);
        }
    }
    let steps = named.steps(steps);
    (steps, named.all)
}
