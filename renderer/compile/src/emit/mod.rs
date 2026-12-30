//! A function of a tree to its code. It walks the nodes with a stack of tasks, as the parser reads the text with one of
//! goals, and rests between any two. Every binding has a cell of the frame, unless a function inside its scope uses it:
//! then it has one of an environment, which the scope's entry makes (`plan.rs`).

use crate::plan::IN_FRAME;
use dispose::Disposal;
use renderer_base::{Numbered, Work};
use renderer_content::code::{
    self, Code, Compare, Handler, Literal, Math, Op, Place, Reg, SPREADS, cell,
};
use renderer_content::source::{Entry, Own, Plan, Site, Source};
use renderer_content::store::{Name, Store};
use renderer_content::tree::{
    At, Declared, Function, FunctionKind, List, Logical, Meaning, Node, Scope, ScopeKind, Tree,
    Unary,
};
use renderer_heap::{FRAME, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Deref, DerefMut};

mod ask;
mod class;
mod dispose;
mod iterate;
mod object;
mod pattern;

/// The message of the ReferenceError of an assignment to a call.
const IN_ASSIGNMENT: &str = "Invalid left-hand side in assignment";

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
    /// Gives a binding its first value. `from`: the expression that a declaration has it from, or 0.
    Initialize {
        target: At,
        value: Reg,
        from: At,
    },
    /// The same of a function's name, which no object of a `with` is asked for.
    Bind {
        target: At,
        value: Reg,
    },
    /// Puts the object that has the name of the identifier into the cell, and what a call of it has for `this` into the other.
    Ask {
        target: At,
        object: Reg,
        this: Reg,
    },
    /// Reads an identifier whose object was asked for.
    LoadName {
        target: At,
        object: Reg,
        to: Reg,
    },
    EndLoop,
    /// What the statement has as its value so far, if anyone asks for it, counts no more.
    NoCompletion,
    /// What is around ends here, and its throws go on at the label.
    EndRegion {
        to: Label,
        at: Label,
        value: Reg,
    },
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
    /// The parts of a pattern from one on.
    Property(pattern::Apart),
    Item(pattern::Apart),
    /// The properties of a literal from this one on.
    Members {
        list: List,
        at: u32,
        object: Reg,
    },
    /// The elements of an array from this one on, each through the cell.
    Push {
        list: List,
        at: u32,
        array: Reg,
        value: Reg,
        /// They are the arguments of a call.
        calls: bool,
    },
    /// The turns of a `for` whose first part ran.
    Turns {
        scope: u32,
        list: List,
        jump: u32,
    },
    /// The resources of the scope that is open are disposed of where it closes.
    OpenDisposal {
        is_async: bool,
    },
    CloseDisposal,
    Dispose(Disposal),
    Use {
        value: Reg,
        is_async: bool,
    },
    Delete {
        a: At,
        to: Reg,
    },
    /// Reads a cell that a class keeps in its scope.
    OwnCell {
        class: u32,
        index: u32,
        to: Reg,
    },
    /// Writes a value to the target of an assignment, whose object and key are evaluated now.
    Assign {
        target: At,
        value: Reg,
    },
    /// What leaves the tasks that follow closes the iterator in the cells from this one on, up to `EndLoop`. The loop that
    /// iterates goes on without closing it.
    Iterating {
        iterator: Reg,
        jump: u32,
        is_async: bool,
        from: Label,
    },
    /// Closes the iterator, for what is thrown or not.
    Close {
        iterator: Reg,
        is_async: bool,
        throws: bool,
    },
    /// Gives each turn of a loop over an object bindings of its own.
    Renew(u32),
    /// The elements of a class from this one on.
    Elements {
        class: u32,
        at: u32,
        /// The cells of the constructor and the prototype.
        made: Reg,
    },
    /// The property of a name that is an array index.
    Element {
        to: Reg,
        object: Reg,
        name: Name,
    },
    /// The fields of an instance, or of the class itself, from this element on.
    Fields {
        class: u32,
        at: u32,
        is_static: bool,
    },
    /// What a derived constructor does with the object that `super()` gave.
    BindThis {
        names: At,
        value: Reg,
    },
    /// What a `yield*` does with what it got, which lies behind its iterator.
    Delegated {
        iterator: Reg,
        to: Reg,
    },
}

/// No loop: in the place of a jump's number.
const NO_JUMP: u32 = u32::MAX;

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
    region: Region,
}

/// The code whose throws go to what is around it: from the label on, and the parts before it, between which stands code
/// that leaves it.
#[derive(Default)]
struct Region {
    from: Label,
    parts: Vec<(Label, Label)>,
}

impl Region {
    fn from(from: Label) -> Region {
        let parts = Vec::new();
        Region { from, parts }
    }

    fn stops(&mut self, here: Label) {
        self.parts.push((self.from, here));
    }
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
    /// A `try` with a `catch`, whose block a throw does not leave.
    Caught,
    /// What runs in cells that were spilled for it, and gives them back where it is left.
    Spilled(Spilled),
    /// What iterates, and closes its iterator where it is left early.
    Iterator {
        iterator: Reg,
        jump: u32,
        is_async: bool,
    },
}

/// Cells that were spilled, and the one behind them.
#[derive(Clone, Copy, Debug)]
struct Spilled {
    from: Reg,
    count: u8,
    end: Reg,
}

/// Parameters that get a cell of the frame each from a call. Those behind them are read from an array.
const IN_CELLS: u32 = 32;

/// What needs a value spills the cells in use if more than so many are: what is behind them is enough for any one node.
const SPILLS_AT: usize = 176;

/// Arguments that a call has in cells of its frame.
const MOST_ARGUMENTS: u32 = 64;

/// The numbers a `finally` tells its ways in by; those of its exits follow.
const NORMAL: i32 = 0;
const THROWN: i32 = 1;
const FIRST_EXIT: i32 = 2;

