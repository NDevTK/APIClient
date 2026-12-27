//! The thread that draws (docs/renderer-design.md §12 "The renderer rasters"): it has the pictures that the documents' thread made, and
//! draws what the zone wants of them into the memory that both share. So a person who scrolls sees more of the page while its scripts
//! or the solver run.

use crate::hands::Hands;
use crate::images::Files;
use crate::layers::{Layer, Layers, layers};
use crate::vectors::Vectors;
use apiclient_messages::picture::{
    Area, Backdrop, Frame, HOLDS, Number, Step, TILE, TILE_BYTES, Tile as Place, UNSHOWN, Wanted,
};
use apiclient_messages::{Document, List, ToHost};
use apiclient_sandbox::region::Region;
use raster::filter::Filter;
use raster::image::Album;
use raster::list::{List as Items, Picture};
use raster::matrix::Matrix;
use raster::path::Area as Part;
use raster::{Pixel, Tile};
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
    Shown(Document, u32, Wanted),
}

/// The layer of a tile, and its column and its row on the page.
type At = [u32; 3];
static NOTES: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
macro_rules! note { ($($a:tt)*) => { NOTES.lock().unwrap().push_str(&format!($($a)*)) } }

#[derive(Default)]
struct Drawing {
    waiting: VecDeque<(u32, Box<Page>)>,
    /// What is drawn now, and the place of each of its tiles that are, or none where a layer has nothing there.
    now: Option<Arc<Now>>,
    tiles: BTreeMap<At, Option<u32>>,
    /// The last frame's number, and those from the one that is shown on with the places that each has.
    last: u32,
    frames: VecDeque<(u32, Vec<u32>)>,
    shown: u32,
    wants: Option<Wanted>,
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
    picture: Arc<Picture<Arc<Items>>>,
}

/// What the images of all pictures are drawn with.
struct Art {
    album: Arc<Album>,
    vectors: Vectors,
    files: Arc<Files>,
}

