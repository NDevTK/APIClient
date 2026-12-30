//! HTML §2.7 Safe passing of structured data, for data that leaves the world: the state of a session history entry, which who shows
//! the page keeps and gives to the document that the entry brings back. `write` lays a value that `clone` made out as a row of
//! primitives and bytes, and `read` makes the value of what `bytes` wrote of that.
//!
//! Residual. Not covered: an ImageBitmap, a FileList, a module of WebAssembly and the `stack` of an error. The next diff builds:
//! `Mark`s for them. Absence shows as: `history.state` that is null, and a `messageerror` for what the page posted.

use crate::platform;
use crate::subtle::key::Key as CryptoKey;
use crate::{blob, boxes, canvas, exception};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::bigint::{self, BigInt};
use renderer_js::builtins::buffer::buffer_of;
use renderer_js::builtins::regexp::pattern_id;
use renderer_js::bytes::{Bytes, ELEMENTS, Element, Window};
use renderer_js::interpret::Interpreter;
use renderer_js::keys;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step};
use renderer_js::map::Map;
use renderer_js::object::{Class, Object, ObjectValue, Row, tag};
use renderer_js::pattern;
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{HIDDEN, Name, PLAIN};
use renderer_js::text;
use renderer_js::unknown::{as_unknown, example};

/// What a hole in the row stands before.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
enum Mark {
    /// The object whose number follows, by the order in which they began.
    Again = 0,
    /// The object that began last and has no end is whole.
    End,
    /// Keys and values follow.
    Plain,
    /// The length, and then the same.
    Array,
    Map,
    /// Values follow.
    Set,
    /// The rest is no longer open. A primitive follows.
    Wrapped,
    /// The time.
    Date,
    /// The source and the flags.
    Pattern,
    /// The place of its prototype in `ERRORS`, and its message or undefined. Its cause follows, if it has one.
    Error,
    /// The name and the message of a DOMException.
    Exception,
    /// The most bytes that it may have or undefined, and its bytes.
    Buffer,
    /// The kind of its elements, where it begins and its length or undefined. Its buffer follows.
    Elements,
    View,
    /// Its type, its name or undefined, when it was changed and its bytes.
    Blob,
    /// Its width and its height. The array of its pixels follows.
    Image,
    /// The place of a MessagePort among those that the value takes along.
    Port,
    /// The slots of a CryptoKey: `Key::slots`.
    Key,
    /// Something that is not covered: nothing is read of the whole.
    Lacks,
    /// A text that nobody knows on this path, and what it holds there follows: see `sought`.
    Sought,
}

const MARKS: [Mark; 20] = [
    Mark::Again,
    Mark::End,
    Mark::Plain,
    Mark::Array,
    Mark::Map,
    Mark::Set,
    Mark::Wrapped,
    Mark::Date,
    Mark::Pattern,
    Mark::Error,
    Mark::Exception,
    Mark::Buffer,
    Mark::Elements,
    Mark::View,
    Mark::Blob,
    Mark::Image,
    Mark::Port,
    Mark::Key,
    Mark::Lacks,
    Mark::Sought,
];

impl Mark {
    /// Whether other values follow until an end does.
    fn opens(self) -> bool {
        matches!(
            self,
            Mark::Error | Mark::Plain | Mark::Array | Mark::Map | Mark::Set
        ) || self.ends()
    }

    /// Whether the object is made once what follows is there.
    fn ends(self) -> bool {
        matches!(self, Mark::Elements | Mark::View | Mark::Image)
    }
}

const ERRORS: [Intrinsic; 7] = [
    Intrinsic::ErrorPrototype,
    Intrinsic::EvalErrorPrototype,
    Intrinsic::RangeErrorPrototype,
    Intrinsic::ReferenceErrorPrototype,
    Intrinsic::SyntaxErrorPrototype,
    Intrinsic::TypeErrorPrototype,
    Intrinsic::UriErrorPrototype,
];

