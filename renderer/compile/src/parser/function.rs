//! ECMAScript §15 Functions, but for the classes.

use super::goal::{Ends, Goal, Make, Part, Place};
use super::{Context, Parser, STRICT_NAME, Step};
use crate::lexer::{SyntaxError, Token, Unit, mark};
use crate::names::Conflict;
use renderer_base::Work;
use renderer_content::source::Entry;
use renderer_content::store::{Name, Store};
use renderer_content::tree::{Declared, Function, FunctionKind, List, Node, ScopeKind};

/// How a function begins, up to its parameters.
#[derive(Clone, Copy, Debug)]
pub struct Head {
    pub kind: FunctionKind,
    pub is_async: bool,
    pub generator: bool,
    pub name: Name,
    pub from: u32,
}

impl<U: Unit> Parser<U> {
    fn is_module(&self) -> bool {
        matches!(self.entry, Entry::Module)
    }

    /// The function's entry in the tree, and the context its text is read in.
    pub(super) fn enter_function(&mut self, head: Head, scope: u32) -> u32 {
        let function = super::number(self.tree.functions.len());
        let Head {
            kind,
            is_async,
            generator,
            name,
            from,
        } = head;
        let strict = self.context.strict;
        self.tree.functions.push(Function {
            name,
            kind,
            is_async,
            generator,
            strict,
            scope,
            body_scope: scope,
            parameters: List::default(),
            simple: true,
            length: 0,
            body: 0,
            from,
            to: from,
            this_names: Vec::new(),
            given_to: 0,
        });
        self.tree.scopes[scope as usize].function = function;
        let arrow = kind == FunctionKind::Arrow;
        let initializer = matches!(kind, FunctionKind::Fields | FunctionKind::Statics);
        let outer = self.context;
        self.enter(Context {
            function,
            strict,
            generator,
            is_async,
            no_await: self.is_module(),
            returns: !initializer,
            super_property: match kind {
                FunctionKind::Normal => false,
                FunctionKind::Arrow => outer.super_property,
                _ => true,
            },
            super_call: kind == FunctionKind::Derived || (arrow && outer.super_call),
            new_target: !arrow || outer.new_target,
            no_arguments: initializer || (arrow && outer.no_arguments),
            in_parameters: !arrow && !initializer,
            simple: true,
            expressions: false,
            unique: kind != FunctionKind::Normal,
            duplicate: None,
            not_strict: None,
            directive: None,
            yields: 0,
            awaits: 0,
            await_names: 0,
            labels: super::number(self.labels.len()),
            covers: super::number(self.covers.len()),
            break_to: None,
            continue_to: None,
        });
        function
    }

    /// Begins a function at the parenthesis of its parameters. It ends as a `Function` node.
    pub(super) fn begin_function(&mut self, head: Head) -> u32 {
        let scope = self.names.open(&mut self.tree, ScopeKind::Function);
        let start = self.start();
        self.plan(&[Goal::Expect(mark("(")), Goal::Parameter { start }]);
        self.enter_function(head, scope)
    }

    pub(super) fn function_star(&mut self, from: u32, is_async: bool, part: Part) -> Step {
        let generator = self.is(mark("*"));
        if generator && matches!(part, Part::Declaration(place) if place != Place::List) {
            return self
                .error("Generators can only be declared at the top level or inside a block.");
        }
        self.goals.push(Goal::FunctionName {
            from,
            is_async,
            generator,
            part,
        });
        if generator { self.advance() } else { Ok(()) }
    }

