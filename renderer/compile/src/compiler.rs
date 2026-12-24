//! From a parsed script to code. It walks the nodes with a stack of tasks, as the parser reads the text with one of
//! goals. Every binding has a cell of the frame, unless a function inside its scope uses it: then it has one of an
//! environment, which the scope's entry makes.

use crate::lexer::{SyntaxError, Unit};
use crate::parser::{Entry, Parser};
use crate::tree::{
    At, Declared, FunctionKind, List, Logical, Meaning, Node, PropertyKind, Tree, Unary,
};
use renderer_base::{Text, Work};
use renderer_content::code::{Code, Compare, Handler, Literal, Math, Op, Reg, Site, cell};
use renderer_content::store::{Name, Store};
use renderer_heap::{FRAME, Value};
use std::collections::HashMap;
use std::sync::Arc;

/// A place in the code whose number is known once it is reached.
type Label = u32;

#[derive(Clone, Copy, Debug)]
enum Task {
    /// Evaluates the node into the cell.
    Value(At, Reg),
    /// Evaluates the node for its effects.
    Effect(At),
    /// Goes on at the label if the node is truthy (`when`) or falsy, and behind it otherwise.
    Test {
        at: At,
        when: bool,
        to: Label,
    },
    Statement(At),
    Statements(List, u32),
    Emit(Op),
    /// `Emit` of a jump whose `at` is a label.
    Jump(Op),
    Place(Label),
    /// Frees the cells from this one on.
    Free(usize),
    OpenScope(u32),
    CloseScope(u32),
    /// Writes the cell to the target, whose object and key lie in the cells given for them.
    Store {
        target: At,
        object: Reg,
        key: Reg,
        value: Reg,
    },
    /// Gives a binding its first value.
    Initialize {
        target: At,
        value: Reg,
    },
    EndLoop,
    /// A throw between the first two labels goes on at the third.
    Handle {
        from: Label,
        to: Label,
        at: Label,
        value: Reg,
    },
}

/// What a `break` or a `continue` names: a loop, a `switch` or a labelled statement.
struct Loop {
    jump: u32,
    leave: Label,
    /// The label of a loop's next turn.
    next: Label,
    /// Environments open where its body begins.
    environments: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Home {
    Cell(Reg),
    Environment(u8),
}

struct Compiler<'a> {
    store: &'a Store,
    script: &'a Tree,
    /// Beside each node, whether evaluating it can write a binding of the function it stands in.
    writes: &'a [bool],
    first_code: u32,
    /// Where each binding of the script lives, and how many cells the environment of each scope has.
    homes: Vec<Option<Home>>,
    sizes: Vec<u8>,
    function: u32,
    /// The cell each parameter's binding gets its value in.
    parameters: HashMap<u32, Reg>,
    ops: Vec<Op>,
    labels: Vec<u32>,
    jumps: Vec<usize>,
    constants: Vec<Value>,
    sites: Vec<Site>,
    literals: Vec<Literal>,
    handlers: Vec<Handler>,
    tasks: Vec<Task>,
    loops: Vec<Loop>,
    /// The first free cell, and the most there ever were in use.
    free: usize,
    most: usize,
    /// Environments of this function open now.
    environments: u32,
    /// The innermost scope open now, and the first free cell before each open one.
    scope: u32,
    marks: Vec<usize>,
    /// A cell that stays undefined.
    undefined: Reg,
    failed: Option<&'static str>,
}

fn parse<U: Unit>(store: &Store, source: Arc<Text>) -> Result<Tree, SyntaxError> {
    let mut parser = Parser::<U>::new(source, Entry::Script);
    while !parser.step(store, &mut Work::new(u32::MAX))? {}
    Ok(parser.into_tree())
}

/// Whether each node writes a binding, from those inside of it, which stand before it.
fn writes(tree: &Tree) -> Vec<bool> {
    let mut writes = Vec::with_capacity(tree.nodes.len());
    for node in &tree.nodes {
        let w = |at: At| writes[at as usize];
        let any = |list: List| tree.items(list).iter().any(|at| w(*at));
        writes.push(match *node {
            Node::Nothing
            | Node::Number(_)
            | Node::BigInt(_)
            | Node::Text(_)
            | Node::Undefined
            | Node::Null
            | Node::Boolean(_)
            | Node::Identifier { .. }
            | Node::ImportMeta
            | Node::Regexp(_)
            | Node::Piece { .. }
            | Node::Function(_)
            | Node::Super { .. } => false,
            Node::Group(a)
            | Node::Computed(a)
            | Node::Spread(a)
            | Node::Member { object: a, .. }
            | Node::PrivateMember { object: a, .. }
            | Node::Optional(a)
            | Node::Chain(a)
            | Node::Unary { a, .. } => w(a),
            Node::Property {
                key: a, value: b, ..
            }
            | Node::Index { object: a, key: b }
            | Node::Math { a, b, .. }
            | Node::Compare { a, b, .. }
            | Node::In { a, b }
            | Node::InstanceOf { a, b }
            | Node::Logical { a, b, .. } => w(a) || w(b),
            Node::Conditional { test, then, other } => w(test) || w(then) || w(other),
            Node::Call { callee, arguments } | Node::New { callee, arguments } => {
                w(callee) || any(arguments)
            }
            Node::Object(list) | Node::Array(list) | Node::Template(list) | Node::Comma(list) => {
                any(list)
            }
            _ => true,
        });
    }
    writes
}

