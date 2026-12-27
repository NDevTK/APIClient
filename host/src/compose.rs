//! Puts the layers of a page's frame together in the window (docs/renderer-design.md §12): where each stands, what cuts it off, and
//! which part of the window is another than it was.
//!
//! A frame's numbers are the renderer's word, so each is met with the window's own, and what the layers cost is counted here: see
//! `COVERED`.

use apiclient_messages::picture::{
    Cut, Embed, Frame, Ground, Layer, TILE, TILE_BYTES, Tile, covers,
};
use apiclient_sandbox::region::Region;
use raster::path::Area;

/// Where a layer or what moves it stands in the window.
#[derive(Clone, PartialEq, Debug)]
pub struct Stand {
    /// Where its own corner is.
    pub origin: [i64; 2],
    /// What of the window it shows something in, and what is cut off of that at round corners.
    pub clip: Area,
    rounds: Vec<Round>,
}

/// A part of the window whose corners are round by these radii, clockwise from the upper left one.
#[derive(Clone, PartialEq, Debug)]
struct Round {
    of: Area,
    corners: [f32; 4],
}

/// Where all of a frame's grounds stand.
#[derive(Clone, PartialEq, Debug)]
pub struct Stands {
    window: Stand,
    page: Stand,
    pub scrollers: Vec<Stand>,
}

pub fn side(v: i64) -> i32 {
    i32::try_from(v).unwrap_or(if v < 0 { i32::MIN } else { i32::MAX })
}

/// An area of a ground, in the window.
fn placed(of: &apiclient_messages::picture::Area, [x, y]: [i64; 2]) -> Area {
    Area {
        left: side(i64::from(of.left) + x),
        top: side(i64::from(of.top) + y),
        right: side(i64::from(of.right) + x),
        bottom: side(i64::from(of.bottom) + y),
    }
}

impl Stands {
    /// `room`: the part of the window that shows the page. `scrolled` and `inner`: how far the page and each of the frame's boxes are.
    pub fn new(frame: &Frame, room: Area, scrolled: [u32; 2], inner: &[[u32; 2]]) -> Stands {
        let corner = [room.left, room.top].map(i64::from);
        let stand = |by: [u32; 2]| Stand {
            origin: [0, 1].map(|axis: usize| corner[axis] - i64::from(by[axis])),
            clip: room,
            rounds: Vec::new(),
        };
        let mut all = Stands {
            window: stand([0; 2]),
            page: stand(scrolled),
            scrollers: Vec::new(),
        };
        for (of, at) in frame.scrollers.iter().zip(inner) {
            let on = all.of(&of.on);
            let port = placed(&of.port, on.origin);
            let Cut { area, corners } = &of.cut;
            let cut = placed(area, on.origin);
            let mut rounds = on.rounds.clone();
            let corners = corners.map(|corner| corner.0.max(0.0));
            if corners != [0.0; 4] {
                rounds.push(Round { of: cut, corners });
            }
            all.scrollers.push(Stand {
                origin: [
                    i64::from(port.left) - i64::from(at[0]),
                    i64::from(port.top) - i64::from(at[1]),
                ],
                clip: on.clip.meet(cut),
                rounds,
            });
        }
        all
    }

    /// The conversation judged that each stands on one before it.
    pub fn of(&self, on: &Ground) -> &Stand {
        match on {
            Ground::Window => &self.window,
            Ground::Page => &self.page,
            Ground::Scroller { at } => &self.scrollers[*at as usize],
        }
    }
}

impl Stand {
    /// Where a tile of it is in the window, as far as it is seen.
    pub fn tile(&self, tile: [u32; 2]) -> ([i64; 2], Area) {
        let at =
            [0, 1].map(|axis: usize| self.origin[axis] + i64::from(tile[axis]) * i64::from(TILE));
        let area = Area {
            left: side(at[0]),
            top: side(at[1]),
            right: side(at[0] + i64::from(TILE)),
            bottom: side(at[1] + i64::from(TILE)),
        };
        (at, area.meet(self.clip))
    }

    /// Where the picture of a frame is in the window, and what of that is seen.
    pub fn embed(&self, of: &Embed) -> (Area, Area) {
        let place = crate::embeds::placed(of, self.origin);
        let cut = placed(&of.cut, self.origin);
        (place, place.meet(cut).meet(self.clip))
    }

