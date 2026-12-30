//! ECMAScript §7.3.13 Call ( F, V ), §7.3.14 Construct ( F ) and the [[Call]] and [[Construct]] of each kind of function,
//! as frames put on the world's stack; and where a result goes that a frame leaves behind.

use crate::assumed::Assumed;
use crate::builtins::{Call, Home, Native, Role, Run, Stop};
use crate::codes;
use crate::convert;
use crate::interpret::{Interpreter, Leave, Rest};
use crate::machine::{self, A, B, C, D, Machine, Next, OWN, Step, native, operands};
use crate::need;
use crate::object::{Class, Elements, Object, ObjectValue, Row, function, tag};
use crate::operate::{self, Fault};
use crate::property::{Got, Key};
use crate::reads::{self, Read};
use crate::realm::{Intrinsic, Realm};
use crate::spot;
use crate::store::{HIDDEN, Name, ShapeId};
use crate::text;
use crate::trace;
use crate::unknown::{self, Question, as_unknown};
use renderer_base::Work;
use renderer_content::code::{Code, Compare, Math, Op, cell};
use renderer_heap::{Cells, FRAME, List, Mem, Ref, Stack, Value};

/// The arguments of a call, as many as the page gives.
#[derive(Clone, Copy)]
pub struct Args {
    pub count: u32,
    near: [Value; Args::NEAR],
    /// All of them, where there are more.
    row: Ref<Row>,
}

/// Arguments a call can have: with more, Chromium throws "Maximum call stack size exceeded", since they lie on its stack.
/// 124,980 in Chrome 159 for `Math.max.apply` in a function of the top level.
pub const MOST_ARGUMENTS: u32 = 120_000;

impl Args {
    const NEAR: usize = 4;
    pub const NONE: Args = Args {
        count: 0,
        near: [Value::UNDEFINED; Args::NEAR],
        row: Ref::NONE,
    };

    pub fn of_slice(mem: &mut Mem, given: &[Value]) -> Args {
        let mut arguments = Args {
            count: given.len() as u32,
            ..Args::NONE
        };
        if given.len() <= Args::NEAR {
            arguments.near[..given.len()].copy_from_slice(given);
        } else {
            let list = List::with_room(mem, arguments.count).extend(mem, given.iter().copied());
            arguments.row = Row::of(mem, list);
        }
        arguments
    }

    /// Those a value names that `row` gave.
    pub fn of_row(mem: &Mem, row: Value) -> Args {
        let row = Row::at(row);
        Args::of_list(mem, row, *mem.get(row).cells)
    }

    pub fn of_list(mem: &Mem, row: Ref<Row>, list: Cells) -> Args {
        let mut arguments = Args {
            count: list.len(),
            row,
            ..Args::NONE
        };
        for (i, near) in arguments.near.iter_mut().enumerate() {
            *near = list.get(mem, i as u32).unwrap_or(Value::UNDEFINED);
        }
        arguments
    }

    pub fn row(&self, mem: &mut Mem) -> Value {
        if let Some(row) = self.row.some() {
            return Row::value(row);
        }
        let list = List::default().extend(mem, self.near[..self.count as usize].iter().copied());
        Row::value(Row::of(mem, list))
    }

    /// The arguments in a row of the thread's own memory.
    pub fn slice<'b>(&'b self, mem: &Mem, buffer: &'b mut Vec<Value>) -> &'b [Value] {
        if (self.count as usize) <= Args::NEAR {
            return &self.near[..self.count as usize];
        }
        let list = *mem.get(self.row).cells;
        buffer.extend((0..self.count).map(|i| list.get(mem, i).unwrap_or(Value::UNDEFINED)));
        buffer
    }
}

/// A call, or with a new.target that is not undefined a construction. The `this` of a construction is the new object, or a
/// hole while it is not made.
#[derive(Clone, Copy)]
pub struct Invoke {
    pub callee: Value,
    pub this: Value,
    pub new_target: Value,
    pub arguments: Args,
}

/// Puts what was called for into the cell that the frame on top wants it in.
fn put_into(frames: &mut [[Value; FRAME]], value: Value) {
    let frame = frames.last_mut().expect("a machine that waits");
    let into = frame[machine::cell::INTO as usize].as_int();
    frame[into.expect("a cell's number") as usize] = value;
}

impl Invoke {
    fn constructs(&self) -> bool {
        self.new_target != Value::UNDEFINED
    }
}

/// Whether a value is a constructor: ECMAScript §7.2.4 IsConstructor ( argument ).
pub fn is_constructor(interpreter: &Interpreter<'_>, mem: &Mem, v: Value) -> bool {
    let Some(r) = v.as_object() else {
        return false;
    };
    let mut object = mem.get(r);
    while object.is(Class::Bound) {
        object = mem.get(
            object
                .own_cell(0)
                .as_object()
                .expect("a bound function's target"),
        );
    }
    match object.class() {
        Class::Function => {
            let number = object
                .own_cell(function::CODE)
                .as_int()
                .expect("a function's code");
            let (source, number) = interpreter.store.source_of(number as u32);
            source.tree.functions[number as usize].constructs()
        }
        Class::Native => {
            let number = object
                .own_cell(function::CODE)
                .as_int()
                .expect("its number");
            interpreter.store.tables.native(number as u32).constructs()
        }
        Class::Proxy => object.own_cell(2) == Value::int(3),
        _ => false,
    }
}

impl<'s> Interpreter<'s> {
    /// Runs the call as far as a frame of its own on the stack, or to its end if that takes no step.
    pub fn invoke(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        work: &mut Work,
        call: Invoke,
    ) -> Leave {
        self.with_room(work, |own| own.begin_call(mem, stack, call))
    }

    /// Does something in one step of what is left, which `spend` takes from.
    pub fn with_room<R>(&mut self, work: &mut Work, does: impl FnOnce(&mut Self) -> R) -> R {
        let around = std::mem::replace(&mut self.room, work.left());
        let done = does(self);
        work.charge((work.left() - self.room) as u64);
        self.room = around;
        done
    }

