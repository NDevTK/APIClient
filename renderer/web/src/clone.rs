//! HTML §2.7 Safe passing of structured data. A value goes from a script to the same world, so what StructuredSerialize reads is
//! made at once: the two halves see the same objects in the same order, and nothing runs between them that could tell.

use crate::canvas::{self, Stays};
use crate::member::web;
use crate::platform;
use crate::{blob, exception, window};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::bytes::{Bytes, Window};
use renderer_js::keys;
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::map::Map;
use renderer_js::object::{Class, Object, ObjectValue, Row, flag, tag};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{HIDDEN, Name, PLAIN};
use renderer_js::trace::Trace;
use renderer_js::unknown;
use renderer_js::wasm;

/// What is still to be copied into an object that was made, its first cell.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
enum Filling {
    /// Own enumerable properties whose keys are texts: the third cell holds their keys once they were asked for.
    Properties = 0,
    /// The entries of a Map or a Set, as they were at first.
    Entries,
    Values,
    /// The `name` of an error is read, and the `cause` copied; its message is there.
    Error,
}

/// The cells of the `Row` that stands for one: a `Filling`, the object, the new one, the list, and how far it is.
const KIND: u32 = 0;
const OLD: u32 = 1;
const NEW: u32 = 2;
const ITEMS: u32 = 3;
const PLACE: u32 = 4;

