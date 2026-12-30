//! Compiled code: the instructions of one function over a frame of at most 256 cells, which an instruction names by a
//! byte. An instruction takes eight bytes and is one unit of a path's work.

use crate::store::Name;
use renderer_heap::Value;

/// A cell of the frame.
pub type Reg = u8;

/// The fixed cells of a frame. The first is the stack's own.
pub mod cell {
    use super::Reg;
    /// Where the function goes on, while it does not run.
    pub const PC: Reg = 1;
    pub const ENVIRONMENT: Reg = 2;
    pub const FUNCTION: Reg = 3;
    pub const THIS: Reg = 4;
    /// The first parameter.
    pub const FIRST: Reg = 5;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Compare {
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Equal,
    NotEqual,
    StrictEqual,
    StrictNotEqual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Math {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Exp,
    And,
    Or,
    Xor,
    Shl,
    Sar,
    Shr,
}

/// In the place of the count of an `Eval`'s arguments: an array in the cell behind `this` holds them.
pub const SPREADS: u8 = u8::MAX;

/// `at` is a target in `ops`, `site` a place in the thread's caches, counted from the code's first. An instruction writes `to` where it ends
/// without a throw and never before, as that may be the cell of a variable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Move {
        to: Reg,
        from: Reg,
    },
    Int {
        to: Reg,
        value: i32,
    },
    Constant {
        to: Reg,
        index: u32,
    },

    Add {
        to: Reg,
        a: Reg,
        b: Reg,
    },
    Sub {
        to: Reg,
        a: Reg,
        b: Reg,
    },
    Mul {
        to: Reg,
        a: Reg,
        b: Reg,
    },
    Math {
        math: Math,
        to: Reg,
        a: Reg,
        b: Reg,
    },
    /// `a + value`, which appends to a text.
    AddInt {
        to: Reg,
        a: Reg,
        value: i32,
    },
    /// `a - value`, of numbers whatever `a` is.
    SubInt {
        to: Reg,
        a: Reg,
        value: i32,
    },
    MathInt {
        math: Math,
        to: Reg,
        a: Reg,
        value: i32,
    },
    Compare {
        compare: Compare,
        to: Reg,
        a: Reg,
        b: Reg,
    },
    /// The same with a constant for `b`.
    CompareConstant {
        compare: Compare,
        to: Reg,
        a: Reg,
        index: u8,
    },
    Not {
        to: Reg,
        a: Reg,
    },
    Negate {
        to: Reg,
        a: Reg,
    },
    ToNumber {
        to: Reg,
        a: Reg,
    },
    /// ECMAScript §7.1.3 ToNumeric ( value ), and what §13.4 Update Expressions make of that.
    ToNumeric {
        to: Reg,
        a: Reg,
    },
    Increase {
        to: Reg,
        a: Reg,
        by: i8,
    },
    BitNot {
        to: Reg,
        a: Reg,
    },
    TypeOf {
        to: Reg,
        a: Reg,
    },
    /// ECMAScript §7.1.17 ToString ( argument ), as a template asks it.
    ToText {
        to: Reg,
        a: Reg,
    },
    /// ECMAScript §7.1.19 ToPropertyKey ( argument ), of a key that is computed before the value behind it.
    ToKey {
        to: Reg,
        a: Reg,
    },
    /// ECMAScript §13.10.1 Runtime Semantics: Evaluation of `a in b` and `a instanceof b`.
    In {
        to: Reg,
        a: Reg,
        b: Reg,
    },
    InstanceOf {
        to: Reg,
        a: Reg,
        b: Reg,
    },

    Jump {
        at: u32,
    },
    JumpTrue {
        a: Reg,
        at: u32,
    },
    JumpFalse {
        a: Reg,
        at: u32,
    },
    /// `a < b` between two values, or its negation, which differs from `a >= b` for NaN and undefined.
    JumpLess {
        a: Reg,
        b: Reg,
        at: u32,
    },
    JumpNotLess {
        a: Reg,
        b: Reg,
        at: u32,
    },
    JumpStrictEqual {
        a: Reg,
        b: Reg,
        at: u32,
    },
    JumpNotStrictEqual {
        a: Reg,
        b: Reg,
        at: u32,
    },
    JumpNullish {
        a: Reg,
        at: u32,
    },
    JumpIf {
        compare: Compare,
        a: Reg,
        b: Reg,
        at: u32,
    },
    JumpUnless {
        compare: Compare,
        a: Reg,
        b: Reg,
        at: u32,
    },
    /// The same two with a constant for `b`. `compare` is no `StrictNotEqual`, for which the other of the two stands.
    JumpIfConstant {
        compare: Compare,
        a: Reg,
        index: u8,
        at: u32,
    },
    JumpUnlessConstant {
        compare: Compare,
        a: Reg,
        index: u8,
        at: u32,
    },

