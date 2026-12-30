//! Film grain (AV1 §7.18.3 "Film grain synthesis process"): noise that a frame's header describes, over the frame that is shown.
//!
//! It goes by stripes of 32 rows of luma, each of blocks of 32 by 32 samples that are taken from anywhere in a template and
//! overlap by two.

use super::gaussian::GAUSSIAN;
use super::header::Grain;
use super::sequence::Color;
use crate::{Plane, Sample};

const ACROSS: usize = 82;
const DOWN: usize = 73;
/// How many rows and columns a block has with those it shares.
const BLOCK: usize = 34;

/// The noise of a frame, and what it is scaled by.
pub struct Synthesis {
    grain: Grain,
    color: Color,
    templates: [Vec<i32>; 3],
    /// ScalingLut, with its last value twice.
    scales: [Vec<i32>; 3],
    /// Each plane's noise of the stripe before, of the rows that overlap the next one's.
    before: [Vec<i32>; 3],
    stripe: Vec<i32>,
}

/// RandomRegister.
struct Random(u32);

impl Random {
    fn bits(&mut self, count: u32) -> usize {
        let r = self.0;
        let bit = (r ^ r >> 1 ^ r >> 3 ^ r >> 12) & 1;
        self.0 = r >> 1 | bit << 15;
        (self.0 >> (16 - count) & ((1 << count) - 1)) as usize
    }
}

fn round(value: i32, by: u32) -> i32 {
    (value + ((1 << by) >> 1)) >> by
}

impl Synthesis {
    pub fn new(grain: &Grain, color: Color) -> Synthesis {
        let mut of = Synthesis {
            grain: grain.clone(),
            color,
            templates: Default::default(),
            scales: std::array::from_fn(|plane| {
                let of = if grain.chroma_from_luma { 0 } else { plane };
                scales(&grain.points[of])
            }),
            before: Default::default(),
            stripe: Vec::new(),
        };
        for plane in 0..if color.is_mono { 1 } else { 3 } {
            of.templates[plane] = of.template(plane);
        }
        of
    }

    /// The least and the most noise there is.
    fn range(&self) -> [i32; 2] {
        let center = 128 << (self.color.depth - 8);
        [-center, center - 1]
    }

    fn halves(&self, plane: usize) -> [usize; 2] {
        if plane > 0 {
            self.color.subsampling.map(usize::from)
        } else {
            [0, 0]
        }
    }

    /// The generate grain process of §7.18.3.3, of a plane. Luma's comes first.
    fn template(&self, plane: usize) -> Vec<i32> {
        let grain = &self.grain;
        let [x_by, y_by] = self.halves(plane);
        let (w, h) = (
            if x_by == 1 { 44 } else { ACROSS },
            if y_by == 1 { 38 } else { DOWN },
        );
        let mut made = vec![0; w * h];
        if !grain.has(plane) {
            return made;
        }
        let mut random = Random(u32::from(grain.seed) ^ [0, 0xb524, 0x49d8][plane]);
        let shift = 12 - u32::from(self.color.depth) + grain.scale_shift;
        for to in &mut made {
            *to = round(i32::from(GAUSSIAN[random.bits(11)]), shift);
        }
        let [least, most] = self.range();
        let coefficients = &grain.coefficients[plane];
        let lag = grain.lag;
        for y in 3..h {
            for x in 3..w - 3 {
                let mut coefficients = coefficients.iter();
                let mut sum = 0;
                for row in y - lag..=y {
                    let end = if row == y { x } else { x + lag + 1 };
                    for (from, by) in made[row * w + x - lag..row * w + end]
                        .iter()
                        .zip(&mut coefficients)
                    {
                        sum += from * by;
                    }
                }
                // Behind those of its own plane is one of luma.
                if let (1.., Some(by)) = (plane, coefficients.next()) {
                    let (x, y) = (((x - 3) << x_by) + 3, ((y - 3) << y_by) + 3);
                    let rows = self.templates[0].chunks(ACROSS).skip(y).take(1 + y_by);
                    let luma: i32 = rows.flat_map(|row| &row[x..=x + x_by]).sum();
                    sum += round(luma, (x_by + y_by) as u32) * by;
                }
                let at = y * w + x;
                made[at] = (made[at] + round(sum, grain.coefficient_shift)).clamp(least, most);
            }
        }
        made
    }

