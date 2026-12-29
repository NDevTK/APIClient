//! The edges of a shape: straight lines down the picture, those of a curve one behind the other. The ends of each lie on quarters of
//! a pixel in y. This is Skia's `SkAnalyticEdge.cpp` with its arithmetic, since what a page reads back of a canvas shows it.

use crate::fixed::{self, Dot6, Fixed, INVERSES, MOST, ONE, dot6, mul, of_dot6, quotient};
use crate::path::Point;

/// How many bits of a pixel the ends keep in y.
pub const ACCURACY: i32 = 2;
/// A curve becomes at most 2 to this lines.
const MOST_CUTS: i32 = 6;

/// What is left of the curve that an edge belongs to: Skia's forward differences.
#[derive(Clone, Copy, Debug)]
pub enum Rest {
    None,
    Quadratic(Quadratic),
    Cubic(Cubic),
}

#[derive(Clone, Copy, Debug)]
pub struct Quadratic {
    /// How many lines are left.
    count: i32,
    shift: i32,
    at: [Fixed; 2],
    by: [Fixed; 2],
    by_by: [Fixed; 2],
    last: [Fixed; 2],
    /// Where the line that is drawn ends.
    snapped: [Fixed; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Cubic {
    count: i32,
    shift: i32,
    /// The shift of the first differences.
    down: i32,
    at: [Fixed; 2],
    by: [Fixed; 2],
    by_by: [Fixed; 2],
    by_by_by: [Fixed; 2],
    last: [Fixed; 2],
    snapped: Fixed,
}

#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub x: Fixed,
    pub y: Fixed,
    /// How far x goes in a pixel of y.
    pub slope: Fixed,
    /// How far y goes in a pixel of x, or `MOST`.
    pub fall: Fixed,
    pub upper_x: Fixed,
    pub upper: Fixed,
    pub lower: Fixed,
    pub winding: i32,
    /// Whether it was a line from the start.
    is_line: bool,
    pub rest: Rest,
}

pub fn snap(y: Fixed) -> Fixed {
    let bits = 16 - ACCURACY;
    y.wrapping_add(ONE >> (ACCURACY + 1)) >> bits << bits
}

/// A coordinate with two bits more than 26.6 has.
fn finer(v: f32) -> Dot6 {
    (v * 256.0) as i32
}

fn distance(x: Dot6, y: Dot6) -> Dot6 {
    let (x, y) = (x.wrapping_abs(), y.wrapping_abs());
    if x > y { x + (y >> 1) } else { y + (x >> 1) }
}

/// How often a curve is cut in halves whose middle is this far from the line.
fn cuts(x: Dot6, y: Dot6) -> i32 {
    let far = distance(x, y).wrapping_add(1 << (2 + ACCURACY)) >> (3 + ACCURACY);
    (32 - far.leading_zeros() as i32) >> 1
}

impl Edge {
    /// A bound of the list of edges.
    pub fn end(at: Fixed) -> Edge {
        Edge {
            x: at,
            y: 0,
            slope: 0,
            fall: MOST,
            upper_x: at,
            upper: at,
            lower: at,
            winding: 0,
            is_line: false,
            rest: Rest::None,
        }
    }

    fn new(winding: i32, rest: Rest) -> Edge {
        Edge {
            winding,
            rest,
            ..Edge::end(0)
        }
    }

    pub fn line([a, b]: [Point; 2]) -> Option<Edge> {
        let of = |v: f32| of_dot6(finer(v)) >> ACCURACY;
        let (mut from, mut to) = ([of(a.x), snap(of(a.y))], [of(b.x), snap(of(b.y))]);
        let mut edge = Edge::new(1, Rest::None);
        if from[1] > to[1] {
            (from, to) = (to, from);
            edge.winding = -1;
        }
        let (x, y) = (dot6(to[0].wrapping_sub(from[0])), dot6(to[1] - from[1]));
        if y == 0 {
            return None;
        }
        edge.is_line = true;
        let slope = quotient(x, y);
        edge.set(from, to[1], slope, slope.wrapping_abs(), [x, y]);
        Some(edge)
    }

