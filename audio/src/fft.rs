//! Fourier transforms of real numbers, of the sizes that are powers of two: blink's `FFTFrame`, which has RustFFT 6.4.1 do the complex
//! half. Each value is rounded where the instructions for AVX and FMA round it there, which nearly every machine has, so what is made of
//! a transform is Chrome's to the bit.

use math::{cos, sin};

/// A complex number: its real and its imaginary part.
type C = [f32; 2];

fn add(a: C, b: C) -> C {
    [a[0] + b[0], a[1] + b[1]]
}

fn sub(a: C, b: C) -> C {
    [a[0] - b[0], a[1] - b[1]]
}

fn neg(a: C) -> C {
    [-a[0], -a[1]]
}

/// `mul_complex`: the first product of each part is fused, by which the two arguments may not be exchanged.
fn mul(a: C, b: C) -> C {
    [
        a[0].mul_add(b[0], -(a[1] * b[1])),
        a[0].mul_add(b[1], a[1] * b[0]),
    ]
}

/// `compute_twiddle`.
fn twiddle(index: usize, size: usize, is_inverse: bool) -> C {
    let angle = -2.0 * std::f64::consts::PI / size as f64 * index as f64;
    let (re, im) = (cos(angle) as f32, sin(angle) as f32);
    [re, if is_inverse { -im } else { im }]
}

/// A complex transform of one size and direction.
#[derive(Clone, Debug)]
struct Complex {
    is_inverse: bool,
    /// The sizes of the columns, the outermost first, and the size of the rows that are left.
    radixes: Vec<usize>,
    /// The turns by a part of a circle, for each number of parts that is asked for.
    twiddles: Vec<Vec<C>>,
}

impl Complex {
    /// The plan that `FftPlannerAvx` makes for a power of two from 8 on.
    fn new(size: usize, is_inverse: bool) -> Complex {
        let power = size.trailing_zeros() as usize;
        assert!(size.is_power_of_two() && power >= 3, "a size that is built");
        let mut radixes = Vec::new();
        let base = match power {
            ..=9 => size,
            _ if power.is_multiple_of(3) => 512,
            _ => 256,
        };
        let mut left = (size / base).trailing_zeros() as usize;
        if left == 0 {
            // The base is all of it.
        } else if left <= 4 {
            radixes.push(1 << left);
        } else {
            if left % 3 == 1 {
                radixes.push(16);
                left -= 4;
            }
            radixes.extend(std::iter::repeat_n(8, left / 3));
            if left % 3 == 2 {
                radixes.push(4);
            }
        }
        // They were pushed from the inside out.
        radixes.reverse();
        let mut sizes = vec![8, 16, 32, size];
        for radix in &radixes {
            sizes.push(sizes.last().expect("the whole") / radix);
        }
        let mut twiddles = vec![Vec::new(); power.max(5) + 1];
        for size in sizes {
            let turn = |index| twiddle(index, size, is_inverse);
            twiddles[size.trailing_zeros() as usize] = (0..size).map(turn).collect();
        }
        Complex {
            is_inverse,
            radixes,
            twiddles,
        }
    }

    /// A turn by a quarter.
    fn turned(&self, a: C) -> C {
        match self.is_inverse {
            false => [a[1], -a[0]],
            true => [-a[1], a[0]],
        }
    }

    fn twiddle(&self, index: usize, size: usize) -> C {
        self.twiddles[size.trailing_zeros() as usize][index]
    }

    /// By an eighth of a turn, and by three.
    fn eighth(&self, a: C) -> C {
        let sum = add(self.turned(a), a);
        sum.map(|part| std::f32::consts::FRAC_1_SQRT_2 * part)
    }

    fn eighths(&self, a: C) -> C {
        let sum = sub(self.turned(a), a);
        sum.map(|part| std::f32::consts::FRAC_1_SQRT_2 * part)
    }

    /// `column_butterfly4`.
    fn four(&self, v: [C; 4]) -> [C; 4] {
        let (m0, m2) = (add(v[0], v[2]), sub(v[0], v[2]));
        let (m1, m3) = (add(v[1], v[3]), self.turned(sub(v[1], v[3])));
        [add(m0, m1), add(m2, m3), sub(m0, m1), sub(m2, m3)]
    }

    /// `column_butterfly8`.
    fn eight(&self, v: [C; 8]) -> [C; 8] {
        let a = self.four([v[0], v[2], v[4], v[6]]);
        let b = self.four([v[1], v[3], v[5], v[7]]);
        let b = [
            b[0],
            self.eighth(b[1]),
            self.turned(b[2]),
            self.eighths(b[3]),
        ];
        std::array::from_fn(|i| match i < 4 {
            true => add(a[i], b[i]),
            false => sub(a[i - 4], b[i - 4]),
        })
    }

