//! Encoding §7 API: TextEncoder and TextDecoder.
//!
//! Residual: of the encodings UTF-8, UTF-16 and windows-1252 are decoded. A page that names another ends its path by that name
//! until its index is built.
//! Residual: bytes say where they came from only as those of one whole text (`Bytes::said`). Bytes that a page puts together of several,
//! or an encoder writes into an array, are known by their example alone, until each byte has a source of its own.

use crate::given::{Given, GivenText};
use crate::member::{Built, NEW, does, type_error};
use crate::platform;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::buffer::buffer_of;
use renderer_js::builtins::{Call, Stop, typed_array};
use renderer_js::bytes::{Bytes, Element, Window};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Class, Object, ObjectValue, Row};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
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
    for (i, byte) in given.iter().enumerate() {
        Bytes::write(mem, bytes, into.offset + i as u32, 1, u64::from(*byte));
    }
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
    let bytes = Bytes::at(mem, buffer);
    (start..start + count)
        .map(|at| Bytes::read(mem, bytes, at, 1) as u8)
        .collect()
}

/// Encoding §4.2 Names and labels.
#[rustfmt::skip]
const LABELS: [(&str, &str); 40] = [
    ("utf-8", "unicode-1-1-utf-8 unicode11utf8 unicode20utf8 utf-8 utf8 x-unicode20utf8"),
    ("ibm866", "866 cp866 csibm866 ibm866"),
    ("iso-8859-2", "csisolatin2 iso-8859-2 iso-ir-101 iso8859-2 iso88592 iso_8859-2 iso_8859-2:1987 l2 latin2"),
    ("iso-8859-3", "csisolatin3 iso-8859-3 iso-ir-109 iso8859-3 iso88593 iso_8859-3 iso_8859-3:1988 l3 latin3"),
    ("iso-8859-4", "csisolatin4 iso-8859-4 iso-ir-110 iso8859-4 iso88594 iso_8859-4 iso_8859-4:1988 l4 latin4"),
    ("iso-8859-5", "csisolatincyrillic cyrillic iso-8859-5 iso-ir-144 iso8859-5 iso88595 iso_8859-5 iso_8859-5:1988"),
    ("iso-8859-6", "arabic asmo-708 csiso88596e csiso88596i csisolatinarabic ecma-114 iso-8859-6 iso-8859-6-e iso-8859-6-i iso-ir-127 iso8859-6 iso88596 iso_8859-6 iso_8859-6:1987"),
    ("iso-8859-7", "csisolatingreek ecma-118 elot_928 greek greek8 iso-8859-7 iso-ir-126 iso8859-7 iso88597 iso_8859-7 iso_8859-7:1987 sun_eu_greek"),
    ("iso-8859-8", "csiso88598e csisolatinhebrew hebrew iso-8859-8 iso-8859-8-e iso-ir-138 iso8859-8 iso88598 iso_8859-8 iso_8859-8:1988 visual"),
    ("iso-8859-8-i", "csiso88598i iso-8859-8-i logical"),
    ("iso-8859-10", "csisolatin6 iso-8859-10 iso-ir-157 iso8859-10 iso885910 l6 latin6"),
    ("iso-8859-13", "iso-8859-13 iso8859-13 iso885913"),
    ("iso-8859-14", "iso-8859-14 iso8859-14 iso885914"),
    ("iso-8859-15", "csisolatin9 iso-8859-15 iso8859-15 iso885915 iso_8859-15 l9"),
    ("iso-8859-16", "iso-8859-16"),
    ("koi8-r", "cskoi8r koi koi8 koi8-r koi8_r"),
    ("koi8-u", "koi8-ru koi8-u"),
    ("macintosh", "csmacintosh mac macintosh x-mac-roman"),
    ("windows-874", "dos-874 iso-8859-11 iso8859-11 iso885911 tis-620 windows-874"),
    ("windows-1250", "cp1250 windows-1250 x-cp1250"),
    ("windows-1251", "cp1251 windows-1251 x-cp1251"),
    ("windows-1252", "ansi_x3.4-1968 ascii cp1252 cp819 csisolatin1 ibm819 iso-8859-1 iso-ir-100 iso8859-1 iso88591 iso_8859-1 iso_8859-1:1987 l1 latin1 us-ascii windows-1252 x-cp1252"),
    ("windows-1253", "cp1253 windows-1253 x-cp1253"),
    ("windows-1254", "cp1254 csisolatin5 iso-8859-9 iso-ir-148 iso8859-9 iso88599 iso_8859-9 iso_8859-9:1989 l5 latin5 windows-1254 x-cp1254"),
    ("windows-1255", "cp1255 windows-1255 x-cp1255"),
    ("windows-1256", "cp1256 windows-1256 x-cp1256"),
    ("windows-1257", "cp1257 windows-1257 x-cp1257"),
    ("windows-1258", "cp1258 windows-1258 x-cp1258"),
    ("x-mac-cyrillic", "x-mac-cyrillic x-mac-ukrainian"),
    ("gbk", "chinese csgb2312 csiso58gb231280 gb2312 gb_2312 gb_2312-80 gbk iso-ir-58 x-gbk"),
    ("gb18030", "gb18030"),
    ("big5", "big5 big5-hkscs cn-big5 csbig5 x-x-big5"),
    ("euc-jp", "cseucpkdfmtjapanese euc-jp x-euc-jp"),
    ("iso-2022-jp", "csiso2022jp iso-2022-jp"),
    ("shift_jis", "csshiftjis ms932 ms_kanji shift-jis shift_jis sjis windows-31j x-sjis"),
    ("euc-kr", "cseuckr csksc56011987 euc-kr iso-ir-149 korean ks_c_5601-1987 ks_c_5601-1989 ksc5601 ksc_5601 windows-949"),
    ("replacement", "csiso2022kr hz-gb-2312 iso-2022-cn iso-2022-cn-ext iso-2022-kr replacement"),
    ("utf-16be", "unicodefffe utf-16be"),
    ("utf-16le", "csunicode iso-10646-ucs-2 ucs-2 unicode unicodefeff utf-16 utf-16le"),
    ("x-user-defined", "x-user-defined"),
];

