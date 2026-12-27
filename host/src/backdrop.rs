//! What the window makes of the picture below one of a page's layers: filter-effects-2 §2.1 Filtering and Clipping. It is done here since the
//! layers below move by themselves as the person scrolls.
//!
//! The thread that does it has the window's own controls too, and a page says how much there is to do. So it is done within `FILTERED` for a
//! picture, whatever the frame says, and what it came to is kept until the picture, its place or the window is another.

use apiclient_messages::picture::{Backdrop, FILTERED, Step};
use raster::Tile;
use raster::filter::{Filter, Made};
use raster::matrix::Matrix;
use raster::path::Area;

/// The filters of a layer. Its numbers are the renderer's word, of which the raster takes any.
fn filters(of: &Backdrop) -> Made {
    let [a, b, c, d, e, f] = of.map.map(|number| number.0);
    let step = |step: &Step| match step {
        Step::Colors { by } => {
            let row = |row: usize| std::array::from_fn(|at| by[row * 5 + at].0);
            Filter::Colors(std::array::from_fn(row))
        }
        Step::Blur { sigma } => Filter::Blur(sigma.0),
        Step::Shadow {
            across,
            down,
            sigma,
            color,
        } => Filter::Shadow([across.0, down.0], sigma.0, color.to_be_bytes()),
    };
    let steps: Vec<Filter> = of.steps.iter().map(step).collect();
    Made::new(&steps, &Matrix { a, b, c, d, e, f })
}

/// What the layers of a picture came to, for as long as all that is below them is the same.
pub struct Kept<Key> {
    key: Option<Key>,
    made: Vec<(u32, Option<Tile>)>,
    /// How much of `FILTERED` is left.
    left: u64,
}

impl<Key> Default for Kept<Key> {
    fn default() -> Kept<Key> {
        Kept {
            key: None,
            made: Vec::new(),
            left: 0,
        }
    }
}

impl<Key: PartialEq> Kept<Key> {
    pub fn begin(&mut self, key: Key) {
        if self.key.as_ref() != Some(&key) {
            (self.key, self.left) = (Some(key), FILTERED);
            self.made.clear();
        }
    }

    /// What the filters of a layer that is moved so far make of the window's pixels, `width` to a row, within `room`. None where nothing of it
    /// is there, or it is too much.
    pub fn picture(
        &mut self,
        of: &Backdrop,
        by: [i64; 2],
        room: Area,
        pixels: (&[u32], u32),
    ) -> Option<&Tile> {
        let known = self.made.iter().position(|(layer, _)| *layer == of.layer);
        let known = known.unwrap_or_else(|| {
            let made = picture(of, by, room, pixels, &mut self.left);
            self.made.push((of.layer, made));
            self.made.len() - 1
        });
        self.made[known].1.as_ref()
    }
}

fn picture(
    of: &Backdrop,
    [x, y]: [i64; 2],
    room: Area,
    (pixels, width): (&[u32], u32),
    left: &mut u64,
) -> Option<Tile> {
    let side = |v: u32, by: i64| i32::try_from(i64::from(v) + by).unwrap_or(i32::MAX);
    let area = Area {
        left: side(of.area.left, x),
        top: side(of.area.top, y),
        right: side(of.area.right, x),
        bottom: side(of.area.bottom, y),
    };
    let area = area.meet(room);
    if area.is_empty() {
        return None;
    }
    let filters = filters(of);
    *left = left.checked_sub(filters.cost(area))?;
    let mut below = Tile::new(area);
    let rows = below.pixels.chunks_exact_mut(area.width() as usize);
    for (y, row) in (area.top..).zip(rows) {
        let start = y as usize * width as usize;
        let own = &pixels[start + area.left as usize..start + area.right as usize];
        for (to, from) in row.iter_mut().zip(own) {
            let [_, r, g, b] = from.to_be_bytes();
            *to = [r, g, b, 0xFF];
        }
    }
    Some(filters.behind(&below, area, area))
}

/// Lays it on a row of the window's pixels from this place on, so far as the row of its layer says by its alpha.
pub fn lay(made: &Tile, (x, y): (i64, i64), cover: &[[u8; 4]], row: &mut [u32]) {
    let area = made.area;
    let Ok(y) = i32::try_from(y) else {
        return;
    };
    if !(area.top..area.bottom).contains(&y) {
        return;
    }
    let start = (y - area.top) as usize * area.width() as usize;
    let own = &made.pixels[start..start + area.width() as usize];
    let place = |x: i64| usize::try_from(x).unwrap_or(0);
    let (own, skipped) = (
        &own[place(x - i64::from(area.left)).min(own.len())..],
        place(i64::from(area.left) - x),
    );
    let cover = cover.iter().map(|pixel| pixel[3]);
    for ((to, cover), own) in row.iter_mut().zip(cover).skip(skipped).zip(own) {
        *to = laid(*own, cover, *to);
    }
}

fn laid([r, g, b, alpha]: [u8; 4], cover: u8, below: u32) -> u32 {
    let [_, x, y, z] = below.to_be_bytes();
    let cover = u32::from(cover);
    let rest = 255 * 255 - u32::from(alpha) * cover;
    let mixed = |own: u8, below: u8| {
        let sum = u32::from(own) * cover * 255 + u32::from(below) * rest;
        ((sum + 32_512) / 65_025).min(255) as u8
    };
    u32::from_be_bytes([0, mixed(r, x), mixed(g, y), mixed(b, z)])
}