    /// A binding used before its declaration ran is a ReferenceError; `name` is the constant that says which.
    Initialized {
        a: Reg,
        name: u32,
    },
    /// An assignment to a constant is a TypeError.
    ConstantAssigned {
        using: bool,
    },
    /// Explicit Resource Management §2.1.3 NewDisposeCapability ( ) into the cell.
    OpenDisposal {
        to: Reg,
    },
    /// §2.1.4 AddDisposableResource of the value to the capability in the cell `of`.
    Use {
        of: Reg,
        a: Reg,
        is_async: bool,
    },
    /// §2.1.8 DisposeResources: `to` gets what is to be waited for before this runs again, and at the end it goes on at `at`, or throws.
    Dispose {
        to: Reg,
        of: Reg,
        at: u32,
    },
    /// The value was thrown before or while the capability's resources are disposed of.
    DisposeThrew {
        of: Reg,
        a: Reg,
    },
    /// An assignment to a call and `delete` of a property of `super` are a ReferenceError; `what` is the constant with its
    /// message.
    NoReference {
        what: u32,
    },
    GetGlobal {
        to: Reg,
        site: u32,
    },
    /// As `GetGlobal`, with undefined for a name nobody declared: ECMAScript §13.5.3 The typeof Operator.
    GetGlobalOrUndefined {
        to: Reg,
        site: u32,
    },
    /// ECMAScript §9.1.1.2.1 HasBinding ( N ) of the object of a `with`, or of the one that has what an `eval` declared: false
    /// for the hole that stands there before one did. What reads and writes the name then are `GetProperty` and `SetProperty`:
    /// ECMAScript §9.1.1.2.6 GetBindingValue ( N, S ) and §9.1.1.2.5 SetMutableBinding ( N, V, S ) look for it once more, and
    /// Chrome 159 does not.
    HasName {
        to: Reg,
        object: Reg,
        is_with: bool,
        site: u32,
    },
    /// ECMAScript §9.1.1.1.2 CreateMutableBinding ( N, D ) of a variable that an `eval` declares, in the object in the cell, which is
    /// made in the place of a hole.
    DeclareName {
        object: Reg,
        site: u32,
    },
    /// ECMAScript §7.1.18 ToObject ( argument ) of what a `with` stands before.
    ToObject {
        to: Reg,
        a: Reg,
    },
    /// The global object.
    Global {
        to: Reg,
    },
    SetGlobal {
        value: Reg,
        site: u32,
    },
    /// Lets an element of a sloppy function's `arguments` be the parameter that lives in the cell `index` of the
    /// environment: ECMAScript §10.4.4.7 CreateMappedArgumentsObject ( func, formals, argumentsList, env ), step 19.
    Share {
        arguments: Reg,
        parameter: u16,
        index: u32,
    },
    /// The element of the array of the arguments behind the parameters that have cells, undefined past its end.
    Argument {
        to: Reg,
        array: Reg,
        index: u32,
    },
    /// An array of those from one on.
    ArgumentsFrom {
        to: Reg,
        array: Reg,
        from: u32,
    },
    /// Keeps `count` cells from `from` on, which are free for others then: the first names what was kept, and `to`, which
    /// may be another of them, gets the value.
    Spill {
        from: Reg,
        count: u8,
        value: Reg,
        to: Reg,
    },
    /// Gives the cells back what `Spill` kept, and `to` the value that the other cell has meanwhile.
    Unspill {
        from: Reg,
        count: u8,
        value: Reg,
        to: Reg,
    },
    /// A BigInt literal, whose digits are the site's name.
    BigInt {
        to: Reg,
        site: u32,
    },
    /// ECMAScript §9.1.1.4.16 CreateGlobalVarBinding ( name, deletable ), or of a function.
    DeclareGlobal {
        site: u32,
        function: bool,
        /// Whether it can not be deleted, as those of a script and unlike those of an `eval`.
        stays: bool,
        /// Whether it is only looked at whether it can be declared.
        asks: bool,
    },
    /// Lets later scripts see a lexical declaration of this one, which lives in the cell of its environment whose number the
    /// cell `index` has.
    DeclareLexical {
        site: u32,
        index: Reg,
        constant: bool,
    },

