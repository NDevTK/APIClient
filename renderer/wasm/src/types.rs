//! WebAssembly §2.3 Types.

use crate::defined::{Composite, Types};
use std::sync::Arc;

/// §2.3.4 "Heap Types".
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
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
    /// One that a module defines, by its number in the `Types`. While its recursive group is read, those of that are `WITHIN` it.
    Of(u32),
}

/// Each that needs no definition with its byte in the binary format and its name.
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

    /// Where it stands among the `HEAPS`.
    fn place(self) -> Option<usize> {
        HEAPS.iter().position(|(heap, ..)| *heap == self)
    }

    /// §3.3.3 "Heap Types": whether each of these is one of those.
    pub fn is(self, of: Heap, types: &Types) -> bool {
        use Heap::{
            Any, Array, Eq, Exn, Extern, Func, I31, NoExn, NoExtern, NoFunc, None, Of, Struct,
        };
        let above = |number| match types.kind(number) {
            Composite::Func(_) => Func,
            Composite::Struct(_) => Struct,
            Composite::Array(_) => Array,
        };
        self == of
            || match (self, of) {
                (Of(one), Of(other)) => types.is(one, other),
                (Of(one), _) => above(one).is(of, types),
                (None, Of(other)) => above(other) != Func,
                (NoFunc, Of(other)) => above(other) == Func,
                (_, Of(_)) => false,
                _ => match of {
                    Func => self == NoFunc,
                    Extern => self == NoExtern,
                    Any => matches!(self, Eq | I31 | Struct | Array | None),
                    Eq => matches!(self, I31 | Struct | Array | None),
                    I31 | Struct | Array => self == None,
                    Exn => self == NoExn,
                    NoFunc | NoExtern | None | NoExn | Of(_) => false,
                },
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

impl Limits {
    /// The type of the numbers that reach it.
    pub fn address(self) -> Type {
        if self.is_wide { Type::I64 } else { Type::I32 }
    }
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
    pub fn is(self, of: Type, types: &Types) -> bool {
        match (self, of) {
            (Type::Ref(a, may), Type::Ref(b, null)) => a.is(b, types) && may <= null,
            _ => self == of,
        }
    }

    /// Whether a local of the type has a value before it is set.
    pub fn has_default(self) -> bool {
        !matches!(self, Type::Ref(_, false))
    }

    /// As V8 writes it in a module whose types have these numbers.
    pub fn name(self, numbers: &[u32]) -> String {
        let of = |heap: Heap| match heap {
            Heap::Of(number) => {
                let place = numbers.iter().position(|of| *of == number);
                place.map_or_else(|| "of another module".to_owned(), |place| place.to_string())
            }
            _ => HEAPS[heap.place().expect("one of these")].2.to_owned(),
        };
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
                Heap::Of(_) => format!("(ref null {})", of(heap)),
                _ => format!("{}ref", of(heap)),
            },
            Type::Ref(heap, false) => format!("(ref {})", of(heap)),
        }
    }

    /// A number for a record that has the type.
    pub fn number(self) -> u32 {
        match self {
            Type::I32 => 0,
            Type::I64 => 1,
            Type::F32 => 2,
            Type::F64 => 3,
            Type::V128 => 4,
            Type::Ref(heap, null) => {
                let place = match heap {
                    Heap::Of(number) => HEAPS.len() as u32 + number,
                    _ => heap.place().expect("one of these") as u32,
                };
                NUMBERS + place * 2 + u32::from(null)
            }
        }
    }

    pub fn of_number(number: u32) -> Type {
        match number {
            0 => Type::I32,
            1 => Type::I64,
            2 => Type::F32,
            3 => Type::F64,
            4 => Type::V128,
            _ => {
                let place = (number - NUMBERS) / 2;
                let heap = HEAPS.get(place as usize).map(|(heap, ..)| *heap);
                let heap = heap.unwrap_or_else(|| Heap::Of(place - HEAPS.len() as u32));
                Type::Ref(heap, (number - NUMBERS) % 2 == 1)
            }
        }
    }
}

/// How many types that are no references have a number.
const NUMBERS: u32 = 5;

/// Whether the values of the first row are, one by one, of the types of the second.
pub(crate) fn are(all: &[Type], of: &[Type], types: &Types) -> bool {
    all.len() == of.len() && all.iter().zip(of).all(|(one, of)| one.is(*of, types))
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
    pub least: u64,
    pub most: Option<u64>,
    /// §2.3.11 "Address Types": it is reached by numbers of 64 bits.
    pub is_wide: bool,
    /// The threads proposal, "Memory Types": whether agents share it.
    pub is_shared: bool,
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
    use crate::defined::Types;

    #[test]
    fn a_type_comes_back_from_its_number() {
        for (heap, byte, _) in HEAPS {
            assert_eq!(Heap::of_byte(byte), Some(heap));
        }
        let heaps = HEAPS.iter().map(|(heap, ..)| *heap);
        for heap in heaps.chain([Heap::Of(0), Heap::Of(7)]) {
            for null in [false, true] {
                let of = Type::Ref(heap, null);
                assert_eq!(Type::of_number(of.number()), of);
            }
        }
        assert_eq!(Type::of_number(Type::F64.number()), Type::F64);
    }

    #[test]
    fn a_null_is_of_each_type_of_its_own_kind() {
        let types = Types::default();
        let is = |one: Type, other| one.is(other, &types);
        let null = Type::Ref(Heap::None, true);
        assert!(is(null, Type::Ref(Heap::Eq, true)));
        assert!(!is(null, Type::Ref(Heap::Eq, false)));
        assert!(!is(null, Type::EXTERN));
        assert!(is(Type::Ref(Heap::I31, false), Type::Ref(Heap::Any, true)));
        assert!(!is(Type::Ref(Heap::Any, true), Type::Ref(Heap::Eq, true)));
    }
}
