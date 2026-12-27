//! ECMAScript §6.1 ECMAScript Language Types in 64 bits: a double, an int32, a handle of one of six kinds, the number of a
//! name or a symbol in the store, or one of the few values that are only themselves. Which record a handle's kind stands for is the
//! JavaScript engine's to say; the heap has to know only that it is a handle, to trace it.
//!
//! The top 16 bits tell them apart: 0 a value that is only itself, 1 to 6 a handle, 7 a name, 0xFFFF an int32, and from 8
//! on a double, stored with 2^51 added so that none reaches down to the tags. NaN has one form.

use crate::record::Ref;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct Value(u64);

const TAG: u32 = 48;
const NAME: u64 = 7;
const INT: u64 = 0xFFFF << TAG;
const DOUBLE: u64 = 1 << 51;
/// The tags of handles are 1 to this.
pub const HANDLES: u64 = 6;

impl Value {
    /// No value: an array's hole, a binding before its declaration ran, a cell never written.
    pub const HOLE: Value = Value(0);
    pub const UNDEFINED: Value = Value(1);
    pub const NULL: Value = Value(2);
    pub const FALSE: Value = Value(3);
    pub const TRUE: Value = Value(4);

    #[inline(always)]
    pub const fn int(v: i32) -> Value {
        Value(INT | v as u32 as u64)
    }

    /// The number `v`, as an int32 where it is one and not -0.
    #[inline(always)]
    pub fn number(v: f64) -> Value {
        let int = v as i32;
        if f64::from(int).to_bits() == v.to_bits() {
            Value::int(int)
        } else {
            Value::double(v)
        }
    }

    /// The number `v` as a double, whatever it is. Two values of one number may differ in form, so equality of numbers is
    /// asked of the numbers.
    #[inline(always)]
    pub fn double(v: f64) -> Value {
        let bits = if v.is_nan() {
            0x7FF8 << TAG
        } else {
            v.to_bits()
        };
        Value(bits + DOUBLE)
    }

    #[inline(always)]
    pub const fn boolean(v: bool) -> Value {
        if v { Value::TRUE } else { Value::FALSE }
    }

    /// The name numbered `id` in the store.
    #[inline(always)]
    pub const fn name(id: u32) -> Value {
        Value(NAME << TAG | id as u64)
    }

    /// The record `r` under the handle tag `TAG`, which the engine gives one meaning.
    #[inline(always)]
    pub const fn handle<const KIND: u64, T: ?Sized>(r: Ref<T>) -> Value {
        const { assert!(KIND >= 1 && KIND <= HANDLES, "a tag that is not a handle's") };
        Value(KIND << TAG | r.place())
    }

    #[inline(always)]
    pub const fn tag(self) -> u64 {
        self.0 >> TAG
    }

    /// The handle, if the value is one under the tag `KIND`.
    #[inline(always)]
    pub fn as_handle<const KIND: u64, T: ?Sized>(self) -> Option<Ref<T>> {
        (self.tag() == KIND).then(|| Ref::at(self.0 & ((1 << TAG) - 1)))
    }

    #[inline(always)]
    pub fn as_int(self) -> Option<i32> {
        (self.0 >= INT).then_some(self.0 as i32)
    }

    /// Both numbers, if both values are int32s.
    #[inline(always)]
    pub fn ints(a: Value, b: Value) -> Option<(i32, i32)> {
        (a.0 & b.0 >= INT).then_some((a.0 as i32, b.0 as i32))
    }

    #[inline(always)]
    pub fn as_double(self) -> Option<f64> {
        (self.0 >= DOUBLE && self.0 < INT).then(|| f64::from_bits(self.0 - DOUBLE))
    }

    /// The number, in either form.
    #[inline(always)]
    pub fn as_number(self) -> Option<f64> {
        match self.as_int() {
            Some(v) => Some(f64::from(v)),
            None => self.as_double(),
        }
    }

    /// The name's number, if the value is a text of the store. A number of the upper half is a symbol's.
    #[inline(always)]
    pub fn as_name(self) -> Option<u32> {
        (self.0 >> 31 == NAME << 17).then_some(self.0 as u32)
    }

    /// The number of a symbol of the store, its highest bit set.
    #[inline(always)]
    pub fn as_symbol(self) -> Option<u32> {
        (self.0 >> 31 == NAME << 17 | 1).then_some(self.0 as u32)
    }

    #[inline(always)]
    pub fn as_boolean(self) -> Option<bool> {
        match self {
            Value::TRUE => Some(true),
            Value::FALSE => Some(false),
            _ => None,
        }
    }

    /// The value whose bits are `word`: any 64 bits are one.
    #[inline(always)]
    pub(crate) const fn of(word: u64) -> Value {
        Value(word)
    }

    #[inline(always)]
    pub(crate) const fn word(self) -> u64 {
        self.0
    }

    /// The place the value names, if it is a handle of any kind.
    #[inline(always)]
    pub(crate) fn place(self) -> Option<u64> {
        (self.tag().wrapping_sub(1) < HANDLES).then_some(self.0 & ((1 << TAG) - 1))
    }
}

impl Default for Value {
    fn default() -> Value {
        Value::HOLE
    }
}

impl std::fmt::Debug for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(v) = self.as_number() {
            return write!(f, "{v}");
        }
        match (self.place(), self.as_name().or(self.as_symbol())) {
            (Some(place), _) => write!(f, "record {place} under tag {}", self.tag()),
            (_, Some(id)) => write!(f, "name {id}"),
            _ => write!(f, "value {}", self.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_number_keeps_its_value_and_no_double_looks_like_a_tag() {
        for v in [
            0.0,
            -0.0,
            1.0,
            -1.0,
            0.5,
            f64::MAX,
            f64::MIN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            2147483648.0,
            5e-324,
        ] {
            for made in [Value::number(v), Value::double(v)] {
                assert_eq!(made.as_number().map(f64::to_bits), Some(v.to_bits()));
                assert!(
                    made.place().is_none()
                        && made.as_name().is_none()
                        && made.as_boolean().is_none()
                );
            }
        }
        for bits in [
            0x7FF8_0000_0000_0001,
            0xFFFF_FFFF_FFFF_FFFF,
            0xFFF8_0000_0000_0000,
        ] {
            let made = Value::number(f64::from_bits(bits));
            assert!(made.as_double().is_some_and(f64::is_nan) && made.as_int().is_none());
        }
        assert_eq!(Value::number(-7.0).as_int(), Some(-7));
        assert_eq!(Value::number(-0.0).as_int(), None);
    }
}
