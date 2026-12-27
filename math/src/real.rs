//! The two kinds of number that the functions compute in: a sum of two doubles, which is quick and nearly always enough to say
//! which double is nearest, and a number of 192 bits for where it is not.

use std::ops::{Add, Div, Mul, Neg, Sub};

pub trait Real:
    Copy
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
{
    const IS_WIDE: bool;
    fn of(v: f64) -> Self;
    fn constant(c: &Constant) -> Self;
    /// The number `0.m * 2^exponent`, the last word of `m` its first.
    fn of_bits(is_negative: bool, exponent: i32, m: [u64; 3]) -> Self;
    /// A double next to it. It has to be one that is not subnormal.
    fn lead(self) -> f64;
    /// Times 2^n, for results a double's exponent holds.
    fn scaled(self, n: i32) -> Self;
    fn root(self) -> Self;
    /// The sum of c * x^n, n from zero on, over the coefficients c that `of` says, each less than the one before, for |x| < 1.
    fn sum(x: Self, of: Terms<'_>) -> Self;
    /// The double nearest to it times 2^n, a tie to the even one, or None where its error leaves open which that is.
    fn rounded(self, n: i32) -> Option<f64>;
}

/// The coefficients of a power series: `count` of a table, every `step`th from `first` on.
#[derive(Clone, Copy)]
pub struct Terms<'t> {
    pub table: &'t [Constant],
    pub first: usize,
    pub step: usize,
    pub count: usize,
}

impl Terms<'_> {
    fn coefficient(&self, n: usize) -> &Constant {
        &self.table[self.first + n * self.step]
    }
}

/// 2^n as far as a double holds it, or zero or infinity.
pub const fn power_of_two(n: i32) -> f64 {
    match n {
        1024.. => f64::INFINITY,
        -1022..=1023 => f64::from_bits(((n + 1023) as u64) << 52),
        -1074..=-1023 => f64::from_bits(1 << (n + 1074)),
        _ => 0.0,
    }
}

/// A finite `v` other than zero as `m * 2^e`, with 1 <= |m| < 2.
pub fn split(v: f64) -> (f64, i32) {
    let exponent = |v: f64| (v.to_bits() >> 52) as i32 & 0x7FF;
    // One that is subnormal has no first bit of its own.
    let (v, by) = match exponent(v) {
        0 => (v * power_of_two(64), 64),
        _ => (v, 0),
    };
    let m = f64::from_bits(v.to_bits() & !(0x7FF << 52) | 1023 << 52);
    (m, exponent(v) - 1023 - by)
}

/// The sum of two doubles, the first the nearest to it.
#[derive(Clone, Copy, Debug)]
pub struct Two(pub f64, pub f64);

/// What a result in two doubles may be off by, as a part of it. The greatest is that of a power, which has the error of a logarithm
/// as often as its exponent says.
const ERROR: f64 = power_of_two(-74);

pub const fn sum(a: f64, b: f64) -> Two {
    let s = a + b;
    let of_b = s - a;
    Two(s, (a - (s - of_b)) + (b - of_b))
}

/// The same for |a| >= |b|.
pub const fn ordered(a: f64, b: f64) -> Two {
    let s = a + b;
    Two(s, b - (s - a))
}

/// Dekker's product: exact, without a fused operation, which a platform may take from its library.
pub fn product(a: f64, b: f64) -> Two {
    let halves = |v: f64| {
        let c = 134_217_729.0 * v;
        let high = c - (c - v);
        (high, v - high)
    };
    let ((ah, al), (bh, bl)) = (halves(a), halves(b));
    let p = a * b;
    Two(p, ((ah * bh - p) + ah * bl + al * bh) + al * bl)
}

impl Add for Two {
    type Output = Two;
    fn add(self, other: Two) -> Two {
        let (high, low) = (sum(self.0, other.0), sum(self.1, other.1));
        let high = ordered(high.0, high.1 + low.0);
        ordered(high.0, high.1 + low.1)
    }
}

impl Neg for Two {
    type Output = Two;
    fn neg(self) -> Two {
        Two(-self.0, -self.1)
    }
}

impl Sub for Two {
    type Output = Two;
    fn sub(self, other: Two) -> Two {
        self + -other
    }
}

impl Mul for Two {
    type Output = Two;
    fn mul(self, other: Two) -> Two {
        let p = product(self.0, other.0);
        ordered(p.0, p.1 + (self.0 * other.1 + self.1 * other.0))
    }
}

impl Div for Two {
    type Output = Two;
    fn div(self, other: Two) -> Two {
        let first = self.0 / other.0;
        let left = self - other * Two(first, 0.0);
        let second = left.0 / other.0;
        let left = left - other * Two(second, 0.0);
        ordered(first, second) + Two(left.0 / other.0, 0.0)
    }
}

impl Real for Two {
    const IS_WIDE: bool = false;

    fn of(v: f64) -> Two {
        Two(v, 0.0)
    }