    /// `column_butterfly16_loadfn`.
    fn sixteen(&self, v: &[C]) -> [C; 16] {
        let [one, three] = [1, 3].map(|i| self.twiddle(i, 16));
        let of = |i: usize| self.four([v[i], v[i + 4], v[i + 8], v[i + 12]]);
        let (a, mut b, mut c, mut d) = (of(0), of(1), of(2), of(3));
        b = [b[0], mul(b[1], one), self.eighth(b[2]), mul(b[3], three)];
        c = [
            c[0],
            self.eighth(c[1]),
            self.turned(c[2]),
            self.eighths(c[3]),
        ];
        d = [
            d[0],
            mul(d[1], three),
            self.eighths(d[2]),
            mul(d[3], neg(one)),
        ];
        let mut out = [[0.0; 2]; 16];
        for i in 0..4 {
            for (k, value) in self.four([a[i], b[i], c[i], d[i]]).into_iter().enumerate() {
                out[i + 4 * k] = value;
            }
        }
        out
    }

    /// `column_butterfly32_loadfn`.
    fn thirty_two(&self, v: &[C]) -> [C; 32] {
        let w = [1, 2, 3, 5, 6, 7].map(|i| self.twiddle(i, 32));
        let of = |i: usize| self.four([v[i], v[i + 8], v[i + 16], v[i + 24]]);
        let mut m: [[C; 4]; 8] = std::array::from_fn(of);
        let turned = |i: usize| self.turned(w[i]);
        for (of, by) in [
            (1, [w[0], w[1], w[2]]),
            (3, [w[2], w[4], turned(0)]),
            (5, [w[3], turned(1), turned(5)]),
            (7, [w[5], turned(4), neg(w[3])]),
        ] {
            for (k, by) in by.into_iter().enumerate() {
                m[of][k + 1] = mul(m[of][k + 1], by);
            }
        }
        m[2] = [
            m[2][0],
            mul(m[2][1], w[1]),
            self.eighth(m[2][2]),
            mul(m[2][3], w[4]),
        ];
        m[4] = [
            m[4][0],
            self.eighth(m[4][1]),
            self.turned(m[4][2]),
            self.eighths(m[4][3]),
        ];
        m[6] = [
            m[6][0],
            mul(m[6][1], w[4]),
            self.eighths(m[6][2]),
            mul(m[6][3], neg(w[1])),
        ];
        let mut out = [[0.0; 2]; 32];
        for i in 0..4 {
            let row = self.eight(std::array::from_fn(|k| m[k][i]));
            for (k, value) in row.into_iter().enumerate() {
                out[i + 4 * k] = value;
            }
        }
        out
    }

    /// A column of 2, 4, 8, 16 or 32.
    fn column(&self, v: &[C]) -> Vec<C> {
        match *v {
            [a, b] => vec![add(a, b), sub(a, b)],
            [a, b, c, d] => self.four([a, b, c, d]).to_vec(),
            [a, b, c, d, e, f, g, h] => self.eight([a, b, c, d, e, f, g, h]).to_vec(),
            _ if v.len() == 16 => self.sixteen(v).to_vec(),
            _ => self.thirty_two(v).to_vec(),
        }
    }

    /// `Butterfly8Avx`.
    fn of_eight(&self, v: &mut [C]) {
        let low: [C; 4] = std::array::from_fn(|i| add(v[i], v[i + 4]));
        let high: [C; 4] = std::array::from_fn(|i| mul(sub(v[i], v[i + 4]), self.twiddle(i, 8)));
        let (a, b) = (
            [low[0], low[1], high[0], high[1]],
            [low[2], low[3], high[2], high[3]],
        );
        let sum: [C; 4] = std::array::from_fn(|i| add(a[i], b[i]));
        let rest: [C; 4] = std::array::from_fn(|i| match sub(a[i], b[i]) {
            of if i % 2 == 1 => self.turned(of),
            of => of,
        });
        let (left, right) = (
            [sum[0], sum[2], rest[0], rest[2]],
            [sum[1], sum[3], rest[1], rest[3]],
        );
        for i in 0..4 {
            v[i] = add(left[i], right[i]);
            v[i + 4] = sub(left[i], right[i]);
        }
    }

    /// The transform of a row of `base`: columns of as many rows, whose products with the twiddles are taken the other way around than in
    /// `radix`, and then the rows.
    fn of_base(&self, v: &mut [C]) {
        let rows = match v.len() {
            8 => return self.of_eight(v),
            16 | 32 => 4,
            512 => 16,
            _ => 8,
        };
        self.columns(v, rows, mul);
        self.rows(v, rows, |row| {
            let made = self.column(row);
            row.copy_from_slice(&made);
        });
    }

    fn columns(&self, v: &mut [C], rows: usize, by: impl Fn(C, C) -> C) {
        let (size, wide) = (v.len(), v.len() / rows);
        for x in 0..wide {
            let column: Vec<C> = (0..rows).map(|y| v[x + y * wide]).collect();
            for (y, value) in self.column(&column).into_iter().enumerate() {
                v[x + y * wide] = match y {
                    0 => value,
                    y => by(value, self.twiddle(x * y, size)),
                };
            }
        }
    }

    /// Has each row transformed, and lays them out as columns.
    fn rows(&self, v: &mut [C], rows: usize, transform: impl Fn(&mut [C])) {
        let wide = v.len() / rows;
        v.chunks_exact_mut(wide).for_each(transform);
        let old = v.to_vec();
        for (i, value) in old.into_iter().enumerate() {
            v[i % wide * rows + i / wide] = value;
        }
    }

