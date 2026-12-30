//! §8.5.1 Intra prediction process.

/// What lies around a transform block.
pub struct Edges {
    /// `aboveRow`, from that at the corner on.
    pub above: [u8; 65],
    pub left: [u8; 32],
    /// Whether there is something above and at the left.
    pub has: [bool; 2],
}

/// Round2( a + b, 1 ), and Round2( a + 2 * b + c, 2 ).
#[inline(always)]
fn two(a: u8, b: u8) -> u8 {
    ((u16::from(a) + u16::from(b) + 1) >> 1) as u8
}

#[inline(always)]
fn three(a: u8, b: u8, c: u8) -> u8 {
    ((u16::from(a) + 2 * u16::from(b) + u16::from(c) + 2) >> 2) as u8
}

/// A block of 4 << `size` rows and columns by its mode.
pub fn predict(mode: u8, size: usize, edges: &Edges, to: &mut [u8], stride: usize) {
    match size {
        0 => rows::<4>(mode, edges, to, stride),
        1 => rows::<8>(mode, edges, to, stride),
        2 => rows::<16>(mode, edges, to, stride),
        _ => rows::<32>(mode, edges, to, stride),
    }
}

fn rows<const N: usize>(mode: u8, edges: &Edges, to: &mut [u8], stride: usize) {
    let left: &[u8; N] = edges.left.first_chunk().expect("so many at most");
    let above: &[u8; N] = edges.above[1..].first_chunk().expect("so many at most");
    let corner = edges.above[0];
    let rows = to.chunks_mut(stride).take(N).map(|row| {
        let row: &mut [u8; N] = row.first_chunk_mut().expect("a row of the block");
        row
    });
    // Those that are at the angle of 45 degrees: from the lowest at the left up to the corner, and on to the right. Each is `three` around it.
    let around = || {
        let mut line = [0u8; 65];
        for (to, of) in line.iter_mut().zip(left.iter().rev()) {
            *to = *of;
        }
        line[N..=2 * N].copy_from_slice(&edges.above[..=N]);
        line
    };
    match mode {
        1 => rows.for_each(|row| *row = *above),
        2 => rows.zip(left).for_each(|(row, of)| *row = [*of; N]),
        // D45_PRED, and D63_PRED.
        3 => {
            let mut line = [edges.above[2 * N]; 64];
            for (i, to) in line.iter_mut().enumerate().take(2 * N - 2) {
                let of = &edges.above[i + 1..];
                *to = three(of[0], of[1], of[2]);
            }
            for (y, row) in rows.enumerate() {
                *row = *line[y..].first_chunk().expect("two rows long");
            }
        }
        8 => {
            let mut lines = [[0u8; 48]; 2];
            for i in 0..N + N / 2 - 1 {
                let of = &edges.above[i + 1..];
                lines[0][i] = two(of[0], of[1]);
                lines[1][i] = three(of[0], of[1], of[2]);
            }
            for (y, row) in rows.enumerate() {
                *row = *lines[y % 2][y / 2..]
                    .first_chunk()
                    .expect("more than a row");
            }
        }
        // D135_PRED.
        4 => {
            let of = around();
            let mut line = [0; 64];
            for i in 1..2 * N {
                line[i] = three(of[i - 1], of[i], of[i + 1]);
            }
            for (y, row) in rows.enumerate() {
                *row = *line[N - y..].first_chunk().expect("two rows long");
            }
        }
        // D117_PRED: every other row goes on with those at the left.
        5 => {
            let of = around();
            let mut lines = [[0u8; 48]; 2];
            // The first of a row stands at N / 2 in its line.
            for x in 0..N {
                lines[0][N / 2 + x] = two(of[N + x], of[N + x + 1]);
                lines[1][N / 2 + x] = three(of[N + x - 1], of[N + x], of[N + x + 1]);
            }
            for y in 2..N {
                let i = N - y;
                lines[y % 2][N / 2 - y / 2] = three(of[i], of[i + 1], of[i + 2]);
            }
            for (y, row) in rows.enumerate() {
                let from = &lines[y % 2][N / 2 - y / 2..];
                *row = *from.first_chunk().expect("more than a row");
            }
        }
        // D153_PRED: from the lowest up, two for each, and then the row above.
        6 => {
            let of = around();
            let mut line = [0u8; 96];
            for i in 0..N {
                line[2 * i] = two(of[i], of[i + 1]);
                line[2 * i + 1] = three(of[i], of[i + 1], of[i + 2]);
            }
            for i in 0..N - 2 {
                line[2 * N + i] = three(of[N + i], of[N + i + 1], of[N + i + 2]);
            }
            for (y, row) in rows.enumerate() {
                *row = *line[2 * (N - 1 - y)..]
                    .first_chunk()
                    .expect("three rows long");
            }
        }
        // D207_PRED.
        7 => {
            let last = left[N - 1];
            let mut line = [last; 96];
            for i in 0..N - 1 {
                line[2 * i] = two(left[i], left[i + 1]);
                line[2 * i + 1] = three(left[i], left[i + 1], left[(i + 2).min(N - 1)]);
            }
            for (y, row) in rows.enumerate() {
                *row = *line[2 * y..].first_chunk().expect("three rows long");
            }
        }
        // TM_PRED.
        9 => {
            for (row, left) in rows.zip(left) {
                let by = i16::from(*left) - i16::from(corner);
                for (to, above) in row.iter_mut().zip(above) {
                    *to = (i16::from(*above) + by).clamp(0, 255) as u8;
                }
            }
        }
        // DC_PRED.
        _ => {
            let sum = |of: &[u8; N]| of.iter().map(|of| u32::from(*of)).sum::<u32>();
            let count = N as u32;
            let mean = match edges.has {
                [true, true] => (sum(above) + sum(left) + count) / (2 * count),
                [true, false] => (sum(above) + count / 2) / count,
                [false, true] => (sum(left) + count / 2) / count,
                _ => 128,
            };
            rows.for_each(|row| *row = [mean as u8; N]);
        }
    }
}
