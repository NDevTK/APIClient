//! ECMAScript §9.1.1.2 Object Environment Records, of a `with` and of the variables that a direct `eval` declares in a function;
//! and §19.2.1.1 PerformEval ( x, strictCaller, direct ) of a direct one.

use crate::assumed::Assumed;
use crate::builtins::function_::{Compiles, ask_host, read};
use crate::builtins::tail;
use crate::call::Args;
use crate::interpret::{Interpreter, environment_of};
use crate::machine::{A, B, C, D, Next, OWN, Step};
use crate::modules::outermost;
use crate::need;
use crate::object::{Class, Environment, Object, ObjectValue};
use crate::property::Key;
use crate::spot::{self, Sort};
use crate::store::{Name, PLAIN};
use crate::text;
use crate::unknown::{self, Question};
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
            let is_blocked = need!(s.truth(s.at(OWN)));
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
        let given = s.at(A);
        let code = need!(evaluated(s, given)).unwrap_or(given);
        let code = (s.interpreter.store.tables.code_of)(s.mem, code);
        if !text::is_text(code) {
            return Next::Return(code);
        }
        return ask_host(s, (code, given), Compiles::Eval, A, 1);
    }
    if s.stage() == 1 {
        let text = s.at(A);
        let number = |s: &Step<'_, '_>, cell: usize| s.at(cell).as_int().expect("a number") as u32;
        let store = s.interpreter.store;
        let source = store.source_number(number(s, C));
        let around = Around::of(store, source, number(s, D));
        return read(s, text, Entry::Eval(around), OWN, 2);
    }
    let around = environment_of(s.at(B));
    let host = Environment::get(s.mem, outermost(s.mem, around), 0);
    let code = match s.code_read(OWN, host, Value::UNDEFINED) {
        Ok(code) => code,
        Err(error) => return Next::Throw(error),
    };
    let function = s.interpreter.closure(s.mem, code, around, Form::Plain);
    tail(Value::object(function), Value::UNDEFINED, Args::NONE)
}

/// The text that an `eval` is given, whose units may be from outside; any other value is what it gives. Of a value in a JSON text the
/// path is asked which it is.
pub fn evaluated(s: &mut Step<'_, '_>, v: Value) -> Result<Option<Value>, Next> {
    let is_text = Question::Is(v, Sort::Text);
    if spot::of(s.mem, v).is_some() {
        match unknown::fixed(s.interpreter.store, s.mem, is_text) {
            None => return Err(Next::Ask(is_text)),
            Some(false) => return Ok(None),
            Some(true) => {}
        }
    }
    let text = s.assume(v, Assumed::Evaluated)?;
    Ok(Some(text).filter(|v| text::is_text(*v)))
}
