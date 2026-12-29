//! ECMAScript §13 to §16 and Annex B as a machine: what is still to be read stands on a stack of goals and what was read
//! on a stack of nodes, so the depth of a page's text is no depth of the host's stack. A goal looks at one token and
//! leaves it at most once, as the last thing it does, so the parser rests between any two goals and inside a token.

mod expression;
mod function;
mod goal;
mod member;
mod module;
mod pattern;
mod statement;

use crate::lexer::{Legacy, Lexer, SyntaxError, Token, Unit, mark};
use crate::names::{Conflict, Names};
use expression::Paren;
use goal::{Ends, Goal, Make};
use member::{Member, OpenClass, OpenObject};
use module::Clause;
use pattern::Convert;
use renderer_base::{Numbered, Text, Work};
use renderer_content::source::{Around, Entry};
use renderer_content::store::{Name, Store};
use renderer_content::tree::{
    At, Declared, Function, FunctionKind, List, Meaning, Node, ScopeKind, Tree,
};
use renderer_regexp::Compiler as RegexpCompiler;
use statement::{For, Label};
use std::borrow::Cow;
use std::sync::Arc;

/// What the text around a goal allows, and what is known of the function it stands in.
#[derive(Clone, Copy, Debug)]
struct Context {
    function: u32,
    strict: bool,
    generator: bool,
    is_async: bool,
    /// `await` is no name, whether or not it is an operator.
    no_await: bool,
    returns: bool,
    super_property: bool,
    super_call: bool,
    new_target: bool,
    no_arguments: bool,

    /// While the parameters are read, and what was found in them that the body decides on.
    in_parameters: bool,
    simple: bool,
    /// A parameter holds an expression.
    expressions: bool,
    /// No two parameters may have one name, whatever the strictness.
    unique: bool,
    duplicate: Option<u32>,
    not_strict: Option<Legacy>,
    /// The octal escape of a directive, which a `"use strict"` behind it forbids too.
    directive: Option<Legacy>,

    /// One more than the place of the last `yield`, the last `await` and the last name `await`, which the parameters
    /// of an arrow function may not hold.
    yields: u32,
    awaits: u32,
    await_names: u32,

    /// The first label and the first cover of this function.
    labels: u32,
    covers: u32,
    break_to: Option<u32>,
    continue_to: Option<u32>,
}

/// An error a literal is unless it becomes a pattern.
#[derive(Clone, Copy, Debug)]
struct Cover {
    literal: At,
    at: u32,
    /// Missing once the literal became one.
    reason: Option<&'static str>,
}

type Step = Result<(), SyntaxError>;

pub struct Parser<U> {
    entry: Entry,
    lexer: Lexer<U>,
    tree: Tree,
    names: Names,
    goals: Vec<Goal>,
    done: Vec<At>,
    context: Context,
    contexts: Vec<Context>,
    covers: Vec<Cover>,
    /// The comma behind the last element of each array literal that ends in a spread one.
    late_commas: Numbered<At, u32>,
    convert: Vec<Convert>,

    labels: Vec<Label>,
    labelled: Numbered<Name, Vec<u32>>,
    /// Labels read last, in front of the statement to come.
    fresh_labels: usize,
    jumps: u32,
    left_loops: Vec<(Option<u32>, Option<u32>)>,
    fors: Vec<For>,
    /// The bindings of each declaration whose initializer is read.
    declaring: Vec<(u32, u32)>,

    parens: Vec<Paren>,
    regexp: Option<(Name, Name, u32, RegexpCompiler)>,

    objects: Vec<OpenObject>,
    members: Vec<Member>,
    /// Why the property name read last is no identifier.
    not_a_name: Option<SyntaxError>,
    classes: Vec<OpenClass>,
    private_uses: Numbered<Name, Vec<At>>,
    private_waiting: usize,

    clause: Clause,
    /// The function or the class declared last, for the export around it.
    declared: Option<(Name, u32)>,
    exported: Numbered<Name, u32>,
    requested: Numbered<Name, Vec<u32>>,
    finished: bool,
}

fn number(at: usize) -> u32 {
    u32::try_from(at).expect("less than 2^32 units of a source")
}

fn is_reserved(name: Name) -> bool {
    (Name::BREAK.0..=Name::THIS_WORD.0).contains(&name.0)
}

