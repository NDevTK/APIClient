//! WebAssembly §4.3.6 "Vector Operations": what is computed of vectors of 128 bits, which the instructions behind the byte 0xFD name by
//! their numbers. Lanes are counted from the lowest bits.
//!
//! What a relaxed instruction may do in several ways it does as V8 has it on x86-64 with AVX2, FMA and VNNI, on every machine.

use crate::numeric::{demoted, min32, min64, promoted, quiet32, quiet64};
use crate::types::Type;

/// How an instruction takes its operands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// A load of so many bytes: a whole vector, narrower lanes made wide, one lane for all, or one with zeros above it.
    Load(u32),
    Store,
    Constant,
    /// Its lanes are named by 16 bytes behind it.
    Shuffle,
    /// A number for each lane.
    Splat(Type),
    /// A lane, by its number behind it, of so many, and one that is written there.
    Extract(u8, Type),
    Replace(u8, Type),
    One,
    Two,
    Three,
    /// A vector and by how much it is shifted.
    Shift,
    /// A vector of which a number says something.
    Tests,
    /// One lane of so many bytes from memory into a vector, or from there.
    LoadLane(u32),
    StoreLane(u32),
}

/// The shape of the instruction of this number, if there is one.
pub fn shape(number: u32) -> Option<Shape> {
    use Shape::*;
    Some(match number {
        0 => Load(16),
        1..=6 | 10 | 93 => Load(8),
        7 => Load(1),
        8 => Load(2),
        9 | 92 => Load(4),
        11 => Store,
        12 => Constant,
        13 => Shuffle,
        14 => Two,
        15..=17 => Splat(Type::I32),
        18 => Splat(Type::I64),
        19 => Splat(Type::F32),
        20 => Splat(Type::F64),
        21 | 22 => Extract(16, Type::I32),
        23 => Replace(16, Type::I32),
        24 | 25 => Extract(8, Type::I32),
        26 => Replace(8, Type::I32),
        27 => Extract(4, Type::I32),
        28 => Replace(4, Type::I32),
        29 => Extract(2, Type::I64),
        30 => Replace(2, Type::I64),
        31 => Extract(4, Type::F32),
        32 => Replace(4, Type::F32),
        33 => Extract(2, Type::F64),
        34 => Replace(2, Type::F64),
        35..=76 => Two,
        77 => One,
        78..=81 => Two,
        82 => Three,
        83 => Tests,
        84..=87 => LoadLane(1 << (number - 84)),
        88..=91 => StoreLane(1 << (number - 88)),
        94..=98 => One,
        99 | 100 => Tests,
        101 | 102 => Two,
        103..=106 => One,
        107..=109 => Shift,
        110..=115 => Two,
        116 | 117 => One,
        118..=121 => Two,
        122 => One,
        123 => Two,
        124..=129 => One,
        130 => Two,
        131 | 132 => Tests,
        133 | 134 => Two,
        135..=138 => One,
        139..=141 => Shift,
        142..=147 => Two,
        148 => One,
        149..=153 | 155..=159 => Two,
        160 | 161 => One,
        163 | 164 => Tests,
        167..=170 => One,
        171..=173 => Shift,
        174 | 177 | 181..=186 | 188..=191 => Two,
        192 | 193 => One,
        195 | 196 => Tests,
        199..=202 => One,
        203..=205 => Shift,
        206 | 209 | 213..=223 => Two,
        224 | 225 | 227 => One,
        228..=235 => Two,
        236 | 237 | 239 => One,
        240..=247 => Two,
        248..=255 => One,
        256 => Two,
        257..=260 => One,
        261..=268 => Three,
        269..=274 => Two,
        275 => Three,
        _ => return None,
    })
}

macro_rules! lanes {
    ($($read:ident $write:ident $of:ty, $bits:ty, $count:literal;)*) => { $(
        #[inline(always)]
        fn $read(v: u128) -> [$of; $count] {
            std::array::from_fn(|i| (v >> (i as u32 * <$bits>::BITS)) as $bits as $of)
        }
        #[inline(always)]
        fn $write(v: [$of; $count]) -> u128 {
            let mut made = 0;
            for (i, lane) in v.into_iter().enumerate() {
                made |= u128::from(lane as $bits) << (i as u32 * <$bits>::BITS);
            }
            made
        }
    )* };
}
lanes! {
    i8s of_i8s i8, u8, 16;
    u8s of_u8s u8, u8, 16;
    i16s of_i16s i16, u16, 8;
    u16s of_u16s u16, u16, 8;
    i32s of_i32s i32, u32, 4;
    u32s of_u32s u32, u32, 4;
    i64s of_i64s i64, u64, 2;
    u64s of_u64s u64, u64, 2;
}

