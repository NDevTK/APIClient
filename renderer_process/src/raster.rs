//! The thread that draws (docs/renderer-design.md §12 "The renderer rasters"): it has the pictures that the documents' thread made, and
//! draws what the zone wants of them into the memory that both share. So a person who scrolls sees more of the page while its scripts
//! or the solver run.

use crate::images::Files;
use crate::layers::{Layer, Layers, layers};
use crate::vectors::Vectors;
use apiclient_messages::picture::{
    Area, Backdrop, Frame, HOLDS, Number, Step, TILE, TILE_BYTES, Tile as Place, UNSHOWN,
};
use apiclient_messages::{Document, List, ToHost};
use apiclient_sandbox::region::Region;
use raster::Tile;
use raster::filter::Filter;
use raster::image::Album;
use raster::list::{List as Items, Picture};
use raster::matrix::Matrix;
use raster::path::Area as Part;
use renderer_solver::Picture as Page;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

/// How many pictures of a page wait to be drawn at most, the last of them the newest. The page's own clock may be ahead of the person's,
/// who sees each when it is due.
const WAITING: usize = 8;

/// What the thread is told.
pub enum Told {
    /// The document looks so at this moment of its own clock, in milliseconds.
    Page(Document, u32, Box<Page>),
    /// The window shows this frame of it, and is to have this part.
    Shown(Document, u32, Area),
}

/// The layer of a tile, and its column and its row on the page.
type At = [u32; 3];

#[derive(Default)]
struct Drawing {
    waiting: VecDeque<(u32, Box<Page>)>,
    /// What is drawn now, and the place of each of its tiles that are, or none where a layer has nothing there.
    now: Option<Now>,
    tiles: BTreeMap<At, Option<u32>>,
    /// The last frame's number, and those from the one that is shown on with the places that each has.
    last: u32,
    frames: VecDeque<(u32, Vec<u32>)>,
    shown: u32,
    wants: Option<Area>,
    /// Whether no frame has the picture yet.
    is_new: bool,
}

/// A page as it was at a moment of its clock.
struct Now {
    at: u32,
    size: [u32; 2],
    window: [u32; 2],
    scrolled: [u32; 2],
    bars: [u32; 2],
    wheels: u32,
    holds: Vec<Area>,
    layers: Layers,
    list: Arc<Items>,
    picture: Picture<Arc<Items>>,
}

/// What the images of all pictures are drawn with.
struct Art {
    album: Arc<Album>,
    vectors: Vectors,
    files: Arc<Files>,
}

/// A number of pixels as the raster counts them.
fn whole(side: u32) -> i32 {
    i32::try_from(side).unwrap_or(i32::MAX)
}

/// A number for the zone, which takes none that is infinite.
fn number(v: f32) -> Number {
    Number(if v.is_nan() {
        0.0
    } else {
        v.clamp(f32::MIN, f32::MAX)
    })
}

impl Now {
    fn of((at, page): (u32, Box<Page>), art: &mut Art) -> Now {
        let Page {
            painted,
            size,
            window,
            scrolled,
            bars,
            wheels,
            holds,
        } = *page;
        let area = |[left, top, right, bottom]: [u32; 4]| Area {
            left,
            top,
            right,
            bottom,
        };
        // Where there are more than a frame says, all of the page is one.
        let holds = match holds.len() {
            0..=HOLDS => holds.into_iter().map(area).collect(),
            _ => vec![area([0, 0, size[0], size[1]])],
        };
        let all = Part {
            left: 0,
            top: 0,
            right: whole(size[0]),
            bottom: whole(size[1]),
        };
        let mut list = Arc::new(art.vectors.laid(&art.files, painted.list));
        let mut picture = Picture::with_images(list.clone(), all, art.album.clone());
        let seen = window.map(whole);
        let layers = layers(&list, painted.still, |group| {
            picture.backdrop_cost(group, seen)
        });
        if let Some(still) = painted.still.filter(|_| layers.is_flat) {
            // All of it is on the page then, where the window is.
            let [x, y] = scrolled.map(|by| by as f32);
            let mut on_page = Items::clone(&list);
            on_page.transforms[still as usize].matrix = Matrix::shift(x, y);
            list = Arc::new(on_page);
            picture = Picture::with_images(list.clone(), all, art.album.clone());
        }
        Now {
            at,
            size,
            window,
            scrolled,
            bars,
            wheels,
            holds,
            layers,
            picture,
            list,
        }
    }

    /// Where the corner of what a layer shows is in the picture.
    fn corner(&self, layer: &Layer) -> [i32; 2] {
        match layer.is_still && self.layers.is_flat {
            true => self.scrolled.map(whole),
            false => [0; 2],
        }
    }

