//! Numbers of 16.16 and of 26.6 bits, with the rounding of Skia's `SkFixed.h` and `SkFDot6.h`.

/// 16.16.
pub type Fixed = i32;
/// 26.6.
pub type Dot6 = i32;

pub const ONE: Fixed = 1 << 16;
/// Stands for a slope that has no number.
pub const MOST: Fixed = i32::MAX;

pub fn of_int(v: i32) -> Fixed {
    v.wrapping_shl(16)
}

pub fn floor_int(v: Fixed) -> i32 {
    v >> 16
}

pub fn ceil_int(v: Fixed) -> i32 {
    v.wrapping_add(ONE - 1) >> 16
}

pub fn floor(v: Fixed) -> Fixed {
    v & !(ONE - 1)
}

pub fn ceil(v: Fixed) -> Fixed {
    floor(v.wrapping_add(ONE - 1))
}

pub fn round(v: Fixed) -> Fixed {
    floor(v.wrapping_add(ONE / 2))
}

pub fn round_int(v: Fixed) -> i32 {
    v.wrapping_add(ONE / 2) >> 16
}

pub fn mul(a: Fixed, b: Fixed) -> Fixed {
    ((i64::from(a) * i64::from(b)) >> 16) as i32
}

pub fn div(a: i32, b: i32) -> Fixed {
    let v = (i64::from(a) << 16) / i64::from(b);
    v.clamp(i32::MIN.into(), i32::MAX.into()) as i32
}

pub fn dot6(v: Fixed) -> Dot6 {
    v >> 10
}

pub fn of_dot6(v: Dot6) -> Fixed {
    v.wrapping_shl(10)
}

pub fn dot6_round(v: Dot6) -> i32 {
    v.wrapping_add(32) >> 6
}

/// The inverse of a number of 26.6 bits below `INVERSES`, as a number of 16.16.
pub fn inverse(v: Dot6) -> Fixed {
    match v {
        0 => 0,
        v => (1 << 22) / v,
    }
}

pub const INVERSES: i32 = 1024;

/// A quotient of 26.6 as 16.16, by the inverse of the divisor where that is good enough.
pub fn quotient(a: Dot6, b: Dot6) -> Fixed {
    let size = b.wrapping_abs();
    if (8..INVERSES).contains(&size) && a.wrapping_abs() < 1 << 12 {
        a.wrapping_mul(inverse(b)) >> 6
    } else {
        div(a, b)
    }
}
