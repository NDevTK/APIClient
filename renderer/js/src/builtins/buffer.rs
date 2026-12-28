//! ECMAScript §25.1 ArrayBuffer Objects, §25.2 SharedArrayBuffer Objects and §25.3 DataView Objects.

use crate::builtins::{Call, ConstantOf, Native, Role, Stop, now, steps, tag};
use crate::bytes::{Bytes, Element, MOST, Window};
use crate::convert::{Unary, integer};
use crate::interpret::Interpreter;
use crate::machine::native::{A, B, C, NEW_TARGET, OWN, THIS};
use crate::machine::{Machine, Next, Step};
use crate::need;
use crate::object::{Class, Object, ObjectValue, tag as tags};
use crate::realm::Intrinsic::*;
use crate::store::Name;
use renderer_heap::{Mem, Ref, Value};

pub const NATIVES: &[Native] = &[
    steps(Global, "ArrayBuffer", 1, 3, |s| construct(s, false))
        .constructor(BufferConstructor, BufferPrototype),
    steps(Global, "SharedArrayBuffer", 1, 3, |s| construct(s, true))
        .constructor(SharedBufferConstructor, SharedBufferPrototype),
    now(
        SharedBufferConstructor,
        "@@species",
        0,
        |call| Ok(call.this),
    )
    .getter(),
    now(SharedBufferPrototype, "byteLength", 0, |call| {
        let r = shared_of(call, "byteLength")?;
        Ok(number(Bytes::length_of(call.mem, r)))
    })
    .getter(),
    steps(SharedBufferPrototype, "slice", 2, 4, |s| slice(s, true)),
    now(SharedBufferPrototype, "maxByteLength", 0, |call| {
        let r = shared_of(call, "maxByteLength")?;
        let bytes = call.mem.get(Bytes::at(call.mem, r));
        Ok(number(match Bytes::may_change(call.mem, r) {
            true => bytes.most,
            false => Bytes::length_of(call.mem, r),
        }))
    })
    .getter(),
    now(SharedBufferPrototype, "growable", 0, |call| {
        let r = shared_of(call, "growable")?;
        let is = Bytes::may_change(call.mem, r);
        Ok(Value::boolean(is))
    })
    .getter(),
    steps(SharedBufferPrototype, "grow", 1, 0, grow),
    now(BufferConstructor, "isView", 1, |call| {
        let r = call.argument(0).as_object();
        let is = r.is_some_and(|r| {
            let object = call.mem.get(r);
            object.is(Class::TypedArray) || object.is(Class::DataView)
        });
        Ok(Value::boolean(is))
    }),
    now(BufferConstructor, "@@species", 0, |call| Ok(call.this)).getter(),
    now(BufferPrototype, "byteLength", 0, |call| {
        let bytes = bytes_of(call, "get ArrayBuffer.prototype.byteLength")?;
        Ok(number(call.mem.get(bytes).length()))
    })
    .getter(),
    now(BufferPrototype, "maxByteLength", 0, |call| {
        let bytes = bytes_of(call, "get ArrayBuffer.prototype.maxByteLength")?;
        Ok(number(call.mem.get(bytes).most))
    })
    .getter(),
    now(BufferPrototype, "resizable", 0, |call| {
        let bytes = bytes_of(call, "get ArrayBuffer.prototype.resizable")?;
        Ok(Value::boolean(call.mem.get(bytes).is_resizable()))
    })
    .getter(),
    now(BufferPrototype, "detached", 0, |call| {
        let bytes = bytes_of(call, "get ArrayBuffer.prototype.detached")?;
        Ok(Value::boolean(call.mem.get(bytes).is_detached()))
    })
    .getter(),
    steps(BufferPrototype, "slice", 2, 4, |s| slice(s, false)),
    steps(BufferPrototype, "resize", 1, 0, resize),
    steps(BufferPrototype, "transfer", 0, 0, |s| transfer(s, true)),
    steps(BufferPrototype, "transferToFixedLength", 0, 0, |s| {
        transfer(s, false)
    }),
    steps(Global, "DataView", 1, 1, construct_view)
        .constructor(DataViewConstructor, DataViewPrototype),
    now(DataViewPrototype, "buffer", 0, |call| {
        Ok(Value::object(view_of(call, "buffer")?.buffer))
    })
    .getter(),
    now(DataViewPrototype, "byteLength", 0, |call| {
        let view = view_of(call, "byteLength")?;
        match view.now(call.mem) {
            Some(length) => Ok(number(length)),
            None => Err(gone(call, "byteLength")),
        }
    })
    .getter(),
    now(DataViewPrototype, "byteOffset", 0, |call| {
        let view = view_of(call, "byteOffset")?;
        match view.now(call.mem) {
            Some(_) => Ok(number(view.offset)),
            None => Err(gone(call, "byteOffset")),
        }
    })
    .getter(),
    reads("getInt8", |s| read(s, Element::Int8)),
    writes("setInt8", |s| write(s, Element::Int8)),
    reads("getUint8", |s| read(s, Element::Uint8)),
    writes("setUint8", |s| write(s, Element::Uint8)),
    reads("getInt16", |s| read(s, Element::Int16)),
    writes("setInt16", |s| write(s, Element::Int16)),
    reads("getUint16", |s| read(s, Element::Uint16)),
    writes("setUint16", |s| write(s, Element::Uint16)),
    reads("getInt32", |s| read(s, Element::Int32)),
    writes("setInt32", |s| write(s, Element::Int32)),
    reads("getUint32", |s| read(s, Element::Uint32)),
    writes("setUint32", |s| write(s, Element::Uint32)),
    reads("getFloat16", |s| read(s, Element::Float16)),
    writes("setFloat16", |s| write(s, Element::Float16)),
    reads("getFloat32", |s| read(s, Element::Float32)),
    writes("setFloat32", |s| write(s, Element::Float32)),
    reads("getFloat64", |s| read(s, Element::Float64)),
    writes("setFloat64", |s| write(s, Element::Float64)),
    reads("getBigInt64", |s| read(s, Element::BigInt64)),
    writes("setBigInt64", |s| write(s, Element::BigInt64)),
    reads("getBigUint64", |s| read(s, Element::BigUint64)),
    writes("setBigUint64", |s| write(s, Element::BigUint64)),
];

