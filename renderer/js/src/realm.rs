//! ECMAScript §9.3 Realms: the intrinsic objects, made at once from the tables of `builtins`.

use crate::builtins::{self, Constant, Home, Native, Role};
use crate::interpret::{Interpreter, environment_of};
use crate::machine::{self, A, B, C, D, E, Machine, Next, OWN, Step, operands};
use crate::modules;
use crate::object::{Accessor, Class, Elements, Object, ObjectValue, array, flag, function, tag};
use crate::property::{Key, Place};
use crate::store::{ACCESSOR, CONFIGURABLE, ENUMERABLE, HIDDEN, Name, ShapeId};
use crate::wasm::Tag;
use renderer_content::store::{Symbol, SymbolSort};
use renderer_heap::{Cells, Frame, List, Mem, Ref, Stack, Value, record};

record! {
    pub struct Realm = 4 {
        /// 1 for one that is not the first of its path: see `Interpreter::enter_realm`.
        pub is_inner: u16,
        /// One bit, which says what of the tables it has (`Native::kinds`): 1 for the first of a path.
        pub kind: u32,
        pub global: Ref<Object>,
        /// ECMAScript §9.1.1.4 Global Environment Records, [[DeclarativeRecord]]: an object without a prototype whose keys
        /// are the names that the scripts' `let`, `const` and `class` declare, and whose values are `Lexical`s.
        pub lexicals: Ref<Object>,
        // The intrinsics that instructions ask for, beside their place in the list.
        pub object_prototype: Ref<Object>,
        pub function_prototype: Ref<Object>,
        pub array_prototype: Ref<Object>,
        pub text_prototype: Ref<Object>,
        /// By the number of the `Intrinsic`.
        intrinsics: List,
        /// What the last match of one of its regular expressions found, for the properties of the RegExp constructor.
        pub last_match: Ref<crate::object::Row>,
        /// Its `input`: the text of that match, or what a page wrote there.
        pub last_input: Value,
        /// ECMAScript §13.2.8.4 GetTemplateObject ( templateLiteral ): the object of each site, by its node's place.
        pub templates: Ref<crate::map::Map>,
    }
}

