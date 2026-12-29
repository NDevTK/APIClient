//! ECMAScript §13 Expressions.

use super::goal::{Goal, Make, Part, Place};
use super::{Cover, Parser, STRICT_NAME, Step};
use crate::lexer::{SyntaxError, Token, Unit, mark};
use renderer_base::Work;
use renderer_content::code::{Compare, Math};
use renderer_content::source::Entry;
use renderer_content::store::{Name, Store};
use renderer_content::tree::{
    At, Eval, FunctionKind, List, Logical, Node, Regexp, ScopeKind, Unary,
};
use renderer_regexp::{Checker, Reason};
use std::task::Poll;

#[derive(Clone, Copy, Debug)]
pub enum Infix {
    Math(Math),
    Compare(Compare),
    Logical(Logical),
    In,
    InstanceOf,
}

/// What arguments are given to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arguments {
    /// The place that the call is said to stand at.
    Call(u32),
    /// The same of the word `new`.
    New(u32),
    /// The first of a `SuperCall`'s names, and the place of `super`.
    Super(At, u32),
}

/// Parentheses that are read: an expression in them, the parameters of an arrow function, or the arguments of a call of
/// something named `async`.
#[derive(Clone, Copy, Debug)]
pub struct Paren {
    /// Where an arrow function would begin, and the parentheses themselves.
    from: u32,
    at: u32,
    start: u32,
    no_in: bool,
    is_async: bool,
    /// An `=>` may follow.
    arrow: bool,
    /// What makes them parameters and no expression.
    only_parameters: Option<u32>,
}

/// ECMAScript §13.5 to §13.13: the operators between two operands and how tightly each binds.
fn infix_of(token: u32) -> Option<(u8, Infix)> {
    Some(match token {
        t if t == mark("??") => (1, Infix::Logical(Logical::Nullish)),
        t if t == mark("||") => (2, Infix::Logical(Logical::Or)),
        t if t == mark("&&") => (3, Infix::Logical(Logical::And)),
        t if t == mark("|") => (4, Infix::Math(Math::Or)),
        t if t == mark("^") => (5, Infix::Math(Math::Xor)),
        t if t == mark("&") => (6, Infix::Math(Math::And)),
        t if t == mark("==") => (7, Infix::Compare(Compare::Equal)),
        t if t == mark("!=") => (7, Infix::Compare(Compare::NotEqual)),
        t if t == mark("===") => (7, Infix::Compare(Compare::StrictEqual)),
        t if t == mark("!==") => (7, Infix::Compare(Compare::StrictNotEqual)),
        t if t == mark("<") => (RELATION, Infix::Compare(Compare::Less)),
        t if t == mark("<=") => (RELATION, Infix::Compare(Compare::LessEqual)),
        t if t == mark(">") => (RELATION, Infix::Compare(Compare::Greater)),
        t if t == mark(">=") => (RELATION, Infix::Compare(Compare::GreaterEqual)),
        t if t == mark("<<") => (9, Infix::Math(Math::Shl)),
        t if t == mark(">>") => (9, Infix::Math(Math::Sar)),
        t if t == mark(">>>") => (9, Infix::Math(Math::Shr)),
        t if t == mark("+") => (10, Infix::Math(Math::Add)),
        t if t == mark("-") => (10, Infix::Math(Math::Sub)),
        t if t == mark("*") => (11, Infix::Math(Math::Mul)),
        t if t == mark("/") => (11, Infix::Math(Math::Div)),
        t if t == mark("%") => (11, Infix::Math(Math::Mod)),
        t if t == mark("**") => (12, Infix::Math(Math::Exp)),
        _ => return None,
    })
}

const RELATION: u8 = 8;

/// ECMAScript §13.15 Assignment Operators with an operation.
fn compound(token: u32) -> Option<Make> {
    Some(match token {
        t if t == mark("+=") => Make::Compound(Math::Add),
        t if t == mark("-=") => Make::Compound(Math::Sub),
        t if t == mark("*=") => Make::Compound(Math::Mul),
        t if t == mark("/=") => Make::Compound(Math::Div),
        t if t == mark("%=") => Make::Compound(Math::Mod),
        t if t == mark("**=") => Make::Compound(Math::Exp),
        t if t == mark("&=") => Make::Compound(Math::And),
        t if t == mark("|=") => Make::Compound(Math::Or),
        t if t == mark("^=") => Make::Compound(Math::Xor),
        t if t == mark("<<=") => Make::Compound(Math::Shl),
        t if t == mark(">>=") => Make::Compound(Math::Sar),
        t if t == mark(">>>=") => Make::Compound(Math::Shr),
        t if t == mark("&&=") => Make::LogicalAssign(Logical::And),
        t if t == mark("||=") => Make::LogicalAssign(Logical::Or),
        t if t == mark("??=") => Make::LogicalAssign(Logical::Nullish),
        _ => return None,
    })
}

const INVALID_ASSIGNMENT: &str = "Invalid left-hand side in assignment";

impl<U: Unit> Parser<U> {
    pub(super) fn comma_tail(&mut self, work: &mut Work, start: u32, no_in: bool) -> Step {
        if self.is(mark(",")) {
            self.plan(&[Goal::Assignment { no_in }, Goal::CommaTail { start, no_in }]);
            return self.advance();
        }
        if self.start() > start + 1 {
            let at = self.tree.places[self.done[start as usize] as usize];
            let list = self.list(start, work);
            self.push(Node::Comma(list), at);
        }
        Ok(())
    }

