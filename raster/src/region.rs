//! What rectangles of whole pixels cover together, and the contours around it: SkRegion's union, SkRegion_path.cpp, and
//! SkCornerPathEffect, by which such a contour has round corners.

use crate::path::{Area, Path, Point, Step};
use std::collections::BTreeMap;

/// A row of rectangles beside each other, from its upper edge to its lower one.
struct Band {
    rows: [i32; 2],
    spans: Vec<[i32; 2]>,
}

/// The union of rectangles, put together from above, one band at a time.
pub struct Region {
    /// The next one last.
    waiting: Vec<Area>,
    /// The rows in which one begins or ends, the next one last.
    edges: Vec<i32>,
    /// Those that the next band goes through.
    open: Vec<Area>,
    bands: Vec<Band>,
}

impl Region {
    pub fn new(all: impl IntoIterator<Item = Area>) -> Region {
        let mut waiting: Vec<Area> = all.into_iter().filter(|area| !area.is_empty()).collect();
        waiting.sort_unstable_by_key(|area| std::cmp::Reverse(area.top));
        let ends = waiting.iter().flat_map(|area| [area.top, area.bottom]);
        let mut edges: Vec<i32> = ends.collect();
        edges.sort_unstable_by_key(|edge| std::cmp::Reverse(*edge));
        edges.dedup();
        Region {
            waiting,
            edges,
            open: Vec::new(),
            bands: Vec::new(),
        }
    }

    /// Adds the next band. How many rectangles were looked at for it, or none where there is no further one.
    pub fn step(&mut self) -> Option<usize> {
        let top = self.edges.pop()?;
        let bottom = *self.edges.last()?;
        self.open.retain(|area| area.bottom > top);
        while let Some(area) = self.waiting.pop_if(|area| area.top == top) {
            self.open.push(area);
        }
        let mut spans: Vec<[i32; 2]> = self.open.iter().map(|of| [of.left, of.right]).collect();
        spans.sort_unstable();
        spans.dedup_by(|next, last| {
            let meets = next[0] <= last[1];
            if meets {
                last[1] = last[1].max(next[1]);
            }
            meets
        });
        match self.bands.last_mut() {
            Some(last) if last.rows[1] == top && last.spans == spans => last.rows[1] = bottom,
            _ if spans.is_empty() => {}
            _ => self.bands.push(Band {
                rows: [top, bottom],
                spans,
            }),
        }
        Some(self.open.len() + 1)
    }

    /// SkRegion::getBoundaryPath: the corners of each contour, as the clock goes around what is covered and the other way around a hole.
    /// The first may stand on a line that goes on straight.
    pub fn contours(&self) -> Vec<Vec<Point>> {
        debug_assert!(self.edges.len() < 2, "all bands are there");
        // From where to where each goes: up at the left of what is covered, and down at its right.
        let mut edges = Vec::new();
        for Band { rows, spans } in &self.bands {
            let [top, bottom] = *rows;
            let of = |[left, right]: &[i32; 2]| [(*left, bottom, top), (*right, top, bottom)];
            edges.extend(spans.iter().flat_map(of));
        }
        edges.sort_by_key(|(x, from, to)| (*x, *from.min(to)));
        // Of each row those that begin and those that end there, the first one last.
        let mut begin: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
        let mut end: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
        for (at, (_, from, to)) in edges.iter().enumerate().rev() {
            begin.entry(*from).or_default().push(at);
            end.entry(*to).or_default().push(at);
        }
        // find_link: each takes the nearest at its right that is not taken.
        let mut next = vec![usize::MAX; edges.len()];
        let mut is_begun = vec![false; edges.len()];
        let take = |all: &mut BTreeMap<i32, Vec<usize>>, row: i32, at: usize| loop {
            let one = all.get_mut(&row).and_then(Vec::pop);
            let one = one.expect("a contour is closed");
            if one > at {
                return one;
            }
        };
        for (at, (_, from, to)) in edges.iter().enumerate() {
            if !is_begun[at] {
                next[take(&mut end, *from, at)] = at;
            }
            if next[at] == usize::MAX {
                let behind = take(&mut begin, *to, at);
                (next[at], is_begun[behind]) = (behind, true);
            }
        }
        let point = |x: i32, y: i32| Point::new(x as f32, y as f32);
        let mut all = Vec::new();
        for first in 0..edges.len() {
            if next[first] == usize::MAX {
                continue;
            }
            let (x, from, _) = edges[first];
            let mut contour = vec![point(x, from)];
            let mut at = first;
            loop {
                let behind = std::mem::replace(&mut next[at], usize::MAX);
                let ((x, _, to), (other, from, _)) = (edges[at], edges[behind]);
                if behind == first {
                    contour.push(point(x, to));
                    break;
                }
                if (x, to) != (other, from) {
                    contour.extend([point(x, to), point(other, from)]);
                }
                at = behind;
            }
            all.push(contour);
        }
        all
    }
}

