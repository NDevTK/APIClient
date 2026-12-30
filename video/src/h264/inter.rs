//! §8.4.2.2 Fractional sample interpolation process, and §8.4.2.3 Weighted sample prediction process.

use super::frame::Frame;

/// A plane of a picture that another is made from. Beyond its edges are the samples at them.
#[derive(Clone, Copy)]
pub struct Plane<'a> {
    pub of: &'a Frame,
    pub plane: usize,
}

/// A block of 16 rows of 16 samples at most, of which the first are used.
pub type Block = [[u8; 16]; 16];

/// Rows that a filter reads, two samples before the block and three behind it on each side, and where the block begins in them.
struct Around<'a> {
    samples: &'a [u8],
    stride: usize,
    at: usize,
}

/// Samples beside a block that the filters of luma read.
const BEFORE: usize = 2;
const BEHIND: usize = 3;
const WIDE: usize = 16 + BEFORE + BEHIND;

impl<'a> Around<'a> {
    /// What is around the block at these samples, which are copied where it goes over an edge or into another band.
    #[inline]
    fn of(
        plane: Plane<'a>,
        [x, y]: [i32; 2],
        [width, height]: [usize; 2],
        kept: &'a mut [u8; WIDE * WIDE],
    ) -> Around<'a> {
        let (left, top) = (x - BEFORE as i32, y - BEFORE as i32);
        let Plane { of, plane } = plane;
        let stride = of.stride(plane);
        let most = [stride, of.height >> usize::from(plane > 0)].map(|of| of as i32 - 1);
        let is_beside = left >= 0 && x as usize + width + BEHIND <= stride;
        let rows = height + BEFORE + BEHIND;
        if is_beside && top >= 0 && top <= most[1] {
            let (samples, from) = of.rows(plane, top as usize);
            if (from + rows) * stride <= samples.len() {
                return Around {
                    samples,
                    stride,
                    at: (from + BEFORE) * stride + x as usize,
                };
            }
        }
        let to = kept.as_chunks_mut::<WIDE>().0;
        if is_beside && top >= 0 && top + rows as i32 - 1 <= most[1] {
            // The first of them are the last of a band, and the others the first of the next.
            let mut to = to.iter_mut().take(rows);
            let mut row = top as usize;
            while to.len() > 0 {
                let (samples, from) = of.rows(plane, row);
                let mut count = 0;
                for (from, to) in samples[from * stride..].chunks_exact(stride).zip(&mut to) {
                    let from = &from[left as usize..];
                    match from.first_chunk() {
                        Some(from) => *to = *from,
                        None => to[..from.len()].copy_from_slice(from),
                    }
                    count += 1;
                }
                row += count;
            }
        } else {
            for (to, y) in to.iter_mut().take(rows).zip(top..) {
                let row = of.row(plane, y.clamp(0, most[1]) as usize);
                // Those before the row, those of it, and those behind it.
                let to = &mut to[..width + BEFORE + BEHIND];
                let before = left.saturating_neg().clamp(0, to.len() as i32) as usize;
                let from = &row[left.clamp(0, stride as i32) as usize..];
                let (first, rest) = to.split_at_mut(before);
                first.fill(row[0]);
                let count = rest.len().min(from.len());
                let (own, last) = rest.split_at_mut(count);
                own.copy_from_slice(&from[..count]);
                last.fill(row[stride - 1]);
            }
        }
        Around {
            samples: kept,
            stride: WIDE,
            at: BEFORE * WIDE + BEFORE,
        }
    }

    /// So many samples of a row, which begin so far beside the block.
    #[inline(always)]
    fn row<const N: usize>(&self, y: usize, before: usize) -> &'a [u8; N] {
        let from = self.at + y * self.stride - before;
        let row = self.samples[from..].first_chunk();
        row.expect("a row of what is around it")
    }

    /// The same of a row as far above it as a filter reads, from as far at its left on.
    #[inline(always)]
    fn above<const N: usize>(&self, y: usize) -> &'a [u8; N] {
        let from = self.at + y * self.stride - BEFORE * self.stride - BEFORE;
        let row = self.samples[from..].first_chunk();
        row.expect("a row of what is around it")
    }
}

#[inline(always)]
fn clip(of: i32) -> u8 {
    of.clamp(0, 255) as u8
}

/// The filter of six taps, over 16 bits.
#[inline(always)]
fn tap(a: i16, b: i16, c: i16, d: i16, e: i16, f: i16) -> i16 {
    a + f - 5 * (b + e) + 20 * (c + d)
}

type Rows<const W: usize> = [[u8; W]; 16];

