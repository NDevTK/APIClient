//! WebAssembly §4.3 Numerics: what is computed of one number or two, in one table that the validator, the emitter and whoever runs the
//! instructions read.
//!
//! A number lies in a cell of 64 bits, one of 32 with zeros above it. Where the standard leaves the bits of a NaN open they are those of
//! V8 on x86-64 (Chrome 159's first compiler), on every machine: the first operand that is one, made quiet, or else the negative one
//! without a payload.

use crate::types::Type;

/// Why an instruction traps, by the words of V8.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trap {
    Unreachable,
    Memory,
    DivideByZero,
    DivideResult,
    RemainderByZero,
    Conversion,
    TableIndex,
    NullFunction,
    Signature,
    SegmentAccess,
    NullException,
    Null,
    Cast,
    ArrayIndex,
    ArrayLength,
    /// Of a builtin that reads a unit of a text.
    TextIndex,
    DataAccess,
    /// The threads proposal: an address that is no multiple of the size.
    Unaligned,
    /// The same: the agent may not stand still.
    Wait,
}

impl Trap {
    pub fn words(self) -> &'static str {
        match self {
            Trap::Unreachable => "unreachable",
            Trap::Memory => "memory access out of bounds",
            Trap::DivideByZero => "divide by zero",
            Trap::DivideResult => "divide result unrepresentable",
            Trap::RemainderByZero => "remainder by zero",
            Trap::Conversion => "float unrepresentable in integer range",
            Trap::TableIndex => "table index is out of bounds",
            Trap::NullFunction => "null function",
            Trap::Signature => "function signature mismatch",
            Trap::SegmentAccess => "element segment out of bounds",
            Trap::NullException => "rethrowing null value",
            Trap::Null => "dereferencing a null pointer",
            Trap::Cast => "illegal cast",
            Trap::ArrayIndex => "array element access out of bounds",
            Trap::ArrayLength => "requested new array is too large",
            Trap::TextIndex => "string offset out of bounds",
            Trap::DataAccess => "data segment out of bounds",
            Trap::Unaligned => "operation does not support unaligned accesses",
            Trap::Wait => "Atomics.wait cannot be called in this context",
        }
    }
}

/// How a number of a type of Rust's lies in a cell.
pub trait Cell: Copy {
    const TYPE: Type;
    fn of(cell: u64) -> Self;
    fn cell(self) -> u64;
}

macro_rules! cells {
    ($($of:ty = $type:ident, |$cell:ident| $read:expr, |$v:ident| $write:expr;)*) => { $(
        impl Cell for $of {
            const TYPE: Type = Type::$type;
            #[inline(always)]
            fn of($cell: u64) -> $of { $read }
            #[inline(always)]
            fn cell(self) -> u64 { let $v = self; $write }
        }
    )* };
}
cells! {
    u32 = I32, |cell| cell as u32, |v| u64::from(v);
    i32 = I32, |cell| cell as i32, |v| u64::from(v as u32);
    bool = I32, |cell| cell as u32 != 0, |v| u64::from(v);
    u64 = I64, |cell| cell, |v| v;
    i64 = I64, |cell| cell as i64, |v| v as u64;
    f32 = F32, |cell| f32::from_bits(cell as u32), |v| u64::from(v.to_bits());
    f64 = F64, |cell| f64::from_bits(cell), |v| v.to_bits();
}