pub const CONSTANTS: &[ConstantOf] = &[
    tag(BufferPrototype, "ArrayBuffer"),
    tag(SharedBufferPrototype, "SharedArrayBuffer"),
    tag(DataViewPrototype, "DataView"),
];

const fn reads(name: &'static str, run: fn(&mut Step<'_, '_>) -> Next) -> Native {
    steps(DataViewPrototype, name, 1, 0, run).role(Role::Method)
}

const fn writes(name: &'static str, run: fn(&mut Step<'_, '_>) -> Next) -> Native {
    steps(DataViewPrototype, name, 2, 0, run).role(Role::Method)
}

fn number(v: u32) -> Value {
    Value::number(f64::from(v))
}

pub fn buffer_of(mem: &Mem, v: Value) -> Option<Ref<Object>> {
    v.as_object().filter(|r| mem.get(*r).is(Class::Buffer))
}

/// One that a view may be over: such a buffer, or one that agents share.
pub fn viewed_of(mem: &Mem, v: Value) -> Option<Ref<Object>> {
    let is_one =
        |r: &Ref<Object>| matches!(mem.get(*r).class(), Class::Buffer | Class::SharedBuffer);
    v.as_object().filter(is_one)
}

fn shared_of(call: &mut Call<'_, '_>, name: &str) -> Result<Ref<Object>, Stop> {
    let r = call.this.as_object();
    let r = r.filter(|r| call.mem.get(*r).is(Class::SharedBuffer));
    r.ok_or_else(|| {
        let v = call.interpreter.show(call.mem, call.this);
        call.type_error(&format!(
            "Method get SharedArrayBuffer.prototype.{name} called on incompatible receiver {v}"
        ))
    })
}

