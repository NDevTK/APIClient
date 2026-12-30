//! Built-ins and the engine's own algorithms that call the page or walk what a page can grow, as step machines. A machine
//! has a frame on the world's stack like a function: its operands, how far it is and what it made so far lie there, so
//! a fork copies it, a park keeps it and any thread goes on with it. The interpreter's loop drives it, charges what it
//! says it did and rests when the work given is done.

use crate::assumed::Assumed;
use crate::builtins::{self, typed_array};
use crate::call::{self, Args, Invoke};
use crate::convert;
use crate::environment;
use crate::generator;
use crate::interpret::{Interpreter, Leave};
use crate::iterate;
use crate::keys;
use crate::modules;
use crate::object::{Class, Object, ObjectValue, Row, tag};
use crate::operate::{self, Fault, Kind};
use crate::property::{Descriptor, Got, Key, Put};
use crate::proxy;
use crate::reads;
use crate::realm::Intrinsic;
use crate::spot::{self, Sort, Spot};
use crate::store::{Name, PLAIN, Store};
use crate::text::{self, Laying, PIECE};
use crate::trace::{Of, Trace};
use crate::unknown::{self, Question, as_unknown};
use crate::wasm;
use renderer_base::{Text, Work};
use renderer_content::code::{Compare, Reg};
use renderer_content::source::Entry;
use renderer_heap::{FRAME, List, Mem, Ref, Stack, Value};
use std::cmp::Ordering;
use std::sync::Arc;

/// The cells of a machine's frame that all machines have; the operands follow.
pub mod cell {
    use super::Reg;
    /// Where the machine goes on, a number of its own, 0 at first.
    pub const STAGE: Reg = 1;
    /// The cell that gets what the machine or the function it called returned.
    pub const INTO: Reg = 2;
    /// Which machine it is, where a function's frame names the function.
    pub const MACHINE: Reg = 3;
    /// The stage a throw goes on at, if the machine catches it, and then what was thrown.
    pub const CATCH: Reg = 4;
    pub const FIRST: Reg = 5;
}

/// The cells of a built-in function that is a machine.
pub mod native {
    pub const THIS: usize = 5;
    /// ECMAScript §13.3.12 NewTarget, or undefined for a call.
    pub const NEW_TARGET: usize = 6;
    /// Arguments given.
    pub const COUNT: usize = 7;
    /// A `Row` of all arguments where there are more than four.
    pub const ARGUMENTS: usize = 8;
    /// The first four arguments, undefined where none was given.
    pub const A: usize = 9;
    pub const B: usize = 10;
    pub const C: usize = 11;
    pub const D: usize = 12;
    /// The function itself.
    pub const CALLEE: usize = 13;
    /// The machine's own cells.
    pub const OWN: usize = 14;
}

/// Operands a machine begins with.
pub const OPERANDS: usize = 5;
pub type Operands = [Value; OPERANDS];

/// The operands of a machine, holes behind those given.
pub fn operands<const N: usize>(given: [Value; N]) -> Operands {
    const { assert!(N <= OPERANDS, "a machine has at most five operands") };
    let mut all = [Value::HOLE; OPERANDS];
    all[..N].copy_from_slice(&given);
    all
}

