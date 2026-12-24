//! css-syntax-3 §5.5 Parser Algorithms over a text's tokens. What a rule or a declaration means is a `Grammar`'s to say: it is
//! asked where a rule's block opens, so the block of an invalid one is passed over by its link and not read.

use crate::token::{Kind, Source, Token, flag};
use crate::unit::Unit;
use renderer_base::Work;
use std::ops::Range;

/// Tokens, by their indexes in the text's list.
pub type Span = Range<u32>;

/// A declaration as §5.5.6 cuts it: its value without the space around it and without `!important`.
#[derive(Clone, Debug)]
pub struct Declared {
    pub name: u32,
    pub value: Span,
    pub important: bool,
}

/// What a block's contents are read as, and with it what an invalid item takes along.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Contents {
    /// §5.5.1 Consume a stylesheet's contents. In Chrome 159 also those of a group of rules that is nested in no style rule: a
    /// semicolon there ends nothing, where §5.5.5 would end the invalid rule at it.
    Rules,
    /// §5.5.5 Consume a block's contents.
    Mixed,
    /// §5.4.5 Parse a list of declarations.
    Declarations,
}

/// What is valid where, and what is made of it. A context is what a block's contents are read in.
pub trait Grammar<U> {
    type Context: Copy;

    /// Takes a declaration, or answers that it is not valid in the context. `behind_rule`: it begins a list of declarations that
    /// stands behind a rule of the same block, and not the rule's own.
    fn declaration(
        &mut self,
        text: Text<'_, U>,
        context: Self::Context,
        declared: Declared,
        behind_rule: bool,
    ) -> bool;

    /// Begins a rule of a prelude and a block. None where it is not valid. Not asked for among declarations.
    fn rule(
        &mut self,
        text: Text<'_, U>,
        context: Self::Context,
        prelude: Span,
    ) -> Option<(Self::Context, Contents)>;

    /// Begins an at-rule. None where it is not valid, and where it has no block and nothing is to be read in it.
    fn at_rule(
        &mut self,
        text: Text<'_, U>,
        context: Self::Context,
        name: u32,
        prelude: Span,
        block: bool,
    ) -> Option<(Self::Context, Contents)>;

    /// The rule begun last ends.
    fn end(&mut self, context: Self::Context);
}

/// A text and its tokens.
pub struct Text<'a, U> {
    pub source: Source<'a, U>,
    pub tokens: &'a [Token],
}

impl<U> Clone for Text<'_, U> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<U> Copy for Text<'_, U> {}

impl<U: Unit> Text<'_, U> {
    /// The token `at`, none at the end.
    #[inline(always)]
    pub fn get(self, at: u32) -> Option<Token> {
        self.tokens.get(at as usize).copied()
    }

    /// The index behind the component value at `at` (§5.5.8 Consume a component value).
    #[inline]
    pub fn behind(self, at: u32) -> u32 {
        match self.get(at) {
            Some(token) if token.opens() => self.end().min(token.link + 1),
            _ => at + 1,
        }
    }

    /// The first component value of the span that begins with such a token, or the span's end.
    fn find(self, span: Span, is: impl Fn(Kind) -> bool) -> u32 {
        let mut at = span.start;
        while at < span.end && !is(self.tokens[at as usize].kind) {
            at = self.behind(at);
        }
        at.min(span.end)
    }

    pub fn end(self) -> u32 {
        self.tokens.len() as u32
    }

    /// The first index from `at` on that is no whitespace's.
    #[inline]
    pub fn skip_spaces(self, mut at: u32) -> u32 {
        while self.get(at).is_some_and(|t| t.kind == Kind::Whitespace) {
            at += 1;
        }
        at
    }

    pub fn trimmed(self, span: Span) -> Span {
        let start = self.skip_spaces(span.start).min(span.end);
        let mut end = span.end;
        while end > start && self.tokens[end as usize - 1].kind == Kind::Whitespace {
            end -= 1;
        }
        start..end
    }

    /// css-variables-1 §2: whether the ident spells a custom property's name.
    pub fn is_custom(self, token: Token) -> bool {
        let dashes = |units: &[U]| units.len() >= 2 && units[..2].iter().all(|u| u.unit() == 0x2D);
        if token.has(flag::ALTERED) {
            return self.source.name(token).starts_with(&[0x2D, 0x2D]);
        }
        dashes(&self.source.units[token.name()])
    }
}