    /// Charges what a machine would for what a built-in does in one step, unless the machine would rest before it is through, as one does whose
    /// turn has no work left: then it has to do it.
    pub fn spend(&mut self, units: u64) -> bool {
        let left = self.room.saturating_sub_unsigned(units);
        let fits = left > 0;
        if fits {
            self.room = left;
        }
        fits
    }

    /// Whether it is `v.toString()` of an object that nobody gave: that has a text of its own wherever it is made one, and `[object Object]` is none that a
    /// page wants. What `Object.prototype.toString.call(v)` says is what `v` is, and is no such call.
    fn is_text_of_given(&self, mem: &Mem, call: &Invoke) -> bool {
        let method = || Value::object(self.intrinsic(mem, Intrinsic::ObjectToText));
        let is_by_page = !self.by_machines && !call.constructs();
        is_by_page && self.is_given(mem, call.this) && call.callee == method()
    }

    /// Whether the value is an object that nobody gave: see [`spot::is_given_object`].
    pub(crate) fn is_given(&self, mem: &Mem, v: Value) -> bool {
        let known = unknown::known(mem, v);
        known.is_some_and(|v| spot::is_given_object(self.store, mem, v))
    }

    fn begin_call(&mut self, mem: &mut Mem, stack: &mut Stack, mut call: Invoke) -> Leave {
        let mut is_passed = false;
        loop {
            let Some(r) = call.callee.as_object() else {
                if as_unknown(call.callee).is_some() {
                    if let Some(known) = unknown::known(mem, call.callee) {
                        if call.new_target == call.callee {
                            call.new_target = known;
                        }
                        call.callee = known;
                        continue;
                    }
                    if !call.constructs() && spot::is_given_fetch(self.store, mem, call.callee) {
                        Assumed::Given.mark(mem, self.path);
                        call.callee = self.global(mem, self.path, self.store.name("fetch"));
                        call.this = Value::UNDEFINED;
                        continue;
                    }
                    if call.constructs()
                        || self.is_of_page(mem, call.callee)
                        || spot::may_be_function(self.store, mem, call.callee)
                    {
                        let row = call.arguments.row(mem);
                        let given = [call.callee, call.this, call.new_target, row];
                        return Leave::Call(Machine::CallUnknown, operands(given));
                    }
                    let mut buffer = vec![call.this];
                    buffer.extend_from_slice(call.arguments.slice(mem, &mut Vec::new()));
                    return match self.call_unknown(mem, call.callee, &buffer) {
                        Ok(value) => self.deliver(mem, stack, value),
                        Err(stop) => stop.leave(),
                    };
                }
                return self.not_callable(mem, &call);
            };
            if call.arguments.count > MOST_ARGUMENTS {
                return Leave::Throw(self.too_deep(mem));
            }
            let object = mem.get(r);
            match object.class() {
                Class::Function | Class::Native if self.leaves_realm(mem, object) => {
                    let realm = self.realm_of(mem, object).expect("a function has one");
                    self.cross(mem, stack, realm);
                }
                Class::Function => return self.invoke_function(mem, stack, r, call),
                Class::Native => {
                    if let Run::Passes(passes, ..) = self.native_of(mem, r).run
                        && !(call.constructs() || self.by_machines)
                        && let Some(passed) = passes(self, mem, &call)
                    {
                        call = passed;
                        is_passed = true;
                        continue;
                    }
                    if !is_passed && self.is_text_of_given(mem, &call) {
                        let hint = Value::int(convert::Hint::Text as i32);
                        return Leave::Call(Machine::ToPrimitive, operands([call.this, hint]));
                    }
                    return self.invoke_native(mem, stack, r, &call);
                }
                Class::Bound => {
                    let target = object.own_cell(0);
                    if !call.constructs() {
                        call.this = object.own_cell(1);
                    } else if call.new_target == call.callee {
                        call.new_target = target;
                    }
                    let bound = *mem.get(Row::at(object.own_cell(2))).cells;
                    if !bound.is_empty() {
                        let mut all: Vec<_> = (0..bound.len())
                            .map(|i| bound.get(mem, i).unwrap_or(Value::UNDEFINED))
                            .collect();
                        all.extend_from_slice(call.arguments.slice(mem, &mut Vec::new()));
                        call.arguments = Args::of_slice(mem, &all);
                    }
                    call.callee = target;
                }
                Class::Platform if object.is_undetectable() && !call.constructs() => {
                    call.this = call.callee;
                    call.callee = (self.store.tables.exotic.calls)(self, mem, r);
                }
                Class::Proxy if object.is_callable() => {
                    let row = call.arguments.row(mem);
                    let given = [call.callee, call.this, call.new_target, row];
                    return Leave::Call(Machine::ProxyCall, operands(given));
                }
                Class::Json if spot::may_be_function(self.store, mem, call.callee) => {
                    let row = call.arguments.row(mem);
                    let given = [call.callee, call.this, call.new_target, row];
                    return Leave::Call(Machine::CallUnknown, operands(given));
                }
                _ => return self.not_callable(mem, &call),
            }
        }
    }

    /// ECMAScript §10.1.14 GetPrototypeFromConstructor ( constructor, intrinsicDefaultProto ), step 4, for an ordinary object: the
    /// prototype that the constructor's realm has for them.
    pub fn objects_above(&self, mem: &Mem, constructor: Value) -> Ref<Object> {
        mem.get(self.realm_behind(mem, constructor))
            .object_prototype
    }

