//! WebAssembly §4.2.14 "Aggregate Instances": structures and arrays, and the instructions that make, read and write them and that ask what a
//! reference is of.

use super::Function;
use super::constant::segment;
use super::run::{Around, References, written};
use crate::interpret::Interpreter;
use crate::object::{Class, ObjectValue, Row, tag};
use renderer_heap::{List, Mem, Record, Ref, Value, record};
use renderer_wasm::{Heap, Op, Storage, Trap, Type, Types, What};

record! {
    /// Of a structure.
    pub struct Struct = 163 {
        /// 1 where the first cell names the `Row` of them all.
        is_far: u16,
        /// The number of its type in the store.
        pub of: u32,
        /// The object that a script has for it, or a hole.
        pub object: Value,
        /// Of each field the reference, or one for each 32 bits, the lowest first.
        cells: [Value],
    }
}

record! {
    /// Of an array.
    pub struct Array = 161 {
        gap: u16,
        /// The number of its type in the store.
        pub of: u32,
        pub length: u32,
        gap2: u32,
        /// The object that a script has for it, or a hole.
        pub object: Value,
        /// Its elements where they are references, and else their bytes, each element behind the one before.
        references: List<Value>,
        bytes: List<u64>,
    }
}

/// How many cells a structure has in its own record.
const NEAR: u16 = 128;
/// Bytes that the elements of an array take at most, as V8 has it.
const MOST_BYTES: u64 = 1 << 30;
/// How many elements or words an instruction goes over between two looks at the work.
const PIECE: u32 = 4096;

fn far(cells: &[Value]) -> Ref<Row> {
    Row::at(cells[0])
}

impl Struct {
    /// One whose fields have the defaults of their types.
    pub fn new(mem: &mut Mem, types: &Types, number: u32) -> Ref<Struct> {
        let count = types.count(number);
        let mut cells = vec![Value::int(0); count.into()];
        for (field, at) in types.fields(number) {
            if field.of.size().is_none() {
                cells[usize::from(at)] = Value::NULL;
            }
        }
        if count <= NEAR {
            let (r, new) = mem.make::<Struct>(count.into());
            (new.of, new.object) = (number, Value::HOLE);
            new.cells.copy_from_slice(&cells);
            return r;
        }
        let cells = List::default().extend(mem, cells);
        let row = Row::value(Row::of(mem, cells));
        let (r, new) = mem.make::<Struct>(1);
        (new.is_far, new.of, new.object) = (1, number, Value::HOLE);
        new.cells[0] = row;
        r
    }

    fn cell(mem: &Mem, r: Ref<Struct>, at: u16) -> Value {
        let of = mem.get(r);
        match of.is_far {
            0 => of.cells[usize::from(at)],
            _ => {
                let cells = &mem.get(far(&of.cells)).cells;
                cells.get(mem, at.into()).expect("a cell of the type's")
            }
        }
    }

    pub fn set(mem: &mut Mem, r: Ref<Struct>, at: u16, v: Value) {
        if mem.get(r).is_far == 0 {
            mem.edit(r).cells[usize::from(at)] = v;
            return;
        }
        let cells = *mem.get(far(&mem.get(r).cells)).cells;
        cells.set(mem, at.into(), v);
    }

    fn number(mem: &Mem, r: Ref<Struct>, at: u16) -> u32 {
        let v = Struct::cell(mem, r, at);
        v.as_int().expect("a cell of a number") as u32
    }

    fn word(mem: &Mem, r: Ref<Struct>, at: u16) -> u64 {
        let [low, high] = [at, at + 1].map(|at| Struct::number(mem, r, at));
        Op::both(low, high)
    }

    /// Writes a field that has so many of these bits.
    pub fn set_number(mem: &mut Mem, r: Ref<Struct>, of: Storage, at: u16, halves: [u64; 2]) {
        let bits = match of {
            Storage::I8 => [halves[0] & 0xFF, 0],
            Storage::I16 => [halves[0] & 0xFFFF, 0],
            Storage::Value(_) => halves,
        };
        for i in 0..of.cells() {
            let part = bits[usize::from(i / 2)] >> (u64::from(i % 2) * 32);
            Struct::set(mem, r, at + i, Value::int(part as i32));
        }
    }
}

