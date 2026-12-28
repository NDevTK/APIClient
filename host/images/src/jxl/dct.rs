//! From coefficients to samples (ISO/IEC 18181-1 "Natural ordering of the DCT coefficients", "Coefficients to samples"): the kinds of blocks, and the
//! inverse transform of each.
//!
//! A block that is no wider than high has its coefficients with a row for each frequency across, and any other with a row for each one down.

use super::Fault;
use super::header::BLOCK;
use std::f32::consts::SQRT_2;
use std::sync::OnceLock;

/// The samples and the coefficients of a block of eight by eight.
pub const AREA: usize = BLOCK * BLOCK;

/// The side of the largest one.
const LARGEST: usize = 256;

/// "DctSelect".
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Cosines,
    Hornuss,
    TwoByTwo,
    FourByFour,
    /// Two parts, one above the other.
    FourByEight,
    /// Two parts, side by side.
    EightByFour,
    /// Of a corner, the number of which says whether it is at the right and whether it is at the bottom.
    Corner(u8),
}

/// How a block is coded.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub kind: Kind,
    /// How many blocks of eight by eight it is across and down.
    pub across: usize,
    pub down: usize,
    /// Which order its coefficients have, and which weights.
    pub order: usize,
    pub table: usize,
}

const fn cosines(across: usize, down: usize, order: usize, table: usize) -> Shape {
    let kind = Kind::Cosines;
    Shape {
        kind,
        across,
        down,
        order,
        table,
    }
}

const fn small(kind: Kind, table: usize) -> Shape {
    Shape {
        kind,
        across: 1,
        down: 1,
        order: 1,
        table,
    }
}

/// By the number that stands for each.
const SHAPES: [Shape; 27] = [
    cosines(1, 1, 0, 0),
    small(Kind::Hornuss, 1),
    small(Kind::TwoByTwo, 2),
    small(Kind::FourByFour, 3),
    cosines(2, 2, 2, 4),
    cosines(4, 4, 3, 5),
    cosines(1, 2, 4, 6),
    cosines(2, 1, 4, 6),
    cosines(1, 4, 5, 7),
    cosines(4, 1, 5, 7),
    cosines(2, 4, 6, 8),
    cosines(4, 2, 6, 8),
    small(Kind::FourByEight, 9),
    small(Kind::EightByFour, 9),
    small(Kind::Corner(0), 10),
    small(Kind::Corner(1), 10),
    small(Kind::Corner(2), 10),
    small(Kind::Corner(3), 10),
    cosines(8, 8, 7, 11),
    cosines(4, 8, 8, 12),
    cosines(8, 4, 8, 12),
    cosines(16, 16, 9, 13),
    cosines(8, 16, 10, 14),
    cosines(16, 8, 10, 14),
    cosines(32, 32, 11, 15),
    cosines(16, 32, 12, 16),
    cosines(32, 16, 12, 16),
];

impl Shape {
    pub fn of(number: i32) -> Result<Shape, Fault> {
        let shape = usize::try_from(number).ok().and_then(|i| SHAPES.get(i));
        shape.copied().ok_or(Fault::Broken("a kind of block"))
    }

    pub fn blocks(&self) -> usize {
        self.across * self.down
    }
}

/// For a transform of so many samples, a power of two, by how much each of the odd half's is multiplied.
fn weights(len: usize) -> &'static [f32] {
    static ALL: OnceLock<Vec<Vec<f32>>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let of = |log: u32| {
            let len = 1usize << log;
            let angle = |i: usize| (i as f64 + 0.5) * std::f64::consts::PI / len as f64;
            (0..len / 2)
                .map(|i| (0.5 / math::cos(angle(i))) as f32)
                .collect()
        };
        (0..=LARGEST.ilog2()).map(of).collect()
    });
    &all[len.ilog2() as usize]
}

type Lanes = [f32; BLOCK];