/// Compiles a script and puts its functions into the store. Returns the number of its top level.
pub fn compile(store: &Store, source: &str) -> Result<u32, SyntaxError> {
    let source = Arc::new(Text::from(source));
    let script = match &*source {
        Text::Latin1(_) => parse::<u8>(store, source)?,
        Text::Units(_) => parse::<u16>(store, source)?,
    };
    let writes = writes(&script);
    let first_code = store.code_numbers(script.functions.len() as u32);
    let mut sizes = vec![0; script.scopes.len()];
    let mut homes = vec![None; script.bindings.len()];
    for (i, binding) in script.bindings.iter().enumerate() {
        // The script's own declarations are seen by every function of it and by other scripts, so they live in its
        // environment whoever uses them.
        if binding.captured || (binding.scope == 0 && binding.declared != Declared::This) {
            let size: &mut u8 = &mut sizes[binding.scope as usize];
            if *size as usize == ENVIRONMENT {
                return Err(SyntaxError::new(
                    binding.ready as usize,
                    "a scope with more bindings used by inner functions than one environment holds: split it",
                ));
            }
            homes[i] = Some(Home::Environment(*size));
            *size += 1;
        }
    }
    for function in 0..script.functions.len() as u32 {
        let mut compiler = Compiler {
            store,
            script: &script,
            writes: &writes,
            first_code,
            homes: homes.clone(),
            sizes: sizes.clone(),
            function,
            parameters: HashMap::new(),
            ops: Vec::new(),
            labels: Vec::new(),
            jumps: Vec::new(),
            constants: Vec::new(),
            sites: Vec::new(),
            literals: Vec::new(),
            handlers: Vec::new(),
            tasks: Vec::new(),
            loops: Vec::new(),
            free: cell::FIRST as usize,
            most: cell::FIRST as usize,
            environments: 0,
            scope: script.functions[function as usize].scope,
            marks: Vec::new(),
            undefined: 0,
            failed: None,
        };
        let code = compiler
            .run()
            .map_err(|reason| SyntaxError::new(0, reason))?;
        store.put_code(first_code + function, code);
    }
    Ok(first_code)
}

// What the compiler does not have yet, where more than one place finds it.
const ASKED: &str = "a name in a `with` or beside a sloppy direct eval is not compiled yet";
const CHAINS: &str = "optional chains and `super` are not compiled yet";
const CLASSES: &str = "classes are not compiled yet";
const PATTERNS: &str = "patterns are not compiled yet: the iteration protocol's instructions";
const SPREAD: &str = "spread elements, properties and arguments are not compiled yet";

/// Cells an environment can have beside its head and its outer one.
const ENVIRONMENT: usize = 30;

