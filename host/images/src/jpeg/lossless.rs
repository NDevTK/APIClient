//! §H.1.2 "Lossless encoding procedures", undone: a scan's differences made samples, as jdlossls.c does.

use super::frame::Plane;
use super::markers::Scan;

/// The last row of MCUs' differences and samples of one component.
struct Kept {
    wide: usize,
    down: usize,
    differences: Vec<i32>,
    samples: Vec<i32>,
    /// The next row goes by no row above it.
    first: bool,
    bytes: Vec<u8>,
}

#[derive(Default)]
pub struct Rows {
    of: Vec<Kept>,
    predictor: u8,
    /// What the first sample is told apart from.
    start: i32,
    low: u8,
}

impl Rows {
    pub fn new(scan: &Scan, planes: &[Plane], precision: u8) -> Rows {
        let of = scan.coded.iter().map(|c| {
            let p = &planes[c.component];
            Kept {
                wide: p.stride,
                down: p.v,
                differences: vec![0; p.stride * p.v],
                samples: vec![0; p.stride * p.v],
                first: true,
                bytes: vec![0; p.stride],
            }
        });
        Rows {
            of: of.collect(),
            predictor: scan.first,
            start: 1 << (precision - scan.low - 1),
            low: scan.low,
        }
    }

    pub fn restart(&mut self) {
        self.of.iter_mut().for_each(|r| r.first = true);
    }

    pub fn set(&mut self, i: usize, row: usize, column: usize, difference: i32) {
        let r = &mut self.of[i];
        r.differences[row * r.wide + column] = difference;
    }

    /// The data of a row of MCUs is gone: `row` of the one component of a scan, or all of each.
    pub fn clear(&mut self, row: usize, alone: bool) {
        for r in &mut self.of {
            let rows = if alone {
                row * r.wide..(row + 1) * r.wide
            } else {
                0..r.differences.len()
            };
            r.differences[rows].fill(0);
        }
    }

    /// The samples of a row, which are asked for in order.
    pub fn row(&mut self, i: usize, row: usize) -> &[u8] {
        let (predictor, start, low) = (self.predictor, self.start, self.low);
        let r = &mut self.of[i];
        let above = (if row == 0 { r.down - 1 } else { row - 1 }) * r.wide;
        let at = row * r.wide;
        let first = std::mem::take(&mut r.first);
        let predictor = if first { 1 } else { predictor };
        let (mut a, mut c) = (0, 0);
        for x in 0..r.wide {
            let b = r.samples[above + x];
            let predicted = match (x, predictor) {
                (0, _) if first => start,
                (0, _) => b,
                (_, 1) => a,
                (_, 2) => b,
                (_, 3) => c,
                (_, 4) => a + b - c,
                (_, 5) => a + ((b - c) >> 1),
                (_, 6) => b + ((a - c) >> 1),
                _ => (a + b) >> 1,
            };
            a = (r.differences[at + x] + predicted) & 0xffff;
            c = b;
            r.samples[at + x] = a;
            r.bytes[x] = (a << low) as u8;
        }
        &r.bytes
    }
}
