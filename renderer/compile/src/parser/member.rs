//! ECMAScript §13.2.5 Object Initializer, §15.4 Method Definitions and §15.7 Class Definitions.

use super::function::Head;
use super::goal::{Ends, Goal, Make, Part};
use super::{Context, Parser, Step};
use crate::lexer::{SyntaxError, Token, Unit, mark};
use renderer_base::{Numbered, Work};
use renderer_content::source::Entry;
use renderer_content::store::{Name, Store};
use renderer_content::tree::{
    At, Class, ClassElement, Declared, ElementKind, Function, FunctionKind, List, Node,
    PropertyKind, Scope, ScopeKind,
};

/// An object literal that is read.
#[derive(Clone, Copy, Debug)]
pub struct OpenObject {
    start: u32,
    at: u32,
    /// Whether a property `__proto__: value` was read.
    proto: bool,
    cover: Option<(u32, &'static str)>,
}

/// A property or an element of a class that is read. Its key stands among the nodes read.
#[derive(Clone, Copy, Debug)]
pub struct Member {
    from: u32,
    class: bool,
    is_static: bool,
    is_async: bool,
    generator: bool,
    kind: PropertyKind,
    /// Its name where the text says it, with the `#` of a private one.
    name: Option<Name>,
    private: Option<Name>,
    /// The key is a word, which may be all of it.
    word: bool,
    /// The key is `__proto__` with a value, which sets the prototype.
    proto: bool,
}

/// A class that is read.
#[derive(Debug)]
pub struct OpenClass {
    class: u32,
    part: Part,
    /// The first node of its body, whose private names it is asked for first.
    nodes: At,
    /// What each private name declares: a getter, a setter, or a static one.
    privates: Numbered<Name, u8>,
    declared: Vec<Name>,
}

const GETTER: u8 = 1;
const SETTER: u8 = 2;
const STATIC: u8 = 4;

impl<U: Unit> Parser<U> {
    pub(super) fn open_object(&mut self, at: u32) {
        self.objects.push(OpenObject {
            start: self.start(),
            at,
            proto: false,
            cover: None,
        });
        self.goals.push(Goal::Property);
    }

    fn open_member(&mut self, class: bool) {
        self.members.push(Member {
            from: self.at(),
            class,
            is_static: false,
            is_async: false,
            generator: false,
            kind: PropertyKind::Value,
            name: None,
            private: None,
            word: false,
            proto: false,
        });
        self.goals.push(Goal::MemberModifier);
    }

    fn member_of(&mut self) -> &mut Member {
        self.members.last_mut().expect("a member is read")
    }

    pub(super) fn property(&mut self, work: &mut Work) -> Step {
        if self.is(mark("}")) {
            let object = self.objects.pop().expect("an object literal ends once");
            let list = self.list(object.start, work);
            self.push(Node::Object(list), object.at);
            if let Some((at, reason)) = object.cover {
                self.cover(self.top(), at, reason);
            }
            return self.advance();
        }
        self.plan(&[Goal::PropertyNext, Goal::Property]);
        if self.is(mark("...")) {
            let (make, at, no_in) = (Make::Spread, self.at(), false);
            self.plan(&[Goal::Assignment { no_in }, Goal::Make { make, at }]);
            return self.advance();
        }
        self.open_member(false);
        Ok(())
    }

    pub(super) fn member_modifier(&mut self, store: &Store) -> Step {
        let at = self.at();
        let member = *self.member_of();
        if self.is(mark("*")) {
            self.member_of().generator = true;
            self.goals.push(Goal::MemberKey);
            return self.advance();
        }
        let Token::Word(name) = self.lexer.token else {
            return self.member_key(store);
        };
        let modifies = !self.lexer.escaped
            && !member.is_async
            && match name {
                Name::STATIC => member.class && !member.is_static,
                Name::GET | Name::SET | Name::ASYNC => true,
                _ => false,
            };
        if !modifies {
            return self.member_key(store);
        }
        self.not_a_name = self.check_identifier(store, name).err();
        self.goals.push(Goal::MemberAfterModifier { name, at });
        self.advance()
    }

