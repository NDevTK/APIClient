//! css-transforms-2 §4.1.1 3D Rendering Contexts: the planes that share a space are drawn from the one that is furthest away to the nearest,
//! and those that go through each other in the parts that they cut each other into. As Chrome 159 does it by viz/service/display/bsp_tree.cc and
//! draw_polygon.cc: the first plane of a row parts the others, and each side is parted by its own first.

use crate::path::{Path, Point, Rect};

/// A point behind the map to the screen, with its depth: the greater, the nearer.
type Spot = [f64; 3];

/// Nearer than this a point is in a plane: draw_polygon.cc, split_threshold.
const NEAR: f64 = 0.05;

/// What is nearer to the eye than this is behind it: see `projective`.
const NEAREST: f64 = 1.0 / 16384.0;

/// A rectangle, or a part of one, where it is in the space.
#[derive(Clone, PartialEq, Debug)]
struct Face {
    /// Its place in the order of the page.
    number: usize,
    spots: Vec<Spot>,
    /// Which way its front looks. Of no certain length.
    normal: Spot,
    is_cut: bool,
}

/// What is drawn of a plane at its turn.
#[derive(Clone, PartialEq, Debug)]
pub struct Piece {
    /// Which one it is of.
    pub plane: usize,
    /// The part of the screen that this one is seen in, where others cut it into several.
    pub within: Option<Path>,
}

/// The planes of a space that are being put in their order. A page chooses how many there are.
#[derive(Default, Debug)]
pub struct Space {
    /// Rows of faces that nothing of another comes between, the next one the last.
    rows: Vec<Vec<Face>>,
    pub pieces: Vec<Piece>,
}

fn less(a: Spot, b: Spot) -> Spot {
    std::array::from_fn(|at| a[at] - b[at])
}

fn product(a: Spot, b: Spot) -> f64 {
    (0..3).map(|at| a[at] * b[at]).sum()
}

fn cross(a: Spot, b: Spot) -> Spot {
    std::array::from_fn(|at| {
        let (next, last) = ((at + 1) % 3, (at + 2) % 3);
        a[next] * b[last] - a[last] * b[next]
    })
}

impl Face {
    /// None where nothing of it is before the eye, or where it is seen from its side alone.
    fn new(number: usize, columns: &[[f64; 4]; 4], of: Rect) -> Option<Face> {
        let corners = [
            [of.left, of.top],
            [of.right, of.top],
            [of.right, of.bottom],
            [of.left, of.bottom],
        ];
        let corners = corners.map(|[x, y]| -> [f64; 4] {
            let [x, y] = [x, y].map(f64::from);
            std::array::from_fn(|row| columns[0][row] * x + columns[1][row] * y + columns[3][row])
        });
        let mut spots = Vec::with_capacity(5);
        let mut put = |[x, y, z, by]: [f64; 4]| spots.push([x / by, y / by, z / by]);
        for (at, from) in corners.iter().enumerate() {
            let to = &corners[(at + 1) % 4];
            let [is_in, is_next_in] = [from, to].map(|of| of[3] >= NEAREST);
            if is_in {
                put(*from);
            }
            if is_in != is_next_in {
                let part = (NEAREST - from[3]) / (to[3] - from[3]);
                put(std::array::from_fn(|i| from[i] + (to[i] - from[i]) * part));
            }
        }
        // By Newell's sum, which no three corners in a line make nothing of.
        let sides = (0..spots.len()).map(|at| cross(spots[at], spots[(at + 1) % spots.len()]));
        let normal = sides.fold([0.0; 3], |all, of| std::array::from_fn(|i| all[i] + of[i]));
        let long = product(normal, normal).sqrt();
        (long > 0.0 && long.is_finite()).then(|| Face {
            number,
            spots,
            normal: normal.map(|of| of / long),
            is_cut: false,
        })
    }

    /// How far a point is before the front of its plane.
    fn before(&self, spot: Spot) -> f64 {
        match product(self.normal, less(spot, self.spots[0])) {
            far if far.abs() <= NEAR => 0.0,
            far => far,
        }
    }

