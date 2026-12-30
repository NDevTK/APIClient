//! css-transforms-1 §11 Mathematical Description of Transform Functions, and those of css-transforms-2 §7: the matrix of a list of them,
//! and the one that a box is drawn and measured by.
//!
//! Residual. Not covered: `transform-box`. The next diff builds: the reference box by layout's fragment. Absence shows as: a box with a border
//! and `transform-box: content-box` that turns around another point than in Chrome.

use crate::grammar::Grammar;
use crate::keywords::kw;
use crate::numeric::Unit;
use crate::style::{Computed, Style};
use crate::value::{Item, Values};

/// By columns, as `matrix3d()` names them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Matrix(pub [[f64; 4]; 4]);

/// What a matrix does to the plane, seen from in front of it: by columns, of which the third is the shift, and with what a point is divided
/// by as the last row.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Flat(pub [[f64; 3]; 3]);

/// A length in percent of the box, or a number with its unit.
pub(crate) enum Argument<'a> {
    Number(f64, Unit),
    /// One that waits for the size of the box.
    Calculation(&'a Values, &'a [Item]),
    None,
}

impl Argument<'_> {
    /// In pixels, of which a hundred percent are so many. Percentages are single floats as Blink has them.
    pub(crate) fn length(&self, whole: f64) -> f64 {
        match self {
            Argument::Number(of, Unit::Percent) => f64::from(whole as f32 * *of as f32 / 100.0_f32),
            Argument::Number(of, _) => *of,
            Argument::Calculation(values, items) => Computed::length_of(values, items, whole),
            Argument::None => 0.0,
        }
    }

    /// A number or a share of one, or an angle.
    pub(crate) fn number(&self) -> f64 {
        match self {
            Argument::Number(of, Unit::Percent) => of / 100.0,
            _ => self.length(1.0),
        }
    }
}

/// The items up to each comma, or each one by itself, with those that they hold.
pub(crate) fn arguments<'a>(values: &'a Values, items: &'a [Item]) -> Vec<Argument<'a>> {
    let (mut all, mut at) = (Vec::new(), 0);
    while let Some(item) = items.get(at) {
        let len = match item {
            Item::Function(_, len) | Item::Calc(len) => 1 + *len as usize,
            _ => 1,
        };
        let own = &items[at..at + len];
        at += len;
        all.push(match (item, values.number(*item)) {
            (Item::Comma, _) => continue,
            (_, Some((of, unit))) => Argument::Number(of, unit),
            (Item::Keyword(_), _) => Argument::None,
            _ => Argument::Calculation(values, own),
        });
    }
    all
}

/// The sine and the cosine, exact at each quarter of a turn as Blink has them.
fn turned(degrees: f64) -> [f64; 2] {
    let quarters = degrees / 90.0;
    if quarters.fract() == 0.0 {
        return match quarters.rem_euclid(4.0) as i32 {
            0 => [0.0, 1.0],
            1 => [1.0, 0.0],
            2 => [0.0, -1.0],
            _ => [-1.0, 0.0],
        };
    }
    let angle = degrees.to_radians();
    [math::sin(angle), math::cos(angle)]
}

/// The determinant of some columns in the rows that are named, of which there are as many.
fn size(columns: &[[f64; 4]], rows: &[usize]) -> f64 {
    let [first, others @ ..] = columns else {
        return 1.0;
    };
    let each = rows.iter().enumerate().map(|(at, row)| {
        let left: Vec<usize> = rows.iter().copied().filter(|of| of != row).collect();
        let sign = if at % 2 == 0 { 1.0 } else { -1.0 };
        sign * first[*row] * size(others, &left)
    });
    each.sum()
}

impl Matrix {
    pub const IDENTITY: Matrix = Matrix::scale([1.0; 3]);

