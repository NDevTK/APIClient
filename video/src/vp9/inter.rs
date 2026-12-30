//! §8.5.2 Inter prediction process, behind the choice of the vector.

use super::tables::FILTERS;
use crate::Frame;

/// A plane of a picture that another is made from. Beyond its edges are the samples at them.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub frame: &'a Frame,
    pub plane: usize,
    /// "lastX" and "lastY".
    pub last: [i32; 2],
}

/// Samples before those of the block that the filter reads, and all that it reads for one.
const BEFORE: usize = 3;
const TAPS: usize = 8;
/// The largest block with those beside it.
const WIDE: usize = 64 + TAPS;

// Less than 2^15 comes out for samples of eight signed bits, so that sums of 16 bits hold it.
const _: () = {
    let mut i = 0;
    while i < 4 * 16 {
        let (mut t, mut sum, mut all) = (0, 0, 0);
        while t < 8 {
            let of = FILTERS[i / 16][i % 16][t];
            (sum, all, t) = (sum + of.abs(), all + of, t + 1);
        }
        assert!(sum as i32 * 128 + 64 < 1 << 15 && all == 128);
        i += 1;
    }
};

/// Room for what is copied, which nobody reads before it is written.
pub struct Room {
    around: [u8; WIDE * WIDE],
    half: [u8; WIDE * 64],
}

impl Default for Room {
    fn default() -> Room {
        Room {
            around: [0; WIDE * WIDE],
            half: [0; WIDE * 64],
        }
    }
}

/// Rows of samples around a block, and where the first that a filter reads is.
struct Around<'a> {
    samples: &'a [u8],
    stride: usize,
    at: usize,
}

impl<'a> Around<'a> {
    /// What is around a block at these whole samples, which are copied where it goes over an edge or into another band.
    #[inline]
    fn of(
        source: Source<'a>,
        [x, y]: [i32; 2],
        [w, h]: [usize; 2],
        kept: &'a mut [u8; WIDE * WIDE],
    ) -> Around<'a> {
        let Source { frame, plane, last } = source;
        let (left, top) = (x - BEFORE as i32, y - BEFORE as i32);
        let [w, h] = [w, h].map(|of| of + TAPS - 1);
        let stride = frame.stride(plane);
        let is_beside = left >= 0 && left + w as i32 - 1 <= last[0];
        let is_in = is_beside && top >= 0 && top + h as i32 - 1 <= last[1];
        if is_in {
            let (samples, row) = frame.rows(plane, top as usize);
            if (row + h) * stride <= samples.len() {
                let at = row * stride + left as usize;
                return Around {
                    samples,
                    stride,
                    at,
                };
            }
        }
        let rows = kept.as_chunks_mut::<WIDE>().0.iter_mut().take(h);
        for (to, y) in rows.zip(top..) {
            let row = frame.row(plane, y.clamp(0, last[1]) as usize);
            let to = &mut to[..w];
            if is_beside {
                to.copy_from_slice(&row[left as usize..][..w]);
                continue;
            }
            let row = &row[..=last[0] as usize];
            // Those before the row, those of it, and those behind it.
            let before = left.saturating_neg().clamp(0, w as i32) as usize;
            let from = &row[left.clamp(0, row.len() as i32) as usize..];
            let (first, rest) = to.split_at_mut(before);
            first.fill(row[0]);
            let count = rest.len().min(from.len());
            let (own, behind) = rest.split_at_mut(count);
            own.copy_from_slice(&from[..count]);
            behind.fill(row[row.len() - 1]);
        }
        Around {
            samples: kept,
            stride: WIDE,
            at: 0,
        }
    }

    /// The samples of a row from so far beside the first on.
    #[inline(always)]
    fn row<const N: usize>(&self, y: usize, x: usize) -> &'a [u8; N] {
        let row = self.samples[self.at + y * self.stride + x..].first_chunk();
        row.expect("a row of what is around it")
    }
}

/// Each sample by those at eight places of these rows.
#[inline(always)]
fn sums<const W: usize>(rows: [&[u8; W]; TAPS], filter: &[i16; TAPS]) -> [u8; W] {
    let mut sum = [0i16; W];
    for (row, by) in rows.into_iter().zip(filter) {
        for (sum, of) in sum.iter_mut().zip(row) {
            *sum += (i16::from(*of) - 128) * by;
        }
    }
    let mut to = [0; W];
    for (to, sum) in to.iter_mut().zip(sum) {
        *to = (((sum + 64) >> 7) + 128).clamp(0, 255) as u8;
    }
    to
}

