//! The filling of a path: goes down its edges and gives what lies between them, row by row, as Skia's `SkScan_AAAPath.cpp` does. A
//! row is cut where edges begin, end and cross, each at a quarter of a pixel.

use crate::curve::{turns_of_cubic, turns_of_quadratic};
use crate::cut::Cut;
use crate::edge::{ACCURACY, Edge};
use crate::fixed::{Fixed, MOST, ONE, ceil, ceil_int, floor, floor_int, mul, of_int};
use crate::path::{Area, Path, Piece, Rect, Rule};
use crate::rows::{Rows, Sink, Sum, Trapezoid, part_of, whole};
use crate::sort::sort;

/// The edges in the order in which they are met, linked by their numbers. The first and the last are bounds.
struct Edges {
    all: Vec<Edge>,
    next: Vec<usize>,
    before: Vec<usize>,
}

const HEAD: usize = 0;

impl Edges {
    fn new(mut all: Vec<Edge>) -> Edges {
        sort(&mut all, |edge| (edge.upper, edge.x, edge.slope));
        all.insert(HEAD, Edge::end(Fixed::MIN));
        all.push(Edge::end(MOST));
        let count = all.len();
        Edges {
            all,
            next: (1..=count).collect(),
            before: (0..count).map(|i| i.saturating_sub(1)).collect(),
        }
    }

    fn remove(&mut self, i: usize) {
        let (before, next) = (self.before[i], self.next[i]);
        self.next[before] = next;
        self.before[next] = before;
    }

    fn put_behind(&mut self, i: usize, before: usize) {
        let next = self.next[before];
        (self.before[i], self.next[i]) = (before, next);
        self.before[next] = i;
        self.next[before] = i;
    }

    /// The last one from here back that is not right of x.
    fn left_of(&self, mut i: usize, x: Fixed) -> usize {
        while i != HEAD && self.all[i].x > x {
            i = self.before[i];
        }
        i
    }

    /// Moves one to the left until its x is in order.
    fn sort_back(&mut self, i: usize) {
        let place = self.left_of(self.before[i], self.all[i].x);
        if self.next[place] != i {
            self.remove(i);
            self.put_behind(i, place);
        }
    }

    /// Whether two neighbours cross in the next pixel of y.
    fn cross(&self, left: usize, right: usize) -> bool {
        let below = |i: usize| self.all[i].x.wrapping_add(self.all[i].slope);
        left != HEAD && right != self.all.len() - 1 && below(left) > below(right)
    }
}

/// The next y at which something changes behind the one that is next.
struct Stop(Fixed);

impl Stop {
    fn at(&mut self, y: Fixed, now: Fixed) {
        if y > now && y < self.0 {
            self.0 = y;
        }
    }

    /// Two edges cross somewhere below.
    fn soon(&mut self, now: Fixed) {
        self.0 = now + (ONE >> ACCURACY);
    }
}

/// Fills what lies in the area of a path. The sides of the area are between -2^15 and 2^15. With `sums` no pixel is given twice,
/// as Skia needs it for a clip that has shades.
pub fn fill(path: &Path, rule: Rule, clip: Area, sums: bool, sink: &mut dyn Sink) {
    let Some(bounds) = path.bounds() else { return };
    let outside = bounds.outside();
    let area = outside.meet(clip);
    if outside.is_empty() || area.is_empty() {
        return;
    }
    let is_convex = path.is_convex();
    let sum = match Sum::of(outside, is_convex) {
        Sum::Small if sums => Sum::large(is_convex),
        sum => sum,
    };
    if sum == Sum::Small
        && let Some(rect) = path.as_rect()
    {
        let rect = rect.meet(clip.into());
        if rect.is_empty() {
            return;
        }
        if rect.outside().width() >= 3 {
            return fat_rect(rect, sink);
        }
    }
    let edges = edges_of(path, is_convex, (area != outside).then(|| clip.into()));
    if edges.is_empty() {
        return;
    }
    let count = edges.len();
    let mut rows = Rows::new(sum, area, sink);
    rows.pairs = outside.left >= clip.left && outside.right <= clip.right;
    let edges = Edges::new(edges);
    // Of a small shape Skia keeps x inside, where the sum has its room.
    let sides = if sum == Sum::Small { area } else { clip };
    let sides = [of_int(sides.left), of_int(sides.right)];
    if is_convex && count >= 2 {
        convex(edges, &mut rows, area.bottom, sides);
    } else {
        let crosses = path.points().count() as i64 <= i64::from(area.height()) * 2;
        let how = How {
            rule,
            crosses,
            sums,
        };
        any(edges, &mut rows, area, how, sides);
    }
    rows.done();
}

