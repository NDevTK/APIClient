//! WebAssembly §2.3 Types.
//!
//! Residual. Not covered: the types that a module defines but for its functions. The next diff builds them with their instructions. Absence shows as: a CompileError that calls the type invalid.

use std::sync::Arc;

/// §2.3.4 "Heap Types" that need no definition.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Heap {
    Func,
    NoFunc,
    Extern,
    NoExtern,
    Any,
    Eq,
    I31,
    Struct,
    Array,
    None,
    Exn,
    NoExn,
}

/// Each with its byte in the binary format and its name.
const HEAPS: [(Heap, u8, &str); 12] = [
    (Heap::Func, 0x70, "func"),
    (Heap::NoFunc, 0x73, "nofunc"),
    (Heap::Extern, 0x6F, "extern"),
    (Heap::NoExtern, 0x72, "noextern"),
    (Heap::Any, 0x6E, "any"),
    (Heap::Eq, 0x6D, "eq"),
    (Heap::I31, 0x6C, "i31"),
    (Heap::Struct, 0x6B, "struct"),
    (Heap::Array, 0x6A, "array"),
    (Heap::None, 0x71, "none"),
    (Heap::Exn, 0x69, "exn"),
    (Heap::NoExn, 0x74, "noexn"),
];

impl Heap {
    pub fn of_byte(byte: u8) -> Option<Heap> {
        let of = HEAPS.iter().find(|(_, code, _)| *code == byte);
        of.map(|(heap, ..)| *heap)
    }

    fn name(self) -> &'static str {
        HEAPS[self as usize].2
    }

    /// §3.3.3 "Heap Types": whether each of these is one of those.
    fn is(self, of: Heap) -> bool {
        use Heap::{Any, Array, Eq, Exn, Extern, Func, I31, NoExn, NoExtern, NoFunc, None, Struct};
        self == of
            || match of {
                Func => self == NoFunc,
                Extern => self == NoExtern,
                Any => matches!(self, Eq | I31 | Struct | Array | None),
                Eq => matches!(self, I31 | Struct | Array | None),
                I31 | Struct | Array => self == None,
                Exn => self == NoExn,
                NoFunc | NoExtern | None | NoExn => false,
            }
    }
}

/// §2.3.6 "Value Types".
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Type {
    I32,
    I64,
    F32,
    F64,
    /// A vector of 128 bits, which lies in two registers, the lower half first.
    V128,
    /// With whether it may be null.
    Ref(Heap, bool),
}

impl Type {
    pub const FUNC: Type = Type::Ref(Heap::Func, true);
    pub const EXTERN: Type = Type::Ref(Heap::Extern, true);
    /// Whether a script can have a value of it: WebAssembly JavaScript Interface §5.6 ToJSValue and ToWebAssemblyValue.
    pub fn is_open(self) -> bool {
        !matches!(self, Type::V128 | Type::Ref(Heap::Exn | Heap::NoExn, _))
    }

    pub const EXN: Type = Type::Ref(Heap::Exn, true);

    /// Whether it is no number: a frame has these in registers of their own, which a trace reads.
    pub fn is_reference(self) -> bool {
        matches!(self, Type::Ref(..))
    }

    /// How many registers a value of it lies in.
    pub fn width(self) -> u32 {
        1 + u32::from(self == Type::V128)
    }

    /// §3.3.4 "Reference Types" and §3.3.5 "Value Types": whether each value of this type is one of that.
    pub fn is(self, of: Type) -> bool {
        match (self, of) {
            (Type::Ref(a, may), Type::Ref(b, null)) => a.is(b) && may <= null,
            _ => self == of,
        }
    }

    /// Whether a local of the type has a value before it is set.
    pub fn has_default(self) -> bool {
        !matches!(self, Type::Ref(_, false))
    }

    /// As V8 writes it.
    pub fn name(self) -> String {
        match self {
            Type::I32 => "i32".to_owned(),
            Type::I64 => "i64".to_owned(),
            Type::F32 => "f32".to_owned(),
            Type::F64 => "f64".to_owned(),
            Type::V128 => "v128".to_owned(),
            Type::Ref(heap, true) => match heap {
                Heap::NoFunc => "nullfuncref".to_owned(),
                Heap::NoExtern => "nullexternref".to_owned(),
                Heap::None => "nullref".to_owned(),
                Heap::NoExn => "nullexnref".to_owned(),
                _ => format!("{}ref", heap.name()),
            },
            Type::Ref(heap, false) => format!("(ref {})", heap.name()),
        }
    }

    /// A number for a record that has the type.
    pub fn number(self) -> u16 {
        match self {
            Type::I32 => 0,
            Type::I64 => 1,
            Type::F32 => 2,
            Type::F64 => 3,
            Type::V128 => 4,
            Type::Ref(heap, null) => 5 + heap as u16 * 2 + u16::from(null),
        }
    }

    pub fn of_number(number: u16) -> Type {
        match number {
            0 => Type::I32,
            1 => Type::I64,
            2 => Type::F32,
            3 => Type::F64,
            4 => Type::V128,
            _ => Type::Ref(HEAPS[usize::from(number - 5) / 2].0, number % 2 == 0),
        }
    }
}

/// Whether the values of the first row are, one by one, of the types of the second.
pub(crate) fn are(all: &[Type], of: &[Type]) -> bool {
    all.len() == of.len() && all.iter().zip(of).all(|(one, of)| one.is(*of))
}

/// §2.3.9 "Composite Types", those of functions.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct Signature {
    pub params: Arc<[Type]>,
    pub results: Arc<[Type]>,
}

/// §2.3.12 "Limits".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Limits {
    pub least: u32,
    pub most: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TableType {
    pub of: Type,
    pub limits: Limits,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GlobalType {
    pub of: Type,
    pub is_mutable: bool,
}

/// §2.3.19 "External Types". A memory's limits are in pages of 64 KiB.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum External {
    /// By the number of its type in the module.
    Func(u32),
    Table(TableType),
    Memory(Limits),
    Global(GlobalType),
    /// The same.
    Tag(u32),
}

#[cfg(test)]
mod tests {
    use super::{HEAPS, Heap, Type};

    #[test]
    fn a_type_comes_back_from_its_number() {
        for (i, (heap, byte, _)) in HEAPS.iter().enumerate() {
            assert_eq!(*heap as usize, i, "in the order of their numbers");
            assert_eq!(Heap::of_byte(*byte), Some(*heap));
            for null in [false, true] {
                let of = Type::Ref(*heap, null);
                assert_eq!(Type::of_number(of.number()), of);
            }
        }
        assert_eq!(Type::of_number(Type::F64.number()), Type::F64);
    }

    #[test]
    fn a_null_is_of_each_type_of_its_own_kind() {
        let null = Type::Ref(Heap::None, true);
        assert!(null.is(Type::Ref(Heap::Eq, true)));
        assert!(!null.is(Type::Ref(Heap::Eq, false)));
        assert!(!null.is(Type::EXTERN));
        assert!(Type::Ref(Heap::I31, false).is(Type::Ref(Heap::Any, true)));
        assert!(!Type::Ref(Heap::Any, true).is(Type::Ref(Heap::Eq, true)));
    }
}
