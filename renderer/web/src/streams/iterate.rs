//! Web IDL §3.7.10 Asynchronous iterable declarations, of the one interface that has one: ReadableStream, with Streams §4.2.5.

use super::readable::{self, Asker, Reader, asker, handle};
use super::{Cx, Do, does, task};
use crate::member::web;
use crate::platform;
use renderer_dom::node::prototype_home;
use renderer_heap::{Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{self, Call, Constant, Made, Native, Role, Run, Stop, Tables};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Class, ObjectValue, tag};
use renderer_js::realm::{Intrinsic, Realm};
use renderer_js::store::{CONFIGURABLE, HIDDEN, PLAIN};

record! {
    /// "Default asynchronous iterator object".
    pub struct Iter = 90 {
        /// "Is finished".
        is_done: u16,
        /// "Prevent cancel".
        keeps: u32,
        reader: Ref<Reader>,
        /// "Ongoing promise", or a hole.
        ongoing: Value,
    }
}

pub fn at(v: Value) -> Ref<Iter> {
    v.as_handle::<{ tag::STATE }, _>()
        .expect("an iterator of a stream")
}

/// The members that the declaration gives the interface, and the object that its iterators have as their prototype.
pub fn members(tables: &mut Tables) -> builtins::Home {
    let object = prototype_home(Home::ReadableStream);
    let iterator = tables.homes.len() as builtins::Home;
    tables.homes.push(Made {
        class: Class::Ordinary,
        above: Some(Intrinsic::AsyncIteratorPrototype as builtins::Home),
    });
    for (name, run) in [
        ("next", next as fn(&mut Call<'_, '_>) -> _),
        ("return", ends),
    ] {
        let length = u8::from(name == "return");
        let native = Native::of(iterator, name, length, Run::Now(run)).role(Role::Fixed(PLAIN));
        tables.natives.push(native);
    }
    let tag = Constant::Text("ReadableStream AsyncIterator");
    tables.constants.extend([
        (
            object,
            "@@asyncIterator",
            Constant::SameAs(object, "values"),
            HIDDEN,
        ),
        (iterator, "@@toStringTag", tag, CONFIGURABLE),
    ]);
    iterator
}

pub fn iterator(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    reader: Ref<Reader>,
    keeps: bool,
) -> Value {
    let (r, new) = mem.make::<Iter>(0);
    (new.reader, new.keeps, new.ongoing) = (reader, keeps.into(), Value::HOLE);
    let above = Realm::home(
        mem,
        interpreter.realm,
        web(interpreter.store).stream_iterator,
    );
    // It is an object of the web and of no interface.
    let cells = [Value::UNDEFINED, handle(r)];
    Value::object(interpreter.object_of(mem, Class::Platform, above, &cells))
}

/// The iterator that `this` is.
fn own(call: &Call<'_, '_>) -> Option<Ref<Iter>> {
    let r = call.this.as_object()?;
    let above = Realm::home(
        call.mem,
        call.interpreter.realm,
        web(call.interpreter.store).stream_iterator,
    );
    if !call.mem.get(r).is(Class::Platform)
        || platform::interface_of(call.interpreter.store, call.mem, r).is_some()
    {
        return None;
    }
    let is_one = call.mem.get(r).prototype == above;
    is_one.then(|| at(platform::state(call.mem, r)))
}

fn refused(call: &mut Call<'_, '_>, name: &str) -> Value {
    let why =
        format!("Failed to execute '{name}' on 'AsyncIterator_ReadableStream': Illegal invocation");
    let error = call.interpreter.type_error(call.mem, &why);
    let promise = call.interpreter.new_promise(call.mem);
    call.interpreter.reject(call.mem, promise, error);
    promise
}

/// Begins a step behind the one that is under way, if one is, and gives the promise of what it comes to.
fn begins(call: &mut Call<'_, '_>, r: Ref<Iter>, make: impl Fn(Value) -> super::Task) -> Stop {
    let promise = call.interpreter.new_promise(call.mem);
    let ongoing = std::mem::replace(&mut call.mem.edit(r).ongoing, promise);
    let gives = task(Do::Give, [promise]);
    if ongoing == Value::HOLE {
        return does(call, &[make(promise), gives]);
    }
    let own = call.interpreter.new_promise(call.mem);
    does(
        call,
        &[
            task(Do::Upon, [ongoing]),
            make(own),
            task(Do::Settle, [promise, own]),
            gives,
        ],
    )
}

fn next(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let Some(r) = own(call) else {
        return Ok(refused(call, "next"));
    };
    Err(begins(call, r, |promise| {
        task(Do::IterNext, [handle(r), promise])
    }))
}

fn ends(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let v = super::any(call);
    let Some(r) = own(call) else {
        return Ok(refused(call, "return"));
    };
    Err(begins(call, r, |promise| {
        task(Do::IterReturn, [handle(r), promise, v])
    }))
}

impl Cx<'_, '_, '_> {
    /// Web IDL's "iterator result", whose properties Chrome 159 makes the other way round than those of a read.
    fn step_result(&mut self, value: Value, done: bool) -> Value {
        crate::iterable::iterator_result(self.s, value, done)
    }

    pub fn iter_next(&mut self, r: Ref<Iter>, promise: Value) {
        if self.s.mem.get(r).is_done != 0 {
            let result = self.step_result(Value::UNDEFINED, true);
            return self.then(Do::Settle, [promise, result]);
        }
        let (came, reader) = (self.promise(), self.s.mem.get(r).reader);
        self.upon(came, Do::IterCame, [handle(r), promise]);
        let ask = asker(self.s.mem, Asker::Next, [came, handle(reader)]);
        self.then(Do::Read, [handle(reader), ask]);
    }

    pub fn iter_came(&mut self, r: Ref<Iter>, promise: Value) {
        self.s.mem.edit(r).ongoing = Value::HOLE;
        match self.came {
            (error, true) => {
                self.s.mem.edit(r).is_done = 1;
                self.reject(promise, error);
            }
            (Value::HOLE, _) => {
                self.s.mem.edit(r).is_done = 1;
                let result = self.step_result(Value::UNDEFINED, true);
                self.then(Do::Settle, [promise, result]);
            }
            (chunk, _) => {
                let result = self.step_result(chunk, false);
                self.then(Do::Settle, [promise, result]);
            }
        }
    }

    pub fn iter_return(&mut self, r: Ref<Iter>, promise: Value, v: Value) {
        let of = self.s.mem.edit(r);
        if of.is_done != 0 {
            let result = self.step_result(v, true);
            return self.then(Do::Settle, [promise, result]);
        }
        of.is_done = 1;
        let (reader, keeps) = (of.reader, of.keeps != 0);
        let stream = self.s.mem.get(reader).stream;
        if stream.is_none() || keeps {
            if !stream.is_none() {
                self.release(reader);
            }
            let done = self.resolved();
            return self.upon(done, Do::IterReturned, [promise, v]);
        }
        self.then(Do::Cancel, [handle(stream), v]);
        self.then(Do::IterReleased, [handle(reader), promise, v]);
    }

    pub fn iter_released(&mut self, reader: Value, promise: Value, v: Value) {
        let done = self.promised();
        let reader = readable::reader(reader);
        self.release(reader);
        self.upon(done, Do::IterReturned, [promise, v]);
    }

    pub fn iter_returned(&mut self, promise: Value, v: Value) {
        if let (error, true) = self.came {
            return self.reject(promise, error);
        }
        let result = self.step_result(v, true);
        self.then(Do::Settle, [promise, result]);
    }
}