fn is_reserved_in_strict(name: Name) -> bool {
    (Name::IMPLEMENTS.0..=Name::YIELD.0).contains(&name.0)
}

const STRICT_RESERVED: &str = "Unexpected strict mode reserved word";
/// Parameters a function can have and arguments a call, where Chrome 159 refuses more.
const MOST_GIVEN: u32 = 65_525;

const STRICT_NAME: &str = "Unexpected eval or arguments in strict mode";

impl<U: Unit> Parser<U> {
    pub fn new(source: Arc<Text>, entry: Entry) -> Parser<U> {
        let module = matches!(entry, Entry::Module);
        let around = match &entry {
            Entry::Eval(around) => around.clone(),
            _ => Around::default(),
        };
        let strict = module || around.strict;
        let (kind, scope) = match entry {
            Entry::Script | Entry::Valued | Entry::Function { .. } => {
                (FunctionKind::Script, ScopeKind::Script)
            }
            Entry::Module => (FunctionKind::Module, ScopeKind::Module),
            Entry::Eval(_) => (FunctionKind::Eval, ScopeKind::Eval),
        };
        let mut tree = Tree::default();
        tree.add(Node::Nothing, 0);
        tree.functions.push(Function {
            name: Name::EMPTY,
            kind,
            is_async: module,
            generator: false,
            strict,
            scope: 0,
            body_scope: 0,
            parameters: List::default(),
            simple: true,
            length: 0,
            body: 0,
            from: 0,
            to: number(source.len()),
            this_names: Vec::new(),
            given_to: 0,
        });
        let mut names = Names::new(module, around.site.is_some());
        names.open(&mut tree, scope);
        let (start, ends) = (0, Ends::Source);
        let first = match entry {
            Entry::Function { .. } => Goal::Statements { start, ends },
            _ => Goal::Directives { start, ends },
        };
        let mut goals = vec![Goal::Finish];
        if module {
            goals.push(Goal::CheckExports { next: 0 });
        }
        goals.extend([Goal::CloseScope, Goal::MakeBlock { scope: 0 }, first]);
        Parser {
            entry,
            lexer: Lexer::new(source, module),
            tree,
            names,
            goals,
            done: Vec::new(),
            context: Context {
                function: 0,
                strict,
                generator: false,
                is_async: module,
                no_await: module,
                returns: false,
                super_property: around.super_property,
                super_call: around.super_call,
                new_target: around.new_target,
                no_arguments: around.no_arguments,
                in_parameters: false,
                simple: true,
                expressions: false,
                unique: false,
                duplicate: None,
                not_strict: None,
                directive: None,
                yields: 0,
                awaits: 0,
                await_names: 0,
                labels: 0,
                covers: 0,
                break_to: None,
                continue_to: None,
            },
            contexts: Vec::new(),
            covers: Vec::new(),
            late_commas: Numbered::default(),
            convert: Vec::new(),
            labels: Vec::new(),
            labelled: Numbered::default(),
            fresh_labels: 0,
            jumps: 0,
            left_loops: Vec::new(),
            fors: Vec::new(),
            declaring: Vec::new(),
            parens: Vec::new(),
            regexp: None,
            objects: Vec::new(),
            members: Vec::new(),
            not_a_name: None,
            classes: Vec::new(),
            private_uses: Numbered::default(),
            private_waiting: 0,
            clause: Clause::default(),
            declared: None,
            exported: Numbered::default(),
            requested: Numbered::default(),
            finished: false,
        }
    }

    /// Goes on until the text is read (true) or the work is done.
    pub fn step(&mut self, store: &Store, work: &mut Work) -> Result<bool, SyntaxError> {
        while let Some(&goal) = self.goals.last() {
            if !self.lexer.is_ready() && !self.lexer.read(store, work)? {
                return Ok(false);
            }
            if work.is_done() {
                return Ok(false);
            }
            // Charged behind the goal, so that one that rests by itself has work to go on with.
            self.goals.pop();
            self.reach(goal, store, work)?;
            work.charge(1);
        }
        debug_assert!(self.finished, "a parse ends in its last goal");
        Ok(true)
    }

    pub fn take_tree(&mut self) -> Tree {
        assert!(self.finished, "the text is read before its tree is taken");
        if matches!(self.entry, Entry::Module) {
            // One without an `await` at its top runs to its end, as a script does.
            self.tree.functions[0].is_async = self.tree.module.top_level_await;
        }
        std::mem::take(&mut self.tree)
    }

