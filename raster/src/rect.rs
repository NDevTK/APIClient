//! Rectangles with their sides along the axes, in 256ths of a pixel: Skia's `SkScan_Antihair.cpp`.

use crate::path::{Area, Point, Rect};
use crate::rows::Sink;

/// A coordinate in 256ths. Beyond 2^15 pixels Skia would have no number for it.
fn finer(v: f32) -> i64 {
    ((f64::from(v) * 65536.0) as i64 + 0x80) >> 8
}

fn part(cover: i64, of: i64) -> u8 {
    ((cover * of) >> 8) as u8
}

struct Sides {
    left: i64,
    right: i64,
}

impl Sides {
    /// Gives rows of which a pixel has so many 256ths in y. `alone` is what a pixel has that both sides are in.
    fn rows(&self, top: i64, bottom: i64, cover: i64, alone: i64, sink: &mut dyn Sink) {
        let mut give = |left: i64, right: i64, cover: u8| {
            let area = Area {
                left: left as i32,
                top: top as i32,
                right: right as i32,
                bottom: bottom as i32,
            };
            if left < right && cover > 0 {
                sink.block(area, cover);
            }
        };
        let Sides { left, right } = *self;
        if left >> 8 == (right - 1) >> 8 {
            return give(left >> 8, (left >> 8) + 1, alone as u8);
        }
        let mut from = left >> 8;
        let whole = cover.min(255);
        if left & 255 != 0 {
            give(from, from + 1, part(cover, 256 - (left & 255)));
            from += 1;
        }
        give(from, right >> 8, whole as u8);
        if right & 255 != 0 {
            give(right >> 8, (right >> 8) + 1, part(cover, right & 255));
        }
    }

    /// One row of pixels that is covered in part from above or below.
    fn row(&self, y: i64, cover: i64, sink: &mut dyn Sink) {
        let alone = i64::from(part(cover, self.right - self.left));
        self.rows(y, y + 1, cover, alone, sink);
    }
}

pub fn fill(rect: Rect, sink: &mut dyn Sink) {
    let sides = Sides {
        left: finer(rect.left),
        right: finer(rect.right),
    };
    let (top, bottom) = (finer(rect.top), finer(rect.bottom));
    if sides.left >= sides.right || top >= bottom {
        return;
    }
    let mut from = top >> 8;
    if from == (bottom - 1) >> 8 {
        return sides.row(from, bottom - top - 1, sink);
    }
    if top & 255 != 0 {
        sides.row(from, 256 - (top & 255), sink);
        from += 1;
    }
    if from < bottom >> 8 {
        sides.rows(from, bottom >> 8, 256, sides.right - sides.left - 1, sink);
    }
    if bottom & 255 != 0 {
        sides.row(bottom >> 8, bottom & 255, sink);
    }
}

/// A coordinate in 256ths, cut and not rounded.
fn cut(v: f32) -> i64 {
    (v * 256.0) as i32 as i64
}

/// Moves two sides in the same pixel to where it begins.
fn aligned((from, to): (i64, i64)) -> (i64, i64) {
    match from >> 8 == to >> 8 {
        true => (from & !255, to - (from & 255)),
        false => (from, to),
    }
}

/// SkScan::AntiFrameRect: a line around a rectangle, as wide as `pen` says across and down.
pub fn frame(rect: Rect, pen: Point, area: Area, sink: &mut dyn Sink) {
    let pen = Point::new(pen.x.abs(), pen.y.abs());
    let (x, y) = (pen.x / 2.0, pen.y / 2.0);
    let mut left = (cut(rect.left - x), cut(rect.left + (pen.x - x)));
    let mut top = (cut(rect.top - y), cut(rect.top + (pen.y - y)));
    let mut right = (cut(rect.right - (pen.x - x)), cut(rect.right + x));
    let mut bottom = (cut(rect.bottom - (pen.y - y)), cut(rect.bottom + y));
    if pen.x < 1.0 || pen.y < 1.0 {
        (left, top) = (aligned(left), aligned(top));
        (right, bottom) = (aligned(right), aligned(bottom));
    }
    let mut give = |[left, top, right, bottom]: [i64; 4], cover: i64| {
        let of = Area {
            left: left as i32,
            top: top as i32,
            right: right as i32,
            bottom: bottom as i32,
        };
        let of = of.meet(area);
        if !of.is_empty() && cover > 0 {
            sink.block(of, cover as u8);
        }
    };
    outer([left.0, top.0, right.1, bottom.1], &mut give);
    let whole = |v: i64| (v + 255) >> 8;
    let around = [whole(left.0), whole(top.0), right.1 >> 8, bottom.1 >> 8];
    if left.1 >= right.0 || top.1 >= bottom.0 {
        return give(around, 255);
    }
    let within = [left.1 >> 8, top.1 >> 8, whole(right.0), whole(bottom.0)];
    give([around[0], around[1], around[2], within[1]], 255);
    give([around[0], within[1], within[0], within[3]], 255);
    give([within[2], within[1], around[2], within[3]], 255);
    give([around[0], within[3], around[2], around[3]], 255);
    inner([left.1, top.1, right.0, bottom.0], &mut give);
}

