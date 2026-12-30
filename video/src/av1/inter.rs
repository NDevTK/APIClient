//! What a block is like in another frame (AV1 §7.11.3 "Inter prediction process"): where its vector leads, by eight samples in each direction, and how two such are mixed.

use super::warp::{self, Shear};
use crate::{Frame, Sample};

/// A plane of a frame that another is made from. Beyond its edges are the samples at them.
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
const WIDE: usize = 128 + TAPS;

/// Room for what is copied, and for what is between the two directions, which nobody reads before it is written.
pub struct Room<S> {
    around: [S; WIDE * WIDE],
    half: [i16; WIDE * 128],
}

impl<S: Sample> Room<S> {
    pub fn new() -> Box<Room<S>> {
        Box::new(Room {
            around: [S::default(); WIDE * WIDE],
            half: [0; WIDE * 128],
        })
    }
}

/// How far what comes of a filter is brought down: InterRound0 and InterRound1, of a block that is made from one frame or for a mean of two.
#[derive(Clone, Copy)]
pub struct Rounds {
    first: u32,
    second: u32,
}

impl Rounds {
    pub fn new(depth: u8, is_pair: bool) -> Rounds {
        let first = if depth == 12 { 5 } else { 3 };
        let second = if is_pair { 7 } else { 14 - first };
        Rounds { first, second }
    }

    /// InterPostRound, of two.
    pub fn rest(depth: u8) -> u32 {
        if depth == 12 { 2 } else { 4 }
    }
}

/// Rows of samples around a block, and where the first that a filter reads is.
struct Around<'a, S> {
    samples: &'a [S],
    stride: usize,
    at: usize,
}

impl<'a, S: Sample> Around<'a, S> {
    /// What is around a block at these whole samples, which are copied where it goes over an edge or into another band.
    #[inline]
    fn of(
        source: Source<'a>,
        [x, y]: [i32; 2],
        [w, h]: [usize; 2],
        kept: &'a mut [S; WIDE * WIDE],
    ) -> Around<'a, S> {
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
    fn row<const N: usize>(&self, y: usize, x: usize) -> &'a [S; N] {
        let row = self.samples[self.at + y * self.stride + x..].first_chunk();
        row.expect("a row of what is around it")
    }
}