/// §4.2 "get an encoding from a label": its name in lower case.
pub fn named(label: &str) -> Option<&'static str> {
    let is_space = |c| matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' ');
    let label = label.trim_matches(is_space).to_ascii_lowercase();
    let found = LABELS
        .iter()
        .find(|of| of.1.split(' ').any(|of| of == label));
    found.map(|of| of.0)
}

/// The units of the bytes in the encoding of this name, how many of them stand for bytes that are none, and the bytes at the end
/// that more could make a character; or none for an encoding that is not built.
fn read<'a>(name: &str, given: &'a [u8]) -> Option<(Vec<u16>, usize, &'a [u8])> {
    Some(match name {
        "utf-8" => of_utf8(given),
        "utf-16le" => of_utf16(given, u16::from_le_bytes),
        "utf-16be" => of_utf16(given, u16::from_be_bytes),
        "windows-1252" => {
            let unit = |byte: &u8| match byte {
                0x80..=0x9F => LATIN[usize::from(*byte) - 0x80],
                _ => u16::from(*byte),
            };
            (given.iter().map(unit).collect(), 0, &[][..])
        }
        _ => return None,
    })
}

/// §6 "decode" with this encoding where no mark names another, or none for one that is not built.
pub fn units(name: &str, given: &[u8]) -> Option<Vec<u16>> {
    let (name, given) = match given {
        [0xEF, 0xBB, 0xBF, rest @ ..] => ("utf-8", rest),
        [0xFE, 0xFF, rest @ ..] => ("utf-16be", rest),
        [0xFF, 0xFE, rest @ ..] => ("utf-16le", rest),
        rest => (name, rest),
    };
    let (mut units, _, left) = read(name, given)?;
    units.extend((!left.is_empty()).then_some(BAD));
    Some(units)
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
        let bytes = Bytes::at(mem, r);
        mem.edit(bytes).said = given;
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

/// The bytes of a buffer or a view of one as the units of a text: that which they were made of where something of it is unknown.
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
    let said = mem.get(Bytes::at(mem, buffer)).said;
    if said == Value::HOLE {
        return None;
    }
    Some(text::cut(store, mem, said, start, count))
}