impl Array {
    /// One of so many zeros, or of references that are still to come, or none where there are too many.
    pub fn new(mem: &mut Mem, of: Storage, number: u32, length: u32) -> Option<Ref<Array>> {
        let size = u64::from(of.size().unwrap_or(8));
        let all = size * u64::from(length);
        if all > MOST_BYTES {
            return None;
        }
        let bytes = match of.size() {
            Some(_) => List::of_defaults(mem, all.div_ceil(8) as u32),
            None => List::default(),
        };
        let (r, new) = mem.make::<Array>(0);
        (new.of, new.length, new.bytes) = (number, length, bytes);
        new.object = Value::HOLE;
        Some(r)
    }

    /// Has these references behind those that it has.
    pub fn add(mem: &mut Mem, r: Ref<Array>, values: impl IntoIterator<Item = Value>) {
        let references = std::mem::take(&mut mem.edit(r).references);
        let references = references.extend(mem, values);
        mem.edit(r).references = references;
    }

    pub fn number(mem: &Mem, r: Ref<Array>, size: u32, index: u32) -> u64 {
        let (bytes, at) = (*mem.get(r).bytes, u64::from(index) * u64::from(size));
        match size {
            1 => bytes.load::<1>(mem, at),
            2 => bytes.load::<2>(mem, at),
            4 => bytes.load::<4>(mem, at),
            _ => bytes.load::<8>(mem, at),
        }
    }

    pub fn set_number(mem: &mut Mem, r: Ref<Array>, size: u32, index: u32, halves: [u64; 2]) {
        let (bytes, at) = (*mem.get(r).bytes, u64::from(index) * u64::from(size));
        match size {
            1 => bytes.store::<1>(mem, at, halves[0]),
            2 => bytes.store::<2>(mem, at, halves[0]),
            4 => bytes.store::<4>(mem, at, halves[0]),
            _ => bytes.store::<8>(mem, at, halves[0]),
        }
        if size == 16 {
            bytes.store::<8>(mem, at + 8, halves[1]);
        }
    }
}

/// The array that a reference is to, if it is to one.
pub fn array(mem: &Mem, v: Value) -> Option<Ref<Array>> {
    match is(mem, v) {
        Is::Array(r) => Some(r),
        _ => None,
    }
}

/// What a value that is no script's names.
enum Is {
    Function(Ref<Function>),
    Struct(Ref<Struct>),
    Array(Ref<Array>),
    /// A number of 31 bits.
    Small,
    /// A value of a script's.
    Other,
}

fn is(mem: &Mem, v: Value) -> Is {
    let Some(r) = v.as_handle::<{ tag::STATE }, Struct>() else {
        return match small(v) {
            Some(_) => Is::Small,
            None => Is::Other,
        };
    };
    match mem.kind_of(r) {
        Struct::KIND => Is::Struct(r),
        Array::KIND => Is::Array(r.cast()),
        Function::KIND => Is::Function(r.cast()),
        _ => Is::Other,
    }
}

/// §2.3.4 "Heap Types", i31: an integer of 31 bits, which is here the number that a script has for it.
pub fn small(v: Value) -> Option<Value> {
    let n = v.as_number()?;
    let is = n == n.trunc() && n.to_bits() != (-0.0_f64).to_bits();
    let is = is && (-1_073_741_824.0..1_073_741_824.0).contains(&n);
    is.then(|| Value::int(n as i32))
}

/// §4.6.3 "Reference Instructions", ref.test: whether the reference, of a type of the same hierarchy, is of the type.
pub fn tests(mem: &Mem, types: &Types, v: Value, of: Type) -> bool {
    let Type::Ref(heap, null) = of else {
        unreachable!("a reference is asked for a type of references")
    };
    if v == Value::NULL {
        return null;
    }
    match (heap, is(mem, v)) {
        (Heap::Any | Heap::Extern | Heap::Func | Heap::Exn, _)
        | (Heap::Eq, Is::Small | Is::Struct(_) | Is::Array(_))
        | (Heap::I31, Is::Small)
        | (Heap::Struct, Is::Struct(_))
        | (Heap::Array, Is::Array(_)) => true,
        (Heap::Of(number), Is::Function(r)) => types.is(mem.get(r).signature, number),
        (Heap::Of(number), Is::Struct(r)) => types.is(mem.get(r).of, number),
        (Heap::Of(number), Is::Array(r)) => types.is(mem.get(r).of, number),
        _ => false,
    }
}

