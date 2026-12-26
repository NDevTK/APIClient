//! RFC 6386 §14.3 "Implementation of the WHT Inversion" and §14.4 "Implementation of the DCT Inversion", with libwebp's shortcuts, which
//! give the same samples.

use super::predict::SIDE;

/// The first coefficients of the sixteen blocks of luma by the ones of their own block.
pub fn means(from: &[i32; 16]) -> [i32; 16] {
    if from[1..].iter().all(|of| *of == 0) {
        return [(from[0] + 3) >> 3; 16];
    }
    let mut half = [0; 16];
    for i in 0..4 {
        let [a, b] = [from[i] + from[12 + i], from[4 + i] + from[8 + i]];
        let [c, d] = [from[4 + i] - from[8 + i], from[i] - from[12 + i]];
        (half[i], half[8 + i]) = (a + b, a - b);
        (half[4 + i], half[12 + i]) = (d + c, d - c);
    }
    let mut to = [0; 16];
    for (row, to) in half
        .as_chunks::<4>()
        .0
        .iter()
        .zip(to.as_chunks_mut::<4>().0)
    {
        let first = row[0] + 3;
        let [a, b] = [first + row[3], row[1] + row[2]];
        let [c, d] = [row[1] - row[2], first - row[3]];
        *to = [a + b, d + c, a - b, d - c].map(|of| i32::from((of >> 3) as i16));
    }
    to
}

/// Adds what a block's coefficients stand for to its samples, the first of them the first of `to`.
pub fn add(from: &[i32; 16], to: &mut [u8]) {
    if from.iter().all(|of| *of == 0) {
        return;
    }
    let more = |of: i32| ((of * 20091) >> 16) + of;
    let less = |of: i32| (of * 35468) >> 16;
    let turn = |[a, b, c, d]: [i32; 4]| {
        let [even, odd] = [a + c, a - c];
        let [low, high] = [less(b) - more(d), more(b) + less(d)];
        [even + high, odd + low, odd - low, even - high]
    };
    let columns = [0, 1, 2, 3].map(|i| turn([from[i], from[4 + i], from[8 + i], from[12 + i]]));
    for y in 0..4 {
        let row = turn([
            columns[0][y] + 4,
            columns[1][y],
            columns[2][y],
            columns[3][y],
        ]);
        for (x, more) in row.into_iter().enumerate() {
            let to = &mut to[y * SIDE + x];
            *to = (i32::from(*to) + (more >> 3)).clamp(0, 255) as u8;
        }
    }
}