macro_rules! quiets {
    ($($name:ident $min:ident $max:ident $float:ty: $quiet:literal, $none:literal;)*) => { $(
        /// The result of an operation on two numbers, with the bits of a NaN that is one.
        #[inline(always)]
        pub fn $name(result: $float, a: $float, b: $float) -> $float {
            if !result.is_nan() {
                return result;
            }
            match (a.is_nan(), b.is_nan()) {
                (true, _) => <$float>::from_bits(a.to_bits() | $quiet),
                (_, true) => <$float>::from_bits(b.to_bits() | $quiet),
                _ => <$float>::from_bits($none),
            }
        }

        /// §4.3.3 "Floating-Point Operations", fmin, whose NaN never has a payload.
        #[inline(always)]
        pub fn $min(a: $float, b: $float) -> $float {
            if a < b {
                a
            } else if b < a {
                b
            } else if a == b {
                <$float>::from_bits(a.to_bits() | b.to_bits())
            } else {
                <$float>::from_bits($none)
            }
        }

        /// The same of fmax.
        #[inline(always)]
        pub fn $max(a: $float, b: $float) -> $float {
            if a > b {
                a
            } else if b > a {
                b
            } else if a == b {
                <$float>::from_bits(a.to_bits() & b.to_bits())
            } else {
                <$float>::from_bits($none)
            }
        }
    )* };
}
quiets! {
    quiet32 min32 max32 f32: 0x0040_0000, 0xFFC0_0000;
    quiet64 min64 max64 f64: 0x0008_0000_0000_0000, 0xFFF8_0000_0000_0000;
}

