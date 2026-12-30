//! File API §3 The Blob Interface and Binary Data, §4 The File Interface, §5 The FileList Interface and §8 A URL for Blob.
//!
//! Residual: `textStream()`, a decoder behind `stream()`. The diff that has the browser pipe streams of its own brings it; until then it is
//! absent.
//!
//! Residual. Not covered: a `blob:` address that a document of another renderer made, as another tab or a SharedWorker is told it. The next diff builds:
//! the address in the zone, which asks who made it for the bytes. Absence shows as: a `fetch()` of such an address that fails.

use crate::body;
use crate::encoding;
use crate::given::{Given, GivenText};
use crate::member::{Built, NEW, does, steps};
use crate::platform;
use crate::request::Reply;
use crate::streams::body as stream;
use crate::url_record::text_of;
use crate::window;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::Next;
use renderer_js::map::Map;
use renderer_js::object::{Class, Object, ObjectValue, Row, tag};
use renderer_js::operate::Fault;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};
use renderer_js::text;

record! {
    pub struct Blob = 75 {
        gap: u16,
        gap2: u32,
        /// Its bytes, a unit for each, so that what an unknown had a part in says so.
        pub bytes: Value,
        /// Its "type".
        pub kind: Value,
        /// Of a File its name, or a hole for a Blob that is none.
        pub name: Value,
        /// Of a File when it was changed last, in milliseconds since 1970.
        pub modified: f64,
    }
}

const EMPTY: Value = Value::name(Name::EMPTY.0);

/// The Blob that a value is.
pub fn of(store: &Store, mem: &Mem, v: Value) -> Option<Ref<Blob>> {
    let r = v.as_object()?;
    platform::implements(store, mem, r, Home::Blob).then(|| at(mem, r))
}

fn at(mem: &Mem, r: Ref<Object>) -> Ref<Blob> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("a Blob has its state")
}

/// That of a File.
pub fn name(mem: &Mem, file: Ref<Object>) -> Value {
    mem.get(at(mem, file)).name
}

fn this(call: &Call<'_, '_>) -> Ref<Blob> {
    at(call.mem, call.this_node())
}

/// A new Blob, or a File where it has a name.
pub fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    [bytes, kind, name]: [Value; 3],
    modified: f64,
) -> Ref<Object> {
    let (r, new) = mem.make::<Blob>(0);
    (new.bytes, new.kind, new.name, new.modified) = (bytes, kind, name, modified);
    let state = Value::handle::<{ tag::STATE }, _>(r);
    let home = match name {
        Value::HOLE => Home::Blob,
        _ => Home::File,
    };
    platform::make(interpreter, mem, home, state)
}

/// Another File of the same.
pub fn copy(interpreter: &mut Interpreter<'_>, mem: &mut Mem, file: Ref<Object>) -> Ref<Object> {
    let of = mem.get(at(mem, file));
    let (parts, modified) = ([of.bytes, of.kind, of.name], of.modified);
    make(interpreter, mem, parts, modified)
}

/// The type as an object has it: in lower case, or empty where a character is none of the printable ones.
pub fn kind_of(store: &Store, mem: &mut Mem, v: Value) -> Value {
    let kind = text::whole(store, mem, v);
    if !kind.units().all(|unit| matches!(unit, 0x20..=0x7E)) {
        return EMPTY;
    }
    Value::name(store.name(&kind.to_string().to_ascii_lowercase()).0)
}

/// What Indexed Database §7.1 "evaluate a key path on a value" finds in a Blob and in a File by a name.
pub fn part_of(store: &Store, mem: &Mem, r: Ref<Object>, name: &str) -> Option<Value> {
    let of = mem.get(at(mem, r));
    let is_file = of.name != Value::HOLE;
    match name {
        "size" => Some(Value::number(text::len(store, mem, of.bytes).into())),
        "type" => Some(of.kind),
        "name" if is_file => Some(of.name),
        "lastModified" if is_file => Some(Value::number(of.modified)),
        _ => None,
    }
}

/// §3.1 "process blob parts" of a list of texts, buffers, views and Blobs.
fn processed(call: &mut Call<'_, '_>, parts: Value, is_native: bool) -> Result<Value, Fault> {
    let store = call.interpreter.store;
    let mut whole = EMPTY;
    if parts == Value::HOLE {
        return Ok(whole);
    }
    let parts = *call.mem.get(Row::at(parts)).cells;
    for i in 0..parts.len() {
        let part = parts.get(call.mem, i).expect("inside the list");
        let part = match of(store, call.mem, part) {
            Some(blob) => call.mem.get(blob).bytes,
            None if part.as_object().is_some() => encoding::units_of(store, call.mem, part),
            None => {
                let part = text_of(store, call.mem, part);
                let part = match is_native {
                    true => one_ended(store, call.mem, part),
                    false => part,
                };
                body::encoded(store, call.mem, part)
            }
        };
        whole = text::join(store, call.mem, whole, part)?;
    }
    Ok(whole)
}

