//! The page in the window: the last picture that its renderer drew, where the person has scrolled it. The pixels are the renderer's word
//! and may change while they are read, which spoils its own picture alone; which tiles there are, and where, is what the zone checked.
//!
//! Residual. Not covered: a scroll that the page hears of, one of an area inside of it, and a scroll bar. The next diffs build: the
//! wheel as an input of the page, with what of it moved a frame already; and the page's scroll areas as layers. Absence shows as: a page
//! whose header does not shrink as the person scrolls, and a list that stands still under the wheel.

use std::sync::Arc;

use apiclient_messages::picture::{Area, Frame, TILE, TILE_BYTES, TILES};
use apiclient_sandbox::region::Region;

use crate::solving::PageId;

/// A picture of a page that the zone has the renderer's word for.
#[derive(Clone)]
pub struct Picture {
    pub page: PageId,
    pub memory: Arc<Region>,
    pub frame: Arc<Frame>,
}

/// What the window shows of a page, for its renderer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sees {
    pub page: PageId,
    pub frame: u32,
    /// The columns and rows of tiles that are to be drawn: what is seen and what lies above and below it.
    tiles: [u32; 4],
}

impl Sees {
    pub fn area(&self) -> Area {
        let [left, top, right, bottom] = self.tiles.map(|at| at * TILE);
        Area {
            left,
            top,
            right,
            bottom,
        }
    }
}

/// A part of the window, in its pixels.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Place {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

/// The tiles that a window of this size wants of a page from this place on, one window's height more above and below as far as half of
/// the shared memory has room for them.
fn wanted(size: [u32; 2], at: [u32; 2]) -> [u32; 4] {
    let [left, top] = at;
    let columns = [left / TILE, (left + size[0]).div_ceil(TILE)];
    let rows = [top / TILE, (top + size[1]).div_ceil(TILE)];
    let wide = (columns[1] - columns[0]).max(1);
    let room = u32::try_from(TILES / 2).expect("a few hundred") / wide;
    let more = room.saturating_sub(rows[1] - rows[0]) / 2;
    let more = more.min(size[1].div_ceil(TILE));
    [
        columns[0],
        rows[0].saturating_sub(more),
        columns[1],
        rows[1] + more,
    ]
}

/// What a renderer is to draw before anything of the page was shown.
pub fn first(size: [u32; 2]) -> Area {
    let [left, top, right, bottom] = wanted(size, [0, 0]).map(|at| at * TILE);
    Area {
        left,
        top,
        right,
        bottom,
    }
}

#[derive(Default)]
pub struct PageView {
    picture: Option<Picture>,
    place: Place,
    /// How far the person has it scrolled, to the right and down.
    at: [f64; 2],
    /// What the zone was told last.
    told: Option<Sees>,
}

impl PageView {
    pub fn is_empty(&self) -> bool {
        self.picture.is_none()
    }

    /// Another picture, or none. Another page begins where it is, and one that its script scrolls goes there.
    pub fn show(&mut self, new: Option<Picture>) {
        let place = |of: &Picture| [of.frame.left, of.frame.top];
        let was = self.picture.as_ref();
        let was = was
            .zip(new.as_ref())
            .filter(|(was, new)| was.page == new.page);
        let was = was.map(|(was, _)| place(was));
        let is = new.as_ref().map(place);
        if is.is_none() || was != is {
            self.at = is.unwrap_or_default().map(f64::from);
        }
        self.picture = new;
        self.within();
    }

    /// Where it stands in the window.
    pub fn place(&mut self, place: Place) {
        self.place = place;
        self.within();
    }

    pub fn holds(&self, (x, y): (f64, f64)) -> bool {
        let Place {
            left,
            top,
            width,
            height,
        } = self.place;
        let is_in = |at: f64, from: u32, size: u32| {
            at >= f64::from(from) && at < f64::from(from) + f64::from(size)
        };
        is_in(x, left, width) && is_in(y, top, height)
    }

    /// The person turned the wheel by so many pixels. Whether the page moved.
    pub fn turn(&mut self, delta: (f64, f64)) -> bool {
        let was = self.scrolled();
        self.at = [self.at[0] + delta.0, self.at[1] + delta.1];
        self.within();
        self.scrolled() != was
    }

    fn within(&mut self) {
        let size = self
            .picture
            .as_ref()
            .map_or([0; 2], |of| [of.frame.width, of.frame.height]);
        let room = [self.place.width, self.place.height];
        self.at = std::array::from_fn(|axis| {
            let most = size[axis].saturating_sub(room[axis]);
            self.at[axis].clamp(0.0, f64::from(most))
        });
    }

    fn scrolled(&self) -> [u32; 2] {
        self.at.map(|at| at.round() as u32)
    }

    /// What its renderer is to be told, where that is another than the last.
    pub fn sees(&mut self) -> Option<Sees> {
        let picture = self.picture.as_ref()?;
        let sees = Sees {
            page: picture.page,
            frame: picture.frame.number,
            tiles: wanted([self.place.width, self.place.height], self.scrolled()),
        };
        (self.told.replace(sees) != Some(sees)).then_some(sees)
    }