/// Where a prediction is put.
pub enum To<'a, S> {
    /// Into a plane, whose rows are so long.
    Samples(&'a mut [S], usize),
    /// In rows as wide as the block, before it is mixed with another.
    Half(&'a mut [i16]),
}

/// Each sample by those at eight places of these rows, brought down by so many bits.
#[inline(always)]
fn sums<S: Sample, const W: usize>(rows: [&[S; W]; TAPS], by: &[i8; TAPS], down: u32) -> [i16; W] {
    let mut to = [0i16; W];
    if size_of::<S>() == 1 {
        // The halves of the taps are 120 together at most, so that sums of 16 bits hold those of bytes.
        let mut sum = [0i16; W];
        for (row, by) in rows.into_iter().zip(by) {
            for (sum, of) in sum.iter_mut().zip(row) {
                *sum += of.get() as i16 * i16::from(*by);
            }
        }
        let half = (1 << down) >> 1;
        for (to, sum) in to.iter_mut().zip(sum) {
            // It is 30600 at most, and that is so much below the most that the half of a step fits yet.
            *to = (sum + half) >> down;
        }
        return to;
    }
    let mut sum = [0i32; W];
    for (row, by) in rows.into_iter().zip(by) {
        for (sum, of) in sum.iter_mut().zip(row) {
            *sum += of.get() * i32::from(*by);
        }
    }
    let half = (1 << down) >> 1;
    for (to, sum) in to.iter_mut().zip(sum) {
        *to = ((sum + half) >> down) as i16;
    }
    to
}

/// The same of what the first direction left.
#[inline(always)]
fn second<const W: usize>(rows: &[[i16; W]; TAPS], by: &[i8; TAPS], down: u32) -> [i16; W] {
    let mut sum = [(1i32 << down) >> 1; W];
    for (row, by) in rows.iter().zip(by) {
        for (sum, of) in sum.iter_mut().zip(row) {
            *sum += i32::from(*of) * i32::from(*by);
        }
    }
    let mut to = [0i16; W];
    for (to, sum) in to.iter_mut().zip(sum) {
        *to = (sum >> down) as i16;
    }
    to
}

/// interpFilter, of a side of a block: those of up to four samples have filters of four.
fn kind(filter: u8, side: usize) -> usize {
    match (side, filter) {
        (..=4, 0 | 2) => 4,
        (..=4, 1) => 5,
        _ => usize::from(filter),
    }
}

/// The block inter prediction process of §7.11.3.4, where both frames have one size. `at`: in 16ths of a sample, the column first. `filters`: that of the columns, and
/// that of the rows.
pub fn predict<S: Sample>(
    source: Source<'_>,
    filters: [u8; 2],
    at: [i32; 2],
    size: [usize; 2],
    rounds: Rounds,
    to: To<'_, S>,
    room: &mut Room<S>,
) {
    let around = Around::of(source, at.map(|of| of >> 4), size, &mut room.around);
    let filter = |way: usize| {
        let place = (at[way] & 15) as usize;
        let filter = &FILTERS[kind(filters[1 - way], size[way])][place];
        (place != 0).then_some(filter)
    };
    let by = [filter(0), filter(1)];
    let does = match size[0] {
        2 => rows::<S, 2>,
        4 => rows::<S, 4>,
        8 => rows::<S, 8>,
        16 => rows::<S, 16>,
        32 => rows::<S, 32>,
        64 => rows::<S, 64>,
        _ => rows::<S, 128>,
    };
    let most = (1 << source.frame.depth) - 1;
    does(&around, by, size[1], (rounds, most), to, &mut room.half);
}

fn rows<S: Sample, const W: usize>(
    around: &Around<'_, S>,
    [across, along]: [Option<&[i8; TAPS]>; 2],
    height: usize,
    (rounds, most): (Rounds, i32),
    to: To<'_, S>,
    half: &mut [i16; WIDE * 128],
) {
    let whole = 7 - rounds.first;
    // What is behind the first direction, brought down as far as the end is, where there is no second one.
    let rest = rounds.second - 7;
    let step = (1i16 << rest) >> 1;
    match (across, along) {
        (None, None) => {
            if let To::Samples(to, stride) = to {
                for (y, to) in to.chunks_mut(stride).take(height).enumerate() {
                    to[..W].copy_from_slice(around.row::<W>(y + BEFORE, BEFORE));
                }
                return;
            }
            puts::<S, W>(height, most, to, |y| {
                around
                    .row::<W>(y + BEFORE, BEFORE)
                    .map(|of| (of.get() as i16) << whole)
            });
        }
        (Some(by), None) => puts::<S, W>(height, most, to, |y| {
            let rows = std::array::from_fn(|t| around.row::<W>(y + BEFORE, t));
            let mut row = sums(rows, by, rounds.first - 1);
            row.iter_mut().for_each(|of| *of = (*of + step) >> rest);
            row
        }),
        (None, Some(by)) => puts::<S, W>(height, most, to, |y| {
            let rows = std::array::from_fn(|t| around.row::<W>(y + t, BEFORE));
            sums(rows, by, rounds.second - 1 - whole)
        }),
        (Some(across), Some(along)) => {
            let half = half.as_chunks_mut::<W>().0;
            for (y, to) in half.iter_mut().enumerate().take(height + TAPS - 1) {
                let rows = std::array::from_fn(|t| around.row::<W>(y, t));
                *to = sums(rows, across, rounds.first - 1);
            }
            puts::<S, W>(height, most, to, |y| {
                let rows = half[y..].first_chunk().expect("eight rows");
                second(rows, along, rounds.second - 1)
            });
        }
    }
}

#[inline(always)]
fn puts<S: Sample, const W: usize>(
    height: usize,
    most: i32,
    to: To<'_, S>,
    row: impl Fn(usize) -> [i16; W],
) {
    match to {
        To::Samples(to, stride) => {
            for (y, to) in to.chunks_mut(stride).take(height).enumerate() {
                let to = to.first_chunk_mut::<W>().expect("a row of the block");
                for (to, of) in to.iter_mut().zip(row(y)) {
                    *to = S::of(i32::from(of).clamp(0, most));
                }
            }
        }
        To::Half(to) => {
            for (y, to) in to
                .as_chunks_mut::<W>()
                .0
                .iter_mut()
                .take(height)
                .enumerate()
            {
                *to = row(y);
            }
        }
    }
}

/// One sample behind the filters, of the sums that both of them make.
fn put<S: Sample>(to: &mut To<'_, S>, width: usize, [x, y]: [usize; 2], value: i32, most: i32) {
    match to {
        To::Samples(to, stride) => to[y * *stride + x] = S::of(value.clamp(0, most)),
        To::Half(to) => to[y * width + x] = value as i16,
    }
}

/// The same from a frame of another size: `at` is in 1024ths of a sample there, and `step` leads from one sample to the next.
pub fn scaled<S: Sample>(
    source: Source<'_>,
    filters: [u8; 2],
    [x, y]: [i32; 2],
    step: [i32; 2],
    [w, h]: [usize; 2],
    rounds: Rounds,
    mut to: To<'_, S>,
) {
    let Source { frame, plane, last } = source;
    let most = (1 << frame.depth) - 1;
    let [across, along] = [kind(filters[1], w), kind(filters[0], h)].map(|kind| &FILTERS[kind]);
    // The numbers of the filters are halves of what the standard has.
    let round = |all: i32, down: u32| (all + ((1 << (down - 1)) >> 1)) >> (down - 1);
    let rows = (((h as i32 - 1) * step[1] + 1023) >> 10) + TAPS as i32;
    let first = (y >> 10) - BEFORE as i32;
    let half: Vec<[i32; 128]> = (first..first + rows)
        .map(|y| {
            let row: &[S] = frame.row(plane, y.clamp(0, last[1]) as usize);
            let mut to = [0; 128];
            for (c, to) in (0..).zip(&mut to[..w]) {
                let at = x + step[0] * c;
                let first = (at >> 10) - BEFORE as i32;
                let by = &across[(at >> 6 & 15) as usize];
                let of = |t: i32| row[(first + t).clamp(0, last[0]) as usize].get();
                let all = (0..).zip(by).map(|(t, by)| i32::from(*by) * of(t));
                *to = round(all.sum(), rounds.first);
            }
            to
        })
        .collect();
    for r in 0..h {
        let at = (y & 1023) + step[1] * r as i32;
        let by = &along[(at >> 6 & 15) as usize];
        let mut all = [0; 128];
        for (row, by) in half[(at >> 10) as usize..].iter().zip(by) {
            for (to, of) in all[..w].iter_mut().zip(row) {
                *to += i32::from(*by) * of;
            }
        }
        for (c, all) in all[..w].iter().enumerate() {
            put(&mut to, w, [c, r], round(*all, rounds.second), most);
        }
    }
}

/// The block warp process of §7.11.3.5, over all parts of eight by eight samples of a block at `at`. `halves`: how often the plane's sides are halved.
pub fn warped<S: Sample>(
    source: Source<'_>,
    (by, shear): (&[i32; 6], Shear),
    halves: [usize; 2],
    at: [usize; 2],
    [w, h]: [usize; 2],
    rounds: Rounds,
    mut to: To<'_, S>,
) {
    let Source { frame, plane, last } = source;
    let most = (1 << frame.depth) - 1;
    let by = by.map(i64::from);
    let filter = |at: i32| &warp::FILTERS[(((at + 512) >> 10) + 64) as usize];
    let round = |sum: i32, down: u32| (sum + ((1 << down) >> 1)) >> down;
    for top in (0..h).step_by(8) {
        for left in (0..w).step_by(8) {
            let [x, y] = place(&by, halves, [at[0] + left, at[1] + top]);
            let parts = |of: i64| ((of >> 16) as i32, (of & 0xFFFF) as i32);
            let ((x, part_x), (y, part_y)) = (parts(x), parts(y));
            let mut half = [[0i32; 8]; 15];
            for (i, half) in (-7..).zip(&mut half) {
                let row: &[S] = frame.row(plane, (y + i).clamp(0, last[1]) as usize);
                for (j, half) in (-4..).zip(half) {
                    let taps = filter(part_x + shear.across[0] * j + shear.across[1] * i);
                    let all = (-3..).zip(taps).map(|(t, tap)| {
                        let x = (x + j + t).clamp(0, last[0]) as usize;
                        i32::from(*tap) * row[x].get()
                    });
                    *half = round(all.sum(), rounds.first);
                }
            }
            for i in 0..8.min(h - top) {
                for j in 0..8.min(w - left) {
                    let (down, along) = (i as i32 - 4, j as i32 - 4);
                    let taps = filter(part_y + shear.down[0] * along + shear.down[1] * down);
                    let rows = half[i..].iter().zip(taps);
                    let all = rows.map(|(half, tap)| i32::from(*tap) * half[j]).sum();
                    let value = round(all, rounds.second);
                    put(&mut to, w, [left + j, top + i], value, most);
                }
            }
        }
    }
}

/// Where the middle of eight by eight samples of a plane leads, in parts of 1 << 16 of a sample.
fn place(by: &[i64; 6], halves: [usize; 2], at: [usize; 2]) -> [i64; 2] {
    let [x, y] = [0, 1].map(|i| ((at[i] + 4) << halves[i]) as i64);
    [
        (by[2] * x + by[3] * y + by[0]) >> halves[0],
        (by[4] * x + by[5] * y + by[1]) >> halves[1],
    ]
}

/// The last row that `warped` reads.
pub fn lowest(by: &[i32; 6], halves: [usize; 2], at: [usize; 2], [w, h]: [usize; 2]) -> i64 {
    let by = by.map(i64::from);
    let rows = (0..h).step_by(8);
    let all = rows.flat_map(|top| (0..w).step_by(8).map(move |left| [left, top]));
    let of = all.map(|[left, top]| place(&by, halves, [at[0] + left, at[1] + top])[1] >> 16);
    of.max().expect("a block has samples") + 7
}

/// Subpel_Filters, each number of which is even and stands as its half.
#[rustfmt::skip]
pub static FILTERS: [[[i8; 8]; 16]; 6] = [
    [
        [0, 0, 0, 64, 0, 0, 0, 0], [0, 1, -3, 63, 4, -1, 0, 0], [0, 1, -5, 61, 9, -2, 0, 0], [0, 1, -6, 58, 14, -4, 1, 0],
        [0, 1, -7, 55, 19, -5, 1, 0], [0, 1, -7, 51, 24, -6, 1, 0], [0, 1, -8, 47, 29, -6, 1, 0],
        [0, 1, -7, 42, 33, -6, 1, 0], [0, 1, -7, 38, 38, -7, 1, 0], [0, 1, -6, 33, 42, -7, 1, 0],
        [0, 1, -6, 29, 47, -8, 1, 0], [0, 1, -6, 24, 51, -7, 1, 0], [0, 1, -5, 19, 55, -7, 1, 0],
        [0, 1, -4, 14, 58, -6, 1, 0], [0, 0, -2, 9, 61, -5, 1, 0], [0, 0, -1, 4, 63, -3, 1, 0],
    ],
    [
        [0, 0, 0, 64, 0, 0, 0, 0], [0, 1, 14, 31, 17, 1, 0, 0], [0, 0, 13, 31, 18, 2, 0, 0], [0, 0, 11, 31, 20, 2, 0, 0],
        [0, 0, 10, 30, 21, 3, 0, 0], [0, 0, 9, 29, 22, 4, 0, 0], [0, 0, 8, 28, 23, 5, 0, 0], [0, -1, 8, 27, 24, 6, 0, 0],
        [0, -1, 7, 26, 26, 7, -1, 0], [0, 0, 6, 24, 27, 8, -1, 0], [0, 0, 5, 23, 28, 8, 0, 0], [0, 0, 4, 22, 29, 9, 0, 0],
        [0, 0, 3, 21, 30, 10, 0, 0], [0, 0, 2, 20, 31, 11, 0, 0], [0, 0, 2, 18, 31, 13, 0, 0], [0, 0, 1, 17, 31, 14, 1, 0],
    ],
    [
        [0, 0, 0, 64, 0, 0, 0, 0], [-1, 1, -3, 63, 4, -1, 1, 0], [-1, 3, -6, 62, 8, -3, 2, -1],
        [-1, 4, -9, 60, 13, -5, 3, -1], [-2, 5, -11, 58, 19, -7, 3, -1], [-2, 5, -11, 54, 24, -9, 4, -1],
        [-2, 5, -12, 50, 30, -10, 4, -1], [-2, 5, -12, 45, 35, -11, 5, -1], [-2, 6, -12, 40, 40, -12, 6, -2],
        [-1, 5, -11, 35, 45, -12, 5, -2], [-1, 4, -10, 30, 50, -12, 5, -2], [-1, 4, -9, 24, 54, -11, 5, -2],
        [-1, 3, -7, 19, 58, -11, 5, -2], [-1, 3, -5, 13, 60, -9, 4, -1], [-1, 2, -3, 8, 62, -6, 3, -1],
        [0, 1, -1, 4, 63, -3, 1, -1],
    ],
    [
        [0, 0, 0, 64, 0, 0, 0, 0], [0, 0, 0, 60, 4, 0, 0, 0], [0, 0, 0, 56, 8, 0, 0, 0], [0, 0, 0, 52, 12, 0, 0, 0],
        [0, 0, 0, 48, 16, 0, 0, 0], [0, 0, 0, 44, 20, 0, 0, 0], [0, 0, 0, 40, 24, 0, 0, 0], [0, 0, 0, 36, 28, 0, 0, 0],
        [0, 0, 0, 32, 32, 0, 0, 0], [0, 0, 0, 28, 36, 0, 0, 0], [0, 0, 0, 24, 40, 0, 0, 0], [0, 0, 0, 20, 44, 0, 0, 0],
        [0, 0, 0, 16, 48, 0, 0, 0], [0, 0, 0, 12, 52, 0, 0, 0], [0, 0, 0, 8, 56, 0, 0, 0], [0, 0, 0, 4, 60, 0, 0, 0],
    ],
    [
        [0, 0, 0, 64, 0, 0, 0, 0], [0, 0, -2, 63, 4, -1, 0, 0], [0, 0, -4, 61, 9, -2, 0, 0], [0, 0, -5, 58, 14, -3, 0, 0],
        [0, 0, -6, 55, 19, -4, 0, 0], [0, 0, -6, 51, 24, -5, 0, 0], [0, 0, -7, 47, 29, -5, 0, 0],
        [0, 0, -6, 42, 33, -5, 0, 0], [0, 0, -6, 38, 38, -6, 0, 0], [0, 0, -5, 33, 42, -6, 0, 0],
        [0, 0, -5, 29, 47, -7, 0, 0], [0, 0, -5, 24, 51, -6, 0, 0], [0, 0, -4, 19, 55, -6, 0, 0],
        [0, 0, -3, 14, 58, -5, 0, 0], [0, 0, -2, 9, 61, -4, 0, 0], [0, 0, -1, 4, 63, -2, 0, 0],
    ],
    [
        [0, 0, 0, 64, 0, 0, 0, 0], [0, 0, 15, 31, 17, 1, 0, 0], [0, 0, 13, 31, 18, 2, 0, 0], [0, 0, 11, 31, 20, 2, 0, 0],
        [0, 0, 10, 30, 21, 3, 0, 0], [0, 0, 9, 29, 22, 4, 0, 0], [0, 0, 8, 28, 23, 5, 0, 0], [0, 0, 7, 27, 24, 6, 0, 0],
        [0, 0, 6, 26, 26, 6, 0, 0], [0, 0, 6, 24, 27, 7, 0, 0], [0, 0, 5, 23, 28, 8, 0, 0], [0, 0, 4, 22, 29, 9, 0, 0],
        [0, 0, 3, 21, 30, 10, 0, 0], [0, 0, 2, 20, 31, 11, 0, 0], [0, 0, 2, 18, 31, 13, 0, 0], [0, 0, 1, 17, 31, 15, 0, 0],
    ],
];
