//! ECMAScript §23.2 TypedArray Objects and what the property operations ask of them: §10.4.5 TypedArray Exotic Objects.

use crate::builtins::array::{self, Search, Visit};
use crate::builtins::buffer::{MOST_INDEX, viewed_of};
use crate::builtins::{Call, Constant, ConstantOf, Home, Native, Role, Stop, iterator, now, steps};
use crate::bytes::{Bytes, Element, MOST, Window};
use crate::call::{Args, is_constructor};
use crate::convert::{Unary, at_once};
use crate::interpret::Interpreter;
use crate::machine::native::{A, B, C, CALLEE, NEW_TARGET, OWN, THIS};
use crate::machine::{Machine, Next, Step};
use crate::need;
use crate::object::{Class, Object, ObjectValue, Row};
use crate::operate;
use crate::property::{Got, Key};
use crate::realm::Intrinsic::{self, *};
use crate::said;
use crate::store::{HIDDEN, Name, Store};
use crate::unknown;
use renderer_heap::{List, Mem, Ref, Value};
use std::cmp::Ordering;

const OF: Intrinsic = TypedArrayConstructor;
const HERE: Intrinsic = TypedArrayPrototype;

/// The number a key is that a typed array answers itself: ECMAScript §7.1.21 CanonicalNumericIndexString ( argument ).
#[inline]
pub fn index(store: &Store, key: Key) -> Option<f64> {
    let name = match key {
        Key::Index(index) => return Some(f64::from(index)),
        Key::Open(_) => return None,
        Key::Name(name) if name.is_symbol() => return None,
        Key::Name(name) => name,
    };
    let text = store.text(name);
    // The texts of numbers begin so: a digit, `-`, `Infinity` or `NaN`.
    let first = text.unit(0).and_then(|unit| u8::try_from(unit).ok())?;
    if !matches!(first, b'0'..=b'9' | b'-' | b'I' | b'N') {
        return None;
    }
    let units: Vec<u16> = text.units().collect();
    if units == [0x2D, 0x30] {
        return Some(-0.0);
    }
    let number = crate::number::of_units(&units);
    let written = crate::number::text(number);
    written.encode_utf16().eq(units).then_some(number)
}

/// ECMAScript §10.4.5.14 IsValidIntegerIndex ( O, index ).
#[inline]
fn place(mem: &Mem, r: Ref<Object>, index: f64) -> Option<(Window, u32)> {
    let window = Window::of(mem, r);
    let length = window.now(mem)?;
    let is_place = index >= 0.0
        && index < f64::from(length)
        && index.fract() == 0.0
        && !(index == 0.0 && index.is_sign_negative());
    is_place.then_some((window, index as u32))
}

#[inline]
pub fn element(store: &Store, mem: &mut Mem, r: Ref<Object>, index: f64) -> Option<Value> {
    let (window, index) = place(mem, r, index)?;
    Some(value(store, mem, window, index))
}

/// The same of an index that is a number of 32 bits.
#[inline]
pub fn element_at(store: &Store, mem: &mut Mem, r: Ref<Object>, index: u32) -> Option<Value> {
    let window = Window::of(mem, r);
    (index < window.now(mem)?).then(|| value(store, mem, window, index))
}

/// Writes a number there, unless the elements are BigInts. Whether it did or there is no such element.
#[inline]
pub fn set_number_at(mem: &mut Mem, r: Ref<Object>, index: u32, v: Value) -> bool {
    let window = Window::of(mem, r);
    if v.as_number().is_none() || window.element.is_big() {
        return false;
    }
    if window.now(mem).is_some_and(|length| index < length) {
        window.write(mem, index, v);
    }
    true
}

#[inline]
fn value(store: &Store, mem: &mut Mem, window: Window, index: u32) -> Value {
    let bytes = Bytes::at(mem, window.buffer);
    if window.element.is_byte() && !mem.get(bytes).texts.is_empty() {
        let code = said::code(store, mem, bytes, window.offset + index);
        return code.unwrap_or_else(|| window.read(mem, index));
    }
    window.read(mem, index)
}

pub fn length(mem: &Mem, r: Ref<Object>) -> Option<u64> {
    Window::of(mem, r).now(mem).map(u64::from)
}

/// What a value is converted to that is written.
pub fn conversion(mem: &Mem, r: Ref<Object>) -> Unary {
    if Window::of(mem, r).element.is_big() {
        Unary::BigInt
    } else {
        Unary::Number
    }
}

/// ECMAScript §10.4.5.18 TypedArraySetElement ( O, index, value ), of a value that was converted.
pub fn set_element(store: &Store, mem: &mut Mem, r: Ref<Object>, key: Key, v: Value) {
    let index = index(store, key).expect("a key that is a number");
    if let Some((window, index)) = place(mem, r, index) {
        window.write(mem, index, v);
    }
}

/// An element of a byte was just written with a number that something from outside is in: the byte says that of it.
pub fn say_element(store: &Store, mem: &mut Mem, r: Ref<Object>, key: Key, was: Value) {
    if unknown::known(mem, was).is_some() {
        return;
    }
    let index = index(store, key).expect("a key that is a number");
    if let Some((window, index)) = place(mem, r, index)
        && window.element.is_byte()
    {
        let bytes = Bytes::at(mem, window.buffer);
        said::say_code(store, mem, bytes, window.offset + index, was);
    }
}

macro_rules! kind {
    ($name:literal, $element:expr, $constructor:ident, $prototype:ident) => {
        steps(Global, $name, 3, 6, |s| construct(s, $element)).constructor($constructor, $prototype)
    };
}