    fn at(&self) -> u32 {
        number(self.lexer.start)
    }

    fn error<T>(&self, reason: impl Into<Cow<'static, str>>) -> Result<T, SyntaxError> {
        Err(SyntaxError::new(self.lexer.start, reason))
    }

    fn error_at<T>(at: u32, reason: impl Into<Cow<'static, str>>) -> Result<T, SyntaxError> {
        Err(SyntaxError::new(at as usize, reason))
    }

    /// The token stands where the grammar has none like it.
    fn unexpected<T>(&self, store: &Store) -> Result<T, SyntaxError> {
        let text = |name| store.text(name);
        self.error(match self.lexer.token {
            Token::End => "Unexpected end of input".to_owned(),
            Token::Number(_) | Token::BigInt(_) => "Unexpected number".to_owned(),
            Token::Text(_) => "Unexpected string".to_owned(),
            Token::Template { .. } => "Unexpected template string".to_owned(),
            Token::Regexp { .. } => "Unexpected regular expression".to_owned(),
            Token::Private(name) => format!("Unexpected identifier '#{}'", text(name)),
            Token::Word(name)
                if self.lexer.escaped
                    && (is_reserved(name)
                        || is_reserved_in_strict(name)
                        || name == Name::AWAIT) =>
            {
                "Keyword must not contain escaped characters".to_owned()
            }
            Token::Word(Name::ENUM) => "Unexpected reserved word".to_owned(),
            Token::Word(Name::AWAIT) if self.context.is_async || self.context.no_await => {
                "Unexpected reserved word".to_owned()
            }
            Token::Word(name) if is_reserved(name) => format!("Unexpected token '{}'", text(name)),
            Token::Word(name) if self.context.strict && is_reserved_in_strict(name) => {
                STRICT_RESERVED.to_owned()
            }
            Token::Word(name) => format!("Unexpected identifier '{}'", text(name)),
            Token::Mark(mark) => {
                let characters = mark.to_le_bytes().into_iter().filter(|b| *b != 0);
                let characters: String = characters.map(char::from).collect();
                format!("Unexpected token '{characters}'")
            }
        })
    }

    #[inline(always)]
    fn is(&self, mark: u32) -> bool {
        self.lexer.token == Token::Mark(mark)
    }

    /// Whether the token is the word itself, as a keyword has to be written.
    #[inline(always)]
    fn is_word(&self, name: Name) -> bool {
        self.lexer.token == Token::Word(name) && !self.lexer.escaped
    }

    fn advance(&mut self) -> Step {
        if let Some(legacy) = self.lexer.legacy.filter(|_| self.context.strict) {
            return Err(SyntaxError::new(legacy.at, legacy.reason));
        }
        self.lexer.advance();
        Ok(())
    }

    fn expect(&mut self, store: &Store, mark: u32) -> Step {
        if !self.is(mark) {
            return self.unexpected(store);
        }
        self.advance()
    }

    /// The comma between two items, or the mark that ends them, which stays.
    fn next(&mut self, store: &Store, end: u32) -> Step {
        if self.is(end) {
            return Ok(());
        }
        self.expect(store, mark(","))
    }

    fn plan(&mut self, goals: &[Goal]) {
        self.goals.extend(goals.iter().rev());
    }

    fn pop(&mut self) -> At {
        self.done
            .pop()
            .expect("a goal reads what the one before it made")
    }

    fn top(&self) -> At {
        *self
            .done
            .last()
            .expect("a goal reads what the one before it made")
    }

    fn push(&mut self, node: Node, at: u32) {
        let node = self.tree.add(node, at);
        self.done.push(node);
    }

    /// The number of nodes read, which a list begins at.
    fn start(&self) -> u32 {
        number(self.done.len())
    }

    /// The nodes made since `start`, as a list.
    fn list(&mut self, start: u32, work: &mut Work) -> List {
        let first = number(self.tree.lists.len());
        self.tree.lists.extend(self.done.drain(start as usize..));
        let count = number(self.tree.lists.len()) - first;
        work.charge(u64::from(count / 16));
        List { first, count }
    }

    /// The place in the lists of the last `count` nodes.
    fn parts(&mut self, count: usize) -> u32 {
        let first = number(self.tree.lists.len());
        let from = self.done.len() - count;
        self.tree.lists.extend(self.done.drain(from..));
        first
    }