/// §3.1 "convert line endings to native", to a line feed as on Linux and macOS.
///
/// Residual: on Windows it is a carriage return and a line feed. A page learns the system it runs on from one place once the message
/// that begins a document names it; until then every system is Linux here.
fn one_ended(store: &Store, mem: &mut Mem, v: Value) -> Value {
    let whole = text::whole(store, mem, v).to_string();
    if !whole.contains('\r') {
        return v;
    }
    text::of_str(mem, &whole.replace("\r\n", "\n").replace('\r', "\n"))
}

/// What the constructors make of the parts and the options at the argument `options`.
fn constructed(call: &mut Call<'_, '_>, name: Value, options: usize) -> Result<Value, Stop> {
    const ENDINGS: u32 = 0;
    const TYPE: u32 = 1;
    const MODIFIED: u32 = 2;
    let store = call.interpreter.store;
    let is_native = call.given_field(options, ENDINGS) == Value::name(store.name("native").0);
    let bytes = processed(call, call.given(0), is_native);
    let bytes = bytes.map_err(|fault| call.fault(fault))?;
    let kind = kind_of(store, call.mem, call.given_field(options, TYPE));
    let modified = match name {
        Value::HOLE => 0.0,
        _ => match call.given_field(options, MODIFIED).as_number() {
            Some(modified) => modified,
            None => call.interpreter.now(call.mem).floor(),
        },
    };
    let r = make(call.interpreter, call.mem, [bytes, kind, name], modified);
    platform::made(call, r)
}

pub const BLOB: &[Built] = &[
    does(NEW, |call| constructed(call, Value::HOLE, 1)),
    does("size", |call| {
        let bytes = call.mem.get(this(call)).bytes;
        let size = text::len(call.store(), call.mem, bytes);
        Ok(Value::number(size.into()))
    }),
    does("type", |call| Ok(call.mem.get(this(call)).kind)),
    does("slice", |call| {
        let (store, bytes) = (call.interpreter.store, call.mem.get(this(call)).bytes);
        let size = f64::from(text::len(store, call.mem, bytes));
        let place = |i: usize, otherwise: f64| match call.given(i).as_number() {
            None => otherwise,
            Some(place) if place < 0.0 => (size + place).max(0.0),
            Some(place) => place.min(size),
        };
        let (from, to) = (place(0, 0.0), place(1, size));
        let part = text::cut(
            store,
            call.mem,
            bytes,
            from as u32,
            (to - from).max(0.0) as u32,
        );
        let kind = match call.given(2) {
            Value::HOLE => EMPTY,
            kind => kind_of(store, call.mem, kind),
        };
        let part = make(call.interpreter, call.mem, [part, kind, Value::HOLE], 0.0);
        Ok(Value::object(part))
    }),
    does("text", |call| read(call, body::TEXT)),
    does("arrayBuffer", |call| read(call, body::BUFFER)),
    does("bytes", |call| read(call, body::BYTES)),
    steps("stream", 0, |s| {
        let bytes = s.mem.get(at(s.mem, s.this_node())).bytes;
        Next::Return(stream::of_bytes(s, bytes, false))
    }),
];

fn read(call: &mut Call<'_, '_>, how: i32) -> Result<Value, Stop> {
    let bytes = call.mem.get(this(call)).bytes;
    Ok(body::reads(call.interpreter, call.mem, bytes, how, EMPTY))
}

pub const FILE: &[Built] = &[
    does(NEW, |call| {
        let name = call.given(1);
        constructed(call, name, 2)
    }),
    does("name", |call| Ok(call.mem.get(this(call)).name)),
    does("lastModified", |call| {
        Ok(Value::number(call.mem.get(this(call)).modified))
    }),
    // File and Directory Entries API §3: of a file that came with a directory it was chosen in, which none does.
    does("webkitRelativePath", |_| Ok(EMPTY)),
    does("lastModifiedDate", |call| {
        let time = Value::number(call.mem.get(this(call)).modified);
        let above = call
            .interpreter
            .intrinsic(call.mem, Intrinsic::DatePrototype);
        let date = call
            .interpreter
            .object_of(call.mem, Class::Date, above, &[time]);
        Ok(Value::object(date))
    }),
];

/// The FileList of an input, a `Row` of its files.
pub const LIST: &[Built] = &[
    does("length", |call| {
        Ok(Value::number(count(call.mem, call.this_node()).into()))
    }),
    does("item", |call| {
        let index = call.number(0) as u32;
        Ok(file(call.mem, call.this_node(), index).unwrap_or(Value::NULL))
    }),
];

pub fn count(mem: &Mem, list: Ref<Object>) -> u32 {
    mem.get(Row::at(platform::state(mem, list))).cells.len()
}