pub const NATIVES: &[Native] = &[
    steps(Global, "TypedArray", 0, 0, |s| {
        s.type_error("Abstract class TypedArray not directly constructable")
    })
    .role(Role::Abstract(Some(HERE as Home)))
    .is(OF),
    steps(OF, "from", 1, 5, from),
    steps(OF, "of", 0, 2, of),
    now(OF, "@@species", 0, |call| Ok(call.this)).getter(),
    kind!(
        "Int8Array",
        Element::Int8,
        Int8ArrayConstructor,
        Int8ArrayPrototype
    ),
    kind!(
        "Uint8Array",
        Element::Uint8,
        Uint8ArrayConstructor,
        Uint8ArrayPrototype
    ),
    kind!(
        "Uint8ClampedArray",
        Element::Uint8Clamped,
        Uint8ClampedArrayConstructor,
        Uint8ClampedArrayPrototype
    ),
    kind!(
        "Int16Array",
        Element::Int16,
        Int16ArrayConstructor,
        Int16ArrayPrototype
    ),
    kind!(
        "Uint16Array",
        Element::Uint16,
        Uint16ArrayConstructor,
        Uint16ArrayPrototype
    ),
    kind!(
        "Int32Array",
        Element::Int32,
        Int32ArrayConstructor,
        Int32ArrayPrototype
    ),
    kind!(
        "Uint32Array",
        Element::Uint32,
        Uint32ArrayConstructor,
        Uint32ArrayPrototype
    ),
    kind!(
        "BigInt64Array",
        Element::BigInt64,
        BigInt64ArrayConstructor,
        BigInt64ArrayPrototype
    ),
    kind!(
        "BigUint64Array",
        Element::BigUint64,
        BigUint64ArrayConstructor,
        BigUint64ArrayPrototype
    ),
    kind!(
        "Float16Array",
        Element::Float16,
        Float16ArrayConstructor,
        Float16ArrayPrototype
    ),
    kind!(
        "Float32Array",
        Element::Float32,
        Float32ArrayConstructor,
        Float32ArrayPrototype
    ),
    kind!(
        "Float64Array",
        Element::Float64,
        Float64ArrayConstructor,
        Float64ArrayPrototype
    ),
    now(HERE, "buffer", 0, |call| {
        Ok(Value::object(own(call, "buffer")?.buffer))
    })
    .getter(),
    now(HERE, "byteLength", 0, |call| {
        let window = own(call, "byteLength")?;
        let length = window.now(call.mem).unwrap_or(0);
        Ok(Value::number(
            f64::from(length) * f64::from(window.element.size()),
        ))
    })
    .getter(),
    now(HERE, "byteOffset", 0, |call| {
        let window = own(call, "byteOffset")?;
        let now = window.now(call.mem);
        Ok(Value::number(f64::from(now.map_or(0, |_| window.offset))))
    })
    .getter(),
    now(HERE, "length", 0, |call| {
        let window = own(call, "length")?;
        Ok(Value::number(f64::from(window.now(call.mem).unwrap_or(0))))
    })
    .getter(),
    now(HERE, "@@toStringTag", 0, |call| {
        let r = typed(call.mem, call.this);
        Ok(match r {
            Some(r) => {
                let name = Window::of(call.mem, r).element.name();
                call.text(name)
            }
            None => Value::UNDEFINED,
        })
    })
    .getter(),
    // Those that read as an array's do, once the array is one of these: `array::begin`.
    steps(HERE, "at", 1, 2, array::at),
    steps(HERE, "entries", 0, 0, |s| {
        walk(s, iterator::ENTRIES, "entries")
    }),
    steps(HERE, "every", 1, 6, |s| array::visit(s, Visit::Every)),
    steps(HERE, "find", 1, 6, |s| array::visit(s, Visit::Find)),
    steps(HERE, "findIndex", 1, 6, |s| {
        array::visit(s, Visit::FindIndex)
    }),
    steps(HERE, "findLast", 1, 6, |s| array::visit(s, Visit::FindLast)),
    steps(HERE, "findLastIndex", 1, 6, |s| {
        array::visit(s, Visit::FindLastIndex)
    }),
    steps(HERE, "forEach", 1, 6, |s| array::visit(s, Visit::Each)),
    steps(HERE, "includes", 1, 3, |s| {
        array::index_of(s, Search::Includes)
    }),
    steps(HERE, "indexOf", 1, 3, |s| array::index_of(s, Search::First)),
    steps(HERE, "join", 1, 5, array::join),
    steps(HERE, "keys", 0, 0, |s| walk(s, iterator::KEYS, "keys")),
    steps(HERE, "lastIndexOf", 1, 3, |s| {
        array::index_of(s, Search::Last)
    }),
    steps(HERE, "reduce", 1, 5, |s| array::reduce(s, false)),
    steps(HERE, "reduceRight", 1, 5, |s| array::reduce(s, true)),
    steps(HERE, "reverse", 0, 5, array::reverse),
    steps(HERE, "some", 1, 6, |s| array::visit(s, Visit::Some)),
    steps(HERE, "toLocaleString", 0, 5, array::to_locale_text),
    steps(HERE, "values", 0, 0, |s| {
        walk(s, iterator::VALUES, "values")
    }),
    steps(HERE, "copyWithin", 2, 0, copy_within),
    steps(HERE, "fill", 1, 0, fill),
    steps(HERE, "filter", 1, 5, |s| collect(s, true)),
    steps(HERE, "map", 1, 5, |s| collect(s, false)),
    steps(HERE, "set", 1, 6, set),
    steps(HERE, "slice", 2, 4, slice),
    steps(HERE, "sort", 1, 3, |s| sort(s, false)),
    steps(HERE, "subarray", 2, 3, subarray),
    steps(HERE, "toReversed", 0, 0, to_reversed),
    steps(HERE, "toSorted", 1, 3, |s| sort(s, true)),
    steps(HERE, "with", 2, 0, with),
];

