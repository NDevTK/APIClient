//! Encoding §7 API: TextEncoder and TextDecoder.
//!
//! Residual: bytes say where they came from only as those of one whole text (`Bytes::said`). Bytes that a page puts together of several,
//! or an encoder writes into an array, are known by their example alone, until each byte has a source of its own.

use crate::given::{Given, GivenText};
use crate::member::{Built, NEW, does, type_error};
use crate::platform;
use encoding::{Decoder, Encoding};
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::buffer::buffer_of;
use renderer_js::builtins::{Call, Stop, typed_array};
use renderer_js::bytes::{Bytes, Element, Window};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Class, Object, ObjectValue, Row};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::said;
use renderer_js::store::{PLAIN, Store};
use renderer_js::text;

pub const ENCODER: &[Built] = &[
    does(NEW, |call| {
        let r = platform::make(call.interpreter, call.mem, Home::TextEncoder, Value::HOLE);
        platform::made(call, r)
    }),
    does("encoding", |call| {
        Ok(Value::name(call.store().name("utf-8").0))
    }),
    does("encode", |call| {
        let store: &Store = call.interpreter.store;
        let given = call.given(0);
        if given != Value::HOLE && text::has_parts(store, call.mem, given) {
            let bytes = crate::body::encoded(store, call.mem, given);
            let r = array_of_text(call.interpreter, call.mem, bytes);
            return Ok(Value::object(r));
        }
        let given = call
            .text_of(0)
            .map_or(String::new(), |given| given.to_string());
        let r = array(call.interpreter, call.mem, given.as_bytes());
        Ok(Value::object(r))
    }),
    does("encodeInto", |call| {
        let source = call.given(0);
        let given = call.text_of(0).expect("a USVString").to_string();
        let into = call.given(1).as_object().expect("a Uint8Array");
        let into = Window::of(call.mem, into);
        let room = into.now(call.mem).unwrap_or(0) as usize;
        let mut end = room.min(given.len());
        while !given.is_char_boundary(end) {
            end -= 1;
        }
        let written = &given[..end];
        write(call.mem, into, written.as_bytes());
        let read = written.encode_utf16().count();
        let store: &Store = call.interpreter.store;
        if text::has_parts(store, call.mem, source) && written.is_ascii() {
            let units = text::cut(store, call.mem, source, 0, read as u32);
            let bytes = Bytes::at(call.mem, into.buffer);
            said::say(call.mem, bytes, into.offset, read as u32, units);
        }
        let above = call
            .interpreter
            .intrinsic(call.mem, Intrinsic::ObjectPrototype);
        let made = call
            .interpreter
            .object_of(call.mem, Class::Ordinary, above, &[]);
        for (name, count) in [("read", read), ("written", end)] {
            let (name, count) = (call.store().name(name), Value::number(count as f64));
            call.interpreter
                .define_own(call.mem, made, Key::Name(name), count, PLAIN);
        }
        Ok(Value::object(made))
    }),
];

fn write(mem: &mut Mem, into: Window, given: &[u8]) {
    let bytes = Bytes::at(mem, into.buffer);
    Bytes::set_row(mem, bytes, into.offset, given);
}

/// What a buffer or a view of one holds.
pub fn bytes_of(mem: &Mem, given: Value) -> Vec<u8> {
    let (buffer, start, count) = match buffer_of(mem, given) {
        Some(buffer) => (buffer, 0, mem.get(Bytes::at(mem, buffer)).length()),
        None => {
            let window = Window::of(mem, given.as_object().expect("a view of a buffer"));
            let count = window.now(mem).unwrap_or(0) * window.element.size();
            (window.buffer, window.offset, count)
        }
    };
    Bytes::row(mem, Bytes::at(mem, buffer), start, count)
}

/// §6 "decode" with this encoding where no mark names another.
pub fn units(fallback: Encoding, given: &[u8]) -> Vec<u16> {
    let (of, mark) = Encoding::of_mark(given).unwrap_or((fallback, 0));
    let mut units = Vec::with_capacity(given.len());
    Decoder::new(of).decode(&given[mark..], true, &mut units);
    units
}

/// Whether bytes of ASCII are its characters in this encoding, whatever came before them.
pub fn keeps_ascii(of: Encoding) -> bool {
    !matches!(
        of.name(),
        "UTF-16BE" | "UTF-16LE" | "ISO-2022-JP" | "replacement"
    )
}

/// A new ArrayBuffer of the bytes.
pub fn buffer(interpreter: &Interpreter<'_>, mem: &mut Mem, given: &[u8]) -> Ref<Object> {
    let buffer = interpreter.new_buffer(mem, given.len() as u32);
    let window = Window {
        buffer,
        offset: 0,
        length: Some(given.len() as u32),
        element: Element::Uint8,
    };
    write(mem, window, given);
    buffer
}

