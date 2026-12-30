//! §8.7 Inverse transform process, eight rows or columns of a block at once.

use super::scans::{ADST_DCT, DCT_ADST};

/// The same coefficient of eight rows, or of eight columns.
type Lane = [i16; 8];

/// §8.7.1.1 the steps that a transform is made of.
#[derive(Clone, Copy)]
enum What {
    /// B( a, b, angle, 0 ), and with its two results in each other's place.
    Turn,
    TurnFlip,
    /// H( a, b, 0 ).
    Add,
    /// SB( a, b, angle, 1 ) and SH( a, b ).
    Far,
    Join,
}

#[derive(Clone, Copy)]
struct Step {
    what: What,
    a: u8,
    b: u8,
    cos: i16,
    sin: i16,
}

const COS: [i16; 33] = [
    16384, 16364, 16305, 16207, 16069, 15893, 15679, 15426, 15137, 14811, 14449, 14053, 13623,
    13160, 12665, 12140, 11585, 11003, 10394, 9760, 9102, 8423, 7723, 7005, 6270, 5520, 4756, 3981,
    3196, 2404, 1606, 804, 0,
];

const fn cos(angle: i32) -> i16 {
    match angle & 127 {
        a @ 0..=32 => COS[a as usize],
        a @ 33..=64 => -COS[64 - a as usize],
        a @ 65..=96 => -COS[a as usize - 64],
        a => COS[128 - a as usize],
    }
}

/// The function brev: the lowest bits of a number in the other order.
const fn turned(bits: u32, of: u32) -> u32 {
    of.reverse_bits() >> (32 - bits)
}

/// Those of a transform, one behind the other.
struct Steps {
    all: [Step; 160],
    count: usize,
}

impl Steps {
    const fn new() -> Steps {
        let none = Step {
            what: What::Add,
            a: 0,
            b: 0,
            cos: 0,
            sin: 0,
        };
        Steps {
            all: [none; 160],
            count: 0,
        }
    }

    const fn push(&mut self, what: What, a: i32, b: i32, angle: i32) {
        self.all[self.count] = Step {
            what,
            a: a as u8,
            b: b as u8,
            cos: cos(angle),
            sin: cos(angle - 32),
        };
        self.count += 1;
    }

    /// H( a, b, flip ).
    const fn adds(&mut self, a: i32, b: i32, flip: i32) {
        match flip & 1 {
            0 => self.push(What::Add, a, b, 0),
            _ => self.push(What::Add, b, a, 0),
        }
    }

    /// §8.7.1.3 Inverse DCT process, behind that of half as many.
    const fn dct(&mut self, n: i32) {
        use What::{Turn, TurnFlip};
        let (n0, n1, n2, n3) = (1 << n, 1 << (n - 1), 1 << (n - 2), 1 << n >> 3);
        if n == 2 {
            self.push(TurnFlip, 0, 1, 16);
        } else {
            self.dct(n - 1);
        }
        let mut i = 0;
        while i < n2 {
            let angle = 32 - turned(5, (n1 + i) as u32) as i32;
            self.push(Turn, n1 + i, n0 - 1 - i, angle);
            i += 1;
        }
        i = 0;
        while n >= 3 && i < 2 * n3 {
            self.adds(n1 + 2 * i, n1 + 1 + 2 * i, i);
            i += 1;
        }
        i = 0;
        while n == 5 && i < 4 {
            let (i0, j) = (i / 2, i % 2);
            let (a, b) = (n0 - n + 3 - n2 * j - 4 * i0, n1 + n - 4 + n2 * j + 4 * i0);
            self.push(TurnFlip, a, b, 28 - 16 * i0 + 56 * j);
            i += 1;
        }
        i = 0;
        while n == 5 && i < 8 {
            let (i0, j) = (i / 4, i % 4);
            self.adds(n1 + n3 * j + i0, n1 + n2 - 5 + n3 * j - i0, j);
            i += 1;
        }
        i = 0;
        while n >= 4 && i < 2 * (1 + (n == 5) as i32) {
            let (i0, j) = (i / 2, i % 2);
            let (a, b) = (n0 - n + 2 - i0 - n2 * j, n1 + n - 3 + i0 + n2 * j);
            self.push(TurnFlip, a, b, 24 + 48 * j);
            i += 1;
        }
        i = 0;
        while n >= 4 && i < 2 * (2 * n - 6) {
            let (i0, j) = (i / 2, i % 2);
            self.adds(n1 + n2 * j + i0, n1 + n2 - 1 + n2 * j - i0, j);
            i += 1;
        }
        i = 0;
        while n >= 3 && i < n3 {
            self.push(TurnFlip, n0 - n3 - 1 - i, n1 + n3 + i, 16);
            i += 1;
        }
        i = 0;
        while i < n1 {
            self.adds(i, n0 - 1 - i, 0);
            i += 1;
        }
    }
}

