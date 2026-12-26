//! RFC 6386 §15 "Loop Filter", of the samples around the edges of macroblocks and of their blocks.

use super::lossy::Planes;

/// How a macroblock is filtered: §9.6 and §15.2 "Filter Header".
#[derive(Clone, Copy, Debug)]
pub struct Strength {
    /// How far two samples in a row may differ inside of a block, and those over an edge.
    inside: i32,
    limit: i32,
    /// From which difference on the edge is one of the picture itself.
    high: i32,
    /// Whether the edges between its blocks are filtered too.
    pub is_inside: bool,
}

impl Strength {
    /// By the level and the sharpness, or none where nothing is filtered.
    pub fn of(level: i32, sharpness: i32) -> Option<Strength> {
        let level = level.clamp(0, 63);
        if level == 0 {
            return None;
        }
        let inside = match sharpness {
            0 => level,
            1..=4 => (level >> 1).min(9 - sharpness),
            _ => (level >> 2).min(9 - sharpness),
        };
        let inside = inside.max(1);
        Some(Strength {
            inside,
            limit: 2 * level + inside,
            high: match level {
                40.. => 2,
                15.. => 1,
                _ => 0,
            },
            is_inside: false,
        })
    }
}

/// The samples on both sides of an edge: `at` is the first behind it, and `step` leads to the next.
struct Edge<'s> {
    samples: &'s mut [u8],
    at: usize,
    step: usize,
}

fn narrow(of: i32) -> i32 {
    of.clamp(-128, 127)
}

impl Edge<'_> {
    /// The sample so many behind the edge, or before it.
    fn get(&self, place: isize) -> i32 {
        let at = self.at.wrapping_add_signed(place * self.step as isize);
        self.samples[at].into()
    }

    fn add(&mut self, place: isize, more: i32) {
        let new = (self.get(place) + more).clamp(0, 255);
        let at = self.at.wrapping_add_signed(place * self.step as isize);
        self.samples[at] = new as u8;
    }

    fn is_flat(&self, limit: i32) -> bool {
        let far = |a, b| (self.get(a) - self.get(b)).abs();
        4 * far(-1, 0) + far(-2, 1) <= 2 * limit + 1
    }

    fn is_flat_inside(&self, most: i32) -> bool {
        [(-4, -3), (-3, -2), (-2, -1), (3, 2), (2, 1), (1, 0)]
            .into_iter()
            .all(|(a, b)| (self.get(a) - self.get(b)).abs() <= most)
    }

    fn is_high(&self, from: i32) -> bool {
        [(-2, -1), (1, 0)]
            .into_iter()
            .any(|(a, b)| (self.get(a) - self.get(b)).abs() > from)
    }

    /// Moves the two samples at the edge, and the two around them where the outer ones say nothing.
    fn common(&mut self, uses_outer: bool) {
        let outer = if uses_outer {
            narrow(self.get(-2) - self.get(1))
        } else {
            0
        };
        let by = 3 * (self.get(0) - self.get(-1)) + outer;
        // sclip2 of dsp/dec_clip_tables.c.
        let part = |more: i32| ((by + more) >> 3).clamp(-16, 15);
        let (after, before) = (part(4), part(3));
        self.add(-1, before);
        self.add(0, -after);
        if !uses_outer {
            let half = (after + 1) >> 1;
            self.add(-2, half);
            self.add(1, -half);
        }
    }

    /// Between macroblocks: three samples on each side.
    fn wide(&mut self) {
        let by = narrow(3 * (self.get(0) - self.get(-1)) + narrow(self.get(-2) - self.get(1)));
        for (place, part) in [(0, 27), (1, 18), (2, 9)] {
            let more = (part * by + 63) >> 7;
            self.add(-1 - place, more);
            self.add(place, -more);
        }
    }
}

/// Filters one edge of so many samples: the first, the steps along it and over it.
fn edge(
    samples: &mut [u8],
    count: usize,
    [from, along, step]: [usize; 3],
    of: &Strength,
    is_simple: bool,
    is_outer: bool,
) {
    let limit = of.limit + if is_outer { 4 } else { 0 };
    for i in 0..count {
        let mut edge = Edge {
            samples,
            at: from + i * along,
            step,
        };
        if !edge.is_flat(limit) {
            continue;
        }
        if is_simple {
            edge.common(true);
            continue;
        }
        if !edge.is_flat_inside(of.inside) {
            continue;
        }
        match (edge.is_high(of.high), is_outer) {
            (true, _) => edge.common(true),
            (false, true) => edge.wide(),
            (false, false) => edge.common(false),
        }
    }
}

/// Filters the edges of a macroblock: the left one and those within to the right of it, and then the upper ones.
pub fn macroblock(planes: &mut Planes, [column, row]: [usize; 2], of: &Strength, is_simple: bool) {
    let across = planes.across;
    let [u, v] = &mut planes.chroma;
    let all = [
        (&mut planes.luma, 16, across),
        (u, 8, across / 2),
        (v, 8, across / 2),
    ];
    // The simple filter leaves chroma as it is.
    for (samples, side, stride) in all.into_iter().take(if is_simple { 1 } else { 3 }) {
        let first = row * side * stride + column * side;
        for ([along, step], is_there) in [([stride, 1], column > 0), ([1, stride], row > 0)] {
            if is_there {
                edge(samples, side, [first, along, step], of, is_simple, true);
            }
            if of.is_inside {
                for at in (4..side).step_by(4) {
                    let from = first + at * step;
                    edge(samples, side, [from, along, step], of, is_simple, false);
                }
            }
        }
    }
}