    /// The same for the class of a built-in constructor, where the new.target is this.
    pub fn class_above(
        &self,
        mem: &Mem,
        constructor: Ref<Object>,
        new_target: Value,
    ) -> Ref<Object> {
        let number = mem.get(constructor).own_cell(function::CODE).as_int();
        let number = number.expect("a built-in has its number") as u32;
        let (Role::Constructor(home) | Role::Abstract(home)) =
            self.store.tables.native(number).role
        else {
            unreachable!("a constructor asks for the prototype of what it makes")
        };
        let home = home.expect("its class has a prototype");
        Realm::home(mem, self.realm_behind(mem, new_target), home)
    }

    fn realm_behind(&self, mem: &Mem, constructor: Value) -> Ref<Realm> {
        let of = constructor.as_object().map(|r| mem.get(r));
        let realm = of.and_then(|of| self.realm_of(mem, of));
        realm.unwrap_or(self.realm)
    }

    fn not_callable(&mut self, mem: &mut Mem, call: &Invoke) -> Leave {
        let callee = self.show(mem, call.callee);
        let what = if call.constructs() {
            "a constructor"
        } else {
            "a function"
        };
        Leave::Throw(self.type_error(mem, &format!("{callee} is not {what}")))
    }

    /// ECMAScript §10.2.1 [[Call]] ( thisArgument, argumentsList ) and §10.2.2 [[Construct]] ( argumentsList, newTarget ).
    fn invoke_function(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        r: Ref<Object>,
        mut call: Invoke,
    ) -> Leave {
        let number = mem
            .get(r)
            .own_cell(function::CODE)
            .as_int()
            .expect("a function has its code");
        let Some(code) = self.made(number as u32) else {
            let row = call.arguments.row(mem);
            let given = [call.callee, call.this, call.new_target, row];
            self.push_machine(mem, stack, Machine::Enter, &operands(given));
            return Leave::Rest(Rest::Missing(number as u32));
        };
        if !call.constructs() {
            if code.class {
                let name = self.store.text(code.name);
                let text = if code.name == Name::EMPTY {
                    "Class constructors cannot be invoked without 'new'".to_owned()
                } else {
                    format!("Class constructor {name} cannot be invoked without 'new'")
                };
                return Leave::Throw(self.type_error(mem, &text));
            }
        } else if !code.constructs {
            return self.not_callable(mem, &call);
        } else if !code.derived {
            if call.this == Value::HOLE {
                // §10.1.13 OrdinaryCreateFromConstructor ( constructor, intrinsicDefaultProto ).
                let from = call
                    .new_target
                    .as_object()
                    .expect("new.target is an object");
                let above = match self.get(mem, from, Key::Name(Name::PROTOTYPE)) {
                    Got::Value(v) => v.as_object(),
                    Got::Absent => None,
                    Got::Getter(_) | Got::Proxy(_) | Got::Ask(_) => {
                        let row = call.arguments.row(mem);
                        let given = [call.callee, call.new_target, row];
                        return Leave::Call(Machine::ConstructWith, operands(given));
                    }
                };
                let above = above.unwrap_or_else(|| self.objects_above(mem, call.new_target));
                call.this = Value::object(self.new_object(mem, above));
            }
            self.push_machine(mem, stack, Machine::Constructed, &operands([call.this]));
            stack.frame()[machine::cell::INTO as usize] = Value::int(machine::OWN as i32);
        }
        let mut buffer = Vec::new();
        let given = call.arguments.slice(mem, &mut buffer);
        self.push_function(mem, stack, code, r, call.this, call.new_target, given);
        Leave::Frames
    }

    /// Puts the frame of a page's function on the stack.
    #[allow(clippy::too_many_arguments)]
    pub fn push_function(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        code: &Code,
        callee: Ref<Object>,
        this: Value,
        new_target: Value,
        given: &[Value],
    ) {
        stack.push(mem, code.frame as usize, Value::UNDEFINED, 0, 0, 1);
        let frame = stack.frame();
        frame[cell::PC as usize] = Value::int(0);
        frame[cell::ENVIRONMENT as usize] = mem.get(callee).own_cell(function::ENVIRONMENT);
        frame[cell::FUNCTION as usize] = Value::object(callee);
        frame[cell::THIS as usize] = this;
        let count = given.len().min(code.parameters as usize);
        let first = cell::FIRST as usize;
        frame[first..first + count].copy_from_slice(&given[..count]);
        self.prologue(mem, frame, code, new_target, given);
    }

    /// Gives a new frame what its function wants of a call beside `this` and its parameters.
    pub fn prologue(
        &mut self,
        mem: &mut Mem,
        frame: &mut [Value; FRAME],
        code: &Code,
        new_target: Value,
        given: &[Value],
    ) {
        if code.rest != 0 {
            let from = (code.parameters as usize).min(given.len());
            let list = List::default().extend(mem, given[from..].iter().copied());
            frame[code.rest as usize] = self.array(mem, list);
        }
        if code.new_target != 0 {
            frame[code.new_target as usize] = new_target;
        }
        if code.arguments != 0 {
            let callee = frame[cell::FUNCTION as usize];
            frame[code.arguments as usize] = self.arguments(mem, code, callee, given);
        }
    }

    /// ECMAScript §10.4.4.6 CreateUnmappedArgumentsObject ( argumentsList ): `Op::Share` maps the elements that are parameters.
    fn arguments(&mut self, mem: &mut Mem, code: &Code, callee: Value, given: &[Value]) -> Value {
        let list = List::default().extend(mem, given.iter().copied());
        let above = mem.get(self.realm).object_prototype;
        let (r, _) = Object::make(
            mem,
            Class::Arguments,
            ShapeId::root(Class::Arguments.own()),
            above,
            4,
        );
        let length = Value::int(given.len() as i32);
        self.define_own(mem, r, Key::Name(Name::LENGTH), length, HIDDEN);
        if code.strict {
            let thrower = Value::object(self.intrinsic(mem, Intrinsic::ThrowTypeError));
            let accessor = crate::object::Accessor::of(mem, thrower, thrower);
            self.add(
                mem,
                r,
                Key::Name(Name::CALLEE_WORD),
                accessor,
                crate::store::ACCESSOR,
            );
        } else {
            self.define_own(mem, r, Key::Name(Name::CALLEE_WORD), callee, HIDDEN);
        }
        let values = Value::object(self.intrinsic(mem, Intrinsic::ArrayValues));
        self.define_own(mem, r, Key::Name(Name::ITERATOR), values, HIDDEN);
        let of = crate::property::elements_for(mem, r);
        let elements: &mut Elements = mem.edit(of);
        (elements.list, elements.length) = (list, given.len() as u32);
        Value::object(r)
    }

