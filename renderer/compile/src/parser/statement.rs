//! ECMAScript §14 Statements and Declarations.

use super::goal::{Ends, Goal, Make, Part, Place};
use super::{Parser, Step};
use crate::lexer::{SyntaxError, Token, Unit, mark};
use renderer_base::Work;
use renderer_content::store::{Name, Store};
use renderer_content::tree::{At, Declared, Node, ScopeKind};

/// A label whose statement is read.
#[derive(Clone, Copy, Debug)]
pub struct Label {
    name: Name,
    at: u32,
    jump: u32,
    /// What a `continue` to it goes on with: the loop it stands in front of.
    again: Option<u32>,
}

/// A `for` whose head is read.
#[derive(Clone, Copy, Debug)]
pub struct For {
    at: u32,
    scope: u32,
    jump: u32,
    is_await: bool,
    kind: ForKind,
    /// The nodes read before it, and the bindings made.
    start: u32,
    bindings: u32,
    declared: Option<Declared>,
    /// The head begins with `let` as a name, which no `for (… of …)` may.
    is_let: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ForKind {
    Plain,
    In,
    Of,
}

const NO_IN: bool = true;
const EXPRESSION: Goal = Goal::Expression { no_in: false };

impl<U: Unit> Parser<U> {
    /// ECMAScript §11.2.1 Directive Prologues and the Use Strict Directive.
    pub(super) fn directives(&mut self, start: u32, ends: Ends) -> Step {
        let Token::Text(name) = self.lexer.token else {
            self.goals.push(Goal::Statements { start, ends });
            return self.body_begins();
        };
        let units = self.lexer.at - self.lexer.start;
        let strict = name == Name::USE_STRICT && !self.lexer.escaped && units == 12;
        let at = self.at();
        self.context.directive = self.context.directive.or(self.lexer.legacy);
        self.plan(&[
            Goal::Statement(Place::List),
            Goal::AfterDirective { at, strict },
            Goal::Directives { start, ends },
        ]);
        Ok(())
    }

    /// Whether the statement that began with a text was that text alone.
    pub(super) fn after_directive(&mut self, at: u32, strict: bool) -> Step {
        let alone = match self.tree.node(self.top()) {
            Node::Expression(text) => {
                matches!(self.tree.node(text), Node::Text(_))
                    && self.tree.places[text as usize] == at
            }
            _ => false,
        };
        if !alone {
            let Some(Goal::Directives { start, ends }) = self.goals.pop() else {
                unreachable!("a directive stands among directives");
            };
            self.goals.push(Goal::Statements { start, ends });
            return self.body_begins();
        }
        if strict {
            if !self.context.simple {
                return Self::error_at(
                    at,
                    "Illegal 'use strict' directive in function with non-simple parameter list",
                );
            }
            self.context.strict = true;
            self.tree.functions[self.context.function as usize].strict = true;
            if let Some(legacy) = self.context.directive {
                return Err(SyntaxError::new(legacy.at, legacy.reason));
            }
        }
        Ok(())
    }

    pub(super) fn statements(
        &mut self,
        store: &Store,
        work: &mut Work,
        start: u32,
        ends: Ends,
    ) -> Step {
        self.check_covers()?;
        let at_end = self.lexer.token == Token::End;
        let ended = match ends {
            Ends::Source => at_end,
            Ends::Brace => self.is(mark("}")),
            Ends::Case => {
                self.is(mark("}")) || self.is_word(Name::CASE) || self.is_word(Name::DEFAULT)
            }
        };
        if ended {
            let list = self.list(start, work);
            self.push(Node::Statements(list), self.at());
            if ends == Ends::Brace {
                self.advance()?;
            }
            return Ok(());
        }
        if at_end {
            return self.unexpected(store);
        }
        self.plan(&[
            Goal::Statement(Place::List),
            Goal::Statements { start, ends },
        ]);
        Ok(())
    }

    pub(super) fn statement(&mut self, store: &Store, place: Place) -> Step {
        let at = self.at();
        let labels = std::mem::take(&mut self.fresh_labels);
        match self.lexer.token {
            Token::Mark(t) if t == mark("{") => {
                self.goals.push(Goal::Block(ScopeKind::Block));
                Ok(())
            }
            Token::Mark(t) if t == mark(";") => {
                self.done.push(0);
                self.advance()
            }
            Token::Word(name) if self.lexer.escaped => self.word_statement(store, name, at, place),
            Token::Word(name) => self.keyword(store, name, at, place, labels),
            _ => {
                self.plan(&[EXPRESSION, Goal::ExpressionEnds]);
                Ok(())
            }
        }
    }