    fn set(&mut self, from: [Fixed; 2], lower: Fixed, slope: Fixed, steep: i32, by: [Dot6; 2]) {
        (self.x, self.upper_x) = (from[0], from[0]);
        (self.y, self.upper) = (from[1], from[1]);
        self.lower = lower;
        self.slope = slope;
        self.fall = if by[0] == 0 || slope == 0 {
            MOST
        } else if steep < INVERSES {
            fixed::inverse(steep)
        } else {
            quotient(by[1], by[0]).wrapping_abs()
        };
    }

    /// The next line of a curve. Whether it has a height.
    fn next_line(&mut self, mut from: [Fixed; 2], mut to: [Fixed; 2], slope: Fixed) -> bool {
        if from[1] > to[1] {
            // A cubic curve may turn a little for all that it was cut.
            (from, to) = (to, from);
            self.winding = -self.winding;
        }
        let by = [0, 1].map(|i| dot6(to[i].wrapping_sub(from[i])));
        if by[1] == 0 {
            return false;
        }
        self.set(from, to[1], slope, dot6(slope).wrapping_abs(), by);
        true
    }

    pub fn quadratic(p: [Point; 3]) -> Option<Edge> {
        let mut p = p.map(|p| [finer(p.x), finer(p.y)]);
        let mut winding = 1;
        if p[0][1] > p[2][1] {
            p.swap(0, 2);
            winding = -1;
        }
        if fixed::dot6_round(p[0][1]) == fixed::dot6_round(p[2][1]) {
            return None;
        }
        let bend =
            |i: usize| (p[1][i].wrapping_shl(1).wrapping_sub(p[0][i])).wrapping_sub(p[2][i]) >> 2;
        let shift = cuts(bend(0), bend(1)).clamp(1, MOST_CUTS);
        let mut of = Quadratic {
            count: 1 << shift,
            shift: shift - 1,
            at: [0; 2],
            by: [0; 2],
            by_by: [0; 2],
            last: [0; 2],
            snapped: [0; 2],
        };
        for i in [0, 1] {
            // Both are half of what they stand for.
            let square = p[0][i]
                .wrapping_sub(p[1][i])
                .wrapping_sub(p[1][i])
                .wrapping_add(p[2][i])
                .wrapping_shl(9);
            let linear = of_dot6(p[1][i].wrapping_sub(p[0][i]));
            of.at[i] = of_dot6(p[0][i]) >> ACCURACY;
            of.by[i] = linear.wrapping_add(square >> shift) >> ACCURACY;
            of.by_by[i] = square >> (shift - 1) >> ACCURACY;
            of.last[i] = of_dot6(p[2][i]) >> ACCURACY;
        }
        (of.at[1], of.last[1]) = (snap(of.at[1]), snap(of.last[1]));
        of.snapped = of.at;
        let mut edge = Edge::new(winding, Rest::Quadratic(of));
        edge.advance().then_some(edge)
    }