macro_rules! sizes {
    ($($constructor:ident $prototype:ident $size:literal,)*) => {
        &[
            (HERE, "@@iterator", Constant::Same(HERE, "values"), HIDDEN),
            (HERE, "toString", Constant::Same(ArrayPrototype, "toString"), HIDDEN),
            $(
                ($constructor, "BYTES_PER_ELEMENT", Constant::Number($size), 0),
                ($prototype, "BYTES_PER_ELEMENT", Constant::Number($size), 0),
            )*
        ]
    };
}
pub const CONSTANTS: &[ConstantOf] = sizes! {
    Int8ArrayConstructor Int8ArrayPrototype 1.0,
    Uint8ArrayConstructor Uint8ArrayPrototype 1.0,
    Uint8ClampedArrayConstructor Uint8ClampedArrayPrototype 1.0,
    Int16ArrayConstructor Int16ArrayPrototype 2.0,
    Uint16ArrayConstructor Uint16ArrayPrototype 2.0,
    Int32ArrayConstructor Int32ArrayPrototype 4.0,
    Uint32ArrayConstructor Uint32ArrayPrototype 4.0,
    BigInt64ArrayConstructor BigInt64ArrayPrototype 8.0,
    BigUint64ArrayConstructor BigUint64ArrayPrototype 8.0,
    Float16ArrayConstructor Float16ArrayPrototype 2.0,
    Float32ArrayConstructor Float32ArrayPrototype 4.0,
    Float64ArrayConstructor Float64ArrayPrototype 8.0,
};

/// The constructor and the prototype of an element's arrays.
fn intrinsics(element: Element) -> (Intrinsic, Intrinsic) {
    match element {
        Element::Int8 => (Int8ArrayConstructor, Int8ArrayPrototype),
        Element::Uint8 => (Uint8ArrayConstructor, Uint8ArrayPrototype),
        Element::Uint8Clamped => (Uint8ClampedArrayConstructor, Uint8ClampedArrayPrototype),
        Element::Int16 => (Int16ArrayConstructor, Int16ArrayPrototype),
        Element::Uint16 => (Uint16ArrayConstructor, Uint16ArrayPrototype),
        Element::Int32 => (Int32ArrayConstructor, Int32ArrayPrototype),
        Element::Uint32 => (Uint32ArrayConstructor, Uint32ArrayPrototype),
        Element::BigInt64 => (BigInt64ArrayConstructor, BigInt64ArrayPrototype),
        Element::BigUint64 => (BigUint64ArrayConstructor, BigUint64ArrayPrototype),
        Element::Float16 => (Float16ArrayConstructor, Float16ArrayPrototype),
        Element::Float32 => (Float32ArrayConstructor, Float32ArrayPrototype),
        Element::Float64 => (Float64ArrayConstructor, Float64ArrayPrototype),
    }
}

pub fn typed(mem: &Mem, v: Value) -> Option<Ref<Object>> {
    v.as_object().filter(|r| mem.get(*r).is(Class::TypedArray))
}

fn own(call: &mut Call<'_, '_>, name: &str) -> Result<Window, Stop> {
    match typed(call.mem, call.this) {
        Some(r) => Ok(Window::of(call.mem, r)),
        None => {
            let v = call.interpreter.show(call.mem, call.this);
            Err(call.type_error(&format!(
                "Method get TypedArray.prototype.{name} called on incompatible receiver {v}"
            )))
        }
    }
}

const MIXED: &str = "Cannot mix BigInt and other types, use explicit conversions";

/// ECMAScript §23.2.4.4 ValidateTypedArray ( O, order ) of what the running method was called on: its window and its length now.
pub fn validate(s: &mut Step<'_, '_>, v: Value) -> Result<(Window, u32), Next> {
    let of = s.frame[crate::machine::cell::MACHINE as usize];
    if typed(s.mem, v).is_none()
        && let Some(name) = plain_refusal(s, of)
    {
        return Err(s.type_error(name));
    }
    validate_for(s, v, of)
}

/// The same of a value that the method made whose machine has the number `of`.
fn validate_for(s: &mut Step<'_, '_>, v: Value, of: Value) -> Result<(Window, u32), Next> {
    let name = method(s, of);
    let Some(r) = typed(s.mem, v) else {
        let v = s.show(v);
        let text = format!("Method {name} called on incompatible receiver {v}");
        return Err(s.type_error(&text));
    };
    let window = Window::of(s.mem, r);
    match window.now(s.mem) {
        Some(length) => Ok((window, length)),
        None => Err(s.type_error(&format!(
            "Cannot perform {name} on a detached or out-of-bounds ArrayBuffer"
        ))),
    }
}

fn native_of<'s>(s: &Step<'_, 's>, machine: Value) -> Option<&'s Native> {
    let store = s.interpreter.store;
    machine
        .as_int()
        .and_then(|number| Machine::of(number).native_of(store))
}

/// What the method is called whose machine has this number.
fn method(s: &Step<'_, '_>, machine: Value) -> String {
    native_of(s, machine).map_or("Construct".to_owned(), |native| match native.home {
        home if home == TypedArrayPrototype as Home => {
            format!("%TypedArray%.prototype.{}", native.name)
        }
        home if home == TypedArrayConstructor as Home => format!("%TypedArray%.{}", native.name),
        _ => native.name.to_owned(),
    })
}

/// What V8 says of a wrong receiver, where it does not name the method.
fn plain_refusal(s: &Step<'_, '_>, machine: Value) -> Option<&'static str> {
    let named = [
        "at",
        "join",
        "slice",
        "sort",
        "subarray",
        "toReversed",
        "toSorted",
        "toLocaleString",
    ];
    let native = native_of(s, machine)?;
    (!named.contains(&native.name)).then_some("this is not a typed array.")
}

/// Whether the method that runs is one of a typed array.
pub fn is_method(s: &Step<'_, '_>) -> bool {
    let native = native_of(s, s.frame[crate::machine::cell::MACHINE as usize]);
    native.is_some_and(|native| native.home == TypedArrayPrototype as Home)
}

fn walk(s: &mut Step<'_, '_>, how: i32, _: &str) -> Next {
    need!(validate(s, s.frame[THIS]));
    Next::Return(iterator::of_array(
        s.interpreter,
        s.mem,
        s.object(THIS),
        how,
    ))
}