/// A block being read, or the text itself.
#[derive(Debug)]
struct Open<C> {
    context: C,
    /// The index of the token that closes it.
    end: u32,
    contents: Contents,
    /// A rule stands before the next declaration. As in Chrome 159 an invalid one leaves the list of declarations whole, where
    /// §5.5.5 begins a new one.
    behind_rule: bool,
}

/// The parser between two rules or declarations: a plain value.
#[derive(Debug)]
pub struct Parser<C> {
    at: u32,
    open: Vec<Open<C>>,
}

impl<C: Copy> Parser<C> {
    /// A parser of a text that holds such contents: a sheet's are rules, and a style attribute's declarations.
    pub fn new(context: C, contents: Contents) -> Parser<C> {
        let mut parser = Parser {
            at: 0,
            open: Vec::new(),
        };
        parser.begin(context, contents, u32::MAX);
        parser
    }

    fn begin(&mut self, context: C, contents: Contents, end: u32) {
        self.open.push(Open {
            context,
            end,
            contents,
            behind_rule: false,
        });
    }

    /// Goes on. True once the whole text is read.
    ///
    /// Residual. Not covered: a rest inside one prelude or one declaration. The next diff builds: a grammar whose reading of a value
    /// is a step of its own. Absence shows as: a step that takes far longer than its work on a value of a million tokens.
    pub fn step<U, G>(&mut self, text: Text<'_, U>, grammar: &mut G, work: &mut Work) -> bool
    where
        U: Unit,
        G: Grammar<U, Context = C>,
    {
        while !work.is_done() {
            let from = self.at;
            let Some(open) = self.open.last() else {
                return true;
            };
            if self.at < open.end.min(text.end()) {
                self.item(text, grammar);
                debug_assert!(self.at > from, "an item takes a token");
            } else {
                let context = open.context;
                self.open.pop();
                if !self.open.is_empty() {
                    self.at = text.end().min(self.at + 1);
                    grammar.end(context);
                }
            }
            work.charge(u64::from(1 + (self.at - from)));
        }
        false
    }

    /// One item of the block's contents.
    fn item<U: Unit, G: Grammar<U, Context = C>>(&mut self, text: Text<'_, U>, grammar: &mut G) {
        let sheet = self.open.len() == 1;
        let open = self.open.last_mut().expect("a block to read");
        let rules = open.contents == Contents::Rules;
        let rest = self.at..open.end.min(text.end());
        match text.tokens[self.at as usize].kind {
            Kind::Whitespace => self.at += 1,
            Kind::Cdo | Kind::Cdc if rules && sheet => self.at += 1,
            Kind::Semicolon if !rules => self.at += 1,
            Kind::AtKeyword => self.at_rule(text, grammar),
            _ if rules => self.rule(text, grammar),
            _ => {
                if let Some((declared, behind)) = declaration(text, rest.clone())
                    && grammar.declaration(text, open.context, declared, open.behind_rule)
                {
                    open.behind_rule = false;
                    self.at = behind;
                } else if open.contents == Contents::Declarations {
                    self.at = behind_bad_declaration(text, rest);
                } else {
                    self.rule(text, grammar);
                }
            }
        }
    }

    /// §5.5.2 Consume an at-rule.
    fn at_rule<U: Unit, G: Grammar<U, Context = C>>(&mut self, text: Text<'_, U>, grammar: &mut G) {
        let open = self.open.last_mut().expect("a block to read");
        let name = self.at;
        let limit = open.end.min(text.end());
        let ends = |kind| matches!(kind, Kind::Semicolon | Kind::OpenCurly);
        let end = text.find(name + 1..limit, ends);
        let ending = (end < limit).then(|| text.tokens[end as usize].kind);
        let block = ending == Some(Kind::OpenCurly);
        let prelude = text.trimmed(name + 1..end);
        let begun = grammar.at_rule(text, open.context, name, prelude, block);
        open.behind_rule |= begun.is_some();
        self.at = match ending {
            Some(Kind::Semicolon) => end + 1,
            None => end,
            _ => {
                self.enter(text, end, begun);
                return;
            }
        };
    }

    /// §5.5.3 Consume a qualified rule.
    fn rule<U: Unit, G: Grammar<U, Context = C>>(&mut self, text: Text<'_, U>, grammar: &mut G) {
        let open = self.open.last_mut().expect("a block to read");
        let mixed = open.contents == Contents::Mixed;
        let limit = open.end.min(text.end());
        let ends = |kind| kind == Kind::OpenCurly || (mixed && kind == Kind::Semicolon);
        let end = text.find(self.at..limit, ends);
        if end == limit || text.tokens[end as usize].kind == Kind::Semicolon {
            self.at = end;
            return;
        }
        let prelude = text.trimmed(self.at..end);
        if is_custom_declaration(text, prelude.clone()) {
            self.at = if mixed {
                behind_bad_declaration(text, self.at..limit)
            } else {
                text.behind(end)
            };
            return;
        }
        let begun = grammar.rule(text, open.context, prelude);
        open.behind_rule |= begun.is_some();
        self.enter(text, end, begun);
    }

    /// Goes into the block at `at`, or behind it where its rule is invalid.
    fn enter<U: Unit>(&mut self, text: Text<'_, U>, at: u32, begun: Option<(C, Contents)>) {
        match begun {
            Some((context, contents)) => {
                self.at = at + 1;
                self.begin(context, contents, text.tokens[at as usize].link);
            }
            None => self.at = text.behind(at),
        }
    }
}

/// Whether the values begin as a custom property's declaration does, which §5.5.3 takes for no rule.
fn is_custom_declaration<U: Unit>(text: Text<'_, U>, prelude: Span) -> bool {
    let first = text
        .get(prelude.start)
        .filter(|t| t.kind == Kind::Ident && !prelude.is_empty());
    let colon = text.skip_spaces(prelude.start + 1);
    first.is_some_and(|t| text.is_custom(t))
        && colon < prelude.end
        && text.tokens[colon as usize].kind == Kind::Colon
}

/// §5.5.6's "consume the remnants of a bad declaration": the index behind them.
fn behind_bad_declaration<U: Unit>(text: Text<'_, U>, rest: Span) -> u32 {
    let limit = rest.end;
    let end = text.find(rest, |kind| kind == Kind::Semicolon);
    limit.min(end + 1)
}

/// §5.5.6 Consume a declaration: what stands at the start of a block's rest as one, and the index behind it. It ends as soon as it can
/// be none: a block is only allowed as the whole value of what is no custom property.
fn declaration<U: Unit>(text: Text<'_, U>, rest: Span) -> Option<(Declared, u32)> {
    let (at, limit) = (rest.start, rest.end);
    let name = text.get(at).filter(|t| t.kind == Kind::Ident)?;
    let colon = text.skip_spaces(at + 1);
    text.get(colon).filter(|t| t.kind == Kind::Colon)?;
    let custom = text.is_custom(name);
    let from = text.skip_spaces(colon + 1);
    let mut end = from;
    /* The index of a top-level block, and whether anything beside it stood there. */
    let (mut block, mut beside) = (false, false);
    let behind = loop {
        let Some(token) = text.get(end).filter(|_| end < limit) else {
            break limit;
        };
        match token.kind {
            Kind::Semicolon => break end + 1,
            Kind::Whitespace => {}
            Kind::OpenCurly => {
                if !custom && (block || beside) {
                    return None;
                }
                block = true;
            }
            /* Behind a block `!important` may stand still. */
            _ if block && !custom && !is_important_part(text, token) => return None,
            _ => beside |= !block,
        }
        end = text.behind(end);
    };
    let (value, important) = without_important(text, text.trimmed(from.min(end)..end));
    let declared = Declared {
        name: at,
        value,
        important,
    };
    Some((declared, behind))
}

fn is_important_part<U: Unit>(text: Text<'_, U>, token: Token) -> bool {
    text.source.is_delim(token, b'!') || is_important(text, token)
}

fn is_important<U: Unit>(text: Text<'_, U>, token: Token) -> bool {
    token.kind == Kind::Ident && text.source.is(token, "important")
}

/// The value without `!important` at its end, and whether that stood there.
fn without_important<U: Unit>(text: Text<'_, U>, value: Span) -> (Span, bool) {
    let last = |span: &Span| {
        text.tokens[span.start as usize..span.end as usize]
            .last()
            .copied()
    };
    if !last(&value).is_some_and(|t| is_important(text, t)) {
        return (value, false);
    }
    let rest = text.trimmed(value.start..value.end - 1);
    if !last(&rest).is_some_and(|t| text.source.is_delim(t, b'!')) {
        return (value, false);
    }
    (text.trimmed(rest.start..rest.end - 1), true)
}