fn bytes_of(call: &mut Call<'_, '_>, name: &str) -> Result<Ref<Bytes>, Stop> {
    let Some(r) = buffer_of(call.mem, call.this) else {
        let v = call.interpreter.show(call.mem, call.this);
        let text = format!("Method {name} called on incompatible receiver {v}");
        return Err(call.type_error(&text));
    };
    Ok(Bytes::at(call.mem, r))
}

impl Interpreter<'_> {
    pub fn buffer_under(
        &self,
        mem: &mut Mem,
        bytes: Ref<Bytes>,
        above: Ref<Object>,
    ) -> Ref<Object> {
        let own = [Value::handle::<{ tags::STATE }, _>(bytes)];
        self.object_of(mem, Class::Buffer, above, &own)
    }

    /// One over bytes that agents share, with so many of them where its length is fixed.
    pub fn shared_buffer(
        &self,
        mem: &mut Mem,
        bytes: Ref<Bytes>,
        above: Ref<Object>,
    ) -> Ref<Object> {
        let of = mem.get(bytes);
        debug_assert!(of.is_shared(), "only such a buffer is over them");
        let fixed = (!of.is_resizable()).then(|| number(of.length()));
        let own = [
            Value::handle::<{ tags::STATE }, _>(bytes),
            fixed.unwrap_or(Value::HOLE),
        ];
        self.object_of(mem, Class::SharedBuffer, above, &own)
    }

    /// A new buffer of the realm's own class, all zeros: §25.1.3.1 AllocateArrayBuffer ( constructor, byteLength ).
    pub fn new_buffer(&self, mem: &mut Mem, length: u32) -> Ref<Object> {
        let bytes = Bytes::of(mem, length, None);
        let above = self.intrinsic(mem, BufferPrototype);
        self.buffer_under(mem, bytes, above)
    }
}

/// §25.1.4.1 ArrayBuffer ( length [ , options ] ) and §25.2.3.1 SharedArrayBuffer ( length [ , options ] ).
fn construct(s: &mut Step<'_, '_>, is_shared: bool) -> Next {
    const NOW: usize = OWN;
    const MOST_LENGTH: usize = OWN + 1;
    match s.stage() {
        0 if s.at(NEW_TARGET) == Value::UNDEFINED => {
            let name = if is_shared {
                "SharedArrayBuffer"
            } else {
                "ArrayBuffer"
            };
            s.type_error(&format!("Constructor {name} requires 'new'"))
        }
        0 => {
            s.set(MOST_LENGTH, Value::UNDEFINED);
            s.convert(Unary::Integer, A, 1)
        }
        1 if s.at(B).as_object().is_some() => {
            let v = s.at(B);
            s.get_name(v, Name::MAX_BYTE_LENGTH, MOST_LENGTH, 2)
        }
        1 | 2 if s.at(MOST_LENGTH) == Value::UNDEFINED => s.to(3),
        1 | 2 => s.convert(Unary::Integer, MOST_LENGTH, 3),
        3 => {
            // §7.1.22 ToIndex, with Chrome's words.
            if !(0.0..=MOST_INDEX).contains(&s.number(A)) {
                return s.range_error("Invalid array buffer length");
            }
            let most = s.at(MOST_LENGTH).as_number();
            if most.is_some_and(|most| !(s.number(A)..=MOST_INDEX).contains(&most)) {
                return s.range_error("Invalid array buffer max length");
            }
            s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, NOW, 4)
        }
        _ => {
            let length = s.number(A);
            let most = s.at(MOST_LENGTH).as_number();
            if length > MOST || most.is_some_and(|most| most > MOST) {
                return s.range_error(match is_shared {
                    true => "Invalid array buffer length",
                    false => "Array buffer allocation failed",
                });
            }
            let above = s.class_above(NOW);
            s.work.charge(1 + (length / 64.0) as u64);
            let bytes = Bytes::of(s.mem, length as u32, most.map(|most| most as u32));
            if is_shared {
                Bytes::share(s.mem, bytes);
                let r = s.interpreter.shared_buffer(s.mem, bytes, above);
                return Next::Return(Value::object(r));
            }
            Next::Return(Value::object(
                s.interpreter.buffer_under(s.mem, bytes, above),
            ))
        }
    }
}