#[derive(Clone, Copy, PartialEq)]
enum Home {
    Cell(Reg),
    Environment(u32),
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
    sites: Vec<code::Site>,
    literals: Vec<Literal>,
    handlers: Vec<Handler>,
    /// Each with the place of the node it is a part of.
    tasks: Vec<(Task, u32)>,
    /// The room that `value` gathers a node's tasks in, empty between two.
    spare: Vec<Task>,
    around: Vec<Around>,
    /// The scopes that are open whose resources are disposed of.
    disposals: Vec<Disposal>,
    /// Where each optional chain that is open goes on when it ends early.
    chains: Vec<Label>,
    /// The first free cell, and the most there ever were in use.
    free: usize,
    most: usize,
    /// Whether the bindings lie in cells of their own below those of what is computed, which then can be spilled: in a
    /// function that needs more cells than a frame has. The first cell for a binding, and the first behind them all.
    apart: bool,
    bindings: usize,
    base: usize,
    /// Whether the function turned out to need that.
    overflows: bool,
    /// Environments of this function open now.
    environments: u32,
    /// The innermost scope open now, and the first free cell before each open one.
    scope: u32,
    marks: Vec<usize>,
    /// A cell that stays undefined.
    undefined: Reg,
    /// The cells of what a call has beside its parameters, and of the generator or the promise of a function that rests in
    /// its middle, 0 where there is none.
    rest: Reg,
    arguments: Reg,
    new_target: Reg,
    promise: Reg,
    /// What the statements so far came to, of a text whose value is that; 0 elsewhere: ECMAScript §6.2.4 The Completion
    /// Record Specification Type.
    completion: Reg,
    /// The scope of the class whose initializers the function is.
    in_class: Option<u32>,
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
    pub fn step(
        &mut self,
        store: &Store,
        source: &Source,
        work: &mut Work,
    ) -> Result<Option<Code>, &'static str> {
        Emitter {
            store,
            script: &source.tree,
            is_valued: source.entry == Entry::Valued,
            stands: source.entry.site(),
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
    store: &'a Store,
    script: &'a Tree,
    /// Whether the value of the script is asked for.
    is_valued: bool,
    /// Where the direct `eval` stands whose text it is.
    stands: Option<Site>,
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

impl Emitter<'_> {
    /// Plans the function: its parameters' cells, and then its body.
    fn begin(&mut self) -> Result<(), &'static str> {
        let script = self.script;
        let function = &script.functions[self.function as usize];
        let mut filled = Vec::new();
        for i in 0..function.parameters.count.min(IN_CELLS) {
            let parameter = self.items(function.parameters)[i as usize];
            let at = self.take();
            let target = match self.node(parameter) {
                Node::Default { target, .. } => target,
                Node::Rest(target) => {
                    self.rest = at;
                    target
                }
                _ => parameter,
            };
            let binding = self.binding(target);
            if let (Some(binding), true) = (binding, function.simple) {
                // The last of several with one name has it.
                self.parameters.insert(binding, at);
                continue;
            }
            if let Some(binding) = binding {
                let early = self.script.bindings[binding as usize].early;
                if self.plan.homes[binding as usize].is_none() && !early {
                    self.cells.insert(binding, at);
                }
            }
            filled.push((parameter, target, at));
        }
        let behind = function.parameters.count > IN_CELLS;
        let next = if behind {
            self.rest = self.take();
            self.take()
        } else {
            0
        };
        for &binding in &self.script.scopes[function.scope as usize].bindings {
            let cell = match self.script.bindings[binding as usize].declared {
                Declared::This => cell::THIS,
                Declared::Itself | Declared::Callee => cell::FUNCTION,
                Declared::Arguments => {
                    self.arguments = self.take();
                    self.arguments
                }
                Declared::NewTarget => {
                    self.new_target = self.take();
                    self.new_target
                }
                _ => match self.parameters.get(&binding) {
                    Some(at) => *at,
                    None => continue,
                },
            };
            if self.plan.homes[binding as usize].is_none() {
                self.cells.insert(binding, cell);
            }
        }
        self.undefined = self.take();
        self.scope = 0;
        let is_global = function.kind != FunctionKind::Eval || self.stands.is_none();
        if self.function == 0 && (is_global || self.declare_around()) {
            let function_kind = function.kind;
            // Nothing is declared where one of them cannot be.
            for asks in [true, false] {
                for global in &self.script.globals {
                    let (site, function) = (self.site(global.name), global.function);
                    self.emit(Op::DeclareGlobal {
                        site,
                        function,
                        stays: function_kind != FunctionKind::Eval,
                        asks,
                    });
                }
            }
        }
        if function.kind == FunctionKind::Eval
            || self.is_valued && function.kind == FunctionKind::Script
        {
            self.completion = self.take();
        }
        let mut tasks = Vec::new();
        if function.kind == FunctionKind::Eval {
            // What declares in the function around it had the cell.
            tasks.push(Task::NoCompletion);
        }
        let sloppy = !function.strict
            && !matches!(
                function.kind,
                FunctionKind::Script | FunctionKind::Module | FunctionKind::Arrow
            );
        let binds_this =
            |binding: &u32| self.script.bindings[*binding as usize].declared == Declared::This;
        let bindings = &script.scopes[function.scope as usize].bindings;
        if sloppy && bindings.iter().any(binds_this) {
            tasks.push(Task::Emit(Op::SloppyThis));
        }
        if self.plan.fielded.contains(&self.function) && function.kind == FunctionKind::Constructor
        {
            tasks.push(Task::Emit(Op::Fields {
                this: cell::THIS,
                function: cell::FUNCTION,
            }));
        }
        let body = match (function.kind, self.node(function.body)) {
            (FunctionKind::Fields | FunctionKind::Statics, _) => self.initializers()?,
            (FunctionKind::Derived, _) if function.body == 0 => self.passes_on(),
            (_, Node::Block { list, .. }) => vec![Task::Statements(list, 0)],
            _ => vec![Task::Statement(function.body)],
        };
        self.scope = function.scope;
        self.begun = true;
        let (from, to, at) = (self.label(), self.label(), self.label());
        let guarded = function.is_async || function.generator;
        let value = if guarded { self.take() } else { 0 };
        if guarded {
            self.promise = self.take();
        }
        let is_module = function.kind == FunctionKind::Module;
        if is_module {
            tasks.extend([Task::OpenScope(function.scope), Task::Emit(Op::Linked)]);
        }
        if function.is_async && !function.generator {
            let promise = self.promise;
            tasks.extend([Task::Emit(Op::Begin { promise }), Task::Place(from)]);
        }
        match self.in_class {
            Some(class) => self.scope = class,
            None if is_module => {}
            None => tasks.push(Task::OpenScope(function.scope)),
        }
        if self.arguments != 0 && function.simple && !function.strict {
            // Of several parameters with one name the last has it.
            let parameters = self.parameters.iter();
            let mut shared: BTreeMap<u32, u16> = parameters
                .map(|(binding, at)| (*binding, u16::from(at - cell::FIRST)))
                .collect();
            for i in IN_CELLS..function.parameters.count {
                let binding = self.binding(self.items(function.parameters)[i as usize]);
                shared.insert(binding.expect("a name"), i as u16);
            }
            let mut shared: Vec<_> = shared.into_iter().map(|(b, at)| (at, b)).collect();
            shared.sort_unstable();
            for (parameter, binding) in shared {
                let index = self.plan.homes[binding as usize];
                tasks.push(Task::Emit(Op::Share {
                    arguments: self.arguments,
                    parameter,
                    index: index.expect("a parameter that `arguments` shares lives there"),
                }));
            }
        }
        for (parameter, target, value) in filled {
            self.fill_parameter(parameter, target, value, &mut tasks);
        }
        if behind {
            self.fill_behind(function, next, &mut tasks);
        }
        if function.body_scope != function.scope {
            tasks.push(Task::OpenScope(function.body_scope));
        }
        if function.generator {
            let to = self.promise;
            tasks.extend([Task::Emit(Op::Generate { to }), Task::Place(from)]);
        }
        tasks.extend(self.disposing(function.body_scope, body));
        let result = match self.completion {
            0 => self.undefined,
            completion => completion,
        };
        tasks.push(Task::Leave(Exit::Return, result));
        if guarded {
            // What nothing in the function catches settles its promise, or ends the generator.
            let finish = Op::Finish {
                a: value,
                promise: self.promise,
                throws: true,
            };
            tasks.extend([
                Task::Place(to),
                Task::Handle {
                    from,
                    to,
                    at,
                    value,
                },
                Task::Place(at),
                Task::Emit(finish),
            ]);
        }
        if self.apart {
            self.bindings = self.free;
            self.free += usize::from(IN_FRAME);
            self.base = self.free;
            self.most = self.most.max(self.free);
        }
        self.plan(&tasks);
        Ok(())
    }

    /// Gives the parameters that have no cells their values, each through the cell `next`.
    fn fill_behind(&mut self, function: &Function, next: Reg, tasks: &mut Vec<Task>) {
        // A function that the body declares has the name of a parameter.
        let functions = &self.script.scopes[function.scope as usize].functions;
        let declared: BTreeSet<_> = functions.iter().map(|(at, _)| self.binding(*at)).collect();
        for i in IN_CELLS..function.parameters.count {
            let parameter = self.items(function.parameters)[i as usize];
            let (to, array, index) = (next, self.rest, i - IN_CELLS);
            let target = match self.node(parameter) {
                Node::Default { target, .. } => target,
                Node::Rest(target) => {
                    let from = index;
                    tasks.push(Task::Emit(Op::ArgumentsFrom { to, array, from }));
                    tasks.push(Task::Initialize {
                        target,
                        value: to,
                        from: 0,
                    });
                    continue;
                }
                _ => parameter,
            };
            let binding = self.binding(target);
            if binding.is_none() || !declared.contains(&binding) {
                tasks.push(Task::Emit(Op::Argument { to, array, index }));
                self.fill_parameter(parameter, target, to, tasks);
            }
        }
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
        tasks.push(Task::Initialize {
            target,
            value,
            from: 0,
        });
    }