/// "b": halfway to the next sample at the right.
#[inline(always)]
fn across<const W: usize, const M: usize>(of: &Around<'_>, height: usize, down: usize) -> Rows<W> {
    let mut all = [[0; W]; 16];
    for (y, to) in all.iter_mut().enumerate().take(height) {
        let row: &[u8; M] = of.row(y + down, BEFORE);
        let row = row.map(i16::from);
        for (x, to) in to.iter_mut().enumerate() {
            let sum = tap(
                row[x],
                row[x + 1],
                row[x + 2],
                row[x + 3],
                row[x + 4],
                row[x + 5],
            );
            *to = ((sum + 16) >> 5).clamp(0, 255) as u8;
        }
    }
    all
}

/// "h": halfway to the next sample below, of the columns that begin so far at the right.
#[inline(always)]
fn along<const W: usize, const M: usize>(of: &Around<'_>, height: usize, right: usize) -> Rows<W> {
    let mut all = [[0; W]; 16];
    for (y, to) in all.iter_mut().enumerate().take(height) {
        let rows: [&[u8; M]; 6] = std::array::from_fn(|i| of.above(y + i));
        for (x, to) in to.iter_mut().enumerate() {
            let [a, b, c, d, e, f] = rows.map(|row| i16::from(row[BEFORE + x + right]));
            *to = ((tap(a, b, c, d, e, f) + 16) >> 5).clamp(0, 255) as u8;
        }
    }
    all
}

/// "j": halfway to both.
#[inline(always)]
fn middle<const W: usize, const M: usize>(of: &Around<'_>, height: usize) -> Rows<W> {
    let mut half = [[0i16; W]; WIDE];
    for (y, to) in half.iter_mut().enumerate().take(height + BEFORE + BEHIND) {
        let row = of.above::<M>(y).map(i16::from);
        for (x, to) in to.iter_mut().enumerate() {
            *to = tap(
                row[x],
                row[x + 1],
                row[x + 2],
                row[x + 3],
                row[x + 4],
                row[x + 5],
            );
        }
    }
    let mut all = [[0; W]; 16];
    for (y, to) in all.iter_mut().enumerate().take(height) {
        let rows: &[[i16; W]; 6] = half[y..].first_chunk().expect("six rows");
        for (x, to) in to.iter_mut().enumerate() {
            let [a, b, c, d, e, f] = rows.map(|row| i32::from(row[x]));
            *to = clip((a + f - 5 * (b + e) + 20 * (c + d) + 512) >> 10);
        }
    }
    all
}

/// Whole samples, of the block that begins so far at the right and below.
#[inline(always)]
fn whole<const W: usize>(of: &Around<'_>, height: usize, [right, down]: [usize; 2]) -> Rows<W> {
    let mut all = [[0; W]; 16];
    for (y, to) in all.iter_mut().enumerate().take(height) {
        let from = of.at + (y + down) * of.stride + right;
        let row = of.samples[from..].first_chunk();
        *to = *row.expect("a row of the block");
    }
    all
}

/// The mean of two, rounded up.
#[inline(always)]
fn mean<const W: usize>(one: Rows<W>, other: Rows<W>, height: usize) -> Rows<W> {
    let mut all = one;
    for (to, of) in all.iter_mut().zip(&other).take(height) {
        for (to, of) in to.iter_mut().zip(of) {
            *to = ((u16::from(*to) + u16::from(*of) + 1) >> 1) as u8;
        }
    }
    all
}

/// Table 8-12, by the quarters of a sample to the right and down. `M`: as many as `W` with those beside it.
fn luma_of<const W: usize, const M: usize>(
    of: &Around<'_>,
    height: usize,
    quarters: [usize; 2],
    to: &mut [u8],
    stride: usize,
) {
    let h = height;
    let all: Rows<W> = match quarters {
        [0, 0] => whole(of, h, [0, 0]),
        [1, 0] => mean(whole(of, h, [0, 0]), across::<W, M>(of, h, 0), h),
        [2, 0] => across::<W, M>(of, h, 0),
        [3, 0] => mean(whole(of, h, [1, 0]), across::<W, M>(of, h, 0), h),
        [0, 1] => mean(whole(of, h, [0, 0]), along::<W, M>(of, h, 0), h),
        [0, 2] => along::<W, M>(of, h, 0),
        [0, 3] => mean(whole(of, h, [0, 1]), along::<W, M>(of, h, 0), h),
        [2, 2] => middle::<W, M>(of, h),
        [2, y] => mean(middle::<W, M>(of, h), across::<W, M>(of, h, y / 2), h),
        [x, 2] => mean(middle::<W, M>(of, h), along::<W, M>(of, h, x / 2), h),
        [x, y] => {
            let across = across::<W, M>(of, h, y / 2);
            mean(across, along::<W, M>(of, h, x / 2), h)
        }
    };
    for (to, of) in to.chunks_mut(stride).zip(&all).take(height) {
        to[..W].copy_from_slice(of);
    }
}

