//! ECMAScript §25.1 ArrayBuffer Objects and §10.4.5 TypedArray Exotic Objects as storage: the bytes of a buffer, and what an
//! element of each kind makes of them. Bytes lie as on Chrome's machines, the lowest first.

use crate::bigint;
use crate::object::{Class, Object, ObjectValue, tag};
use crate::said;
use math::power_of_two;
use renderer_heap::{Cells, List, Mem, Ref, Value, record};

record! {
    /// The bytes of a buffer, eight to a word.
    pub struct Bytes = 32 {
        /// 1 once they were given to another buffer, 2 where the length may change, 4 for those of a memory of WebAssembly, 8 for those that
        /// agents share, which are never given away and never fewer.
        flags: u16,
        length: u32,
        /// The most it may be made.
        pub most: u32,
        gap: u32,
        words: List<u64>,
        /// The `said::Said`s of texts whose units stand here, in the order of their places, of which none lies over another.
        pub texts: List<Value>,
        /// The `atomics::Waiter`s at places of them, those that began first before the others.
        pub waiters: List<Value>,
    }
}

const DETACHED: u16 = 1;
const RESIZABLE: u16 = 2;
const MEMORY: u16 = 4;
const SHARED: u16 = 8;

/// Bytes a buffer may have.
///
/// Residual: Chrome's have up to 2^33 - 1. The diff that counts them by 64 bits allows that; until then a buffer of 4 GiB is
/// refused as one that finds no memory.
pub const MOST: f64 = u32::MAX as f64;

impl Bytes {
    pub fn of(mem: &mut Mem, length: u32, most: Option<u32>) -> Ref<Bytes> {
        let words = List::of_defaults(mem, length.div_ceil(8));
        let (r, new) = mem.make::<Bytes>(0);
        (new.length, new.words) = (length, words);
        new.flags = if most.is_some() { RESIZABLE } else { 0 };
        new.most = most.unwrap_or(length);
        r
    }

    /// Those of so many words, the last of which may have more than are left.
    pub fn of_words(mem: &mut Mem, length: u32, words: Vec<u64>) -> Ref<Bytes> {
        debug_assert_eq!(words.len(), length.div_ceil(8) as usize);
        let words = List::default().extend(mem, words);
        let (r, new) = mem.make::<Bytes>(0);
        (new.length, new.most, new.words) = (length, length, words);
        r
    }

    /// The zeros of a memory of WebAssembly, with room for so many words, which it grows in.
    pub fn of_memory(mem: &mut Mem, length: u32, room: u32) -> Ref<Bytes> {
        let words = List::with_room(mem, room).lengthened(length.div_ceil(8));
        let (r, new) = mem.make::<Bytes>(0);
        (new.flags, new.length, new.most, new.words) = (MEMORY, length, length, words);
        r
    }

    /// The same bytes with zeros behind them, which `r` has no longer.
    pub fn lengthened(mem: &mut Mem, r: Ref<Bytes>, length: u32) -> Ref<Bytes> {
        let old = mem.edit(r);
        debug_assert!(old.is_memory(), "only a memory has room of its own");
        let (flags, words) = (old.flags, std::mem::take(&mut old.words));
        let words = words.lengthened(length.div_ceil(8));
        let (new, of) = mem.make::<Bytes>(0);
        (of.flags, of.length, of.most, of.words) = (flags, length, length, words);
        Bytes::detach(mem, r);
        new
    }

    /// The same bytes with zeros behind them, in their place.
    pub fn lengthen(mem: &mut Mem, r: Ref<Bytes>, length: u32) {
        let words = std::mem::take(&mut mem.edit(r).words).lengthened(length.div_ceil(8));
        let of = mem.edit(r);
        (of.words, of.length) = (words, length);
    }

    /// Whether the length may change, up to `most`.
    pub fn be_resizable(mem: &mut Mem, r: Ref<Bytes>, most: Option<u32>) {
        let of = mem.edit(r);
        let now = if of.is_shared() { of.most } else { of.length };
        of.most = most.unwrap_or(now);
        of.flags = of.flags & !RESIZABLE | if most.is_some() { RESIZABLE } else { 0 };
    }

    /// They are shared from here on.
    pub fn share(mem: &mut Mem, r: Ref<Bytes>) {
        mem.edit(r).flags |= SHARED;
    }

    pub fn is_shared(&self) -> bool {
        self.flags & SHARED != 0
    }