    pub(super) fn assignment(&mut self, store: &Store, no_in: bool) -> Step {
        let at = self.at();
        match self.lexer.token {
            Token::Word(Name::YIELD) if self.context.generator => {
                if self.lexer.escaped {
                    return self.error("Keyword must not contain escaped characters");
                }
                if self.context.in_parameters {
                    return self.error("Yield expression not allowed in formal parameter");
                }
                self.context.yields = at + 1;
                self.goals.push(Goal::AfterYield { at, no_in });
                self.advance()
            }
            Token::Word(Name::ASYNC) if !self.lexer.escaped => {
                let place = None;
                self.goals.push(Goal::AfterAsync { at, no_in, place });
                self.advance()
            }
            Token::Word(name)
                if !super::is_reserved(name) && !(name == Name::AWAIT && self.context.is_async) =>
            {
                self.check_identifier(store, name)?;
                self.goals.push(Goal::AfterName { name, at, no_in });
                self.advance()
            }
            Token::Mark(t) if t == mark("(") => self.open_paren(at, at, no_in, false, true),
            _ if let Some(node) = self.literal() => {
                self.push(node, at);
                self.goals.push(Goal::Tail { no_in });
                self.advance()
            }
            _ => {
                let above = 0;
                self.plan(&[
                    Goal::Unary { above, no_in },
                    Goal::Infix { above, no_in },
                    Goal::AssignmentTail { no_in },
                ]);
                Ok(())
            }
        }
    }

    /// Behind an identifier that began an AssignmentExpression.
    pub(super) fn after_name(&mut self, store: &Store, name: Name, at: u32, no_in: bool) -> Step {
        if self.is(mark("=>")) && !self.lexer.after_line {
            return self.arrow_of_name(name, at, at, false, no_in, store);
        }
        let node = self.reference(name, at)?;
        self.done.push(node);
        self.tail(no_in)
    }

    pub(super) fn after_async(
        &mut self,
        store: &Store,
        at: u32,
        no_in: bool,
        place: Option<Place>,
    ) -> Step {
        let name = Name::ASYNC;
        if let Some(place) = place {
            if self.is_word(Name::FUNCTION) && !self.lexer.after_line {
                self.check_function_place(place, true)?;
                self.goals.push(Goal::FunctionStar {
                    from: at,
                    is_async: true,
                    part: Part::Declaration(place),
                });
                return self.advance();
            }
            if self.is(mark(":")) {
                self.goals.push(Goal::AfterWord { name, at, place });
                return Ok(());
            }
            let start = self.start();
            self.plan(&[Goal::CommaTail { start, no_in }, Goal::ExpressionEnds]);
        }
        if self.is(mark("(")) {
            let arrow = !self.lexer.after_line;
            return self.open_paren(at, self.at(), no_in, true, arrow);
        }
        if !self.lexer.after_line {
            match self.lexer.token {
                Token::Word(Name::FUNCTION) if !self.lexer.escaped => {
                    self.goals.push(Goal::Tail { no_in });
                    self.goals.push(Goal::FunctionStar {
                        from: at,
                        is_async: true,
                        part: Part::Expression,
                    });
                    return self.advance();
                }
                Token::Word(parameter) if !super::is_reserved(parameter) => {
                    if parameter == Name::AWAIT {
                        return self.error("Unexpected reserved word");
                    }
                    self.check_identifier(store, parameter)?;
                    self.goals.push(Goal::AsyncArrow {
                        name: parameter,
                        at,
                        no_in,
                    });
                    return self.advance();
                }
                _ => {}
            }
        }
        self.after_name(store, name, at, no_in)
    }

    /// Behind `async name`, which only an arrow function goes on from.
    pub(super) fn async_arrow(
        &mut self,
        store: &Store,
        name: Name,
        from: u32,
        no_in: bool,
    ) -> Step {
        if !self.is(mark("=>")) || self.lexer.after_line {
            return self.unexpected(store);
        }
        let at = super::number(self.lexer.end_before - store.text(name).len());
        self.arrow_of_name(name, at, from, true, no_in, store)
    }

    pub(super) fn after_yield(&mut self, at: u32, no_in: bool) -> Step {
        let star = self.is(mark("*"));
        if star && !self.lexer.after_line {
            let make = Make::YieldAll;
            self.plan(&[Goal::Assignment { no_in }, Goal::Make { make, at }]);
            return self.advance();
        }
        let ends = match self.lexer.token {
            Token::End => true,
            Token::Mark(t) => [")", "]", "}", ",", ";", ":"].iter().any(|m| mark(m) == t),
            Token::Word(Name::IN | Name::OF) => !self.lexer.escaped,
            _ => false,
        };
        if ends || self.lexer.after_line {
            self.push(Node::Yield(0), at);
        } else {
            let make = Make::Yield;
            self.plan(&[Goal::Assignment { no_in }, Goal::Make { make, at }]);
        }
        Ok(())
    }

    /// Notes an `await` that is an operator.
    pub(super) fn awaits(&mut self, at: u32) -> Step {
        if self.context.in_parameters {
            return self.error("Illegal await-expression in formal parameters of async function");
        }
        self.context.awaits = at + 1;
        if self.context.function == 0 {
            self.tree.module.top_level_await = true;
        }
        Ok(())
    }