/// Eight inverse transforms of up to 256 numbers beside each other. `scratch` is as long. It reaches itself once for each power of two.
fn inverse(of: &mut [Lanes], scratch: &mut [Lanes]) {
    let len = of.len();
    if len == 1 {
        return;
    }
    let half = len / 2;
    let (even, odd) = scratch[..len].split_at_mut(half);
    for (i, two) in of.as_chunks::<2>().0.iter().enumerate() {
        (even[i], odd[i]) = (two[0], two[1]);
    }
    if len > 2 {
        for i in (1..half).rev() {
            let before = odd[i - 1];
            for (part, before) in odd[i].iter_mut().zip(before) {
                *part += before;
            }
        }
        odd[0].iter_mut().for_each(|part| *part *= SQRT_2);
        inverse(even, &mut of[..half]);
        inverse(odd, &mut of[..half]);
        for (i, by) in weights(len).iter().enumerate() {
            for lane in 0..BLOCK {
                let (a, b) = (even[i][lane], odd[i][lane] * by);
                of[i][lane] = a + b;
                of[len - 1 - i][lane] = a - b;
            }
        }
        return;
    }
    for lane in 0..BLOCK {
        let (a, b) = (even[0][lane], odd[0][lane]);
        (of[0][lane], of[1][lane]) = (a + b, a - b);
    }
}

/// The lowest frequencies of a block of eight times as many samples, from the averages of its parts.
fn forward(of: &mut [f32], scratch: &mut [f32]) {
    let len = of.len();
    if len == 1 {
        return;
    }
    let half = len / 2;
    let (even, odd) = scratch[..len].split_at_mut(half);
    for i in 0..half {
        let (a, b) = (of[i], of[len - 1 - i]);
        even[i] = a + b;
        odd[i] = (a - b) * if len > 2 { weights(len)[i] } else { 1.0 };
    }
    if len > 2 {
        forward(even, &mut of[..half]);
        forward(odd, &mut of[..half]);
        odd[0] *= SQRT_2;
        for i in 0..half - 1 {
            odd[i] += odd[i + 1];
        }
    }
    for i in 0..half {
        (of[2 * i], of[2 * i + 1]) = (even[i], odd[i]);
    }
}

/// What the lowest frequencies of so many averages are multiplied by.
fn scales(len: usize) -> &'static [f32] {
    static ALL: OnceLock<Vec<Vec<f32>>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let of = |log: u32| {
            let len = 1usize << log;
            let cos =
                |k: usize, by: f64| math::cos(k as f64 * std::f64::consts::PI / (by * len as f64));
            let scale = |k: usize| 1.0 / (len as f64 * cos(k, 16.0) * cos(k, 8.0) * cos(k, 4.0));
            (0..len).map(|k| scale(k) as f32).collect()
        };
        (0..=5).map(of).collect()
    });
    &all[len.ilog2() as usize]
}

/// What the transforms need beside a block.
pub struct Scratch {
    lanes: Vec<Lanes>,
    more: Vec<Lanes>,
    turned: Vec<f32>,
    low: Vec<f32>,
}

impl Scratch {
    pub fn new() -> Scratch {
        Scratch {
            lanes: vec![[0.0; BLOCK]; LARGEST],
            more: vec![[0.0; BLOCK]; LARGEST],
            turned: Vec::new(),
            low: vec![0.0; 2 * LARGEST],
        }
    }

    /// Transforms columns: `data` has `len` rows of `width` numbers.
    fn columns(&mut self, data: &mut [f32], len: usize, width: usize) {
        for first in (0..width).step_by(BLOCK) {
            let count = BLOCK.min(width - first);
            for (lanes, row) in self.lanes.iter_mut().zip(data.chunks(width)) {
                lanes[..count].copy_from_slice(&row[first..first + count]);
            }
            inverse(&mut self.lanes[..len], &mut self.more[..len]);
            for (lanes, row) in self.lanes.iter().zip(data.chunks_mut(width)) {
                row[first..first + count].copy_from_slice(&lanes[..count]);
            }
        }
    }

    /// The samples of a block of `width` by `height` from its coefficients.
    fn inverse(&mut self, of: &mut [f32], width: usize, height: usize) {
        let mut turned = std::mem::take(&mut self.turned);
        turned.resize(width * height, 0.0);
        if width > height {
            turn(of, width, &mut turned, height);
            of.copy_from_slice(&turned);
        }
        self.columns(of, width, height);
        turn(of, height, &mut turned, width);
        self.columns(&mut turned, height, width);
        of.copy_from_slice(&turned);
        self.turned = turned;
    }