/// What a script has for the reference: WebAssembly JavaScript Interface §5.6 ToJSValue.
///
/// Residual. Not covered: a write to a property of the object, which V8 refuses with a TypeError in code that is not strict too. The next diff
/// builds: the internal methods of §5.10 "WebAssembly GC objects" as a class of `Exotic`. Absence shows as: such a write that does nothing.
pub fn shown(interpreter: &mut Interpreter<'_>, mem: &mut Mem, v: Value) -> Value {
    let there = match is(mem, v) {
        Is::Function(r) => return interpreter.function_for(mem, r),
        Is::Struct(r) => mem.get(r).object,
        Is::Array(r) => mem.get(r).object,
        Is::Small | Is::Other => return v,
    };
    if there != Value::HOLE {
        return there;
    }
    let new = interpreter.object_of(mem, Class::WasmObject, Ref::NONE, &[v]);
    interpreter.restrict(mem, new, true);
    let new = Value::object(new);
    match is(mem, v) {
        Is::Struct(r) => mem.edit(r).object = new,
        Is::Array(r) => mem.edit(r).object = new,
        _ => unreachable!("looked at above"),
    }
    new
}

/// The structure or the array that a script's object stands for.
pub fn behind(mem: &Mem, v: Value) -> Option<Value> {
    let of = mem.get(v.as_object()?);
    of.is(Class::WasmObject).then(|| of.own_cell(0))
}

/// How many elements an instruction went over, and of how many.
type Went = (u32, u32);