    /// Puts another face, or its two parts, before and behind this one, or beside it in the same plane.
    fn part(&self, other: Face, sides: &mut Sides) {
        let all: Vec<f64> = other.spots.iter().map(|of| self.before(*of)).collect();
        let [is_before, is_behind] = [
            all.iter().any(|of| *of > 0.0),
            all.iter().any(|of| *of < 0.0),
        ];
        match (is_before, is_behind) {
            (false, false) => sides.beside.push(other),
            (true, false) => sides.before.push(other),
            (false, true) => sides.behind.push(other),
            (true, true) => {
                let of = |sign: f64| Face {
                    spots: half(&other.spots, &all, sign),
                    is_cut: true,
                    ..other
                };
                sides.before.push(of(1.0));
                sides.behind.push(of(-1.0));
            }
        }
    }

    /// All of it, or its parts of four corners at most, as DrawPolygon::ToQuads2D has them, each of which is drawn by itself.
    fn pieces(self) -> Vec<Piece> {
        let plane = self.number;
        if !self.is_cut {
            return vec![Piece {
                plane,
                within: None,
            }];
        }
        let point = |[x, y, _]: Spot| Point::new(x as f32, y as f32);
        let quads = self.spots[1..]
            .windows(3.min(self.spots.len() - 1))
            .step_by(2);
        let last = (self.spots.len() % 2 == 1).then(|| &self.spots[self.spots.len() - 2..]);
        let last = last.filter(|_| self.spots.len() > 3);
        let quads = quads.chain(last).map(|corners| {
            let mut path = Path::new();
            path.move_to(point(self.spots[0]));
            corners
                .iter()
                .for_each(|corner| path.line_to(point(*corner)));
            path.close();
            Piece {
                plane,
                within: Some(path),
            }
        });
        quads.collect()
    }
}

/// The part of a face whose points have distances of this sign, from where its sides come to it on.
fn half(spots: &[Spot], far: &[f64], sign: f64) -> Vec<Spot> {
    let count = spots.len();
    let is_in = |at: usize| far[at % count] * sign > 0.0;
    // It is convex, so its sides come there once and leave it once.
    let first = (0..count).find(|at| !is_in(*at) && is_in(at + 1));
    let first = first.expect("it has points on both sides");
    let between = |at: usize| {
        let (from, to) = (at % count, (at + 1) % count);
        let part = far[from] / (far[from] - far[to]);
        std::array::from_fn(|i| spots[from][i] + (spots[to][i] - spots[from][i]) * part)
    };
    let last = (first + 1..).take_while(|at| is_in(*at)).last();
    let last = last.expect("the next one is there");
    let own = (first + 1..=last).map(|at| spots[at % count]);
    let all = [between(first)]
        .into_iter()
        .chain(own)
        .chain([between(last)]);
    all.collect()
}

/// The others by where they are to one.
#[derive(Default)]
struct Sides {
    before: Vec<Face>,
    behind: Vec<Face>,
    /// In its plane.
    beside: Vec<Face>,
}

impl Space {
    /// Each plane is a rectangle and the matrix, by columns, that leads from it to the screen and its depth, in the order of the page.
    pub fn new<'m>(planes: impl IntoIterator<Item = (&'m [[f64; 4]; 4], Rect)>) -> Space {
        let all = planes.into_iter().enumerate();
        let all = all.filter_map(|(number, (matrix, of))| Face::new(number, matrix, of));
        Space {
            rows: vec![all.collect()],
            pieces: Vec::new(),
        }
    }

    /// Goes on by one plane. How many others were looked at for it, or none where all are in their order.
    pub fn step(&mut self) -> Option<usize> {
        let mut row = self.rows.pop()?.into_iter();
        let Some(first) = row.next() else {
            return Some(0);
        };
        let (count, mut sides) = (row.len(), Sides::default());
        row.for_each(|other| first.part(other, &mut sides));
        let Sides {
            before,
            behind,
            beside,
        } = sides;
        // What is further away is drawn first: behind its front where that looks this way.
        let (far, near) = match first.normal[2] > 0.0 {
            true => (behind, before),
            false => (before, behind),
        };
        // Those of one plane go in the order of the page, in which each row is.
        let own = [first].into_iter().chain(beside);
        let own = own.map(|face| vec![face]);
        let rows = [far].into_iter().chain(own).chain([near]);
        let rows: Vec<Vec<Face>> = rows.collect();
        self.rows.extend(rows.into_iter().rev());
        self.settle();
        Some(count)
    }

    /// Has the rows of one face at the end be pieces.
    fn settle(&mut self) {
        while self.rows.last().is_some_and(|row| row.len() < 2) {
            let row = self.rows.pop().expect("just seen");
            self.pieces.extend(row.into_iter().flat_map(Face::pieces));
        }
    }
}
