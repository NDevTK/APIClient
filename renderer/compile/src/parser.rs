//! ECMAScript §13 to §16 as a machine: what is still to be read stands on a stack of goals and what was read on a stack
//! of nodes, so the depth of a page's text is no depth of the host's stack, and the parser can rest between any two
//! goals. It also finds which binding each identifier names (§9.1.2.1 GetIdentifierReference, answered before the code
//! runs), and which bindings a function inside their scope uses.

use crate::lexer::{Lexer, SyntaxError, Token, Unit, mark};
use renderer_base::{Text, Work};
use renderer_content::code::{Compare, Math};
use renderer_content::store::{Name, Store};
use std::collections::{HashMap, HashSet};
use std::ops::Deref;
use std::sync::Arc;

/// The number of a node. Node 0 is `Node::Nothing`.
pub type At = u32;

#[derive(Clone, Copy, Debug, PartialEq)]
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Logical {
    And,
    Or,
    Nullish,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Node {
    Nothing,
    Number(f64),
    Text(Name),
    Undefined,
    Null,
    Boolean(bool),
    /// `binding` is `UNBOUND` for a name of the global object.
    Identifier {
        name: Name,
        binding: u32,
    },
    Function(u32),
    Object(List),
    Property {
        name: Name,
        value: At,
    },
    Array(List),
    Member {
        object: At,
        name: Name,
    },
    Index {
        object: At,
        key: At,
    },
    Call {
        callee: At,
        arguments: List,
    },
    New {
        callee: At,
        arguments: List,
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
    Comma {
        a: At,
        b: At,
    },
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

    Expression(At),
    Declare {
        target: At,
        value: At,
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
    While {
        test: At,
        body: At,
    },
    DoWhile {
        body: At,
        test: At,
    },
    For {
        scope: u32,
        parts: List,
    },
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
    Break,
    Continue,
}

pub const UNBOUND: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Declared {
    Parameter,
    Var,
    Let,
    Const,
    Function,
    This,
    /// The name of a function expression, bound to the function itself.
    Itself,
}

pub struct Binding {
    pub name: Name,
    pub declared: Declared,
    pub scope: u32,
    /// A function inside the scope names it, so it lives in an environment and not in the frame.
    pub captured: bool,
    /// An identifier stands before the declaration ended, so it may be read before it has a value.
    pub early: bool,
    /// Where its declaration ends in the source.
    pub ready: usize,
}

pub struct Scope {
    pub outer: Option<u32>,
    pub function: u32,
    pub bindings: Vec<u32>,
    /// The functions declared in it, whose values its entry makes.
    pub functions: Vec<(At, u32)>,
}

pub struct Function {
    pub name: Name,
    pub scope: u32,
    pub parameters: u32,
    pub body: At,
    pub arrow: bool,
    pub this_names: HashSet<Name>,
}

/// A parsed script. Function 0 is its top level, and scope 0 its declarations; `var` and functions there are properties
/// of the global object.
pub struct Script {
    pub nodes: Vec<Node>,
    /// Beside each node, whether evaluating it can write a binding of the function it stands in.
    pub writes: Vec<bool>,
    pub lists: Vec<At>,
    pub scopes: Vec<Scope>,
    pub bindings: Vec<Binding>,
    pub functions: Vec<Function>,
    /// Names the script declares on the global object.
    pub globals: Vec<Name>,
}

#[derive(Clone, Copy, Debug)]
enum Goal {
    /// Statements up to `}` or the end, as `Block` of `scope`, or as the script's.
    Statements {
        start: usize,
        scope: u32,
        braced: bool,
    },
    Statement,
    CloseScope,
    Semicolon,
    /// The one behind a `do`, which needs no line's end to be left out.
    SemicolonAfterDo,
    Expect(u32),
    Expression {
        with_in: bool,
    },
    CommaTail {
        with_in: bool,
    },
    Assignment {
        with_in: bool,
    },
    AssignmentTail {
        with_in: bool,
    },
    Operand,
    Primary,
    Postfix {
        calls: bool,
    },
    Infix {
        above: u8,
        with_in: bool,
    },
    Make(Make),
    /// The arguments of a call or a `new`, from the token after `(`.
    Argument {
        start: usize,
        new: bool,
    },
    NewArguments,
    Element {
        start: usize,
    },
    /// The comma behind an element, which makes no hole.
    ElementEnd,
    Property {
        start: usize,
    },
    Declarations {
        start: usize,
        declared: Declared,
        with_in: bool,
    },
    Otherwise,
    ForTest,
    ForUpdate,
    ForEnd {
        scope: u32,
    },
    Handler,
    Finalizer,
    TryEnd,
    CatchEnd {
        scope: u32,
    },
    WhileTest,
    EndFunction {
        function: u32,
        declared: bool,
    },
}

#[derive(Clone, Copy, Debug)]
enum Make {
    Unary(Unary),
    Update { by: i8 },
    Infix(Infix),
    Comma,
    Assign,
    Compound(Math),
    Conditional,
    Index,
    Property(Name),
    Declare,
    Expression,
    If,
    While,
    DoWhile,
    Return,
    Throw,
}

#[derive(Clone, Copy, Debug)]
enum Infix {
    Math(Math),
    Compare(Compare),
    Logical(Logical),
}

/// ECMAScript §13.5 to §13.13: the operators between two operands and how tightly each binds.
fn infix(token: u32) -> Option<(u8, Infix)> {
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
        t if t == mark("<") => (8, Infix::Compare(Compare::Less)),
        t if t == mark("<=") => (8, Infix::Compare(Compare::LessEqual)),
        t if t == mark(">") => (8, Infix::Compare(Compare::Greater)),
        t if t == mark(">=") => (8, Infix::Compare(Compare::GreaterEqual)),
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

/// ECMAScript §13.15 Assignment Operators with an operation.
fn compound(token: u32) -> Option<Math> {
    Some(match token {
        t if t == mark("+=") => Math::Add,
        t if t == mark("-=") => Math::Sub,
        t if t == mark("*=") => Math::Mul,
        t if t == mark("/=") => Math::Div,
        t if t == mark("%=") => Math::Mod,
        t if t == mark("**=") => Math::Exp,
        t if t == mark("&=") => Math::And,
        t if t == mark("|=") => Math::Or,
        t if t == mark("^=") => Math::Xor,
        t if t == mark("<<=") => Math::Shl,
        t if t == mark(">>=") => Math::Sar,
        t if t == mark(">>>=") => Math::Shr,
        _ => return None,
    })
}

struct Words {
    function: Name,
    var: Name,
    let_: Name,
    const_: Name,
    if_: Name,
    else_: Name,
    while_: Name,
    do_: Name,
    for_: Name,
    return_: Name,
    throw: Name,
    try_: Name,
    catch: Name,
    finally: Name,
    new: Name,
    this: Name,
    null: Name,
    true_: Name,
    false_: Name,
    typeof_: Name,
    void: Name,
    break_: Name,
    continue_: Name,
    unbuilt: [Name; 17],
}

/// The lexer of a parser that does not rest yet: a token is read whole.
struct Whole<'a, U> {
    store: &'a Store,
    lexer: Lexer<U>,
}

impl<U: Unit> Whole<'_, U> {
    fn read(&mut self) -> Step {
        while !self.lexer.read(self.store, &mut Work::new(u32::MAX))? {}
        Ok(())
    }

    fn advance(&mut self) -> Step {
        self.lexer.advance();
        self.read()
    }
}

impl<U> Deref for Whole<'_, U> {
    type Target = Lexer<U>;

    fn deref(&self) -> &Lexer<U> {
        &self.lexer
    }
}

pub struct Parser<'a, U> {
    lexer: Whole<'a, U>,
    words: Words,
    script: Script,
    goals: Vec<Goal>,
    done: Vec<At>,
    scope: u32,
    /// Identifiers met, each with its scope, bound when every declaration was read.
    met: Vec<(At, u32, usize)>,
}