    fn radix(&self, v: &mut [C], radixes: &[usize]) {
        let Some((rows, inner)) = radixes.split_first() else {
            return self.of_base(v);
        };
        self.columns(v, *rows, |value, twiddle| mul(twiddle, value));
        self.rows(v, *rows, |row| self.radix(row, inner));
    }

    fn run(&self, v: &mut [C]) {
        self.radix(v, &self.radixes);
    }
}

/// A transform of so many real numbers, whose parts are packed: `real[0]` is the sum of all, and `imag[0]` that at half the rate.
#[derive(Clone, Debug)]
pub struct Fft {
    size: usize,
    forward: Complex,
    inverse: Complex,
    twiddles: Vec<C>,
}

impl Fft {
    pub fn new(size: usize) -> Fft {
        let half = size / 2;
        let twiddles = (0..half).map(|k| {
            let angle = -2.0 * std::f64::consts::PI * k as f64 / size as f64;
            [(0.5 * cos(angle)) as f32, (0.5 * sin(angle)) as f32]
        });
        Fft {
            size,
            forward: Complex::new(half, false),
            inverse: Complex::new(half, true),
            twiddles: twiddles.collect(),
        }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    /// The work of one, in multiplications.
    pub fn cost(&self) -> u64 {
        self.size as u64 * u64::from(self.size.ilog2()) * 2
    }

    pub fn forward(&self, data: &[f32]) -> [Vec<f32>; 2] {
        let half = self.size / 2;
        let (pairs, _) = data[..self.size].as_chunks::<2>();
        let mut z: Vec<C> = pairs.to_vec();
        self.forward.run(&mut z);
        let [mut real, mut imag] = [vec![0.0; half], vec![0.0; half]];
        (real[0], imag[0]) = (z[0][0] + z[0][1], z[0][0] - z[0][1]);
        for k in 1..half / 2 {
            let (a, b, w) = (z[k], z[half - k], self.twiddles[k]);
            let even = [0.5 * (a[0] + b[0]), 0.5 * (a[1] - b[1])];
            let odd = [a[1] + b[1], -(a[0] - b[0])];
            // num_complex's product, which fuses nothing.
            let odd = [w[0] * odd[0] - w[1] * odd[1], w[0] * odd[1] + w[1] * odd[0]];
            let (first, second) = (add(even, odd), sub(even, odd));
            (real[k], imag[k]) = (first[0], first[1]);
            (real[half - k], imag[half - k]) = (second[0], -second[1]);
        }
        let middle = z[half / 2];
        (real[half / 2], imag[half / 2]) = (middle[0], -middle[1]);
        [real, imag]
    }

    pub fn inverse(&self, real: &[f32], imag: &[f32]) -> Vec<f32> {
        let half = self.size / 2;
        let mut z = vec![[0.0; 2]; half];
        z[0] = [0.5 * (real[0] + imag[0]), 0.5 * (real[0] - imag[0])];
        for k in 1..half / 2 {
            let (a, b) = ([real[k], imag[k]], [real[half - k], -imag[half - k]]);
            let even = add(a, b).map(|part| part * 0.5);
            let (of, w) = (sub(a, b), self.twiddles[k]);
            let w = [w[0], -w[1]];
            let odd = [w[0] * of[0] - w[1] * of[1], w[0] * of[1] + w[1] * of[0]];
            let odd = [-odd[1], odd[0]];
            z[k] = add(even, odd);
            let other = sub(even, odd);
            z[half - k] = [other[0], -other[1]];
        }
        z[half / 2] = [real[half / 2], -imag[half / 2]];
        self.inverse.run(&mut z);
        let scale = 1.0 / half as f32;
        z.into_iter().flatten().map(|part| part * scale).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against the sum that a transform is, of numbers without a pattern.
    #[test]
    fn it_is_the_transform() {
        for size in [16, 32, 64, 128, 256, 512, 1024, 2048, 4096, 8192, 16384] {
            let data: Vec<f32> = (0..size)
                .map(|i| ((i * i * 7919 + 13 * i) % 1009) as f32 / 1009.0 - 0.5)
                .collect();
            let fft = Fft::new(size);
            let [real, imag] = fft.forward(&data);
            for k in [1, 2, 3, 5, size / 4, size / 2 - 1] {
                let (mut re, mut im) = (0.0, 0.0);
                for (i, v) in data.iter().enumerate() {
                    let at = (i * k % size) as f64 / size as f64;
                    let angle = -2.0 * std::f64::consts::PI * at;
                    re += f64::from(*v) * angle.cos();
                    im += f64::from(*v) * angle.sin();
                }
                let near = |a: f32, b: f64| (f64::from(a) - b).abs() < 1e-3;
                assert!(near(real[k], re) && near(imag[k], im), "{size} at {k}");
            }
            let back = fft.inverse(&real, &imag);
            let same = back.iter().zip(&data).all(|(a, b)| (a - b).abs() < 1e-5);
            assert!(same, "{size} back");
        }
    }
}
