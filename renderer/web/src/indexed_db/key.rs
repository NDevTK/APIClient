//! Indexed Database API 3.0 §2.4 Keys, §2.5 Key path, §2.9 Key range, and §7 ECMAScript binding.
//!
//! A key that is a number or a text is that value, also an unknown one, which is compared as its example is. Any other is a `Row`: its
//! `Sort`, and behind it the time of a date, the `Bytes` of a buffer, or the keys of an array.
//!
//! Residual. Not covered: a question about an unknown key asks nothing of the path. The next diff builds: a fork where a lookup by an
//! unknown key finds a record for one text and none for another. Absence shows as: a page that looks an item up by a part of its
//! address takes one arm alone.

use crate::platform;
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::assumed::Assumed;
use renderer_js::bytes::{Bytes, Window};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Early, Next, OWN, Step};
use renderer_js::object::{Class, Object, ObjectValue, Row, tag};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, PLAIN, Store};
use renderer_js::{need, text, unknown};
use std::cmp::Ordering;

/// §2.4 "compare two keys": the types in their order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i32)]
enum Sort {
    Number = 1,
    Date,
    Text,
    Binary,
    Array,
}

fn row_of(mem: &mut Mem, sort: Sort, cells: impl IntoIterator<Item = Value>) -> Value {
    let list = List::default().push(mem, Value::int(sort as i32));
    let list = list.extend(mem, cells);
    Row::value(Row::of(mem, list))
}

fn cells(mem: &Mem, key: Value) -> Cells<Value> {
    *mem.get(Row::at(key)).cells
}

/// The key as its example is, and its type.
fn seen(mem: &Mem, key: Value) -> (Value, Sort) {
    let key = unknown::example(mem, key).unwrap_or(key);
    if key.as_number().is_some() {
        return (key, Sort::Number);
    }
    if text::is_text(key) {
        return (key, Sort::Text);
    }
    let sort = cells(mem, key).get(mem, 0).and_then(Value::as_int);
    let sorts = [Sort::Date, Sort::Binary, Sort::Array];
    let sort = sorts.into_iter().find(|of| Some(*of as i32) == sort);
    (key, sort.expect("a key is of a type"))
}

fn bytes_of(mem: &Mem, key: Value) -> Vec<u8> {
    let bytes = cells(mem, key).get(mem, 1).expect("the bytes of a key");
    let bytes = bytes.as_handle::<{ tag::STATE }, Bytes>();
    let bytes = bytes.expect("the bytes of a key");
    let byte = |i| Bytes::read(mem, bytes, i, 1) as u8;
    (0..mem.get(bytes).length()).map(byte).collect()
}

/// §2.4 "compare two keys".
pub fn compare(store: &Store, mem: &Mem, a: Value, b: Value) -> Ordering {
    let number = |v: Value| match v.as_number() {
        Some(v) => v,
        None => {
            let time = cells(mem, v).get(mem, 1).and_then(Value::as_number);
            time.expect("the time of a date")
        }
    };
    let numbers = |a, b| {
        let order = number(a).partial_cmp(&number(b));
        order.expect("no key is NaN")
    };
    // The arrays that are open, and which of their keys is next.
    let mut open: Vec<(Cells<Value>, Cells<Value>, u32)> = Vec::new();
    let (mut a, mut b) = (a, b);
    loop {
        let ((x, is), (y, other)) = (seen(mem, a), seen(mem, b));
        let order = is.cmp(&other).then_with(|| match is {
            Sort::Number | Sort::Date => numbers(x, y),
            Sort::Text => text::units(store, mem, x).cmp(&text::units(store, mem, y)),
            Sort::Binary => bytes_of(mem, x).cmp(&bytes_of(mem, y)),
            Sort::Array => {
                open.push((cells(mem, x), cells(mem, y), 1));
                Ordering::Equal
            }
        });
        if order != Ordering::Equal {
            return order;
        }
        loop {
            let Some((x, y, at)) = open.last_mut() else {
                return Ordering::Equal;
            };
            let (x, y) = (x.get(mem, *at), y.get(mem, *at));
            *at += 1;
            match (x, y) {
                (Some(x), Some(y)) => {
                    (a, b) = (x, y);
                    break;
                }
                (None, None) => {
                    open.pop();
                }
                (x, _) => {
                    let is_shorter = x.is_none();
                    return if is_shorter {
                        Ordering::Less
                    } else {
                        Ordering::Greater
                    };
                }
            }
        }
    }
}

/// What a value is to a key.
enum Part {
    Key(Value),
    Array(Ref<Object>),
    /// "Invalid value" and "invalid type", between which nobody tells.
    Invalid,
}

