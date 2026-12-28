//! Functions that rest in their middle: ECMAScript §27.5 Generator Objects, §27.6 AsyncGenerator Objects and §27.7.5 Async
//! Functions Abstract Operations. A frame that rests is a `Row` of its cells, so it costs its own size and nothing of the
//! stack below it.

use crate::builtins::promise::{self, Reaction};
use crate::interpret::{Interpreter, Leave, Rest, running};
use crate::machine::{self, A, B, C, D, Machine, Next, OWN, Step, operands};
use crate::need;
use crate::object::{Class, Object, ObjectValue, Row};
use crate::property::Key;
use crate::realm::Intrinsic;
use crate::store::Name;
use renderer_content::code::{Op, cell};
use renderer_heap::{List, Mem, Ref, Stack, Value};

/// How a frame goes on with the value it gets.
pub const NEXT: i32 = 0;
pub const THROW: i32 = 1;
pub const RETURN: i32 = 2;

/// Where a generator stands: ECMAScript §27.5.3 Generator Abstract Operations, [[GeneratorState]].
pub const START: i32 = 0;
pub const RESTS: i32 = 1;
pub const RUNS: i32 = 2;
pub const ENDED: i32 = 3;
/// Of an asynchronous one that has ended and waits for the value of a `return`.
pub const WAITS: i32 = 4;

/// The cells of a generator.
pub const FRAME: u32 = 0;
pub const STATE: u32 = 1;
/// Of an asynchronous one: a `Row` of its requests, three values each, and how many were answered.
pub const QUEUE: u32 = 2;
pub const ANSWERED: u32 = 3;

