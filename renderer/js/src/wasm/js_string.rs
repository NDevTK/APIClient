//! WebAssembly JavaScript Interface §5.7 "Builtins": what those of `wasm:js-string` do.

use super::aggregate::{Array, array};
use crate::assumed::Assumed;
use crate::machine::{self, Early, Machine, Step};
use crate::operate;
use crate::text;
use renderer_heap::{Mem, Ref, Value};
use renderer_wasm::{Builtin, Trap};
use std::cmp::Ordering;

/// Units that are read or written for the work of an instruction.
const UNITS: u64 = 16;

/// What it gives, or why it traps.
pub enum Gives {
    Value(Value),
    Traps(Trap),
    /// As V8 words it.
    NoCodePoint(u32),
}

/// §5.7 "UnwrapString", of an argument. One in pieces is laid flat before, and the step runs again.
fn string(s: &mut Step<'_, '_>, v: Value, is_read: bool, then: i32) -> Early<Option<Value>> {
    let v = s.assume(v, Assumed::Conversion)?;
    if !text::is_text(v) {
        return Ok(None);
    }
    if is_read && text::in_pieces(s.interpreter.store, s.mem, v).is_some() {
        return Err(s.run(Machine::LayFlat, [v], machine::cell::INTO.into(), then));
    }
    Ok(Some(v))
}

/// Whether an array has elements from one to before another.
fn fits(mem: &Mem, r: Ref<Array>, from: u32, to: Option<u32>) -> bool {
    to.is_some_and(|to| from <= to && to <= mem.get(r).length)
}

/// The builtin with these arguments, integers and references. A step that has something to do before runs again at the stage `then`.
pub fn applies(s: &mut Step<'_, '_>, builtin: Builtin, given: &[Value], then: i32) -> Early<Gives> {
    use Builtin::*;
    let store = s.interpreter.store;
    let number = |i: usize| given[i].as_int().expect("an integer") as u32;
    let is_read = !matches!(builtin, Cast | Test | Length | Concat);
    macro_rules! text {
        ($i:expr) => {
            match string(s, given[$i], is_read, then)? {
                Some(v) => v,
                None => return Ok(Gives::Traps(Trap::Cast)),
            }
        };
    }
    let int = |v: u32| Ok(Gives::Value(Value::int(v as i32)));
    match builtin {
        Cast => Ok(Gives::Value(text!(0))),
        Test => int(string(s, given[0], false, then)?.is_some().into()),
        Length => {
            let v = text!(0);
            int(text::len(store, s.mem, v))
        }
        Concat => {
            let (a, b) = (text!(0), text!(1));
            Ok(Gives::Value(s.join(a, b)?))
        }
        CharCodeAt | CodePointAt => {
            let (v, at) = (text!(0), number(1));
            let len = text::len(store, s.mem, v);
            if at >= len {
                return Ok(Gives::Traps(Trap::TextIndex));
            }
            if builtin == CodePointAt {
                return int(text::character(store, s.mem, v, at).0);
            }
            let mut unit = [0];
            text::read(store, s.mem, v, at, &mut unit);
            int(unit[0].into())
        }
        FromCharCode => Ok(Gives::Value(text::of_units(s.mem, &[number(0) as u16]))),
        FromCodePoint => {
            let code = number(0);
            if code > 0x10FFFF {
                return Ok(Gives::NoCodePoint(code));
            }
            let units = match code.checked_sub(0x10000) {
                None => vec![code as u16],
                Some(above) => vec![
                    0xD800 + (above >> 10) as u16,
                    0xDC00 + (above & 0x3FF) as u16,
                ],
            };
            Ok(Gives::Value(text::of_units(s.mem, &units)))
        }
        Substring => {
            let v = text!(0);
            let len = text::len(store, s.mem, v);
            let (from, to) = (number(1), number(2).min(len));
            let count = to.saturating_sub(from);
            Ok(Gives::Value(text::cut(
                store,
                s.mem,
                v,
                from.min(len),
                count,
            )))
        }
        Equals | Compare => {
            let is_null = |i: usize| builtin == Equals && given[i] == Value::NULL;
            if is_null(0) || is_null(1) {
                let other = usize::from(is_null(0));
                if given[other] != Value::NULL {
                    text!(other);
                }
                return int((given[0] == given[1]).into());
            }
            let (a, b) = (text!(0), text!(1));
            let count = text::len(store, s.mem, a).min(text::len(store, s.mem, b));
            s.work.charge(u64::from(count) / UNITS);
            let order = operate::text_order(store, s.mem, a, b);
            int(match builtin {
                Equals => (order == Ordering::Equal).into(),
                _ => order as i32 as u32,
            })
        }
        IntoCharCodeArray => {
            let v = text!(0);
            let Some(array) = array(s.mem, given[1]) else {
                return Ok(Gives::Traps(Trap::Null));
            };
            let (from, len) = (number(2), text::len(store, s.mem, v));
            if !fits(s.mem, array, from, from.checked_add(len)) {
                return Ok(Gives::Traps(Trap::ArrayIndex));
            }
            s.work.charge(u64::from(len) / UNITS);
            let units = text::units(store, s.mem, v);
            for (at, unit) in (from..).zip(units) {
                Array::set_number(s.mem, array, 2, at, [unit.into(), 0]);
            }
            int(len)
        }
        FromCharCodeArray => {
            let Some(array) = array(s.mem, given[0]) else {
                return Ok(Gives::Traps(Trap::Null));
            };
            let (from, to) = (number(1), number(2));
            if !fits(s.mem, array, from, Some(to)) {
                return Ok(Gives::Traps(Trap::ArrayIndex));
            }
            s.work.charge(u64::from(to - from) / UNITS);
            let units = (from..to).map(|at| Array::number(s.mem, array, 2, at) as u16);
            let units: Vec<u16> = units.collect();
            Ok(Gives::Value(text::of_units(s.mem, &units)))
        }
    }
}