type Step = Result<(), SyntaxError>;

impl<'a, U: Unit> Parser<'a, U> {
    pub fn new(store: &'a Store, source: Arc<Text>) -> Result<Parser<'a, U>, SyntaxError> {
        let w = |text| store.name(text);
        let words = Words {
            function: w("function"),
            var: w("var"),
            let_: w("let"),
            const_: w("const"),
            if_: w("if"),
            else_: w("else"),
            while_: w("while"),
            do_: w("do"),
            for_: w("for"),
            return_: w("return"),
            throw: w("throw"),
            try_: w("try"),
            catch: w("catch"),
            finally: w("finally"),
            new: w("new"),
            this: w("this"),
            null: w("null"),
            true_: w("true"),
            false_: w("false"),
            typeof_: w("typeof"),
            void: w("void"),
            break_: w("break"),
            continue_: w("continue"),
            unbuilt: [
                "class",
                "switch",
                "case",
                "default",
                "delete",
                "in",
                "instanceof",
                "import",
                "export",
                "super",
                "extends",
                "yield",
                "await",
                "async",
                "debugger",
                "enum",
                "with",
            ]
            .map(w),
        };
        let script = Script {
            nodes: vec![Node::Nothing],
            writes: vec![false],
            lists: Vec::new(),
            scopes: vec![Scope {
                outer: None,
                function: 0,
                bindings: Vec::new(),
                functions: Vec::new(),
            }],
            bindings: Vec::new(),
            functions: vec![Function {
                name: Name::EMPTY,
                scope: 0,
                parameters: 0,
                body: 0,
                arrow: false,
                this_names: HashSet::new(),
            }],
            globals: Vec::new(),
        };
        let mut parser = Parser {
            lexer: Whole {
                store,
                lexer: Lexer::new(source, false),
            },
            words,
            script,
            goals: vec![Goal::Statements {
                start: 0,
                scope: 0,
                braced: false,
            }],
            done: Vec::new(),
            scope: 0,
            met: Vec::new(),
        };
        parser.lexer.read()?;
        parser.declare(Name::THIS, Declared::This, 0);
        Ok(parser)
    }

    /// Reads what one goal asks for; whether there is another.
    pub fn step(&mut self) -> Result<bool, SyntaxError> {
        let Some(goal) = self.goals.pop() else {
            return Ok(false);
        };
        self.reach(goal)?;
        Ok(!self.goals.is_empty())
    }

    pub fn parse(mut self) -> Result<Script, SyntaxError> {
        while self.step()? {}
        self.script.functions[0].body = self.pop();
        self.bind()?;
        Ok(self.script)
    }

    fn error<T>(&self, reason: &'static str) -> Result<T, SyntaxError> {
        Err(SyntaxError::new(self.lexer.start, reason))
    }

    fn is(&self, text: &str) -> bool {
        self.lexer.token == Token::Mark(mark(text))
    }

    fn is_word(&self, name: Name) -> bool {
        self.lexer.token == Token::Word(name)
    }

    fn accept(&mut self, text: &str) -> Result<bool, SyntaxError> {
        let is = self.is(text);
        if is {
            self.lexer.advance()?;
        }
        Ok(is)
    }

    fn expect(&mut self, token: u32) -> Step {
        if self.lexer.token != Token::Mark(token) {
            return self.error("Unexpected token");
        }
        self.lexer.advance()
    }

    fn plan(&mut self, goals: &[Goal]) {
        self.goals.extend(goals.iter().rev());
    }

    fn pop(&mut self) -> At {
        self.done
            .pop()
            .expect("a goal reads what the one before it made")
    }

    fn writes(&self, node: Node) -> bool {
        let w = |at: At| self.script.writes[at as usize];
        let any = |list: List| {
            self.script.lists[list.first as usize..][..list.count as usize]
                .iter()
                .any(|at| w(*at))
        };
        match node {
            Node::Assign { .. } | Node::Compound { .. } | Node::Update { .. } => true,
            Node::Member { object: a, .. }
            | Node::Unary { a, .. }
            | Node::Property { value: a, .. } => w(a),
            Node::Index { object: a, key: b }
            | Node::Math { a, b, .. }
            | Node::Compare { a, b, .. }
            | Node::Logical { a, b, .. }
            | Node::Comma { a, b } => w(a) || w(b),
            Node::Conditional { test, then, other } => w(test) || w(then) || w(other),
            Node::Call { callee, arguments } | Node::New { callee, arguments } => {
                w(callee) || any(arguments)
            }
            Node::Object(list) | Node::Array(list) => any(list),
            _ => false,
        }
    }

    fn add(&mut self, node: Node) -> At {
        let at = u32::try_from(self.script.nodes.len()).expect("2^32 nodes");
        let writes = self.writes(node);
        self.script.nodes.push(node);
        self.script.writes.push(writes);
        at
    }

    fn make(&mut self, node: Node) {
        let at = self.add(node);
        self.done.push(at);
    }

    /// The nodes made since `start`, as a list.
    fn list(&mut self, start: usize) -> List {
        let first = self.script.lists.len() as u32;
        self.script.lists.extend(self.done.drain(start..));
        List {
            first,
            count: self.script.lists.len() as u32 - first,
        }
    }

    fn open(&mut self, function: u32) -> u32 {
        let scope = self.script.scopes.len() as u32;
        self.script.scopes.push(Scope {
            outer: Some(self.scope),
            function,
            bindings: Vec::new(),
            functions: Vec::new(),
        });
        self.scope = scope;
        scope
    }

    fn close(&mut self) {
        self.scope = self.script.scopes[self.scope as usize]
            .outer
            .expect("the script's scope stays open");
    }

    fn function(&self) -> u32 {
        self.script.scopes[self.scope as usize].function
    }

    /// ECMAScript §14.3.2 Variable Statement hoists to the function; §14.3.1 Let and Const Declarations stay in the scope.
    fn declare(&mut self, name: Name, declared: Declared, ready: usize) -> Option<u32> {
        let scope = if declared == Declared::Var {
            self.script.functions[self.function() as usize].scope
        } else {
            self.scope
        };
        if scope == 0 && matches!(declared, Declared::Var | Declared::Function) {
            if !self.script.globals.contains(&name) {
                self.script.globals.push(name);
            }
            return None;
        }
        let bindings = &self.script.scopes[scope as usize].bindings;
        let same = bindings
            .iter()
            .copied()
            .find(|b| self.script.bindings[*b as usize].name == name);
        if let (Some(same), false) = (same, matches!(declared, Declared::Let | Declared::Const)) {
            let binding = &mut self.script.bindings[same as usize];
            if binding.declared == Declared::Itself {
                binding.declared = declared;
            }
            return Some(same);
        }
        let binding = self.script.bindings.len() as u32;
        self.script.bindings.push(Binding {
            name,
            declared,
            scope,
            captured: false,
            early: false,
            ready,
        });
        self.script.scopes[scope as usize].bindings.push(binding);
        Some(binding)
    }

    fn identifier(&mut self, name: Name) -> At {
        let at = self.add(Node::Identifier {
            name,
            binding: UNBOUND,
        });
        self.met.push((at, self.scope, self.lexer.start));
        at
    }

    /// Finds the binding of every identifier: ECMAScript §9.1.2.1 GetIdentifierReference, whose answer the text fixes, as
    /// there is no `with` and no sloppy direct `eval`.
    fn bind(&mut self) -> Step {
        let script = &mut self.script;
        let mut names = HashMap::new();
        for (i, binding) in script.bindings.iter().enumerate() {
            let twice = names
                .insert((binding.scope, binding.name), i as u32)
                .is_some();
            if twice || (binding.scope == 0 && script.globals.contains(&binding.name)) {
                return Err(SyntaxError::new(
                    binding.ready,
                    "Identifier has already been declared",
                ));
            }
        }
        for &(at, scope, position) in &self.met {
            let Node::Identifier { name, binding } = &mut script.nodes[at as usize] else {
                unreachable!("only identifiers are met");
            };
            let function = script.scopes[scope as usize].function;
            let mut next = Some(scope);
            while let Some(scope) = next {
                if let Some(&found) = names.get(&(scope, *name)) {
                    *binding = found;
                    let found = &mut script.bindings[found as usize];
                    found.captured |= script.scopes[scope as usize].function != function;
                    found.early |= position < found.ready;
                    break;
                }
                next = script.scopes[scope as usize].outer;
            }
        }
        Ok(())
    }

    /// Begins a function at its parameters, the token after its name. Its body ends in `EndFunction`.
    fn begin_function(&mut self, name: Name, declared: bool) -> Result<u32, SyntaxError> {
        self.expect(mark("("))?;
        let mut parameters = Vec::new();
        while !self.accept(")")? {
            let Token::Word(name) = self.lexer.token else {
                return self.error("a parameter that is not a name is not read yet");
            };
            parameters.push(name);
            self.lexer.advance()?;
            if !self.is(")") {
                self.expect(mark(","))?;
            }
        }
        let function = self.enter_function(name, &parameters, false)?;
        self.expect(mark("{"))?;
        self.function_body(function, declared);
        Ok(function)
    }

    fn enter_function(
        &mut self,
        name: Name,
        parameters: &[Name],
        arrow: bool,
    ) -> Result<u32, SyntaxError> {
        let function = self.script.functions.len() as u32;
        let scope = self.open(function);
        self.script.functions.push(Function {
            name,
            scope,
            parameters: parameters.len() as u32,
            body: 0,
            arrow,
            this_names: HashSet::new(),
        });
        for &name in parameters {
            if self.declare(name, Declared::Parameter, 0)
                != Some(self.script.bindings.len() as u32 - 1)
            {
                return self.error("two parameters of one name are not read yet");
            }
        }
        if !arrow {
            self.declare(Name::THIS, Declared::This, 0);
        }
        Ok(function)
    }

    fn function_body(&mut self, function: u32, declared: bool) {
        self.plan(&[
            Goal::Statements {
                start: self.done.len(),
                scope: self.scope,
                braced: true,
            },
            Goal::EndFunction { function, declared },
        ]);
    }

    /// The parameters an expression in parentheses stands for once `=>` follows it: ECMAScript §13.2 Primary Expression,
    /// CoverParenthesizedExpressionAndArrowParameterList.
    fn arrow_parameters(&mut self, at: At) -> Result<Vec<Name>, SyntaxError> {
        let mut names = Vec::new();
        let mut left = vec![at];
        while let Some(at) = left.pop() {
            match self.script.nodes[at as usize] {
                Node::Comma { a, b } => left.extend([b, a]),
                Node::Identifier { name, .. } => {
                    names.push(name);
                    let last = self
                        .met
                        .iter()
                        .rposition(|met| met.0 == at)
                        .expect("an identifier was met");
                    self.met.remove(last);
                }
                Node::Nothing => {}
                _ => return self.error("a parameter that is not a name is not read yet"),
            }
        }
        Ok(names)
    }

    fn arrow(&mut self, at: At) -> Step {
        let parameters = self.arrow_parameters(at)?;
        self.lexer.advance()?;
        let function = self.enter_function(Name::EMPTY, &parameters, true)?;
        if self.accept("{")? {
            self.function_body(function, false);
        } else {
            self.plan(&[
                Goal::Assignment { with_in: true },
                Goal::Make(Make::Return),
                Goal::EndFunction {
                    function,
                    declared: false,
                },
            ]);
        }
        Ok(())
    }

    fn reach(&mut self, goal: Goal) -> Step {
        match goal {
            Goal::Statements {
                start,
                scope,
                braced,
            } => {
                let ended = if braced {
                    self.accept("}")?
                } else {
                    self.lexer.token == Token::End
                };
                if ended {
                    let list = self.list(start);
                    self.make(Node::Block { scope, list });
                } else if self.lexer.token == Token::End {
                    return self.error("Unexpected end of input");
                } else {
                    self.plan(&[Goal::Statement, goal]);
                }
            }
            Goal::Statement => return self.statement(),
            Goal::Semicolon => {
                if !self.accept(";")?
                    && !self.is("}")
                    && self.lexer.token != Token::End
                    && !self.lexer.after_line
                {
                    return self.error("Unexpected token");
                }
            }
            Goal::CloseScope => self.close(),
            Goal::SemicolonAfterDo => {
                self.accept(";")?;
            }
            Goal::Expect(token) => return self.expect(token),
            Goal::Expression { with_in } => {
                self.plan(&[Goal::Assignment { with_in }, Goal::CommaTail { with_in }])
            }
            Goal::CommaTail { with_in } => {
                if self.accept(",")? {
                    self.plan(&[Goal::Assignment { with_in }, Goal::Make(Make::Comma), goal]);
                }
            }
            Goal::Assignment { with_in } => self.plan(&[
                Goal::Operand,
                Goal::Infix { above: 0, with_in },
                Goal::AssignmentTail { with_in },
            ]),
            Goal::AssignmentTail { with_in } => return self.assignment_tail(with_in),
            Goal::Operand => return self.operand(),
            Goal::Primary => return self.primary(),
            Goal::Postfix { calls } => return self.postfix(calls),
            Goal::Infix { above, with_in } => {
                let Token::Mark(token) = self.lexer.token else {
                    return Ok(());
                };
                if let Some((binds, infix)) = infix(token).filter(|(binds, _)| *binds > above) {
                    self.lexer.advance()?;
                    // ECMAScript §13.6 Exponentiation Operator binds to the right.
                    let below = if token == mark("**") {
                        binds - 1
                    } else {
                        binds
                    };
                    self.plan(&[
                        Goal::Operand,
                        Goal::Infix {
                            above: below,
                            with_in,
                        },
                        Goal::Make(Make::Infix(infix)),
                        goal,
                    ]);
                }
            }
            Goal::Make(make) => self.made(make),
            Goal::Argument { start, new } => {
                if self.accept(")")? {
                    let arguments = self.list(start);
                    let callee = self.pop();
                    self.make(if new {
                        Node::New { callee, arguments }
                    } else {
                        Node::Call { callee, arguments }
                    });
                } else {
                    if self.done.len() > start {
                        self.expect(mark(","))?;
                        if self.is(")") {
                            self.goals.push(goal);
                            return Ok(());
                        }
                    }
                    self.plan(&[Goal::Assignment { with_in: true }, goal]);
                }
            }
            Goal::NewArguments => {
                let start = self.done.len();
                if self.accept("(")? {
                    self.goals.push(Goal::Argument { start, new: true });
                } else {
                    let callee = self.pop();
                    let arguments = List { first: 0, count: 0 };
                    self.make(Node::New { callee, arguments });
                }
            }
            Goal::Element { start } => {
                if self.accept("]")? {
                    let list = self.list(start);
                    self.make(Node::Array(list));
                } else if self.accept(",")? {
                    self.done.push(0);
                    self.goals.push(goal);
                } else {
                    self.plan(&[Goal::Assignment { with_in: true }, Goal::ElementEnd, goal]);
                }
            }
            Goal::ElementEnd => {
                if !self.is("]") {
                    self.expect(mark(","))?;
                }
            }
            Goal::Property { start } => return self.property(start),
            Goal::Declarations {
                start,
                declared,
                with_in,
            } => return self.declarations(start, declared, with_in),
            Goal::Otherwise => {
                if self.is_word(self.words.else_) {
                    self.lexer.advance()?;
                    self.plan(&[Goal::Statement, Goal::Make(Make::If)]);
                } else {
                    self.done.push(0);
                    self.made(Make::If);
                }
            }
            Goal::ForTest => {
                self.expect(mark(";"))?;
                if self.accept(";")? {
                    self.done.push(0);
                } else {
                    self.plan(&[Goal::Expression { with_in: true }, Goal::Expect(mark(";"))]);
                }
            }
            Goal::ForUpdate => {
                if self.accept(")")? {
                    self.done.push(0);
                } else {
                    self.plan(&[Goal::Expression { with_in: true }, Goal::Expect(mark(")"))]);
                }
            }
            Goal::ForEnd { scope } => {
                let parts = self.list(self.done.len() - 4);
                self.close();
                self.make(Node::For { scope, parts });
            }
            Goal::Handler => {
                if self.is_word(self.words.catch) {
                    self.lexer.advance()?;
                    let scope = self.open(self.function());
                    let target = if self.accept("(")? {
                        let Token::Word(name) = self.lexer.token else {
                            return self
                                .error("a catch parameter that is not a name is not read yet");
                        };
                        self.lexer.advance()?;
                        self.declare(name, Declared::Let, 0);
                        self.expect(mark(")"))?;
                        self.identifier(name)
                    } else {
                        0
                    };
                    self.done.push(target);
                    self.expect(mark("{"))?;
                    let body = self.open(self.function());
                    self.block(body, &[Goal::CatchEnd { scope }, Goal::Finalizer]);
                } else {
                    self.done.push(0);
                    self.goals.push(Goal::Finalizer);
                }
            }
            Goal::CatchEnd { scope } => {
                self.close();
                let (body, target) = (self.pop(), self.pop());
                self.make(Node::Catch {
                    scope,
                    target,
                    body,
                });
            }
            Goal::Finalizer => {
                if self.is_word(self.words.finally) {
                    self.lexer.advance()?;
                    self.expect(mark("{"))?;
                    let scope = self.open(self.function());
                    self.block(scope, &[Goal::TryEnd]);
                } else if self.done.last() == Some(&0) {
                    return self.error("Missing catch or finally after try");
                } else {
                    let (handler, body) = (self.pop(), self.pop());
                    self.make(Node::Try {
                        body,
                        handler,
                        finalizer: 0,
                    });
                }
            }
            Goal::TryEnd => {
                let (finalizer, handler, body) = (self.pop(), self.pop(), self.pop());
                self.make(Node::Try {
                    body,
                    handler,
                    finalizer,
                });
            }
            Goal::WhileTest => {
                if !self.is_word(self.words.while_) {
                    return self.error("Unexpected token");
                }
                self.lexer.advance()?;
                self.expect(mark("("))?;
                self.plan(&[
                    Goal::Expression { with_in: true },
                    Goal::Expect(mark(")")),
                    Goal::Make(Make::DoWhile),
                    Goal::SemicolonAfterDo,
                ]);
            }
            Goal::EndFunction { function, declared } => {
                let body = self.pop();
                self.script.functions[function as usize].body = body;
                self.close();
                let at = self.add(Node::Function(function));
                if !declared {
                    self.done.push(at);
                    return Ok(());
                }
                let name = self.script.functions[function as usize].name;
                self.declare(name, Declared::Function, 0);
                let target = self.identifier(name);
                self.script.scopes[self.scope as usize]
                    .functions
                    .push((target, at));
                self.done.push(0);
            }
        }
        Ok(())
    }

    fn made(&mut self, make: Make) {
        let b = self.pop();
        let node = match make {
            Make::Unary(unary) => Node::Unary { unary, a: b },
            Make::Update { by } => Node::Update {
                target: b,
                by,
                prefix: true,
            },
            Make::Property(name) => Node::Property { name, value: b },
            Make::Expression => Node::Expression(b),
            Make::Return => Node::Return(b),
            Make::Throw => Node::Throw(b),
            Make::Conditional => {
                let (then, test) = (self.pop(), self.pop());
                Node::Conditional {
                    test,
                    then,
                    other: b,
                }
            }
            Make::If => {
                let (then, test) = (self.pop(), self.pop());
                Node::If {
                    test,
                    then,
                    other: b,
                }
            }
            _ => {
                let a = self.pop();
                match make {
                    Make::Infix(Infix::Math(math)) => Node::Math { math, a, b },
                    Make::Infix(Infix::Compare(compare)) => Node::Compare { compare, a, b },
                    Make::Infix(Infix::Logical(logical)) => Node::Logical { logical, a, b },
                    Make::Comma => Node::Comma { a, b },
                    Make::Assign => Node::Assign {
                        target: a,
                        value: b,
                    },
                    Make::Compound(math) => Node::Compound {
                        math,
                        target: a,
                        value: b,
                    },
                    Make::Index => Node::Index { object: a, key: b },
                    Make::Declare => Node::Declare {
                        target: a,
                        value: b,
                    },
                    Make::While => Node::While { test: a, body: b },
                    Make::DoWhile => Node::DoWhile { body: a, test: b },
                    _ => unreachable!("{make:?} takes another number of nodes"),
                }
            }
        };
        self.make(node);
    }

    fn statement(&mut self) -> Step {
        let expression = Goal::Expression { with_in: true };
        let (open, close) = (mark("("), Goal::Expect(mark(")")));
        if self.accept("{")? {
            let scope = self.open(self.function());
            self.block(scope, &[]);
            return Ok(());
        }
        if self.accept(";")? {
            self.done.push(0);
            return Ok(());
        }
        let Token::Word(word) = self.lexer.token else {
            self.plan(&[expression, Goal::Make(Make::Expression), Goal::Semicolon]);
            return Ok(());
        };
        let w = &self.words;
        if word == w.var || word == w.let_ || word == w.const_ {
            let declared = self.declared(word);
            self.lexer.advance()?;
            self.plan(&[
                Goal::Declarations {
                    start: self.done.len(),
                    declared,
                    with_in: true,
                },
                Goal::Semicolon,
            ]);
        } else if word == w.function {
            self.lexer.advance()?;
            let Token::Word(name) = self.lexer.token else {
                return self.error("Function statements require a function name");
            };
            self.lexer.advance()?;
            self.begin_function(name, true)?;
        } else if word == w.if_ {
            self.lexer.advance()?;
            self.expect(open)?;
            self.plan(&[expression, close, Goal::Statement, Goal::Otherwise]);
        } else if word == w.while_ {
            self.lexer.advance()?;
            self.expect(open)?;
            self.plan(&[expression, close, Goal::Statement, Goal::Make(Make::While)]);
        } else if word == w.do_ {
            self.lexer.advance()?;
            self.plan(&[Goal::Statement, Goal::WhileTest]);
            return Ok(());
        } else if word == w.for_ {
            self.lexer.advance()?;
            self.expect(open)?;
            let scope = self.open(self.function());
            self.plan(&[
                Goal::ForTest,
                Goal::ForUpdate,
                Goal::Statement,
                Goal::ForEnd { scope },
            ]);
            let start = self.done.len();
            match self.lexer.token {
                Token::Word(word)
                    if [self.words.var, self.words.let_, self.words.const_].contains(&word) =>
                {
                    let declared = self.declared(word);
                    self.lexer.advance()?;
                    self.goals.push(Goal::Declarations {
                        start,
                        declared,
                        with_in: false,
                    });
                }
                Token::Mark(token) if token == mark(";") => self.done.push(0),
                _ => self.plan(&[
                    Goal::Expression { with_in: false },
                    Goal::Make(Make::Expression),
                ]),
            }
        } else if word == w.return_ {
            self.lexer.advance()?;
            if self.is(";")
                || self.is("}")
                || self.lexer.token == Token::End
                || self.lexer.after_line
            {
                self.make(Node::Return(0));
                self.goals.push(Goal::Semicolon);
            } else {
                self.plan(&[expression, Goal::Make(Make::Return), Goal::Semicolon]);
            }
        } else if word == w.throw {
            self.lexer.advance()?;
            if self.lexer.after_line {
                return self.error("Illegal newline after throw");
            }
            self.plan(&[expression, Goal::Make(Make::Throw), Goal::Semicolon]);
        } else if word == w.break_ || word == w.continue_ {
            let node = if word == w.break_ {
                Node::Break
            } else {
                Node::Continue
            };
            self.lexer.advance()?;
            if matches!(self.lexer.token, Token::Word(_)) && !self.lexer.after_line {
                return self.error("labels are not read yet");
            }
            self.make(node);
            self.goals.push(Goal::Semicolon);
        } else if word == w.try_ {
            self.lexer.advance()?;
            self.expect(mark("{"))?;
            let scope = self.open(self.function());
            self.block(scope, &[Goal::Handler]);
        } else {
            self.plan(&[expression, Goal::Make(Make::Expression), Goal::Semicolon]);
        }
        Ok(())
    }

    /// Plans the statements of `scope`, which is open, up to `}`, and what follows them.
    fn block(&mut self, scope: u32, after: &[Goal]) {
        self.plan(after);
        self.plan(&[
            Goal::Statements {
                start: self.done.len(),
                scope,
                braced: true,
            },
            Goal::CloseScope,
        ]);
    }

    fn declared(&self, word: Name) -> Declared {
        if word == self.words.var {
            Declared::Var
        } else if word == self.words.let_ {
            Declared::Let
        } else {
            Declared::Const
        }
    }

    fn declarations(&mut self, start: usize, declared: Declared, with_in: bool) -> Step {
        if self.done.len() > start && !self.accept(",")? {
            let list = self.list(start);
            self.make(Node::Statements(list));
            return Ok(());
        }
        let Token::Word(name) = self.lexer.token else {
            return self.error("a pattern in a declaration is not read yet");
        };
        self.lexer.advance()?;
        self.declare(name, declared, self.lexer.start);
        let target = self.identifier(name);
        self.done.push(target);
        let again = Goal::Declarations {
            start,
            declared,
            with_in,
        };
        if self.accept("=")? {
            self.plan(&[
                Goal::Assignment { with_in },
                Goal::Make(Make::Declare),
                again,
            ]);
            return Ok(());
        }
        if declared == Declared::Const {
            return self.error("Missing initializer in const declaration");
        }
        if declared == Declared::Var {
            // §14.3.2: a var without an initializer is no write.
            self.done.pop();
            self.done.push(0);
        } else {
            let value = self.add(Node::Undefined);
            self.done.push(value);
            self.made(Make::Declare);
        }
        self.goals.push(again);
        Ok(())
    }

    fn property(&mut self, start: usize) -> Step {
        if self.done.len() > start && !self.is("}") {
            self.expect(mark(","))?;
        }
        if self.accept("}")? {
            let list = self.list(start);
            self.make(Node::Object(list));
            return Ok(());
        }
        let (name, word) = match self.lexer.token {
            Token::Word(name) => (name, true),
            Token::Text(name) => (name, false),
            _ => return self.error("a computed or numeric property name is not read yet"),
        };
        self.lexer.advance()?;
        let again = Goal::Property { start };
        if self.accept(":")? {
            self.plan(&[
                Goal::Assignment { with_in: true },
                Goal::Make(Make::Property(name)),
                again,
            ]);
        } else if self.is("(") {
            self.plan(&[Goal::Make(Make::Property(name)), again]);
            self.begin_function(name, false)?;
        } else if word {
            let value = self.identifier(name);
            self.make(Node::Property { name, value });
            self.goals.push(again);
        } else {
            return self.error("Unexpected token");
        }
        Ok(())
    }

    fn assignment_tail(&mut self, with_in: bool) -> Step {
        if self.accept("?")? {
            self.plan(&[
                Goal::Assignment { with_in: true },
                Goal::Expect(mark(":")),
                Goal::Assignment { with_in },
                Goal::Make(Make::Conditional),
            ]);
            return Ok(());
        }
        let Token::Mark(token) = self.lexer.token else {
            return Ok(());
        };
        if token == mark("=>") {
            let at = self.pop();
            return self.arrow(at);
        }
        let make = if token == mark("=") {
            Make::Assign
        } else if let Some(math) = compound(token) {
            Make::Compound(math)
        } else {
            return Ok(());
        };
        let target = *self.done.last().expect("the operand before the operator");
        self.target(target)?;
        if let (Node::Member { object, name }, Make::Assign) =
            (self.script.nodes[target as usize], make)
            && matches!(
                self.script.nodes[object as usize],
                Node::Identifier {
                    name: Name::THIS,
                    ..
                }
            )
        {
            let function = self.function() as usize;
            self.script.functions[function].this_names.insert(name);
        }
        self.lexer.advance()?;
        self.plan(&[Goal::Assignment { with_in }, Goal::Make(make)]);
        Ok(())
    }

    /// ECMAScript §8.6.4 Static Semantics: AssignmentTargetType.
    fn target(&self, at: At) -> Step {
        match self.script.nodes[at as usize] {
            Node::Identifier { name, .. } if name != Name::THIS => Ok(()),
            Node::Member { .. } | Node::Index { .. } => Ok(()),
            _ => self.error("Invalid left-hand side in assignment"),
        }
    }

    fn operand(&mut self) -> Step {
        let make = match self.lexer.token {
            Token::Mark(t) if t == mark("!") => Make::Unary(Unary::Not),
            Token::Mark(t) if t == mark("-") => Make::Unary(Unary::Negate),
            Token::Mark(t) if t == mark("+") => Make::Unary(Unary::Plus),
            Token::Mark(t) if t == mark("~") => Make::Unary(Unary::BitNot),
            Token::Mark(t) if t == mark("++") => Make::Update { by: 1 },
            Token::Mark(t) if t == mark("--") => Make::Update { by: -1 },
            Token::Word(word) if word == self.words.typeof_ => Make::Unary(Unary::TypeOf),
            Token::Word(word) if word == self.words.void => Make::Unary(Unary::Void),
            _ => {
                self.plan(&[Goal::Primary, Goal::Postfix { calls: true }]);
                return Ok(());
            }
        };
        self.lexer.advance()?;
        self.plan(&[Goal::Operand, Goal::Make(make)]);
        Ok(())
    }

    fn primary(&mut self) -> Step {
        let token = self.lexer.token;
        self.lexer.advance()?;
        let node = match token {
            Token::Number(v) => Node::Number(v),
            Token::Text(name) => Node::Text(name),
            Token::Mark(t) if t == mark("(") => {
                if self.accept(")")? {
                    if !self.is("=>") {
                        return self.error("Unexpected token");
                    }
                    self.done.push(0);
                } else {
                    self.plan(&[Goal::Expression { with_in: true }, Goal::Expect(mark(")"))]);
                }
                return Ok(());
            }
            Token::Mark(t) if t == mark("[") => {
                self.goals.push(Goal::Element {
                    start: self.done.len(),
                });
                return Ok(());
            }
            Token::Mark(t) if t == mark("{") => {
                self.goals.push(Goal::Property {
                    start: self.done.len(),
                });
                return Ok(());
            }
            Token::Word(word) => {
                let w = &self.words;
                if word == w.function {
                    let mut name = Name::EMPTY;
                    if let Token::Word(own) = self.lexer.token {
                        name = own;
                        self.lexer.advance()?;
                    }
                    self.begin_function(name, false)?;
                    if name != Name::EMPTY {
                        // §15.2.5 InstantiateOrdinaryFunctionExpression binds the name in a scope around the function,
                        // so a parameter of the same name hides it.
                        self.declare(name, Declared::Itself, 0);
                    }
                    return Ok(());
                } else if word == w.new {
                    self.plan(&[
                        Goal::Primary,
                        Goal::Postfix { calls: false },
                        Goal::NewArguments,
                    ]);
                    return Ok(());
                } else if word == w.this {
                    let at = self.identifier(Name::THIS);
                    self.done.push(at);
                    return Ok(());
                } else if word == w.null {
                    Node::Null
                } else if word == w.true_ || word == w.false_ {
                    Node::Boolean(word == w.true_)
                } else if w.unbuilt.contains(&word) {
                    return self.error("a construct that is not read yet");
                } else {
                    let at = self.identifier(word);
                    self.done.push(at);
                    return Ok(());
                }
            }
            _ => return self.error("Unexpected token"),
        };
        self.make(node);
        Ok(())
    }

    fn postfix(&mut self, calls: bool) -> Step {
        let Token::Mark(token) = self.lexer.token else {
            return Ok(());
        };
        let again = Goal::Postfix { calls };
        if token == mark(".") {
            self.lexer.advance()?;
            let Token::Word(name) = self.lexer.token else {
                return self.error("Unexpected token");
            };
            self.lexer.advance()?;
            let object = self.pop();
            self.make(Node::Member { object, name });
            self.goals.push(again);
        } else if token == mark("[") {
            self.lexer.advance()?;
            self.plan(&[
                Goal::Expression { with_in: true },
                Goal::Expect(mark("]")),
                Goal::Make(Make::Index),
                again,
            ]);
        } else if token == mark("(") && calls {
            self.lexer.advance()?;
            self.plan(&[
                Goal::Argument {
                    start: self.done.len(),
                    new: false,
                },
                again,
            ]);
        } else if (token == mark("++") || token == mark("--")) && !self.lexer.after_line && calls {
            let target = self.pop();
            self.target(target)?;
            self.lexer.advance()?;
            let by = if token == mark("++") { 1 } else { -1 };
            self.make(Node::Update {
                target,
                by,
                prefix: false,
            });
        }
        Ok(())
    }
}