    pub fn cubic(p: [Point; 4]) -> Option<Edge> {
        let mut p = p.map(|p| [finer(p.x), finer(p.y)]);
        let mut winding = 1;
        if p[0][1] > p[3][1] {
            p.reverse();
            winding = -1;
        }
        if fixed::dot6_round(p[0][1]) == fixed::dot6_round(p[3][1]) {
            return None;
        }
        // How far the control points are from the line between the ends, by 19/512 for 1/27.
        let bend = |i: usize| {
            let sum = |of: [i32; 4]| {
                let all = p.iter().zip(of).map(|(p, by)| p[i].wrapping_mul(by));
                (all.fold(0, i32::wrapping_add).wrapping_mul(19) >> 9).wrapping_abs()
            };
            sum([8, -15, 6, 1]).max(sum([1, 6, -15, 8]))
        };
        let shift = (cuts(bend(0), bend(1)) + 1).min(MOST_CUTS);
        let (up, down) = match shift + 6 - 10 {
            down if down < 0 => (10 - shift, 0),
            down => (6, down),
        };
        let mut of = Cubic {
            count: 1 << shift,
            shift,
            down,
            at: [0; 2],
            by: [0; 2],
            by_by: [0; 2],
            by_by_by: [0; 2],
            last: [0; 2],
            snapped: 0,
        };
        for i in [0, 1] {
            let [a, b, c, d] = p.map(|p| p[i]);
            let linear = b.wrapping_sub(a).wrapping_mul(3).wrapping_shl(up as u32);
            let square = a.wrapping_sub(b).wrapping_sub(b).wrapping_add(c);
            let square = square.wrapping_mul(3).wrapping_shl(up as u32);
            let cube = d
                .wrapping_add(b.wrapping_sub(c).wrapping_mul(3))
                .wrapping_sub(a);
            let cube = cube.wrapping_shl(up as u32);
            let third = (3 * i64::from(cube)) >> (shift - 1);
            let first = linear.wrapping_add(square >> shift);
            of.at[i] = of_dot6(a) >> ACCURACY;
            of.by[i] = first.wrapping_add(cube >> (2 * shift)) >> ACCURACY;
            of.by_by[i] = (2 * i64::from(square) + third) as i32 >> ACCURACY;
            of.by_by_by[i] = third as i32 >> ACCURACY;
            of.last[i] = of_dot6(d) >> ACCURACY;
        }
        (of.at[1], of.last[1]) = (snap(of.at[1]), snap(of.last[1]));
        of.snapped = of.at[1];
        let mut edge = Edge::new(winding, Rest::Cubic(of));
        edge.advance().then_some(edge)
    }

    /// Goes to the next line of the curve that has a height. Whether there is one.
    pub fn advance(&mut self) -> bool {
        match self.rest {
            Rest::None => false,
            Rest::Quadratic(mut of) => {
                let found = self.next_of_quadratic(&mut of);
                self.rest = Rest::Quadratic(of);
                found
            }
            Rest::Cubic(mut of) => {
                let found = self.next_of_cubic(&mut of);
                self.rest = Rest::Cubic(of);
                found
            }
        }
    }

    fn next_of_quadratic(&mut self, of: &mut Quadratic) -> bool {
        while of.count > 0 {
            of.count -= 1;
            let (new, snapped, slope);
            if of.count > 0 {
                let by = of.by.map(|by| by >> of.shift);
                new = [0, 1].map(|i| of.at[i].wrapping_add(by[i]));
                let is_steep =
                    i64::from(of.by[1].wrapping_abs()) << 6 > i64::from(of.by[0].wrapping_abs());
                if by[1].wrapping_abs() >= ONE * 2 && is_steep {
                    // It ends on a whole pixel, for speed.
                    slope = slope_of(of.snapped, new);
                    let y = of.last[1].min(fixed::round(new[1]));
                    snapped = [new[0].wrapping_sub(mul(slope, new[1].wrapping_sub(y))), y];
                } else {
                    snapped = [new[0], of.last[1].min(snap(new[1]))];
                    slope = slope_of(of.snapped, snapped);
                }
                for i in [0, 1] {
                    of.by[i] = of.by[i].wrapping_add(of.by_by[i]);
                }
            } else {
                (new, snapped) = (of.last, of.last);
                slope = slope_of(of.snapped, new);
            }
            let found = slope < MOST && self.next_line(of.snapped, snapped, slope);
            of.at = new;
            if found || of.count == 0 {
                of.snapped = snapped;
                return found;
            }
            // The next line begins where this one did, which had no height.
        }
        false
    }

    fn next_of_cubic(&mut self, of: &mut Cubic) -> bool {
        while of.count > 0 {
            of.count -= 1;
            let mut new = of.last;
            if of.count > 0 {
                for i in [0, 1] {
                    new[i] = of.at[i].wrapping_add(of.by[i] >> of.down);
                    of.by[i] = of.by[i].wrapping_add(of.by_by[i] >> of.shift);
                    of.by_by[i] = of.by_by[i].wrapping_add(of.by_by_by[i]);
                }
            }
            new[1] = new[1].max(of.at[1]);
            let mut y = snap(new[1]);
            if of.last[1] < y {
                (y, of.count) = (of.last[1], 0);
            }
            let slope = match dot6(y.wrapping_sub(of.snapped)) {
                0 => MOST,
                by => fixed::div(dot6(new[0].wrapping_sub(of.at[0])), by),
            };
            let found = self.next_line([of.at[0], of.snapped], [new[0], y], slope);
            (of.at, of.snapped) = (new, y);
            if found {
                return true;
            }
        }
        false
    }