macro_rules! intrinsics {
    ($($name:ident = $class:ident $above:ident,)*) => {
        /// ECMAScript §6.1.7.4 Well-Known Intrinsic Objects.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum Intrinsic { $($name,)* }
        /// Each with its class and its prototype, which stands before it or is itself for none.
        pub const INTRINSICS: &[(Intrinsic, Class, Intrinsic)] =
            &[$((Intrinsic::$name, Class::$class, Intrinsic::$above),)*];
        const NOT_BUILT: &[&str] = &[$(concat!("the intrinsic ", stringify!($name)),)*];
    };
}
intrinsics! {
    ObjectPrototype = Ordinary ObjectPrototype,
    FunctionPrototype = Native ObjectPrototype,
    Global = Ordinary ObjectPrototype,
    ArrayPrototype = Array ObjectPrototype,
    TextPrototype = Text ObjectPrototype,
    NumberPrototype = Primitive ObjectPrototype,
    BooleanPrototype = Primitive ObjectPrototype,
    SymbolPrototype = Ordinary ObjectPrototype,
    BigIntPrototype = Ordinary ObjectPrototype,
    ErrorPrototype = Ordinary ObjectPrototype,
    EvalErrorPrototype = Ordinary ErrorPrototype,
    RangeErrorPrototype = Ordinary ErrorPrototype,
    ReferenceErrorPrototype = Ordinary ErrorPrototype,
    SyntaxErrorPrototype = Ordinary ErrorPrototype,
    TypeErrorPrototype = Ordinary ErrorPrototype,
    UriErrorPrototype = Ordinary ErrorPrototype,
    AggregateErrorPrototype = Ordinary ErrorPrototype,
    SuppressedErrorPrototype = Ordinary ErrorPrototype,
    IteratorPrototype = Ordinary ObjectPrototype,
    AsyncIteratorPrototype = Ordinary ObjectPrototype,
    ArrayIteratorPrototype = Ordinary IteratorPrototype,
    TextIteratorPrototype = Ordinary IteratorPrototype,
    MapIteratorPrototype = Ordinary IteratorPrototype,
    SetIteratorPrototype = Ordinary IteratorPrototype,
    RegexpTextIteratorPrototype = Ordinary IteratorPrototype,
    IteratorHelperPrototype = Ordinary IteratorPrototype,
    WrappedIteratorPrototype = Ordinary IteratorPrototype,
    AsyncFromSyncPrototype = Ordinary AsyncIteratorPrototype,
    GeneratorFunctionPrototype = Ordinary FunctionPrototype,
    GeneratorPrototype = Ordinary IteratorPrototype,
    AsyncFunctionPrototype = Ordinary FunctionPrototype,
    AsyncGeneratorFunctionPrototype = Ordinary FunctionPrototype,
    AsyncGeneratorPrototype = Ordinary AsyncIteratorPrototype,
    MapPrototype = Ordinary ObjectPrototype,
    SetPrototype = Ordinary ObjectPrototype,
    WeakMapPrototype = Ordinary ObjectPrototype,
    WeakSetPrototype = Ordinary ObjectPrototype,
    WeakRefPrototype = Ordinary ObjectPrototype,
    DisposableStackPrototype = Ordinary ObjectPrototype,
    AsyncDisposableStackPrototype = Ordinary ObjectPrototype,
    FinalizationRegistryPrototype = Ordinary ObjectPrototype,
    PromisePrototype = Ordinary ObjectPrototype,
    RegexpPrototype = Ordinary ObjectPrototype,
    DatePrototype = Ordinary ObjectPrototype,
    BufferPrototype = Ordinary ObjectPrototype,
    SharedBufferPrototype = Ordinary ObjectPrototype,
    Atomics = Ordinary ObjectPrototype,
    TypedArrayPrototype = Ordinary ObjectPrototype,
    Int8ArrayPrototype = Ordinary TypedArrayPrototype,
    Uint8ArrayPrototype = Ordinary TypedArrayPrototype,
    Uint8ClampedArrayPrototype = Ordinary TypedArrayPrototype,
    Int16ArrayPrototype = Ordinary TypedArrayPrototype,
    Uint16ArrayPrototype = Ordinary TypedArrayPrototype,
    Int32ArrayPrototype = Ordinary TypedArrayPrototype,
    Uint32ArrayPrototype = Ordinary TypedArrayPrototype,
    BigInt64ArrayPrototype = Ordinary TypedArrayPrototype,
    BigUint64ArrayPrototype = Ordinary TypedArrayPrototype,
    Float16ArrayPrototype = Ordinary TypedArrayPrototype,
    Float32ArrayPrototype = Ordinary TypedArrayPrototype,
    Float64ArrayPrototype = Ordinary TypedArrayPrototype,
    DataViewPrototype = Ordinary ObjectPrototype,
    CallSitePrototype = Ordinary ObjectPrototype,
    Math = Ordinary ObjectPrototype,
    Json = Ordinary ObjectPrototype,
    Reflect = Ordinary ObjectPrototype,
    Intl = Ordinary ObjectPrototype,
    DateTimeFormatPrototype = Ordinary ObjectPrototype,
    NumberFormatPrototype = Ordinary ObjectPrototype,
    PluralRulesPrototype = Ordinary ObjectPrototype,
    CollatorPrototype = Ordinary ObjectPrototype,
    ListFormatPrototype = Ordinary ObjectPrototype,
    RelativeTimeFormatPrototype = Ordinary ObjectPrototype,
    LocalePrototype = Ordinary ObjectPrototype,
    SegmenterPrototype = Ordinary ObjectPrototype,
    DisplayNamesPrototype = Ordinary ObjectPrototype,
    DurationFormatPrototype = Ordinary ObjectPrototype,
    SegmentsPrototype = Ordinary ObjectPrototype,
    SegmentIteratorPrototype = Ordinary IteratorPrototype,
    WebAssembly = Ordinary ObjectPrototype,
    WasmModulePrototype = Ordinary ObjectPrototype,
    WasmInstancePrototype = Ordinary ObjectPrototype,
    WasmMemoryPrototype = Ordinary ObjectPrototype,
    WasmTablePrototype = Ordinary ObjectPrototype,
    WasmGlobalPrototype = Ordinary ObjectPrototype,
    WasmTagPrototype = Ordinary ObjectPrototype,
    WasmExceptionPrototype = Ordinary ObjectPrototype,
    WasmJsTag = WasmTag WasmTagPrototype,
    Temporal = Ordinary ObjectPrototype,
    TemporalNow = Ordinary ObjectPrototype,
    TemporalInstantPrototype = Ordinary ObjectPrototype,
    TemporalDatePrototype = Ordinary ObjectPrototype,
    TemporalTimePrototype = Ordinary ObjectPrototype,
    TemporalDateTimePrototype = Ordinary ObjectPrototype,
    TemporalZonedDateTimePrototype = Ordinary ObjectPrototype,
    TemporalDurationPrototype = Ordinary ObjectPrototype,
    TemporalYearMonthPrototype = Ordinary ObjectPrototype,
    TemporalMonthDayPrototype = Ordinary ObjectPrototype,
    WasmCompileErrorPrototype = Ordinary ErrorPrototype,
    WasmLinkErrorPrototype = Ordinary ErrorPrototype,
    WasmRuntimeErrorPrototype = Ordinary ErrorPrototype,
    // The constructors, which their entries in the tables make.
    ObjectConstructor = Native FunctionPrototype,
    FunctionConstructor = Native FunctionPrototype,
    ArrayConstructor = Native FunctionPrototype,
    TextConstructor = Native FunctionPrototype,
    NumberConstructor = Native FunctionPrototype,
    BooleanConstructor = Native FunctionPrototype,
    SymbolConstructor = Native FunctionPrototype,
    BigIntConstructor = Native FunctionPrototype,
    ErrorConstructor = Native FunctionPrototype,
    EvalErrorConstructor = Native ErrorConstructor,
    RangeErrorConstructor = Native ErrorConstructor,
    ReferenceErrorConstructor = Native ErrorConstructor,
    SyntaxErrorConstructor = Native ErrorConstructor,
    TypeErrorConstructor = Native ErrorConstructor,
    UriErrorConstructor = Native ErrorConstructor,
    AggregateErrorConstructor = Native ErrorConstructor,
    SuppressedErrorConstructor = Native ErrorConstructor,
    IteratorConstructor = Native FunctionPrototype,
    GeneratorFunctionConstructor = Native FunctionConstructor,
    AsyncFunctionConstructor = Native FunctionConstructor,
    AsyncGeneratorFunctionConstructor = Native FunctionConstructor,
    MapConstructor = Native FunctionPrototype,
    SetConstructor = Native FunctionPrototype,
    WeakMapConstructor = Native FunctionPrototype,
    WeakSetConstructor = Native FunctionPrototype,
    WeakRefConstructor = Native FunctionPrototype,
    DisposableStackConstructor = Native FunctionPrototype,
    AsyncDisposableStackConstructor = Native FunctionPrototype,
    FinalizationRegistryConstructor = Native FunctionPrototype,
    PromiseConstructor = Native FunctionPrototype,
    RegexpConstructor = Native FunctionPrototype,
    DateConstructor = Native FunctionPrototype,
    ProxyConstructor = Native FunctionPrototype,
    DateTimeFormatConstructor = Native FunctionPrototype,
    NumberFormatConstructor = Native FunctionPrototype,
    PluralRulesConstructor = Native FunctionPrototype,
    CollatorConstructor = Native FunctionPrototype,
    ListFormatConstructor = Native FunctionPrototype,
    RelativeTimeFormatConstructor = Native FunctionPrototype,
    LocaleConstructor = Native FunctionPrototype,
    SegmenterConstructor = Native FunctionPrototype,
    DisplayNamesConstructor = Native FunctionPrototype,
    DurationFormatConstructor = Native FunctionPrototype,
    BufferConstructor = Native FunctionPrototype,
    SharedBufferConstructor = Native FunctionPrototype,
    TypedArrayConstructor = Native FunctionPrototype,
    Int8ArrayConstructor = Native TypedArrayConstructor,
    Uint8ArrayConstructor = Native TypedArrayConstructor,
    Uint8ClampedArrayConstructor = Native TypedArrayConstructor,
    Int16ArrayConstructor = Native TypedArrayConstructor,
    Uint16ArrayConstructor = Native TypedArrayConstructor,
    Int32ArrayConstructor = Native TypedArrayConstructor,
    Uint32ArrayConstructor = Native TypedArrayConstructor,
    BigInt64ArrayConstructor = Native TypedArrayConstructor,
    BigUint64ArrayConstructor = Native TypedArrayConstructor,
    Float16ArrayConstructor = Native TypedArrayConstructor,
    Float32ArrayConstructor = Native TypedArrayConstructor,
    Float64ArrayConstructor = Native TypedArrayConstructor,
    DataViewConstructor = Native FunctionPrototype,
    WasmModuleConstructor = Native FunctionPrototype,
    WasmInstanceConstructor = Native FunctionPrototype,
    WasmMemoryConstructor = Native FunctionPrototype,
    WasmTableConstructor = Native FunctionPrototype,
    WasmGlobalConstructor = Native FunctionPrototype,
    WasmTagConstructor = Native FunctionPrototype,
    WasmExceptionConstructor = Native FunctionPrototype,
    TemporalInstantConstructor = Native FunctionPrototype,
    TemporalDateConstructor = Native FunctionPrototype,
    TemporalTimeConstructor = Native FunctionPrototype,
    TemporalDateTimeConstructor = Native FunctionPrototype,
    TemporalZonedDateTimeConstructor = Native FunctionPrototype,
    TemporalDurationConstructor = Native FunctionPrototype,
    TemporalYearMonthConstructor = Native FunctionPrototype,
    TemporalMonthDayConstructor = Native FunctionPrototype,
    WasmCompileErrorConstructor = Native ErrorConstructor,
    WasmLinkErrorConstructor = Native ErrorConstructor,
    WasmRuntimeErrorConstructor = Native ErrorConstructor,
    // Functions that algorithms ask for by themselves.
    ArrayValues = Native FunctionPrototype,
    ArrayFrom = Native FunctionPrototype,
    ObjectToText = Native FunctionPrototype,
    ErrorToText = Native FunctionPrototype,
    StackGetter = Native FunctionPrototype,
    StackSetter = Native FunctionPrototype,
    ArrayIteratorNext = Native FunctionPrototype,
    MapEntries = Native FunctionPrototype,
    SetValues = Native FunctionPrototype,
    MapIteratorNext = Native FunctionPrototype,
    SetIteratorNext = Native FunctionPrototype,
    TextIteratorNext = Native FunctionPrototype,
    TextIterate = Native FunctionPrototype,
    GeneratorNext = Native FunctionPrototype,
    IteratorSelf = Native FunctionPrototype,
    ThrowTypeError = Native FunctionPrototype,
    Eval = Native FunctionPrototype,
    HasInstance = Native FunctionPrototype,
    ArraySpecies = Native FunctionPrototype,
    PromiseThen = Native FunctionPrototype,
    PromiseResolve = Native FunctionPrototype,
    RegexpExec = Native FunctionPrototype,
}