    pub fn has_rounds(&self) -> bool {
        !self.rounds.is_empty()
    }

    /// How much of a pixel the round corners leave, of 255.
    pub fn left(&self, x: i32, y: i32) -> u32 {
        let of = self.rounds.iter().map(|of| of.left(x, y));
        of.fold(255, |all, own| (all * own + 127) / 255)
    }

    /// Whether a row of it has pixels that the round corners leave a part of.
    fn is_round(&self, y: i32) -> bool {
        self.rounds.iter().any(|of| of.is_met(y))
    }
}

impl Round {
    fn is_met(&self, y: i32) -> bool {
        let [a, b, c, d] = self.corners;
        let (above, below) = (
            y as f32 - self.of.top as f32,
            self.of.bottom as f32 - y as f32,
        );
        above < a.max(b) || below <= c.max(d)
    }

    fn left(&self, x: i32, y: i32) -> u32 {
        let [x, y] = [x as f32 + 0.5, y as f32 + 0.5];
        let (left, top) = (x - self.of.left as f32, y - self.of.top as f32);
        let (right, bottom) = (self.of.right as f32 - x, self.of.bottom as f32 - y);
        let [a, b, c, d] = self.corners;
        // How far it is from the middle of the circle of the corner that it is in.
        let own = [
            (left, top, a),
            (right, top, b),
            (right, bottom, c),
            (left, bottom, d),
        ];
        let own = own
            .iter()
            .find(|(across, down, by)| across < by && down < by);
        own.map_or(255, |(across, down, by)| {
            let far = (by - across).hypot(by - down);
            ((by - far + 0.5).clamp(0.0, 1.0) * 255.0).round() as u32
        })
    }
}

/// A colour multiplied by its alpha over one of the window, so much of it, of 255. The renderer's word for it may be no such colour.
fn over(own: [u8; 4], part: u32, below: u32) -> u32 {
    let [r, g, b, alpha] = match part {
        255 => own,
        _ => own.map(|v| ((u32::from(v) * part + 127) / 255) as u8),
    };
    let [_, x, y, z] = below.to_be_bytes();
    let rest = 255 - u32::from(alpha);
    let mixed =
        |own: u8, below: u8| own.saturating_add(((u32::from(below) * rest + 127) / 255) as u8);
    u32::from_be_bytes([0, mixed(r, x), mixed(g, y), mixed(b, z)])
}

fn opacity(of: &Layer) -> u32 {
    (of.opacity.0.clamp(0.0, 1.0) * 255.0).round() as u32
}

/// What is drawn of a frame: from which memory, onto which pixels of the window, so many to a row, and which parts of it.
pub struct Drawing<'a> {
    pub frame: &'a Frame,
    pub memory: &'a Region,
    pub stands: &'a Stands,
    pub parts: &'a [Area],
    /// It is of a document in a frame, below which other pixels are seen.
    pub is_within: bool,
}