fn edges_of(path: &Path, is_convex: bool, cut: Option<Rect>) -> Vec<Edge> {
    let mut edges: Vec<Edge> = Vec::new();
    let mut add = |edge: Option<Edge>| {
        let Some(edge) = edge else { return };
        if edge.is_vertical()
            && let Some(last) = edges.last_mut()
            && let Some(is_left) = last.takes(&edge, !is_convex)
        {
            if !is_left {
                edges.pop();
            }
            return;
        }
        edges.push(edge);
    };
    let mut give = |piece: Piece| match piece {
        Piece::Line(p) => add(Edge::line(p)),
        Piece::Quadratic(p) => add(Edge::quadratic(p)),
        Piece::Cubic(p) => add(Edge::cubic(p)),
    };
    match cut {
        None => path.pieces(|piece| match piece {
            Piece::Line(_) => give(piece),
            Piece::Quadratic(p) => turns_of_quadratic(p, |p| give(Piece::Quadratic(p))),
            Piece::Cubic(p) => turns_of_cubic(p, |p| give(Piece::Cubic(p))),
        }),
        // What is cut turns no more in y, though its numbers may say that it does, a little.
        Some(to) => {
            let mut cut = Cut {
                to,
                keeps_right: is_convex,
                give: &mut give,
            };
            path.pieces(|piece| match piece {
                Piece::Line(p) => cut.line(p),
                Piece::Quadratic(p) => cut.quadratic(p),
                Piece::Cubic(p) => cut.cubic(p),
            });
        }
    }
    edges
}

/// A small rectangle of three pixels or more in x, which Skia covers with numbers of its own.
fn fat_rect(rect: Rect, sink: &mut dyn Sink) {
    let area = rect.outside();
    let cover = |v: f32| match (v * 255.0) as u8 {
        0..8 => 0,
        248.. => 255,
        cover => cover,
    };
    let left = (area.left + 1) as f32 - rect.left;
    let right = rect.right - (area.right - 1) as f32;
    let top = match area.height() {
        1 => rect.bottom - rect.top,
        _ => (area.top + 1) as f32 - rect.top,
    };
    let bottom = rect.bottom - (area.bottom - 1) as f32;
    let mut row = vec![0; area.width() as usize];
    let mut edge = |y: i32, height: f32| {
        row.fill(cover(height));
        row[0] = cover(left * height);
        *row.last_mut().expect("three pixels") = cover(right * height);
        sink.row(area.left, y, &row);
    };
    edge(area.top, top);
    if area.height() > 1 {
        edge(area.bottom - 1, bottom);
    }
    let (top, bottom) = (area.top + 1, area.bottom - 1);
    for (left, right, cover) in [
        (area.left, area.left + 1, cover(left)),
        (area.left + 1, area.right - 1, 255),
        (area.right - 1, area.right, cover(right)),
    ] {
        let part = Area {
            left,
            top,
            right,
            bottom,
        };
        if !part.is_empty() && cover > 0 {
            sink.block(part, cover);
        }
    }
}

/// Whether this edge goes on in the next one with about the same slope, so that its end may be taken for a whole pixel's.
fn goes_on(edge: &Edge, next: &Edge) -> bool {
    edge.bends_little().unwrap_or_else(|| {
        next.slope.saturating_sub(edge.slope).wrapping_abs() <= ONE
            && next.lower.wrapping_sub(next.upper) >= ONE
    })
}

/// The same of the left and the right one.
fn both_go_on(edges: &Edges, [left, right]: [usize; 2], next: usize, end: Fixed) -> bool {
    let of = |i: usize| &edges.all[i];
    if of(next).upper >= end {
        return false;
    }
    if of(left).lower + ONE < of(right).lower {
        return goes_on(of(left), of(next));
    }
    if of(left).lower > of(right).lower + ONE {
        return goes_on(of(right), of(next));
    }
    let (mut next, mut other) = (next, edges.next[next]);
    if of(other).upper >= end {
        return false;
    }
    if of(other).upper_x < of(next).upper_x {
        (next, other) = (other, next);
    }
    goes_on(of(left), of(next)) && goes_on(of(right), of(other))
}