/// Lays out the value in `A`, which `clone` made: a `Row`. `B`: a `Row` of the ports that go along, if any do.
pub fn write(s: &mut Step<'_, '_>) -> Next {
    const OUT: usize = OWN;
    /// A `Map` of the objects that began to their numbers.
    const SEEN: usize = OWN + 1;
    /// The objects that are open, the innermost last: each the object, its keys or its values, and how many had their turn.
    const OPEN: usize = OWN + 2;
    const KEYS: usize = OWN + 3;
    const EACH: u32 = 3;
    match s.stage() {
        0 => {
            for at in [OUT, OPEN] {
                let row = Row::value(Row::of(s.mem, List::default()));
                s.set(at, row);
            }
            let seen = Value::handle::<{ tag::STATE }, _>(Map::new(s.mem));
            s.set(SEEN, seen);
            let value = s.at(A);
            begin(s, [OUT, SEEN, OPEN], value);
            s.to(1)
        }
        1 => {
            let open = *s.mem.get(s.row(OPEN)).cells;
            let Some(last) = open.len().checked_sub(EACH) else {
                return Next::Return(s.at(OUT));
            };
            let get = |i| open.get(s.mem, last + i).expect("each part of an open one");
            let (object, items, place) = (get(0), get(1), get(2));
            if items == Value::HOLE {
                let wanted = Value::int((keys::TEXTS | keys::VISIBLE).into());
                return s.run(Machine::Keys, [object, wanted], KEYS, 2);
            }
            s.work.charge(1);
            let place = place.as_int().expect("a place") as u32;
            let Some(item) = s.mem.get(Row::at(items)).cells.get(s.mem, place) else {
                let rest = std::mem::take(&mut s.mem.edit(s.row(OPEN)).cells).cut(s.mem, last);
                let (row, out) = (s.row(OPEN), s.row(OUT));
                s.mem.edit(row).cells = rest;
                mark(s.mem, out, Mark::End);
                return Next::More;
            };
            open.set(s.mem, last + 2, Value::int(place as i32 + 1));
            let r = object.as_object().expect("what is open is an object");
            if !matches!(s.mem.get(r).class(), Class::Array | Class::Ordinary) {
                begin(s, [OUT, SEEN, OPEN], item);
                return Next::More;
            }
            let key = s.interpreter.key(s.mem, item);
            let own = s.interpreter.own(s.mem, r, key);
            let own = own.expect("a clone's own property").value;
            let key = key.value(s.mem);
            let key = example(s.mem, key).unwrap_or(Value::name(Name::EMPTY.0));
            let out = s.row(OUT);
            Row::push(s.mem, out, key);
            begin(s, [OUT, SEEN, OPEN], own);
            Next::More
        }
        _ => {
            let open = *s.mem.get(s.row(OPEN)).cells;
            let keys = s.at(KEYS);
            open.set(s.mem, open.len() - EACH + 1, keys);
            s.to(1)
        }
    }
}

/// What stands in the place of an open one's keys that has so much in it.
fn held(s: &mut Step<'_, '_>, of: Option<Value>) -> Value {
    let all = List::default().extend(s.mem, of);
    Row::value(Row::of(s.mem, all))
}

fn mark(mem: &mut Mem, out: Ref<Row>, mark: Mark) {
    Row::push(mem, out, Value::HOLE);
    Row::push(mem, out, Value::int(mark as i32));
}

