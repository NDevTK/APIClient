//! Three boxes over the pixels of a picture, as GaussPass of Skia's `SkBlurEngine.cpp` has them in one pass: down its columns, some of them
//! at once. Along the rows it is the same of the picture turned.

use crate::shadow::Boxes;
use crate::tile::Pixel;

/// So many columns at once, whose sums a processor's nearest memory has.
const COLUMNS: usize = 16;
const LANES: usize = COLUMNS * 4;

/// What a sum is counted in.
trait Sum: Copy + Default + From<u8> {
    fn plus(self, other: Self) -> Self;
    fn less(self, other: Self) -> Self;
    fn wide(self) -> u64;
}

macro_rules! sum {
    ($of:ty) => {
        impl Sum for $of {
            fn plus(self, other: Self) -> Self {
                self.wrapping_add(other)
            }

            fn less(self, other: Self) -> Self {
                self.wrapping_sub(other)
            }

            fn wide(self) -> u64 {
                u64::from(self)
            }
        }
    };
}
sum!(u32);
sum!(u64);

/// A box: its sum over the last rows, and those that it has beside the newest.
struct Pass<S> {
    sum: [S; LANES],
    rows: Vec<[S; LANES]>,
    oldest: usize,
}

impl<S: Sum> Pass<S> {
    fn new(length: usize) -> Pass<S> {
        Pass {
            sum: [S::default(); LANES],
            rows: vec![[S::default(); LANES]; length - 1],
            oldest: 0,
        }
    }

    fn put(&mut self, row: &[S; LANES]) {
        for (sum, own) in self.sum.iter_mut().zip(row) {
            *sum = sum.plus(*own);
        }
    }

    /// The box goes on by a row, whose newest this was.
    fn go(&mut self, row: &[S; LANES]) {
        let oldest = &mut self.rows[self.oldest];
        for (sum, old) in self.sum.iter_mut().zip(oldest.iter()) {
            *sum = sum.less(*old);
        }
        *oldest = *row;
        self.oldest += 1;
        if self.oldest == self.rows.len() {
            self.oldest = 0;
        }
    }
}

fn strip<S: Sum>(
    boxes: &Boxes,
    pixels: &mut [Pixel],
    width: usize,
    columns: std::ops::Range<usize>,
) {
    let mut passes = boxes.lengths().map(Pass::<S>::new);
    let (reach, weight) = (boxes.reach(), boxes.weight());
    let height = pixels.len() / width;
    for y in 0..height + reach {
        let mut row = [S::default(); LANES];
        if y < height {
            let own = &pixels[y * width..][columns.clone()];
            for (to, from) in row.iter_mut().zip(own.as_flattened()) {
                *to = S::from(*from);
            }
        }
        let [first, second, third] = &mut passes;
        first.put(&row);
        second.put(&first.sum);
        third.put(&second.sum);
        if let Some(y) = y.checked_sub(reach) {
            let own = &mut pixels[y * width..][columns.clone()];
            for (to, sum) in own.as_flattened_mut().iter_mut().zip(&third.sum) {
                *to = ((sum.wide() * weight + (1 << 31)) >> 32) as u8;
            }
        }
        third.go(&second.sum);
        second.go(&first.sum);
        first.go(&row);
    }
}

/// Whether the sums of bytes are more than 32 bits hold.
pub(crate) fn is_long(boxes: &Boxes) -> bool {
    boxes.lengths()[0] > 255
}

/// Down the columns of a picture that is `width` wide, above and below which there is nothing.
pub(crate) fn down(boxes: &Boxes, pixels: &mut [Pixel], width: usize) {
    let strip = match is_long(boxes) {
        true => strip::<u64>,
        false => strip::<u32>,
    };
    for left in (0..width).step_by(COLUMNS) {
        strip(boxes, pixels, width, left..(left + COLUMNS).min(width));
    }
}

/// The columns of a picture as its rows.
pub(crate) fn turned(pixels: &[Pixel], width: usize) -> Vec<Pixel> {
    let height = pixels.len() / width;
    let mut to = vec![[0; 4]; pixels.len()];
    for top in (0..height).step_by(COLUMNS) {
        for left in (0..width).step_by(COLUMNS) {
            for y in top..(top + COLUMNS).min(height) {
                let right = (left + COLUMNS).min(width);
                for (x, pixel) in (left..right).zip(&pixels[y * width + left..]) {
                    to[x * height + y] = *pixel;
                }
            }
        }
    }
    to
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It is what three boxes one behind the other are.
    #[test]
    fn one_pass_is_three() {
        for (width, height, sigma) in [(1, 9, 1.0), (17, 40, 2.4), (3, 300, 40.0), (2, 90, 200.0)] {
            let boxes = Boxes::new(sigma);
            let of = |at: usize| std::array::from_fn(|part| ((at * (7 + part * 5)) >> part) as u8);
            let pixels: Vec<Pixel> = (0..width * height).map(of).collect();
            let mut done = pixels.clone();
            down(&boxes, &mut done, width);
            let done = turned(&done, width);
            for (own, wanted) in done
                .chunks(height)
                .zip(turned(&pixels, width).chunks(height))
            {
                for part in 0..4 {
                    let from: Vec<u8> = wanted.iter().map(|pixel| pixel[part]).collect();
                    let row = boxes.row(&from);
                    let own: Vec<u8> = own.iter().map(|pixel| pixel[part]).collect();
                    assert_eq!(own, row[boxes.reach()..][..height], "{sigma}");
                }
            }
        }
    }
}
