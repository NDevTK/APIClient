//! WebAssembly §2.5 Modules, as they are held once they are valid.

use crate::body::Scope;
use crate::defined::{Composite, Types};
use crate::op::Op;
use crate::types::{External, GlobalType, Limits, Signature, TableType, Type};
use std::ops::Range;
use std::sync::Arc;

/// What an import or an export is of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Func,
    Table,
    Memory,
    Global,
    Tag,
}

impl Kind {
    /// As the JavaScript interface's ImportExportKind has it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Func => "function",
            Kind::Table => "table",
            Kind::Memory => "memory",
            Kind::Global => "global",
            Kind::Tag => "tag",
        }
    }
}

impl External {
    pub fn kind(&self) -> Kind {
        match self {
            External::Func(_) => Kind::Func,
            External::Table(_) => Kind::Table,
            External::Memory(_) => Kind::Memory,
            External::Global(_) => Kind::Global,
            External::Tag(_) => Kind::Tag,
        }
    }
}

/// One of the instructions that §3.4.13 "Expressions" allows in a constant one, in the order of their stack.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Constant {
    /// A number as it lies in a cell.
    Number(u64),
    /// A vector: its lower half and its upper one.
    Vector(u64, u64),
    Global(u32),
    Null,
    Function(u32),
    /// A structure of the type of this number in the store, of its fields or their defaults.
    Struct(u32),
    StructOfDefaults(u32),
    /// An array of the type: so many of a value, or of the default, or these.
    Array(u32),
    ArrayOfDefaults(u32),
    ArrayOf(u32, u32),
    /// `ref.i31`, and `any.convert_extern` or the way back.
    Small,
    Internal,
    Add32,
    Sub32,
    Mul32,
    Add64,
    Sub64,
    Mul64,
}

/// A constant expression.
pub type Init = Box<[Constant]>;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Mode {
    Passive,
    /// It is put into this table or memory from there on.
    Active(u32, Init),
    /// §2.5.9 "Element Segments": it only says which functions are referred to.
    Declarative,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Element {
    pub of: Type,
    pub mode: Mode,
    pub items: Items,
}

/// What an element segment has: functions, or what expressions make.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Items {
    Functions(Box<[u32]>),
    Inits(Box<[Init]>),
}

impl Items {
    pub fn len(&self) -> usize {
        match self {
            Items::Functions(all) => all.len(),
            Items::Inits(all) => all.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Data {
    pub mode: Mode,
    /// Where its bytes stand in the module's.
    pub bytes: Range<usize>,
}

/// What a block of a function does with an exception that is thrown between two of its instructions, the second not among them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Handler {
    pub from: u32,
    pub to: u32,
    /// In how many blocks it stands: of two that an instruction is in, the one in more is asked first.
    pub depth: u32,
    pub catches: Vec<Catch>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Catch {
    pub of: Caught,
    /// Where the function goes on.
    pub to: u32,
    /// The first registers of each row that the values of the tag go to, and the one of the exception itself, if one does.
    pub at: [u16; 2],
    pub exception: Option<u16>,
}

/// Which exceptions one catches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Caught {
    /// Those of the tag of this number.
    Tag(u32),
    All,
    /// None, and of the blocks around it only those that stand in so many or fewer are asked: `delegate`.
    Outside(u32),
}

/// A function of the module's own, ready to run.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Function {
    pub ops: Box<[Op]>,
    /// Where each `BranchTable` goes on.
    pub tables: Box<[Box<[u32]>]>,
    pub handlers: Box<[Handler]>,
    /// How many of its registers are parameters, locals with these, and all: of numbers and of references.
    pub params: [u16; 2],
    pub locals: [u16; 2],
    pub registers: [u16; 2],
}

/// A valid module. Functions, tables, memories and globals are numbered with those that are imported first.
#[derive(Debug, Default)]
pub struct Module {
    pub defined: Arc<Types>,
    /// The number of each type in the store's `Types`.
    pub types: Vec<u32>,
    pub imports: Vec<(String, String, External)>,
    /// Where each of them stands in the module's bytes.
    pub import_places: Vec<u32>,
    pub exports: Vec<(String, Kind, u32)>,
    /// The type of each function, and the code of those that are not imported.
    pub functions: Vec<u32>,
    pub code: Vec<Function>,
    pub tables: Vec<(TableType, Option<Init>)>,
    pub memories: Vec<Limits>,
    pub globals: Vec<GlobalType>,
    /// Those of the globals that are not imported.
    pub inits: Vec<Init>,
    /// The type of each tag, whose parameters are the values of an exception of it.
    pub tags: Vec<u32>,
    pub elements: Vec<Element>,
    pub data: Vec<Data>,
    pub start: Option<u32>,
    /// The custom sections by name, and where their contents stand in the module's bytes.
    pub custom: Vec<(String, Range<usize>)>,
}

impl Module {
    /// How many of the things of this kind are imported.
    pub fn imported(&self, kind: Kind) -> usize {
        let of = self.imports.iter().filter(|import| import.2.kind() == kind);
        of.count()
    }

    pub fn tag(&self, index: u32) -> &Signature {
        self.defined
            .signature(self.types[self.tags[index as usize] as usize])
    }

    pub fn signature(&self, function: u32) -> &Signature {
        self.defined.signature(self.type_of(function))
    }

    /// The number of a function's type in the store.
    pub fn type_of(&self, function: u32) -> u32 {
        self.types[self.functions[function as usize] as usize]
    }

    pub(crate) fn scope(&self) -> Scope<'_> {
        Scope {
            numbers: &self.types,
            group: 0,
        }
    }

    /// The type of this number in the module, if there is one.
    pub fn defines(&self, index: u32) -> Option<(u32, &Composite)> {
        let number = *self.types.get(index as usize)?;
        Some((number, self.defined.kind(number)))
    }

    /// §3.3.5 "Value Types": whether each value of the one type is one of the other.
    pub fn is(&self, one: Type, of: Type) -> bool {
        one.is(of, &self.defined)
    }

    /// The type as V8 writes it.
    pub fn name(&self, of: Type) -> String {
        of.name(&self.types)
    }
}