    /// Draws it over a window's pixels, `width` to a row.
    pub fn paint(&self, target: &mut [u32], width: u32) {
        let Some(Picture { memory, frame, .. }) = &self.picture else {
            return;
        };
        let Place {
            left,
            top,
            width: wide,
            height,
        } = self.place;
        let mut rows = target
            .chunks_exact_mut((width as usize).max(1))
            .skip(top as usize)
            .take(height as usize);
        let right = left.saturating_add(wide).min(width);
        for row in &mut rows {
            row[left.min(right) as usize..right as usize].fill(frame.ground & 0x00FF_FFFF);
        }
        let [x, y] = self.scrolled().map(i64::from);
        let mut line = [[0; 4]; TILE as usize];
        for tile in frame.tiles.iter() {
            // Where the tile begins in the window.
            let at = |at: u32, scrolled: i64, from: u32| {
                i64::from(at) * i64::from(TILE) - scrolled + i64::from(from)
            };
            let [across, down] = [at(tile.column, x, left), at(tile.row, y, top)];
            let from = across.max(left.into());
            let to = (across + i64::from(TILE)).min(right.into());
            if from >= to {
                continue;
            }
            for inside in 0..TILE {
                let row = down + i64::from(inside);
                if row < i64::from(top) || row >= i64::from(top) + i64::from(height) {
                    continue;
                }
                let start = row as usize * width as usize;
                let Some(row) = target.get_mut(start + from as usize..start + to as usize) else {
                    continue;
                };
                let place = tile.place as usize * TILE_BYTES;
                memory.read(place + inside as usize * size_of_val(&line), &mut line);
                let line = &line[(from - across) as usize..];
                for (to, [r, g, b, _]) in row.iter_mut().zip(line) {
                    *to = u32::from_be_bytes([0, *r, *g, *b]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_messages::List;
    use apiclient_messages::picture::{MEMORY, Tile};

    fn picture(number: u32, height: u32, top: u32) -> Picture {
        let memory = Region::new(MEMORY);
        // The tile of the second row is red, and its last line green.
        memory.write(
            3 * TILE_BYTES,
            &vec![[255, 0, 0, 255]; (TILE * TILE) as usize],
        );
        let last = 3 * TILE_BYTES + TILE_BYTES - 4 * TILE as usize;
        memory.write(last, &[[0, 255, 0, 255]; TILE as usize]);
        let tile = Tile {
            place: 3,
            column: 0,
            row: 1,
        };
        Picture {
            page: PageId::for_test(7),
            memory: Arc::new(memory),
            frame: Arc::new(Frame {
                number,
                at: 0,
                width: 300,
                height,
                left: 0,
                top,
                ground: 0x00AB_CDEF,
                tiles: List::new(vec![tile]).expect("one"),
            }),
        }
    }

    #[test]
    fn a_page_is_drawn_where_the_person_has_it() {
        let mut view = PageView::default();
        view.place(Place {
            left: 10,
            top: 5,
            width: 300,
            height: 100,
        });
        view.show(Some(picture(1, 1000, 0)));
        assert!(view.turn((50.0, 420.0)));
        let mut target = vec![1; 320 * 110];
        view.paint(&mut target, 320);
        let at = |x: usize, y: usize| target[y * 320 + x];
        // Nothing around it, and the page is no wider than its place, so it does not go to the side.
        assert_eq!([at(9, 50), at(310, 50), at(20, 4), at(20, 105)], [1; 4]);
        // Row 512 of the page, behind the tile, is 92 below the upper edge.
        assert_eq!(
            [at(10, 95), at(10, 96), at(10, 97)],
            [0xFF_0000, 0x00_FF00, 0xAB_CDEF]
        );
        assert_eq!([at(265, 50), at(266, 50)], [0xFF_0000, 0xAB_CDEF]);
        // No further than its end.
        assert!(view.turn((0.0, 9000.0)));
        assert_eq!(view.scrolled(), [0, 900]);
        assert!(!view.turn((0.0, 1.0)));
    }

    #[test]
    fn a_later_picture_stays_where_the_person_is() {
        let mut view = PageView::default();
        view.place(Place {
            width: 300,
            height: 100,
            ..Place::default()
        });
        view.show(Some(picture(1, 1000, 0)));
        let first = view.sees().expect("the first");
        assert_eq!(view.sees(), None);
        view.turn((0.0, 300.0));
        view.show(Some(picture(2, 1200, 0)));
        assert_eq!(view.scrolled(), [0, 300]);
        assert_ne!(view.sees(), Some(first));
        // Its script goes elsewhere.
        view.show(Some(picture(3, 1200, 40)));
        assert_eq!(view.scrolled(), [0, 40]);
    }

    #[test]
    fn no_window_wants_more_than_half_of_the_memory() {
        for size in [[1280, 720], [3840, 2160], [100, 4000]] {
            let [left, top, right, bottom] = wanted(size, [700, 90_000]);
            assert!(
                (right - left) * (bottom - top) <= TILES as u32 / 2,
                "{size:?}"
            );
            assert!(top * TILE <= 90_000 && bottom * TILE >= 90_000 + size[1]);
        }
    }
}