    pub(super) fn function_name(
        &mut self,
        store: &Store,
        from: u32,
        is_async: bool,
        generator: bool,
        part: Part,
    ) -> Step {
        let named = !self.is(mark("("));
        if !named && matches!(part, Part::Declaration(_)) {
            return self.error("Function statements require a function name");
        }
        let at = self.at();
        let mut name = Name::EMPTY;
        if named {
            // §15.2 to §15.8: the name of an expression is read as the function's own text is.
            let outer = self.context;
            if part == Part::Expression {
                self.context.generator = generator;
                self.context.is_async = is_async;
                self.context.no_await = self.is_module();
            }
            name = self.check_binding(store, Declared::Var)?;
            self.context = outer;
        }
        if part != Part::Expression {
            if part == Part::Declaration(Place::If) {
                let scope = self.names.open(&mut self.tree, ScopeKind::Block);
                self.plan(&[Goal::CloseScope, Goal::FunctionBlock { scope }]);
            }
            self.goals.push(Goal::FunctionDeclared { part });
        }
        self.begin_function(Head {
            kind: FunctionKind::Normal,
            is_async,
            generator,
            name,
            from,
        });
        if !named {
            return Ok(());
        }
        // The function that `Function()` makes is called `anonymous`, and nothing in it is.
        let is_made = matches!(self.entry, Entry::Function { .. }) && self.context.function == 1;
        if part == Part::Expression && !is_made {
            self.names
                .declare(&mut self.tree, name, Declared::Itself, at, false)
                .map_err(|c| Self::conflict(store, &c))?;
        }
        self.note_strict(name, at);
        self.advance()
    }

    pub(super) fn parameter(&mut self, start: u32) -> Step {
        if self.is(mark(")")) {
            let early = matches!(self.entry, Entry::Function { parameters_end, .. }
                if self.context.function == 1 && parameters_end != self.at());
            if early {
                return self.error("Arg string terminates parameters early");
            }
            self.goals.push(Goal::ParametersEnd { start });
            return self.advance();
        }
        let declared = Declared::Parameter;
        if self.is(mark("...")) {
            self.goals.push(Goal::Parameter { start });
            self.binding_rest(Goal::BindingTarget(declared), mark(")"));
            return self.advance();
        }
        self.plan(&[
            Goal::BindingTarget(declared),
            Goal::BindingInitializer,
            Goal::ParameterNext,
            Goal::Parameter { start },
        ]);
        Ok(())
    }

    pub(super) fn parameters_end(&mut self, work: &mut Work, start: u32) -> Step {
        let parameters = self.list(start, work);
        self.set_parameters(parameters, work)?;
        self.context.in_parameters = false;
        let function = &self.tree.functions[self.context.function as usize];
        let at = function.from;
        match function.kind {
            FunctionKind::Getter if parameters.count != 0 => {
                return Self::error_at(at, "Getter must not have any formal parameters.");
            }
            FunctionKind::Setter if parameters.count != 1 => {
                return Self::error_at(at, "Setter must have exactly one formal parameter.");
            }
            FunctionKind::Setter => {
                let only = self.tree.items(parameters)[0];
                if matches!(self.tree.node(only), Node::Rest(_)) {
                    let reason = "Setter function argument must not be a rest parameter";
                    return Self::error_at(at, reason);
                }
            }
            _ => {}
        }
        self.goals.push(Goal::BodyOpen);
        Ok(())
    }

    /// ECMAScript §15.1.3 Static Semantics: IsSimpleParameterList and §15.1.5 Static Semantics:
    /// ExpectedArgumentCount.
    fn set_parameters(&mut self, parameters: List, work: &mut Work) -> Step {
        if parameters.count > super::MOST_GIVEN {
            // Chrome 159 says so, and refuses from fewer on.
            return self.error("Too many parameters in function definition (only 65534 allowed)");
        }
        work.charge(u64::from(parameters.count / 16));
        let items = self.tree.items(parameters);
        let is_name = |at: &u32| matches!(self.tree.node(*at), Node::Identifier { .. });
        let simple = items.iter().all(is_name);
        let expected =
            |at: &u32| !matches!(self.tree.node(*at), Node::Default { .. } | Node::Rest(_));
        let length = items.iter().take_while(|at| expected(at)).count();
        self.context.simple = simple;
        let function = &mut self.tree.functions[self.context.function as usize];
        function.parameters = parameters;
        function.simple = simple;
        function.length = super::number(length);
        if !simple {
            self.parameters_are_ready(parameters);
        }
        Ok(())
    }