    PushEnvironment {
        cells: u32,
    },
    PopEnvironment,
    /// ECMAScript §14.7.4.4 CreatePerIterationEnvironment ( perIterationBindings ).
    CopyEnvironment,
    GetCell {
        to: Reg,
        up: u16,
        index: u32,
    },
    SetCell {
        value: Reg,
        up: u16,
        index: u32,
    },
    /// As `GetCell` of a binding that may have no value yet: the `this` of a derived constructor.
    GetCellOrHole {
        to: Reg,
        up: u16,
        index: u32,
    },
    /// Writes a binding's first value.
    InitCell {
        value: Reg,
        up: u16,
        index: u32,
    },

    GetProperty {
        to: Reg,
        object: Reg,
        site: u32,
    },
    /// The same of what is called behind it: `object` goes into the cell behind `to`, as a call has its `this`.
    GetMethod {
        to: Reg,
        object: Reg,
        site: u32,
    },
    SetProperty {
        object: Reg,
        value: Reg,
        site: u32,
    },
    GetItem {
        to: Reg,
        object: Reg,
        key: Reg,
    },
    SetItem {
        object: Reg,
        key: Reg,
        value: Reg,
    },
    /// ECMAScript §13.5.1.2 Runtime Semantics: Evaluation of `delete object[key]`.
    Delete {
        to: Reg,
        object: Reg,
        key: Reg,
    },
    /// ECMAScript §13.3.7.3 MakeSuperPropertyReference: `super[key]`, read from the prototype of `home` for `this`.
    GetSuper {
        to: Reg,
        home: Reg,
        key: Reg,
        this: Reg,
    },
    SetSuper {
        home: Reg,
        key: Reg,
        value: Reg,
        this: Reg,
    },
    /// ECMAScript §7.3.31 PrivateGet ( O, P ) and the operations beside it. The key is a cell with the private name.
    GetPrivate {
        to: Reg,
        object: Reg,
        key: Reg,
    },
    SetPrivate {
        object: Reg,
        key: Reg,
        value: Reg,
    },
    HasPrivate {
        to: Reg,
        object: Reg,
        key: Reg,
    },
    /// ECMAScript §7.3.28 PrivateFieldAdd ( O, P, value ) and §7.3.29 PrivateMethodOrAccessorAdd ( O, method ).
    DefinePrivate {
        object: Reg,
        key: Reg,
        value: Reg,
        member: Member,
    },
    /// A new private name of the description in the constant.
    PrivateName {
        to: Reg,
        name: u32,
    },
    /// An object with the keys of `literal` and the values in the cells from `from` on.
    Object {
        to: Reg,
        from: Reg,
        literal: u32,
    },
    Array {
        to: Reg,
        from: Reg,
        count: u8,
    },
    Push {
        array: Reg,
        value: Reg,
    },
    /// Appends what `from` iterates.
    AppendAll {
        array: Reg,
        from: Reg,
    },
    /// ECMAScript §7.3.7 CreateDataPropertyOrThrow ( O, P, V ) and §10.2.8 DefineMethodProperty.
    Define {
        object: Reg,
        key: Reg,
        value: Reg,
        member: Member,
    },
    /// ECMAScript §13.2.5.5 Runtime Semantics: PropertyDefinitionEvaluation of `__proto__: value`.
    SetPrototype {
        object: Reg,
        value: Reg,
    },
    /// ECMAScript §7.3.25 CopyDataProperties ( target, source, excludedItems ).
    CopyProperties {
        object: Reg,
        from: Reg,
    },
    /// The same into a new object, without the keys in the `count` cells from `keys` on.
    CopyRest {
        to: Reg,
        from: Reg,
        keys: Reg,
        count: u8,
    },
    /// Throws a TypeError if the cell, which a pattern takes apart, is undefined or null.
    TakesApart {
        a: Reg,
    },
    /// ECMAScript §22.2.4.1 RegExp ( pattern, flags ) of a literal.
    Regexp {
        to: Reg,
        regexp: u32,
    },
    /// ECMAScript §13.2.8.4 GetTemplateObject ( templateLiteral ).
    TemplateObject {
        to: Reg,
        template: u32,
    },