/// Lays out a value as far as it is not what an object holds.
fn begin(s: &mut Step<'_, '_>, [out, seen, open]: [usize; 3], v: Value) {
    let (out, open) = (s.row(out), s.row(open));
    let is_known = as_unknown(v).is_none();
    let v = example(s.mem, v).unwrap_or(Value::UNDEFINED);
    if !is_known && text::is_text(v) {
        mark(s.mem, out, Mark::Sought);
    }
    let Some(r) = v.as_object() else {
        return Row::push(s.mem, out, v);
    };
    let store = s.interpreter.store;
    let seen = s.at(seen).as_handle::<{ tag::STATE }, Map>();
    let seen = seen.expect("a map");
    if let Some(known) = Map::get(store, s.mem, seen, v) {
        mark(s.mem, out, Mark::Again);
        return Row::push(s.mem, out, known.value);
    }
    let number = Value::int(s.mem.get(seen).count() as i32);
    Map::add(store, s.mem, seen, v, number, Value::HOLE);
    let own = |s: &Step<'_, '_>| s.mem.get(r).own_cell(0);
    let mut parts = Vec::new();
    let mut items = Value::HOLE;
    let kind = match s.mem.get(r).class() {
        Class::Array => {
            let length = s.interpreter.own(s.mem, r, Key::Name(Name::LENGTH));
            parts.push(length.expect("an array has a length").value);
            Mark::Array
        }
        class @ (Class::Map | Class::Set) => {
            let table = own(s).as_handle::<{ tag::STATE }, Map>();
            let table = table.expect("the entries of a Map or a Set");
            let mut all = Vec::new();
            for i in 0..s.mem.get(table).end() {
                let Some(entry) = Map::entry(s.mem, table, i) else {
                    continue;
                };
                if class == Class::Map {
                    all.push(s.interpreter.of_table_key(s.mem, entry.key));
                }
                all.push(entry.value);
            }
            let all = List::default().extend(s.mem, all);
            items = Row::value(Row::of(s.mem, all));
            if class == Class::Map {
                Mark::Map
            } else {
                Mark::Set
            }
        }
        Class::Primitive | Class::Text => {
            parts.push(own(s));
            Mark::Wrapped
        }
        Class::Date => {
            parts.push(own(s));
            Mark::Date
        }
        Class::Regexp => {
            let pattern = store.pattern(pattern_id(s.mem, r));
            parts.extend([pattern.source, pattern.flags].map(|name| Value::name(name.0)));
            Mark::Pattern
        }
        Class::Error => {
            let above = s.mem.get(r).prototype;
            let is = |of: &Intrinsic| s.interpreter.intrinsic(s.mem, *of) == above;
            parts.push(Value::int(ERRORS.iter().position(is).unwrap_or(0) as i32));
            let message = s.interpreter.own_name(s.mem, r, Name::MESSAGE);
            parts.push(message.map_or(Value::UNDEFINED, |message| message.value));
            let cause = s.interpreter.own_name(s.mem, r, Name::CAUSE);
            items = held(s, cause.map(|cause| cause.value));
            Mark::Error
        }
        Class::Buffer => {
            let r = Bytes::at(s.mem, r);
            let of = s.mem.get(r);
            let most = of.is_resizable().then(|| Value::number(of.most().into()));
            let bytes = Value::handle::<{ tag::STATE }, _>(r);
            parts.extend([most.unwrap_or(Value::UNDEFINED), bytes]);
            Mark::Buffer
        }
        class @ (Class::TypedArray | Class::DataView) => {
            let window = Window::of(s.mem, r);
            let [buffer, offset, length, element] = window.cells();
            let length = window.length.map_or(Value::UNDEFINED, |_| length);
            parts.extend([element, offset, length]);
            items = held(s, Some(buffer));
            match class {
                Class::DataView => Mark::View,
                _ => Mark::Elements,
            }
        }
        Class::Platform if platform::implements(store, s.mem, r, Home::Blob) => {
            let of = blob::of(store, s.mem, v).expect("it is one");
            let of = s.mem.get(of);
            let (bytes, kind, name) = (of.bytes, of.kind, of.name);
            let name = if name == Value::HOLE {
                Value::UNDEFINED
            } else {
                name
            };
            let modified = Value::number(of.modified);
            let known = |v| example(s.mem, v).unwrap_or(Value::name(Name::EMPTY.0));
            parts.extend([known(kind), known(name), modified, known(bytes)]);
            Mark::Blob
        }
        Class::Platform if platform::is_made_as(s.mem, r, Home::ImageData) => {
            parts.extend(canvas::image_sides(s.mem, r));
            let data = canvas::data_of(s.mem, r);
            items = held(s, Some(Value::object(data)));
            Mark::Image
        }
        Class::Platform if platform::implements(store, s.mem, r, Home::CryptoKey) => {
            parts.extend(CryptoKey::of(s.mem, v).slots(s.mem));
            Mark::Key
        }
        Class::Platform if platform::is_made_as(s.mem, r, Home::MessagePort) => {
            let row = s.at(B).as_handle::<{ tag::STATE }, Row>();
            let ports = row.map(|row| *s.mem.get(row).cells).unwrap_or_default();
            let place = ports.iter(s.mem).position(|port| port == v);
            let place = place.expect("a value with a port that does not go along is no copy");
            parts.push(Value::int(place as i32));
            Mark::Port
        }
        Class::Platform if !platform::is_made_as(s.mem, r, Home::DOMException) => {
            boxes::missed(
                s.interpreter,
                "a value of the web that is kept or posted as bytes",
            );
            Mark::Lacks
        }
        Class::Platform => {
            // Its name and its message.
            let of = *s.mem.get(Row::at(platform::state(s.mem, r))).cells;
            parts.extend((0..of.len()).filter_map(|i| of.get(s.mem, i)));
            Mark::Exception
        }
        // They stay in their agent cluster.
        Class::SharedBuffer | Class::WasmModule | Class::WasmMemory => Mark::Lacks,
        _ => Mark::Plain,
    };
    mark(s.mem, out, kind);
    for part in parts {
        // The time of a Date, the message of an Error and the length of an array may be unknown on a path of the solver.
        let part = example(s.mem, part).unwrap_or(Value::UNDEFINED);
        Row::push(s.mem, out, part);
    }
    if kind.opens() {
        for part in [v, items, Value::int(0)] {
            Row::push(s.mem, open, part);
        }
    }
}

