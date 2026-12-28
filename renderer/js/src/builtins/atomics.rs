//! ECMAScript §25.4 The Atomics Object. The agents of a page have turns in one world, so each operation is atomic by itself, and what is left
//! of the section is who waits for whom: §25.4.1 "Waiter Record" and "WaiterList Records".

use crate::builtins::{ConstantOf, Native, now, steps, tag, typed_array};
use crate::bytes::{Bytes, Element, Window};
use crate::convert::Unary;
use crate::interpret::Interpreter;
use crate::machine::native::{A, B, C, D, OWN};
use crate::machine::{Machine, Next, Step};
use crate::need;
use crate::object::{ObjectValue, tag as tags};
use crate::property::Key;
use crate::realm::Intrinsic::Atomics;
use crate::realm::Realm;
use crate::store::{Name, PLAIN, Store};
use crate::unknown::Path;
use renderer_heap::{List, Mem, Ref, Value, record};

record! {
    /// One that waits at a place of bytes that agents share: a script that stands still, or a promise.
    pub struct Waiter = 164 {
        /// What became of it, an `End`, or 0.
        end: u16,
        at: u32,
        bytes: Ref<Bytes>,
        /// When it ends at the latest by its agent's clock, and once it was woken when that was by the clock of who did it.
        pub by: f64,
        /// That of `waitAsync`, or a hole where a script stands still.
        promise: Value,
        realm: Ref<Realm>,
        /// Its agent.
        path: Ref<Path>,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum End {
    Woken = 1,
    TimedOut = 2,
}

/// The name under which the host is told that a script waits: see [`waits`].
const WAIT: &str = "Atomics.wait";

pub const NATIVES: &[Native] = &[
    steps(Atomics, "load", 2, 2, |s| access(s, "load", Does::Load)),
    steps(Atomics, "store", 3, 2, |s| access(s, "store", Does::Store)),
    steps(Atomics, "add", 3, 2, |s| {
        access(s, "add", Does::Modify(u64::wrapping_add))
    }),
    steps(Atomics, "sub", 3, 2, |s| {
        access(s, "sub", Does::Modify(u64::wrapping_sub))
    }),
    steps(Atomics, "and", 3, 2, |s| {
        access(s, "and", Does::Modify(|old, v| old & v))
    }),
    steps(Atomics, "or", 3, 2, |s| {
        access(s, "or", Does::Modify(|old, v| old | v))
    }),
    steps(Atomics, "xor", 3, 2, |s| {
        access(s, "xor", Does::Modify(|old, v| old ^ v))
    }),
    steps(Atomics, "exchange", 3, 2, |s| {
        access(s, "exchange", Does::Modify(|_, v| v))
    }),
    steps(Atomics, "compareExchange", 4, 2, |s| {
        access(s, "compareExchange", Does::CompareExchange)
    }),
    steps(Atomics, "isLockFree", 1, 0, |s| match s.stage() {
        0 => s.convert(Unary::Integer, A, 1),
        _ => Next::Return(Value::boolean([1.0, 2.0, 4.0, 8.0].contains(&s.number(A)))),
    }),
    steps(Atomics, "wait", 4, 3, |s| wait(s, true)),
    steps(Atomics, "waitAsync", 4, 3, |s| wait(s, false)),
    steps(Atomics, "notify", 3, 2, notify),
    now(Atomics, "pause", 0, |call| {
        let v = call.argument(0);
        let is_one = v == Value::UNDEFINED || v.as_number().is_some_and(|v| v.fract() == 0.0);
        match is_one {
            true => Ok(Value::UNDEFINED),
            false => Err(call.type_error("Atomics.pause argument must be undefined or an integer")),
        }
    }),
];

pub const CONSTANTS: &[ConstantOf] = &[tag(Atomics, "Atomics")];

enum Does {
    Load,
    Store,
    /// §25.4.3.17 AtomicReadModifyWrite ( typedArray, index, value, op ), of the element's bits.
    Modify(fn(u64, u64) -> u64),
    CompareExchange,
}

/// How many elements the array had as the function began, and which one it is for.
const LENGTH: usize = OWN;
const AT: usize = OWN + 1;

/// §25.4.3.1 ValidateIntegerTypedArray ( typedArray, waitable ) of the first argument, with how many elements it has.
fn validated(s: &mut Step<'_, '_>, name: &str, is_waitable: bool) -> Result<(Window, u32), Next> {
    let v = s.at(A);
    let window = typed_array::typed(s.mem, v).map(|r| Window::of(s.mem, r));
    let is_one = |of: &Window| match is_waitable {
        true => matches!(of.element, Element::Int32 | Element::BigInt64),
        false => !matches!(
            of.element,
            Element::Uint8Clamped | Element::Float16 | Element::Float32 | Element::Float64
        ),
    };
    let Some(window) = window.filter(is_one) else {
        let of = if is_waitable {
            "int32 or BigInt64"
        } else {
            "integer"
        };
        let v = s.show(v);
        return Err(s.type_error(&format!("{v} is not an {of} typed array.")));
    };
    match window.now(s.mem) {
        Some(length) => Ok((window, length)),
        None => Err(s.type_error(&format!(
            "Cannot perform Atomics.{name} on a detached or out-of-bounds ArrayBuffer"
        ))),
    }
}

/// §25.4.3.2 ValidateAtomicAccess ( taRecord, requestIndex ): the element, whose index was converted.
fn place(s: &mut Step<'_, '_>) -> Result<u32, Next> {
    let at = s.number(B);
    if (0.0..s.number(LENGTH)).contains(&at) {
        return Ok(at as u32);
    }
    let at = crate::number::text(at);
    Err(s.range_error(&format!("Invalid atomic access index: {at}")))
}

fn access(s: &mut Step<'_, '_>, name: &str, does: Does) -> Next {
    let stage = s.stage();
    if stage == 0 {
        let (_, length) = need!(validated(s, name, false));
        s.set_number(LENGTH, length.into());
        return s.convert(Unary::Integer, B, 1);
    }
    let r = s.object(A);
    let window = Window::of(s.mem, r);
    let how = if window.element.is_big() {
        Unary::BigInt
    } else {
        Unary::Integer
    };
    if stage == 1 {
        let at = need!(place(s));
        s.set_number(AT, at.into());
        if !matches!(does, Does::Load) {
            return s.convert(how, C, 2);
        }
    }
    if stage == 2 && matches!(does, Does::CompareExchange) {
        return s.convert(how, D, 3);
    }
    // §25.4.3.4 RevalidateAtomicAccess ( typedArray, byteIndexInBuffer ).
    let (_, length) = need!(validated(s, name, false));
    let at = s.number(AT) as u32;
    if at >= length {
        return s.range_error(&format!("Invalid atomic access index: {at}"));
    }
    let size = window.element.size();
    let place = window.offset + at * size;
    let bytes = Bytes::at(s.mem, window.buffer);
    let bits = |s: &Step<'_, '_>, cell: usize| {
        let bits = window.element.bits(s.mem, s.frame[cell]);
        bits & (u64::MAX >> (64 - 8 * size))
    };
    let old = Bytes::read(s.mem, bytes, place, size);
    let new = match does {
        Does::Load => None,
        Does::Store => {
            let new = bits(s, C);
            Bytes::write(s.mem, bytes, place, size, new);
            return Next::Return(s.at(C));
        }
        Does::Modify(does) => Some(does(old, bits(s, C))),
        Does::CompareExchange => (old == bits(s, C)).then(|| bits(s, D)),
    };
    if let Some(new) = new {
        Bytes::write(s.mem, bytes, place, size, new);
    }
    Next::Return(window.element.value(s.mem, old))
}

/// §25.4.3.14 DoWait ( mode, typedArray, index, value, timeout ).
fn wait(s: &mut Step<'_, '_>, is_sync: bool) -> Next {
    const GOT: usize = OWN + 2;
    let name = if is_sync { "wait" } else { "waitAsync" };
    match s.stage() {
        0 => {
            let (window, length) = need!(validated(s, name, true));
            if !s.mem.get(Bytes::at(s.mem, window.buffer)).is_shared() {
                let v = s.show(s.at(A));
                return s.type_error(&format!("{v} is not a shared typed array."));
            }
            s.set_number(LENGTH, length.into());
            return s.convert(Unary::Integer, B, 1);
        }
        1 => {
            let at = need!(place(s));
            s.set_number(AT, at.into());
            let is_big = Window::of(s.mem, s.object(A)).element.is_big();
            let how = if is_big { Unary::BigInt } else { Unary::Number };
            return s.convert(how, C, 2);
        }
        2 => return s.convert(Unary::Number, D, 3),
        3 => {}
        _ => {
            let end = end_of(s.mem, s.frame[GOT]);
            return Next::Return(word(s.interpreter.store, end));
        }
    }
    if is_sync && s.mem.get(s.interpreter.path).can_suspend == 0 {
        return s.type_error("Atomics.wait cannot be called in this context");
    }
    let window = Window::of(s.mem, s.object(A));
    let size = window.element.size();
    let at = window.offset + s.number(AT) as u32 * size;
    let bytes = Bytes::at(s.mem, window.buffer);
    let wanted = window.element.bits(s.mem, s.frame[C]);
    let most = s.number(D);
    let most = if most.is_nan() {
        f64::INFINITY
    } else {
        most.max(0.0)
    };
    let now = match Bytes::read(s.mem, bytes, at, size) == wanted {
        false => Some("not-equal"),
        true if most == 0.0 => Some("timed-out"),
        true => None,
    };
    let now = now.map(|word| Value::name(s.interpreter.store.name(word).0));
    if let Some(now) = now.filter(|_| is_sync) {
        return Next::Return(now);
    }
    let v = now.unwrap_or_else(|| {
        let promise = match is_sync {
            true => Value::HOLE,
            false => s.interpreter.new_promise(s.mem),
        };
        begins(s.interpreter, s.mem, (bytes, at), most, promise)
    });
    if is_sync {
        s.set(GOT, v);
        return stands_still(s, v, crate::machine::cell::INTO.into(), 4);
    }
    let promise = v
        .as_handle::<{ tags::STATE }, Waiter>()
        .filter(|_| now.is_none());
    let v = promise.map_or(v, |r| s.mem.get(r).promise);
    let above = s.mem.get(s.interpreter.realm).object_prototype;
    let r = s.interpreter.new_object(s.mem, above);
    for (name, v) in [("async", Value::boolean(now.is_none())), ("value", v)] {
        let key = Key::Name(s.interpreter.store.name(name));
        s.interpreter.define_own(s.mem, r, key, v, PLAIN);
    }
    Next::Return(Value::object(r))
}

/// §25.4.3.8 AddWaiter ( WL, waiterRecord ): one waits at the place, so many milliseconds at the most, with its promise, or a hole where a
/// script stands still.
pub fn begins(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (bytes, at): (Ref<Bytes>, u32),
    most: f64,
    promise: Value,
) -> Value {
    let (path, realm) = (interpreter.path, interpreter.realm);
    let by = mem.get(path).time + most;
    let (r, new) = mem.make::<Waiter>(0);
    (new.at, new.bytes, new.by, new.promise) = (at, bytes, by, promise);
    (new.realm, new.path) = (realm, path);
    let v = Value::handle::<{ tags::STATE }, _>(r);
    let all = std::mem::take(&mut mem.edit(bytes).waiters).push(mem, v);
    mem.edit(bytes).waiters = all;
    if promise != Value::HOLE && most < f64::INFINITY {
        later(interpreter, mem, r, most);
    }
    v
}

/// The script goes on at the stage once the waiter has its end, which the host sees to: see [`waits`].
pub fn stands_still(s: &mut Step<'_, '_>, waiter: Value, into: usize, then: i32) -> Next {
    let name = Value::name(s.interpreter.store.name(WAIT).0);
    s.run(Machine::Host, [name, waiter], into, then)
}

/// How it ended.
pub fn end_of(mem: &Mem, v: Value) -> End {
    match mem.get(waiter(v)).end {
        1 => End::Woken,
        2 => End::TimedOut,
        _ => unreachable!("it waits yet"),
    }
}

fn word(store: &Store, end: End) -> Value {
    let word = match end {
        End::Woken => "ok",
        End::TimedOut => "timed-out",
    };
    Value::name(store.name(word).0)
}

/// §25.4.15 Atomics.notify ( typedArray, index, count ).
fn notify(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            let (_, length) = need!(validated(s, "notify", true));
            s.set_number(LENGTH, length.into());
            return s.convert(Unary::Integer, B, 1);
        }
        1 => {
            let at = need!(place(s));
            s.set_number(AT, at.into());
            return s.maybe_integer(C, 2);
        }
        _ => {}
    }
    let count = s.at(C).as_number().unwrap_or(f64::INFINITY).max(0.0);
    let window = Window::of(s.mem, s.object(A));
    let bytes = Bytes::at(s.mem, window.buffer);
    let at = window.offset + s.number(AT) as u32 * window.element.size();
    Next::Return(Value::number(wake(s, (bytes, at), count).into()))
}