/// §8.5.2.4 Block inter prediction process, where both pictures have one size. `at`: in 16ths of a sample, the column first. `is_second`: the mean with what is there
/// comes out.
pub fn predict(
    source: Source<'_>,
    filter: u8,
    at: [i32; 2],
    size: [usize; 2],
    (to, stride): (&mut [u8], usize),
    is_second: bool,
    room: &mut Room,
) {
    let around = Around::of(source, at.map(|of| of >> 4), size, &mut room.around);
    let by = at.map(|of| &FILTERS[usize::from(filter)][(of & 15) as usize]);
    let is_whole = at.map(|of| of & 15 == 0);
    let does = match size[0] {
        4 => rows::<4>,
        8 => rows::<8>,
        16 => rows::<16>,
        32 => rows::<32>,
        _ => rows::<64>,
    };
    let half = &mut room.half;
    does(
        &around,
        by,
        is_whole,
        size[1],
        (to, stride),
        is_second,
        half,
    );
}

fn rows<const W: usize>(
    around: &Around<'_>,
    [across, along]: [&[i16; TAPS]; 2],
    [is_beside, is_below]: [bool; 2],
    height: usize,
    (to, stride): (&mut [u8], usize),
    is_second: bool,
    half: &mut [u8; WIDE * 64],
) {
    let row = |y: usize| -> [u8; W] {
        match is_beside {
            true => *around.row(y, BEFORE),
            false => sums(std::array::from_fn(|t| around.row(y, t)), across),
        }
    };
    let mut puts = |y: usize, row: [u8; W]| {
        let to = to[y * stride..].first_chunk_mut::<W>();
        let to = to.expect("a row of the block");
        if is_second {
            for (to, of) in to.iter_mut().zip(row) {
                *to = ((u16::from(*to) + u16::from(of) + 1) >> 1) as u8;
            }
        } else {
            *to = row;
        }
    };
    if is_below {
        (0..height).for_each(|y| puts(y, row(y + BEFORE)));
    } else if is_beside {
        for y in 0..height {
            let rows = std::array::from_fn(|t| around.row(y + t, BEFORE));
            puts(y, sums(rows, along));
        }
    } else {
        let half = half.as_chunks_mut::<W>().0;
        for (y, to) in half.iter_mut().enumerate().take(height + TAPS - 1) {
            *to = row(y);
        }
        for y in 0..height {
            let rows: &[[u8; W]; TAPS] = half[y..].first_chunk().expect("eight rows");
            puts(y, sums(rows.each_ref(), along));
        }
    }
}

/// The same from a picture of another size, whose samples lie `step` 16ths beside each other.
pub fn scaled(
    source: Source<'_>,
    filter: u8,
    [x, y]: [i32; 2],
    step: [i32; 2],
    [w, h]: [usize; 2],
    (to, stride): (&mut [u8], usize),
    is_second: bool,
) {
    let Source { frame, plane, last } = source;
    let filters = &FILTERS[usize::from(filter)];
    let sum = |at: i32, of: &dyn Fn(i32) -> u8| {
        let filter = &filters[(at & 15) as usize];
        let all = (0..).zip(filter);
        let sum: i32 = all.map(|(t, by)| i32::from(*by) * i32::from(of(t))).sum();
        ((sum + 64) >> 7).clamp(0, 255) as u8
    };
    let rows = (((h as i32 - 1) * step[1] + 15) >> 4) + TAPS as i32;
    let first = (y >> 4) - BEFORE as i32;
    let half: Vec<[u8; 64]> = (first..first + rows)
        .map(|y| {
            let row = frame.row(plane, y.clamp(0, last[1]) as usize);
            let mut to = [0; 64];
            for (c, to) in (0..).zip(&mut to[..w]) {
                let at = x + step[0] * c;
                let first = (at >> 4) - BEFORE as i32;
                *to = sum(at, &|t| row[(first + t).clamp(0, last[0]) as usize]);
            }
            to
        })
        .collect();
    for (r, to) in (0..).zip(to.chunks_mut(stride).take(h)) {
        let at = (y & 15) + step[1] * r;
        for (c, to) in to[..w].iter_mut().enumerate() {
            let own = sum(at, &|t| half[((at >> 4) + t) as usize][c]);
            *to = match is_second {
                true => ((u16::from(*to) + u16::from(own) + 1) >> 1) as u8,
                false => own,
            };
        }
    }
}
