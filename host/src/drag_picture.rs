//! What stands under the pointer while something is dragged: a cut of the window as it was when the drag began, that lets what is behind it through.
//! Blink paints the element by itself for it (DragController::DragImageForNode); this shows what was seen of it, with the ground that it stood on.

use apiclient_messages::visit::Bounds;

use crate::page_view::Place;

/// The most pixels of a side, around the pointer: one that is larger than what a hand covers hides where it goes.
const MOST: i64 = 400;
/// How much of it is seen, of 256: Blink's `kDragImageAlpha`.
const SEEN: u32 = 192;

/// Where something stands in the page, and how far from its corner the pointer is.
pub type Seen = (Bounds, [f64; 2]);

pub struct DragPicture {
    width: usize,
    /// `0x00RRGGBB`, row by row.
    pixels: Vec<u32>,
    /// How far from its corner the pointer is.
    at: [i64; 2],
}

fn whole(of: f64) -> i64 {
    of.round() as i64
}

impl DragPicture {
    /// The part of a window that is `width` wide where this stands in the page, which is at `page`. None where nothing of it is seen.
    pub fn cut(window: &[u32], width: usize, page: Place, (area, at): Seen) -> Option<DragPicture> {
        let side = |axis: usize, from: i32, size: u32, page: [f64; 2]| {
            let corner = whole(page[0]) + i64::from(from);
            let pointer = corner + whole(at[axis]);
            let from = corner.max(pointer - MOST / 2).max(whole(page[0]));
            let to = (corner + i64::from(size)).min(pointer + MOST / 2);
            let to = to.min(whole(page[0] + page[1]));
            (from < to).then_some((from, to, pointer - from))
        };
        let (left, right, x) = side(
            0,
            area.left,
            area.width,
            [page.left, page.width].map(f64::from),
        )?;
        let (top, bottom, y) = side(
            1,
            area.top,
            area.height,
            [page.top, page.height].map(f64::from),
        )?;
        let rows = window.chunks_exact(width).skip(top as usize);
        let rows = rows.take((bottom - top) as usize);
        let cuts = rows.filter_map(|row| row.get(left as usize..right as usize));
        Some(DragPicture {
            width: (right - left) as usize,
            pixels: cuts.flatten().copied().collect(),
            at: [x, y],
        })
    }

    pub fn paint(&self, window: &mut [u32], width: usize, pointer: (f64, f64)) {
        let left = whole(pointer.0) - self.at[0];
        let top = whole(pointer.1) - self.at[1];
        for (row, y) in self.pixels.chunks_exact(self.width).zip(top..) {
            let Some(line) = usize::try_from(y)
                .ok()
                .and_then(|y| window.chunks_exact_mut(width).nth(y))
            else {
                continue;
            };
            for (over, x) in row.iter().zip(left..) {
                let under = usize::try_from(x).ok().and_then(|x| line.get_mut(x));
                if let Some(under) = under {
                    *under = mixed(*over, *under);
                }
            }
        }
    }
}

/// One pixel over the other, as far as it is seen.
fn mixed(over: u32, under: u32) -> u32 {
    let part = |shift: u32| {
        let [over, under] = [over, under].map(|of| (of >> shift) & 0xFF);
        ((over * SEEN + under * (256 - SEEN)) / 256) << shift
    };
    part(16) | part(8) | part(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_is_what_of_it_is_seen_and_is_drawn_beside_the_edges() {
        let window: Vec<u32> = (0..100).collect();
        let page = Place {
            left: 2,
            top: 5,
            width: 8,
            height: 5,
        };
        let area = Bounds {
            left: -1,
            top: 1,
            width: 4,
            height: 2,
        };
        let cut = DragPicture::cut(&window, 10, page, (area, [2.0, 1.0])).expect("some is seen");
        assert_eq!(
            (cut.width, &cut.pixels[..]),
            (3, &[62, 63, 64, 72, 73, 74][..])
        );
        assert_eq!(cut.at, [1, 1]);
        let mut to = vec![0; 100];
        cut.paint(&mut to, 10, (0.0, 0.0));
        let some: Vec<usize> = (0..100).filter(|at| to[*at] != 0).collect();
        assert_eq!(some, [0, 1]);
        assert_eq!(to[0], 73 * 3 / 4);
        cut.paint(&mut to, 10, (9.0, 9.0));
        assert_eq!(to[99], 73 * 3 / 4);
        let away = Bounds { left: 8, ..area };
        assert!(DragPicture::cut(&window, 10, page, (away, [0.0; 2])).is_none());
    }
}