fn f32s(v: u128) -> [f32; 4] {
    u32s(v).map(f32::from_bits)
}

fn of_f32s(v: [f32; 4]) -> u128 {
    of_u32s(v.map(f32::to_bits))
}

fn f64s(v: u128) -> [f64; 2] {
    u64s(v).map(f64::from_bits)
}

fn of_f64s(v: [f64; 2]) -> u128 {
    of_u64s(v.map(f64::to_bits))
}

/// Lane by lane.
#[inline(always)]
fn each<T: Copy, R: Copy, const N: usize>(a: [T; N], b: [T; N], f: impl Fn(T, T) -> R) -> [R; N] {
    std::array::from_fn(|i| f(a[i], b[i]))
}

/// All bits of the lanes where it holds.
macro_rules! masks {
    ($a:ident $b:ident, $read:ident $write:ident, $of:ty, $holds:expr) => {{
        let holds: fn($of, $of) -> bool = $holds;
        $write(each(
            $read($a),
            $read($b),
            |a, b| if holds(a, b) { !0 } else { 0 },
        ))
    }};
}

/// The low half of the lanes, or the high one with `high`.
fn half<T: Copy, const N: usize, const M: usize>(of: [T; N], high: bool) -> [T; M] {
    std::array::from_fn(|i| of[if high { i + M } else { i }])
}

/// The lanes of two vectors behind each other.
fn both<T: Copy, const N: usize, const M: usize>(a: [T; N], b: [T; N]) -> [T; M] {
    std::array::from_fn(|i| if i < N { a[i] } else { b[i - N] })
}

/// The lesser as x86 has it: the second where the two are equal or one is no number.
fn less<T: PartialOrd>(a: T, b: T) -> T {
    if a < b { a } else { b }
}

fn more<T: PartialOrd>(a: T, b: T) -> T {
    if a > b { a } else { b }
}

macro_rules! floats {
    ($greatest:ident $quiet:ident $fused:ident $of:ty, $bits:ty: $shift:literal $sign:literal;) => {
        /// The greatest of two lanes, whose NaN has the sign that V8's own steps on x86-64 leave it.
        fn $greatest(a: $of, b: $of) -> $of {
            let (one, other) = (more(a, b).to_bits(), more(b, a).to_bits());
            let differs = one ^ other;
            let (all, differs) = (<$of>::from_bits(one | differs), <$of>::from_bits(differs));
            let made = $quiet(all - differs, all, differs);
            match made.is_nan() || differs.is_nan() {
                true => <$of>::from_bits(made.to_bits() & !(<$bits>::MAX >> $shift)),
                false => made,
            }
        }

        /// `a * b + c` with one rounding, or with `negates` `c - a * b`: the first that is no number stays one.
        fn $fused(a: $of, b: $of, c: $of, negates: bool) -> $of {
            let v = if negates { -a } else { a }.mul_add(b, c);
            if !v.is_nan() {
                return v;
            }
            let quiet = [a, b, c].into_iter().find(|v| v.is_nan());
            quiet.map_or(<$of>::from_bits($sign), |v| $quiet(v, v, v))
        }
    };
}
floats! { greatest32 quiet32 fused32 f32, u32: 10 0xFFC0_0000; }
floats! { greatest64 quiet64 fused64 f64, u64: 13 0xFFF8_0000_0000_0000; }

fn one32(v: u128, f: impl Fn(f32) -> f32) -> u128 {
    of_f32s(f32s(v).map(|a| quiet32(f(a), a, a)))
}

fn one64(v: u128, f: impl Fn(f64) -> f64) -> u128 {
    of_f64s(f64s(v).map(|a| quiet64(f(a), a, a)))
}

fn two32(a: u128, b: u128, f: impl Fn(f32, f32) -> f32) -> u128 {
    of_f32s(each(f32s(a), f32s(b), |a, b| quiet32(f(a, b), a, b)))
}

fn two64(a: u128, b: u128, f: impl Fn(f64, f64) -> f64) -> u128 {
    of_f64s(each(f64s(a), f64s(b), |a, b| quiet64(f(a, b), a, b)))
}