/// StructuredSerializeWithTransfer and StructuredDeserialize of the value in `A`, for the member whose context `B` has. `C` is a
/// `Map` of objects to those that stand for them, which are what was transferred, or a hole where the copy is kept: StructuredSerializeForStorage.
pub fn clone(s: &mut Step<'_, '_>) -> Next {
    /// A `Map` of the objects that were copied to their copies.
    const SEEN: usize = OWN;
    /// The objects that are being filled, the innermost last.
    const OPEN: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    const MADE: usize = OWN + 3;
    const FILL: i32 = 1;
    const KEYS: i32 = 2;
    const GOT: i32 = 3;
    const NAMED: i32 = 4;
    let store = s.interpreter.store;
    if s.stage() == 0 {
        let seen = match s.at(C) {
            Value::HOLE => Value::handle::<{ tag::STATE }, _>(Map::new(s.mem)),
            seen => seen,
        };
        s.set(SEEN, seen);
        let open = Row::value(Row::of(s.mem, List::default()));
        s.set(OPEN, open);
        let value = s.at(A);
        return match copy(s, SEEN, OPEN, value) {
            Ok(made) => s.give(MADE, made, FILL),
            Err(next) => next,
        };
    }
    let open = *s.mem.get(s.row(OPEN)).cells;
    let Some(last) = open.len().checked_sub(1) else {
        return Next::Return(s.at(MADE));
    };
    let frame = open.get(s.mem, last).expect("inside the list");
    let cells = *s.mem.get(Row::at(frame)).cells;
    let cell = |mem: &Mem, i| cells.get(mem, i).expect("each cell of a filling");
    let (old, new) = (cell(s.mem, OLD), cell(s.mem, NEW));
    let r = new.as_object().expect("a copy is an object");
    let kind = cell(s.mem, KIND);
    let place = cell(s.mem, PLACE).as_int().expect("a place") as u32;
    let items = cell(s.mem, ITEMS);
    match s.stage() {
        FILL if kind == Value::int(Filling::Error as i32) => {
            cells.set(s.mem, PLACE, Value::int(place as i32 + 1));
            if place == 0 {
                return s.get_name(old, Name::NAME, NOW, NAMED);
            }
            let from = old.as_object().expect("what is copied is an object");
            let cause = s.interpreter.own_name(s.mem, from, Name::CAUSE);
            let cause = cause.filter(|own| place == 1 && !own.is_accessor());
            match cause {
                Some(cause) => s.give(NOW, cause.value, GOT),
                None => close(s, OPEN),
            }
        }
        FILL if items == Value::HOLE => {
            let wanted = Value::int((keys::TEXTS | keys::VISIBLE).into());
            s.run(Machine::Keys, [old, wanted], NOW, KEYS)
        }
        FILL => {
            let items = *s.mem.get(Row::at(items)).cells;
            let Some(item) = items.get(s.mem, place) else {
                return close(s, OPEN);
            };
            cells.set(s.mem, PLACE, Value::int(place as i32 + 1));
            if kind == Value::int(Filling::Properties as i32) {
                let key = s.interpreter.key(s.mem, item);
                let from = old.as_object().expect("what is copied is an object");
                // A getter may have taken it away.
                if s.interpreter.own(s.mem, from, key).is_none() {
                    return Next::More;
                }
                return s.get(old, key, NOW, GOT);
            }
            s.give(NOW, item, GOT)
        }
        KEYS => {
            let keys = s.at(NOW);
            cells.set(s.mem, ITEMS, keys);
            s.to(FILL)
        }
        GOT => {
            let value = s.at(NOW);
            let made = match copy(s, SEEN, OPEN, value) {
                Ok(made) => made,
                Err(next) => return next,
            };
            let item = |mem: &Mem, i| item_of(mem, items, i);
            if kind == Value::int(Filling::Error as i32) {
                let key = Key::Name(Name::CAUSE);
                s.interpreter.define_own(s.mem, r, key, made, HIDDEN);
                return s.to(FILL);
            }
            if kind == Value::int(Filling::Properties as i32) {
                let key = item(s.mem, place - 1);
                let key = s.interpreter.key(s.mem, key);
                s.interpreter.define_own(s.mem, r, key, made, PLAIN);
            } else {
                let table = s.mem.get(r).own_cell(0).as_handle::<{ tag::STATE }, Map>();
                let table = table.expect("the entries of a Map or a Set");
                if kind == Value::int(Filling::Entries as i32) && place.is_multiple_of(2) {
                    // The value of the key that was just added.
                    let last = s.mem.get(table).end() - 1;
                    let beside = Map::entry(s.mem, table, last).expect("its key").beside;
                    Map::set(s.mem, table, last, made, beside);
                } else {
                    let (key, number) = (
                        s.interpreter.table_key(s.mem, made),
                        Map::number(s.mem, table),
                    );
                    Map::add(store, s.mem, table, key, made, number);
                }
            }
            s.to(FILL)
        }
        _ => {
            let name = s.show(s.at(NOW));
            let of = match name.as_str() {
                "EvalError" => Intrinsic::EvalErrorPrototype,
                "RangeError" => Intrinsic::RangeErrorPrototype,
                "ReferenceError" => Intrinsic::ReferenceErrorPrototype,
                "SyntaxError" => Intrinsic::SyntaxErrorPrototype,
                "TypeError" => Intrinsic::TypeErrorPrototype,
                "URIError" => Intrinsic::UriErrorPrototype,
                _ => Intrinsic::ErrorPrototype,
            };
            let above = s.interpreter.intrinsic(s.mem, of);
            s.mem.edit(r).prototype = above;
            s.to(FILL)
        }
    }
}

fn item_of(mem: &Mem, items: Value, i: u32) -> Value {
    let items = *mem.get(Row::at(items)).cells;
    items.get(mem, i).expect("the item whose turn it was")
}

/// The innermost object is filled.
fn close(s: &mut Step<'_, '_>, open: usize) -> Next {
    let r = s.row(open);
    let list = *s.mem.get(r).cells;
    let rest = std::mem::take(&mut s.mem.edit(r).cells).cut(s.mem, list.len() - 1);
    s.mem.edit(r).cells = rest;
    s.work.charge(1);
    Next::More
}

