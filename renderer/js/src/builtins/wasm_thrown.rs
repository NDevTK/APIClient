//! WebAssembly JavaScript Interface §5.7 Tags and §5.9 Exceptions.

use crate::builtins::error::captures;
use crate::builtins::wasm::{enforce, is_called, record_of, this_of, too_far, type_in, wrong};
use crate::builtins::{Call, Stop};
use crate::convert::Unary;
use crate::machine::native::{A, B, C, CALLEE, NEW_TARGET, OWN};
use crate::machine::{Next, Step};
use crate::need;
use crate::object::{Class, ObjectValue};
use crate::property::Key;
use crate::store::Name;
use crate::wasm::{self, Exception, Tag};
use renderer_heap::{List, Value};
use renderer_wasm::{Signature, Type};

/// WebAssembly JavaScript Interface §8 "Implementation-defined Limits": the parameters of a function's type.
const MOST_PARAMETERS: u32 = 1000;

/// §5.7 Tag(type).
pub fn construct_tag(s: &mut Step<'_, '_>) -> Next {
    const NAME: &str = "Tag()";
    const FROM: usize = OWN;
    const COUNT: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    /// The numbers of the types so far, and how many these are.
    const TYPES: usize = OWN + 3;
    const INDEX: usize = OWN + 4;
    match s.stage() {
        0 => {
            need!(is_called(s, "Tag"));
            if s.at(A).as_object().is_none() {
                return wrong(s, NAME, "Argument 0 must be a tag type");
            }
            let key = Key::Name(s.interpreter.store.name("parameters"));
            s.get(s.at(A), key, FROM, 1)
        }
        1 => {
            if s.at(FROM).as_object().is_none() {
                return wrong(s, NAME, "Argument 0 must be a tag type with 'parameters'");
            }
            s.get_name(s.at(FROM), Name::LENGTH, COUNT, 2)
        }
        2 => s.convert(Unary::Number, COUNT, 3),
        3 => {
            let Some(count) = length_in(s, COUNT) else {
                return wrong(s, NAME, "Argument 0 contains parameters without 'length'");
            };
            if count > MOST_PARAMETERS {
                return wrong(s, NAME, "Argument 0 contains too many parameters");
            }
            s.set_number(COUNT, count.into());
            let types = s.array(List::default());
            s.set(TYPES, types);
            s.set_number(INDEX, 0.0);
            s.to(4)
        }
        4 if s.number(INDEX) == s.number(COUNT) => {
            s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, NOW, 7)
        }
        4 => {
            let key = Key::Index(s.number(INDEX) as u32);
            s.get(s.at(FROM), key, NOW, 5)
        }
        5 => s.convert(Unary::Text, NOW, 6),
        6 => {
            let index = s.number(INDEX);
            let Some(of) = type_in(s, NOW) else {
                let why =
                    format!("Argument 0 parameter type at index #{index} must be a value type");
                return wrong(s, NAME, &why);
            };
            let types = s.object(TYPES);
            let list = s.interpreter.list_of(s.mem, types);
            let list = list.push(s.mem, Value::int(of.number().into()));
            let types = s.array(list);
            s.set(TYPES, types);
            s.set_number(INDEX, index + 1.0);
            s.to(4)
        }
        _ => {
            let above = s.class_above(NOW);
            let types = s.interpreter.list_of(s.mem, s.object(TYPES));
            let types = types.iter(s.mem).map(|of| {
                let of = of.as_int().expect("a type's number");
                Type::of_number(of as u16)
            });
            let signature = Signature {
                params: types.collect(),
                results: [].into(),
            };
            let signature = s.interpreter.store.wasm.signature(&signature);
            let r = Tag::new(s.mem, signature);
            Next::Return(wasm::object_under(s, Tag::value(r), Class::WasmTag, above))
        }
    }
}

