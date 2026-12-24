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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

/// `at` is a target in `ops`, `site` a place in the thread's caches, counted from the code's first.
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
    BitNot {
        to: Reg,
        a: Reg,
    },
    TypeOf {
        to: Reg,
        a: Reg,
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

    /// A binding used before its declaration ran is a ReferenceError; `name` is the constant that says which.
    Initialized {
        a: Reg,
        name: u32,
    },
    /// An assignment to a constant is a TypeError.
    ConstantAssigned,
    GetGlobal {
        to: Reg,
        site: u32,
    },
    /// As `GetGlobal`, with undefined for a name nobody declared: ECMAScript §13.5.3 The typeof Operator.
    GetGlobalOrUndefined {
        to: Reg,
        site: u32,
    },
    SetGlobal {
        value: Reg,
        site: u32,
    },
    /// ECMAScript §9.1.1.4.16 CreateGlobalVarBinding ( envRecord, name, deletable ).
    DeclareGlobal {
        site: u32,
    },

    PushEnvironment {
        cells: u8,
    },
    PopEnvironment,
    /// ECMAScript §14.7.4.4 CreatePerIterationEnvironment ( perIterationBindings ).
    CopyEnvironment,
    GetCell {
        to: Reg,
        up: u8,
        index: u8,
    },
    SetCell {
        value: Reg,
        up: u8,
        index: u8,
    },
    /// Writes a binding's first value.
    InitCell {
        value: Reg,
        up: u8,
        index: u8,
    },

    GetProperty {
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

    Closure {
        to: Reg,
        function: u32,
    },
    /// Calls the function in cell `from` with the `this` behind it and `count` arguments behind that.
    Call {
        to: Reg,
        from: Reg,
        count: u8,
    },
    New {
        to: Reg,
        from: Reg,
        count: u8,
    },
    Return {
        a: Reg,
    },
    Throw {
        a: Reg,
    },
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
    pub arrow: bool,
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