/// The copy of a value, which is filled later if it is an object with something in it.
fn copy(s: &mut Step<'_, '_>, seen: usize, open: usize, v: Value) -> Result<Value, Next> {
    let store = s.interpreter.store;
    if v.as_symbol().is_some() {
        let what = s.show(v);
        return Err(refuse(s, &what));
    }
    let Some(r) = v.as_object() else {
        return Ok(v);
    };
    let seen = s
        .at(seen)
        .as_handle::<{ tag::STATE }, Map>()
        .expect("a map");
    if let Some(known) = Map::get(store, s.mem, seen, v) {
        return match canvas_stays(s, r, known.value) {
            Some(next) => Err(next),
            None => Ok(known.value),
        };
    }
    let class = s.mem.get(r).class();
    let intrinsic = |s: &Step<'_, '_>, of| s.interpreter.intrinsic(s.mem, of);
    let own = |s: &Step<'_, '_>| s.mem.get(r).own_cell(0);
    let (new, filling, items) = match class {
        _ if s.mem.get(r).is_callable() => {
            let what = s.interpreter.function_text(s.mem, r);
            return Err(refuse(s, &what));
        }
        Class::Primitive | Class::Text => {
            let primitive = own(s);
            if primitive.as_symbol().is_some() {
                return Err(refuse(s, "[object Symbol]"));
            }
            // That of an unknown number or truth value has it for its value: `Step::to_object`.
            let known = unknown::known(s.mem, primitive);
            let example = known.or_else(|| unknown::of_sort(s.mem, primitive));
            let new = example.and_then(|v| s.interpreter.wrap(s.mem, v));
            let new = new.expect("neither undefined nor null");
            if class == Class::Primitive {
                s.mem.edit(new).set_own_cell(0, primitive);
            }
            (new, None, Value::HOLE)
        }
        Class::Date => {
            let (time, above) = (own(s), intrinsic(s, Intrinsic::DatePrototype));
            let new = s.interpreter.object_of(s.mem, class, above, &[time]);
            (new, None, Value::HOLE)
        }
        Class::Regexp => {
            let (pattern, above) = (own(s), intrinsic(s, Intrinsic::RegexpPrototype));
            let new = s.interpreter.regexp_under(s.mem, above, pattern);
            (new, None, Value::HOLE)
        }
        Class::Map | Class::Set => {
            let (of, filling) = match class {
                Class::Map => (Intrinsic::MapPrototype, Filling::Entries),
                _ => (Intrinsic::SetPrototype, Filling::Values),
            };
            let table = own(s).as_handle::<{ tag::STATE }, Map>();
            let table = table.expect("the entries of a Map or a Set");
            let mut items = Vec::new();
            for i in 0..s.mem.get(table).end() {
                if let Some(entry) = Map::entry(s.mem, table, i) {
                    if class == Class::Map {
                        let key = s.interpreter.of_table_key(s.mem, entry.key);
                        items.push(key);
                    }
                    items.push(entry.value);
                }
            }
            let items = List::default().extend(s.mem, items);
            let items = Row::value(Row::of(s.mem, items));
            let own = Value::handle::<{ tag::STATE }, _>(Map::new(s.mem));
            let above = intrinsic(s, of);
            let new = s.interpreter.object_of(s.mem, class, above, &[own]);
            (new, Some(filling), items)
        }
        Class::Error => {
            let message = s.interpreter.own_name(s.mem, r, Name::MESSAGE);
            let above = intrinsic(s, Intrinsic::ErrorPrototype);
            let new = s.interpreter.object_of(s.mem, class, above, &[]);
            // The clone shares what the error's `stack` is found from.
            if let Some(trace) = Trace::of(s.interpreter, s.mem, r) {
                s.interpreter.give_trace(s.mem, new, Value::HOLE);
                let trace = Value::handle::<{ tag::STATE }, _>(trace);
                s.interpreter.set_field(s.mem, new, Name::TRACE, trace);
            }
            if let Some(message) = message
                && !message.is_accessor()
            {
                let text = s.show(message.value);
                let text = Value::name(store.name(&text).0);
                let key = Key::Name(Name::MESSAGE);
                s.interpreter.define_own(s.mem, new, key, text, HIDDEN);
            }
            (new, Some(Filling::Error), Value::HOLE)
        }
        Class::Array => {
            let array = s.array(List::default());
            let new = array.as_object().expect("an array");
            let length = s.interpreter.own(s.mem, r, Key::Name(Name::LENGTH));
            let length = length.expect("an array has a length").value;
            let length = length.as_number().expect("a length is a number") as u32;
            s.interpreter.set_length(s.mem, new, length);
            (new, Some(Filling::Properties), Value::HOLE)
        }
        Class::Ordinary => {
            let above = intrinsic(s, Intrinsic::ObjectPrototype);
            let new = s.interpreter.object_of(s.mem, Class::Ordinary, above, &[]);
            (new, Some(Filling::Properties), Value::HOLE)
        }
        Class::Buffer | Class::SharedBuffer => return buffer(s, seen, r).map(Value::object),
        // The threads proposal, of a memory that agents share.
        Class::WasmMemory if wasm::Memory::is_shared(s.mem, own(s)) => {
            shares(s)?;
            let above = intrinsic(s, Intrinsic::WasmMemoryPrototype);
            let same = wasm::Memory::shared(s.mem, own(s));
            let new = wasm::object_under(s, same, class, above);
            (new.as_object().expect("a memory"), None, Value::HOLE)
        }
        // WebAssembly Web API §3 Serialization, of a module that stays in its agent cluster.
        Class::WasmModule if s.at(C) == Value::HOLE => {
            let why = "A WebAssembly.Module can not be serialized for storage.";
            return Err(refuse_by(s, why));
        }
        Class::WasmModule => {
            let above = intrinsic(s, Intrinsic::WasmModulePrototype);
            let new = s.interpreter.object_of(s.mem, class, above, &[own(s)]);
            (new, None, Value::HOLE)
        }
        Class::TypedArray | Class::DataView => {
            let window = Window::of(s.mem, r);
            let is_detached = s.mem.get(Bytes::at(s.mem, window.buffer)).is_detached();
            if window.now(s.mem).is_none() && !is_detached {
                let what = match class {
                    Class::TypedArray => "[object Object]",
                    _ => "#<DataView>",
                };
                return Err(refuse(s, what));
            }
            let window = Window {
                buffer: buffer(s, seen, window.buffer)?,
                ..window
            };
            let new = if class == Class::TypedArray {
                s.interpreter.typed_array(s.mem, window)
            } else {
                let above = intrinsic(s, Intrinsic::DataViewPrototype);
                s.interpreter
                    .object_of(s.mem, class, above, &window.cells())
            };
            (new, None, Value::HOLE)
        }
        Class::Platform if platform::implements(store, s.mem, r, Home::Blob) => {
            let new = same_blob(s, r).as_object().expect("a Blob");
            (new, None, Value::HOLE)
        }
        Class::Platform if platform::implements(store, s.mem, r, Home::CryptoKey) => {
            let state = platform::state(s.mem, r);
            let state = crate::subtle::same_key(s.mem, state);
            let new = platform::make(s.interpreter, s.mem, Home::CryptoKey, state);
            (new, None, Value::HOLE)
        }
        Class::Platform if platform::interface_of(store, s.mem, r) == Some(Home::DOMException) => {
            let state = platform::state(s.mem, r);
            let new = platform::make(s.interpreter, s.mem, Home::DOMException, state);
            (new, None, Value::HOLE)
        }
        Class::Platform if platform::interface_of(store, s.mem, r) == Some(Home::ImageBitmap) => {
            let Some(new) = canvas::same_bitmap(s.interpreter, s.mem, r) else {
                return Err(refuse_by(s, CLOSED));
            };
            (new, None, Value::HOLE)
        }
        Class::Platform if platform::interface_of(store, s.mem, r) == Some(Home::ImageData) => {
            let data = canvas::data_of(s.mem, r);
            let window = Window::of(s.mem, data);
            if s.mem.get(Bytes::at(s.mem, window.buffer)).is_detached() {
                // Chrome 159 has null for one whose bytes went.
                return Ok(Value::NULL);
            }
            // Its bytes are its own, whatever else the value has of them.
            let own = Map::new(s.mem);
            let window = Window {
                buffer: buffer(s, own, window.buffer)?,
                ..window
            };
            let data = Value::object(s.interpreter.typed_array(s.mem, window));
            (
                canvas::same_data(s.interpreter, s.mem, r, data),
                None,
                Value::HOLE,
            )
        }
        Class::Platform if platform::interface_of(store, s.mem, r) == Some(Home::FileList) => {
            let files = *s.mem.get(Row::at(platform::state(s.mem, r))).cells;
            let mut all = Vec::new();
            for file in Vec::from_iter(files.iter(s.mem)) {
                if let Some(known) = Map::get(store, s.mem, seen, file) {
                    all.push(known.value);
                    continue;
                }
                let copy = same_blob(s, file.as_object().expect("a File"));
                Map::add(store, s.mem, seen, file, copy, Value::HOLE);
                all.push(copy);
            }
            let new = blob::list(s.interpreter, s.mem, &all);
            (new.as_object().expect("a FileList"), None, Value::HOLE)
        }
        _ => {
            let what = match platform::interface_of(store, s.mem, r) {
                Some(Home::Window) => "#<Window>".to_owned(),
                Some(Home::MessagePort) => {
                    let why = "A MessagePort could not be cloned because it was not transferred.";
                    return Err(refuse_by(s, why));
                }
                Some(Home::OffscreenCanvas) => {
                    let why =
                        "An OffscreenCanvas could not be cloned because it was not transferred.";
                    return Err(refuse_by(s, why));
                }
                Some(home) => format!("{} object", home.interface().name),
                None => s.show(v),
            };
            return Err(refuse(s, &what));
        }
    };
    let new = Value::object(new);
    Map::add(store, s.mem, seen, v, new, Value::HOLE);
    if let Some(filling) = filling {
        let cells = [Value::int(filling as i32), v, new, items, Value::int(0)];
        let cells = List::default().extend(s.mem, cells);
        let frame = Row::value(Row::of(s.mem, cells));
        let open = s.row(open);
        Row::push(s.mem, open, frame);
    }
    s.work.charge(4);
    Ok(new)
}