/// §7.1.22 ToIndex ( value ): the greatest one.
pub const MOST_INDEX: f64 = 9007199254740991.0;

/// The buffer that a method is called on, whose bytes are still its own.
fn receiver(s: &mut Step<'_, '_>, name: &str, class: Class) -> Result<Ref<Bytes>, Next> {
    let r = s.frame[THIS].as_object();
    let Some(r) = r.filter(|r| s.mem.get(*r).is(class)) else {
        let v = s.show(s.at(THIS));
        let text = format!("Method {name} called on incompatible receiver {v}");
        return Err(s.type_error(&text));
    };
    let bytes = Bytes::at(s.mem, r);
    if s.mem.get(bytes).is_detached() {
        let text = format!("Cannot perform {name} on a detached ArrayBuffer");
        return Err(s.type_error(&text));
    }
    Ok(bytes)
}

/// §25.1.6.7 ArrayBuffer.prototype.slice ( start, end ) and §25.2.5.6 SharedArrayBuffer.prototype.slice ( start, end ).
fn slice(s: &mut Step<'_, '_>, is_shared: bool) -> Next {
    let (of, constructor, class) = match is_shared {
        true => (
            "SharedArrayBuffer",
            SharedBufferConstructor,
            Class::SharedBuffer,
        ),
        false => ("ArrayBuffer", BufferConstructor, Class::Buffer),
    };
    let name = &format!("{of}.prototype.slice")[..];
    const LENGTH: usize = OWN;
    const FROM: usize = OWN + 1;
    const COUNT: usize = OWN + 2;
    const NOW: usize = OWN + 3;
    match s.stage() {
        0 => {
            crate::need!(receiver(s, name, class));
            let length = Bytes::length_of(s.mem, s.object(THIS));
            s.set(LENGTH, number(length));
            s.convert(Unary::Integer, A, 1)
        }
        1 => s.maybe_integer(B, 2),
        2 => {
            let length = s.number(LENGTH);
            let from = s.relative(A, length, 0.0);
            let to = s.relative(B, length, length);
            s.set_number(FROM, from);
            s.set_number(COUNT, (to - from).max(0.0));
            let default = Value::object(s.interpreter.intrinsic(s.mem, constructor));
            s.run(Machine::Species, [s.at(THIS), default], NOW, 3)
        }
        3 => s.construct(s.at(NOW), &[s.frame[COUNT]], NOW, 4),
        _ => {
            let made = s.at(NOW);
            let r = made.as_object().filter(|r| s.mem.get(*r).is(class));
            let Some(r) = r else {
                let v = s.show(made);
                return s.type_error(&format!(
                    "Method {name} called on incompatible receiver {v}"
                ));
            };
            let into = Bytes::at(s.mem, r);
            if s.mem.get(into).is_detached() {
                return s.type_error(&format!("Cannot perform {name} on a detached ArrayBuffer"));
            }
            let is_same = match is_shared {
                true => into == Bytes::at(s.mem, s.object(THIS)),
                false => made == s.at(THIS),
            };
            if is_same {
                return s.type_error(&format!(
                    "{of} subclass returned this from species constructor"
                ));
            }
            let count = s.number(COUNT);
            if f64::from(Bytes::length_of(s.mem, r)) < count {
                return s.type_error(&format!("Species constructor returned a too small {of}"));
            }
            // The constructor may have cut or detached the buffer.
            let bytes = crate::need!(receiver(s, name, class));
            let length = Bytes::length_of(s.mem, s.object(THIS));
            let (from, length) = (s.number(FROM), f64::from(length));
            if from < length {
                let count = count.min(length - from) as u32;
                s.work.charge(u64::from(count / 8));
                Bytes::copy(s.mem, bytes, from as u32, into, 0, count);
            }
            Next::Return(made)
        }
    }
}