impl Interpreter<'_> {
    /// A typed array of the realm's own class on a buffer.
    pub fn typed_array(&self, mem: &mut Mem, window: Window) -> Ref<Object> {
        let above = self.intrinsic(mem, intrinsics(window.element).1);
        self.object_of(mem, Class::TypedArray, above, &window.cells())
    }

    /// A new one in the interpreter's realm with a buffer of its own, of zeros.
    pub fn typed_array_of(&self, mem: &mut Mem, element: Element, length: u32) -> Ref<Object> {
        let above = self.intrinsic(mem, intrinsics(element).1);
        self.fresh(mem, element, length, above)
    }

    /// The same with a buffer of its own, of zeros: §23.2.5.1.6 AllocateTypedArrayBuffer ( O, length ).
    fn fresh(
        &self,
        mem: &mut Mem,
        element: Element,
        length: u32,
        above: Ref<Object>,
    ) -> Ref<Object> {
        let window = Window {
            buffer: self.new_buffer(mem, length * element.size()),
            offset: 0,
            length: Some(length),
            element,
        };
        self.object_of(mem, Class::TypedArray, above, &window.cells())
    }
}

/// A new typed array of the realm's own class with so many zeros, or the RangeError of one that is too long.
fn zeros(s: &mut Step<'_, '_>, element: Element, length: f64) -> Result<Ref<Object>, Next> {
    let above = s.interpreter.intrinsic(s.mem, intrinsics(element).1);
    zeros_under(s, element, length, above)
}

fn zeros_under(
    s: &mut Step<'_, '_>,
    element: Element,
    length: f64,
    above: Ref<Object>,
) -> Result<Ref<Object>, Next> {
    if !(0.0..=MOST_INDEX).contains(&length) || length * f64::from(element.size()) > MOST {
        return Err(s.range_error(&format!("Invalid typed array length: {length}")));
    }
    s.work.charge(1 + (length / 8.0) as u64);
    Ok(s.interpreter.fresh(s.mem, element, length as u32, above))
}

/// §23.2.5.1 TypedArray ( ...args ).
fn construct(s: &mut Step<'_, '_>, element: Element) -> Next {
    const ABOVE: usize = OWN;
    const NOW: usize = OWN + 1;
    const LIST: usize = OWN + 2;
    const AT: usize = OWN + 3;
    const OUT: usize = OWN + 4;
    let (name, size) = (element.name(), element.size());
    let first = s.at(A);
    let above = |s: &Step<'_, '_>| s.class_above(ABOVE);
    match s.stage() {
        0 if s.at(NEW_TARGET) == Value::UNDEFINED => {
            s.type_error(&format!("Constructor {name} requires 'new'"))
        }
        0 if first.as_object().is_some() => s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, ABOVE, 3),
        0 => s.convert(Unary::Integer, A, 1),
        1 => s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, ABOVE, 2),
        2 => {
            let (length, above) = (s.number(A), above(s));
            let r = need!(zeros_under(s, element, length, above));
            Next::Return(Value::object(r))
        }
        // §23.2.5.1.2 InitializeTypedArrayFromTypedArray ( O, srcArray ).
        3 if typed(s.mem, first).is_some() => {
            let (from, length) = need!(validate(s, first));
            let above = above(s);
            let r = need!(zeros_under(s, element, f64::from(length), above));
            if from.element.is_big() != element.is_big() {
                return s.type_error(MIXED);
            }
            let into = Window::of(s.mem, r);
            copy(s, from, into, 0, length);
            Next::Return(Value::object(r))
        }
        // §23.2.5.1.3 InitializeTypedArrayFromArrayBuffer ( O, buffer, byteOffset, length ).
        3 if viewed_of(s.mem, first).is_some() => s.convert(Unary::Integer, B, 4),
        4 => {
            if s.number(B) < 0.0 {
                return s.range_error("Start offset is too large:");
            }
            if s.number(B) % f64::from(size) != 0.0 {
                return s.range_error(&format!(
                    "start offset of {name} should be a multiple of {size}"
                ));
            }
            s.maybe_integer(C, 5)
        }
        5 => {
            let buffer = s.object(A);
            let bytes = s.mem.get(Bytes::at(s.mem, buffer));
            if bytes.is_detached() {
                return s.type_error("Cannot perform Construct on a detached ArrayBuffer");
            }
            let resizable = Bytes::may_change(s.mem, buffer);
            let room = f64::from(Bytes::length_of(s.mem, buffer));
            let (offset, wanted) = (s.number(B), s.at(C).as_number());
            let outside = format!("Start offset {offset} is outside the bounds of the buffer");
            let length = match wanted {
                Some(wanted) => {
                    if wanted < 0.0 || offset + wanted * f64::from(size) > room {
                        return s.range_error(&format!("Invalid typed array length: {wanted}"));
                    }
                    Some(wanted as u32)
                }
                None if resizable => {
                    if offset > room {
                        return s.range_error(&outside);
                    }
                    None
                }
                None => {
                    if room % f64::from(size) != 0.0 {
                        return s.range_error(&format!(
                            "byte length of {name} should be a multiple of {size}"
                        ));
                    }
                    if offset > room {
                        return s.range_error(&outside);
                    }
                    Some((room - offset) as u32 / size)
                }
            };
            let window = Window {
                buffer,
                offset: offset as u32,
                length,
                element,
            };
            let above = above(s);
            let class = Class::TypedArray;
            let r = s
                .interpreter
                .object_of(s.mem, class, above, &window.cells());
            Next::Return(Value::object(r))
        }
        // §23.2.5.1.4 InitializeTypedArrayFromList and §23.2.5.1.5 InitializeTypedArrayFromArrayLike.
        3 => list(s, first, LIST, 6),
        6 => {
            let array = s.object(LIST);
            let length = s.interpreter.list_of(s.mem, array).len();
            let above = above(s);
            let r = need!(zeros_under(s, element, f64::from(length), above));
            s.set(OUT, Value::object(r));
            s.set(AT, Value::int(0));
            s.to(7)
        }
        7 => {
            let list = s.interpreter.list_of(s.mem, s.object(LIST));
            let r = s.object(OUT);
            let window = Window::of(s.mem, r);
            // Values that need no conversion are written without a turn for each.
            loop {
                let at = s.number(AT) as u32;
                let Some(v) = list.get(s.mem, at) else {
                    return Next::Return(s.at(OUT));
                };
                s.work.charge(1);
                if v.as_number().is_none() || element.is_big() {
                    s.set(NOW, v);
                    return s.convert(conversion(s.mem, r), NOW, 8);
                }
                window.write(s.mem, at, v);
                s.set_number(AT, f64::from(at) + 1.0);
                if s.work.is_done() {
                    return Next::More;
                }
            }
        }
        _ => {
            let (r, at) = (s.object(OUT), s.number(AT));
            set_element(
                s.interpreter.store,
                s.mem,
                r,
                Key::Index(at as u32),
                s.frame[NOW],
            );
            let list = s.interpreter.list_of(s.mem, s.object(LIST));
            let was = list.get(s.mem, at as u32).unwrap_or(Value::UNDEFINED);
            say_element(s.interpreter.store, s.mem, r, Key::Index(at as u32), was);
            s.set_number(AT, at + 1.0);
            s.to(7)
        }
    }
}

