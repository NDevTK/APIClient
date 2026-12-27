//! css-conditional-5 §5.4 Container Queries: the `@container` rule: what one says, and whether it holds for a container that is found by it.
//!
//! Residual. Not covered: `scroll-state()`, `style()` of ranges and of conditions in brackets, and what names a variable, none of which
//! holds for anything. The next diff builds: the states that scrolling leaves, and values that are put together from the container's own.
//! Absence shows as: a header that does not change while it is stuck.

use super::{Answers, OF_CONTAINERS, Reads, Test, holds, orientation};
use crate::condition::{Condition, ConditionReader, Op, Tests, word_of};
use crate::numeric::Unit;
use crate::parser::{Span, Text, without_important};
use crate::token::Kind;
use crate::unit::Unit as CodeUnit;
use crate::value::Values;
use renderer_base::{Text as Units, Work};
use renderer_content::store::{Name, Store};
use std::task::Poll;

/// One condition of the list.
#[derive(Clone, Debug)]
pub struct Query {
    pub name: Option<Name>,
    /// Without any test where the name is all that is said.
    condition: Condition,
    /// Its first tests among the list's.
    first: usize,
    first_custom: usize,
    /// It asks a size across, and down.
    pub axes: [bool; 2],
    /// Something in it is not known, so it holds for nothing.
    is_unknown: bool,
}

/// What stands before the block of a rule.
#[derive(Clone, Default, Debug)]
pub struct Queries {
    pub all: Vec<Query>,
    tests: Vec<Test>,
    /// `style()`: a custom property, and its value or whether it has one.
    customs: Vec<(Name, Option<Units>)>,
    values: Values,
    pub text: String,
}

type Length<'a> = dyn Fn(f64, Unit) -> Option<f64> + 'a;
type Custom<'a> = dyn Fn(Name, Option<&Units>) -> bool + 'a;

/// A container that was found.
pub struct Container<'a> {
    /// The size of its content box, along the axes that it answers for.
    pub size: [Option<f64>; 2],
    /// A length in pixels, by what the units of its own style are relative to.
    pub length: Box<Length<'a>>,
    /// Whether a custom property of it has a value, or this one.
    pub custom: Box<Custom<'a>>,
}

/// The numbers of `Op::Test` from which on they are those of custom properties.
const CUSTOM: u32 = 1 << 31;

struct Reader<'a> {
    sizes: Reads<'a>,
    customs: &'a mut Vec<(Name, Option<Units>)>,
    first_custom: usize,
}

impl<U: CodeUnit> Tests<U> for Reader<'_> {
    fn bracket(&mut self, text: Text<'_, U>, within: Span) -> Option<(Op, String)> {
        self.sizes.bracket(text, within)
    }

    /// §6.2 Style Container Features, of a custom property by itself.
    fn function(&mut self, text: Text<'_, U>, at: u32, within: Span) -> Option<(Op, String)> {
        let is_style = text.source.is(text.tokens[at as usize], "style");
        let first = text.get(within.start).filter(|_| is_style)?;
        if first.kind != Kind::Ident || !text.is_custom(first) {
            return None;
        }
        let name = self.sizes.store.intern(text.source.name_text(first));
        let colon = text.skip_spaces(within.start + 1);
        let value = match text.get(colon).filter(|_| colon < within.end) {
            None => None,
            Some(token) if token.kind == Kind::Colon => {
                let mut value = text.trimmed(colon + 1..within.end);
                (value, _) = without_important(text, value);
                let all = &text.tokens[value.start as usize..value.end as usize];
                let is_var = |of| text.source.is(of, "var") || text.source.is(of, "env");
                let mut functions = all.iter().filter(|of| of.kind == Kind::Function);
                if functions.any(|of| is_var(*of)) {
                    return None;
                }
                let units = match (all.first(), all.last()) {
                    (Some(first), Some(last)) => first.start as usize..last.end as usize,
                    _ => 0..0,
                };
                Some(U::text(&text.source.units[units]))
            }
            Some(_) => return None,
        };
        let mut written = Vec::new();
        let units = text.source.name(first);
        crate::serialize::identifier(units.into_iter(), &mut written);
        let mut written = String::from_utf16_lossy(&written);
        if let Some(value) = &value {
            written += &format!(": {value}");
        }
        let place = (self.customs.len() - self.first_custom) as u32;
        self.customs.push((name, value));
        Some((Op::Test(CUSTOM + place), format!("style({written})")))
    }
}