/// Wakes those that wait at the place, no more than so many, the first that began first. How many there were.
pub fn wake(s: &mut Step<'_, '_>, (bytes, at): (Ref<Bytes>, u32), count: f64) -> u32 {
    let all = *s.mem.get(bytes).waiters;
    s.work.charge(1 + u64::from(all.len()));
    let (mut its, mut rest) = (Vec::new(), Vec::new());
    for v in all.iter(s.mem) {
        let r = waiter(v);
        let of = s.mem.get(r);
        if of.at == at && s.mem.get(of.path).is_over == 0 && f64::from(its.len() as u32) < count {
            its.push(r);
        } else {
            rest.push(v);
        }
    }
    if its.is_empty() {
        return 0;
    }
    let rest = List::default().extend(s.mem, rest);
    s.mem.edit(bytes).waiters = rest;
    for r in &its {
        woken(s.interpreter, s.mem, *r);
    }
    its.len() as u32
}

fn waiter(v: Value) -> Ref<Waiter> {
    v.as_handle::<{ tags::STATE }, _>().expect("one that waits")
}

/// Its time is over, or nobody waits any more: it is in the list of its bytes no longer.
pub fn gives_up(mem: &mut Mem, r: Ref<Waiter>) {
    if is_over(mem, r) {
        return;
    }
    let of = mem.edit(r);
    of.end = End::TimedOut as u16;
    let bytes = of.bytes;
    let all = *mem.get(bytes).waiters;
    let rest = all.iter(mem).filter(|v| waiter(*v) != r);
    let rest = Vec::from_iter(rest);
    let rest = List::default().extend(mem, rest);
    mem.edit(bytes).waiters = rest;
}