    /// ECMAScript §8.6.3 Runtime Semantics: IteratorBindingInitialization, of a `FormalParameter`: its names have a value once all of it was read.
    fn parameters_are_ready(&mut self, parameters: List) {
        let (end, tree) = (self.at(), &mut self.tree);
        let items = &tree.lists[parameters.first as usize..][..parameters.count as usize];
        // A parameter's own node is the last of those that it has.
        let ends = items.iter().map(|at| tree.places.get(*at as usize + 1));
        let mut ends: Vec<u32> = ends.map(|place| place.copied().unwrap_or(end)).collect();
        *ends.last_mut().expect("none is simple") = end;
        debug_assert!(ends.is_sorted(), "parameters stand one behind the other");
        let scope = tree.functions[self.context.function as usize].scope;
        for binding in &tree.scopes[scope as usize].bindings {
            let of = &mut tree.bindings[*binding as usize];
            if of.declared == Declared::Parameter {
                let own = ends.partition_point(|end| *end <= of.ready);
                of.ready = ends.get(own).copied().unwrap_or(end);
            }
        }
    }

    pub(super) fn body_open(&mut self, store: &Store) -> Step {
        let scope = self.open_body();
        let (start, ends) = (self.start(), Ends::Brace);
        self.plan(&[Goal::Directives { start, ends }, Goal::MakeBlock { scope }]);
        self.expect(store, mark("{"))
    }

    /// The scope of the body's declarations, and the goals that end the function behind the body.
    fn open_body(&mut self) -> u32 {
        self.plan(&[Goal::CloseScope, Goal::EndFunction]);
        if self.context.expressions {
            let scope = self.names.open(&mut self.tree, ScopeKind::Body);
            self.goals.push(Goal::CloseScope);
            self.tree.functions[self.context.function as usize].body_scope = scope;
        }
        self.names.scope
    }

    /// Once the directives say whether the body is strict: ECMAScript §15.2.1 Static Semantics: Early Errors.
    pub(super) fn body_begins(&mut self) -> Step {
        let context = &self.context;
        if let Some(name) = context.not_strict.filter(|_| context.strict) {
            return Err(SyntaxError::new(name.at, name.reason));
        }
        if let Some(at) = context.duplicate
            && (context.strict || context.unique || !context.simple)
        {
            let reason = "Duplicate parameter name not allowed in this context";
            return Self::error_at(at, reason);
        }
        Ok(())
    }

    /// An arrow function of one name, read up to its `=>`.
    pub(super) fn arrow_of_name(
        &mut self,
        name: Name,
        at: u32,
        from: u32,
        is_async: bool,
        no_in: bool,
        store: &Store,
    ) -> Step {
        if self.context.strict && matches!(name, Name::EVAL | Name::ARGUMENTS) {
            return Self::error_at(at, STRICT_NAME);
        }
        if name == Name::AWAIT {
            self.context.await_names = at + 1;
        }
        let scope = self.names.open(&mut self.tree, ScopeKind::Arrow);
        self.enter_arrow(from, is_async, scope);
        let node = self.declare(store, name, Declared::Parameter, at)?;
        let first = super::number(self.tree.lists.len());
        self.tree.lists.push(node);
        let function = &mut self.tree.functions[self.context.function as usize];
        function.parameters = List { first, count: 1 };
        self.goals.push(Goal::ArrowBody { no_in });
        Ok(())
    }

    fn enter_arrow(&mut self, from: u32, is_async: bool, scope: u32) {
        self.enter_function(
            Head {
                kind: FunctionKind::Arrow,
                is_async,
                generator: false,
                name: Name::EMPTY,
                from,
            },
            scope,
        );
    }

