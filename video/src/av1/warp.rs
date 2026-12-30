//! Blocks that are turned and stretched on their way: what the vectors around a block say of that (AV1 §7.10.4 "Find warp samples process", §7.11.3.8 "Warp estimation
//! process"), and the two steps by which it is done (§7.11.3.6 "Setup shear process").

use super::blocks::Block;
use super::tile::Reading;

/// LocalWarpParams, of which LocalValid is 1.
pub type Local = [i32; 6];

const ONE: i64 = 1 << 16;

/// alpha, beta, gamma and delta.
#[derive(Clone, Copy, Debug)]
pub struct Shear {
    pub across: [i32; 2],
    pub down: [i32; 2],
}

fn round_signed(value: i64, by: u32) -> i64 {
    ((value.abs() + ((1 << by) >> 1)) >> by) * value.signum()
}

/// §7.11.3.7 "Resolve divisor process": by how much and how far down a number is brought that is divided by this.
fn divisor(by: i64) -> (i64, u32) {
    let n = by.unsigned_abs().ilog2();
    let rest = by.abs() - (1 << n);
    let at = match n.checked_sub(8) {
        Some(more) => (rest + ((1 << more) >> 1)) >> more,
        None => rest << (8 - n),
    };
    let share = i64::from(SHARES[at as usize]);
    (if by < 0 { -share } else { share }, n + 14)
}

impl Shear {
    /// Of a motion, or none where warpValid is 0.
    pub fn of(by: &[i32; 6]) -> Option<Shear> {
        let by = by.map(i64::from);
        if by[2] <= 0 {
            return None;
        }
        let kept = |of: i64| of.clamp(-32768, 32767);
        let (share, shift) = divisor(by[2]);
        let parts = [
            by[2] - ONE,
            by[3],
            round_signed((by[4] << 16) * share, shift),
            by[5] - round_signed(by[3] * by[4] * share, shift) - ONE,
        ];
        // WARP_PARAM_REDUCE_BITS.
        let [a, b, c, d] = parts.map(|of| (round_signed(kept(of), 6) << 6) as i32);
        let is_valid =
            4 * a.abs() + 7 * b.abs() < ONE as i32 && 4 * c.abs() + 4 * d.abs() < ONE as i32;
        is_valid.then_some(Shear {
            across: [a, b],
            down: [c, d],
        })
    }
}

/// CandList: up to so many places and where they lead, each a row and a column in eighths of a sample.
#[derive(Default)]
pub struct Samples {
    all: [[[i32; 2]; 2]; 8],
    /// NumSamples and NumSamplesScanned.
    count: usize,
    seen: usize,
}

impl Samples {
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

impl Reading<'_> {
    /// has_overlappable_candidates.
    pub fn has_others_beside(&self, block: &Block) -> bool {
        let [row, column] = block.at();
        let [across, down] = block.size.units();
        let is_moved = |row: usize, column: usize| self.blocks.at(row, column).references[0] > 0;
        let above = || (column..self.blocks.across.min(column + across)).step_by(2);
        let left = || (row..self.blocks.down.min(row + down)).step_by(2);
        block.has_above[0] && above().any(|x| is_moved(row - 1, x | 1))
            || block.has_left[0] && left().any(|y| is_moved(y | 1, column - 1))
    }