    /// The add noise process of §7.18.3.5, over a stripe of a frame of this width and height, whose first row is the row `top` of these planes of luma. They go from the
    /// top of the frame on.
    pub fn stripe<S: Sample>(
        &mut self,
        planes: &mut [Plane<S>; 3],
        [width, height]: [usize; 2],
        number: usize,
        top: usize,
    ) {
        let depth = u32::from(self.color.depth);
        let mut random = Random(u32::from(self.grain.seed));
        random.0 ^= ((number as u32 * 37 + 178) & 255) << 8;
        random.0 ^= (number as u32 * 173 + 105) & 255;
        let places: Vec<[usize; 2]> = (0..width.div_ceil(32))
            .map(|_| {
                let of = random.bits(8);
                [of >> 4, of & 15]
            })
            .collect();
        let [least, most] = self.range();
        // Chroma is scaled by luma without its noise.
        for plane in (0..if self.color.is_mono { 1 } else { 3 }).rev() {
            if !self.grain.has(plane) {
                continue;
            }
            let [x_by, y_by] = self.halves(plane);
            let of_template = if x_by == 1 { 44 } else { ACROSS };
            let (block_w, block_h) = (BLOCK >> x_by, BLOCK >> y_by);
            let (step_w, step_h) = (32 >> x_by, 32 >> y_by);
            let across = width.div_ceil(1 << x_by);
            let mix = |i: usize, is_halved: bool, old: i32, new: i32| {
                let [a, b] = match (is_halved, i) {
                    (true, _) => [23, 22],
                    (false, 0) => [27, 17],
                    (false, _) => [17, 27],
                };
                round(old * a + new * b, 5).clamp(least, most)
            };
            let noise = &mut self.stripe;
            noise.clear();
            noise.resize(across * block_h, 0);
            for (block, [x, y]) in places.iter().enumerate() {
                let first = block * step_w;
                let x = if x_by == 1 { 6 + x } else { 9 + x * 2 };
                let y = if y_by == 1 { 6 + y } else { 9 + y * 2 };
                for (i, to) in noise.chunks_mut(across).enumerate() {
                    let from = &self.templates[plane][(y + i) * of_template + x..][..block_w];
                    for (j, (to, new)) in to.iter_mut().skip(first).zip(from).enumerate() {
                        let is_shared = self.grain.overlaps
                            && block > 0
                            && first + j < first + block_w - step_w;
                        *to = if is_shared {
                            mix(j, x_by == 1, *to, *new)
                        } else {
                            *new
                        };
                    }
                }
            }
            if self.grain.overlaps && number > 0 {
                for (i, (to, old)) in noise
                    .chunks_mut(across)
                    .zip(self.before[plane].chunks(across))
                    .enumerate()
                {
                    for (to, old) in to.iter_mut().zip(old) {
                        *to = mix(i, y_by == 1, *old, *to);
                    }
                }
            }
            let before = &mut self.before[plane];
            before.clear();
            before.extend_from_slice(&noise[across * step_h..]);
            let (luma, chroma) = planes.split_at_mut(1);
            let first = number * step_h;
            let rows = step_h.min(height.div_ceil(1 << y_by) - first);
            let first = top >> y_by;
            let restricted = self.grain.is_restricted;
            let [low, high] = match (restricted, plane) {
                (false, _) => [0, (256 << (depth - 8)) - 1],
                (true, 1..) if self.color.cicp[2] != 0 => [16 << (depth - 8), 240 << (depth - 8)],
                (true, _) => [16 << (depth - 8), 235 << (depth - 8)],
            };
            let scales = &self.scales[plane];
            let shift = self.grain.scaling_shift;
            let noisy = |of: i32, by: i32, noise: i32| {
                S::of((of + round(scale(scales, by, depth) * noise, shift)).clamp(low, high))
            };
            for (i, noise) in noise.chunks(across).take(rows).enumerate() {
                if plane == 0 {
                    let of = &mut luma[0];
                    let row = &mut of.samples[(first + i) * of.stride..][..across];
                    for (to, noise) in row.iter_mut().zip(noise) {
                        let of = to.get();
                        *to = noisy(of, of, *noise);
                    }
                    continue;
                }
                let of = &mut chroma[plane - 1];
                let row = &mut of.samples[(first + i) * of.stride..][..across];
                let luma = &luma[0].samples[((first + i) << y_by) * luma[0].stride..][..width];
                let [own_by, luma_by, offset] = self.grain.mixes[plane - 1];
                for (x, (to, noise)) in row.iter_mut().zip(noise).enumerate() {
                    let of = to.get();
                    let at = x << x_by;
                    let mut by = luma[at].get();
                    if x_by == 1 {
                        by = (by + luma[(at + 1).min(width - 1)].get() + 1) >> 1;
                    }
                    if !self.grain.chroma_from_luma {
                        let mixed = (by * luma_by + of * own_by) >> 6;
                        by = (mixed + (offset << (depth - 8))).clamp(0, (1 << depth) - 1);
                    }
                    *to = noisy(of, by, *noise);
                }
            }
        }
    }
}

/// The scaling lookup initialization process of §7.18.3.4.
fn scales(points: &[[u8; 2]]) -> Vec<i32> {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        // Chroma's may be luma's, and luma have none.
        return vec![0; 257];
    };
    let mut scales = vec![i32::from(first[1]); usize::from(first[0])];
    for pair in points.windows(2) {
        let [[x, y], [next_x, next_y]] = [pair[0], pair[1]].map(|point| point.map(i32::from));
        let across = next_x - x;
        let delta = (next_y - y) * ((65536 + (across >> 1)) / across);
        scales.extend((0..across).map(|i| y + ((i * delta + 32768) >> 16)));
    }
    scales.resize(257, i32::from(last[1]));
    scales
}

/// scale_lut.
fn scale(scales: &[i32], index: i32, depth: u32) -> i32 {
    let shift = depth - 8;
    let x = (index >> shift) as usize;
    let rest = index - ((x as i32) << shift);
    match rest {
        0 => scales[x],
        _ => scales[x] + round((scales[x + 1] - scales[x]) * rest, shift),
    }
}