impl Interpreter<'_> {
    /// Takes the frame on top off the stack, and keeps it.
    pub fn put_aside(&self, mem: &mut Mem, stack: &mut Stack) -> Value {
        let size = stack.size();
        let cells: Vec<Value> = stack.frame()[1..size].to_vec();
        stack.pop(mem);
        let list = List::with_room(mem, cells.len() as u32).extend(mem, cells);
        Row::value(Row::of(mem, list))
    }

    /// Puts a frame that was kept on the stack, with the value it waits for.
    pub fn resume(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        frame: Value,
        value: Value,
        how: i32,
    ) -> Leave {
        let list = *mem.get(Row::at(frame)).cells;
        let size = list.len() as usize + 1;
        let machine = list.get(mem, u32::from(machine::cell::MACHINE) - 1);
        let is_native = machine.is_some_and(|v| v.as_int().is_some());
        let names = if is_native {
            machine::native::CALLEE
        } else {
            cell::FUNCTION as usize
        };
        let function = list.get(mem, names as u32 - 1);
        let function = function.and_then(|v| v.as_object());
        let function = mem.get(function.expect("a frame names its function"));
        if self.leaves_realm(mem, function) {
            let realm = self.realm_of(mem, function).expect("a function has one");
            self.cross(mem, stack, realm);
        }
        stack.push(mem, size, Value::HOLE, 0, 0, 1);
        let cells = stack.frame();
        for (i, cell) in cells[1..size].iter_mut().enumerate() {
            *cell = list.get(mem, i as u32).unwrap_or(Value::HOLE);
        }
        if is_native {
            return match how {
                THROW => Leave::Throw(value),
                _ => self.deliver(mem, stack, value),
            };
        }
        let ops = &self.store.code(running(mem, cells)).ops;
        match ops[crate::interpret::resting(cells) - 1] {
            Op::YieldResult { to, .. } => {
                cells[to as usize] = value;
                cells[to as usize + 1] = Value::int(how);
                return Leave::Frames;
            }
            // The variable that waits for it keeps what it held.
            Op::Yield { .. } | Op::Await { .. } if how == THROW => {}
            Op::Yield { to, .. } => {
                cells[to as usize] = value;
                cells[to as usize + 1] = Value::boolean(how == RETURN);
            }
            Op::Await { to, .. } => cells[to as usize] = value,
            Op::Generate { .. } | Op::Linked => {}
            op => unreachable!("{op:?} does not rest"),
        }
        if how == THROW {
            return Leave::Throw(value);
        }
        Leave::Frames
    }

    /// What an instruction does that rests in the middle of its function or leaves it for good. The frame on top is the
    /// function's.
    pub fn suspend(&mut self, mem: &mut Mem, stack: &mut Stack, op: Op) -> Leave {
        let code = self.store.code(running(mem, stack.frame()));
        let own = stack.frame()[code.generator as usize];
        match op {
            Op::Begin { promise } => {
                let made = self.new_promise(mem);
                stack.frame()[promise as usize] = made;
                Leave::Frames
            }
            Op::Generate { to } => {
                let function = stack.frame()[cell::FUNCTION as usize];
                let function = function.as_object().expect("a frame names its function");
                let (class, default) = if code.is_async {
                    (Class::AsyncGenerator, Intrinsic::AsyncGeneratorPrototype)
                } else {
                    (Class::Generator, Intrinsic::GeneratorPrototype)
                };
                // Residual: the function's `prototype` is its own data property. One that a page made an accessor is not
                // called; the diff that reads it as a step does.
                let above = self.get_now(mem, function, Key::Name(Name::PROTOTYPE));
                let above = above.as_object().unwrap_or(self.intrinsic(mem, default));
                let own = if code.is_async {
                    let queue = Row::value(Row::of(mem, List::default()));
                    vec![Value::HOLE, Value::int(START), queue, Value::int(0)]
                } else {
                    vec![Value::HOLE, Value::int(START)]
                };
                let generator = self.object_of(mem, class, above, &own);
                stack.frame()[to as usize] = Value::object(generator);
                let frame = self.put_aside(mem, stack);
                mem.edit(generator).set_own_cell(FRAME, frame);
                self.leave_frame(mem, stack, Value::object(generator))
            }
            Op::Yield { a, .. } | Op::YieldResult { a, .. } => {
                let value = stack.frame()[a as usize];
                let generator = own.as_object().expect("a generator's frame names it");
                let frame = self.put_aside(mem, stack);
                let object = mem.edit(generator);
                object.set_own_cell(FRAME, frame);
                object.set_own_cell(STATE, Value::int(RESTS));
                if code.is_async {
                    let given = [own, value, Value::FALSE, Value::int(NEXT)];
                    self.push_machine(mem, stack, Machine::Drain, &operands(given));
                    return Leave::Frames;
                }
                let value = match op {
                    Op::Yield { .. } => self.iterator_result(mem, value, false),
                    _ => value,
                };
                self.leave_frame(mem, stack, value)
            }
            Op::Await { a, .. } => {
                let value = stack.frame()[a as usize];
                let frame = self.put_aside(mem, stack);
                // The caller of the first part of an asynchronous function gets its promise, and nobody else looks.
                let given = [value, frame, own];
                self.push_machine(mem, stack, Machine::Await, &operands(given));
                Leave::Frames
            }
            Op::Finish { a, throws, .. } => {
                let value = stack.frame()[a as usize];
                let first = stack.at_first();
                debug_assert!(
                    !first || !code.is_generator,
                    "a generator runs for its caller"
                );
                stack.pop(mem);
                if !code.is_generator {
                    let given = [own, value, Value::boolean(throws)];
                    self.push_machine(mem, stack, Machine::Settle, &operands(given));
                    return Leave::Frames;
                }
                let generator = own.as_object().expect("a generator's frame names it");
                let object = mem.edit(generator);
                object.set_own_cell(FRAME, Value::HOLE);
                object.set_own_cell(STATE, Value::int(ENDED));
                if code.is_async {
                    let how = if throws { THROW } else { NEXT };
                    let given = [own, value, Value::TRUE, Value::int(how)];
                    self.push_machine(mem, stack, Machine::Drain, &operands(given));
                    return Leave::Frames;
                }
                if throws {
                    return Leave::Throw(value);
                }
                let value = self.iterator_result(mem, value, true);
                self.leave_frame(mem, stack, value)
            }
            Op::Delegate { iterator, .. } => {
                let at = iterator as usize;
                let cells = stack.frame();
                let given = [cells[at], cells[at + 1], cells[at + 3], cells[at + 4]];
                Leave::Call(Machine::Delegate, operands(given))
            }
            // Whoever links the module has its frame.
            Op::Linked => {
                let frame = self.put_aside(mem, stack);
                self.leave_frame(mem, stack, frame)
            }
            Op::Import { a, .. } => {
                let cells = stack.frame();
                let (specifier, options) = (cells[a as usize], cells[a as usize + 1]);
                let from = self.host_of(mem, cells[cell::FUNCTION as usize]);
                Leave::Call(Machine::Import, operands([from, specifier, options]))
            }
            Op::ImportMeta { to } => {
                let meta = self.meta(mem, stack.frame()[cell::FUNCTION as usize]);
                stack.frame()[to as usize] = meta;
                Leave::Frames
            }
            op => unreachable!("{op:?} does not rest"),
        }
    }

    /// Gives the caller of a frame that was just taken off its result.
    fn leave_frame(&mut self, mem: &Mem, stack: &mut Stack, value: Value) -> Leave {
        if stack.size() == 0 {
            return Leave::Rest(Rest::Done(value));
        }
        self.deliver(mem, stack, value)
    }
}

