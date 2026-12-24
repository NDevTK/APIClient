//! The interpreter. It keeps nothing between two instructions but the frame: a rest writes where the function goes on
//! into it, and any world of the instance can be run from there, by any thread.

use crate::machine::{self, Machine, Next, Step, Unit};
use crate::measure;
use crate::object::{Class, Environment, More, Object, ObjectValue, Realm, array, function, tag};
use crate::operate::{self, Kind};
use crate::origin::Bound;
use crate::reads::{self, Read};
use crate::store::{ENUMERABLE, Name, PLAIN, ShapeId, Store, WRITABLE};
use crate::text;
use crate::unknown::{self, Path, Question, as_unknown, ask};
use renderer_base::Work;
use renderer_content::code::{Code, Compare, Math, Op, Reg, cell};
use renderer_content::tree::FunctionKind;
use renderer_heap::{FRAME, List, Mem, Ref, Stack, Value};
use std::cmp::Ordering;

/// Why the interpreter came back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rest {
    /// The work given is done.
    Quantum,
    /// Enough was made for a trace.
    Full,
    /// The first frame returned.
    Done(Value),
    /// Nothing caught what was thrown.
    Thrown(Value),
    /// The instruction calls a function whose code of this number is to be made first: it runs again then. The path is
    /// charged nothing for it, as it paid for the whole text when it evaluated that.
    Missing(u32),
    /// The instruction asks what the path has not settled: it runs again once `Path::answer` said how the path goes on.
    /// `likely` is the answer the values' examples give.
    Fork {
        code: u32,
        at: u32,
        question: Question,
        likely: Option<bool>,
    },
    /// The path reads `source`, for a driver that asked for it with [`Interpreter::asks_sources`]. The read goes on with
    /// `example`, what the page itself would find there, if any, or with what [`machine::give`] puts in its place.
    Source { source: Name, example: Value },
    /// A native function that the host has is called with this value; or with a hole, where a script has ended that the host ran on
    /// top of it, and `threw` says whether by a throw that nothing caught. It returns what [`machine::answer`] says.
    Host {
        call: Name,
        value: Value,
        threw: bool,
        /// Where the call stands.
        code: u32,
        at: u32,
    },
}

/// Why an instruction did nothing yet, so that it runs again.
enum Before {
    Question(Question),
    Missing(u32),
}

/// Why the frames on top of the stack stopped running.
enum Leave {
    Rest(Rest),
    /// Another frame stands on top.
    Frames,
    /// A machine is to run on these operands.
    Call(Machine, [Value; 3]),
    Throw(Value),
}

/// What a property site met last: a thread's own, so that a path cannot tell whether it stood.
#[derive(Clone, Copy)]
struct Seen {
    shape: ShapeId,
    how: How,
    cell: u32,
    /// For a property of a prototype: the object's prototype, and the prototype's own if the property is there.
    first: Ref<Object>,
    first_shape: ShapeId,
    second: Ref<Object>,
    second_shape: ShapeId,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    Nothing,
    Own,
    First,
    Second,
    /// The key was added, which led to the shape in `first_shape`.
    Added,
}

/// Where a property's name is found at run time, no site remembers it.
const NO_SITE: u32 = u32::MAX;
const NO_SHAPE: ShapeId = ShapeId(u32::MAX);
const UNSEEN: Seen = Seen {
    shape: NO_SHAPE,
    how: How::Nothing,
    cell: 0,
    first: Ref::NONE,
    first_shape: NO_SHAPE,
    second: Ref::NONE,
    second_shape: NO_SHAPE,
};

/// The interpreter of a thread: the store it reads and what it remembers of it.
pub struct Interpreter<'s> {
    pub store: &'s Store,
    seen: Vec<Seen>,
    /// The shapes every function, array and object without keys begins with.
    roots: [ShapeId; 4],
    /// What `print` was given.
    pub printed: Vec<String>,
    /// Whether a run rests at each read of a source.
    pub asks_sources: bool,
}

/// What a native function comes to: its result, or a machine that finds it.
pub enum Answer {
    Now(Value),
    Run(Machine, [Value; 3]),
}

/// A native function: the arguments, and `this` before them, lie in the cells of the caller's frame.
type Native = fn(&mut Interpreter<'_>, &mut Mem, &[Value]) -> Answer;

/// Whose property a native function is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Home {
    Global,
    StringPrototype,
}

const NATIVES: &[(Home, Name, Native)] = &[
    (Home::Global, Name::PRINT, |interpreter, mem, arguments| {
        let texts: Vec<_> = arguments[1..]
            .iter()
            .map(|v| interpreter.show(mem, *v))
            .collect();
        interpreter.printed.push(texts.join(" "));
        Answer::Now(Value::UNDEFINED)
    }),
    // `unknown(source, example)`: what a page would read from outside, for a script that has no page.
    (Home::Global, Name::UNKNOWN, |_, _, arguments| {
        let example = arguments.get(2).copied().unwrap_or(Value::HOLE);
        Answer::Run(Machine::ReadSource, [arguments[1], example, Value::HOLE])
    }),
    // ECMAScript §19.2.6.2 decodeURIComponent ( encodedURIComponent ).
    (
        Home::Global,
        Name::DECODE_URI_COMPONENT,
        |_, _, arguments| {
            Answer::Run(
                Machine::Decode,
                [first(arguments), Value::HOLE, Value::HOLE],
            )
        },
    ),
    // HTML §8.4.3 document.write(), and what the program of an attack calls to say that it runs.
    (Home::Global, Name::WRITE, |_, _, arguments| {
        Answer::Run(
            Machine::Host,
            [Value::name(Name::WRITE.0), first(arguments), Value::HOLE],
        )
    }),
    (Home::Global, Name::FIRED, |_, _, arguments| {
        Answer::Run(
            Machine::Host,
            [Value::name(Name::FIRED.0), first(arguments), Value::HOLE],
        )
    }),
    // ECMAScript §22.1.3.3 String.prototype.charCodeAt ( pos ).
    (
        Home::StringPrototype,
        Name::CHAR_CODE_AT,
        |interpreter, mem, arguments| {
            let (this, index) = (arguments[0], position(arguments.get(1), 0));
            let index = if (0.0..4294967295.0).contains(&index) {
                index as u32
            } else {
                u32::MAX
            };
            interpreter.unit_at(mem, this, index, Unit::Code)
        },
    ),
    // ECMAScript §22.1.3.23 String.prototype.slice ( start, end ).
    (
        Home::StringPrototype,
        Name::SLICE,
        |interpreter, mem, arguments| {
            let (store, this) = (interpreter.store, arguments[0]);
            let place = |v: Option<&Value>, otherwise| match v {
                None | Some(&Value::UNDEFINED) => otherwise,
                v => {
                    let at = position(v, 0);
                    // A text has fewer units than an `u32` counts.
                    if at < 0.0 {
                        Bound::End(-at as u32)
                    } else {
                        Bound::Start(at as u32)
                    }
                }
            };
            let from = place(arguments.get(1), Bound::Start(0));
            let to = place(arguments.get(2), Bound::End(0));
            Answer::Now(text::cut_at(store, mem, this, from, to))
        },
    ),
    // ECMAScript §22.1.3.9 String.prototype.indexOf ( searchString, position ), from the start of a text.
    (
        Home::StringPrototype,
        Name::INDEX_OF,
        |interpreter, mem, arguments| {
            let units = |v| {
                let text = text::whole(interpreter.store, mem, v);
                text.units().collect::<Vec<_>>()
            };
            let (this, sought) = (units(arguments[0]), units(arguments[1]));
            let mut at = 0..(this.len() + 1).saturating_sub(sought.len());
            let at = at.find(|at| this[*at..].starts_with(&sought));
            Answer::Now(at.map_or(Value::int(-1), |at| Value::int(at as i32)))
        },
    ),
    (
        Home::StringPrototype,
        Name::INCLUDES,
        |interpreter, mem, arguments| {
            Answer::Now(Value::boolean(stands(
                interpreter.store,
                mem,
                arguments,
                |a, b| a.contains(b),
            )))
        },
    ),
    (
        Home::StringPrototype,
        Name::STARTS_WITH,
        |interpreter, mem, arguments| {
            Answer::Now(Value::boolean(stands(
                interpreter.store,
                mem,
                arguments,
                |a, b| a.starts_with(b),
            )))
        },
    ),
    (
        Home::StringPrototype,
        Name::ENDS_WITH,
        |interpreter, mem, arguments| {
            Answer::Now(Value::boolean(stands(
                interpreter.store,
                mem,
                arguments,
                |a, b| a.ends_with(b),
            )))
        },
    ),
    (Home::StringPrototype, Name::SPLIT, |_, _, arguments| {
        Answer::Run(Machine::Split, [arguments[0], arguments[1], Value::HOLE])
    }),
];