/// Makes an array of what an iterable or an array-like object has.
fn list(s: &mut Step<'_, '_>, of: Value, into: usize, then: i32) -> Next {
    let from = Value::object(s.interpreter.intrinsic(s.mem, ArrayFrom));
    let array = Value::object(s.interpreter.intrinsic(s.mem, ArrayConstructor));
    s.call(from, array, &[of], into, then)
}

/// Writes `count` elements of one array into another from the place `to` on.
fn copy(s: &mut Step<'_, '_>, from: Window, into: Window, to: u32, count: u32) {
    let size = into.element.size();
    s.work.charge(u64::from(count / 4));
    let (a, b) = (Bytes::at(s.mem, from.buffer), Bytes::at(s.mem, into.buffer));
    let same = from.element == into.element
        || matches!(from.element, Element::Uint8 | Element::Uint8Clamped)
            && matches!(into.element, Element::Uint8 | Element::Uint8Clamped);
    if same {
        let (at, to) = (from.offset, into.offset + to * size);
        return Bytes::copy(s.mem, a, at, b, to, count * size);
    }
    if a == b {
        // One may lie over the other.
        let values: Vec<Value> = (0..count).map(|i| from.read(s.mem, i)).collect();
        for (i, v) in values.into_iter().enumerate() {
            into.write(s.mem, to + i as u32, v);
        }
        return;
    }
    for i in 0..count {
        let v = from.read(s.mem, i);
        into.write(s.mem, to + i, v);
    }
}

/// §23.2.4.1 TypedArraySpeciesCreate ( exemplar, argumentList ), and with a third cell that is true §23.2.4.2
/// TypedArrayCreateFromCtor ( constructor, argumentList ) of the first: the arguments are a `Row`, and the fourth cell is the
/// machine of the method.
///
/// Where the species takes values of the other type, step 3 throws. Chrome 159 throws only when a value is written, so an empty
/// result and that of `subarray` stand.
pub fn species(s: &mut Step<'_, '_>) -> Next {
    use crate::machine::{A, B, C, D, OWN};
    const NOW: usize = OWN;
    match s.stage() {
        0 if s.at(C) == Value::TRUE => s.give(NOW, s.frame[A], 1),
        0 => {
            let element = Window::of(s.mem, s.object(A)).element;
            let default = s.interpreter.intrinsic(s.mem, intrinsics(element).0);
            let given = [s.at(A), Value::object(default)];
            s.run(Machine::Species, given, NOW, 1)
        }
        1 => {
            let given = Args::of_row(s.mem, s.at(B));
            s.construct_with(s.at(NOW), given, NOW, 2)
        }
        _ => {
            let made = s.at(NOW);
            let (_, length) = need!(validate_for(s, made, s.frame[D]));
            let given = *s.mem.get(s.row(B)).cells;
            let wanted = given.get(s.mem, 0).and_then(Value::as_number);
            if let Some(wanted) = wanted.filter(|_| given.len() == 1)
                && f64::from(length) < wanted
            {
                return s.type_error(
                    "Derived TypedArray constructor created an array which was too small",
                );
            }
            Next::Return(made)
        }
    }
}

fn create(
    s: &mut Step<'_, '_>,
    of: Value,
    given: &[Value],
    from: bool,
    into: usize,
    then: i32,
) -> Next {
    let given = List::default().extend(s.mem, given.iter().copied());
    let given = Row::value(Row::of(s.mem, given));
    let machine = s.frame[crate::machine::cell::MACHINE as usize];
    let operands = [of, given, Value::boolean(from), machine];
    s.run(Machine::TypedSpecies, operands, into, then)
}

/// §23.2.2.1 %TypedArray%.from ( source [ , mapper [ , thisArg ] ] ).
fn from(s: &mut Step<'_, '_>) -> Next {
    const LIST: usize = OWN;
    const OUT: usize = OWN + 1;
    const AT: usize = OWN + 2;
    const NOW: usize = OWN + 3;
    match s.stage() {
        0 => {
            if !is_constructor(s.interpreter, s.mem, s.at(THIS)) {
                let v = s.show(s.at(THIS));
                return s.type_error(&format!("{v} is not a constructor"));
            }
            let mapper = s.at(B);
            if mapper != Value::UNDEFINED && !operate::is_callable(s.mem, mapper) {
                return s.uncallable(mapper);
            }
            let source = s.at(A);
            let key = Key::Name(Name::ITERATOR);
            let is_listed = source.as_object().is_some_and(|r| {
                matches!(
                    s.interpreter.get(s.mem, r, key),
                    Got::Absent | Got::Value(Value::UNDEFINED | Value::NULL)
                )
            });
            match is_listed {
                // Steps 7 to 13: what is there is read one by one, once the result is made.
                true => s.get_name(source, Name::LENGTH, LIST, 4),
                false => list(s, source, LIST, 1),
            }
        }
        4 => s.convert(Unary::Length, LIST, 5),
        5 => {
            s.set(AT, Value::int(0));
            create(s, s.frame[THIS], &[s.frame[LIST]], true, OUT, 6)
        }
        6 if s.number(AT) >= s.number(LIST) => Next::Return(s.at(OUT)),
        6 => s.element(s.frame[A], s.number(AT), NOW, 7),
        7 if s.at(NOW) == Value::HOLE => s.give(NOW, Value::UNDEFINED, 7),
        7 if s.at(B) == Value::UNDEFINED => s.to(8),
        7 => s.call(s.at(B), s.at(C), &[s.frame[NOW], s.frame[AT]], NOW, 8),
        8 => {
            let at = s.number(AT);
            s.set_number(AT, at + 1.0);
            s.put(s.object(OUT), Key::Index(at as u32), s.at(NOW), 6)
        }
        1 => {
            let count = s.interpreter.list_of(s.mem, s.object(LIST)).len();
            s.set(AT, Value::int(0));
            create(
                s,
                s.frame[THIS],
                &[Value::number(f64::from(count))],
                true,
                OUT,
                2,
            )
        }
        2 => {
            let list = s.interpreter.list_of(s.mem, s.object(LIST));
            let at = s.at(AT);
            let Some(v) = list.get(s.mem, s.number(AT) as u32) else {
                return Next::Return(s.at(OUT));
            };
            if s.at(B) == Value::UNDEFINED {
                return s.give(NOW, v, 3);
            }
            s.call(s.at(B), s.at(C), &[v, at], NOW, 3)
        }
        _ => {
            let at = s.number(AT);
            s.set_number(AT, at + 1.0);
            s.put(s.object(OUT), Key::Index(at as u32), s.at(NOW), 2)
        }
    }
}

