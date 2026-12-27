//! HTML §2.7 Safe passing of structured data, for data that leaves the world: the state of a session history entry, which who shows
//! the page keeps and gives to the document that the entry brings back. `write` lays a value that `clone` made out as a row of
//! primitives, which are written as bytes, and `read` makes the value of such bytes.

use crate::exception;
use crate::platform;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::bigint::{self, BigInt};
use renderer_js::builtins::regexp::pattern_id;
use renderer_js::interpret::Interpreter;
use renderer_js::keys;
use renderer_js::machine::{A, Machine, Next, OWN, Step};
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
    /// The place of its prototype in `ERRORS`, and its message or undefined.
    Error,
    /// The name and the message of a DOMException.
    Exception,
}

const MARKS: [Mark; 11] = [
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
];

impl Mark {
    /// Whether other values follow until an end does.
    fn opens(self) -> bool {
        matches!(self, Mark::Plain | Mark::Array | Mark::Map | Mark::Set)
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

/// Lays out the value in `A`, which `clone` made: a `Row`.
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
            let open = s.mem.get(s.row(OPEN)).cells;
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
                let rest = open.cut(s.mem, last);
                let (row, out) = (s.row(OPEN), s.row(OUT));
                s.mem.edit(row).cells = rest;
                mark(s.mem, out, Mark::End);
                return Next::More;
            };
            open.set(s.mem, last + 2, Value::int(place as i32 + 1));
            let r = object.as_object().expect("what is open is an object");
            if matches!(s.mem.get(r).class(), Class::Map | Class::Set) {
                begin(s, [OUT, SEEN, OPEN], item);
                return Next::More;
            }
            let key = s.interpreter.key(s.mem, item);
            let own = s.interpreter.own(s.mem, r, key);
            let own = own.expect("a clone's own property").value;
            let (key, out) = (key.value(s.mem), s.row(OUT));
            Row::push(s.mem, out, key);
            begin(s, [OUT, SEEN, OPEN], own);
            Next::More
        }
        _ => {
            let open = s.mem.get(s.row(OPEN)).cells;
            let keys = s.at(KEYS);
            open.set(s.mem, open.len() - EACH + 1, keys);
            s.to(1)
        }
    }
}

fn mark(mem: &mut Mem, out: Ref<Row>, mark: Mark) {
    Row::push(mem, out, Value::HOLE);
    Row::push(mem, out, Value::int(mark as i32));
}

/// Lays out a value as far as it is not what an object holds.
fn begin(s: &mut Step<'_, '_>, [out, seen, open]: [usize; 3], v: Value) {
    let (out, open) = (s.row(out), s.row(open));
    let v = example(s.mem, v).unwrap_or(Value::UNDEFINED);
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
            Mark::Error
        }
        Class::Platform => {
            // Its name and its message.
            let of = s.mem.get(Row::at(platform::state(s.mem, r))).cells;
            parts.extend((0..of.len()).filter_map(|i| of.get(s.mem, i)));
            Mark::Exception
        }
        _ => Mark::Plain,
    };
    mark(s.mem, out, kind);
    for part in parts {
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
}

fn big_of(v: Value) -> Option<Ref<BigInt>> {
    v.as_handle::<{ tag::BIGINT }, _>()
}

/// The bytes of a row that `write` laid out.
pub fn bytes(interpreter: &Interpreter<'_>, mem: &Mem, row: Ref<Row>) -> Vec<u8> {
    let mut out = Vec::new();
    let put = |out: &mut Vec<u8>, kind, units: &[u16]| {
        out.push(kind);
        out.extend((units.len() as u32).to_le_bytes());
        out.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
    };
    let cells = mem.get(row).cells;
    for i in 0..cells.len() {
        let v = cells.get(mem, i).expect("inside the list");
        debug_assert!(as_unknown(v).is_none(), "a row has examples alone");
        match v {
            Value::HOLE => out.push(byte::HOLE),
            Value::UNDEFINED => out.push(byte::UNDEFINED),
            Value::NULL => out.push(byte::NULL),
            Value::FALSE => out.push(byte::FALSE),
            Value::TRUE => out.push(byte::TRUE),
            v => match (v.as_number(), big_of(v)) {
                (Some(number), _) => {
                    out.push(byte::NUMBER);
                    out.extend(number.to_le_bytes());
                }
                (_, Some(big)) => {
                    let digits: Vec<u16> = bigint::text(mem, big, 16).encode_utf16().collect();
                    put(&mut out, byte::BIG, &digits);
                }
                _ => put(
                    &mut out,
                    byte::TEXT,
                    &text::units(interpreter.store, mem, v),
                ),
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

impl Read<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (first, rest) = self.bytes.split_first_chunk::<N>()?;
        self.bytes = rest;
        Some(*first)
    }

    fn units(&mut self) -> Option<Vec<u16>> {
        let count = u32::from_le_bytes(self.take()?) as usize;
        let (units, rest) = self.bytes.split_at_checked(count.checked_mul(2)?)?;
        self.bytes = rest;
        let unit = |pair: &[u8]| u16::from_le_bytes([pair[0], pair[1]]);
        Some(units.chunks_exact(2).map(unit).collect())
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
    r: Ref<Object>,
    kind: Mark,
    /// The key whose value comes next.
    key: Option<Value>,
}

/// The value that `bytes` wrote, in the interpreter's realm, or none for bytes that say none.
pub fn read(interpreter: &mut Interpreter<'_>, mem: &mut Mem, given: &[u8]) -> Option<Value> {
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
                    let last = open.pop().filter(|last| last.key.is_none())?;
                    match open.is_empty() {
                        true => return Some(Value::object(last.r)),
                        false => continue,
                    }
                }
                _ => {
                    let new = begun(interpreter, mem, &mut from, kind)?;
                    let v = Value::object(new);
                    all.push(v);
                    v
                }
            };
            if let Some(last) = open.last_mut() {
                put(interpreter, mem, last, v)?;
            }
            if kind.opens() {
                let r = v.as_object().expect("it was just made");
                open.push(Open { r, kind, key: None });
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
    let (r, store) = (into.r, interpreter.store);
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
            let above = interpreter.prototype_of_primitive(mem, v)?;
            let class = match text::is_text(v) {
                true => Class::Text,
                false => Class::Primitive,
            };
            return Some(interpreter.object_of(mem, class, above, &[v]));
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
        Mark::Again | Mark::End => return None,
    };
    let above = interpreter.intrinsic(mem, above);
    Some(interpreter.object_of(mem, class, above, own.as_slice()))
}