/// Fills one contour that has a left and a right edge in every row.
fn convex(mut edges: Edges, rows: &mut Rows<'_>, bottom: i32, [first, last]: [Fixed; 2]) {
    let mut left = edges.next[HEAD];
    let mut right = edges.next[left];
    let mut next = edges.next[right];
    let end = of_int(bottom);
    let mut y = edges.all[left].upper.max(edges.all[right].upper);
    loop {
        // What may be passed by the end of a row that was taken as whole are several short edges.
        while edges.all[left].lower <= y || edges.all[right].lower <= y {
            for side in [&mut left, &mut right] {
                while edges.all[*side].lower <= y {
                    if !edges.all[*side].advance() {
                        if floor_int(edges.all[next].upper) >= bottom {
                            return;
                        }
                        *side = next;
                        next = edges.next[next];
                    }
                }
            }
            y = y.max(edges.all[left].upper).max(edges.all[right].upper);
        }
        if floor_int(y) >= bottom {
            return;
        }
        edges.all[left].go_to(y);
        edges.all[right].go_to(y);
        let place = |i: usize| (edges.all[i].x, edges.all[i].slope);
        if place(left) > place(right) {
            std::mem::swap(&mut left, &mut right);
        }
        let mut stop = edges.all[left].lower.min(edges.all[right].lower);
        if both_go_on(&edges, [left, right], next, end) {
            stop = ceil(stop);
        }
        stop = stop.min(end);
        let of = [left, right].map(|i| edges.all[i]);
        let mut x = of.map(|edge| edge.x.clamp(first, last));
        if of[0].slope | of[1].slope == 0 {
            upright(rows, y, stop, x);
        } else {
            x = between(rows, &of, [first, last], y, stop, x);
        }
        for (i, x) in [left, right].into_iter().zip(x) {
            (edges.all[i].x, edges.all[i].y) = (x, stop);
        }
        y = stop;
    }
}

/// What lies between two vertical edges.
fn upright(rows: &mut Rows<'_>, y: Fixed, stop: Fixed, [left, right]: [Fixed; 2]) {
    let (from, to) = (ceil_int(left), floor_int(right));
    let (before, behind) = (of_int(from) - left, right - of_int(to));
    let (top, bottom) = (ceil_int(y), floor_int(stop));
    let (mut above, mut below) = (of_int(top) - y, stop - of_int(bottom));
    if top > bottom {
        (above, below) = (above - (ONE - below), 0);
    }
    let area = |left, right| Area {
        left,
        top,
        right,
        bottom,
    };
    if to >= from {
        let row = |rows: &mut Rows<'_>, y: i32, height: Fixed| {
            if height > 0 {
                if before > 0 {
                    rows.add(from - 1, y, 1, whole(mul(height, before)));
                }
                rows.add(from, y, to - from, whole(height));
                if behind > 0 {
                    rows.add(to, y, 1, whole(mul(height, behind)));
                }
            }
        };
        row(rows, top - 1, above);
        rows.block(area(from - 1, from), whole(before));
        rows.block(area(from, to), 255);
        rows.block(area(to, to + 1), whole(behind));
        row(rows, bottom, below);
    } else if right > left {
        // Both are in one pixel.
        let width = right - left;
        if above > 0 {
            rows.add(from - 1, top - 1, 1, whole(mul(above, width)));
        }
        rows.block(area(from - 1, from), whole(width));
        if below > 0 {
            rows.add(from - 1, bottom, 1, whole(mul(below, width)));
        }
    }
}

/// What lies between two edges of which one is slanted, whose x is rounded to a sixteenth. Gives where they are at the end.
fn between(
    rows: &mut Rows<'_>,
    edges: &[Edge; 2],
    [first, last]: [Fixed; 2],
    mut y: Fixed,
    stop: Fixed,
    x: [Fixed; 2],
) -> [Fixed; 2] {
    const DIGIT: Fixed = ONE >> 4;
    const HALF: Fixed = DIGIT >> 1;
    let mut above = x.map(|x| x + HALF);
    while y < stop {
        let next = floor(y.wrapping_add(ONE)).min(stop);
        let height = next - y;
        let mut below = above;
        for i in [0, 1] {
            let by = match height {
                ONE => edges[i].slope,
                height => mul(edges[i].slope, height),
            };
            below[i] = above[i].saturating_add(by).clamp(first + HALF, last + HALF);
        }
        rows.trapezoid(Trapezoid {
            y: floor_int(y),
            above: above.map(|x| x & !(DIGIT - 1)),
            below: below.map(|x| x & !(DIGIT - 1)),
            falls: [edges[0].fall, edges[1].fall],
            full: part_of(255, height),
            shares: false,
        });
        (above, y) = (below, next);
    }
    above.map(|x| x - HALF)
}

struct How {
    rule: Rule,
    /// Whether it is looked where edges cross. Skia does not where there are many points, which cut the rows often enough.
    crosses: bool,
    /// Whether every pixel is summed first.
    sums: bool,
}