    /// find_warp_samples.
    pub fn warp_samples(&self, block: &Block) -> Samples {
        let mut found = Samples::default();
        let [row, column] = block.at();
        let [across, down] = block.size.units();
        let (mut has_corner, mut has_right) = (true, true);
        let of = |row: usize, column: usize| self.blocks.at(row, column).size.units();
        if block.has_above[0] {
            let [w, _] = of(row - 1, column);
            if across <= w {
                let before = column & (w - 1);
                has_corner &= before == 0;
                has_right &= w - before <= across;
                self.warp_sample(block, [-1, 0], &mut found);
            } else {
                let mut i = 0;
                while i < across.min(self.blocks.across - column) {
                    self.warp_sample(block, [-1, i as isize], &mut found);
                    i += across.min(of(row - 1, column + i)[0]);
                }
            }
        }
        if block.has_left[0] {
            let [_, h] = of(row, column - 1);
            if down <= h {
                has_corner &= row & (h - 1) == 0;
                self.warp_sample(block, [0, -1], &mut found);
            } else {
                let mut i = 0;
                while i < down.min(self.blocks.down - row) {
                    self.warp_sample(block, [i as isize, -1], &mut found);
                    i += down.min(of(row + i, column - 1)[1]);
                }
            }
        }
        if has_corner {
            self.warp_sample(block, [-1, -1], &mut found);
        }
        if has_right && across.max(down) <= 16 {
            self.warp_sample(block, [-1, across as isize], &mut found);
        }
        if found.count == 0 && found.seen > 0 {
            found.count = 1;
        }
        found
    }

    /// §7.10.4.2 "Add sample process".
    fn warp_sample(&self, block: &Block, by: [isize; 2], to: &mut Samples) {
        if to.seen >= to.all.len() {
            return;
        }
        let at = block.at();
        let [row, column] = [0, 1].map(|i| at[i] as isize + by[i]);
        let Some(of) = self.candidate(row, column) else {
            return;
        };
        if of.references != [block.references[0], super::blocks::NOBODY] {
            return;
        }
        let ([w, h], own) = (of.size.units(), block.size.samples());
        let middle = [(of.row, h), (of.column, w)].map(|(at, side)| {
            let first = usize::from(at) & !(side - 1);
            (first * 4 + side * 2 - 1) as i32 * 8
        });
        let vector = of.vectors[0].map(i32::from);
        let apart: i32 = (0..2)
            .map(|i| (vector[i] - i32::from(block.vectors[0][i])).abs())
            .sum();
        let is_near = apart <= own[0].max(own[1]).clamp(16, 112) as i32;
        to.seen += 1;
        if !is_near && to.seen > 1 {
            return;
        }
        to.all[to.count] = [middle, [middle[0] + vector[0], middle[1] + vector[1]]];
        to.count += usize::from(is_near);
    }
}

/// §7.11.3.8 "Warp estimation process": how a block is turned, by what is near it, or none where that says nothing, or what cannot be done.
pub fn local(block: &Block, samples: &Samples) -> Option<Local> {
    // A, Bx and By.
    let (mut a, mut x, mut y) = ([0i64; 3], [0i64; 2], [0i64; 2]);
    let at = block.at();
    let [w, h] = block.size.units();
    let middle = [at[0] * 4 + h * 2 - 1, at[1] * 4 + w * 2 - 1].map(|of| of as i64);
    let vector = block.vectors[0].map(i64::from);
    for of in &samples.all[..samples.count] {
        let [[sy, sx], [dy, dx]] = of.map(|of| of.map(i64::from));
        let (sy, sx) = (sy - middle[0] * 8, sx - middle[1] * 8);
        let (dy, dx) = (
            dy - middle[0] * 8 - vector[0],
            dx - middle[1] * 8 - vector[1],
        );
        // LS_MV_MAX.
        if (sx - dx).abs() >= 256 || (sy - dy).abs() >= 256 {
            continue;
        }
        let product = |a: i64, b: i64| ((a * b) >> 2) + a + b;
        a[0] += product(sx, sx) + 8;
        a[1] += product(sx, sy) + 4;
        a[2] += product(sy, sy) + 8;
        x[0] += product(sx, dx) + 8;
        x[1] += product(sy, dx) + 4;
        y[0] += product(sx, dy) + 4;
        y[1] += product(sy, dy) + 8;
    }
    let determinant = a[0] * a[2] - a[1] * a[1];
    if determinant == 0 {
        return None;
    }
    let (mut share, shift) = divisor(determinant);
    let shift = match shift.checked_sub(16) {
        Some(shift) => shift,
        None => {
            share <<= 16 - shift;
            0
        }
    };
    // What a stream has that breaks no rule is far below 128 bits.
    let part = |value: i64, middle: i64| {
        let all = i128::from(value) * i128::from(share);
        let half = (1i128 << shift) >> 1;
        let part = ((all.abs() + half) >> shift) * all.signum();
        let most = i128::from((1i64 << 13) - 1);
        part.clamp(i128::from(middle) - most, i128::from(middle) + most) as i64
    };
    let by = [
        part(a[2] * x[0] - a[1] * x[1], ONE),
        part(-a[1] * x[0] + a[0] * x[1], 0),
        part(a[2] * y[0] - a[1] * y[1], 0),
        part(-a[1] * y[0] + a[0] * y[1], ONE),
    ];
    let along = vector[1] * (1 << 13) - (middle[1] * (by[0] - ONE) + middle[0] * by[1]);
    let down = vector[0] * (1 << 13) - (middle[1] * by[2] + middle[0] * (by[3] - ONE));
    let kept = |of: i64| of.clamp(-(1 << 23), (1 << 23) - 1);
    let of = [kept(along), kept(down), by[0], by[1], by[2], by[3]].map(|of| of as i32);
    Shear::of(&of).is_some().then_some(of)
}

