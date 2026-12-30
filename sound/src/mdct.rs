//! The inverse of the modified discrete cosine transform, of some lines or a few times a power of two of them, by a Fourier transform of half as many.

/// A complex number.
pub type Pair = [f32; 2];

pub fn times(a: Pair, b: Pair) -> Pair {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

#[derive(Clone)]
pub struct Mdct {
    /// How many lines go in.
    lines: usize,
    /// exp(-i pi (n + 1/8) / lines)
    turns: Vec<Pair>,
    /// exp(-2 i pi n / (lines / 2)), for half of them.
    roots: Vec<Pair>,
    /// exp(-2 i pi n / odd), for the odd factor that half of the lines have.
    turn: Vec<Pair>,
}

impl Mdct {
    pub fn new(lines: usize) -> Mdct {
        let odd = lines >> lines.trailing_zeros();
        assert!(lines.is_multiple_of(8) && odd <= 15, "{lines} lines");
        let turn = |of: f64| {
            let angle = -std::f64::consts::PI * of / lines as f64;
            [math::cos(angle) as f32, math::sin(angle) as f32]
        };
        Mdct {
            lines,
            turns: (0..lines / 2).map(|n| turn(n as f64 + 0.125)).collect(),
            roots: (0..lines / 4).map(|n| turn(4.0 * n as f64)).collect(),
            turn: (0..odd)
                .map(|n| turn(2.0 * (n * lines / odd) as f64))
                .collect(),
        }
    }

    /// The samples, twice as many as lines: of each the sum of the lines by cos(pi / lines (n + 1/2 + lines / 2) (k + 1/2)), and by `scale`.
    pub fn inverse(&self, from: &[f32], scale: f32, to: &mut [f32]) {
        let (lines, half) = (self.lines, self.lines / 2);
        assert!(from.len() == lines && to.len() == 2 * lines);
        self.fourth(from, scale, |at, of| match at < half {
            true => {
                to[lines + half - 1 - at] = -of;
                to[lines + half + at] = -of;
            }
            false => {
                to[at - half] = of;
                to[lines + half - 1 - at] = -of;
            }
        });
    }

    /// The sums of the lines by cos(pi / lines (n + 1/2) (k + 1/2)), and by `scale`, each with its place.
    pub fn fourth(&self, from: &[f32], scale: f32, mut to: impl FnMut(usize, f32)) {
        let lines = self.lines;
        let mut all: Vec<Pair> = (0..lines / 2)
            .map(|n| {
                let one = [from[2 * n] * scale, from[lines - 1 - 2 * n] * scale];
                times(one, self.turns[n])
            })
            .collect();
        self.fourier(&mut all);
        for (n, (own, turn)) in all.iter().zip(&self.turns).enumerate() {
            let [even, odd] = times(*own, *turn);
            to(2 * n, even);
            to(lines - 1 - 2 * n, -odd);
        }
    }

    fn fourier(&self, all: &mut [Pair]) {
        let count = all.len();
        let shift = usize::BITS - count.trailing_zeros();
        let odd = self.turn.len();
        if odd == 1 {
            for at in 0..count {
                let other = at.reverse_bits() >> shift;
                if at < other {
                    all.swap(at, other);
                }
            }
        } else {
            let from = all.to_vec();
            let groups = count / odd;
            for (at, part) in all.chunks_exact_mut(odd).enumerate() {
                let first = at.reverse_bits() >> shift;
                for (k, to) in part.iter_mut().enumerate() {
                    *to = (0..odd).fold([0.0; 2], |sum, n| {
                        let own = times(from[first + n * groups], self.turn[n * k % odd]);
                        [sum[0] + own[0], sum[1] + own[1]]
                    });
                }
            }
        }
        let mut half = odd;
        while half < count {
            let step = count / 2 / half;
            for part in all.chunks_exact_mut(2 * half) {
                let (low, high) = part.split_at_mut(half);
                for ((low, high), root) in low
                    .iter_mut()
                    .zip(high)
                    .zip(self.roots.iter().step_by(step))
                {
                    let turned = times(*high, *root);
                    let sum = [low[0] + turned[0], low[1] + turned[1]];
                    *high = [low[0] - turned[0], low[1] - turned[1]];
                    *low = sum;
                }
            }
            half *= 2;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_what_the_sum_says() {
        for lines in [8, 32, 128, 120, 240] {
            let from: Vec<f32> = (0..lines)
                .map(|k| ((k * k + 3) % 17) as f32 - 8.0)
                .collect();
            let mut to = vec![0.0; 2 * lines];
            Mdct::new(lines).inverse(&from, 0.5, &mut to);
            for (n, own) in to.iter().enumerate() {
                let sum = |(k, of): (usize, &f32)| {
                    let place = n as f64 + 0.5 + lines as f64 / 2.0;
                    let angle = std::f64::consts::PI / lines as f64 * place * (k as f64 + 0.5);
                    f64::from(*of) * math::cos(angle)
                };
                let wanted: f64 = from.iter().enumerate().map(sum).sum::<f64>() / 2.0;
                assert!(
                    (f64::from(*own) - wanted).abs() < 1e-3,
                    "{lines} {n}: {own} {wanted}"
                );
            }
        }
    }
}