    pub fn push_machine(
        &self,
        mem: &mut Mem,
        stack: &mut Stack,
        machine: Machine,
        given: &machine::Operands,
    ) {
        stack.push(mem, machine.cells(self.store), Value::HOLE, 0, 0, 1);
        machine::begin_with(stack.frame(), machine, given);
    }

    /// Runs a built-in function: to its end, or as a machine with a frame of its own.
    fn invoke_native(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        callee: Ref<Object>,
        call: &Invoke,
    ) -> Leave {
        let mut buffer = Vec::new();
        let given = call.arguments.slice(mem, &mut buffer);
        let made = self.run_native(mem, callee, call.this, call.new_target, given);
        if !self.wants_place.get().is_none() {
            self.place_of_step(mem, stack);
        }
        match made {
            Ok(Some(value)) => self.deliver(mem, stack, value),
            Ok(None) => {
                self.push_native(mem, stack, callee, call.this, call.new_target, given);
                Leave::Frames
            }
            Err(stop) => stop.leave(),
        }
    }

    /// The result of a built-in that takes no step, or none for one that is a machine.
    pub fn run_native(
        &mut self,
        mem: &mut Mem,
        callee: Ref<Object>,
        this: Value,
        new_target: Value,
        given: &[Value],
    ) -> Result<Option<Value>, Stop> {
        let object = mem.get(callee);
        let (number, with) = (object.own_cell(function::CODE), object.own_cell(1));
        let native = self
            .store
            .tables
            .native(number.as_int().expect("a built-in has its number") as u32);
        if new_target != Value::UNDEFINED && !native.constructs() {
            let name = self.show(mem, Value::object(callee));
            return Err(Stop::Throw(
                self.type_error(mem, &format!("{name} is not a constructor")),
            ));
        }
        let at_once = native
            .short
            .and_then(|short| short(self.store, mem, this, given));
        if let Some(value) = at_once.filter(|_| !cfg!(debug_assertions)) {
            return Ok(Some(value));
        }
        let has_unknown =
            as_unknown(this).is_some() || given.iter().any(|v| as_unknown(*v).is_some());
        // What the path has settled an unknown to be is what the function gets.
        let mut settled = Vec::new();
        let (mut this, mut given) = (this, given);
        if has_unknown {
            let known = |v: &Value| unknown::known(mem, *v).unwrap_or(*v);
            settled.extend(given.iter().map(known));
            this = unknown::known(mem, this).unwrap_or(this);
            given = &settled;
            if let Some(answer) = self.of_unknowns(mem, native, callee, this, given) {
                return answer.map(Some);
            }
        }
        let mut near = [Value::UNDEFINED; 8];
        let mut far = Vec::new();
        if native.is_pure() {
            let original = this;
            let first = |interpreter: &mut Self, mem: &mut Mem, to, v| {
                let result = convert::argument(interpreter.store, mem, to, v);
                result.map_err(|fault| {
                    interpreter.stop(mem, fault, callee, original, new_target, given)
                })
            };
            this = first(self, mem, native.this, this)?;
            let count = given.len().max(native.takes.len());
            let converted = match near.get_mut(..count) {
                Some(near) => near,
                None => {
                    far.resize(count, Value::UNDEFINED);
                    &mut far[..]
                }
            };
            for (i, into) in converted.iter_mut().enumerate() {
                let to = native.takes.get(i).copied().unwrap_or(native.rest);
                let v = given.get(i).copied().unwrap_or(Value::UNDEFINED);
                *into = first(self, mem, to, v)?;
            }
            given = converted;
        }
        if native.reads_units && text::in_pieces(self.store, mem, this).is_some() {
            let list = List::default().extend(mem, given.iter().copied());
            let row = Row::value(Row::of(mem, list));
            let given = operands([Value::object(callee), this, row]);
            return Err(Stop::Run(Machine::CallOnFlat, given));
        }
        let mut call = Call {
            interpreter: self,
            mem,
            this,
            arguments: given,
            new_target,
            callee,
            with,
        };
        match native.run {
            Run::Now(run) => {
                let made = run(&mut call);
                if let Err(Stop::Throw(thrown)) = made {
                    let constructs = new_target != Value::UNDEFINED;
                    let call = trace::Call {
                        callee: Value::object(callee),
                        this,
                        op: None,
                        constructs,
                    };
                    self.made_in(mem, thrown, call);
                }
                debug_assert!(
                    at_once.is_none_or(|at_once| made.as_ref().is_ok_and(|v| *v == at_once)),
                    "the short form of {} gives what the long one does",
                    native.name
                );
                debug_assert!(
                    made.as_ref().is_ok_and(|v| as_unknown(*v).is_some())
                        || made.is_err()
                        || native
                            .gives
                            .is_none_or(|sort| made.as_ref().is_ok_and(|v| sort.is_of(mem, *v))),
                    "{} gives {:?} alone",
                    native.name,
                    native.gives
                );
                made.map(Some)
            }
            Run::Quick(run, ..) if !call.interpreter.by_machines => Ok(run(&mut call)),
            Run::Quick(..) | Run::Steps(..) | Run::Passes(..) => Ok(None),
        }
    }