    pub(crate) const fn scale([x, y, z]: [f64; 3]) -> Matrix {
        Matrix([
            [x, 0.0, 0.0, 0.0],
            [0.0, y, 0.0, 0.0],
            [0.0, 0.0, z, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }

    pub fn shift([x, y, z]: [f64; 3]) -> Matrix {
        let mut own = Matrix::IDENTITY;
        own.0[3] = [x, y, z, 1.0];
        own
    }

    /// Of `matrix()`.
    fn plane([a, b, c, d, e, f]: [f64; 6]) -> Matrix {
        let mut own = Matrix::shift([e, f, 0.0]);
        [own.0[0][0], own.0[0][1], own.0[1][0], own.0[1][1]] = [a, b, c, d];
        own
    }

    /// `rotate3d()`: nothing turns around no axis.
    pub fn turn(axis: [f64; 3], degrees: f64) -> Matrix {
        let long = axis.iter().map(|side| side * side).sum::<f64>().sqrt();
        if long == 0.0 {
            return Matrix::IDENTITY;
        }
        let axis = axis.map(|side| side / long);
        let [sin, cos] = turned(degrees);
        if axis == [0.0, 0.0, 1.0] {
            return Matrix::plane([cos, sin, -sin, cos, 0.0, 0.0]);
        }
        let mut own = Matrix::IDENTITY;
        for column in 0..3 {
            for row in 0..3 {
                let both = axis[column] * axis[row] * (1.0 - cos);
                own.0[column][row] = both
                    + match (row + 3 - column) % 3 {
                        0 => cos,
                        1 => axis[3 - column - row] * sin,
                        _ => -axis[3 - column - row] * sin,
                    };
            }
        }
        own
    }

    /// The map that does `first` and then this one.
    pub fn after(&self, first: &Matrix) -> Matrix {
        Matrix(first.0.map(|column| {
            [0, 1, 2, 3].map(|row: usize| (0..4).map(|k| self.0[k][row] * column[k]).sum())
        }))
    }

    /// The same for what has its origin at a place.
    pub fn at(&self, [x, y, z]: [f64; 3]) -> Matrix {
        Matrix::shift([x, y, z])
            .after(self)
            .after(&Matrix::shift([-x, -y, -z]))
    }

    /// Whether `matrix()` says it: css-transforms-2 §9 "Serialization of the computed value of <transform-list>".
    pub fn is_plane(&self) -> bool {
        let [x, y, z, shift] = self.0;
        [x[2], x[3], y[2], y[3], z[0], z[1], z[3], shift[2]] == [0.0; 8]
            && [z[2], shift[3]] == [1.0; 2]
    }

    /// §6.2 Backface-visibility: whether the back of the plane is seen, as Blink's TransformationMatrix::IsBackFaceVisible has it. A plane
    /// that is seen from its side alone shows neither.
    pub fn shows_back(&self) -> bool {
        let m = &self.0;
        size(m, &[0, 1, 2, 3]) * size(&[m[0], m[1], m[3]], &[0, 1, 3]) < 0.0
    }

    /// css-transforms-1 §3: whether there is a way back, without which nothing of the box is displayed.
    pub fn is_invertible(&self) -> bool {
        let size = size(&self.0, &[0, 1, 2, 3]);
        size != 0.0 && size.is_finite()
    }

    pub fn flat(&self) -> Flat {
        let [x, y, _, shift] = self.0;
        // One that is as far away everywhere is only made smaller by that.
        let far = match [x[3], y[3]] == [0.0; 2] && shift[3] > 0.0 {
            true => shift[3],
            false => 1.0,
        };
        Flat([x, y, shift].map(|column| [column[0] / far, column[1] / far, column[3] / far]))
    }

    /// The matrix of one function for a box of a size.
    pub(crate) fn function(name: &str, all: &[Argument<'_>], [width, height]: [f64; 2]) -> Matrix {
        let none = &Argument::None;
        let at = |i: usize| all.get(i).unwrap_or(none);
        let or = |i: usize, default: f64| all.get(i).map_or(default, Argument::number);
        let slant = |i: usize| math::tan(or(i, 0.0).to_radians());
        let along = [1.0, 0.0, 0.0];
        match name {
            "matrix" => Matrix::plane([0, 1, 2, 3, 4, 5].map(|i| or(i, 0.0))),
            "matrix3d" => Matrix([0, 4, 8, 12].map(|c| [0, 1, 2, 3].map(|r| or(c + r, 0.0)))),
            "translate" | "translate3d" => {
                Matrix::shift([at(0).length(width), at(1).length(height), at(2).length(0.0)])
            }
            "translateX" => Matrix::shift([at(0).length(width), 0.0, 0.0]),
            "translateY" => Matrix::shift([0.0, at(0).length(height), 0.0]),
            "translateZ" => Matrix::shift([0.0, 0.0, at(0).length(0.0)]),
            "scale" | "scale3d" => Matrix::scale([or(0, 1.0), or(1, or(0, 1.0)), or(2, 1.0)]),
            "scaleX" => Matrix::scale([or(0, 1.0), 1.0, 1.0]),
            "scaleY" => Matrix::scale([1.0, or(0, 1.0), 1.0]),
            "scaleZ" => Matrix::scale([1.0, 1.0, or(0, 1.0)]),
            "rotate" | "rotateZ" => Matrix::turn([0.0, 0.0, 1.0], or(0, 0.0)),
            "rotateX" => Matrix::turn(along, or(0, 0.0)),
            "rotateY" => Matrix::turn([0.0, 1.0, 0.0], or(0, 0.0)),
            "rotate3d" => Matrix::turn([0, 1, 2].map(|i| or(i, 0.0)), or(3, 0.0)),
            "skew" => Matrix::plane([1.0, slant(1), slant(0), 1.0, 0.0, 0.0]),
            "skewX" => Matrix::plane([1.0, 0.0, slant(0), 1.0, 0.0, 0.0]),
            "skewY" => Matrix::plane([1.0, slant(0), 0.0, 1.0, 0.0, 0.0]),
            "perspective" => {
                let mut own = Matrix::IDENTITY;
                if !matches!(at(0), Argument::None) {
                    // §7.1: less than a pixel is one.
                    own.0[2][3] = -1.0 / at(0).length(0.0).max(1.0);
                }
                own
            }
            name => unreachable!("{name} is no transform function"),
        }
    }

    /// The matrix of a computed `transform`, or none where it is `none`.
    pub fn of(value: &Computed, size: [f64; 2]) -> Option<Matrix> {
        Matrix::of_items(value.values(), value.items(), size)
    }

    pub(crate) fn of_items(values: &Values, items: &[Item], size: [f64; 2]) -> Option<Matrix> {
        let (names, mut at) = (&Grammar::get().keywords, 0);
        let mut whole = None;
        while let Some(Item::Function(name, len)) = items.get(at) {
            let own = &items[at + 1..][..*len as usize];
            at += 1 + own.len();
            let own = arguments(values, own);
            let own = Matrix::function(names.name(*name), &own, size);
            whole = Some(whole.map_or(own, |whole: Matrix| whole.after(&own)));
        }
        whole
    }
}

/// css-transforms-2 §3.1 Current Transformation Matrix: that of a box of a size, from its own corner. None for one that says none.
pub fn of(style: &Style, size: [f64; 2]) -> Option<Matrix> {
    let some = |name: &str| Some(style.named(name)).filter(|value| !value.is(kw::NONE));
    let function = |name: &str, value: &Computed| {
        let all = arguments(value.values(), value.items());
        Matrix::function(name, &all, size)
    };
    let all = [
        some("translate").map(|value| function("translate3d", value)),
        some("rotate").map(rotated),
        some("scale").map(|value| function("scale3d", value)),
        Matrix::of(style.named("transform"), size),
    ];
    let whole = all.into_iter().flatten();
    let whole = whole.reduce(|whole, own| whole.after(&own));
    whole.map(|whole| whole.at(origin(style, size)))
}

/// css-transforms-2 §6.1 `perspective`: what a box of a size does to what is in its space, from its own corner. None for `none`.
pub fn perspective(style: &Style, size: [f64; 2]) -> Option<Matrix> {
    let value = style.named("perspective");
    if value.is(kw::NONE) {
        return None;
    }
    let far = arguments(value.values(), value.items());
    let origin = style.named("perspective-origin");
    let origin = arguments(origin.values(), origin.items());
    let place = |axis: usize| origin.get(axis).map_or(0.0, |of| of.length(size[axis]));
    let at = [place(0), place(1), 0.0];
    let own = Matrix::function("perspective", &far, size);
    Some(own.at(at))
}

/// css-transforms-1 §5 The transform-origin property: the place, from the corner of the box.
pub fn origin(style: &Style, size: [f64; 2]) -> [f64; 3] {
    let origin = style.named("transform-origin");
    let origin = arguments(origin.values(), origin.items());
    let place = |axis: usize, whole: f64| origin.get(axis).map_or(0.0, |of| of.length(whole));
    [place(0, size[0]), place(1, size[1]), place(2, 0.0)]
}

/// css-transforms-2 §5, `rotate`: an angle, behind an axis by its name or its numbers.
fn rotated(value: &Computed) -> Matrix {
    let (names, items) = (&Grammar::get().keywords, value.items());
    let numbers: Vec<f64> = arguments(value.values(), items)
        .iter()
        .filter(|of| !matches!(of, Argument::None))
        .map(Argument::number)
        .collect();
    let named = items.iter().find_map(|item| match item {
        Item::Keyword(word) => Some(names.name(*word)),
        _ => None,
    });
    let axis = match (named, &numbers[..]) {
        (Some("x"), _) => [1.0, 0.0, 0.0],
        (Some("y"), _) => [0.0, 1.0, 0.0],
        (_, [x, y, z, _]) => [*x, *y, *z],
        _ => [0.0, 0.0, 1.0],
    };
    Matrix::turn(axis, *numbers.last().expect("an angle is there"))
}

impl Flat {
    pub const IDENTITY: Flat = Flat([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    /// The map that does `first` and then this one.
    pub fn after(&self, first: &Flat) -> Flat {
        Flat(first.0.map(|column| {
            [0, 1, 2].map(|row: usize| (0..3).map(|k| self.0[k][row] * column[k]).sum())
        }))
    }

    /// The same in space, where it leaves the depth as it is.
    pub fn in_space(&self) -> Matrix {
        let [x, y, shift] = self.0;
        let column = |of: [f64; 3]| [of[0], of[1], 0.0, of[2]];
        let depth = [0.0, 0.0, 1.0, 0.0];
        Matrix([column(x), column(y), depth, column(shift)])
    }

    pub fn shift([x, y]: [f64; 2]) -> Flat {
        Flat([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [x, y, 1.0]])
    }

    /// No part of it is further away than another.
    pub fn is_even(&self) -> bool {
        let [x, y, shift] = self.0;
        [x[2], y[2], shift[2]] == [0.0, 0.0, 1.0]
    }

    /// It moves the plane and does nothing else.
    pub fn is_shift(&self) -> bool {
        let [x, y, [_, _, whole]] = self.0;
        (x, y, whole) == ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0)
    }

    /// The same for what has its origin at a place.
    pub fn at(&self, [x, y]: [f64; 2]) -> Flat {
        Flat::shift([x, y])
            .after(self)
            .after(&Flat::shift([-x, -y]))
    }

    /// The map back, or none where the plane is seen from its side.
    pub fn inverse(&self) -> Option<Flat> {
        let m = |row: usize, column: usize| self.0[column % 3][row % 3];
        // Of the cofactors, whose signs come with the turn of the rows and the columns.
        let minor = |row: usize, column: usize| {
            m(row + 1, column + 1) * m(row + 2, column + 2)
                - m(row + 1, column + 2) * m(row + 2, column + 1)
        };
        let whole: f64 = (0..3).map(|column| m(0, column) * minor(0, column)).sum();
        let is_plane = whole != 0.0 && whole.is_finite();
        is_plane.then(|| {
            let of = |row: usize, column: usize| minor(column, row) / whole;
            Flat([0, 1, 2].map(|column: usize| [0, 1, 2].map(|row: usize| of(row, column))))
        })
    }

    pub fn point(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let of = |row: usize| self.0[0][row] * x + self.0[1][row] * y + self.0[2][row];
        let by = of(2);
        if by == 1.0 {
            return [of(0), of(1)];
        }
        [of(0) / by, of(1) / by]
    }
}