/// What a step came to.
pub enum Next {
    /// There is more to do: another step follows, now or in a later turn.
    More,
    Return(Value),
    Throw(Value),
    /// Runs a machine on these operands, whose result this one finds in the cell that `INTO` names.
    Call(Machine, Operands),
    /// Calls or constructs, with the result in the cell that `INTO` names.
    Invoke(Invoke),
    /// Calls in the machine's place: what the function returns is its result.
    Tail(Invoke),
    /// Runs a machine in this one's place.
    Become(Machine, Operands),
    /// A frame that was kept goes on in the machine's place, with a value and how it gets it.
    Resume {
        frame: Value,
        value: Value,
        how: i32,
    },
    /// Asks what the path has not settled. The step runs again once it has, and finds it settled.
    Ask(Question),
    /// Gives a trace the calls that stand here, and the machine goes on at its stage: see `Interpreter::trace`.
    Trace {
        of: Ref<Trace>,
        below: Value,
    },
    /// Puts the page's own call that the machine works for into the cell, a `Row` as `trace::Call` has it, or undefined.
    Caller {
        into: usize,
    },
    /// ECMAScript §27.7.5.3 Await ( value ) in the middle of a built-in: its frame is kept until then. Whoever called it gets the promise.
    Wait {
        value: Value,
        promise: Value,
    },
    /// Puts what `Interpreter::activation` finds into the cell.
    Activation {
        function: Value,
        asked: Of,
        into: usize,
    },
    /// Puts the message of `Interpreter::not_iterable` into the cell.
    NotIterable {
        of: Value,
        into: usize,
    },
    /// Rests, so that the host does what the native function of this name does with the value. `answer` says what it returns.
    Host {
        call: Name,
        value: Value,
        threw: bool,
    },
    /// Rests, so that the driver can say what the source holds.
    Source {
        source: Name,
        example: Value,
        patterns: Value,
    },
    /// Rests, so that the driver can have a text read: the cell that `INTO` names gets the number of its code, or a text that
    /// says why it is wrong. `given`: the text as the path has it.
    Read {
        text: Arc<Text>,
        entry: Entry,
        given: Value,
    },
    /// Rests, so that the driver can make the program of this pattern of the store.
    Pattern(u32),
    /// Rests until what every world shares has more in it, such as the machine's fonts: the step runs again then.
    Outside,
    /// What is not built, by its name: the path goes on no further.
    Gap(&'static str),
}

/// A step's hands: the world's records, the machine's frame and the work it has left.
pub struct Step<'a, 's> {
    pub interpreter: &'a mut Interpreter<'s>,
    pub mem: &'a mut Mem,
    /// The cells that the machine is said to have, and no more.
    pub frame: &'a mut [Value],
    pub work: &'a mut Work,
}

type Run = fn(&mut Step<'_, '_>) -> Next;

/// Which machine it is: one the engine names, or a built-in function by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Machine(i32);

macro_rules! machines {
    ($($(#[$doc:meta])* $name:ident = $run:path, $own:literal;)*) => {
        enum Number { $($name,)* }
        #[allow(non_upper_case_globals)]
        impl Machine { $($(#[$doc])* pub const $name: Machine = Machine(Number::$name as i32);)* }
        /// Each with the cells of its own.
        const NAMED: &[(Run, u8)] = &[$(($run, $own),)*];
    };
}
machines! {
    /// Lays what the text in the first cell is cut from or made of flat, and gives the text itself.
    LayFlat = lay_flat, 1;
    /// Compares the texts in the first two cells: the third says how, by the number of a `Compare`.
    CompareTexts = compare_texts, 0;
    /// The unit of a text at an index, as `Unit` in the third cell says.
    UnitAt = unit_at, 0;
    /// Reads the source named in the first cell, whose example the second holds.
    ReadSource = read_source, 0;
    /// Calls the function in the first cell with `this`, new.target, their count and the `Row` of the arguments in the
    /// others, once its code is made.
    Enter = enter_function, 0;
    /// The object a `new` made, unless the constructor returned another.
    Constructed = constructed, 1;
    /// Runs a machine in another realm.
    InRealm = crate::realm::in_realm, 2;
    /// Ends what waits by `Atomics.waitAsync`.
    WaitEnds = crate::builtins::atomics::wait_ends, 0;
    MakeUnder = builtins::make_under, 1;
    /// Constructs with a constructor whose prototype a getter or a proxy gives.
    ConstructWith = construct_with, 2;
    /// ECMAScript §7.1.1 ToPrimitive ( input, preferredType ), by the number of a `Hint`.
    ToPrimitive = convert::to_primitive, 1;
    /// The operator of the number of a `Math` on the first two cells.
    Math = convert::math, 0;
    /// The comparison of the number of a `Compare` on the first two cells.
    Compare = convert::compare, 0;
    /// The operator of the number of a `convert::Unary` on the first cell. Where the third is true it may give an unknown.
    Unary = convert::unary, 0;
    /// Converts the arguments of the built-in in the first cell, a `Row` that `this` begins, and calls it.
    Coerce = convert::coerce, 3;
    /// ECMAScript §6.2.5.5 GetValue ( V ): the property of the first cell whose key the second converts to.
    GetValue = convert::get_value, 1;
    /// ECMAScript §6.2.5.6 PutValue ( V, W ): the object, the key, the value, and whether the code is strict.
    PutValue = convert::put_value, 2;
    /// ECMAScript §13.5.1.2 Runtime Semantics: Evaluation of `delete`: the object, the key and whether the code is strict.
    Delete = convert::delete, 0;
    /// ECMAScript §13.10.1 Runtime Semantics: Evaluation of `in`: the key and the object.
    In = convert::is_in, 0;
    /// ECMAScript §13.10.2 InstanceofOperator ( V, target ).
    InstanceOf = convert::instance_of, 2;
    RunModule = modules::run, 1;
    LinkModule = modules::link, 5;
    EvaluateModule = modules::evaluate, 5;
    ResumeModule = modules::resume, 0;
    RunAsyncModule = modules::run_async, 1;
    FinishModule = modules::fulfilled, 3;
    FailModule = modules::failed, 1;
    Import = modules::import, 5;
    EndImport = modules::end_import, 1;
    SettleImport = modules::settle_import, 0;
    /// ECMAScript §7.4.5 GetIteratorFlattenable ( obj, primitiveHandling ).
    Flattenable = builtins::helper::flattenable, 2;
    /// ECMAScript §7.4.15 IteratorCloseAll ( iters, completion ).
    CloseAll = builtins::helper::close_all, 2;
    /// ECMAScript §7.3.20 OrdinaryHasInstance ( C, O ).
    HasInstance = convert::has_instance, 2;
    /// ECMAScript §7.3.12 HasProperty ( O, P ), the key as it is kept.
    Has = convert::has, 0;
    /// The [[Get]] of a proxy: the proxy, the key as it is kept and the receiver. Each of the next is an internal method
    /// of ECMAScript §10.5.
    ProxyGet = proxy::get, 3;
    ProxySet = proxy::set, 3;
    ProxyHas = proxy::has, 3;
    ProxyDelete = proxy::delete, 3;
    ProxyDefine = proxy::define, 4;
    ProxyGetOwn = proxy::get_own, 4;
    ProxyKeys = proxy::keys, 6;
    ProxyGetPrototype = proxy::get_prototype, 3;
    ProxySetPrototype = proxy::set_prototype, 3;
    ProxyIsExtensible = proxy::is_extensible, 3;
    ProxyPreventExtensions = proxy::prevent_extensions, 3;
    ProxyCall = proxy::call, 3;
    /// Whether an object environment record has a name.
    HasName = environment::has_name, 1;
    ObjectOf = environment::object_of, 0;
    /// Evaluates a text where its call stands: the text, the environment, the number of the code and that of the call.
    EvaluateHere = environment::evaluate, 1;
    /// ECMAScript §7.3.8 DefinePropertyOrThrow ( O, P, desc ) of an object that may be a proxy: the key as it is kept and
    /// the descriptor as a `Row`; with a fourth cell that is true a refusal is the result false and no throw.
    Define = convert::define, 1;
    /// ECMAScript §6.2.6.5 ToPropertyDescriptor ( Obj ): the descriptor as a `Row`.
    ToDescriptor = convert::to_descriptor, 3;
    /// ECMAScript §7.3.22 and the like: the own keys of the first cell that the second's `keys` flags ask for, as a `Row`.
    Keys = keys::keys, 6;
    /// ECMAScript §14.7.5.9 EnumerateObjectProperties ( O ): the keys a `for`-`in` visits, as a `Row`.
    Enumerate = keys::enumerate, 6;
    /// ECMAScript §7.3.25 CopyDataProperties ( target, source, excludedItems ), the last a `Row` or a hole.
    CopyProperties = keys::copy_properties, 5;
    /// ECMAScript §7.4.4 GetIterator ( obj, kind ): the first cell's iterator as an `iterate::Taken` in a `Row`. The second
    /// cell says whether it is an asynchronous one, and a third that is true that an error shows the value alone.
    GetIterator = iterate::get_iterator, 3;
    /// ECMAScript §7.4.8 IteratorStepValue ( iteratorRecord ): the iterator and its `next`; a hole where it is done.
    StepIterator = iterate::step, 2;
    /// ECMAScript §7.4.11 IteratorClose ( iteratorRecord, completion ): the iterator, and whether the completion is a throw.
    CloseIterator = iterate::close, 2;
    /// Appends what the second cell iterates to the array in the first.
    AppendAll = iterate::append_all, 5;
    /// ECMAScript §13.2.8.4 and so on: calls the first cell with `this` and the elements of the array in the third.
    CallWith = iterate::call_with, 0;
    /// The turn of one source of Object.assign: the target, the source and a `Row` of its keys.
    AssignKeys = builtins::object::assign_keys, 1;
    /// ECMAScript §20.1.2.3.1 ObjectDefineProperties ( O, Properties ).
    DefineAll = builtins::object::define_all, 2;
    /// An array of the keys in a `Row`, as script has them.
    KeysArray = builtins::object::keys_array, 0;
    /// ECMAScript §24.1.1.2 AddEntriesFromIterable ( target, iterable, adder ), a hole for the adder where the entries
    /// become properties; with a fourth cell that is true each value is added alone.
    AddEntries = builtins::map::add_entries, 6;
    /// ECMAScript §7.3.36 GroupBy ( items, callback, keyCoercion ): the items, the function, the `Map` of the groups, and
    /// whether the keys are those of properties.
    Group = builtins::map::group, 6;
    /// ECMAScript §7.3.18 CreateListFromArrayLike ( obj ): a `Row`.
    ListOf = builtins::function_::list_of, 1;
    /// ECMAScript §7.2.2 IsArray ( argument ).
    IsArray = builtins::array::is_array, 0;
    /// The property of a key as it is kept, or a hole where the object has none.
    GetIfHas = builtins::array::get_if_has, 0;
    /// ECMAScript §23.1.3.1.1 ArraySpeciesCreate ( originalArray, length ).
    ArraySpecies = builtins::array::array_species, 0;
    /// ECMAScript §23.1.3.13.1 FlattenIntoArray: the target, the source, the depth, and the function with its `this`.
    Flatten = builtins::array::flatten_into, 5;
    /// The elements of an object as one text: the object, its length, the text between them, and whether each is asked for
    /// its own form for the locale.
    JoinAll = builtins::array::join_all, 4;
    /// Sorts the `Row` in the first cell by the function in the second, or as texts.
    Sort = builtins::array::sort_row, 7;
    /// The host's function that the first cell names, on the value in the second. The third is what the host answered.
    Host = host, 0;
    /// `reads::slice` of the text in the first cell, between the places in the next two, negative ones being 0 where the
    /// fourth is true.
    Slice = reads::slice, 0;
    /// `reads::substr` of the text in the first cell between the places in the next two.
    Substr = reads::substr, 0;
    /// `reads::unit` of the text in the first cell at the place in the second.
    UnitOf = reads::unit, 0;
    /// `reads::code` of the text in the first cell at the place in the second, of a character where the third is true.
    CodeOf = reads::code, 2;
    /// `reads::split` of the text in the first cell at the text in the second, into as many pieces at most as the fifth says.
    Split = reads::split, 1;
    /// `reads::concat` of the text in the first cell and those of the `Row` in the second.
    Concat = reads::concat, 2;
    /// `reads::replaced` of the text in the first cell: that in the second by the one in the third.
    Replaced = reads::replaced, 3;
    /// Calls the built-in in the first cell on the text in the second once that is laid flat, with the `Row` of arguments in
    /// the third.
    CallOnFlat = call_on_flat, 0;
    /// `reads::member` of the object in the first cell under the unknown text in the second.
    MemberOf = reads::member, 0;
    /// `call::call_of_page` of the function in the first cell.
    CallUnknown = call::call_of_page, 1;
    NameIn = reads::name_in, 0;
    OwnNameIn = reads::own_name_in, 0;
    OfSpot = reads::of_spot, 0;
    /// `reads::decode` of the text in the first cell.
    Decode = reads::decode, 0;
    /// Reads a JSON text: ECMAScript §25.5.1.
    ReadJson = builtins::json::read, 2;
    /// ECMAScript §25.5.1.1 InternalizeJSONProperty ( holder, name, reviver ).
    Revive = builtins::json::revive, 4;
    /// ECMAScript §23.2.4.1 TypedArraySpeciesCreate ( exemplar, argumentList ).
    TypedSpecies = builtins::typed_array::species, 1;
    /// Finds a pattern of the store in a text.
    Find = builtins::regexp::find, 1;
    /// ECMAScript §22.2.7.2 RegExpBuiltinExec ( R, S ), without the array.
    BuiltinExec = builtins::regexp::builtin_exec, 2;
    /// ECMAScript §22.2.7.1 RegExpExec ( R, S ), without the array where it is the engine's own.
    RegexpExec = builtins::regexp::exec, 1;
    /// ECMAScript §22.2.6.16 RegExp.prototype.test ( S ).
    RegexpTest = builtins::regexp::test, 1;
    /// ECMAScript §22.2.3.3 RegExpInitialize ( obj, pattern, flags ).
    RegexpInitialize = builtins::regexp::initialize, 1;
    /// Runs a text: ECMAScript §19.2.1.1 PerformEval ( x, strictCaller, direct ) of an indirect one.
    Evaluate = builtins::function_::evaluate, 2;
    /// Runs one job of the path: the first cell is its kind and the others are its own.
    Job = builtins::promise::job, 2;
    /// Settles a promise with a value, or a reason where the third cell is true.
    Settle = builtins::promise::settle, 1;
    /// The same of a capability's promise.
    SettleCapability = builtins::promise::settle_capability, 0;
    /// ECMAScript §27.2.1.5 NewPromiseCapability ( C ): a `Row` of the promise and its two functions.
    Capability = builtins::promise::capability, 0;
    /// One element less of a combinator of promises is awaited.
    CountDown = builtins::promise::count_down, 0;
    /// ECMAScript §27.7.5.3 Await ( value ).
    Await = generator::await_, 1;
    /// Explicit Resource Management §2.1.4 AddDisposableResource and §2.1.8 DisposeResources.
    AddResource = builtins::dispose::add, 1;
    Dispose = builtins::dispose::dispose, 2;
    /// Answers the requests of an asynchronous generator.
    Drain = generator::drain, 0;
    /// One turn of `yield*`.
    Delegate = generator::delegate, 1;
    /// ECMAScript §7.3.23 SpeciesConstructor ( O, defaultConstructor ), an undefined one where the default is meant.
    Species = convert::species, 2;
    /// ECMAScript §7.3.14 SetIntegrityLevel ( O, level ) and §7.3.15 TestIntegrityLevel of a proxy.
    Integrity = convert::integrity, 6;
    /// Goes on with a `wasm::Activation` until it returns.
    RunWasm = wasm::runs, 6;
    /// WebAssembly JavaScript Interface §5.6 ToWebAssemblyValue ( v, type ) of the first cell, for the type of the number in the second: into the
    /// `wasm::Global` in the third, or where that is an activation into its register in the fourth.
    /// WebAssembly JavaScript Interface §5.1 WebAssemblyCompileOptions of a value, as `wasm::options_named` has them.
    WasmOptions = builtins::wasm::options, 5;
    GiveWasm = wasm::give, 0;
    /// Makes the first cell what the `temporal::Take` in the second says, for the calendar in the third.
    TakeTemporal = builtins::temporal::take, 4;
    /// `wasm::instantiate`.
    Instantiate = wasm::instantiate, 5;
}

/// Numbers from here on are built-in functions'.
const NATIVE: i32 = 1 << 16;

impl Machine {
    #[inline]
    pub fn of(number: i32) -> Machine {
        Machine(number)
    }

    pub fn native(number: u32) -> Machine {
        Machine(NATIVE + number as i32)
    }

    #[inline]
    /// The built-in function that it is, if it is one.
    pub fn native_of(self, store: &Store) -> Option<&builtins::Native> {
        let number = self.0.checked_sub(NATIVE).filter(|number| *number >= 0);
        number.map(|number| store.tables.native(number as u32))
    }

    pub fn number(self) -> i32 {
        self.0
    }

    #[inline]
    pub fn step(self, step: &mut Step<'_, '_>) -> Next {
        let run = if self.0 >= NATIVE {
            step.store().tables.stepped((self.0 - NATIVE) as u32)
        } else {
            NAMED[self.0 as usize].0
        };
        run(step)
    }

    /// Cells of the machine's frame.
    pub fn cells(self, store: &Store) -> usize {
        if self.0 >= NATIVE {
            native::OWN + store.tables.own_cells((self.0 - NATIVE) as u32)
        } else {
            A + OPERANDS + NAMED[self.0 as usize].1 as usize
        }
    }
}

/// The cells of a machine that begins, its link apart.
pub fn frame(machine: Machine, operands: &Operands) -> [Value; FRAME] {
    let mut frame = [Value::HOLE; FRAME];
    begin_with(&mut frame, machine, operands);
    frame
}

/// Begins the machine in a frame whose other cells are holes.
pub fn begin_with(frame: &mut [Value; FRAME], machine: Machine, operands: &Operands) {
    begin(frame, machine);
    frame[A..A + OPERANDS].copy_from_slice(operands);
}

pub fn begin(frame: &mut [Value; FRAME], machine: Machine) {
    frame[cell::STAGE as usize] = Value::int(0);
    frame[cell::INTO as usize] = Value::int(cell::INTO.into());
    frame[cell::MACHINE as usize] = Value::int(machine.number());
}

/// The operands of a machine, and behind them its own cells.
pub const A: usize = cell::FIRST as usize;
pub const B: usize = A + 1;
pub const C: usize = A + 2;
pub const D: usize = A + 3;
pub const E: usize = A + 4;
pub const OWN: usize = A + OPERANDS;

/// What a step returns early with.
pub type Early<T> = Result<T, Next>;

/// Goes on with the value, or returns what has to happen first.
#[macro_export]
macro_rules! need {
    ($early:expr) => {
        match $early {
            Ok(value) => value,
            Err(next) => return next,
        }
    };
}

impl Step<'_, '_> {
    #[inline]
    pub fn store(&self) -> &'_ Store {
        self.interpreter.store
    }

    #[inline]
    pub fn stage(&self) -> i32 {
        self.frame[cell::STAGE as usize]
            .as_int()
            .expect("a machine's stage is a number")
    }

    #[inline]
    pub fn enter(&mut self, stage: i32) {
        self.frame[cell::STAGE as usize] = Value::int(stage);
    }

    /// Goes on at another stage.
    #[inline]
    pub fn to(&mut self, stage: i32) -> Next {
        self.enter(stage);
        Next::More
    }

    /// The value of a cell, or what the path has settled it to be.
    #[inline]
    pub fn at(&self, cell: usize) -> Value {
        let v = self.frame[cell];
        match as_unknown(v) {
            None => v,
            Some(_) => unknown::known(self.mem, v).unwrap_or(v),
        }
    }

    #[inline]
    pub fn set(&mut self, cell: usize, value: Value) {
        self.frame[cell] = value;
    }

    pub fn object(&self, cell: usize) -> Ref<Object> {
        self.frame[cell].as_object().expect("a cell with an object")
    }

    /// A number the machine keeps in a cell of its own.
    pub fn number(&self, cell: usize) -> f64 {
        self.frame[cell].as_number().expect("a cell with a number")
    }

    pub fn set_number(&mut self, cell: usize, v: f64) {
        self.frame[cell] = Value::number(v);
    }

    pub fn row(&self, cell: usize) -> Ref<Row> {
        Row::at(self.frame[cell])
    }

    /// Argument `i` of a built-in, undefined if it was not given.
    pub fn argument(&self, i: usize) -> Value {
        if i < 4 {
            return self.frame[native::A + i];
        }
        let all = self.frame[native::ARGUMENTS].as_handle::<{ tag::STATE }, Row>();
        let of = all.and_then(|row| self.mem.get(row).cells.get(self.mem, i as u32));
        of.unwrap_or(Value::UNDEFINED)
    }

    /// `Native::data` of a built-in.
    pub fn data(&self) -> u16 {
        let number = self.frame[cell::MACHINE as usize].as_int();
        let number = number.expect("a machine's number") - NATIVE;
        self.store().tables.native(number as u32).data
    }

    /// Arguments given to a built-in.
    pub fn count(&self) -> usize {
        self.number(native::COUNT) as usize
    }

    /// ECMAScript §10.1.14 GetPrototypeFromConstructor ( constructor, intrinsicDefaultProto ) for the constructor whose machine runs, once the
    /// cell has what the `prototype` of new.target gave.
    pub fn class_above(&self, cell: usize) -> Ref<Object> {
        let callee = self.object(native::CALLEE);
        let new_target = self.at(native::NEW_TARGET);
        let given = self.at(cell).as_object();
        given.unwrap_or_else(|| self.interpreter.class_above(self.mem, callee, new_target))
    }

    /// The arguments of a built-in from `from` on.
    pub fn arguments_from(&mut self, from: usize) -> Args {
        let given: Vec<Value> = (from..self.count()).map(|i| self.argument(i)).collect();
        Args::of_slice(self.mem, &given)
    }

    /// Gives what is called next to the cell, and goes on at the stage.
    pub fn expect(&mut self, into: usize, then: i32) {
        self.frame[cell::INTO as usize] = Value::int(into as i32);
        self.enter(then);
    }

    /// Waits for the value in the cell, which gets what comes of it, and goes on at the stage. A rejection is a throw there. The caller of
    /// the built-in gets the promise now.
    pub fn wait(&mut self, cell: usize, promise: Value, then: i32) -> Next {
        let value = self.at(cell);
        self.expect(cell, then);
        Next::Wait { value, promise }
    }

    /// The value is the cell's, and the machine goes on at the stage.
    pub fn give(&mut self, into: usize, value: Value, then: i32) -> Next {
        self.frame[into] = value;
        self.to(then)
    }

    /// A throw from what is called goes on at the stage, until the machine says otherwise.
    pub fn catch_at(&mut self, stage: i32) {
        self.frame[cell::CATCH as usize] = Value::int(stage);
    }

    pub fn catch_no_more(&mut self) {
        self.frame[cell::CATCH as usize] = Value::HOLE;
    }

    /// What was thrown, at the stage that catches it.
    pub fn caught(&mut self) -> Value {
        std::mem::replace(&mut self.frame[cell::CATCH as usize], Value::HOLE)
    }

    pub fn error(&mut self, of: Intrinsic, text: &str) -> Next {
        Next::Throw(self.interpreter.error(self.mem, of, text))
    }

    pub fn type_error(&mut self, text: &str) -> Next {
        self.error(Intrinsic::TypeErrorPrototype, text)
    }

    pub fn range_error(&mut self, text: &str) -> Next {
        self.error(Intrinsic::RangeErrorPrototype, text)
    }

    /// The throw of what an operation refuses.
    pub fn fault(&mut self, fault: Fault) -> Next {
        match self.interpreter.fault(self.mem, fault) {
            Ok(thrown) => Next::Throw(thrown),
            Err(gap) => Next::Gap(gap),
        }
    }

    /// What a value is called in a message.
    pub fn show(&self, v: Value) -> String {
        self.interpreter.show(self.mem, v)
    }

    pub fn call(
        &mut self,
        callee: Value,
        this: Value,
        given: &[Value],
        into: usize,
        then: i32,
    ) -> Next {
        let arguments = Args::of_slice(self.mem, given);
        self.call_with(callee, this, arguments, into, then)
    }

    pub fn call_with(
        &mut self,
        callee: Value,
        this: Value,
        arguments: Args,
        into: usize,
        then: i32,
    ) -> Next {
        self.expect(into, then);
        Next::Invoke(Invoke {
            callee,
            this,
            new_target: Value::UNDEFINED,
            arguments,
        })
    }

    /// ECMAScript §7.3.14 Construct ( F ).
    pub fn construct(
        &mut self,
        constructor: Value,
        given: &[Value],
        into: usize,
        then: i32,
    ) -> Next {
        let arguments = Args::of_slice(self.mem, given);
        self.construct_with(constructor, arguments, into, then)
    }

    pub fn construct_with(
        &mut self,
        constructor: Value,
        arguments: Args,
        into: usize,
        then: i32,
    ) -> Next {
        self.expect(into, then);
        Next::Invoke(Invoke {
            callee: constructor,
            this: Value::HOLE,
            new_target: constructor,
            arguments,
        })
    }

    pub fn run<const N: usize>(
        &mut self,
        machine: Machine,
        given: [Value; N],
        into: usize,
        then: i32,
    ) -> Next {
        self.expect(into, then);
        Next::Call(machine, operands(given))
    }

    /// Runs a machine whose result is this one's.
    pub fn run_last<const N: usize>(&mut self, machine: Machine, given: [Value; N]) -> Next {
        Next::Become(machine, operands(given))
    }

    /// ECMAScript §7.3.3 GetV ( V, P ).
    pub fn get(&mut self, from: Value, key: Key, into: usize, then: i32) -> Next {
        self.get_with(from, key, from, into, then)
    }

    /// The [[Get]] of `from` with another receiver.
    pub fn get_with(
        &mut self,
        from: Value,
        key: Key,
        receiver: Value,
        into: usize,
        then: i32,
    ) -> Next {
        // Which text it is changes nothing but its length and its units.
        let is_own = matches!(key, Key::Index(_) | Key::Name(Name::LENGTH));
        let of = unknown::of_sort(self.mem, from).filter(|v| !is_own || !text::is_text(*v));
        if of.is_none() && unknown::known(self.mem, from).is_none() {
            let key = key.value(self.mem);
            return match self.interpreter.item_of_unknown(self.mem, from, key) {
                Ok(v) => self.give(into, v, then),
                Err(Leave::Call(machine, given)) => self.run(machine, given, into, then),
                Err(Leave::Throw(error)) => Next::Throw(error),
                Err(_) => {
                    unreachable!("a read of an unknown gives a value or a machine that finds it")
                }
            };
        }
        let from = match of {
            Some(from) => from,
            None => need!(self.assume(from, Assumed::Property)),
        };
        if from == Value::UNDEFINED || from == Value::NULL {
            let error = self.interpreter.nothing_read(self.mem, from, key);
            return Next::Throw(error);
        }
        let has_end = key != Key::Name(Name::LENGTH)
            || from.as_object().is_none_or(|r| !spot::is_open(self.mem, r));
        match self.interpreter.get_of(self.mem, from, key) {
            // A step has done something before it reads, and does not run again for an answer: the machine asks.
            Got::Ask(_) => self.run(Machine::GetValue, [from, key.kept(), receiver], into, then),
            _ if !has_end => self.run(Machine::GetValue, [from, key.kept(), receiver], into, then),
            Got::Absent
                if from
                    .as_object()
                    .is_some_and(|r| spot::opens(self.interpreter, self.mem, r, key)) =>
            {
                self.run(Machine::GetValue, [from, key.kept(), receiver], into, then)
            }
            Got::Value(v) => self.give(into, v, then),
            Got::Absent => {
                let lacks = from
                    .as_object()
                    .and_then(|r| Spot::lacks(self.interpreter.store, self.mem, r, key));
                self.give(into, lacks.unwrap_or(Value::UNDEFINED), then)
            }
            Got::Getter(getter) => self.call(getter, receiver, &[], into, then),
            Got::Proxy(proxy) => {
                let operands = [Value::object(proxy), key.kept(), receiver];
                self.run(Machine::ProxyGet, operands, into, then)
            }
        }
    }

    pub fn get_name(&mut self, from: Value, name: Name, into: usize, then: i32) -> Next {
        self.get(from, Key::Name(name), into, then)
    }

    /// ECMAScript §7.3.4 Set ( O, P, V, Throw ) with a throw.
    pub fn put(&mut self, into: Ref<Object>, key: Key, value: Value, then: i32) -> Next {
        let receiver = Value::object(into);
        if let Key::Open(name) = key {
            let operands = [receiver, name, value, Value::TRUE, receiver];
            return self.run(Machine::PutValue, operands, cell::INTO as usize, then);
        }
        if let Key::Index(index) = key
            && self.mem.get(into).is(Class::TypedArray)
            && typed_array::set_number_at(self.mem, into, index, value)
        {
            return self.to(then);
        }
        match self.interpreter.put(self.mem, into, key, value, receiver) {
            Put::Done => self.to(then),
            Put::Setter(setter) => self.call(setter, receiver, &[value], cell::INTO as usize, then),
            // As a read, so that no step runs again for an answer.
            Put::Ask(_) | Put::Proxy(_) | Put::Length | Put::Element(..) => {
                let operands = [receiver, key.kept(), value, Value::TRUE, receiver];
                self.run(Machine::PutValue, operands, cell::INTO as usize, then)
            }
            Put::Refused(why) => {
                let error = self.interpreter.refused(self.mem, why, key, receiver);
                Next::Throw(error)
            }
        }
    }

    /// ECMAScript §7.3.7 CreateDataPropertyOrThrow ( O, P, V ).
    pub fn create(&mut self, on: Ref<Object>, key: Key, value: Value, then: i32) -> Next {
        self.define(on, key, Descriptor::data(value, PLAIN), then)
    }

    /// ECMAScript §7.3.8 DefinePropertyOrThrow ( O, P, desc ).
    pub fn define(&mut self, on: Ref<Object>, key: Key, to: Descriptor, then: i32) -> Next {
        // The machine asks what has to be asked first, so that no step runs again for the answer.
        let asks = self.interpreter.asks_name(self.mem, on, key).is_some();
        if !asks && !convert::needs_machine(self.mem, on, key, &to) {
            match self.interpreter.define(self.mem, on, key, &to) {
                Put::Done => return self.to(then),
                Put::Refused(why) => {
                    let of = Value::object(on);
                    return Next::Throw(self.interpreter.refused(self.mem, why, key, of));
                }
                _ => {}
            }
        }
        let to = convert::descriptor_row(self.mem, &to);
        let operands = [Value::object(on), key.kept(), to];
        self.run(Machine::Define, operands, cell::INTO as usize, then)
    }

    /// ECMAScript §7.3.12 HasProperty ( O, P ).
    pub fn has(&mut self, of: Ref<Object>, key: Key, into: usize, then: i32) -> Next {
        self.run(Machine::Has, [Value::object(of), key.kept()], into, then)
    }

    /// ECMAScript §7.3.11 GetMethod ( V, P ): the cell has undefined where there is none. The machine checks with
    /// [`Step::method`] at the stage that follows.
    pub fn method(&mut self, cell: usize) -> Early<Option<Value>> {
        let v = self.at(cell);
        if v == Value::UNDEFINED || v == Value::NULL {
            return Ok(None);
        }
        if operate::is_callable(self.mem, v) {
            return Ok(Some(v));
        }
        let text = format!(
            "{} is not a function",
            self.interpreter.described(self.mem, v)
        );
        Err(self.type_error(&text))
    }

    pub fn callable(&mut self, v: Value) -> Early<Value> {
        if operate::is_callable(self.mem, v) {
            return Ok(v);
        }
        let text = format!("{} is not a function", self.show(v));
        Err(self.type_error(&text))
    }

    /// The TypeError of a `this` that is undefined or null, by the name of the method that runs.
    pub fn called_on_nothing(&mut self) -> Next {
        let name = self
            .interpreter
            .method_name(self.mem, self.at(native::CALLEE));
        self.type_error(&format!("{name} called on null or undefined"))
    }

    /// `Step::callable` with the TypeError of `uncallable`.
    pub fn callback(&mut self, v: Value) -> Early<Value> {
        match operate::is_callable(self.mem, v) {
            true => Ok(v),
            false => Err(self.uncallable(v)),
        }
    }

    /// The TypeError of a value that a built-in would call and cannot, with what kind of value it is.
    pub fn uncallable(&mut self, v: Value) -> Next {
        let text = format!(
            "{} is not a function",
            self.interpreter.described(self.mem, v)
        );
        self.type_error(&text)
    }

    /// Two texts as one, either of which may be an unknown's.
    pub fn join(&mut self, left: Value, right: Value) -> Early<Value> {
        let joined = match [left, right].into_iter().any(|v| as_unknown(v).is_some()) {
            true => self
                .interpreter
                .math(self.mem, renderer_content::code::Math::Add, left, right),
            false => text::join(self.interpreter.store, self.mem, left, right),
        };
        joined.map_err(|fault| self.fault(fault))
    }

    /// ECMAScript §7.1.18 ToObject ( argument ).
    pub fn to_object(&mut self, mut v: Value) -> Early<Ref<Object>> {
        if let Some(r) = v.as_object() {
            return Ok(r);
        }
        if spot::of(self.mem, v).is_some() {
            v = self.of_place(v, Sort::Members)?;
            if let Some(r) = v.as_object() {
                return Ok(r);
            }
        }
        // The object of an unknown number or truth value has that for its value, and that of a text its units.
        let of = match self.ask_sort(v)? {
            Some(Sort::Text) => unknown::of_sort(self.mem, v),
            Some(_) => {
                let example = unknown::of_sort(self.mem, v);
                let wrapper = example.and_then(|v| self.interpreter.wrap(self.mem, v));
                if let Some(r) = wrapper {
                    self.mem.edit(r).set_own_cell(0, v);
                    return Ok(r);
                }
                example
            }
            None => unknown::known(self.mem, v),
        };
        v = match of {
            Some(v) => v,
            None => self.assume(v, Assumed::Object)?,
        };
        if let Some(r) = v.as_object() {
            return Ok(r);
        }
        match self.interpreter.wrap(self.mem, v) {
            Some(r) => Ok(r),
            None => Err(self.type_error("Cannot convert undefined or null to object")),
        }
    }

    /// The conversion of the number of a `convert::Unary` of a cell, in the cell itself.
    pub fn convert(&mut self, how: convert::Unary, cell: usize, then: i32) -> Next {
        let v = self.at(cell);
        match convert::at_once(self.interpreter.store, self.mem, how, v) {
            Ok(v) => self.give(cell, v, then),
            Err(Fault::Object) => self.run(Machine::Unary, [v, Value::int(how as i32)], cell, then),
            Err(Fault::Unknown) => {
                let example = need!(self.assume(v, Assumed::Conversion));
                let store = self.interpreter.store;
                match convert::at_once(store, self.mem, how, example) {
                    Ok(v) => self.give(cell, v, then),
                    Err(Fault::Object) => self.run(
                        Machine::Unary,
                        [example, Value::int(how as i32)],
                        cell,
                        then,
                    ),
                    Err(fault) => self.fault(fault),
                }
            }
            Err(fault) => self.fault(fault),
        }
    }

    /// ECMAScript §7.1.19 ToPropertyKey ( argument ) of a cell for a machine that takes an unknown name: what is unknown and has an
    /// example is no symbol, and the text it says is one.
    pub fn become_key(&mut self, cell: usize, then: i32) -> Next {
        let v = self.at(cell);
        if unknown::known(self.mem, v).is_none() {
            if let Err(next) = self.ask_sort(v) {
                return next;
            }
            let is_open = unknown::known(self.mem, v).is_none();
            // An object runs its own conversion, as `convert` has it.
            let is_plain = |v: Value| v.as_object().is_none();
            if is_open
                && (unknown::sort(self.mem, v).is_some()
                    || unknown::example(self.mem, v).is_some_and(is_plain))
            {
                return match self.interpreter.unary(self.mem, convert::Unary::Text, v) {
                    Ok(name) => self.give(cell, name, then),
                    Err(fault) => self.fault(fault),
                };
            }
        }
        self.convert(convert::Unary::Key, cell, then)
    }

    /// ToString of a cell for a machine that knows what to do with an unknown: the text of one is another, or itself where its
    /// example is a text.
    pub(crate) fn text_of(&mut self, cell: usize, then: i32) -> Next {
        let v = self.at(cell);
        if v.as_object().is_some() {
            // An object may give an unknown for its text.
            let how = Value::int(convert::Unary::Text as i32);
            return self.run(Machine::Unary, [v, how, Value::TRUE], cell, then);
        }
        if as_unknown(v).is_none() {
            return self.convert(convert::Unary::Text, cell, then);
        }
        if let Some(asks) = spot::as_text(self.interpreter.store, self.mem, v) {
            return Next::Ask(asks);
        }
        match self.text_of_unknown(v) {
            Ok(v) => self.give(cell, v, then),
            Err(fault) => self.fault(fault),
        }
    }

    /// The sort of an unknown, for which the path is asked where the value stands in a JSON text, or where nothing stands that may be a
    /// text; `None` where nothing says it, or where it is no primitive value: null, an object or an array, which the path then knows.
    pub fn ask_sort(&mut self, v: Value) -> Early<Option<Sort>> {
        let sort = unknown::sort(self.mem, v);
        if sort.is_some() {
            return Ok(sort);
        }
        if spot::of(self.mem, v).is_none() {
            let example = unknown::example(self.mem, v).unwrap_or(Value::UNDEFINED);
            let of = as_unknown(v).filter(|r| self.mem.get(*r).source().is_some());
            if of.is_some() && example == Value::NULL {
                // HTML §12.2.1 getItem ( key ) and its like give a text or null.
                let is_null = Question::Compare(Compare::StrictEqual, v, example);
                if !self.ask_whether(is_null)? {
                    unknown::always(self.mem, v, Sort::Text);
                }
            }
            return Ok(unknown::sort(self.mem, v));
        }
        spot::find_sort(self.interpreter, self.mem, v).map_err(Next::Ask)?;
        Ok(unknown::sort(self.mem, v))
    }

    /// What stands in a cell that the page takes for an object or an array: where that is in a JSON text whose value there is none, whether
    /// it is one is asked of the path.
    pub fn take_for(&mut self, cell: usize, sort: Sort) -> Early<()> {
        let v = self.at(cell);
        if spot::of(self.mem, v).is_some() {
            let v = self.of_place(v, sort)?;
            self.set(cell, v);
        }
        Ok(())
    }

    /// The same of a value that stands there.
    fn of_place(&mut self, v: Value, sort: Sort) -> Early<Value> {
        if let Some(asks) = spot::as_sort(self.interpreter.store, self.mem, v, sort) {
            return Err(Next::Ask(asks));
        }
        let is_none = unknown::example(self.mem, v).is_none();
        if is_none && self.ask_whether(Question::Is(v, sort))? {
            return Ok(spot::container(self.interpreter, self.mem, v, sort));
        }
        Ok(v)
    }

    /// See `spot::has_none`.
    pub fn lacks(&mut self, r: Ref<Object>, key: Key) -> Early<bool> {
        spot::has_none(self.interpreter, self.mem, r, key).map_err(Next::Ask)
    }

    /// See `spot::end_of`, of an object that may be an array.
    pub fn ask_end(&mut self, r: Ref<Object>) -> Early<()> {
        if !spot::is_open(self.mem, r) {
            return Ok(());
        }
        spot::end_of(self.interpreter, self.mem, r).map_err(Next::Ask)
    }

    /// The answer of the path to a question, which it is asked where it has none.
    #[track_caller]
    pub fn ask_whether(&mut self, question: Question) -> Early<bool> {
        let answer = unknown::fixed(self.interpreter.store, self.mem, question);
        answer.ok_or(Next::Ask(question))
    }

    /// ECMAScript §7.1.2 ToBoolean ( argument ). The path is asked of an unknown, and the step that asks runs again then: it has changed
    /// nothing yet.
    pub fn truth(&mut self, v: Value) -> Early<bool> {
        match operate::truthy(self.interpreter.store, self.mem, v) {
            Some(is) => Ok(is),
            None => self.ask_whether(Question::Truth(v)),
        }
    }

    /// Puts a value of the same sort in the place of an unknown, for what does the same with every primitive value of the sort, or where
    /// `but_texts` with every one but a text. Of a value in a JSON text the path is asked for the sort.
    pub fn take_sort(&mut self, cell: usize, but_texts: bool, what: Assumed) -> Early<()> {
        let v = self.at(cell);
        if unknown::known(self.mem, v).is_none() {
            let sort = self.ask_sort(v)?;
            if let Some(known) = unknown::known(self.mem, v) {
                self.set(cell, known);
                return Ok(());
            }
            if sort.is_some_and(|sort| !but_texts || sort != Sort::Text) {
                let v = unknown::of_sort(self.mem, v).expect("a sort that is known");
                self.set(cell, v);
                return Ok(());
            }
        }
        self.take_examples(&[cell], what)
    }

    /// Has the path say what is iterated in a cell: a value it then knows, or an unknown text, which stays there.
    pub fn take_iterable(&mut self, cell: usize) -> Early<()> {
        self.take_for(cell, Sort::List)?;
        let v = self.at(cell);
        let is_open = unknown::known(self.mem, v).is_none();
        if is_open && self.ask_sort(v)? == Some(Sort::Text) {
            return Ok(());
        }
        self.take_sort(cell, false, Assumed::Iterated)
    }

    /// Puts the examples of the unknowns that stand in the cells there, for what an instruction or a built-in does with an object
    /// or a key and has no question for.
    ///
    /// Residual: the path is not asked, and only says that it did so. The diff that gives such a step its question asks it there,
    /// as `object[key]` does; until then a path never forks at what another object or key would do.
    pub fn take_examples(&mut self, cells: &[usize], what: Assumed) -> Early<()> {
        for cell in cells {
            let v = self.assume(self.at(*cell), what)?;
            self.set(*cell, v);
        }
        Ok(())
    }

    /// The value, or an unknown's example, which the path then assumed: see `take_examples`.
    pub fn assume(&mut self, v: Value, what: Assumed) -> Early<Value> {
        let assumed = what.of(self.mem, self.interpreter.path, v);
        assumed.ok_or(Next::Gap(what.words()))
    }

    /// ToString of an unknown.
    pub fn text_of_unknown(&mut self, v: Value) -> Result<Value, Fault> {
        if unknown::example(self.mem, v).is_some_and(text::is_text) {
            return Ok(v);
        }
        self.interpreter.unary(self.mem, convert::Unary::Text, v)
    }

    pub fn return_boolean(&self, v: bool) -> Next {
        Next::Return(Value::boolean(v))
    }

    /// Makes an array of the values.
    pub fn array(&mut self, values: List) -> Value {
        self.interpreter.array(self.mem, values)
    }

    /// Puts in the place of an unknown text in the cell `key` the name of the property of the object in the cell `of` that it is on this
    /// path, or a hole for none of `which`; `None` where the cell holds a known key already.
    pub fn name_among(
        &mut self,
        of: usize,
        key: usize,
        which: Machine,
        what: Assumed,
        then: i32,
    ) -> Option<Next> {
        let v = self.at(key);
        if unknown::known(self.mem, v).is_none() {
            match self.ask_sort(v) {
                Ok(Some(Sort::Text)) => return Some(self.run(which, [self.at(of), v], key, then)),
                Ok(_) => {}
                Err(next) => return Some(next),
            }
        }
        self.take_examples(&[key], what).err()
    }

    /// A key that a cell converted to.
    pub fn key(&self, cell: usize) -> Key {
        self.interpreter.key(self.mem, self.at(cell))
    }
}

/// The form in which a unit is asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Unit {
    /// ECMAScript §10.4.3.5 StringGetOwnProperty ( S, P ): the text of one unit, or undefined past the end.
    Item,
    /// ECMAScript §22.1.3.3 String.prototype.charCodeAt ( pos ): its number, or NaN.
    Code,
}

fn lay_flat(step: &mut Step<'_, '_>) -> Next {
    let store: &Store = step.interpreter.store;
    if step.stage() == 0 {
        let text = step.frame[A];
        let Some(join) = text::in_pieces(store, step.mem, text) else {
            return Next::Return(text);
        };
        step.frame[B] = join;
        let state = text::lay(store, step.mem, join);
        step.frame[OWN] = Value::handle::<{ tag::STATE }, _>(state);
        step.enter(1);
    }
    let join = step.frame[B];
    let state = step.frame[OWN]
        .as_handle::<{ tag::STATE }, Laying>()
        .expect("made in the first stage");
    match text::lay_next(store, step.mem, join, state) {
        Some(units) => {
            step.work.charge(u64::from(units));
            Next::More
        }
        None => step.to(0),
    }
}

/// Lays flat a text that is in pieces; none for anything else.
pub fn flatten(step: &mut Step<'_, '_>, operand: usize) -> Option<Next> {
    let v = Some(step.frame[operand]).filter(|v| text::is_text(*v))?;
    text::in_pieces(step.interpreter.store, step.mem, v)?;
    Some(Next::Call(Machine::LayFlat, operands([v])))
}

fn call_on_flat(step: &mut Step<'_, '_>) -> Next {
    if step.stage() == 0 {
        step.expect(cell::INTO as usize, 1);
        return flatten(step, B).unwrap_or(Next::More);
    }
    let arguments = Args::of_row(step.mem, step.at(C));
    Next::Tail(Invoke {
        callee: step.at(A),
        this: step.at(B),
        new_target: Value::UNDEFINED,
        arguments,
    })
}

/// Whether two texts in this order compare as `how`, the number of a `Compare`, says.
fn holds(how: i32, order: Ordering) -> bool {
    let is = |compare: Compare| how == compare as i32;
    match order {
        Ordering::Less => {
            is(Compare::Less)
                || is(Compare::LessEqual)
                || is(Compare::NotEqual)
                || is(Compare::StrictNotEqual)
        }
        Ordering::Greater => {
            is(Compare::Greater)
                || is(Compare::GreaterEqual)
                || is(Compare::NotEqual)
                || is(Compare::StrictNotEqual)
        }
        Ordering::Equal => {
            is(Compare::LessEqual)
                || is(Compare::GreaterEqual)
                || is(Compare::Equal)
                || is(Compare::StrictEqual)
        }
    }
}

/// ECMAScript §7.2.13 IsLessThan ( x, y, LeftFirst ), step 3, and the equality of two texts: unit by unit.
fn compare_texts(step: &mut Step<'_, '_>) -> Next {
    let at = step.stage();
    if at < 2 {
        step.expect(cell::INTO as usize, at + 1);
        return flatten(step, [A, B][at as usize]).unwrap_or(Next::More);
    }
    let (store, done) = (step.interpreter.store, at as u32 - 2);
    let (a, b) = (step.frame[A], step.frame[B]);
    let (x, y) = (text::len(store, step.mem, a), text::len(store, step.mem, b));
    let how = step.frame[C].as_int().expect("a comparison's number");
    let asks_order = !matches!(
        convert::compare_of(step.frame[C]),
        Compare::Equal | Compare::NotEqual | Compare::StrictEqual | Compare::StrictNotEqual
    );
    if !asks_order && x != y {
        return Next::Return(Value::boolean(holds(how, x.cmp(&y))));
    }
    if !asks_order {
        const MOST: u32 = 1 << 14;
        let end = y.min(done + MOST);
        if let Some(is_same) = text::are_alike(store, step.mem, [a, b], done..end) {
            step.work.charge(1 + u64::from(end - done) / 8);
            if is_same && end < y {
                return step.to(at + (end - done) as i32);
            }
            let order = if is_same {
                Ordering::Equal
            } else {
                Ordering::Less
            };
            return Next::Return(Value::boolean(holds(how, order)));
        }
    }
    let count = (PIECE as u32).min(x.min(y) - done) as usize;
    let (mut left, mut right) = ([0; PIECE], [0; PIECE]);
    text::read(store, step.mem, a, done, &mut left[..count]);
    text::read(store, step.mem, b, done, &mut right[..count]);
    step.work.charge(1 + count as u64);
    let order = match left[..count].cmp(&right[..count]) {
        Ordering::Equal if done + count as u32 == x.min(y) => x.cmp(&y),
        Ordering::Equal => return step.to(at + count as i32),
        order => order,
    };
    Next::Return(Value::boolean(holds(how, order)))
}

/// What comes from outside of the page: the source that `A` names, with the example in `B`, and in `C` the patterns of its texts or a hole.
/// A driver that asked for it is asked first, and keeps the world as it stands then: the same read goes on from there with another example.
fn read_source(step: &mut Step<'_, '_>) -> Next {
    let source = step.frame[A]
        .as_name()
        .expect("a source is named by a text");
    let source = Name(source);
    if step.mem.get(step.interpreter.path).is_plain != 0 {
        return Next::Return(step.frame[B]);
    }
    if step.stage() == 0 && step.interpreter.asks_sources {
        step.enter(1);
        return Next::Source {
            source,
            example: step.frame[B],
            patterns: step.frame[C],
        };
    }
    let store = step.interpreter.store;
    let v = unknown::from_outside(store, step.mem, source, step.frame[B]);
    if step.mem.get(step.interpreter.path).is_full != 0 {
        unknown::fills(step.mem, v);
    }
    Next::Return(v)
}

/// Gives the read of a source that rests on top of the stack another example.
pub fn give(stack: &mut Stack, example: Value) {
    let frame = stack.frame();
    assert_eq!(
        frame[cell::MACHINE as usize],
        Value::int(Machine::ReadSource.number()),
        "an example is given to a read of a source that rests"
    );
    frame[B] = example;
}

/// It asks once with the value and then, where it runs again without an answer, with a hole: a script that the host ran on top
/// of it has ended. What such a script throws is reported and goes no further.
fn host(step: &mut Step<'_, '_>) -> Next {
    const SCRIPT_ENDED: i32 = 1;
    const SCRIPT_THREW: i32 = 2;
    let answer = step.frame[C];
    if answer != Value::HOLE {
        return Next::Return(answer);
    }
    let threw = step.stage() == SCRIPT_THREW;
    if threw {
        step.caught();
    }
    let (call, value) = (step.frame[A], step.frame[B]);
    step.set(B, Value::HOLE);
    step.expect(cell::INTO as usize, SCRIPT_ENDED);
    step.catch_at(SCRIPT_THREW);
    let call = Name(call.as_name().expect("a function of the host has a name"));
    Next::Host { call, value, threw }
}

/// Says what the host's function on top of the stack returns.
pub fn answer(stack: &mut Stack, value: Value) {
    let frame = stack.frame();
    assert!(
        frame[cell::MACHINE as usize] == Value::int(Machine::Host.number()),
        "an answer goes to a function of the host that rests"
    );
    frame[C] = value;
}

/// Gives the machine that rests on top of the stack what it had read: the number of a code, or a `Row` of why the text is wrong with the
/// line and the column.
pub fn give_code(stack: &mut Stack, code: Value) {
    let frame = stack.frame();
    let into = frame[cell::INTO as usize].as_int();
    frame[into.expect("where the machine wants it") as usize] = code;
}

fn unit_at(step: &mut Step<'_, '_>) -> Next {
    if step.stage() == 0 {
        step.expect(cell::INTO as usize, 1);
        return flatten(step, A).unwrap_or(Next::More);
    }
    let how = step.frame[C].as_int().expect("a form's number");
    let index = step.frame[B].as_int().expect("an index") as u32;
    Next::Return(unit(
        step.interpreter.store,
        step.mem,
        step.frame[A],
        index,
        how == Unit::Code as i32,
    ))
}

/// The unit of a text that is short or flat.
pub fn unit(store: &Store, mem: &mut Mem, v: Value, index: u32, code: bool) -> Value {
    if index >= text::len(store, mem, v) {
        return if code {
            Value::double(f64::NAN)
        } else {
            Value::UNDEFINED
        };
    }
    let mut unit = [0];
    text::read(store, mem, v, index, &mut unit);
    if code {
        Value::int(i32::from(unit[0]))
    } else {
        text::cut(store, mem, v, index, 1)
    }
}

/// The function's code is made by now, or its caller finds it is not and rests again.
fn enter_function(step: &mut Step<'_, '_>) -> Next {
    let arguments = Args::of_row(step.mem, step.at(D));
    Next::Tail(Invoke {
        callee: step.at(A),
        this: step.at(B),
        new_target: step.at(C),
        arguments,
    })
}

/// The object is in the first cell, and what its constructor returned gets into the machine's own.
fn constructed(step: &mut Step<'_, '_>) -> Next {
    let returned = step.at(OWN);
    let object = matches!(operate::kind(returned), Kind::Object(_));
    Next::Return(if object { returned } else { step.at(A) })
}

/// The constructor, new.target and the `Row` of the arguments.
fn construct_with(step: &mut Step<'_, '_>) -> Next {
    match step.stage() {
        0 => step.get_name(step.at(B), Name::PROTOTYPE, OWN, 1),
        _ => {
            let above = step.at(OWN).as_object();
            let above =
                above.unwrap_or_else(|| step.interpreter.objects_above(step.mem, step.at(B)));
            let arguments = Args::of_row(step.mem, step.at(C));
            let this = step.interpreter.new_object(step.mem, above);
            Next::Tail(Invoke {
                callee: step.at(A),
                this: Value::object(this),
                new_target: step.at(B),
                arguments,
            })
        }
    }
}
