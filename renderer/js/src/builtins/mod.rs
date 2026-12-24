//! The built-in functions, in tables: whose property each is, what it wants its arguments converted to, and the function
//! that runs it, in one step or as a machine.

use crate::call::{Args, Invoke};
use crate::convert::To;
use crate::interpret::{Interpreter, Leave, Rest};
use crate::machine::{Machine, Next, Operands, Step};
use crate::object::{Class, Object, ObjectValue, function};
use crate::operate::{self, Fault};
use crate::property::{Got, Key};
use crate::realm::Intrinsic;
use crate::store::{CONFIGURABLE, Name};
use crate::unknown::as_unknown;
use renderer_content::store::Store;
use renderer_heap::{Mem, Ref, Value};
use std::sync::LazyLock;

pub mod array;
pub mod date;
pub mod error;
pub mod function_;
pub mod global;
pub mod iterator;
pub mod json;
pub mod map;
pub mod number;
pub mod object;
pub mod promise;
pub mod reflect;
pub mod regexp;
pub mod symbol;
pub mod text;
pub mod typed_array;

/// A built-in function that takes one step.
pub type Now = fn(&mut Call<'_, '_>) -> Result<Value, Stop>;

#[derive(Clone, Copy)]
pub enum Run {
    Now(Now),
    /// A machine with this many cells of its own.
    Steps(u8, fn(&mut Step<'_, '_>) -> Next),
    /// One step where that suffices, and otherwise a machine.
    Quick(Quick, u8, fn(&mut Step<'_, '_>) -> Next),
}

/// None where the machine has to do it.
pub type Quick = fn(&mut Call<'_, '_>) -> Option<Value>;

/// What a function is to its home.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Method,
    /// A method whose property has these attributes.
    Fixed(u8),
    Getter,
    Setter,
    /// A constructor, which is a property of the global object, and its `prototype`.
    Constructor(Option<Intrinsic>),
    /// One that is no property of its home.
    Abstract(Option<Intrinsic>),
    /// Nobody's property.
    Loose,
}

pub struct Native {
    pub home: Intrinsic,
    pub name: &'static str,
    pub length: u8,
    pub role: Role,
    /// The intrinsic it is, if algorithms ask for it.
    pub is: Option<Intrinsic>,
    /// What `this`, the arguments and those behind them are converted to before it runs. One that converts any gives a
    /// result that follows from them alone.
    pub this: To,
    pub takes: &'static [To],
    pub rest: To,
    /// Whether it finds units of `this`, a text, by their places: one in pieces is laid flat before.
    pub reads_units: bool,
    pub run: Run,
}

/// Arguments that a built-in has converted before it runs.
pub const CONVERTED: usize = 4;

pub const fn now(home: Intrinsic, name: &'static str, length: u8, run: Now) -> Native {
    define(home, name, length, Run::Now(run))
}

pub const fn steps(
    home: Intrinsic,
    name: &'static str,
    length: u8,
    own: u8,
    run: fn(&mut Step<'_, '_>) -> Next,
) -> Native {
    define(home, name, length, Run::Steps(own, run))
}

/// A machine that is not started where one step suffices.
pub const fn quick(
    home: Intrinsic,
    name: &'static str,
    length: u8,
    first: Quick,
    own: u8,
    run: fn(&mut Step<'_, '_>) -> Next,
) -> Native {
    define(home, name, length, Run::Quick(first, own, run))
}

const fn define(home: Intrinsic, name: &'static str, length: u8, run: Run) -> Native {
    Native {
        home,
        name,
        length,
        role: Role::Method,
        is: None,
        this: To::Any,
        takes: &[],
        rest: To::Any,
        reads_units: false,
        run,
    }
}

impl Native {
    pub const fn role(mut self, role: Role) -> Native {
        self.role = role;
        self
    }

    pub const fn is(mut self, is: Intrinsic) -> Native {
        self.is = Some(is);
        self
    }

    pub const fn takes(mut self, this: To, takes: &'static [To]) -> Native {
        assert!(
            takes.len() <= CONVERTED,
            "more conversions than a call has room for"
        );
        self.this = this;
        self.takes = takes;
        self
    }

    pub const fn rest(mut self, rest: To) -> Native {
        self.rest = rest;
        self
    }

    pub const fn reads_units(mut self) -> Native {
        self.reads_units = true;
        self
    }

    pub const fn getter(self) -> Native {
        self.role(Role::Getter)
    }

    pub const fn constructor(self, is: Intrinsic, prototype: Intrinsic) -> Native {
        self.role(Role::Constructor(Some(prototype))).is(is)
    }

    pub fn constructs(&self) -> bool {
        matches!(self.role, Role::Constructor(_) | Role::Abstract(_))
    }

