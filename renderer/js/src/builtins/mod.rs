//! The built-in functions, in tables: whose property each is, what it wants its arguments converted to, and the function
//! that runs it, in one step or as a machine.

use crate::assumed::Assumed;
use crate::call::{Args, Invoke};
use crate::convert::{self, To, Unary};
use crate::interpret::{Interpreter, Leave, Rest};
use crate::machine::{Machine, Next, Operands, Step};
use crate::map::Map;
use crate::object::{Class, Object, ObjectValue, function};
use crate::operate::{self, Fault};
use crate::property::{Got, Key, Property};
use crate::realm::{INTRINSICS, Intrinsic};
use crate::spot::Sort;
use crate::store::{CONFIGURABLE, Name, ShapeId, Store};
use crate::unknown;
use renderer_content::store as content;
use renderer_heap::{Mem, Ref, Value};
use std::any::Any;
use std::ops::Range;

pub mod array;
pub mod array_async;
pub mod atomics;
pub mod base64;
pub mod buffer;
mod call_site;
pub mod date;
pub mod dispose;
pub mod error;
pub mod function_;
pub mod global;
pub mod helper;
pub mod intl;
pub mod iterator;
pub mod json;
pub mod map;
pub mod number;
pub mod object;
pub mod promise;
pub mod reflect;
pub mod regexp;
pub mod sets;
pub mod sum;
pub mod symbol;
pub mod temporal;
pub mod text;
pub mod typed_array;
pub mod wasm;
mod wasm_thrown;

/// A built-in function that takes one step.
pub type Now = fn(&mut Call<'_, '_>) -> Result<Value, Stop>;

#[derive(Clone, Copy)]
pub enum Run {
    Now(Now),
    /// A machine with this many cells of its own.
    Steps(u8, fn(&mut Step<'_, '_>) -> Next),
    /// One step where that suffices, and otherwise a machine.
    Quick(Quick, u8, fn(&mut Step<'_, '_>) -> Next),
    /// One that only calls another: that call, where nothing has to be asked or run for it, and otherwise a machine.
    Passes(Passes, u8, fn(&mut Step<'_, '_>) -> Next),
}

/// None where the machine has to do it, which then does all of it: nothing was changed. What the machine is charged for it takes last, by
/// `Interpreter::spend`.
pub type Quick = fn(&mut Call<'_, '_>) -> Option<Value>;
pub type Passes = fn(&mut Interpreter<'_>, &mut Mem, &Invoke) -> Option<Invoke>;

/// What a function is to its home.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Method,
    /// A method whose property has these attributes.
    Fixed(u8),
    Getter,
    Setter,
    /// A constructor, which is a property of the global object, and its `prototype`.
    Constructor(Option<Home>),
    /// A constructor whose `prototype` does not name it: Web IDL §3.7.2 Legacy factory functions.
    Factory(Home),
    /// One that is no property of its home.
    Abstract(Option<Home>),
    /// Nobody's property, and with an empty name.
    Loose,
    /// The property of an object that is made later.
    Later,
}

/// The number of an object that a realm makes for itself: an `Intrinsic`, and from [`crate::realm::HOMES`] on those of the
/// tables that other crates give.
pub type Home = u16;

#[derive(Clone, Copy)]
pub struct Native {
    pub home: Home,
    pub name: &'static str,
    pub length: u8,
    pub role: Role,
    /// The intrinsic it is, if algorithms ask for it.
    pub is: Option<Home>,
    /// What `this`, the arguments and those behind them are converted to before it runs. One that converts any gives a
    /// result that follows from them alone.
    pub this: To,
    pub takes: &'static [To],
    pub rest: To,
    /// Whether it finds units of `this`, a text, by their places: one in pieces is laid flat before.
    pub reads_units: bool,
    /// The sort of every value it gives, where that is one.
    pub gives: Option<Sort>,
    /// What the function reads with [`Call::data`] or [`Step::data`], where many share one `run`.
    pub data: u16,
    pub run: Run,
    /// What it gives for what is of the right sort already, the same that `run` does, or none where that has to be asked.
    pub short: Option<Short>,
    /// The kinds of realm that have it, as bits: see `Realm::kind`.
    pub kinds: u8,
}