    fn identifier_node(&mut self, name: Name, at: u32) -> At {
        let meaning = Meaning::Free;
        self.tree.add(Node::Identifier { name, meaning }, at)
    }

    /// An identifier that reads a binding, or writes one that was declared before.
    fn reference(&mut self, name: Name, at: u32) -> Result<At, SyntaxError> {
        if name == Name::ARGUMENTS && self.context.no_arguments {
            return Self::error_at(
                at,
                "'arguments' is not allowed in class field initializer or static initialization block",
            );
        }
        if name == Name::AWAIT {
            self.context.await_names = at + 1;
        }
        Ok(self.own(name, at))
    }

    /// An identifier of a function's own: `this`, `new.target` and what `super` needs.
    fn own(&mut self, name: Name, at: u32) -> At {
        let node = self.identifier_node(name, at);
        self.names.name(node, name, at);
        node
    }

    /// ECMAScript §13.1.1 Static Semantics: Early Errors of the word that stands here as an identifier.
    fn check_identifier(&self, store: &Store, name: Name) -> Step {
        let context = &self.context;
        let bad = is_reserved(name)
            || (context.strict && is_reserved_in_strict(name))
            || (name == Name::YIELD && context.generator)
            || (name == Name::AWAIT && (context.is_async || context.no_await));
        if bad {
            return self.unexpected(store);
        }
        Ok(())
    }

    /// The word that stands here as the name of a binding.
    fn check_binding(&self, store: &Store, declared: Declared) -> Result<Name, SyntaxError> {
        let Token::Word(name) = self.lexer.token else {
            return self.unexpected(store);
        };
        self.check_identifier(store, name)?;
        if self.context.strict && matches!(name, Name::EVAL | Name::ARGUMENTS) {
            return self.error(STRICT_NAME);
        }
        if name == Name::LET && declared.is_late() {
            return self.error("let is disallowed as a lexically bound name");
        }
        Ok(name)
    }

    /// Remembers a name of the function's head that a strict body forbids.
    fn note_strict(&mut self, name: Name, at: u32) {
        let reason = match name {
            Name::EVAL | Name::ARGUMENTS => STRICT_NAME,
            name if is_reserved_in_strict(name) => STRICT_RESERVED,
            _ => return,
        };
        let at = at as usize;
        self.context.not_strict.get_or_insert(Legacy { at, reason });
    }

    fn conflict(store: &Store, conflict: &Conflict) -> SyntaxError {
        let name = store.text(conflict.name);
        SyntaxError::new(
            conflict.at as usize,
            format!("Identifier '{name}' has already been declared"),
        )
    }

    /// Declares a name and answers the identifier that gives it its first value.
    fn declare(
        &mut self,
        store: &Store,
        name: Name,
        declared: Declared,
        at: u32,
    ) -> Result<At, SyntaxError> {
        self.bind(store, name, declared, at)?;
        let node = self.identifier_node(name, at);
        self.names.declaring(node, name, at);
        Ok(node)
    }

    fn bind(&mut self, store: &Store, name: Name, declared: Declared, at: u32) -> Step {
        if declared == Declared::Parameter {
            let known = self.names.here(name);
            if known.is_some_and(|b| self.tree.bindings[b as usize].declared == declared) {
                self.context.duplicate.get_or_insert(at);
            }
            self.note_strict(name, at);
        }
        self.names
            .declare(&mut self.tree, name, declared, at, false)
            .map_err(|c| Self::conflict(store, &c))?;
        Ok(())
    }

    fn enter(&mut self, context: Context) {
        self.contexts.push(self.context);
        self.context = context;
    }

    fn leave(&mut self) {
        self.context = self.contexts.pop().expect("a context is left once");
    }

    /// Whether every literal of the function's last statement that had to become a pattern did.
    fn check_covers(&mut self) -> Step {
        let from = self.context.covers as usize;
        while self.covers.len() > from {
            let cover = self.covers.pop().expect("just counted");
            if let Some(reason) = cover.reason {
                return Self::error_at(cover.at, reason);
            }
        }
        Ok(())
    }