    pub(super) fn tail(&mut self, no_in: bool) -> Step {
        if let Token::Mark(t) = self.lexer.token
            && [",", ")", ";", "]", "}", ":"].iter().any(|m| mark(m) == t)
        {
            return Ok(());
        }
        let (calls, chain, above) = (true, false, 0);
        self.plan(&[
            Goal::Postfix { calls, chain },
            Goal::PostfixUpdate,
            Goal::Infix { above, no_in },
            Goal::AssignmentTail { no_in },
        ]);
        Ok(())
    }

    pub(super) fn assignment_tail(&mut self, no_in: bool) -> Step {
        let at = self.at();
        let Token::Mark(token) = self.lexer.token else {
            return Ok(());
        };
        if token == mark("?") {
            let make = Make::Conditional;
            self.plan(&[
                Goal::Assignment { no_in: false },
                Goal::Expect(mark(":")),
                Goal::Assignment { no_in },
                Goal::Make { make, at },
            ]);
            return self.advance();
        }
        let target = self.top();
        if token == mark("=") {
            self.goals.push(Goal::AssignNow { no_in });
            let at = self.tree.places[target as usize];
            return self.assignment_target(target, at, INVALID_ASSIGNMENT);
        }
        if token == mark("=>") {
            return self.error("Malformed arrow function parameter list");
        }
        let Some(make) = compound(token) else {
            return Ok(());
        };
        let of = self.tree.places[target as usize];
        self.simple_target(target, of, INVALID_ASSIGNMENT)?;
        let logical = matches!(make, Make::LogicalAssign(_));
        if logical && self.is_call(target) {
            return Self::error_at(of, INVALID_ASSIGNMENT);
        }
        self.plan(&[Goal::Assignment { no_in }, Goal::Make { make, at }]);
        self.advance()
    }

    pub(super) fn assign_now(&mut self, no_in: bool) -> Step {
        let (make, at) = (Make::Assign, self.at());
        self.plan(&[Goal::Assignment { no_in }, Goal::Make { make, at }]);
        self.advance()
    }

    /// Reads on in an expression whose first operator, an `await`, was read, or with `using` its operand's name too.
    pub(super) fn await_operand(&mut self, at: u32, using: Option<u32>, no_in: bool) -> Step {
        self.awaits(at)?;
        let (make, above) = (Make::Await, 0);
        self.plan(&[
            Goal::Make { make, at },
            Goal::Infix { above, no_in },
            Goal::AssignmentTail { no_in },
        ]);
        if let Some(using) = using {
            let node = self.reference(Name::USING, using)?;
            self.done.push(node);
            let (calls, chain) = (true, false);
            self.plan(&[Goal::Postfix { calls, chain }, Goal::PostfixUpdate]);
        } else {
            let above = u8::MAX;
            self.goals.push(Goal::Unary { above, no_in });
        }
        Ok(())
    }

    fn is_call(&self, at: At) -> bool {
        matches!(
            self.tree.node(self.tree.bare(at)),
            Node::Call { .. } | Node::Eval(_)
        )
    }

    /// ECMAScript §8.6.4 Static Semantics: AssignmentTargetType is simple, or it is a call in sloppy code, which
    /// throws when it is evaluated: §B.3.9 Runtime Errors for Function Call Assignment Targets.
    pub(super) fn simple_target(&self, at: At, place: u32, reason: &'static str) -> Step {
        match self.tree.node(self.tree.bare(at)) {
            Node::Identifier { name, .. } if name != Name::THIS && name != Name::NEW_TARGET => {
                if self.context.strict && matches!(name, Name::EVAL | Name::ARGUMENTS) {
                    return Self::error_at(self.tree.places[at as usize], STRICT_NAME);
                }
                Ok(())
            }
            Node::Member { .. } | Node::Index { .. } | Node::PrivateMember { .. } => Ok(()),
            Node::Call { .. } | Node::Eval(_) if !self.context.strict => Ok(()),
            _ => Self::error_at(place, reason),
        }
    }

    pub(super) fn unary(&mut self, store: &Store, above: u8, no_in: bool) -> Step {
        let at = self.at();
        let make = match self.lexer.token {
            Token::Mark(t) if t == mark("!") => Make::Unary(Unary::Not),
            Token::Mark(t) if t == mark("-") => Make::Unary(Unary::Negate),
            Token::Mark(t) if t == mark("+") => Make::Unary(Unary::Plus),
            Token::Mark(t) if t == mark("~") => Make::Unary(Unary::BitNot),
            Token::Mark(t) if t == mark("++") => Make::Update { by: 1 },
            Token::Mark(t) if t == mark("--") => Make::Update { by: -1 },
            _ if self.is_word(Name::TYPEOF) => Make::Unary(Unary::TypeOf),
            _ if self.is_word(Name::VOID) => Make::Unary(Unary::Void),
            _ if self.is_word(Name::DELETE) => Make::Unary(Unary::Delete),
            _ if self.is_word(Name::AWAIT) && self.context.is_async => {
                self.awaits(at)?;
                Make::Await
            }
            Token::Private(name) if above < RELATION => {
                let node = self.private_use(store, name, at)?;
                let class = u32::MAX;
                self.tree.nodes[node as usize] = Node::PrivateName { name, class };
                self.done.push(node);
                self.goals.push(Goal::PrivateIn { no_in });
                return self.advance();
            }
            _ => {
                let (calls, chain) = (true, false);
                self.plan(&[
                    Goal::Primary,
                    Goal::Postfix { calls, chain },
                    Goal::PostfixUpdate,
                ]);
                return Ok(());
            }
        };
        let above = u8::MAX;
        self.plan(&[Goal::Unary { above, no_in }, Goal::Make { make, at }]);
        self.advance()
    }