/// Fills contours that may be several and cross each other.
fn any(mut edges: Edges, rows: &mut Rows<'_>, area: Area, how: How, [first, last]: [Fixed; 2]) {
    let tail = edges.all.len() - 1;
    (edges.all[HEAD].x, edges.all[tail].x) = (first, last);
    let mut y = edges.all[edges.next[HEAD]].upper.max(of_int(area.top));
    let mut stop = Stop(MOST);
    let mut i = edges.next[HEAD];
    while edges.all[i].upper <= y {
        edges.all[i].go_to(y);
        stop.at(edges.all[i].lower, y);
        i = edges.next[i];
    }
    stop.at(edges.all[i].upper, y);
    loop {
        let mut next_y = stop.0.min(ceil(y + 1));
        stop = Stop(MOST);
        let mut shift = 0;
        if (next_y - y) & (ONE >> 2) != 0 {
            shift = 2;
            next_y = y + (ONE >> 2);
        } else if (next_y - y) & (ONE >> 1) != 0 {
            shift = 1;
        }
        let full = whole(next_y - y);
        let mut winding = 0;
        let mut is_inside = false;
        // The left edge of the part that the row is in, with its x above and its fall.
        let mut left = (HEAD, first, 0);
        let mut last_x = first;
        // Where the part before this one ended.
        let mut ended = floor_int(first);
        let mut i = edges.next[HEAD];
        while edges.all[i].upper <= y {
            winding += edges.all[i].winding;
            let was_inside = is_inside;
            is_inside = match how.rule {
                Rule::NonZero => winding != 0,
                Rule::EvenOdd => winding & 1 != 0,
            };
            let above = edges.all[i].x;
            edges.all[i].go_by(next_y, shift);
            if is_inside && !was_inside {
                left = (i, above.max(first), edges.all[i].fall);
            } else if was_inside && !is_inside {
                let left_x = edges.all[left.0].x;
                let shares = how.sums
                    || (ended > floor_int(left.1)
                        || ended > floor_int(left_x)
                        || is_near(&edges, i, edges.next[i], next_y));
                let right = &edges.all[i];
                rows.trapezoid(Trapezoid {
                    y: floor_int(y),
                    above: [left.1, above.min(last)],
                    below: [left_x.max(first), right.x.min(last)],
                    falls: [left.2, right.fall],
                    full,
                    shares,
                });
                ended = ceil_int(above.min(last).max(right.x));
            }
            let next = edges.next[i];
            while edges.all[i].lower <= next_y {
                edges.all[i].keep_going();
                if !edges.all[i].advance() {
                    break;
                }
            }
            if edges.all[i].lower <= next_y {
                edges.remove(i);
            } else {
                stop.at(edges.all[i].lower, next_y);
                if edges.all[i].x < last_x {
                    edges.sort_back(i);
                } else {
                    last_x = edges.all[i].x;
                }
                if how.crosses && edges.cross(edges.before[i], i) {
                    stop.soon(next_y);
                }
            }
            i = next;
        }
        if is_inside {
            // Its right edge is gone, by what the numbers cannot hold.
            let left_x = edges.all[left.0].x;
            let shares = how.sums || is_near(&edges, edges.before[left.0], left.0, next_y);
            rows.trapezoid(Trapezoid {
                y: floor_int(y),
                above: [left.1, last],
                below: [left_x.max(first), last],
                falls: [left.2, 0],
                full,
                shares,
            });
        }
        y = next_y;
        if y >= of_int(area.bottom) {
            return;
        }
        enter(&mut edges, i, y, &mut stop);
    }
}

/// Whether an edge and one right of it are close in this row.
fn is_near(edges: &Edges, i: usize, next: usize, lower: Fixed) -> bool {
    let (of, next) = (&edges.all[i], &edges.all[next]);
    next.upper < lower
        && of.x.saturating_add(ONE) >= next.x.saturating_sub(next.slope.wrapping_abs())
}

/// Puts the edges that begin here among the others.
fn enter(edges: &mut Edges, mut i: usize, y: Fixed, stop: &mut Stop) {
    if edges.all[i].upper > y {
        return stop.at(edges.all[i].upper, y);
    }
    let mut start = edges.before[i];
    let is_sorted = edges.all[start].x <= edges.all[i].x;
    if !is_sorted {
        start = edges.left_of(start, edges.all[i].x);
    }
    while edges.all[i].upper <= y {
        let next = edges.next[i];
        if !is_sorted {
            while edges.next[start] != i && edges.all[edges.next[start]].x < edges.all[i].x {
                start = edges.next[start];
            }
            if edges.next[start] != i {
                edges.remove(i);
                edges.put_behind(i, start);
            }
            if edges.cross(i, edges.next[i]) {
                stop.soon(y);
            }
            start = i;
        }
        if edges.cross(edges.before[i], i) {
            stop.soon(y);
        }
        stop.at(edges.all[i].lower, y);
        i = next;
    }
    stop.at(edges.all[i].upper, y);
}