    /// Gives an anonymous function or class the name of what it is the value of: ECMAScript §8.4.5 Runtime Semantics:
    /// NamedEvaluation.
    fn name_value(&mut self, value: At, name: Name) {
        let own = match self.tree.node(self.tree.bare(value)) {
            Node::Function(function) => &mut self.tree.functions[function as usize].name,
            Node::Class(class) => {
                let constructor = self.tree.classes[class as usize].constructor;
                if let Node::Function(function) = self.tree.node(constructor) {
                    let own = &mut self.tree.functions[function as usize].name;
                    if *own == Name::EMPTY {
                        *own = name;
                    }
                }
                &mut self.tree.classes[class as usize].name
            }
            _ => return,
        };
        if *own == Name::EMPTY {
            *own = name;
        }
    }

    /// `name_value` where the target is an identifier.
    fn name_by(&mut self, value: At, target: At) {
        if let Node::Identifier { name, .. } = self.tree.node(target) {
            return self.name_value(value, name);
        }
        let of = match self.tree.node(self.tree.bare(value)) {
            Node::Class(class) => self
                .tree
                .node(self.tree.classes[class as usize].constructor),
            of => of,
        };
        if let Node::Function(function) = of {
            self.tree.functions[function as usize].given_to = target;
        }
    }