    /// ECMAScript §13.5.1.1 Static Semantics: Early Errors of `delete`.
    pub(super) fn check_unary(&self, unary: Unary, a: At, at: u32) -> Step {
        if unary != Unary::Delete {
            return Ok(());
        }
        match self.tree.node(self.tree.bare(a)) {
            Node::Identifier { name, .. }
                if self.context.strict && name != Name::THIS && name != Name::NEW_TARGET =>
            {
                Self::error_at(at, "Delete of an unqualified identifier in strict mode.")
            }
            Node::PrivateMember { .. } => Self::error_at(at, "Private fields can not be deleted"),
            Node::Chain(end) if matches!(self.tree.node(end), Node::PrivateMember { .. }) => {
                Self::error_at(at, "Private fields can not be deleted")
            }
            _ => Ok(()),
        }
    }

    pub(super) fn postfix_update(&mut self) -> Step {
        let by = if self.is(mark("++")) {
            1
        } else if self.is(mark("--")) {
            -1
        } else {
            return Ok(());
        };
        if self.lexer.after_line {
            return Ok(());
        }
        let target = self.pop();
        let at = self.tree.places[target as usize];
        self.simple_target(
            target,
            at,
            "Invalid left-hand side expression in postfix operation",
        )?;
        let prefix = false;
        self.push(Node::Update { target, by, prefix }, at);
        self.advance()
    }

    pub(super) fn infix(&mut self, above: u8, no_in: bool) -> Step {
        let at = self.at();
        let found = match self.lexer.token {
            Token::Mark(token) => infix_of(token),
            Token::Word(Name::IN) if !no_in && !self.lexer.escaped => Some((RELATION, Infix::In)),
            Token::Word(Name::INSTANCEOF) if !self.lexer.escaped => {
                Some((RELATION, Infix::InstanceOf))
            }
            _ => None,
        };
        let Some((binds, infix)) = found.filter(|(binds, _)| *binds > above) else {
            return Ok(());
        };
        let power = matches!(infix, Infix::Math(Math::Exp));
        if power
            && matches!(
                self.tree.node(self.top()),
                Node::Unary { .. } | Node::Await(_)
            )
        {
            return self.error(
                "Unary operator used immediately before exponentiation expression. Parenthesis must be used to disambiguate operator precedence",
            );
        }
        // §13.6 Exponentiation Operator binds to the right.
        let below = if power { binds - 1 } else { binds };
        let make = Make::Infix(infix);
        self.plan(&[
            Goal::Unary {
                above: binds,
                no_in,
            },
            Goal::Infix {
                above: below,
                no_in,
            },
            Goal::Make { make, at },
            Goal::Infix { above, no_in },
        ]);
        self.advance()
    }

    pub(super) fn infix_node(
        &self,
        infix: Infix,
        a: At,
        b: At,
        at: u32,
    ) -> Result<Node, SyntaxError> {
        Ok(match infix {
            Infix::Math(math) => Node::Math { math, a, b },
            Infix::Compare(compare) => Node::Compare { compare, a, b },
            Infix::In => Node::In { a, b },
            Infix::InstanceOf => Node::InstanceOf { a, b },
            Infix::Logical(logical) => {
                // §13.13 Binary Logical Operators: `??` stands beside `&&` and `||` only with parentheses between.
                let mixes = |of: At| match self.tree.node(of) {
                    Node::Logical { logical: other, .. } => {
                        (other == Logical::Nullish) != (logical == Logical::Nullish)
                    }
                    _ => false,
                };
                let wrong = if mixes(b) {
                    Some((self.tree.node(b), self.tree.places[b as usize]))
                } else {
                    mixes(a).then_some((Node::Logical { logical, a, b }, at))
                };
                if let Some((Node::Logical { logical, .. }, at)) = wrong {
                    return Self::error_at(
                        at,
                        match logical {
                            Logical::And => "Unexpected token '&&'",
                            Logical::Or => "Unexpected token '||'",
                            Logical::Nullish => "Unexpected token '??'",
                        },
                    );
                }
                Node::Logical { logical, a, b }
            }
        })
    }

    /// The Literal that the token is.
    fn literal(&self) -> Option<Node> {
        Some(match self.lexer.token {
            Token::Number(value) => Node::Number(value),
            Token::BigInt(digits) => Node::BigInt(digits),
            Token::Text(text) => Node::Text(text),
            Token::Word(Name::NULL) if !self.lexer.escaped => Node::Null,
            Token::Word(Name::TRUE) if !self.lexer.escaped => Node::Boolean(true),
            Token::Word(Name::FALSE) if !self.lexer.escaped => Node::Boolean(false),
            _ => return None,
        })
    }