/// What a load makes of the bytes that it read.
pub fn loaded(number: u32, v: u64) -> u128 {
    let low = u128::from(v);
    match number {
        1 => one(135, low),
        2 => one(137, low),
        3 => one(167, low),
        4 => one(169, low),
        5 => one(199, low),
        6 => one(201, low),
        7 => splat(15, v),
        8 => splat(16, v),
        9 => splat(17, v),
        10 => splat(18, v),
        _ => low,
    }
}

/// The number in every lane.
pub fn splat(number: u32, v: u64) -> u128 {
    match number {
        15 => of_u8s([v as u8; 16]),
        16 => of_u16s([v as u16; 8]),
        17 | 19 => of_u32s([v as u32; 4]),
        _ => of_u64s([v; 2]),
    }
}

/// The lane as the cell of its number.
pub fn extracted(number: u32, v: u128, lane: u32) -> u64 {
    match number {
        21 => ((v >> (lane * 8)) as i8 as i32 as u32).into(),
        22 => ((v >> (lane * 8)) as u8).into(),
        24 => ((v >> (lane * 16)) as i16 as i32 as u32).into(),
        25 => ((v >> (lane * 16)) as u16).into(),
        27 | 31 => ((v >> (lane * 32)) as u32).into(),
        _ => (v >> (lane * 64)) as u64,
    }
}

/// How many bytes one of the instructions reads from memory or writes there.
pub fn size(number: u32) -> u32 {
    match shape(number) {
        Some(Shape::Load(size) | Shape::LoadLane(size) | Shape::StoreLane(size)) => size,
        shape => unreachable!("{shape:?} names no bytes"),
    }
}

/// The vector with the number as a lane.
pub fn replaced(number: u32, v: u128, lane: u32, with: u64) -> u128 {
    let size = match number {
        23 => 1,
        26 => 2,
        28 | 32 => 4,
        _ => 8,
    };
    with_lane(size, v, lane, with)
}

/// The vector with these lowest bytes, so many, in the place of a lane of that size.
pub fn with_lane(size: u32, v: u128, lane: u32, with: u64) -> u128 {
    let bits = size * 8;
    let mask = u128::from(u64::MAX >> (64 - bits));
    v & !(mask << (lane * bits)) | (u128::from(with) & mask) << (lane * bits)
}

/// The bytes of a lane of that size.
pub fn lane_of(size: u32, v: u128, lane: u32) -> u64 {
    (v >> (lane * size * 8)) as u64 & u64::MAX >> (64 - size * 8)
}

/// i8x16.shuffle, whose lanes are numbered through both.
pub fn shuffled(a: u128, b: u128, lanes: u128) -> u128 {
    let (a, b) = (u8s(a), u8s(b));
    of_u8s(u8s(lanes).map(|lane| match lane {
        0..16 => a[usize::from(lane)],
        _ => b[usize::from(lane % 16)],
    }))
}

pub fn shifted(number: u32, v: u128, by: u32) -> u128 {
    match number {
        107 => of_u8s(u8s(v).map(|a| a << (by % 8))),
        108 => of_i8s(i8s(v).map(|a| a >> (by % 8))),
        109 => of_u8s(u8s(v).map(|a| a >> (by % 8))),
        139 => of_u16s(u16s(v).map(|a| a << (by % 16))),
        140 => of_i16s(i16s(v).map(|a| a >> (by % 16))),
        141 => of_u16s(u16s(v).map(|a| a >> (by % 16))),
        171 => of_u32s(u32s(v).map(|a| a << (by % 32))),
        172 => of_i32s(i32s(v).map(|a| a >> (by % 32))),
        173 => of_u32s(u32s(v).map(|a| a >> (by % 32))),
        203 => of_u64s(u64s(v).map(|a| a << (by % 64))),
        204 => of_i64s(i64s(v).map(|a| a >> (by % 64))),
        205 => of_u64s(u64s(v).map(|a| a >> (by % 64))),
        _ => unreachable!("{number} is no shift"),
    }
}