    /// ECMAScript §7.4.4 GetIterator ( obj, kind ) into the cell `to`. The instruction behind it reads the iterator's `next`
    /// into the cell behind, and is passed by where the engine iterates the object itself and counts in that cell. The
    /// third cell says whether the iterator is done or threw.
    Iterate {
        to: Reg,
        from: Reg,
        is_async: bool,
        /// Whether the engine may iterate the object itself.
        itself: bool,
    },
    /// ECMAScript §7.4.8 IteratorStepValue ( iteratorRecord ), or goes on at `at` where it is done.
    Step {
        to: Reg,
        iterator: Reg,
        at: u32,
    },
    /// The same with undefined where it is done, as a pattern takes it.
    StepOr {
        to: Reg,
        iterator: Reg,
    },
    /// Goes on at `at` if the result `a` of an iterator says that it is done: ECMAScript §7.4.6 IteratorComplete (
    /// iteratorResult ).
    Done {
        a: Reg,
        at: u32,
    },
    /// Throws a TypeError if the cell, what an iterator returned, is no object.
    IsObject {
        a: Reg,
    },
    /// ECMAScript §7.4.11 IteratorClose ( iteratorRecord, completion ), unless it is done; with `throws` what the iterator
    /// throws is dropped for what is thrown already.
    Close {
        iterator: Reg,
        throws: bool,
    },
    /// ECMAScript §14.7.5.9 EnumerateObjectProperties ( O ): the keys into `to`, the count of those visited behind it, and
    /// the object behind that.
    Enumerate {
        to: Reg,
        object: Reg,
    },
    NextKey {
        to: Reg,
        keys: Reg,
        at: u32,
    },

    Closure {
        to: Reg,
        form: Form,
        function: u32,
    },
    /// ECMAScript §10.2.7 MakeMethod ( F, homeObject ).
    SetHome {
        function: Reg,
        home: Reg,
    },
    /// ECMAScript §10.2.9 SetFunctionName ( F, name, prefix ) with a key found at run time. A class with a `name` of its own
    /// keeps it.
    SetName {
        function: Reg,
        key: Reg,
        prefix: Prefix,
    },
    /// Throws if the cell is neither a constructor nor null: ECMAScript §15.7.14 Runtime Semantics: ClassDefinitionEvaluation,
    /// step 8.
    Heritage {
        a: Reg,
    },
    /// A class: its constructor into `to` and its prototype behind it, from the parent in `from`, a hole for none, and the
    /// parent's `prototype` behind that.
    Class {
        to: Reg,
        from: Reg,
        function: u32,
    },
    /// Gives a class the function that initializes the fields of its instances: [[Fields]] and [[PrivateMethods]].
    SetFields {
        class: Reg,
        function: Reg,
    },
    /// ECMAScript §7.3.33 InitializeInstanceElements ( O, constructor ).
    Fields {
        this: Reg,
        function: Reg,
    },
    /// ECMAScript §13.3.7.2 GetSuperConstructor ( ).
    SuperConstructor {
        to: Reg,
        function: Reg,
    },
    /// Throws if `this` was bound already.
    Unbound {
        a: Reg,
    },
    /// ECMAScript §10.2.2 [[Construct]], steps 10 to 13, of a derived constructor that returns `a`.
    ReturnDerived {
        a: Reg,
        this: Reg,
    },
    /// ECMAScript §10.2.1.2 OrdinaryCallBindThis ( F, calleeContext, thisArgument ), step 6, of sloppy code.
    SloppyThis,
    /// Calls the function in cell `from` with the `this` behind it and `count` arguments behind that. With `is_bare` nothing was put there
    /// for `this`, which is undefined.
    Call {
        to: Reg,
        from: Reg,
        count: u8,
        is_bare: bool,
    },
    /// The same as `Call`, or as `CallWith` where it `spreads`, of what the name `eval` has: ECMAScript §13.3.6.1 Runtime Semantics:
    /// Evaluation. The function that is `eval` itself evaluates the text here, as the call of this number in the source.
    Eval {
        to: Reg,
        from: Reg,
        count: u8,
        eval: u32,
    },
    New {
        to: Reg,
        from: Reg,
        count: u8,
    },
    /// The same as `Call` with the array in the cell behind `this` for the arguments.
    CallWith {
        to: Reg,
        from: Reg,
    },
    /// Constructs with the constructor in cell `from`, the new.target behind it and `count` arguments behind that, or the
    /// array of them.
    Construct {
        to: Reg,
        from: Reg,
        count: u8,
    },
    ConstructWith {
        to: Reg,
        from: Reg,
    },
    Return {
        a: Reg,
    },
    Throw {
        a: Reg,
    },