/// A new buffer of the bytes that are the units of a text, which knows what of that is unknown.
pub fn buffer_of_text(interpreter: &Interpreter<'_>, mem: &mut Mem, given: Value) -> Ref<Object> {
    let store: &Store = interpreter.store;
    let bytes: Vec<u8> = text::units(store, mem, given)
        .iter()
        .map(|unit| *unit as u8)
        .collect();
    let r = buffer(interpreter, mem, &bytes);
    if text::has_parts(store, mem, given) {
        let count = text::len(store, mem, given);
        said::say(mem, Bytes::at(mem, r), 0, count, given);
    }
    r
}

/// The same as a Uint8Array.
pub fn array_of_text(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    given: Value,
) -> Ref<Object> {
    let count = text::len(interpreter.store, mem, given);
    let window = Window {
        buffer: buffer_of_text(interpreter, mem, given),
        offset: 0,
        length: Some(count),
        element: Element::Uint8,
    };
    interpreter.typed_array(mem, window)
}

/// The bytes of a buffer or a view of one as the units of a text, in which those that they were made of stand where something of them is unknown.
pub fn units_of(store: &Store, mem: &mut Mem, given: Value) -> Value {
    if let Some(said) = said(store, mem, given) {
        return said;
    }
    let bytes = bytes_of(mem, given);
    text::of_latin1(mem, &bytes)
}

fn said(store: &Store, mem: &mut Mem, given: Value) -> Option<Value> {
    let (buffer, start, count) = match buffer_of(mem, given) {
        Some(buffer) => (buffer, 0, mem.get(Bytes::at(mem, buffer)).length()),
        None => {
            let window = Window::of(mem, given.as_object()?);
            (
                window.buffer,
                window.offset,
                window.now(mem)? * window.element.size(),
            )
        }
    };
    said::read(store, mem, Bytes::at(mem, buffer), start, count)
}

/// What a decoder makes of bytes that say it themselves, if it holds nothing back: see `said`.
pub fn decoded(store: &Store, mem: &mut Mem, state: Cells<Value>, given: Value) -> Option<Value> {
    let decoder = decoder_of(mem, state);
    let holds = !decoder.is_between() && state.get(mem, GOES_ON) == Some(Value::TRUE);
    if holds || !keeps_ascii(decoder.encoding()) {
        return None;
    }
    let said = said(store, mem, given)?;
    let units = text::units(store, mem, said);
    if units.is_empty() || !units.iter().all(|unit| *unit < 0x80) {
        return None;
    }
    keep(mem, state, &Decoder::new(decoder.encoding()));
    state.set(mem, GOES_ON, Value::TRUE);
    state.set(mem, SAW_MARK, Value::TRUE);
    Some(said)
}

/// Whether it is a Uint8Array.
pub fn is_array(mem: &Mem, v: Value) -> bool {
    let r = typed_array::typed(mem, v);
    r.is_some_and(|r| Window::of(mem, r).element == Element::Uint8)
}

/// A new Uint8Array of the bytes.
pub fn array(interpreter: &mut Interpreter<'_>, mem: &mut Mem, given: &[u8]) -> Ref<Object> {
    let window = Window {
        buffer: buffer(interpreter, mem, given),
        offset: 0,
        length: Some(given.len() as u32),
        element: Element::Uint8,
    };
    interpreter.typed_array(mem, window)
}

/// The cells of a decoder's `Row`: the halves of `Decoder::bits`, "error mode" is fatal, "ignore BOM", "do not flush", and "BOM seen".
const BITS: u32 = 0;
pub const FATAL: u32 = 2;
pub const IGNORES_MARK: u32 = 3;
const GOES_ON: u32 = 4;
const SAW_MARK: u32 = 5;
pub const CELLS: u32 = 6;

fn cells(call: &Call<'_, '_>) -> Cells<Value> {
    let this: Ref<Object> = call.this_node();
    *call.mem.get(Row::at(platform::state(call.mem, this))).cells
}

fn cell(call: &Call<'_, '_>, i: u32) -> Value {
    cells(call).get(call.mem, i).expect("each of its cells")
}

fn decoder_of(mem: &Mem, state: Cells<Value>) -> Decoder {
    let half = |i| state.get(mem, BITS + i).and_then(|v| v.as_int());
    let [low, high] = [0, 1].map(|i| half(i).expect("a half") as u32);
    Decoder::from_bits(u64::from(high) << 32 | u64::from(low))
}

