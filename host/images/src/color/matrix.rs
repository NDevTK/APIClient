//! 3x3 matrices between linear colours, as skcms computes them.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Matrix(pub [[f32; 3]; 3]);

impl Matrix {
    pub fn finite(self) -> Option<Matrix> {
        let sum: f32 = self.0.iter().flatten().sum();
        sum.is_finite().then_some(self)
    }

    /// `self` after `before`.
    pub fn of(&self, before: &Matrix) -> Matrix {
        let (a, b) = (&self.0, &before.0);
        Matrix(std::array::from_fn(|r| {
            std::array::from_fn(|c| a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c])
        }))
    }

    pub fn on(&self, v: [f32; 3]) -> [f32; 3] {
        self.0.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2])
    }

    pub fn inverse(&self) -> Option<Matrix> {
        let a = |c: usize, r: usize| f64::from(self.0[r][c]);
        let b = [
            a(0, 0) * a(1, 1) - a(0, 1) * a(1, 0),
            a(0, 0) * a(1, 2) - a(0, 2) * a(1, 0),
            a(0, 1) * a(1, 2) - a(0, 2) * a(1, 1),
            a(2, 0),
            a(2, 1),
            a(2, 2),
        ];
        let determinant = b[0] * b[5] - b[1] * b[4] + b[2] * b[3];
        let scale = 1.0 / determinant;
        if determinant == 0.0 || scale.abs() > f64::from(f32::MAX) || !(scale as f32).is_finite() {
            return None;
        }
        let b = b.map(|v| v * scale);
        Matrix([
            [
                (a(1, 1) * b[5] - a(1, 2) * b[4]) as f32,
                (a(1, 2) * b[3] - a(1, 0) * b[5]) as f32,
                (a(1, 0) * b[4] - a(1, 1) * b[3]) as f32,
            ],
            [
                (a(0, 2) * b[4] - a(0, 1) * b[5]) as f32,
                (a(0, 0) * b[5] - a(0, 2) * b[3]) as f32,
                (a(0, 1) * b[3] - a(0, 0) * b[4]) as f32,
            ],
            [b[2] as f32, -b[1] as f32, b[0] as f32],
        ])
        .finite()
    }

    fn diagonal(d: [f32; 3]) -> Matrix {
        Matrix(std::array::from_fn(|r| {
            std::array::from_fn(|c| if r == c { d[r] } else { 0.0 })
        }))
    }

    /// skcms_PrimariesToXYZD50: linear light of these chromaticities, red, green, blue and white, each x and y, to XYZ at D50.
    pub fn of_primaries(p: [f32; 8]) -> Option<Matrix> {
        let [rx, ry, gx, gy, bx, by, wx, wy] = p;
        if p.iter().any(|v| !(0.0..=1.0).contains(v)) || wy == 0.0 {
            return None;
        }
        let primaries = Matrix([
            [rx, gx, bx],
            [ry, gy, by],
            [1.0 - rx - ry, 1.0 - gx - gy, 1.0 - bx - by],
        ]);
        let white = [wx / wy, 1.0, (1.0 - wx - wy) / wy];
        let scaled = primaries.of(&Matrix::diagonal(primaries.inverse()?.on(white)));
        adapt_to_d50(white)?.of(&scaled).finite()
    }
}

/// skcms_AdaptToXYZD50: Bradford's adaptation of `white` to D50.
fn adapt_to_d50(white: [f32; 3]) -> Option<Matrix> {
    const TO_CONES: Matrix = Matrix([
        [0.8951, 0.2664, -0.1614],
        [-0.7502, 1.7135, 0.0367],
        [0.0389, -0.0685, 1.0296],
    ]);
    const FROM_CONES: Matrix = Matrix([
        [0.986_992_9, -0.147_054_3, 0.159_962_7],
        [0.432_305_3, 0.518_360_3, 0.049_291_2],
        [-0.008_528_7, 0.040_042_8, 0.968_486_7],
    ]);
    let from = TO_CONES.on(white);
    let to = TO_CONES.on([0.96422, 1.0, 0.82521]);
    if from.contains(&0.0) {
        return None;
    }
    let scale = Matrix::diagonal(std::array::from_fn(|i| to[i] / from[i]));
    FROM_CONES.of(&scale.of(&TO_CONES)).finite()
}