/// The table: `$then!` is given it behind what stands before it there. Each line has the instruction's name, for two operands also the one
/// with a constant in the place of the second and for a comparison of i32 those that branch on it, its byte in the binary format, or
/// its number behind the byte 0xFC, and what it computes.
#[macro_export]
macro_rules! numerics {
    ($then:ident) => { $then! {
        compares {
            I32Eq I32EqK BranchEq BranchEqK I32Ne = 0x46 (a: u32, b: u32) { a == b }
            I32Ne I32NeK BranchNe BranchNeK I32Eq = 0x47 (a: u32, b: u32) { a != b }
            I32LtS I32LtSK BranchLtS BranchLtSK I32GeS = 0x48 (a: i32, b: i32) { a < b }
            I32LtU I32LtUK BranchLtU BranchLtUK I32GeU = 0x49 (a: u32, b: u32) { a < b }
            I32GtS I32GtSK BranchGtS BranchGtSK I32LeS = 0x4A (a: i32, b: i32) { a > b }
            I32GtU I32GtUK BranchGtU BranchGtUK I32LeU = 0x4B (a: u32, b: u32) { a > b }
            I32LeS I32LeSK BranchLeS BranchLeSK I32GtS = 0x4C (a: i32, b: i32) { a <= b }
            I32LeU I32LeUK BranchLeU BranchLeUK I32GtU = 0x4D (a: u32, b: u32) { a <= b }
            I32GeS I32GeSK BranchGeS BranchGeSK I32LtS = 0x4E (a: i32, b: i32) { a >= b }
            I32GeU I32GeUK BranchGeU BranchGeUK I32LtU = 0x4F (a: u32, b: u32) { a >= b }
        }
        binaries {
            I64Eq I64EqK = 0x51 (a: u64, b: u64) -> bool { a == b }
            I64Ne I64NeK = 0x52 (a: u64, b: u64) -> bool { a != b }
            I64LtS I64LtSK = 0x53 (a: i64, b: i64) -> bool { a < b }
            I64LtU I64LtUK = 0x54 (a: u64, b: u64) -> bool { a < b }
            I64GtS I64GtSK = 0x55 (a: i64, b: i64) -> bool { a > b }
            I64GtU I64GtUK = 0x56 (a: u64, b: u64) -> bool { a > b }
            I64LeS I64LeSK = 0x57 (a: i64, b: i64) -> bool { a <= b }
            I64LeU I64LeUK = 0x58 (a: u64, b: u64) -> bool { a <= b }
            I64GeS I64GeSK = 0x59 (a: i64, b: i64) -> bool { a >= b }
            I64GeU I64GeUK = 0x5A (a: u64, b: u64) -> bool { a >= b }
            F32Eq F32EqK = 0x5B (a: f32, b: f32) -> bool { a == b }
            F32Ne F32NeK = 0x5C (a: f32, b: f32) -> bool { a != b }
            F32Lt F32LtK = 0x5D (a: f32, b: f32) -> bool { a < b }
            F32Gt F32GtK = 0x5E (a: f32, b: f32) -> bool { a > b }
            F32Le F32LeK = 0x5F (a: f32, b: f32) -> bool { a <= b }
            F32Ge F32GeK = 0x60 (a: f32, b: f32) -> bool { a >= b }
            F64Eq F64EqK = 0x61 (a: f64, b: f64) -> bool { a == b }
            F64Ne F64NeK = 0x62 (a: f64, b: f64) -> bool { a != b }
            F64Lt F64LtK = 0x63 (a: f64, b: f64) -> bool { a < b }
            F64Gt F64GtK = 0x64 (a: f64, b: f64) -> bool { a > b }
            F64Le F64LeK = 0x65 (a: f64, b: f64) -> bool { a <= b }
            F64Ge F64GeK = 0x66 (a: f64, b: f64) -> bool { a >= b }
            I32Add I32AddK = 0x6A (a: u32, b: u32) -> u32 { a.wrapping_add(b) }
            I32Sub I32SubK = 0x6B (a: u32, b: u32) -> u32 { a.wrapping_sub(b) }
            I32Mul I32MulK = 0x6C (a: u32, b: u32) -> u32 { a.wrapping_mul(b) }
            I32And I32AndK = 0x71 (a: u32, b: u32) -> u32 { a & b }
            I32Or I32OrK = 0x72 (a: u32, b: u32) -> u32 { a | b }
            I32Xor I32XorK = 0x73 (a: u32, b: u32) -> u32 { a ^ b }
            I32Shl I32ShlK = 0x74 (a: u32, b: u32) -> u32 { a.wrapping_shl(b) }
            I32ShrS I32ShrSK = 0x75 (a: i32, b: u32) -> i32 { a.wrapping_shr(b) }
            I32ShrU I32ShrUK = 0x76 (a: u32, b: u32) -> u32 { a.wrapping_shr(b) }
            I32Rotl I32RotlK = 0x77 (a: u32, b: u32) -> u32 { a.rotate_left(b % 32) }
            I32Rotr I32RotrK = 0x78 (a: u32, b: u32) -> u32 { a.rotate_right(b % 32) }
            I64Add I64AddK = 0x7C (a: u64, b: u64) -> u64 { a.wrapping_add(b) }
            I64Sub I64SubK = 0x7D (a: u64, b: u64) -> u64 { a.wrapping_sub(b) }
            I64Mul I64MulK = 0x7E (a: u64, b: u64) -> u64 { a.wrapping_mul(b) }
            I64And I64AndK = 0x83 (a: u64, b: u64) -> u64 { a & b }
            I64Or I64OrK = 0x84 (a: u64, b: u64) -> u64 { a | b }
            I64Xor I64XorK = 0x85 (a: u64, b: u64) -> u64 { a ^ b }
            I64Shl I64ShlK = 0x86 (a: u64, b: u64) -> u64 { a.wrapping_shl(b as u32) }
            I64ShrS I64ShrSK = 0x87 (a: i64, b: u64) -> i64 { a.wrapping_shr(b as u32) }
            I64ShrU I64ShrUK = 0x88 (a: u64, b: u64) -> u64 { a.wrapping_shr(b as u32) }
            I64Rotl I64RotlK = 0x89 (a: u64, b: u64) -> u64 { a.rotate_left((b % 64) as u32) }
            I64Rotr I64RotrK = 0x8A (a: u64, b: u64) -> u64 { a.rotate_right((b % 64) as u32) }
            F32Add F32AddK = 0x92 (a: f32, b: f32) -> f32 { $crate::quiet32(a + b, a, b) }
            F32Sub F32SubK = 0x93 (a: f32, b: f32) -> f32 { $crate::quiet32(a - b, a, b) }
            F32Mul F32MulK = 0x94 (a: f32, b: f32) -> f32 { $crate::quiet32(a * b, a, b) }
            F32Div F32DivK = 0x95 (a: f32, b: f32) -> f32 { $crate::quiet32(a / b, a, b) }
            F32Min F32MinK = 0x96 (a: f32, b: f32) -> f32 { $crate::min32(a, b) }
            F32Max F32MaxK = 0x97 (a: f32, b: f32) -> f32 { $crate::max32(a, b) }
            F32Copysign F32CopysignK = 0x98 (a: u32, b: u32) -> u32 as (f32, f32) -> f32 { a & 0x7FFF_FFFF | b & 0x8000_0000 }
            F64Add F64AddK = 0xA0 (a: f64, b: f64) -> f64 { $crate::quiet64(a + b, a, b) }
            F64Sub F64SubK = 0xA1 (a: f64, b: f64) -> f64 { $crate::quiet64(a - b, a, b) }
            F64Mul F64MulK = 0xA2 (a: f64, b: f64) -> f64 { $crate::quiet64(a * b, a, b) }
            F64Div F64DivK = 0xA3 (a: f64, b: f64) -> f64 { $crate::quiet64(a / b, a, b) }
            F64Min F64MinK = 0xA4 (a: f64, b: f64) -> f64 { $crate::min64(a, b) }
            F64Max F64MaxK = 0xA5 (a: f64, b: f64) -> f64 { $crate::max64(a, b) }
            F64Copysign F64CopysignK = 0xA6 (a: u64, b: u64) -> u64 as (f64, f64) -> f64 { a & !(1 << 63) | b & 1 << 63 }
        }
        divisions {
            I32DivS I32DivSK = 0x6D (a: i32, b: i32) -> i32 { match b { 0 => Err($crate::Trap::DivideByZero), _ => a.checked_div(b).ok_or($crate::Trap::DivideResult) } }
            I32DivU I32DivUK = 0x6E (a: u32, b: u32) -> u32 { a.checked_div(b).ok_or($crate::Trap::DivideByZero) }
            I32RemS I32RemSK = 0x6F (a: i32, b: i32) -> i32 { match b { 0 => Err($crate::Trap::RemainderByZero), _ => Ok(a.wrapping_rem(b)) } }
            I32RemU I32RemUK = 0x70 (a: u32, b: u32) -> u32 { a.checked_rem(b).ok_or($crate::Trap::RemainderByZero) }
            I64DivS I64DivSK = 0x7F (a: i64, b: i64) -> i64 { match b { 0 => Err($crate::Trap::DivideByZero), _ => a.checked_div(b).ok_or($crate::Trap::DivideResult) } }
            I64DivU I64DivUK = 0x80 (a: u64, b: u64) -> u64 { a.checked_div(b).ok_or($crate::Trap::DivideByZero) }
            I64RemS I64RemSK = 0x81 (a: i64, b: i64) -> i64 { match b { 0 => Err($crate::Trap::RemainderByZero), _ => Ok(a.wrapping_rem(b)) } }
            I64RemU I64RemUK = 0x82 (a: u64, b: u64) -> u64 { a.checked_rem(b).ok_or($crate::Trap::RemainderByZero) }
        }
        unaries {
            I32Eqz = 0x45 (a: u32) -> bool { a == 0 }
            I64Eqz = 0x50 (a: u64) -> bool { a == 0 }
            I32Clz = 0x67 (a: u32) -> u32 { a.leading_zeros() }
            I32Ctz = 0x68 (a: u32) -> u32 { a.trailing_zeros() }
            I32Popcnt = 0x69 (a: u32) -> u32 { a.count_ones() }
            I64Clz = 0x79 (a: u64) -> u64 { a.leading_zeros().into() }
            I64Ctz = 0x7A (a: u64) -> u64 { a.trailing_zeros().into() }
            I64Popcnt = 0x7B (a: u64) -> u64 { a.count_ones().into() }
            F32Abs = 0x8B (a: u32) -> u32 as (f32) -> f32 { a & 0x7FFF_FFFF }
            F32Neg = 0x8C (a: u32) -> u32 as (f32) -> f32 { a ^ 0x8000_0000 }
            F32Ceil = 0x8D (a: f32) -> f32 { $crate::quiet32(a.ceil(), a, a) }
            F32Floor = 0x8E (a: f32) -> f32 { $crate::quiet32(a.floor(), a, a) }
            F32Trunc = 0x8F (a: f32) -> f32 { $crate::quiet32(a.trunc(), a, a) }
            F32Nearest = 0x90 (a: f32) -> f32 { $crate::quiet32(a.round_ties_even(), a, a) }
            F32Sqrt = 0x91 (a: f32) -> f32 { $crate::quiet32(a.sqrt(), a, a) }
            F64Abs = 0x99 (a: u64) -> u64 as (f64) -> f64 { a & !(1 << 63) }
            F64Neg = 0x9A (a: u64) -> u64 as (f64) -> f64 { a ^ 1 << 63 }
            F64Ceil = 0x9B (a: f64) -> f64 { $crate::quiet64(a.ceil(), a, a) }
            F64Floor = 0x9C (a: f64) -> f64 { $crate::quiet64(a.floor(), a, a) }
            F64Trunc = 0x9D (a: f64) -> f64 { $crate::quiet64(a.trunc(), a, a) }
            F64Nearest = 0x9E (a: f64) -> f64 { $crate::quiet64(a.round_ties_even(), a, a) }
            F64Sqrt = 0x9F (a: f64) -> f64 { $crate::quiet64(a.sqrt(), a, a) }
            I32WrapI64 = 0xA7 (a: u64) -> u32 { a as u32 }
            I64ExtendI32S = 0xAC (a: i32) -> i64 { a.into() }
            I64ExtendI32U = 0xAD (a: u32) -> u64 { a.into() }
            F32ConvertI32S = 0xB2 (a: i32) -> f32 { a as f32 }
            F32ConvertI32U = 0xB3 (a: u32) -> f32 { a as f32 }
            F32ConvertI64S = 0xB4 (a: i64) -> f32 { a as f32 }
            F32ConvertI64U = 0xB5 (a: u64) -> f32 { a as f32 }
            F32DemoteF64 = 0xB6 (a: f64) -> f32 { $crate::demoted(a) }
            F64ConvertI32S = 0xB7 (a: i32) -> f64 { a.into() }
            F64ConvertI32U = 0xB8 (a: u32) -> f64 { a.into() }
            F64ConvertI64S = 0xB9 (a: i64) -> f64 { a as f64 }
            F64ConvertI64U = 0xBA (a: u64) -> f64 { a as f64 }
            F64PromoteF32 = 0xBB (a: f32) -> f64 { $crate::promoted(a) }
            I32ReinterpretF32 = 0xBC (a: u32) -> u32 as (f32) -> u32 { a }
            I64ReinterpretF64 = 0xBD (a: u64) -> u64 as (f64) -> u64 { a }
            F32ReinterpretI32 = 0xBE (a: u32) -> u32 as (u32) -> f32 { a }
            F64ReinterpretI64 = 0xBF (a: u64) -> u64 as (u64) -> f64 { a }
            I32Extend8S = 0xC0 (a: u32) -> i32 { (a as i8).into() }
            I32Extend16S = 0xC1 (a: u32) -> i32 { (a as i16).into() }
            I64Extend8S = 0xC2 (a: u64) -> i64 { (a as i8).into() }
            I64Extend16S = 0xC3 (a: u64) -> i64 { (a as i16).into() }
            I64Extend32S = 0xC4 (a: u64) -> i64 { (a as i32).into() }
        }
        truncations {
            I32TruncF32S = 0xA8 (a: f32) -> i32 { if (-2_147_483_648.0..2_147_483_648.0).contains(&a) { Ok(a as i32) } else { Err($crate::Trap::Conversion) } }
            I32TruncF32U = 0xA9 (a: f32) -> u32 { if a > -1.0 && a < 4_294_967_296.0 { Ok(a as u32) } else { Err($crate::Trap::Conversion) } }
            I32TruncF64S = 0xAA (a: f64) -> i32 { if a > -2_147_483_649.0 && a < 2_147_483_648.0 { Ok(a as i32) } else { Err($crate::Trap::Conversion) } }
            I32TruncF64U = 0xAB (a: f64) -> u32 { if a > -1.0 && a < 4_294_967_296.0 { Ok(a as u32) } else { Err($crate::Trap::Conversion) } }
            I64TruncF32S = 0xAE (a: f32) -> i64 { if (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&a) { Ok(a as i64) } else { Err($crate::Trap::Conversion) } }
            I64TruncF32U = 0xAF (a: f32) -> u64 { if a > -1.0 && a < 18_446_744_073_709_551_616.0 { Ok(a as u64) } else { Err($crate::Trap::Conversion) } }
            I64TruncF64S = 0xB0 (a: f64) -> i64 { if (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&a) { Ok(a as i64) } else { Err($crate::Trap::Conversion) } }
            I64TruncF64U = 0xB1 (a: f64) -> u64 { if a > -1.0 && a < 18_446_744_073_709_551_616.0 { Ok(a as u64) } else { Err($crate::Trap::Conversion) } }
        }
        saturations {
            I32TruncSatF32S = 0 (a: f32) -> i32 { a as i32 }
            I32TruncSatF32U = 1 (a: f32) -> u32 { a as u32 }
            I32TruncSatF64S = 2 (a: f64) -> i32 { a as i32 }
            I32TruncSatF64U = 3 (a: f64) -> u32 { a as u32 }
            I64TruncSatF32S = 4 (a: f32) -> i64 { a as i64 }
            I64TruncSatF32U = 5 (a: f32) -> u64 { a as u64 }
            I64TruncSatF64S = 6 (a: f64) -> i64 { a as i64 }
            I64TruncSatF64U = 7 (a: f64) -> u64 { a as u64 }
        }
        loads {
            I32Load = 0x28 4 (a) -> u32 { a as u32 }
            I64Load = 0x29 8 (a) -> u64 { a }
            F32Load = 0x2A 4 (a) -> f32 { f32::from_bits(a as u32) }
            F64Load = 0x2B 8 (a) -> f64 { f64::from_bits(a) }
            I32Load8S = 0x2C 1 (a) -> i32 { (a as i8).into() }
            I32Load8U = 0x2D 1 (a) -> u32 { a as u32 }
            I32Load16S = 0x2E 2 (a) -> i32 { (a as i16).into() }
            I32Load16U = 0x2F 2 (a) -> u32 { a as u32 }
            I64Load8S = 0x30 1 (a) -> i64 { (a as i8).into() }
            I64Load8U = 0x31 1 (a) -> u64 { a }
            I64Load16S = 0x32 2 (a) -> i64 { (a as i16).into() }
            I64Load16U = 0x33 2 (a) -> u64 { a }
            I64Load32S = 0x34 4 (a) -> i64 { (a as i32).into() }
            I64Load32U = 0x35 4 (a) -> u64 { a }
        }
        stores {
            I32Store = 0x36 4 u32
            I64Store = 0x37 8 u64
            F32Store = 0x38 4 f32
            F64Store = 0x39 8 f64
            I32Store8 = 0x3A 1 u32
            I32Store16 = 0x3B 2 u32
            I64Store8 = 0x3C 1 u64
            I64Store16 = 0x3D 2 u64
            I64Store32 = 0x3E 4 u64
        }
    } };
}

/// §4.3.4 "Conversions", demote, which keeps the upper bits of a NaN's payload.
#[inline(always)]
pub fn demoted(a: f64) -> f32 {
    if a.is_nan() {
        let bits = a.to_bits();
        let sign = (bits >> 63 << 31) as u32;
        return f32::from_bits(sign | 0x7FC0_0000 | (bits >> 29 & 0x3F_FFFF) as u32);
    }
    a as f32
}

/// §4.3.4 "Conversions", promote, which keeps a NaN's payload.
#[inline(always)]
pub fn promoted(a: f32) -> f64 {
    if a.is_nan() {
        let bits = u64::from(a.to_bits());
        return f64::from_bits(bits >> 31 << 63 | 0x7FF8_0000_0000_0000 | (bits & 0x3F_FFFF) << 29);
    }
    a.into()
}