static DCT: [Steps; 4] = {
    let mut all = [const { Steps::new() }; 4];
    let mut n = 0;
    while n < 4 {
        all[n].dct(n as i32 + 2);
        n += 1;
    }
    all
};

/// §8.7.1.7 Inverse ADST8 process, between the two permutations.
static ADST8: Steps = {
    let mut all = Steps::new();
    let mut i = 0;
    while i < 4 {
        all.push(What::Far, 2 * i, 1 + 2 * i, 30 - 8 * i);
        i += 1;
    }
    i = 0;
    while i < 4 {
        all.push(What::Join, i, 4 + i, 0);
        i += 1;
    }
    i = 0;
    while i < 2 {
        all.push(What::Far, 4 + 3 * i, 5 + i, 24 - 16 * i);
        i += 1;
    }
    i = 0;
    while i < 2 {
        all.push(What::Join, 4 + i, 6 + i, 0);
        all.adds(i, 2 + i, 0);
        i += 1;
    }
    i = 0;
    while i < 2 {
        all.push(What::TurnFlip, 2 + 4 * i, 3 + 4 * i, 16);
        i += 1;
    }
    all
};

/// §8.7.1.8 Inverse ADST16 process, between the two permutations.
static ADST16: Steps = {
    let mut all = Steps::new();
    let mut i = 0;
    while i < 8 {
        all.push(What::Far, 2 * i, 1 + 2 * i, 31 - 4 * i);
        i += 1;
    }
    i = 0;
    while i < 8 {
        all.push(What::Join, i, 8 + i, 0);
        i += 1;
    }
    i = 0;
    while i < 4 {
        all.push(What::Far, 8 + 2 * i, 9 + 2 * i, 28 - 16 * i);
        i += 1;
    }
    i = 0;
    while i < 4 {
        all.push(What::Join, 8 + i, 12 + i, 0);
        all.adds(i, 4 + i, 0);
        i += 1;
    }
    i = 0;
    while i < 4 {
        let (i0, j) = (i / 2, i % 2);
        all.push(What::Far, 4 + 8 * i0 + 3 * j, 5 + 8 * i0 + j, 24 - 16 * j);
        i += 1;
    }
    i = 0;
    while i < 4 {
        let (i0, j) = (i / 2, i % 2);
        all.push(What::Join, 4 + 8 * j + i0, 6 + 8 * j + i0, 0);
        all.adds(8 * j + i0, 2 + 8 * j + i0, 0);
        i += 1;
    }
    i = 0;
    while i < 4 {
        let (i0, j) = (i / 2, i % 2);
        let angle = 48 + 64 * (i0 ^ j);
        all.push(What::Turn, 2 + 4 * j + 8 * i0, 3 + 4 * j + 8 * i0, angle);
        i += 1;
    }
    all
};

/// Round2( of, 14 ), of what a stranger's bytes may make larger than its 16 bits.
#[inline(always)]
fn round(of: i32) -> i16 {
    ((of + (1 << 13)) >> 14) as i16
}

/// x * cos - y * sin, and x * sin + y * cos.
#[inline(always)]
fn both(x: i16, y: i16, of: &Step) -> [i32; 2] {
    let (x, y) = (i32::from(x), i32::from(y));
    let (cos, sin) = (i32::from(of.cos), i32::from(of.sin));
    [x * cos - y * sin, x * sin + y * cos]
}