/// The words for an ImageBitmap that has no picture any more.
const CLOSED: &str = "An ImageBitmap is detached and could not be cloned.";

/// Refuses an ImageBitmap or an OffscreenCanvas that is transferred and cannot be, where the value has it. What stands for one has
/// nothing until it goes.
fn canvas_stays(s: &mut Step<'_, '_>, r: Ref<Object>, new: Value) -> Option<Next> {
    let is = |home| platform::is_made_as(s.mem, r, home);
    let is_bitmap = is(Home::ImageBitmap);
    if !is_bitmap && !is(Home::OffscreenCanvas) {
        return None;
    }
    let new = new.as_object().expect("a copy is an object");
    let is_copied = is_bitmap && canvas::stays(s.interpreter, s.mem, new).is_none();
    let stays = canvas::stays(s.interpreter, s.mem, r).filter(|_| !is_copied)?;
    let (error, why) = match (is_bitmap, stays) {
        (true, _) => ("DataCloneError", CLOSED),
        (false, Stays::Detached) => (
            "DataCloneError",
            "An OffscreenCanvas could not be transferred because it was detached.",
        ),
        (false, Stays::HasContext) => (
            "InvalidStateError",
            "An OffscreenCanvas could not be transferred because it had a rendering context.",
        ),
    };
    let context = s.at(B).as_int().expect("the member's context");
    Some(exception::next_of(s, context, error, why))
}