    /// What a built-in gives where an unknown is among what it is given, if that is said without running it.
    fn of_unknowns(
        &mut self,
        mem: &mut Mem,
        native: &Native,
        callee: Ref<Object>,
        this: Value,
        given: &[Value],
    ) -> Option<Result<Value, Stop>> {
        let is_unknown = |mem: &Mem, v: &Value| unknown::known(mem, *v).is_none();
        if is_unknown(mem, &this) {
            let all: Vec<Value> = std::iter::once(this).chain(given.iter().copied()).collect();
            if let Some(read) = self.read_of_text(mem, callee, &all) {
                return Some(read);
            }
        }
        if given.iter().any(|v| is_unknown(mem, v)) {
            if let Some(text) = self.text_of_codes(mem, callee, given) {
                return Some(Ok(text));
            }
            if self.named(mem, callee) == (Intrinsic::TextPrototype as Home, Name::CONCAT)
                && unknown::example(mem, this).is_some_and(text::is_text)
            {
                let all = List::default().extend(mem, given.iter().copied());
                let given = operands([this, Row::value(Row::of(mem, all))]);
                return Some(Err(Stop::Run(Machine::Concat, given)));
            }
        }
        // A machine of a text's own runs no code of the page where nothing it is given is an object, but for those that make a RegExp of it: they
        // look in the unknown itself, so that the path is asked what is found there.
        let is_plain =
            |v: &Value| unknown::example(mem, *v).is_some_and(|v| v.as_object().is_none());
        let looks = || ["match", "matchAll", "search"].contains(&native.name);
        let follows = native.is_pure()
            || native.home == Intrinsic::TextPrototype as Home
                && !looks()
                && std::iter::once(&this).chain(given).all(is_plain);
        (follows && (is_unknown(mem, &this) || given.iter().any(|v| is_unknown(mem, v))))
            .then(|| self.lift(mem, callee, this, given))
    }

    /// What the conversion of an argument came to that gave no value: a throw, or the machine that converts all.
    fn stop(
        &mut self,
        mem: &mut Mem,
        fault: Fault,
        callee: Ref<Object>,
        this: Value,
        new_target: Value,
        given: &[Value],
    ) -> Stop {
        if fault == Fault::This {
            let name = self.method_name(mem, Value::object(callee));
            let text = format!("{name} called on null or undefined");
            return Stop::Throw(self.type_error(mem, &text));
        }
        if fault != Fault::Object {
            return match self.fault(mem, fault) {
                Ok(thrown) => Stop::Throw(thrown),
                Err(gap) => Stop::Gap(gap),
            };
        }
        let list = List::default().extend(mem, given.iter().copied());
        let row = Row::value(Row::of(mem, list));
        Stop::Run(
            Machine::Coerce,
            operands([Value::object(callee), this, row, new_target]),
        )
    }

    /// A built-in whose result follows from its arguments alone, with an unknown among them: an unknown made of them, whose
    /// example is what the built-in gives for their examples. It throws where that does.
    ///
    /// Residual. Not covered: that it would not throw for other values, as `repeat` does for a count below 0 alone. The next diff builds: a
    /// question whether it throws, as `decodeURIComponent` has one. Absence shows as: a path that ends in the RangeError of a built-in and has
    /// no other beside it.
    fn lift(
        &mut self,
        mem: &mut Mem,
        callee: Ref<Object>,
        this: Value,
        given: &[Value],
    ) -> Result<Value, Stop> {
        let all: Vec<Value> = std::iter::once(this).chain(given.iter().copied()).collect();
        let examples: Option<Vec<Value>> = all.iter().map(|v| unknown::example(mem, *v)).collect();
        let example = match examples {
            Some(examples) => self.example_of(mem, callee, &examples)?,
            None => Value::HOLE,
        };
        let native = self.native_of(mem, callee);
        let v = unknown::given_by(mem, &all, example, native.name);
        if let Some(sort) = native.gives {
            unknown::always(mem, v, sort);
        }
        Ok(v)
    }

    fn native_of(&self, mem: &Mem, native: Ref<Object>) -> &crate::builtins::Native {
        let number = mem.get(native).own_cell(function::CODE).as_int();
        let number = number.expect("a built-in has its number") as u32;
        self.store.tables.native(number)
    }

    /// Whose property a built-in is, and its name.
    fn named(&self, mem: &Mem, native: Ref<Object>) -> (Home, Name) {
        let number = mem.get(native).own_cell(function::CODE).as_int();
        let number = number.expect("a built-in has its number") as u32;
        let home = self.store.tables.native(number).home;
        (home, self.store.natives()[number as usize])
    }

    /// ECMAScript §22.1.2.1 String.fromCharCode ( ...codeUnits ) and §22.1.2.2 String.fromCodePoint ( ...codePoints ) of numbers that are
    /// known or codes of units: those units.
    fn text_of_codes(
        &mut self,
        mem: &mut Mem,
        native: Ref<Object>,
        given: &[Value],
    ) -> Option<Value> {
        let (home, name) = self.named(mem, native);
        let is_one = [Name::FROM_CHAR_CODE, Name::FROM_CODE_POINT].contains(&name);
        if !is_one || home != Intrinsic::TextConstructor as Home {
            return None;
        }
        let mut text = Value::name(Name::EMPTY.0);
        for v in given {
            let unit = match unknown::known(mem, *v) {
                Some(v) => {
                    let code = v.as_int().and_then(|code| u16::try_from(code).ok())?;
                    text::of_units(mem, &[code])
                }
                None => codes::unit_of(mem, *v)?,
            };
            text = self.math(mem, Math::Add, text, unit).ok()?;
        }
        Some(text)
    }

    /// What a function of a text gives for an unknown one, `this` the first of what is given, where that says more than that
    /// it was made of these.
    fn read_of_text(
        &mut self,
        mem: &mut Mem,
        native: Ref<Object>,
        given: &[Value],
    ) -> Option<Result<Value, Stop>> {
        let (home, name) = self.named(mem, native);
        if home != Intrinsic::TextPrototype as Home {
            return None;
        }
        Some(match reads::read(self.store, mem, name, given)? {
            Read::Now(value) => Ok(value),
            Read::Run(machine, given) => Err(Stop::Run(machine, given)),
        })
    }

