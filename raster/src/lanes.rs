//! Numbers of several pixels beside each other, which a processor computes in few steps.

pub type Lanes<const N: usize> = [f32; N];

#[inline(always)]
pub fn lanes<const N: usize>(mut of: impl FnMut(usize) -> f32) -> Lanes<N> {
    let mut all = [0.0; N];
    for (i, v) in all.iter_mut().enumerate() {
        *v = of(i);
    }
    all
}

/// Multiplies and adds with one rounding: Skia's numbers come from processors that do.
///
/// The sum of 64 bits is rounded a second time to 32, which is wrong only where it lies in the middle of two of those. If one of
/// several does, `is_unsure` says so and the pixels are computed again, each alone. Then the last bit of the sum is set where
/// something of it is lost, and the second rounding is right.
#[derive(Default)]
pub struct Once {
    pub is_unsure: bool,
}

impl Once {
    #[inline(always)]
    pub fn fused<const N: usize>(&mut self, a: &Lanes<N>, b: &Lanes<N>, c: &Lanes<N>) -> Lanes<N> {
        if N == 1 {
            return [alone(a[0], b[0], c[0]); N];
        }
        let mut unsure = 0;
        let all = lanes(|i| {
            let sum = f64::from(a[i]) * f64::from(b[i]) + f64::from(c[i]);
            unsure |= u32::from(sum.to_bits() as u32 & ((1 << 29) - 1) == 1 << 28);
            sum as f32
        });
        self.is_unsure |= unsure != 0;
        all
    }
}

/// The same of one pixel.
pub fn alone(a: f32, b: f32, c: f32) -> f32 {
    let (product, c) = (f64::from(a) * f64::from(b), f64::from(c));
    let sum = product + c;
    let part = sum - product;
    let lost = (product - (sum - part)) + (c - part);
    if lost == 0.0 || lost.is_nan() || sum.to_bits() & 1 == 1 {
        return sum as f32;
    }
    let bits = sum.to_bits();
    let is_beyond = (lost > 0.0) == (sum > 0.0);
    f64::from_bits(if is_beyond { bits + 1 } else { bits - 1 }) as f32
}