/// §25.1.6.6 ArrayBuffer.prototype.resize ( newLength ).
fn resize(s: &mut Step<'_, '_>) -> Next {
    const NAME: &str = "ArrayBuffer.prototype.resize";
    let bytes = buffer_of(s.mem, s.frame[THIS]).map(|r| Bytes::at(s.mem, r));
    let Some(bytes) = bytes.filter(|bytes| s.mem.get(*bytes).is_resizable()) else {
        let v = s.show(s.at(THIS));
        return s.type_error(&format!(
            "Method {NAME} called on incompatible receiver {v}"
        ));
    };
    if s.stage() == 0 {
        return s.convert(Unary::Integer, A, 1);
    }
    if s.mem.get(bytes).is_detached() {
        return s.type_error(&format!("Cannot perform {NAME} on a detached ArrayBuffer"));
    }
    let length = s.number(A);
    if !(0.0..=f64::from(s.mem.get(bytes).most)).contains(&length) {
        return s.range_error(&format!("{NAME}: Invalid length parameter"));
    }
    if s.mem.get(bytes).is_memory() {
        // WebAssembly JavaScript Interface §5.3 HostResizeArrayBuffer: the memory grows by whole pages.
        let (old, new) = (s.mem.get(bytes).length(), length as u32);
        if new < old || !new.is_multiple_of(crate::wasm::PAGE) {
            return s.range_error(&format!("{NAME}: Invalid length parameter"));
        }
        Bytes::lengthen(s.mem, bytes, new);
        return Next::Return(Value::UNDEFINED);
    }
    s.work.charge(1 + (length / 64.0) as u64);
    Bytes::resize(s.mem, bytes, length as u32);
    Next::Return(Value::UNDEFINED)
}

/// §25.2.5.3 SharedArrayBuffer.prototype.grow ( newLength ).
fn grow(s: &mut Step<'_, '_>) -> Next {
    const NAME: &str = "SharedArrayBuffer.prototype.grow";
    let r = s.frame[THIS].as_object();
    let r = r.filter(|r| s.mem.get(*r).is(Class::SharedBuffer) && Bytes::may_change(s.mem, *r));
    let Some(bytes) = r.map(|r| Bytes::at(s.mem, r)) else {
        let v = s.show(s.at(THIS));
        return s.type_error(&format!(
            "Method {NAME} called on incompatible receiver {v}"
        ));
    };
    if s.stage() == 0 {
        return s.convert(Unary::Integer, A, 1);
    }
    let (new, of) = (s.number(A), s.mem.get(bytes));
    let is_whole = !of.is_memory() || new % f64::from(crate::wasm::PAGE) == 0.0;
    if !(f64::from(of.length())..=f64::from(of.most)).contains(&new) || !is_whole {
        return s.range_error(&format!("{NAME}: Invalid length parameter"));
    }
    s.work.charge(1 + (new / 64.0) as u64);
    match s.mem.get(bytes).is_memory() {
        true => Bytes::lengthen(s.mem, bytes, new as u32),
        false => Bytes::resize(s.mem, bytes, new as u32),
    }
    Next::Return(Value::UNDEFINED)
}