/// Cells of the row of a global object.
pub const GLOBAL_ROOM: usize = 8;

/// How many numbers the intrinsics have. Those of the objects that other crates' tables make go on from here.
pub const HOMES: Home = INTRINSICS.len() as Home;

impl Realm {
    /// The object that a table made under this number.
    #[inline]
    pub fn home(mem: &Mem, realm: Ref<Realm>, of: Home) -> Ref<Object> {
        let v = mem.get(realm).intrinsics.get(mem, of.into());
        v.and_then(ObjectValue::as_object)
            .unwrap_or_else(|| panic!("home {of} is not made"))
    }

    #[inline]
    pub fn get(mem: &Mem, realm: Ref<Realm>, of: Intrinsic) -> Ref<Object> {
        let v = mem.get(realm).intrinsics.get(mem, of as u32);
        v.and_then(ObjectValue::as_object)
            .unwrap_or_else(|| panic!("the intrinsic {of:?} is not made"))
    }
}

/// Stands for an intrinsic that no table has: a path that calls it goes on no further, for the reason of its name.
pub fn absent(call: &mut builtins::Call<'_, '_>) -> Result<Value, builtins::Stop> {
    let i = call.with.as_int().expect("the intrinsic's number");
    Err(builtins::Stop::Gap(NOT_BUILT[i as usize]))
}