/// A Blob or a File with the same bytes.
fn same_blob(s: &mut Step<'_, '_>, r: Ref<Object>) -> Value {
    let (state, home) = (
        platform::state(s.mem, r),
        platform::interface_of(s.interpreter.store, s.mem, r),
    );
    let new = platform::make(s.interpreter, s.mem, home.expect("a Blob"), state);
    Value::object(new)
}

/// The buffer that stands for this one: what was transferred, or a copy.
fn buffer(s: &mut Step<'_, '_>, seen: Ref<Map>, r: Ref<Object>) -> Result<Ref<Object>, Next> {
    let (store, me) = (s.interpreter.store, Value::object(r));
    if let Some(entry) = Map::get(store, s.mem, seen, me) {
        return Ok(entry.value.as_object().expect("a copy is an object"));
    }
    let old = Bytes::at(s.mem, r);
    if s.mem.get(r).is(Class::SharedBuffer) {
        shares(s)?;
        let above = s
            .interpreter
            .intrinsic(s.mem, Intrinsic::SharedBufferPrototype);
        let own = [0, 1].map(|cell| s.mem.get(r).own_cell(cell));
        let new = (s.interpreter).object_of(s.mem, Class::SharedBuffer, above, &own);
        if s.mem.get(old).is_memory() {
            s.mem.edit(new).raise(flag::FIXED);
        }
        Map::add(store, s.mem, seen, me, Value::object(new), Value::HOLE);
        return Ok(new);
    }
    let of = s.mem.get(old);
    if of.is_detached() {
        let why = "An ArrayBuffer is detached and could not be cloned.";
        return Err(refuse_by(s, why));
    }
    let (length, most) = (of.length(), of.is_resizable().then_some(of.most));
    let new = Bytes::of(s.mem, length, most);
    s.work.charge(1 + u64::from(length / 8));
    Bytes::copy(s.mem, old, 0, new, 0, length);
    let above = s.interpreter.intrinsic(s.mem, Intrinsic::BufferPrototype);
    let new = s.interpreter.buffer_under(s.mem, new, above);
    Map::add(store, s.mem, seen, me, Value::object(new), Value::HOLE);
    Ok(new)
}