fn part(s: &mut Step<'_, '_>, v: Value) -> Early<Part> {
    if let Some(example) = unknown::example(s.mem, v) {
        let is_number = example.as_number().is_some_and(|v| !v.is_nan());
        if is_number || text::is_text(example) {
            return Ok(Part::Key(v));
        }
    }
    let v = s.assume(v, Assumed::Looked)?;
    if let Some(number) = v.as_number() {
        return Ok(if number.is_nan() {
            Part::Invalid
        } else {
            Part::Key(v)
        });
    }
    if text::is_text(v) {
        return Ok(Part::Key(v));
    }
    let Some(r) = v.as_object() else {
        return Ok(Part::Invalid);
    };
    let (buffer, from, length) = match s.mem.get(r).class() {
        Class::Array => return Ok(Part::Array(r)),
        Class::Date => {
            let time = s.mem.get(r).own_cell(0);
            let is_time = time.as_number().is_some_and(|time| !time.is_nan());
            return Ok(match is_time {
                true => Part::Key(row_of(s.mem, Sort::Date, [time])),
                false => Part::Invalid,
            });
        }
        Class::Buffer => {
            let bytes = Bytes::at(s.mem, r);
            let of = s.mem.get(bytes);
            (bytes, 0, (!of.is_detached()).then_some(of.length()))
        }
        Class::TypedArray | Class::DataView => {
            let window = Window::of(s.mem, r);
            let bytes = Bytes::at(s.mem, window.buffer);
            let length = window.now(s.mem).map(|count| count * window.element.size());
            (bytes, window.offset, length)
        }
        _ => return Ok(Part::Invalid),
    };
    let Some(length) = length else {
        return Ok(Part::Invalid);
    };
    s.work.charge(u64::from(length / 8));
    let kept = Bytes::of(s.mem, length, None);
    Bytes::copy(s.mem, buffer, from, kept, 0, length);
    let kept = Value::handle::<{ tag::STATE }, _>(kept);
    Ok(Part::Key(row_of(s.mem, Sort::Binary, [kept])))
}

/// Of an array that is made a key: the array, how many of its items had their turn, how many there are, and a `Row` of the keys.
const ARRAY: u32 = 0;
const DONE: u32 = 1;
const LENGTH: u32 = 2;
const KEYS: u32 = 3;

/// §7.4 "convert a value to a key" of the value in `A`, and where `B` is true "convert a value to a multiEntry key", which gives the
/// keys of an array in their order and each once. Returns a hole for what is no key.
pub fn convert(s: &mut Step<'_, '_>) -> Next {
    /// The arrays that are open, the innermost last.
    const OPEN: usize = OWN;
    const NOW: usize = OWN + 1;
    const GOT: i32 = 1;
    const NEXT: i32 = 2;
    let is_multi = s.at(B) == Value::TRUE;
    let given = match s.stage() {
        0 => {
            let open = Row::value(Row::of(s.mem, List::default()));
            s.set(OPEN, open);
            let given = s.at(A);
            return s.give(NOW, given, GOT);
        }
        GOT => {
            let given = s.at(NOW);
            match need!(part(s, given)) {
                Part::Array(r) => {
                    let open = cells(s.mem, s.at(OPEN));
                    let is_open =
                        |frame| cells(s.mem, frame).get(s.mem, ARRAY) == Some(Value::object(r));
                    if open.iter(s.mem).any(is_open) {
                        None
                    } else {
                        let length = s.interpreter.own(s.mem, r, Key::Name(Name::LENGTH));
                        let length = length.expect("an array has a length").value;
                        let keys = row_of(s.mem, Sort::Array, []);
                        let frame = [Value::object(r), Value::int(0), length, keys];
                        let frame = List::default().extend(s.mem, frame);
                        let frame = Row::value(Row::of(s.mem, frame));
                        let open = s.row(OPEN);
                        Row::push(s.mem, open, frame);
                        return s.to(NEXT);
                    }
                }
                Part::Key(key) => Some(key),
                Part::Invalid => None,
            }
        }
        _ => {
            let open = cells(s.mem, s.at(OPEN));
            let frame = open.get(s.mem, open.len() - 1).expect("an open array");
            let frame = cells(s.mem, frame);
            let cell = |i| frame.get(s.mem, i).expect("each cell of a frame");
            let number = |i| cell(i).as_number().expect("a count") as u32;
            let (done, length, keys) = (number(DONE), number(LENGTH), cell(KEYS));
            let array = cell(ARRAY);
            if done == length {
                let row = s.row(OPEN);
                let rest = std::mem::take(&mut s.mem.edit(row).cells);
                s.mem.edit(row).cells = rest.cut(s.mem, open.len() - 1);
                Some(keys)
            } else {
                frame.set(s.mem, DONE, Value::number(f64::from(done + 1)));
                let r = array.as_object().expect("the array");
                s.work.charge(1);
                if s.interpreter.own(s.mem, r, Key::Index(done)).is_some() {
                    return s.get(array, Key::Index(done), NOW, GOT);
                }
                None
            }
        }
    };
    let open = cells(s.mem, s.at(OPEN));
    match (given, open.len()) {
        (Some(key), 0) if is_multi && seen(s.mem, key).1 == Sort::Array => {
            Next::Return(once(s, key))
        }
        (Some(key), 0) => Next::Return(key),
        (Some(key), depth) => {
            let frame = open.get(s.mem, depth - 1).expect("an open array");
            let keys = cells(s.mem, frame).get(s.mem, KEYS);
            let keys = Row::at(keys.expect("the keys of a frame"));
            Row::push(s.mem, keys, key);
            s.to(NEXT)
        }
        // What is no key within the outermost array is passed over.
        (None, depth) if is_multi && depth > 0 => {
            let row = s.row(OPEN);
            let first = std::mem::take(&mut s.mem.edit(row).cells);
            s.mem.edit(row).cells = first.cut(s.mem, 1);
            s.to(NEXT)
        }
        (None, _) => Next::Return(Value::HOLE),
    }
}