    /// Whether the buffer's own length may change: of two over the bytes that agents share, one may be of a fixed length.
    pub fn may_change(mem: &Mem, buffer: Ref<Object>) -> bool {
        let own = mem.get(buffer);
        match own.is(Class::SharedBuffer) {
            true => own.own_cell(1) == Value::HOLE,
            false => mem.get(Bytes::at(mem, buffer)).is_resizable(),
        }
    }

    /// How many bytes the buffer has: one of a fixed length over a memory that agents share has no more once that grew.
    pub fn length_of(mem: &Mem, buffer: Ref<Object>) -> u32 {
        let own = mem.get(buffer);
        let fixed = own
            .is(Class::SharedBuffer)
            .then(|| own.own_cell(1).as_number());
        let whole = mem.get(Bytes::at(mem, buffer)).length();
        fixed.flatten().map_or(whole, |fixed| fixed as u32)
    }

    /// Whether they are a memory of WebAssembly, whose buffer nobody but that detaches: the [[ArrayBufferDetachKey]] of WebAssembly JavaScript
    /// Interface §5.3 "Memories".
    pub fn is_memory(&self) -> bool {
        self.flags & MEMORY != 0
    }

    /// Eight bytes to a word, the lowest first.
    pub fn words(&self) -> Cells<u64> {
        *self.words
    }

    /// The bytes of an ArrayBuffer.
    #[inline]
    pub fn at(mem: &Mem, buffer: Ref<Object>) -> Ref<Bytes> {
        let bytes = mem
            .get(buffer)
            .own_cell(0)
            .as_handle::<{ tag::STATE }, Bytes>();
        bytes.expect("a buffer has its bytes")
    }

    /// Gives a buffer other bytes.
    pub fn put(mem: &mut Mem, buffer: Ref<Object>, bytes: Ref<Bytes>) {
        let bytes = Value::handle::<{ tag::STATE }, _>(bytes);
        mem.edit(buffer).set_own_cell(0, bytes);
    }

    pub fn is_detached(&self) -> bool {
        self.flags & DETACHED != 0
    }

    pub fn is_resizable(&self) -> bool {
        self.flags & RESIZABLE != 0
    }

    #[inline]
    pub fn length(&self) -> u32 {
        self.length
    }

    /// The most that a resizable one may have.
    pub fn most(&self) -> u32 {
        self.most
    }

    /// ECMAScript §25.1.3.5 DetachArrayBuffer ( arrayBuffer [ , key ] ).
    pub fn detach(mem: &mut Mem, r: Ref<Bytes>) {
        let bytes = mem.edit(r);
        debug_assert!(!bytes.is_shared(), "what agents share is taken from none");
        bytes.flags |= DETACHED;
        (bytes.length, bytes.most, bytes.words) = (0, 0, List::default());
        bytes.texts = List::default();
    }

    /// The bytes with what else holds of them, which `r` has no longer: it is detached.
    pub fn take(mem: &mut Mem, r: Ref<Bytes>) -> Ref<Bytes> {
        let old = mem.edit(r);
        let (flags, length, most) = (old.flags, old.length, old.most);
        let words = std::mem::take(&mut old.words);
        let texts = std::mem::take(&mut old.texts);
        let (new, of) = mem.make::<Bytes>(0);
        (of.flags, of.length, of.most, of.words) = (flags & RESIZABLE, length, most, words);
        of.texts = texts;
        Bytes::detach(mem, r);
        new
    }

    pub fn resize(mem: &mut Mem, r: Ref<Bytes>, length: u32) {
        let old = mem.get(r).length;
        let mut words = std::mem::take(&mut mem.edit(r).words);
        let count = length.div_ceil(8);
        if count < words.len() {
            words = words.cut(mem, count);
        } else {
            let more = words.len()..count;
            words = words.extend(mem, more.map(|_| 0));
        }
        let bytes = mem.edit(r);
        (bytes.words, bytes.length, bytes.texts) = (words, length, List::default());
        // What was cut off comes back as zeros.
        for at in length..old.min(length.next_multiple_of(8)) {
            Bytes::write(mem, r, at, 1, 0);
        }
    }

    /// A row of them, which lies inside.
    pub fn row(mem: &Mem, r: Ref<Bytes>, from: u32, count: u32) -> Vec<u8> {
        let words = *mem.get(r).words;
        let (mut at, end) = (u64::from(from), u64::from(from) + u64::from(count));
        let mut row = Vec::with_capacity(count as usize);
        while at + 8 <= end {
            row.extend(words.load::<8>(mem, at).to_le_bytes());
            at += 8;
        }
        row.extend((at..end).map(|at| words.load::<1>(mem, at) as u8));
        row
    }