    /// The goals an expression ends with that begins a statement in `place`, or the head of a `for`.
    fn expression_follows(&mut self, place: Option<Place>) -> bool {
        let (start, no_in) = (self.start(), place.is_none());
        self.goals.push(if place.is_some() {
            Goal::ExpressionEnds
        } else {
            Goal::ForAfterExpression
        });
        self.goals.push(Goal::CommaTail { start, no_in });
        no_in
    }

    /// Whether a `using` or `await using` may go on as a declaration: with a name on its line.
    fn uses_a_word(&self) -> bool {
        self.binds_a_word() && !self.lexer.after_line
    }

    /// ECMAScript §14.3.1 Let, Const, Using, and Await Using Declarations.
    fn declare_using(&mut self, store: &Store, declared: Declared, place: Option<Place>) -> Step {
        if place.is_none() {
            self.for_binding(declared);
            return Ok(());
        }
        // Not where a script or a case ends without a block around it.
        let kind = self.tree.scopes[self.names.scope as usize].kind;
        if matches!(
            kind,
            ScopeKind::Script | ScopeKind::Eval | ScopeKind::Switch
        ) {
            return self.unexpected(store);
        }
        self.declarations(declared);
        Ok(())
    }

    pub(super) fn after_using(&mut self, store: &Store, at: u32, place: Option<Place>) -> Step {
        if self.uses_a_word() {
            if place.is_none() && self.is_word(Name::OF) {
                let of = self.at();
                self.goals.push(Goal::ForAfterUsingOf { at, of });
                return self.advance();
            }
            return self.declare_using(store, Declared::Using, place);
        }
        let name = Name::USING;
        if let Some(place) = place {
            self.goals.push(Goal::AfterWord { name, at, place });
            return Ok(());
        }
        self.for_name(name, at);
        Ok(())
    }

    pub(super) fn after_await(&mut self, at: u32, place: Option<Place>) -> Step {
        if self.is_word(Name::USING) && !self.lexer.after_line {
            let using = self.at();
            self.goals.push(Goal::AfterAwaitUsing { at, using, place });
            return self.advance();
        }
        let no_in = self.expression_follows(place);
        self.await_operand(at, None, no_in)
    }

    pub(super) fn after_await_using(
        &mut self,
        store: &Store,
        at: u32,
        using: u32,
        place: Option<Place>,
    ) -> Step {
        if self.uses_a_word() {
            self.awaits(at)?;
            return self.declare_using(store, Declared::AwaitUsing, place);
        }
        let no_in = self.expression_follows(place);
        self.await_operand(at, Some(using), no_in)
    }

    /// `for (using of = …;;)` declares the name `of`, and any other head loops over what follows.
    pub(super) fn for_after_using_of(&mut self, store: &Store, at: u32, of: u32) -> Step {
        if self.is(mark("=")) {
            let declared = Declared::Using;
            self.for_binding(declared);
            self.goals.pop();
            let node = self.declare(store, Name::OF, declared, of)?;
            self.done.push(node);
            return Ok(());
        }
        let node = self.reference(Name::USING, at)?;
        self.done.push(node);
        self.for_().kind = ForKind::Of;
        self.for_object_follows();
        Ok(())
    }

    /// A statement whose first word is not reserved: an expression or a label.
    fn word_statement(&mut self, store: &Store, name: Name, at: u32, place: Place) -> Step {
        let operator = (name == Name::YIELD && self.context.generator)
            || (name == Name::AWAIT && self.context.is_async);
        if operator {
            if name == Name::AWAIT && place == Place::List && !self.lexer.escaped {
                let place = Some(place);
                self.goals.push(Goal::AfterAwait { at, place });
                return self.advance();
            }
            self.plan(&[EXPRESSION, Goal::ExpressionEnds]);
            return Ok(());
        }
        self.check_identifier(store, name)?;
        self.goals.push(Goal::AfterWord { name, at, place });
        self.advance()
    }

    pub(super) fn after_word(&mut self, store: &Store, name: Name, at: u32, place: Place) -> Step {
        if !self.is(mark(":")) {
            let start = self.start();
            let no_in = false;
            self.plan(&[
                Goal::AfterName { name, at, no_in },
                Goal::CommaTail { start, no_in },
                Goal::ExpressionEnds,
            ]);
            return Ok(());
        }
        let known = self.labelled.entry(name).or_default();
        if known.last().is_some_and(|l| *l >= self.context.labels) {
            let text = store.text(name);
            return Self::error_at(at, format!("Label '{text}' has already been declared"));
        }
        known.push(super::number(self.labels.len()));
        let jump = self.jump();
        self.labels.push(Label {
            name,
            at,
            jump,
            again: None,
        });
        self.goals.push(Goal::EndLabel);
        self.goals.push(Goal::Statement(match place {
            Place::List => Place::Label,
            Place::If => Place::Single,
            place => place,
        }));
        self.fresh_labels += 1;
        self.advance()
    }

