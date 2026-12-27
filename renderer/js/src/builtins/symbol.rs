//! ECMAScript §20.4 Symbol Objects, and §20.3 Boolean Objects.

use crate::builtins::{Call, Constant, ConstantOf, Native, Role, Stop, now, tag};
use crate::convert::To;
use crate::object::{Class, ObjectValue};
use crate::operate::{self, Kind};
use crate::realm::Intrinsic::*;
use crate::store::{CONFIGURABLE, Name};
use crate::text;
use crate::unknown::{self, Question};
use renderer_content::store::{Symbol, SymbolSort};
use renderer_heap::{Mem, Value};

pub const NATIVES: &[Native] = &[
    // §20.4.1.1 Symbol ( [ description ] ).
    now(Global, "Symbol", 0, |call| {
        if call.constructs() {
            return Err(call.type_error("Symbol is not a constructor"));
        }
        let v = call.argument(0);
        let description = match v {
            Value::UNDEFINED => None,
            v => Some(call.interpreter.name_of(call.mem, v)),
        };
        Ok(call.interpreter.new_symbol(call.mem, description, false))
    })
    .takes(To::Any, &[To::MaybeText])
    .constructor(SymbolConstructor, SymbolPrototype),
    // §20.4.2.2 Symbol.for ( key ).
    now(SymbolConstructor, "for", 1, |call| {
        let v = call.argument(0);
        let symbol = Symbol {
            description: Some(call.interpreter.name_of(call.mem, v)),
            sort: SymbolSort::Registered,
        };
        Ok(Value::name(call.interpreter.store.symbol_of(symbol).0))
    })
    .takes(To::Any, &[To::Text]),
    // §20.4.2.6 Symbol.keyFor ( sym ).
    now(SymbolConstructor, "keyFor", 1, |call| {
        let v = call.of_sort(call.argument(0))?;
        let Kind::Symbol(name) = operate::kind(v) else {
            let v = call.interpreter.show(call.mem, v);
            return Err(call.type_error(&format!("{v} is not a symbol")));
        };
        let symbol = call.store().symbol(name);
        let key = symbol
            .description
            .filter(|_| symbol.sort == SymbolSort::Registered);
        Ok(key.map_or(Value::UNDEFINED, |key| Value::name(key.0)))
    }),
    now(SymbolPrototype, "toString", 0, |call| {
        let name = this_symbol(call, "Symbol.prototype.toString")?;
        let text = call.interpreter.show(call.mem, Value::name(name.0));
        Ok(call.text(&text))
    }),
    now(SymbolPrototype, "valueOf", 0, |call| {
        Ok(Value::name(
            this_symbol(call, "Symbol.prototype.valueOf")?.0,
        ))
    }),
    now(SymbolPrototype, "description", 0, |call| {
        let name = this_symbol(call, "Symbol.prototype.description")?;
        let of = call.store().symbol(name).description;
        Ok(of.map_or(Value::UNDEFINED, |name| Value::name(name.0)))
    })
    .getter(),
    now(SymbolPrototype, "@@toPrimitive", 1, |call| {
        let name = this_symbol(call, "Symbol.prototype [ @@toPrimitive ]")?;
        Ok(Value::name(name.0))
    })
    .role(Role::Fixed(CONFIGURABLE)),
    // §20.3.1.1 Boolean ( value ).
    now(Global, "Boolean", 1, |call| {
        let is_true = Question::Truth(call.argument(0));
        let v = unknown::answer(call.interpreter.store, call.mem, is_true, false);
        if !call.constructs() {
            return Ok(v);
        }
        let above = call.prototype(BooleanPrototype)?;
        Ok(call.make(Class::Primitive, above, &[v]))
    })
    .constructor(BooleanConstructor, BooleanPrototype),
    now(BooleanPrototype, "toString", 0, |call| {
        let v = this_boolean(call, "Boolean.prototype.toString")?;
        Ok(operate::to_text(call.mem, Value::boolean(v)))
    }),
    now(BooleanPrototype, "valueOf", 0, |call| {
        this_boolean(call, "Boolean.prototype.valueOf").map(Value::boolean)
    }),
];