    /// Behind a word that is a modifier if a key follows it, and the key itself otherwise.
    pub(super) fn member_after_modifier(&mut self, store: &Store, name: Name, at: u32) -> Step {
        let accessor = matches!(name, Name::GET | Name::SET);
        let is_key = match self.lexer.token {
            Token::End => true,
            Token::Mark(t) if t == mark("*") => accessor,
            Token::Mark(t) if t == mark("[") => false,
            Token::Mark(t) if t == mark("{") => name != Name::STATIC,
            Token::Mark(_) => true,
            _ => false,
        } || (name == Name::ASYNC && self.lexer.after_line);
        if is_key {
            self.push(Node::Text(name), at);
            let member = self.member_of();
            (member.name, member.word) = (Some(name), true);
            return self.member_tail(store);
        }
        let (brace, next) = (self.is(mark("{")), self.at());
        let member = self.member_of();
        match name {
            Name::STATIC if brace => return self.static_block(),
            Name::STATIC => {
                // §15.7.15: a method's text begins behind it.
                (member.is_static, member.from) = (true, next);
                self.goals.push(Goal::MemberModifier);
            }
            Name::ASYNC => {
                member.is_async = true;
                self.goals.push(Goal::MemberModifier);
            }
            _ => {
                member.kind = if name == Name::GET {
                    PropertyKind::Getter
                } else {
                    PropertyKind::Setter
                };
                self.goals.push(Goal::MemberKey);
            }
        }
        Ok(())
    }

    pub(super) fn member_key(&mut self, store: &Store) -> Step {
        let at = self.at();
        let class = self.member_of().class;
        match self.lexer.token {
            Token::Word(name) => {
                self.not_a_name = self.check_identifier(store, name).err();
                self.push(Node::Text(name), at);
                let member = self.member_of();
                (member.name, member.word) = (Some(name), true);
            }
            Token::Text(name) => {
                self.push(Node::Text(name), at);
                self.member_of().name = Some(name);
            }
            Token::Private(name) if class => {
                let of = self.classes.last().expect("a member of a class").class;
                self.push(Node::PrivateName { name, class: of }, at);
                let spelled = store.name(&format!("#{}", store.text(name)));
                let member = self.member_of();
                (member.name, member.private) = (Some(spelled), Some(name));
            }
            Token::Mark(t) if t == mark("[") => {
                let (make, no_in) = (Make::Computed, false);
                self.plan(&[
                    Goal::Assignment { no_in },
                    Goal::Make { make, at },
                    Goal::Expect(mark("]")),
                    Goal::MemberTail,
                ]);
                return self.advance();
            }
            _ => {
                if !self.literal_key() {
                    return self.unexpected(store);
                }
            }
        }
        self.goals.push(Goal::MemberTail);
        self.advance()
    }

    /// Behind the key: a method, a value, a field, or nothing where the key is all.
    pub(super) fn member_tail(&mut self, store: &Store) -> Step {
        let member = *self.member_of();
        let at = self.at();
        if self.is(mark("(")) {
            let kind = self.method_kind(member)?;
            self.declare_private(store, member)?;
            // §15.4.5 Runtime Semantics: MethodDefinitionEvaluation gives an accessor's function a prefix.
            let prefixed =
                |prefix: &str, name| store.name(&format!("{prefix} {}", store.text(name)));
            let name = member.name.map(|name| match member.kind {
                PropertyKind::Getter => prefixed("get", name),
                PropertyKind::Setter => prefixed("set", name),
                _ => name,
            });
            self.goals.push(Goal::MethodDone);
            self.begin_function(Head {
                kind,
                is_async: member.is_async,
                generator: member.generator,
                name: name.unwrap_or(Name::EMPTY),
                from: member.from,
            });
            return Ok(());
        }
        if member.is_async || member.generator || member.kind != PropertyKind::Value {
            return self.unexpected(store);
        }
        if member.class {
            return self.field(store, member);
        }
        let no_in = false;
        if self.is(mark(":")) {
            if member.name == Some(Name::PROTO) {
                self.member_of().proto = true;
                let object = self.objects.last_mut().expect("a property's object");
                if std::mem::replace(&mut object.proto, true) {
                    let reason = "Duplicate __proto__ fields are not allowed in object literals";
                    object.cover.get_or_insert((member.from, reason));
                }
            }
            self.plan(&[Goal::Assignment { no_in }, Goal::MemberValue]);
            return self.advance();
        }
        let assigns = self.is(mark("="));
        if !member.word || !(assigns || self.is(mark(",")) || self.is(mark("}"))) {
            return self.unexpected(store);
        }
        if let Some(error) = self.not_a_name.take() {
            return Err(error);
        }
        let name = member.name.expect("a word is a name");
        let node = self.reference(name, member.from)?;
        self.done.push(node);
        self.goals.push(Goal::MemberShorthand);
        if !assigns {
            return Ok(());
        }
        let reason = "Invalid shorthand property initializer";
        let object = self.objects.last_mut().expect("a property's object");
        object.cover.get_or_insert((at, reason));
        let make = Make::Default;
        self.plan(&[Goal::Assignment { no_in }, Goal::Make { make, at }]);
        self.advance()
    }