/// The first byte of a value.
mod byte {
    pub const HOLE: u8 = 0;
    pub const UNDEFINED: u8 = 1;
    pub const NULL: u8 = 2;
    pub const FALSE: u8 = 3;
    pub const TRUE: u8 = 4;
    /// 8 bytes follow, the lowest first.
    pub const NUMBER: u8 = 5;
    /// The count of the units in 4 bytes, and each in 2.
    pub const TEXT: u8 = 6;
    /// The same of a BigInt's digits.
    pub const BIG: u8 = 7;
    /// The count of the units in 4 bytes, and each in one.
    pub const LATIN1: u8 = 8;
    /// The count in 4 bytes, and the bytes of a buffer.
    pub const BYTES: u8 = 9;
}

fn big_of(v: Value) -> Option<Ref<BigInt>> {
    v.as_handle::<{ tag::BIGINT }, _>()
}

/// The bytes of a row that `write` laid out.
pub fn bytes(interpreter: &Interpreter<'_>, mem: &Mem, row: Ref<Row>) -> Vec<u8> {
    let mut out = Vec::new();
    let begin = |out: &mut Vec<u8>, kind, count: usize| {
        out.push(kind);
        out.extend((count as u32).to_le_bytes());
    };
    let put = |out: &mut Vec<u8>, kind, units: &[u16]| {
        begin(out, kind, units.len());
        out.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
    };
    let cells = *mem.get(row).cells;
    for i in 0..cells.len() {
        let v = cells.get(mem, i).expect("inside the list");
        debug_assert!(as_unknown(v).is_none(), "a row has examples alone");
        match v {
            Value::HOLE => out.push(byte::HOLE),
            Value::UNDEFINED => out.push(byte::UNDEFINED),
            Value::NULL => out.push(byte::NULL),
            Value::FALSE => out.push(byte::FALSE),
            Value::TRUE => out.push(byte::TRUE),
            v if v.tag() == tag::STATE => {
                let r: Ref<Bytes> = v.as_handle::<{ tag::STATE }, _>().expect("just asked");
                let row = Bytes::row(mem, r, 0, mem.get(r).length());
                begin(&mut out, byte::BYTES, row.len());
                out.extend(row);
            }
            v => match (v.as_number(), big_of(v)) {
                (Some(number), _) => {
                    out.push(byte::NUMBER);
                    out.extend(number.to_le_bytes());
                }
                (_, Some(big)) => {
                    let digits: Vec<u16> = bigint::text(mem, big, 16).encode_utf16().collect();
                    put(&mut out, byte::BIG, &digits);
                }
                _ => {
                    let units = text::units(interpreter.store, mem, v);
                    if units.iter().any(|unit| *unit > 0xff) {
                        put(&mut out, byte::TEXT, &units);
                        continue;
                    }
                    begin(&mut out, byte::LATIN1, units.len());
                    out.extend(units.iter().map(|unit| *unit as u8));
                }
            },
        }
    }
    out
}