    /// Writes a row of them, which lies inside.
    pub fn set_row(mem: &mut Mem, r: Ref<Bytes>, from: u32, row: &[u8]) {
        if !mem.get(r).texts.is_empty() {
            said::forget(mem, r, from, row.len() as u32);
        }
        let words = *mem.get(r).words;
        let mut at = u64::from(from);
        let (whole, rest) = row.as_chunks::<8>();
        for word in whole {
            words.store::<8>(mem, at, u64::from_le_bytes(*word));
            at += 8;
        }
        for byte in rest {
            words.store::<1>(mem, at, (*byte).into());
            at += 1;
        }
    }

    /// `size` bytes, at most eight, as a number.
    #[inline]
    pub fn read(mem: &Mem, r: Ref<Bytes>, at: u32, size: u32) -> u64 {
        let words = *mem.get(r).words;
        let word = |i| words.get(mem, i).expect("inside of the bytes");
        let shift = at % 8 * 8;
        let mut bits = word(at / 8) >> shift;
        if at % 8 + size > 8 {
            bits |= word(at / 8 + 1) << (64 - shift);
        }
        if size == 8 {
            bits
        } else {
            bits & ((1 << (size * 8)) - 1)
        }
    }

    #[inline]
    pub fn write(mem: &mut Mem, r: Ref<Bytes>, at: u32, size: u32, bits: u64) {
        let words = *mem.get(r).words;
        if !mem.get(r).texts.is_empty() {
            said::forget(mem, r, at, size);
        }
        let mask = if size == 8 {
            u64::MAX
        } else {
            (1 << (size * 8)) - 1
        };
        let (i, shift) = (at / 8, at % 8 * 8);
        let mut put = |i: u32, mask: u64, bits: u64| {
            let old = words.get(mem, i).expect("inside of the bytes");
            words.set(mem, i, old & !mask | bits & mask);
        };
        put(i, mask << shift, bits << shift);
        if at % 8 + size > 8 {
            put(i + 1, mask >> (64 - shift), bits >> (64 - shift));
        }
    }

    /// Copies bytes as if through a third place, as far as they do not lie in the same buffer one over the other. What they say goes with them.
    pub fn copy(mem: &mut Mem, from: Ref<Bytes>, at: u32, into: Ref<Bytes>, to: u32, count: u32) {
        let says = (!mem.get(from).texts.is_empty()).then(|| said::copied(mem, from, at, count));
        Bytes::copy_bytes(mem, from, at, into, to, count);
        if let Some(says) = says {
            says(mem, into, to);
        }
    }

    fn copy_bytes(mem: &mut Mem, from: Ref<Bytes>, at: u32, into: Ref<Bytes>, to: u32, count: u32) {
        let step = |i: u32| {
            // Whole words where both lie alike.
            let whole = (at + i).is_multiple_of(8) && (to + i).is_multiple_of(8) && i + 8 <= count;
            if whole { 8 } else { 1 }
        };
        if from == into && at < to {
            let mut i = count;
            while i > 0 {
                let size = if i >= 8 && step(i - 8) == 8 { 8 } else { 1 };
                i -= size;
                let bits = Bytes::read(mem, from, at + i, size);
                Bytes::write(mem, into, to + i, size, bits);
            }
            return;
        }
        let mut i = 0;
        while i < count {
            let size = step(i);
            let bits = Bytes::read(mem, from, at + i, size);
            Bytes::write(mem, into, to + i, size, bits);
            i += size;
        }
    }
}

/// ECMAScript §23.2 table 71: The TypedArray Constructors.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Element {
    Int8,
    Uint8,
    Uint8Clamped,
    Int16,
    Uint16,
    Int32,
    Uint32,
    BigInt64,
    BigUint64,
    Float16,
    Float32,
    Float64,
}

pub const ELEMENTS: [Element; 12] = [
    Element::Int8,
    Element::Uint8,
    Element::Uint8Clamped,
    Element::Int16,
    Element::Uint16,
    Element::Int32,
    Element::Uint32,
    Element::BigInt64,
    Element::BigUint64,
    Element::Float16,
    Element::Float32,
    Element::Float64,
];

impl Element {
    #[inline]
    pub fn size(self) -> u32 {
        match self {
            Element::Int8 | Element::Uint8 | Element::Uint8Clamped => 1,
            Element::Int16 | Element::Uint16 | Element::Float16 => 2,
            Element::Int32 | Element::Uint32 | Element::Float32 => 4,
            Element::BigInt64 | Element::BigUint64 | Element::Float64 => 8,
        }
    }