/// Whether the object of a cell is a generator of the class, which its state lets go on.
fn state(s: &Step<'_, '_>, r: Ref<Object>) -> i32 {
    let state = s.mem.get(r).own_cell(STATE).as_int();
    state.expect("a generator's state")
}

/// §27.5.1.2 %GeneratorPrototype%.next ( value ), §27.5.1.3 return and §27.5.1.4 throw.
pub fn send(s: &mut Step<'_, '_>, how: i32) -> Next {
    let this = s.at(machine::native::THIS);
    let r = this
        .as_object()
        .filter(|r| s.mem.get(*r).is(Class::Generator));
    let Some(r) = r else {
        let name = ["next", "throw", "return"][how as usize];
        let v = s.show(this);
        return s.type_error(&format!(
            "{name} method called on incompatible receiver {v}"
        ));
    };
    let value = s.at(machine::native::A);
    let at = match state(s, r) {
        RUNS => return s.type_error("Generator is already running"),
        START if how != NEXT => {
            let object = s.mem.edit(r);
            object.set_own_cell(FRAME, Value::HOLE);
            object.set_own_cell(STATE, Value::int(ENDED));
            ENDED
        }
        at => at,
    };
    if at == ENDED {
        return match how {
            THROW => Next::Throw(value),
            _ => {
                let value = if how == NEXT { Value::UNDEFINED } else { value };
                Next::Return(s.interpreter.iterator_result(s.mem, value, true))
            }
        };
    }
    let frame = s.mem.get(r).own_cell(FRAME);
    let object = s.mem.edit(r);
    object.set_own_cell(FRAME, Value::HOLE);
    object.set_own_cell(STATE, Value::int(RUNS));
    Next::Resume { frame, value, how }
}

/// §27.6.1.2 %AsyncGeneratorPrototype%.next ( value ), return and throw: §27.6.3.4 AsyncGeneratorEnqueue ( generator,
/// completion, promiseCapability ), and the generator goes on if nothing holds it.
pub fn request(s: &mut Step<'_, '_>, how: i32) -> Next {
    const PROMISE: usize = machine::native::OWN;
    if s.stage() == 1 {
        return Next::Return(s.at(PROMISE));
    }
    let promise = s.interpreter.new_promise(s.mem);
    s.set(PROMISE, promise);
    let this = s.at(machine::native::THIS);
    let r = this
        .as_object()
        .filter(|r| s.mem.get(*r).is(Class::AsyncGenerator));
    let Some(r) = r else {
        let v = s.show(this);
        let text = format!("next method called on incompatible receiver {v}");
        let error = s.interpreter.type_error(s.mem, &text);
        s.interpreter.reject(s.mem, promise, error);
        return Next::Return(promise);
    };
    let queue = Row::at(s.mem.get(r).own_cell(QUEUE));
    let value = s.at(machine::native::A);
    for v in [Value::int(how), value, promise] {
        Row::push(s.mem, queue, v);
    }
    if matches!(state(s, r), RUNS | WAITS) {
        return Next::Return(promise);
    }
    s.run(Machine::Drain, [this], machine::cell::INTO as usize, 1)
}