/// Of `this` and the arguments.
pub type Short = fn(&Store, &Mem, Value, &[Value]) -> Option<Value>;

/// Arguments that a built-in has converted before it runs.
pub const CONVERTED: usize = 4;

pub const fn now(home: Intrinsic, name: &'static str, length: u8, run: Now) -> Native {
    Native::of(home as Home, name, length, Run::Now(run))
}

pub const fn steps(
    home: Intrinsic,
    name: &'static str,
    length: u8,
    own: u8,
    run: fn(&mut Step<'_, '_>) -> Next,
) -> Native {
    Native::of(home as Home, name, length, Run::Steps(own, run))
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
    Native::of(home as Home, name, length, Run::Quick(first, own, run))
}

/// A machine that is not started where it is only a call of another function.
pub const fn passing(
    home: Intrinsic,
    name: &'static str,
    length: u8,
    first: Passes,
    own: u8,
    run: fn(&mut Step<'_, '_>) -> Next,
) -> Native {
    Native::of(home as Home, name, length, Run::Passes(first, own, run))
}

impl Native {
    pub const fn of(home: Home, name: &'static str, length: u8, run: Run) -> Native {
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
            gives: None,
            data: 0,
            run,
            short: None,
            kinds: u8::MAX,
        }
    }

    pub const fn only_in(mut self, kinds: u8) -> Native {
        self.kinds = kinds;
        self
    }

    pub const fn short(mut self, short: Short) -> Native {
        self.short = Some(short);
        self
    }

    pub const fn role(mut self, role: Role) -> Native {
        self.role = role;
        self
    }

    pub const fn is(mut self, is: Intrinsic) -> Native {
        self.is = Some(is as Home);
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

    pub const fn gives(mut self, sort: Sort) -> Native {
        self.gives = Some(sort);
        self
    }

    pub const fn data(mut self, data: u16) -> Native {
        self.data = data;
        self
    }

    pub const fn getter(self) -> Native {
        self.role(Role::Getter)
    }

    pub const fn constructor(self, is: Intrinsic, prototype: Intrinsic) -> Native {
        self.role(Role::Constructor(Some(prototype as Home))).is(is)
    }

    pub fn constructs(&self) -> bool {
        matches!(
            self.role,
            Role::Constructor(_) | Role::Abstract(_) | Role::Factory(_)
        )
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
    /// The object of a home.
    Home(Home),
    /// What another property is.
    Same(Intrinsic, &'static str),
    /// The same of an object that another crate's table made.
    SameAs(Home, &'static str),
}

pub type ConstantOf = (Intrinsic, &'static str, Constant, u8);

/// %Function.prototype%, which does nothing.
pub const NOTHING: u32 = 0;

/// An object that a realm makes, and the one that is its prototype and stands before it, or none.
#[derive(Clone, Copy)]
pub struct Made {
    pub class: Class,
    pub above: Option<Home>,
}

/// The names of a legacy platform object's properties that script writes.
pub enum Names {
    /// The keys of a map.
    Of(Ref<Map>),
    /// These few.
    Are(Vec<Name>),
    /// These, which no enumeration shows: Web IDL's [LegacyUnenumerableNamedProperties].
    Hidden(Vec<Name>),
}

/// What an object of `Class::Platform` has beside its properties: Web IDL §3.9 Legacy platform objects.
#[derive(Clone, Copy)]
pub struct Exotic {
    pub own: fn(&mut Interpreter<'_>, &mut Mem, Ref<Object>, Key) -> Option<Property>,
    /// How many array indices it has.
    pub indices: fn(&mut Interpreter<'_>, &mut Mem, Ref<Object>) -> u32,
    /// Its named properties, if script may write them.
    pub names: fn(&Interpreter<'_>, &Mem, Ref<Object>) -> Option<Names>,
    /// The function that reads the property of this name, or the one that writes it, given the value: none where the property is
    /// an ordinary one.
    pub reads: fn(&mut Interpreter<'_>, &mut Mem, Ref<Object>, Key) -> Option<Value>,
    pub writes: fn(&mut Interpreter<'_>, &mut Mem, Ref<Object>, Key) -> Option<Value>,
    /// The function that a call of an object with [[IsHTMLDDA]] runs, with the object as `this`.
    pub calls: fn(&mut Interpreter<'_>, &mut Mem, Ref<Object>) -> Value,
    /// Whether nobody defines or writes a property of this key, of one that has no function in `writes`: Web IDL §3.9.3
    /// [[DefineOwnProperty]].
    pub keeps: fn(&mut Interpreter<'_>, &mut Mem, Ref<Object>, Key) -> bool,
    /// Takes away a property that `own` answers.
    pub deletes: fn(&mut Interpreter<'_>, &mut Mem, Ref<Object>, Key) -> bool,
}

/// What a realm is made of. ECMAScript's part is there by itself, and each crate with interfaces of its own adds to it.
pub struct Tables {
    pub homes: Vec<Made>,
    pub natives: Vec<Native>,
    pub constants: Vec<(Home, &'static str, Constant, u8)>,
    /// The class of the global object, and the prototype that it has in each kind of realm, which stands behind it.
    pub global: (Class, Vec<(u8, Home)>),
    /// The names of an object's property %Symbol.unscopables%.
    pub unscopables: Vec<(Home, Vec<&'static str>)>,
    pub exotic: Exotic,
    /// The number of the function that a module's `import.meta` has as `resolve`, made with what its text was loaded as.
    pub resolve: Option<u32>,
    /// The machines that ask in which realm the script stands that called them, by their numbers: see `Interpreter::caller`.
    pub asks_caller: Range<i32>,
    /// The code that an object is to `eval` and to `Function`, as a trusted script is, or the value again.
    pub code_of: fn(&Mem, Value) -> Value,
    /// §19.2.1.2 HostEnsureCanCompileStrings, where the crate has one: it is given the text, what asks, a `Compiles`, and the object that
    /// `code_of` had the text of, and returns the text that is compiled in its place, or throws. For WebAssembly there is no text, and it
    /// returns undefined or the directive that forbids it.
    pub may_compile: Option<Machine>,
    /// What the crate that added to the tables keeps beside them.
    pub more: Box<dyn Any + Send + Sync>,
    /// What each interpreter keeps for that crate: the scratch of its machines, and nothing of any world.
    pub thread: fn(&Store) -> Box<dyn Any + Send>,
}

impl Tables {
    pub fn new() -> Tables {
        let natives = [
            global::NATIVES,
            object::NATIVES,
            function_::NATIVES,
            error::NATIVES,
            call_site::NATIVES,
            symbol::NATIVES,
            helper::NATIVES,
            iterator::NATIVES,
            array::NATIVES,
            text::NATIVES,
            number::NATIVES,
            map::NATIVES,
            dispose::NATIVES,
            sets::NATIVES,
            sum::NATIVES,
            reflect::NATIVES,
            promise::NATIVES,
            regexp::NATIVES,
            json::NATIVES,
            date::NATIVES,
            buffer::NATIVES,
            atomics::NATIVES,
            typed_array::NATIVES,
            base64::NATIVES,
            intl::NATIVES,
            wasm::NATIVES,
        ];
        let constants = [
            global::CONSTANTS,
            error::CONSTANTS,
            symbol::CONSTANTS,
            helper::CONSTANTS,
            iterator::CONSTANTS,
            array::CONSTANTS,
            text::CONSTANTS,
            number::CONSTANTS,
            map::CONSTANTS,
            dispose::CONSTANTS,
            reflect::CONSTANTS,
            promise::CONSTANTS,
            regexp::CONSTANTS,
            json::CONSTANTS,
            date::CONSTANTS,
            buffer::CONSTANTS,
            atomics::CONSTANTS,
            typed_array::CONSTANTS,
            intl::CONSTANTS,
            wasm::CONSTANTS,
            temporal::CONSTANTS,
        ];
        let made = |&(this, class, above): &(Intrinsic, Class, Intrinsic)| Made {
            class,
            above: (this != above).then_some(above as Home),
        };
        let constant =
            |&(home, name, value, attributes): &ConstantOf| (home as Home, name, value, attributes);
        Tables {
            homes: INTRINSICS.iter().map(made).collect(),
            natives: [natives.concat(), temporal::natives()].concat(),
            constants: constants.concat().iter().map(constant).collect(),
            global: (
                Class::Ordinary,
                vec![(u8::MAX, Intrinsic::ObjectPrototype as Home)],
            ),
            unscopables: vec![(Intrinsic::ArrayPrototype as Home, UNSCOPABLES.to_vec())],
            exotic: Exotic {
                own: |_, _, _, _| None,
                indices: |_, _, _| 0,
                names: |_, _, _| None,
                reads: |_, _, _, _| None,
                writes: |_, _, _, _| None,
                calls: |_, _, _| Value::UNDEFINED,
                keeps: |_, _, _, _| false,
                deletes: |_, _, _, _| false,
            },
            resolve: None,
            asks_caller: 0..0,
            code_of: |_, v| v,
            may_compile: None,
            more: Box::new(()),
            thread: |_| Box::new(()),
        }
    }

    #[inline]
    pub fn native(&self, number: u32) -> &Native {
        &self.natives[number as usize]
    }

    /// The number of the function that is nobody's property of this name.
    pub fn number_of(&self, name: &str) -> u32 {
        let is_loose = |role| matches!(role, Role::Loose | Role::Abstract(None));
        let is_it = |native: &Native| is_loose(native.role) && native.name == name;
        let at = self.natives.iter().position(is_it);
        at.unwrap_or_else(|| panic!("no loose function is called {name}")) as u32
    }

    pub fn stepped(&self, number: u32) -> fn(&mut Step<'_, '_>) -> Next {
        match self.native(number).run {
            Run::Steps(_, run) | Run::Quick(_, _, run) | Run::Passes(_, _, run) => run,
            Run::Now(_) => unreachable!("a built-in of one step has no frame"),
        }
    }

    pub fn own_cells(&self, number: u32) -> usize {
        match self.native(number).run {
            Run::Steps(own, _) | Run::Quick(_, own, _) | Run::Passes(_, own, _) => own as usize,
            Run::Now(_) => 0,
        }
    }

    /// Whether a built-in function may take one step and no machine.
    pub fn is_now(&self, object: &Object) -> bool {
        debug_assert!(object.is(Class::Native), "asked of a built-in");
        let number = object.own_cell(function::CODE).as_int();
        let native = self.native(number.expect("its number") as u32);
        matches!(native.run, Run::Now(_) | Run::Quick(..))
    }

    /// The names of the functions, as their `name` says: ECMAScript §18 ECMAScript Standard Built-in Objects.
    pub fn names(&self, store: &content::Store) -> Vec<Name> {
        let name = |native: &Native| {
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
        self.natives.iter().map(name).collect()
    }
}

impl Default for Tables {
    fn default() -> Tables {
        Tables::new()
    }
}

/// ECMAScript §23.1.3.41 Array.prototype [ %Symbol.unscopables% ].
const UNSCOPABLES: &[&str] = &[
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
    /// Two texts as one.
    pub fn join(&mut self, left: Value, right: Value) -> Result<Value, Stop> {
        let joined = crate::text::join(self.interpreter.store, self.mem, left, right);
        joined.map_err(|fault| self.fault(fault))
    }

    /// A conversion in one step, or none where it runs code of the page, asks the path or throws.
    pub fn convert(&mut self, how: Unary, v: Value) -> Option<Value> {
        let is_unknown = unknown::as_unknown(v).is_some();
        (!is_unknown).then(|| convert::at_once(self.interpreter.store, self.mem, how, v).ok())?
    }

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

    /// `Native::data` of the function.
    pub fn data(&self) -> u16 {
        let number = self.mem.get(self.callee).own_cell(function::CODE).as_int();
        let number = number.expect("a built-in's number") as u32;
        self.store().tables.native(number).data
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

    /// The value, or one of an unknown's sort, for what does the same with every primitive value of the sort.
    pub fn of_sort(&mut self, v: Value) -> Result<Value, Stop> {
        match unknown::known(self.mem, v).or_else(|| unknown::of_sort(self.mem, v)) {
            Some(v) => Ok(v),
            None => self.known(v),
        }
    }

    /// The value, or an unknown's example, which the path then assumed.
    pub fn known(&mut self, v: Value) -> Result<Value, Stop> {
        self.known_as(v, Assumed::Looked)
    }

    /// The same, for `what` it is that looks.
    pub fn known_as(&mut self, v: Value, what: Assumed) -> Result<Value, Stop> {
        let known = what.of(self.mem, self.interpreter.path, v);
        known.ok_or(Stop::Gap(what.words()))
    }

    pub fn truthy(&mut self, v: Value) -> Result<bool, Stop> {
        let v = self.known(v)?;
        let is = operate::truthy(self.interpreter.store, self.mem, v);
        Ok(is.expect("a value that is known"))
    }

    /// `this` as an object of the class: ECMAScript §10.1.15 RequireInternalSlot ( O, internalSlot ).
    pub fn this_of(&mut self, class: Class, method: &str) -> Result<Ref<Object>, Stop> {
        // No unknown is an object of the engine's own.
        let this = unknown::known(self.mem, self.this).unwrap_or(self.this);
        if let Some(r) = this.as_object().filter(|r| self.mem.get(*r).is(class)) {
            return Ok(r);
        }
        let this = self.interpreter.show(self.mem, this);
        let text = format!("Method {method} called on incompatible receiver {this}");
        Err(self.type_error(&text))
    }

    /// ECMAScript §10.1.13 OrdinaryCreateFromConstructor ( constructor, intrinsicDefaultProto ) as the last thing that a constructor does, of a
    /// class with one or two cells of its own.
    pub fn make_under<const N: usize>(
        &mut self,
        class: Class,
        own: [Value; N],
    ) -> Result<Value, Stop> {
        let from = self.new_target.as_object();
        let from = from.expect("a constructor that `new` calls");
        let default = (self.interpreter).class_above(self.mem, self.callee, self.new_target);
        let key = Key::Name(Name::PROTOTYPE);
        let above = match self.interpreter.get(self.mem, from, key) {
            Got::Value(v) => v.as_object().unwrap_or(default),
            Got::Absent => default,
            // A getter or a proxy gives it.
            _ => {
                let first = own.first().copied().unwrap_or(Value::HOLE);
                let second = own.get(1).copied().unwrap_or(Value::HOLE);
                let (callee, class) = (Value::object(self.callee), Value::int(class as i32));
                let given = [callee, self.new_target, class, first, second];
                return Err(Stop::Run(
                    Machine::MakeUnder,
                    crate::machine::operands(given),
                ));
            }
        };
        Ok(self.make(class, above, &own))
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

/// The rest of `Call::make_under`: the constructor, new.target, the class's number and its own cells.
pub fn make_under(s: &mut Step<'_, '_>) -> Next {
    use crate::machine::{A, B, C, D, OWN};
    if s.stage() == 0 {
        return s.get_name(s.at(B), Name::PROTOTYPE, OWN, 1);
    }
    let above = s.at(OWN).as_object();
    let above = above.unwrap_or_else(|| s.interpreter.class_above(s.mem, s.object(A), s.at(B)));
    let class = Class::of(s.number(C) as u8);
    let own = [s.at(D), s.at(D + 1)];
    let own = &own[..class.own() as usize];
    Next::Return(Value::object(
        s.interpreter.object_of(s.mem, class, above, own),
    ))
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
        let shape = ShapeId::root(class.own());
        let (r, object) = Object::make(mem, class, shape, above, own.len() + 1);
        object.fill(own);
        r
    }

    /// A built-in that is nobody's property, made with a value.
    pub fn loose(&self, mem: &mut Mem, name: &str, with: Value) -> Value {
        Value::object(self.native(mem, self.store.tables.number_of(name), with))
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
