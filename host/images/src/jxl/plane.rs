//! Samples of one channel of a picture, and the filters over them that take samples around each ("Image features", "Restoration filters").

/// What a filter reads behind an edge are the samples before it, as in a mirror.
fn mirrored(at: isize, len: usize) -> usize {
    let (len, mut at) = (len as isize, at);
    loop {
        at = match at {
            _ if at < 0 => -at - 1,
            _ if at >= len => 2 * len - 1 - at,
            _ => return at as usize,
        };
    }
}

#[derive(Clone, Debug, Default)]
pub struct Plane {
    pub width: usize,
    pub height: usize,
    /// How far a row lies behind the one above it.
    stride: usize,
    data: Vec<f32>,
}

impl Plane {
    pub fn new(width: usize, height: usize) -> Plane {
        Plane {
            width,
            height,
            stride: width,
            data: vec![0.0; width * height],
        }
    }

    pub fn row(&self, y: usize) -> &[f32] {
        &self.data[y * self.stride..][..self.width]
    }

    pub fn row_mut(&mut self, y: usize) -> &mut [f32] {
        &mut self.data[y * self.stride..][..self.width]
    }

    pub fn rows_mut(&mut self) -> impl Iterator<Item = &mut [f32]> {
        let width = self.width;
        self.data
            .chunks_mut(self.stride.max(1))
            .map(move |row| &mut row[..width])
            .take(self.height)
    }

    /// Leaves out what lies behind a size.
    pub fn crop(&mut self, [width, height]: [usize; 2]) {
        (self.width, self.height) = (self.width.min(width), self.height.min(height));
    }

    /// The rows around one, each with as many samples more at both of its ends.
    fn around(&self, y: usize, border: usize, to: &mut Vec<Vec<f32>>) {
        to.resize(2 * border + 1, Vec::new());
        for (i, to) in to.iter_mut().enumerate() {
            let row = self.row(mirrored((y + i) as isize - border as isize, self.height));
            let end = |x: usize| (0..border).map(move |i| mirrored((x + i) as isize, row.len()));
            to.clear();
            to.extend(
                (1..=border)
                    .rev()
                    .map(|i| row[mirrored(-(i as isize), row.len())]),
            );
            to.extend_from_slice(row);
            to.extend(end(row.len()).map(|x| row[x]));
        }
    }

    /// Makes another of its rows and those around each of them.
    fn filtered(
        &self,
        size: [usize; 2],
        border: usize,
        mut row: impl FnMut(usize, &[Vec<f32>], &mut Plane),
    ) -> Plane {
        let mut to = Plane::new(size[0], size[1]);
        let mut around = Vec::new();
        for y in 0..self.height {
            self.around(y, border, &mut around);
            row(y, &around, &mut to);
        }
        to
    }

    /// "Chroma upsampling", twice as many samples in a row. `width`: how many it is to have.
    pub fn wider(&self, width: usize) -> Plane {
        self.filtered([width, self.height], 1, |y, around, to| {
            for (x, to) in to.row_mut(y).iter_mut().enumerate() {
                let (near, own) = (around[1][x / 2 + x % 2 * 2], around[1][x / 2 + 1]);
                *to = near * 0.25 + own * 0.75;
            }
        })
    }

    /// The same down.
    pub fn higher(&self, height: usize) -> Plane {
        self.filtered([self.width, height], 1, |y, around, to| {
            for (i, near) in [&around[0], &around[2]].into_iter().enumerate() {
                if 2 * y + i >= height {
                    break;
                }
                let two = near[1..].iter().zip(&around[1][1..]);
                for (to, (near, own)) in to.row_mut(2 * y + i).iter_mut().zip(two) {
                    *to = near * 0.25 + own * 0.75;
                }
            }
        })
    }

    /// "Gabor-like filter".
    pub fn blurred(&self, [side, corner]: [f32; 2]) -> Plane {
        let all = 1.0 + side * 4.0 + corner * 4.0;
        let [own, side, corner] = [1.0 / all, side / all, corner / all];
        self.filtered([self.width, self.height], 1, |y, around, to| {
            let [above, row, below] = around else {
                unreachable!("a row, the one above it, and the one below")
            };
            let three = above.windows(3).zip(row.windows(3)).zip(below.windows(3));
            for (to, ((a, r), b)) in to.row_mut(y).iter_mut().zip(three) {
                *to = r[1] * own
                    + side * (a[1] + r[0] + b[1] + r[2])
                    + corner * (a[0] + a[2] + b[0] + b[2]);
            }
        })
    }

    /// What sixteen bits by chance differ by from those around them.
    pub fn sharpened(&self) -> Plane {
        self.filtered([self.width, self.height], 2, |y, around, to| {
            for (x, to) in to.row_mut(y).iter_mut().enumerate() {
                // They are whole numbers, and so few that their sum is one too.
                let sum: f32 = around.iter().flat_map(|row| &row[x..x + 5]).sum();
                *to = sum * (0.16 / 65_536.0) + around[2][x + 2] * (-4.0 / 65_536.0);
            }
        })
    }

