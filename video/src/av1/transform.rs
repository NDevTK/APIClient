//! The inverse transforms (AV1 §7.13 "Inverse transform process").
//!
//! A one-dimensional transform is made of several rows or columns at once, each of its numbers a `Lanes`. A stream that keeps to
//! the specification has no number that leaves 32 bits, and what another one's are does not matter, so sums wrap.

use super::size::Size;
use crate::Sample;

/// The transform types, by the numbers of §3 "Symbols and abbreviated terms".
pub const DCT_DCT: u8 = 0;
pub const IDTX: u8 = 9;
pub const V_DCT: u8 = 10;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Dct,
    Adst,
    Flipped,
    Identity,
}

/// The kinds of a type's columns and rows.
fn kinds(of: u8) -> [Kind; 2] {
    use Kind::*;
    match of {
        0 => [Dct, Dct],
        1 => [Adst, Dct],
        2 => [Dct, Adst],
        3 => [Adst, Adst],
        4 => [Flipped, Dct],
        5 => [Dct, Flipped],
        6 => [Flipped, Flipped],
        7 => [Adst, Flipped],
        8 => [Flipped, Adst],
        IDTX => [Identity, Identity],
        V_DCT => [Dct, Identity],
        11 => [Identity, Dct],
        12 => [Adst, Identity],
        13 => [Identity, Adst],
        14 => [Flipped, Identity],
        _ => [Identity, Flipped],
    }
}

const LANES: usize = 8;
type Lanes = [i32; LANES];

#[inline]
fn each(mut a: Lanes, with: impl Fn(i32) -> i32) -> Lanes {
    a.iter_mut().for_each(|a| *a = with(*a));
    a
}

#[inline]
fn both(mut a: Lanes, b: Lanes, with: impl Fn(i32, i32) -> i32) -> Lanes {
    a.iter_mut().zip(b).for_each(|(a, b)| *a = with(*a, b));
    a
}

/// Round2(a, 12), of a sum that may have wrapped.
#[inline]
fn rounded(a: i32) -> i32 {
    a.wrapping_add(1 << 11) >> 12
}

/// Cos128_Lookup.
#[rustfmt::skip]
const COS: [i32; 65] = [
    4096, 4095, 4091, 4085, 4076, 4065, 4052, 4036, 4017, 3996, 3973, 3948, 3920, 3889, 3857, 3822, 3784, 3745, 3703, 3659,
    3612, 3564, 3513, 3461, 3406, 3349, 3290, 3229, 3166, 3102, 3035, 2967, 2896, 2824, 2751, 2675, 2598, 2520, 2440, 2359,
    2276, 2191, 2106, 2019, 1931, 1842, 1751, 1660, 1567, 1474, 1380, 1285, 1189, 1092, 995, 897, 799, 700, 601, 501, 401,
    301, 201, 101, 0,
];

fn cos(angle: i32) -> i32 {
    match (angle & 255) as usize {
        a @ 0..=64 => COS[a],
        a @ 65..=128 => -COS[128 - a],
        a @ 129..=192 => -COS[a - 128],
        a => COS[256 - a],
    }
}

fn sin(angle: i32) -> i32 {
    cos(angle - 64)
}

/// The array T with the range its sums are kept in.
struct Turned<'a> {
    t: &'a mut [Lanes],
    most: i32,
}