    /// Has the curve go on from where the line was drawn to, so that no edge jumps over another.
    pub fn keep_going(&mut self) {
        match &mut self.rest {
            Rest::None => {}
            Rest::Quadratic(of) => of.snapped = [self.x, self.y],
            Rest::Cubic(of) => (of.at[0], of.snapped) = (self.x, self.y),
        }
    }

    pub fn go_to(&mut self, y: Fixed) {
        if y == self.y.wrapping_add(ONE) {
            self.x = self.x.saturating_add(self.slope);
        } else if y != self.y {
            let by = (i64::from(self.slope) * i64::from(y.wrapping_sub(self.upper))) >> 16;
            let x = i64::from(self.upper_x) + by;
            self.x = x.clamp(i32::MIN.into(), i32::MAX.into()) as i32;
        }
        self.y = y;
    }

    /// Goes on by a pixel, or its half or quarter as `shift` says.
    pub fn go_by(&mut self, y: Fixed, shift: i32) {
        self.y = y;
        self.x = self.x.saturating_add(self.slope >> shift);
    }

    /// Whether a curve bends so little that a line of it may end on a whole pixel. None of one that was a line.
    pub fn bends_little(&self) -> Option<bool> {
        let is_less = |by: Fixed, by_by: Fixed| by.wrapping_abs() >> 1 >= by_by;
        match &self.rest {
            Rest::Quadratic(of) if of.count > 0 => Some(
                (0..2).all(|i| is_less(of.by[i], of.by_by[i].wrapping_abs()))
                    && of.by[1].wrapping_sub(of.by_by[1]) >> of.shift >= ONE,
            ),
            Rest::Cubic(of) if of.count > 0 => Some(
                (0..2).all(|i| is_less(of.by[i], of.by_by[i].wrapping_abs() >> of.shift))
                    && of.by[1].wrapping_sub(of.by_by[1] >> of.shift) >> of.down >= ONE,
            ),
            _ => None,
        }
    }

    pub fn is_vertical(&self) -> bool {
        self.is_line && self.slope == 0
    }

    /// Takes a vertical line into this one where they are one or take each other away. With `opposite` only those are taken that
    /// wind the same way. `None` if they stay two, else whether something is left.
    pub fn takes(&mut self, other: &Edge, opposite: bool) -> Option<bool> {
        let is_near = |a: Fixed, b: Fixed| a.wrapping_sub(b).wrapping_abs() < 0x100;
        if !self.is_vertical() || other.x != self.x {
            return None;
        }
        if other.winding == self.winding {
            if other.lower == self.upper {
                (self.upper, self.y) = (other.upper, other.upper);
            } else if is_near(other.upper, self.lower) {
                self.lower = other.lower;
            } else {
                return None;
            }
            return Some(true);
        }
        if !opposite {
            return None;
        }
        if is_near(other.upper, self.upper) {
            if is_near(other.lower, self.lower) {
                return Some(false);
            }
            if other.lower < self.lower {
                self.upper = other.lower;
            } else {
                (self.upper, self.lower) = (self.lower, other.lower);
                self.winding = other.winding;
            }
        } else if is_near(other.lower, self.lower) {
            if other.upper > self.upper {
                self.lower = other.upper;
            } else {
                (self.lower, self.upper) = (self.upper, other.upper);
                self.winding = other.winding;
            }
        } else {
            return None;
        }
        self.y = self.upper;
        Some(true)
    }
}

/// The slope from where a line of a curve began, or `MOST` for one without a height.
fn slope_of(from: [Fixed; 2], to: [Fixed; 2]) -> Fixed {
    match dot6(to[1].wrapping_sub(from[1])) {
        0 => MOST,
        by => quotient(dot6(to[0].wrapping_sub(from[0])), by),
    }
}