/// §5.9 Exception(exceptionTag, payload, options).
pub fn construct_exception(s: &mut Step<'_, '_>) -> Next {
    const NAME: &str = "Exception()";
    /// Its record, and then its object.
    const MADE: usize = OWN;
    const NOW: usize = OWN + 1;
    const INDEX: usize = OWN + 2;
    let store = s.interpreter.store;
    if s.stage() == 0 {
        need!(is_called(s, "Exception"));
        let is_js = wasm::held(s.mem, s.at(A), Class::WasmTag)
            .map(|tag| s.mem.get(Tag::at(tag)).is_js != 0);
        let why = match is_js {
            None => "Argument 0 must be a WebAssembly tag",
            Some(true) => "Argument 0 cannot be WebAssembly.JSTag",
            Some(false) if s.at(B).as_object().is_none() => {
                "Exception values must be an iterable object"
            }
            Some(false) => return s.get_name(s.at(B), Name::LENGTH, NOW, 1),
        };
        return wrong(s, NAME, why);
    }
    let tag = wasm::held(s.mem, s.at(A), Class::WasmTag).expect("looked at before");
    let params = Tag::params(s.mem, store, Tag::at(tag));
    match s.stage() {
        1 => s.convert(Unary::Number, NOW, 2),
        2 => {
            let Some(count) = length_in(s, NOW) else {
                return wrong(s, NAME, "Exception values argument has no length");
            };
            if count as usize != params.len() {
                let why = "Number of exception values does not match signature length";
                return wrong(s, NAME, why);
            }
            let r = Exception::of_defaults(s.mem, store, Tag::at(tag));
            s.set(MADE, Exception::value(r));
            s.set_number(INDEX, 0.0);
            s.to(3)
        }
        3 => {
            let index = s.number(INDEX) as u32;
            if index as usize == params.len() {
                return s.to(5);
            }
            s.get(s.at(B), Key::Index(index), NOW, 4)
        }
        4 => {
            let index = s.number(INDEX) as usize;
            s.set_number(INDEX, index as f64 + 1.0);
            let (of, at) = wasm::places(params, [0, 0]).nth(index).expect("inside");
            let v = s.at(NOW);
            let why = match of {
                Type::V128 => Err("Invalid type v128"),
                Type::Ref(..) => wasm::reference(s.mem, of, v).map(|_| ()),
                _ => Ok(()),
            };
            if let Err(why) = why {
                return wrong(s, NAME, why);
            }
            let into = wasm::Into::Exception(Exception::at(s.at(MADE)), at);
            wasm::give_to(s, v, of, into, 3)
        }
        5 => {
            let options = s.at(C);
            if options == Value::UNDEFINED || options == Value::NULL {
                return s.give(INDEX, Value::FALSE, 7);
            }
            if options.as_object().is_none() {
                return wrong(s, NAME, "Argument 2 is not an object");
            }
            let key = Key::Name(store.name("traceStack"));
            s.get(options, key, INDEX, 6)
        }
        6 => {
            let is = need!(s.truth(s.at(INDEX)));
            s.give(INDEX, Value::boolean(is), 7)
        }
        7 => s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, NOW, 8),
        8 => {
            let above = s.class_above(NOW);
            let made = wasm::object_under(s, s.at(MADE), Class::WasmException, above);
            s.set(MADE, made);
            if s.at(INDEX) == Value::TRUE {
                let r = s.object(MADE);
                return captures(s, r, s.at(CALLEE), 9);
            }
            Next::Return(made)
        }
        _ => Next::Return(s.at(MADE)),
    }
}

/// A length that was converted, as an unsigned long.
fn length_in(s: &Step<'_, '_>, cell: usize) -> Option<u32> {
    let count = s.number(cell);
    // What is no number has none.
    (0.0..=f64::from(u32::MAX))
        .contains(&count)
        .then_some(count as u32)
}

/// §5.9 is(exceptionTag).
pub fn is(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    const NAME: &str = "Exception.is()";
    let r = this_of(call, Class::WasmException, NAME)?;
    let Some(tag) = wasm::held(call.mem, call.argument(0), Class::WasmTag) else {
        let why = format!("WebAssembly.{NAME}: Argument 0 must be a WebAssembly.Tag");
        return Err(call.type_error(&why));
    };
    let of = Exception::at(call.mem.get(r).own_cell(0));
    let is = Tag::is(call.mem, call.mem.get(of).tag, Tag::at(tag));
    Ok(Value::boolean(is))
}

/// §5.9 getArg(exceptionTag, index).
pub fn argument_of(s: &mut Step<'_, '_>) -> Next {
    const NAME: &str = "Exception.getArg()";
    let r = Exception::at(need!(record_of(s, Class::WasmException, NAME)));
    let Some(tag) = wasm::held(s.mem, s.at(A), Class::WasmTag) else {
        return wrong(s, NAME, "Argument 0 must be a WebAssembly.Tag");
    };
    if s.stage() == 0 {
        return s.convert(Unary::Number, B, 1);
    }
    let index = need!(enforce(s, B, NAME, "Index"));
    let Exception {
        tag: of,
        numbers,
        references,
        ..
    } = *s.mem.get(r);
    if !Tag::is(s.mem, of, Tag::at(tag)) {
        let why = "First argument does not match the exception tag";
        return wrong(s, NAME, why);
    }
    let params = Tag::params(s.mem, s.interpreter.store, of);
    let Some((of, at)) = wasm::places(params, [0, 0]).nth(index as usize) else {
        return too_far(s, NAME, "Index out of range");
    };
    if !of.is_open() {
        return wrong(s, NAME, &format!("Invalid type {}", of.name()));
    }
    let number = numbers.get(s.mem, at).unwrap_or(0);
    let reference = references.get(s.mem, at).unwrap_or(Value::NULL);
    Next::Return(wasm::shown(s.interpreter, s.mem, of, number, reference))
}