/// §23.2.2.2 %TypedArray%.of ( ...items ).
fn of(s: &mut Step<'_, '_>) -> Next {
    const OUT: usize = OWN;
    const AT: usize = OWN + 1;
    match s.stage() {
        0 => {
            if !is_constructor(s.interpreter, s.mem, s.at(THIS)) {
                let v = s.show(s.at(THIS));
                return s.type_error(&format!("{v} is not a constructor"));
            }
            s.set(AT, Value::int(0));
            let count = Value::number(s.count() as f64);
            create(s, s.frame[THIS], &[count], true, OUT, 1)
        }
        _ => {
            let at = s.number(AT) as usize;
            if at >= s.count() {
                return Next::Return(s.at(OUT));
            }
            s.set_number(AT, at as f64 + 1.0);
            let v = s.argument(at);
            s.put(s.object(OUT), Key::Index(at as u32), v, 1)
        }
    }
}

/// §23.2.3.6 %TypedArray%.prototype.copyWithin ( target, start [ , end ] ).
fn copy_within(s: &mut Step<'_, '_>) -> Next {
    let (window, length) = need!(validate(s, s.frame[THIS]));
    match s.stage() {
        0 => {
            // The length from before the conversions is what the places are counted by.
            let length = Value::number(f64::from(length));
            s.set(NEW_TARGET, length);
            s.convert(Unary::Integer, A, 1)
        }
        1 => s.convert(Unary::Integer, B, 2),
        2 => s.maybe_integer(C, 3),
        _ => {
            let old = s.number(NEW_TARGET);
            let (to, from) = (s.relative(A, old, 0.0), s.relative(B, old, 0.0));
            let end = s.relative(C, old, old);
            let mut count = (end - from).min(old - to);
            let length = f64::from(length);
            count = count.min(length - from).min(length - to);
            if count > 0.0 {
                let (size, bytes) = (window.element.size(), Bytes::at(s.mem, window.buffer));
                let at = |i: f64| window.offset + i as u32 * size;
                let count = count as u32 * size;
                s.work.charge(1 + u64::from(count / 8));
                Bytes::copy(s.mem, bytes, at(from), bytes, at(to), count);
            }
            Next::Return(s.at(THIS))
        }
    }
}

/// §23.2.3.9 %TypedArray%.prototype.fill ( value [ , start [ , end ] ] ).
fn fill(s: &mut Step<'_, '_>) -> Next {
    let (window, length) = need!(validate(s, s.frame[THIS]));
    match s.stage() {
        0 => {
            let length = Value::number(f64::from(length));
            s.set(NEW_TARGET, length);
            s.convert(conversion(s.mem, s.object(THIS)), A, 1)
        }
        1 => s.convert(Unary::Integer, B, 2),
        2 => s.maybe_integer(C, 3),
        _ => {
            let old = s.number(NEW_TARGET);
            let from = s.relative(B, old, 0.0);
            let to = s.relative(C, old, old).min(f64::from(length));
            s.work.charge((to - from).max(0.0) as u64 / 4);
            for i in from as u32..to as u32 {
                window.write(s.mem, i, s.frame[A]);
            }
            Next::Return(s.at(THIS))
        }
    }
}

/// §23.2.3.10 %TypedArray%.prototype.filter ( callback [ , thisArg ] ) and §23.2.3.22 map.
fn collect(s: &mut Step<'_, '_>, filters: bool) -> Next {
    const LENGTH: usize = OWN;
    const AT: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    const ANSWER: usize = OWN + 3;
    /// The new array, or a `Row` of what is kept.
    const OUT: usize = OWN + 4;
    match s.stage() {
        0 => {
            let (_, length) = need!(validate(s, s.frame[THIS]));
            need!(s.callable(s.frame[A]));
            s.set_number(LENGTH, f64::from(length));
            s.set(AT, Value::int(0));
            if filters {
                let kept = Row::of(s.mem, List::default());
                return s.give(OUT, Row::value(kept), 1);
            }
            create(s, s.frame[THIS], &[s.frame[LENGTH]], false, OUT, 1)
        }
        1 => {
            let at = s.number(AT);
            if at >= s.number(LENGTH) {
                return s.to(3);
            }
            let r = s.object(THIS);
            let v = element(s.interpreter.store, s.mem, r, at).unwrap_or(Value::UNDEFINED);
            s.set(NOW, v);
            s.work.charge(1);
            let given = [v, s.at(AT), s.at(THIS)];
            s.call(s.at(A), s.at(B), &given, ANSWER, 2)
        }
        2 => {
            let (at, answer) = (s.number(AT), s.at(ANSWER));
            if !filters {
                s.set_number(AT, at + 1.0);
                return s.put(s.object(OUT), Key::Index(at as u32), answer, 1);
            }
            let yes = need!(s.truth(answer));
            s.set_number(AT, at + 1.0);
            if yes {
                let (kept, v) = (s.row(OUT), s.at(NOW));
                Row::push(s.mem, kept, v);
            }
            s.to(1)
        }
        3 if filters => {
            let count = s.mem.get(s.row(OUT)).cells.len();
            let count = Value::number(f64::from(count));
            create(s, s.frame[THIS], &[count], false, ANSWER, 4)
        }
        3 => Next::Return(s.at(OUT)),
        _ => {
            let kept = *s.mem.get(s.row(OUT)).cells;
            let made = s.object(ANSWER);
            s.work.charge(u64::from(kept.len()));
            let how = conversion(s.mem, made);
            for i in 0..kept.len() {
                let v = kept.get(s.mem, i).expect("inside the list");
                let v = match at_once(s.interpreter.store, s.mem, how, v) {
                    Ok(v) => v,
                    Err(fault) => return s.fault(fault),
                };
                set_element(s.interpreter.store, s.mem, made, Key::Index(i), v);
            }
            Next::Return(s.at(ANSWER))
        }
    }
}