/// HTML §2.7.3 StructuredSerializeInternal, step 13.1.1 for a SharedArrayBuffer.
fn shares(s: &mut Step<'_, '_>) -> Result<(), Next> {
    let why = match s.at(C) {
        Value::HOLE => "A SharedArrayBuffer can not be serialized for storage.",
        _ if window::is_isolated(s.interpreter, s.mem) => return Ok(()),
        _ => "SharedArrayBuffer transfer requires self.crossOriginIsolated.",
    };
    Err(refuse_by(s, why))
}

fn refuse(s: &mut Step<'_, '_>, what: &str) -> Next {
    refuse_by(s, &format!("{what} could not be cloned."))
}

fn refuse_by(s: &mut Step<'_, '_>, why: &str) -> Next {
    let context = s.at(B).as_int().expect("the member's context");
    exception::next_of(s, context, "DataCloneError", why)
}

/// Runs `clone` on the value for the member whose function stands in `A`, with the copy in the cell `into`.
pub fn run(s: &mut Step<'_, '_>, value: Value, seen: Value, into: usize, then: i32) -> Next {
    let store = s.interpreter.store;
    let web = web(store);
    let context = Value::int(web.context_of(store, s.mem, s.object(A)));
    s.run(web.clone, [value, context, seen], into, then)
}

/// A map in which each of the objects stands for another, for `clone`.
pub fn standing(s: &mut Step<'_, '_>, pairs: &[(Ref<Object>, Ref<Object>)]) -> Value {
    let map = Map::new(s.mem);
    for (old, new) in pairs {
        let (old, new) = (Value::object(*old), Value::object(*new));
        Map::add(s.interpreter.store, s.mem, map, old, new, Value::HOLE);
    }
    Value::handle::<{ tag::STATE }, _>(map)
}