    /// ECMAScript §15.7.1 Static Semantics: Early Errors of a class's methods.
    fn method_kind(&mut self, member: Member) -> Result<FunctionKind, SyntaxError> {
        let named = |name| member.private.is_none() && member.name == Some(name);
        let error = |reason| Self::error_at(member.from, reason);
        if member.private == Some(Name::CONSTRUCTOR) {
            return error("Class constructor may not be a private method");
        }
        if member.class && member.is_static && named(Name::PROTOTYPE) {
            return error("Classes may not have a static property named 'prototype'");
        }
        if member.class && !member.is_static && named(Name::CONSTRUCTOR) {
            if member.generator {
                return error("Class constructor may not be a generator");
            }
            if member.is_async {
                return error("Class constructor may not be an async method");
            }
            if member.kind != PropertyKind::Value {
                return error("Class constructor may not be an accessor");
            }
            let class = self.classes.last().expect("a member of a class").class;
            let class = &self.tree.classes[class as usize];
            if class.constructor != 0 {
                return error("A class may only have one constructor");
            }
            return Ok(if class.heritage == 0 {
                FunctionKind::Constructor
            } else {
                FunctionKind::Derived
            });
        }
        Ok(match member.kind {
            PropertyKind::Getter => FunctionKind::Getter,
            PropertyKind::Setter => FunctionKind::Setter,
            _ => FunctionKind::Method,
        })
    }

    /// ECMAScript §15.7.1: a private name is declared once, or by a getter and a setter that are both static or both not.
    fn declare_private(&mut self, store: &Store, member: Member) -> Step {
        let Some(name) = member.private else {
            return Ok(());
        };
        if name == Name::CONSTRUCTOR {
            let reason = "Classes may not have a private field named '#constructor'";
            return Self::error_at(member.from, reason);
        }
        let kind = match member.kind {
            PropertyKind::Getter => GETTER,
            PropertyKind::Setter => SETTER,
            _ => GETTER | SETTER,
        } | if member.is_static { STATIC } else { 0 };
        let class = self.classes.last_mut().expect("a member of a class");
        let known = class.privates.entry(name).or_default();
        let pairs = (*known & (GETTER | SETTER)) & kind == 0 && *known & STATIC == kind & STATIC;
        if *known != 0 && !pairs {
            let text = store.text(name);
            return Self::error_at(
                member.from,
                format!("Identifier '#{text}' has already been declared"),
            );
        }
        if *known == 0 {
            class.declared.push(name);
        }
        *known |= kind;
        Ok(())
    }

    pub(super) fn member_value(&mut self) -> Step {
        let member = self.members.pop().expect("a member ends once");
        let (value, key) = (self.pop(), self.pop());
        if let Some(name) = member.name.filter(|_| !member.proto) {
            self.name_value(value, name);
        }
        let kind = PropertyKind::Value;
        self.push(Node::Property { key, value, kind }, member.from);
        Ok(())
    }

    pub(super) fn member_shorthand(&mut self) -> Step {
        let member = self.members.pop().expect("a member ends once");
        let (value, key) = (self.pop(), self.pop());
        let kind = PropertyKind::Shorthand;
        self.push(Node::Property { key, value, kind }, member.from);
        Ok(())
    }

