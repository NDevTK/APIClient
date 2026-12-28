//! Lengths of layout: whole numbers of 1/64 of a pixel, as Chrome 159 counts them, where `getBoundingClientRect` shows them. A number
//! that is no such one is cut towards zero, a text's width goes up to the next, and what is too long stays at the end.

use std::iter::Sum;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub struct LayoutUnit(i32);

const ONE: f32 = 64.0;

impl LayoutUnit {
    pub const ZERO: LayoutUnit = LayoutUnit(0);
    pub const MAX: LayoutUnit = LayoutUnit(i32::MAX);
    /// The least that there is.
    pub const LEAST: LayoutUnit = LayoutUnit(1);
    /// Less than any sum of lengths.
    pub const NONE: LayoutUnit = LayoutUnit(i32::MIN / 4);

    /// Cut towards zero.
    pub fn of(pixels: f32) -> LayoutUnit {
        LayoutUnit((pixels * ONE) as i32)
    }

    pub fn floor_of(pixels: f32) -> LayoutUnit {
        LayoutUnit((pixels * ONE).floor() as i32)
    }

    pub fn ceil_of(pixels: f32) -> LayoutUnit {
        LayoutUnit((pixels * ONE).ceil() as i32)
    }

    pub fn round_of(pixels: f32) -> LayoutUnit {
        LayoutUnit((pixels * ONE).round() as i32)
    }

    /// The nearest to so many pixels.
    pub fn nearest(pixels: f64) -> LayoutUnit {
        LayoutUnit((pixels * 64.0).round() as i32)
    }

    /// Cut towards zero.
    pub fn cut(pixels: f64) -> LayoutUnit {
        LayoutUnit((pixels * 64.0) as i32)
    }

    pub const fn whole(pixels: i32) -> LayoutUnit {
        LayoutUnit(pixels.saturating_mul(64))
    }

    pub fn pixels(self) -> f64 {
        f64::from(self.0) / f64::from(ONE)
    }

    pub fn float(self) -> f32 {
        self.0 as f32 / ONE
    }

    /// So many hundredths of it.
    pub fn percent(self, percent: f32) -> LayoutUnit {
        LayoutUnit::of(self.float() * percent / 100.0)
    }

    /// As much more or less as one length is of another.
    pub fn scaled(self, by: LayoutUnit, of: LayoutUnit) -> LayoutUnit {
        let of = i64::from(of.0);
        debug_assert!(of != 0, "a length is a share of one that is something");
        let length = i64::from(self.0) * i64::from(by.0) / of;
        LayoutUnit(length.clamp(i32::MIN.into(), i32::MAX.into()) as i32)
    }

    pub fn half(self) -> LayoutUnit {
        self.over(2)
    }

    /// Cut towards zero.
    pub fn over(self, parts: i32) -> LayoutUnit {
        LayoutUnit(self.0 / parts)
    }

    /// How often a length goes into it.
    pub fn count_of(self, part: LayoutUnit) -> u32 {
        (self.0.max(0) / part.0.max(1)) as u32
    }

    /// How many of a length it goes into.
    pub fn count_up(self, part: LayoutUnit) -> u32 {
        (self.0.max(0) as u32).div_ceil(part.0.max(1) as u32)
    }

    /// What is left of it behind the last of so many alike.
    pub fn rest_of(self, part: LayoutUnit) -> LayoutUnit {
        LayoutUnit(self.0.rem_euclid(part.0.max(1)))
    }

    /// So many parts of it, of so many that it has, to the nearest unit.
    pub fn share(self, parts: u32, of: u32) -> LayoutUnit {
        let of = i64::from(of.max(1));
        let all = 2 * i64::from(self.0) * i64::from(parts) + of;
        LayoutUnit(
            all.div_euclid(2 * of)
                .clamp(i32::MIN.into(), i32::MAX.into()) as i32,
        )
    }

    /// The least length of which so many are as long.
    pub fn over_up(self, parts: u32) -> LayoutUnit {
        let parts = i64::from(parts.max(1));
        LayoutUnit(((i64::from(self.0) + parts - 1).div_euclid(parts)) as i32)
    }

    /// That of so many alike.
    pub fn of_many(self, count: u32) -> LayoutUnit {
        let all = i64::from(self.0) * i64::from(count);
        LayoutUnit(all.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
    }

    /// So many times it, cut towards zero.
    pub fn times(self, times: f32) -> LayoutUnit {
        LayoutUnit::of(self.float() * times)
    }

    /// The whole pixels below.
    pub fn floor(self) -> LayoutUnit {
        LayoutUnit(self.0 & !63)
    }

    pub fn ceil(self) -> LayoutUnit {
        -(-self).floor()
    }

    /// The nearest whole pixel, of two the greater.
    pub fn round(self) -> LayoutUnit {
        LayoutUnit(self.0.saturating_add(32)).floor()
    }

    pub fn or_zero(self) -> LayoutUnit {
        self.max(LayoutUnit::ZERO)
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }
}

impl Add for LayoutUnit {
    type Output = LayoutUnit;
    fn add(self, other: LayoutUnit) -> LayoutUnit {
        LayoutUnit(self.0.saturating_add(other.0))
    }
}

impl Sub for LayoutUnit {
    type Output = LayoutUnit;
    fn sub(self, other: LayoutUnit) -> LayoutUnit {
        LayoutUnit(self.0.saturating_sub(other.0))
    }
}

impl Neg for LayoutUnit {
    type Output = LayoutUnit;
    fn neg(self) -> LayoutUnit {
        LayoutUnit(self.0.saturating_neg())
    }
}

impl AddAssign for LayoutUnit {
    fn add_assign(&mut self, other: LayoutUnit) {
        *self = *self + other;
    }
}

impl SubAssign for LayoutUnit {
    fn sub_assign(&mut self, other: LayoutUnit) {
        *self = *self - other;
    }
}

impl Sum for LayoutUnit {
    fn sum<I: Iterator<Item = LayoutUnit>>(all: I) -> LayoutUnit {
        all.fold(LayoutUnit::ZERO, Add::add)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_is_cut_towards_zero_and_stays_at_the_end() {
        assert_eq!(LayoutUnit::of(4.4999).pixels(), 4.484375);
        assert_eq!(LayoutUnit::of(-4.4999).pixels(), -4.484375);
        assert_eq!(LayoutUnit::ceil_of(4.4385).pixels(), 4.453125);
        assert_eq!(LayoutUnit::of(1e30), LayoutUnit::MAX);
        assert_eq!(LayoutUnit::MAX + LayoutUnit::whole(1), LayoutUnit::MAX);
        assert_eq!(LayoutUnit::of(-0.5).floor().pixels(), -1.0);
    }
}