/// §22.1.3.8, .24 and .7 on known texts that are short and well formed: scripts of the tests ask no more yet.
fn stands(store: &Store, mem: &Mem, arguments: &[Value], how: fn(&str, &str) -> bool) -> bool {
    let text = |v| text::whole(store, mem, v).to_string();
    how(&text(arguments[0]), &text(arguments[1]))
}

fn first(arguments: &[Value]) -> Value {
    arguments.get(1).copied().unwrap_or(Value::UNDEFINED)
}

/// ECMAScript §7.1.5 ToIntegerOrInfinity ( argument ), or `otherwise` for an argument not given.
fn position(v: Option<&Value>, otherwise: u32) -> f64 {
    match v {
        None | Some(&Value::UNDEFINED) => f64::from(otherwise),
        Some(v) => {
            let v = operate::numeric(*v)
                .as_number()
                .expect("ToNumeric gives a number");
            if v.is_nan() { 0.0 } else { v.trunc() }
        }
    }
}

impl<'s> Interpreter<'s> {
    pub fn new(store: &'s Store) -> Interpreter<'s> {
        let ordinary = store.root(0);
        let mut function = store.root(function::OWN);
        for (name, attributes) in [
            (Name::LENGTH, 4),
            (Name::NAME, 4),
            (Name::PROTOTYPE, WRITABLE),
        ] {
            function = store.grown(function, name, attributes);
        }
        let array = store.root(array::OWN);
        let prototype = store.grown(ordinary, Name::CONSTRUCTOR, PLAIN & !ENUMERABLE);
        Interpreter {
            store,
            seen: Vec::new(),
            roots: [ordinary, function, array, prototype],
            printed: Vec::new(),
            asks_sources: false,
        }
    }

    /// A path that has run nothing, in a new realm: ECMAScript §9.3.1 InitializeHostDefinedRealm ( ), with the few
    /// intrinsics that are built.
    pub fn path(&self, mem: &mut Mem) -> Ref<Path> {
        let ordinary = self.roots[0];
        let (object_prototype, _) = Object::make(mem, Class::Ordinary, ordinary, Ref::NONE, 8);
        let under =
            |mem: &mut Mem, prototype| Object::make(mem, Class::Ordinary, ordinary, prototype, 4).0;
        let function_prototype = under(mem, object_prototype);
        let array_prototype = under(mem, object_prototype);
        let string_prototype = under(mem, object_prototype);
        let error_prototype = under(mem, object_prototype);
        let type_error_prototype = under(mem, error_prototype);
        let reference_error_prototype = under(mem, error_prototype);
        let global = under(mem, object_prototype);
        for (prototype, name) in [
            (error_prototype, Name::ERROR),
            (type_error_prototype, Name::TYPE_ERROR),
            (reference_error_prototype, Name::REFERENCE_ERROR),
        ] {
            self.define(
                mem,
                prototype,
                Name::NAME,
                Value::name(name.0),
                PLAIN & !ENUMERABLE,
            );
        }
        for (i, (home, name, _)) in NATIVES.iter().enumerate() {
            let shape = self.store.root(1);
            let (r, native) = Object::make(mem, Class::Native, shape, function_prototype, 2);
            *native.near_mut(0).expect("a new object's first cell") = Value::int(i as i32);
            let home = match home {
                Home::Global => global,
                Home::StringPrototype => string_prototype,
            };
            self.define(mem, home, *name, Value::object(r), PLAIN & !ENUMERABLE);
        }
        let (r, realm) = mem.make::<Realm>(0);
        realm.global = global;
        realm.object_prototype = object_prototype;
        realm.function_prototype = function_prototype;
        realm.array_prototype = array_prototype;
        realm.string_prototype = string_prototype;
        realm.error_prototype = error_prototype;
        realm.type_error_prototype = type_error_prototype;
        realm.reference_error_prototype = reference_error_prototype;
        let (path, new) = mem.make::<Path>(0);
        new.realm = r;
        path
    }

    /// The value of the global object's own property `name`, for who runs the script.
    pub fn global(&mut self, mem: &mut Mem, path: Ref<Path>, name: Name) -> Value {
        let realm = mem.get(path).realm;
        let global = mem.get(realm).global;
        self.get(mem, realm, global, name, NO_SITE)
            .unwrap_or(Value::UNDEFINED)
    }

    /// Puts the frame of the script `code` on the stack, where `run` finds it: an empty one, or one with a function of the host
    /// on top, which goes on behind the script.
    pub fn enter(&self, mem: &mut Mem, stack: &mut Stack, path: Ref<Path>, code: u32) {
        let realm = mem.get(path).realm;
        let function = self.closure(mem, realm, code, Ref::NONE);
        stack.push(
            mem,
            self.store.code(code).frame as usize,
            Value::UNDEFINED,
            0,
            0,
            1,
        );
        let frame = stack.frame();
        frame[cell::PC as usize] = Value::int(0);
        frame[cell::ENVIRONMENT as usize] = environment(Ref::NONE);
        frame[cell::FUNCTION as usize] = Value::object(function);
        frame[cell::THIS as usize] = Value::object(mem.get(realm).global);
    }

    fn closure(
        &self,
        mem: &mut Mem,
        realm: Ref<Realm>,
        code: u32,
        outer: Ref<Environment>,
    ) -> Ref<Object> {
        let prototype = mem.get(realm).function_prototype;
        let (r, object) = Object::make(
            mem,
            Class::Function,
            self.roots[1],
            prototype,
            function::ROOM,
        );
        *object.near_mut(function::CODE).expect("room for its own") = Value::int(code as i32);
        *object
            .near_mut(function::ENVIRONMENT)
            .expect("room for its own") = environment(outer);
        r
    }

    /// The cell of an own data property, whose value is a hole while nobody asked for it.
    fn own(&self, mem: &Mem, r: Ref<Object>, name: Name) -> Option<u32> {
        self.store
            .find(mem.get(r).shape(), name)
            .map(|(cell, _)| cell)
    }

    /// Adds or overwrites an own property.
    fn define(&self, mem: &mut Mem, r: Ref<Object>, name: Name, value: Value, attributes: u8) {
        let shape = mem.get(r).shape();
        let cell = match self.store.find(shape, name) {
            Some((cell, _)) => cell,
            None => {
                let grown = self.store.grown(shape, name, attributes);
                Object::set_shape(mem, r, grown);
                self.store.shape(grown).cells - 1
            }
        };
        Object::set_cell(mem, r, cell, value);
    }

    /// The value of a cell the engine fills when it is first asked for: ECMAScript §10.2.9 SetFunctionName, §10.2.10
    /// SetFunctionLength and §10.2.5 MakeConstructor, whose results the function's code says.
    #[cold]
    fn fill(&self, mem: &mut Mem, realm: Ref<Realm>, r: Ref<Object>, index: u32) -> Value {
        let object = mem.get(r);
        assert!(
            object.is(Class::Function),
            "only a function has cells that are filled when they are asked for"
        );
        let code = object
            .near(function::CODE)
            .and_then(Value::as_int)
            .expect("a function has its code");
        // Its text says all three, so its code need not be made for them.
        let (source, function) = self.store.source_of(code as u32);
        let function = &source.tree.functions[function as usize];
        let value = match index {
            function::LENGTH => Value::number(f64::from(function.length)),
            function::NAME => Value::name(function.name.0),
            function::PROTOTYPE if function.kind == FunctionKind::Arrow => Value::UNDEFINED,
            function::PROTOTYPE => {
                let above = mem.get(realm).object_prototype;
                let (prototype, new) = Object::make(mem, Class::Ordinary, self.roots[3], above, 4);
                *new.near_mut(0).expect("a new object's first cell") = Value::object(r);
                Value::object(prototype)
            }
            _ => panic!(
                "a hole in the cell {index} of a function: only its own three are filled late"
            ),
        };
        Object::set_cell(mem, r, index, value);
        value
    }

    /// ECMAScript §10.1.8.1 OrdinaryGet ( O, P, Receiver ), for data properties, and what the site remembers of it, if
    /// it is not `NO_SITE`.
    #[inline(never)]
    fn get(
        &mut self,
        mem: &mut Mem,
        realm: Ref<Realm>,
        from: Ref<Object>,
        name: Name,
        site: u32,
    ) -> Option<Value> {
        let shape = mem.get(from).shape();
        let (mut at, mut depth) = (from, 0);
        let mut first = (Ref::NONE, NO_SHAPE);
        loop {
            let object = mem.get(at);
            if depth == 1 {
                first = (at, object.shape());
            }
            if object.is(Class::Array) && name == Name::LENGTH {
                return Some(Value::number(f64::from(elements(mem, at).len())));
            }
            if let Some(cell) = self.own(mem, at, name) {
                let value = Object::cell(mem, at, cell);
                if value == Value::HOLE {
                    return Some(self.fill(mem, realm, at, cell));
                }
                let Some(seen) = self.seen.get_mut(site as usize) else {
                    return Some(value);
                };
                *seen = Seen {
                    shape,
                    how: [How::Own, How::First, How::Second]
                        .get(depth)
                        .copied()
                        .unwrap_or(How::Nothing),
                    cell,
                    first: first.0,
                    first_shape: first.1,
                    second: at,
                    second_shape: mem.get(at).shape(),
                };
                return Some(value);
            }
            at = object.prototype.some()?;
            depth += 1;
        }
    }

    /// ECMAScript §10.1.9.2 OrdinarySetWithOwnDescriptor ( O, P, V, Receiver, ownDesc ) for data properties.
    ///
    /// Residual: attributes are not asked, since nothing built makes a property that is not writable. The diff that
    /// builds Object.defineProperty asks them here; until then an assignment to a read-only property would succeed.
    #[inline(never)]
    fn set(&mut self, mem: &mut Mem, r: Ref<Object>, name: Name, value: Value, site: u32) {
        let shape = mem.get(r).shape();
        let mut seen = Seen { shape, ..UNSEEN };
        if let Some((cell, _)) = self.store.find(shape, name) {
            (seen.how, seen.cell) = (How::Own, cell);
        } else {
            let grown = self.store.grown(shape, name, PLAIN);
            (seen.how, seen.cell, seen.first_shape) =
                (How::Added, self.store.shape(grown).cells - 1, grown);
            Object::set_shape(mem, r, grown);
        }
        Object::set_cell(mem, r, seen.cell, value);
        if let Some(remembered) = self.seen.get_mut(site as usize) {
            *remembered = seen;
        }
    }

    /// An Error of the realm with `text` as its message: ECMAScript §20.5.6 NativeError Object Structure.
    #[cold]
    fn error(&self, mem: &mut Mem, prototype: Ref<Object>, text: &str) -> Value {
        let (r, _) = Object::make(mem, Class::Error, self.roots[0], prototype, 2);
        let message = Value::name(self.store.name(text).0);
        self.define(mem, r, Name::MESSAGE, message, PLAIN & !ENUMERABLE);
        Value::object(r)
    }

    fn type_error(&self, mem: &mut Mem, realm: Ref<Realm>, text: &str) -> Value {
        let prototype = mem.get(realm).type_error_prototype;
        self.error(mem, prototype, text)
    }

    /// What `print` and a message write for a value: ECMAScript §20.5.3.4 Error.prototype.toString for an error, and
    /// otherwise as `text`.
    fn show(&self, mem: &Mem, v: Value) -> String {
        if let Some(r) = as_unknown(v) {
            let source = mem
                .get(r)
                .source()
                .map_or(String::new(), |name| self.store.text(name).to_string());
            let example = unknown::example(mem, v).map_or(String::new(), |v| self.text(mem, v));
            return format!("unknown({source}) {example}").trim_end().to_owned();
        }
        let Some(r) = v.as_object().filter(|r| mem.get(*r).is(Class::Error)) else {
            return self.text(mem, v);
        };
        let part = |name| {
            let mut at = Some(r);
            while let Some(r) = at {
                if let Some(cell) = self.own(mem, r, name) {
                    return self.text(mem, Object::cell(mem, r, cell));
                }
                at = mem.get(r).prototype.some();
            }
            String::new()
        };
        format!("{}: {}", part(Name::NAME), part(Name::MESSAGE))
    }

    /// ECMAScript §7.1.17 ToString ( argument ) of a primitive. An object's own conversion runs the page's code, which only
    /// a step machine can, so an object has one text here whatever it is.
    fn text(&self, mem: &Mem, v: Value) -> String {
        match operate::kind(v) {
            Kind::Undefined => "undefined".to_owned(),
            Kind::Null => "null".to_owned(),
            Kind::Boolean(v) => v.to_string(),
            Kind::Number(v) => operate::number_text(v),
            Kind::Text(v) => text::whole(self.store, mem, v).to_string(),
            Kind::Object(_) => "[object Object]".to_owned(),
            Kind::Unknown(_) => "[unknown]".to_owned(),
        }
    }

    /// Runs the world's frames until the work given is done, enough was made for a trace, or no frame is left.
    pub fn run(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        path: Ref<Path>,
        work: &mut Work,
    ) -> Rest {
        self.seen.resize(self.store.site_count(), UNSEEN);
        loop {
            let machine = stack.frame()[machine::cell::MACHINE as usize].as_int();
            let leave = match machine {
                Some(machine) => self.drive(mem, stack, path, work, Machine::of(machine)),
                None => self.execute(mem, stack, path, work),
            };
            match leave {
                Leave::Rest(rest) => return rest,
                Leave::Frames => {}
                Leave::Call(machine, operands) => {
                    let (code, at) = place(mem, stack.frame());
                    stack.push(mem, Machine::CELLS, Value::HOLE, 0, 0, 1);
                    let frame = &mut stack.frame()[1..Machine::CELLS];
                    frame.copy_from_slice(&machine::frame(machine, &operands)[1..Machine::CELLS]);
                    let frame = stack.frame();
                    frame[machine::cell::CODE as usize] = Value::int(code as i32);
                    frame[machine::cell::AT as usize] = Value::int(at as i32);
                }
                Leave::Throw(value) => {
                    if !self.unwind(mem, stack, value) {
                        return Rest::Thrown(value);
                    }
                }
            }
        }
    }

    /// ECMAScript §6.2.4 The Completion Record Specification Type: looks for the handler of a throw, frame by frame.
    /// Whether there is one, at which the running frame then goes on.
    #[cold]
    fn unwind(&self, mem: &mut Mem, stack: &mut Stack, value: Value) -> bool {
        loop {
            let frame = stack.frame();
            if machine::is_host(frame) {
                // A script that the host ran on top of its function: what it throws is reported and goes no further.
                frame[machine::cell::RESULT as usize] = Value::HOLE;
                return true;
            }
            if frame[machine::cell::MACHINE as usize].as_int().is_none() {
                let code = self.store.code(running(mem, frame));
                let at = resting(frame) as u32 - 1;
                let handler = code.handlers.iter().find(|h| h.from <= at && at < h.to);
                if let Some(handler) = handler {
                    frame[handler.value as usize] = value;
                    frame[cell::PC as usize] = Value::int(handler.at as i32);
                    return true;
                }
            }
            let first = stack.at_first();
            stack.pop(mem);
            if first {
                return false;
            }
        }
    }

    /// Runs the machine on top of the stack until it returns, calls another or the work is done.
    fn drive(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        path: Ref<Path>,
        work: &mut Work,
        machine: Machine,
    ) -> Leave {
        let value = loop {
            if work.is_done() {
                return Leave::Rest(Rest::Quantum);
            }
            if mem.full() {
                return Leave::Rest(Rest::Full);
            }
            let mut step = Step {
                interpreter: self,
                mem,
                frame: stack.frame(),
                work,
                path,
            };
            match machine.step(&mut step) {
                Next::More => {}
                Next::Return(value) => break value,
                Next::Call(machine, operands) => return Leave::Call(machine, operands),
                Next::Ask(question) => match decide(self.store, mem, path, &question) {
                    // The step runs again; a unit of work is for that it was asked.
                    Decided::No | Decided::Yes => work.charge(1),
                    Decided::Not => {
                        let likely = question.likely(self.store, mem);
                        let (code, at) = place(mem, stack.frame());
                        return Leave::Rest(Rest::Fork {
                            code,
                            at,
                            question,
                            likely,
                        });
                    }
                },
                Next::Throw(value) => return Leave::Throw(value),
                Next::Host { call, value } => {
                    let threw = stack.frame()[machine::cell::RESULT as usize] == Value::HOLE;
                    let (code, at) = place(mem, stack.frame());
                    return Leave::Rest(Rest::Host {
                        call,
                        value,
                        threw,
                        code,
                        at,
                    });
                }
                Next::Source { source, example } => {
                    return Leave::Rest(Rest::Source { source, example });
                }
            }
        };
        stack.pop(mem);
        let frame = stack.frame();
        if frame[machine::cell::MACHINE as usize].as_int().is_some() {
            frame[machine::cell::RESULT as usize] = value;
            return Leave::Frames;
        }
        // The instruction that ran the machine says what its result is for.
        let ops = &self.store.code(running(mem, frame)).ops;
        let (to, jump) = match ops[resting(frame) - 1] {
            Op::Compare { to, .. } | Op::GetItem { to, .. } | Op::Call { to, .. } => {
                (Some(to), None)
            }
            Op::JumpStrictEqual { at, .. } | Op::JumpIf { at, .. } | Op::JumpLess { at, .. } => {
                (None, (value == Value::TRUE).then_some(at))
            }
            Op::JumpNotStrictEqual { at, .. }
            | Op::JumpUnless { at, .. }
            | Op::JumpNotLess { at, .. } => (None, (value != Value::TRUE).then_some(at)),
            op => unreachable!("{op:?} runs no machine"),
        };
        if let Some(to) = to {
            frame[to as usize] = value;
        }
        if let Some(at) = jump {
            frame[cell::PC as usize] = Value::int(at as i32);
        }
        Leave::Frames
    }

    /// Runs the function on top of the stack and those it calls, until something else has to be done.
    fn execute(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        path: Ref<Path>,
        work: &mut Work,
    ) -> Leave {
        let realm = mem.get(path).realm;
        let store = self.store;
        // Counted here and charged at the end, so that the count stays in a register of the machine.
        let begun = work.left();
        let mut left = begun;
        let mut code: &Code = store.code(running(mem, stack.frame()));
        let mut frame: &mut [Value; FRAME] = stack.frame();
        let mut pc = resting(frame);

        macro_rules! rest {
            ($why:expr) => {
                break Ok(Leave::Rest($why))
            };
        }
        macro_rules! throw {
            ($value:expr) => {
                break Ok(Leave::Throw($value))
            };
        }
        macro_rules! machine {
            ($machine:expr, $operands:expr) => {
                break Ok(Leave::Call($machine, $operands))
            };
        }
        macro_rules! type_error {
            ($($text:tt)*) => { throw!(self.type_error(mem, realm, &format!($($text)*))) };
        }
        macro_rules! jump {
            ($when:expr, $at:expr) => {
                if $when {
                    pc = $at as usize;
                }
            };
        }
        macro_rules! at {
            ($reg:expr) => {
                frame[$reg as usize]
            };
        }
        // The answer to a question, or the end of the run at this instruction: see below the loop.
        macro_rules! answer {
            ($question:expr) => {{
                let question = $question;
                match decide(store, mem, path, &question) {
                    Decided::No => false,
                    Decided::Yes => true,
                    Decided::Not => break Err(Before::Question(question)),
                }
            }};
        }
        macro_rules! equal {
            ($a:expr, $b:expr) => {{
                let (a, b) = ($a, $b);
                match (a.as_number(), b.as_number()) {
                    (Some(a), Some(b)) => a == b,
                    _ if plain(a) && plain(b) => a == b,
                    _ => answer!(Question::Compare(Compare::StrictEqual, a, b)),
                }
            }};
        }
        // After an instruction that made records.
        macro_rules! made {
            () => {
                if mem.full() {
                    rest!(Rest::Full);
                }
            };
        }

        // The code of a function that is called, or the end of the run at this instruction until it is made.
        macro_rules! made_code {
            ($id:expr) => {{
                let id = $id as u32;
                // One that another thread made since this run began has sites this thread remembers nothing for yet.
                let sites = self.seen.len();
                match store.made(id).filter(|code| code.last_site() <= sites) {
                    Some(code) => code,
                    None => break Err(Before::Missing(id)),
                }
            }};
        }

        // Why it rests, or what it rests before.
        let why = loop {
            if left <= 0 {
                rest!(Rest::Quantum);
            }
            left -= 1;
            let op = code.ops[pc];
            pc += 1;
            match op {
                Op::Move { to, from } => at!(to) = at!(from),
                Op::Int { to, value } => at!(to) = Value::int(value),
                Op::Constant { to, index } => at!(to) = code.constants[index as usize],

                Op::Add { to, a, b } => {
                    let (a, b) = (at!(a), at!(b));
                    at!(to) = match Value::ints(a, b).and_then(|(a, b)| a.checked_add(b)) {
                        Some(v) => Value::int(v),
                        None => match (a.as_number(), b.as_number()) {
                            (Some(a), Some(b)) => Value::number(a + b),
                            _ => apply(store, mem, Math::Add, a, b),
                        },
                    };
                }
                Op::Sub { to, a, b } => {
                    let (a, b) = (at!(a), at!(b));
                    at!(to) = match Value::ints(a, b).and_then(|(a, b)| a.checked_sub(b)) {
                        Some(v) => Value::int(v),
                        None => match (a.as_number(), b.as_number()) {
                            (Some(a), Some(b)) => Value::number(a - b),
                            _ => apply(store, mem, Math::Sub, a, b),
                        },
                    };
                }
                Op::Mul { to, a, b } => {
                    let (a, b) = (at!(a), at!(b));
                    at!(to) = match (a.as_number(), b.as_number()) {
                        (Some(a), Some(b)) => Value::number(a * b),
                        _ => apply(store, mem, Math::Mul, a, b),
                    };
                }
                Op::Math { math, to, a, b } => {
                    let (a, b) = (at!(a), at!(b));
                    at!(to) = match (Value::ints(a, b), math) {
                        (Some((a, b)), Math::And) => Value::int(a & b),
                        (Some((a, b)), Math::Or) => Value::int(a | b),
                        (Some((a, b)), Math::Xor) => Value::int(a ^ b),
                        _ => apply(store, mem, math, a, b),
                    };
                }
                Op::AddInt { to, a, value } => {
                    let a = at!(a);
                    at!(to) = match a.as_int().and_then(|a| a.checked_add(value)) {
                        Some(v) => Value::int(v),
                        None => apply(store, mem, Math::Add, a, Value::int(value)),
                    };
                }
                Op::SubInt { to, a, value } => {
                    let a = at!(a);
                    at!(to) = match a.as_int().and_then(|a| a.checked_sub(value)) {
                        Some(v) => Value::int(v),
                        None => apply(store, mem, Math::Sub, a, Value::int(value)),
                    };
                }
                Op::MathInt { math, to, a, value } => {
                    let a = at!(a);
                    at!(to) = match (a.as_int(), math) {
                        (Some(a), Math::Or) => Value::int(a | value),
                        (Some(a), Math::And) => Value::int(a & value),
                        (Some(a), Math::Shr) if a >= 0 => Value::int(a.wrapping_shr(value as u32)),
                        (Some(a), Math::Sar) => Value::int(a.wrapping_shr(value as u32)),
                        (Some(a), Math::Shl) => Value::int(a.wrapping_shl(value as u32)),
                        _ => apply(store, mem, math, a, Value::int(value)),
                    };
                }
                Op::Compare { compare, to, a, b } => {
                    let (a, b) = (at!(a), at!(b));
                    if operate::are_long_texts(store, mem, compare, a, b) {
                        break Err(Before::Question(Question::Compare(compare, a, b)));
                    }
                    at!(to) = compared(store, mem, compare, a, b);
                }
                Op::Not { to, a } => {
                    at!(to) = unknown::answer(store, mem, Question::Truth(at!(a)), true);
                }
                Op::Negate { to, a } => {
                    // §13.5.5 Unary - Operator: 0 becomes -0, which a product keeps and a difference from 0 loses.
                    at!(to) = apply(store, mem, Math::Mul, at!(a), Value::int(-1));
                }
                Op::ToNumber { to, a } => {
                    let a = at!(a);
                    at!(to) = match a.as_number() {
                        Some(_) => a,
                        None => unknown::operate(mem, [a], |_, [a]| operate::numeric(a)),
                    };
                }
                Op::BitNot { to, a } => {
                    at!(to) = apply(store, mem, Math::Xor, at!(a), Value::int(-1))
                }
                Op::TypeOf { to, a } => {
                    at!(to) = unknown::operate(mem, [at!(a)], |mem, [a]| operate::type_of(mem, a));
                }

                Op::Jump { at } => pc = at as usize,
                Op::JumpTrue { a, at } => {
                    let a = at!(a);
                    let truthy =
                        a == Value::TRUE || a != Value::FALSE && answer!(Question::Truth(a));
                    jump!(truthy, at);
                }
                Op::JumpFalse { a, at } => {
                    let a = at!(a);
                    let truthy =
                        a == Value::TRUE || a != Value::FALSE && answer!(Question::Truth(a));
                    jump!(!truthy, at);
                }
                Op::JumpLess { a, b, at } => {
                    let (a, b) = (at!(a), at!(b));
                    let less = match Value::ints(a, b) {
                        Some((a, b)) => a < b,
                        None => answer!(Question::Compare(Compare::Less, a, b)),
                    };
                    jump!(less, at);
                }
                Op::JumpNotLess { a, b, at } => {
                    let (a, b) = (at!(a), at!(b));
                    let less = match Value::ints(a, b) {
                        Some((a, b)) => a < b,
                        None => answer!(Question::Compare(Compare::Less, a, b)),
                    };
                    jump!(!less, at);
                }
                Op::JumpStrictEqual { a, b, at } => {
                    let equal = equal!(at!(a), at!(b));
                    jump!(equal, at);
                }
                Op::JumpNotStrictEqual { a, b, at } => {
                    let equal = equal!(at!(a), at!(b));
                    jump!(!equal, at);
                }
                Op::JumpNullish { a, at } => {
                    let a = at!(a);
                    let nullish = match as_unknown(a) {
                        None => a == Value::UNDEFINED || a == Value::NULL,
                        Some(_) => answer!(Question::Nullish(a)),
                    };
                    jump!(nullish, at);
                }
                Op::JumpIf { compare, a, b, at } => {
                    let (a, b) = (at!(a), at!(b));
                    let yes = answer!(Question::Compare(compare, a, b));
                    jump!(yes, at);
                }
                Op::JumpUnless { compare, a, b, at } => {
                    let (a, b) = (at!(a), at!(b));
                    let yes = answer!(Question::Compare(compare, a, b));
                    jump!(!yes, at);
                }

                Op::Initialized { a, name } => {
                    if at!(a) == Value::HOLE {
                        let name = code.constants[name as usize];
                        throw!(self.early(mem, realm, name));
                    }
                }
                Op::ConstantAssigned => type_error!("Assignment to constant variable."),
                Op::GetGlobal { to, site } | Op::GetGlobalOrUndefined { to, site } => {
                    let global = mem.get(realm).global;
                    let name = code.sites[site as usize].name;
                    match self.get(mem, realm, global, name, code.first_site + site) {
                        Some(value) => at!(to) = value,
                        None if matches!(op, Op::GetGlobalOrUndefined { .. }) => {
                            at!(to) = Value::UNDEFINED
                        }
                        None => {
                            let prototype = mem.get(realm).reference_error_prototype;
                            throw!(self.error(
                                mem,
                                prototype,
                                &format!("{} is not defined", store.text(name))
                            ));
                        }
                    }
                }
                Op::SetGlobal { value, site } => {
                    let global = mem.get(realm).global;
                    self.set(
                        mem,
                        global,
                        code.sites[site as usize].name,
                        at!(value),
                        code.first_site + site,
                    );
                }
                Op::DeclareGlobal { site } => {
                    let global = mem.get(realm).global;
                    let name = code.sites[site as usize].name;
                    if self.own(mem, global, name).is_none() {
                        self.define(mem, global, name, Value::UNDEFINED, WRITABLE | ENUMERABLE);
                    }
                }

                Op::PushEnvironment { cells } => {
                    let outer = environment_of(at!(cell::ENVIRONMENT));
                    let (r, new) = mem.make::<Environment>(cells as usize);
                    new.outer = outer;
                    at!(cell::ENVIRONMENT) = environment(r);
                    made!();
                }
                Op::PopEnvironment => {
                    at!(cell::ENVIRONMENT) =
                        environment(mem.get(environment_of(at!(cell::ENVIRONMENT))).outer);
                }
                Op::CopyEnvironment => {
                    let old = environment_of(at!(cell::ENVIRONMENT));
                    let count = mem.get(old).cells.len();
                    let (r, _) = mem.make::<Environment>(count);
                    let mut cells = [Value::HOLE; 32];
                    let from = mem.get(old);
                    let outer = from.outer;
                    cells[..count].copy_from_slice(&from.cells);
                    let new = mem.edit(r);
                    new.outer = outer;
                    new.cells.copy_from_slice(&cells[..count]);
                    at!(cell::ENVIRONMENT) = environment(r);
                    made!();
                }
                Op::GetCell { to, up, index } => {
                    let mut r = environment_of(at!(cell::ENVIRONMENT));
                    for _ in 0..up {
                        r = mem.get(r).outer;
                    }
                    let value = mem.get(r).cells[index as usize];
                    if value == Value::HOLE {
                        throw!(self.early(mem, realm, Value::name(Name::EMPTY.0)));
                    }
                    at!(to) = value;
                }
                Op::SetCell { value, up, index } | Op::InitCell { value, up, index } => {
                    let mut r = environment_of(at!(cell::ENVIRONMENT));
                    for _ in 0..up {
                        r = mem.get(r).outer;
                    }
                    let value = at!(value);
                    let place = &mut mem.edit(r).cells[index as usize];
                    if *place == Value::HOLE && matches!(op, Op::SetCell { .. }) {
                        throw!(self.early(mem, realm, Value::name(Name::EMPTY.0)));
                    }
                    *place = value;
                }

                Op::GetProperty { to, object, site } => {
                    let from = at!(object);
                    let slot = (code.first_site + site) as usize;
                    if let Some(r) = from.as_object() {
                        let object = mem.get(r);
                        let seen = &self.seen[slot];
                        if object.shape() == seen.shape {
                            let found = match seen.how {
                                How::Own => object.near(seen.cell),
                                How::First if object.prototype == seen.first => {
                                    let first = mem.get(seen.first);
                                    if first.shape() == seen.first_shape {
                                        first.near(seen.cell)
                                    } else {
                                        None
                                    }
                                }
                                How::Second if object.prototype == seen.first => {
                                    let first = mem.get(seen.first);
                                    if first.shape() == seen.first_shape
                                        && first.prototype == seen.second
                                    {
                                        let second = mem.get(seen.second);
                                        if second.shape() == seen.second_shape {
                                            second.near(seen.cell)
                                        } else {
                                            None
                                        }
                                    } else {
                                        None
                                    }
                                }
                                _ => None,
                            };
                            if let Some(value) = found.filter(|v| *v != Value::HOLE) {
                                at!(to) = value;
                                continue;
                            }
                        }
                        let name = code.sites[site as usize].name;
                        at!(to) = self
                            .get(mem, realm, r, name, slot as u32)
                            .unwrap_or(Value::UNDEFINED);
                        made!();
                    } else {
                        let name = code.sites[site as usize].name;
                        match self.get_of_primitive(mem, realm, from, name, slot as u32) {
                            Ok(value) => at!(to) = value,
                            Err(error) => throw!(error),
                        }
                        made!();
                    }
                }
                Op::SetProperty {
                    object,
                    value,
                    site,
                } => {
                    let (into, value) = (at!(object), at!(value));
                    let slot = (code.first_site + site) as usize;
                    if let Some(r) = into.as_object() {
                        let seen = self.seen[slot];
                        if mem.get(r).shape() == seen.shape {
                            let object = mem.edit(r);
                            if let Some(cell) = object.near_mut(seen.cell) {
                                *cell = value;
                                if seen.how == How::Added {
                                    object.reshape(seen.first_shape);
                                }
                                continue;
                            }
                        }
                        self.set(mem, r, code.sites[site as usize].name, value, slot as u32);
                        made!();
                    } else if into == Value::UNDEFINED || into == Value::NULL {
                        let (into, name) = (
                            self.show(mem, into),
                            store.text(code.sites[site as usize].name),
                        );
                        type_error!("Cannot set properties of {into} (setting '{name}')");
                    }
                }
                Op::GetItem { to, object, key } => {
                    let (from, key) = (at!(object), at!(key));
                    if let (Some(r), Some(index)) = (from.as_object(), key.as_int())
                        && index >= 0
                        && mem.get(r).is(Class::Array)
                    {
                        let found = elements(mem, r).get(mem, index as u32);
                        at!(to) = found
                            .filter(|v| *v != Value::HOLE)
                            .unwrap_or(Value::UNDEFINED);
                        continue;
                    }
                    if from == Value::UNDEFINED || from == Value::NULL {
                        let (from, key) = (self.show(mem, from), self.show(mem, key));
                        type_error!("Cannot read properties of {from} (reading '{key}')");
                    }
                    match self.item(mem, realm, from, key) {
                        Answer::Now(value) => at!(to) = value,
                        Answer::Run(machine, operands) => machine!(machine, operands),
                    }
                    made!();
                }
                Op::SetItem { object, key, value } => {
                    let (into, key, value) = (at!(object), at!(key), at!(value));
                    let index = key.as_int().filter(|i| *i >= 0).map(|i| i as u32);
                    let object = into.as_object();
                    if let Some(r) =
                        object.filter(|r| !mem.get(*r).is(Class::Array) || index.is_none())
                        && as_unknown(key).is_none()
                    {
                        let name = self.key(mem, key);
                        self.set(mem, r, name, value, NO_SITE);
                        made!();
                        continue;
                    }
                    let r = object.filter(|r| mem.get(*r).is(Class::Array));
                    let (Some(r), Some(index)) = (r, index) else {
                        panic!(
                            "ECMAScript §7.1.19 ToPropertyKey of {key:?} is not built: names found at run time"
                        );
                    };
                    let list = elements(mem, r);
                    match index.cmp(&list.len()) {
                        Ordering::Less => list.set(mem, index, value),
                        Ordering::Equal => {
                            push(mem, r, value);
                            made!();
                        }
                        Ordering::Greater => {
                            panic!(
                                "ECMAScript §10.4.2.1 [[DefineOwnProperty]] past an array's end is not built: sparse elements"
                            )
                        }
                    }
                }
                Op::Object { to, from, literal } => {
                    let literal = &code.literals[literal as usize];
                    let slot = (code.first_site + literal.site) as usize;
                    let mut shape = self.seen[slot].shape;
                    if shape == NO_SHAPE {
                        shape = literal.names.iter().fold(self.roots[0], |shape, name| {
                            store.grown(shape, *name, PLAIN)
                        });
                        self.seen[slot].shape = shape;
                    }
                    let count = literal.names.len();
                    let direct = count.min(28);
                    let prototype = mem.get(realm).object_prototype;
                    let (r, object) =
                        Object::make(mem, Class::Ordinary, shape, prototype, direct.max(1));
                    let values = &frame[from as usize..from as usize + count];
                    object.fill(&values[..direct]);
                    for (i, value) in values.iter().enumerate().skip(direct) {
                        Object::set_cell(mem, r, i as u32, *value);
                    }
                    at!(to) = Value::object(r);
                    made!();
                }
                Op::Array { to, from, count } => {
                    let r = self.array(mem, path);
                    for value in &frame[from as usize..from as usize + count as usize] {
                        push(mem, r, *value);
                    }
                    at!(to) = Value::object(r);
                    made!();
                }
                Op::Push { array, value } => {
                    let r = at!(array).as_object().expect("an array literal's array");
                    push(mem, r, at!(value));
                    made!();
                }

                Op::Closure { to, function } => {
                    let outer = environment_of(at!(cell::ENVIRONMENT));
                    at!(to) = Value::object(self.closure(mem, realm, function, outer));
                    made!();
                }
                Op::Call { to, from, count } => {
                    let callee = at!(from);
                    let object = callee.as_object().map(|r| mem.get(r));
                    if let Some(object) = object.filter(|o| o.is(Class::Function)) {
                        let (Some(id), Some(outer)) = (
                            object.near(function::CODE).and_then(Value::as_int),
                            object.near(function::ENVIRONMENT),
                        ) else {
                            unreachable!("a function has its code and its environment");
                        };
                        code = made_code!(id);
                        at!(cell::PC) = Value::int(pc as i32);
                        pc = 0;
                        let given = 2 + count.min(code.parameters) as usize;
                        let function = cell::FUNCTION as usize;
                        stack.push(
                            mem,
                            code.frame as usize,
                            Value::UNDEFINED,
                            from as usize,
                            given,
                            function,
                        );
                        frame = stack.frame();
                        at!(cell::ENVIRONMENT) = outer;
                    } else if let Some(object) = object.filter(|o| o.is(Class::Native)) {
                        let native = object
                            .near(0)
                            .and_then(Value::as_int)
                            .expect("a native has its number");
                        let first = from as usize + 1;
                        let given = &mut frame[first..first + 1 + count as usize];
                        let (home, _, run) = NATIVES[native as usize];
                        // A global one of the engine's own takes unknowns as they are; any other sees none.
                        if home == Home::Global || unknown::take_known(mem, given) {
                            match run(self, mem, given) {
                                Answer::Now(value) => at!(to) = value,
                                Answer::Run(machine, operands) => machine!(machine, operands),
                            }
                        } else {
                            let given = given.to_vec();
                            match self.call_unknown(mem, callee, &given) {
                                Answer::Now(value) => at!(to) = value,
                                Answer::Run(machine, operands) => machine!(machine, operands),
                            }
                        }
                        made!();
                    } else if as_unknown(callee).is_some() {
                        let first = from as usize + 1;
                        let given = frame[first..first + 1 + count as usize].to_vec();
                        match self.call_unknown(mem, callee, &given) {
                            Answer::Now(value) => at!(to) = value,
                            Answer::Run(machine, operands) => machine!(machine, operands),
                        }
                        made!();
                    } else {
                        let callee = self.show(mem, callee);
                        type_error!("{callee} is not a function");
                    }
                }
                Op::New { from, count, .. } => {
                    let callee = at!(from);
                    let r = callee
                        .as_object()
                        .filter(|r| mem.get(*r).is(Class::Function));
                    let id = r
                        .and_then(|r| mem.get(r).near(function::CODE))
                        .and_then(Value::as_int);
                    let called = match id {
                        Some(id) => Some(made_code!(id)),
                        None => None,
                    };
                    let (Some(r), Some(called)) = (r, called.filter(|code| !code.arrow)) else {
                        let callee = self.show(mem, callee);
                        type_error!("{callee} is not a constructor");
                    };
                    // ECMAScript §10.2.2 [[Construct]] ( argumentsList, newTarget ), step 5: OrdinaryCreateFromConstructor.
                    let mut prototype = Object::cell(mem, r, function::PROTOTYPE);
                    if prototype == Value::HOLE {
                        prototype = self.fill(mem, realm, r, function::PROTOTYPE);
                    }
                    let prototype = prototype
                        .as_object()
                        .unwrap_or_else(|| mem.get(realm).object_prototype);
                    let room = called.this_room.max(2) as usize;
                    let (this, _) =
                        Object::make(mem, Class::Ordinary, self.roots[0], prototype, room);
                    at!(from + 1) = Value::object(this);
                    let outer = mem
                        .get(r)
                        .near(function::ENVIRONMENT)
                        .expect("a function has its environment");
                    at!(cell::PC) = Value::int(pc as i32);
                    code = called;
                    pc = 0;
                    let given = 2 + count.min(code.parameters) as usize;
                    let function = cell::FUNCTION as usize;
                    stack.push(
                        mem,
                        code.frame as usize,
                        Value::UNDEFINED,
                        from as usize,
                        given,
                        function,
                    );
                    frame = stack.frame();
                    at!(cell::ENVIRONMENT) = outer;
                    made!();
                }
                Op::Return { a } => {
                    let (value, this) = (at!(a), at!(cell::THIS));
                    let first = stack.at_first();
                    stack.pop(mem);
                    if first {
                        work.charge((begun - left) as u64);
                        return Leave::Rest(Rest::Done(value));
                    }
                    frame = stack.frame();
                    if at!(machine::cell::MACHINE).as_int().is_some() {
                        at!(machine::cell::RESULT) = value;
                        work.charge((begun - left) as u64);
                        return Leave::Frames;
                    }
                    code = store.code(running(mem, frame));
                    pc = resting(frame);
                    // The caller's instruction before the one it goes on at is the call, which says where the result goes.
                    match code.ops[pc - 1] {
                        Op::Call { to, .. } => at!(to) = value,
                        // §10.2.2, step 10: only an object takes the place of the new one.
                        Op::New { to, .. } => {
                            at!(to) = if value.as_object().is_some() {
                                value
                            } else {
                                this
                            }
                        }
                        op => unreachable!("{op:?} calls nothing"),
                    }
                }
                Op::Throw { a } => throw!(at!(a)),
            }
        };
        let leave = why.unwrap_or_else(|before| {
            let question = match before {
                Before::Question(question) => question,
                Before::Missing(id) => {
                    pc -= 1;
                    left += 1;
                    return Leave::Rest(Rest::Missing(id));
                }
            };
            if let Question::Compare(compare, a, b) = question
                && operate::are_long_texts(store, mem, compare, a, b)
            {
                // Two texts that a step does not read whole: the instruction has the machine's result for its own.
                return Leave::Call(Machine::CompareTexts, [a, b, Value::int(compare as i32)]);
            }
            // The instruction runs again, and is charged then.
            pc -= 1;
            left += 1;
            Leave::Rest(Rest::Fork {
                code: running(mem, frame),
                at: pc as u32,
                question,
                likely: question.likely(store, mem),
            })
        });
        frame[cell::PC as usize] = Value::int(pc as i32);
        work.charge((begun - left) as u64);
        leave
    }

    /// ECMAScript §6.2.5.5 GetValue ( V ) of the property `name` of what is no object, or the error it throws.
    #[inline(never)]
    fn get_of_primitive(
        &mut self,
        mem: &mut Mem,
        realm: Ref<Realm>,
        from: Value,
        name: Name,
        site: u32,
    ) -> Result<Value, Value> {
        if text::is_text(from) {
            return Ok(self.get_of_text(mem, realm, from, name, site));
        }
        if as_unknown(from).is_some() {
            return Ok(self.get_of_unknown(mem, realm, from, name, site));
        }
        let name = self.store.text(name);
        if from == Value::UNDEFINED || from == Value::NULL {
            let from = self.show(mem, from);
            let text = format!("Cannot read properties of {from} (reading '{name}')");
            return Err(self.type_error(mem, realm, &text));
        }
        panic!("ECMAScript §7.1.18 ToObject of {from:?} for `{name}` is not built: its prototype")
    }

    /// ECMAScript §7.1.19 ToPropertyKey ( argument ), as a name of the store.
    ///
    /// Residual: a long text is read in one step, since interning it is one act of the store. The diff that gives the
    /// store a reader of pieces makes a machine of it; until then a key of a million units takes one step.
    fn key(&self, mem: &Mem, v: Value) -> Name {
        match v.as_name() {
            Some(name) => Name(name),
            None if text::is_text(v) => self.store.intern(text::whole(self.store, mem, v)),
            None => self.store.name(&self.text(mem, v)),
        }
    }

    /// ECMAScript §6.2.5.5 GetValue ( V ) of `from[key]`, where that is no element of an array.
    fn item(&mut self, mem: &mut Mem, realm: Ref<Realm>, from: Value, key: Value) -> Answer {
        if as_unknown(from).is_some() || as_unknown(key).is_some() {
            let known = unknown::example(mem, from).zip(unknown::example(mem, key));
            let known =
                known.filter(|(from, _)| from.as_object().is_some() || text::is_text(*from));
            let example = known.map_or(Value::HOLE, |(from, key)| {
                let found = self.known_item(mem, realm, from, key);
                self.at_once(mem, found)
            });
            let example = if as_unknown(example).is_some() {
                Value::HOLE
            } else {
                example
            };
            return Answer::Now(unknown::operate(mem, [from, key], |_, _| example));
        }
        self.known_item(mem, realm, from, key)
    }

    fn known_item(&mut self, mem: &mut Mem, realm: Ref<Realm>, from: Value, key: Value) -> Answer {
        let index = key.as_int().filter(|i| *i >= 0).map(|i| i as u32);
        if let Some(r) = from.as_object() {
            if let Some(index) = index.filter(|_| mem.get(r).is(Class::Array)) {
                let found = elements(mem, r)
                    .get(mem, index)
                    .filter(|v| *v != Value::HOLE);
                return Answer::Now(found.unwrap_or(Value::UNDEFINED));
            }
            let name = self.key(mem, key);
            return Answer::Now(
                self.get(mem, realm, r, name, NO_SITE)
                    .unwrap_or(Value::UNDEFINED),
            );
        }
        assert!(
            text::is_text(from),
            "ECMAScript §7.1.18 ToObject of {from:?} is not built: its prototype"
        );
        match index {
            Some(index) => self.unit_at(mem, from, index, Unit::Item),
            None => {
                let name = self.key(mem, key);
                Answer::Now(self.get_of_text(mem, realm, from, name, NO_SITE))
            }
        }
    }

    fn unit_at(&mut self, mem: &mut Mem, v: Value, index: u32, how: Unit) -> Answer {
        if text::in_pieces(self.store, mem, v).is_some() {
            return Answer::Run(
                Machine::UnitAt,
                [v, Value::int(index as i32), Value::int(how as i32)],
            );
        }
        Answer::Now(machine::unit(self.store, mem, v, index, how == Unit::Code))
    }

    fn get_of_text(
        &mut self,
        mem: &mut Mem,
        realm: Ref<Realm>,
        from: Value,
        name: Name,
        site: u32,
    ) -> Value {
        if name == Name::LENGTH {
            return Value::number(f64::from(text::len(self.store, mem, from)));
        }
        let prototype = mem.get(realm).string_prototype;
        let object = mem.get(prototype);
        if let Some(seen) = self.seen.get(site as usize)
            && seen.how == How::Own
            && seen.shape == object.shape()
            && let Some(value) = object.near(seen.cell).filter(|v| *v != Value::HOLE)
        {
            return value;
        }
        self.get(mem, realm, prototype, name, site)
            .unwrap_or(Value::UNDEFINED)
    }

    /// The result of a machine run to its end in one go: the solver's own work on an example, which no path is charged for
    /// or rests in.
    fn at_once(&mut self, mem: &mut Mem, answer: Answer) -> Value {
        let (machine, operands) = match answer {
            Answer::Now(value) => return value,
            Answer::Run(machine, operands) => (machine, operands),
        };
        let mut frames = vec![(machine, machine::frame(machine, &operands))];
        loop {
            let (machine, frame) = frames.last_mut().expect("a machine that has not returned");
            let mut work = Work::new(0);
            let mut step = Step {
                interpreter: self,
                mem,
                frame,
                work: &mut work,
                path: Ref::NONE,
            };
            match machine.step(&mut step) {
                Next::More => {}
                Next::Source { .. } | Next::Ask(_) | Next::Host { .. } | Next::Throw(_) => {
                    unreachable!("an example's function reads nothing from outside")
                }
                Next::Call(machine, operands) => {
                    frames.push((machine, machine::frame(machine, &operands)))
                }
                Next::Return(value) => {
                    frames.pop();
                    match frames.last_mut() {
                        Some((_, frame)) => frame[machine::cell::RESULT as usize] = value,
                        None => return value,
                    }
                }
            }
        }
    }

    /// An array without elements.
    pub(crate) fn array(&self, mem: &mut Mem, path: Ref<Path>) -> Ref<Object> {
        let realm = mem.get(path).realm;
        let list = List::with_room(mem, 3);
        let elements = More::of(mem, list);
        let prototype = mem.get(realm).array_prototype;
        let (r, object) = Object::make(mem, Class::Array, self.roots[2], prototype, 2);
        object.fill(&[Value::handle::<{ tag::MORE }, _>(elements)]);
        r
    }

    /// Calls an unknown: what it returns is another one, whose example is what the example of the function returns for
    /// those of the arguments.
    ///
    /// Residual: only a native function's example is called. One of the page's own has effects of which the solver has
    /// to say what they mean in a world where another function might stand; until then such a call stops the run.
    fn call_unknown(&mut self, mem: &mut Mem, callee: Value, given: &[Value]) -> Answer {
        let native = unknown::example(mem, callee).and_then(|v| v.as_object());
        let native = native.filter(|r| mem.get(*r).is(Class::Native));
        let native = native
            .and_then(|r| mem.get(r).near(0))
            .and_then(Value::as_int);
        let read = native.filter(|native| NATIVES[*native as usize].0 == Home::StringPrototype);
        let read = read.and_then(|native| {
            let name = NATIVES[native as usize].1;
            reads::read(self.store, mem, name, given)
        });
        match read {
            Some(Read::Now(value)) => return Answer::Now(value),
            Some(Read::Run(machine, operands)) => return Answer::Run(machine, operands),
            None => {}
        }
        let examples: Option<Vec<_>> = given.iter().map(|v| unknown::example(mem, *v)).collect();
        assert!(
            native.is_some() || unknown::example(mem, callee).is_none(),
            "the call of an unknown whose example is a function of the page is not built"
        );
        let example = native.zip(examples).map_or(Value::HOLE, |(native, given)| {
            let answer = NATIVES[native as usize].2(self, mem, &given);
            self.at_once(mem, answer)
        });
        let from = std::iter::once(&callee).chain(given).copied();
        let mut from = from.filter(|v| unknown::known(mem, *v).is_none());
        let first = from.next().expect("one of them is an unknown");
        let second = from.next().unwrap_or_default();
        Answer::Now(unknown::operate(mem, [first, second], |_, _| example))
    }

    /// A property of an unknown: another unknown, whose example is the example's property. The page's own run would throw
    /// where the example is undefined or null, which is a question of its own.
    ///
    /// Residual: that question is not asked, so no world shows the throw. The diff that builds the solver's domains asks
    /// it here as `Question::Nullish`; until then a `catch` behind such a read is never seen to run.
    fn get_of_unknown(
        &mut self,
        mem: &mut Mem,
        realm: Ref<Realm>,
        from: Value,
        name: Name,
        site: u32,
    ) -> Value {
        let known = unknown::example(mem, from);
        let found = match known.and_then(|v| v.as_object()) {
            Some(r) => self.get(mem, realm, r, name, site),
            None => known
                .filter(|v| text::is_text(*v))
                .map(|v| self.get_of_text(mem, realm, v, name, site)),
        };
        let example = found
            .filter(|v| as_unknown(*v).is_none())
            .unwrap_or(Value::HOLE);
        let v = unknown::operate(mem, [from], |_, _| example);
        if name == Name::LENGTH {
            measure::measure(mem, v, from, None);
        }
        v
    }

    #[cold]
    fn early(&self, mem: &mut Mem, realm: Ref<Realm>, name: Value) -> Value {
        let name = self
            .store
            .text(Name(name.as_name().expect("a binding's name")));
        let prototype = mem.get(realm).reference_error_prototype;
        self.error(
            mem,
            prototype,
            &format!("Cannot access '{name}' before initialization"),
        )
    }
}

/// The operator on values that are not both the numbers its fast form takes.
#[inline(never)]
fn apply(store: &Store, mem: &mut Mem, math: Math, a: Value, b: Value) -> Value {
    let v = unknown::operate(mem, [a, b], |mem, [a, b]| {
        operate::math(store, mem, math, a, b)
    });
    if let Some(by) = b.as_int().filter(|_| matches!(math, Math::Add | Math::Sub)) {
        let by = if math == Math::Add {
            Some(by)
        } else {
            by.checked_neg()
        };
        by.into_iter().for_each(|by| measure::added(mem, v, a, by));
    }
    if math == Math::Add {
        // An operand whose text comes from outside makes this a join.
        unknown::made(store, mem, v, unknown::Made::Joined(a, b));
    }
    v
}

/// What a question came to: an answer, or something to be done first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Decided {
    No,
    Yes,
    Not,
}