/// The key of an array with its keys in their order, each once.
fn once(s: &mut Step<'_, '_>, key: Value) -> Value {
    let store = s.interpreter.store;
    let mut keys: Vec<Value> = cells(s.mem, key).iter(s.mem).skip(1).collect();
    s.work.charge(keys.len() as u64);
    keys.sort_by(|a, b| compare(store, s.mem, *a, *b));
    keys.dedup_by(|a, b| compare(store, s.mem, *a, *b).is_eq());
    row_of(s.mem, Sort::Array, keys)
}

/// The keys that an array key has; none for any other.
pub fn keys_of(mem: &Mem, key: Value) -> Option<Vec<Value>> {
    let (key, sort) = seen(mem, key);
    (sort == Sort::Array).then(|| cells(mem, key).iter(mem).skip(1).collect())
}

/// The key laid out, the same for all that `compare` equal: the type, and a time or a number in 8 bytes, or how many units, bytes or keys follow in 4.
pub fn bytes(store: &Store, mem: &Mem, key: Value) -> Vec<u8> {
    let mut out = Vec::new();
    // What is still to be laid out, the next last.
    let mut open = vec![key];
    while let Some(key) = open.pop() {
        let (key, sort) = seen(mem, key);
        out.push(sort as u8);
        let number = |v: Value| v.as_number().expect("a number");
        // Both zeros are one key.
        let bits = |number: f64| (number + 0.0).to_le_bytes();
        let count = |length: usize| (length as u32).to_le_bytes();
        match sort {
            Sort::Number => out.extend(bits(number(key))),
            Sort::Date => {
                let time = cells(mem, key).get(mem, 1).expect("the time of a date");
                out.extend(bits(number(time)));
            }
            Sort::Text => {
                let units = text::units(store, mem, key);
                out.extend(count(units.len()));
                out.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
            }
            Sort::Binary => {
                let bytes = bytes_of(mem, key);
                out.extend(count(bytes.len()));
                out.extend(bytes);
            }
            Sort::Array => {
                let keys: Vec<Value> = cells(mem, key).iter(mem).skip(1).collect();
                out.extend(count(keys.len()));
                open.extend(keys.into_iter().rev());
            }
        }
    }
    out
}