    /// Puts the lowest frequencies among a block's coefficients: `low` has a row for each of its rows of blocks.
    fn lowest(&mut self, of: &mut [f32], low: &mut [f32], across: usize, down: usize) {
        let row = across.max(down) * BLOCK;
        let is_wide = across > down;
        let (part, more) = self.low.split_at_mut(LARGEST);
        for low in low.chunks_mut(across) {
            forward(low, more);
        }
        for x in 0..across {
            for y in 0..down {
                part[y] = low[y * across + x];
            }
            forward(&mut part[..down], more);
            for y in 0..down {
                let value = part[y] * scales(down)[y] * scales(across)[x];
                of[if is_wide { y * row + x } else { x * row + y }] = value;
            }
        }
    }

    /// Makes of a block's coefficients its samples. `low`: the averages of its blocks.
    pub fn samples(&mut self, shape: &Shape, of: &mut [f32], low: &mut [f32]) {
        if shape.kind == Kind::Cosines {
            if shape.blocks() == 1 {
                of[0] = low[0];
            } else {
                self.lowest(of, low, shape.across, shape.down);
            }
            self.inverse(of, shape.across * BLOCK, shape.down * BLOCK);
            return;
        }
        of[0] = low[0];
        let block: &mut [f32; AREA] = of.first_chunk_mut().expect("a block");
        let from = *block;
        match shape.kind {
            Kind::Cosines => unreachable!("answered above"),
            Kind::Hornuss => hornuss(&from, block),
            Kind::TwoByTwo => {
                let mut more = from;
                pairs(1, &from, block);
                pairs(2, block, &mut more);
                pairs(4, &more, block);
            }
            Kind::FourByFour => {
                for (i, average) in averages(&from).into_iter().enumerate() {
                    let (x, y) = (i % 2, i / 2);
                    let mut part = [0.0; 16];
                    for (k, of) in part.iter_mut().enumerate() {
                        *of = from[(y + k / 4 * 2) * 8 + x + k % 4 * 2];
                    }
                    part[0] = average;
                    self.inverse(&mut part, 4, 4);
                    put(block, &part, 4, [x * 4, y * 4]);
                }
            }
            Kind::FourByEight | Kind::EightByFour => {
                let is_beside = shape.kind == Kind::EightByFour;
                let averages = [from[0] + from[8], from[0] - from[8]];
                for (i, average) in averages.into_iter().enumerate() {
                    let mut part = [0.0; 32];
                    for (y, row) in part.as_chunks_mut::<8>().0.iter_mut().enumerate() {
                        row.copy_from_slice(&from[(i + y * 2) * 8..][..8]);
                    }
                    part[0] = average;
                    match is_beside {
                        true => {
                            self.inverse(&mut part, 4, 8);
                            put(block, &part, 4, [i * 4, 0]);
                        }
                        false => {
                            self.inverse(&mut part, 8, 4);
                            put(block, &part, 8, [0, i * 4]);
                        }
                    }
                }
            }
            Kind::Corner(which) => self.corner(which, &from, block),
        }
    }

    /// "AFV": a corner of a block in cosines of its own, the four by four beside it, and the half that is left.
    fn corner(&mut self, which: u8, from: &[f32; AREA], to: &mut [f32; AREA]) {
        let [right, bottom] = [usize::from(which % 2), usize::from(which / 2)];
        let (a, b, c) = (from[0], from[1], from[8]);
        let mut part = [0.0; 16];
        for (k, of) in part.iter_mut().enumerate() {
            *of = from[k / 4 * 16 + k % 4 * 2];
        }
        part[0] = (a + c + b) * 4.0;
        let mut own = [0.0f32; 16];
        for (i, of) in own.iter_mut().enumerate() {
            // It is seen from its corner.
            let x = if right == 1 { 3 - i % 4 } else { i % 4 };
            let y = if bottom == 1 { 3 - i / 4 } else { i / 4 };
            for (part, basis) in part.iter().zip(super::kernels::CORNER.as_chunks::<16>().0) {
                *of += part * basis[y * 4 + x];
            }
        }
        put(to, &own, 4, [right * 4, bottom * 4]);
        for (k, of) in part.iter_mut().enumerate() {
            *of = from[k / 4 * 16 + k % 4 * 2 + 1];
        }
        part[0] = a + c - b;
        self.inverse(&mut part, 4, 4);
        put(to, &part, 4, [4 - right * 4, bottom * 4]);
        let mut half = [0.0; 32];
        for (y, row) in half.as_chunks_mut::<8>().0.iter_mut().enumerate() {
            row.copy_from_slice(&from[(1 + y * 2) * 8..][..8]);
        }
        half[0] = a - c;
        self.inverse(&mut half, 8, 4);
        put(to, &half, 8, [0, 4 - bottom * 4]);
    }
}