fn halves(decoder: &Decoder) -> [Value; 2] {
    let bits = decoder.bits();
    [bits as u32, (bits >> 32) as u32].map(|half| Value::int(half as i32))
}

fn keep(mem: &mut Mem, state: Cells<Value>, decoder: &Decoder) {
    for (i, half) in (BITS..).zip(halves(decoder)) {
        state.set(mem, i, half);
    }
}

pub const DECODER: &[Built] = &[
    does(NEW, |call| {
        let state = decoder(call)?;
        let state = Row::value(Row::of(call.mem, state));
        let r = platform::make(call.interpreter, call.mem, Home::TextDecoder, state);
        platform::made(call, r)
    }),
    does("encoding", |call| {
        Ok(name_of(call.store(), call.mem, cells(call)))
    }),
    does("fatal", |call| Ok(cell(call, FATAL))),
    does("ignoreBOM", |call| Ok(cell(call, IGNORES_MARK))),
    does("decode", decode),
];

/// The cells of a decoder for what its constructor was given: a label, and options.
pub fn decoder(call: &mut Call<'_, '_>) -> Result<List<Value>, Stop> {
    let given = call.text_of(0).expect("a text").to_string();
    let found = Encoding::of_label(&given).filter(|of| *of != Encoding::REPLACEMENT);
    let Some(found) = found else {
        let why = format!("The encoding label provided ('{given}') is invalid.");
        let web = crate::member::web(call.interpreter.store);
        let context = web.context_of(call.interpreter.store, call.mem, call.callee);
        return Err(call.range_error(&web.refusal(context, &why)));
    };
    let [fatal, ignores] = [0, 1].map(|i| call.given_field(1, i));
    let [low, high] = halves(&Decoder::new(found));
    let state = [low, high, fatal, ignores, Value::FALSE, Value::FALSE];
    Ok(List::default().extend(call.mem, state))
}

/// The name of a decoder's encoding, in small letters.
pub fn name_of(store: &Store, mem: &Mem, state: Cells<Value>) -> Value {
    let name = decoder_of(mem, state).encoding().name();
    Value::name(store.name(&name.to_ascii_lowercase()).0)
}

/// decode ( input , options ).
fn decode(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let more = call.given_field(1, 0) == Value::TRUE;
    let state = cells(call);
    if call.given(0) != Value::HOLE
        && !more
        && let Some(said) = decoded(call.interpreter.store, call.mem, state, call.given(0))
    {
        state.set(call.mem, GOES_ON, Value::FALSE);
        return Ok(said);
    }
    let given = match call.given(0) {
        Value::HOLE => Vec::new(),
        given => bytes_of(call.mem, given),
    };
    let Some(units) = go_on(call.mem, state, &given, more) else {
        return Err(type_error(call, "The encoded data was not valid."));
    };
    Ok(text::of_units(call.mem, &units))
}

/// The units of the bytes behind those that a decoder's `state` holds back, or none where some are no text and that is an error.
/// `more`: other bytes follow.
pub fn go_on(mem: &mut Mem, state: Cells<Value>, new: &[u8], more: bool) -> Option<Vec<u16>> {
    let is = |mem: &Mem, i| state.get(mem, i) == Some(Value::TRUE);
    let mut decoder = decoder_of(mem, state);
    if !is(mem, GOES_ON) {
        decoder = Decoder::new(decoder.encoding());
        state.set(mem, SAW_MARK, Value::FALSE);
    }
    let (before, mut units) = (decoder, Vec::with_capacity(new.len()));
    let is_whole = decoder.decode(new, !more, &mut units);
    if !is_whole && is(mem, FATAL) {
        // Chrome 159 reads no further than the error.
        decoder = before.at_error(new);
    }
    keep(mem, state, &decoder);
    state.set(mem, GOES_ON, Value::boolean(more));
    if !is_whole && is(mem, FATAL) {
        return None;
    }
    if !units.is_empty() && !is(mem, SAW_MARK) {
        state.set(mem, SAW_MARK, Value::TRUE);
        let has_marks = decoder.encoding().name().starts_with("UTF");
        if has_marks && units[0] == 0xFEFF && !is(mem, IGNORES_MARK) {
            units.remove(0);
        }
    }
    Some(units)
}

/// Whether the value is a buffer or a view of one.
pub fn is_bytes(mem: &Mem, v: Value) -> bool {
    let is = |r: Ref<Object>| mem.get(r).is(Class::TypedArray) || mem.get(r).is(Class::DataView);
    buffer_of(mem, v).is_some() || v.as_object().is_some_and(is)
}