/// §8.4.2.2.1 Luma sample interpolation process, of a block at these whole samples and quarters of one.
pub fn luma(
    plane: Plane<'_>,
    [x, y]: [i32; 2],
    [width, height]: [usize; 2],
    to: &mut [u8],
    stride: usize,
) {
    let mut kept = [0; WIDE * WIDE];
    let of = Around::of(plane, [x >> 2, y >> 2], [width, height], &mut kept);
    let quarters = [x, y].map(|of| (of & 3) as usize);
    match width {
        16 => luma_of::<16, 21>(&of, height, quarters, to, stride),
        8 => luma_of::<8, 13>(&of, height, quarters, to, stride),
        _ => luma_of::<4, 9>(&of, height, quarters, to, stride),
    }
}

/// §8.4.2.2.2 Chroma sample interpolation process, of a block at these whole samples and eighths of one.
pub fn chroma(
    plane: Plane<'_>,
    [x, y]: [i32; 2],
    [width, height]: [usize; 2],
    to: &mut [u8],
    stride: usize,
) {
    #[inline(always)]
    fn of_width<const W: usize, const M: usize>(
        of: &Around<'_>,
        height: usize,
        [dx, dy]: [u16; 2],
        to: &mut [u8],
        stride: usize,
    ) {
        let (a, b) = ((8 - dx) * (8 - dy), dx * (8 - dy));
        let (c, d) = ((8 - dx) * dy, dx * dy);
        for (y, to) in to.chunks_mut(stride).enumerate().take(height) {
            let (one, other): (&[u8; M], &[u8; M]) = (of.row(y, 0), of.row(y + 1, 0));
            let to: &mut [u8; W] = to.first_chunk_mut().expect("a row of the block");
            for (x, to) in to.iter_mut().enumerate() {
                let sum = a * u16::from(one[x])
                    + b * u16::from(one[x + 1])
                    + c * u16::from(other[x])
                    + d * u16::from(other[x + 1]);
                *to = ((sum + 32) >> 6) as u8;
            }
        }
    }
    let mut kept = [0; WIDE * WIDE];
    let of = Around::of(plane, [x >> 3, y >> 3], [width, height], &mut kept);
    let eighths = [x, y].map(|of| (of & 7) as u16);
    match width {
        8 => of_width::<8, 9>(&of, height, eighths, to, stride),
        4 => of_width::<4, 5>(&of, height, eighths, to, stride),
        _ => of_width::<2, 3>(&of, height, eighths, to, stride),
    }
}

/// How much of a reference picture is taken, in one plane.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Weight {
    pub by: i32,
    pub more: i32,
}

/// §8.4.2.3.1 Default weighted sample prediction process, of two predictions.
#[inline]
pub fn both(to: &mut [u8], stride: usize, of: &Block, [width, height]: [usize; 2]) {
    fn of_width<const W: usize>(to: &mut [u8], stride: usize, of: &[[u8; 16]]) {
        for (to, of) in to.chunks_mut(stride).zip(of) {
            let to: &mut [u8; W] = to.first_chunk_mut().expect("a row of the block");
            for (to, of) in to.iter_mut().zip(of) {
                *to = ((u16::from(*to) + u16::from(*of) + 1) >> 1) as u8;
            }
        }
    }
    let of = &of[..height];
    match width {
        16 => of_width::<16>(to, stride, of),
        8 => of_width::<8>(to, stride, of),
        4 => of_width::<4>(to, stride, of),
        _ => of_width::<2>(to, stride, of),
    }
}

/// §8.4.2.3.2 Weighted sample prediction process, of one prediction.
pub fn weigh(
    to: &mut [u8],
    stride: usize,
    [width, height]: [usize; 2],
    weight: Weight,
    shift: u32,
) {
    let half = if shift > 0 { 1 << (shift - 1) } else { 0 };
    for to in to.chunks_mut(stride).take(height) {
        for to in &mut to[..width] {
            *to = clip(((i32::from(*to) * weight.by + half) >> shift) + weight.more);
        }
    }
}

/// The same of two.
pub fn weigh_both(
    to: &mut [u8],
    stride: usize,
    of: &Block,
    [width, height]: [usize; 2],
    [one, other]: [Weight; 2],
    shift: u32,
) {
    let more = (one.more + other.more + 1) >> 1;
    let rows = to.chunks_mut(stride).zip(of).take(height);
    for (to, of) in rows {
        for (to, of) in to[..width].iter_mut().zip(&of[..width]) {
            let sum = i32::from(*to) * one.by + i32::from(*of) * other.by + (1 << shift);
            *to = clip((sum >> (shift + 1)) + more);
        }
    }
}