    /// "Upsampling": `times` as large, by a kernel's upper triangle.
    pub fn larger(&self, times: usize, triangle: &[f32], size: [usize; 2]) -> Plane {
        let half = 5 * times / 2;
        let weight = |x: usize, y: usize| {
            let (a, b) = (x.min(y), x.max(y));
            triangle[half * a + b - a * a.saturating_sub(1) / 2 - a]
        };
        // For each place of a sample among those that are made of one, the weights of the samples around that.
        let mut kernels = vec![[0.0f32; 25]; times * times];
        for (i, kernel) in kernels.iter_mut().enumerate() {
            let turned = |at: usize, of: usize| match at < times / 2 {
                true => at * 5 + of,
                false => (times - 1 - at) * 5 + 4 - of,
            };
            for (k, to) in kernel.iter_mut().enumerate() {
                *to = weight(turned(i % times, k % 5), turned(i / times, k / 5));
            }
        }
        self.filtered(size, 2, |y, around, to| {
            for x in 0..self.width {
                let mut near = [0.0; 25];
                for (near, row) in near.as_chunks_mut::<5>().0.iter_mut().zip(around) {
                    near.copy_from_slice(&row[x..x + 5]);
                }
                let least = near.iter().copied().fold(near[0], f32::min);
                let most = near.iter().copied().fold(near[0], f32::max);
                for (i, kernel) in kernels.iter().enumerate() {
                    let (to_x, to_y) = (x * times + i % times, y * times + i / times);
                    if to_x >= to.width || to_y >= to.height {
                        continue;
                    }
                    let sum: f32 = near.iter().zip(kernel).map(|(a, b)| a * b).sum();
                    to.row_mut(to_y)[to_x] = sum.max(least).min(most);
                }
            }
        })
    }
}

/// How much is smoothed: for each block one by it, or the same all over.
pub enum Strength {
    All(f32),
    Blocks(usize, Vec<f32>),
}

/// A step of the "edge-preserving filter": which of the samples around one are taken, whether as they are or with those around them.
#[derive(Clone, Copy)]
pub enum Round {
    First,
    Second,
    Third,
}

const NEAR: [[isize; 2]; 12] = [
    [0, -1],
    [0, 1],
    [0, -2],
    [0, 2],
    [-1, 0],
    [1, 0],
    [-2, 0],
    [2, 0],
    [-1, -1],
    [1, 1],
    [1, -1],
    [-1, 1],
];
const NEXT: [[isize; 2]; 4] = [[0, -1], [0, 1], [-1, 0], [1, 0]];

/// One by this and less is as good as no smoothing.
const NONE: f32 = -3.905_243;

/// "Edge-preserving filter": makes of three planes others. `by`: what a round, and what a sample at a block's edge, is scaled by.
pub fn smoothed(
    planes: &[Plane; 3],
    round: Round,
    by: [f32; 2],
    scales: [f32; 3],
    strength: &Strength,
) -> [Plane; 3] {
    let near: &[[isize; 2]] = match round {
        Round::First => &NEAR,
        _ => &NEXT,
    };
    let is_alone = matches!(round, Round::Third);
    let border: usize = match round {
        Round::First => 3,
        Round::Second => 2,
        Round::Third => 1,
    };
    let (width, height) = (planes[0].width, planes[0].height);
    let mut to = [0; 3].map(|_| Plane::new(width, height));
    let mut around: [Vec<Vec<f32>>; 3] = Default::default();
    let mut weights = vec![vec![0.0f32; width]; near.len()];
    let mut by_x = vec![0.0f32; width];
    let mut all = vec![0.0f32; width];
    let inner = by[0] * 1.65;
    let edge = inner * by[1];
    for y in 0..height {
        let own = |x: usize| match strength {
            Strength::All(of) => *of,
            Strength::Blocks(row, of) => of[y / 8 * row + x / 8],
        };
        let is_edge = |at: usize| at % 8 == 0 || at % 8 == 7;
        for (x, of) in by_x.iter_mut().enumerate() {
            *of = own(x)
                * if is_edge(x) || is_edge(y) {
                    edge
                } else {
                    inner
                };
        }
        for (plane, around) in planes.iter().zip(&mut around) {
            plane.around(y, border, around);
        }
        all.fill(1.0);
        for ([dx, dy], weights) in near.iter().zip(&mut weights) {
            weights.fill(0.0);
            for (around, scale) in around.iter().zip(scales) {
                let row = |dx: isize, dy: isize| {
                    let row = &around[border.wrapping_add_signed(dy)];
                    &row[border.wrapping_add_signed(dx)..][..width]
                };
                let mut off = [0.0; 1024];
                for first in (0..width).step_by(1024) {
                    let off = &mut off[..(width - first).min(1024)];
                    off.fill(0.0);
                    let mut add = |x: isize, y: isize| {
                        let two = row(dx + x, dy + y)[first..].iter().zip(&row(x, y)[first..]);
                        off.iter_mut()
                            .zip(two)
                            .for_each(|(off, (a, b))| *off += (a - b).abs());
                    };
                    add(0, 0);
                    if !is_alone {
                        NEXT.iter().for_each(|[x, y]| add(*x, *y));
                    }
                    weights[first..]
                        .iter_mut()
                        .zip(off)
                        .for_each(|(to, off)| *to += *off * scale);
                }
            }
            for ((weight, by), all) in weights.iter_mut().zip(&by_x).zip(&mut all) {
                *weight = (*weight * by + 1.0).max(0.0);
                *all += *weight;
            }
        }
        for (around, to) in around.iter().zip(&mut to) {
            let same = &around[border][border..][..width];
            let to = to.row_mut(y);
            to.copy_from_slice(same);
            for ([dx, dy], weights) in near.iter().zip(&weights) {
                let row =
                    &around[border.wrapping_add_signed(*dy)][border.wrapping_add_signed(*dx)..];
                for ((to, of), weight) in to.iter_mut().zip(row).zip(weights) {
                    *to += of * weight;
                }
            }
            for (x, ((to, same), all)) in to.iter_mut().zip(same).zip(&all).enumerate() {
                *to = if own(x) < NONE {
                    *same
                } else {
                    *to * (1.0 / all)
                };
            }
        }
    }
    to
}