/// What is read of the bytes, a value at a time. They come from outside of the process: `None` where they are not what `bytes`
/// writes.
struct Read<'a> {
    bytes: &'a [u8],
}

impl<'a> Read<'a> {
    fn row(&mut self) -> Option<&'a [u8]> {
        let count = u32::from_le_bytes(self.take()?) as usize;
        let (row, rest) = self.bytes.split_at_checked(count)?;
        self.bytes = rest;
        Some(row)
    }

    /// Those of a value that has bytes.
    fn held(&mut self) -> Option<&'a [u8]> {
        let [kind] = self.take::<1>()?;
        (kind == byte::BYTES).then(|| self.row()).flatten()
    }

    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (first, rest) = self.bytes.split_first_chunk::<N>()?;
        self.bytes = rest;
        Some(*first)
    }

    fn units(&mut self) -> Option<Vec<u16>> {
        let count = u32::from_le_bytes(self.take()?) as usize;
        let (units, rest) = self.bytes.split_at_checked(count.checked_mul(2)?)?;
        self.bytes = rest;
        let units = units.as_chunks::<2>().0.iter();
        Some(units.map(|pair| u16::from_le_bytes(*pair)).collect())
    }

    fn value(&mut self, mem: &mut Mem) -> Option<Value> {
        Some(match self.take::<1>()?[0] {
            byte::HOLE => Value::HOLE,
            byte::UNDEFINED => Value::UNDEFINED,
            byte::NULL => Value::NULL,
            byte::FALSE => Value::FALSE,
            byte::TRUE => Value::TRUE,
            byte::NUMBER => Value::number(f64::from_le_bytes(self.take()?)),
            byte::TEXT => text::of_units(mem, &self.units()?),
            byte::LATIN1 => {
                let units = self.row()?.iter().map(|unit| u16::from(*unit));
                text::of_units(mem, &Vec::from_iter(units))
            }
            byte::BIG => {
                let digits = String::from_utf16(&self.units()?).ok()?;
                let (sign, digits) = match digits.strip_prefix('-') {
                    Some(digits) => (true, digits),
                    None => (false, &digits[..]),
                };
                if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return None;
                }
                let big = bigint::of_hex(mem, digits);
                match big_of(big).filter(|_| sign) {
                    Some(big) => bigint::negated(mem, big),
                    None => big,
                }
            }
            _ => return None,
        })
    }

    fn text(&mut self, interpreter: &Interpreter<'_>, mem: &mut Mem) -> Option<Name> {
        let v = self.value(mem).filter(|v| text::is_text(*v))?;
        Some(
            interpreter
                .store
                .intern(text::whole(interpreter.store, mem, v)),
        )
    }
}

/// An object whose content is read.
struct Open {
    /// None yet of a kind that `ends`.
    r: Option<Ref<Object>>,
    kind: Mark,
    /// Which it is of all, and the parts of one that is made at its end.
    number: usize,
    parts: Vec<Value>,
    /// The key whose value comes next, or of a kind that `ends` what is in it.
    key: Option<Value>,
}

