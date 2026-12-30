//! The orders in which a transform block's coefficients are read (AV1 §9.2 "Scan tables").

use super::size::Size;

/// The places of a block of `w` by `h` by diagonals from the corner on: down a tall block's, up a wide one's, and up and down by
/// turns a square's.
const fn diagonals<const N: usize>(w: usize, h: usize) -> [u16; N] {
    let mut places = [0; N];
    let (mut diagonal, mut i) = (0, 0);
    while diagonal < w + h - 1 {
        let is_down = w < h || w == h && diagonal % 2 == 1;
        let mut step = 0;
        while step <= diagonal {
            let row = if is_down { step } else { diagonal - step };
            let column = diagonal - row;
            if row < h && column < w {
                places[i] = (row * w + column) as u16;
                i += 1;
            }
            step += 1;
        }
        diagonal += 1;
    }
    places
}

static BY_4X4: [u16; 16] = diagonals(4, 4);
static BY_4X8: [u16; 32] = diagonals(4, 8);
static BY_8X4: [u16; 32] = diagonals(8, 4);
static BY_4X16: [u16; 64] = diagonals(4, 16);
static BY_16X4: [u16; 64] = diagonals(16, 4);
static BY_8X8: [u16; 64] = diagonals(8, 8);
static BY_8X16: [u16; 128] = diagonals(8, 16);
static BY_16X8: [u16; 128] = diagonals(16, 8);
static BY_8X32: [u16; 256] = diagonals(8, 32);
static BY_32X8: [u16; 256] = diagonals(32, 8);
static BY_16X16: [u16; 256] = diagonals(16, 16);
static BY_16X32: [u16; 512] = diagonals(16, 32);
static BY_32X16: [u16; 512] = diagonals(32, 16);
static BY_32X32: [u16; 1024] = diagonals(32, 32);

/// The default scan of a transform with sides of 32 at most.
pub fn by_diagonals(size: Size) -> &'static [u16] {
    match (size.w, size.h) {
        (0, 0) => &BY_4X4,
        (0, 1) => &BY_4X8,
        (1, 0) => &BY_8X4,
        (0, 2) => &BY_4X16,
        (2, 0) => &BY_16X4,
        (1, 1) => &BY_8X8,
        (1, 2) => &BY_8X16,
        (2, 1) => &BY_16X8,
        (1, 3) => &BY_8X32,
        (3, 1) => &BY_32X8,
        (2, 2) => &BY_16X16,
        (2, 3) => &BY_16X32,
        (3, 2) => &BY_32X16,
        _ => &BY_32X32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_the_specification_has_them() {
        assert_eq!(
            BY_4X4,
            [0, 1, 4, 8, 5, 2, 3, 6, 9, 12, 13, 10, 7, 11, 14, 15]
        );
        assert_eq!(BY_4X8[..10], [0, 1, 4, 2, 5, 8, 3, 6, 9, 12]);
        assert_eq!(BY_8X4[..10], [0, 8, 1, 16, 9, 2, 24, 17, 10, 3]);
        assert_eq!(BY_32X32[1023], 1023);
    }
}