    /// What a built-in gives or throws for these values, `this` the first, or a hole if that takes the page's own code.
    fn example_of(
        &mut self,
        mem: &mut Mem,
        callee: Ref<Object>,
        given: &[Value],
    ) -> Result<Value, Stop> {
        let (this, given) = given.split_first().expect("`this` at least");
        if text::is_text(*this) && text::in_pieces(self.store, mem, *this).is_some() {
            let lays = machine::frame(Machine::LayFlat, &operands([*this]));
            self.at_once(mem, vec![lays])?;
        }
        let call = Invoke {
            callee: Value::object(callee),
            this: *this,
            new_target: Value::UNDEFINED,
            arguments: Args::of_slice(mem, given),
        };
        let mut frames = Vec::new();
        match self.goes_into(mem, &mut frames, call)? {
            Some(value) if frames.is_empty() => Ok(value),
            Some(value) => {
                put_into(&mut frames, value);
                self.at_once(mem, frames)
            }
            None => self.at_once(mem, frames),
        }
    }

    /// Begins a call of the solver's own: what it gives, or none where a frame is there for it. A hole where the page's code would run.
    fn goes_into(
        &mut self,
        mem: &mut Mem,
        frames: &mut Vec<[Value; FRAME]>,
        mut call: Invoke,
    ) -> Result<Option<Value>, Stop> {
        loop {
            let callee = call.callee.as_object();
            let Some(callee) = callee.filter(|r| mem.get(*r).is(Class::Native)) else {
                return Ok(Some(Value::HOLE));
            };
            let mut buffer = Vec::new();
            let given = call.arguments.slice(mem, &mut buffer);
            // The solver's own work, which no path is charged for: what has to spend something runs as a machine.
            let room = std::mem::replace(&mut self.room, 0);
            let made = self.run_native(mem, callee, call.this, call.new_target, given);
            self.room = room;
            match made {
                Ok(None) => {
                    let mut frame = [Value::HOLE; FRAME];
                    self.begin_native(mem, &mut frame, callee, call.this, call.new_target, given);
                    frames.push(frame);
                    return Ok(None);
                }
                Err(Stop::Run(machine, given)) => {
                    frames.push(machine::frame(machine, &given));
                    return Ok(None);
                }
                Err(Stop::Invoke(next)) => call = next,
                made => return made,
            }
        }
    }

    /// The result of the machine on top of the frames, and of those that wait for it, run to the end in one go: the solver's own work on an
    /// example, which no path is charged for or rests in. A hole where it wants the page's code or asks the path or the host.
    fn at_once(&mut self, mem: &mut Mem, mut frames: Vec<[Value; FRAME]>) -> Result<Value, Stop> {
        loop {
            let frame = frames.last_mut().expect("a machine that has not returned");
            let number = frame[machine::cell::MACHINE as usize].as_int();
            let machine = Machine::of(number.expect("a machine's frame"));
            let mut work = Work::new(0);
            let mut step = machine::Step {
                interpreter: self,
                mem,
                frame,
                work: &mut work,
            };
            let done = match machine.step(&mut step) {
                Next::More => continue,
                Next::Call(machine, given) => {
                    frames.push(machine::frame(machine, &given));
                    continue;
                }
                Next::Become(machine, given) => {
                    *frames.last_mut().expect("the frame that ran") =
                        machine::frame(machine, &given);
                    continue;
                }
                Next::Pattern(id) => {
                    crate::pattern::made(self.store, id);
                    continue;
                }
                Next::Return(value) => {
                    frames.pop();
                    Ok(Some(value))
                }
                Next::Throw(thrown) => Err(Stop::Throw(thrown)),
                Next::Invoke(call) => self.goes_into(mem, &mut frames, call),
                Next::Tail(call) => {
                    frames.pop();
                    self.goes_into(mem, &mut frames, call)
                }
                Next::Gap(gap) => Err(Stop::Gap(gap)),
                Next::Source { .. }
                | Next::Ask(_)
                | Next::Host { .. }
                | Next::Trace { .. }
                | Next::Caller { .. }
                | Next::Activation { .. }
                | Next::Wait { .. }
                | Next::NotIterable { .. }
                | Next::Resume { .. }
                | Next::Read { .. }
                | Next::Outside => return Ok(Value::HOLE),
            };
            match done {
                Ok(None) => {}
                Ok(Some(value)) if frames.is_empty() || value == Value::HOLE => return Ok(value),
                Ok(Some(value)) => put_into(&mut frames, value),
                Err(Stop::Throw(thrown)) => {
                    let catches = |frame: &[Value; FRAME]| {
                        frame[machine::cell::CATCH as usize].as_int().is_some()
                    };
                    while frames.pop_if(|frame| !catches(frame)).is_some() {}
                    let Some(frame) = frames.last_mut() else {
                        return Err(Stop::Throw(thrown));
                    };
                    frame[machine::cell::STAGE as usize] = frame[machine::cell::CATCH as usize];
                    frame[machine::cell::CATCH as usize] = thrown;
                }
                Err(stop) => return Err(stop),
            }
        }
    }