/// §23.2.3.26 %TypedArray%.prototype.set ( source [ , offset ] ).
fn set(s: &mut Step<'_, '_>) -> Next {
    const LENGTH: usize = OWN;
    const AT: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    /// How many elements it had at first.
    const ROOM: usize = OWN + 3;
    /// The value before it was a number.
    const WAS: usize = OWN + 4;
    const OUTSIDE: &str = "offset is out of bounds";
    let Some(r) = typed(s.mem, s.frame[THIS]) else {
        return s.type_error("this is not a typed array.");
    };
    match s.stage() {
        0 => s.convert(Unary::Integer, B, 1),
        1 if s.number(B) < 0.0 => s.range_error(OUTSIDE),
        // §23.2.3.26.1 SetTypedArrayFromTypedArray ( target, targetOffset, source ).
        1 if typed(s.mem, s.frame[A]).is_some() => {
            let (into, room) = need!(validate(s, s.frame[THIS]));
            let (from, length) = need!(validate(s, s.frame[A]));
            if from.element.is_big() != into.element.is_big() {
                return s.type_error(MIXED);
            }
            if s.number(B) + f64::from(length) > f64::from(room) {
                return s.range_error(OUTSIDE);
            }
            copy(s, from, into, s.number(B) as u32, length);
            Next::Return(Value::UNDEFINED)
        }
        // §23.2.3.26.2 SetTypedArrayFromArrayLike ( target, targetOffset, source ).
        1 => {
            let (_, room) = need!(validate(s, s.frame[THIS]));
            s.set_number(ROOM, f64::from(room));
            let from = need!(s.to_object(s.frame[A]));
            s.set(A, Value::object(from));
            s.get_name(s.at(A), Name::LENGTH, LENGTH, 2)
        }
        2 => s.convert(Unary::Length, LENGTH, 3),
        3 => {
            if s.number(B) + s.number(LENGTH) > s.number(ROOM) {
                return s.range_error(OUTSIDE);
            }
            s.set(AT, Value::int(0));
            s.to(4)
        }
        4 => {
            if s.number(AT) >= s.number(LENGTH) {
                return Next::Return(Value::UNDEFINED);
            }
            let key = s.key_at(s.number(AT));
            s.work.charge(1);
            s.get(s.at(A), key, NOW, 5)
        }
        5 => {
            let v = s.at(NOW);
            s.set(WAS, v);
            s.convert(conversion(s.mem, r), NOW, 6)
        }
        _ => {
            let at = s.number(AT);
            s.set_number(AT, at + 1.0);
            let key = Key::Index((s.number(B) + at) as u32);
            set_element(s.interpreter.store, s.mem, r, key, s.frame[NOW]);
            say_element(s.interpreter.store, s.mem, r, key, s.at(WAS));
            s.to(4)
        }
    }
}

/// §23.2.3.27 %TypedArray%.prototype.slice ( start, end ).
fn slice(s: &mut Step<'_, '_>) -> Next {
    const LENGTH: usize = OWN;
    const FROM: usize = OWN + 1;
    const COUNT: usize = OWN + 2;
    const OUT: usize = OWN + 3;
    match s.stage() {
        0 => {
            let (_, length) = need!(validate(s, s.frame[THIS]));
            s.set_number(LENGTH, f64::from(length));
            s.convert(Unary::Integer, A, 1)
        }
        1 => s.maybe_integer(B, 2),
        2 => {
            let length = s.number(LENGTH);
            let from = s.relative(A, length, 0.0);
            let to = s.relative(B, length, length);
            s.set_number(FROM, from);
            s.set_number(COUNT, (to - from).max(0.0));
            create(s, s.frame[THIS], &[s.frame[COUNT]], false, OUT, 3)
        }
        _ => {
            if s.number(COUNT) == 0.0 {
                return Next::Return(s.at(OUT));
            }
            let (mut window, length) = need!(validate(s, s.frame[THIS]));
            let from = s.number(FROM);
            let count = s.number(COUNT).min(f64::from(length) - from);
            if count > 0.0 {
                let into = Window::of(s.mem, s.object(OUT));
                if window.element.is_big() != into.element.is_big() {
                    return s.type_error(MIXED);
                }
                let count = (count as u32).min(into.now(s.mem).unwrap_or(0));
                window.offset += from as u32 * window.element.size();
                if window.element == into.element {
                    // Byte by byte from the first on, as the standard's loop does where both share a buffer.
                    let bytes = [window.buffer, into.buffer].map(|r| Bytes::at(s.mem, r));
                    let count = count * into.element.size();
                    s.work.charge(u64::from(count / 8));
                    if bytes[0] == bytes[1] {
                        for i in 0..count {
                            let bits = Bytes::read(s.mem, bytes[0], window.offset + i, 1);
                            Bytes::write(s.mem, bytes[1], into.offset + i, 1, bits);
                        }
                    } else {
                        Bytes::copy(s.mem, bytes[0], window.offset, bytes[1], into.offset, count);
                    }
                } else {
                    s.work.charge(u64::from(count));
                    for i in 0..count {
                        let v = window.read(s.mem, i);
                        into.write(s.mem, i, v);
                    }
                }
            }
            Next::Return(s.at(OUT))
        }
    }
}