impl Drawing<'_> {
    /// The layers that are put together in a part of the window, from below, where so many pixels may be covered yet: see `COVERED`.
    pub fn layers(frame: &Frame, room: Area, left: &mut u64) -> Vec<bool> {
        let window = [room.width(), room.height()].map(|side| u32::try_from(side).unwrap_or(0));
        let counts = (0..).zip(&*frame.layers).map(|(at, layer)| {
            let own = frame.tiles.iter().filter(|tile| tile.layer == at);
            let cut = match layer.on {
                Ground::Window | Ground::Page => None,
                Ground::Scroller { at } => Some(&frame.scrollers[at as usize].cut.area),
            };
            covers(own.count(), cut, window)
        });
        let fits = |cost: u64| {
            let has_room = cost <= *left;
            *left = left.saturating_sub(cost);
            has_room
        };
        counts.map(fits).collect()
    }

    /// How much of a layer is seen, of 255, and where it stands.
    pub fn of_layer(&self, layer: u32) -> (u32, &Stand) {
        let layer = &self.frame.layers[layer as usize];
        (opacity(layer), self.stands.of(&layer.on))
    }

    /// Takes over the alpha of a tile in a part of the window, whose pixels these are of.
    pub fn alpha_of(&self, tile: &Tile, part: Area, to: &mut [u8]) {
        let stand = self.of_layer(tile.layer).1;
        let ([across, down], seen) = stand.tile([tile.column, tile.row]);
        let own = seen.meet(part);
        if own.is_empty() {
            return;
        }
        let (wide, count) = (part.width() as usize, own.width() as usize);
        let mut line = [[0; 4]; TILE as usize];
        for y in own.top..own.bottom {
            let at = (i64::from(y) - down) as usize * TILE as usize
                + (i64::from(own.left) - across) as usize;
            let place = tile.place as usize * TILE_BYTES;
            self.memory
                .read(place + at * size_of::<[u8; 4]>(), &mut line[..count]);
            let start = (y - part.top) as usize * wide + (own.left - part.left) as usize;
            for (to, [.., alpha]) in to[start..].iter_mut().zip(&line[..count]) {
                *to = *alpha;
            }
        }
    }

    /// Lays a tile onto what is there. `made`: what the filters of its layer made of what is below, which it lets be seen by its alpha.
    pub fn tile(
        &self,
        tile: &Tile,
        (target, width): (&mut [u32], u32),
        made: Option<Option<&raster::Tile>>,
    ) {
        let layer = &self.frame.layers[tile.layer as usize];
        let stand = self.stands.of(&layer.on);
        let ([across, down], seen) = stand.tile([tile.column, tile.row]);
        if seen.is_empty() {
            return;
        }
        let opacity = opacity(layer);
        let is_opaque = tile.layer == 0 && opacity == 255 && !self.is_within;
        let mut line = [[0; 4]; TILE as usize];
        let place = tile.place as usize * TILE_BYTES;
        for part in self.parts {
            let part = part.meet(seen);
            if part.is_empty() {
                continue;
            }
            let first = (i64::from(part.left) - across) as usize;
            let count = part.width() as usize;
            for y in part.top..part.bottom {
                let start = y as usize * width as usize + part.left as usize;
                let Some(row) = target.get_mut(start..start + count) else {
                    continue;
                };
                let line = &mut line[..count];
                let at = (i64::from(y) - down) as usize * TILE as usize + first;
                self.memory.read(place + at * size_of::<[u8; 4]>(), line);
                let is_round = stand.is_round(y);
                if let Some(made) = made {
                    if let Some(made) = made {
                        let at = (i64::from(part.left), i64::from(y));
                        if is_round || opacity != 255 {
                            for (x, own) in (part.left..).zip(&mut *line) {
                                let part = stand.left(x, y) * opacity;
                                own[3] = ((u32::from(own[3]) * part + 32_512) / 65_025) as u8;
                            }
                        }
                        crate::backdrop::lay(made, at, line, row);
                    }
                    continue;
                }
                match (is_opaque, is_round || opacity != 255) {
                    (true, false) => {
                        for (to, [r, g, b, _]) in row.iter_mut().zip(line) {
                            *to = u32::from_be_bytes([0, *r, *g, *b]);
                        }
                    }
                    (false, false) => {
                        for (to, own) in row.iter_mut().zip(line) {
                            *to = over(*own, 255, *to);
                        }
                    }
                    (_, true) => {
                        for (x, (to, own)) in (part.left..).zip(row.iter_mut().zip(line)) {
                            let part = (stand.left(x, y) * opacity + 127) / 255;
                            *to = over(*own, part, *to);
                        }
                    }
                }
            }
        }
    }
}

/// Areas of the window that are drawn again, with none in another: a few at most.
#[derive(Clone, Default, Debug)]
pub struct Damage(Vec<Area>);

impl Damage {
    const MOST: usize = 8;

    pub fn of(area: Area) -> Damage {
        let mut own = Damage::default();
        own.add(area);
        own
    }

    pub fn add(&mut self, mut area: Area) {
        if area.is_empty() {
            return;
        }
        // Those that it meets are one with it, and that may meet others.
        while let Some(at) = self.0.iter().position(|of| !of.meet(area).is_empty()) {
            area = area.with(self.0.swap_remove(at));
        }
        self.0.push(area);
        if self.0.len() > Self::MOST {
            let one = self.0.drain(..).reduce(Area::with);
            self.0.extend(one);
        }
    }

    pub fn meets(&self, area: Area) -> bool {
        self.0.iter().any(|of| !of.meet(area).is_empty())
    }

    pub fn areas(&self) -> &[Area] {
        &self.0
    }
}
