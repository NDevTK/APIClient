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
use raster::list::{Below, List as Items, Picture};
use raster::matrix::Matrix;
use raster::path::{Area as Part, Path, Rect};
use raster::scroll_bar::Colors;
use raster::{Pixel, Tile};
use renderer_solver::{Further, Picture as Page, Shown as New};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How many pictures of a page wait to be drawn at most, the last of them the newest. The page's own clock may be ahead of the person's,
/// who sees each when it is due.
const WAITING: usize = 8;

/// What the thread is told.
pub enum Told {
    /// The document looks so at this moment of its own clock, in milliseconds.
    Looks(Document, u32, New),
    /// The window shows this frame of it, and is to have this part.
    Shown(Document, u32, Wanted),
}

/// Hears that the window takes another picture of a document, or no more until it is told that it does.
pub type Looks<'a> = dyn Fn(Document, bool) + 'a;

/// The layer of a tile, and its column and its row on the page.
type At = [u32; 3];

#[derive(Default)]
struct Drawing {
    waiting: VecDeque<(u32, New)>,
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
    /// Whether it was told that no other picture is taken for now.
    is_full: bool,
}

/// A page as it was at a moment of its clock.
struct Now {
    at: u32,
    size: [u32; 2],
    window: [u32; 2],
    scrolled: [u32; 2],
    bars: [u32; 2],
    bar_colors: Colors,
    /// What is below all of it.
    ground: u32,
    wheels: u32,
    /// Where a turn of the wheel may be for something else than the page, each in the space of a transform, and the one that stands still.
    holds: Vec<(Rect, Option<u32>)>,
    still: Option<u32>,
    layers: Layers,
    list: Arc<Items>,
    picture: Arc<Picture<Arc<Items>>>,
    below: Option<Kept>,
}

/// What is below a dialog that blurs the page, by the tiles of the layer that both are in: while nothing of it changes it is drawn once, though
/// the dialog moves.
#[derive(Clone)]
struct Kept {
    layer: u32,
    group: u32,
    tiles: Arc<Mutex<HashMap<[u32; 2], Arc<Below>>>>,
}

impl Kept {
    /// So many tiles at most, 96 MB of them, which is a window of 3840 by 2160 pixels and what is around it.
    const MOST: usize = 192;

    /// Of the last group in a layer that has its backdrop there.
    fn of(layers: &Layers, picture: &Picture<Arc<Items>>) -> Option<Kept> {
        let groups = (0..).zip(&layers.all).filter_map(|(layer, of)| {
            let group = picture.last_backdrop(&of.items)?;
            of.backdrop.is_none().then_some((layer, group))
        });
        let (layer, group) = groups.last()?;
        Some(Kept {
            layer,
            group,
            tiles: Arc::default(),
        })
    }

    fn tiles(&self) -> MutexGuard<'_, HashMap<[u32; 2], Arc<Below>>> {
        self.tiles.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn has(&self, [_, column, row]: &At) -> bool {
        self.tiles().contains_key(&[*column, *row])
    }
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

/// Red, green and blue as a message has them, over white.
fn packed([red, green, blue, alpha]: [u8; 4]) -> u32 {
    let of = |part: u8| {
        let sum = u32::from(part) * u32::from(alpha) + 255 * (255 - u32::from(alpha));
        ((sum + 127) / 255) as u8
    };
    u32::from_be_bytes([0, of(red), of(green), of(blue)])
}

impl Now {
    fn of((at, page): (u32, Box<Page>), art: &mut Art) -> Now {
        let Page {
            painted,
            size,
            window,
            scrolled,
            bars,
            bar_colors,
            wheels,
            holds,
            ..
        } = *page;
        let ground = painted.ground.map_or(0x00FF_FFFF, packed);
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
        let below = Kept::of(&layers, &picture);
        Now {
            at,
            size,
            window,
            scrolled,
            bars,
            bar_colors,
            ground,
            wheels,
            holds,
            still: painted.still,
            layers,
            picture,
            list,
            below,
        }
    }

    /// The same picture with this in it.
    fn moved(&self, at: u32, further: &Further) -> Now {
        let mut moves = further.moves.clone();
        if let Some(still) = self.still.filter(|_| self.layers.is_flat) {
            let [x, y] = further.scrolled.map(|by| by as f32);
            moves.matrices.push((still, Matrix::shift(x, y)));
        }
        let (list, picture) = match moves.matrices.is_empty() && moves.opacities.is_empty() {
            true => (self.list.clone(), self.picture.clone()),
            false => {
                let list = Arc::new(moves.of(&self.list));
                let picture = self.picture.moved(list.clone(), &moves);
                (list, Arc::new(picture))
            }
        };
        let below = Kept::of(&self.layers, &picture);
        Now {
            at,
            scrolled: further.scrolled,
            wheels: further.wheels,
            holds: self.holds.clone(),
            layers: self.layers.clone(),
            picture,
            list,
            below,
            ..*self
        }
    }