    /// A generator's frame rests here for the first time, and its caller gets the generator: ECMAScript §27.5.3.1
    /// GeneratorStart ( generator, generatorBody ).
    Generate {
        to: Reg,
    },
    /// ECMAScript §27.5.3.7 GeneratorYield ( iterResult ), or §27.6.3.8 AsyncGeneratorYield ( value ). The generator goes on
    /// with what it was sent in `to`, and with whether it shall return that in the cell behind it.
    Yield {
        to: Reg,
        a: Reg,
    },
    /// One turn of `yield*`: ECMAScript §15.5.5 Runtime Semantics: Evaluation. The iterator and its `next` lie in the cells
    /// from `iterator` on, and behind them what was received and how. The result is what the inner iterator returned.
    Delegate {
        to: Reg,
        iterator: Reg,
    },
    /// Rests as `Yield` does, with a result object that the inner iterator made.
    YieldResult {
        to: Reg,
        a: Reg,
    },
    /// The promise of an asynchronous function, which its caller gets at the first rest or the end: ECMAScript §27.7.5.1
    /// AsyncFunctionStart ( promiseCapability, asyncFunctionBody ).
    Begin {
        promise: Reg,
    },
    /// ECMAScript §27.7.5.3 Await ( value ).
    Await {
        to: Reg,
        a: Reg,
    },
    /// Settles the promise and leaves the function.
    Finish {
        a: Reg,
        promise: Reg,
        throws: bool,
    },
    /// ECMAScript §13.3.10.1 Runtime Semantics: Evaluation of `import(a)`, with the options in the cell behind it, or undefined.
    Import {
        to: Reg,
        a: Reg,
    },
    ImportMeta {
        to: Reg,
    },
    /// The end of what a module does before its first statement: its environment is made and its functions are in it.
    Linked,
    /// `GetCell` of a name that a module imports.
    GetImport {
        to: Reg,
        up: u16,
        index: u32,
    },
}

/// What a member of a literal or a class is defined as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Member {
    /// A value that is enumerable: of a literal or a field.
    Value,
    /// A method, a getter and a setter of a class, which are not.
    Method,
    Getter,
    Setter,
    /// Those of a literal, which are.
    EnumerableGetter,
    EnumerableSetter,
}

/// What a function is made as: which properties it begins with, and its prototype.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Form {
    /// It can construct.
    Normal,
    /// An arrow function, a method or an accessor.
    Plain,
    Generator,
    Async,
    AsyncGenerator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Prefix {
    None,
    Get,
    Set,
}

const _: () = assert!(size_of::<Op>() == 8, "an instruction takes eight bytes");

pub struct Site {
    pub name: Name,
}

pub struct Literal {
    pub names: Box<[Name]>,
    pub site: u32,
}

/// While the instructions from `from` up to `to` run, a throw goes on at `at` with what was thrown in `value`.
#[derive(Clone, Copy, Debug)]
pub struct Handler {
    pub from: u32,
    pub to: u32,
    pub at: u32,
    pub value: Reg,
}

/// The instructions from `op` on, up to the next entry's, are of what stands at `at` in the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub op: u32,
    pub at: u32,
}

pub struct Code {
    pub name: Name,
    pub ops: Box<[Op]>,
    /// Where each instruction comes from, by which a question it asks is named and an error says its line.
    pub places: Box<[Place]>,
    pub constants: Box<[Value]>,
    /// The property sites, and the number of the first among all of the instance's.
    pub sites: Box<[Site]>,
    pub first_site: u32,
    pub literals: Box<[Literal]>,
    /// Inner ones first.
    pub handlers: Box<[Handler]>,
    /// Cells of a frame, and how many of them after `cell::FIRST` are parameters.
    pub frame: u16,
    pub parameters: u8,
    /// Properties the function's text gives to `this`: the room an object made by `new` starts with.
    pub this_room: u8,
    pub strict: bool,
    /// Whether it asks for nothing of a call but `this` and its parameters, and whether it can be called so.
    pub simple: bool,
    pub plain: bool,
    /// Whether it can construct, is a class's constructor, and one whose `this` a `super()` makes.
    pub constructs: bool,
    pub class: bool,
    pub derived: bool,
    /// The cells that get what a call has beside its parameters, 0 where the function does not ask: the array of the
    /// arguments behind the parameters, the `arguments` object, and new.target.
    pub rest: Reg,
    pub arguments: Reg,
    pub new_target: Reg,
    /// The cell of the generator that the frame is of, or of the promise of an asynchronous function.
    pub generator: Reg,
    pub is_generator: bool,
    pub is_async: bool,
}

impl Code {
    /// The number behind that of its last property site.
    #[inline]
    pub fn last_site(&self) -> usize {
        self.first_site as usize + self.sites.len()
    }

    /// Where the instruction `op` stands in the source.
    pub fn place(&self, op: u32) -> u32 {
        debug_assert!((op as usize) < self.ops.len(), "an instruction of the code");
        let after = self.places.partition_point(|place| place.op <= op);
        self.places[after - 1].at
    }
}
