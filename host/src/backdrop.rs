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

/// What the filters of a layer made of the window's pixels, and by what.
struct Known {
    of: Backdrop,
    by: [i64; 2],
    /// None where nothing of it is there, or it is too much.
    made: Option<Tile>,
    /// The picture that is drawn now has the layer.
    is_seen: bool,
}

/// What the layers of a picture came to. The next picture has of each what stands where nothing below it changed.
pub struct Kept<Key> {
    key: Option<Key>,
    known: Vec<Known>,
    /// How much of `FILTERED` is left.
    left: u64,
}

impl<Key> Default for Kept<Key> {
    fn default() -> Kept<Key> {
        Kept {
            key: None,
            known: Vec::new(),
            left: 0,
        }
    }
}

/// An area around two, of which one may be nothing.
pub fn around(one: Option<Area>, other: Area) -> Option<Area> {
    match other.is_empty() {
        true => one,
        false => Some(one.map_or(other, |one| one.with(other))),
    }
}

impl<Key: PartialEq> Kept<Key> {
    /// `key`: where all of it stands. `is_new`: another picture is drawn than was the last time.
    pub fn begin(&mut self, key: Key, is_new: bool) {
        if self.key.as_ref() != Some(&key) {
            self.key = Some(key);
            self.known.clear();
        } else if is_new {
            self.known.retain(|of| of.is_seen);
        } else {
            return;
        }
        self.known.iter_mut().for_each(|of| of.is_seen = false);
        self.left = FILTERED;
    }

    /// What the filters of a layer that is moved so far make of the window's pixels, `width` to a row, within `room`. None where nothing of it
    /// is there, or it is too much. `changed`: what of the window below the layer is not as it was in the last picture; what the filters
    /// change is put to that.
    pub fn picture(
        &mut self,
        of: &Backdrop,
        by: [i64; 2],
        room: Area,
        pixels: (&[u32], u32),
        changed: &mut Option<Area>,
    ) -> Option<&Tile> {
        let at = self.known.iter().position(|own| own.of.layer == of.layer);
        let is_as_before = |own: &Known| own.by == by && own.of == *of;
        let at = match at {
            Some(at) if self.known[at].is_seen => at,
            Some(at) if is_as_before(&self.known[at]) => {
                let own = &mut self.known[at];
                own.is_seen = true;
                own.renew(changed, pixels, &mut self.left);
                at
            }
            old => {
                let old = old.map(|at| self.known.swap_remove(at));
                let was = old.and_then(|old| old.made).map(|made| made.area);
                *changed = was.map_or(*changed, |was| around(*changed, was));
                let area = placed(of, by).meet(room);
                *changed = around(*changed, area);
                let filters = filters(of);
                let made = (!area.is_empty())
                    .then(|| drawn(&filters, (area, area), pixels, &mut self.left));
                self.known.push(Known {
                    of: of.clone(),
                    by,
                    made: made.flatten(),
                    is_seen: true,
                });
                self.known.len() - 1
            }
        };
        self.known[at].made.as_ref()
    }
}

#[cfg(test)]
impl<Key> Kept<Key> {
    pub fn made(&self, layer: u32) -> Option<&Tile> {
        let own = self.known.iter().find(|own| own.of.layer == layer)?;
        own.made.as_ref()
    }
}

impl Known {
    /// Makes again what shows some of what changed.
    fn renew(&mut self, changed: &mut Option<Area>, pixels: (&[u32], u32), left: &mut u64) {
        let (Some(made), Some(area)) = (&mut self.made, *changed) else {
            return;
        };
        let filters = filters(&self.of);
        let by = filters.reach();
        let area = Area {
            left: area.left.saturating_sub(by),
            top: area.top.saturating_sub(by),
            right: area.right.saturating_add(by),
            bottom: area.bottom.saturating_add(by),
        };
        let (area, bounds) = (area.meet(made.area), made.area);
        if area.is_empty() {
            return;
        }
        *changed = around(*changed, area);
        match drawn(&filters, (area, bounds), pixels, left) {
            Some(part) => made.put(&part),
            None => {
                *changed = around(*changed, bounds);
                self.made = None;
            }
        }
    }
}

/// Where it stands in the window.
pub fn placed(of: &Backdrop, [x, y]: [i64; 2]) -> Area {
    let side = |v: u32, by: i64| i32::try_from(i64::from(v) + by).unwrap_or(i32::MAX);
    Area {
        left: side(of.area.left, x),
        top: side(of.area.top, y),
        right: side(of.area.right, x),
        bottom: side(of.area.bottom, y),
    }
}

/// What the filters make in a part of an area at whose sides the pixels are mirrored.
fn drawn(
    filters: &Made,
    (area, bounds): (Area, Area),
    (pixels, width): (&[u32], u32),
    left: &mut u64,
) -> Option<Tile> {
    *left = left.checked_sub(filters.cost(area))?;
    let mut below = Tile::new(filters.needs_below(area, bounds));
    let from = below.area;
    let rows = below.pixels.chunks_exact_mut(from.width() as usize);
    for (y, row) in (from.top..).zip(rows) {
        let start = y as usize * width as usize;
        let own = &pixels[start + from.left as usize..start + from.right as usize];
        for (to, from) in row.iter_mut().zip(own) {
            let [_, r, g, b] = from.to_be_bytes();
            *to = [r, g, b, 0xFF];
        }
    }
    Some(filters.behind(&below, area, bounds))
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
