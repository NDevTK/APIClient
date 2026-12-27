//! File API §6.2 The FileReader API. All of a Blob is there at once, so a read is a task with each of its events.

use crate::base64;
use crate::blob;
use crate::body;
use crate::encoding;
use crate::event;
use crate::exception;
use crate::given::{Given, GivenText};
use crate::member::{Built, NEW, does, steps, web};
use crate::platform;
use crate::tasks;
use ::encoding::Encoding;
use renderer_heap::{Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, tag};
use renderer_js::text;

record! {
    pub struct Reader = 77 {
        /// Its "state": 0 empty, 1 loading, 2 done.
        state: u16,
        /// The number of the read that goes on, or of the last: one that was aborted finds another there.
        read: u32,
        result: Value,
        error: Value,
    }
}

const LOADING: u16 = 1;
const DONE: u16 = 2;

/// What a read makes of the bytes.
const BUFFER: i32 = 0;
const BINARY: i32 = 1;
const TEXT: i32 = 2;
const DATA: i32 = 3;

fn of(mem: &Mem, r: Ref<Object>) -> Ref<Reader> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("a FileReader has its state")
}

fn this(call: &Call<'_, '_>) -> Ref<Reader> {
    of(call.mem, call.this_node())
}

pub const MEMBERS: &[Built] = &[
    does(NEW, |call| {
        let (r, new) = call.mem.make::<Reader>(0);
        (new.result, new.error) = (Value::NULL, Value::NULL);
        let state = Value::handle::<{ tag::STATE }, _>(r);
        let r = platform::make(call.interpreter, call.mem, Home::FileReader, state);
        platform::made(call, r)
    }),
    does("readAsArrayBuffer", |call| read(call, BUFFER)),
    does("readAsBinaryString", |call| read(call, BINARY)),
    does("readAsText", |call| read(call, TEXT)),
    does("readAsDataURL", |call| read(call, DATA)),
    steps("abort", 1, abort),
    does("readyState", |call| {
        Ok(Value::int(call.mem.get(this(call)).state.into()))
    }),
    does("result", |call| Ok(call.mem.get(this(call)).result)),
    does("error", |call| Ok(call.mem.get(this(call)).error)),
];

/// File API §6.5.1 The FileReaderSync API, of workers.
pub const SYNC: &[Built] = &[
    does(NEW, |call| {
        let r = platform::make(
            call.interpreter,
            call.mem,
            Home::FileReaderSync,
            Value::HOLE,
        );
        platform::made(call, r)
    }),
    steps("readAsArrayBuffer", 0, |s| read_now(s, BUFFER)),
    steps("readAsBinaryString", 0, |s| read_now(s, BINARY)),
    steps("readAsText", 0, |s| read_now(s, TEXT)),
    steps("readAsDataURL", 0, |s| read_now(s, DATA)),
];

fn read_now(s: &mut Step<'_, '_>, how: i32) -> Next {
    let store = s.interpreter.store;
    let blob = blob::of(store, s.mem, s.given(0)).expect("a Blob is read");
    let label = match how {
        TEXT if s.given(1) != Value::HOLE => s.given(1),
        _ => Value::NULL,
    };
    let size = text::len(store, s.mem, s.mem.get(blob).bytes);
    s.work.charge(size.into());
    Next::Return(packaged(s.interpreter, s.mem, blob, how, label))
}

/// The "read operation": its task gets the reader, the Blob, what to make with the number of the read, and the encoding's label.
fn read(call: &mut Call<'_, '_>, how: i32) -> Result<Value, Stop> {
    let r = this(call);
    if call.mem.get(r).state == LOADING {
        let why = "The object is already busy reading Blobs.";
        return Err(exception::throw(call, "InvalidStateError", why));
    }
    let of = call.mem.edit(r);
    (of.state, of.result, of.error) = (LOADING, Value::NULL, Value::NULL);
    of.read += 1;
    let what = Value::number(f64::from(of.read) * 4.0 + f64::from(how));
    let label = match call.given(1) {
        Value::HOLE => Value::NULL,
        _ => Value::name(call.name_of(1).0),
    };
    let machine = web(call.interpreter.store).reads_file;
    let given = [call.this, call.given(0), what, label];
    tasks::queue(call.interpreter, call.mem, machine, given);
    Ok(Value::UNDEFINED)
}