/// §23.2.3.30 %TypedArray%.prototype.subarray ( start, end ).
fn subarray(s: &mut Step<'_, '_>) -> Next {
    const LENGTH: usize = OWN;
    const OUT: usize = OWN + 1;
    let Some(r) = typed(s.mem, s.frame[THIS]) else {
        let v = s.show(s.at(THIS));
        return s.type_error(&format!(
            "Method %TypedArray%.prototype.subarray called on incompatible receiver {v}"
        ));
    };
    let window = Window::of(s.mem, r);
    match s.stage() {
        0 => {
            let length = window.now(s.mem).unwrap_or(0);
            s.set_number(LENGTH, f64::from(length));
            s.convert(Unary::Integer, A, 1)
        }
        1 => s.maybe_integer(B, 2),
        2 => {
            let length = s.number(LENGTH);
            let from = s.relative(A, length, 0.0);
            let offset = f64::from(window.offset) + from * f64::from(window.element.size());
            let (buffer, offset) = (Value::object(window.buffer), Value::number(offset));
            if window.length.is_none() && s.at(B) == Value::UNDEFINED {
                return create(s, s.frame[THIS], &[buffer, offset], false, OUT, 3);
            }
            let to = s.relative(B, length, length);
            let count = Value::number((to - from).max(0.0));
            create(s, s.frame[THIS], &[buffer, offset, count], false, OUT, 3)
        }
        _ => Next::Return(s.at(OUT)),
    }
}

/// §23.2.4.7 CompareTypedArrayElements ( x, y, comparator ) without a function: -0 before 0 and NaN last.
fn order(mem: &Mem, a: Value, b: Value) -> Ordering {
    match (a.as_number(), b.as_number()) {
        (Some(a), Some(b)) => match (a.is_nan(), b.is_nan()) {
            (false, false) => a.total_cmp(&b),
            (a, b) => a.cmp(&b),
        },
        _ => {
            let big =
                |v: Value| v.as_handle::<{ crate::object::tag::BIGINT }, crate::bigint::BigInt>();
            let (a, b) = (big(a), big(b));
            crate::bigint::order(mem, a.expect("a BigInt"), b.expect("a BigInt"))
        }
    }
}

/// §23.2.3.29 %TypedArray%.prototype.sort ( comparator ) and §23.2.3.33 toSorted.
fn sort(s: &mut Step<'_, '_>, copies: bool) -> Next {
    const VALUES: usize = OWN;
    const OUT: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    let compare = s.at(A);
    match s.stage() {
        0 => {
            if compare != Value::UNDEFINED && !operate::is_callable(s.mem, compare) {
                let v = s.show(compare);
                return s.type_error(&format!(
                    "The comparison function must be either a function or undefined: {v}"
                ));
            }
            let (window, length) = need!(validate(s, s.frame[THIS]));
            let out = if copies {
                let r = need!(zeros(s, window.element, f64::from(length)));
                Value::object(r)
            } else {
                s.at(THIS)
            };
            s.set(OUT, out);
            let mut values: Vec<Value> = (0..length).map(|i| window.read(s.mem, i)).collect();
            s.work
                .charge(u64::from(length) * u64::from(length.max(2).ilog2()) / 2);
            if compare == Value::UNDEFINED {
                // Residual: they are sorted in one step. The diff that lets the engine's own order into the machine that sorts
                // rests between; until then an array of millions takes one step.
                values.sort_by(|a, b| order(s.mem, *a, *b));
            }
            let values = List::with_room(s.mem, length).extend(s.mem, values);
            let values = Row::value(Row::of(s.mem, values));
            s.set(VALUES, values);
            if compare == Value::UNDEFINED {
                return s.to(1);
            }
            s.run(Machine::Sort, [values, compare], NOW, 1)
        }
        _ => {
            let values = *s.mem.get(s.row(VALUES)).cells;
            let window = Window::of(s.mem, s.object(OUT));
            let length = window.now(s.mem).unwrap_or(0).min(values.len());
            s.work.charge(u64::from(length));
            for i in 0..length {
                let v = values.get(s.mem, i).expect("inside the list");
                window.write(s.mem, i, v);
            }
            Next::Return(s.at(OUT))
        }
    }
}

/// §23.2.3.32 %TypedArray%.prototype.toReversed ( ).
fn to_reversed(s: &mut Step<'_, '_>) -> Next {
    let (window, length) = need!(validate(s, s.frame[THIS]));
    let r = need!(zeros(s, window.element, f64::from(length)));
    let into = Window::of(s.mem, r);
    s.work.charge(u64::from(length));
    for i in 0..length {
        let v = window.read(s.mem, i);
        into.write(s.mem, length - 1 - i, v);
    }
    Next::Return(Value::object(r))
}

/// §23.2.3.36 %TypedArray%.prototype.with ( index, value ).
fn with(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            let (_, length) = need!(validate(s, s.frame[THIS]));
            s.set(CALLEE, Value::number(f64::from(length)));
            s.convert(Unary::Integer, A, 1)
        }
        1 => {
            let at = s.number(A);
            let at = if at < 0.0 { s.number(CALLEE) + at } else { at };
            s.set_number(A, at);
            s.convert(conversion(s.mem, s.object(THIS)), B, 2)
        }
        _ => {
            let at = s.number(A);
            let Some((window, at)) = place(s.mem, s.object(THIS), at) else {
                return s.range_error("Invalid typed array index");
            };
            let length = s.number(CALLEE) as u32;
            let r = need!(zeros(s, window.element, f64::from(length)));
            let into = Window::of(s.mem, r);
            let now = window.now(s.mem).unwrap_or(0).min(length);
            copy(s, window, into, 0, now);
            if at < length {
                into.write(s.mem, at, s.frame[B]);
            }
            Next::Return(Value::object(r))
        }
    }
}