/// `any_true`, `all_true` and `bitmask`.
pub fn tested(number: u32, v: u128) -> u32 {
    fn signs<const N: usize>(of: [bool; N]) -> u32 {
        let bits = (0..).zip(of);
        bits.map(|(i, is)| u32::from(is) << i).sum()
    }
    match number {
        83 => (v != 0).into(),
        99 => u8s(v).iter().all(|a| *a != 0).into(),
        100 => signs(i8s(v).map(|a| a < 0)),
        131 => u16s(v).iter().all(|a| *a != 0).into(),
        132 => signs(i16s(v).map(|a| a < 0)),
        163 => u32s(v).iter().all(|a| *a != 0).into(),
        164 => signs(i32s(v).map(|a| a < 0)),
        195 => u64s(v).iter().all(|a| *a != 0).into(),
        196 => signs(i64s(v).map(|a| a < 0)),
        _ => unreachable!("{number} is no test"),
    }
}

pub fn one(number: u32, v: u128) -> u128 {
    match number {
        77 => !v,
        94 => {
            let [a, b] = f64s(v).map(demoted);
            of_f32s([a, b, 0.0, 0.0])
        }
        95 => of_f64s(half::<_, 4, 2>(f32s(v), false).map(promoted)),
        96 => of_i8s(i8s(v).map(i8::wrapping_abs)),
        97 => of_i8s(i8s(v).map(i8::wrapping_neg)),
        98 => of_u8s(u8s(v).map(|a| a.count_ones() as u8)),
        103 => one32(v, f32::ceil),
        104 => one32(v, f32::floor),
        105 => one32(v, f32::trunc),
        106 => one32(v, f32::round_ties_even),
        116 => one64(v, f64::ceil),
        117 => one64(v, f64::floor),
        122 => one64(v, f64::trunc),
        148 => one64(v, f64::round_ties_even),
        124 => {
            let of = i8s(v).map(i16::from);
            of_i16s(std::array::from_fn(|i| of[2 * i] + of[2 * i + 1]))
        }
        125 => {
            let of = u8s(v).map(u16::from);
            of_u16s(std::array::from_fn(|i| of[2 * i] + of[2 * i + 1]))
        }
        126 => {
            let of = i16s(v).map(i32::from);
            of_i32s(std::array::from_fn(|i| of[2 * i] + of[2 * i + 1]))
        }
        127 => {
            let of = u16s(v).map(u32::from);
            of_u32s(std::array::from_fn(|i| of[2 * i] + of[2 * i + 1]))
        }
        128 => of_i16s(i16s(v).map(i16::wrapping_abs)),
        129 => of_i16s(i16s(v).map(i16::wrapping_neg)),
        135 | 136 => of_i16s(half(i8s(v), number == 136).map(i8::into)),
        137 | 138 => of_u16s(half(u8s(v), number == 138).map(u8::into)),
        160 => of_i32s(i32s(v).map(i32::wrapping_abs)),
        161 => of_i32s(i32s(v).map(i32::wrapping_neg)),
        167 | 168 => of_i32s(half(i16s(v), number == 168).map(i16::into)),
        169 | 170 => of_u32s(half(u16s(v), number == 170).map(u16::into)),
        192 => of_i64s(i64s(v).map(i64::wrapping_abs)),
        193 => of_i64s(i64s(v).map(i64::wrapping_neg)),
        199 | 200 => of_i64s(half(i32s(v), number == 200).map(i32::into)),
        201 | 202 => of_u64s(half(u32s(v), number == 202).map(u32::into)),
        224 => of_u32s(u32s(v).map(|a| a & 0x7FFF_FFFF)),
        225 => of_u32s(u32s(v).map(|a| a ^ 0x8000_0000)),
        227 => one32(v, f32::sqrt),
        236 => of_u64s(u64s(v).map(|a| a & !(1 << 63))),
        237 => of_u64s(u64s(v).map(|a| a ^ 1 << 63)),
        239 => one64(v, f64::sqrt),
        248 => of_i32s(f32s(v).map(|a| a as i32)),
        249 => of_u32s(f32s(v).map(|a| a as u32)),
        250 => of_f32s(i32s(v).map(|a| a as f32)),
        251 => of_f32s(u32s(v).map(|a| a as f32)),
        252 => {
            let [a, b] = f64s(v).map(|a| a as i32);
            of_i32s([a, b, 0, 0])
        }
        253 => {
            let [a, b] = f64s(v).map(|a| a as u32);
            of_u32s([a, b, 0, 0])
        }
        254 => of_f64s(half::<_, 4, 2>(i32s(v), false).map(i32::into)),
        255 => of_f64s(half::<_, 4, 2>(u32s(v), false).map(u32::into)),
        257..=260 => relaxed_truncation(number, v),
        _ => unreachable!("{number} takes no single vector"),
    }
}