    pub(super) fn end_label(&mut self) -> Step {
        let label = self.labels.pop().expect("a label ends once");
        self.labelled
            .get_mut(&label.name)
            .and_then(Vec::pop)
            .expect("a label is known by its name");
        let body = self.pop();
        let jump = label.jump;
        self.push(Node::Labelled { body, jump }, label.at);
        Ok(())
    }

    fn jump(&mut self) -> u32 {
        self.jumps += 1;
        self.jumps
    }

    /// Begins a loop, which the labels in front of it name too.
    fn begin_loop(&mut self, labels: usize) -> u32 {
        let jump = self.jump();
        let from = self.labels.len() - labels;
        for label in &mut self.labels[from..] {
            label.again = Some(jump);
        }
        jump
    }

    /// Lets `break` and `continue` mean the loop, until its `EndLoop`.
    fn enter_loop(&mut self, jump: u32) {
        let context = &mut self.context;
        self.left_loops
            .push((context.break_to, context.continue_to));
        (context.break_to, context.continue_to) = (Some(jump), Some(jump));
    }

    pub(super) fn end_loop(&mut self) -> Step {
        let (out, again) = self.left_loops.pop().expect("a loop ends once");
        (self.context.break_to, self.context.continue_to) = (out, again);
        Ok(())
    }

    fn keyword(&mut self, store: &Store, name: Name, at: u32, place: Place, labels: usize) -> Step {
        let (open, close) = (Goal::Expect(mark("(")), Goal::Expect(mark(")")));
        let make = |make| Goal::Make { make, at };
        match name {
            Name::VAR | Name::CONST => {
                if name == Name::CONST && place != Place::List {
                    return self.unexpected(store);
                }
                let declared = if name == Name::VAR {
                    Declared::Var
                } else {
                    Declared::Const
                };
                self.declarations(declared);
            }
            Name::LET => self.goals.push(Goal::AfterLet { at, place }),
            Name::USING if place == Place::List => {
                let place = Some(place);
                self.goals.push(Goal::AfterUsing { at, place });
            }
            Name::FUNCTION => {
                self.check_function_place(place, false)?;
                let (from, is_async) = (at, false);
                let part = Part::Declaration(place);
                self.goals.push(Goal::FunctionStar {
                    from,
                    is_async,
                    part,
                });
            }
            Name::CLASS => {
                if place != Place::List {
                    return self.unexpected(store);
                }
                let part = Part::Declaration(place);
                self.goals.push(Goal::ClassName { from: at, part });
            }
            Name::ASYNC => self.goals.push(Goal::AfterAsync {
                at,
                no_in: false,
                place: Some(place),
            }),
            Name::IF => self.plan(&[
                open,
                EXPRESSION,
                close,
                Goal::Statement(Place::If),
                Goal::Else,
                make(Make::If),
            ]),
            Name::FOR => self.begin_for(at, labels),
            Name::WHILE => {
                let jump = self.begin_loop(labels);
                self.enter_loop(jump);
                self.plan(&[
                    open,
                    EXPRESSION,
                    close,
                    Goal::Statement(Place::Single),
                    make(Make::While { jump }),
                    Goal::EndLoop,
                ]);
            }
            Name::DO => {
                let jump = self.begin_loop(labels);
                self.enter_loop(jump);
                self.plan(&[
                    Goal::Statement(Place::Single),
                    Goal::EndLoop,
                    Goal::DoTest { at, jump },
                ]);
            }
            Name::SWITCH => self.plan(&[open, EXPRESSION, close, Goal::SwitchOpen { at }]),
            Name::RETURN => {
                if !self.context.returns {
                    return self.error("Illegal return statement");
                }
                self.goals.push(Goal::AfterReturn { at });
            }
            Name::THROW => self.goals.push(Goal::AfterThrow { at }),
            Name::BREAK | Name::CONTINUE => {
                let again = name == Name::CONTINUE;
                self.goals.push(Goal::AfterJump { at, again });
            }
            Name::TRY => self.plan(&[Goal::Block(ScopeKind::Block), Goal::Handler { at }]),
            Name::WITH => {
                if self.context.strict {
                    return self.error("Strict mode code may not include a with statement");
                }
                self.plan(&[open, EXPRESSION, close, Goal::WithOpen { at }]);
            }
            Name::DEBUGGER => {
                self.push(Node::Debugger, at);
                self.goals.push(Goal::Semicolon);
            }
            Name::IMPORT => {
                let place = Some(place);
                self.goals.push(Goal::AfterImport { at, place });
            }
            Name::EXPORT => {
                self.check_module_item(place)?;
                self.goals.push(Goal::AfterExport);
            }
            name if super::is_reserved(name) => {
                self.plan(&[EXPRESSION, Goal::ExpressionEnds]);
                return Ok(());
            }
            name => return self.word_statement(store, name, at, place),
        }
        self.advance()
    }