    /// Whether the result follows from what the arguments are converted to and has no effect.
    pub fn is_pure(&self) -> bool {
        self.this != To::Any || !self.takes.is_empty() || self.rest != To::Any
    }
}

/// The value of a property that is no function.
#[derive(Clone, Copy)]
pub enum Constant {
    Number(f64),
    Text(&'static str),
    Undefined,
    Symbol(Name),
    Object(Intrinsic),
    /// What another property is.
    Same(Intrinsic, &'static str),
}

pub type ConstantOf = (Intrinsic, &'static str, Constant, u8);

/// %Function.prototype%, which does nothing.
pub const NOTHING: u32 = 0;
static ALL: LazyLock<Vec<&'static Native>> = LazyLock::new(|| {
    [
        global::NATIVES,
        object::NATIVES,
        function_::NATIVES,
        error::NATIVES,
        symbol::NATIVES,
        iterator::NATIVES,
        array::NATIVES,
        text::NATIVES,
        number::NATIVES,
        map::NATIVES,
        reflect::NATIVES,
        promise::NATIVES,
        regexp::NATIVES,
        json::NATIVES,
        date::NATIVES,
    ]
    .into_iter()
    .flatten()
    .collect()
});

pub fn all() -> impl Iterator<Item = &'static Native> {
    ALL.iter().copied()
}

pub fn constants() -> impl Iterator<Item = &'static ConstantOf> {
    [
        global::CONSTANTS,
        error::CONSTANTS,
        symbol::CONSTANTS,
        iterator::CONSTANTS,
        array::CONSTANTS,
        text::CONSTANTS,
        number::CONSTANTS,
        map::CONSTANTS,
        reflect::CONSTANTS,
        promise::CONSTANTS,
        regexp::CONSTANTS,
        json::CONSTANTS,
        date::CONSTANTS,
    ]
    .into_iter()
    .flatten()
}

/// ECMAScript §23.1.3.41 Array.prototype [ %Symbol.unscopables% ].
pub const UNSCOPABLES: &[&str] = &[
    "at",
    "copyWithin",
    "entries",
    "fill",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flat",
    "flatMap",
    "includes",
    "keys",
    "toReversed",
    "toSorted",
    "toSpliced",
    "values",
];

pub fn native(number: u32) -> &'static Native {
    ALL[number as usize]
}

/// The number of the function that is nobody's property of this name.
pub fn number_of(name: &str) -> u32 {
    let at = ALL.iter().position(|native| {
        matches!(native.role, Role::Loose | Role::Abstract(_)) && native.name == name
    });
    at.unwrap_or_else(|| panic!("no function beside the global object is called {name}")) as u32
}

pub fn stepped(number: u32) -> fn(&mut Step<'_, '_>) -> Next {
    match native(number).run {
        Run::Steps(_, run) | Run::Quick(_, _, run) => run,
        Run::Now(_) => unreachable!("a built-in of one step has no frame"),
    }
}

pub fn own_cells(number: u32) -> usize {
    match native(number).run {
        Run::Steps(own, _) | Run::Quick(_, own, _) => own as usize,
        Run::Now(_) => 0,
    }
}

/// Whether a built-in function may take one step and no machine.
pub fn is_now(object: &Object) -> bool {
    debug_assert!(object.is(Class::Native), "asked of a built-in");
    let number = object.own_cell(function::CODE).as_int();
    matches!(
        native(number.expect("its number") as u32).run,
        Run::Now(_) | Run::Quick(..)
    )
}

/// The names of the functions, as their `name` says: ECMAScript §18 ECMAScript Standard Built-in Objects.
pub fn names(store: &Store) -> Vec<Name> {
    let name = |native: &&Native| {
        let name = match native.name.strip_prefix("@@") {
            Some(symbol) => format!("[Symbol.{symbol}]"),
            None => native.name.to_owned(),
        };
        store.name(&match native.role {
            Role::Getter => format!("get {name}"),
            Role::Setter => format!("set {name}"),
            Role::Loose => String::new(),
            _ => name,
        })
    };
    ALL.iter().map(name).collect()
}

/// Why a built-in of one step gives no value.
pub enum Stop {
    Throw(Value),
    Gap(&'static str),
    Run(Machine, Operands),
    Invoke(Invoke),
}

impl Stop {
    pub fn leave(self) -> Leave {
        match self {
            Stop::Throw(value) => Leave::Throw(value),
            Stop::Gap(gap) => Leave::Rest(Rest::Gap(gap)),
            Stop::Run(machine, given) => Leave::Call(machine, given),
            Stop::Invoke(call) => Leave::Invoke(call),
        }
    }
}

/// What a built-in of one step is given.
pub struct Call<'a, 's> {
    pub interpreter: &'a mut Interpreter<'s>,
    pub mem: &'a mut Mem,
    pub this: Value,
    pub arguments: &'a [Value],
    pub new_target: Value,
    pub callee: Ref<Object>,
    /// What the function was made with.
    pub with: Value,
}

impl Call<'_, '_> {
    #[inline]
    pub fn argument(&self, i: usize) -> Value {
        self.arguments.get(i).copied().unwrap_or(Value::UNDEFINED)
    }

