//! css-syntax-3 §5.5 Parser Algorithms over a text's tokens. What a rule or a declaration means is a `Grammar`'s to say: it is
//! asked where a rule's block opens, so the block of an invalid one is passed over by its link and not read.

use crate::token::{Kind, Source, Token, flag};
use crate::unit::Unit;
use renderer_base::Work;
use std::ops::Range;
use std::task::Poll;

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

/// What a rule begins: what its block's contents are read in, and as.
pub type Begun<C> = Option<(C, Contents)>;

/// What is valid where, and what is made of it. A context is what a block's contents are read in. What is read may be as long as the
/// page likes, so each answer may be `Pending` once the work is done, and is then asked for again with the same arguments.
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
        work: &mut Work,
    ) -> Poll<bool>;

    /// Begins a rule of a prelude and a block. None where it is not valid. Not asked for among declarations.
    fn rule(
        &mut self,
        text: Text<'_, U>,
        context: Self::Context,
        prelude: Span,
        work: &mut Work,
    ) -> Poll<Begun<Self::Context>>;

    /// Begins an at-rule. None where it is not valid, and where it has no block and nothing is to be read in it.
    fn at_rule(
        &mut self,
        text: Text<'_, U>,
        context: Self::Context,
        name: u32,
        prelude: Span,
        block: bool,
        work: &mut Work,
    ) -> Poll<Begun<Self::Context>>;

    /// The rule begun last ends. `block`: its first token, and the one that closes it, which may stand behind the text.
    fn end(&mut self, text: Text<'_, U>, context: Self::Context, block: Span);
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
    pub fn find(self, span: Span, is: impl Fn(Kind) -> bool) -> u32 {
        let mut at = span.start;
        while at < span.end && !is(self.tokens[at as usize].kind) {
            at = self.behind(at);
        }
        at.min(span.end)
    }

    /// Goes from `at` to the first such component value before `limit`, or to that, by one piece. Whether it is there.
    fn pass(self, at: &mut u32, limit: u32, is: impl Fn(Kind) -> bool) -> bool {
        for _ in 0..PIECE {
            if *at >= limit || is(self.tokens[*at as usize].kind) {
                return true;
            }
            *at = self.behind(*at).min(limit);
        }
        false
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
        self.is_dashed(token) && self.source.name(token).len() > 2
    }

    /// css-values-4 §4.3 Explicitly Author-Defined Identifiers: the `<dashed-ident>` type, which the two dashes alone are as well.
    pub fn is_dashed(self, token: Token) -> bool {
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
    /// The index of its first token.
    start: u32,
    /// That of the token that closes it.
    end: u32,
    contents: Contents,
    /// A rule stands before the next declaration. As in Chrome 159 an invalid one leaves the list of declarations whole, where
    /// §5.5.5 begins a new one.
    behind_rule: bool,
}

/// The parser, resting: a plain value.
#[derive(Debug)]
pub struct Parser<C> {
    /// Where the item being read begins.
    at: u32,
    now: Now,
    open: Vec<Open<C>>,
}

/// How far the item is read.
#[derive(Debug)]
enum Now {
    Begins,
    /// It is looked through as a declaration.
    Value(Value),
    /// It is one, if the grammar takes it, and ends before the index.
    Declaration(Declared, u32),
    /// It is a rule, whose prelude is looked through as far as the index.
    Prelude(u32),
    /// The prelude ends before the index.
    Rule(u32),
    /// It is not valid and passed over, as far as the index.
    Remnants(u32),
}

/// Tokens or blocks that are passed over in one piece.
const PIECE: usize = 1 << 12;

impl<C: Copy> Parser<C> {
    /// A parser of a text that holds such contents: a sheet's are rules, and a style attribute's declarations.
    pub fn new(context: C, contents: Contents) -> Parser<C> {
        let mut parser = Parser {
            at: 0,
            now: Now::Begins,
            open: Vec::new(),
        };
        parser.begin(context, contents, u32::MAX);
        parser
    }

    fn begin(&mut self, context: C, contents: Contents, end: u32) {
        self.open.push(Open {
            context,
            start: self.at,
            end,
            contents,
            behind_rule: false,
        });
    }

    /// Goes on. True once the whole text is read.
    pub fn step<U, G>(&mut self, text: Text<'_, U>, grammar: &mut G, work: &mut Work) -> bool
    where
        U: Unit,
        G: Grammar<U, Context = C>,
    {
        while !work.is_done() {
            let Some(open) = self.open.last() else {
                return true;
            };
            let limit = open.end.min(text.end());
            let passed = if self.at < limit {
                self.item(text, limit, grammar, work)
            } else {
                let (context, block) = (open.context, open.start..open.end);
                self.open.pop();
                if !self.open.is_empty() {
                    self.at = text.end().min(self.at + 1);
                    grammar.end(text, context, block);
                }
                0
            };
            work.charge(u64::from(1 + passed));
        }
        false
    }

    /// Goes on with the item. Answers the number of tokens passed.
    fn item<U: Unit, G: Grammar<U, Context = C>>(
        &mut self,
        text: Text<'_, U>,
        limit: u32,
        grammar: &mut G,
        work: &mut Work,
    ) -> u32 {
        let mixed = self
            .open
            .last()
            .is_some_and(|open| open.contents == Contents::Mixed);
        match &mut self.now {
            Now::Begins => {
                self.first(text, limit);
                0
            }
            Now::Value(value) => {
                let from = value.end;
                let passed = |value: &Value| value.end - from;
                match value.step(text, limit) {
                    Poll::Pending => passed(value),
                    Poll::Ready(Some((declared, behind))) => {
                        let passed = passed(value);
                        self.now = Now::Declaration(declared, behind);
                        passed
                    }
                    Poll::Ready(None) => {
                        let passed = passed(value);
                        self.no_declaration();
                        passed
                    }
                }
            }
            Now::Declaration(declared, behind) => {
                let (declared, behind) = (declared.clone(), *behind);
                let open = self.open.last_mut().expect("a block to read");
                match grammar.declaration(text, open.context, declared, open.behind_rule, work) {
                    Poll::Pending => {}
                    Poll::Ready(true) => {
                        open.behind_rule = false;
                        self.next(behind);
                    }
                    Poll::Ready(false) => self.no_declaration(),
                }
                0
            }
            Now::Prelude(end) => {
                let from = *end;
                // §5.5.3: a semicolon ends a rule's prelude only among declarations.
                let semicolon = mixed || text.tokens[self.at as usize].kind == Kind::AtKeyword;
                let ends = |kind| kind == Kind::OpenCurly || (semicolon && kind == Kind::Semicolon);
                let found = text.pass(end, limit, ends);
                let end = *end;
                if found {
                    self.now = Now::Rule(end);
                }
                end - from
            }
            Now::Rule(end) => {
                let end = *end;
                self.rule(text, limit, end, grammar, work);
                0
            }
            Now::Remnants(end) => {
                let from = *end;
                let found = text.pass(end, limit, |kind| kind == Kind::Semicolon);
                let end = *end;
                if found {
                    self.next(limit.min(end + 1));
                }
                end - from
            }
        }
    }

    /// The item ends, and the next one begins at the index.
    fn next(&mut self, at: u32) {
        debug_assert!(at > self.at, "an item takes a token");
        self.at = at;
        self.now = Now::Begins;
    }

    /// Finds by its first tokens what the item can be.
    fn first<U: Unit>(&mut self, text: Text<'_, U>, limit: u32) {
        let contents = self.open.last().expect("a block to read").contents;
        let rules = contents == Contents::Rules;
        match text.tokens[self.at as usize].kind {
            Kind::Whitespace => self.next(self.at + 1),
            Kind::Cdo | Kind::Cdc if rules && self.open.len() == 1 => self.next(self.at + 1),
            Kind::Semicolon if !rules => self.next(self.at + 1),
            Kind::AtKeyword => self.now = Now::Prelude(self.at + 1),
            _ if rules => self.now = Now::Prelude(self.at),
            _ => match Value::new(text, self.at..limit) {
                Some(value) => self.now = Now::Value(value),
                None => self.no_declaration(),
            },
        }
    }

    /// The item is no declaration: §5.5.5 reads it again as a rule, and §5.4.5 passes over it.
    fn no_declaration(&mut self) {
        let contents = self.open.last().expect("a block to read").contents;
        self.now = match contents {
            Contents::Declarations => Now::Remnants(self.at),
            _ => Now::Prelude(self.at),
        };
    }

    /// §5.5.2 Consume an at-rule and §5.5.3 Consume a qualified rule, behind the prelude.
    fn rule<U: Unit, G: Grammar<U, Context = C>>(
        &mut self,
        text: Text<'_, U>,
        limit: u32,
        end: u32,
        grammar: &mut G,
        work: &mut Work,
    ) {
        let open = self.open.last_mut().expect("a block to read");
        let ending = text.get(end).filter(|_| end < limit).map(|t| t.kind);
        let block = ending == Some(Kind::OpenCurly);
        let begun = if text.tokens[self.at as usize].kind == Kind::AtKeyword {
            let prelude = text.trimmed(self.at + 1..end);
            grammar.at_rule(text, open.context, self.at, prelude, block, work)
        } else if !block {
            return self.next(end);
        } else {
            let prelude = text.trimmed(self.at..end);
            if is_custom_declaration(text, prelude.clone()) {
                if open.contents == Contents::Mixed {
                    self.now = Now::Remnants(self.at);
                } else {
                    self.next(text.behind(end));
                }
                return;
            }
            grammar.rule(text, open.context, prelude, work)
        };
        let Poll::Ready(begun) = begun else {
            return;
        };
        open.behind_rule |= begun.is_some();
        if !block {
            self.next(limit.min(end + 1));
        } else if let Some((context, contents)) = begun {
            self.next(end + 1);
            self.begin(context, contents, text.tokens[end as usize].link);
        } else {
            self.next(text.behind(end));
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

/// §5.5.6 Consume a declaration: its value, looked through as far as `end`. It is given up as soon as it can be none: a block is only
/// allowed as the whole value of what is no custom property.
#[derive(Debug)]
struct Value {
    name: u32,
    start: u32,
    end: u32,
    custom: bool,
    /// A block stood at its top level.
    block: bool,
    /// Something beside one did.
    beside: bool,
}

impl Value {
    /// That of the item at the start of `rest`, if a name and a colon stand there.
    fn new<U: Unit>(text: Text<'_, U>, rest: Span) -> Option<Value> {
        let token = |at: u32| text.get(at).filter(|_| at < rest.end);
        let name = token(rest.start).filter(|t| t.kind == Kind::Ident)?;
        let colon = text.skip_spaces(rest.start + 1);
        token(colon).filter(|t| t.kind == Kind::Colon)?;
        let start = text.skip_spaces(colon + 1).min(rest.end);
        Some(Value {
            name: rest.start,
            start,
            end: start,
            custom: text.is_custom(name),
            block: false,
            beside: false,
        })
    }

    /// Goes on: ready with the declaration and the index behind it, or with none if it is no such.
    fn step<U: Unit>(&mut self, text: Text<'_, U>, limit: u32) -> Poll<Option<(Declared, u32)>> {
        for _ in 0..PIECE {
            let token = text.get(self.end).filter(|_| self.end < limit);
            match token.map(|t| t.kind) {
                None | Some(Kind::Semicolon) => {
                    let (value, important) =
                        without_important(text, text.trimmed(self.start..self.end));
                    let declared = Declared {
                        name: self.name,
                        value,
                        important,
                    };
                    return Poll::Ready(Some((declared, limit.min(self.end + 1))));
                }
                Some(Kind::Whitespace) => {}
                Some(Kind::OpenCurly) => {
                    if !self.custom && (self.block || self.beside) {
                        return Poll::Ready(None);
                    }
                    self.block = true;
                }
                // Behind a block `!important` may stand still.
                Some(_) if self.block && !self.custom => {
                    if !token.is_some_and(|t| is_important_part(text, t)) {
                        return Poll::Ready(None);
                    }
                }
                Some(_) => self.beside = true,
            }
            self.end = text.behind(self.end);
        }
        Poll::Pending
    }
}

fn is_important_part<U: Unit>(text: Text<'_, U>, token: Token) -> bool {
    text.source.is_delim(token, b'!') || is_important(text, token)
}

fn is_important<U: Unit>(text: Text<'_, U>, token: Token) -> bool {
    token.kind == Kind::Ident && text.source.is(token, "important")
}

/// The value without `!important` at its end, and whether that stood there.
pub(crate) fn without_important<U: Unit>(text: Text<'_, U>, value: Span) -> (Span, bool) {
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