/// Div_Lut: 1 over 256 to 512 parts.
#[rustfmt::skip]
const SHARES: [u16; 257] = [
    16384, 16320, 16257, 16194, 16132, 16070, 16009, 15948, 15888, 15828, 15768, 15709, 15650, 15592, 15534, 15477,
    15420, 15364, 15308, 15252, 15197, 15142, 15087, 15033, 14980, 14926, 14873, 14821, 14769, 14717, 14665, 14614,
    14564, 14513, 14463, 14413, 14364, 14315, 14266, 14218, 14170, 14122, 14075, 14028, 13981, 13935, 13888, 13843,
    13797, 13752, 13707, 13662, 13618, 13574, 13530, 13487, 13443, 13400, 13358, 13315, 13273, 13231, 13190, 13148,
    13107, 13066, 13026, 12985, 12945, 12906, 12866, 12827, 12788, 12749, 12710, 12672, 12633, 12596, 12558, 12520,
    12483, 12446, 12409, 12373, 12336, 12300, 12264, 12228, 12193, 12157, 12122, 12087, 12053, 12018, 11984, 11950,
    11916, 11882, 11848, 11815, 11782, 11749, 11716, 11683, 11651, 11619, 11586, 11555, 11523, 11491, 11460, 11429,
    11398, 11367, 11336, 11305, 11275, 11245, 11215, 11185, 11155, 11125, 11096, 11067, 11038, 11009, 10980, 10951,
    10923, 10894, 10866, 10838, 10810, 10782, 10755, 10727, 10700, 10673, 10645, 10618, 10592, 10565, 10538, 10512,
    10486, 10460, 10434, 10408, 10382, 10356, 10331, 10305, 10280, 10255, 10230, 10205, 10180, 10156, 10131, 10107,
    10082, 10058, 10034, 10010, 9986, 9963, 9939, 9916, 9892, 9869, 9846, 9823, 9800, 9777, 9754, 9732, 9709, 9687,
    9664, 9642, 9620, 9598, 9576, 9554, 9533, 9511, 9489, 9468, 9447, 9425, 9404, 9383, 9362, 9341, 9321, 9300, 9279,
    9259, 9239, 9218, 9198, 9178, 9158, 9138, 9118, 9098, 9079, 9059, 9039, 9020, 9001, 8981, 8962, 8943, 8924, 8905,
    8886, 8867, 8849, 8830, 8812, 8793, 8775, 8756, 8738, 8720, 8702, 8684, 8666, 8648, 8630, 8613, 8595, 8577, 8560,
    8542, 8525, 8508, 8490, 8473, 8456, 8439, 8422, 8405, 8389, 8372, 8355, 8339, 8322, 8306, 8289, 8273, 8257, 8240,
    8224, 8208, 8192,
];