type Give<'g> = &'g mut dyn FnMut([i64; 4], i64);

/// The pixels that the outer edge of a frame goes through.
fn outer([left, top, right, bottom]: [i64; 4], give: Give<'_>) {
    if left >= right || top >= bottom {
        return;
    }
    let mut row = |y: i64, cover: i64| {
        let share = |of: i64| (cover * of) >> 8;
        if left >> 8 == (right - 1) >> 8 {
            return give([left >> 8, y, (left >> 8) + 1, y + 1], share(right - left));
        }
        let mut from = left >> 8;
        if left & 255 != 0 {
            give([from, y, from + 1, y + 1], share(256 - (left & 255)));
            from += 1;
        }
        give([from, y, right >> 8, y + 1], cover.min(255));
        if right & 255 != 0 {
            give([right >> 8, y, (right >> 8) + 1, y + 1], share(right & 255));
        }
    };
    let mut from = top >> 8;
    if from == (bottom - 1) >> 8 {
        return row(from, bottom - top - 1);
    }
    if top & 255 != 0 {
        row(from, 256 - (top & 255));
        from += 1;
    }
    let to = bottom >> 8;
    if bottom & 255 != 0 {
        row(to, bottom & 255);
    }
    if from >= to {
        return;
    }
    let mut column = |x: i64, cover: i64| give([x, from, x + 1, to], cover);
    if left >> 8 == (right - 1) >> 8 {
        return column(left >> 8, right - left - 1);
    }
    if left & 255 != 0 {
        column(left >> 8, 256 - (left & 255));
    }
    if right & 255 != 0 {
        column(right >> 8, right & 255);
    }
}

/// The pixels that its inner edge goes through, by what is outside of it.
fn inner([left, top, right, bottom]: [i64; 4], give: Give<'_>) {
    // What two parts that cover a pixel leave of it, SkMulDiv255Round.
    let both = |a: i64, b: i64| {
        let product = a * b + 128;
        a + b - ((product + (product >> 8)) >> 8)
    };
    let mut row = |y: i64, cover: i64| {
        if left >> 8 == (right - 1) >> 8 {
            let wide = right - left;
            let wide = wide - (wide >> 8);
            return give([left >> 8, y, (left >> 8) + 1, y + 1], both(cover, wide));
        }
        let mut from = left >> 8;
        if left & 255 != 0 {
            give([from, y, from + 1, y + 1], both(cover, left & 255));
            from += 1;
        }
        give([from, y, right >> 8, y + 1], cover);
        if right & 255 != 0 {
            give(
                [right >> 8, y, (right >> 8) + 1, y + 1],
                both(cover, !right & 255),
            );
        }
    };
    let mut from = top >> 8;
    if from == (bottom - 1) >> 8 {
        return row(from, 256 - (bottom - top));
    }
    if top & 255 != 0 {
        row(from, top & 255);
        from += 1;
    }
    let to = bottom >> 8;
    if bottom & 255 != 0 {
        row(to, !bottom & 255);
    }
    if from >= to {
        return;
    }
    if left & 255 != 0 {
        give([left >> 8, from, (left >> 8) + 1, to], left & 255);
    }
    if right & 255 != 0 {
        give([right >> 8, from, (right >> 8) + 1, to], !right & 255);
    }
}