    pub(super) fn primary(&mut self, store: &Store) -> Step {
        let at = self.at();
        if let Some(node) = self.literal() {
            self.push(node, at);
            return self.advance();
        }
        match self.lexer.token {
            Token::Template { cooked, raw, last } => {
                let (start, tagged) = (self.start(), false);
                return self.piece(start, tagged, cooked, raw, last);
            }
            Token::Word(name) if super::is_reserved(name) && !self.lexer.escaped => {
                return self.primary_word(store, name, at);
            }
            Token::Word(Name::ASYNC) if !self.lexer.escaped => {
                self.goals.push(Goal::AfterPrimaryAsync { at });
            }
            Token::Word(name) => {
                self.check_identifier(store, name)?;
                let node = self.reference(name, at)?;
                self.done.push(node);
            }
            Token::Mark(t) if t == mark("(") => {
                return self.open_paren(at, at, false, false, false);
            }
            Token::Mark(t) if t == mark("[") => {
                let start = self.start();
                self.goals.push(Goal::Element { start, at });
            }
            Token::Mark(t) if t == mark("{") => self.open_object(at),
            Token::Mark(t) if t == mark("/") || t == mark("/=") => {
                self.lexer.as_regexp();
                self.goals.push(Goal::RegexpLiteral);
                return Ok(());
            }
            _ => return self.unexpected(store),
        }
        self.advance()
    }

    fn primary_word(&mut self, store: &Store, name: Name, at: u32) -> Step {
        match name {
            Name::THIS_WORD => {
                let node = self.own(Name::THIS, at);
                self.done.push(node);
            }
            Name::FUNCTION => self.goals.push(Goal::FunctionStar {
                from: at,
                is_async: false,
                part: Part::Expression,
            }),
            Name::CLASS => {
                let part = Part::Expression;
                self.goals.push(Goal::ClassName { from: at, part });
            }
            Name::NEW => self.goals.push(Goal::AfterNew { at }),
            Name::SUPER => self.goals.push(Goal::AfterSuper { at }),
            Name::IMPORT => {
                let place = None;
                self.goals.push(Goal::AfterImport { at, place });
            }
            _ => return self.unexpected(store),
        }
        self.advance()
    }

    pub(super) fn after_primary_async(&mut self, at: u32) -> Step {
        if self.is_word(Name::FUNCTION) && !self.lexer.after_line {
            self.goals.push(Goal::FunctionStar {
                from: at,
                is_async: true,
                part: Part::Expression,
            });
            return self.advance();
        }
        let node = self.reference(Name::ASYNC, at)?;
        self.done.push(node);
        Ok(())
    }

    pub(super) fn after_new(&mut self, at: u32) -> Step {
        if self.is(mark(".")) {
            self.goals.push(Goal::AfterNewDot { at });
            return self.advance();
        }
        let (calls, chain) = (false, false);
        self.plan(&[
            Goal::Primary,
            Goal::Postfix { calls, chain },
            Goal::NewArguments { at },
        ]);
        Ok(())
    }

    pub(super) fn after_new_dot(&mut self, store: &Store, at: u32) -> Step {
        if !self.is_word(Name::TARGET) {
            return self.unexpected(store);
        }
        if !self.context.new_target {
            return Self::error_at(at, "new.target expression is not allowed here");
        }
        let node = self.own(Name::NEW_TARGET, at);
        self.done.push(node);
        self.advance()
    }

    pub(super) fn new_arguments(&mut self, at: u32) -> Step {
        if self.is(mark("(")) {
            let (start, arguments) = (self.start(), Arguments::New(at));
            self.goals.push(Goal::Argument { start, arguments });
            return self.advance();
        }
        let callee = self.pop();
        let arguments = List::default();
        self.push(Node::New { callee, arguments }, at);
        Ok(())
    }

    pub(super) fn after_super(&mut self, at: u32) -> Step {
        let property = self.is(mark(".")) || self.is(mark("["));
        let again = self.goals.last().copied();
        let calls = matches!(again, Some(Goal::Postfix { calls: true, .. }));
        if property && self.context.super_property {
            let this = self.own(Name::THIS, at);
            let home = self.own(Name::HOME, at);
            self.push(Node::Super { this, home }, at);
            return Ok(());
        }
        if self.is(mark("(")) && self.context.super_call && calls {
            let names = self.own(Name::THIS, at);
            self.own(Name::CALLEE, at);
            self.own(Name::NEW_TARGET, at);
            let (start, arguments) = (self.start(), Arguments::Super(names, at));
            self.goals.push(Goal::Argument { start, arguments });
            return self.advance();
        }
        Self::error_at(at, "'super' keyword unexpected here")
    }

    pub(super) fn after_import(&mut self, store: &Store, at: u32, place: Option<Place>) -> Step {
        let dot = self.is(mark("."));
        let paren = self.is(mark("("));
        if let Some(place) = place {
            if !dot && !paren {
                self.check_module_item(place)?;
                return self.begin_import(store);
            }
            // The statement is an expression whose first operand is read here.
            let (start, no_in) = (self.start(), false);
            self.plan(&[
                Goal::Tail { no_in },
                Goal::CommaTail { start, no_in },
                Goal::ExpressionEnds,
            ]);
        }
        if dot {
            self.goals.push(Goal::ImportMeta { at });
            return self.advance();
        }
        if matches!(self.goals.last(), Some(Goal::Postfix { calls: false, .. })) {
            return Self::error_at(at, "Cannot use new with import");
        }
        self.goals.push(Goal::ImportSpecifierCall { at });
        self.expect(store, mark("("))
    }