#[inline(always)]
fn does<const N: usize>(steps: &Steps, all: &mut [Lane; N]) {
    // The array S.
    let mut far = [[0i32; 8]; 16];
    for of in &steps.all[..steps.count] {
        let (a, b) = (usize::from(of.a) % N, usize::from(of.b) % N);
        let (x, y) = (all[a], all[b]);
        let (mut one, mut other) = ([0; 8], [0; 8]);
        match of.what {
            What::Turn => {
                for i in 0..8 {
                    let [x, y] = both(x[i], y[i], of);
                    (one[i], other[i]) = (round(x), round(y));
                }
            }
            What::TurnFlip => {
                for i in 0..8 {
                    let [x, y] = both(x[i], y[i], of);
                    (other[i], one[i]) = (round(x), round(y));
                }
            }
            What::Add => {
                for i in 0..8 {
                    one[i] = x[i].wrapping_add(y[i]);
                    other[i] = x[i].wrapping_sub(y[i]);
                }
            }
            What::Far => {
                let (mut one, mut other) = ([0; 8], [0; 8]);
                for i in 0..8 {
                    [other[i], one[i]] = both(x[i], y[i], of);
                }
                (far[a % 16], far[b % 16]) = (one, other);
                continue;
            }
            What::Join => {
                let (x, y) = (far[a % 16], far[b % 16]);
                for i in 0..8 {
                    one[i] = round(x[i] + y[i]);
                    other[i] = round(x[i] - y[i]);
                }
            }
        }
        (all[a], all[b]) = (one, other);
    }
}

/// §8.7.1.6 Inverse ADST4 process.
fn adst4<const N: usize>(all: &mut [Lane; N]) {
    const SINPI: [i32; 5] = [0, 5283, 9929, 13377, 15212];
    for i in 0..8 {
        let [a, b, c, d] = [0, 1, 2, 3].map(|at| i32::from(all[at][i]));
        let x0 = SINPI[1] * a + SINPI[4] * c + SINPI[2] * d;
        let x1 = SINPI[2] * a - SINPI[1] * c - SINPI[4] * d;
        let x2 = SINPI[3] * (a - c + d);
        let x3 = SINPI[3] * b;
        all[0][i] = round(x0 + x3);
        all[1][i] = round(x1 + x3);
        all[2][i] = round(x2);
        all[3][i] = round(x0 + x1 - x3);
    }
}

/// One transform of N numbers, of each lane.
fn transforms<const N: usize>(is_adst: bool, all: &mut [Lane; N]) {
    let (of, n) = (*all, N.ilog2() as usize);
    if !is_adst {
        for (i, to) in all.iter_mut().enumerate() {
            *to = of[turned(n as u32, i as u32) as usize];
        }
        return does(&DCT[n - 2], all);
    }
    if n == 2 {
        return adst4(all);
    }
    // §8.7.1.4 Inverse ADST input array permutation process.
    for i in 0..N / 2 {
        all[2 * i] = of[N - 1 - 2 * i];
        all[2 * i + 1] = of[2 * i];
    }
    does(if n == 3 { &ADST8 } else { &ADST16 }, all);
    // §8.7.1.5 Inverse ADST output array permutation process: its number of the bits a, b, c and d is taken from that of d^c, c^b, b^a and a. Behind
    // it some are the other way round.
    let of = *all;
    for (i, to) in all.iter_mut().enumerate() {
        *to = of[turned(n as u32, (i ^ i >> 1) as u32) as usize];
        let is_less = match n {
            3 => i % 2 == 1,
            _ => matches!(i, 1 | 3 | 13 | 15),
        };
        if is_less {
            *to = to.map(i16::wrapping_neg);
        }
    }
}

/// §8.7.1.10 Inverse Walsh-Hadamard transform process.
fn walsh([a, c, d, b]: [i16; 4], shift: u32) -> [i16; 4] {
    let [mut a, mut c, mut d, mut b] = [a, c, d, b].map(|of| i32::from(of) >> shift);
    a += c;
    d -= b;
    let e = (a - d) >> 1;
    b = e - b;
    c = e - c;
    a -= b;
    d += c;
    [a, b, c, d].map(|of| of as i16)
}