    /// ECMAScript §16.2 Modules: whether an import or an export declaration may stand here.
    pub(super) fn check_module_item(&self, place: Place) -> Step {
        let module = self.tree.scopes[0].kind == ScopeKind::Module;
        if !module {
            return self.error(if self.is_word(Name::EXPORT) {
                "Unexpected token 'export'"
            } else {
                "Cannot use import statement outside a module"
            });
        }
        if place != Place::List || self.names.scope != 0 {
            return self
                .error("An import or export declaration may only appear at top level of a module");
        }
        Ok(())
    }

    fn single_lexical<T>(&self) -> Result<T, SyntaxError> {
        self.error("Lexical declaration cannot appear in a single-statement context")
    }

    /// Whether a function may be declared here: ECMAScript §B.3.1 Labelled Function Declarations and §B.3.3
    /// FunctionDeclarations in IfStatement Statement Clauses.
    pub(super) fn check_function_place(&self, place: Place, is_async: bool) -> Step {
        if place == Place::List {
            return Ok(());
        }
        if is_async {
            return self
                .error("Async functions can only be declared at the top level or inside a block.");
        }
        if self.context.strict {
            return self.error(
                "In strict mode code, functions can only be declared at top level or inside a block.",
            );
        }
        if place == Place::Single {
            return self.error(
                "In non-strict mode code, functions can only be declared at top level, inside a block, or as the body of an if statement.",
            );
        }
        Ok(())
    }

    /// A `let` that began a statement: ECMAScript §14.5 Expression Statement and §14.3.1 Let, Const, Using, and Await Using
    /// Declarations.
    pub(super) fn after_let(&mut self, at: u32, place: Place) -> Step {
        let name = Name::LET;
        let bracket = self.is(mark("["));
        let declares = bracket || self.is(mark("{")) || self.binds_a_word();
        if place == Place::List && declares {
            let (start, declared) = (self.start(), Declared::Let);
            let no_in = false;
            self.plan(&[
                Goal::Declaration {
                    start,
                    declared,
                    no_in,
                },
                Goal::Semicolon,
            ]);
            return Ok(());
        }
        if bracket || (declares && !self.lexer.after_line) {
            return self.single_lexical();
        }
        if self.context.strict {
            return Self::error_at(at, super::STRICT_RESERVED);
        }
        self.goals.push(Goal::AfterWord { name, at, place });
        Ok(())
    }

    /// Whether the token behind a `let` is a word a declaration can go on with.
    fn binds_a_word(&self) -> bool {
        match self.lexer.token {
            Token::Word(Name::IN | Name::INSTANCEOF) => self.lexer.escaped,
            Token::Word(_) => true,
            _ => false,
        }
    }

    pub(super) fn expression_ends(&mut self, store: &Store) -> Step {
        let expression = self.pop();
        let at = self.tree.places[expression as usize];
        self.push(Node::Expression(expression), at);
        self.semicolon(store)
    }

    /// ECMAScript §12.10.1 Rules of Automatic Semicolon Insertion.
    pub(super) fn semicolon(&mut self, store: &Store) -> Step {
        if self.is(mark(";")) {
            return self.advance();
        }
        if self.ends_statement() {
            return Ok(());
        }
        self.unexpected(store)
    }

    /// Whether a semicolon stands before the token without being written.
    fn ends_statement(&self) -> bool {
        self.is(mark("}")) || self.lexer.token == Token::End || self.lexer.after_line
    }

    pub(super) fn block(&mut self, store: &Store, kind: ScopeKind) -> Step {
        if !self.is(mark("{")) {
            return self.unexpected(store);
        }
        let scope = self.names.open(&mut self.tree, kind);
        let (start, ends) = (self.start(), Ends::Brace);
        self.plan(&[
            Goal::Statements { start, ends },
            Goal::MakeBlock { scope },
            Goal::CloseScope,
        ]);
        self.advance()
    }

    pub(super) fn make_block(&mut self, scope: u32) -> Step {
        let at = self.top();
        let Node::Statements(list) = self.tree.node(at) else {
            unreachable!("a block is made of statements");
        };
        self.tree.nodes[at as usize] = Node::Block { scope, list };
        Ok(())
    }

    pub(super) fn close_scope(&mut self, store: &Store, work: &mut Work) -> Step {
        let closed = self.names.close(&mut self.tree, work);
        if !closed.map_err(|c| Self::conflict(store, &c))? {
            self.goals.push(Goal::CloseScope);
        }
        Ok(())
    }

    pub(super) fn else_(&mut self) -> Step {
        if self.is_word(Name::ELSE) {
            self.goals.push(Goal::Statement(Place::If));
            return self.advance();
        }
        self.done.push(0);
        Ok(())
    }

    fn declarations(&mut self, declared: Declared) {
        let (start, no_in) = (self.start(), false);
        self.plan(&[
            Goal::Declaration {
                start,
                declared,
                no_in,
            },
            Goal::Semicolon,
        ]);
    }