    pub fn is_big(self) -> bool {
        matches!(self, Element::BigInt64 | Element::BigUint64)
    }

    /// The name of its constructor.
    pub fn name(self) -> &'static str {
        match self {
            Element::Int8 => "Int8Array",
            Element::Uint8 => "Uint8Array",
            Element::Uint8Clamped => "Uint8ClampedArray",
            Element::Int16 => "Int16Array",
            Element::Uint16 => "Uint16Array",
            Element::Int32 => "Int32Array",
            Element::Uint32 => "Uint32Array",
            Element::BigInt64 => "BigInt64Array",
            Element::BigUint64 => "BigUint64Array",
            Element::Float16 => "Float16Array",
            Element::Float32 => "Float32Array",
            Element::Float64 => "Float64Array",
        }
    }

    /// §25.1.3.14 RawBytesToNumeric ( type, rawBytes, isLittleEndian ).
    #[inline]
    pub fn value(self, mem: &mut Mem, bits: u64) -> Value {
        match self {
            Element::Int8 => Value::int(i32::from(bits as i8)),
            Element::Uint8 | Element::Uint8Clamped => Value::int(i32::from(bits as u8)),
            Element::Int16 => Value::int(i32::from(bits as i16)),
            Element::Uint16 => Value::int(i32::from(bits as u16)),
            Element::Int32 => Value::int(bits as i32),
            Element::Uint32 => Value::number(f64::from(bits as u32)),
            Element::BigInt64 => bigint::of_int(mem, bits as i64),
            Element::BigUint64 => bigint::of_unsigned(mem, bits),
            Element::Float16 => Value::number(half_to_double(bits as u16)),
            Element::Float32 => Value::number(f64::from(f32::from_bits(bits as u32))),
            Element::Float64 => Value::number(f64::from_bits(bits)),
        }
    }

    /// Whether an element is a byte whose number is that of a unit.
    pub fn is_byte(self) -> bool {
        matches!(self, Element::Uint8 | Element::Uint8Clamped)
    }

    /// §25.1.3.17 NumericToRawBytes ( type, value, isLittleEndian ) of a value that was converted.
    #[inline]
    pub fn bits(self, mem: &Mem, v: Value) -> u64 {
        if self.is_big() {
            let r = v.as_handle::<{ tag::BIGINT }, bigint::BigInt>();
            return bigint::low_bits(mem, r.expect("converted to a BigInt"));
        }
        if let Some(v) = v.as_int()
            && self.size() <= 4
            && !matches!(
                self,
                Element::Uint8Clamped | Element::Float16 | Element::Float32
            )
        {
            return u64::from(v as u32);
        }
        let v = v.as_number().expect("converted to a number");
        match self {
            // §7.1.12 ToUint8Clamp: a half goes to the even one.
            Element::Uint8Clamped => v.clamp(0.0, 255.0).round_ties_even() as u64,
            Element::Float16 => u64::from(double_to_half(v)),
            Element::Float32 => u64::from((v as f32).to_bits()),
            Element::Float64 => v.to_bits(),
            _ => u64::from(crate::operate::int32(v) as u32),
        }
    }
}

/// The value of an IEEE 754 binary16.
pub fn half_to_double(bits: u16) -> f64 {
    let sign = if bits >> 15 == 1 { -1.0 } else { 1.0 };
    let (exponent, part) = (i32::from(bits >> 10 & 31), f64::from(bits & 1023));
    sign * match exponent {
        0 => part * power_of_two(-24),
        31 if part == 0.0 => f64::INFINITY,
        31 => return f64::NAN,
        _ => (1024.0 + part) * power_of_two(exponent - 25),
    }
}

/// The nearest IEEE 754 binary16, of two the even one.
pub fn double_to_half(v: f64) -> u16 {
    let sign = if v.is_sign_negative() { 1 << 15 } else { 0 };
    let v = v.abs();
    if v.is_nan() {
        return 0x7E00;
    }
    // Halfway from the largest one to the next power of two, and behind.
    if v >= 65520.0 {
        return sign | 0x7C00;
    }
    if v < power_of_two(-14) {
        // A product with a power of two is exact, so there is one rounding.
        return sign | (v * power_of_two(24)).round_ties_even() as u16;
    }
    let exponent = (v.to_bits() >> 52) as i32 - 1023;
    let part = (v * power_of_two(10 - exponent)).round_ties_even() as u16;
    sign | ((exponent + 15) as u16 * 1024 + (part - 1024))
}

