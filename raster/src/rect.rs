//! Rectangles with their sides along the axes, in 256ths of a pixel: Skia's `SkScan_Antihair.cpp`.

use crate::path::{Area, Rect};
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