    /// One declarator: its bindings stand in `declaring` until its initializer was read.
    pub(super) fn declaration(&mut self, start: u32, declared: Declared, no_in: bool) -> Step {
        let from = super::number(self.tree.bindings.len());
        self.declaring.push((from, from));
        self.plan(&[
            Goal::BindingTarget(declared),
            Goal::Declarator { declared, no_in },
            Goal::DeclarationNext {
                start,
                declared,
                no_in,
            },
        ]);
        Ok(())
    }

    pub(super) fn declarator(&mut self, declared: Declared, no_in: bool) -> Step {
        let to = super::number(self.tree.bindings.len());
        self.declaring.last_mut().expect("a declaration").1 = to;
        let at = self.at();
        let using = match declared {
            Declared::Using => Some(false),
            Declared::AwaitUsing => Some(true),
            _ => None,
        };
        if self.is(mark("=")) {
            let make = using.map_or(Make::Declare, |is_await| Make::Using { is_await });
            self.plan(&[Goal::Assignment { no_in }, Goal::Make { make, at }]);
            return self.advance();
        }
        let target = self.top();
        if !matches!(self.tree.node(target), Node::Identifier { .. }) {
            return self.error("Missing initializer in destructuring declaration");
        }
        match declared {
            Declared::Const => {
                return self.error("Missing initializer in const declaration");
            }
            Declared::Using => return self.error("Missing initializer in using declaration"),
            Declared::AwaitUsing => {
                return self.error("Missing initializer in await using declaration");
            }
            _ => {}
        }
        // §14.3.2.1: a `var` without an initializer writes nothing.
        let value = if declared == Declared::Var {
            0
        } else {
            self.tree.add(Node::Undefined, at)
        };
        self.done.push(value);
        self.make(Make::Declare, at)
    }

    pub(super) fn declaration_next(
        &mut self,
        work: &mut Work,
        start: u32,
        declared: Declared,
        no_in: bool,
    ) -> Step {
        if self.is(mark(",")) {
            self.goals.push(Goal::Declaration {
                start,
                declared,
                no_in,
            });
            return self.advance();
        }
        let list = self.list(start, work);
        self.push(Node::Statements(list), self.at());
        Ok(())
    }

    fn begin_for(&mut self, at: u32, labels: usize) {
        let jump = self.begin_loop(labels);
        let scope = self.names.open(&mut self.tree, ScopeKind::Loop);
        self.fors.push(For {
            at,
            scope,
            jump,
            is_await: false,
            kind: ForKind::Plain,
            start: self.start(),
            bindings: super::number(self.tree.bindings.len()),
            declared: None,
            is_let: false,
        });
        self.goals.push(Goal::ForOpen);
    }

    fn for_(&mut self) -> &mut For {
        self.fors.last_mut().expect("a `for` is read")
    }

    pub(super) fn for_open(&mut self, store: &Store) -> Step {
        if self.is_word(Name::AWAIT) && !self.for_().is_await {
            if !self.context.is_async {
                return self.unexpected(store);
            }
            let at = self.at();
            self.for_().is_await = true;
            self.awaits(at)?;
            self.goals.push(Goal::ForOpen);
            return self.advance();
        }
        self.goals.push(Goal::ForHead);
        self.expect(store, mark("("))
    }

    pub(super) fn for_head(&mut self) -> Step {
        let at = self.at();
        let of = *self.for_();
        if self.is(mark(";")) && !of.is_await {
            self.done.push(0);
            self.goals.push(Goal::ForTest);
            return Ok(());
        }
        match self.lexer.token {
            Token::Word(Name::VAR) if !self.lexer.escaped => self.for_binding(Declared::Var),
            Token::Word(Name::CONST) if !self.lexer.escaped => self.for_binding(Declared::Const),
            Token::Word(Name::LET) if !self.lexer.escaped => {
                self.goals.push(Goal::ForAfterLet { at });
            }
            Token::Word(Name::ASYNC) if !self.lexer.escaped && of.is_await => {
                self.goals.push(Goal::ForAfterAsync { at });
            }
            Token::Word(Name::USING) if !self.lexer.escaped => {
                self.goals.push(Goal::AfterUsing { at, place: None });
            }
            Token::Word(Name::AWAIT) if !self.lexer.escaped && self.context.is_async => {
                self.goals.push(Goal::AfterAwait { at, place: None });
            }
            _ => {
                let no_in = NO_IN;
                self.plan(&[Goal::Expression { no_in }, Goal::ForAfterExpression]);
                return Ok(());
            }
        }
        self.advance()
    }

    fn for_binding(&mut self, declared: Declared) {
        let bindings = super::number(self.tree.bindings.len());
        self.declaring.push((bindings, bindings));
        self.for_().declared = Some(declared);
        self.plan(&[Goal::BindingTarget(declared), Goal::ForAfterBinding]);
    }