/// §25.1.6.9 ArrayBuffer.prototype.transfer ( [ newLength ] ) and §25.1.6.10 transferToFixedLength: §25.1.3.4
/// ArrayBufferCopyAndDetach ( arrayBuffer, newLength, preserveResizability ).
fn transfer(s: &mut Step<'_, '_>, keeps: bool) -> Next {
    let name = if keeps {
        "ArrayBuffer.prototype.transfer"
    } else {
        "ArrayBuffer.prototype.transferToFixedLength"
    };
    match s.stage() {
        0 if buffer_of(s.mem, s.frame[THIS]).is_none() => {
            let v = s.show(s.at(THIS));
            s.type_error(&format!(
                "Method {name} called on incompatible receiver {v}"
            ))
        }
        0 if s.at(A) == Value::UNDEFINED => s.to(1),
        0 => s.convert(Unary::Index, A, 1),
        _ => {
            let bytes = crate::need!(receiver(s, name, Class::Buffer));
            let old = s.mem.get(bytes);
            if old.is_memory() {
                return s.type_error("ArrayBuffer is not detachable and could not be cloned.");
            }
            let (length, most) = (old.length(), old.is_resizable().then_some(old.most));
            let most = most.filter(|_| keeps);
            let wanted = s.at(A).as_number().unwrap_or(f64::from(length));
            if wanted > f64::from(most.unwrap_or(MOST as u32)) {
                return s.range_error("Array buffer allocation failed");
            }
            let new = Bytes::of(s.mem, wanted as u32, most);
            let count = length.min(wanted as u32);
            s.work.charge(1 + u64::from(count / 8));
            Bytes::copy(s.mem, bytes, 0, new, 0, count);
            Bytes::detach(s.mem, bytes);
            let above = s.interpreter.intrinsic(s.mem, BufferPrototype);
            Next::Return(Value::object(s.interpreter.buffer_under(s.mem, new, above)))
        }
    }
}

/// §25.3.2.1 DataView ( buffer [ , byteOffset [ , byteLength ] ] ).
fn construct_view(s: &mut Step<'_, '_>) -> Next {
    const NOW: usize = OWN;
    const GONE: &str = "Cannot perform DataView constructor on a detached ArrayBuffer";
    match s.stage() {
        0 if s.at(NEW_TARGET) == Value::UNDEFINED => {
            return s.type_error("Constructor DataView requires 'new'");
        }
        0 if viewed_of(s.mem, s.frame[A]).is_none() => {
            return s.type_error("First argument to DataView constructor must be an ArrayBuffer");
        }
        0 => return s.convert(Unary::Integer, B, 1),
        _ => {}
    }
    let buffer = s.object(A);
    let bytes = Bytes::at(s.mem, buffer);
    let (length, resizable) = (
        f64::from(Bytes::length_of(s.mem, buffer)),
        Bytes::may_change(s.mem, buffer),
    );
    let offset = s.number(B);
    let outside = format!("Start offset {offset} is outside the bounds of the buffer");
    match s.stage() {
        1 => {
            if offset < 0.0 {
                return s.range_error(&outside);
            }
            if s.mem.get(bytes).is_detached() {
                return s.type_error(GONE);
            }
            if offset > length {
                return s.range_error(&outside);
            }
            s.maybe_integer(C, 2)
        }
        2 => {
            if let Some(wanted) = s.at(C).as_number()
                && (wanted < 0.0 || offset + wanted > length)
            {
                return s.range_error(&format!("Invalid DataView length {wanted}"));
            }
            s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, NOW, 3)
        }
        _ => {
            if s.mem.get(bytes).is_detached() {
                return s.type_error(GONE);
            }
            // The prototype's getter may have cut the buffer.
            let wanted = s.at(C).as_number();
            if offset > length {
                return s.range_error(&outside);
            }
            if let Some(wanted) = wanted
                && offset + wanted > length
            {
                return s.range_error(&format!("Invalid DataView length {wanted}"));
            }
            let fixed = wanted.unwrap_or(length - offset) as u32;
            let view = Window {
                buffer,
                offset: offset as u32,
                length: (!resizable || wanted.is_some()).then_some(fixed),
                element: Element::Uint8,
            };
            let above = s.class_above(NOW);
            let r = s
                .interpreter
                .object_of(s.mem, Class::DataView, above, &view.cells());
            Next::Return(Value::object(r))
        }
    }
}