/// Tiles that are drawn together, each with its area in the picture and its place in the memory.
type Piece = Vec<(At, Part, u32)>;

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
        let picture = Arc::new(picture);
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

    /// Tiles of its layers, as many together as are drawn at once: some whole rows where what is blurred reaches from one to the next, as many
    /// of them as so many threads have one piece each, and else each by itself.
    fn pieces(&self, tiles: &[At], threads: usize) -> Vec<Piece> {
        let area = |at: &At| {
            let [x, y] = self.corner(&self.layers.all[at[0] as usize]);
            let [left, top] = [at[1], at[2]].map(|at| whole(at * TILE));
            let area = Part {
                left,
                top,
                right: left + whole(TILE),
                bottom: top + whole(TILE),
            };
            (*at, area.shifted(x, y), 0)
        };
        /// So many pixels at once, as they take memory.
        const MOST: usize = 1 << 22;
        let mut pieces: Vec<Piece> = Vec::new();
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
            let most = (MOST / (TILE * TILE) as usize / wide).max(1);
            let rows: Vec<&[At]> = own.chunk_by(|a, b| a[2] == b[2]).collect();
            let together = rows.len().div_ceil(threads).min(most);
            let own = rows.chunks(together);
            pieces.extend(own.map(|rows| rows.iter().copied().flatten().map(area).collect()));
        }
        pieces
    }

    /// Draws a piece into the places of its tiles.
    fn draw(&self, piece: &Piece, memory: &Region) {
        let all = piece.iter().map(|(_, area, _)| *area);
        let all = all.reduce(Part::with).expect("a piece has a tile");
        let t0 = std::time::Instant::now();
        let drawn = self.drawn(piece[0].0[0], all);
        let t1 = t0.elapsed();
        for (_, area, place) in piece {
            let write = |pixels: &[Pixel]| memory.write(*place as usize * TILE_BYTES, pixels);
            match piece.len() {
                1 if drawn.area == *area => write(&drawn.pixels),
                _ => write(&drawn.piece(*area).pixels),
            }
        }
        let _ = t1;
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
        memory: &Arc<Region>,
        hands: &Hands,
        art: &mut Art,
    ) -> Option<Frame> {
        if self.now.is_none() || !self.waiting.is_empty() && !self.is_new {
            let t0 = std::time::Instant::now();
            let waited = self.waiting.len();
            let mut new = Now::of(self.waiting.pop_front()?, art);
            note!("now {:?} waiting {waited}", t0.elapsed());
            match self.now.take().filter(|old| new.is_drawn_as(old)) {
                // With what was made for the tiles that are still to come.
                Some(old) => new.picture = old.picture.clone(),
                None => {
                    art.album.turn();
                    // They are free once the frames that have them are gone.
                    self.tiles.clear();
                }
            }
            self.now = Some(Arc::new(new));
            self.is_new = true;
        }
        let now = self.now.clone().expect("just seen");
        let [width, height] = now.size;
        let window = Area {
            left: 0,
            top: 0,
            right: now.window[0],
            bottom: now.window[1],
        };
        let is_new = std::mem::take(&mut self.is_new);
        let mut missing = [Vec::new(), Vec::new()];
        let mut kept = BTreeMap::new();
        for (number, layer) in (0..).zip(&now.layers.all) {
            let Some(wants) = &self.wants else {
                break;
            };
            let (seen, all) = match layer.is_still {
                true => (&window, &window),
                false => (&around(&wants.seen), &wants.all),
            };
            for [column, row] in tiles_of(all, now.size) {
                let at = [number, column, row];
                let is_seen = has(seen, [column, row]);
                match self.tiles.remove(&at) {
                    Some(known) => drop(kept.insert(at, known)),
                    None => missing[usize::from(!is_seen)].push(at),
                }
            }
        }
        self.tiles = kept;
        // What is not seen is drawn for a frame of its own, or for none where the page has another picture by then.
        let [seen, others] = missing;
        let missing = if seen.is_empty() { others } else { seen };
        let t0 = std::time::Instant::now();
        let is_drawn = self.draws(&now, &missing, places, memory, hands);
        note!("draws {} in {:?} layers {}", missing.len(), t0.elapsed(), now.layers.all.len());
        let is_more = is_new || is_drawn;
        if !is_more {
            return None;
        }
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

    /// Draws tiles that are not there. Whether anything came of it.
    fn draws(
        &mut self,
        now: &Arc<Now>,
        missing: &[At],
        places: &mut BTreeSet<u32>,
        memory: &Arc<Region>,
        hands: &Hands,
    ) -> bool {
        let l = &now.list;
        let kinds = |f: &dyn Fn(&raster::list::Item) -> bool| l.items.iter().filter(|i| f(i)).count();
        let mut pieces = now.pieces(missing, hands.count());
        for piece in &mut pieces {
            piece.retain_mut(|(at, area, place)| {
                let items = now.layers.all[at[0] as usize].items.clone();
                if !now.picture.is_near(items, *area) {
                    self.tiles.insert(*at, None);
                    return false;
                }
                // Where there is no room for more, it is asked for again.
                let Some(own) = places.pop_first() else {
                    return false;
                };
                *place = own;
                self.tiles.insert(*at, Some(own));
                true
            });
        }
        pieces.retain(|piece| !piece.is_empty());
        let count = pieces.len();
        let (now, memory) = (now.clone(), memory.clone());
        let pieces = Arc::new(pieces);
        for _ in 0..300 {
            let (now, memory, pieces) = (now.clone(), memory.clone(), pieces.clone());
            let t = std::time::Instant::now();
            hands.all(count, move |at| now.draw(&pieces[at], &memory));
            note!("<all {:?}>", t.elapsed());
        }
        count > 0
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

/// What is seen, with a row of tiles above and below it: the person may be that far before another picture is there.
fn around(seen: &Area) -> Area {
    Area {
        top: seen.top.saturating_sub(TILE),
        bottom: seen.bottom.saturating_add(TILE),
        ..seen.clone()
    }
}

/// Whether some of a tile is in a part of the page.
fn has(area: &Area, [column, row]: [u32; 2]) -> bool {
    let along = |from: u32, to: u32, at: u32| (from / TILE..to.div_ceil(TILE)).contains(&at);
    along(area.left, area.right, column) && along(area.top, area.bottom, row)
}

/// Draws until the process ends.
pub fn run(
    from: &Receiver<Told>,
    memory: &Arc<Region>,
    hands: &Hands,
    files: Arc<Files>,
    say: &dyn Fn(&ToHost),
) {
    let of = files.clone();
    let mut art = Art {
        album: Arc::new(Album::new(Box::new(move |image| of.pixels(image)))),
        vectors: Vectors::default(),
        files,
    };
    let count = u32::try_from(memory.len() / TILE_BYTES).expect("a few hundred tiles");
    let mut documents: HashMap<Document, Drawing> = HashMap::new();
    let mut has_more = false;
    loop {
        let first = match has_more {
            true => None,
            false => match from.recv() {
                Ok(first) => Some(first),
                Err(_) => return,
            },
        };
        for told in first.into_iter().chain(from.try_iter()) {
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
        let held: BTreeSet<u32> = documents.values().flat_map(Drawing::held).collect();
        let mut places: BTreeSet<u32> = (0..count).filter(|at| !held.contains(at)).collect();
        has_more = false;
        for (document, of) in documents.iter_mut().filter(|(_, of)| of.has_turn()) {
            if let Some(frame) = of.draw(&mut places, memory, hands, &mut art) {
                let document = *document;
                say(&ToHost::Gap { document, what: apiclient_messages::Str::cut(&std::mem::take(&mut *NOTES.lock().unwrap())), on: apiclient_messages::On::Page });
                say(&ToHost::Drawn { document, frame });
                has_more = true;
            }
        }
    }
}