    /// The expression a head goes on with whose first word was read.
    fn for_name(&mut self, name: Name, at: u32) {
        let (start, no_in) = (self.start(), NO_IN);
        self.plan(&[
            Goal::AfterName { name, at, no_in },
            Goal::CommaTail { start, no_in },
            Goal::ForAfterExpression,
        ]);
    }

    pub(super) fn for_after_let(&mut self, at: u32) -> Step {
        if self.is(mark("[")) || self.is(mark("{")) || self.binds_a_word() {
            self.for_binding(Declared::Let);
            return Ok(());
        }
        if self.context.strict {
            return Self::error_at(at, super::STRICT_RESERVED);
        }
        self.for_().is_let = true;
        self.for_name(Name::LET, at);
        Ok(())
    }

    /// `for await (async of …)`, where `async` is a name.
    pub(super) fn for_after_async(&mut self, at: u32) -> Step {
        if self.is_word(Name::OF) {
            self.for_name(Name::ASYNC, at);
            return Ok(());
        }
        let (start, no_in, place) = (self.start(), NO_IN, None);
        self.plan(&[
            Goal::AfterAsync { at, no_in, place },
            Goal::CommaTail { start, no_in },
            Goal::ForAfterExpression,
        ]);
        Ok(())
    }

    /// The kind of loop the token says, if it is `in` or `of`.
    fn for_kind(&mut self) -> Option<ForKind> {
        if self.is_word(Name::OF) {
            Some(ForKind::Of)
        } else if self.is_word(Name::IN) && !self.for_().is_await {
            Some(ForKind::In)
        } else {
            None
        }
    }

    pub(super) fn for_after_binding(&mut self) -> Step {
        let at = self.at();
        let start = self.for_().start;
        let declared = self.for_().declared.expect("a head that declares");
        if let Some(kind) = self.for_kind() {
            self.declaring.pop();
            self.for_().kind = kind;
            let target = self.pop();
            let is_await = declared == Declared::AwaitUsing;
            let node = if is_await || declared == Declared::Using {
                if kind == ForKind::In {
                    return self.error("Invalid 'using' in for-in loop");
                }
                Node::Using {
                    target,
                    value: 0,
                    is_await,
                }
            } else {
                Node::Declare { target, value: 0 }
            };
            self.push(node, at);
            self.goals.push(Goal::ForObject);
            return Ok(());
        }
        let no_in = NO_IN;
        self.plan(&[
            Goal::Declarator { declared, no_in },
            Goal::ForAfterInitializer,
            Goal::DeclarationNext {
                start,
                declared,
                no_in,
            },
            Goal::ForTest,
        ]);
        Ok(())
    }

    /// ECMAScript §B.3.5 Initializers in ForIn Statement Heads.
    pub(super) fn for_after_initializer(&mut self) -> Step {
        let Some(kind) = self.for_kind() else {
            return Ok(());
        };
        let (Node::Declare { target, .. } | Node::Using { target, .. }) =
            self.tree.node(self.top())
        else {
            unreachable!("a declarator was read");
        };
        let name = matches!(self.tree.node(target), Node::Identifier { .. });
        let var = self.for_().declared == Some(Declared::Var);
        if kind == ForKind::Of || !name || !var || self.context.strict {
            let at = self.tree.places[target as usize];
            return Self::error_at(
                at,
                if kind == ForKind::Of {
                    "for-of loop variable declaration may not have an initializer."
                } else {
                    "for-in loop variable declaration may not have an initializer."
                },
            );
        }
        self.for_().kind = kind;
        // The rest of a plain head's goals.
        self.goals.truncate(self.goals.len() - 2);
        self.goals.push(Goal::ForObject);
        Ok(())
    }

    pub(super) fn for_after_expression(&mut self) -> Step {
        let at = self.at();
        let Some(kind) = self.for_kind() else {
            let expression = self.pop();
            self.push(Node::Expression(expression), at);
            self.goals.push(Goal::ForTest);
            return Ok(());
        };
        self.for_().kind = kind;
        let target = self.top();
        let at = self.tree.places[target as usize];
        if kind == ForKind::Of && self.for_().is_let {
            return Self::error_at(at, "The left-hand side of a for-of loop may not be 'let'.");
        }
        self.goals.push(Goal::ForObject);
        self.assignment_target(target, at, "Invalid left-hand side in for-loop")
    }

    /// Reads on from `in` or `of`.
    pub(super) fn for_object(&mut self) -> Step {
        self.for_object_follows();
        self.advance()
    }

    fn for_object_follows(&mut self) {
        let object = match self.for_().kind {
            ForKind::Of => Goal::Assignment { no_in: false },
            _ => EXPRESSION,
        };
        self.plan(&[object, Goal::Expect(mark(")")), Goal::ForBody]);
    }

