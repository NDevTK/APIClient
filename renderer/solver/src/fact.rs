//! What a path knows of the texts it read: each question it was asked of one, with the answer it went on with.

use renderer_base::Text;
use renderer_content::code::Compare;
use renderer_heap::{Mem, Value};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::{self, Question};
use renderer_string_domain::{Interval, Test};

/// A piece of the text a question was about.
#[derive(Clone, Debug)]
pub(crate) enum Piece {
    /// Units the page has of its own.
    Known(Text),
    /// The units from `from` to `to` of what the source holds.
    Of { source: Name, from: u32, to: u32 },
    /// Units made of a source's, which none of them is.
    Made,
}

/// A question a test of the string domain asks, and its answer.
#[derive(Clone, Debug)]
pub(crate) struct Fact {
    pub test: Test,
    pub yes: bool,
    /// Whether the path was given the answer: the texts it holds do not have it. `Way::with` says so.
    pub given: bool,
    /// Whether another text from outside would be asked the same with its own units in the place of these: see
    /// [`unknown::is_whole`]. Of any other fact it is only likely.
    pub exact: bool,
    pub pieces: Vec<Piece>,
}

impl Fact {
    pub fn is_about(&self, source: Name) -> bool {
        let of =
            |piece: &Piece| matches!(piece, Piece::Of { source: other, .. } if *other == source);
        self.pieces.iter().any(of)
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

/// `b compare a` for `a compare b`.
fn turned(compare: Compare) -> Compare {
    match compare {
        Compare::Less => Compare::Greater,
        Compare::LessEqual => Compare::GreaterEqual,
        Compare::Greater => Compare::Less,
        Compare::GreaterEqual => Compare::LessEqual,
        same => same,
    }
}

pub(crate) fn said(store: &Store, mem: &Mem, question: Question, yes: bool) -> Said {
    let (question, negated) = unknown::behind(mem, question);
    let yes = yes != negated;
    // The text asked about, if the value is a text that some unknown has a part in.
    let of_outside = |v: Value| {
        let example = unknown::example(mem, v).filter(|v| text::is_text(*v))?;
        let exact = unknown::is_whole(mem, v);
        let pieces = pieces(store, mem, example);
        let outside = pieces.iter().any(|piece| !matches!(piece, Piece::Known(_)));
        outside.then_some((pieces, exact))
    };
    let about = |v, test| {
        of_outside(v).map_or(Said::Nothing, |(pieces, exact)| {
            Said::Fact(Fact {
                test,
                yes,
                given: false,
                exact,
                pieces,
            })
        })
    };
    let (compare, (pieces, exact), other) = match question {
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
        Question::Match(pattern, v, 0) => {
            let made = store.pattern(pattern).made().map(|made| &made.program);
            let Some(Ok(program)) = made else {
                unreachable!("a match is asked of a pattern that has a program")
            };
            return about(v, Test::Pattern(program.clone()));
        }
        Question::Compare(compare, a, b) => match (of_outside(a), of_outside(b)) {
            (Some(of), None) => (compare, of, b),
            (None, Some(of)) => (turned(compare), of, a),
            (None, None) => return Said::Nothing,
            (Some(_), Some(_)) => return Said::Untold,
        },
    };
    let exact = exact && unknown::known(mem, other).is_some();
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
            exact,
            pieces,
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
        exact,
        pieces,
    })
}

/// What a text is made of, its known units between those from outside.
///
/// Residual: it is read in one step, and a fact keeps its own copy of the known units. The diff that gives the solver's own
/// work a machine reads it at the quantum and names a long text by its content; until then a question about a text of
/// megabytes holds the driver up for as long.
fn pieces(store: &Store, mem: &Mem, v: Value) -> Vec<Piece> {
    let len = text::len(store, mem, v);
    let mut pieces = Vec::new();
    let mut at = 0;
    let known = |from: u32, to: u32| {
        (to > from).then(|| {
            let mut units = vec![0; (to - from) as usize];
            text::read(store, mem, v, from, &mut units);
            Piece::Known(Text::from_units(&units))
        })
    };
    for run in text::runs(store, mem, v, 0, len) {
        pieces.extend(known(at, run.at));
        at = run.at + run.len;
        let Some(source) = mem.get(run.of).source() else {
            // An unknown the page made, of whose text no unit is known to come from outside.
            pieces.extend(known(run.at, at));
            continue;
        };
        pieces.push(if run.made {
            Piece::Made
        } else {
            Piece::Of {
                source,
                from: run.from,
                to: run.from + run.from_len,
            }
        });
    }
    pieces.extend(known(at, len));
    pieces
}