/// A typed array or a DataView as its cells say it.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub buffer: Ref<Object>,
    pub offset: u32,
    /// Elements, or none where it goes as far as the buffer does.
    pub length: Option<u32>,
    pub element: Element,
}

/// The cells of a typed array and a DataView.
const BUFFER: u32 = 0;
const OFFSET: u32 = 1;
const LENGTH: u32 = 2;
const KIND: u32 = 3;

impl Window {
    /// Of an object that is one of the two.
    #[inline]
    pub fn of(mem: &Mem, r: Ref<Object>) -> Window {
        let object = mem.get(r);
        debug_assert!(
            object.is(Class::TypedArray) || object.is(Class::DataView),
            "only these look at a buffer"
        );
        let number = |cell| object.own_cell(cell).as_number().map(|v| v as u32);
        let buffer = object.own_cell(BUFFER).as_object();
        let kind = object.own_cell(KIND).as_int();
        Window {
            buffer: buffer.expect("a window's buffer"),
            offset: number(OFFSET).expect("where it begins"),
            length: number(LENGTH),
            element: ELEMENTS[kind.expect("the kind of its elements") as usize],
        }
    }

    /// ECMAScript §10.4.5.1 [[PreventExtensions]] ( ): a typed array whose length may still change always takes new keys.
    pub fn may_be_fixed(mem: &Mem, r: Ref<Object>) -> bool {
        if !mem.get(r).is(Class::TypedArray) {
            return true;
        }
        let window = Window::of(mem, r);
        let bytes = mem.get(Bytes::at(mem, window.buffer));
        window.length.is_some() && (!bytes.is_resizable() || bytes.is_shared())
    }

    pub fn cells(self) -> [Value; 4] {
        let number = |v: u32| Value::number(f64::from(v));
        [
            Value::object(self.buffer),
            number(self.offset),
            self.length.map_or(Value::HOLE, number),
            Value::int(self.element as i32),
        ]
    }

    /// How many elements it has now, or none where its buffer was detached or made too short: §10.4.5.12 TypedArrayLength ( taRecord
    /// ) and §10.4.5.13 IsTypedArrayOutOfBounds ( taRecord ).
    #[inline]
    pub fn now(&self, mem: &Mem) -> Option<u32> {
        if mem.get(Bytes::at(mem, self.buffer)).is_detached() {
            return None;
        }
        let room = Bytes::length_of(mem, self.buffer).checked_sub(self.offset)?;
        let size = self.element.size();
        match self.length {
            None => Some(room / size),
            Some(length) => {
                (u64::from(length) * u64::from(size) <= u64::from(room)).then_some(length)
            }
        }
    }

    #[inline]
    pub fn read(&self, mem: &mut Mem, index: u32) -> Value {
        let size = self.element.size();
        let bytes = Bytes::at(mem, self.buffer);
        let bits = Bytes::read(mem, bytes, self.offset + index * size, size);
        self.element.value(mem, bits)
    }

    #[inline]
    pub fn write(&self, mem: &mut Mem, index: u32, v: Value) {
        let size = self.element.size();
        let bytes = Bytes::at(mem, self.buffer);
        let bits = self.element.bits(mem, v);
        Bytes::write(mem, bytes, self.offset + index * size, size, bits);
    }
}

#[cfg(test)]
mod tests {
    use super::{double_to_half, half_to_double};
    use math::power_of_two;

    #[test]
    fn halves_come_back_and_the_even_one_is_taken() {
        for bits in 0..=u16::MAX {
            let v = half_to_double(bits);
            let back = double_to_half(v);
            assert!(back == bits || v.is_nan() && back == 0x7E00, "{bits:x} {v}");
        }
        // Between two neighbours, and a little beside the middle.
        for bits in 0..0x7BFFu16 {
            let (a, b) = (half_to_double(bits), half_to_double(bits + 1));
            let middle = (a + b) / 2.0;
            assert_eq!(double_to_half(middle), bits + bits % 2);
            assert_eq!(double_to_half(middle.next_down()), bits);
            assert_eq!(double_to_half(middle.next_up()), bits + 1);
        }
        assert_eq!(double_to_half(65519.99), 0x7BFF);
        assert_eq!(double_to_half(65520.0), 0x7C00);
        assert_eq!(double_to_half(-1e300), 0xFC00);
        assert_eq!(double_to_half(power_of_two(-25)), 0);
    }
}