    fn reach(&mut self, goal: Goal, store: &Store, work: &mut Work) -> Step {
        match goal {
            Goal::Directives { start, ends } => self.directives(start, ends),
            Goal::AfterDirective { at, strict } => self.after_directive(at, strict),
            Goal::Statements { start, ends } => self.statements(store, work, start, ends),
            Goal::Statement(place) => self.statement(store, place),
            Goal::AfterLet { at, place } => self.after_let(at, place),
            Goal::AfterUsing { at, place } => self.after_using(store, at, place),
            Goal::AfterAwait { at, place } => self.after_await(at, place),
            Goal::AfterAwaitUsing { at, using, place } => {
                self.after_await_using(store, at, using, place)
            }
            Goal::ForAfterUsingOf { at, of } => self.for_after_using_of(store, at, of),
            Goal::AfterWord { name, at, place } => self.after_word(store, name, at, place),
            Goal::ExpressionEnds => self.expression_ends(store),
            Goal::Block(kind) => self.block(store, kind),
            Goal::MakeBlock { scope } => self.make_block(scope),
            Goal::CloseScope => self.close_scope(store, work),
            Goal::Semicolon => self.semicolon(store),
            Goal::SemicolonAfterDo => {
                if self.is(mark(";")) {
                    self.advance()?;
                }
                Ok(())
            }
            Goal::Expect(mark) => self.expect(store, mark),
            Goal::Else => self.else_(),
            Goal::FunctionBlock { scope } => {
                let list = self.list(self.start() - 1, work);
                self.push(Node::Block { scope, list }, 0);
                Ok(())
            }
            Goal::Declaration {
                start,
                declared,
                no_in,
            } => self.declaration(start, declared, no_in),
            Goal::Declarator { declared, no_in } => self.declarator(declared, no_in),
            Goal::DeclarationNext {
                start,
                declared,
                no_in,
            } => self.declaration_next(work, start, declared, no_in),
            Goal::ForOpen => self.for_open(store),
            Goal::ForHead => self.for_head(),
            Goal::ForAfterLet { at } => self.for_after_let(at),
            Goal::ForAfterAsync { at } => self.for_after_async(at),
            Goal::ForAfterBinding => self.for_after_binding(),
            Goal::ForAfterInitializer => self.for_after_initializer(),
            Goal::ForAfterExpression => self.for_after_expression(),
            Goal::ForObject => self.for_object(),
            Goal::ForTest => self.for_test(store),
            Goal::ForUpdate => self.for_update(),
            Goal::ForBody => self.for_body(),
            Goal::ForEnd => self.for_end(),
            Goal::DoTest { at, jump } => self.do_test(store, at, jump),
            Goal::EndLoop => self.end_loop(),
            Goal::SwitchOpen { at } => self.switch_open(store, at),
            Goal::SwitchCase {
                start,
                scope,
                default,
            } => self.switch_case(store, work, start, scope, default),
            Goal::AfterReturn { at } => self.after_return(at),
            Goal::AfterThrow { at } => self.after_throw(at),
            Goal::AfterJump { at, again } => self.after_jump(store, at, again),
            Goal::EndLabel => self.end_label(),
            Goal::Handler { at } => self.handler(at),
            Goal::CatchOpen { at } => self.catch_open(at),
            Goal::CatchParameter { at } => self.catch_parameter(at),
            Goal::CatchEnd { scope, at } => {
                let (body, target) = (self.pop(), self.pop());
                self.push(
                    Node::Catch {
                        scope,
                        target,
                        body,
                    },
                    at,
                );
                Ok(())
            }
            Goal::Finalizer { at } => self.finalizer(at),
            Goal::WithOpen { at } => self.with_open(at),
            Goal::WithEnd { scope, at } => {
                let (body, object) = (self.pop(), self.pop());
                self.push(
                    Node::With {
                        scope,
                        object,
                        body,
                    },
                    at,
                );
                Ok(())
            }

            Goal::Expression { no_in } => {
                let start = self.start();
                self.plan(&[Goal::Assignment { no_in }, Goal::CommaTail { start, no_in }]);
                Ok(())
            }
            Goal::CommaTail { start, no_in } => self.comma_tail(work, start, no_in),
            Goal::Assignment { no_in } => self.assignment(store, no_in),
            Goal::AfterName { name, at, no_in } => self.after_name(store, name, at, no_in),
            Goal::AfterAsync { at, no_in, place } => self.after_async(store, at, no_in, place),
            Goal::AsyncArrow { name, at, no_in } => self.async_arrow(store, name, at, no_in),
            Goal::AfterYield { at, no_in } => self.after_yield(at, no_in),
            Goal::Tail { no_in } => self.tail(no_in),
            Goal::AssignmentTail { no_in } => self.assignment_tail(no_in),
            Goal::AssignNow { no_in } => self.assign_now(no_in),
            Goal::Unary { above, no_in } => self.unary(store, above, no_in),
            Goal::PrivateIn { no_in } => {
                if no_in || !self.is_word(Name::IN) {
                    return self.unexpected(store);
                }
                Ok(())
            }
            Goal::LeftHandSide { calls } => {
                let chain = false;
                self.plan(&[Goal::Primary, Goal::Postfix { calls, chain }]);
                Ok(())
            }
            Goal::Primary => self.primary(store),
            Goal::AfterPrimaryAsync { at } => self.after_primary_async(at),
            Goal::AfterNew { at } => self.after_new(at),
            Goal::AfterNewDot { at } => self.after_new_dot(store, at),
            Goal::NewArguments { at } => self.new_arguments(at),
            Goal::AfterSuper { at } => self.after_super(at),
            Goal::AfterImport { at, place } => self.after_import(store, at, place),
            Goal::ImportMeta { at } => self.import_meta(store, at),
            Goal::ImportSpecifierCall { at } => self.import_specifier_call(at),
            Goal::ImportOptions { at } => self.import_options(at),
            Goal::ImportOption { at } => self.import_option(at),
            Goal::LastComma => {
                if self.is(mark(",")) {
                    self.advance()?;
                }
                Ok(())
            }
            Goal::ImportEnds { at } => self.import_ends(store, at),
            Goal::Postfix { calls, chain } => self.postfix(calls, chain),
            Goal::AfterDot { calls, chain } => self.after_dot(store, calls, chain),
            Goal::AfterOptional => self.after_optional(store),
            Goal::PostfixUpdate => self.postfix_update(),
            Goal::Infix { above, no_in } => self.infix(above, no_in),
            Goal::Argument { start, arguments } => self.argument(work, start, arguments),
            Goal::ArgumentNext => {
                if !self.is(mark(")")) && !self.is(mark(",")) {
                    return self.error("missing ) after argument list");
                }
                self.next(store, mark(")"))
            }
            Goal::Element { start, at } => self.element(work, start, at),
            Goal::ElementNext => self.element_next(store),
            Goal::Paren => self.paren(),
            Goal::ParenNext => self.paren_next(store),
            Goal::AfterParen => self.after_paren(work),
            Goal::TemplateNext { start, tagged } => {
                if !self.is(mark("}")) {
                    return self.unexpected(store);
                }
                self.lexer.as_template_tail();
                self.goals.push(Goal::TemplatePiece { start, tagged });
                Ok(())
            }
            Goal::TemplatePiece { start, tagged } => self.template_piece(work, start, tagged),
            Goal::RegexpLiteral => self.regexp_literal(store),
            Goal::RegexpCheck => self.regexp_check(store, work),
            Goal::Make { make, at } => self.make(make, at),

            Goal::FunctionStar {
                from,
                is_async,
                part,
            } => self.function_star(from, is_async, part),
            Goal::FunctionName {
                from,
                is_async,
                generator,
                part,
            } => self.function_name(store, from, is_async, generator, part),
            Goal::Parameter { start } => self.parameter(start),
            Goal::ParameterNext => {
                if !self.is(mark(")")) && !self.is(mark(",")) {
                    return self.error("missing ) after formal parameters");
                }
                self.next(store, mark(")"))
            }
            Goal::ParametersEnd { start } => self.parameters_end(work, start),
            Goal::BodyOpen => self.body_open(store),
            Goal::ArrowBody { no_in } => self.arrow_body(work, no_in),
            Goal::ArrowBodyOpen { no_in } => self.arrow_body_open(no_in),
            Goal::EndFunction => self.end_function(),
            Goal::FunctionDeclared { part } => self.function_declared(store, part),

            Goal::BindingTarget(declared) => self.binding_target(store, declared),
            Goal::BindingInitializer => self.binding_initializer(),
            Goal::BindingItem {
                start,
                at,
                declared,
            } => self.binding_item(work, [start, at], declared),
            Goal::BindingItemNext => self.next(store, mark("]")),
            Goal::BindingProperty {
                start,
                at,
                declared,
            } => self.binding_property(store, work, [start, at], declared),
            Goal::BindingPropertyNext => self.next(store, mark("}")),
            Goal::BindingAfterKey { name, at, declared } => {
                self.binding_after_key(store, name, at, declared)
            }
            Goal::BindingColon(declared) => self.binding_colon(store, declared),
            Goal::BindingRestName(declared) => self.binding_rest_name(store, declared),
            Goal::BindingRestEnds(end) => self.binding_rest_ends(end),
            Goal::Convert => self.converts(store, work),

            Goal::Property => self.property(work),
            Goal::PropertyNext => self.next(store, mark("}")),
            Goal::MemberModifier => self.member_modifier(store),
            Goal::MemberAfterModifier { name, at } => self.member_after_modifier(store, name, at),
            Goal::MemberKey => self.member_key(store),
            Goal::MemberTail => self.member_tail(store),
            Goal::MemberValue => self.member_value(),
            Goal::MemberShorthand => self.member_shorthand(),
            Goal::MethodDone => self.method_done(),
            Goal::ClassName { from, part } => self.class_name(store, from, part),
            Goal::ClassHeritage => self.class_heritage(),
            Goal::ClassBody => self.class_body(store),
            Goal::ClassElement => self.class_element(),
            Goal::FieldDone { scope } => self.field_done(scope),
            Goal::StaticBlockDone { scope } => self.static_block_done(scope),
            Goal::ClassPrivates => self.class_privates(store, work),
            Goal::ClassDone => self.class_done(store),

            Goal::ImportAfterDefault => self.import_after_default(),
            Goal::ImportClause => self.import_clause(store),
            Goal::ImportNamespace => self.import_namespace(store),
            Goal::ImportSpecifier => self.import_specifier(store),
            Goal::ImportAfterName { name, at, is_text } => {
                self.import_after_name(store, name, at, is_text)
            }
            Goal::ImportBinding { name } => self.import_binding(store, Some(name)),
            Goal::ImportNamespaceName => self.import_binding(store, None),
            Goal::ImportSpecifierNext | Goal::ExportSpecifierNext => self.next(store, mark("}")),
            Goal::FromClause => self.clause_from(store),
            Goal::ModuleText => self.module_text(store),
            Goal::Attributes => self.attributes(),
            Goal::AttributesOpen => {
                self.goals.push(Goal::Attribute);
                self.expect(store, mark("{"))
            }
            Goal::Attribute => self.attribute(store),
            Goal::AttributeColon { key } => {
                self.goals.push(Goal::AttributeValue { key });
                self.expect(store, mark(":"))
            }
            Goal::AttributeValue { key } => self.attribute_value(store, key),
            Goal::AttributeNext => self.next(store, mark("}")),
            Goal::ClauseEnds => self.clause_ends(store),
            Goal::AfterExport => self.after_export(store),
            Goal::ExportStar => self.export_star(),
            Goal::ExportStarName => self.export_star_name(store),
            Goal::ExportSpecifier => self.export_specifier(store),
            Goal::ExportAfterName { name, at } => self.export_after_name(name, at),
            Goal::ExportName { name } => self.export_name(store, name),
            Goal::ExportAfterSpecifiers => self.export_after_specifiers(store),
            Goal::ExportDefault => self.export_default(),
            Goal::ExportDefaultAsync { at } => self.export_default_async(at),
            Goal::ExportValue { at } => self.export_value(store, at),
            Goal::ExportDeclared => self.export_declared(store, work),
            Goal::CheckExports { next } => self.check_exports(store, work, next),
            Goal::Finish => {
                if !self.names.finish(&mut self.tree, work) {
                    self.goals.push(goal);
                    return Ok(());
                }
                self.tree.functions[0].body = self.pop();
                self.finished = true;
                self.check_function_text()
            }
        }
    }

