//! ECMAScript §9.1.1.2 Object Environment Records, of a `with` and of the variables that a direct `eval` declares in a function;
//! and §19.2.1.1 PerformEval ( x, strictCaller, direct ) of a direct one.

use crate::assumed::Assumed;
use crate::builtins::function_::read;
use crate::builtins::tail;
use crate::call::Args;
use crate::interpret::{Interpreter, environment_of};
use crate::machine::{A, B, C, D, Next, OWN, Step};
use crate::need;
use crate::object::{Class, Object, ObjectValue};
use crate::operate;
use crate::property::Key;
use crate::store::{Name, PLAIN};
use crate::text;
use renderer_content::code::Form;
use renderer_content::source::{Around, Entry};
use renderer_heap::{Mem, Ref, Value};

/// §9.1.1.2.1 HasBinding ( N ): the object, the name, and whether it is a `with`'s.
pub fn has_name(s: &mut Step<'_, '_>) -> Next {
    let (object, name) = (s.at(A), s.key(B));
    match s.stage() {
        0 => s.has(s.object(A), name, OWN, 1),
        1 if s.at(OWN) == Value::FALSE || s.at(C) == Value::FALSE => Next::Return(s.at(OWN)),
        1 => s.get_name(object, Name::UNSCOPABLES, OWN, 2),
        2 if s.at(OWN).as_object().is_some() => s.get(s.at(OWN), name, OWN, 3),
        2 => Next::Return(Value::TRUE),
        _ => {
            let is_blocked = operate::truthy(s.interpreter.store, s.mem, s.at(OWN));
            s.return_boolean(!is_blocked)
        }
    }
}

/// §7.1.18 ToObject ( argument ) of what stands in the parentheses of a `with`.
pub fn object_of(s: &mut Step<'_, '_>) -> Next {
    let v = s.at(A);
    if v == Value::UNDEFINED || v == Value::NULL {
        return s.type_error("Cannot convert undefined or null to object");
    }
    let object = need!(s.to_object(v, "with"));
    Next::Return(Value::object(object))
}

impl Interpreter<'_> {
    /// Declares a variable in the object in the cell, which is made in the place of a hole.
    pub fn declare_name(&mut self, mem: &mut Mem, object: Value, name: Name) -> Value {
        let object = object.as_object().unwrap_or_else(|| {
            let shape = self.roots[0];
            Object::make(mem, Class::Ordinary, shape, Ref::NONE, 4).0
        });
        let key = Key::Name(name);
        if self.own(mem, object, key).is_none() {
            self.define_own(mem, object, key, Value::UNDEFINED, PLAIN);
        }
        Value::object(object)
    }
}

/// A direct `eval`: what is evaluated, the environment and the code around the call, and the call's number in the source.
///
/// Residual: an unknown text is evaluated as the text at hand. The diff that asks for the parts of a text that the parser sees apart
/// forks here; until then the record of the path says that it assumed the text.
pub fn evaluate(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        let text = s.at(A);
        let known = need!(evaluated(s, text));
        if !text::is_text(known) {
            return Next::Return(text);
        }
        let number = |s: &Step<'_, '_>, cell: usize| s.at(cell).as_int().expect("a number") as u32;
        let store = s.interpreter.store;
        let source = store.source_number(number(s, C));
        let around = Around::of(store, source, number(s, D));
        return read(s, known, Entry::Eval(around), OWN, 1);
    }
    let code = match s.code_read(OWN) {
        Ok(code) => code,
        Err(error) => return Next::Throw(error),
    };
    let around = environment_of(s.at(B));
    let function = s.interpreter.closure(s.mem, code, around, Form::Plain);
    tail(Value::object(function), Value::UNDEFINED, Args::NONE)
}

/// What an `eval` is given, where it is a text whose units may be from outside.
pub fn evaluated(s: &mut Step<'_, '_>, v: Value) -> Result<Value, Next> {
    s.assume(v, Assumed::Evaluated)
}