/// The texts in the bytes, keys among them, each with whether nobody knew it on the path that posted them.
pub fn texts(given: &[u8]) -> Vec<(bool, Vec<u16>)> {
    let sought = {
        let mark = f64::from(Mark::Sought as i32).to_le_bytes();
        [&[byte::HOLE, byte::NUMBER][..], &mark].concat()
    };
    let mut from = Read { bytes: given };
    let mut all = Vec::new();
    loop {
        let is_sought = from.bytes.starts_with(&sought);
        if is_sought {
            from.bytes = &from.bytes[sought.len()..];
        }
        let units = match from.take::<1>() {
            Some([byte::NUMBER]) => from.take::<8>().map(|_| Vec::new()),
            Some([byte::BYTES]) => from.row().map(|_| Vec::new()),
            Some([byte::LATIN1]) => {
                let row = from.row();
                row.map(|row| row.iter().map(|of| u16::from(*of)).collect())
            }
            Some([byte::TEXT | byte::BIG]) => from.units(),
            Some(_) => Some(Vec::new()),
            None => None,
        };
        let Some(units) = units else {
            return all;
        };
        if is_sought || !units.is_empty() {
            all.push((is_sought, units));
        }
    }
}

/// Those of them that nobody knew, in their order.
pub fn sought(mem: &mut Mem, given: &[u8]) -> Vec<Value> {
    let mut from = Read { bytes: given };
    let mut all = Vec::new();
    while let Some(first) = from.bytes.first() {
        if *first == byte::BYTES {
            from.held();
            continue;
        }
        let Some(v) = from.value(mem) else {
            break;
        };
        if v == Value::HOLE
            && let Some(kind) = from.value(mem)
            && kind == Value::int(Mark::Sought as i32)
        {
            all.extend(from.value(mem));
        }
    }
    all
}

/// The value that `bytes` wrote, in the interpreter's realm, or none for bytes that say none.
pub fn read(interpreter: &mut Interpreter<'_>, mem: &mut Mem, given: &[u8]) -> Option<Value> {
    read_with(interpreter, mem, given, [&[], &[]])
}

/// The same of a value that came with these ports, with what stands for the texts of `sought`: what they held where nothing does.
pub fn read_with(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    given: &[u8],
    [ports, texts]: [&[Value]; 2],
) -> Option<Value> {
    let mut texts = texts.iter().copied();
    let mut from = Read { bytes: given };
    let mut all: Vec<Value> = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    loop {
        let mut v = from.value(mem)?;
        if v == Value::HOLE {
            let mark = from.value(mem)?.as_int()?;
            let kind = *MARKS.get(usize::try_from(mark).ok()?)?;
            v = match kind {
                Mark::Again => {
                    let number = from.value(mem)?.as_int()?;
                    *all.get(usize::try_from(number).ok()?)?
                }
                Mark::End => {
                    let last = open.pop()?;
                    let r = match (last.r, last.key) {
                        (Some(r), None) => r,
                        (None, Some(held)) => {
                            let r = ended(interpreter, mem, (last.kind, &last.parts), held)?;
                            let v = Value::object(r);
                            all[last.number] = v;
                            if let Some(around) = open.last_mut() {
                                put(interpreter, mem, around, v)?;
                            }
                            r
                        }
                        _ => return None,
                    };
                    match open.is_empty() {
                        true => return Some(Value::object(r)),
                        false => continue,
                    }
                }
                Mark::Sought => {
                    let held = from.value(mem).filter(|v| text::is_text(*v))?;
                    texts.next().unwrap_or(held)
                }
                Mark::Port => {
                    let place = from.value(mem)?.as_int()?;
                    let port = *ports.get(usize::try_from(place).ok()?)?;
                    all.push(port);
                    port
                }
                kind if kind.ends() => {
                    let count = if kind == Mark::Image { 2 } else { 3 };
                    let parts: Option<_> = (0..count).map(|_| from.value(mem)).collect();
                    let number = all.len();
                    all.push(Value::HOLE);
                    open.push(Open {
                        r: None,
                        kind,
                        number,
                        parts: parts?,
                        key: None,
                    });
                    continue;
                }
                _ => {
                    let new = begun(interpreter, mem, &mut from, kind)?;
                    let v = Value::object(new);
                    all.push(v);
                    v
                }
            };
            // One that is not whole is in nothing yet.
            if v == Value::HOLE {
                return None;
            }
            if let Some(last) = open.last_mut() {
                put(interpreter, mem, last, v)?;
            }
            if kind.opens() {
                open.push(Open {
                    r: v.as_object(),
                    kind,
                    number: all.len() - 1,
                    parts: Vec::new(),
                    key: None,
                });
            }
        } else if let Some(last) = open.last_mut() {
            put(interpreter, mem, last, v)?;
        }
        if open.is_empty() {
            return Some(v);
        }
    }
}