    /// Calls an unknown: what it returns is another one, whose example is what the example of the function returns for
    /// those of the arguments. `this` is the first of those given.
    ///
    /// Where that is one of the page's own, `call_of_page` asked whether the function is another, which has effects that nobody knows.
    pub fn call_unknown(
        &mut self,
        mem: &mut Mem,
        callee: Value,
        given: &[Value],
    ) -> Result<Value, Stop> {
        if spot::of(mem, callee).is_some() {
            // Nothing in JSON is a function.
            let shown = unknown::example(mem, callee).unwrap_or(Value::UNDEFINED);
            let shown = self.show(mem, shown);
            let error = self.type_error(mem, &format!("{shown} is not a function"));
            return Err(Stop::Throw(error));
        }
        let function = unknown::example(mem, callee).and_then(|v| v.as_object());
        let native = function.filter(|r| mem.get(*r).is(Class::Native));
        if unknown::sort(mem, callee).is_some() {
            let shown = self.show(mem, callee);
            let error = self.type_error(mem, &format!("{shown} is not a function"));
            return Err(Stop::Throw(error));
        }
        if native.is_none() {
            Assumed::Called.mark(mem, self.path);
        }
        let pattern = given.get(1).and_then(|v| v.as_object());
        if let Some(callee) = native
            && pattern.is_some_and(|r| mem.get(r).is(Class::Regexp))
            && unknown::example(mem, given[0]).is_some_and(text::is_text)
        {
            // What a pattern finds is asked where it is looked for, so the method runs on the unknown itself.
            return Err(Stop::Invoke(Invoke {
                callee: Value::object(callee),
                this: given[0],
                new_target: Value::UNDEFINED,
                arguments: Args::of_slice(mem, &given[1..]),
            }));
        }
        if let Some(native) = native
            && let Some(read) = self.read_of_text(mem, native, given)
        {
            return read;
        }
        let examples: Option<Vec<_>> = given.iter().map(|v| unknown::example(mem, *v)).collect();
        let example = match native.zip(examples) {
            Some((native, given)) => self.example_of(mem, native, &given)?,
            None => Value::HOLE,
        };
        let all: Vec<Value> = std::iter::once(callee)
            .chain(given.iter().copied())
            .collect();
        let name = native.map_or("a call of what is no function", |native| {
            self.native_of(mem, native).name
        });
        Ok(unknown::given_by(mem, &all, example, name))
    }

    /// Whether the example of an unknown function is no built-in, which is asked about before it is called.
    fn is_of_page(&self, mem: &Mem, callee: Value) -> bool {
        let example = unknown::example(mem, callee).and_then(Value::as_object);
        example.is_some_and(|r| mem.get(r).is_callable() && !mem.get(r).is(Class::Native))
    }

    fn begin_native(
        &mut self,
        mem: &mut Mem,
        frame: &mut [Value; FRAME],
        callee: Ref<Object>,
        this: Value,
        new_target: Value,
        given: &[Value],
    ) {
        let number = mem
            .get(callee)
            .own_cell(function::CODE)
            .as_int()
            .expect("its number") as u32;
        machine::begin(frame, Machine::native(number));
        let known = |mem: &Mem, v: Value| unknown::known(mem, v).unwrap_or(v);
        frame[native::THIS] = known(mem, this);
        frame[native::NEW_TARGET] = new_target;
        frame[native::COUNT] = Value::int(given.len() as i32);
        frame[native::CALLEE] = Value::object(callee);
        let near = &mut frame[native::A..native::A + Args::NEAR];
        near.fill(Value::UNDEFINED);
        for (near, given) in near.iter_mut().zip(given) {
            *near = known(mem, *given);
        }
        if given.len() > Args::NEAR {
            frame[native::ARGUMENTS] = Args::of_slice(mem, given).row(mem);
        }
    }

    /// Puts the frame of a built-in that is a machine on the stack.
    pub fn push_native(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        callee: Ref<Object>,
        this: Value,
        new_target: Value,
        given: &[Value],
    ) {
        let number = mem.get(callee).own_cell(function::CODE).as_int();
        let machine = Machine::native(number.expect("its number") as u32);
        stack.push(mem, machine.cells(self.store), Value::HOLE, 0, 0, 1);
        self.begin_native(mem, stack.frame(), callee, this, new_target, given);
    }

    /// The object a base constructor starts with.
    pub fn new_object(&self, mem: &mut Mem, above: Ref<Object>) -> Ref<Object> {
        Object::make(mem, Class::Ordinary, self.roots[0], above, 4).0
    }

    /// Gives a result to the frame on top, which waits for it.
    pub fn deliver(&mut self, mem: &Mem, stack: &mut Stack, value: Value) -> Leave {
        let frame = stack.frame();
        if frame[machine::cell::MACHINE as usize].as_int().is_some() {
            let into = frame[machine::cell::INTO as usize].as_int();
            frame[into.expect("a machine says where a result goes") as usize] = value;
            return Leave::Frames;
        }
        // The instruction that waits says what its result is for.
        let ops = &self.store.code(crate::interpret::running(mem, frame)).ops;
        receive(&ops[crate::interpret::resting(frame) - 1], frame, value);
        Leave::Frames
    }

    /// The code of a function, if it was made and this thread remembers its sites.
    #[inline]
    pub fn made(&self, number: u32) -> Option<&'s Code> {
        let sites = self.sites();
        self.store
            .made(number)
            .filter(|code| code.last_site() <= sites && i64::from(number) != self.meets)
    }
}