    fn step(&mut self, work: &mut Work) -> Result<Option<Code>, &'static str> {
        if !self.begun {
            self.place = self.script.functions[self.function as usize].from;
            self.begin()?;
        }
        while let Some((task, place)) = self.tasks.pop() {
            self.place = place;
            self.reach(task);
            if self.overflows {
                *self.state = State {
                    apart: true,
                    ..State::new(self.function)
                };
                return Ok(None);
            }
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
                | Op::JumpUnless { at, .. }
                | Op::JumpIfConstant { at, .. }
                | Op::JumpUnlessConstant { at, .. }
                | Op::Step { at, .. }
                | Op::Dispose { at, .. }
                | Op::Done { at, .. }
                | Op::NextKey { at, .. } => label(at),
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
        let class = matches!(
            function.kind,
            FunctionKind::Constructor | FunctionKind::Derived
        );
        let simple = made.rest == 0 && made.arguments == 0 && made.new_target == 0;
        let parameters = match function.parameters.count {
            count @ ..=IN_CELLS => count - u32::from(made.rest != 0 && function.body != 0),
            _ => IN_CELLS,
        };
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
            parameters: u8::try_from(parameters).expect("no more than have cells"),
            this_room: u8::try_from(function.this_names.len()).expect("a room of 24 names"),
            strict: function.strict,
            simple,
            plain: simple && !class,
            constructs: function.constructs(),
            class,
            derived: function.kind == FunctionKind::Derived,
            rest: made.rest,
            arguments: made.arguments,
            new_target: made.new_target,
            generator: made.promise,
            is_generator: function.generator,
            is_async: function.is_async,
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
            assert!(!self.apart, "one node needs more cells than are left");
            self.overflows = true;
            return 0;
        }
        at as Reg
    }

    /// A cell for a binding.
    fn take_binding(&mut self) -> Reg {
        if !self.apart {
            return self.take();
        }
        self.bindings += 1;
        debug_assert!(self.bindings <= self.base, "the plan gives a frame so many");
        (self.bindings - 1) as Reg
    }

    /// Whether a task needs cells, and has to wait until those in use are spilled.
    fn needs_cells(&self, task: Task) -> bool {
        if !self.apart || self.free <= SPILLS_AT {
            return false;
        }
        match task {
            Task::Value(at, _) => !matches!(
                self.node(at),
                Node::Nothing
                    | Node::Number(_)
                    | Node::BigInt(_)
                    | Node::Text(_)
                    | Node::Undefined
                    | Node::Null
                    | Node::Boolean(_)
                    | Node::Identifier { .. }
                    | Node::Regexp(_)
                    | Node::Function(_)
            ),
            Task::Statement(at) => !matches!(
                self.node(at),
                Node::Nothing | Node::Debugger | Node::Break(_) | Node::Continue(_)
            ),
            Task::Initialize { target, .. }
            | Task::Store { target, .. }
            | Task::Assign { target, .. } => matches!(
                self.node(target),
                Node::ArrayPattern(_) | Node::ObjectPattern(_)
            ),
            _ => false,
        }
    }

    /// Spills the cells in use, does the task in them, and gives them back on every way out of it.
    fn spill(&mut self, task: Task) {
        let free = self.free;
        let (from, count) = (self.base as Reg, (free - self.base) as u8);
        let (end, undefined) = (self.take(), self.undefined);
        self.free = self.base + 1;
        let (inner, thrown) = (self.take(), self.take());
        // What the task is given, where its result goes, and the task in the cells that are free then.
        let (mut given, mut to, mut result) = (undefined, undefined, undefined);
        let is_kept = |value: Reg| value < from;
        let task = match task {
            Task::Value(at, into) => {
                (to, result) = (into, inner);
                Task::Value(at, inner)
            }
            Task::Initialize {
                target,
                value,
                from,
            } if !is_kept(value) => {
                given = value;
                Task::Initialize {
                    target,
                    value: inner,
                    from,
                }
            }
            Task::Assign { target, value } if !is_kept(value) => {
                given = value;
                Task::Assign {
                    target,
                    value: inner,
                }
            }
            Task::Store {
                target,
                object,
                key,
                value,
            } if !is_kept(value) => {
                given = value;
                Task::Store {
                    target,
                    object,
                    key,
                    value: inner,
                }
            }
            task => task,
        };
        let unspill = |value, to| {
            Task::Emit(Op::Unspill {
                from,
                count,
                value,
                to,
            })
        };
        let [start, stop, at, early, over] = [(); 5].map(|()| self.label());
        let outer = self.chains.last().copied();
        self.chains.push(early);
        let environments = self.environments;
        self.around.push(Around {
            environments,
            kind: AroundKind::Spilled(Spilled { from, count, end }),
            region: Region::from(start),
        });
        let mut tasks = vec![
            Task::Emit(Op::Spill {
                from,
                count,
                value: given,
                to: inner,
            }),
            Task::Place(start),
            task,
            Task::EndRegion {
                to: stop,
                at,
                value: thrown,
            },
            Task::EndChain,
            unspill(result, to),
            Task::Jump(Op::Jump { at: over }),
            Task::Place(at),
            unspill(thrown, end),
            Task::Emit(Op::Throw { a: end }),
            Task::Place(early),
        ];
        // An optional chain that the task goes on with may end in it.
        if let Some(at) = outer {
            tasks.extend([unspill(undefined, undefined), Task::Jump(Op::Jump { at })]);
        }
        tasks.extend([Task::Place(over), Task::Free(free)]);
        self.plan(&tasks);
    }

    fn label(&mut self) -> Label {
        self.labels.push(u32::MAX);
        self.labels.len() as Label - 1
    }

    fn site(&mut self, name: Name) -> u32 {
        self.sites.push(code::Site { name });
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

    /// The value of a node that is the same each time and asks nothing: a literal, and one behind an operator as `void 0`, `!0` and `-1`
    /// have it.
    fn literal(&self, at: At) -> Option<Value> {
        Some(match self.node(at) {
            Node::Number(v) => Value::number(v),
            Node::Text(name) => Value::name(name.0),
            Node::Undefined | Node::Nothing => Value::UNDEFINED,
            Node::Identifier {
                name: Name::UNDEFINED,
                meaning: Meaning::Free,
            } if self.stands.is_none() => Value::UNDEFINED,
            Node::Null => Value::NULL,
            Node::Boolean(v) => Value::boolean(v),
            Node::Unary { unary, a } => match (unary, self.node(a)) {
                (Unary::Not, Node::Number(v)) => Value::boolean(v == 0.0 || v.is_nan()),
                (Unary::Negate, Node::Number(v)) => Value::number(-v),
                (Unary::Void, Node::Number(_)) => Value::UNDEFINED,
                _ => return None,
            },
            _ => return None,
        })
    }

    /// The comparison with a literal on its right, if one stands on either side: it asks nothing, so it may as well stand there.
    fn literal_last(&self, compare: Compare, a: At, b: At) -> (Compare, At, At) {
        if self.literal(a).is_some() && self.literal(b).is_none() {
            (turned(compare), b, a)
        } else {
            (compare, a, b)
        }
    }

    /// The place of a literal among the constants, if an instruction beside whose jump it stands can name it.
    fn near_constant(&mut self, at: At) -> Option<u8> {
        let value = self.literal(at)?;
        u8::try_from(self.constant(value)).ok()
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
        if self.is_checked(binding) {
            return None;
        }
        match self.home_of(binding) {
            Some(Home::Cell(at)) => Some(at),
            _ => None,
        }
    }

    /// Whether a use of the binding asks whether it has a value yet: ECMAScript §9.1.1.1.6 GetBindingValue ( name, strict )
    /// and §9.1.1.3.4 GetThisBinding of a derived constructor.
    fn is_checked(&self, binding: u32) -> bool {
        let bound = &self.script.bindings[binding as usize];
        bound.early || bound.declared == Declared::This && self.is_derived(bound.scope)
    }

    fn is_derived(&self, scope: u32) -> bool {
        let function = self.script.scopes[scope as usize].function;
        self.script.functions[function as usize].kind == FunctionKind::Derived
    }

    fn function(&self) -> &Function {
        &self.script.functions[self.function as usize]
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
        if self.literal(at) == Some(Value::UNDEFINED) {
            return self.undefined;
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
            Node::Member { object, .. } | Node::Index { object, .. } if self.is_super(object) => {
                let (key, of) = self.super_place(callee, &[], &mut tasks);
                let op = Op::GetSuper {
                    to: from,
                    home: key + 1,
                    key,
                    this: of,
                };
                tasks.extend([Task::Emit(op), Task::Emit(Op::Move { to: this, from: of })]);
            }
            Node::Member { object, .. } => {
                let Some(cell) = self.cell_of(object) else {
                    object_into(self, object);
                    let load = self.load(callee, this, 0, from);
                    tasks.push(load);
                    tasks.push(Task::Free(free));
                    return self.plan(&tasks);
                };
                match self.load(callee, cell, 0, from) {
                    Task::Emit(Op::GetProperty { to, object, site }) => {
                        tasks.push(Task::Emit(Op::GetMethod { to, object, site }));
                    }
                    load => tasks.extend([Task::Value(object, this), load]),
                }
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
            Node::PrivateMember {
                object,
                name,
                class,
            } => {
                object_into(self, object);
                let key = self.private_name(class, name, &mut tasks);
                tasks.push(Task::Emit(Op::GetPrivate {
                    to: from,
                    object: this,
                    key,
                }));
            }
            Node::Identifier { .. } if self.asks(callee) => {
                let object = self.take();
                tasks.extend([
                    Task::Ask {
                        target: callee,
                        object,
                        this,
                    },
                    Task::LoadName {
                        target: callee,
                        object,
                        to: from,
                    },
                ]);
            }
            _ => tasks.push(Task::Value(callee, from)),
        }
        tasks.push(Task::Free(free));
        self.plan(&tasks);
    }

    /// Whether what is called has no `this`, for which `callee` puts nothing into the cell then.
    fn is_bare(&mut self, callee: At) -> bool {
        let mut callee = callee;
        while let Node::Optional(of) | Node::Chain(of) = self.node(callee) {
            callee = of;
        }
        match self.node(callee) {
            Node::Member { .. } | Node::Index { .. } | Node::PrivateMember { .. } => false,
            Node::Identifier { .. } => !self.asks(callee),
            _ => true,
        }
    }

    /// Puts undefined into the cell behind `from` where `callee` left that to who calls.
    fn no_this(&mut self, callee: At, from: Reg) -> Option<Task> {
        self.is_bare(callee).then_some(Task::Value(0, from + 1))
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
                | Node::LogicalAssign { .. }
                | Node::Comma(_)
                | Node::Template(_)
                | Node::Chain(_)
                | Node::Object(_)
                | Node::Class(_)
        )
    }

    /// How many environments lie between the running code and the one of `scope`.
    fn up(&mut self, scope: u32) -> u16 {
        let mut up = 0;
        let mut at = self.scope;
        while at != scope {
            up += usize::from(self.plan.sizes[at as usize] != 0);
            at = self.script.scopes[at as usize]
                .outer
                .expect("a binding is used inside its scope");
        }
        u16::try_from(up).unwrap_or_else(|_| {
            self.fail(
                "a binding more than 65,535 environments away: the walk up needs a second step",
            );
            0
        })
    }

    fn reach(&mut self, task: Task) {
        if self.needs_cells(task) {
            return self.spill(task);
        }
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
            Task::Turns { scope, list, jump } => {
                let &[_, test, update, body] = self.items(list) else {
                    unreachable!("a for statement has four parts");
                };
                let turns = self.turns(jump, Some(test), test, update, body, Some(scope));
                self.plan(&turns);
            }
            Task::OpenDisposal { is_async } => self.open_disposal(is_async),
            Task::CloseDisposal => self.close_disposal(),
            Task::Dispose(disposal) => self.dispose(disposal),
            Task::Use { value, is_async } => self.uses(value, is_async),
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
            Task::Initialize {
                target,
                value,
                from,
            } => self.initialize(target, value, from),
            Task::Bind { target, value } => match self.home(target) {
                Some(_) => self.initialize(target, value, 0),
                None => self.bind_name(target, value),
            },
            Task::Ask {
                target,
                object,
                this,
            } => self.ask(target, object, Some(this)),
            Task::LoadName { target, object, to } => {
                self.load_name(target, Some(object), to, false);
            }
            Task::EndLoop => {
                self.around.pop();
            }
            Task::EndRegion { to, at, value } => {
                self.place_here(to);
                let mut region = self.around.pop().expect("it is around").region;
                region.stops(to);
                let handlers = region.parts.into_iter().map(|(from, to)| Handler {
                    from,
                    to,
                    at,
                    value,
                });
                self.handlers.extend(handlers);
            }
            Task::Callee(callee, from) => self.callee(callee, from),
            Task::Leave(exit, value) => self.leave(exit, value),
            Task::Guarded { body, handler } => self.guarded(body, handler),
            Task::NoCompletion if self.completion == 0 => {}
            Task::NoCompletion => self.emit(Op::Move {
                to: self.completion,
                from: self.undefined,
            }),
            Task::Finally(finalizer) => self.finally(finalizer),
            Task::EndChain => {
                self.chains.pop();
            }
            Task::Assign { target, value } => self.assign_from(target, value),
            Task::Iterating {
                iterator,
                jump,
                is_async,
                from,
            } => {
                let environments = self.environments;
                self.around.push(Around {
                    environments,
                    region: Region::from(from),
                    kind: AroundKind::Iterator {
                        iterator,
                        jump,
                        is_async,
                    },
                });
            }
            Task::Close {
                iterator,
                is_async,
                throws,
            } => self.close(iterator, is_async, throws),
            Task::Property(apart) => self.property(apart),
            Task::Item(apart) => self.item(apart),
            Task::Members { list, at, object } => self.members(list, at, object),
            Task::Push {
                list,
                at,
                array,
                value,
                calls,
            } => self.push_element(list, at, [array, value], calls),
            Task::Delete { a, to } => self.delete(a, to),
            Task::OwnCell { class, index, to } => self.own_cell(class, index, to),
            Task::Renew(scope) => self.renew(scope),
            Task::Element { to, object, name } => {
                let free = self.free;
                let key = self.take();
                self.emit_constant(key, Value::name(name.0));
                self.emit(Op::GetItem { to, object, key });
                self.free = free;
            }
            Task::Elements { class, at, made } => self.elements(class, at, made),
            Task::Fields {
                class,
                at,
                is_static,
            } => self.fields(class, at, is_static),
            Task::BindThis { names, value } => self.bind_this(names, value),
            Task::Delegated { iterator, to } => self.delegated(iterator, to),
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
                Declared::Itself | Declared::Callee => cell::FUNCTION,
                Declared::Arguments => self.arguments,
                // An initializer is called by nobody's `new`.
                Declared::NewTarget if self.new_target == 0 => self.undefined,
                Declared::NewTarget => self.new_target,
                Declared::Home => {
                    let (to, site) = (self.take(), self.site(Name::HOME_OBJECT));
                    let object = cell::FUNCTION;
                    self.emit(Op::GetProperty { to, object, site });
                    to
                }
                _ => self.undefined,
            };
            // The parameters of a list with an expression get their values one after the other, and the `this` of a derived
            // constructor waits for `super()`.
            let late = binding.declared.is_late()
                || binding.declared == Declared::This && self.is_derived(scope);
            // An import gets its value where the module is linked.
            let lexical = late
                || binding.declared == Declared::Import
                || (binding.declared == Declared::Parameter && !simple);
            match self.home_of(i) {
                Some(Home::Environment(index)) if !lexical => self.emit(Op::InitCell {
                    value,
                    up: 0,
                    index,
                }),
                Some(_) => {}
                None => {
                    let to = self.take_binding();
                    self.cells.insert(i, to);
                    if lexical && binding.early {
                        self.emit_constant(to, Value::HOLE);
                    } else if value != self.undefined {
                        self.emit(Op::Move { to, from: value });
                    }
                }
            }
        }
        if scope == 0 && of.kind == ScopeKind::Script {
            let free = self.free;
            let number = self.take();
            for &i in &of.bindings {
                let binding = &script.bindings[i as usize];
                // The scope's `this` is each script's own.
                let Some(Home::Environment(index)) = self
                    .home_of(i)
                    .filter(|_| binding.declared != Declared::This)
                else {
                    continue;
                };
                let site = self.site(binding.name);
                let constant = binding.declared == Declared::Const;
                let value = i32::try_from(index).expect("a tree has fewer nodes");
                self.emit(Op::Int { to: number, value });
                self.emit(Op::DeclareLexical {
                    site,
                    index: number,
                    constant,
                });
            }
            self.free = free;
        }
        if !of.functions.is_empty() {
            let free = self.free;
            let spare = self.take();
            self.free = free;
            for &(target, function) in of.functions.iter().rev() {
                let value = self.cell_of(target).unwrap_or(spare);
                self.plan(&[Task::Value(function, value), Task::Bind { target, value }]);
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
        let node = self.enter_node(at);
        let (completion, undefined) = (self.completion, self.undefined);
        let comes_to_undefined = matches!(
            node,
            Node::If { .. }
                | Node::While { .. }
                | Node::DoWhile { .. }
                | Node::For { .. }
                | Node::ForIn { .. }
                | Node::ForOf { .. }
                | Node::ForAwait { .. }
                | Node::Switch { .. }
                | Node::Try { .. }
                | Node::With { .. }
        );
        if completion != 0 && comes_to_undefined {
            self.emit(Op::Move {
                to: completion,
                from: undefined,
            });
        }
        match node {
            Node::Nothing => {}
            Node::Expression(at) if self.completion != 0 => {
                self.plan(&[Task::Value(at, self.completion)]);
            }
            Node::Expression(at) => self.plan(&[Task::Effect(at)]),
            Node::Statements(list) => self.plan(&[Task::Statements(list, 0)]),
            Node::Block { scope, list } => {
                self.plan(&[Task::CloseScope(scope)]);
                let tasks = self.disposing(scope, vec![Task::Statements(list, 0)]);
                self.plan(&tasks);
                self.plan(&[Task::OpenScope(scope)]);
            }
            Node::Declare { value: 0, .. } | Node::Debugger => {}
            Node::Declare { target, value } => {
                if let (Some(Home::Cell(to)), true) = (self.home(target), self.writes_last(value)) {
                    self.plan(&[Task::Value(value, to)]);
                } else {
                    let to = self.take();
                    self.plan(&[
                        Task::Value(value, to),
                        Task::Initialize {
                            target,
                            value: to,
                            from: value,
                        },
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
                let init = self.items(list)[0];
                // Its value is nothing that the statement comes to.
                let init = match self.node(init) {
                    Node::Expression(at) => Task::Effect(at),
                    _ => Task::Statement(init),
                };
                self.plan(&[Task::CloseScope(scope)]);
                let turns = Task::Turns { scope, list, jump };
                let tasks = self.disposing(scope, vec![init, turns]);
                self.plan(&tasks);
                self.plan(&[Task::OpenScope(scope)]);
            }
            Node::Return(value) => {
                let undefined = self.undefined;
                if value == 0 {
                    self.leave(Exit::Return, undefined);
                } else if self.function().is_async && self.function().generator {
                    // §14.10.1 Runtime Semantics: Evaluation: an asynchronous generator waits for what it returns.
                    let a = self.take();
                    self.plan(&[
                        Task::Value(value, a),
                        Task::Emit(Op::Await { to: a, a }),
                        Task::Leave(Exit::Return, a),
                    ]);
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
                        Task::Bind {
                            target: hoist.to,
                            value,
                        },
                    ]);
                }
            }
            Node::Using {
                target,
                value,
                is_await,
            } => {
                let to = self.take();
                self.plan(&[
                    Task::Value(value, to),
                    Task::Use {
                        value: to,
                        is_async: is_await,
                    },
                    Task::Initialize {
                        target,
                        value: to,
                        from: value,
                    },
                ]);
            }
            Node::With {
                scope,
                object,
                body,
            } => {
                let a = self.take();
                let index = self.plan.owns[&Own::Object(scope)];
                self.plan(&[
                    Task::Value(object, a),
                    Task::Emit(Op::ToObject { to: a, a }),
                    Task::OpenScope(scope),
                    Task::Emit(Op::InitCell {
                        value: a,
                        up: 0,
                        index,
                    }),
                    Task::Statement(body),
                    Task::CloseScope(scope),
                ]);
            }
            Node::ForIn { scope, parts, jump } => self.for_in(scope, parts, jump),
            Node::ForOf { scope, parts, jump } => self.for_of(scope, parts, jump, false),
            Node::ForAwait { scope, parts, jump } => self.for_of(scope, parts, jump, true),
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
            Task::Initialize {
                target,
                value,
                from: 0,
            }
        };
        let environments = self.environments;
        self.around.push(Around {
            environments,
            kind: AroundKind::Caught,
            region: Region::from(from),
        });
        self.plan(&[
            Task::Emit(Op::Move {
                to: saved,
                from: cell::ENVIRONMENT,
            }),
            Task::Place(from),
            Task::Statement(body),
            Task::EndRegion { to, at, value },
            Task::Jump(Op::Jump { at: end }),
            Task::Place(at),
            Task::Emit(Op::Move {
                to: cell::ENVIRONMENT,
                from: saved,
            }),
            Task::OpenScope(scope),
            bind,
            // §14.15.3: what the block came to is not what the statement does.
            Task::NoCompletion,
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
            region: Region::default(),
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
        if self.completion != 0 {
            // What a block came to stands, unless its `finally` leaves by itself.
            let (kept, completion) = (self.take(), self.completion);
            let undefined = self.undefined;
            let to = completion;
            tasks = vec![
                Task::Place(enter),
                Task::Emit(Op::Move {
                    to: kept,
                    from: completion,
                }),
                Task::Emit(Op::Move {
                    to,
                    from: undefined,
                }),
                Task::Statement(finalizer),
                Task::Emit(Op::Move { to, from: kept }),
            ];
        }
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
    fn leave(&mut self, exit: Exit, mut value: Reg) {
        let free = self.free;
        let mut found = None;
        // The iterators on the way are closed from the inside out, each in the cells it was made in.
        let mut passed = Vec::new();
        // What a throw on the way out does not go to any more.
        let mut regions = Vec::new();
        let mut to = None;
        for (i, around) in self.around.iter().enumerate().rev() {
            match around.kind {
                AroundKind::Finally { .. } => {
                    found = Some(i);
                    break;
                }
                AroundKind::Caught => {
                    regions.push(i);
                }
                AroundKind::Spilled(spilled) => {
                    regions.push(i);
                    passed.push((regions.len(), Err(spilled)));
                }
                AroundKind::Iterator {
                    iterator,
                    jump,
                    is_async,
                } => {
                    if exit != Exit::Continue(jump) {
                        regions.push(i);
                        passed.push((regions.len(), Ok((iterator, is_async))));
                    }
                }
                AroundKind::Jump { jump, leave, next } => {
                    let at = match exit {
                        Exit::Break(to) if to == jump => leave,
                        Exit::Continue(to) if to == jump => next,
                        _ => continue,
                    };
                    to = Some((around.environments, at));
                    break;
                }
            }
        }
        let mut left = 0;
        for (inside, passed) in passed {
            let here = self.label();
            self.place_here(here);
            for i in &regions[left..inside] {
                self.around[*i].region.stops(here);
            }
            left = inside;
            match passed {
                Ok((iterator, is_async)) => self.close(iterator, is_async, false),
                Err(Spilled { from, count, end }) => {
                    let given = if exit == Exit::Return { value } else { end };
                    self.emit(Op::Unspill {
                        from,
                        count,
                        value: given,
                        to: end,
                    });
                    if exit == Exit::Return {
                        value = end;
                    }
                    self.free = usize::from(end) + 1;
                }
            }
        }
        let regions = &regions[..left];
        if let Some((environments, at)) = to {
            self.free = free;
            self.jump_out(environments, at);
            return self.goes_on(regions);
        }
        let Some(i) = found else {
            debug_assert!(exit == Exit::Return, "a jump names what it stands in");
            self.finish(value);
            self.free = free;
            return self.goes_on(regions);
        };
        self.free = free;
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
        self.goes_on(regions);
    }

    /// Lets throws go to these again from here on.
    fn goes_on(&mut self, regions: &[usize]) {
        if !regions.is_empty() {
            let here = self.label();
            self.place_here(here);
            for i in regions {
                self.around[*i].region.from = here;
            }
        }
    }

    /// Leaves the function with a value.
    fn finish(&mut self, a: Reg) {
        let function = self.function();
        let promise = self.promise;
        if function.is_async || function.generator {
            let throws = false;
            return self.emit(Op::Finish { a, promise, throws });
        }
        if function.kind == FunctionKind::Derived {
            let mut a = a;
            if a == self.undefined {
                a = self.take();
                self.emit_constant(a, Value::UNDEFINED);
            }
            let this = self.this_of_constructor();
            self.emit(Op::ReturnDerived { a, this });
            return self.emit(Op::Return { a });
        }
        self.emit(Op::Return { a });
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
            region: Region::default(),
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
                match self.near_constant(test) {
                    Some(index) => tasks.push(Task::Jump(Op::JumpIfConstant {
                        compare: Compare::StrictEqual,
                        a,
                        index,
                        at,
                    })),
                    None => {
                        let op = Op::JumpStrictEqual { a, b, at };
                        tasks.extend([Task::Value(test, b), Task::Jump(op)]);
                    }
                }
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
        if copied {
            tasks.push(Task::Emit(Op::CopyEnvironment));
        }
        if let Some(at) = first.filter(|at| *at != 0) {
            tasks.push(Task::Test {
                at,
                when: false,
                to: leave,
            });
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
        let environments = self.environments;
        self.around.push(Around {
            environments,
            region: Region::default(),
            kind: AroundKind::Jump { jump, leave, next },
        });
        tasks
    }

    fn home(&self, target: At) -> Option<Home> {
        self.home_of(self.binding(target)?)
    }

    fn initialize(&mut self, target: At, value: Reg, from: At) {
        let Node::Identifier { .. } = self.node(target) else {
            self.place = self.script.begins(if from == 0 { target } else { from });
            return self.take_apart(target, value, true);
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
                let free = self.free;
                self.store_name(target, value);
                self.free = free;
            }
        }
    }

    /// Writes a binding of this text that has its first value.
    fn store_binding(&mut self, binding: u32, name: Name, value: Reg) {
        let bound = &self.script.bindings[binding as usize];
        match (bound.declared, self.home_of(binding)) {
            (Declared::Const | Declared::Using | Declared::AwaitUsing | Declared::Import, _) => {
                let using = matches!(bound.declared, Declared::Using | Declared::AwaitUsing);
                self.emit(Op::ConstantAssigned { using });
            }
            // §15.2.5: the name of a function expression is immutable, and sloppy code writes it in vain.
            (Declared::Itself, _) => {
                if self.script.functions[self.function as usize].strict {
                    self.emit(Op::ConstantAssigned { using: false });
                }
            }
            (_, Some(Home::Environment(index))) => {
                let up = self.up(bound.scope);
                self.emit(Op::SetCell { value, up, index });
            }
            (_, Some(Home::Cell(to))) => {
                if self.is_checked(binding) {
                    let name = self.constant(Value::name(name.0));
                    self.emit(Op::Initialized { a: to, name });
                }
                if to != value {
                    self.emit(Op::Move { to, from: value });
                }
            }
            (_, None) => unreachable!("a binding is written inside its open scope"),
        }
    }

    fn store_to(&mut self, target: At, object: Reg, key: Reg, value: Reg) {
        match self.node(target) {
            Node::Member { object: of, .. } | Node::Index { object: of, .. }
                if self.is_super(of) =>
            {
                self.emit(Op::SetSuper {
                    home: key + 1,
                    key,
                    value,
                    this: object,
                });
            }
            Node::Member { name, .. } => {
                if self.store.index(name).is_some() {
                    let key = self.take();
                    self.emit_constant(key, Value::name(name.0));
                    return self.emit(Op::SetItem { object, key, value });
                }
                let site = self.site(name);
                self.emit(Op::SetProperty {
                    object,
                    value,
                    site,
                });
            }
            Node::PrivateMember { .. } => self.emit(Op::SetPrivate { object, key, value }),
            Node::Index { .. } => self.emit(Op::SetItem { object, key, value }),
            Node::Identifier { name, .. } => match self.binding(target) {
                Some(binding) => self.store_binding(binding, name, value),
                None => self.store_name(target, value),
            },
            Node::ArrayPattern(_) | Node::ObjectPattern(_) => {
                self.take_apart(target, value, false);
            }
            // `refuse_call` has thrown.
            Node::Call { .. } | Node::Eval(_) => {}
            node => unreachable!("{node:?} is no target"),
        }
    }

    /// Writes a value to a target whose object and key are evaluated only now.
    fn assign_from(&mut self, target: At, value: Reg) {
        let mut tasks = Vec::new();
        let free = self.free;
        self.refuse_call(target, "Invalid left-hand side in for-loop", &mut tasks);
        let (object, key) = self.place(target, &[], &mut tasks);
        tasks.push(Task::Store {
            target,
            object,
            key,
            value,
        });
        tasks.push(Task::Free(free));
        self.plan(&tasks);
    }

    fn effect(&mut self, at: At) {
        match self.enter_node(at) {
            Node::Assign { target, value } => self.assign(target, value, None),
            Node::Update { target, by, prefix } => self.update(target, (by, prefix), None),
            Node::Compound {
                math,
                target,
                value,
            } => self.compound(math, target, value, None),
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
            Declared::Const
                | Declared::Using
                | Declared::AwaitUsing
                | Declared::Itself
                | Declared::Import
        ) {
            return None;
        }
        self.cell_of(target)
    }

    /// ECMAScript §13.15.2 Runtime Semantics: Evaluation of `target = value`, whose result goes to `to` if it is asked for.
    fn assign(&mut self, target: At, value: At, to: Option<Reg>) {
        let free = self.free;
        let mut tasks = Vec::new();
        if matches!(
            self.node(target),
            Node::ArrayPattern(_) | Node::ObjectPattern(_)
        ) {
            let from = self.operand(value, &[target], &mut tasks);
            tasks.push(Task::Assign {
                target,
                value: from,
            });
            tasks.extend(to.map(|to| Task::Emit(Op::Move { to, from })));
            tasks.push(Task::Free(free));
            return self.plan(&tasks);
        }
        if let (Some(home), true) = (self.plain_cell(target), self.writes_last(value)) {
            tasks.push(Task::Value(value, home));
            if let Some(to) = to.filter(|to| *to != home) {
                tasks.push(Task::Emit(Op::Move { to, from: home }));
            }
            return self.plan(&tasks);
        }
        self.refuse_call(target, IN_ASSIGNMENT, &mut tasks);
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

    /// ECMAScript §13.15.2 Runtime Semantics: Evaluation of `target op= value`, whose result goes to `to` if it is asked for.
    fn compound(&mut self, math: Math, target: At, value: At, to: Option<Reg>) {
        let free = self.free;
        let mut tasks = Vec::new();
        if let Some(home) = self.plain_cell(target) {
            let a = self.operand(target, &[value], &mut tasks);
            self.operates(math, home, a, value, &mut tasks);
            let to = to.filter(|to| *to != home);
            tasks.extend(to.map(|to| Task::Emit(Op::Move { to, from: home })));
        } else {
            self.refuse_call(target, IN_ASSIGNMENT, &mut tasks);
            let (object, key) = self.place(target, &[value], &mut tasks);
            let a = self.take();
            let load = self.load(target, object, key, a);
            tasks.push(load);
            self.operates(math, a, a, value, &mut tasks);
            tasks.push(Task::Store {
                target,
                object,
                key,
                value: a,
            });
            tasks.extend(to.map(|to| Task::Emit(Op::Move { to, from: a })));
        }
        tasks.push(Task::Free(free));
        self.plan(&tasks);
    }

    /// ECMAScript §13.4 Update Expressions, whose result goes to `to` if it is asked for.
    fn update(&mut self, target: At, (by, prefix): (i8, bool), to: Option<Reg>) {
        if let Some(a) = self.plain_cell(target).filter(|a| to != Some(*a)) {
            match to.filter(|_| !prefix) {
                Some(to) => {
                    self.emit(Op::ToNumeric { to, a });
                    self.emit(Op::Increase { to: a, a: to, by });
                }
                None => {
                    self.emit(Op::Increase { to: a, a, by });
                    if let Some(to) = to {
                        self.emit(Op::Move { to, from: a });
                    }
                }
            }
            return;
        }
        let what = match prefix {
            true => "Invalid left-hand side expression in prefix operation",
            false => "Invalid left-hand side expression in postfix operation",
        };
        let free = self.free;
        let mut tasks = Vec::new();
        self.refuse_call(target, what, &mut tasks);
        let (object, key) = self.place(target, &[], &mut tasks);
        let (old, new) = (self.take(), self.take());
        let load = self.load(target, object, key, old);
        tasks.push(load);
        let was = to.filter(|_| !prefix);
        tasks.extend(was.map(|_| Task::Emit(Op::ToNumeric { to: old, a: old })));
        tasks.extend([
            Task::Emit(Op::Increase {
                to: new,
                a: old,
                by,
            }),
            Task::Store {
                target,
                object,
                key,
                value: new,
            },
        ]);
        let from = if prefix { new } else { old };
        tasks.extend(to.map(|to| Task::Emit(Op::Move { to, from })));
        tasks.push(Task::Free(free));
        self.plan(&tasks);
    }

    /// The operator on the cell `a` and what `b` comes to.
    fn operates(&mut self, math: Math, to: Reg, a: Reg, b: At, tasks: &mut Vec<Task>) {
        let op = match (math, self.int(b)) {
            (Math::Add, Some(value)) => Op::AddInt { to, a, value },
            (Math::Sub, Some(value)) => Op::SubInt { to, a, value },
            (math, Some(value)) => Op::MathInt { math, to, a, value },
            (math, None) => {
                let b = self.operand(b, &[], tasks);
                operation(math, to, a, b)
            }
        };
        tasks.push(Task::Emit(op));
    }

    /// ECMAScript §13.15.1 Static Semantics: Early Errors lets sloppy code assign to a call, which throws once the call is made.
    fn refuse_call(&mut self, target: At, what: &str, tasks: &mut Vec<Task>) {
        if matches!(self.node(target), Node::Call { .. } | Node::Eval(_)) {
            let what = Value::name(self.store.name(what).0);
            let what = self.constant(what);
            tasks.extend([Task::Effect(target), Task::Emit(Op::NoReference { what })]);
        }
    }

    /// Evaluates the object and the key of a target into cells that stay while `then` is evaluated.
    fn place(&mut self, target: At, then: &[At], tasks: &mut Vec<Task>) -> (Reg, Reg) {
        match self.node(target) {
            Node::Member { object, .. } | Node::Index { object, .. } if self.is_super(object) => {
                let (key, this) = self.super_place(target, then, tasks);
                (this, key)
            }
            Node::Member { object, .. } => (self.operand(object, then, tasks), 0),
            Node::Index { object, key } => {
                let object = self.operand(object, &[&[key], then].concat(), tasks);
                let key = self.operand(key, then, tasks);
                (object, key)
            }
            Node::PrivateMember {
                object,
                name,
                class,
            } => {
                let object = self.operand(object, then, tasks);
                (object, self.private_name(class, name, tasks))
            }
            _ => (0, 0),
        }
    }

    fn load(&mut self, target: At, object: Reg, key: Reg, to: Reg) -> Task {
        match self.node(target) {
            Node::Member { object: of, .. } | Node::Index { object: of, .. }
                if self.is_super(of) =>
            {
                Task::Emit(Op::GetSuper {
                    to,
                    home: key + 1,
                    key,
                    this: object,
                })
            }
            Node::Member { name, .. } if self.store.index(name).is_none() => {
                let site = self.site(name);
                Task::Emit(Op::GetProperty { to, object, site })
            }
            // A key that is an index is none of a shape's.
            Node::Member { name, .. } => Task::Element { to, object, name },
            Node::Index { .. } => Task::Emit(Op::GetItem { to, object, key }),
            Node::PrivateMember { .. } => Task::Emit(Op::GetPrivate { to, object, key }),
            // `refuse_call` has thrown.
            Node::Call { .. } | Node::Eval(_) => Task::Emit(Op::Move {
                to,
                from: self.undefined,
            }),
            _ => Task::Value(target, to),
        }
    }

    fn identifier(&mut self, at: At, name: Name, meaning: Meaning, to: Reg) {
        let Meaning::Binding(binding) = meaning else {
            if meaning != Meaning::Free || self.stands.is_some() {
                return self.read_name(at, to, false);
            }
            if name == Name::UNDEFINED {
                return self.emit_constant(to, Value::UNDEFINED);
            }
            let site = self.site(name);
            return self.emit(Op::GetGlobal { to, site });
        };
        self.load_binding(name, binding, to);
    }

    /// Reads a binding of this text.
    fn load_binding(&mut self, name: Name, binding: u32, to: Reg) {
        let bound = &self.script.bindings[binding as usize];
        match self.home_of(binding) {
            Some(Home::Cell(from)) => {
                if self.is_checked(binding) {
                    let name = self.constant(Value::name(name.0));
                    self.emit(Op::Initialized { a: from, name });
                }
                if to != from {
                    self.emit(Op::Move { to, from });
                }
            }
            Some(Home::Environment(index)) => {
                let up = self.up(bound.scope);
                self.emit(if bound.declared == Declared::Import {
                    Op::GetImport { to, up, index }
                } else {
                    Op::GetCell { to, up, index }
                });
            }
            None => unreachable!("a binding is used inside its open scope"),
        }
    }

    fn value(&mut self, at: At, to: Reg) {
        let free = self.free;
        let mut tasks = std::mem::take(&mut self.spare);
        match self.enter_node(at) {
            _ if let Some(value) = self.literal(at) => match value.as_int() {
                Some(value) => self.emit(Op::Int { to, value }),
                None => self.emit_constant(to, value),
            },
            Node::Identifier { name, meaning } => self.identifier(at, name, meaning, to),
            Node::Function(function) => self.closure(function, to),
            Node::Member { object: of, .. } | Node::Index { object: of, .. }
                if self.is_super(of) =>
            {
                let (object, key) = self.place(at, &[], &mut tasks);
                let load = self.load(at, object, key, to);
                tasks.push(load);
            }
            Node::PrivateMember { .. } => {
                let (object, key) = self.place(at, &[], &mut tasks);
                let load = self.load(at, object, key, to);
                tasks.push(load);
            }
            Node::Member { object, .. } => {
                let object = self.operand(object, &[], &mut tasks);
                let load = self.load(at, object, 0, to);
                tasks.push(load);
            }
            Node::Index { object, key } => {
                let object = self.operand(object, &[key], &mut tasks);
                let key = self.operand(key, &[], &mut tasks);
                tasks.push(Task::Emit(Op::GetItem { to, object, key }));
            }
            Node::Math { math, a, b } => {
                // A number that stands on the left asks nothing, so where the order says nothing it may as well stand on the right.
                let turns = matches!(math, Math::Mul | Math::And | Math::Or | Math::Xor)
                    && self.int(b).is_none()
                    && self.int(a).is_some();
                let (a, b) = if turns { (b, a) } else { (a, b) };
                let a = self.operand(a, &[b], &mut tasks);
                self.operates(math, to, a, b, &mut tasks);
            }
            Node::Compare { compare, a, b } => {
                let (compare, a, b) = self.literal_last(compare, a, b);
                let a = self.operand(a, &[b], &mut tasks);
                let op = match self.near_constant(b) {
                    Some(index) => Op::CompareConstant {
                        compare,
                        to,
                        a,
                        index,
                    },
                    None => {
                        let b = self.operand(b, &[], &mut tasks);
                        Op::Compare { compare, to, a, b }
                    }
                };
                tasks.push(Task::Emit(op));
            }
            Node::Unary { unary, a } => {
                if unary == Unary::TypeOf
                    && matches!(self.node(a), Node::Identifier { .. })
                    && self.binding(a).is_none()
                {
                    self.read_name(a, to, true);
                    return self.emit(Op::TypeOf { to, a: to });
                }
                if unary == Unary::Delete {
                    return self.delete(a, to);
                }
                let a = self.operand(a, &[], &mut tasks);
                tasks.push(match unary {
                    Unary::Not => Task::Emit(Op::Not { to, a }),
                    Unary::Negate => Task::Emit(Op::Negate { to, a }),
                    Unary::Plus => Task::Emit(Op::ToNumber { to, a }),
                    Unary::BitNot => Task::Emit(Op::BitNot { to, a }),
                    Unary::TypeOf => Task::Emit(Op::TypeOf { to, a }),
                    Unary::Void => Task::Value(0, to),
                    Unary::Delete => unreachable!("just asked"),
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
            } => return self.compound(math, target, value, Some(to)),
            Node::Update { target, by, prefix } => {
                return self.update(target, (by, prefix), Some(to));
            }
            Node::Call { callee, arguments } => {
                let from = self.take();
                self.take();
                tasks.push(Task::Callee(callee, from));
                let call = match self.arguments(arguments, &mut tasks) {
                    Some(count) => Op::Call {
                        to,
                        from,
                        count,
                        is_bare: self.is_bare(callee),
                    },
                    None => {
                        tasks.extend(self.no_this(callee, from));
                        Op::CallWith { to, from }
                    }
                };
                tasks.push(Task::Emit(call));
            }
            Node::New { callee, arguments } => {
                let from = self.take();
                let new_target = self.take();
                tasks.push(Task::Value(callee, from));
                match self.arguments(arguments, &mut tasks) {
                    Some(count) => tasks.push(Task::Emit(Op::New { to, from, count })),
                    None => tasks.extend([
                        Task::Emit(Op::Move {
                            to: new_target,
                            from,
                        }),
                        Task::Emit(Op::ConstructWith { to, from }),
                    ]),
                }
            }
            Node::Object(list) => return self.object(list, to),
            Node::Array(list) => return self.array(list, to),
            Node::Spread(_) => unreachable!("a spread is an element's"),
            Node::Class(class) => return self.class(class, to),
            Node::Eval(eval) => {
                let of = self.script.evals[eval as usize];
                let from = self.take();
                self.take();
                tasks.push(Task::Callee(of.callee, from));
                // More than any count of cells is an array of them.
                let count = self.arguments(of.arguments, &mut tasks);
                let count = count.unwrap_or(SPREADS);
                tasks.extend(self.no_this(of.callee, from));
                tasks.push(Task::Emit(Op::Eval {
                    to,
                    from,
                    count,
                    eval,
                }));
            }
            Node::BigInt(digits) => {
                let site = self.site(digits);
                self.emit(Op::BigInt { to, site });
            }
            Node::Regexp(regexp) => self.emit(Op::Regexp { to, regexp }),
            Node::Template(list) => return self.template(list, to),
            Node::Tagged { tag, parts } => {
                let from = self.take();
                self.take();
                let object = self.take();
                let template = self.script.bare(at);
                tasks.extend([
                    Task::Callee(tag, from),
                    Task::Emit(Op::TemplateObject {
                        to: object,
                        template,
                    }),
                ]);
                let is_value = |at: &At| !matches!(self.node(*at), Node::Piece { .. });
                let values: Vec<At> = self.items(parts).iter().copied().filter(is_value).collect();
                if values.len() < MOST_ARGUMENTS as usize {
                    for value in &values {
                        let cell = self.take();
                        tasks.push(Task::Value(*value, cell));
                    }
                    let count = values.len() as u8 + 1;
                    tasks.push(Task::Emit(Op::Call {
                        to,
                        from,
                        count,
                        is_bare: self.is_bare(tag),
                    }));
                } else {
                    // An array of the arguments stands in the cell of the first.
                    let (array, value) = (object, self.take());
                    tasks.extend([
                        Task::Emit(Op::Move {
                            to: value,
                            from: object,
                        }),
                        Task::Emit(Op::Array {
                            to: array,
                            from: value,
                            count: 1,
                        }),
                    ]);
                    for at in values {
                        tasks.extend([
                            Task::Value(at, value),
                            Task::Emit(Op::Push { array, value }),
                        ]);
                    }
                    tasks.extend(self.no_this(tag, from));
                    tasks.push(Task::Emit(Op::CallWith { to, from }));
                }
            }
            Node::Chain(end) => return self.chain(Task::Value(end, to), to, to),
            Node::SuperCall { names, arguments } => return self.super_call(names, arguments, to),
            Node::In { a, b } => {
                if let Node::PrivateName { name, class } = self.node(a) {
                    let object = self.operand(b, &[], &mut tasks);
                    let key = self.private_name(class, name, &mut tasks);
                    tasks.push(Task::Emit(Op::HasPrivate { to, object, key }));
                } else {
                    let a = self.operand(a, &[b], &mut tasks);
                    let b = self.operand(b, &[], &mut tasks);
                    tasks.push(Task::Emit(Op::In { to, a, b }));
                }
            }
            Node::InstanceOf { a, b } => {
                let a = self.operand(a, &[b], &mut tasks);
                let b = self.operand(b, &[], &mut tasks);
                tasks.push(Task::Emit(Op::InstanceOf { to, a, b }));
            }
            Node::Yield(value) => return self.yields(value, to),
            Node::YieldAll(value) => return self.yields_all(value, to),
            Node::Await(value) => {
                let a = self.operand(value, &[], &mut tasks);
                tasks.push(Task::Emit(Op::Await { to, a }));
            }
            Node::LogicalAssign {
                logical,
                target,
                value,
            } => {
                self.refuse_call(target, IN_ASSIGNMENT, &mut tasks);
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
            Node::ImportMeta => tasks.push(Task::Emit(Op::ImportMeta { to })),
            Node::ImportCall { specifier, options } => {
                let (a, b) = (self.take(), self.take());
                let options = match options {
                    0 => Task::Emit(Op::Move {
                        to: b,
                        from: self.undefined,
                    }),
                    options => Task::Value(options, b),
                };
                tasks.extend([
                    Task::Value(specifier, a),
                    options,
                    Task::Emit(Op::Import { to, a }),
                ]);
            }
            node => unreachable!("{node:?} is no expression"),
        }
        tasks.push(Task::Free(free));
        self.plan(&tasks);
        tasks.clear();
        self.spare = tasks;
    }

    fn int(&self, at: At) -> Option<i32> {
        self.literal(at)?.as_int()
    }

    /// The arguments into the cells that are free next, and how many, or none where an array in the first of these holds
    /// them.
    fn arguments(&mut self, list: List, tasks: &mut Vec<Task>) -> Option<u8> {
        let spreads = |at: &At| matches!(self.node(*at), Node::Spread(_));
        if list.count <= MOST_ARGUMENTS && !self.items(list).iter().any(spreads) {
            for i in 0..list.count {
                let cell = self.take();
                tasks.push(Task::Value(self.items(list)[i as usize], cell));
            }
            return Some(list.count as u8);
        }
        let array = self.take();
        self.elements_into(list, array, true, tasks);
        None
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
            Node::Comma(list) => {
                let (last, before) = self.items(list).split_last().expect("two or more");
                tasks.extend(before.iter().map(|a| Task::Effect(*a)));
                tasks.push(Task::Test {
                    at: *last,
                    when,
                    to,
                });
            }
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
                let (compare, a, b) = self.literal_last(compare, a, b);
                let a = self.operand(a, &[b], &mut tasks);
                let (compare, when) = match compare {
                    Compare::StrictNotEqual => (Compare::StrictEqual, !when),
                    compare => (compare, when),
                };
                if let Some(index) = self.near_constant(b) {
                    tasks.push(Task::Jump(if when {
                        Op::JumpIfConstant {
                            compare,
                            a,
                            index,
                            at: to,
                        }
                    } else {
                        Op::JumpUnlessConstant {
                            compare,
                            a,
                            index,
                            at: to,
                        }
                    }));
                    tasks.push(Task::Free(free));
                    return self.plan(&tasks);
                }
                let b = self.operand(b, &[], &mut tasks);
                tasks.push(Task::Jump(match (compare, when) {
                    (Compare::Less, true) => Op::JumpLess { a, b, at: to },
                    (Compare::Less, false) => Op::JumpNotLess { a, b, at: to },
                    (Compare::StrictEqual, true) => Op::JumpStrictEqual { a, b, at: to },
                    (Compare::StrictEqual, false) => Op::JumpNotStrictEqual { a, b, at: to },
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

/// The comparison that says of `b` and `a` what this one says of `a` and `b`.
fn turned(compare: Compare) -> Compare {
    match compare {
        Compare::Less => Compare::Greater,
        Compare::LessEqual => Compare::GreaterEqual,
        Compare::Greater => Compare::Less,
        Compare::GreaterEqual => Compare::LessEqual,
        same => same,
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