    pub(super) fn import_meta(&mut self, store: &Store, at: u32) -> Step {
        if !self.is_word(Name::META) {
            return self.unexpected(store);
        }
        if !matches!(self.entry, Entry::Module) {
            return Self::error_at(at, "Cannot use 'import.meta' outside a module");
        }
        self.push(Node::ImportMeta, at);
        self.advance()
    }

    pub(super) fn import_specifier_call(&mut self, at: u32) -> Step {
        if self.is(mark(")")) {
            return self.error("import() requires a specifier");
        }
        let no_in = false;
        self.plan(&[Goal::Assignment { no_in }, Goal::ImportOptions { at }]);
        Ok(())
    }

    /// ECMAScript §13.3.10 Import Calls: behind the specifier.
    pub(super) fn import_options(&mut self, at: u32) -> Step {
        if self.is(mark(",")) {
            self.goals.push(Goal::ImportOption { at });
            return self.advance();
        }
        self.done.push(0);
        self.goals.push(Goal::ImportEnds { at });
        Ok(())
    }

    /// Behind the comma of an import call, which may be its last token.
    pub(super) fn import_option(&mut self, at: u32) -> Step {
        self.goals.push(Goal::ImportEnds { at });
        if self.is(mark(")")) {
            self.done.push(0);
        } else {
            let no_in = false;
            self.plan(&[Goal::Assignment { no_in }, Goal::LastComma]);
        }
        Ok(())
    }

    pub(super) fn import_ends(&mut self, store: &Store, at: u32) -> Step {
        let (options, specifier) = (self.pop(), self.pop());
        self.push(Node::ImportCall { specifier, options }, at);
        self.expect(store, mark(")"))
    }

    /// What follows the object on top: a call, a member or a template.
    pub(super) fn postfix(&mut self, calls: bool, chain: bool) -> Step {
        let again = Goal::Postfix { calls, chain };
        match self.lexer.token {
            Token::Mark(t) if t == mark(".") => {
                self.goals.push(Goal::AfterDot { calls, chain });
                self.advance()
            }
            Token::Mark(t) if t == mark("[") => {
                let (make, at) = (Make::Index, self.at());
                self.plan(&[
                    Goal::Expression { no_in: false },
                    Goal::Expect(mark("]")),
                    Goal::Make { make, at },
                    again,
                ]);
                self.advance()
            }
            Token::Mark(t) if t == mark("(") && calls => {
                // As V8 says it: the name that is called, or the parenthesis behind any other callee.
                let callee = *self.done.last().expect("what is called");
                let is_named = match self.tree.node(callee) {
                    Node::Identifier { .. } => true,
                    Node::Member { name, .. } => !super::is_reserved(name),
                    _ => false,
                };
                let at = if is_named {
                    self.tree.places[callee as usize]
                } else {
                    self.at()
                };
                let (start, arguments) = (self.start(), Arguments::Call(at));
                self.plan(&[Goal::Argument { start, arguments }, again]);
                self.advance()
            }
            Token::Mark(t) if t == mark("?.") => {
                if !calls {
                    return self.error("Invalid optional chain from new expression");
                }
                let object = self.pop();
                let at = self.tree.places[object as usize];
                self.push(Node::Optional(object), at);
                let chain = true;
                self.plan(&[Goal::AfterOptional, Goal::Postfix { calls, chain }]);
                self.advance()
            }
            Token::Template { cooked, raw, last } => {
                if chain {
                    return self.error("Invalid tagged template on optional chain");
                }
                self.goals.push(again);
                let (start, tagged) = (self.start(), true);
                self.piece(start, tagged, cooked, raw, last)
            }
            _ => {
                if chain {
                    let end = self.pop();
                    self.push(Node::Chain(end), self.tree.places[end as usize]);
                }
                Ok(())
            }
        }
    }

    pub(super) fn after_dot(&mut self, store: &Store, calls: bool, chain: bool) -> Step {
        self.goals.push(Goal::Postfix { calls, chain });
        self.member(store)
    }

    fn member(&mut self, store: &Store) -> Step {
        let at = self.at();
        match self.lexer.token {
            Token::Word(name) => {
                let object = self.pop();
                self.push(Node::Member { object, name }, at);
            }
            Token::Private(name) => {
                let object = self.pop();
                if matches!(self.tree.node(object), Node::Super { .. }) {
                    return self.error("Unexpected private field");
                }
                let node = self.private_use(store, name, at)?;
                let class = u32::MAX;
                self.tree.nodes[node as usize] = Node::PrivateMember {
                    object,
                    name,
                    class,
                };
                self.done.push(node);
            }
            _ => return self.unexpected(store),
        }
        self.advance()
    }

    pub(super) fn after_optional(&mut self, store: &Store) -> Step {
        match self.lexer.token {
            // The chain's goal below reads them as it does behind any object.
            Token::Mark(t) if t == mark("(") || t == mark("[") => Ok(()),
            Token::Template { .. } => self.error("Invalid tagged template on optional chain"),
            _ => self.member(store),
        }
    }

