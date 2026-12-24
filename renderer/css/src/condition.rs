//! What stands before a conditional group of rules (css-conditional-5) and in a media query (mediaqueries-5): tests joined by
//! `not`, `and` and `or`, in brackets of any depth, which the reader keeps on a stack of its own.

use crate::calc::keyword_of;
use crate::parser::{Span, Text};
use crate::token::{Kind, Token};
use crate::unit::Unit;
use renderer_base::Work;
use std::task::Poll;

/// A condition's operators stand behind what they join.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    /// A test, by its number among those of the reader's.
    Test(u32),
    /// css-conditional-5 §2.1 `<general-enclosed>`: neither true nor false.
    Unknown,
    Not,
    And,
    Or,
}

#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Condition {
    pub ops: Vec<Op>,
    /// As the CSSOM writes it.
    pub text: String,
}

/// mediaqueries-5 §3.1 Evaluating Media Queries: none is "unknown".
pub type Truth = Option<bool>;

impl Condition {
    /// `unknown`: what a `<general-enclosed>` is, which css-conditional-5 §2 has false and mediaqueries-5 §3.1 unknown.
    pub fn evaluate(&self, unknown: Truth, test: impl Fn(u32) -> Truth) -> Truth {
        let mut stack: Vec<Truth> = Vec::new();
        for op in &self.ops {
            let mut operand = || stack.pop().expect("an operator stands behind its operands");
            let truth = match op {
                Op::Test(number) => test(*number),
                Op::Unknown => unknown,
                Op::Not => operand().map(|truth| !truth),
                Op::And => match (operand(), operand()) {
                    (Some(false), _) | (_, Some(false)) => Some(false),
                    (Some(true), Some(true)) => Some(true),
                    _ => None,
                },
                Op::Or => match (operand(), operand()) {
                    (Some(true), _) | (_, Some(true)) => Some(true),
                    (Some(false), Some(false)) => Some(false),
                    _ => None,
                },
            };
            stack.push(truth);
        }
        stack.pop().flatten()
    }
}

