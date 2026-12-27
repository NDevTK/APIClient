//! css-transforms-2 §13 Interpolation of Matrices: a matrix taken apart into what moves, turns, slants and scales, each of which goes
//! from one to the other by itself.

use crate::transform::Matrix;

type Row = [f64; 3];

/// §13.1.1 Decomposing a 3D matrix.
struct Parts {
    shift: Row,
    scale: Row,
    /// Of x and y, x and z, and y and z.
    skew: Row,
    perspective: [f64; 4],
    /// "Quaternion": x, y, z and w.
    turn: [f64; 4],
}

fn dot<const N: usize>(a: [f64; N], b: [f64; N]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

fn combined(a: Row, b: Row, by: f64) -> Row {
    [0, 1, 2].map(|i: usize| a[i] + b[i] * by)
}

fn mixed<const N: usize>(from: [f64; N], to: [f64; N], share: f64) -> [f64; N] {
    std::array::from_fn(|i| from[i] * (1.0 - share) + to[i] * share)
}

/// How long it is, and it as long as one.
fn normal(row: Row) -> (f64, Row) {
    let long = dot(row, row).sqrt();
    (
        long,
        if long == 0.0 {
            row
        } else {
            row.map(|side| side / long)
        },
    )
}

fn cross(a: Row, b: Row) -> Row {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The columns of the inverse of a map without a perspective, or none where it is flat.
fn inverted([x, y, z]: [Row; 3], shift: Row) -> Option<([Row; 3], Row)> {
    let volume = dot(x, cross(y, z));
    if volume == 0.0 || !volume.is_finite() {
        return None;
    }
    let rows = [cross(y, z), cross(z, x), cross(x, y)].map(|row| row.map(|side| side / volume));
    let columns = [0, 1, 2].map(|c: usize| rows.map(|row| row[c]));
    let back = rows.map(|row| -dot(row, shift));
    Some((columns, back))
}

impl Parts {
    fn of(matrix: &Matrix) -> Option<Parts> {
        let by = matrix.0[3][3];
        if by == 0.0 {
            return None;
        }
        let all = matrix.0.map(|column| column.map(|side| side / by));
        let row = |c: usize| [all[c][0], all[c][1], all[c][2]];
        let (mut rows, shift) = ([row(0), row(1), row(2)], row(3));
        let (back, moved) = inverted(rows, shift)?;
        let right = [all[0][3], all[1][3], all[2][3]];
        let perspective = match right == [0.0; 3] {
            true => [0.0, 0.0, 0.0, 1.0],
            false => {
                // The last row of the matrix behind the inverse of the rest.
                let [x, y, z] = back.map(|column| dot(right, column));
                [x, y, z, dot(right, moved) + 1.0]
            }
        };
        let (mut scale, mut skew) = ([0.0; 3], [0.0; 3]);
        (scale[0], rows[0]) = normal(rows[0]);
        skew[0] = dot(rows[0], rows[1]);
        rows[1] = combined(rows[1], rows[0], -skew[0]);
        (scale[1], rows[1]) = normal(rows[1]);
        skew[0] /= scale[1];
        skew[1] = dot(rows[0], rows[2]);
        rows[2] = combined(rows[2], rows[0], -skew[1]);
        skew[2] = dot(rows[1], rows[2]);
        rows[2] = combined(rows[2], rows[1], -skew[2]);
        (scale[2], rows[2]) = normal(rows[2]);
        skew[1] /= scale[2];
        skew[2] /= scale[2];
        if dot(rows[0], cross(rows[1], rows[2])) < 0.0 {
            scale = scale.map(|side| -side);
            rows = rows.map(|row| row.map(|side| -side));
        }
        let [x, y, z] = [rows[0][0], rows[1][1], rows[2][2]];
        let half = |sum: f64| 0.5 * (1.0 + sum).max(0.0).sqrt();
        let signed = |side: f64, by: f64| if by < 0.0 { -side } else { side };
        Some(Parts {
            shift,
            scale,
            skew,
            perspective,
            turn: [
                signed(half(x - y - z), rows[1][2] - rows[2][1]),
                signed(half(y - x - z), rows[2][0] - rows[0][2]),
                signed(half(z - x - y), rows[0][1] - rows[1][0]),
                half(x + y + z),
            ],
        })
    }

    /// §13.1.3 Recomposing to a 3D matrix.
    fn whole(&self) -> Matrix {
        let mut own = Matrix::IDENTITY;
        for (column, side) in own.0.iter_mut().zip(self.perspective) {
            column[3] = side;
        }
        let [x, y, z] = self.shift;
        own = own.after(&Matrix::shift([x, y, z]));
        own = own.after(&turning(self.turn));
        for (at, (column, row)) in [(2, (2, 1)), (1, (2, 0)), (0, (1, 0))] {
            let mut slant = Matrix::IDENTITY;
            slant.0[column][row] = self.skew[at];
            own = own.after(&slant);
        }
        own.after(&Matrix::scale(self.scale))
    }
}

fn turning([x, y, z, w]: [f64; 4]) -> Matrix {
    let mut own = Matrix::IDENTITY;
    let columns = [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + z * w),
            2.0 * (x * z - y * w),
        ],
        [
            2.0 * (x * y - z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z + x * w),
        ],
        [
            2.0 * (x * z + y * w),
            2.0 * (y * z - x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ];
    for (column, new) in own.0.iter_mut().zip(columns) {
        column[..3].copy_from_slice(&new);
    }
    own
}

/// The turn of one behind the other.
pub fn both([x, y, z, w]: [f64; 4], [a, b, c, d]: [f64; 4]) -> [f64; 4] {
    [
        w * a + x * d + y * c - z * b,
        w * b - x * c + y * d + z * a,
        w * c + x * b - y * a + z * d,
        w * d - x * a - y * b - z * c,
    ]
}

/// "Spherical linear interpolation", the short way round as Blink takes it.
pub fn turned(from: [f64; 4], to: [f64; 4], share: f64) -> [f64; 4] {
    let product = dot(from, to);
    let to = if product < 0.0 {
        to.map(|side| -side)
    } else {
        to
    };
    let product = product.abs().min(1.0);
    if product == 1.0 {
        return from;
    }
    let angle = math::acos(product);
    let by = math::sin(share * angle) / (1.0 - product * product).sqrt();
    let own = math::cos(share * angle) - product * by;
    std::array::from_fn(|i| from[i] * own + to[i] * by)
}

/// css-transforms-2 §15: the parts of the second put to those of the first, where a scale of 1 does nothing, or none where one of the two is
/// flat.
pub fn accumulated(from: &Matrix, to: &Matrix) -> Option<Matrix> {
    let (from, to) = (Parts::of(from)?, Parts::of(to)?);
    let [.., whole] = to.perspective;
    let mut perspective: [f64; 4] =
        std::array::from_fn(|i| from.perspective[i] + to.perspective[i]);
    perspective[3] = from.perspective[3] + whole - 1.0;
    let own = Parts {
        shift: combined(from.shift, to.shift, 1.0),
        scale: combined(from.scale, to.scale, 1.0).map(|side| side - 1.0),
        skew: combined(from.skew, to.skew, 1.0),
        perspective,
        turn: both(from.turn, to.turn),
    };
    Some(own.whole())
}

/// Between two matrices, or none where one of them is flat.
pub fn between(from: &Matrix, to: &Matrix, share: f64) -> Option<Matrix> {
    let (from, to) = (Parts::of(from)?, Parts::of(to)?);
    let own = Parts {
        shift: mixed(from.shift, to.shift, share),
        scale: mixed(from.scale, to.scale, share),
        skew: mixed(from.skew, to.skew, share),
        perspective: mixed(from.perspective, to.perspective, share),
        turn: turned(from.turn, to.turn, share),
    };
    Some(own.whole())
}