/// Gives the result of what an instruction waited for to its frame.
pub fn receive(op: &Op, frame: &mut [Value; FRAME], value: Value) {
    let (jump, at) = match *op {
        Op::Compare { to, .. }
        | Op::CompareConstant { to, .. }
        | Op::Math { to, .. }
        | Op::MathInt { to, .. }
        | Op::Add { to, .. }
        | Op::Sub { to, .. }
        | Op::Mul { to, .. }
        | Op::AddInt { to, .. }
        | Op::SubInt { to, .. }
        | Op::Negate { to, .. }
        | Op::ToNumber { to, .. }
        | Op::ToNumeric { to, .. }
        | Op::Increase { to, .. }
        | Op::BitNot { to, .. }
        | Op::ToText { to, .. }
        | Op::ToKey { to, .. }
        | Op::GetGlobal { to, .. }
        | Op::GetGlobalOrUndefined { to, .. }
        | Op::GetProperty { to, .. }
        | Op::GetMethod { to, .. }
        | Op::GetSuper { to, .. }
        | Op::GetItem { to, .. }
        | Op::GetPrivate { to, .. }
        | Op::HasPrivate { to, .. }
        | Op::Delete { to, .. }
        | Op::HasName { to, .. }
        | Op::ToObject { to, .. }
        | Op::Eval { to, .. }
        | Op::In { to, .. }
        | Op::InstanceOf { to, .. }
        | Op::Call { to, .. }
        | Op::CallWith { to, .. }
        | Op::New { to, .. }
        | Op::Construct { to, .. }
        | Op::ConstructWith { to, .. }
        | Op::CopyRest { to, .. }
        | Op::Enumerate { to, .. }
        | Op::Await { to, .. }
        | Op::Yield { to, .. }
        | Op::YieldResult { to, .. }
        | Op::Delegate { to, .. }
        | Op::Import { to, .. }
        | Op::Iterate { to, .. } => {
            frame[to as usize] = value;
            return;
        }
        Op::Step { to, iterator, at } => {
            if value != Value::HOLE {
                frame[to as usize] = value;
                frame[iterator as usize + 2] = Value::FALSE;
                return;
            }
            (true, at)
        }
        Op::Use { of, .. } => {
            frame[of as usize] = value;
            return;
        }
        Op::Dispose { to, at, .. } => {
            if value != Value::HOLE {
                frame[to as usize] = value;
                return;
            }
            (true, at)
        }
        Op::StepOr { to, iterator } => {
            let done = value == Value::HOLE;
            frame[to as usize] = if done { Value::UNDEFINED } else { value };
            frame[iterator as usize + 2] = Value::boolean(done);
            return;
        }
        // Residual: an unknown that a getter gave for `done` is taken for true. The diff that lets a delivered value be asked
        // about rests here; until then such an iterator ends.
        Op::Done { at, .. } => (
            !matches!(value, Value::FALSE | Value::UNDEFINED | Value::NULL)
                && value != Value::int(0),
            at,
        ),
        Op::JumpStrictEqual { at, .. }
        | Op::JumpIf { at, .. }
        | Op::JumpIfConstant { at, .. }
        | Op::JumpLess { at, .. } => (value == Value::TRUE, at),
        Op::JumpNotStrictEqual { at, .. }
        | Op::JumpUnless { at, .. }
        | Op::JumpUnlessConstant { at, .. }
        | Op::JumpNotLess { at, .. } => (value != Value::TRUE, at),
        Op::SetGlobal { .. }
        | Op::SetProperty { .. }
        | Op::SetItem { .. }
        | Op::SetSuper { .. }
        | Op::SetPrivate { .. }
        | Op::Define { .. }
        | Op::DefinePrivate { .. }
        | Op::CopyProperties { .. }
        | Op::AppendAll { .. }
        | Op::Fields { .. }
        | Op::Close { .. } => return,
        op => unreachable!("{op:?} waits for nothing"),
    };
    if jump {
        frame[cell::PC as usize] = Value::int(at as i32);
    }
}

/// The host's call that asks which function of the page it is that a name is called by which nothing says: a `Row` of it and its `this`, or
/// undefined.
pub const WHOSE: &str = "whose";

/// Calls an unknown whose example is a function of the page, or makes an object by one: the path is asked whether it is that function. The
/// function, `this`, new.target and a `Row` of the arguments.
///
/// One that [`spot::may_be_function`] is the page's own that has its name, where the host says one, and else gives a member `()` of it, which is
/// sought as all else there is. It is taken to do nothing then, and to give the same at each call with the same first word.
pub fn call_of_page(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 if spot::may_be_function(s.interpreter.store, s.mem, s.at(A)) => {
            let whose = Value::name(s.interpreter.store.name(WHOSE).0);
            return s.run(Machine::Host, [whose, s.at(A)], OWN, 1);
        }
        1 => {
            let own = s.at(OWN).as_handle::<{ tag::STATE }, Row>();
            let own = own.map(|own| *s.mem.get(own).cells);
            let own = own.filter(|_| s.at(C) == Value::UNDEFINED);
            if let Some([callee, this]) = own.map(|own| [0, 1].map(|i| own.get(s.mem, i))) {
                return Next::Tail(Invoke {
                    callee: callee.expect("a function"),
                    this: this.expect("and what has it"),
                    new_target: Value::UNDEFINED,
                    arguments: Args::of_row(s.mem, s.at(D)),
                });
            }
            // `get('page')` gives another value than `get('sort')`.
            let first = s.mem.get(Row::at(s.at(D))).cells.get(s.mem, 0);
            let first = first
                .and_then(|v| v.as_name())
                .map(|name| s.interpreter.store.text(Name(name)).to_string());
            let is_word = |text: &String| {
                !text.is_empty()
                    && text
                        .chars()
                        .all(|c| c.is_alphanumeric() || "-_.".contains(c))
            };
            let gives = s
                .interpreter
                .store
                .name(&format!("({})", first.filter(is_word).unwrap_or_default()));
            return s.get_name(s.at(A), gives, OWN, 2);
        }
        2 => return Next::Return(s.at(OWN)),
        _ => {}
    }
    let (callee, this, row) = (s.at(A), s.at(B), s.at(D));
    let new_target = s.at(C);
    let example = unknown::example(s.mem, callee);
    let function = example.filter(|v| operate::is_callable(s.mem, *v));
    if let Some(function) = function {
        let is_it = Question::Compare(Compare::StrictEqual, callee, function);
        if need!(s.ask_whether(is_it)) {
            return Next::Tail(Invoke {
                callee: function,
                this,
                new_target: if new_target == callee {
                    function
                } else {
                    new_target
                },
                arguments: Args::of_row(s.mem, row),
            });
        }
    }
    let mut all = vec![callee, this];
    let given = *s.mem.get(Row::at(row)).cells;
    all.extend((0..given.len()).filter_map(|i| given.get(s.mem, i)));
    Assumed::Called.mark(s.mem, s.interpreter.path);
    Next::Return(unknown::untold(s.mem, &all))
}