    /// Where a turn of the wheel may be for something else than the page. All of the page, where there are more than a frame says.
    fn holds(&self) -> Vec<Area> {
        let area = |[left, top, right, bottom]: [f32; 4]| {
            let [width, height] = self.size;
            let side = |of: f32, most: u32| (of.max(0.0) as u32).min(most);
            Area {
                left: side(left, width),
                top: side(top, height),
                right: side(right, width),
                bottom: side(bottom, height),
            }
        };
        if self.holds.len() > HOLDS {
            return vec![area([0.0, 0.0, f32::MAX, f32::MAX])];
        }
        let own = |(rect, space): &(Rect, Option<u32>)| {
            let rect = Path::rect(*rect)
                .mapped(&self.list.matrix(*space))
                .bounds()?;
            let parent = |at: &u32| self.list.transforms[*at as usize].parent;
            let is_still = std::iter::successors(*space, parent).any(|at| Some(at) == self.still);
            // Where it stands on the page as the window is.
            let [x, y] = match is_still && !self.layers.is_flat {
                true => self.scrolled.map(|by| by as f32),
                false => [0.0; 2],
            };
            Some(area([
                rect.left + x,
                rect.top + y,
                rect.right + x,
                rect.bottom + y,
            ]))
        };
        self.holds.iter().filter_map(own).collect()
    }

    /// Takes over what the picture before had drawn below its dialog, where that is the same.
    fn follows(&mut self, old: &Now) {
        let (Some(own), Some(of)) = (&self.below, &old.below) else {
            return;
        };
        let [layer, before] = [(own.layer, &self.layers), (of.layer, &old.layers)]
            .map(|(at, layers)| &layers.all[at as usize]);
        if own.layer != of.layer || self.corner(layer) != old.corner(before) {
            return;
        }
        let before = (&*old.picture, of.group, &before.items);
        let changes = self
            .picture
            .changes_below((own.group, &layer.items), before);
        let Some(changes) = changes else {
            return;
        };
        let is_same = |[column, row]: &[u32; 2]| {
            let area = self.area([own.layer, *column, *row]);
            !self.picture.is_changed(&old.picture, &changes, area)
        };
        let tiles = of.tiles().clone();
        own.tiles()
            .extend(tiles.into_iter().filter(|(at, _)| is_same(at)));
    }

    /// Whether each tile of the picture before is one of this, too.
    fn keeps<'a>(&'a self, old: &'a Now) -> impl Fn(At) -> bool + 'a {
        let layers = self.layers.all.iter().zip(&old.layers.all);
        let is_apart = |layer: &Layer| (layer.is_still, layer.backdrop);
        let changes: Vec<_> = layers
            .map(|(layer, before)| {
                let is_one =
                    is_apart(layer) == is_apart(before) && self.corner(layer) == old.corner(before);
                let before = (&*old.picture, &before.items);
                is_one.then(|| self.picture.changes(&layer.items, before))
            })
            .collect();
        move |at| {
            let changes = changes.get(at[0] as usize).and_then(Option::as_ref);
            changes.is_some_and(|of| !self.picture.is_changed(&old.picture, of, self.area(at)))
        }
    }

    /// Where the corner of what a layer shows is in the picture.
    fn corner(&self, layer: &Layer) -> [i32; 2] {
        match layer.is_still && self.layers.is_flat {
            true => self.scrolled.map(whole),
            false => [0; 2],
        }
    }

    /// Where a tile of a layer is in the picture.
    fn area(&self, [layer, column, row]: At) -> Part {
        let [x, y] = self.corner(&self.layers.all[layer as usize]);
        let [left, top] = [column, row].map(|at| whole(at * TILE));
        let area = Part {
            left,
            top,
            right: left + whole(TILE),
            bottom: top + whole(TILE),
        };
        area.shifted(x, y)
    }

