//! What a text says: the parser's result and the compiler's input. Nodes are numbers into one table, children before
//! their parents, so that a pass over a tree of any depth is a loop.

use crate::code::Form;
use crate::code::{Compare, Math};
use crate::store::Name;

/// The number of a node. Node 0 is `Node::Nothing`.
pub type At = u32;

/// A run of `Tree::lists`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct List {
    pub first: u32,
    pub count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unary {
    Not,
    Negate,
    Plus,
    BitNot,
    TypeOf,
    Void,
    Delete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Logical {
    And,
    Or,
    Nullish,
}

/// What an identifier names: ECMAScript §9.1.2.1 GetIdentifierReference ( envRecord, name, strict ), as far as the text says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meaning {
    /// No declaration of the text: the global object's or another script's.
    Free,
    Binding(u32),
    /// As the two above, unless an object of a `with` or a name a direct `eval` declared comes first.
    AskedFree,
    AskedBinding(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyKind {
    Value,
    /// `{ a }`, and `{ a = 1 }` in a pattern.
    Shorthand,
    Method,
    Getter,
    Setter,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Node {
    Nothing,
    Number(f64),
    BigInt(Name),
    Text(Name),
    Undefined,
    Null,
    Boolean(bool),
    Identifier {
        name: Name,
        meaning: Meaning,
    },
    ImportMeta,
    /// Of `Tree::regexps`.
    Regexp(u32),
    /// A template's text up to a substitution or its end. `cooked` is missing where an escape is none.
    Piece {
        cooked: Option<Name>,
        raw: Name,
    },
    /// Pieces, with an expression between each two.
    Template(List),
    Tagged {
        tag: At,
        parts: List,
    },
    Function(u32),
    Class(u32),
    /// An expression in parentheses.
    Group(At),
    Object(List),
    /// `key` is a text, a number, a `Computed` or a `PrivateName`.
    Property {
        key: At,
        value: At,
        kind: PropertyKind,
    },
    Computed(At),
    Array(List),
    Spread(At),
    Member {
        object: At,
        name: Name,
    },
    Index {
        object: At,
        key: At,
    },
    /// `class` declares the name.
    PrivateMember {
        object: At,
        name: Name,
        class: u32,
    },
    PrivateName {
        name: Name,
        class: u32,
    },
    /// The object of a `super.name`: identifiers of the function's `this` and home object.
    Super {
        this: At,
        home: At,
    },
    /// An object behind which `?.` stands: if it is nullish, the `Chain` around it is undefined.
    Optional(At),
    Chain(At),
    Call {
        callee: At,
        arguments: List,
    },
    /// Of `Tree::evals`: a call that is a direct eval if its callee is that function.
    Eval(u32),
    /// `names` is the first of three identifiers: `this`, the running function and `new.target`.
    SuperCall {
        names: At,
        arguments: List,
    },
    New {
        callee: At,
        arguments: List,
    },
    ImportCall {
        specifier: At,
        options: At,
    },
    Unary {
        unary: Unary,
        a: At,
    },
    Update {
        target: At,
        by: i8,
        prefix: bool,
    },
    Math {
        math: Math,
        a: At,
        b: At,
    },
    Compare {
        compare: Compare,
        a: At,
        b: At,
    },
    In {
        a: At,
        b: At,
    },
    InstanceOf {
        a: At,
        b: At,
    },
    Logical {
        logical: Logical,
        a: At,
        b: At,
    },
    Conditional {
        test: At,
        then: At,
        other: At,
    },
    Comma(List),
    /// The target may be a `Call`, whose evaluation ends in a ReferenceError as Chromium's does.
    Assign {
        target: At,
        value: At,
    },
    /// `target math= value`.
    Compound {
        math: Math,
        target: At,
        value: At,
    },
    LogicalAssign {
        logical: Logical,
        target: At,
        value: At,
    },
    Yield(At),
    YieldAll(At),
    Await(At),

    ArrayPattern(List),
    ObjectPattern(List),
    /// A target and the value it gets in the place of undefined.
    Default {
        target: At,
        value: At,
    },
    Rest(At),

    Expression(At),
    /// Gives a declared target its first value.
    Declare {
        target: At,
        value: At,
    },
    /// A `Declare` whose value is disposed of where the scope ends, and with `is_await` waited for.
    Using {
        target: At,
        value: At,
        is_await: bool,
    },
    Statements(List),
    Block {
        scope: u32,
        list: List,
    },
    If {
        test: At,
        then: At,
        other: At,
    },
    /// `jump` is what a `Break` or a `Continue` in the body names.
    While {
        test: At,
        body: At,
        jump: u32,
    },
    DoWhile {
        body: At,
        test: At,
        jump: u32,
    },
    /// `parts` is the place in the lists of the first statement, the test, the update and the body.
    For {
        scope: u32,
        parts: u32,
        jump: u32,
    },
    /// `parts`: the target (`Declare` without a value where it is declared), the object and the body.
    ForIn {
        scope: u32,
        parts: u32,
        jump: u32,
    },
    ForOf {
        scope: u32,
        parts: u32,
        jump: u32,
    },
    ForAwait {
        scope: u32,
        parts: u32,
        jump: u32,
    },
    /// `cases` is a `Block` of `Case`s.
    Switch {
        subject: At,
        cases: At,
        jump: u32,
    },
    /// `test` is 0 for the default one, and `body` a `Statements`.
    Case {
        test: At,
        body: At,
    },
    With {
        scope: u32,
        object: At,
        body: At,
    },
    Labelled {
        body: At,
        jump: u32,
    },
    Break(u32),
    Continue(u32),
    Return(At),
    Throw(At),
    Try {
        body: At,
        handler: At,
        finalizer: At,
    },
    Catch {
        scope: u32,
        target: At,
        body: At,
    },
    Debugger,
    /// Of `Tree::hoists`: a function declared in a block, where its declaration stands.
    Hoist(u32),
}

const _: () = assert!(size_of::<Node>() == 16, "a node takes 16 bytes");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Declared {
    Parameter,
    Var,
    Let,
    Const,
    Using,
    AwaitUsing,
    Class,
    /// Of a function's or a script's own statements.
    Function,
    /// Of a block's.
    BlockFunction,
    /// The parameter of a `catch`.
    Caught,
    /// The name of a function expression, bound to the function itself.
    Itself,
    /// A module's name of another's binding.
    Import,
    Arguments,
    This,
    NewTarget,
    /// The running function, and the object its `super` begins at.
    Callee,
    Home,
}

impl Declared {
    /// Whether it has no value before its declaration ran.
    pub fn is_late(self) -> bool {
        matches!(
            self,
            Declared::Let
                | Declared::Const
                | Declared::Using
                | Declared::AwaitUsing
                | Declared::Class
        )
    }

    /// Whether it is a lexical declaration, which no other of its name may stand beside.
    pub fn is_lexical(self) -> bool {
        matches!(
            self,
            Declared::Let
                | Declared::Const
                | Declared::Using
                | Declared::AwaitUsing
                | Declared::Class
                | Declared::BlockFunction
                | Declared::Caught
                | Declared::Import
        )
    }
}

#[derive(Debug)]
pub struct Binding {
    pub name: Name,
    pub declared: Declared,
    pub scope: u32,
    /// A function inside the scope names it, or a direct `eval` may, so it lives in an environment and not in the frame.
    pub captured: bool,
    /// An identifier stands where the declaration may not have run yet.
    pub early: bool,
    /// Where its declaration ends in the source.
    pub ready: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeKind {
    Script,
    Module,
    Eval,
    /// A function's parameters, and its body too unless a parameter holds an expression: ECMAScript §10.2.11
    /// FunctionDeclarationInstantiation ( func, argList ).
    Function,
    Arrow,
    /// A function's body whose parameters hold an expression. A name both have begins with the parameter's value.
    Body,
    /// One initializer of a class's field or one static block.
    Initializer,
    /// Parentheses that became no arrow function's parameters.
    Group,
    Block,
    /// A `catch` with its parameter, which is one name (`simple`) or a pattern.
    Catch {
        simple: bool,
    },
    CatchBody,
    Loop,
    Switch,
    With,
    Class,
}

#[derive(Debug)]
pub struct Scope {
    pub outer: Option<u32>,
    pub kind: ScopeKind,
    /// The function whose code opens it.
    pub function: u32,
    pub bindings: Vec<u32>,
    /// The functions declared in it, whose values its entry makes: an identifier and a `Function`.
    pub functions: Vec<(At, At)>,
    /// A direct `eval` stands in it, which may name every binding it sees.
    pub observed: bool,
    /// Names may appear in it while it is open: a `with`'s object, or a sloppy direct `eval`'s declarations.
    pub dynamic: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FunctionKind {
    Script,
    Module,
    Eval,
    Normal,
    Arrow,
    Method,
    Getter,
    Setter,
    Constructor,
    /// The constructor of a class with a heritage, whose `this` a `super()` makes.
    Derived,
    /// The initializers of a class's instance fields, each a scope of its own.
    Fields,
    /// Those of its static fields, and its static blocks.
    Statics,
}

#[derive(Debug)]
pub struct Function {
    /// Empty where the text gives none.
    pub name: Name,
    pub kind: FunctionKind,
    pub is_async: bool,
    pub generator: bool,
    pub strict: bool,
    pub scope: u32,
    /// `scope`, or its own `ScopeKind::Body`.
    pub body_scope: u32,
    /// Identifiers, patterns, `Default`s and, last, a `Rest`.
    pub parameters: List,
    /// Whether each parameter is a name, as only then `arguments` may share its cells with them.
    pub simple: bool,
    /// ECMAScript §15.1.5 Static Semantics: ExpectedArgumentCount.
    pub length: u32,
    /// A `Block` of `body_scope`, or a `Return` of an arrow function's expression.
    pub body: At,
    /// Its text in the source: `Function.prototype.toString`.
    pub from: u32,
    pub to: u32,
    /// Names of properties it assigns to `this`: the room an object it constructs starts with.
    pub this_names: Vec<Name>,
    /// The member that a function without a name is assigned to, by which the stack of an error names it, or 0.
    pub given_to: At,
}

impl Function {
    /// What a value of it is made as.
    pub fn form(&self) -> Form {
        match (self.generator, self.is_async) {
            (true, false) => Form::Generator,
            (true, true) => Form::AsyncGenerator,
            (false, true) => Form::Async,
            (false, false) if self.kind == FunctionKind::Normal => Form::Normal,
            (false, false) => Form::Plain,
        }
    }

    /// Whether it has [[Construct]]: ECMAScript §10.2.5 MakeConstructor and §10.2.6 MakeClassConstructor.
    pub fn constructs(&self) -> bool {
        match self.kind {
            FunctionKind::Normal => !self.is_async && !self.generator,
            FunctionKind::Constructor | FunctionKind::Derived => true,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementKind {
    Method,
    Getter,
    Setter,
    Field,
    StaticBlock,
}

#[derive(Clone, Copy, Debug)]
pub struct ClassElement {
    pub kind: ElementKind,
    pub is_static: bool,
    pub key: At,
    /// A `Function`, a field's initializer or 0, or a static block's `Block`.
    pub value: At,
    /// The scope of a field's initializer.
    pub scope: u32,
}

#[derive(Debug)]
pub struct Class {
    pub name: Name,
    pub scope: u32,
    /// The name's identifier inside of the class, or 0.
    pub itself: At,
    pub heritage: At,
    /// A `Function`, or 0.
    pub constructor: At,
    pub elements: Vec<ClassElement>,
    /// The functions of its initializers, where it has any.
    pub fields: Option<u32>,
    pub statics: Option<u32>,
    pub from: u32,
    pub to: u32,
}

#[derive(Debug)]
pub struct Regexp {
    pub pattern: Name,
    pub flags: Name,
}

/// ECMAScript §13.3.6.1 Runtime Semantics: Evaluation of a call whose callee is the name `eval`.
#[derive(Clone, Copy, Debug)]
pub struct Eval {
    pub callee: At,
    pub arguments: List,
    pub scope: u32,
    pub strict: bool,
}

/// ECMAScript §B.3.2 Block-Level Function Declarations Web Legacy Compatibility Semantics: the identifiers the function
/// is copied from and to where its declaration stands. `to` is 0 where a declaration between them forbids it.
#[derive(Clone, Copy, Debug)]
pub struct Hoist {
    pub from: At,
    pub to: At,
}

/// A name a script declares on the global object, or a sloppy `eval` in the function that called it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Global {
    pub name: Name,
    pub function: bool,
    /// Whether nothing but the copy of a block's function declares it.
    pub is_copy: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub specifier: Name,
    pub attributes: Vec<(Name, Name)>,
}

/// What of a module: a name, or all of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Name(Name),
    Namespace,
}

#[derive(Clone, Copy, Debug)]
pub struct Import {
    pub request: u32,
    pub part: Part,
    pub local: At,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exported {
    /// A binding of this module.
    Local(Name),
    /// Of another module, which this one does not bind.
    From { request: u32, part: Part },
}

#[derive(Clone, Copy, Debug)]
pub struct Export {
    /// Missing for `export *`.
    pub name: Option<Name>,
    pub what: Exported,
}

/// What a module asks of others and gives them: ECMAScript §16.2 Modules.
#[derive(Debug, Default)]
pub struct Module {
    pub requests: Vec<Request>,
    pub imports: Vec<Import>,
    pub exports: Vec<Export>,
    pub top_level_await: bool,
}

/// A parsed text. Function 0 is its top level, and scope 0 its declarations.
#[derive(Debug, Default)]
pub struct Tree {
    pub nodes: Vec<Node>,
    /// Beside each node, where it is in the source.
    pub places: Vec<u32>,
    pub lists: Vec<At>,
    pub scopes: Vec<Scope>,
    pub bindings: Vec<Binding>,
    pub functions: Vec<Function>,
    pub classes: Vec<Class>,
    pub regexps: Vec<Regexp>,
    pub evals: Vec<Eval>,
    pub hoists: Vec<Hoist>,
    pub globals: Vec<Global>,
    pub module: Module,
    /// What the text says that it is called.
    pub said: Option<Name>,
}

impl Tree {
    pub fn node(&self, at: At) -> Node {
        self.nodes[at as usize]
    }

    pub fn items(&self, list: List) -> &[At] {
        &self.lists[list.first as usize..][..list.count as usize]
    }

    pub fn add(&mut self, node: Node, place: u32) -> At {
        let at = u32::try_from(self.nodes.len()).expect("2^32 nodes");
        self.nodes.push(node);
        self.places.push(place);
        at
    }

    /// Gives back the room that was made for more, once the text is read: the tree stays as long as the page does.
    pub fn close(&mut self) {
        self.nodes.shrink_to_fit();
        self.places.shrink_to_fit();
        self.lists.shrink_to_fit();
        self.scopes.shrink_to_fit();
        self.bindings.shrink_to_fit();
        self.functions.shrink_to_fit();
        self.classes.shrink_to_fit();
        self.regexps.shrink_to_fit();
    }

    /// The binding that a declaration's name is.
    pub fn declared(&self, at: At) -> Option<u32> {
        match self.node(at) {
            Node::Identifier {
                meaning: Meaning::Binding(binding),
                ..
            } => Some(binding),
            _ => None,
        }
    }

    /// The node inside of any parentheses.
    /// Where a value begins that is iterated, to an error of that.
    pub fn begins(&self, at: At) -> u32 {
        let mut at = self.bare(at);
        while let Node::Member { object, .. } | Node::Index { object, .. } = self.node(at) {
            at = self.bare(object);
        }
        self.places[at as usize]
    }

    /// Where an object pattern stands to an error of what it takes apart: at the first of its targets whose key the text has.
    pub fn apart_place(&self, pattern: At) -> u32 {
        let first = match self.node(pattern) {
            Node::ObjectPattern(list) => self.items(list).first(),
            node => unreachable!("{node:?} is no object pattern"),
        };
        let at = match first.map(|at| self.node(*at)) {
            Some(Node::Property { key, value, .. })
                if !matches!(self.node(key), Node::Computed(_)) =>
            {
                match self.node(value) {
                    Node::Default { target, .. } => target,
                    _ => value,
                }
            }
            _ => pattern,
        };
        self.places[at as usize]
    }

    pub fn bare(&self, mut at: At) -> At {
        while let Node::Group(inner) = self.node(at) {
            at = inner;
        }
        at
    }
}