/// What a decoder makes of bytes that say it themselves, if it holds nothing back: see `said`.
pub fn decoded(store: &Store, mem: &mut Mem, state: List<Value>, given: Value) -> Option<Value> {
    let holds =
        state.get(mem, LEFT) != Some(Value::HOLE) && state.get(mem, GOES_ON) == Some(Value::TRUE);
    if holds || encoding(mem, state).starts_with("utf-16") {
        return None;
    }
    // Each unit is then what the bytes say in any encoding but UTF-16.
    let said = said(store, mem, given)?;
    let is_ascii = text::units(store, mem, said)
        .iter()
        .all(|unit| *unit < 0x80);
    is_ascii.then_some(said)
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

/// The cells of a decoder's `Row`: the place of its encoding in `LABELS`, "error mode" is fatal, "ignore BOM", "do not flush", "BOM
/// seen", and the bytes of a character that has not ended.
const ENCODING: u32 = 0;
pub const FATAL: u32 = 1;
pub const IGNORES_MARK: u32 = 2;
const GOES_ON: u32 = 3;
const SAW_MARK: u32 = 4;
const LEFT: u32 = 5;
pub const CELLS: u32 = 6;

fn cells(call: &Call<'_, '_>) -> List<Value> {
    let this: Ref<Object> = call.this_node();
    call.mem.get(Row::at(platform::state(call.mem, this))).cells
}

fn cell(call: &Call<'_, '_>, i: u32) -> Value {
    cells(call).get(call.mem, i).expect("each of its cells")
}

fn encoding(mem: &Mem, state: List<Value>) -> &'static str {
    let place = state.get(mem, ENCODING).and_then(|v| v.as_int());
    LABELS[place.expect("a place") as usize].0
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
    let found = named(&given);
    let found = found.and_then(|name| LABELS.iter().position(|of| of.0 == name));
    let Some(place) = found.filter(|place| LABELS[*place].0 != "replacement") else {
        let why = format!("The encoding label provided ('{given}') is invalid.");
        let web = crate::member::web(call.interpreter.store);
        let context = web.context_of(call.interpreter.store, call.mem, call.callee);
        return Err(call.range_error(&web.refusal(context, &why)));
    };
    if !matches!(
        LABELS[place].0,
        "utf-8" | "utf-16le" | "utf-16be" | "windows-1252"
    ) {
        return Err(Stop::Gap("TextDecoder: an encoding that is not built"));
    }
    let [fatal, ignores] = [0, 1].map(|i| call.given_field(1, i));
    let state = [
        Value::int(place as i32),
        fatal,
        ignores,
        Value::FALSE,
        Value::FALSE,
        Value::HOLE,
    ];
    Ok(List::default().extend(call.mem, state))
}

/// The name of a decoder's encoding.
pub fn name_of(store: &Store, mem: &Mem, state: List<Value>) -> Value {
    Value::name(store.name(encoding(mem, state)).0)
}

/// The units that windows-1252 has for 0x80 to 0x9F: Encoding, index-windows-1252.txt.
const LATIN: [u16; 32] = [
    0x20AC, 0x81, 0x201A, 0x192, 0x201E, 0x2026, 0x2020, 0x2021, 0x2C6, 0x2030, 0x160, 0x2039,
    0x152, 0x8D, 0x17D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x2DC,
    0x2122, 0x161, 0x203A, 0x153, 0x9D, 0x17E, 0x178,
];

