//! The page in the window: the last picture that its renderer drew, where the person has scrolled it. The pixels are the renderer's word
//! and may change while they are read, which spoils its own picture alone; which tiles there are, and where, is what the zone checked.
//!
//! Each turn of the wheel is the page's to have, whose next frame says how many it had. The others move the window's picture at once,
//! but where the page says that one may be for something else in it, which then waits for the page.
//!
//! Residual. Not covered: an area inside of the page that scrolls before its page has the turn, and a scroll bar that is drawn and cannot be
//! dragged. The next diff builds: the page's scroll areas as layers of the frame. Absence shows as: a list that moves late in a page whose
//! scripts run long.

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

use apiclient_messages::picture::{Area, Frame, LAYERS, TILE, TILE_BYTES, TILES, Tile, Wanted};
use apiclient_sandbox::region::Region;

use crate::backdrop;
use crate::solving::PageId;
use raster::list::{Item, List, Paint, Shape};
use raster::mode::Mode;
use raster::path::Rect;
use raster::scroll_bar::{self, Colors, Range};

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
    /// The columns and rows of tiles that are seen, and those that are to be drawn.
    tiles: [[u32; 4]; 2],
}

impl Sees {
    pub fn wants(&self) -> Wanted {
        in_pixels(self.tiles)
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

/// The columns and rows of tiles that a window of this size shows of a page from this place on, and those that it wants: one window's
/// height more above and below as far as half of the shared memory has room for them.
fn wanted(size: [u32; 2], at: [u32; 2]) -> [[u32; 4]; 2] {
    let [left, top] = at;
    let columns = [left / TILE, (left + size[0]).div_ceil(TILE)];
    let rows = [top / TILE, (top + size[1]).div_ceil(TILE)];
    let wide = (columns[1] - columns[0]).max(1);
    let room = u32::try_from(TILES / 2).expect("a few hundred") / wide;
    let more = room.saturating_sub(rows[1] - rows[0]) / 2;
    let more = more.min(size[1].div_ceil(TILE));
    let around = [rows[0].saturating_sub(more), rows[1] + more];
    [rows, around].map(|rows| [columns[0], rows[0], columns[1], rows[1]])
}

fn in_pixels(tiles: [[u32; 4]; 2]) -> Wanted {
    let [seen, all] = tiles.map(|tiles| {
        let [left, top, right, bottom] = tiles.map(|at| at * TILE);
        Area {
            left,
            top,
            right,
            bottom,
        }
    });
    Wanted { seen, all }
}

/// What a renderer is to draw before anything of the page was shown.
pub fn first(size: [u32; 2]) -> Wanted {
    in_pixels(wanted(size, [0, 0]))
}

/// A colour multiplied by its alpha over one of the window. The renderer's word for it may be no such colour.
fn over([r, g, b, alpha]: [u8; 4], below: u32) -> u32 {
    let [_, x, y, z] = below.to_be_bytes();
    let rest = 255 - u32::from(alpha);
    let mixed =
        |own: u8, below: u8| own.saturating_add(((u32::from(below) * rest + 127) / 255) as u8);
    u32::from_be_bytes([0, mixed(r, x), mixed(g, y), mixed(b, z)])
}

type Backdrops = backdrop::Kept<(PageId, [u32; 2], raster::path::Area, u32)>;

/// What of the pictures that came since the last one was drawn is not as it was there.
#[derive(Default)]
struct Changes {
    is_new: bool,
    /// All may be.
    is_all: bool,
    /// Of these tiles: the layer, the column and the row.
    tiles: HashSet<[u32; 3]>,
}

impl Changes {
    /// A renderer draws where a tile is only once a later frame without it was shown. So what has its place still, from each picture to the next,
    /// is as it was.
    fn comes(&mut self, old: Option<&Picture>, new: &Picture) {
        self.is_new = true;
        let old = old.filter(|old| old.page == new.page).map(|old| &old.frame);
        let layers = |of: &Frame| -> Vec<u32> { of.backdrops.iter().map(|of| of.layer).collect() };
        let is_alike = |old: &&Arc<Frame>| {
            (old.stills, old.ground) == (new.frame.stills, new.frame.ground)
                && layers(old) == layers(&new.frame)
        };
        let Some(old) = old.filter(is_alike) else {
            self.is_all = true;
            self.tiles.clear();
            return;
        };
        let named = |of: &Frame| -> HashSet<([u32; 3], u32)> {
            let name = |of: &Tile| ([of.layer, of.column, of.row], of.place);
            of.tiles.iter().map(name).collect()
        };
        let (had, has) = (named(old), named(&new.frame));
        let others = had.symmetric_difference(&has).map(|(tile, _)| *tile);
        if !self.is_all {
            self.tiles.extend(others);
        }
        // Where a page goes on unseen.
        if self.tiles.len() > 4 * TILES {
            self.is_all = true;
            self.tiles.clear();
        }
    }
}

#[derive(Default)]
pub struct PageView {
    picture: Option<Picture>,
    place: Place,
    /// How far the person has it scrolled, to the right and down.
    at: [f64; 2],
    /// How many turns of the wheel the page was told of, and how far each moves the window that the picture is not behind yet.
    turns: u32,
    ahead: VecDeque<[f64; 2]>,
    /// What the zone was told last.
    told: Option<Sees>,
    /// By the page, how far it is scrolled, where it is seen, and how wide the window is.
    backdrops: Backdrops,
    changes: Changes,
}

impl PageView {
    pub fn is_empty(&self) -> bool {
        self.picture.is_none()
    }

    /// Another picture, or none. Another page begins where it is, and one that its script scrolls goes there.
    pub fn show(&mut self, new: Option<Picture>) {
        let page = |of: &Option<Picture>| of.as_ref().map(|of| of.page);
        if page(&self.picture) != page(&new) {
            (self.turns, self.ahead) = (0, VecDeque::new());
        }
        // It may say of turns that nobody made.
        let had = new.as_ref().map_or(0, |new| new.frame.wheels);
        let left = self.turns.saturating_sub(had) as usize;
        self.ahead.drain(..self.ahead.len().saturating_sub(left));
        if let Some(new) = &new {
            self.changes.comes(self.picture.as_ref(), new);
        }
        self.picture = new;
        self.stands();
    }

    /// Where the picture has the page, with the turns of the wheel that it is not behind.
    fn stands(&mut self) {
        let frame = self.picture.as_ref().map(|of| &of.frame);
        let own = frame.map_or([0; 2], |frame| [frame.left, frame.top]);
        self.at = own.map(f64::from);
        for i in 0..self.ahead.len() {
            let by = self.ahead[i];
            self.at = [self.at[0] + by[0], self.at[1] + by[1]];
            self.within();
        }
        self.within();
    }

    /// Whose picture it is.
    pub fn page(&self) -> Option<PageId> {
        self.picture.as_ref().map(|of| of.page)
    }

    /// Where its area begins in the window.
    pub fn corner(&self) -> (f64, f64) {
        (self.place.left.into(), self.place.top.into())
    }

    /// Where it stands in the window.
    pub fn place(&mut self, place: Place) {
        self.place = place;
        self.stands();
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

    /// The person turned the wheel by so many pixels at this place of the window, which the page is told. Whether the picture moved.
    pub fn turn(&mut self, over: (f64, f64), delta: (f64, f64)) -> bool {
        let Some(picture) = &self.picture else {
            return false;
        };
        let was = self.scrolled();
        let corner = self.corner();
        let at = [
            over.0 - corner.0 + f64::from(was[0]),
            over.1 - corner.1 + f64::from(was[1]),
        ];
        let is_in = |of: &Area| {
            let sides = [[of.left, of.right], [of.top, of.bottom]];
            (0..2).all(|axis| {
                let [from, to] = sides[axis].map(f64::from);
                (from..to).contains(&at[axis])
            })
        };
        let is_held = picture.frame.holds.iter().any(is_in);
        self.turns += 1;
        self.ahead.push_back(match is_held {
            true => [0.0; 2],
            false => [delta.0, delta.1],
        });
        self.stands();
        self.scrolled() != was
    }

    fn within(&mut self) {
        let size = self
            .picture
            .as_ref()
            .map_or([0; 2], |of| [of.frame.width, of.frame.height]);
        let room = self.room();
        self.at = std::array::from_fn(|axis| {
            let most = size[axis].saturating_sub(room[axis]);
            self.at[axis].clamp(0.0, f64::from(most))
        });
    }

    /// How much of the page is seen: the area without its scroll bars.
    fn room(&self) -> [u32; 2] {
        let frame = self.picture.as_ref().map(|of| &of.frame);
        let bars = frame.map_or([0; 2], |frame| [frame.across, frame.down]);
        let Place { width, height, .. } = self.place;
        [
            width.saturating_sub(bars[0]),
            height.saturating_sub(bars[1]),
        ]
    }

    /// The bars and the corner between them, in the area's own pixels.
    fn bars(&self, frame: &Frame) -> List {
        let Place { width, height, .. } = self.place;
        let [wide, high] = self.room();
        let seen = [wide, high];
        let whole = [frame.width, frame.height];
        let scrolled = self.scrolled();
        let range = |axis: usize| Range {
            seen: seen[axis] as f32,
            whole: whole[axis] as f32,
            at: scrolled[axis] as f32,
        };
        let rect = |[left, top]: [u32; 2], [right, bottom]: [u32; 2]| {
            Rect::new(left as f32, top as f32, right as f32, bottom as f32)
        };
        let color = |of: u32| {
            let [_, red, green, blue] = of.to_be_bytes();
            [red, green, blue, 255]
        };
        let colors = Colors {
            thumb: color(frame.thumb),
            track: color(frame.track),
        };
        let mut all = Vec::new();
        if wide < width {
            let area = rect([wide, 0], [width, high]);
            all.extend(scroll_bar::shapes(area, true, range(1), colors));
        }
        if high < height {
            let area = rect([0, high], [wide, height]);
            all.extend(scroll_bar::shapes(area, false, range(0), colors));
        }
        if wide < width && high < height {
            let corner = Shape::Rect(rect([wide, high], [width, height]));
            all.push((corner, colors.track));
        }
        let item = |(shape, color)| Item {
            transform: None,
            clip: None,
            group: None,
            shape,
            paint: Paint::Color(color),
            mode: Mode::SrcOver,
        };
        List {
            items: all.into_iter().map(item).collect(),
            ..List::default()
        }
    }

    fn paint_bars(&self, frame: &Frame, target: &mut [u32], across: u32) {
        let Place {
            left,
            top,
            width,
            height,
        } = self.place;
        let list = self.bars(frame);
        let side = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
        let whole = raster::path::Area {
            left: 0,
            top: 0,
            right: side(width),
            bottom: side(height),
        };
        let [wide, high] = self.room().map(side);
        let picture = raster::list::Picture::new(&list, whole);
        for part in [
            raster::path::Area {
                left: wide,
                ..whole
            },
            raster::path::Area {
                top: high,
                right: wide,
                ..whole
            },
        ] {
            if part.is_empty() {
                continue;
            }
            let mut tile = raster::Tile::new(part);
            picture.draw(&mut tile);
            let rows = tile.pixels.chunks_exact(part.width() as usize);
            for (y, row) in (part.top..).zip(rows) {
                let start = (top as usize + y as usize) * across as usize;
                let from = left as usize + part.left as usize;
                let to = (from + row.len()).min(across as usize);
                let Some(line) = target.get_mut(start + from.min(to)..start + to) else {
                    break;
                };
                for (to, [r, g, b, _]) in line.iter_mut().zip(row) {
                    *to = u32::from_be_bytes([0, *r, *g, *b]);
                }
            }
        }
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
    pub fn paint(&mut self, target: &mut [u32], width: u32) {
        let mut backdrops = std::mem::take(&mut self.backdrops);
        let changes = std::mem::take(&mut self.changes);
        self.paint_with((&mut backdrops, &changes), target, width);
        self.backdrops = backdrops;
    }

    fn paint_with(
        &self,
        (backdrops, changes): (&mut Backdrops, &Changes),
        target: &mut [u32],
        width: u32,
    ) {
        let Some(Picture {
            page,
            memory,
            frame,
        }) = &self.picture
        else {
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
        let mut line = [[0; 4]; TILE as usize];
        let mut tiles: Vec<&Tile> = frame
            .tiles
            .iter()
            .filter(|tile| tile.layer < LAYERS)
            .collect();
        tiles.sort_by_key(|tile| tile.layer);
        let [wide, high] = self.room();
        let side = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
        let room = raster::path::Area {
            left: side(left),
            top: side(top),
            right: side(left.saturating_add(wide).min(width)),
            bottom: side(
                top.saturating_add(high)
                    .min(target.len() as u32 / width.max(1)),
            ),
        };
        let scrolled = self.scrolled();
        // How far a layer is scrolled, and where a tile of it begins in the window.
        let gone = |layer: u32| match frame.stills >> layer & 1 {
            0 => scrolled.map(i64::from),
            _ => [0; 2],
        };
        let corner = |[layer, column, row]: [u32; 3]| {
            let [x, y] = gone(layer);
            let at = |at: u32, scrolled: i64, from: u32| {
                i64::from(at) * i64::from(TILE) - scrolled + i64::from(from)
            };
            [at(column, x, left), at(row, y, top)]
        };
        backdrops.begin((*page, scrolled, room, width), changes.is_new);
        // What of the window is not as it was, of the layers so far.
        let mut changed = changes.is_all.then_some(room);
        let changes: Vec<(u32, raster::path::Area)> = changes
            .tiles
            .iter()
            .filter(|[layer, ..]| *layer < LAYERS)
            .map(|tile| {
                let side = |v: i64| i32::try_from(v).unwrap_or(i32::MAX);
                let [x, y] = corner(*tile);
                let area = raster::path::Area {
                    left: side(x),
                    top: side(y),
                    right: side(x + i64::from(TILE)),
                    bottom: side(y + i64::from(TILE)),
                };
                (tile[0], area.meet(room))
            })
            .collect();
        for tile in tiles {
            let backdrop = frame.backdrops.iter().find(|of| of.layer == tile.layer);
            let made = backdrop.and_then(|of| {
                let [x, y] = gone(tile.layer);
                let by = [i64::from(left) - x, i64::from(top) - y];
                let below = changes.iter().filter(|(layer, _)| *layer < of.layer);
                changed = below.fold(changed, |changed, (_, area)| {
                    backdrop::around(changed, *area)
                });
                backdrops.picture(of, by, room, (target, width), &mut changed)
            });
            let [across, down] = corner([tile.layer, tile.column, tile.row]);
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
                if backdrop.is_some() {
                    if let Some(made) = made {
                        backdrop::lay(made, (from, down + i64::from(inside)), line, row);
                    }
                    continue;
                }
                for (to, own) in row.iter_mut().zip(line) {
                    *to = match tile.layer {
                        0 => u32::from_be_bytes([0, own[0], own[1], own[2]]),
                        _ => over(*own, *to),
                    };
                }
            }
        }
        self.paint_bars(frame, target, width);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_messages::List as Few;
    use apiclient_messages::picture::{Backdrop, FILTERED, MEMORY, Number, STEPS, Step};

    fn picture(number: u32, height: u32, (top, wheels): (u32, u32), holds: Vec<Area>) -> Picture {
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
            layer: 0,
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
                wheels,
                across: 0,
                down: 0,
                thumb: 0,
                track: 0,
                holds: Few::new(holds).expect("a few"),
                ground: 0x00AB_CDEF,
                stills: 0,
                tiles: Few::new(vec![tile]).expect("one"),
                backdrops: Few::new(Vec::new()).expect("none"),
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
        view.show(Some(picture(1, 1000, (0, 0), Vec::new())));
        assert!(view.turn((20.0, 20.0), (50.0, 420.0)));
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
        assert!(view.turn((20.0, 20.0), (0.0, 9000.0)));
        assert_eq!(view.scrolled(), [0, 900]);
        assert!(!view.turn((20.0, 20.0), (0.0, 1.0)));
    }

    /// Half of a red one that stands still over a green one that goes by.
    #[test]
    fn a_layer_that_stands_still_is_over_what_goes_by() {
        let mut view = PageView::default();
        view.place(Place {
            width: 300,
            height: 100,
            ..Place::default()
        });
        let below = picture(1, 1000, (100, 0), Vec::new());
        let pixels = (TILE * TILE) as usize;
        let red = vec![[128, 0, 0, 128]; pixels];
        below.memory.write(4 * TILE_BYTES, &red);
        let green = vec![[0, 200, 0, 255]; pixels];
        below.memory.write(3 * TILE_BYTES, &green);
        let tile = |place, layer| Tile {
            place,
            column: 0,
            row: 0,
            layer,
        };
        let frame = Frame {
            stills: 2,
            tiles: Few::new(vec![tile(4, 1), tile(3, 0)]).expect("two"),
            ..Frame::clone(&below.frame)
        };
        view.show(Some(Picture {
            frame: Arc::new(frame),
            ..below
        }));
        let seen = |view: &mut PageView| {
            let mut target = vec![1; 300 * 100];
            view.paint(&mut target, 300);
            [target[0], target[99 * 300]]
        };
        assert_eq!(seen(&mut view), [0x80_6400; 2]);
        assert!(view.turn((20.0, 20.0), (0.0, 60.0)));
        // The green one ends at row 256 of the page, 96 below the upper edge.
        assert_eq!(seen(&mut view), [0x80_6400, 0xD5_6677]);
    }

    /// The left half of a layer that stands still turns what goes by below it into its opposite.
    #[test]
    fn a_layer_that_filters_has_what_is_below_it_as_that_goes_by() {
        let mut view = PageView::default();
        view.place(Place {
            left: 2,
            top: 3,
            width: 300,
            height: 100,
        });
        let below = picture(1, 1000, (100, 0), Vec::new());
        let row: Vec<_> = (0..TILE)
            .map(|x| [0, 0, 0, if x < 128 { 255 } else { 0 }])
            .collect();
        below
            .memory
            .write(4 * TILE_BYTES, &row.repeat(TILE as usize));
        let green = vec![[0, 200, 0, 255]; (TILE * TILE) as usize];
        below.memory.write(3 * TILE_BYTES, &green);
        let tile = |place, layer| Tile {
            place,
            column: 0,
            row: 0,
            layer,
        };
        let mut by = [0.0; 20];
        for at in 0..3 {
            (by[at * 5 + at], by[at * 5 + 4]) = (-1.0, 1.0);
        }
        by[18] = 1.0;
        let number = |v: f32| Number(v);
        let backdrop = Backdrop {
            layer: 1,
            area: Area {
                left: 0,
                top: 0,
                right: 200,
                bottom: 50,
            },
            map: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0].map(number),
            steps: Few::new(vec![Step::Colors { by: by.map(number) }]).expect("one"),
        };
        let frame = Frame {
            stills: 2,
            tiles: Few::new(vec![tile(4, 1), tile(3, 0)]).expect("two"),
            backdrops: Few::new(vec![backdrop]).expect("one"),
            ..Frame::clone(&below.frame)
        };
        view.show(Some(Picture {
            frame: Arc::new(frame),
            ..below
        }));
        let seen = |view: &mut PageView| {
            let mut target = vec![1; 310 * 110];
            view.paint(&mut target, 310);
            [(2, 3), (129, 52), (130, 3), (2, 53), (2, 39)].map(|(x, y)| target[y * 310 + x])
        };
        let (own, other, ground) = (0xC800, 0xFF_37FF, 0x54_3210);
        assert_eq!(seen(&mut view), [other, other, own, own, other]);
        // The green one ends at row 256 of the page, 36 below the upper edge.
        assert!(view.turn((20.0, 20.0), (0.0, 120.0)));
        assert_eq!(seen(&mut view), [other, ground, own, 0xAB_CDEF, ground]);
    }

    /// What the window kept of the pictures before is what it makes of each picture alone, and what changed nothing is not made again.
    #[test]
    fn a_picture_that_follows_others_is_drawn_as_it_is_alone() {
        let memory = Arc::new(Region::new(MEMORY));
        // Each tile has a pattern of its own, and lets through what is below it here and there.
        for place in 0..24_u32 {
            let pixel = |at: u32| {
                let [x, y] = [at % TILE, at / TILE];
                let v = ((x / 9 + place * 5) * (y / 7 + place) * 37 % 256) as u8;
                let alpha = [255, 0, 130][((x / 40 + y / 30 + place) % 3) as usize];
                [v, v / 2, 255 - v, 255].map(|v| (u32::from(v) * alpha / 255) as u8)
            };
            let all: Vec<_> = (0..TILE * TILE).map(pixel).collect();
            memory.write(place as usize * TILE_BYTES, &all);
        }
        let place = Place {
            left: 7,
            top: 5,
            width: 500,
            height: 400,
        };
        let seen = |view: &mut PageView| {
            let mut target = vec![0x33_4455; 520 * 420];
            view.paint(&mut target, 520);
            target
        };
        let shadow = Step::Shadow {
            across: Number(30.0),
            down: Number(-20.0),
            sigma: Number(2.0),
            color: 0x40_00FF,
        };
        let filter = |layer, [left, right]: [u32; 2], steps: Vec<Step>| Backdrop {
            layer,
            area: Area {
                left,
                top: 20,
                right,
                bottom: 380,
            },
            map: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0].map(Number),
            steps: Few::new(steps).expect("a few"),
        };
        let blur = |sigma| Step::Blur {
            sigma: Number(sigma),
        };
        let two = |right| {
            vec![
                filter(1, [30, 300], vec![blur(4.0)]),
                filter(2, [100, right], vec![blur(2.0), shadow.clone()]),
            ]
        };
        // The places of two tiles of each layer, beside each other, and the filters.
        let pictures = [
            ([[0, 1], [2, 3], [4, 5], [6, 7]], two(460)),
            ([[0, 8], [2, 3], [4, 5], [6, 7]], two(460)),
            ([[0, 8], [2, 3], [4, 5], [9, 7]], two(460)),
            ([[0, 8], [10, 3], [4, 5], [9, 7]], two(460)),
            ([[11, 8], [10, 3], [4, 12], [9, 7]], two(460)),
            ([[11, 8], [10, 3], [4, 12], [9, 7]], two(300)),
            ([[11, 8], [10, 3], [4, 12], [9, 7]], two(300)[1..].to_vec()),
            ([[11, 13], [10, 3], [4, 12], [9, 7]], two(460)),
        ];
        let mut view = PageView::default();
        view.place(place);
        for (number, (places, backdrops)) in (1..).zip(pictures) {
            let tiles = (0..).zip(places).flat_map(|(layer, places)| {
                (0..).zip(places).map(move |(column, place)| Tile {
                    place,
                    column,
                    row: 0,
                    layer,
                })
            });
            let new = picture(number, 1000, (0, 0), Vec::new());
            let frame = Frame {
                width: 600,
                stills: 0b1110,
                tiles: Few::new(tiles.collect()).expect("eight"),
                backdrops: Few::new(backdrops).expect("two"),
                ..Frame::clone(&new.frame)
            };
            let new = || Picture {
                page: PageId::for_test(7),
                memory: memory.clone(),
                frame: Arc::new(frame.clone()),
            };
            view.show(Some(new()));
            if number == 5 {
                // It is not drawn, and the next one has what changed.
                continue;
            }
            let mut alone = PageView::default();
            alone.place(place);
            alone.show(Some(new()));
            assert!(seen(&mut view) == seen(&mut alone), "picture {number}");
        }
        // A tile that says it is as it was is taken for that, below what filters it.
        let last = seen(&mut view);
        let made = |view: &PageView| {
            let own = view.backdrops.made(1).expect("it filters");
            own.pixels.to_vec()
        };
        let before = made(&view);
        let shown = view.picture.take().expect("it is there");
        let frame = Arc::new(Frame::clone(&shown.frame));
        view.picture = Some(shown);
        memory.write(11 * TILE_BYTES, &[[9; 4]; (TILE * TILE) as usize]);
        view.show(Some(Picture {
            page: PageId::for_test(7),
            memory,
            frame,
        }));
        assert!(seen(&mut view) != last && made(&view) == before);
    }

    /// A frame that asks for more than the window does: each of its layers makes what is below it a little lighter.
    #[test]
    fn what_a_frame_asks_beyond_the_limit_is_not_filtered() {
        let of = |steps: Vec<Step>| {
            let below = picture(1, 1000, (0, 0), Vec::new());
            let black = vec![[0, 0, 0, 255]; (TILE * TILE) as usize];
            below.memory.write(3 * TILE_BYTES, &black);
            let tile = |layer| Tile {
                place: 3,
                column: 0,
                row: 0,
                layer,
            };
            let area = Area {
                left: 0,
                top: 0,
                right: u32::MAX,
                bottom: u32::MAX,
            };
            let backdrop = |layer| Backdrop {
                layer,
                area: area.clone(),
                map: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0].map(Number),
                steps: Few::new(steps.clone()).expect("a few"),
            };
            let frame = Frame {
                stills: u32::MAX,
                tiles: Few::new((0..LAYERS).map(tile).collect()).expect("one for each"),
                backdrops: Few::new((1..LAYERS).map(backdrop).collect()).expect("so many"),
                ..Frame::clone(&below.frame)
            };
            let memory = below.memory.clone();
            let mut view = PageView::default();
            view.place(Place {
                width: 300,
                height: 200,
                ..Place::default()
            });
            view.show(Some(Picture {
                frame: Arc::new(frame),
                ..below
            }));
            let mut target = vec![1; 300 * 200];
            view.paint(&mut target, 300);
            // The same picture again is not filtered again.
            let first = target[0];
            memory.write(3 * TILE_BYTES, &[[9, 9, 9, 255]; TILE as usize]);
            view.paint(&mut target, 300);
            let has_any = first != 0;
            assert_eq!(target[0], if has_any { first } else { 0x09_0909 });
            first & 0xFF
        };
        let mut lighter = [0.0; 20];
        for at in 0..3 {
            (lighter[at * 5 + at], lighter[at * 5 + 4]) = (1.0, 2.0 / 255.0);
        }
        lighter[18] = 1.0;
        let lighter = Step::Colors {
            by: lighter.map(Number),
        };
        let fit = FILTERED / (300 * 200);
        assert!(fit < u64::from(LAYERS - 1));
        assert_eq!(u64::from(of(vec![lighter.clone()])), 2 * fit);
        // A blur that reaches far is as much as all that it reaches, however large it says it is.
        let sigma = Number(f32::MAX);
        assert_eq!(of(vec![lighter.clone(), Step::Blur { sigma }]), 0);
        let far = Step::Shadow {
            across: Number(f32::MIN),
            down: Number(f32::MAX),
            sigma,
            color: 0xFF,
        };
        assert_eq!(of(vec![far; STEPS]), 0);
    }

    #[test]
    fn a_later_picture_stays_where_the_person_is() {
        let mut view = PageView::default();
        view.place(Place {
            width: 300,
            height: 100,
            ..Place::default()
        });
        view.show(Some(picture(1, 1000, (0, 0), Vec::new())));
        let first = view.sees().expect("the first");
        assert_eq!(view.sees(), None);
        view.turn((20.0, 20.0), (0.0, 300.0));
        view.show(Some(picture(2, 1200, (0, 0), Vec::new())));
        assert_eq!(view.scrolled(), [0, 300]);
        assert_ne!(view.sees(), Some(first));
        // The page has it elsewhere behind that turn, and nowhere yet with the next one.
        view.show(Some(picture(3, 1200, (40, 1), Vec::new())));
        assert_eq!(view.scrolled(), [0, 40]);
        assert!(view.turn((20.0, 20.0), (0.0, 10.0)));
        view.show(Some(picture(4, 1200, (60, 1), Vec::new())));
        assert_eq!(view.scrolled(), [0, 70]);
    }

    /// Over a list that scrolls by itself the page says first what the turn did.
    #[test]
    fn a_turn_that_may_be_for_something_else_waits_for_the_page() {
        let mut view = PageView::default();
        view.place(Place {
            left: 10,
            width: 300,
            height: 100,
            ..Place::default()
        });
        let list = Area {
            left: 0,
            top: 300,
            right: 50,
            bottom: 400,
        };
        view.show(Some(picture(1, 1000, (0, 0), vec![list])));
        assert!(view.turn((20.0, 20.0), (0.0, 310.0)));
        assert!(!view.turn((20.0, 20.0), (0.0, 50.0)));
        assert!(view.turn((70.0, 20.0), (0.0, 50.0)));
        view.show(Some(picture(2, 1000, (310, 2), Vec::new())));
        assert_eq!(view.scrolled(), [0, 360]);
    }

    #[test]
    fn no_window_wants_more_than_half_of_the_memory() {
        for size in [[1280, 720], [3840, 2160], [100, 4000]] {
            let [_, [left, top, right, bottom]] = wanted(size, [700, 90_000]);
            assert!(
                (right - left) * (bottom - top) <= TILES as u32 / 2,
                "{size:?}"
            );
            assert!(top * TILE <= 90_000 && bottom * TILE >= 90_000 + size[1]);
        }
    }
}