    fn make(&mut self, make: Make, at: u32) -> Step {
        let c = self.pop();
        if let Some(node) = self.make_of_one(make, c, at)? {
            self.push(node, at);
            return Ok(());
        }
        let b = self.pop();
        let node = match make {
            Make::Conditional => Node::Conditional {
                test: self.pop(),
                then: b,
                other: c,
            },
            Make::If => Node::If {
                test: self.pop(),
                then: b,
                other: c,
            },
            Make::Try => Node::Try {
                body: self.pop(),
                handler: b,
                finalizer: c,
            },
            _ => self.make_of_two(make, b, c, at)?,
        };
        self.push(node, at);
        Ok(())
    }

    fn make_of_one(&mut self, make: Make, a: At, at: u32) -> Result<Option<Node>, SyntaxError> {
        Ok(Some(match make {
            Make::Unary(unary) => {
                self.check_unary(unary, a, at)?;
                Node::Unary { unary, a }
            }
            Make::Update { by } => {
                self.simple_target(
                    a,
                    at,
                    "Invalid left-hand side expression in prefix operation",
                )?;
                Node::Update {
                    target: a,
                    by,
                    prefix: true,
                }
            }
            Make::Spread => Node::Spread(a),
            Make::Rest => Node::Rest(a),
            Make::Computed => Node::Computed(a),
            Make::Return => Node::Return(a),
            Make::Throw => Node::Throw(a),
            Make::Yield => Node::Yield(a),
            Make::YieldAll => Node::YieldAll(a),
            Make::Await => Node::Await(a),
            _ => return Ok(None),
        }))
    }