/// An instruction over structures, arrays and references. `done`: how many elements it went over before.
pub(super) fn goes(
    mem: &mut Mem,
    around: &Around<'_>,
    op: &Op,
    r: &mut [u64],
    references: &References,
    done: u32,
) -> Result<Went, Trap> {
    let types = &*around.made.module.defined;
    let at = |of: u16| usize::from(of);
    let no_null = |mem: &Mem, register: u16| match references.get(mem, register) {
        Value::NULL => Err(Trap::Null),
        v => Ok(v),
    };
    match op.what {
        What::Struct => {
            let number = op.low();
            let new = Struct::new(mem, types, number);
            let (mut numbers, mut values) = (at(op.b), op.c);
            for (field, cell) in types.fields(number) {
                let value = field.of.unpacked();
                if value.is_reference() {
                    let v = references.get(mem, values);
                    Struct::set(mem, new, cell, v);
                    values += 1;
                } else {
                    let halves = [r[numbers], r[numbers + 1]];
                    Struct::set_number(mem, new, field.of, cell, halves);
                    numbers += value.width() as usize;
                }
            }
            references.set(mem, op.a, Struct::value(new));
        }
        What::StructOfDefaults => {
            let new = Struct::new(mem, types, op.low());
            references.set(mem, op.a, Struct::value(new));
        }
        What::GetCell => {
            let of = Struct::at(no_null(mem, op.b)?);
            let v = Struct::number(mem, of, op.k as u16);
            // The bits above those of the field are zeros, unless they have its sign.
            let above = 32 - (op.k >> 16) as u16 as u32;
            r[at(op.a)] = match op.high() {
                0 => v.into(),
                _ => u64::from(((v << above) as i32 >> above) as u32),
            };
        }
        What::GetWord => {
            let of = Struct::at(no_null(mem, op.b)?);
            r[at(op.a)] = Struct::word(mem, of, op.k as u16);
        }
        What::GetVector => {
            let of = Struct::at(no_null(mem, op.b)?);
            r[at(op.a)] = Struct::word(mem, of, op.k as u16);
            r[at(op.a) + 1] = Struct::word(mem, of, op.k as u16 + 2);
        }
        What::GetReference => {
            let of = Struct::at(no_null(mem, op.b)?);
            let v = Struct::cell(mem, of, op.k as u16);
            references.set(mem, op.a, v);
        }
        What::SetReference => {
            let of = Struct::at(no_null(mem, op.b)?);
            let v = references.get(mem, op.c);
            Struct::set(mem, of, op.k as u16, v);
        }
        What::SetCell => {
            let of = Struct::at(no_null(mem, op.b)?);
            let bits = r[at(op.c)] as u32 & u32::MAX >> (32 - (op.k >> 16) as u16 as u32);
            Struct::set(mem, of, op.k as u16, Value::int(bits as i32));
        }
        What::SetWord | What::SetVector => {
            let of = Struct::at(no_null(mem, op.b)?);
            let (kind, high) = match op.what {
                What::SetWord => (Type::I64, 0),
                _ => (Type::V128, r[at(op.c) + 1]),
            };
            let halves = [r[at(op.c)], high];
            Struct::set_number(mem, of, Storage::Value(kind), op.k as u16, halves);
        }
        What::Array | What::ArrayOfDefaults => return arrays(mem, types, op, r, references, done),
        What::ArrayOf => {
            let (number, count) = (op.low(), op.high());
            let of = types.element(number).of;
            let new = Array::new(mem, of, number, count).ok_or(Trap::ArrayLength)?;
            match of.size() {
                Some(size) => {
                    let width = of.unpacked().width() as usize;
                    for i in 0..count {
                        let from = at(op.b) + i as usize * width;
                        Array::set_number(mem, new, size, i, [r[from], r[from + 1]]);
                    }
                }
                None => {
                    let values = (0..count).map(|i| references.get(mem, op.c + i as u16));
                    let values: Vec<Value> = values.collect();
                    Array::add(mem, new, values);
                }
            }
            references.set(mem, op.a, Array::value(new));
        }
        What::ArrayOfData | What::ArrayOfElements => {
            let [from, count] = [op.b, op.c].map(|of| r[at(of)] as u32);
            let number = op.low();
            let of = types.element(number).of;
            // A look at the length of the data comes before that at the array's.
            let has = around.length(mem, op.what == What::ArrayOfData, op.high());
            let size = u64::from(of.size().unwrap_or(1));
            let is_data = op.what == What::ArrayOfData;
            if size * u64::from(count) > MOST_BYTES {
                return Err(Trap::ArrayLength);
            }
            if u64::from(from) + size * u64::from(count) > has {
                return Err(if is_data {
                    Trap::DataAccess
                } else {
                    Trap::SegmentAccess
                });
            }
            let array = match done {
                0 => {
                    let new = Array::new(mem, of, number, count).ok_or(Trap::ArrayLength)?;
                    references.set(mem, op.a, Array::value(new));
                    new
                }
                _ => Array::at(references.get(mem, op.a)),
            };
            let now = (count - done).min(PIECE);
            if is_data {
                data(mem, around, (array, size), op.high(), [from, 0, done], now);
            } else {
                let values = (done..done + now).map(|i| segment(mem, around, op.high(), from + i));
                let values: Vec<Value> = values.collect();
                Array::add(mem, array, values);
            }
            return Ok((now, count));
        }
        What::ArrayLength => {
            let of = Array::at(no_null(mem, op.b)?);
            r[at(op.a)] = mem.get(of).length.into();
        }
        What::ArrayGet | What::ArrayGetVector | What::ArrayGetReference => {
            let of = Array::at(no_null(mem, op.b)?);
            let index = r[at(op.c)] as u32;
            if index >= mem.get(of).length {
                return Err(Trap::ArrayIndex);
            }
            let Some(size) = types.element(op.low()).of.size() else {
                let v = mem.get(of).references.get(mem, index);
                references.set(mem, op.a, v.expect("inside of the array"));
                return Ok((0, 0));
            };
            let v = match size {
                16 => {
                    let [low, high] =
                        [0, 1].map(|half| Array::number(mem, of, 8, index * 2 + half));
                    r[at(op.a) + 1] = high;
                    low
                }
                _ => Array::number(mem, of, size, index),
            };
            r[at(op.a)] = match (op.high(), size) {
                (0, _) => v,
                (_, 1) => u64::from(v as u8 as i8 as i32 as u32),
                (_, _) => u64::from(v as u16 as i16 as i32 as u32),
            };
        }
        What::ArraySet => {
            let of = Array::at(no_null(mem, op.a)?);
            let index = r[at(op.b)] as u32;
            if index >= mem.get(of).length {
                return Err(Trap::ArrayIndex);
            }
            match types.element(op.low()).of.size() {
                Some(size) => {
                    let halves = [r[at(op.c)], r[at(op.c) + 1]];
                    Array::set_number(mem, of, size, index, halves);
                }
                None => {
                    let v = references.get(mem, op.c);
                    let all = *mem.get(of).references;
                    all.set(mem, index, v);
                }
            }
        }
        What::ArrayFill | What::ArrayCopy | What::ArrayInitData | What::ArrayInitElements => {
            return over(mem, around, op, r, references, done);
        }
        What::Tests => {
            let is = tests(
                mem,
                types,
                references.get(mem, op.b),
                Type::of_number(op.low()),
            );
            r[at(op.a)] = is.into();
        }
        What::Casts => {
            let v = references.get(mem, op.b);
            if !tests(mem, types, v, Type::of_number(op.low())) {
                return Err(Trap::Cast);
            }
            references.set(mem, op.a, v);
        }
        What::NoNull => {
            let v = no_null(mem, op.b)?;
            references.set(mem, op.a, v);
        }
        What::Same => {
            let is = references.get(mem, op.b) == references.get(mem, op.c);
            r[at(op.a)] = is.into();
        }
        What::Small => {
            let v = (r[at(op.b)] as i32) << 1 >> 1;
            references.set(mem, op.a, Value::int(v));
        }
        What::GetSmall => {
            let v = no_null(mem, op.b)?.as_int().expect("a small number") as u32;
            r[at(op.a)] = u64::from(if op.k == 1 { v } else { v & 0x7FFF_FFFF });
        }
        What::Internal => {
            let v = references.get(mem, op.b);
            references.set(mem, op.a, small(v).unwrap_or(v));
        }
        _ => unreachable!("no instruction over references: {:?}", op.what),
    }
    Ok((0, 0))
}