/// The least number where there is none, as `cvttps2dq` has it.
fn truncated(v: f64) -> i32 {
    let is_there = v > -2_147_483_649.0 && v < 2_147_483_648.0;
    if is_there { v as i32 } else { i32::MIN }
}

/// `i32x4.relaxed_trunc_*`.
fn relaxed_truncation(number: u32, v: u128) -> u128 {
    match number {
        257 => of_i32s(f32s(v).map(|a| truncated(a.into()))),
        258 => one(249, v),
        259 => {
            let [a, b] = f64s(v).map(truncated);
            of_i32s([a, b, 0, 0])
        }
        _ => one(253, v),
    }
}

pub fn two(number: u32, a: u128, b: u128) -> u128 {
    match number {
        // A lane behind the last is 0.
        14 => {
            let of = u8s(a);
            of_u8s(u8s(b).map(|at| of.get(usize::from(at)).copied().unwrap_or(0)))
        }
        35 => masks!(a b, u8s of_u8s, u8, |a, b| a == b),
        36 => masks!(a b, u8s of_u8s, u8, |a, b| a != b),
        37 => masks!(a b, i8s of_i8s, i8, |a, b| a < b),
        38 => masks!(a b, u8s of_u8s, u8, |a, b| a < b),
        39 => masks!(a b, i8s of_i8s, i8, |a, b| a > b),
        40 => masks!(a b, u8s of_u8s, u8, |a, b| a > b),
        41 => masks!(a b, i8s of_i8s, i8, |a, b| a <= b),
        42 => masks!(a b, u8s of_u8s, u8, |a, b| a <= b),
        43 => masks!(a b, i8s of_i8s, i8, |a, b| a >= b),
        44 => masks!(a b, u8s of_u8s, u8, |a, b| a >= b),
        45 => masks!(a b, u16s of_u16s, u16, |a, b| a == b),
        46 => masks!(a b, u16s of_u16s, u16, |a, b| a != b),
        47 => masks!(a b, i16s of_i16s, i16, |a, b| a < b),
        48 => masks!(a b, u16s of_u16s, u16, |a, b| a < b),
        49 => masks!(a b, i16s of_i16s, i16, |a, b| a > b),
        50 => masks!(a b, u16s of_u16s, u16, |a, b| a > b),
        51 => masks!(a b, i16s of_i16s, i16, |a, b| a <= b),
        52 => masks!(a b, u16s of_u16s, u16, |a, b| a <= b),
        53 => masks!(a b, i16s of_i16s, i16, |a, b| a >= b),
        54 => masks!(a b, u16s of_u16s, u16, |a, b| a >= b),
        55 => masks!(a b, u32s of_u32s, u32, |a, b| a == b),
        56 => masks!(a b, u32s of_u32s, u32, |a, b| a != b),
        57 => masks!(a b, i32s of_i32s, i32, |a, b| a < b),
        58 => masks!(a b, u32s of_u32s, u32, |a, b| a < b),
        59 => masks!(a b, i32s of_i32s, i32, |a, b| a > b),
        60 => masks!(a b, u32s of_u32s, u32, |a, b| a > b),
        61 => masks!(a b, i32s of_i32s, i32, |a, b| a <= b),
        62 => masks!(a b, u32s of_u32s, u32, |a, b| a <= b),
        63 => masks!(a b, i32s of_i32s, i32, |a, b| a >= b),
        64 => masks!(a b, u32s of_u32s, u32, |a, b| a >= b),
        65 => masks!(a b, f32s of_u32s, f32, |a, b| a == b),
        66 => masks!(a b, f32s of_u32s, f32, |a, b| a != b),
        67 => masks!(a b, f32s of_u32s, f32, |a, b| a < b),
        68 => masks!(a b, f32s of_u32s, f32, |a, b| a > b),
        69 => masks!(a b, f32s of_u32s, f32, |a, b| a <= b),
        70 => masks!(a b, f32s of_u32s, f32, |a, b| a >= b),
        71 => masks!(a b, f64s of_u64s, f64, |a, b| a == b),
        72 => masks!(a b, f64s of_u64s, f64, |a, b| a != b),
        73 => masks!(a b, f64s of_u64s, f64, |a, b| a < b),
        74 => masks!(a b, f64s of_u64s, f64, |a, b| a > b),
        75 => masks!(a b, f64s of_u64s, f64, |a, b| a <= b),
        76 => masks!(a b, f64s of_u64s, f64, |a, b| a >= b),
        78 => a & b,
        79 => a & !b,
        80 => a | b,
        81 => a ^ b,
        101 => of_i8s(both(i16s(a), i16s(b)).map(|v: i16| v.clamp(-128, 127) as i8)),
        102 => of_u8s(both(i16s(a), i16s(b)).map(|v: i16| v.clamp(0, 255) as u8)),
        110 => of_u8s(each(u8s(a), u8s(b), u8::wrapping_add)),
        111 => of_i8s(each(i8s(a), i8s(b), i8::saturating_add)),
        112 => of_u8s(each(u8s(a), u8s(b), u8::saturating_add)),
        113 => of_u8s(each(u8s(a), u8s(b), u8::wrapping_sub)),
        114 => of_i8s(each(i8s(a), i8s(b), i8::saturating_sub)),
        115 => of_u8s(each(u8s(a), u8s(b), u8::saturating_sub)),
        118 => of_i8s(each(i8s(a), i8s(b), i8::min)),
        119 => of_u8s(each(u8s(a), u8s(b), u8::min)),
        120 => of_i8s(each(i8s(a), i8s(b), i8::max)),
        121 => of_u8s(each(u8s(a), u8s(b), u8::max)),
        123 => of_u8s(each(u8s(a), u8s(b), |a, b| {
            (u16::from(a) + u16::from(b)).div_ceil(2) as u8
        })),
        130 | 273 => of_i16s(each(i16s(a), i16s(b), |a, b| {
            let v = (i32::from(a) * i32::from(b) + 0x4000) >> 15;
            if number == 130 {
                v.min(32767) as i16
            } else {
                v as i16
            }
        })),
        133 => of_i16s(both(i32s(a), i32s(b)).map(|v: i32| v.clamp(-32768, 32767) as i16)),
        134 => of_u16s(both(i32s(a), i32s(b)).map(|v: i32| v.clamp(0, 65535) as u16)),
        142 => of_u16s(each(u16s(a), u16s(b), u16::wrapping_add)),
        143 => of_i16s(each(i16s(a), i16s(b), i16::saturating_add)),
        144 => of_u16s(each(u16s(a), u16s(b), u16::saturating_add)),
        145 => of_u16s(each(u16s(a), u16s(b), u16::wrapping_sub)),
        146 => of_i16s(each(i16s(a), i16s(b), i16::saturating_sub)),
        147 => of_u16s(each(u16s(a), u16s(b), u16::saturating_sub)),
        149 => of_u16s(each(u16s(a), u16s(b), u16::wrapping_mul)),
        150 => of_i16s(each(i16s(a), i16s(b), i16::min)),
        151 => of_u16s(each(u16s(a), u16s(b), u16::min)),
        152 => of_i16s(each(i16s(a), i16s(b), i16::max)),
        153 => of_u16s(each(u16s(a), u16s(b), u16::max)),
        155 => of_u16s(each(u16s(a), u16s(b), |a, b| {
            (u32::from(a) + u32::from(b)).div_ceil(2) as u16
        })),
        156..=159 => two(149, one(number - 21, a), one(number - 21, b)),
        174 => of_u32s(each(u32s(a), u32s(b), u32::wrapping_add)),
        177 => of_u32s(each(u32s(a), u32s(b), u32::wrapping_sub)),
        181 => of_u32s(each(u32s(a), u32s(b), u32::wrapping_mul)),
        182 => of_i32s(each(i32s(a), i32s(b), i32::min)),
        183 => of_u32s(each(u32s(a), u32s(b), u32::min)),
        184 => of_i32s(each(i32s(a), i32s(b), i32::max)),
        185 => of_u32s(each(u32s(a), u32s(b), u32::max)),
        // i32x4.dot_i16x8_s.
        186 => {
            let of = each(i16s(a), i16s(b), |a, b| i32::from(a) * i32::from(b));
            of_i32s(std::array::from_fn(|i| {
                of[2 * i].wrapping_add(of[2 * i + 1])
            }))
        }
        188..=191 => two(181, one(number - 21, a), one(number - 21, b)),
        206 => of_u64s(each(u64s(a), u64s(b), u64::wrapping_add)),
        209 => of_u64s(each(u64s(a), u64s(b), u64::wrapping_sub)),
        213 => of_u64s(each(u64s(a), u64s(b), u64::wrapping_mul)),
        214 => masks!(a b, u64s of_u64s, u64, |a, b| a == b),
        215 => masks!(a b, u64s of_u64s, u64, |a, b| a != b),
        216 => masks!(a b, i64s of_i64s, i64, |a, b| a < b),
        217 => masks!(a b, i64s of_i64s, i64, |a, b| a > b),
        218 => masks!(a b, i64s of_i64s, i64, |a, b| a <= b),
        219 => masks!(a b, i64s of_i64s, i64, |a, b| a >= b),
        220..=223 => two(213, one(number - 21, a), one(number - 21, b)),
        228 => two32(a, b, |a, b| a + b),
        229 => two32(a, b, |a, b| a - b),
        230 => two32(a, b, |a, b| a * b),
        231 => two32(a, b, |a, b| a / b),
        232 => of_f32s(each(f32s(a), f32s(b), min32)),
        233 => of_f32s(each(f32s(a), f32s(b), greatest32)),
        234 => of_f32s(each(f32s(a), f32s(b), |a, b| if b < a { b } else { a })),
        235 => of_f32s(each(f32s(a), f32s(b), |a, b| if a < b { b } else { a })),
        240 => two64(a, b, |a, b| a + b),
        241 => two64(a, b, |a, b| a - b),
        242 => two64(a, b, |a, b| a * b),
        243 => two64(a, b, |a, b| a / b),
        244 => of_f64s(each(f64s(a), f64s(b), min64)),
        245 => of_f64s(each(f64s(a), f64s(b), greatest64)),
        246 => of_f64s(each(f64s(a), f64s(b), |a, b| if b < a { b } else { a })),
        247 => of_f64s(each(f64s(a), f64s(b), |a, b| if a < b { b } else { a })),
        // i8x16.relaxed_swizzle: `pshufb`, which goes by the highest bit and the lowest four.
        256 => {
            let of = u8s(a);
            of_u8s(u8s(b).map(|at| match at {
                0x80.. => 0,
                _ => of[usize::from(at % 16)],
            }))
        }
        269 => of_f32s(each(f32s(a), f32s(b), less)),
        270 => of_f32s(each(f32s(a), f32s(b), more)),
        271 => of_f64s(each(f64s(a), f64s(b), less)),
        272 => of_f64s(each(f64s(a), f64s(b), more)),
        274 => of_i16s(relaxed_dot(a, b)),
        _ => unreachable!("{number} takes no two vectors"),
    }
}