/// Warped_Filters, by 64ths of a sample from one before the first on.
#[rustfmt::skip]
pub static FILTERS: [[i8; 8]; 193] = [
    [0, 0, 127, 1, 0, 0, 0, 0], [0, -1, 127, 2, 0, 0, 0, 0], [1, -3, 127, 4, -1, 0, 0, 0],
    [1, -4, 126, 6, -2, 1, 0, 0], [1, -5, 126, 8, -3, 1, 0, 0], [1, -6, 125, 11, -4, 1, 0, 0],
    [1, -7, 124, 13, -4, 1, 0, 0], [2, -8, 123, 15, -5, 1, 0, 0], [2, -9, 122, 18, -6, 1, 0, 0],
    [2, -10, 121, 20, -6, 1, 0, 0], [2, -11, 120, 22, -7, 2, 0, 0], [2, -12, 119, 25, -8, 2, 0, 0],
    [3, -13, 117, 27, -8, 2, 0, 0], [3, -13, 116, 29, -9, 2, 0, 0], [3, -14, 114, 32, -10, 3, 0, 0],
    [3, -15, 113, 35, -10, 2, 0, 0], [3, -15, 111, 37, -11, 3, 0, 0], [3, -16, 109, 40, -11, 3, 0, 0],
    [3, -16, 108, 42, -12, 3, 0, 0], [4, -17, 106, 45, -13, 3, 0, 0], [4, -17, 104, 47, -13, 3, 0, 0],
    [4, -17, 102, 50, -14, 3, 0, 0], [4, -17, 100, 52, -14, 3, 0, 0], [4, -18, 98, 55, -15, 4, 0, 0],
    [4, -18, 96, 58, -15, 3, 0, 0], [4, -18, 94, 60, -16, 4, 0, 0], [4, -18, 91, 63, -16, 4, 0, 0],
    [4, -18, 89, 65, -16, 4, 0, 0], [4, -18, 87, 68, -17, 4, 0, 0], [4, -18, 85, 70, -17, 4, 0, 0],
    [4, -18, 82, 73, -17, 4, 0, 0], [4, -18, 80, 75, -17, 4, 0, 0], [4, -18, 78, 78, -18, 4, 0, 0],
    [4, -17, 75, 80, -18, 4, 0, 0], [4, -17, 73, 82, -18, 4, 0, 0], [4, -17, 70, 85, -18, 4, 0, 0],
    [4, -17, 68, 87, -18, 4, 0, 0], [4, -16, 65, 89, -18, 4, 0, 0], [4, -16, 63, 91, -18, 4, 0, 0],
    [4, -16, 60, 94, -18, 4, 0, 0], [3, -15, 58, 96, -18, 4, 0, 0], [4, -15, 55, 98, -18, 4, 0, 0],
    [3, -14, 52, 100, -17, 4, 0, 0], [3, -14, 50, 102, -17, 4, 0, 0], [3, -13, 47, 104, -17, 4, 0, 0],
    [3, -13, 45, 106, -17, 4, 0, 0], [3, -12, 42, 108, -16, 3, 0, 0], [3, -11, 40, 109, -16, 3, 0, 0],
    [3, -11, 37, 111, -15, 3, 0, 0], [2, -10, 35, 113, -15, 3, 0, 0], [3, -10, 32, 114, -14, 3, 0, 0],
    [2, -9, 29, 116, -13, 3, 0, 0], [2, -8, 27, 117, -13, 3, 0, 0], [2, -8, 25, 119, -12, 2, 0, 0],
    [2, -7, 22, 120, -11, 2, 0, 0], [1, -6, 20, 121, -10, 2, 0, 0], [1, -6, 18, 122, -9, 2, 0, 0],
    [1, -5, 15, 123, -8, 2, 0, 0], [1, -4, 13, 124, -7, 1, 0, 0], [1, -4, 11, 125, -6, 1, 0, 0],
    [1, -3, 8, 126, -5, 1, 0, 0], [1, -2, 6, 126, -4, 1, 0, 0], [0, -1, 4, 127, -3, 1, 0, 0],
    [0, 0, 2, 127, -1, 0, 0, 0], [0, 0, 0, 127, 1, 0, 0, 0], [0, 0, -1, 127, 2, 0, 0, 0], [0, 1, -3, 127, 4, -2, 1, 0],
    [0, 1, -5, 127, 6, -2, 1, 0], [0, 2, -6, 126, 8, -3, 1, 0], [-1, 2, -7, 126, 11, -4, 2, -1],
    [-1, 3, -8, 125, 13, -5, 2, -1], [-1, 3, -10, 124, 16, -6, 3, -1], [-1, 4, -11, 123, 18, -7, 3, -1],
    [-1, 4, -12, 122, 20, -7, 3, -1], [-1, 4, -13, 121, 23, -8, 3, -1], [-2, 5, -14, 120, 25, -9, 4, -1],
    [-1, 5, -15, 119, 27, -10, 4, -1], [-1, 5, -16, 118, 30, -11, 4, -1], [-2, 6, -17, 116, 33, -12, 5, -1],
    [-2, 6, -17, 114, 35, -12, 5, -1], [-2, 6, -18, 113, 38, -13, 5, -1], [-2, 7, -19, 111, 41, -14, 6, -2],
    [-2, 7, -19, 110, 43, -15, 6, -2], [-2, 7, -20, 108, 46, -15, 6, -2], [-2, 7, -20, 106, 49, -16, 6, -2],
    [-2, 7, -21, 104, 51, -16, 7, -2], [-2, 7, -21, 102, 54, -17, 7, -2], [-2, 8, -21, 100, 56, -18, 7, -2],
    [-2, 8, -22, 98, 59, -18, 7, -2], [-2, 8, -22, 96, 62, -19, 7, -2], [-2, 8, -22, 94, 64, -19, 7, -2],
    [-2, 8, -22, 91, 67, -20, 8, -2], [-2, 8, -22, 89, 69, -20, 8, -2], [-2, 8, -22, 87, 72, -21, 8, -2],
    [-2, 8, -21, 84, 74, -21, 8, -2], [-2, 8, -22, 82, 77, -21, 8, -2], [-2, 8, -21, 79, 79, -21, 8, -2],
    [-2, 8, -21, 77, 82, -22, 8, -2], [-2, 8, -21, 74, 84, -21, 8, -2], [-2, 8, -21, 72, 87, -22, 8, -2],
    [-2, 8, -20, 69, 89, -22, 8, -2], [-2, 8, -20, 67, 91, -22, 8, -2], [-2, 7, -19, 64, 94, -22, 8, -2],
    [-2, 7, -19, 62, 96, -22, 8, -2], [-2, 7, -18, 59, 98, -22, 8, -2], [-2, 7, -18, 56, 100, -21, 8, -2],
    [-2, 7, -17, 54, 102, -21, 7, -2], [-2, 7, -16, 51, 104, -21, 7, -2], [-2, 6, -16, 49, 106, -20, 7, -2],
    [-2, 6, -15, 46, 108, -20, 7, -2], [-2, 6, -15, 43, 110, -19, 7, -2], [-2, 6, -14, 41, 111, -19, 7, -2],
    [-1, 5, -13, 38, 113, -18, 6, -2], [-1, 5, -12, 35, 114, -17, 6, -2], [-1, 5, -12, 33, 116, -17, 6, -2],
    [-1, 4, -11, 30, 118, -16, 5, -1], [-1, 4, -10, 27, 119, -15, 5, -1], [-1, 4, -9, 25, 120, -14, 5, -2],
    [-1, 3, -8, 23, 121, -13, 4, -1], [-1, 3, -7, 20, 122, -12, 4, -1], [-1, 3, -7, 18, 123, -11, 4, -1],
    [-1, 3, -6, 16, 124, -10, 3, -1], [-1, 2, -5, 13, 125, -8, 3, -1], [-1, 2, -4, 11, 126, -7, 2, -1],
    [0, 1, -3, 8, 126, -6, 2, 0], [0, 1, -2, 6, 127, -5, 1, 0], [0, 1, -2, 4, 127, -3, 1, 0],
    [0, 0, 0, 2, 127, -1, 0, 0], [0, 0, 0, 1, 127, 0, 0, 0], [0, 0, 0, -1, 127, 2, 0, 0], [0, 0, 1, -3, 127, 4, -1, 0],
    [0, 0, 1, -4, 126, 6, -2, 1], [0, 0, 1, -5, 126, 8, -3, 1], [0, 0, 1, -6, 125, 11, -4, 1],
    [0, 0, 1, -7, 124, 13, -4, 1], [0, 0, 2, -8, 123, 15, -5, 1], [0, 0, 2, -9, 122, 18, -6, 1],
    [0, 0, 2, -10, 121, 20, -6, 1], [0, 0, 2, -11, 120, 22, -7, 2], [0, 0, 2, -12, 119, 25, -8, 2],
    [0, 0, 3, -13, 117, 27, -8, 2], [0, 0, 3, -13, 116, 29, -9, 2], [0, 0, 3, -14, 114, 32, -10, 3],
    [0, 0, 3, -15, 113, 35, -10, 2], [0, 0, 3, -15, 111, 37, -11, 3], [0, 0, 3, -16, 109, 40, -11, 3],
    [0, 0, 3, -16, 108, 42, -12, 3], [0, 0, 4, -17, 106, 45, -13, 3], [0, 0, 4, -17, 104, 47, -13, 3],
    [0, 0, 4, -17, 102, 50, -14, 3], [0, 0, 4, -17, 100, 52, -14, 3], [0, 0, 4, -18, 98, 55, -15, 4],
    [0, 0, 4, -18, 96, 58, -15, 3], [0, 0, 4, -18, 94, 60, -16, 4], [0, 0, 4, -18, 91, 63, -16, 4],
    [0, 0, 4, -18, 89, 65, -16, 4], [0, 0, 4, -18, 87, 68, -17, 4], [0, 0, 4, -18, 85, 70, -17, 4],
    [0, 0, 4, -18, 82, 73, -17, 4], [0, 0, 4, -18, 80, 75, -17, 4], [0, 0, 4, -18, 78, 78, -18, 4],
    [0, 0, 4, -17, 75, 80, -18, 4], [0, 0, 4, -17, 73, 82, -18, 4], [0, 0, 4, -17, 70, 85, -18, 4],
    [0, 0, 4, -17, 68, 87, -18, 4], [0, 0, 4, -16, 65, 89, -18, 4], [0, 0, 4, -16, 63, 91, -18, 4],
    [0, 0, 4, -16, 60, 94, -18, 4], [0, 0, 3, -15, 58, 96, -18, 4], [0, 0, 4, -15, 55, 98, -18, 4],
    [0, 0, 3, -14, 52, 100, -17, 4], [0, 0, 3, -14, 50, 102, -17, 4], [0, 0, 3, -13, 47, 104, -17, 4],
    [0, 0, 3, -13, 45, 106, -17, 4], [0, 0, 3, -12, 42, 108, -16, 3], [0, 0, 3, -11, 40, 109, -16, 3],
    [0, 0, 3, -11, 37, 111, -15, 3], [0, 0, 2, -10, 35, 113, -15, 3], [0, 0, 3, -10, 32, 114, -14, 3],
    [0, 0, 2, -9, 29, 116, -13, 3], [0, 0, 2, -8, 27, 117, -13, 3], [0, 0, 2, -8, 25, 119, -12, 2],
    [0, 0, 2, -7, 22, 120, -11, 2], [0, 0, 1, -6, 20, 121, -10, 2], [0, 0, 1, -6, 18, 122, -9, 2],
    [0, 0, 1, -5, 15, 123, -8, 2], [0, 0, 1, -4, 13, 124, -7, 1], [0, 0, 1, -4, 11, 125, -6, 1],
    [0, 0, 1, -3, 8, 126, -5, 1], [0, 0, 1, -2, 6, 126, -4, 1], [0, 0, 0, -1, 4, 127, -3, 1],
    [0, 0, 0, 0, 2, 127, -1, 0], [0, 0, 0, 0, 2, 127, -1, 0],
];