const BAD: u16 = 0xFFFD;

/// The units of UTF-8 with U+FFFD for each "maximal subpart" that is none, and how many there were; what may still become a character
/// is left.
fn of_utf8(given: &[u8]) -> (Vec<u16>, usize, &[u8]) {
    let (mut out, mut wrong, mut rest) = (Vec::new(), 0, given);
    loop {
        match std::str::from_utf8(rest) {
            Ok(text) => {
                out.extend(text.encode_utf16());
                return (out, wrong, &[]);
            }
            Err(error) => {
                let (valid, behind) = rest.split_at(error.valid_up_to());
                out.extend(
                    std::str::from_utf8(valid)
                        .expect("up to there")
                        .encode_utf16(),
                );
                let Some(length) = error.error_len() else {
                    return (out, wrong, behind);
                };
                out.push(BAD);
                wrong += 1;
                rest = &behind[length..];
            }
        }
    }
}

/// The same of UTF-16: a surrogate that ends the bytes is left with them.
fn of_utf16(given: &[u8], unit: fn([u8; 2]) -> u16) -> (Vec<u16>, usize, &[u8]) {
    let units: Vec<u16> = given
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| unit([pair[0], pair[1]]))
        .collect();
    let mut end = units.len();
    end -= usize::from(
        units
            .last()
            .is_some_and(|unit| (0xD800..0xDC00).contains(unit)),
    );
    let mut wrong = 0;
    let decoded = char::decode_utf16(units[..end].iter().copied());
    let mut out = Vec::with_capacity(end);
    for of in decoded {
        match of {
            Ok(c) => out.extend(c.encode_utf16(&mut [0; 2]).iter()),
            Err(_) => {
                wrong += 1;
                out.push(BAD);
            }
        }
    }
    (out, wrong, &given[end * 2..])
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
    let Some(units) = go_on(call.interpreter.store, call.mem, state, given, more) else {
        return Err(type_error(call, "The encoded data was not valid."));
    };
    Ok(text::of_units(call.mem, &units))
}

/// The units of the bytes behind those that a decoder's `state` holds back, or none where some are no text and that is an error.
/// `more`: other bytes follow.
pub fn go_on(
    store: &Store,
    mem: &mut Mem,
    state: List<Value>,
    new: Vec<u8>,
    more: bool,
) -> Option<Vec<u16>> {
    let cell = |mem: &Mem, i| state.get(mem, i).expect("each of its cells");
    let mut given: Vec<u8> = Vec::new();
    if cell(mem, GOES_ON) == Value::TRUE {
        let left = cell(mem, LEFT);
        let left = left.as_name().map(|_| text::units(store, mem, left));
        given.extend(left.unwrap_or_default().iter().map(|unit| *unit as u8));
    } else {
        state.set(mem, SAW_MARK, Value::FALSE);
    }
    given.extend(new);
    let name = encoding(mem, state);
    let read = read(name, &given).expect("the constructor refuses what is not built");
    let (mut units, mut wrong, left) = read;
    let left = if more {
        let left: Vec<u16> = left.iter().map(|byte| u16::from(*byte)).collect();
        Value::name(store.intern(renderer_base::Text::from_units(&left)).0)
    } else {
        if !left.is_empty() {
            units.push(BAD);
            wrong += 1;
        }
        Value::HOLE
    };
    state.set(mem, LEFT, left);
    state.set(mem, GOES_ON, Value::boolean(more));
    if wrong > 0 && cell(mem, FATAL) == Value::TRUE {
        return None;
    }
    let is_first = cell(mem, SAW_MARK) == Value::FALSE && !units.is_empty();
    if is_first {
        state.set(mem, SAW_MARK, Value::TRUE);
        let has_marks = name.starts_with("utf");
        if has_marks && units[0] == 0xFEFF && cell(mem, IGNORES_MARK) != Value::TRUE {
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