pub const CONSTANTS: &[ConstantOf] = &[
    (
        SymbolConstructor,
        "asyncIterator",
        Constant::Symbol(Name::ASYNC_ITERATOR),
        0,
    ),
    (
        SymbolConstructor,
        "hasInstance",
        Constant::Symbol(Name::HAS_INSTANCE),
        0,
    ),
    (
        SymbolConstructor,
        "isConcatSpreadable",
        Constant::Symbol(Name::IS_CONCAT_SPREADABLE),
        0,
    ),
    (
        SymbolConstructor,
        "iterator",
        Constant::Symbol(Name::ITERATOR),
        0,
    ),
    (SymbolConstructor, "match", Constant::Symbol(Name::MATCH), 0),
    (
        SymbolConstructor,
        "matchAll",
        Constant::Symbol(Name::MATCH_ALL),
        0,
    ),
    (
        SymbolConstructor,
        "replace",
        Constant::Symbol(Name::REPLACE),
        0,
    ),
    (
        SymbolConstructor,
        "search",
        Constant::Symbol(Name::SEARCH_SYMBOL),
        0,
    ),
    (
        SymbolConstructor,
        "species",
        Constant::Symbol(Name::SPECIES),
        0,
    ),
    (
        SymbolConstructor,
        "split",
        Constant::Symbol(Name::SPLIT_SYMBOL),
        0,
    ),
    (
        SymbolConstructor,
        "toPrimitive",
        Constant::Symbol(Name::TO_PRIMITIVE),
        0,
    ),
    (
        SymbolConstructor,
        "toStringTag",
        Constant::Symbol(Name::TO_STRING_TAG),
        0,
    ),
    (
        SymbolConstructor,
        "unscopables",
        Constant::Symbol(Name::UNSCOPABLES),
        0,
    ),
    (
        SymbolConstructor,
        "dispose",
        Constant::Symbol(Name::DISPOSE),
        0,
    ),
    (
        SymbolConstructor,
        "asyncDispose",
        Constant::Symbol(Name::ASYNC_DISPOSE),
        0,
    ),
    tag(SymbolPrototype, "Symbol"),
];

/// The primitive value of `this`, a value or the object of one: §20.4.3.4.1 ThisSymbolValue ( value ) and its like.
pub fn this_primitive(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let this = call.known(call.this)?;
    Ok(primitive_of(call.mem, this))
}

/// The value that an object is of, or the value itself.
pub fn primitive_of(mem: &Mem, v: Value) -> Value {
    let own = v.as_object().and_then(|r| {
        let object = mem.get(r);
        let holds = object.is(Class::Primitive) || object.is(Class::Text);
        holds.then(|| object.own_cell(0))
    });
    own.unwrap_or(v)
}

fn this_symbol(call: &mut Call<'_, '_>, method: &str) -> Result<Name, Stop> {
    let v = this_primitive(call)?;
    if let Some(name) = v.as_symbol() {
        return Ok(Name(name));
    }
    Err(call.type_error(&format!("{method} requires that 'this' be a Symbol")))
}

fn this_boolean(call: &mut Call<'_, '_>, method: &str) -> Result<bool, Stop> {
    let v = this_primitive(call)?;
    if let Some(v) = v.as_boolean() {
        return Ok(v);
    }
    Err(call.type_error(&format!("{method} requires that 'this' be a Boolean")))
}

impl crate::interpret::Interpreter<'_> {
    /// The store's name of a text.
    pub fn name_of(&self, mem: &renderer_heap::Mem, v: Value) -> Name {
        match v.as_name() {
            Some(name) => Name(name),
            None => self.store.intern(text::whole(self.store, mem, v)),
        }
    }
}
