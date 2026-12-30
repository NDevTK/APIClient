//! The pictures of the window's scroll bars where the page says how those look (docs/renderer-design.md §12), as lines of pixels: a bar is mostly
//! of the same ones over a long way.
//!
//! Residual. Not covered: what a thumb has outside of its own box, as an outline or a shadow. The next diff builds: the area that the thumb's
//! list reaches as the area of its picture. Absence shows as: a thumb of the window without the line around it that Chrome has.

use apiclient_messages::picture::{Bar, TILE};
use raster::image::Album;
use raster::list::{List, Picture, Place, Shape};
use raster::matrix::Matrix;
use raster::path::{Area, Rect};
use raster::{Pixel, Tile};
use renderer_solver::{OwnBars, Thumb};
use std::sync::Arc;

/// The parts, and their pixels as `Bar` has them.
#[derive(Clone, PartialEq, Default)]
pub struct Pictures {
    pub parts: Vec<Bar>,
    pub pixels: Vec<Pixel>,
}

/// `ground`: what is below them, none where another document is.
pub fn pictures(own: &OwnBars, ground: Option<Pixel>, album: &Arc<Album>) -> Pictures {
    let none = [0; 4];
    let mut all = Pictures::default();
    let mut put = |list: &List, area: Rect, is_down: bool, goes: f32, ground: Pixel| {
        let area = Area {
            left: area.left as i32,
            top: area.top as i32,
            right: area.right as i32,
            bottom: area.bottom as i32,
        };
        let mut tile = Tile::new(area);
        tile.pixels.fill(ground);
        let picture = Picture::with_images(list, area, album.clone());
        picture.draw(&mut tile);
        all.put(&tile, is_down, goes as u32);
    };
    let ground = ground.unwrap_or(none);
    let ways = [false, true];
    for (area, is_down) in own.bars.iter().zip(ways) {
        if let Some(area) = area {
            put(&own.below, *area, is_down, 0.0, ground);
        }
    }
    if let Some(area) = own.corner {
        put(&own.below, area, true, 0.0, ground);
    }
    for (thumb, is_down) in own.thumbs.iter().zip(ways) {
        if let Some(Thumb { area, goes, list }) = thumb {
            put(list, *area, is_down, *goes, none);
        }
    }
    all
}

impl Pictures {
    /// More lines than the place has room for go on as the last one.
    fn put(&mut self, tile: &Tile, is_down: bool, goes: u32) {
        let Area { left, top, .. } = tile.area;
        let [wide, high] = [tile.area.width(), tile.area.height()].map(|side| side.max(0) as usize);
        let (across, along) = if is_down { (wide, high) } else { (high, wide) };
        let first = self.pixels.len();
        let (mut lines, mut long) = (0, 0_u32);
        let mut line = vec![[0; 4]; across];
        for at in 0..along {
            for (beside, own) in line.iter_mut().enumerate() {
                let [x, y] = if is_down { [beside, at] } else { [at, beside] };
                *own = tile.pixels[y * wide + x];
            }
            let begins = self.pixels.len() - lines.min(1) * across;
            let has_room = self.pixels.len() + across < (TILE * TILE) as usize;
            if lines > 0 && (!has_room || self.pixels[begins..] == line[..]) {
                long += 1;
                self.pixels[begins - 1] = long.to_le_bytes();
            } else if has_room {
                long = 1;
                self.pixels.push(long.to_le_bytes());
                self.pixels.extend_from_slice(&line);
                lines += 1;
            }
        }
        self.parts.push(Bar {
            is_down,
            left: left.max(0) as u32,
            top: top.max(0) as u32,
            wide: across as u32,
            goes,
            first: first as u32,
            lines: lines as u32,
        });
    }
}

/// Lays them into the picture of a window that is so large, as far as it is scrolled.
pub fn put(own: &OwnBars, [size, seen, whole, scrolled]: [[u32; 2]; 4], to: &mut List, at: Place) {
    let window = Shape::Rect(Rect::new(0.0, 0.0, size[0] as f32, size[1] as f32));
    to.lay(own.below.clone(), at, window.clone(), Matrix::IDENTITY);
    for (axis, thumb) in own.thumbs.iter().enumerate() {
        let Some(thumb) = thumb else { continue };
        let most = whole[axis].saturating_sub(seen[axis]) as f32;
        let mut by = [0.0; 2];
        by[axis] = thumb.moved(scrolled[axis] as f32, most);
        let matrix = Matrix::shift(by[0], by[1]);
        to.lay(thumb.list.clone(), at, window.clone(), matrix);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_that_are_alike_are_one() {
        let area = Area {
            left: 4,
            top: 2,
            right: 6,
            bottom: 7,
        };
        let mut tile = Tile::new(area);
        tile.pixels.fill([1, 2, 3, 255]);
        tile.pixels[2 * 2] = [9, 0, 0, 255];
        let (own, other) = ([1, 2, 3, 255], [9, 0, 0, 255]);
        let long = |long: u32| long.to_le_bytes();
        let mut all = Pictures::default();
        all.put(&tile, true, 7);
        let down = [long(2), own, own, long(1), other, own, long(2), own, own];
        assert_eq!(all.pixels, down);
        all.put(&tile, false, 0);
        let across = [
            long(1),
            own,
            own,
            other,
            own,
            own,
            long(1),
            own,
            own,
            own,
            own,
            own,
        ];
        assert_eq!(all.pixels[9..], across);
        let [down, across] = &all.parts[..] else {
            panic!("each is one");
        };
        assert_eq!((down.left, down.top, down.wide, down.goes), (4, 2, 2, 7));
        assert_eq!((down.first, down.lines), (0, 3));
        assert_eq!((across.wide, across.first, across.lines), (5, 9, 2));
        assert!(down.is_whole() && across.is_whole());
    }
}