fn view_of(call: &mut Call<'_, '_>, name: &str) -> Result<Window, Stop> {
    let r = call.this.as_object();
    let Some(r) = r.filter(|r| call.mem.get(*r).is(Class::DataView)) else {
        let v = call.interpreter.show(call.mem, call.this);
        let text =
            format!("Method get DataView.prototype.{name} called on incompatible receiver {v}");
        return Err(call.type_error(&text));
    };
    Ok(Window::of(call.mem, r))
}

fn gone(call: &mut Call<'_, '_>, name: &str) -> Stop {
    call.type_error(&format!(
        "Cannot perform DataView.prototype.{name} on a detached or out-of-bounds ArrayBuffer"
    ))
}

/// The view that a method reads or writes, its index converted, as far as the stage 1.
fn begin(s: &mut Step<'_, '_>, element: Element, verb: &str) -> Result<Window, Next> {
    let r = s.at(THIS).as_object();
    let name = element.name().trim_end_matches("Array").to_owned();
    let Some(r) = r.filter(|r| s.mem.get(*r).is(Class::DataView)) else {
        let v = s.show(s.at(THIS));
        return Err(s.type_error(&format!(
            "Method DataView.prototype.{verb}{name} called on incompatible receiver {v}"
        )));
    };
    if s.stage() == 0 {
        return Err(s.convert(Unary::Integer, A, 1));
    }
    if !(0.0..=MOST_INDEX).contains(&s.number(A)) {
        return Err(s.range_error(OUTSIDE));
    }
    Ok(Window::of(s.mem, r))
}

const OUTSIDE: &str = "Offset is outside the bounds of the DataView";

/// Where in the buffer the element lies: §25.3.1.5 GetViewValue ( view, requestIndex, isLittleEndian, type ), steps 6 to 12.
fn place(s: &mut Step<'_, '_>, view: Window, element: Element) -> Result<u32, Next> {
    let Some(length) = view.now(s.mem) else {
        let bytes = Bytes::at(s.mem, view.buffer);
        if s.mem.get(bytes).is_detached() {
            let text = "Cannot perform DataView method on a detached ArrayBuffer";
            return Err(s.type_error(text));
        }
        return Err(s.type_error("Invalid offset: the DataView is out of bounds"));
    };
    let at = integer(s.number(A));
    if at + f64::from(element.size()) > f64::from(length) {
        return Err(s.range_error(OUTSIDE));
    }
    Ok(view.offset + at as u32)
}

/// The bytes of an element in the other order.
fn turned(bits: u64, size: u32) -> u64 {
    bits.swap_bytes() >> (64 - size * 8)
}

fn read(s: &mut Step<'_, '_>, element: Element) -> Next {
    let view = crate::need!(begin(s, element, "get"));
    let little = need!(s.truth(s.at(B)));
    let at = crate::need!(place(s, view, element));
    let size = element.size();
    let bytes = Bytes::at(s.mem, view.buffer);
    let bits = Bytes::read(s.mem, bytes, at, size);
    let bits = if little { bits } else { turned(bits, size) };
    Next::Return(element.value(s.mem, bits))
}

/// §25.3.1.6 SetViewValue ( view, requestIndex, isLittleEndian, type, value ).
fn write(s: &mut Step<'_, '_>, element: Element) -> Next {
    let view = crate::need!(begin(s, element, "set"));
    if s.stage() == 1 {
        let how = if element.is_big() {
            Unary::BigInt
        } else {
            Unary::Number
        };
        return s.convert(how, B, 2);
    }
    let little = need!(s.truth(s.at(C)));
    let at = crate::need!(place(s, view, element));
    let size = element.size();
    let bits = element.bits(s.mem, s.frame[B]);
    let bits = if little { bits } else { turned(bits, size) };
    let bytes = Bytes::at(s.mem, view.buffer);
    Bytes::write(s.mem, bytes, at, size, bits);
    Next::Return(Value::UNDEFINED)
}