/// The key a table writes: `@@iterator` for the symbol, or a text.
pub fn key_of(store: &renderer_content::store::Store, text: &str) -> Name {
    match text.strip_prefix("@@") {
        Some(symbol) => store.symbol_of(Symbol {
            description: Some(store.name(&format!("Symbol.{symbol}"))),
            sort: SymbolSort::Known,
        }),
        None => store.name(text),
    }
}

#[inline]
pub fn realm_value(realm: Ref<Realm>) -> Value {
    Value::handle::<{ tag::STATE }, _>(realm)
}

/// Runs in the realm of `A` the machine of the number in `B` on what the cells behind it hold, or what `Interpreter::cross` puts in
/// its place, and goes back to the realm that ran before.
pub fn in_realm(s: &mut Step<'_, '_>) -> Next {
    let realm = |s: &Step<'_, '_>, cell| {
        s.at(cell)
            .as_handle::<{ tag::STATE }, _>()
            .expect("a realm")
    };
    if s.stage() == 0 {
        s.set(HOME, realm_value(s.interpreter.realm));
        s.catch_at(THREW);
        let inside = realm(s, A);
        s.interpreter.enter_realm(s.mem, inside);
        let machine = Machine::of(s.at(B).as_int().expect("a machine's number"));
        return s.run(machine, [C, D, E].map(|cell| s.at(cell)), GOT, RETURNED);
    }
    let home = realm(s, HOME);
    s.interpreter.enter_realm(s.mem, home);
    if s.stage() == RETURNED {
        Next::Return(s.at(GOT))
    } else {
        Next::Throw(s.caught())
    }
}
const HOME: usize = OWN;
const GOT: usize = OWN + 1;
const RETURNED: i32 = 1;
const THREW: i32 = 2;