impl Turned<'_> {
    /// The function B(a, b, angle, 0).
    #[inline]
    fn b(&mut self, a: usize, b: usize, angle: i32) {
        let (cos, sin) = (cos(angle), sin(angle));
        let turn = |x: i32, y: i32, by_x: i32, by_y: i32| {
            rounded(x.wrapping_mul(by_x).wrapping_add(y.wrapping_mul(by_y)))
        };
        let (x, y) = (self.t[a], self.t[b]);
        self.t[a] = both(x, y, |x, y| turn(x, y, cos, -sin));
        self.t[b] = both(x, y, |x, y| turn(x, y, sin, cos));
    }

    /// B(a, b, angle, 1).
    #[inline]
    fn b_flipped(&mut self, a: usize, b: usize, angle: i32) {
        self.b(a, b, angle);
        self.t.swap(a, b);
    }

    /// H(a, b, 0).
    #[inline]
    fn h(&mut self, a: usize, b: usize) {
        let most = self.most;
        let (x, y) = (self.t[a], self.t[b]);
        self.t[a] = both(x, y, |x, y| x.wrapping_add(y).clamp(!most, most));
        self.t[b] = both(x, y, |x, y| x.wrapping_sub(y).clamp(!most, most));
    }

    #[inline]
    fn h_if(&mut self, a: usize, b: usize, is_flipped: bool) {
        match is_flipped {
            true => self.h(b, a),
            false => self.h(a, b),
        }
    }

    /// §7.13.2.3 "Inverse DCT process", over 2^n numbers.
    fn dct(&mut self, n: u32) {
        let brev = |bits: u32, x: usize| (x as u32).reverse_bits() >> (32 - bits);
        for i in 0..1usize << n {
            let j = brev(n, i) as usize;
            if i < j {
                self.t.swap(i, j);
            }
        }
        let angle = |base: i32, by: i32, bits: u32, x: usize| base + by * brev(bits, x) as i32;
        if n == 6 {
            (0..16).for_each(|i| self.b(32 + i, 63 - i, angle(63, -4, 4, i)));
        }
        if n >= 5 {
            (0..8).for_each(|i| self.b(16 + i, 31 - i, angle(6, 8, 3, 7 - i)));
        }
        if n == 6 {
            (0..16).for_each(|i| self.h_if(32 + i * 2, 33 + i * 2, i & 1 == 1));
        }
        if n >= 4 {
            (0..4).for_each(|i| self.b(8 + i, 15 - i, angle(12, 16, 2, 3 - i)));
        }
        if n >= 5 {
            (0..8).for_each(|i| self.h_if(16 + 2 * i, 17 + 2 * i, i & 1 == 1));
        }
        if n == 6 {
            for (i, j) in pairs(4, 2) {
                self.b_flipped(
                    62 - i * 4 - j,
                    33 + i * 4 + j,
                    angle(60, -16, 2, i) + 64 * j as i32,
                );
            }
        }
        if n >= 3 {
            (0..2).for_each(|i| self.b(4 + i, 7 - i, 56 - 32 * i as i32));
        }
        if n >= 4 {
            (0..4).for_each(|i| self.h_if(8 + 2 * i, 9 + 2 * i, i & 1 == 1));
        }
        if n >= 5 {
            for (i, j) in pairs(2, 2) {
                let angle = 24 + 64 * j as i32 + 32 * (1 - i as i32);
                self.b_flipped(30 - 4 * i - j, 17 + 4 * i + j, angle);
            }
        }
        if n == 6 {
            for (i, j) in pairs(8, 2) {
                self.h_if(32 + i * 4 + j, 35 + i * 4 - j, i & 1 == 1);
            }
        }
        self.b_flipped(0, 1, 32);
        self.b(2, 3, 48);
        if n >= 3 {
            (0..2).for_each(|i| self.h_if(4 + 2 * i, 5 + 2 * i, i == 1));
        }
        if n >= 4 {
            (0..2).for_each(|i| self.b_flipped(14 - i, 9 + i, 48 + 64 * i as i32));
        }
        if n >= 5 {
            for (i, j) in pairs(4, 2) {
                self.h_if(16 + 4 * i + j, 19 + 4 * i - j, i & 1 == 1);
            }
        }
        if n == 6 {
            for (i, j) in pairs(2, 4) {
                let angle = 56 - 32 * i as i32 + 64 * (j as i32 >> 1);
                self.b_flipped(61 - i * 8 - j, 34 + i * 8 + j, angle);
            }
        }
        (0..2).for_each(|i| self.h(i, 3 - i));
        if n >= 3 {
            self.b_flipped(6, 5, 32);
        }
        if n >= 4 {
            for (i, j) in pairs(2, 2) {
                self.h_if(8 + 4 * i + j, 11 + 4 * i - j, i == 1);
            }
        }
        if n >= 5 {
            (0..4).for_each(|i| self.b_flipped(29 - i, 18 + i, 48 + 64 * (i as i32 >> 1)));
        }
        if n == 6 {
            for (i, j) in pairs(4, 4) {
                self.h_if(32 + 8 * i + j, 39 + 8 * i - j, i & 1 == 1);
            }
        }
        if n >= 3 {
            (0..4).for_each(|i| self.h(i, 7 - i));
        }
        if n >= 4 {
            (0..2).for_each(|i| self.b_flipped(13 - i, 10 + i, 32));
        }
        if n >= 5 {
            for (i, j) in pairs(2, 4) {
                self.h_if(16 + i * 8 + j, 23 + i * 8 - j, i == 1);
            }
        }
        if n == 6 {
            (0..8).for_each(|i| self.b_flipped(59 - i, 36 + i, if i < 4 { 48 } else { 112 }));
        }
        if n >= 4 {
            (0..8).for_each(|i| self.h(i, 15 - i));
        }
        if n >= 5 {
            (0..4).for_each(|i| self.b_flipped(27 - i, 20 + i, 32));
        }
        if n == 6 {
            for i in 0..8 {
                self.h(32 + i, 47 - i);
                self.h(63 - i, 48 + i);
            }
        }
        if n >= 5 {
            (0..16).for_each(|i| self.h(i, 31 - i));
        }
        if n == 6 {
            (0..8).for_each(|i| self.b_flipped(55 - i, 40 + i, 32));
            (0..32).for_each(|i| self.h(i, 63 - i));
        }
    }

    /// §7.13.2.6 "Inverse ADST4 process".
    fn adst4(&mut self) {
        const SIN: [i32; 4] = [1321, 2482, 3344, 3803];
        for lane in 0..LANES {
            let [a, b, c, d] = std::array::from_fn(|i| self.t[i][lane]);
            let by = |x: i32, i: usize| x.wrapping_mul(SIN[i]);
            let sum = |a: i32, b: i32, c: i32| a.wrapping_add(b).wrapping_add(c);
            let s0 = sum(by(a, 0), by(c, 3), by(d, 1));
            let s1 = sum(by(a, 1), by(c, 0).wrapping_neg(), by(d, 3).wrapping_neg());
            let s2 = by(a.wrapping_sub(c).wrapping_add(d), 2);
            let s3 = by(b, 2);
            let made = [
                s0.wrapping_add(s3),
                s1.wrapping_add(s3),
                s2,
                sum(s0, s1, s3.wrapping_neg()),
            ];
            for (t, x) in self.t.iter_mut().zip(made) {
                t[lane] = rounded(x);
            }
        }
    }

    /// §7.13.2.7 "Inverse ADST8 process" and §7.13.2.8 "Inverse ADST16 process".
    fn adst(&mut self, n: u32) {
        let count = 1usize << n;
        let mut from = [[0; LANES]; 16];
        from[..count].copy_from_slice(&self.t[..count]);
        for i in 0..count {
            self.t[i] = from[if i & 1 == 1 { i - 1 } else { count - i - 1 }];
        }
        if n == 3 {
            (0..4).for_each(|i| self.b_flipped(2 * i, 2 * i + 1, 60 - 16 * i as i32));
            (0..4).for_each(|i| self.h(i, 4 + i));
        } else {
            (0..8).for_each(|i| self.b_flipped(2 * i, 2 * i + 1, 62 - 8 * i as i32));
            (0..8).for_each(|i| self.h(i, 8 + i));
            for i in 0..2 {
                self.b_flipped(8 + 2 * i, 9 + 2 * i, 56 - 32 * i as i32);
                self.b_flipped(13 + 2 * i, 12 + 2 * i, 8 + 32 * i as i32);
            }
            for (i, j) in pairs(4, 2) {
                self.h(8 * j + i, 4 + 8 * j + i);
            }
        }
        for first in (0..count).step_by(8) {
            self.b_flipped(first + 4, first + 5, 48);
            self.b_flipped(first + 7, first + 6, 16);
        }
        for first in (0..count).step_by(4) {
            self.h(first, first + 2);
            self.h(first + 1, first + 3);
        }
        for first in (0..count).step_by(4) {
            self.b_flipped(first + 2, first + 3, 32);
        }
        from[..count].copy_from_slice(&self.t[..count]);
        for (i, t) in self.t[..count].iter_mut().enumerate() {
            let bit = |of: usize| i >> of & 1;
            let [a, b, c, d] = [bit(3), bit(2) ^ bit(3), bit(1) ^ bit(2), bit(0) ^ bit(1)];
            let at = (d << 3 | c << 2 | b << 1 | a) >> (4 - n);
            *t = match i & 1 {
                1 => each(from[at], i32::wrapping_neg),
                _ => from[at],
            };
        }
    }

    /// §7.13.2.15 "Inverse identity transform process".
    fn identity(&mut self, n: u32) {
        for t in self.t.iter_mut() {
            *t = each(*t, |a| match n {
                2 => rounded(a.wrapping_mul(5793)),
                3 => a.wrapping_mul(2),
                4 => rounded(a.wrapping_mul(11586)),
                _ => a.wrapping_mul(4),
            });
        }
    }

    /// §7.13.2.10 "Inverse Walsh-Hadamard transform process".
    fn walsh_hadamard(&mut self, shift: u32) {
        for lane in 0..LANES {
            let [mut a, mut c, mut d, mut b] = std::array::from_fn(|i| self.t[i][lane] >> shift);
            a = a.wrapping_add(c);
            d = d.wrapping_sub(b);
            let e = a.wrapping_sub(d) >> 1;
            b = e.wrapping_sub(b);
            c = e.wrapping_sub(c);
            a = a.wrapping_sub(b);
            d = d.wrapping_add(c);
            for (t, x) in self.t.iter_mut().zip([a, b, c, d]) {
                t[lane] = x;
            }
        }
    }

    fn turns(&mut self, kind: Kind, n: u32) {
        match (kind, n) {
            (Kind::Dct, _) => self.dct(n),
            (Kind::Identity, _) => self.identity(n),
            (_, 2) => self.adst4(),
            (_, _) => self.adst(n),
        }
    }
}