    /// Tiles of its layers, as many together as are drawn at once, each with its area in the picture: some whole
    /// rows where what is blurred reaches from one to the next, and else each by itself.
    fn pieces(&self, tiles: &[At]) -> Vec<Vec<(At, Part)>> {
        let area = |at: &At| {
            let [x, y] = self.corner(&self.layers.all[at[0] as usize]);
            let [left, top] = [at[1], at[2]].map(|at| whole(at * TILE));
            let area = Part {
                left,
                top,
                right: left + whole(TILE),
                bottom: top + whole(TILE),
            };
            (*at, area.shifted(x, y))
        };
        /// So many pixels at once, as they take memory.
        const MOST: usize = 1 << 22;
        let mut pieces: Vec<Vec<(At, Part)>> = Vec::new();
        for of_layer in tiles.chunk_by(|a, b| a[0] == b[0]) {
            let layer = &self.layers.all[of_layer[0][0] as usize];
            let items = &layer.items;
            if layer.backdrop.is_some() || !self.picture.has_backdrop(items) {
                pieces.extend(of_layer.iter().map(|at| vec![area(at)]));
                continue;
            }
            let mut own = of_layer.to_vec();
            own.sort_by_key(|[_, column, row]| (*row, *column));
            let wide = self.size[0].div_ceil(TILE).max(1) as usize;
            let rows = (MOST / (TILE * TILE) as usize / wide).max(1) as u32;
            let same = |a: &At, b: &At| a[2] / rows == b[2] / rows;
            let own = own.chunk_by(same).map(|all| all.iter().map(area).collect());
            pieces.extend(own);
        }
        pieces
    }

    /// An area of a layer.
    fn drawn(&self, layer: u32, area: Part) -> Tile {
        let Layer {
            items, backdrop, ..
        } = self.layers.all[layer as usize].clone();
        let mut tile = match backdrop {
            None => Tile::new(self.picture.drawn_for(&items, area)),
            Some(_) => Tile::new(area),
        };
        if layer == 0 {
            tile.pixels.fill([0xFF; 4]);
        }
        match backdrop {
            None => self.picture.draw_items(items, &mut tile),
            Some(_) => self.picture.draw_cover(items, &mut tile),
        }
        tile
    }

    /// What the window makes of what is below a layer.
    fn backdrop(&self, at: u32, layer: &Layer) -> Option<Backdrop> {
        let group = layer.backdrop?;
        let side = |v: i32| u32::try_from(v).unwrap_or(0);
        let [x, y] = self.corner(layer);
        let bounds = self.picture.backdrop_bounds(group)?.shifted(-x, -y);
        let own = self.list.groups[group as usize].backdrop.as_ref();
        let filters = &own.expect("it has bounds").filters;
        let map = self.list.matrix(filters.transform);
        let step = |step: &Filter| match step {
            Filter::Colors(rows) => Step::Colors {
                by: std::array::from_fn(|at| number(rows[at / 5][at % 5])),
            },
            Filter::Blur(sigma) => Step::Blur {
                sigma: number(*sigma),
            },
            Filter::Shadow([across, down], sigma, color) => Step::Shadow {
                across: number(*across),
                down: number(*down),
                sigma: number(*sigma),
                color: u32::from_be_bytes(*color),
            },
        };
        let steps = filters.steps.iter().map(step).collect();
        Some(Backdrop {
            layer: at,
            area: Area {
                left: side(bounds.left),
                top: side(bounds.top),
                right: side(bounds.right),
                bottom: side(bounds.bottom),
            },
            map: [map.a, map.b, map.c, map.d, map.e, map.f].map(number),
            steps: List::new(steps).expect("a layer has no more"),
        })
    }

    /// Whether its tiles are those of the other: one that was scrolled alone.
    fn is_drawn_as(&self, other: &Now) -> bool {
        self.size == other.size && self.layers == other.layers && self.list == other.list
    }
}

impl Drawing {
    /// Whether another frame may be said.
    fn has_turn(&self) -> bool {
        self.last - self.shown < UNSHOWN
    }

    fn told(&mut self, page: Box<Page>, at: u32) {
        if self.waiting.len() == WAITING {
            self.waiting.pop_back();
        }
        self.waiting.push_back((at, page));
    }