impl Compiler<'_> {
    fn run(&mut self) -> Result<Code, &'static str> {
        let function = &self.script.functions[self.function as usize];
        if function.is_async || function.generator {
            return Err(
                "async functions and generators are not compiled yet: a call that rests in the middle",
            );
        }
        if !function.simple {
            return Err(
                "parameters that are no names are not compiled yet: defaults, patterns and a rest",
            );
        }
        if matches!(
            function.kind,
            FunctionKind::Fields
                | FunctionKind::Statics
                | FunctionKind::Constructor
                | FunctionKind::Derived
        ) {
            return Err(CLASSES);
        }
        let parameters = u8::try_from(function.parameters.count)
            .map_err(|_| "a function with more than 255 parameters")?;
        for i in 0..function.parameters.count {
            let name = self.items(function.parameters)[i as usize];
            let binding = self.binding(name).expect("a parameter is bound");
            let at = self.take();
            // The last of several with one name has it.
            self.parameters.insert(binding, at);
        }
        for &binding in &self.script.scopes[function.scope as usize].bindings {
            let cell = match self.script.bindings[binding as usize].declared {
                Declared::This => cell::THIS,
                Declared::Itself => cell::FUNCTION,
                _ => match self.parameters.get(&binding) {
                    Some(at) => *at,
                    None => continue,
                },
            };
            self.homes[binding as usize].get_or_insert(Home::Cell(cell));
        }
        if self.function == 0 {
            for global in &self.script.globals {
                let site = self.site(global.name);
                self.ops.push(Op::DeclareGlobal { site });
            }
        }
        self.undefined = self.take();
        let body = match self.node(function.body) {
            Node::Block { list, .. } => Task::Statements(list, 0),
            _ => Task::Statement(function.body),
        };
        self.plan(&[
            Task::OpenScope(function.scope),
            body,
            Task::Emit(Op::Return { a: self.undefined }),
        ]);
        while let Some(task) = self.tasks.pop() {
            self.reach(task);
            if let Some(reason) = self.failed {
                return Err(reason);
            }
        }
        for &i in &self.jumps {
            let label = |at: &mut u32| *at = self.labels[*at as usize];
            match &mut self.ops[i] {
                Op::Jump { at }
                | Op::JumpTrue { at, .. }
                | Op::JumpFalse { at, .. }
                | Op::JumpLess { at, .. }
                | Op::JumpNotLess { at, .. }
                | Op::JumpStrictEqual { at, .. }
                | Op::JumpNotStrictEqual { at, .. }
                | Op::JumpNullish { at, .. }
                | Op::JumpIf { at, .. }
                | Op::JumpUnless { at, .. } => label(at),
                op => unreachable!("{op:?} is no jump"),
            }
        }
        for handler in &mut self.handlers {
            for at in [&mut handler.from, &mut handler.to, &mut handler.at] {
                *at = self.labels[*at as usize];
            }
        }
        let first_site = self.store.sites(self.sites.len() as u32);
        Ok(Code {
            name: function.name,
            ops: std::mem::take(&mut self.ops).into(),
            constants: std::mem::take(&mut self.constants).into(),
            sites: std::mem::take(&mut self.sites).into(),
            first_site,
            literals: std::mem::take(&mut self.literals).into(),
            handlers: std::mem::take(&mut self.handlers).into(),
            frame: self.most as u16,
            parameters,
            this_room: function.this_names.len().min(24) as u8,
            arrow: function.kind == FunctionKind::Arrow,
        })
    }

    fn plan(&mut self, tasks: &[Task]) {
        self.tasks.extend(tasks.iter().rev());
    }

    fn fail(&mut self, reason: &'static str) {
        self.failed.get_or_insert(reason);
    }

    fn take(&mut self) -> Reg {
        let at = self.free;
        self.free += 1;
        self.most = self.most.max(self.free);
        if self.free > FRAME {
            self.fail("a function that needs more than 256 cells: its bindings past them go into an environment");
            return 0;
        }
        at as Reg
    }

    fn label(&mut self) -> Label {
        self.labels.push(u32::MAX);
        self.labels.len() as Label - 1
    }

    fn site(&mut self, name: Name) -> u32 {
        self.sites.push(Site { name });
        self.sites.len() as u32 - 1
    }

    fn constant(&mut self, value: Value) -> u32 {
        let known = self
            .constants
            .iter()
            .rev()
            .take(16)
            .position(|v| *v == value);
        if let Some(i) = known {
            return (self.constants.len() - 1 - i) as u32;
        }
        self.constants.push(value);
        self.constants.len() as u32 - 1
    }

    /// The node, without the parentheses around it.
    fn node(&self, at: At) -> Node {
        self.script.node(self.script.bare(at))
    }

    /// The binding an identifier names, if the text says which.
    fn binding(&self, at: At) -> Option<u32> {
        match self.node(at) {
            Node::Identifier {
                meaning: Meaning::Binding(binding),
                ..
            } => Some(binding),
            _ => None,
        }
    }

    fn items(&self, list: List) -> &[At] {
        &self.script.lists[list.first as usize..][..list.count as usize]
    }

    /// The cell a node's value already lies in: a binding of the frame that has its value.
    fn cell_of(&self, at: At) -> Option<Reg> {
        let binding = self.binding(at)?;
        if self.script.bindings[binding as usize].early {
            return None;
        }
        match self.homes[binding as usize] {
            Some(Home::Cell(at)) => Some(at),
            _ => None,
        }
    }

    /// A cell for the value of `at` while `then` is evaluated: the binding's own if that cannot be written meanwhile, or
    /// a new one the first task fills.
    fn operand(&mut self, at: At, then: &[At], tasks: &mut Vec<Task>) -> Reg {
        let written = then.iter().any(|at| self.writes[*at as usize]);
        if let (Some(cell), false) = (self.cell_of(at), written) {
            return cell;
        }
        let cell = self.take();
        tasks.push(Task::Value(at, cell));
        cell
    }

    /// Whether evaluating the node writes its cell once and last, so that the cell may be one the node reads.
    fn writes_last(&self, at: At) -> bool {
        !matches!(
            self.node(at),
            Node::Logical { .. }
                | Node::Conditional { .. }
                | Node::Array(_)
                | Node::Update { .. }
                | Node::Assign { .. }
                | Node::Compound { .. }
                | Node::Comma(_)
        )
    }

    /// How many environments lie between the running code and the one of `scope`.
    fn up(&mut self, scope: u32) -> u8 {
        let mut up = 0;
        let mut at = self.scope;
        while at != scope {
            up += usize::from(self.sizes[at as usize] != 0);
            at = self.script.scopes[at as usize]
                .outer
                .expect("a binding is used inside its scope");
        }
        u8::try_from(up).unwrap_or_else(|_| {
            self.fail("a binding more than 255 environments away: the walk up needs a second step");
            0
        })
    }

    fn reach(&mut self, task: Task) {
        match task {
            Task::Value(at, to) => self.value(at, to),
            Task::Effect(at) => self.effect(at),
            Task::Test { at, when, to } => self.test(at, when, to),
            Task::Statement(at) => self.statement(at),
            Task::Statements(list, i) => {
                if i < list.count {
                    let at = self.items(list)[i as usize];
                    self.plan(&[
                        Task::Statement(at),
                        Task::Free(self.free),
                        Task::Statements(list, i + 1),
                    ]);
                }
            }
            Task::Emit(op) => self.ops.push(op),
            Task::Jump(op) => {
                self.jumps.push(self.ops.len());
                self.ops.push(op);
            }
            Task::Place(label) => self.labels[label as usize] = self.ops.len() as u32,
            Task::Free(to) => self.free = to,
            Task::OpenScope(scope) => self.open(scope),
            Task::CloseScope(scope) => {
                if self.sizes[scope as usize] != 0 {
                    self.environments -= 1;
                    self.ops.push(Op::PopEnvironment);
                }
                self.scope = self.script.scopes[scope as usize]
                    .outer
                    .expect("an inner scope closes");
                self.free = self.marks.pop().expect("a scope closes that was opened");
            }
            Task::Store {
                target,
                object,
                key,
                value,
            } => self.store_to(target, object, key, value),
            Task::Initialize { target, value } => self.initialize(target, value),
            Task::EndLoop => {
                self.loops.pop();
            }
            Task::Handle {
                from,
                to,
                at,
                value,
            } => self.handlers.push(Handler {
                from,
                to,
                at,
                value,
            }),
        }
    }

    /// Enters a scope: its environment, cells for its other bindings, and the functions declared in it (ECMAScript
    /// §10.2.11 FunctionDeclarationInstantiation and §14.2.3 BlockDeclarationInstantiation).
    fn open(&mut self, scope: u32) {
        self.marks.push(self.free);
        self.scope = scope;
        let script = self.script;
        let of = &script.scopes[scope as usize];
        let size = self.sizes[scope as usize];
        if size != 0 {
            self.environments += 1;
            self.ops.push(Op::PushEnvironment { cells: size });
        }
        for &i in &of.bindings {
            let binding = &script.bindings[i as usize];
            let value = match binding.declared {
                Declared::Parameter => self.parameters.get(&i).copied().unwrap_or(self.undefined),
                Declared::This => cell::THIS,
                Declared::Itself => cell::FUNCTION,
                _ => self.undefined,
            };
            let lexical = binding.declared.is_late();
            if !lexical
                && !matches!(
                    binding.declared,
                    Declared::Parameter
                        | Declared::Var
                        | Declared::Function
                        | Declared::BlockFunction
                        | Declared::Caught
                        | Declared::This
                        | Declared::Itself
                )
            {
                return self.fail(
                    "`arguments`, `new.target`, `super` and imports are not compiled yet: what a call is given beside its cells",
                );
            }
            match self.homes[i as usize] {
                Some(Home::Environment(index)) if !lexical => self.ops.push(Op::InitCell {
                    value,
                    up: 0,
                    index,
                }),
                Some(_) => {}
                None => {
                    let to = self.take();
                    self.homes[i as usize] = Some(Home::Cell(to));
                    if lexical && binding.early {
                        self.emit_constant(to, Value::HOLE);
                    }
                }
            }
        }
        if !of.functions.is_empty() {
            let free = self.free;
            let spare = self.take();
            self.free = free;
            for &(target, function) in of.functions.iter().rev() {
                let value = self.cell_of(target).unwrap_or(spare);
                self.plan(&[
                    Task::Value(function, value),
                    Task::Initialize { target, value },
                ]);
            }
        }
    }

    fn statement(&mut self, at: At) {
        match self.node(at) {
            Node::Nothing => {}
            Node::Expression(at) => self.plan(&[Task::Effect(at)]),
            Node::Statements(list) => self.plan(&[Task::Statements(list, 0)]),
            Node::Block { scope, list } => {
                self.plan(&[
                    Task::OpenScope(scope),
                    Task::Statements(list, 0),
                    Task::CloseScope(scope),
                ]);
            }
            Node::Declare { value: 0, .. } | Node::Debugger => {}
            Node::Declare { target, value } => {
                if let (Some(Home::Cell(to)), true) = (self.home(target), self.writes_last(value)) {
                    self.plan(&[Task::Value(value, to)]);
                } else {
                    let to = self.take();
                    self.plan(&[
                        Task::Value(value, to),
                        Task::Initialize { target, value: to },
                    ]);
                }
            }
            Node::If { test, then, other } => {
                let (not, end) = (self.label(), self.label());
                let mut tasks = vec![
                    Task::Test {
                        at: test,
                        when: false,
                        to: not,
                    },
                    Task::Free(self.free),
                    Task::Statement(then),
                ];
                if other != 0 {
                    tasks.extend([
                        Task::Jump(Op::Jump { at: end }),
                        Task::Place(not),
                        Task::Statement(other),
                    ]);
                    tasks.push(Task::Place(end));
                } else {
                    tasks.push(Task::Place(not));
                }
                self.plan(&tasks);
            }
            Node::While { test, body, jump } => {
                let tasks = self.turns(jump, Some(test), test, 0, body, None);
                self.plan(&tasks);
            }
            Node::DoWhile { body, test, jump } => {
                let tasks = self.turns(jump, None, test, 0, body, None);
                self.plan(&tasks);
            }
            Node::For { scope, parts, jump } => {
                let list = List {
                    first: parts,
                    count: 4,
                };
                let &[init, test, update, body] = self.items(list) else {
                    unreachable!("a for statement has four parts");
                };
                let turns = self.turns(jump, Some(test), test, update, body, Some(scope));
                self.plan(&[Task::CloseScope(scope)]);
                self.plan(&turns);
                self.plan(&[Task::OpenScope(scope), Task::Statement(init)]);
            }
            Node::Return(value) => {
                if value == 0 {
                    self.ops.push(Op::Return { a: self.undefined });
                } else if let Some(a) = self.cell_of(value) {
                    self.ops.push(Op::Return { a });
                } else {
                    let a = self.take();
                    self.plan(&[Task::Value(value, a), Task::Emit(Op::Return { a })]);
                }
            }
            Node::Throw(value) => {
                let a = self.take();
                self.plan(&[Task::Value(value, a), Task::Emit(Op::Throw { a })]);
            }
            node @ (Node::Break(jump) | Node::Continue(jump)) => {
                let inner = self.loops.iter().rfind(|l| l.jump == jump);
                let inner = inner.expect("a jump names what it stands in");
                let at = if matches!(node, Node::Break(_)) {
                    inner.leave
                } else {
                    inner.next
                };
                for _ in inner.environments..self.environments {
                    self.ops.push(Op::PopEnvironment);
                }
                self.plan(&[Task::Jump(Op::Jump { at })]);
            }
            Node::Try {
                body,
                handler,
                finalizer,
            } => {
                let (
                    Node::Catch {
                        scope,
                        target,
                        body: caught,
                    },
                    0,
                ) = (self.node(handler), finalizer)
                else {
                    return self.fail("`finally` is not compiled yet: its block runs with a completion to go on with");
                };
                let [from, to, at, end] = [(); 4].map(|()| self.label());
                let (saved, value) = (self.take(), self.take());
                let bind = if target == 0 {
                    Task::Free(self.free)
                } else {
                    Task::Initialize { target, value }
                };
                self.plan(&[
                    Task::Emit(Op::Move {
                        to: saved,
                        from: cell::ENVIRONMENT,
                    }),
                    Task::Place(from),
                    Task::Statement(body),
                    Task::Place(to),
                    Task::Handle {
                        from,
                        to,
                        at,
                        value,
                    },
                    Task::Jump(Op::Jump { at: end }),
                    Task::Place(at),
                    Task::Emit(Op::Move {
                        to: cell::ENVIRONMENT,
                        from: saved,
                    }),
                    Task::OpenScope(scope),
                    bind,
                    Task::Statement(caught),
                    Task::CloseScope(scope),
                    Task::Place(end),
                ]);
            }
            Node::Labelled { body, jump } => {
                let leave = self.enter(jump);
                self.plan(&[Task::Statement(body), Task::Place(leave), Task::EndLoop]);
            }
            Node::Switch {
                subject,
                cases,
                jump,
            } => self.switch(subject, cases, jump),
            Node::Hoist(hoist) => {
                let hoist = self.script.hoists[hoist as usize];
                if hoist.to != 0 {
                    let value = self.take();
                    self.plan(&[
                        Task::Value(hoist.from, value),
                        Task::Initialize {
                            target: hoist.to,
                            value,
                        },
                    ]);
                }
            }
            Node::Using { .. } => {
                self.fail("`using` is not compiled yet: disposal where a scope ends")
            }
            Node::With { .. } => {
                self.fail("`with` is not compiled yet: names that are asked of an object first");
            }
            Node::ForIn { .. } | Node::ForOf { .. } | Node::ForAwait { .. } => {
                self.fail(
                    "for-in and for-of are not compiled yet: the iteration protocol's instructions",
                );
            }
            node => unreachable!("{node:?} is no statement"),
        }
    }

    /// Lets a `break` that names `jump` leave what is compiled next.
    fn enter(&mut self, jump: u32) -> Label {
        let leave = self.label();
        self.loops.push(Loop {
            jump,
            leave,
            next: leave,
            environments: self.environments,
        });
        leave
    }

    /// ECMAScript §14.12.2 Runtime Semantics: CaseBlockEvaluation: the tests in their order, then the bodies in theirs.
    fn switch(&mut self, subject: At, cases: At, jump: u32) {
        let Node::Block { scope, list } = self.node(cases) else {
            unreachable!("the cases are a block");
        };
        let leave = self.enter(jump);
        let (a, b) = (self.take(), self.take());
        let mut tasks = vec![Task::Value(subject, a), Task::OpenScope(scope)];
        let mut bodies = Vec::new();
        let mut otherwise = leave;
        // The scope is left on one way, and a `break` that leaves it pops its environment itself.
        let end = self.label();
        for i in 0..list.count {
            let Node::Case { test, body } = self.node(self.items(list)[i as usize]) else {
                unreachable!("a block of cases");
            };
            let at = self.label();
            if test == 0 {
                otherwise = at;
            } else {
                let op = Op::JumpStrictEqual { a, b, at };
                tasks.extend([Task::Value(test, b), Task::Jump(op)]);
            }
            bodies.extend([Task::Place(at), Task::Statement(body)]);
        }
        if otherwise == leave {
            otherwise = end;
        }
        tasks.push(Task::Jump(Op::Jump { at: otherwise }));
        tasks.append(&mut bodies);
        tasks.extend([
            Task::Place(end),
            Task::CloseScope(scope),
            Task::Place(leave),
            Task::EndLoop,
        ]);
        self.plan(&tasks);
    }

    /// The tasks of a loop, whose test stands behind its body, and before it too where `first` asks it. `iteration` is
    /// the scope of a `for`, whose bindings each turn has its own of.
    fn turns(
        &mut self,
        jump: u32,
        first: Option<At>,
        test: At,
        update: At,
        body: At,
        iteration: Option<u32>,
    ) -> Vec<Task> {
        let [top, next, leave] = [(); 3].map(|()| self.label());
        let copied = iteration.is_some_and(|scope| self.sizes[scope as usize] != 0);
        let mut tasks = Vec::new();
        if let Some(at) = first.filter(|at| *at != 0) {
            tasks.push(Task::Test {
                at,
                when: false,
                to: leave,
            });
        }
        if copied {
            tasks.push(Task::Emit(Op::CopyEnvironment));
        }
        tasks.extend([Task::Place(top), Task::Statement(body), Task::Place(next)]);
        if copied {
            tasks.push(Task::Emit(Op::CopyEnvironment));
        }
        if update != 0 {
            tasks.push(Task::Effect(update));
        }
        tasks.push(if test == 0 {
            Task::Jump(Op::Jump { at: top })
        } else {
            Task::Test {
                at: test,
                when: true,
                to: top,
            }
        });
        tasks.extend([Task::Place(leave), Task::EndLoop]);
        self.loops.push(Loop {
            jump,
            leave,
            next,
            environments: self.environments + u32::from(copied),
        });
        tasks
    }

    fn home(&self, target: At) -> Option<Home> {
        self.homes[self.binding(target)? as usize]
    }

    fn initialize(&mut self, target: At, value: Reg) {
        let Node::Identifier { name, meaning } = self.node(target) else {
            return self.fail(PATTERNS);
        };
        match self.home(target) {
            Some(Home::Cell(to)) if to == value => {}
            Some(Home::Cell(to)) => self.ops.push(Op::Move { to, from: value }),
            Some(Home::Environment(index)) => {
                let binding = self.binding(target).expect("it has a home");
                let up = self.up(self.script.bindings[binding as usize].scope);
                self.ops.push(Op::InitCell { value, up, index });
            }
            None => {
                if meaning != Meaning::Free {
                    return self.fail(ASKED);
                }
                let site = self.site(name);
                self.ops.push(Op::SetGlobal { value, site });
            }
        }
    }

    fn store_to(&mut self, target: At, object: Reg, key: Reg, value: Reg) {
        match self.node(target) {
            Node::Member { name, .. } => {
                let site = self.site(name);
                self.ops.push(Op::SetProperty {
                    object,
                    value,
                    site,
                });
            }
            Node::Index { .. } => self.ops.push(Op::SetItem { object, key, value }),
            Node::Identifier { name, .. } => {
                if let Some(binding) = self.binding(target) {
                    let bound = &self.script.bindings[binding as usize];
                    match (bound.declared, self.home(target)) {
                        (Declared::Const | Declared::Using | Declared::AwaitUsing, _) => {
                            return self.ops.push(Op::ConstantAssigned);
                        }
                        // §10.2.11: the name of a function expression is immutable, and sloppy code writes it in vain.
                        (Declared::Itself, _) => return,
                        (_, Some(Home::Environment(index))) => {
                            let up = self.up(bound.scope);
                            return self.ops.push(Op::SetCell { value, up, index });
                        }
                        (_, Some(Home::Cell(a))) if bound.early => {
                            let name = self.constant(Value::name(name.0));
                            self.ops.push(Op::Initialized { a, name });
                        }
                        _ => {}
                    }
                }
                self.initialize(target, value);
            }
            Node::ArrayPattern(_) | Node::ObjectPattern(_) => self.fail(PATTERNS),
            _ => self
                .fail("an assignment to a private member, `super` or a call is not compiled yet"),
        }
    }

    fn effect(&mut self, at: At) {
        match self.node(at) {
            Node::Assign { target, value } => self.assign(target, value, None),
            Node::Update { target, by, .. } if self.plain_cell(target).is_some() => {
                let a = self.plain_cell(target).expect("just asked");
                self.ops.push(Op::SubInt {
                    to: a,
                    a,
                    value: -i32::from(by),
                });
            }
            Node::Logical { logical, a, b } if logical != Logical::Nullish => {
                let end = self.label();
                self.plan(&[
                    Task::Test {
                        at: a,
                        when: logical == Logical::Or,
                        to: end,
                    },
                    Task::Effect(b),
                    Task::Place(end),
                ]);
            }
            Node::Comma(list) => {
                let tasks: Vec<Task> = self.items(list).iter().map(|a| Task::Effect(*a)).collect();
                self.plan(&tasks);
            }
            _ => {
                let free = self.free;
                let to = self.take();
                self.plan(&[Task::Value(at, to), Task::Free(free)]);
            }
        }
    }

    /// The cell of a binding that an assignment writes without asking anything.
    fn plain_cell(&self, target: At) -> Option<Reg> {
        let binding = self.binding(target)?;
        if matches!(
            self.script.bindings[binding as usize].declared,
            Declared::Const | Declared::Itself
        ) {
            return None;
        }
        self.cell_of(target)
    }

    /// ECMAScript §13.15.2 Runtime Semantics: Evaluation of `target = value`, whose result goes to `to` if it is asked for.
    fn assign(&mut self, target: At, value: At, to: Option<Reg>) {
        let free = self.free;
        let mut tasks = Vec::new();
        if let (Some(home), true) = (self.plain_cell(target), self.writes_last(value)) {
            tasks.push(Task::Value(value, home));
            if let Some(to) = to.filter(|to| *to != home) {
                tasks.push(Task::Emit(Op::Move { to, from: home }));
            }
            return self.plan(&tasks);
        }
        let (object, key) = self.place(target, &[value], &mut tasks);
        let from = match (self.cell_of(value), to) {
            (Some(cell), _) => cell,
            (None, Some(to)) => {
                tasks.push(Task::Value(value, to));
                to
            }
            (None, None) => {
                let cell = self.take();
                tasks.push(Task::Value(value, cell));
                cell
            }
        };
        tasks.push(Task::Store {
            target,
            object,
            key,
            value: from,
        });
        if let Some(to) = to.filter(|to| *to != from) {
            tasks.push(Task::Emit(Op::Move { to, from }));
        }
        tasks.push(Task::Free(free));
        self.plan(&tasks);
    }

    /// Evaluates the object and the key of a target into cells that stay while `then` is evaluated.
    fn place(&mut self, target: At, then: &[At], tasks: &mut Vec<Task>) -> (Reg, Reg) {
        match self.node(target) {
            Node::Member { object, .. } => (self.operand(object, then, tasks), 0),
            Node::Index { object, key } => {
                let object = self.operand(object, &[&[key], then].concat(), tasks);
                (object, self.operand(key, then, tasks))
            }
            _ => (0, 0),
        }
    }

    fn load(&mut self, target: At, object: Reg, key: Reg, to: Reg) -> Task {
        match self.node(target) {
            Node::Member { name, .. } => {
                let site = self.site(name);
                Task::Emit(Op::GetProperty { to, object, site })
            }
            Node::Index { .. } => Task::Emit(Op::GetItem { to, object, key }),
            _ => Task::Value(target, to),
        }
    }

    fn identifier(&mut self, at: At, name: Name, meaning: Meaning, to: Reg) {
        if matches!(meaning, Meaning::AskedFree | Meaning::AskedBinding(_)) {
            return self.fail(ASKED);
        }
        let Meaning::Binding(binding) = meaning else {
            if name == Name::UNDEFINED {
                return self.emit_constant(to, Value::UNDEFINED);
            }
            let site = self.site(name);
            return self.ops.push(Op::GetGlobal { to, site });
        };
        let bound = &self.script.bindings[binding as usize];
        match self.home(at) {
            Some(Home::Cell(from)) => {
                if bound.early {
                    let name = self.constant(Value::name(name.0));
                    self.ops.push(Op::Initialized { a: from, name });
                }
                if to != from {
                    self.ops.push(Op::Move { to, from });
                }
            }
            Some(Home::Environment(index)) => {
                let up = self.up(bound.scope);
                self.ops.push(Op::GetCell { to, up, index });
            }
            None => unreachable!("a binding is used inside its open scope"),
        }
    }

    fn value(&mut self, at: At, to: Reg) {
        let free = self.free;
        let mut tasks = Vec::new();
        match self.node(at) {
            Node::Number(v) => match Value::number(v).as_int() {
                Some(value) => self.ops.push(Op::Int { to, value }),
                None => self.emit_constant(to, Value::double(v)),
            },
            Node::Text(name) => self.emit_constant(to, Value::name(name.0)),
            Node::Undefined | Node::Nothing => self.emit_constant(to, Value::UNDEFINED),
            Node::Null => self.emit_constant(to, Value::NULL),
            Node::Boolean(v) => self.emit_constant(to, Value::boolean(v)),
            Node::Identifier { name, meaning } => self.identifier(at, name, meaning, to),
            Node::Function(function) => self.ops.push(Op::Closure {
                to,
                function: self.first_code + function,
            }),
            Node::Member { object, .. } | Node::Index { object, .. } if self.is_special(object) => {
                return self.fail(CHAINS);
            }
            Node::Member { object, name } => {
                let object = self.operand(object, &[], &mut tasks);
                let site = self.site(name);
                tasks.push(Task::Emit(Op::GetProperty { to, object, site }));
            }
            Node::Index { object, key } => {
                let object = self.operand(object, &[key], &mut tasks);
                let key = self.operand(key, &[], &mut tasks);
                tasks.push(Task::Emit(Op::GetItem { to, object, key }));
            }
            Node::Math { math, a, b } => {
                let a = self.operand(a, &[b], &mut tasks);
                let op = if let Some(value) = self.int(b) {
                    match math {
                        Math::Add => Op::AddInt { to, a, value },
                        Math::Sub => Op::SubInt { to, a, value },
                        math => Op::MathInt { math, to, a, value },
                    }
                } else {
                    let b = self.operand(b, &[], &mut tasks);
                    operation(math, to, a, b)
                };
                tasks.push(Task::Emit(op));
            }
            Node::Compare { compare, a, b } => {
                let a = self.operand(a, &[b], &mut tasks);
                let b = self.operand(b, &[], &mut tasks);
                tasks.push(Task::Emit(Op::Compare { compare, to, a, b }));
            }
            Node::Unary { unary, a } => {
                if let (
                    Unary::TypeOf,
                    Node::Identifier {
                        name,
                        meaning: Meaning::Free,
                    },
                ) = (unary, self.node(a))
                {
                    let site = self.site(name);
                    self.ops.push(Op::GetGlobalOrUndefined { to, site });
                    return self.ops.push(Op::TypeOf { to, a: to });
                }
                let a = self.operand(a, &[], &mut tasks);
                tasks.push(match unary {
                    Unary::Not => Task::Emit(Op::Not { to, a }),
                    Unary::Negate => Task::Emit(Op::Negate { to, a }),
                    Unary::Plus => Task::Emit(Op::ToNumber { to, a }),
                    Unary::BitNot => Task::Emit(Op::BitNot { to, a }),
                    Unary::TypeOf => Task::Emit(Op::TypeOf { to, a }),
                    Unary::Void => Task::Value(0, to),
                    Unary::Delete => {
                        return self.fail("`delete` is not compiled yet: its instruction");
                    }
                });
            }
            Node::Logical { logical, a, b } => {
                let (right, end) = (self.label(), self.label());
                tasks.push(Task::Value(a, to));
                match logical {
                    Logical::And => tasks.push(Task::Jump(Op::JumpFalse { a: to, at: end })),
                    Logical::Or => tasks.push(Task::Jump(Op::JumpTrue { a: to, at: end })),
                    Logical::Nullish => tasks.extend([
                        Task::Jump(Op::JumpNullish { a: to, at: right }),
                        Task::Jump(Op::Jump { at: end }),
                    ]),
                }
                tasks.extend([Task::Place(right), Task::Value(b, to), Task::Place(end)]);
            }
            Node::Conditional { test, then, other } => {
                let (not, end) = (self.label(), self.label());
                tasks.extend([
                    Task::Test {
                        at: test,
                        when: false,
                        to: not,
                    },
                    Task::Value(then, to),
                    Task::Jump(Op::Jump { at: end }),
                    Task::Place(not),
                    Task::Value(other, to),
                    Task::Place(end),
                ]);
            }
            Node::Comma(list) => {
                let (last, before) = self.items(list).split_last().expect("two or more");
                tasks.extend(before.iter().map(|a| Task::Effect(*a)));
                tasks.push(Task::Value(*last, to));
            }
            Node::Assign { target, value } => return self.assign(target, value, Some(to)),
            Node::Compound {
                math,
                target,
                value,
            } => {
                let (object, key) = self.place(target, &[value], &mut tasks);
                let a = self.take();
                let load = self.load(target, object, key, a);
                tasks.push(load);
                let b = self.operand(value, &[], &mut tasks);
                tasks.extend([
                    Task::Emit(operation(math, a, a, b)),
                    Task::Store {
                        target,
                        object,
                        key,
                        value: a,
                    },
                    Task::Emit(Op::Move { to, from: a }),
                ]);
            }
            Node::Update { target, by, prefix } => {
                let (object, key) = self.place(target, &[], &mut tasks);
                let (old, new) = (self.take(), self.take());
                let load = self.load(target, object, key, old);
                tasks.extend([
                    load,
                    Task::Emit(Op::ToNumber { to: old, a: old }),
                    Task::Emit(Op::SubInt {
                        to: new,
                        a: old,
                        value: -i32::from(by),
                    }),
                    Task::Store {
                        target,
                        object,
                        key,
                        value: new,
                    },
                    Task::Emit(Op::Move {
                        to,
                        from: if prefix { new } else { old },
                    }),
                ]);
            }
            Node::Call { callee, arguments } => {
                let from = self.take();
                let this = self.take();
                match self.node(callee) {
                    Node::Member { object, .. } | Node::Index { object, .. }
                        if self.is_special(object) =>
                    {
                        return self.fail(CHAINS);
                    }
                    Node::Member { object, name } => {
                        let site = self.site(name);
                        tasks.extend([
                            Task::Value(object, this),
                            Task::Emit(Op::GetProperty {
                                to: from,
                                object: this,
                                site,
                            }),
                        ]);
                    }
                    Node::Index { object, key } => {
                        tasks.push(Task::Value(object, this));
                        let key = self.operand(key, &[], &mut tasks);
                        tasks.push(Task::Emit(Op::GetItem {
                            to: from,
                            object: this,
                            key,
                        }));
                        // The arguments follow `this`, over the key's cell, which has been read by then.
                        self.free = this as usize + 1;
                    }
                    _ => tasks.extend([Task::Value(callee, from), Task::Value(0, this)]),
                }
                let count = self.arguments(arguments, &mut tasks);
                tasks.push(Task::Emit(Op::Call { to, from, count }));
            }
            Node::New { callee, arguments } => {
                let from = self.take();
                self.take();
                tasks.push(Task::Value(callee, from));
                let count = self.arguments(arguments, &mut tasks);
                tasks.push(Task::Emit(Op::New { to, from, count }));
            }
            Node::Object(list) => {
                let mut names = Vec::new();
                let from = self.free as Reg;
                for i in 0..list.count {
                    let Node::Property { key, value, kind } =
                        self.node(self.items(list)[i as usize])
                    else {
                        return self.fail(SPREAD);
                    };
                    let accessor = matches!(kind, PropertyKind::Getter | PropertyKind::Setter);
                    let (Node::Text(name), false) = (self.node(key), accessor) else {
                        return self.fail(
                            "an object literal with an accessor or a key that is no name is not compiled yet",
                        );
                    };
                    if names.contains(&name) || name == Name::PROTO || i == 100 {
                        return self.fail(
                            "an object literal with a key twice, `__proto__` or more than 100 keys",
                        );
                    }
                    names.push(name);
                    let cell = self.take();
                    tasks.push(Task::Value(value, cell));
                }
                let site = self.site(Name::EMPTY);
                self.literals.push(Literal {
                    names: names.into(),
                    site,
                });
                let literal = self.literals.len() as u32 - 1;
                tasks.push(Task::Emit(Op::Object { to, from, literal }));
            }
            Node::Array(list) => {
                let array = self.take();
                let from = self.free as Reg;
                let first = list.count.min(16);
                for i in 0..first {
                    let cell = self.take();
                    let item = self.element(list, i, cell);
                    tasks.push(item);
                }
                tasks.push(Task::Emit(Op::Array {
                    to: array,
                    from,
                    count: first as u8,
                }));
                for i in first..list.count {
                    let item = self.element(list, i, from);
                    tasks.extend([item, Task::Emit(Op::Push { array, value: from })]);
                }
                tasks.push(Task::Emit(Op::Move { to, from: array }));
            }
            Node::Spread(_) => return self.fail(SPREAD),
            Node::Class(_) => return self.fail(CLASSES),
            Node::Eval(_) => {
                return self.fail("a direct eval is not compiled yet: its text's names");
            }
            Node::BigInt(_) => {
                return self.fail("BigInt literals are not compiled yet: their values");
            }
            Node::Regexp(_) => return self.fail("regular expressions are not compiled yet"),
            Node::Template(_) | Node::Tagged { .. } => {
                return self.fail("templates are not compiled yet: ToString and the call of a tag");
            }
            Node::Chain(_) | Node::Optional(_) | Node::Super { .. } | Node::SuperCall { .. } => {
                return self.fail(CHAINS);
            }
            Node::PrivateMember { .. } | Node::PrivateName { .. } => return self.fail(CLASSES),
            Node::In { .. } | Node::InstanceOf { .. } => {
                return self.fail("`in` and `instanceof` are not compiled yet: their instructions");
            }
            Node::LogicalAssign { .. } => {
                return self.fail("`&&=`, `||=` and `??=` are not compiled yet");
            }
            Node::ImportMeta | Node::ImportCall { .. } => {
                return self.fail("import() and import.meta are not compiled yet: modules");
            }
            node => unreachable!("{node:?} is no expression"),
        }
        tasks.push(Task::Free(free));
        self.plan(&tasks);
    }

    /// Whether an object is one of a chain or `super`, whose members are read in another way.
    fn is_special(&self, object: At) -> bool {
        matches!(self.node(object), Node::Optional(_) | Node::Super { .. })
    }

    fn int(&self, at: At) -> Option<i32> {
        match self.node(at) {
            Node::Number(v) => Value::number(v).as_int(),
            _ => None,
        }
    }

    /// Element `i` of an array literal, a hole where the text has none.
    fn element(&mut self, list: List, i: u32, to: Reg) -> Task {
        match self.items(list)[i as usize] {
            0 => {
                let index = self.constant(Value::HOLE);
                Task::Emit(Op::Constant { to, index })
            }
            item => Task::Value(item, to),
        }
    }

    fn arguments(&mut self, list: List, tasks: &mut Vec<Task>) -> u8 {
        for i in 0..list.count {
            let cell = self.take();
            tasks.push(Task::Value(self.items(list)[i as usize], cell));
        }
        // More than a frame's cells failed in `take`.
        list.count as u8
    }

    fn emit_constant(&mut self, to: Reg, value: Value) {
        let index = self.constant(value);
        self.ops.push(Op::Constant { to, index });
    }

    fn test(&mut self, at: At, when: bool, to: Label) {
        let free = self.free;
        let mut tasks = Vec::new();
        match self.node(at) {
            Node::Unary {
                unary: Unary::Not,
                a,
            } => tasks.push(Task::Test {
                at: a,
                when: !when,
                to,
            }),
            Node::Logical { logical, a, b } if logical != Logical::Nullish => {
                // `a && b` is false as soon as `a` is, and `a || b` true as soon as `a` is.
                let settles = logical == Logical::Or;
                let end = self.label();
                let first = if settles == when { to } else { end };
                tasks.extend([
                    Task::Test {
                        at: a,
                        when: settles,
                        to: first,
                    },
                    Task::Test { at: b, when, to },
                    Task::Place(end),
                ]);
            }
            Node::Compare { compare, a, b } => {
                let a = self.operand(a, &[b], &mut tasks);
                let b = self.operand(b, &[], &mut tasks);
                tasks.push(Task::Jump(match (compare, when) {
                    (Compare::Less, true) => Op::JumpLess { a, b, at: to },
                    (Compare::Less, false) => Op::JumpNotLess { a, b, at: to },
                    (Compare::StrictEqual, true) | (Compare::StrictNotEqual, false) => {
                        Op::JumpStrictEqual { a, b, at: to }
                    }
                    (Compare::StrictEqual, false) | (Compare::StrictNotEqual, true) => {
                        Op::JumpNotStrictEqual { a, b, at: to }
                    }
                    (compare, true) => Op::JumpIf {
                        compare,
                        a,
                        b,
                        at: to,
                    },
                    (compare, false) => Op::JumpUnless {
                        compare,
                        a,
                        b,
                        at: to,
                    },
                }));
            }
            _ => {
                let a = self.operand(at, &[], &mut tasks);
                tasks.push(Task::Jump(if when {
                    Op::JumpTrue { a, at: to }
                } else {
                    Op::JumpFalse { a, at: to }
                }));
            }
        }
        tasks.push(Task::Free(free));
        self.plan(&tasks);
    }
}

fn operation(math: Math, to: Reg, a: Reg, b: Reg) -> Op {
    match math {
        Math::Add => Op::Add { to, a, b },
        Math::Sub => Op::Sub { to, a, b },
        Math::Mul => Op::Mul { to, a, b },
        math => Op::Math { math, to, a, b },
    }
}