/// The key that `bytes` laid out, or none for bytes that say none.
pub fn read(mem: &mut Mem, bytes: &[u8]) -> Option<Value> {
    let mut rest = bytes;
    let mut take = |count: usize| {
        let (part, behind) = rest.split_at_checked(count)?;
        rest = behind;
        Some(part)
    };
    // The arrays that are open: how many keys each has, and those that are there.
    let mut open: Vec<(usize, Vec<Value>)> = Vec::new();
    loop {
        let sort = i32::from(*take(1)?.first()?);
        let mut made = if [Sort::Number as i32, Sort::Date as i32].contains(&sort) {
            let number = f64::from_le_bytes(take(8)?.try_into().ok()?);
            (!number.is_nan()).then_some(())?;
            match sort == Sort::Date as i32 {
                true => row_of(mem, Sort::Date, [Value::number(number)]),
                false => Value::number(number),
            }
        } else {
            let count = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
            if sort == Sort::Text as i32 {
                let units = take(count.checked_mul(2)?)?.as_chunks::<2>().0;
                let units: Vec<u16> = units.iter().map(|of| u16::from_le_bytes(*of)).collect();
                text::of_units(mem, &units)
            } else if sort == Sort::Binary as i32 {
                let part = take(count)?;
                let kept = Bytes::of(mem, count as u32, None);
                Bytes::set_row(mem, kept, 0, part);
                row_of(
                    mem,
                    Sort::Binary,
                    [Value::handle::<{ tag::STATE }, _>(kept)],
                )
            } else {
                (sort == Sort::Array as i32).then_some(())?;
                open.push((count, Vec::new()));
                Value::HOLE
            }
        };
        loop {
            let Some((count, keys)) = open.last_mut() else {
                return Some(made);
            };
            keys.extend((made != Value::HOLE).then_some(made));
            if keys.len() < *count {
                break;
            }
            let (_, keys) = open.pop().expect("an open array");
            made = row_of(mem, Sort::Array, keys);
        }
    }
}

/// §7.3 "convert a key to a value".
pub fn value_of(interpreter: &mut Interpreter<'_>, mem: &mut Mem, key: Value) -> Value {
    // The arrays that are open: their keys, which is next, and the values made.
    let mut open: Vec<(Cells<Value>, u32, Vec<Value>)> = Vec::new();
    let mut key = key;
    loop {
        let mut made = match seen(mem, key).1 {
            Sort::Number | Sort::Text => key,
            Sort::Date => {
                let time = cells(mem, key).get(mem, 1).expect("the time of a date");
                let above = interpreter.intrinsic(mem, Intrinsic::DatePrototype);
                Value::object(interpreter.object_of(mem, Class::Date, above, &[time]))
            }
            Sort::Binary => {
                let bytes = bytes_of(mem, key);
                Value::object(crate::encoding::buffer(interpreter, mem, &bytes))
            }
            Sort::Array => {
                open.push((cells(mem, key), 1, Vec::new()));
                Value::HOLE
            }
        };
        loop {
            let Some((keys, at, values)) = open.last_mut() else {
                return made;
            };
            if made != Value::HOLE {
                values.push(made);
            }
            if let Some(next) = keys.get(mem, *at) {
                *at += 1;
                key = next;
                break;
            }
            let values = List::default().extend(mem, std::mem::take(values));
            open.pop();
            made = interpreter.array(mem, values);
        }
    }
}

/// §2.5 "valid key path", of a text or of a `Row` of texts.
pub fn is_path(store: &Store, mem: &Mem, path: Value) -> bool {
    let is_name = |name: &str| {
        let mut characters = name.chars();
        let is_start = |c: char| c == '$' || c == '_' || unicode::is_id_start(c.into());
        characters.next().is_some_and(is_start)
            && characters.all(|c| {
                is_start(c)
                    || matches!(c, '\u{200C}' | '\u{200D}')
                    || unicode::is_id_continue(c.into())
            })
    };
    let is_one = |path: Value| {
        let path = text::whole(store, mem, path).to_string();
        path.is_empty() || path.split('.').all(is_name)
    };
    match list_of(mem, path) {
        Some(paths) => !paths.is_empty() && paths.into_iter().all(is_one),
        None => is_one(path),
    }
}

/// The texts of a key path that is a list.
pub fn list_of(mem: &Mem, path: Value) -> Option<Vec<Value>> {
    let row = path.as_handle::<{ tag::STATE }, Row>()?;
    Some(mem.get(row).cells.iter(mem).collect())
}

/// §7.1 "evaluate a key path on a value", of a copy that no script has seen, so that nothing of the page runs.
pub fn evaluate(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    value: Value,
    path: Value,
) -> Option<Value> {
    let Some(paths) = list_of(mem, path) else {
        return evaluate_one(interpreter, mem, value, path);
    };
    let mut found = Vec::new();
    for path in paths {
        found.push(evaluate_one(interpreter, mem, value, path)?);
    }
    let found = List::default().extend(mem, found);
    Some(interpreter.array(mem, found))
}