/// i16x8.relaxed_dot_i8x16_i7x16_s: `pmaddubsw`, to which the second one's lanes have no sign.
fn relaxed_dot(a: u128, b: u128) -> [i16; 8] {
    let of = each(
        i8s(a).map(i32::from),
        u8s(b).map(i32::from),
        |a: i32, b: i32| a * b,
    );
    std::array::from_fn(|i| (of[2 * i] + of[2 * i + 1]).clamp(-32768, 32767) as i16)
}

pub fn three(number: u32, a: u128, b: u128, c: u128) -> u128 {
    /// The lanes of the first where the highest bit of the mask's is set.
    macro_rules! chosen {
        ($read:ident $write:ident) => {{
            let signs = $read(c);
            let (a, b) = ($read(a), $read(b));
            $write(std::array::from_fn(
                |i| if signs[i] < 0 { a[i] } else { b[i] },
            ))
        }};
    }
    match number {
        82 => a & c | b & !c,
        261 | 262 => {
            let (a, b, c) = (f32s(a), f32s(b), f32s(c));
            of_f32s(std::array::from_fn(|i| {
                fused32(a[i], b[i], c[i], number == 262)
            }))
        }
        263 | 264 => {
            let (a, b, c) = (f64s(a), f64s(b), f64s(c));
            of_f64s(std::array::from_fn(|i| {
                fused64(a[i], b[i], c[i], number == 264)
            }))
        }
        265 | 266 => chosen!(i8s of_i8s),
        267 => chosen!(i32s of_i32s),
        268 => chosen!(i64s of_i64s),
        // `vpdpbusd`, which has no least and greatest sum on the way.
        275 => {
            let (a, b) = (i8s(a).map(i32::from), u8s(b).map(i32::from));
            let of = each(a, b, |a, b| a * b);
            let of = std::array::from_fn(|i| of[4 * i..4 * i + 4].iter().sum());
            of_i32s(each(of, i32s(c), i32::wrapping_add))
        }
        _ => unreachable!("{number} takes no three vectors"),
    }
}