/// SkCornerPathEffect: a closed contour whose corners are curves that begin so far ahead of them, or in the middle of a shorter line.
pub fn cornered(contour: &[Point], radius: f32) -> Path {
    let mut path = Path::new();
    let Some(first) = contour.first().copied() else {
        return path;
    };
    // ComputeStep: how far the curve reaches into a line, and whether more of the line is left.
    let step = |a: Point, b: Point| {
        let by = b - a;
        let length = (by.x * by.x + by.y * by.y).sqrt();
        match length <= radius * 2.0 {
            true => (by * 0.5, false),
            false => (by * (radius / length), true),
        }
    };
    let last = contour.last().copied().filter(|last| *last != first);
    let ends = contour.iter().skip(1).copied().chain(last.map(|_| first));
    let (mut from, mut begun) = (first, None);
    for to in ends {
        let (by, is_longer) = step(from, to);
        match begun {
            None => {
                path.move_to(from + by);
                begun = Some(by);
            }
            Some(_) => path.go(Step::Quadratic([from, from + by])),
        }
        if is_longer {
            path.line_to(to - by);
        }
        from = to;
    }
    if let Some(by) = begun {
        path.go(Step::Quadratic([from, from + by]));
        path.close();
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contours(all: &[[i32; 4]]) -> Vec<Vec<[i32; 2]>> {
        let area = |[left, top, right, bottom]: &[i32; 4]| Area {
            left: *left,
            top: *top,
            right: *right,
            bottom: *bottom,
        };
        let mut region = Region::new(all.iter().map(area));
        while region.step().is_some() {}
        let whole = |p: Point| [p.x as i32, p.y as i32];
        let contours = region.contours().into_iter();
        contours
            .map(|of| of.into_iter().map(whole).collect())
            .collect()
    }

    #[test]
    fn rectangles_beside_each_other_have_one_contour() {
        let two = contours(&[[10, 0, 30, 10], [0, 10, 25, 20], [12, 2, 20, 8]]);
        let corners = [
            [0, 20],
            [0, 10],
            [10, 10],
            [10, 0],
            [30, 0],
            [30, 10],
            [25, 10],
            [25, 20],
        ];
        assert_eq!(two, [corners.to_vec()]);
        // Those that only touch at a corner, and those that do not touch, have one each.
        assert_eq!(contours(&[[0, 0, 5, 5], [5, 5, 9, 9]]).len(), 2);
        assert_eq!(contours(&[[0, 0, 5, 5], [7, 0, 9, 5]]).len(), 2);
        assert!(contours(&[[0, 0, 5, 0]]).is_empty());
    }

    #[test]
    fn a_hole_goes_the_other_way() {
        let frame = [[0, 0, 9, 2], [0, 7, 9, 9], [0, 0, 2, 9], [7, 0, 9, 9]];
        let area = |of: &Vec<[i32; 2]>| {
            let next = of.iter().cycle().skip(1);
            let twice = of.iter().zip(next).map(|(a, b)| a[0] * b[1] - a[1] * b[0]);
            twice.sum::<i32>() / 2
        };
        let areas: Vec<i32> = contours(&frame).iter().map(area).collect();
        assert_eq!(areas, [81, -25]);
    }

    #[test]
    fn corners_are_curves_that_end_in_the_middle_of_short_lines() {
        let at = |x: f32, y: f32| Point::new(x, y);
        let path = cornered(
            &[at(0.0, 4.0), at(0.0, 0.0), at(20.0, 0.0), at(20.0, 4.0)],
            3.0,
        );
        let steps = [
            Step::Move(at(0.0, 2.0)),
            Step::Quadratic([at(0.0, 0.0), at(3.0, 0.0)]),
            Step::Line(at(17.0, 0.0)),
            Step::Quadratic([at(20.0, 0.0), at(20.0, 2.0)]),
            Step::Quadratic([at(20.0, 4.0), at(17.0, 4.0)]),
            Step::Line(at(3.0, 4.0)),
            Step::Quadratic([at(0.0, 4.0), at(0.0, 2.0)]),
            Step::Close,
        ];
        assert_eq!(path.steps(), steps);
    }
}