/// What the tests of a kind of conditions are: each is kept by who reads them, and gets its number and its text.
pub trait Tests<U> {
    /// What stands in brackets, without the space at its ends.
    fn bracket(&mut self, text: Text<'_, U>, within: Span) -> Option<(Op, String)>;

    /// A function, by the index of its token, and what stands in it.
    fn function(&mut self, text: Text<'_, U>, at: u32, within: Span) -> Option<(Op, String)>;
}

/// A bracket that is open, or the whole.
#[derive(Debug)]
struct Open {
    /// Its first token, and the one that closes it.
    start: u32,
    end: u32,
    ops: usize,
    text: usize,
    joined: Option<Op>,
    negated: bool,
    /// An operand is next.
    waits: bool,
}

/// A condition being read: a plain value.
#[derive(Debug)]
pub struct ConditionReader {
    at: u32,
    open: Vec<Open>,
    /// mediaqueries-5 §3: behind a media type no `or` stands outside of brackets.
    no_or: bool,
    condition: Condition,
}

impl ConditionReader {
    pub fn new(span: Span, no_or: bool) -> ConditionReader {
        let whole = Open {
            start: span.start,
            end: span.end,
            ops: 0,
            text: 0,
            joined: None,
            negated: false,
            waits: true,
        };
        ConditionReader {
            at: span.start,
            open: vec![whole],
            no_or,
            condition: Condition::default(),
        }
    }

    /// Goes on. Ready with none where the text is no condition.
    pub fn step<U: Unit>(
        &mut self,
        text: Text<'_, U>,
        tests: &mut impl Tests<U>,
        work: &mut Work,
    ) -> Poll<Option<Condition>> {
        loop {
            if work.is_done() {
                return Poll::Pending;
            }
            work.charge(1);
            if self.piece(text, tests).is_some() {
                if self.open.is_empty() {
                    return Poll::Ready(Some(std::mem::take(&mut self.condition)));
                }
                continue;
            }
            // What is no condition in brackets may be anything.
            let failed = self.open.pop().expect("something is open");
            if self.open.is_empty() {
                return Poll::Ready(None);
            }
            self.condition.ops.truncate(failed.ops);
            self.condition.text.truncate(failed.text);
            self.at = failed.end + 1;
            if self.general(text, failed.start..failed.end + 1).is_none() {
                // The bracket around is none then, either.
                self.at = u32::MAX;
            }
        }
    }

    fn general<U: Unit>(&mut self, text: Text<'_, U>, group: Span) -> Option<()> {
        let end = group.end.min(text.end());
        let closed = end == group.end;
        let within = group.start + 1..if closed { end - 1 } else { end };
        // css-syntax-3 §8.2: `<any-value>` holds what a declaration's value may not, but no token that is an error.
        let bad = |token: &Token| matches!(token.kind, Kind::BadString | Kind::BadUrl);
        if text.tokens[within.start as usize..within.end as usize]
            .iter()
            .any(bad)
        {
            return None;
        }
        let units = text.tokens[group.start as usize].start..text.tokens[end as usize - 1].end;
        let units = &text.source.units[units.start as usize..units.end as usize];
        let raw = U::text(units).to_string();
        self.operand(Op::Unknown, &raw)
    }

    fn operand(&mut self, op: Op, text: &str) -> Option<()> {
        self.condition.ops.push(op);
        self.condition.text.push_str(text);
        self.join()
    }

    /// An operand is whole.
    fn join(&mut self) -> Option<()> {
        let open = self.open.last_mut()?;
        if open.negated {
            self.condition.ops.push(Op::Not);
        }
        self.condition.ops.extend(open.joined);
        open.waits = false;
        Some(())
    }

    /// Goes over one thing. None where it does not fit.
    fn piece<U: Unit>(&mut self, text: Text<'_, U>, tests: &mut impl Tests<U>) -> Option<()> {
        if self.at == u32::MAX {
            return None;
        }
        let at = text.skip_spaces(self.at);
        let open = self.open.last_mut()?;
        if at >= open.end {
            if open.waits {
                return None;
            }
            self.at = open.end + 1;
            self.open.pop();
            if self.open.is_empty() {
                return Some(());
            }
            self.condition.text.push(')');
            return self.join();
        }
        let token = text.tokens[at as usize];
        self.at = at + 1;
        let word = |word: &str| token.kind == Kind::Ident && text.source.is(token, word);
        if !open.waits {
            let joined = match () {
                () if word("and") => Op::And,
                () if word("or") && !(self.no_or && self.open.len() == 1) => Op::Or,
                () => return None,
            };
            let open = self.open.last_mut()?;
            if open.negated || open.joined.is_some_and(|op| op != joined) {
                return None;
            }
            open.joined = Some(joined);
            open.waits = true;
            self.condition
                .text
                .push_str(if joined == Op::And { " and " } else { " or " });
            return Some(());
        }
        if word("not") {
            if open.negated || open.joined.is_some() {
                return None;
            }
            open.negated = true;
            self.condition.text.push_str("not ");
            return Some(());
        }
        if !matches!(token.kind, Kind::OpenRound | Kind::Function) {
            return None;
        }
        let end = token.link.min(text.end());
        let within = text.trimmed(at + 1..end);
        self.at = end + 1;
        if token.kind == Kind::Function {
            return match tests.function(text, at, within) {
                Some((op, own)) => self.operand(op, &own),
                None => self.general(text, at..end + 1),
            };
        }
        if let Some((op, own)) = tests.bracket(text, within.clone()) {
            return self.operand(op, &own);
        }
        let first = text.get(within.start).filter(|_| !within.is_empty());
        let nested = first.is_some_and(|t| {
            matches!(t.kind, Kind::OpenRound | Kind::Function)
                || t.kind == Kind::Ident && text.source.is(t, "not")
        });
        if !nested {
            return self.general(text, at..end + 1);
        }
        self.at = at + 1;
        self.open.push(Open {
            start: at,
            end,
            ops: self.condition.ops.len(),
            text: self.condition.text.len(),
            joined: None,
            negated: false,
            waits: true,
        });
        self.condition.text.push('(');
        Some(())
    }
}

/// The word that an ident is, in lower case.
pub(crate) fn word_of<U: Unit>(text: Text<'_, U>, at: u32) -> Option<String> {
    let token = text.get(at).filter(|t| t.kind == Kind::Ident)?;
    match keyword_of(text, token) {
        Some(keyword) => Some(crate::grammar::Grammar::get().keywords.name(keyword).into()),
        None => {
            let name = String::from_utf16_lossy(&text.source.name(token));
            Some(name.to_ascii_lowercase())
        }
    }
}
