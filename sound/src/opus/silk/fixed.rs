//! The products of whole numbers that RFC 6716's reference code has (`silk/macros.h`, `silk/Inlines.h`).

/// Half of what is cut off is added before.
#[inline]
pub fn rounds(of: i64, by: u32) -> i64 {
    ((of >> (by - 1)) + 1) >> 1
}

/// `silk_SMULWB`
#[inline]
pub fn times_word(a: i32, b: i16) -> i32 {
    ((i64::from(a) * i64::from(b)) >> 16) as i32
}

/// `silk_SMULWW`
#[inline]
pub fn fraction(a: i32, b: i32) -> i32 {
    ((i64::from(a) * i64::from(b)) >> 16) as i32
}

/// It by two to this power, and no more than there is room for.
fn shifted(of: i32, by: i32) -> i32 {
    match by {
        0.. => (i64::from(of) << by.min(31)).clamp(i32::MIN.into(), i32::MAX.into()) as i32,
        _ => of.checked_shr(by.unsigned_abs()).unwrap_or(0),
    }
}

/// `silk_INVERSE32_varQ`: two to the power of `wide` by a number, nearly.
pub fn inverse(of: i32, wide: i32) -> i32 {
    let room = of.unsigned_abs().leading_zeros() as i32 - 1;
    let own = of << room;
    let near = ((i32::MAX >> 2) / (own >> 16)) as i16;
    let error = ((1 << 29) - times_word(own, near)) << 3;
    let result = (i32::from(near) << 16).wrapping_add(fraction(error, near.into()));
    shifted(result, room + wide - 61)
}

/// `silk_DIV32_varQ`: a by b, and that by two to the power of `wide`, nearly.
pub fn divided(a: i32, b: i32, wide: i32) -> i32 {
    let room = |of: i32| of.unsigned_abs().leading_zeros() as i32 - 1;
    let (room_a, room_b) = (room(a), room(b));
    let (a, b) = (a << room_a, b << room_b);
    let near = ((i32::MAX >> 2) / (b >> 16)) as i16;
    let result = times_word(a, near);
    let high = ((i64::from(b) * i64::from(result)) >> 32) as i32;
    let rest = a.wrapping_sub(high.wrapping_shl(3));
    let result = result.wrapping_add(times_word(rest, near));
    shifted(result, room_b + wide - 29 - room_a)
}
