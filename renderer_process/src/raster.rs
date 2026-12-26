//! The thread that draws (docs/renderer-design.md §12 "The renderer rasters"): it has the pictures that the documents' thread made, and
//! draws what the zone wants of them into the memory that both share. So a person who scrolls sees more of the page while its scripts
//! or the solver run.

use crate::images::Files;
use apiclient_messages::picture::{Area, Frame, HOLDS, TILE, TILE_BYTES, Tile as Place, UNSHOWN};
use apiclient_messages::{Document, List, ToHost};
use apiclient_sandbox::region::Region;
use raster::Tile;
use raster::image::Album;
use raster::list::{List as Items, Picture};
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

/// The column and the row of a tile on the page.
type At = [u32; 2];

#[derive(Default)]
struct Drawing {
    waiting: VecDeque<(u32, Box<Page>)>,
    /// What is drawn now, and the place of each of its tiles that are.
    now: Option<Now>,
    tiles: BTreeMap<At, u32>,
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
    scrolled: [u32; 2],
    bars: [u32; 2],
    wheels: u32,
    holds: Vec<Area>,
    picture: Picture<Box<Items>>,
}

/// A number of pixels as the raster counts them.
fn whole(side: u32) -> i32 {
    i32::try_from(side).unwrap_or(i32::MAX)
}

impl Now {
    fn of((at, page): (u32, Box<Page>), album: &Arc<Album>) -> Now {
        let Page {
            painted,
            size,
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
        Now {
            at,
            size,
            scrolled,
            bars,
            wheels,
            holds,
            picture: Picture::with_images(Box::new(painted.list), all, album.clone()),
        }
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
        album: &Arc<Album>,
    ) -> Option<Frame> {
        if self.now.is_none() || !self.waiting.is_empty() && !self.is_new {
            self.now = Some(Now::of(self.waiting.pop_front()?, album));
            album.turn();
            // They are free once the frames that have them are gone.
            self.tiles.clear();
            self.is_new = true;
        }
        let now = self.now.as_ref().expect("just seen");
        let [width, height] = now.size;
        let missing = self
            .wants
            .iter()
            .flat_map(|wants| tiles_of(wants, now.size));
        let missing: Vec<At> = missing.filter(|at| !self.tiles.contains_key(at)).collect();
        let mut is_more = self.is_new;
        for [column, row] in missing {
            let Some(place) = places.pop_first() else {
                break;
            };
            let [left, top] = [column, row].map(|at| whole(at * TILE));
            let side = whole(TILE);
            let mut tile = Tile::new(Part {
                left,
                top,
                right: left + side,
                bottom: top + side,
            });
            tile.pixels.fill([0xFF; 4]);
            now.picture.draw(&mut tile);
            memory.write(place as usize * TILE_BYTES, &tile.pixels);
            self.tiles.insert([column, row], place);
            is_more = true;
        }
        if !is_more {
            return None;
        }
        self.is_new = false;
        self.last += 1;
        let places = self.tiles.values().copied().collect();
        self.frames.push_back((self.last, places));
        let tiles = self.tiles.iter().map(|([column, row], place)| Place {
            place: *place,
            column: *column,
            row: *row,
        });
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
            tiles: List::new(tiles.collect()).expect("each has a place of its own"),
        })
    }

    /// The places that a frame has which is shown or will be, or the picture that is drawn.
    fn held(&self) -> impl Iterator<Item = u32> + '_ {
        let frames = self.frames.iter().flat_map(|(_, places)| places);
        frames.chain(self.tiles.values()).copied()
    }
}

/// The tiles of a part of a page, those in its middle first.
fn tiles_of(wants: &Area, size: [u32; 2]) -> Vec<At> {
    let along = |from: u32, to: u32, size: u32| from / TILE..to.min(size).div_ceil(TILE);
    let columns = along(wants.left, wants.right, size[0]);
    let rows = along(wants.top, wants.bottom, size[1]);
    let row = |row: u32| columns.clone().map(move |column| [column, row]);
    let mut all: Vec<At> = rows.clone().flat_map(row).collect();
    let middle = u64::from(rows.start) + u64::from(rows.end);
    all.sort_by_key(|[_, row]| (2 * u64::from(*row) + 1).abs_diff(middle));
    all
}

/// Draws until the process ends.
pub fn run(from: &Receiver<Told>, memory: &Region, files: Arc<Files>, say: &dyn Fn(&ToHost)) {
    let album = Album::new(Box::new(move |image| files.pixels(image)));
    let album = Arc::new(album);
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
                if let Some(frame) = of.draw(&mut places, memory, &album) {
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