/// `array.new` and `array.new_default`. One that rests is in the register that it goes to, with the elements that it has.
fn arrays(
    mem: &mut Mem,
    types: &Types,
    op: &Op,
    r: &[u64],
    references: &References,
    done: u32,
) -> Result<Went, Trap> {
    let (number, is_default) = (op.low(), op.what == What::ArrayOfDefaults);
    let count = if is_default { op.b } else { op.c };
    let count = r[usize::from(count)] as u32;
    let of = types.element(number).of;
    let from = usize::from(op.b);
    let halves = match of.size() {
        Some(_) if !is_default => [r[from], r[from + 1]],
        _ => [0; 2],
    };
    let (array, with) = match done {
        0 => {
            let with = match of.size() {
                None if !is_default => references.get(mem, op.b),
                _ => Value::NULL,
            };
            let new = Array::new(mem, of, number, count).ok_or(Trap::ArrayLength)?;
            references.set(mem, op.a, Array::value(new));
            (new, with)
        }
        _ => {
            let array = Array::at(references.get(mem, op.a));
            let first = mem.get(array).references.get(mem, 0);
            (array, first.unwrap_or(Value::NULL))
        }
    };
    if of.size().is_some() && halves == [0; 2] {
        return Ok((count - done, count));
    }
    let now = (count - done).min(PIECE);
    match of.size() {
        Some(size) => {
            for i in done..done + now {
                Array::set_number(mem, array, size, i, halves);
            }
        }
        None => Array::add(mem, array, (0..now).map(|_| with)),
    }
    Ok((now, count))
}

/// Writes `now` elements of `size` bytes from a data segment of the module, those behind `from` bytes there and `to` elements here, of which
/// `done` were written.
fn data(
    mem: &mut Mem,
    around: &Around<'_>,
    (array, size): (Ref<Array>, u64),
    index: u32,
    [from, to, done]: [u32; 3],
    now: u32,
) {
    let all = around.data(index);
    let bytes = *mem.get(array).bytes;
    let from = from as usize + done as usize * size as usize;
    let to = (u64::from(to) + u64::from(done)) * size;
    let row = &all[from..from + now as usize * size as usize];
    let mut at = to;
    for piece in row.chunks(size as usize) {
        for part in piece.chunks(8) {
            let mut word = [0; 8];
            word[..part.len()].copy_from_slice(part);
            written(mem, bytes, at, part.len() as u64, u64::from_le_bytes(word));
            at += part.len() as u64;
        }
    }
}