    pub(super) fn argument(&mut self, work: &mut Work, start: u32, to: Arguments) -> Step {
        if self.is(mark(")")) {
            let arguments = self.call_list(start, work)?;
            self.apply(to, arguments);
            return self.advance();
        }
        let arguments = to;
        self.plan(&[Goal::ArgumentNext, Goal::Argument { start, arguments }]);
        self.spread_or_one(false)
    }

    /// The arguments of a call, of which Chrome 159 takes no more than of parameters.
    fn call_list(&mut self, start: u32, work: &mut Work) -> Result<List, SyntaxError> {
        let list = self.list(start, work);
        if list.count > super::MOST_GIVEN {
            let what = "Too many arguments in function call (only 65525 allowed)";
            self.error(what)?;
        }
        Ok(list)
    }

    /// An AssignmentExpression, or one behind `...`.
    fn spread_or_one(&mut self, no_in: bool) -> Step {
        if !self.is(mark("...")) {
            self.goals.push(Goal::Assignment { no_in });
            return Ok(());
        }
        let (make, at) = (Make::Spread, self.at());
        self.plan(&[Goal::Assignment { no_in }, Goal::Make { make, at }]);
        self.advance()
    }

    fn apply(&mut self, to: Arguments, arguments: List) {
        if let Arguments::Super(names, at) = to {
            return self.push(Node::SuperCall { names, arguments }, at);
        }
        let callee = self.pop();
        let eval = matches!(
            self.tree.node(self.tree.bare(callee)),
            Node::Identifier {
                name: Name::EVAL,
                ..
            }
        );
        let at = match to {
            Arguments::New(at) => return self.push(Node::New { callee, arguments }, at),
            Arguments::Call(at) => at,
            Arguments::Super(..) => unreachable!("returned above"),
        };
        if eval {
            let strict = self.context.strict;
            // What a text may ask of the function around it without a declaration.
            for name in [
                Name::THIS,
                Name::NEW_TARGET,
                Name::HOME,
                Name::CALLEE,
                Name::ARGUMENTS,
            ] {
                if name != Name::ARGUMENTS || !self.context.no_arguments {
                    self.own(name, at);
                }
            }
            self.names.evaluates(&mut self.tree, strict);
            let number = super::number(self.tree.evals.len());
            self.tree.evals.push(Eval {
                callee,
                arguments,
                scope: self.names.scope,
                strict,
            });
            self.push(Node::Eval(number), at);
        } else {
            self.push(Node::Call { callee, arguments }, at);
        }
    }

    pub(super) fn element(&mut self, work: &mut Work, start: u32, at: u32) -> Step {
        if self.is(mark("]")) {
            let list = self.list(start, work);
            self.push(Node::Array(list), at);
            return self.advance();
        }
        self.goals.push(Goal::Element { start, at });
        if self.is(mark(",")) {
            self.done.push(0);
            return self.advance();
        }
        self.goals.push(Goal::ElementNext);
        self.spread_or_one(false)
    }

    /// The comma behind an element, or the end. One behind a spread element makes the literal no pattern.
    pub(super) fn element_next(&mut self, store: &Store) -> Step {
        self.note_late_comma();
        self.next(store, mark("]"))
    }

    fn note_late_comma(&mut self) {
        let last = self.top();
        if self.is(mark(",")) && matches!(self.tree.node(last), Node::Spread(_)) {
            self.late_commas.insert(last, self.at());
        }
    }

    /// Opens parentheses. A scope waits in those an arrow function may make its parameters.
    fn open_paren(&mut self, from: u32, at: u32, no_in: bool, is_async: bool, arrow: bool) -> Step {
        if arrow {
            self.names.open(&mut self.tree, ScopeKind::Group);
        }
        self.parens.push(Paren {
            from,
            at,
            start: self.start(),
            no_in,
            is_async,
            arrow,
            only_parameters: None,
        });
        self.goals.push(Goal::Paren);
        self.advance()
    }

    fn open_paren_now(&mut self) -> &mut Paren {
        self.parens.last_mut().expect("parentheses are read")
    }

    /// Behind `(` or a comma.
    pub(super) fn paren(&mut self) -> Step {
        let at = self.at();
        let rest = self.is(mark("..."));
        let end = self.is(mark(")"));
        let paren = self.open_paren_now();
        if end {
            if !paren.is_async {
                paren.only_parameters = Some(at);
            }
            self.goals.push(Goal::AfterParen);
            return self.advance();
        }
        if rest && !paren.is_async {
            paren.only_parameters = Some(at);
        }
        self.goals.push(Goal::ParenNext);
        self.spread_or_one(false)
    }

    pub(super) fn paren_next(&mut self, store: &Store) -> Step {
        if self.is(mark(",")) {
            let last = self.tree.node(self.top());
            if matches!(last, Node::Spread(_)) && !self.open_paren_now().is_async {
                return self.error("Rest parameter must be last formal parameter");
            }
            self.note_late_comma();
            self.goals.push(Goal::Paren);
            return self.advance();
        }
        self.goals.push(Goal::AfterParen);
        self.expect(store, mark(")"))
    }