    fn constant(c: &Constant) -> Two {
        c.two
    }

    fn of_bits(is_negative: bool, exponent: i32, m: [u64; 3]) -> Two {
        let two = two(exponent, m);
        if is_negative { -two } else { two }
    }

    fn lead(self) -> f64 {
        self.0
    }

    fn scaled(self, n: i32) -> Two {
        let by = power_of_two(n);
        Two(self.0 * by, self.1 * by)
    }

    fn root(self) -> Two {
        let near = Two(self.0.sqrt(), 0.0);
        near + (self - near * near) / Two(2.0 * near.0, 0.0)
    }

    /// Terms that are far less than the first are summed in doubles, whose error is then as small as that of the others.
    fn sum(x: Two, of: Terms<'_>) -> Two {
        const FAR: f64 = power_of_two(-44);
        let (size, mut power, mut near) = (x.0.abs(), 1.0, 0);
        while near < of.count && power * of.coefficient(near).two.0 > FAR {
            (near, power) = (near + 1, power * size);
        }
        let mut far = 0.0;
        for n in (near..of.count).rev() {
            far = far * x.0 + of.coefficient(n).two.0;
        }
        let mut sum = Two(far, 0.0);
        for n in (0..near).rev() {
            sum = sum * x + of.coefficient(n).two;
        }
        sum
    }

    fn rounded(self, n: i32) -> Option<f64> {
        if self.0 == 0.0 {
            return Some(0.0);
        }
        let error = self.0.abs() * ERROR;
        let nearest = self.0 + (self.1 + error);
        if nearest != self.0 + (self.1 - error) {
            return None;
        }
        if n == 0 {
            return Some(nearest);
        }
        let (m, e) = split(nearest);
        // One that is subnormal has fewer bits than were asked for.
        (e + n >= -1022).then(|| m * power_of_two(e + n))
    }
}

/// `0.m * 2^exponent`, the first bit of the last word of `m` set, or zero: no word is.
#[derive(Clone, Copy, Debug)]
pub struct Wide {
    is_negative: bool,
    exponent: i32,
    m: [u64; 3],
}

const ZERO: Wide = Wide {
    is_negative: false,
    exponent: 0,
    m: [0; 3],
};

impl Wide {
    /// From four words, the first of them behind what is kept.
    fn normal(is_negative: bool, exponent: i32, m: [u64; 4]) -> Wide {
        let Some(top) = m.iter().rposition(|word| *word != 0) else {
            return ZERO;
        };
        let by = m[top].leading_zeros();
        let word = |i: usize| -> u64 {
            let at = |i: usize| if i <= top { m[top - i] } else { 0 };
            if by == 0 {
                at(i)
            } else {
                at(i) << by | at(i + 1) >> (64 - by)
            }
        };
        Wide {
            is_negative,
            exponent: exponent - 64 * (3 - top as i32) - by as i32,
            m: [word(2), word(1), word(0)],
        }
    }

    fn is_zero(self) -> bool {
        self.m[2] == 0
    }

    /// The nearest double to `0.m`, or one next to it.
    fn fraction(self) -> f64 {
        (self.m[2] >> 11) as f64 * power_of_two(-53)
    }
}

impl Add for Wide {
    type Output = Wide;
    fn add(self, other: Wide) -> Wide {
        let (a, b) = match other.is_zero() || !self.is_zero() && self.exponent >= other.exponent {
            true => (self, other),
            false => (other, self),
        };
        let by = (a.exponent - b.exponent) as u32;
        if b.is_zero() || by >= 256 {
            return a;
        }
        let of = |v: Wide| [0, v.m[0], v.m[1], v.m[2]];
        let (long, mut short) = (of(a), [0; 4]);
        let (words, bits) = (by as usize / 64, by % 64);
        for (i, word) in short.iter_mut().enumerate() {
            let at = |i: usize| of(b).get(i + words).copied().unwrap_or(0);
            *word = at(i);
            if bits > 0 {
                *word = at(i) >> bits | at(i + 1) << (64 - bits);
            }
        }
        let mut out = [0; 4];
        if a.is_negative == b.is_negative {
            let mut carry = false;
            for i in 0..4 {
                (out[i], carry) = long[i].carrying_add(short[i], carry);
            }
            if carry {
                for i in 0..4 {
                    let above = out.get(i + 1).copied().unwrap_or(1);
                    out[i] = out[i] >> 1 | above << 63;
                }
            }
            return Wide::normal(a.is_negative, a.exponent + i32::from(carry), out);
        }
        let mut borrow = false;
        for i in 0..4 {
            (out[i], borrow) = long[i].borrowing_sub(short[i], borrow);
        }
        if borrow {
            let mut carry = true;
            for word in &mut out {
                (*word, carry) = (!*word).carrying_add(0, carry);
            }
        }
        Wide::normal(a.is_negative != borrow, a.exponent, out)
    }
}

impl Neg for Wide {
    type Output = Wide;
    fn neg(self) -> Wide {
        Wide {
            is_negative: !self.is_negative,
            ..self
        }
    }
}