/// Puts the next value into an object that is read.
fn put(interpreter: &mut Interpreter<'_>, mem: &mut Mem, into: &mut Open, v: Value) -> Option<()> {
    let Some(r) = into.r else {
        // One thing is in it.
        return into.key.replace(v).is_none().then_some(());
    };
    let store = interpreter.store;
    if into.kind == Mark::Error {
        interpreter.define_own(mem, r, Key::Name(Name::CAUSE), v, HIDDEN);
        return Some(());
    }
    if into.kind != Mark::Set && into.key.is_none() {
        into.key = Some(v);
        return Some(());
    }
    let key = into.key.take().unwrap_or(v);
    if matches!(into.kind, Mark::Plain | Mark::Array) {
        let key = text::is_text(key).then(|| interpreter.key(mem, key))?;
        interpreter.define_own(mem, r, key, v, PLAIN);
        return Some(());
    }
    let table = mem.get(r).own_cell(0).as_handle::<{ tag::STATE }, Map>();
    let table = table.expect("the entries of a Map or a Set");
    let (key, number) = (interpreter.table_key(mem, key), Map::number(mem, table));
    if Map::find(store, mem, table, key).is_some() {
        return None;
    }
    Map::add(store, mem, table, key, v, number);
    Some(())
}

/// The object that a mark begins, with the parts that follow it.
fn begun(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    from: &mut Read<'_>,
    kind: Mark,
) -> Option<Ref<Object>> {
    let store = interpreter.store;
    let entries = |mem: &mut Mem| Value::handle::<{ tag::STATE }, _>(Map::new(mem));
    let (class, above, own) = match kind {
        Mark::Array => {
            let length = from.value(mem)?.as_number()?;
            let length = Some(length as u32).filter(|whole| f64::from(*whole) == length)?;
            let new = interpreter.array(mem, List::default()).as_object()?;
            interpreter.set_length(mem, new, length);
            return Some(new);
        }
        Mark::Plain => (Class::Ordinary, Intrinsic::ObjectPrototype, None),
        Mark::Map => (Class::Map, Intrinsic::MapPrototype, Some(entries(mem))),
        Mark::Set => (Class::Set, Intrinsic::SetPrototype, Some(entries(mem))),
        Mark::Date => {
            let time = from.value(mem).filter(|v| v.as_number().is_some())?;
            (Class::Date, Intrinsic::DatePrototype, Some(time))
        }
        Mark::Wrapped => {
            let v = from.value(mem)?;
            return interpreter.wrap(mem, v);
        }
        Mark::Pattern => {
            let source = from.text(interpreter, mem)?;
            let flags = from.text(interpreter, mem)?;
            let [source, flags] = [source, flags].map(|name| store.text(name).to_string());
            let pattern = pattern::ready(store, &source, &flags);
            store.pattern(pattern).made()?.program.as_ref().ok()?;
            let pattern = Value::int(pattern as i32);
            let above = interpreter.intrinsic(mem, Intrinsic::RegexpPrototype);
            return Some(interpreter.regexp_under(mem, above, pattern));
        }
        Mark::Error => {
            let place = usize::try_from(from.value(mem)?.as_int()?).ok()?;
            let above = interpreter.intrinsic(mem, *ERRORS.get(place)?);
            let new = interpreter.object_of(mem, Class::Error, above, &[]);
            let message = from.value(mem)?;
            if text::is_text(message) {
                interpreter.define_own(mem, new, Key::Name(Name::MESSAGE), message, HIDDEN);
            }
            return Some(new);
        }
        Mark::Exception => {
            let name = from.text(interpreter, mem)?;
            let message = from.text(interpreter, mem)?;
            let texts = [name, message].map(|name| store.text(name).to_string());
            return Some(exception::object(interpreter, mem, &texts[0], &texts[1]));
        }
        Mark::Buffer => {
            let most = match from.value(mem)? {
                Value::UNDEFINED => None,
                most => Some(whole(most)?),
            };
            let row = from.held()?;
            let length = u32::try_from(row.len()).ok()?;
            if most.is_some_and(|most| most < length) {
                return None;
            }
            let bytes = Bytes::of(mem, length, most);
            Bytes::set_row(mem, bytes, 0, row);
            let above = interpreter.intrinsic(mem, Intrinsic::BufferPrototype);
            return Some(interpreter.buffer_under(mem, bytes, above));
        }
        Mark::Blob => {
            let mut next = || from.value(mem);
            let [kind, name, modified, bytes] = [next()?, next()?, next()?, next()?];
            let name = if name == Value::UNDEFINED {
                Value::HOLE
            } else {
                name
            };
            let is_name = name == Value::HOLE || text::is_text(name);
            let units = |v| text::units(store, mem, v);
            let is_one = is_name && text::is_text(kind) && text::is_text(bytes);
            if !is_one || units(bytes).iter().any(|unit| *unit > 0xff) {
                return None;
            }
            let modified = modified.as_number()?;
            return Some(blob::make(interpreter, mem, [bytes, kind, name], modified));
        }
        Mark::Key => {
            let mut slots = [Value::HOLE; CryptoKey::SLOTS];
            for (i, slot) in slots.iter_mut().enumerate() {
                *slot = match i {
                    CryptoKey::BYTES => {
                        let row = from.held()?;
                        let bytes = Bytes::of(mem, u32::try_from(row.len()).ok()?, None);
                        Bytes::set_row(mem, bytes, 0, row);
                        Value::handle::<{ tag::STATE }, _>(bytes)
                    }
                    _ => from.value(mem)?,
                };
            }
            let key = CryptoKey::of_slots(mem, slots)?;
            return key.object(interpreter, mem).as_object();
        }
        Mark::Again
        | Mark::End
        | Mark::Elements
        | Mark::View
        | Mark::Image
        | Mark::Port
        | Mark::Sought
        | Mark::Lacks => return None,
    };
    let above = interpreter.intrinsic(mem, above);
    Some(interpreter.object_of(mem, class, above, own.as_slice()))
}