    pub(super) fn method_done(&mut self) -> Step {
        let member = self.members.pop().expect("a member ends once");
        let (value, key) = (self.pop(), self.pop());
        if !member.class {
            let kind = match member.kind {
                PropertyKind::Value => PropertyKind::Method,
                kind => kind,
            };
            self.push(Node::Property { key, value, kind }, member.from);
            return Ok(());
        }
        let Node::Function(function) = self.tree.node(value) else {
            unreachable!("a method is a function");
        };
        let constructs = matches!(
            self.tree.functions[function as usize].kind,
            FunctionKind::Constructor | FunctionKind::Derived
        );
        let class = self.classes.last().expect("a member of a class").class;
        let class = &mut self.tree.classes[class as usize];
        if constructs {
            class.constructor = value;
            return Ok(());
        }
        class.elements.push(ClassElement {
            kind: match member.kind {
                PropertyKind::Getter => ElementKind::Getter,
                PropertyKind::Setter => ElementKind::Setter,
                _ => ElementKind::Method,
            },
            is_static: member.is_static,
            key,
            value,
            scope: 0,
        });
        Ok(())
    }

    fn field(&mut self, store: &Store, member: Member) -> Step {
        let named = |name| member.private.is_none() && member.name == Some(name);
        if named(Name::CONSTRUCTOR) {
            let reason = "Classes may not have a field named 'constructor'";
            return Self::error_at(member.from, reason);
        }
        if member.is_static && named(Name::PROTOTYPE) {
            let reason = "Classes may not have a static property named 'prototype'";
            return Self::error_at(member.from, reason);
        }
        self.declare_private(store, member)?;
        if !self.is(mark("=")) {
            self.done.push(0);
            self.plan(&[Goal::FieldDone { scope: 0 }, Goal::Semicolon]);
            return Ok(());
        }
        let scope = self.enter_initializer(member.is_static, member.from);
        let no_in = false;
        self.plan(&[
            Goal::Assignment { no_in },
            Goal::CloseScope,
            Goal::FieldDone { scope },
            Goal::Semicolon,
        ]);
        self.advance()
    }

    /// Opens the scope of an initializer, whose function it shares with the class's others.
    fn enter_initializer(&mut self, is_static: bool, from: u32) -> u32 {
        let scope = self.names.open(&mut self.tree, ScopeKind::Initializer);
        let class = self.classes.last().expect("a member of a class").class;
        let kind = if is_static {
            FunctionKind::Statics
        } else {
            FunctionKind::Fields
        };
        let functions = self.tree.functions.len();
        self.enter_function(
            Head {
                kind,
                is_async: false,
                generator: false,
                name: Name::EMPTY,
                from,
            },
            scope,
        );
        let class = &mut self.tree.classes[class as usize];
        let known = if is_static {
            &mut class.statics
        } else {
            &mut class.fields
        };
        match *known {
            Some(function) => {
                self.tree.functions.truncate(functions);
                self.context.function = function;
            }
            None => *known = Some(self.context.function),
        }
        self.tree.scopes[scope as usize].function = self.context.function;
        scope
    }

    pub(super) fn field_done(&mut self, scope: u32) -> Step {
        let member = self.members.pop().expect("a member ends once");
        let (value, key) = (self.pop(), self.pop());
        if scope != 0 {
            self.check_covers()?;
            self.leave();
        }
        if let Some(name) = member.name {
            self.name_value(value, name);
        }
        let class = self.classes.last().expect("a member of a class").class;
        self.tree.classes[class as usize]
            .elements
            .push(ClassElement {
                kind: ElementKind::Field,
                is_static: member.is_static,
                key,
                value,
                scope,
            });
        Ok(())
    }

    /// ECMAScript §15.7 ClassStaticBlock, from its brace on.
    fn static_block(&mut self) -> Step {
        let member = self.members.pop().expect("a member ends once");
        let scope = self.enter_initializer(true, member.from);
        self.context.no_await = true;
        let (start, ends) = (self.start(), Ends::Brace);
        self.plan(&[
            Goal::Statements { start, ends },
            Goal::MakeBlock { scope },
            Goal::CloseScope,
            Goal::StaticBlockDone { scope },
        ]);
        self.advance()
    }

    pub(super) fn static_block_done(&mut self, scope: u32) -> Step {
        let value = self.pop();
        self.leave();
        let class = self.classes.last().expect("a block of a class").class;
        self.tree.classes[class as usize]
            .elements
            .push(ClassElement {
                kind: ElementKind::StaticBlock,
                is_static: true,
                key: 0,
                value,
                scope,
            });
        Ok(())
    }