/// The tasks of a read.
pub fn reads(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const BEGUN: i32 = 1;
    const CAME: i32 = 2;
    const LOADED: i32 = 3;
    const ENDED: i32 = 4;
    let (store, r) = (s.interpreter.store, of(s.mem, s.object(A)));
    let is_mine = |s: &Step<'_, '_>| f64::from(s.mem.get(r).read) == (s.number(C) / 4.0).floor();
    let blob = blob::of(store, s.mem, s.at(B)).expect("a Blob is read");
    let bytes = s.mem.get(blob).bytes;
    let size = f64::from(text::len(store, s.mem, bytes));
    let is_loading = s.mem.get(r).state == LOADING && is_mine(s);
    match s.stage() {
        0 if is_loading => tell(s, "loadstart", [0.0, size], GOT, BEGUN),
        BEGUN if is_loading => tell(s, "progress", [size, size], GOT, CAME),
        CAME if is_loading => {
            let made = made(s, blob);
            let of = s.mem.edit(r);
            (of.state, of.result) = (DONE, made);
            tell(s, "load", [size, size], GOT, LOADED)
        }
        // A listener of `load` may have begun the next read, whose end is another.
        LOADED if is_mine(s) => tell(s, "loadend", [size, size], GOT, ENDED),
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// "Fire a progress event" at the reader in `A`.
fn tell(
    s: &mut Step<'_, '_>,
    kind: &str,
    [loaded, total]: [f64; 2],
    into: usize,
    then: i32,
) -> Next {
    let given = [
        ("lengthComputable", Value::TRUE),
        ("loaded", Value::number(loaded)),
        ("total", Value::number(total)),
    ];
    let new = event::create(s.interpreter, s.mem, Home::ProgressEvent, kind, 0, &given);
    let outside = Value::int(crate::target::OUTSIDE);
    let given = [Value::object(new), s.at(A), outside];
    s.run(web(s.interpreter.store).dispatch, given, into, then)
}

fn made(s: &mut Step<'_, '_>, blob: Ref<blob::Blob>) -> Value {
    let size = text::len(s.interpreter.store, s.mem, s.mem.get(blob).bytes);
    s.work.charge(size.into());
    let (how, label) = (s.number(C) as i32 % 4, s.at(D));
    packaged(s.interpreter, s.mem, blob, how, label)
}

/// §6.3 Packaging data. `label`: the encoding's, or null.
fn packaged(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    blob: Ref<blob::Blob>,
    how: i32,
    label: Value,
) -> Value {
    let store = interpreter.store;
    let (whole, kind) = (mem.get(blob).bytes, mem.get(blob).kind);
    let kind = text::whole(store, mem, kind).to_string();
    match how {
        BINARY => whole,
        BUFFER => Value::object(encoding::buffer_of_text(interpreter, mem, whole)),
        DATA => {
            let kind = match kind.is_empty() {
                true => "application/octet-stream",
                false => &kind,
            };
            let digits = base64::encoded(&body::bytes(store, mem, whole));
            text::of_str(mem, &format!("data:{kind};base64,{digits}"))
        }
        _ => {
            let label = (label != Value::NULL).then(|| text::whole(store, mem, label).to_string());
            // Chrome 159 does not ask the type, which File API §6.4 "package data" does where no label names one.
            let named = label.and_then(|label| Encoding::of_label(&label));
            body::decoded_as(store, mem, whole, named.unwrap_or(Encoding::UTF_8))
        }
    }
}

/// `abort()`: what goes on ends now, with its events before this returns.
fn abort(s: &mut Step<'_, '_>) -> Next {
    let me = s.at(B);
    let r = of(s.mem, s.object(B));
    let tell = |s: &mut Step<'_, '_>, kind, then| {
        let given = [
            ("lengthComputable", Value::FALSE),
            ("loaded", Value::int(0)),
            ("total", Value::int(0)),
        ];
        let new = event::create(s.interpreter, s.mem, Home::ProgressEvent, kind, 0, &given);
        let given = [Value::object(new), me, Value::int(0)];
        s.run(web(s.interpreter.store).dispatch, given, OWN, then)
    };
    match s.stage() {
        0 => {
            if s.mem.get(r).state != LOADING {
                s.mem.edit(r).result = Value::NULL;
                return Next::Return(Value::UNDEFINED);
            }
            let why = "An ongoing operation was aborted, typically with a call to abort().";
            let error = exception::object(s.interpreter, s.mem, "AbortError", why);
            let of = s.mem.edit(r);
            (of.state, of.result, of.error) = (DONE, Value::NULL, Value::object(error));
            of.read += 1;
            tell(s, "abort", 1)
        }
        1 if s.mem.get(r).state != LOADING => tell(s, "loadend", 2),
        _ => Next::Return(Value::UNDEFINED),
    }
}