fn whole(v: Value) -> Option<u32> {
    let number = v.as_number()?;
    Some(number as u32).filter(|whole| f64::from(*whole) == number)
}

/// The object that has `held` in it, by its parts.
fn ended(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (kind, parts): (Mark, &[Value]),
    held: Value,
) -> Option<Ref<Object>> {
    let held = held.as_object()?;
    if kind == Mark::Image {
        let is_array = mem.get(held).is(Class::TypedArray);
        let window = is_array.then(|| Window::of(mem, held))?;
        let sides = [whole(parts[0])?, whole(parts[1])?];
        let size = u64::from(sides[0]) * u64::from(sides[1]) * 4;
        let is_one = window.element == Element::Uint8Clamped;
        let is_whole = window.now(mem).map(u64::from) == Some(size) && size > 0;
        return (is_one && is_whole)
            .then(|| canvas::image_data(interpreter, mem, sides, Value::object(held)));
    }
    let element = *ELEMENTS.get(whole(parts[0])? as usize)?;
    let offset = whole(parts[1])?;
    let length = match parts[2] {
        Value::UNDEFINED => None,
        length => Some(whole(length)?),
    };
    let room =
        buffer_of(mem, Value::object(held)).map(|_| mem.get(Bytes::at(mem, held)).length())?;
    let size = u64::from(if kind == Mark::View {
        1
    } else {
        element.size()
    });
    let end = u64::from(offset) + u64::from(length.unwrap_or(0)) * size;
    if end > room.into() || u64::from(offset) % size != 0 {
        return None;
    }
    let window = Window {
        buffer: held,
        offset,
        length,
        element,
    };
    if kind == Mark::Elements {
        return Some(interpreter.typed_array(mem, window));
    }
    let above = interpreter.intrinsic(mem, Intrinsic::DataViewPrototype);
    Some(interpreter.object_of(mem, Class::DataView, above, &window.cells()))
}