/// `array.fill`, `array.copy`, `array.init_data` and `array.init_elem`, whose registers stand in a table of the function.
fn over(
    mem: &mut Mem,
    around: &Around<'_>,
    op: &Op,
    r: &[u64],
    references: &References,
    done: u32,
) -> Result<Went, Trap> {
    let types = &*around.made.module.defined;
    let table = &around.tables[op.k as usize];
    let register = |i: usize| table[i] as u16;
    let number = |i: usize| r[table[i] as usize] as u32;
    let array = |mem: &Mem, i: usize| match references.get(mem, register(i)) {
        Value::NULL => Err(Trap::Null),
        v => Ok(Array::at(v)),
    };
    let is_inside = |mem: &Mem, of: Ref<Array>, from: u32, count: u32| match u64::from(from)
        + u64::from(count)
        <= mem.get(of).length.into()
    {
        true => Ok(()),
        false => Err(Trap::ArrayIndex),
    };
    let (into, to) = (array(mem, 0)?, number(1));
    match op.what {
        What::ArrayFill => {
            let count = number(3);
            is_inside(mem, into, to, count)?;
            let now = (count - done).min(PIECE);
            let size = types.element(table[4]).of.size();
            for i in to + done..to + done + now {
                match size {
                    Some(size) => {
                        let from = table[2] as usize;
                        Array::set_number(mem, into, size, i, [r[from], r[from + 1]]);
                    }
                    None => {
                        let v = references.get(mem, register(2));
                        let all = *mem.get(into).references;
                        all.set(mem, i, v);
                    }
                }
            }
            Ok((now, count))
        }
        What::ArrayCopy => {
            let (of, from, count) = (array(mem, 2)?, number(3), number(4));
            is_inside(mem, into, to, count)?;
            is_inside(mem, of, from, count)?;
            let now = (count - done).min(PIECE);
            let size = types.element(table[5]).of.size();
            for i in done..done + now {
                // From the end on where what is read is else written over before.
                let i = if of == into && from < to {
                    count - 1 - i
                } else {
                    i
                };
                match size.map(u64::from) {
                    Some(size) => {
                        let (all, bytes) = (*mem.get(of).bytes, *mem.get(into).bytes);
                        let [read, write] =
                            [from, to].map(|at| (u64::from(at) + u64::from(i)) * size);
                        for part in (0..size).step_by(8) {
                            let word = match size {
                                1 => all.load::<1>(mem, read),
                                2 => all.load::<2>(mem, read),
                                4 => all.load::<4>(mem, read),
                                _ => all.load::<8>(mem, read + part),
                            };
                            written(mem, bytes, write + part, size.min(8), word);
                        }
                    }
                    None => {
                        let v = mem.get(of).references.get(mem, from + i);
                        let all = *mem.get(into).references;
                        all.set(mem, to + i, v.expect("looked at above"));
                    }
                }
            }
            Ok((now, count))
        }
        What::ArrayInitData | What::ArrayInitElements => {
            let (from, count, index) = (number(2), number(3), table[5]);
            is_inside(mem, into, to, count)?;
            let is_data = op.what == What::ArrayInitData;
            let size = u64::from(types.element(table[4]).of.size().unwrap_or(1));
            if u64::from(from) + size * u64::from(count) > around.length(mem, is_data, index) {
                return Err(if is_data {
                    Trap::DataAccess
                } else {
                    Trap::SegmentAccess
                });
            }
            let now = (count - done).min(PIECE);
            if is_data {
                data(mem, around, (into, size), index, [from, to, done], now);
            } else {
                for i in done..done + now {
                    let v = segment(mem, around, index, from + i);
                    let all = *mem.get(into).references;
                    all.set(mem, to + i, v);
                }
            }
            Ok((now, count))
        }
        _ => unreachable!("not over arrays: {:?}", op.what),
    }
}