    /// An argument that was converted to a number.
    pub fn number(&self, i: usize) -> f64 {
        self.argument(i)
            .as_number()
            .expect("an argument that was converted to a number")
    }

    pub fn store(&self) -> &'_ crate::store::Store {
        self.interpreter.store
    }

    pub fn error(&mut self, of: Intrinsic, text: &str) -> Stop {
        Stop::Throw(self.interpreter.error(self.mem, of, text))
    }

    pub fn type_error(&mut self, text: &str) -> Stop {
        self.error(Intrinsic::TypeErrorPrototype, text)
    }

    pub fn range_error(&mut self, text: &str) -> Stop {
        self.error(Intrinsic::RangeErrorPrototype, text)
    }

    pub fn fault(&mut self, fault: Fault) -> Stop {
        match self.interpreter.fault(self.mem, fault) {
            Ok(thrown) => Stop::Throw(thrown),
            Err(gap) => Stop::Gap(gap),
        }
    }

    /// The value, if the path knows it.
    pub fn known(&self, v: Value) -> Result<Value, Stop> {
        if as_unknown(v).is_some() {
            return Err(Stop::Gap("a built-in function looks at an unknown"));
        }
        Ok(v)
    }

    pub fn truthy(&self, v: Value) -> Result<bool, Stop> {
        let v = self.known(v)?;
        Ok(operate::truthy(self.interpreter.store, self.mem, v))
    }

    /// `this` as an object of the class: ECMAScript §10.1.15 RequireInternalSlot ( O, internalSlot ).
    pub fn this_of(&mut self, class: Class, method: &str) -> Result<Ref<Object>, Stop> {
        let this = self.known(self.this)?;
        if let Some(r) = this.as_object().filter(|r| self.mem.get(*r).is(class)) {
            return Ok(r);
        }
        let this = self.interpreter.show(self.mem, this);
        let text = format!("Method {method} called on incompatible receiver {this}");
        Err(self.type_error(&text))
    }

    /// ECMAScript §10.1.13 OrdinaryCreateFromConstructor ( constructor, intrinsicDefaultProto ): the prototype.
    ///
    /// Residual: a `prototype` that is a getter or that a proxy answers is not asked. The diff that reads it as a step of
    /// every constructor calls it; until then such a new.target stops the path by name.
    pub fn prototype(&mut self, default: Intrinsic) -> Result<Ref<Object>, Stop> {
        let default = self.interpreter.intrinsic(self.mem, default);
        let Some(from) = self.new_target.as_object() else {
            return Ok(default);
        };
        let key = Key::Name(Name::PROTOTYPE);
        match self.interpreter.get(self.mem, from, key) {
            Got::Value(v) => Ok(v.as_object().unwrap_or(default)),
            Got::Absent => Ok(default),
            _ => Err(Stop::Gap("a new.target whose `prototype` runs code")),
        }
    }

    pub fn constructs(&self) -> bool {
        self.new_target != Value::UNDEFINED
    }

    /// A new object of a class whose own cells are these.
    pub fn make(&mut self, class: Class, above: Ref<Object>, own: &[Value]) -> Value {
        Value::object(self.interpreter.object_of(self.mem, class, above, own))
    }

    pub fn text(&mut self, text: &str) -> Value {
        crate::text::of_str(self.mem, text)
    }
}

impl Interpreter<'_> {
    /// A new object of a class whose own cells are these.
    pub fn object_of(
        &self,
        mem: &mut Mem,
        class: Class,
        above: Ref<Object>,
        own: &[Value],
    ) -> Ref<Object> {
        debug_assert_eq!(own.len(), class.own() as usize, "each cell of the class");
        let shape = self.store.root(class.own());
        let (r, object) = Object::make(mem, class, shape, above, own.len() + 1);
        object.fill(own);
        r
    }

    /// A built-in that is nobody's property, made with a value.
    pub fn loose(&self, mem: &mut Mem, name: &str, with: Value) -> Value {
        Value::object(self.native(mem, number_of(name), with))
    }
}

/// `toStringTag` of a prototype.
pub const fn tag(of: Intrinsic, text: &'static str) -> ConstantOf {
    (of, "@@toStringTag", Constant::Text(text), CONFIGURABLE)
}

/// A call of a function with what a built-in was given.
pub fn tail(callee: Value, this: Value, arguments: Args) -> Next {
    Next::Tail(Invoke {
        callee,
        this,
        new_target: Value::UNDEFINED,
        arguments,
    })
}