/// §4.10.5.4 "value", mode filename: has the list of a control, if it has one, be of no files.
pub fn empty(mem: &mut Mem, list: Option<Value>) {
    if let Some(list) = list.and_then(|list| list.as_object()) {
        let row = Row::at(platform::state(mem, list));
        mem.edit(row).cells = List::default();
    }
}

pub fn file(mem: &Mem, list: Ref<Object>, index: u32) -> Option<Value> {
    let files = *mem.get(Row::at(platform::state(mem, list))).cells;
    files.get(mem, index)
}

/// A File of nothing, which stands for that of an input for which none was chosen.
pub fn nothing(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Value {
    let kind = Value::name(interpreter.store.name("application/octet-stream").0);
    let now = interpreter.now(mem).floor();
    Value::object(make(interpreter, mem, [EMPTY, kind, EMPTY], now))
}

/// §8 "blob URL store" of the window: addresses, and what each stands for.
fn addresses(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Map> {
    let site = window::site(interpreter, mem);
    if let Some(kept) = mem.get(site).blobs.some() {
        return kept;
    }
    let made = Map::new(mem);
    mem.edit(site).blobs = made;
    made
}

pub const URL: &[Built] = &[
    does("static createObjectURL", |call| {
        let id = crate::crypto::uuid(call.interpreter, call.mem);
        let origin = window::origin(call.interpreter, call.mem);
        let store = call.interpreter.store;
        let origin = text::whole(store, call.mem, origin).to_string();
        let address = Value::name(store.name(&format!("blob:{origin}/{id}")).0);
        let all = addresses(call.interpreter, call.mem);
        Map::add(store, call.mem, all, address, call.given(0), Value::HOLE);
        Ok(address)
    }),
    does("static revokeObjectURL", |call| {
        let address = Value::name(call.name_of(0).0);
        let all = addresses(call.interpreter, call.mem);
        let store = call.interpreter.store;
        if let Some(place) = Map::find(store, call.mem, all, address) {
            Map::remove(store, call.mem, all, place);
        }
        Ok(Value::UNDEFINED)
    }),
];

/// What an address of the store was made for.
pub fn stands_for(interpreter: &Interpreter<'_>, mem: &mut Mem, address: &str) -> Option<Value> {
    let store = interpreter.store;
    let all = addresses(interpreter, mem);
    let bare = address.split('#').next().expect("a first part");
    let entry = Map::get(store, mem, all, Value::name(store.name(bare).0))?;
    Some(entry.value)
}

/// The bytes, a unit for each, and the type of the Blob that an address of the store stands for.
pub fn found(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    address: &str,
) -> Option<(Value, Value)> {
    let found = stands_for(interpreter, mem, address)?;
    let blob = of(interpreter.store, mem, found)?;
    let of = mem.get(blob);
    Some((of.bytes, of.kind))
}

/// What a request for an address of the store is answered with, or none for one that is not in it: Fetch §4.3 "scheme fetch".
pub fn reply(interpreter: &Interpreter<'_>, mem: &mut Mem, address: &str) -> Option<Reply> {
    let store = interpreter.store;
    let (bytes, kind) = found(interpreter, mem, address)?;
    let body = body::bytes(store, mem, bytes);
    Some(Reply {
        url: address.to_owned(),
        status: 200,
        status_text: "OK".to_owned(),
        headers: vec![
            ("content-length".to_owned(), body.len().to_string()),
            (
                "content-type".to_owned(),
                text::whole(store, mem, kind).to_string(),
            ),
        ],
        body: body.into(),
        ..Reply::default()
    })
}

/// The type and the bytes of what such an address stands for.
pub fn kept_at(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    address: &str,
) -> Option<(String, Vec<u8>)> {
    let (bytes, kind) = found(interpreter, mem, address)?;
    let store = interpreter.store;
    let kind = text::whole(store, mem, kind).to_string();
    Some((kind, body::bytes(store, mem, bytes)))
}

/// The address stands for these from now on, as it does in the renderer that made it.
pub fn stands_at(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    address: &str,
    (kind, bytes): (&str, &[u8]),
) {
    let kind = Value::name(interpreter.store.name(kind).0);
    let bytes = text::of_latin1(mem, bytes);
    let made = make(interpreter, mem, [bytes, kind, Value::HOLE], 0.0);
    let store = interpreter.store;
    let bare = address.split('#').next().expect("a first part");
    let address = Value::name(store.name(bare).0);
    let all = addresses(interpreter, mem);
    Map::add(store, mem, all, address, Value::object(made), Value::HOLE);
}

/// The files of a list, for a FileList.
pub fn list(interpreter: &mut Interpreter<'_>, mem: &mut Mem, files: &[Value]) -> Value {
    let files = List::default().extend(mem, files.iter().copied());
    let state = Row::value(Row::of(mem, files));
    Value::object(platform::make(interpreter, mem, Home::FileList, state))
}