    /// Tiles of its layers, as many together as are drawn at once: some whole rows where what is blurred reaches from one to the next, as many
    /// of them as so many threads have one piece each, and else each by itself.
    fn pieces(&self, tiles: &[At], threads: usize) -> Vec<Piece> {
        let area = |at: &At| (*at, self.area(*at), 0);
        /// So many pixels at once, as they take memory.
        const MOST: usize = 1 << 22;
        let mut pieces: Vec<Piece> = Vec::new();
        for of_layer in tiles.chunk_by(|a, b| a[0] == b[0]) {
            let layer = &self.layers.all[of_layer[0][0] as usize];
            let items = &layer.items;
            let is_kept = self.below.as_ref().is_some_and(|below| {
                below.layer == of_layer[0][0] && of_layer.iter().all(|at| below.has(at))
            });
            if layer.backdrop.is_some() || is_kept || !self.picture.has_backdrop(items) {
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
        if let Some(below) = self.below.as_ref().filter(|of| of.layer == piece[0].0[0]) {
            return self.draw_over(below, piece, memory);
        }
        let all = piece.iter().map(|(_, area, _)| *area);
        let all = all.reduce(Part::with).expect("a piece has a tile");
        let drawn = self.drawn(piece[0].0[0], all);
        for (_, area, place) in piece {
            let write = |pixels: &[Pixel]| memory.write(*place as usize * TILE_BYTES, pixels);
            match piece.len() {
                1 if drawn.area == *area => write(&drawn.pixels),
                _ => write(&drawn.piece(*area).pixels),
            }
        }
    }

    /// The same where a dialog is on it, from what is kept below that.
    fn draw_over(&self, below: &Kept, piece: &Piece, memory: &Region) {
        let items = &self.layers.all[below.layer as usize].items;
        let known = |at: &At| below.tiles().get(&[at[1], at[2]]).cloned();
        let lacks = piece.iter().filter(|(at, ..)| known(at).is_none());
        let area = lacks.map(|(_, area, _)| *area).reduce(Part::with);
        let made = area.map(|area| {
            let ground = [if below.layer == 0 { 0xFF } else { 0 }; 4];
            self.picture.below(below.group, items, area, ground)
        });
        for (at, area, place) in piece {
            let own = known(at).unwrap_or_else(|| {
                let made = made.as_ref().expect("the area has each that lacks");
                let own = Arc::new(made.piece(*area));
                let mut tiles = below.tiles();
                if tiles.len() < Kept::MOST {
                    tiles.insert([at[1], at[2]], own.clone());
                }
                own
            });
            let drawn = self.picture.over(below.group, items, Below::clone(&own));
            memory.write(*place as usize * TILE_BYTES, &drawn.pixels);
        }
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
            Filter::Element(_) => unreachable!("such a backdrop is drawn here: see `layers`"),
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

    fn told(&mut self, new: New, at: u32) {
        let new = match (new, self.waiting.back_mut()) {
            (New::Moves(new), Some((was, New::Moves(moves)))) => {
                *was = at;
                return moves.follow(new);
            }
            (new, _) => new,
        };
        if self.waiting.len() == WAITING && matches!(new, New::Page(_)) {
            self.waiting.pop_back();
        }
        self.waiting.push_back((at, new));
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
            let old = self.now.take();
            let mut new = match (self.waiting.pop_front(), &old) {
                (Some((at, New::Page(page))), _) => Now::of((at, page), art),
                (Some((at, New::Moves(moves))), Some(old)) => old.moved(at, &moves),
                (None | Some((_, New::Moves(_))), _) => {
                    self.now = old;
                    return None;
                }
            };
            match old.as_ref().filter(|old| new.is_drawn_as(old)) {
                // With what was made for the tiles that are still to come.
                Some(old) => {
                    new.picture = old.picture.clone();
                    new.below = old.below.clone();
                }
                None => {
                    art.album.turn();
                    // Those that are let go are free once the frames that have them are gone.
                    match &old {
                        None => self.tiles.clear(),
                        Some(old) => {
                            new.follows(old);
                            let keeps = new.keeps(old);
                            self.tiles.retain(|at, _| keeps(*at));
                        }
                    }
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
        if let Some(below) = &now.below {
            let is_wanted = |[column, row]: &[u32; 2]| {
                let at = [below.layer, *column, *row];
                self.tiles.contains_key(&at) || missing.iter().flatten().any(|own| *own == at)
            };
            below.tiles().retain(|at, _| is_wanted(at));
        }
        // What is not seen is drawn for a frame of its own, or for none where the page has another picture by then.
        let [seen, others] = missing;
        let missing = if seen.is_empty() { others } else { seen };
        let is_drawn = self.draws(&now, &missing, places, memory, hands);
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
            thumb: packed(now.bar_colors.thumb),
            track: packed(now.bar_colors.track),
            holds: List::new(now.holds()).expect("no more than that"),
            ground: now.ground,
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
        hands.all(count, move |at| now.draw(&pieces[at], &memory));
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
    (say, looks): (&dyn Fn(&ToHost), &Looks<'_>),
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
                Told::Looks(document, at, new) => {
                    documents.entry(document).or_default().told(new, at);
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
                say(&ToHost::Drawn { document, frame });
                has_more = true;
            }
        }
        for (document, of) in &mut documents {
            let is_full = !of.waiting.is_empty() || !of.has_turn();
            if of.is_full != is_full {
                of.is_full = is_full;
                looks(*document, !is_full);
            }
        }
    }
}