/// A path has one realm that runs, whichever function that is of: ECMAScript §9.4 Execution Contexts keeps one in each context, and
/// here a frame of `Machine::InRealm` lies between two that are of different ones. A path of one realm pays nothing for it.
impl Interpreter<'_> {
    pub fn enter_realm(&mut self, mem: &mut Mem, realm: Ref<Realm>) {
        if realm != self.realm {
            (self.realm, self.is_inner) = (realm, mem.get(realm).is_inner != 0);
            mem.edit(self.path).realm = realm;
        }
    }

    /// The object that stands for a window becomes the global object `other` of the realm `new`, whose scripts did not run yet, or without a
    /// realm that other object. `old`: the realm whose global object it is, which has the other then. HTML §7.2.3 The WindowProxy exotic
    /// object has another [[Window]] where a navigation gives the browsing context one.
    pub fn exchange_globals(
        &mut self,
        mem: &mut Mem,
        stays: Ref<Object>,
        old: Option<Ref<Realm>>,
        (other, new): (Ref<Object>, Option<Ref<Realm>>),
    ) {
        Object::exchange(mem, stays, other);
        for (realm, global, before) in [(new, stays, other), (old, other, stays)] {
            let Some(realm) = realm else {
                continue;
            };
            mem.edit(realm).global = global;
            let list = *mem.get(realm).intrinsics;
            list.set(mem, Intrinsic::Global as u32, Value::object(global));
            let own = self.own(mem, global, Key::Name(self.store.name("globalThis")));
            if let Some(own) = own.filter(|own| own.value == Value::object(before)) {
                self.write(mem, global, own.place, Value::object(global));
            }
        }
    }

    /// The built-in, which no script gets to see, runs in the realm of who calls it, and what it throws is of that.
    pub fn has_no_realm(mem: &mut Mem, native: Ref<Object>) {
        debug_assert!(
            mem.get(native).is(Class::Native),
            "a page's function has one"
        );
        mem.edit(native).set_own_cell(function::REALM, Value::HOLE);
    }

    /// Whether the function is of another realm than the one that runs.
    #[inline(always)]
    pub fn leaves_realm(&self, mem: &Mem, function: &Object) -> bool {
        (self.is_inner || function.has(flag::INNER)) && self.is_of_another(mem, function)
    }

    #[inline(never)]
    fn is_of_another(&self, mem: &Mem, function: &Object) -> bool {
        self.realm_of(mem, function)
            .is_some_and(|realm| realm != self.realm)
    }

    /// ECMAScript §7.3.24 GetFunctionRealm ( obj ), or none for what is no function, for a proxy that was revoked and for a built-in that
    /// runs in whichever realm calls it: see `has_no_realm`.
    pub fn realm_of(&self, mem: &Mem, function: &Object) -> Option<Ref<Realm>> {
        let mut at = function;
        loop {
            match at.class() {
                Class::Function => {
                    let of = environment_of(at.own_cell(function::ENVIRONMENT));
                    return Some(modules::realm_of(mem, of));
                }
                Class::Native => {
                    let realm = at.own_cell(function::REALM);
                    return realm.as_handle::<{ tag::STATE }, _>();
                }
                Class::Bound | Class::Proxy => at = mem.get(at.own_cell(0).as_object()?),
                _ => return None,
            }
        }
    }

    /// Whether the function is what its own realm has as this intrinsic.
    pub fn is_own(&self, mem: &Mem, function: Ref<Object>, of: Intrinsic) -> bool {
        let realm = self.realm_of(mem, mem.get(function));
        realm.is_some_and(|realm| Realm::get(mem, realm, of) == function)
    }

    /// Has what is put on the stack next run in this realm, and the path in the one that it is in once that has returned.
    #[cold]
    pub fn cross(&mut self, mem: &mut Mem, stack: &mut Stack, realm: Ref<Realm>) {
        let given = operands([realm_value(realm)]);
        self.push_machine(mem, stack, Machine::InRealm, &given);
        let frame = stack.frame();
        frame[machine::cell::STAGE as usize] = Value::int(RETURNED);
        frame[machine::cell::INTO as usize] = Value::int(GOT as i32);
        frame[machine::cell::CATCH as usize] = Value::int(THREW);
        frame[HOME] = realm_value(self.realm);
        self.enter_realm(mem, realm);
    }

    /// The realm of the script that called what stands on top of the stack.
    pub fn realm_before(&self, mem: &Mem, stack: &Stack) -> Ref<Realm> {
        let below = |frame: &Frame| stack.caller(mem, *frame);
        for frame in std::iter::successors(Some(stack.running()), below) {
            let cell = |at| stack.cell(mem, frame, at);
            match cell(machine::cell::MACHINE as usize).as_int() {
                Some(number) if number == Machine::InRealm.number() => {
                    let home = cell(HOME).as_handle::<{ tag::STATE }, _>();
                    return home.expect("a realm");
                }
                Some(_) => {}
                None => break,
            }
        }
        self.realm
    }

    #[inline]
    pub fn intrinsic(&self, mem: &Mem, of: Intrinsic) -> Ref<Object> {
        Realm::get(mem, self.realm, of)
    }

    /// A new built-in function, and what it is made with.
    pub fn native(&self, mem: &mut Mem, number: u32, with: Value) -> Ref<Object> {
        let above = mem.get(self.realm).function_prototype;
        let (shape, room) = (self.roots[7], function::ROOM + 1);
        let (r, native) = Object::make(mem, Class::Native, shape, above, room);
        native.set_own_cell(function::CODE, Value::int(number as i32));
        native.set_own_cell(1, with);
        native.set_own_cell(function::REALM, realm_value(self.realm));
        if self.is_inner {
            native.raise(flag::INNER);
        }
        r
    }

    /// A new realm of the kind beside the one that runs, and goes on to.
    pub fn another_realm(&mut self, mem: &mut Mem, kind: u8) -> Ref<Realm> {
        let home = (self.realm, self.is_inner);
        let new = self.make_realm(mem, true, kind);
        (self.realm, self.is_inner) = home;
        new
    }

    /// ECMAScript §9.3.1 InitializeHostDefinedRealm ( ), which it leaves as the interpreter's. `is_inner`: the path has others that
    /// were there before.
    pub fn make_realm(&mut self, mem: &mut Mem, is_inner: bool, kind: u8) -> Ref<Realm> {
        let (realm, new) = mem.make::<Realm>(0);
        (new.is_inner, new.kind) = (is_inner.into(), kind.into());
        (self.realm, self.is_inner) = (realm, is_inner);
        let tables = &self.store.tables;
        let list = List::of_defaults(mem, tables.homes.len() as u32);
        for (this, home) in tables.homes.iter().enumerate() {
            let this = this as Home;
            let class = match home.class {
                Class::Native if this != Intrinsic::FunctionPrototype as Home => continue,
                _ if this == Intrinsic::Global as Home => tables.global.0,
                class => class,
            };
            let prototype = home.above.map_or(Ref::NONE, |above| {
                let above = list.get(mem, above.into()).and_then(ObjectValue::as_object);
                above.expect("a prototype is made before what has it")
            });
            let shape = match class {
                Class::Native => self.roots[7],
                _ => ShapeId::root(class.own()),
            };
            let room = (class.own() as usize + 1).max(8);
            debug_assert!(
                this != Intrinsic::Global as Home || room == GLOBAL_ROOM,
                "a global object is as large as what stands for one"
            );
            let (r, new) = Object::make(mem, class, shape, prototype, room);
            const FUNCTION: Home = Intrinsic::FunctionPrototype as Home;
            const TEXT: Home = Intrinsic::TextPrototype as Home;
            const NUMBER: Home = Intrinsic::NumberPrototype as Home;
            const BOOLEAN: Home = Intrinsic::BooleanPrototype as Home;
            const ARRAY: Home = Intrinsic::ArrayPrototype as Home;
            const JS_TAG: Home = Intrinsic::WasmJsTag as Home;
            match this {
                FUNCTION => {
                    new.set_own_cell(function::CODE, Value::int(builtins::NOTHING as i32));
                    new.set_own_cell(function::REALM, realm_value(realm));
                    if is_inner {
                        new.raise(flag::INNER);
                    }
                }
                TEXT => new.fill(&[Value::name(Name::EMPTY.0), Value::int(0)]),
                NUMBER => new.set_own_cell(0, Value::int(0)),
                BOOLEAN => new.set_own_cell(0, Value::FALSE),
                ARRAY => {
                    let (elements, _) = mem.make::<Elements>(0);
                    let elements = Value::handle::<{ tag::STATE }, _>(elements);
                    mem.edit(r).set_own_cell(array::ELEMENTS, elements);
                }
                JS_TAG => {
                    let tag = Tag::of_scripts(mem, self.store, Value::object(r));
                    mem.edit(r).set_own_cell(0, Tag::value(tag));
                }
                _ => {}
            }
            list.set(mem, this.into(), Value::object(r));
        }
        let all = *list;
        let made = |mem: &Mem, of: Home| {
            let v = all.get(mem, of.into()).and_then(ObjectValue::as_object);
            v.expect("made just now")
        };
        let object_prototype = made(mem, Intrinsic::ObjectPrototype as Home);
        let function_prototype = made(mem, Intrinsic::FunctionPrototype as Home);
        let (array, text) = (
            made(mem, Intrinsic::ArrayPrototype as Home),
            made(mem, Intrinsic::TextPrototype as Home),
        );
        let global = made(mem, Intrinsic::Global as Home);
        let mut above = tables.global.1.iter();
        let above = above.find(|(kinds, _)| kinds & kind != 0);
        let (_, above) = above.expect("a prototype for each kind of global object");
        mem.edit(global).prototype = made(mem, *above);
        let empty = self.roots[0];
        let (lexicals, _) = Object::make(mem, Class::Ordinary, empty, Ref::NONE, 8);
        let templates = crate::map::Map::new(mem);
        let new = mem.edit(realm);
        (new.global, new.lexicals, new.intrinsics) = (global, lexicals, list);
        (new.object_prototype, new.function_prototype) = (object_prototype, function_prototype);
        (new.array_prototype, new.text_prototype) = (array, text);
        new.templates = templates;
        for (number, native) in tables.natives.iter().enumerate() {
            if native.kinds & kind == 0 {
                continue;
            }
            self.install(mem, all, number as u32, native);
        }
        for i in 0..INTRINSICS.len() as u32 {
            if all.get(mem, i).is_none_or(|v| v == Value::HOLE) {
                let absent = self.loose(mem, "absent", Value::int(i as i32));
                all.set(mem, i, absent);
            }
        }
        for constant in &tables.constants {
            let (home, name, constant, attributes) = *constant;
            // Of a constructor that a realm of this kind has not.
            if all.get(mem, home.into()).is_none_or(|v| v == Value::HOLE) {
                continue;
            }
            let value = match constant {
                Constant::Number(v) => Value::number(v),
                Constant::Text(text) => Value::name(self.store.name(text).0),
                Constant::Undefined => Value::UNDEFINED,
                Constant::Symbol(name) => Value::name(name.0),
                Constant::Object(of) => Value::object(made(mem, of as Home)),
                Constant::Home(of) => Value::object(made(mem, of)),
                Constant::SameAs(home, name) => {
                    let (from, name) = (made(mem, home), key_of(self.store, name));
                    let same = self.get_now(mem, from, Key::of(self.store, name));
                    if same == Value::UNDEFINED {
                        continue;
                    }
                    same
                }
                Constant::Same(home, name) => {
                    let (from, name) = (made(mem, home as Home), key_of(self.store, name));
                    self.get_now(mem, from, Key::of(self.store, name))
                }
            };
            let (home, name) = (made(mem, home), key_of(self.store, name));
            self.define_own(mem, home, Key::of(self.store, name), value, attributes);
        }
        for (home, names) in &tables.unscopables {
            let (unscopables, _) = Object::make(mem, Class::Ordinary, empty, Ref::NONE, 8);
            for name in names {
                let key = Key::Name(self.store.name(name));
                self.define_own(mem, unscopables, key, Value::TRUE, crate::store::PLAIN);
            }
            let (key, value) = (Key::Name(Name::UNSCOPABLES), Value::object(unscopables));
            let home = made(mem, *home);
            self.define_own(mem, home, key, value, CONFIGURABLE);
        }
        realm
    }

    fn install(&mut self, mem: &mut Mem, list: Cells, number: u32, native: &Native) {
        let home = list
            .get(mem, native.home.into())
            .and_then(ObjectValue::as_object);
        let r = self.native(mem, number, Value::HOLE);
        let name = key_of(self.store, native.name);
        if let Some(this) = native.is {
            let above = self.store.tables.homes[this as usize].above;
            let above = above.expect("only an object that is no function has none");
            if above != Intrinsic::FunctionPrototype as Home {
                let above = list.get(mem, above.into()).and_then(ObjectValue::as_object);
                mem.edit(r).prototype = above.expect("a parent class is made first");
            }
            list.set(mem, this.into(), Value::object(r));
        }
        let home = home.expect("a home is made before its functions");
        let key = Key::of(self.store, name);
        match native.role {
            Role::Loose | Role::Later => {}
            Role::Method => self.define_own(mem, home, key, Value::object(r), HIDDEN),
            Role::Fixed(attributes) => {
                self.define_own(mem, home, key, Value::object(r), attributes)
            }
            Role::Getter | Role::Setter => {
                let old = self.own(mem, home, key);
                let (mut get, mut set) = old.map_or((Value::UNDEFINED, Value::UNDEFINED), |old| {
                    let accessor = mem.get(Accessor::at(old.value));
                    (accessor.get, accessor.set)
                });
                if native.role == Role::Getter {
                    get = Value::object(r);
                } else {
                    set = Value::object(r);
                }
                let accessor = Accessor::of(mem, get, set);
                match old.map(|old| old.place) {
                    // The global object has more properties than cells.
                    Some(place @ (Place::Cell(_) | Place::Entry(..))) => {
                        self.write(mem, home, place, accessor);
                    }
                    Some(place) => unreachable!("a new object's accessor lies at {place:?}"),
                    None => {
                        // Web IDL §3.7.6 Attributes: those of an interface are enumerable.
                        // ECMAScript gives the global object no accessor: those that it has are a Window's.
                        const INTERFACES: std::ops::RangeInclusive<Home> =
                            Intrinsic::WasmModulePrototype as Home
                                ..=Intrinsic::WasmExceptionPrototype as Home;
                        let is_own = native.home < HOMES
                            && native.home != Intrinsic::Global as Home
                            && !INTERFACES.contains(&native.home);
                        let shown = if is_own { 0 } else { ENUMERABLE };
                        self.add(mem, home, key, accessor, CONFIGURABLE | ACCESSOR | shown);
                    }
                }
            }
            Role::Factory(prototype) => {
                let prototype = list.get(mem, prototype.into()).expect("made before");
                self.define_own(mem, r, Key::Name(Name::PROTOTYPE), prototype, 0);
                self.define_own(mem, home, key, Value::object(r), HIDDEN);
            }
            Role::Constructor(prototype) | Role::Abstract(prototype) => {
                if let Some(prototype) = prototype {
                    let prototype = list.get(mem, prototype.into()).expect("made before");
                    let of = Key::Name(Name::PROTOTYPE);
                    self.define_own(mem, r, of, prototype, 0);
                    let prototype = prototype.as_object().expect("a prototype is an object");
                    let constructor = Key::Name(Name::CONSTRUCTOR);
                    // Those of the generator functions cannot be written.
                    let hidden = matches!(native.role, Role::Constructor(_))
                        || native.is == Some(Intrinsic::TypedArrayConstructor as Home);
                    let attributes = if hidden { HIDDEN } else { CONFIGURABLE };
                    // That of iterators is an accessor, which stands already.
                    if self.own(mem, prototype, constructor).is_none() {
                        self.define_own(mem, prototype, constructor, Value::object(r), attributes);
                    }
                }
                if matches!(native.role, Role::Constructor(_))
                    && native.is != Some(Intrinsic::TypedArrayConstructor as Home)
                {
                    self.define_own(mem, home, key, Value::object(r), HIDDEN);
                }
            }
        }
        if native.is == Some(Intrinsic::ThrowTypeError as Home) {
            // §10.2.4.1 %ThrowTypeError% ( ).
            self.restrict(mem, r, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{INTRINSICS, NOT_BUILT};
    use crate::interpret::Interpreter;
    use crate::object::{ObjectValue, function};
    use crate::store::Store;
    use renderer_heap::{Value, World};

    /// The intrinsics that no table has yet: the diff that builds one takes it out of this list.
    #[test]
    fn what_is_absent_is_said() {
        let store = Store::new();
        let mut world = World::new(&crate::heap(1 << 32));
        let mut interpreter = Interpreter::new(&store);
        interpreter.path(&mut world.mem);
        let absent = Value::int(crate::builtins::Tables::new().number_of("absent") as i32);
        let mem = &world.mem;
        let list = &mem.get(interpreter.realm).intrinsics;
        let is_absent = |i: &u32| {
            let r = list.get(mem, *i).and_then(ObjectValue::as_object);
            let r = r.expect("every intrinsic is an object");
            INTRINSICS[*i as usize].1 == crate::object::Class::Native
                && mem.get(r).own_cell(function::CODE) == absent
        };
        let absent = (0..INTRINSICS.len() as u32).filter(is_absent);
        let absent: Vec<&str> = absent.map(|i| &NOT_BUILT[i as usize][14..]).collect();
        assert_eq!(absent, [""; 0]);
    }
}