    /// An arrow function whose parameters were read as expressions, up to its `=>`.
    pub(super) fn arrow_of_list(&mut self, list: List, from: u32, is_async: bool, no_in: bool) {
        self.names.becomes_arrow(&mut self.tree);
        self.enter_arrow(from, is_async, self.names.scope);
        self.tree.functions[self.context.function as usize].parameters = list;
        let (next, object, declares) = (0, false, true);
        self.convert.push(super::Convert::Items {
            list,
            next,
            object,
            declares,
        });
        self.plan(&[Goal::Convert, Goal::ArrowBody { no_in }]);
    }

    pub(super) fn arrow_body(&mut self, work: &mut Work, no_in: bool) -> Step {
        let function = self.context.function as usize;
        self.set_parameters(self.tree.functions[function].parameters, work)?;
        self.goals.push(Goal::ArrowBodyOpen { no_in });
        self.advance()
    }

    pub(super) fn arrow_body_open(&mut self, no_in: bool) -> Step {
        if self.is(mark("{")) {
            self.goals.push(Goal::BodyOpen);
            return Ok(());
        }
        self.body_begins()?;
        self.open_body();
        let (make, at) = (Make::Return, self.at());
        self.plan(&[Goal::Assignment { no_in }, Goal::Make { make, at }]);
        Ok(())
    }

    pub(super) fn end_function(&mut self) -> Step {
        let body = self.pop();
        let number = self.context.function;
        let function = &mut self.tree.functions[number as usize];
        function.body = body;
        function.to = super::number(self.lexer.end_before);
        let from = function.from;
        self.leave();
        self.push(Node::Function(number), from);
        Ok(())
    }

    /// ECMAScript §14.1 to §14.2 and §B.3.2 Block-Level Function Declarations Web Legacy Compatibility Semantics.
    pub(super) fn function_declared(&mut self, store: &Store, part: Part) -> Step {
        let node = self.pop();
        let Node::Function(number) = self.tree.node(node) else {
            unreachable!("a function was read");
        };
        let function = &mut self.tree.functions[number as usize];
        let at = function.from;
        let plain = !function.is_async && !function.generator && !self.context.strict;
        let mut name = function.name;
        if name == Name::EMPTY {
            debug_assert!(part == Part::Default, "a declaration has a name");
            function.name = Name::DEFAULT;
            name = Name::STAR_DEFAULT;
        }
        let own = self.names.is_function_scope();
        let declared = if own {
            Declared::Function
        } else {
            Declared::BlockFunction
        };
        let binding = self
            .names
            .declare(&mut self.tree, name, declared, at, plain)
            .map_err(|c: Conflict| Self::conflict(store, &c))?;
        let target = self.identifier_node(name, at);
        self.names.declaring(target, name, at);
        let scope = self.names.scope as usize;
        self.tree.scopes[scope].functions.push((target, node));
        self.declared = Some((name, at));
        if let (Some(binding), false, true) = (binding, own, plain) {
            let hoist = self.names.hoist(&mut self.tree, binding, at);
            self.push(Node::Hoist(hoist), at);
        } else {
            self.done.push(0);
        }
        Ok(())
    }

    /// Whether the text `new Function` wrote is one function and nothing its arguments added.
    pub(super) fn check_function_text(&self) -> Step {
        if !matches!(self.entry, Entry::Function { .. }) {
            return Ok(());
        }
        let Node::Block { list, .. } = self.tree.node(self.tree.functions[0].body) else {
            unreachable!("a script is a block");
        };
        let one = match self.tree.items(list) {
            &[only] => match self.tree.node(only) {
                Node::Expression(at) => {
                    matches!(self.tree.node(self.tree.bare(at)), Node::Function(1))
                }
                _ => false,
            },
            _ => false,
        };
        if one {
            return Ok(());
        }
        self.error("Unexpected token ')'")
    }

    /// The word a member's or a class's own name is, if one stands here.
    pub(super) fn word(&self) -> Option<Name> {
        match self.lexer.token {
            Token::Word(name) => Some(name),
            _ => None,
        }
    }
}
