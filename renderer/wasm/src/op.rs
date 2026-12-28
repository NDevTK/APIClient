//! The instructions that a function is compiled to: over the registers of its frame and not over a stack.
//!
//! A frame has two rows of registers, one of numbers and one of references. The locals come first in each, and behind them stands what the
//! standard has on its operand stack, each operand in the register of its height. Work is counted by these instructions.

use crate::types::Type;

/// An instruction. `a` is the register that it writes, unless it says otherwise, `b` and `c` are those that it reads, and `k` is a constant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Op {
    pub what: What,
    pub a: u16,
    pub b: u16,
    pub c: u16,
    pub k: u64,
}

const _: () = assert!(size_of::<Op>() == 16);

impl Op {
    pub fn new(what: What, [a, b, c]: [u16; 3], k: u64) -> Op {
        Op { what, a, b, c, k }
    }

    /// Two numbers of 32 bits as the constant.
    pub fn both(low: u32, high: u32) -> u64 {
        u64::from(high) << 32 | u64::from(low)
    }

    pub fn low(&self) -> u32 {
        self.k as u32
    }

    pub fn high(&self) -> u32 {
        (self.k >> 32) as u32
    }
}

/// Which row of a frame a register is of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Row {
    Numbers,
    References,
}

/// What a byte of the binary format computes, and with which instruction.
#[derive(Clone, Copy, Debug)]
pub enum Found {
    Two {
        what: What,
        /// The same with a constant in the place of the second operand.
        with: What,
        params: [Type; 2],
        result: Type,
    },
    One {
        what: What,
        param: Type,
        result: Type,
    },
    Load {
        what: What,
        size: u32,
        result: Type,
    },
    Store {
        what: What,
        size: u32,
        param: Type,
    },
}

macro_rules! typed {
    ($own:ty) => {
        <$own as $crate::Cell>::TYPE
    };
    ($own:ty, $said:ty) => {
        <$said as $crate::Cell>::TYPE
    };
}