    fn make_of_two(&mut self, make: Make, a: At, b: At, at: u32) -> Result<Node, SyntaxError> {
        Ok(match make {
            Make::Infix(infix) => self.infix_node(infix, a, b, at)?,
            Make::Assign => {
                self.name_by(b, a);
                self.note_this(a);
                Node::Assign {
                    target: a,
                    value: b,
                }
            }
            Make::Compound(math) => Node::Compound {
                math,
                target: a,
                value: b,
            },
            Make::LogicalAssign(logical) => {
                self.name_by(b, a);
                Node::LogicalAssign {
                    logical,
                    target: a,
                    value: b,
                }
            }
            Make::Default => {
                self.name_by(b, a);
                Node::Default {
                    target: a,
                    value: b,
                }
            }
            Make::Declare | Make::Using { .. } => {
                self.name_by(b, a);
                let (from, to) = self.declaring.pop().expect("a declaration's bindings");
                let ready = self.at();
                for binding in &mut self.tree.bindings[from as usize..to as usize] {
                    binding.ready = ready;
                }
                let (target, value) = (a, b);
                if let Make::Using { is_await } = make {
                    Node::Using {
                        target,
                        value,
                        is_await,
                    }
                } else {
                    Node::Declare { target, value }
                }
            }
            Make::Index => Node::Index { object: a, key: b },
            Make::Property(kind) => Node::Property {
                key: a,
                value: b,
                kind,
            },
            Make::While { jump } => Node::While {
                test: a,
                body: b,
                jump,
            },
            Make::DoWhile { jump } => Node::DoWhile {
                body: a,
                test: b,
                jump,
            },
            Make::Switch { jump } => Node::Switch {
                subject: a,
                cases: b,
                jump,
            },
            Make::Case => Node::Case { test: a, body: b },
            _ => unreachable!("{make:?} takes another number of nodes"),
        })
    }
}