/// Answers the requests of an asynchronous generator: §27.6.3.10 AsyncGeneratorDrainQueue ( generator ) and §27.6.3.6
/// AsyncGeneratorResume ( generator, completion ). The cells: the generator, and a value it gave with whether it is done
/// and how it ended, a hole where it gave none.
pub fn drain(s: &mut Step<'_, '_>) -> Next {
    let r = s.object(A);
    let queue = Row::at(s.mem.get(r).own_cell(QUEUE));
    let answered = s.mem.get(r).own_cell(ANSWERED).as_int().expect("a count") as u32;
    let request = |s: &Step<'_, '_>, i: u32| {
        let cells = *s.mem.get(queue).cells;
        cells.get(s.mem, answered * 3 + i)
    };
    match s.stage() {
        // §27.6.3.5 AsyncGeneratorCompleteStep ( generator, completion, done ).
        0 if s.at(B) != Value::HOLE => {
            let promise = request(s, 2).expect("a request is answered");
            let count = s.mem.get(queue).cells.len() / 3;
            if answered + 1 == count {
                s.mem.edit(queue).cells = List::default();
                s.mem.edit(r).set_own_cell(ANSWERED, Value::int(0));
            } else {
                let next = Value::int(answered as i32 + 1);
                s.mem.edit(r).set_own_cell(ANSWERED, next);
            }
            let (value, done, how) = (s.at(B), s.at(C), s.at(D));
            s.set(B, Value::HOLE);
            let throws = how == Value::int(THROW);
            let value = if throws {
                value
            } else {
                s.interpreter
                    .iterator_result(s.mem, value, done == Value::TRUE)
            };
            let given = [promise, value, Value::boolean(throws)];
            s.run(Machine::Settle, given, machine::cell::INTO as usize, 0)
        }
        _ => {
            let (Some(how), Some(value)) = (request(s, 0), request(s, 1)) else {
                return Next::Return(Value::UNDEFINED);
            };
            let how = how.as_int().expect("how a request is made");
            let mut at = state(s, r);
            if at == RUNS || at == WAITS {
                return Next::Return(Value::UNDEFINED);
            }
            if at == START && how != NEXT {
                at = ENDED;
                s.mem.edit(r).set_own_cell(FRAME, Value::HOLE);
            }
            if at != ENDED {
                let frame = s.mem.get(r).own_cell(FRAME);
                let object = s.mem.edit(r);
                object.set_own_cell(FRAME, Value::HOLE);
                object.set_own_cell(STATE, Value::int(RUNS));
                return Next::Resume { frame, value, how };
            }
            s.mem.edit(r).set_own_cell(STATE, Value::int(ENDED));
            if how == RETURN {
                // §27.6.3.9 AsyncGeneratorAwaitReturn ( generator ).
                s.mem.edit(r).set_own_cell(STATE, Value::int(WAITS));
                let of = [value, s.at(A), Value::UNDEFINED, Value::TRUE];
                return s.run_last(Machine::Await, of);
            }
            s.set(B, if how == NEXT { Value::UNDEFINED } else { value });
            s.set(C, Value::TRUE);
            s.set(D, Value::int(how));
            Next::More
        }
    }
}

/// §27.7.5.3 Await ( value ): the value, the frame that rests, and what its caller gets. With a fourth cell that is true
/// what waits is an asynchronous generator that has ended, for the value of a `return`.
pub fn await_(s: &mut Step<'_, '_>) -> Next {
    const NOW: usize = OWN;
    let value = s.at(A);
    let returns = s.at(D) == Value::TRUE;
    let kind = if returns {
        Reaction::Ended
    } else {
        Reaction::Resumes
    };
    match s.stage() {
        // §27.2.4.7.1 PromiseResolve ( C, x ). What reading its constructor throws goes where the function waits.
        0 => {
            if !promise::is_promise(s.mem, value) {
                return s.to(2);
            }
            s.catch_at(4);
            s.get_name(value, Name::CONSTRUCTOR, NOW, 1)
        }
        1 => {
            s.catch_no_more();
            let own = s
                .interpreter
                .intrinsic(s.mem, Intrinsic::PromiseConstructor);
            if s.at(NOW) == Value::object(own) {
                return s.give(NOW, value, 3);
            }
            s.to(2)
        }
        2 => {
            let promise = s.interpreter.new_promise(s.mem);
            s.run(Machine::Settle, [promise, value, Value::FALSE], NOW, 3)
        }
        3 => {
            let (promise, waits) = (s.at(NOW), s.at(B));
            let reaction = [Value::int(kind as i32), waits, Value::HOLE, Value::HOLE];
            s.interpreter.react(s.mem, promise, &reaction);
            Next::Return(s.at(C))
        }
        _ => {
            let thrown = s.caught();
            let promise = s.interpreter.new_promise(s.mem);
            s.interpreter.reject(s.mem, promise, thrown);
            s.give(NOW, promise, 3)
        }
    }
}

/// One turn of `yield*`: the iterator, its `next`, what was received and how. The result is what the iterator gave, or a
/// hole where it has no `return` and the generator returns by itself.
pub fn delegate(s: &mut Step<'_, '_>) -> Next {
    const METHOD: usize = OWN;
    let (iterator, value) = (s.at(A), s.at(C));
    let how = s.at(D).as_int().expect("how it was received");
    match s.stage() {
        0 => match how {
            NEXT => s.call(s.at(B), iterator, &[value], METHOD, 9),
            THROW => s.get_name(iterator, Name::THROW, METHOD, 1),
            _ => s.get_name(iterator, Name::RETURN, METHOD, 2),
        },
        1 => match need!(s.method(METHOD)) {
            Some(method) => s.call(method, iterator, &[value], METHOD, 9),
            // The iterator gets a chance to clean up, and the generator learns that the protocol was not kept.
            None => s.run(Machine::CloseIterator, [iterator, Value::FALSE], METHOD, 3),
        },
        2 => match need!(s.method(METHOD)) {
            Some(method) => s.call(method, iterator, &[value], METHOD, 9),
            None => Next::Return(Value::HOLE),
        },
        3 => s.type_error("The iterator does not provide a 'throw' method"),
        _ => Next::Return(s.at(METHOD)),
    }
}
