//! RFC 9649 §2.7.1.2 "Alpha": the alpha channel beside a lossy picture.

use std::ops::Range;
use std::sync::Arc;
use std::task::{Poll, ready};

use super::lossless::Lossless;

pub struct Alpha {
    across: usize,
    /// How each value is foreseen: not at all, by the one to its left, the one above, or by three.
    filter: u8,
    from: From,
    pub values: Vec<u8>,
}

enum From {
    Plain(Arc<[u8]>, Range<usize>),
    Coded(Box<Lossless>),
}

impl Alpha {
    /// None where the channel is damaged.
    pub fn new(bytes: &Arc<[u8]>, of: Range<usize>, size: [u32; 2]) -> Option<Alpha> {
        let head = *bytes[of.clone()].first()?;
        let data = of.start + 1..of.end;
        let [across, down] = size.map(|side| side as usize);
        let from = match head & 3 {
            _ if head >> 6 != 0 || head >> 4 & 3 > 1 || data.is_empty() => return None,
            0 if data.len() < across * down => return None,
            0 => From::Plain(bytes.clone(), data),
            1 => From::Coded(Box::new(Lossless::new(bytes.clone(), data, size, false))),
            _ => return None,
        };
        Some(Alpha {
            across,
            filter: head >> 2 & 3,
            from,
            values: Vec::with_capacity(across * down),
        })
    }

    /// Goes on with it. Once it is done, how many of its `rows` rows there are.
    pub fn step(&mut self, work: &mut usize, rows: usize) -> Poll<usize> {
        let rows = match &mut self.from {
            From::Coded(of) => ready!(of.step(work)).unwrap_or(0),
            From::Plain(..) => rows,
        };
        while self.values.len() < rows * self.across {
            if *work == 0 {
                return Poll::Pending;
            }
            *work = work.saturating_sub(self.across);
            let at = self.values.len();
            for i in at..at + self.across {
                let own = match &self.from {
                    From::Plain(bytes, of) => bytes[of.start + i],
                    // The values stand in the green.
                    From::Coded(of) => (of.pixels[i] >> 8) as u8,
                };
                self.values.push(own.wrapping_add(self.foreseen(i)));
            }
        }
        Poll::Ready(rows)
    }

    fn foreseen(&self, at: usize) -> u8 {
        let (row, column) = (at / self.across, at % self.across);
        let (left, above) = (|| self.values[at - 1], || self.values[at - self.across]);
        match (self.filter, row, column) {
            (0, ..) | (_, 0, 0) => 0,
            (_, 0, _) => left(),
            (_, _, 0) | (2, ..) => above(),
            (1, ..) => left(),
            _ => {
                let corner = self.values[at - self.across - 1];
                (i32::from(left()) + i32::from(above()) - i32::from(corner)).clamp(0, 255) as u8
            }
        }
    }
}