    pub(super) fn after_paren(&mut self, work: &mut Work) -> Step {
        let paren = self.parens.pop().expect("parentheses end once");
        let no_in = paren.no_in;
        if self.is(mark("=>")) && paren.arrow && !self.lexer.after_line {
            let context = &self.context;
            if context.yields > paren.at {
                let reason = "Yield expression not allowed in formal parameter";
                return Self::error_at(context.yields - 1, reason);
            }
            let awaits = if paren.is_async {
                context.awaits.max(context.await_names)
            } else {
                context.awaits
            };
            if awaits > paren.at {
                let reason = "Illegal await-expression in formal parameters of async function";
                return Self::error_at(awaits - 1, reason);
            }
            let parameters = self.list(paren.start, work);
            self.arrow_of_list(parameters, paren.from, paren.is_async, no_in);
            return Ok(());
        }
        if let Some(at) = paren.only_parameters {
            let end = self.lexer.end_before == at as usize + 1;
            return Self::error_at(
                at,
                if end {
                    "Unexpected token ')'"
                } else {
                    "Unexpected token '...'"
                },
            );
        }
        if paren.arrow {
            self.names.leave_group(&self.tree);
        }
        if paren.is_async {
            let callee = self.reference(Name::ASYNC, paren.from)?;
            let arguments = self.call_list(paren.start, work)?;
            self.push(Node::Call { callee, arguments }, paren.from);
        } else {
            if self.start() > paren.start + 1 {
                let list = self.list(paren.start, work);
                self.push(Node::Comma(list), paren.at);
            }
            let inner = self.pop();
            self.push(Node::Group(inner), paren.at);
        }
        // Parentheses of an operand are followed by the goals its own reader left.
        let operand = !paren.arrow && !paren.is_async;
        if operand { Ok(()) } else { self.tail(no_in) }
    }

    /// A template's piece that was read, and what follows it.
    fn piece(
        &mut self,
        start: u32,
        tagged: bool,
        cooked: Option<Name>,
        raw: Name,
        last: bool,
    ) -> Step {
        if let (None, false) = (cooked, tagged) {
            let error = self.lexer.bad_escape.clone();
            return Err(error.expect("what is wrong with an escape"));
        }
        self.push(Node::Piece { cooked, raw }, self.at());
        if last {
            self.goals.push(Goal::TemplatePiece { start, tagged });
        } else {
            self.plan(&[
                Goal::Expression { no_in: false },
                Goal::TemplateNext { start, tagged },
            ]);
        }
        self.advance()
    }

    /// The piece behind a substitution, or the end behind the last piece.
    pub(super) fn template_piece(&mut self, work: &mut Work, start: u32, tagged: bool) -> Step {
        if let (Token::Template { cooked, raw, last }, false) = (
            self.lexer.token,
            matches!(self.tree.node(self.top()), Node::Piece { .. }),
        ) {
            return self.piece(start, tagged, cooked, raw, last);
        }
        let at = self.tree.places[self.done[start as usize] as usize];
        let parts = self.list(start, work);
        if tagged {
            let tag = self.pop();
            self.push(Node::Tagged { tag, parts }, at);
        } else {
            self.push(Node::Template(parts), at);
        }
        Ok(())
    }

    pub(super) fn regexp_literal(&mut self, store: &Store) -> Step {
        let Token::Regexp { pattern, flags } = self.lexer.token else {
            unreachable!("the lexer reads a regular expression where it was told to");
        };
        let checker = Checker::new(store.text(pattern).clone(), store.text(flags).clone());
        self.regexp = Some((pattern, flags, self.at(), checker));
        self.goals.push(Goal::RegexpCheck);
        self.advance()
    }

    /// ECMAScript §13.2.7.1 Static Semantics: Early Errors: the pattern and the flags are read.
    pub(super) fn regexp_check(&mut self, store: &Store, work: &mut Work) -> Step {
        let (pattern, flags, at, checker) = self.regexp.as_mut().expect("a literal is checked");
        let (pattern, flags, at) = (*pattern, *flags, *at);
        match checker.step(work) {
            Poll::Pending => self.goals.push(Goal::RegexpCheck),
            Poll::Ready(Ok(())) => {
                self.regexp = None;
                let number = super::number(self.tree.regexps.len());
                self.tree.regexps.push(Regexp { pattern, flags });
                self.push(Node::Regexp(number), at);
            }
            Poll::Ready(Err(error)) => {
                if error.reason == Reason::Flags {
                    return Self::error_at(at, "Invalid regular expression flags");
                }
                let message = error.message(store.text(pattern), store.text(flags));
                return Self::error_at(at, message.to_string());
            }
        }
        Ok(())
    }

    /// Remembers an error of the literal read last that a pattern of its text does not have.
    pub(super) fn cover(&mut self, literal: At, at: u32, reason: &'static str) {
        let reason = Some(reason);
        self.covers.push(Cover {
            literal,
            at,
            reason,
        });
    }

    /// The room an object made by the function starts with.
    pub(super) fn note_this(&mut self, target: At) {
        let Node::Member { object, name } = self.tree.node(target) else {
            return;
        };
        let this = Name::THIS;
        if !matches!(self.tree.node(object), Node::Identifier { name, .. } if name == this) {
            return;
        }
        let function = &mut self.tree.functions[self.context.function as usize];
        let names = &mut function.this_names;
        if function.kind != FunctionKind::Arrow && names.len() < THIS_ROOM && !names.contains(&name)
        {
            names.push(name);
        }
    }
}

/// Properties an object has room for from the start; the names past them are not counted.
const THIS_ROOM: usize = 24;
