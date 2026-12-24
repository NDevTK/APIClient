//! A function of a tree to its code. It walks the nodes with a stack of tasks, as the parser reads the text with one of
//! goals, and rests between any two. Every binding has a cell of the frame, unless a function inside its scope uses it:
//! then it has one of an environment, which the scope's entry makes (`plan.rs`).

use crate::names::Numbered;
use renderer_base::Work;
use renderer_content::code::{Code, Compare, Handler, Literal, Math, Op, Place, Reg, Site, cell};
use renderer_content::source::{Plan, Source};
use renderer_content::store::Name;
use renderer_content::tree::{
    At, Declared, FunctionKind, List, Logical, Meaning, Node, PropertyKind, Scope, ScopeKind, Tree,
    Unary,
};
use renderer_heap::{FRAME, Value};
use std::ops::{Deref, DerefMut};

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
    /// Evaluates a callee, and the `this` it is called with into the cell behind it.
    Callee(At, Reg),
    /// Leaves for where the statement goes, through each `finally` in between. A `return` has its value in the cell.
    Leave(Exit, Reg),
    /// The block and the `catch` of a `try` statement.
    Guarded {
        body: At,
        handler: At,
    },
    /// A `finally`'s block, and then what each way into it goes on with.
    Finally(At),
    EndChain,
}

/// How a statement leaves what it stands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Exit {
    Return,
    /// To the end of what has this number, or to its next turn.
    Break(u32),
    Continue(u32),
}

/// What an exit has to pass or reaches.
struct Around {
    /// Environments open where its body begins.
    environments: u32,
    kind: AroundKind,
}

enum AroundKind {
    /// A loop, a `switch` or a labelled statement.
    Jump {
        jump: u32,
        leave: Label,
        /// The label of a loop's next turn.
        next: Label,
    },
    /// A `try` with a `finally`: ECMAScript §14.15.3 Runtime Semantics: Evaluation keeps the completion of its block,
    /// here as two cells: how it ended, as a number, and with which value.
    Finally {
        enter: Label,
        how: Reg,
        what: Reg,
        exits: Vec<Exit>,
        known: Numbered<(u32, u32), i32>,
    },
}

/// The numbers a `finally` tells its ways in by; those of its exits follow.
const NORMAL: i32 = 0;
const THROWN: i32 = 1;
const FIRST_EXIT: i32 = 2;

#[derive(Clone, Copy, PartialEq)]
enum Home {
    Cell(Reg),
    Environment(u8),
}

/// A function whose code is made.
#[derive(Default)]
pub struct State {
    function: u32,
    begun: bool,
    /// The cell each binding lives in that is in no environment, and the one each parameter's gets its value in.
    cells: Numbered<u32, Reg>,
    parameters: Numbered<u32, Reg>,
    /// The bindings of the parameters by their names, once a body's variables ask.
    parameter_names: Numbered<Name, u32>,
    ops: Vec<Op>,
    places: Vec<Place>,
    /// Where the node stands that is compiled now.
    place: u32,
    labels: Vec<u32>,
    jumps: Vec<usize>,
    /// How many of the jumps name an instruction and no label any more.
    settled: usize,
    constants: Vec<Value>,
    sites: Vec<Site>,
    literals: Vec<Literal>,
    handlers: Vec<Handler>,
    /// Each with the place of the node it is a part of.
    tasks: Vec<(Task, u32)>,
    around: Vec<Around>,
    /// Where each optional chain that is open goes on when it ends early.
    chains: Vec<Label>,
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

impl State {
    pub fn new(function: u32) -> State {
        State {
            function,
            free: cell::FIRST as usize,
            most: cell::FIRST as usize,
            ..State::default()
        }
    }

    /// Goes on with the function until its code is made or the work is done. An error names what is not built.
    pub fn step(&mut self, source: &Source, work: &mut Work) -> Result<Option<Code>, &'static str> {
        Emitter {
            script: &source.tree,
            plan: &source.plan,
            first_code: source.first_code,
            state: self,
        }
        .step(work)
    }

    /// Where the node stands that was compiled last.
    pub fn place(&self) -> u32 {
        self.place
    }
}

struct Emitter<'a> {
    script: &'a Tree,
    plan: &'a Plan,
    first_code: u32,
    state: &'a mut State,
}