    /// The next frame, where there is something new to be seen.
    fn draw(
        &mut self,
        places: &mut BTreeSet<u32>,
        memory: &Region,
        art: &mut Art,
    ) -> Option<Frame> {
        if self.now.is_none() || !self.waiting.is_empty() && !self.is_new {
            let mut new = Now::of(self.waiting.pop_front()?, art);
            match self.now.take().filter(|old| new.is_drawn_as(old)) {
                // With what was made for the tiles that are still to come.
                Some(old) => new.picture = old.picture,
                None => {
                    art.album.turn();
                    // They are free once the frames that have them are gone.
                    self.tiles.clear();
                }
            }
            self.now = Some(new);
            self.is_new = true;
        }
        let now = self.now.as_ref().expect("just seen");
        let [width, height] = now.size;
        let window = Area {
            left: 0,
            top: 0,
            right: now.window[0],
            bottom: now.window[1],
        };
        let of_layer = |(number, layer): (u32, &Layer)| {
            let wants = self.wants.as_ref().map(|wants| match layer.is_still {
                true => &window,
                false => wants,
            });
            let all = wants.map_or(Vec::new(), |wants| tiles_of(wants, now.size));
            let all = all.into_iter();
            all.map(move |[column, row]| [number, column, row])
        };
        let wanted: Vec<At> = (0..).zip(&now.layers.all).flat_map(of_layer).collect();
        self.tiles.retain(|at, _| wanted.contains(at));
        let mut missing = wanted;
        missing.retain(|at| !self.tiles.contains_key(at));
        let mut is_more = self.is_new;
        for piece in now.pieces(&missing) {
            let mut near = Vec::new();
            let mut is_full = false;
            for (at, area) in piece {
                let own = &now.layers.all[at[0] as usize];
                if !now.picture.is_near(own.items.clone(), area) {
                    self.tiles.insert(at, None);
                } else if let Some(place) = places.pop_first() {
                    near.push((at, area, place));
                } else {
                    is_full = true;
                    break;
                }
            }
            let all = near.iter().map(|(_, area, _)| *area);
            if let Some(all) = all.reduce(Part::with) {
                let drawn = now.drawn(near[0].0[0], all);
                for (at, area, place) in near {
                    let tile = drawn.piece(area);
                    memory.write(place as usize * TILE_BYTES, &tile.pixels);
                    self.tiles.insert(at, Some(place));
                }
                is_more = true;
            }
            if is_full {
                break;
            }
        }
        if !is_more {
            return None;
        }
        self.is_new = false;
        self.last += 1;
        let places = self.tiles.values().flatten().copied().collect();
        self.frames.push_back((self.last, places));
        let tiles = self
            .tiles
            .iter()
            .filter_map(|([layer, column, row], place)| {
                Some(Place {
                    place: (*place)?,
                    column: *column,
                    row: *row,
                    layer: *layer,
                })
            });
        let backdrops = (0..).zip(&now.layers.all);
        let backdrops = backdrops
            .filter_map(|(number, layer)| now.backdrop(number, layer))
            .collect();
        let still = |(number, layer): (u32, &Layer)| u32::from(layer.is_still) << number;
        Some(Frame {
            number: self.last,
            at: now.at,
            width,
            height,
            left: now.scrolled[0],
            top: now.scrolled[1],
            wheels: now.wheels,
            across: now.bars[0],
            down: now.bars[1],
            holds: List::new(now.holds.clone()).expect("no more than that"),
            ground: 0x00FF_FFFF,
            stills: (0..).zip(&now.layers.all).map(still).sum(),
            tiles: List::new(tiles.collect()).expect("each has a place of its own"),
            backdrops: List::new(backdrops).expect("no more than there are layers"),
        })
    }

    /// The places that a frame has which is shown or will be, or the picture that is drawn.
    fn held(&self) -> impl Iterator<Item = u32> + '_ {
        let frames = self.frames.iter().flat_map(|(_, places)| places);
        frames.chain(self.tiles.values().flatten()).copied()
    }
}

/// The tiles of a part of a page, those in its middle first.
fn tiles_of(wants: &Area, size: [u32; 2]) -> Vec<[u32; 2]> {
    let along = |from: u32, to: u32, size: u32| from / TILE..to.min(size).div_ceil(TILE);
    let columns = along(wants.left, wants.right, size[0]);
    let rows = along(wants.top, wants.bottom, size[1]);
    let row = |row: u32| columns.clone().map(move |column| [column, row]);
    let mut all: Vec<[u32; 2]> = rows.clone().flat_map(row).collect();
    let middle = u64::from(rows.start) + u64::from(rows.end);
    all.sort_by_key(|[_, row]| (2 * u64::from(*row) + 1).abs_diff(middle));
    all
}

/// Draws until the process ends.
pub fn run(from: &Receiver<Told>, memory: &Region, files: Arc<Files>, say: &dyn Fn(&ToHost)) {
    let of = files.clone();
    let mut art = Art {
        album: Arc::new(Album::new(Box::new(move |image| of.pixels(image)))),
        vectors: Vectors::default(),
        files,
    };
    let count = u32::try_from(memory.len() / TILE_BYTES).expect("a few hundred tiles");
    let mut documents: HashMap<Document, Drawing> = HashMap::new();
    while let Ok(first) = from.recv() {
        for told in std::iter::once(first).chain(from.try_iter()) {
            match told {
                Told::Page(document, at, page) => {
                    documents.entry(document).or_default().told(page, at);
                }
                Told::Shown(document, frame, wants) => {
                    let of = documents.entry(document).or_default();
                    (of.shown, of.wants) = (frame, Some(wants));
                    of.frames.retain(|(number, _)| *number >= frame);
                }
            }
        }
        loop {
            let held: BTreeSet<u32> = documents.values().flat_map(Drawing::held).collect();
            let mut places: BTreeSet<u32> = (0..count).filter(|at| !held.contains(at)).collect();
            let mut said = false;
            for (document, of) in documents.iter_mut().filter(|(_, of)| of.has_turn()) {
                if let Some(frame) = of.draw(&mut places, memory, &mut art) {
                    let document = *document;
                    say(&ToHost::Drawn { document, frame });
                    said = true;
                }
            }
            if !said {
                break;
            }
        }
    }
}