#[inline(never)]
fn decide(store: &Store, mem: &mut Mem, path: Ref<Path>, question: &Question) -> Decided {
    if let Question::Compare(compare, a, b) = *question
        && operate::are_long_texts(store, mem, compare, a, b)
    {
        return Decided::Not;
    }
    match ask(store, mem, path, *question) {
        Some(true) => Decided::Yes,
        Some(false) => Decided::No,
        None => Decided::Not,
    }
}

#[inline(never)]
fn compared(store: &Store, mem: &mut Mem, compare: Compare, a: Value, b: Value) -> Value {
    unknown::answer(store, mem, Question::Compare(compare, a, b), false)
}

/// Whether a value that is no number equals another only if it is the same: no text made at run time and no unknown.
#[inline(always)]
fn plain(v: Value) -> bool {
    const _: () = assert!(
        tag::TEXT == tag::UNKNOWN + 1,
        "the two tags are asked for as one range"
    );
    v.tag().wrapping_sub(tag::UNKNOWN) > 1
}

/// The number of the code that a frame runs and how far it is, or those of the call that ran the machine whose frame it is.
pub fn place(mem: &Mem, frame: &[Value; FRAME]) -> (u32, u32) {
    let number = |cell: Reg| {
        frame[cell as usize]
            .as_int()
            .expect("a machine's frame says it") as u32
    };
    if frame[machine::cell::MACHINE as usize].as_int().is_some() {
        return (number(machine::cell::CODE), number(machine::cell::AT));
    }
    (running(mem, frame), resting(frame) as u32 - 1)
}