macro_rules! whats {
    (
        compares { $($c:ident $ck:ident $cb:ident $cbk:ident $cn:ident = $co:literal ($ca:ident: $cta:ty, $cc:ident: $ctb:ty) $ce:block)* }
        binaries { $($b:ident $bk:ident = $bo:literal ($ba:ident: $bta:ty, $bb:ident: $btb:ty) -> $btr:ty $(as ($bsa:ty, $bsb:ty) -> $bsr:ty)? $be:block)* }
        divisions { $($d:ident $dk:ident = $do:literal ($da:ident: $dta:ty, $db:ident: $dtb:ty) -> $dtr:ty $de:block)* }
        unaries { $($u:ident = $uo:literal ($ua:ident: $uta:ty) -> $utr:ty $(as ($usa:ty) -> $usr:ty)? $ue:block)* }
        truncations { $($t:ident = $to:literal ($ta:ident: $tta:ty) -> $ttr:ty $te:block)* }
        saturations { $($s:ident = $so:literal ($sa:ident: $sta:ty) -> $str:ty $se:block)* }
        loads { $($l:ident = $lo:literal $ls:literal ($la:ident) -> $ltr:ty $le:block)* }
        stores { $($w:ident = $wo:literal $ws:literal $wt:ty)* }
    ) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u16)]
        pub enum What {
            // Those of the table of `numerics`. A branch reads `a` and `b`, or a constant in the upper half of `k`, whose lower one says where
            // to. A load reads its address from `b` and a store from `b` what it writes from `c`, both with their offset in `k`.
            $($c, $ck, $cb, $cbk,)*
            $($b, $bk,)*
            $($d, $dk,)*
            $($u,)*
            $($t,)*
            $($s,)*
            $($l,)*
            $($w,)*
            /// Writes `k`.
            Constant,
            /// The instruction behind it is one of the memory `k`.
            Memory,
            /// The number `b` of 64 bits with `k` more, which reaches into a memory, or where `c` is 1 into a table: one that has more than 32 bits
            /// reaches nothing. Where `c` is 2 such a one is the greatest of 32 bits.
            Narrow,
            Move,
            /// These read and write vectors, which lie in the register that is named and the next one. `k` has the number of the instruction in
            /// its lower half, and that of a lane above it, or for `VectorThree` the third register.
            MoveVector,
            /// As `Select`.
            SelectVector,
            GetGlobalVector,
            VectorSplat,
            VectorOne,
            VectorTwo,
            VectorThree,
            /// `b` by the number `c`.
            VectorShift,
            /// `b` with the number `c` as a lane.
            VectorReplace,
            /// The lanes of `b` and `c` that the table `k` of the function names, four bytes to an entry.
            VectorShuffle,
            /// The address is `b`, and `k` has the offset in its lower half and the number above it.
            VectorLoad,
            /// The same into a lane, whose number stands above that, of `c`.
            VectorLoadLane,
            /// These write a number.
            VectorExtract,
            VectorTest,
            /// `c` at the address `b`.
            VectorStore,
            VectorStoreLane,
            /// `a` is what lay where the number `b` says, and the numbers behind that are what goes there: `k` has the offset in its lower half and the
            /// number of the instruction above it (`atomic::Access`).
            Atomic,
            /// The same of one that gives nothing.
            AtomicStore,
            /// `a` is how many woke of the number behind `b` that wait there, or how the wait there ended. `k` has the offset, and above it the size of
            /// what is compared.
            AtomicNotify,
            AtomicWait,
            /// The global `k` is `c`.
            SetGlobalVector,
            /// `b` where the register `k` is not zero, and else `c`.
            Select,
            /// Goes on at `k`.
            Jump,
            /// The same where `a` is not zero, or is.
            BranchIf,
            BranchUnless,
            /// Goes on where the table `k` of the function says for `a`, or at its last place.
            BranchTable,
            /// The results are the `b` numbers from `a` on and the `k` references from `c` on. They go to the first registers.
            Return,
            /// The frame of the function `k` begins at the number `a` and the reference `c` of this one.
            Call,
            /// The same of the function that the element `b` of the table in the upper half of `k` is, which has the signature in the lower.
            CallIndirect,
            /// The same of the function that the reference `b` is.
            CallReference,
            /// The same, in the place of this function's own frame, to whose first registers the arguments go.
            TailCall,
            TailCallIndirect,
            TailCallReference,
            Trap,
            /// An exception of the tag `k`, whose values are the numbers from `a` on and the references from `c` on.
            Throw,
            /// The exception that the reference `b` is.
            ThrowReference,
            GetGlobal,
            /// The global `k` is `c`.
            SetGlobal,
            /// The size of the memory in pages, which `a` of them more make another: `a` is what it was, or -1.
            MemorySize,
            MemoryGrow,
            /// `c` bytes at `a` are those at `b`, or `b`, or those of the module's data `k` at `b`. These three write no register.
            MemoryCopy,
            MemoryFill,
            MemoryInit,
            DataDrop,
            /// These write references. The null of the row.
            Null,
            MoveReference,
            SelectReference,
            GetGlobalReference,
            /// The function `k`.
            FunctionReference,
            /// The element `b` of the table `k`.
            TableGet,
            /// This writes a number, and reads a reference.
            IsNull,
            SetGlobalReference,
            /// The element `b` of the table `k` is `c`.
            TableSet,
            TableSize,
            /// `c` more elements that are `b`: `a` is the size that was, or -1.
            TableGrow,
            /// `c` elements at `a` of the table `k` are `b`.
            TableFill,
            /// `c` elements at `a` of the table in the lower half of `k` are those at `b` of the one, or of the module's elements, in the upper.
            TableCopy,
            TableInit,
            ElementDrop,
            /// A structure of the type `k`, whose fields are the numbers from `b` on and the references from `c` on, or their defaults.
            Struct,
            StructOfDefaults,
            /// A field of the structure `b`, which `k` says where lies: see `body::cell`.
            GetCell,
            GetWord,
            GetVector,
            GetReference,
            /// The same field is `c`.
            SetCell,
            SetWord,
            SetVector,
            SetReference,
            /// An array of `c` times `b`, or of `b` defaults, of the type `k`.
            Array,
            ArrayOfDefaults,
            /// One of the type in the lower half of `k`: of so many registers as the upper half says, as `Struct` has them, or of `c` elements from
            /// `b` on of the data or the elements of the module that the upper half names.
            ArrayOf,
            ArrayOfData,
            ArrayOfElements,
            ArrayLength,
            /// The element `c` of the array `b`, whose type is in the lower half of `k`, with its sign where the upper one is 1.
            ArrayGet,
            ArrayGetVector,
            ArrayGetReference,
            /// The element `b` of the array `a` is `c`.
            ArraySet,
            /// The table `k` has the registers of these: the array, the place, the value and the count; into which array, where, from which, where and how
            /// many; or the array, the place, that among the data or the elements of the module and the count. Behind them stands the type, and the
            /// number of the data or the elements.
            ArrayFill,
            ArrayCopy,
            ArrayInitData,
            ArrayInitElements,
            /// Whether `b` is of the type of the number `k`, and `b` if it is.
            Tests,
            Casts,
            /// `b` if it is no null.
            NoNull,
            /// Whether the references `b` and `c` are one.
            Same,
            /// The number `b` as a reference, and one as a number, with its sign where `k` is 1.
            Small,
            GetSmall,
            /// `b` for WebAssembly and for a script, which are one but for a small number.
            Internal,
        }

        /// The one of a byte of the binary format.
        pub fn found(byte: u8) -> Option<Found> {
            Some(match byte {
                $($co => Found::Two { what: What::$c, with: What::$ck, params: [typed!($cta), typed!($ctb)], result: Type::I32 },)*
                $($bo => Found::Two { what: What::$b, with: What::$bk, params: [typed!($bta $(, $bsa)?), typed!($btb $(, $bsb)?)], result: typed!($btr $(, $bsr)?) },)*
                $($do => Found::Two { what: What::$d, with: What::$dk, params: [typed!($dta), typed!($dtb)], result: typed!($dtr) },)*
                $($uo => Found::One { what: What::$u, param: typed!($uta $(, $usa)?), result: typed!($utr $(, $usr)?) },)*
                $($to => Found::One { what: What::$t, param: typed!($tta), result: typed!($ttr) },)*
                $($lo => Found::Load { what: What::$l, size: $ls, result: typed!($ltr) },)*
                $($wo => Found::Store { what: What::$w, size: $ws, param: typed!($wt) },)*
                _ => return None,
            })
        }

        /// The one of a number behind the byte 0xFC.
        pub fn saturation(number: u32) -> Option<Found> {
            Some(match number {
                $($so => Found::One { what: What::$s, param: typed!($sta), result: typed!($str) },)*
                _ => return None,
            })
        }

        impl What {
            /// The branch that a comparison and one on its result are together, or with `not` the one taken where it does not hold.
            pub fn fused(self, not: bool) -> Option<What> {
                Some(match self {
                    $(What::$c => if not { What::$cn.fused(false)? } else { What::$cb },)*
                    $(What::$ck => if not { What::$cn.fused_with_constant()? } else { What::$cbk },)*
                    _ => return None,
                })
            }

            fn fused_with_constant(self) -> Option<What> {
                Some(match self {
                    $(What::$c => What::$cbk,)*
                    _ => return None,
                })
            }

            /// Whether it is a branch with a constant.
            pub fn compares_constant(self) -> bool {
                matches!(self, $(What::$cbk)|*)
            }

            pub fn is_branch(self) -> bool {
                matches!(self, What::Jump | What::BranchIf | What::BranchUnless $(| What::$cb | What::$cbk)*)
            }
        }
    };
}
crate::numerics!(whats);