    pub(super) fn class_name(&mut self, store: &Store, from: u32, part: Part) -> Step {
        // §15.7: all parts of a class are strict.
        self.enter(Context {
            strict: true,
            ..self.context
        });
        let scope = self.names.open(&mut self.tree, ScopeKind::Class);
        let class = super::number(self.tree.classes.len());
        let word = self.word().filter(|_| !self.is_word(Name::EXTENDS));
        let mut itself = 0;
        if word.is_some() {
            let name = self.check_binding(store, Declared::Class)?;
            itself = self.declare(store, name, Declared::Const, self.at())?;
        } else if matches!(part, Part::Declaration(_)) {
            return self.unexpected(store);
        }
        self.tree.classes.push(Class {
            name: word.unwrap_or(Name::EMPTY),
            scope,
            itself,
            heritage: 0,
            constructor: 0,
            elements: Vec::new(),
            fields: None,
            statics: None,
            from,
            to: from,
        });
        self.classes.push(OpenClass {
            class,
            part,
            nodes: 0,
            privates: Numbered::default(),
            declared: Vec::new(),
        });
        self.goals.push(Goal::ClassHeritage);
        if word.is_some() {
            self.advance()
        } else {
            Ok(())
        }
    }

    pub(super) fn class_heritage(&mut self) -> Step {
        self.goals.push(Goal::ClassBody);
        if self.is_word(Name::EXTENDS) {
            let (calls, chain) = (true, false);
            self.plan(&[Goal::Primary, Goal::Postfix { calls, chain }]);
            return self.advance();
        }
        self.done.push(0);
        Ok(())
    }

    pub(super) fn class_body(&mut self, store: &Store) -> Step {
        let heritage = self.pop();
        let nodes = super::number(self.tree.nodes.len());
        let class = self.classes.last_mut().expect("a class is read");
        class.nodes = nodes;
        self.tree.classes[class.class as usize].heritage = heritage;
        self.goals.push(Goal::ClassElement);
        self.expect(store, mark("{"))
    }

    pub(super) fn class_element(&mut self) -> Step {
        if self.is(mark("}")) {
            self.plan(&[Goal::ClassPrivates, Goal::CloseScope, Goal::ClassDone]);
            return self.advance();
        }
        self.goals.push(Goal::ClassElement);
        if self.is(mark(";")) {
            return self.advance();
        }
        self.open_member(true);
        Ok(())
    }

    /// The node of a private name's use, which its class is found for once that is read. The caller fills it.
    pub(super) fn private_use(
        &mut self,
        store: &Store,
        name: Name,
        at: u32,
    ) -> Result<At, SyntaxError> {
        if self.classes.is_empty() && !self.is_private_around(name) {
            return Err(Self::no_private(store, name, at));
        }
        let node = self.tree.add(Node::Nothing, at);
        self.private_uses.entry(name).or_default().push(node);
        self.private_waiting += 1;
        Ok(node)
    }

    fn is_private_around(&self, name: Name) -> bool {
        matches!(&self.entry, Entry::Eval(around) if around.privates.contains(&name))
    }

    fn no_private(store: &Store, name: Name, at: u32) -> SyntaxError {
        let text = store.text(name);
        SyntaxError::new(
            at as usize,
            format!("Private field '#{text}' must be declared in an enclosing class"),
        )
    }

    /// Gives the private names of the class to their uses in its body: ECMAScript §15.7.7 Static Semantics:
    /// AllPrivateIdentifiersValid.
    pub(super) fn class_privates(&mut self, store: &Store, work: &mut Work) -> Step {
        let open = self.classes.last_mut().expect("a class is read");
        while let Some(name) = open.declared.last() {
            let uses = self.private_uses.entry(*name).or_default();
            while let Some(&at) = uses.last().filter(|at| **at >= open.nodes) {
                if work.is_done() {
                    self.goals.push(Goal::ClassPrivates);
                    return Ok(());
                }
                work.charge(1);
                uses.pop();
                self.private_waiting -= 1;
                match &mut self.tree.nodes[at as usize] {
                    Node::PrivateMember { class, .. } | Node::PrivateName { class, .. } => {
                        *class = open.class;
                    }
                    node => unreachable!("{node:?} has no private name"),
                }
            }
            open.declared.pop();
        }
        if self.classes.len() > 1 || self.private_waiting == 0 {
            return Ok(());
        }
        let left = self
            .private_uses
            .iter()
            .filter(|(name, _)| !self.is_private_around(**name))
            .filter_map(|(name, uses)| uses.first().map(|at| (*at, *name)))
            .min_by_key(|(at, _)| *at);
        if let Some((at, name)) = left {
            return Err(Self::no_private(store, name, self.tree.places[at as usize]));
        }
        Ok(())
    }