impl Deref for Emitter<'_> {
    type Target = State;

    fn deref(&self) -> &State {
        self.state
    }
}

impl DerefMut for Emitter<'_> {
    fn deref_mut(&mut self) -> &mut State {
        self.state
    }
}

// What the compiler does not have yet, where more than one place finds it.
const ASKED: &str = "a name in a `with` or beside a sloppy direct eval is not compiled yet";
const SUPER: &str = "`super` is not compiled yet";
const CLASSES: &str = "classes are not compiled yet";
const PATTERNS: &str = "patterns are not compiled yet: the iteration protocol's instructions";
const SPREAD: &str = "spread elements, properties and arguments are not compiled yet";

impl Emitter<'_> {
    /// Plans the function: its parameters' cells, and then its body.
    fn begin(&mut self) -> Result<(), &'static str> {
        let script = self.script;
        let function = &script.functions[self.function as usize];
        if function.is_async || function.generator {
            return Err(
                "async functions and generators are not compiled yet: a call that rests in the middle",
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
        if function.parameters.count > 255 {
            return Err("a function with more than 255 parameters");
        }
        let mut filled = Vec::new();
        for i in 0..function.parameters.count {
            let parameter = self.items(function.parameters)[i as usize];
            let at = self.take();
            let target = match self.node(parameter) {
                Node::Default { target, .. } => target,
                Node::Rest(_) => return Err("a rest parameter is not compiled yet"),
                _ => parameter,
            };
            let Some(binding) = self.binding(target) else {
                return Err(PATTERNS);
            };
            let early = self.script.bindings[binding as usize].early;
            if function.simple {
                // The last of several with one name has it.
                self.parameters.insert(binding, at);
            } else {
                if self.plan.homes[binding as usize].is_none() && !early {
                    self.cells.insert(binding, at);
                }
                filled.push((parameter, target, at));
            }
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
            if self.plan.homes[binding as usize].is_none() {
                self.cells.insert(binding, cell);
            }
        }
        if self.function == 0 {
            for global in &self.script.globals {
                let site = self.site(global.name);
                self.emit(Op::DeclareGlobal { site });
            }
        }
        self.undefined = self.take();
        let body = match self.node(function.body) {
            Node::Block { list, .. } => Task::Statements(list, 0),
            _ => Task::Statement(function.body),
        };
        self.scope = function.scope;
        self.begun = true;
        let mut tasks = vec![Task::OpenScope(function.scope)];
        for (parameter, target, value) in filled {
            self.fill_parameter(parameter, target, value, &mut tasks);
        }
        if function.body_scope != function.scope {
            tasks.push(Task::OpenScope(function.body_scope));
        }
        tasks.extend([body, Task::Emit(Op::Return { a: self.undefined })]);
        self.plan(&tasks);
        Ok(())
    }

    /// ECMAScript §10.2.11 FunctionDeclarationInstantiation ( func, argList ), step 26, of one parameter: its default if
    /// it is given undefined, then its binding, unless that is the cell itself.
    fn fill_parameter(&mut self, parameter: At, target: At, value: Reg, tasks: &mut Vec<Task>) {
        if let Node::Default { value: other, .. } = self.node(parameter) {
            let given = self.label();
            tasks.extend([
                Task::Jump(Op::JumpNotStrictEqual {
                    a: value,
                    b: self.undefined,
                    at: given,
                }),
                Task::Value(other, value),
                Task::Place(given),
            ]);
        }
        tasks.push(Task::Initialize { target, value });
    }

    fn step(&mut self, work: &mut Work) -> Result<Option<Code>, &'static str> {
        if !self.begun {
            self.place = self.script.functions[self.function as usize].from;
            self.begin()?;
        }
        while let Some((task, place)) = self.tasks.pop() {
            self.place = place;
            self.reach(task);
            if let Some(reason) = self.failed {
                return Err(reason);
            }
            work.charge(1);
            if work.is_done() {
                return Ok(None);
            }
        }
        while let Some(&i) = self.jumps.get(self.settled) {
            self.settled += 1;
            let State { ops, labels, .. } = &mut *self.state;
            let label = |at: &mut u32| *at = labels[*at as usize];
            match &mut ops[i] {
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
            work.charge(1);
            if work.is_done() {
                return Ok(None);
            }
        }
        let State {
            handlers, labels, ..
        } = &mut *self.state;
        for handler in handlers {
            for at in [&mut handler.from, &mut handler.to, &mut handler.at] {
                *at = labels[*at as usize];
            }
        }
        Ok(Some(self.code()))
    }

    fn code(&mut self) -> Code {
        let function = &self.script.functions[self.function as usize];
        let made = std::mem::take(&mut *self.state);
        debug_assert!(
            made.places.first().is_some_and(|place| place.op == 0),
            "every instruction has a place in the source"
        );
        Code {
            name: function.name,
            ops: made.ops.into(),
            places: made.places.into(),
            constants: made.constants.into(),
            sites: made.sites.into(),
            // The store numbers the sites once the code is its own.
            first_site: 0,
            literals: made.literals.into(),
            handlers: made.handlers.into(),
            frame: u16::try_from(made.most).expect("a frame of 256 cells"),
            parameters: u8::try_from(function.parameters.count).expect("at most 255 parameters"),
            this_room: u8::try_from(function.this_names.len()).expect("a room of 24 names"),
            arrow: function.kind == FunctionKind::Arrow,
        }
    }

    /// Emits a jump whose `at` is a label.
    fn jump(&mut self, op: Op) {
        let at = self.ops.len();
        self.jumps.push(at);
        self.emit(op);
    }

    fn emit(&mut self, op: Op) {
        let at = self.place;
        if self.places.last().is_none_or(|place| place.at != at) {
            let op = u32::try_from(self.ops.len()).expect("2^32 instructions");
            self.places.push(Place { op, at });
        }
        self.ops.push(op);
    }

    /// The node to compile next, whose instructions are of its place.
    fn enter_node(&mut self, at: At) -> Node {
        let at = self.script.bare(at);
        if at != 0 {
            self.place = self.script.places[at as usize];
        }
        self.script.node(at)
    }

    fn home_of(&self, binding: u32) -> Option<Home> {
        if let Some(index) = self.plan.homes[binding as usize] {
            return Some(Home::Environment(index));
        }
        self.cells.get(&binding).map(|cell| Home::Cell(*cell))
    }

    fn plan(&mut self, tasks: &[Task]) {
        let place = self.place;
        self.tasks
            .extend(tasks.iter().rev().map(|task| (*task, place)));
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
        match self.home_of(binding) {
            Some(Home::Cell(at)) => Some(at),
            _ => None,
        }
    }

    /// A cell for the value of `at` while `then` is evaluated: the binding's own if that cannot be written meanwhile, or
    /// a new one the first task fills.
    fn operand(&mut self, at: At, then: &[At], tasks: &mut Vec<Task>) -> Reg {
        if let Node::Optional(object) = self.node(at) {
            let a = self.take();
            tasks.extend([Task::Value(object, a), self.or_end(a)]);
            return a;
        }
        let written = then.iter().any(|at| self.plan.writes[*at as usize]);
        if let (Some(cell), false) = (self.cell_of(at), written) {
            return cell;
        }
        let cell = self.take();
        tasks.push(Task::Value(at, cell));
        cell
    }

    /// Ends the innermost chain if the cell holds undefined or null.
    fn or_end(&self, a: Reg) -> Task {
        let at = *self.chains.last().expect("an optional object is a chain's");
        Task::Jump(Op::JumpNullish { a, at })
    }

    /// ECMAScript §13.3.9 Optional Chains: what makes the chain's value, and undefined instead in the cells from `to` up
    /// to `last` if it ends early.
    fn chain(&mut self, value: Task, to: Reg, last: Reg) {
        let (early, end) = (self.label(), self.label());
        self.chains.push(early);
        let mut tasks = vec![value, Task::Jump(Op::Jump { at: end }), Task::Place(early)];
        tasks.extend((to..=last).map(|to| Task::Value(0, to)));
        tasks.extend([Task::Place(end), Task::EndChain]);
        self.plan(&tasks);
    }

    /// The callee into the cell `from` and the `this` of its call into the one behind.
    fn callee(&mut self, callee: At, from: Reg) {
        let this = from + 1;
        let free = self.free;
        let mut tasks = Vec::new();
        // An optional object ends the chain once it lies in its cell.
        let mut object_into = |emitter: &mut Self, object: At| match emitter.node(object) {
            Node::Optional(object) => {
                tasks.extend([Task::Value(object, this), emitter.or_end(this)]);
            }
            _ => tasks.push(Task::Value(object, this)),
        };
        match self.enter_node(callee) {
            Node::Optional(callee) => tasks.extend([Task::Callee(callee, from), self.or_end(from)]),
            Node::Chain(end) => return self.chain(Task::Callee(end, from), from, this),
            Node::Member { object, .. } | Node::Index { object, .. }
                if matches!(self.node(object), Node::Super { .. }) =>
            {
                return self.fail(SUPER);
            }
            Node::Member { object, name } => {
                object_into(self, object);
                let site = self.site(name);
                tasks.push(Task::Emit(Op::GetProperty {
                    to: from,
                    object: this,
                    site,
                }));
            }
            Node::Index { object, key } => {
                object_into(self, object);
                let key = self.operand(key, &[], &mut tasks);
                tasks.push(Task::Emit(Op::GetItem {
                    to: from,
                    object: this,
                    key,
                }));
            }
            _ => tasks.extend([Task::Value(callee, from), Task::Value(0, this)]),
        }
        tasks.push(Task::Free(free));
        self.plan(&tasks);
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
            up += usize::from(self.plan.sizes[at as usize] != 0);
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
            Task::Emit(op) => self.emit(op),
            Task::Jump(op) => self.jump(op),
            Task::Place(label) => self.labels[label as usize] = self.ops.len() as u32,
            Task::Free(to) => self.free = to,
            Task::OpenScope(scope) => self.open(scope),
            Task::CloseScope(scope) => {
                if self.plan.sizes[scope as usize] != 0 {
                    self.environments -= 1;
                    self.emit(Op::PopEnvironment);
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
                self.around.pop();
            }
            Task::Callee(callee, from) => self.callee(callee, from),
            Task::Leave(exit, value) => self.leave(exit, value),
            Task::Guarded { body, handler } => self.guarded(body, handler),
            Task::Finally(finalizer) => self.finally(finalizer),
            Task::EndChain => {
                self.chains.pop();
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
        let free = self.free;
        self.marks.push(free);
        self.scope = scope;
        let script = self.script;
        let of = &script.scopes[scope as usize];
        let size = self.plan.sizes[scope as usize];
        if size != 0 {
            self.environments += 1;
            self.emit(Op::PushEnvironment { cells: size });
        }
        let simple = script.functions[of.function as usize].simple;
        for &i in &of.bindings {
            let binding = &script.bindings[i as usize];
            let value = match binding.declared {
                Declared::Parameter => self.parameters.get(&i).copied().unwrap_or(self.undefined),
                Declared::Var if of.kind == ScopeKind::Body => self.same_parameter(of, i),
                Declared::This => cell::THIS,
                Declared::Itself => cell::FUNCTION,
                _ => self.undefined,
            };
            // The parameters of a list with an expression get their values one after the other.
            let late = binding.declared.is_late();
            let lexical = late || (binding.declared == Declared::Parameter && !simple);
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
            match self.home_of(i) {
                Some(Home::Environment(index)) if !lexical => self.emit(Op::InitCell {
                    value,
                    up: 0,
                    index,
                }),
                Some(_) => {}
                None => {
                    let to = self.take();
                    self.cells.insert(i, to);
                    if lexical && binding.early {
                        self.emit_constant(to, Value::HOLE);
                    } else if value != self.undefined {
                        self.emit(Op::Move { to, from: value });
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

    /// A cell with the value the parameter of a body's variable has, if there is one of its name: ECMAScript §10.2.11
    /// FunctionDeclarationInstantiation ( func, argList ), step 28.
    fn same_parameter(&mut self, body: &Scope, variable: u32) -> Reg {
        let script = self.script;
        let name = script.bindings[variable as usize].name;
        let outer = body.outer.expect("a body has parameters");
        if self.parameter_names.is_empty() {
            for binding in &script.scopes[outer as usize].bindings {
                let name = script.bindings[*binding as usize].name;
                self.parameter_names.insert(name, *binding);
            }
        }
        let Some(&parameter) = self.parameter_names.get(&name) else {
            return self.undefined;
        };
        match self.home_of(parameter) {
            Some(Home::Cell(cell)) => cell,
            Some(Home::Environment(index)) => {
                let to = self.take();
                let up = self.up(outer);
                self.emit(Op::GetCell { to, up, index });
                to
            }
            None => self.undefined,
        }
    }

    fn statement(&mut self, at: At) {
        match self.enter_node(at) {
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
                let undefined = self.undefined;
                if value == 0 {
                    self.leave(Exit::Return, undefined);
                } else if let Some(a) = self.cell_of(value) {
                    self.leave(Exit::Return, a);
                } else {
                    let a = self.take();
                    self.plan(&[Task::Value(value, a), Task::Leave(Exit::Return, a)]);
                }
            }
            Node::Throw(value) => {
                let a = self.take();
                self.plan(&[Task::Value(value, a), Task::Emit(Op::Throw { a })]);
            }
            Node::Break(jump) => self.leave(Exit::Break(jump), 0),
            Node::Continue(jump) => self.leave(Exit::Continue(jump), 0),
            Node::Try {
                body,
                handler,
                finalizer: 0,
            } => self.plan(&[Task::Guarded { body, handler }]),
            Node::Try {
                body,
                handler,
                finalizer,
            } => self.try_finally(body, handler, finalizer),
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

    /// ECMAScript §14.15 The try Statement with a `catch`.
    fn guarded(&mut self, body: At, handler: At) {
        let Node::Catch {
            scope,
            target,
            body: caught,
        } = self.node(handler)
        else {
            return self.plan(&[Task::Statement(body)]);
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

    /// The `finally` stands once in the code. Each way into it leaves a number, by which it goes on behind it.
    fn try_finally(&mut self, body: At, handler: At, finalizer: At) {
        let [from, to, at, enter] = [(); 4].map(|()| self.label());
        let (saved, how, what) = (self.take(), self.take(), self.take());
        let environments = self.environments;
        self.around.push(Around {
            environments,
            kind: AroundKind::Finally {
                enter,
                how,
                what,
                exits: Vec::new(),
                known: Numbered::default(),
            },
        });
        self.plan(&[
            Task::Emit(Op::Move {
                to: saved,
                from: cell::ENVIRONMENT,
            }),
            Task::Place(from),
            Task::Guarded { body, handler },
            Task::Place(to),
            Task::Handle {
                from,
                to,
                at,
                value: what,
            },
            Task::Emit(Op::Int {
                to: how,
                value: NORMAL,
            }),
            Task::Jump(Op::Jump { at: enter }),
            Task::Place(at),
            Task::Emit(Op::Move {
                to: cell::ENVIRONMENT,
                from: saved,
            }),
            Task::Emit(Op::Int {
                to: how,
                value: THROWN,
            }),
            Task::Finally(finalizer),
        ]);
    }

    fn finally(&mut self, finalizer: At) {
        let Some(AroundKind::Finally {
            enter,
            how,
            what,
            exits,
            ..
        }) = self.around.pop().map(|around| around.kind)
        else {
            unreachable!("the innermost thing around is the statement itself");
        };
        let number = self.take();
        let mut tasks = vec![Task::Place(enter), Task::Statement(finalizer)];
        let mut way = |emitter: &mut Self, value: i32, then: Task| {
            let next = emitter.label();
            tasks.extend([
                Task::Emit(Op::Int { to: number, value }),
                Task::Jump(Op::JumpNotStrictEqual {
                    a: how,
                    b: number,
                    at: next,
                }),
                then,
                Task::Place(next),
            ]);
        };
        way(self, THROWN, Task::Emit(Op::Throw { a: what }));
        for (value, exit) in (FIRST_EXIT..).zip(exits) {
            way(self, value, Task::Leave(exit, what));
        }
        self.plan(&tasks);
    }

    /// Goes where an exit leads, or into the first `finally` on the way, which goes on with it.
    fn leave(&mut self, exit: Exit, value: Reg) {
        let mut found = None;
        for (i, around) in self.around.iter().enumerate().rev() {
            match around.kind {
                AroundKind::Finally { .. } => {
                    found = Some(i);
                    break;
                }
                AroundKind::Jump { jump, leave, next } => {
                    let at = match exit {
                        Exit::Break(to) if to == jump => leave,
                        Exit::Continue(to) if to == jump => next,
                        _ => continue,
                    };
                    let environments = around.environments;
                    return self.jump_out(environments, at);
                }
            }
        }
        let Some(i) = found else {
            debug_assert!(exit == Exit::Return, "a jump names what it stands in");
            return self.emit(Op::Return { a: value });
        };
        let environments = self.around[i].environments;
        let AroundKind::Finally {
            enter,
            how,
            what,
            exits,
            known,
        } = &mut self.around[i].kind
        else {
            unreachable!("just found");
        };
        let key = match exit {
            Exit::Return => (0, 0),
            Exit::Break(jump) => (1, jump),
            Exit::Continue(jump) => (2, jump),
        };
        let next = FIRST_EXIT + i32::try_from(exits.len()).expect("2^31 exits");
        let number = *known.entry(key).or_insert(next);
        if number == next {
            exits.push(exit);
        }
        let (enter, how, what) = (*enter, *how, *what);
        if exit == Exit::Return && what != value {
            self.emit(Op::Move {
                to: what,
                from: value,
            });
        }
        self.emit(Op::Int {
            to: how,
            value: number,
        });
        self.jump_out(environments, enter);
    }

    /// Leaves the environments opened since there were so many, and goes on at the label.
    fn jump_out(&mut self, environments: u32, at: Label) {
        for _ in environments..self.environments {
            self.emit(Op::PopEnvironment);
        }
        self.jump(Op::Jump { at });
    }

    /// Lets a `break` that names `jump` leave what is compiled next.
    fn enter(&mut self, jump: u32) -> Label {
        let leave = self.label();
        let environments = self.environments;
        self.around.push(Around {
            environments,
            kind: AroundKind::Jump {
                jump,
                leave,
                next: leave,
            },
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
        let copied = iteration.is_some_and(|scope| self.plan.sizes[scope as usize] != 0);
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
        let environments = self.environments + u32::from(copied);
        self.around.push(Around {
            environments,
            kind: AroundKind::Jump { jump, leave, next },
        });
        tasks
    }

    fn home(&self, target: At) -> Option<Home> {
        self.home_of(self.binding(target)?)
    }

    fn initialize(&mut self, target: At, value: Reg) {
        let Node::Identifier { name, meaning } = self.node(target) else {
            return self.fail(PATTERNS);
        };
        match self.home(target) {
            Some(Home::Cell(to)) if to == value => {}
            Some(Home::Cell(to)) => self.emit(Op::Move { to, from: value }),
            Some(Home::Environment(index)) => {
                let binding = self.binding(target).expect("it has a home");
                let up = self.up(self.script.bindings[binding as usize].scope);
                self.emit(Op::InitCell { value, up, index });
            }
            None => {
                if meaning != Meaning::Free {
                    return self.fail(ASKED);
                }
                let site = self.site(name);
                self.emit(Op::SetGlobal { value, site });
            }
        }
    }

    fn store_to(&mut self, target: At, object: Reg, key: Reg, value: Reg) {
        match self.node(target) {
            Node::Member { name, .. } => {
                let site = self.site(name);
                self.emit(Op::SetProperty {
                    object,
                    value,
                    site,
                });
            }
            Node::Index { .. } => self.emit(Op::SetItem { object, key, value }),
            Node::Identifier { name, .. } => {
                if let Some(binding) = self.binding(target) {
                    let bound = &self.script.bindings[binding as usize];
                    match (bound.declared, self.home(target)) {
                        (Declared::Const | Declared::Using | Declared::AwaitUsing, _) => {
                            return self.emit(Op::ConstantAssigned);
                        }
                        // §10.2.11: the name of a function expression is immutable, and sloppy code writes it in vain.
                        (Declared::Itself, _) => return,
                        (_, Some(Home::Environment(index))) => {
                            let up = self.up(bound.scope);
                            return self.emit(Op::SetCell { value, up, index });
                        }
                        (_, Some(Home::Cell(a))) if bound.early => {
                            let name = self.constant(Value::name(name.0));
                            self.emit(Op::Initialized { a, name });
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
        match self.enter_node(at) {
            Node::Assign { target, value } => self.assign(target, value, None),
            Node::Update { target, by, .. } if self.plain_cell(target).is_some() => {
                let a = self.plain_cell(target).expect("just asked");
                self.emit(Op::SubInt {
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
            return self.emit(Op::GetGlobal { to, site });
        };
        let bound = &self.script.bindings[binding as usize];
        match self.home(at) {
            Some(Home::Cell(from)) => {
                if bound.early {
                    let name = self.constant(Value::name(name.0));
                    self.emit(Op::Initialized { a: from, name });
                }
                if to != from {
                    self.emit(Op::Move { to, from });
                }
            }
            Some(Home::Environment(index)) => {
                let up = self.up(bound.scope);
                self.emit(Op::GetCell { to, up, index });
            }
            None => unreachable!("a binding is used inside its open scope"),
        }
    }

    fn value(&mut self, at: At, to: Reg) {
        let free = self.free;
        let mut tasks = Vec::new();
        match self.enter_node(at) {
            Node::Number(v) => match Value::number(v).as_int() {
                Some(value) => self.emit(Op::Int { to, value }),
                None => self.emit_constant(to, Value::double(v)),
            },
            Node::Text(name) => self.emit_constant(to, Value::name(name.0)),
            Node::Undefined | Node::Nothing => self.emit_constant(to, Value::UNDEFINED),
            Node::Null => self.emit_constant(to, Value::NULL),
            Node::Boolean(v) => self.emit_constant(to, Value::boolean(v)),
            Node::Identifier { name, meaning } => self.identifier(at, name, meaning, to),
            Node::Function(function) => self.emit(Op::Closure {
                to,
                function: self.first_code + function,
            }),
            Node::Member { object, .. } | Node::Index { object, .. } if self.is_super(object) => {
                return self.fail(SUPER);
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
                    self.emit(Op::GetGlobalOrUndefined { to, site });
                    return self.emit(Op::TypeOf { to, a: to });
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
                tasks.extend(settle(logical, to, right, end));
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
                self.take();
                tasks.push(Task::Callee(callee, from));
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
            Node::Chain(end) => return self.chain(Task::Value(end, to), to, to),
            Node::Super { .. } | Node::SuperCall { .. } => return self.fail(SUPER),
            Node::PrivateMember { .. } | Node::PrivateName { .. } => return self.fail(CLASSES),
            Node::In { .. } | Node::InstanceOf { .. } => {
                return self.fail("`in` and `instanceof` are not compiled yet: their instructions");
            }
            Node::LogicalAssign {
                logical,
                target,
                value,
            } => {
                let (object, key) = self.place(target, &[value], &mut tasks);
                let a = self.take();
                let load = self.load(target, object, key, a);
                let (assigns, end) = (self.label(), self.label());
                tasks.push(load);
                tasks.extend(settle(logical, a, assigns, end));
                tasks.extend([
                    Task::Place(assigns),
                    Task::Value(value, a),
                    Task::Store {
                        target,
                        object,
                        key,
                        value: a,
                    },
                    Task::Place(end),
                    Task::Emit(Op::Move { to, from: a }),
                ]);
            }
            Node::ImportMeta | Node::ImportCall { .. } => {
                return self.fail("import() and import.meta are not compiled yet: modules");
            }
            node => unreachable!("{node:?} is no expression"),
        }
        tasks.push(Task::Free(free));
        self.plan(&tasks);
    }

    /// Whether an object is `super`, whose members are read in another way.
    fn is_super(&self, object: At) -> bool {
        matches!(self.node(object), Node::Super { .. })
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
        self.emit(Op::Constant { to, index });
    }

    fn test(&mut self, at: At, when: bool, to: Label) {
        let free = self.free;
        let mut tasks = Vec::new();
        match self.enter_node(at) {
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

/// Goes to `end` if the left side of a logical operator settles it, and to `right` or behind the tasks otherwise.
fn settle(logical: Logical, a: Reg, right: Label, end: Label) -> Vec<Task> {
    match logical {
        Logical::And => vec![Task::Jump(Op::JumpFalse { a, at: end })],
        Logical::Or => vec![Task::Jump(Op::JumpTrue { a, at: end })],
        Logical::Nullish => vec![
            Task::Jump(Op::JumpNullish { a, at: right }),
            Task::Jump(Op::Jump { at: end }),
        ],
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