fn pairs(i: usize, j: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..i).flat_map(move |i| (0..j).map(move |j| (i, j)))
}

/// The coefficients of a transform block, the lower 32 of each side in rows of as many.
pub struct Coefficients {
    pub values: [i32; 32 * 32],
    /// The rows that hold one that is not zero.
    pub rows: usize,
    /// Where a transform is made.
    made: [i32; 64 * 64],
    t: [Lanes; 64],
}

impl Coefficients {
    pub fn new() -> Box<Coefficients> {
        Box::new(Coefficients {
            values: [0; 32 * 32],
            rows: 0,
            made: [0; 64 * 64],
            t: [[0; LANES]; 64],
        })
    }
}

/// Transform_Row_Shift.
fn row_shift(size: Size) -> u32 {
    let short = usize::from(size.short());
    match size.long() - size.short() {
        0 => [0, 1, 2, 2, 2][short],
        1 => [0, 1, 1, 1][short],
        _ => [1, 2, 2][short],
    }
}

/// Transforms a block, and adds what comes of it to the samples that begin `to`. The coefficients are zero behind it.
pub fn add<S: Sample>(
    to: &mut [S],
    stride: usize,
    from: &mut Coefficients,
    size: Size,
    of: u8,
    is_lossless: bool,
    depth: u8,
) {
    let [w, h] = size.samples();
    let tw = w.min(32);
    let row_shift = if is_lossless { 0 } else { row_shift(size) };
    let depth = u32::from(depth);
    let column_most = (1 << ((depth + 6).max(16) - 1)) - 1;
    let [of_columns, of_rows] = kinds(of);
    let Coefficients {
        values,
        rows,
        made,
        t,
    } = from;
    let made = &mut made[..w * h];
    made[*rows * w..].fill(0);
    for first in (0..*rows).step_by(LANES) {
        let lanes = LANES.min(*rows - first);
        t[..w].fill([0; LANES]);
        for lane in 0..lanes {
            let row = &mut values[(first + lane) * tw..][..tw];
            for (t, value) in t.iter_mut().zip(row) {
                t[lane] = std::mem::take(value);
            }
        }
        if size.w.abs_diff(size.h) == 1 {
            t[..tw]
                .iter_mut()
                .for_each(|t| *t = each(*t, |a| rounded(a.wrapping_mul(2896))));
        }
        let mut turned = Turned {
            t: &mut t[..w],
            most: (1 << (depth + 7)) - 1,
        };
        match is_lossless {
            true => turned.walsh_hadamard(2),
            false => turned.turns(of_rows, u32::from(size.w) + 2),
        }
        for lane in 0..lanes {
            for (to, t) in made[(first + lane) * w..][..w].iter_mut().zip(&t[..w]) {
                let value = t[lane].wrapping_add((1 << row_shift) >> 1) >> row_shift;
                *to = value.clamp(!column_most, column_most);
            }
        }
    }
    let most = (1 << depth) - 1;
    for first in (0..w).step_by(LANES) {
        let lanes = LANES.min(w - first);
        for (t, row) in t.iter_mut().zip(made.chunks(w)) {
            t[..lanes].copy_from_slice(&row[first..first + lanes]);
        }
        let mut turned = Turned {
            t: &mut t[..h],
            most: column_most,
        };
        match is_lossless {
            true => turned.walsh_hadamard(0),
            false => turned.turns(of_columns, u32::from(size.h) + 2),
        }
        let shift = if is_lossless { 0 } else { 4 };
        for (i, t) in t[..h].iter().enumerate() {
            let y = if of_columns == Kind::Flipped {
                h - 1 - i
            } else {
                i
            };
            let to = &mut to[y * stride..][..w];
            for (lane, value) in t[..lanes].iter().enumerate() {
                let x = first + lane;
                let x = if of_rows == Kind::Flipped {
                    w - 1 - x
                } else {
                    x
                };
                let value = value.wrapping_add((1 << shift) >> 1) >> shift;
                to[x] = S::of(to[x].get().wrapping_add(value).clamp(0, most));
            }
        }
    }
    *rows = 0;
}