    /// Gives a class the functions its text leaves out: ECMAScript §15.7.14 Runtime Semantics: ClassDefinitionEvaluation, step
    /// 14, the constructor, whose body is missing; and one for fields and private methods that no initializer has a function for.
    fn finish_class(&mut self, class: u32) {
        let of = &self.tree.classes[class as usize];
        let (name, from, to, scope, heritage) = (of.name, of.from, of.to, of.scope, of.heritage);
        if of.constructor == 0 {
            let kind = if heritage == 0 {
                FunctionKind::Constructor
            } else {
                FunctionKind::Derived
            };
            let function = self.function_without_text(kind, scope, from);
            let node = self.tree.add(Node::Function(function), from);
            self.tree.classes[class as usize].constructor = node;
        }
        for (is_static, kind) in [(false, FunctionKind::Fields), (true, FunctionKind::Statics)] {
            let of = &self.tree.classes[class as usize];
            let own = if is_static { of.statics } else { of.fields };
            let adds = |element: &ClassElement| {
                let private = matches!(self.tree.node(element.key), Node::PrivateName { .. });
                element.is_static == is_static
                    && (element.kind == ElementKind::Field || private && !is_static)
            };
            if own.is_some() || !of.elements.iter().any(adds) {
                continue;
            }
            let function = Some(self.function_without_text(kind, scope, from));
            let of = &mut self.tree.classes[class as usize];
            if is_static {
                of.statics = function;
            } else {
                of.fields = function;
            }
        }
        let constructor = self.tree.classes[class as usize].constructor;
        let Node::Function(function) = self.tree.node(constructor) else {
            unreachable!("a constructor is a function");
        };
        // A class is its constructor, whose text is the class's.
        let function = &mut self.tree.functions[function as usize];
        (function.name, function.from, function.to) = (name, from, to);
    }

    fn function_without_text(&mut self, kind: FunctionKind, outer: u32, at: u32) -> u32 {
        let function = super::number(self.tree.functions.len());
        let scope = super::number(self.tree.scopes.len());
        self.tree.scopes.push(Scope {
            outer: Some(outer),
            kind: ScopeKind::Function,
            function,
            bindings: Vec::new(),
            functions: Vec::new(),
            observed: false,
            dynamic: false,
        });
        self.tree.functions.push(Function {
            name: Name::EMPTY,
            kind,
            is_async: false,
            generator: false,
            strict: true,
            scope,
            body_scope: scope,
            parameters: List::default(),
            simple: true,
            length: 0,
            body: 0,
            from: at,
            to: at,
            this_names: Vec::new(),
            given_to: 0,
        });
        function
    }

    pub(super) fn class_done(&mut self, store: &Store) -> Step {
        let open = self.classes.pop().expect("a class ends once");
        // The class's text belongs to the function around it, except for its strictness.
        let inner = self.context;
        self.leave();
        self.context = Context {
            strict: self.context.strict,
            ..inner
        };
        let ready = self.at();
        let class = &mut self.tree.classes[open.class as usize];
        class.to = super::number(self.lexer.end_before);
        let from = class.from;
        if class.itself != 0 {
            let binding = self.tree.scopes[class.scope as usize].bindings[0];
            self.tree.bindings[binding as usize].ready = ready;
        }
        self.finish_class(open.class);
        let mut name = self.tree.classes[open.class as usize].name;
        let value = self.tree.add(Node::Class(open.class), from);
        if open.part == Part::Default && name == Name::EMPTY {
            self.name_value(value, Name::DEFAULT);
            name = Name::STAR_DEFAULT;
        }
        if open.part == Part::Expression {
            self.done.push(value);
            return Ok(());
        }
        let target = self.declare(store, name, Declared::Class, from)?;
        let binding = self.names.here(name).expect("just declared");
        self.tree.bindings[binding as usize].ready = ready;
        self.declared = Some((name, from));
        self.push(Node::Declare { target, value }, from);
        Ok(())
    }
}