impl Sub for Wide {
    type Output = Wide;
    fn sub(self, other: Wide) -> Wide {
        self + -other
    }
}

impl Mul for Wide {
    type Output = Wide;
    fn mul(self, other: Wide) -> Wide {
        let mut out = [0u64; 6];
        for (i, a) in self.m.into_iter().enumerate() {
            let mut carry = 0;
            for (j, b) in other.m.into_iter().enumerate() {
                (out[i + j], carry) = a.carrying_mul_add(b, out[i + j], carry);
            }
            out[i + 3] = carry;
        }
        let is_negative = self.is_negative != other.is_negative;
        let exponent = self.exponent + other.exponent;
        Wide::normal(is_negative, exponent, [out[2], out[3], out[4], out[5]])
    }
}

impl Div for Wide {
    type Output = Wide;
    /// Newton's iteration for the reciprocal, which doubles the bits of the one of doubles twice.
    fn div(self, other: Wide) -> Wide {
        assert!(!other.is_zero(), "no function divides by zero");
        let one = Wide::of(1.0);
        let by = Wide {
            exponent: 0,
            ..other
        };
        let mut near = Wide::of(1.0 / by.fraction());
        near.is_negative = by.is_negative;
        for _ in 0..2 {
            near = near + near * (one - by * near);
        }
        near.exponent -= other.exponent;
        self * near
    }
}

impl Real for Wide {
    const IS_WIDE: bool = true;

    fn of(v: f64) -> Wide {
        if v == 0.0 {
            return ZERO;
        }
        let (m, e) = split(v);
        Wide {
            is_negative: v < 0.0,
            exponent: e + 1,
            m: [0, 0, (m.to_bits() | 1 << 52) << 11],
        }
    }

    fn constant(c: &Constant) -> Wide {
        c.wide
    }

    fn of_bits(is_negative: bool, exponent: i32, m: [u64; 3]) -> Wide {
        Wide::normal(is_negative, exponent, [0, m[0], m[1], m[2]])
    }

    fn lead(self) -> f64 {
        let v = self.fraction() * power_of_two(self.exponent);
        if self.is_negative { -v } else { v }
    }

    fn scaled(self, n: i32) -> Wide {
        Wide {
            exponent: self.exponent + n,
            ..self
        }
    }

    /// Newton's iteration, from the double's root.
    fn root(self) -> Wide {
        if self.is_zero() {
            return self;
        }
        let mut near = Wide::of(self.lead().sqrt());
        for _ in 0..2 {
            near = (near + self / near).scaled(-1);
        }
        near
    }

    fn sum(x: Wide, of: Terms<'_>) -> Wide {
        let mut sum = ZERO;
        for n in (0..of.count).rev() {
            sum = sum * x + of.coefficient(n).wide;
        }
        sum
    }

    /// The last bits are the error's: what is a tie but for them is one, since no result but an exact one is so near to it.
    fn rounded(self, n: i32) -> Option<f64> {
        const KEPT: u32 = 170;
        let (mut m, mut e) = (self.m, self.exponent + n);
        let mut carry = false;
        (m[0], carry) = m[0].carrying_add(1 << (191 - KEPT), carry);
        (m[1], carry) = m[1].carrying_add(0, carry);
        (m[2], carry) = m[2].carrying_add(0, carry);
        if carry {
            (m, e) = ([0, 0, 1 << 63], e + 1);
        }
        m[0] &= !0 << (192 - KEPT);
        let bits = 53.min(e + 1074);
        let v = match bits {
            _ if self.is_zero() || bits < 0 => 0.0,
            _ if e > 1024 => f64::INFINITY,
            _ => {
                let kept = m[2].checked_shr(64 - bits as u32).unwrap_or(0);
                let half = 1 << 63;
                let left = m[2] << bits;
                let is_more = left > half || left == half && (m[0] | m[1] != 0 || kept & 1 == 1);
                (kept + u64::from(is_more)) as f64 * power_of_two(e - bits)
            }
        };
        Some(if self.is_negative { -v } else { v })
    }
}

/// A number as both kinds have it.
#[derive(Clone, Copy, Debug)]
pub struct Constant {
    two: Two,
    wide: Wide,
}

/// The number `0.m * 2^exponent`, the first bit of the last word of `m` set.
pub const fn constant(exponent: i32, m: [u64; 3]) -> Constant {
    let wide = Wide {
        is_negative: false,
        exponent,
        m,
    };
    Constant {
        two: two(exponent, m),
        wide,
    }
}

const fn two(exponent: i32, m: [u64; 3]) -> Two {
    let (first, second) = (m[2] >> 11, (m[2] & 0x7FF) << 42 | m[1] >> 22);
    let first = first as f64 * power_of_two(-53);
    let sum = ordered(first, second as f64 * power_of_two(-106));
    let by = power_of_two(exponent);
    Two(sum.0 * by, sum.1 * by)
}