    pub(super) fn for_test(&mut self, store: &Store) -> Step {
        let semicolon = mark(";");
        if !self.is(semicolon) || self.for_().is_await {
            return self.unexpected(store);
        }
        self.goals.push(Goal::ForUpdate);
        self.advance()
    }

    /// The test, and once it is read the update.
    pub(super) fn for_update(&mut self) -> Step {
        let of = *self.for_();
        let tested = self.start() == of.start + 2;
        let end = mark(if tested { ")" } else { ";" });
        let next = if tested {
            Goal::ForBody
        } else {
            Goal::ForUpdate
        };
        if self.is(end) {
            self.done.push(0);
            self.goals.push(next);
            return self.advance();
        }
        self.plan(&[EXPRESSION, Goal::Expect(end), next]);
        Ok(())
    }

    pub(super) fn for_body(&mut self) -> Step {
        let of = *self.for_();
        if of.kind != ForKind::Plain && of.declared.is_some() {
            // The object is read before the names have a value.
            let ready = self.at();
            let to = of.bindings as usize;
            let scope = &self.tree.scopes[of.scope as usize].bindings;
            debug_assert!(scope.iter().all(|b| *b as usize >= to), "the head's own");
            for binding in scope.clone() {
                self.tree.bindings[binding as usize].ready = ready;
            }
        }
        self.enter_loop(of.jump);
        self.plan(&[
            Goal::Statement(Place::Single),
            Goal::EndLoop,
            Goal::CloseScope,
            Goal::ForEnd,
        ]);
        Ok(())
    }

    pub(super) fn for_end(&mut self) -> Step {
        let of = self.fors.pop().expect("a `for` ends once");
        let (scope, jump) = (of.scope, of.jump);
        let count = if of.kind == ForKind::Plain { 4 } else { 3 };
        let parts = self.parts(count);
        self.push(
            match of.kind {
                ForKind::Plain => Node::For { scope, parts, jump },
                ForKind::In => Node::ForIn { scope, parts, jump },
                ForKind::Of if of.is_await => Node::ForAwait { scope, parts, jump },
                ForKind::Of => Node::ForOf { scope, parts, jump },
            },
            of.at,
        );
        debug_assert!(self.start() == of.start + 1, "a statement is one node");
        Ok(())
    }

    pub(super) fn do_test(&mut self, store: &Store, at: u32, jump: u32) -> Step {
        if !self.is_word(Name::WHILE) {
            return self.unexpected(store);
        }
        let make = Make::DoWhile { jump };
        self.plan(&[
            Goal::Expect(mark("(")),
            EXPRESSION,
            Goal::Expect(mark(")")),
            Goal::Make { make, at },
            Goal::SemicolonAfterDo,
        ]);
        self.advance()
    }

    pub(super) fn switch_open(&mut self, store: &Store, at: u32) -> Step {
        let jump = self.jump();
        let scope = self.names.open(&mut self.tree, ScopeKind::Switch);
        let context = &mut self.context;
        self.left_loops
            .push((context.break_to, context.continue_to));
        context.break_to = Some(jump);
        let (start, default) = (self.start(), false);
        let make = Make::Switch { jump };
        self.plan(&[
            Goal::SwitchCase {
                start,
                scope,
                default,
            },
            Goal::CloseScope,
            Goal::EndLoop,
            Goal::Make { make, at },
        ]);
        self.expect(store, mark("{"))
    }

    pub(super) fn switch_case(
        &mut self,
        store: &Store,
        work: &mut Work,
        start: u32,
        scope: u32,
        default: bool,
    ) -> Step {
        let at = self.at();
        if self.is(mark("}")) {
            let list = self.list(start, work);
            self.push(Node::Block { scope, list }, at);
            return self.advance();
        }
        let is_default = self.is_word(Name::DEFAULT);
        if !is_default && !self.is_word(Name::CASE) {
            return self.unexpected(store);
        }
        if is_default && default {
            return self.error("More than one default clause in switch statement");
        }
        self.plan(&[
            Goal::Expect(mark(":")),
            Goal::Statements {
                start: self.start() + 1,
                ends: Ends::Case,
            },
            Goal::Make {
                make: Make::Case,
                at,
            },
            Goal::SwitchCase {
                start,
                scope,
                default: default || is_default,
            },
        ]);
        if is_default {
            self.done.push(0);
        } else {
            self.goals.push(EXPRESSION);
        }
        self.advance()
    }

    pub(super) fn after_return(&mut self, at: u32) -> Step {
        if self.is(mark(";")) || self.ends_statement() {
            self.push(Node::Return(0), at);
            self.goals.push(Goal::Semicolon);
        } else {
            let make = Make::Return;
            self.plan(&[EXPRESSION, Goal::Make { make, at }, Goal::Semicolon]);
        }
        Ok(())
    }