/// Where a function's frame goes on.
#[inline(always)]
fn resting(frame: &[Value; FRAME]) -> usize {
    frame[cell::PC as usize]
        .as_int()
        .expect("a frame says where it goes on") as usize
}

/// The number of the running function's code.
#[inline(always)]
fn running(mem: &Mem, frame: &[Value; FRAME]) -> u32 {
    let function: Reg = cell::FUNCTION;
    let r = frame[function as usize]
        .as_object()
        .expect("a frame names its function");
    mem.get(r)
        .near(function::CODE)
        .and_then(Value::as_int)
        .expect("a function has its code") as u32
}

#[inline(always)]
fn environment(r: Ref<Environment>) -> Value {
    Value::handle::<{ tag::ENVIRONMENT }, _>(r)
}

#[inline(always)]
fn environment_of(v: Value) -> Ref<Environment> {
    v.as_handle::<{ tag::ENVIRONMENT }, _>()
        .expect("a frame names its environment")
}

fn elements(mem: &Mem, r: Ref<Object>) -> List {
    mem.get(elements_of(mem, r)).cells()
}

fn elements_of(mem: &Mem, r: Ref<Object>) -> Ref<More> {
    let own = mem
        .get(r)
        .near(array::ELEMENTS)
        .and_then(|v| v.as_handle::<{ tag::MORE }, More>());
    own.expect("an array names its elements")
}

pub(crate) fn push(mem: &mut Mem, r: Ref<Object>, value: Value) {
    let at = elements_of(mem, r);
    let list = mem.get(at).cells().push(mem, value);
    mem.edit(at).set_cells(list);
}