/// Whether the test is of the size along this axis.
fn asks(test: &Test, axis: usize) -> bool {
    match OF_CONTAINERS[test.feature].0 {
        "width" | "inline-size" => axis == 0,
        "height" | "block-size" => axis == 1,
        _ => true,
    }
}

impl Query {
    /// What is asked of the container, as the CSSOM writes it.
    pub fn text(&self) -> &str {
        &self.condition.text
    }
}

impl Queries {
    /// None where the text is no list of conditions, so the rule is none.
    pub fn read<U: CodeUnit>(store: &Store, text: Text<'_, U>, span: Span) -> Option<Queries> {
        let mut own = Queries::default();
        let whole = text.trimmed(span);
        let mut start = whole.start;
        loop {
            let end = text.find(start..whole.end, |kind| kind == Kind::Comma);
            own.query(store, text, text.trimmed(start..end))?;
            if end >= whole.end {
                return Some(own);
            }
            start = end + 1;
            own.text += ", ";
        }
    }

    fn query<U: CodeUnit>(&mut self, store: &Store, text: Text<'_, U>, span: Span) -> Option<()> {
        if span.is_empty() {
            return None;
        }
        let (mut at, mut name) = (span.start, None);
        if let Some(word) = word_of(text, at).filter(|word| word != "not") {
            let words = ["none", "and", "or", "default"];
            let wide = ["inherit", "initial", "unset", "revert", "revert-layer"];
            if words.contains(&&*word) || wide.contains(&&*word) {
                return None;
            }
            let token = text.tokens[at as usize];
            name = Some(store.intern(text.source.name_text(token)));
            let mut written = Vec::new();
            crate::serialize::identifier(text.source.name(token).into_iter(), &mut written);
            self.text += &String::from_utf16_lossy(&written);
            at = text.skip_spaces(at + 1);
        }
        let (first, first_custom) = (self.tests.len(), self.customs.len());
        let mut condition = Condition::default();
        if at < span.end {
            let mut tests = Reader {
                sizes: Reads {
                    features: OF_CONTAINERS,
                    store,
                    first,
                    tests: &mut self.tests,
                    values: &mut self.values,
                },
                customs: &mut self.customs,
                first_custom,
            };
            let mut reader = ConditionReader::new(at..span.end, false);
            let read = reader.step(text, &mut tests, &mut Work::new(u32::MAX));
            let Poll::Ready(read) = read else {
                panic!("a condition of 2^32 tokens");
            };
            condition = read?;
            self.text += if name.is_some() { " " } else { "" };
            self.text += &condition.text;
        }
        let own = &self.tests[first..];
        self.all.push(Query {
            name,
            axes: [0, 1].map(|axis| own.iter().any(|test| asks(test, axis))),
            is_unknown: condition.ops.contains(&Op::Unknown),
            condition,
            first,
            first_custom,
        });
        Some(())
    }

    /// Whether one of them holds. `find`: the nearest container by the name for the axes that a condition asks.
    pub fn hold<'a>(&self, find: impl Fn(&Query) -> Option<Container<'a>>) -> bool {
        self.all.iter().any(|query| {
            if query.is_unknown {
                return false;
            }
            let Some(container) = find(query) else {
                return false;
            };
            if query.condition.ops.is_empty() {
                return true;
            }
            let truth = query.condition.evaluate(None, |test| match test {
                CUSTOM.. => {
                    let place = query.first_custom + (test - CUSTOM) as usize;
                    let (name, value) = &self.customs[place];
                    Some((container.custom)(*name, value.as_ref()))
                }
                _ => {
                    let test = &self.tests[query.first + test as usize];
                    // §6.1: without a principal box, or on another axis, it is unknown.
                    let is_known =
                        (0..2).all(|axis| !asks(test, axis) || container.size[axis].is_some());
                    is_known.then(|| holds(test, OF_CONTAINERS, &self.values, &container))?
                }
            });
            truth == Some(true)
        })
    }
}

impl Answers for Container<'_> {
    fn number(&self, feature: &str) -> f64 {
        let side = |axis: usize| self.size[axis].expect("it was found for the axes that are asked");
        match feature {
            "width" | "inline-size" => side(0),
            "height" | "block-size" => side(1),
            _ => side(0) / side(1),
        }
    }

    fn word(&self, _: &str, _: &'static [&'static str]) -> &'static str {
        let own = self.size.map(|side| side.unwrap_or_default());
        orientation(own)
    }

    fn length(&self, value: f64, unit: Unit) -> Option<(f64, Unit)> {
        let own = (self.length)(value, unit).filter(|_| unit != Unit::Percent);
        own.map(|value| (value, Unit::Px))
    }
}