    pub(super) fn after_throw(&mut self, at: u32) -> Step {
        if self.lexer.after_line {
            return self.error("Illegal newline after throw");
        }
        let make = Make::Throw;
        self.plan(&[EXPRESSION, Goal::Make { make, at }, Goal::Semicolon]);
        Ok(())
    }

    pub(super) fn after_jump(&mut self, store: &Store, at: u32, again: bool) -> Step {
        let node = |jump| {
            if again {
                Node::Continue(jump)
            } else {
                Node::Break(jump)
            }
        };
        self.goals.push(Goal::Semicolon);
        let Token::Word(name) = self.lexer.token else {
            return self.jump_out(at, again, node);
        };
        if self.lexer.after_line {
            return self.jump_out(at, again, node);
        }
        self.check_identifier(store, name)?;
        let known = self.labelled.get(&name).and_then(|l| l.last().copied());
        let Some(label) = known.filter(|l| *l >= self.context.labels) else {
            return self.error(format!("Undefined label '{}'", store.text(name)));
        };
        let label = self.labels[label as usize];
        let to = if again { label.again } else { Some(label.jump) };
        let Some(to) = to else {
            return Self::error_at(
                at,
                format!(
                    "Illegal continue statement: '{}' does not denote an iteration statement",
                    store.text(name)
                ),
            );
        };
        self.push(node(to), at);
        self.advance()
    }

    /// A `break` or a `continue` without a label.
    fn jump_out(&mut self, at: u32, again: bool, node: impl Fn(u32) -> Node) -> Step {
        let (to, reason) = if again {
            (
                self.context.continue_to,
                "Illegal continue statement: no surrounding iteration statement",
            )
        } else {
            (self.context.break_to, "Illegal break statement")
        };
        let Some(to) = to else {
            return Self::error_at(at, reason);
        };
        self.push(node(to), at);
        Ok(())
    }

    pub(super) fn handler(&mut self, at: u32) -> Step {
        if self.is_word(Name::CATCH) {
            self.plan(&[Goal::CatchOpen { at: self.at() }, Goal::Finalizer { at }]);
            return self.advance();
        }
        if !self.is_word(Name::FINALLY) {
            return self.error("Missing catch or finally after try");
        }
        self.done.push(0);
        self.goals.push(Goal::Finalizer { at });
        Ok(())
    }

    pub(super) fn catch_open(&mut self, at: u32) -> Step {
        if self.is(mark("(")) {
            self.goals.push(Goal::CatchParameter { at });
            return self.advance();
        }
        self.done.push(0);
        self.catch_body(at, false, None);
        Ok(())
    }

    pub(super) fn catch_parameter(&mut self, at: u32) -> Step {
        let simple = matches!(self.lexer.token, Token::Word(_));
        self.catch_body(at, simple, Some(Goal::BindingTarget(Declared::Caught)));
        Ok(())
    }

    fn catch_body(&mut self, at: u32, simple: bool, parameter: Option<Goal>) {
        let kind = ScopeKind::Catch { simple };
        let scope = self.names.open(&mut self.tree, kind);
        self.plan(&[
            Goal::Block(ScopeKind::CatchBody),
            Goal::CloseScope,
            Goal::CatchEnd { scope, at },
        ]);
        if let Some(parameter) = parameter {
            self.plan(&[parameter, Goal::Expect(mark(")"))]);
        }
    }

    pub(super) fn finalizer(&mut self, at: u32) -> Step {
        let make = Make::Try;
        self.goals.push(Goal::Make { make, at });
        if self.is_word(Name::FINALLY) {
            self.goals.push(Goal::Block(ScopeKind::Block));
            return self.advance();
        }
        self.done.push(0);
        Ok(())
    }

    pub(super) fn with_open(&mut self, at: u32) -> Step {
        let scope = self.names.open(&mut self.tree, ScopeKind::With);
        self.plan(&[
            Goal::Statement(Place::Single),
            Goal::CloseScope,
            Goal::WithEnd { scope, at },
        ]);
        Ok(())
    }

    /// The names a declaration's target gives a value.
    pub(super) fn bound_names(&self, target: At, names: &mut Vec<(Name, u32)>) {
        let mut left = vec![target];
        while let Some(at) = left.pop() {
            match self.tree.node(at) {
                Node::Identifier { name, .. } => names.push((name, self.tree.places[at as usize])),
                Node::ArrayPattern(list) | Node::ObjectPattern(list) => {
                    left.extend(self.tree.items(list).iter().rev());
                }
                Node::Default { target: at, .. }
                | Node::Rest(at)
                | Node::Property { value: at, .. } => left.push(at),
                Node::Nothing => {}
                node => unreachable!("{node:?} declares nothing"),
            }
        }
    }
}