/// Adds to the samples of a row what comes to each.
#[inline(always)]
fn adds(row: &mut [u8; 8], of: &Lane, shift: u32) {
    for (to, of) in row.iter_mut().zip(of) {
        let of = (i32::from(*of) + (1 << shift >> 1)) >> shift;
        *to = (i32::from(*to) + of).clamp(0, 255) as u8;
    }
}

/// §8.6.2 Reconstruct process from its third step on, of a block without loss.
pub fn lossless(levels: &[u32], to: &mut [u8], stride: usize) {
    let mut all = [[0i16; 4]; 4];
    for of in levels {
        all[(of >> 18) as usize % 4][(of >> 16) as usize % 4] = *of as i16;
    }
    let all = all.map(|row| walsh(row, 2));
    for x in 0..4 {
        for (y, of) in walsh(all.map(|row| row[x]), 0).into_iter().enumerate() {
            let to = &mut to[y * stride + x];
            *to = (i32::from(*to) + i32::from(of)).clamp(0, 255) as u8;
        }
    }
}

/// The same of one of 4 << `size` rows and columns, by the kind of its transform. `levels`: each coefficient that is not 0, with its place in the high half.
pub fn rebuild(size: usize, kind: usize, levels: &[u32], to: &mut [u8], stride: usize) {
    if let ([one @ ..0x1_0000], 0) = (levels, kind) {
        return flat(size, *one as i16, to, stride);
    }
    match size {
        0 => whole::<4, 1>(kind, levels, to, stride),
        1 => whole::<8, 1>(kind, levels, to, stride),
        2 => whole::<16, 2>(kind, levels, to, stride),
        _ => whole::<32, 4>(kind, levels, to, stride),
    }
}

/// Of one that has only the first: all samples have the same added.
fn flat(size: usize, one: i16, to: &mut [u8], stride: usize) {
    let (side, shift) = (4 << size, (size as u32 + 4).min(6));
    let turns = |of: i16| round(i32::from(of) * i32::from(cos(16)));
    let of = [turns(turns(one)); 8];
    for row in to.chunks_mut(stride).take(side) {
        if size == 0 {
            four(row, &of, shift);
            continue;
        }
        for row in row[..side].as_chunks_mut().0 {
            adds(row, &of, shift);
        }
    }
}

/// One of N rows and columns, which are G times eight.
fn whole<const N: usize, const G: usize>(
    kind: usize,
    levels: &[u32],
    to: &mut [u8],
    stride: usize,
) {
    // Min( 6, n + 2 ).
    let shift = (N.ilog2() + 2).min(6);
    // By eight rows, those of each column together.
    let mut rows = [[[0i16; 8]; N]; G];
    let mut has = [false; G];
    for of in levels {
        let at = (*of >> 16) as usize;
        let (row, column) = (at / N, at % N);
        rows[row / 8 % G][column][row % 8] = *of as i16;
        has[row / 8 % G] = true;
    }
    for (rows, has) in rows.iter_mut().zip(has) {
        if has {
            transforms(matches!(kind, DCT_ADST | 3), rows);
        }
    }
    for left in (0..N).step_by(8) {
        let mut columns = [[0i16; 8]; N];
        for ((rows, to), has) in rows.iter().zip(columns.chunks_mut(8)).zip(has) {
            if has {
                for (x, from) in rows[left..].iter().take(8).enumerate() {
                    for (to, of) in to.iter_mut().zip(from) {
                        to[x] = *of;
                    }
                }
            }
        }
        transforms(matches!(kind, ADST_DCT | 3), &mut columns);
        for (row, of) in to.chunks_mut(stride).zip(&columns) {
            match row[left..].first_chunk_mut().filter(|_| N > 4) {
                Some(row) => adds(row, of, shift),
                None => four(row, of, shift),
            }
        }
    }
}

/// The row of a block of 4x4.
fn four(row: &mut [u8], of: &Lane, shift: u32) {
    let mut all = [0; 8];
    all[..4].copy_from_slice(&row[..4]);
    adds(&mut all, of, shift);
    row[..4].copy_from_slice(&all[..4]);
}