/// Rows become columns.
fn turn(of: &[f32], width: usize, to: &mut [f32], height: usize) {
    for (y, row) in of.chunks(width).enumerate() {
        for (x, value) in row.iter().enumerate() {
            to[x * height + y] = *value;
        }
    }
}

fn put(block: &mut [f32; AREA], part: &[f32], width: usize, [x, y]: [usize; 2]) {
    for (row, part) in block[y * 8..].chunks_mut(8).zip(part.chunks(width)) {
        row[x..x + width].copy_from_slice(part);
    }
}

/// Of the four quarters of a block.
fn averages(of: &[f32; AREA]) -> [f32; 4] {
    let (a, b, c, d) = (of[0], of[1], of[8], of[9]);
    [a + b + c + d, a + b - c - d, a - b + c - d, a - b - c + d]
}

/// "IDENTITY": each quarter's samples are what they differ by from one of them.
fn hornuss(from: &[f32; AREA], to: &mut [f32; AREA]) {
    for (i, average) in averages(from).into_iter().enumerate() {
        let (x, y) = (i % 2, i / 2);
        let off = |k: usize| from[(y + k / 4 * 2) * 8 + x + k % 4 * 2];
        let middle = average - (1..16).map(off).sum::<f32>() * (1.0 / 16.0);
        let mut part = [0.0; 16];
        for (k, of) in part.iter_mut().enumerate() {
            *of = off(k) + middle;
        }
        part[0] = off(5) + middle;
        part[5] = middle;
        put(to, &part, 4, [x * 4, y * 4]);
    }
}

/// Of `count` by `count` numbers and three times as many beside and below them, four times as many.
fn pairs(count: usize, from: &[f32; AREA], to: &mut [f32; AREA]) {
    for y in 0..count {
        for x in 0..count {
            let at = y * 8 + x;
            let (a, b) = (from[at], from[at + count]);
            let (c, d) = (from[at + count * 8], from[at + count * 9]);
            let all = [a + b + c + d, a + b - c - d, a - b + c - d, a - b - c + d];
            let at = y * 16 + x * 2;
            [to[at], to[at + 1], to[at + 8], to[at + 9]] = all;
        }
    }
}

/// "Natural ordering of the DCT coefficients", for each of the orders: where in a block the first coefficients are.
pub fn natural(order: usize) -> &'static [u32] {
    static ALL: OnceLock<Vec<Vec<u32>>> = OnceLock::new();
    &ALL.get_or_init(|| (0..ORDERS).map(in_zigzag).collect())[order]
}

pub const ORDERS: usize = 13;

/// How many blocks of eight by eight have an order: along their longer side, and along the other.
pub fn sides(order: usize) -> (usize, usize) {
    let shape = SHAPES.iter().find(|of| of.order == order);
    let shape = shape.expect("each order is of a kind of block");
    (shape.across.max(shape.down), shape.across.min(shape.down))
}

fn in_zigzag(order: usize) -> Vec<u32> {
    let (long, short) = sides(order);
    let (row, times) = (long * BLOCK, long / short);
    let mut all = vec![0; long * short * AREA];
    let mut next = long * short;
    // Along the diagonals of a square, of which every row but one of `times` is left out.
    let diagonals = (0..row)
        .map(|i| (i, 0..=i))
        .chain((row..2 * row - 1).map(|i| (i, i + 1 - row..=row - 1)));
    for (i, along) in diagonals {
        for j in along {
            let (x, y) = match i % 2 {
                0 => (j, i - j),
                _ => (i - j, j),
            };
            if y % times != 0 {
                continue;
            }
            let y = y / times;
            let place = match x < long && y < short {
                true => y * long + x,
                false => {
                    next += 1;
                    next - 1
                }
            };
            all[place] = (y * row + x) as u32;
        }
    }
    all
}
