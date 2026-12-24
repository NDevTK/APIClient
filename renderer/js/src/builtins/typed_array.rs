//! ECMAScript §10.4.5 TypedArray Exotic Objects, as far as the property operations ask of them. None is made yet.

use crate::convert::Unary;
use crate::object::Object;
use crate::property::Key;
use crate::store::Store;
use renderer_heap::{Mem, Ref, Value};

const NONE: &str = "no typed array is made yet";

/// The number a key is that a typed array answers itself: ECMAScript §7.1.21 CanonicalNumericIndexString ( argument ).
pub fn index(_: &Store, _: Key) -> Option<f64> {
    unreachable!("{NONE}")
}

pub fn element(_: &Store, _: &mut Mem, _: Ref<Object>, _: f64) -> Option<Value> {
    unreachable!("{NONE}")
}

pub fn length(_: &Mem, _: Ref<Object>) -> Option<u64> {
    unreachable!("{NONE}")
}

pub fn conversion(_: &Mem, _: Ref<Object>) -> Unary {
    unreachable!("{NONE}")
}

pub fn set_element(_: &Store, _: &mut Mem, _: Ref<Object>, _: Key, _: Value) {
    unreachable!("{NONE}")
}