/// §25.4.3.11 NotifyWaiter ( WL, waiterRecord ), once it is in no list.
fn woken(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Waiter>) {
    let now = mem.get(interpreter.path).time;
    let of = mem.edit(r);
    (of.end, of.by) = (End::Woken as u16, now);
    if of.promise != Value::HOLE {
        // §25.4.3.13 EnqueueResolveInAgentJob ( agentSignifier, promiseCapability, resolution ).
        later(interpreter, mem, r, 0.0);
    }
}

/// The agent of the waiter does what comes behind its end so many milliseconds later, by the host's clock where it has one.
fn later(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Waiter>, delay: f64) {
    let given = (Machine::WaitEnds, Value::handle::<{ tags::STATE }, _>(r));
    match interpreter.later {
        Some(later) => later(interpreter, mem, mem.get(r).realm, given, delay),
        None if delay == 0.0 => interpreter.queue_machine(mem, given.0, [given.1]),
        // Nobody has a clock.
        None => {}
    }
}

/// The task behind one of `waitAsync`, once it was woken or its time is over.
pub fn wait_ends(s: &mut Step<'_, '_>) -> Next {
    let own = s.at(crate::machine::A);
    let r = waiter(own);
    let promise = s.mem.get(r).promise;
    // Of one that was woken the task of its time comes as well.
    if promise.as_object().is_some() {
        gives_up(s.mem, r);
        let word = word(s.interpreter.store, end_of(s.mem, own));
        s.interpreter.fulfil(s.mem, promise, word);
        s.mem.edit(r).promise = Value::UNDEFINED;
    }
    Next::Return(Value::UNDEFINED)
}

/// The script that waits since the host was told this of it: it goes on once `is_over`.
pub fn waits(store: &Store, call: Name, v: Value) -> Option<Ref<Waiter>> {
    (call == store.name(WAIT)).then(|| waiter(v))
}

pub fn is_over(mem: &Mem, r: Ref<Waiter>) -> bool {
    mem.get(r).end != 0
}