impl What {
    /// The row that it writes `a` of, if it writes nothing else and reads `a` for nothing.
    pub fn writes(self) -> Option<Row> {
        match self {
            What::Null
            | What::MoveReference
            | What::SelectReference
            | What::GetGlobalReference
            | What::FunctionReference
            | What::TableGet
            | What::Struct
            | What::StructOfDefaults
            | What::GetReference
            | What::Array
            | What::ArrayOfDefaults
            | What::ArrayOf
            | What::ArrayOfData
            | What::ArrayOfElements
            | What::ArrayGetReference
            | What::Casts
            | What::NoNull
            | What::Small
            | What::Internal => Some(Row::References),
            What::Constant
            | What::Move
            | What::Select
            | What::GetGlobal
            | What::MemorySize
            | What::IsNull
            | What::VectorExtract
            | What::VectorTest
            | What::TableSize
            | What::GetCell
            | What::GetWord
            | What::ArrayLength
            | What::ArrayGet
            | What::Tests
            | What::Same
            | What::Atomic
            | What::AtomicNotify
            | What::AtomicWait
            | What::GetSmall => Some(Row::Numbers),
            _ if self.is_branch() || self as u16 >= What::I32Store as u16 => None,
            _ => Some(Row::Numbers),
        }
    }

    /// Whether it writes a vector to `a` and nothing else.
    pub fn writes_vector(self) -> bool {
        matches!(
            self,
            What::MoveVector
                | What::SelectVector
                | What::GetGlobalVector
                | What::VectorSplat
                | What::VectorOne
                | What::VectorTwo
                | What::VectorThree
                | What::VectorShift
                | What::VectorReplace
                | What::VectorShuffle
                | What::VectorLoad
                | What::VectorLoadLane
                | What::GetVector
                | What::ArrayGetVector
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Row, What};

    #[test]
    fn a_comparison_is_one_branch_with_what_asks_it() {
        assert_eq!(What::I32LtS.fused(false), Some(What::BranchLtS));
        assert_eq!(What::I32LtS.fused(true), Some(What::BranchGeS));
        assert_eq!(What::I32LtSK.fused(true), Some(What::BranchGeSK));
        assert_eq!(What::I32Add.fused(false), None);
        assert_eq!(What::BranchEq.writes(), None);
        assert_eq!(What::F64Load.writes(), Some(Row::Numbers));
        assert_eq!(What::I64Store32.writes(), None);
        assert_eq!(What::Call.writes(), None);
    }
}
