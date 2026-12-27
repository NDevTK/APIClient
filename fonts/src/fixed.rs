//! Numbers with 16 bits behind the point, as FreeType computes with them and skrifa after it: each result is rounded to the nearest,
//! and what does not fit wraps around, since the numbers are a stranger's.

pub const ONE: i32 = 1 << 16;

pub fn times(a: i32, b: i32) -> i32 {
    let product = i64::from(a) * i64::from(b);
    ((product + 0x8000 - i64::from(product < 0)) >> 16) as i32
}

pub fn over(a: i32, b: i32) -> i32 {
    times_over(ONE, a, b)
}

/// `a * b / c`, with nothing lost between the two.
pub fn times_over(a: i32, b: i32, c: i32) -> i32 {
    let [of, by, c_abs] = [a, b, c].map(|v| u64::from(v.unsigned_abs()));
    let result = match c_abs {
        0 => i32::MAX,
        _ => ((of * by + (c_abs >> 1)) / c_abs) as i32,
    };
    match (a < 0) ^ (b < 0) ^ (c < 0) {
        true => result.wrapping_neg(),
        false => result,
    }
}

/// The nearest whole number.
pub fn whole(v: i32) -> i32 {
    v.wrapping_add(0x8000) >> 16
}

/// As many whole ones.
pub fn of(v: i32) -> i32 {
    v.wrapping_shl(16)
}