fn evaluate_one(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    mut value: Value,
    path: Value,
) -> Option<Value> {
    let store = interpreter.store;
    let path = text::whole(store, mem, path).to_string();
    if path.is_empty() {
        return Some(value);
    }
    for name in path.split('.') {
        if name == "length" && text::is_text(value) {
            value = Value::number(text::len(store, mem, value).into());
            continue;
        }
        let r = value.as_object()?;
        if platform::implements(store, mem, r, Home::Blob)
            && let Some(of) = crate::blob::part_of(store, mem, r, name)
        {
            value = of;
            continue;
        }
        value = interpreter.own(mem, r, key_named(store, name))?.value;
        if value == Value::UNDEFINED {
            return None;
        }
    }
    Some(value)
}

fn key_named(store: &Store, name: &str) -> Key {
    Key::of(store, store.name(name))
}

/// §7.2 "check that a key could be injected into a value".
pub fn takes_key(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    value: Value,
    path: Value,
) -> bool {
    let store = interpreter.store;
    let path = text::whole(store, mem, path).to_string();
    let mut value = value;
    let is_object = |mem: &Mem, value: Value| {
        let r = value.as_object();
        r.filter(|r| matches!(mem.get(*r).class(), Class::Ordinary | Class::Array))
    };
    let names: Vec<&str> = path.split('.').collect();
    for name in &names[..names.len() - 1] {
        let Some(r) = is_object(mem, value) else {
            return false;
        };
        match interpreter.own(mem, r, key_named(store, name)) {
            Some(property) => value = property.value,
            None => return true,
        }
    }
    is_object(mem, value).is_some()
}

/// §7.2 "inject a key into a value using a key path".
pub fn inject(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    value: Value,
    key: Value,
    path: Value,
) {
    let store = interpreter.store;
    let path = text::whole(store, mem, path).to_string();
    let names: Vec<&str> = path.split('.').collect();
    let (last, names) = names
        .split_last()
        .expect("a path of a store with a key generator");
    let mut r = value.as_object().expect("it was checked to take a key");
    for name in names {
        let name = key_named(store, name);
        let inner = match interpreter.own(mem, r, name) {
            Some(property) => property.value,
            None => {
                let above = interpreter.intrinsic(mem, Intrinsic::ObjectPrototype);
                let new = interpreter.object_of(mem, Class::Ordinary, above, &[]);
                interpreter.define_own(mem, r, name, Value::object(new), PLAIN);
                Value::object(new)
            }
        };
        r = inner.as_object().expect("it was checked to take a key");
    }
    let made = value_of(interpreter, mem, key);
    interpreter.define_own(mem, r, key_named(store, last), made, PLAIN);
}

/// §2.9 Key range: the bounds, each a key or a hole, and whether one lies outside.
#[derive(Clone, Copy)]
pub struct Range {
    pub lower: Value,
    pub upper: Value,
    pub lower_open: bool,
    pub upper_open: bool,
}

impl Range {
    /// "Unbounded key range".
    pub const ALL: Range = Range {
        lower: Value::HOLE,
        upper: Value::HOLE,
        lower_open: true,
        upper_open: true,
    };

    pub fn only(key: Value) -> Range {
        Range {
            lower: key,
            upper: key,
            lower_open: false,
            upper_open: false,
        }
    }

    /// As a `Row`, which is the state of an IDBKeyRange too.
    pub fn value(self, mem: &mut Mem) -> Value {
        let open = [self.lower_open, self.upper_open].map(Value::boolean);
        let cells = List::default().extend(mem, [self.lower, self.upper, open[0], open[1]]);
        Row::value(Row::of(mem, cells))
    }

    pub fn of(mem: &Mem, value: Value) -> Range {
        let cells = cells(mem, value);
        let cell = |i| cells.get(mem, i).expect("each cell of a range");
        Range {
            lower: cell(0),
            upper: cell(1),
            lower_open: cell(2) == Value::TRUE,
            upper_open: cell(3) == Value::TRUE,
        }
    }

    /// Whether the key lies ahead of the range.
    pub fn is_behind(&self, store: &Store, mem: &Mem, key: Value) -> bool {
        self.lower != Value::HOLE
            && match compare(store, mem, key, self.lower) {
                Ordering::Less => true,
                Ordering::Equal => self.lower_open,
                Ordering::Greater => false,
            }
    }

    /// Whether the key does not lie behind the range.
    pub fn reaches(&self, store: &Store, mem: &Mem, key: Value) -> bool {
        self.upper == Value::HOLE
            || match compare(store, mem, key, self.upper) {
                Ordering::Less => true,
                Ordering::Equal => !self.upper_open,
                Ordering::Greater => false,
            }
    }

    /// §2.9 "in" the range.
    pub fn has(&self, store: &Store, mem: &Mem, key: Value) -> bool {
        !self.is_behind(store, mem, key) && self.reaches(store, mem, key)
    }
}
