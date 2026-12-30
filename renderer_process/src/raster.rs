//! The thread that draws (docs/renderer-design.md §12 "The renderer rasters"): it has the pictures that the documents' thread made, and
//! draws what the zone wants of them into the memory that both share. So a person who scrolls sees more of the page while its scripts
//! or the solver run.

use crate::hands::Hands;
use crate::images::Files;
use crate::layers::{Layer, Layers, Moving, area, layers, under};
use crate::own_bars;
use crate::vectors::Vectors;
use apiclient_messages::films::Film;
use apiclient_messages::picture::{
    Area, Backdrop, Bars, Cut, Embed, Frame, Ground, Group, HOLDS, Held, LETTERS, LINES,
    Layer as LayerOf, Letter, Line, Number, Scroller, Step, TILE, TILE_BYTES, Tile as Place,
    UNSHOWN, Wanted, Whose, Writes,
};
use apiclient_messages::windows::Navigable;
use apiclient_messages::{Document, List, ToHost};
use apiclient_sandbox::region::Region;
use raster::filter::Filter;
use raster::image::Album;
use raster::list::{
    Below, Clip, Elsewhere, Item, List as Items, Paint, Picture, Place as Within, Run, Shape,
    Transform, all_bounds,
};
use raster::matrix::Matrix;
use raster::mode::Mode;
use raster::path::{Area as Part, Path, Rect};
use raster::scroll_bar::{self, Colors};
use raster::{Pixel, Tile};
use renderer_dom::Node;
use renderer_heap::Ref;
use renderer_solver::{Further, OwnBars, OwnLine, Picture as Page, ScrollArea, Shown as New};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

/// How many pictures of a page wait to be drawn at most, the last of them the newest. The page's own clock may be ahead of the person's,
/// who sees each when it is due.
const WAITING: usize = 8;

/// When a page was as a picture has it.
#[derive(Clone, Copy)]
pub struct Moment {
    /// In milliseconds of its own clock.
    pub at: u32,
    /// When the person is to see it so. None where nothing says that.
    pub due: Option<Instant>,
}

/// What the thread is told.
pub enum Told {
    /// The document looks so at this moment.
    Looks(Document, Moment, New),
    /// The window shows this frame of it, and is to have this part, or nothing of it until it asks again.
    Shown(Document, u32, Wanted),
    /// It is to say under this number when it is drawn as it was at this moment.
    Asks(Document, u32, u32),
    /// The frame that showed it shows it no more, and nothing of it is seen.
    Gone(Document),
}

/// Hears that the window takes another picture of a document, or no more until it is told that it does.
pub type Looks<'a> = dyn Fn(Document, bool) + 'a;

/// The layer of a tile, and its column and its row on the page.
type At = [u32; 3];

#[derive(Default)]
struct Drawing {
    waiting: VecDeque<(Moment, New)>,
    /// The page that is there now.
    page: Option<Arc<Now>>,
    /// What is drawn of it, which is itself but where it is wanted by a map, and the place of each of its tiles that are, or none where a layer
    /// has nothing there.
    now: Option<Arc<Now>>,
    tiles: BTreeMap<At, Option<u32>>,
    /// Where a tile that is not drawn yet is as it was in a picture before, and the part of it that is another since: each is wanted.
    before: BTreeMap<At, Before>,
    /// The place of the pixels of the window's own bars.
    bars: Option<u32>,
    /// The last frame's number, and those from the one that is shown on with the places that each has.
    last: u32,
    frames: VecDeque<(u32, Vec<u32>)>,
    shown: u32,
    wants: Option<Wanted>,
    /// By what number the zone knows the box of an element that scrolls.
    numbers: HashMap<Ref<Node>, u32>,
    /// Whether no frame has the picture yet.
    is_new: bool,
    /// Whether all of it is drawn that the window shows.
    is_whole: bool,
    /// What it is asked to say, each with its moment.
    asks: VecDeque<(u32, u32)>,
    /// Whether it was told that no other picture is taken for now.
    is_full: bool,
}

/// A page as it was at a moment of its clock.
#[derive(Clone)]
struct Now {
    at: u32,
    size: [u32; 2],
    window: [u32; 2],
    scrolled: [u32; 2],
    bars: [u32; 2],
    bar_colors: Colors,
    /// What the page has for the bars instead, and their pictures.
    own_bars: Option<Arc<OwnBars>>,
    bar_pictures: Arc<own_bars::Pictures>,
    /// What is below all of it.
    ground: u32,
    wheels: u32,
    /// Where a turn of the wheel may be for something else than what the window moves, each in the space of a transform, the one that stands
    /// still, and the transforms as the page has them: the list's are those of the layers.
    holds: Vec<(Rect, Option<u32>)>,
    /// Where the next text goes, in the same terms, and how often the page left one that was under way, with whether it is a password.
    writes: Option<(Rect, Option<u32>)>,
    composed: (u32, bool),
    /// Those of a page of the browser's own.
    lines: Arc<Vec<OwnLine>>,
    still: Option<u32>,
    transforms: Vec<Transform>,
    areas: Vec<ScrollArea>,
    layers: Layers,
    /// How far each of the layers' boxes is scrolled, and how much of each layer is seen.
    at_of: Vec<[f32; 2]>,
    opacities: Vec<f32>,
    /// The same of each of the groups that are several layers.
    of_groups: Vec<f32>,
    /// Of each layer that shows another picture where that is.
    embeds: Vec<Option<Embed>>,
    /// Whether it is the picture of a document in a frame, below which another picture is.
    is_within: bool,
    /// Of such a one the list as the page has it, of which the layers may have made another.
    whole: Option<Arc<Items>>,
    /// Where it is more than moved, the picture is of what is seen by a map.
    mapped: Option<Mapped>,
    list: Arc<Items>,
    picture: Arc<Picture<Arc<Items>>>,
    below: Option<Kept>,
}

/// See `Wanted::map`.
#[derive(Clone)]
struct Mapped {
    map: [Number; 6],
    back: Matrix,
    window: Rect,
    /// White where the window of the document is.
    window_picture: Arc<Picture<Arc<Items>>>,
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
            let group = picture.last_backdrop(&of.runs)?;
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

/// The place of a tile of a picture before, and the part of the picture outside of which it is still so.
#[derive(Clone, Copy)]
struct Before {
    place: u32,
    part: Part,
}

/// Tiles that are drawn together, each with its area in the picture and its place in the memory.
type Piece = Vec<(At, Part, u32)>;

/// How far a box is scrolled, by the transform of what is in it.
fn scrolled_at(of: &ScrollArea, by: &Matrix) -> [f32; 2] {
    [-by.e - of.first[0], -by.f - of.first[1]]
}

/// All of any tile.
const EVERYWHERE: Part = Part {
    left: i32::MIN,
    top: i32::MIN,
    right: i32::MAX,
    bottom: i32::MAX,
};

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
            own_bars,
            wheels,
            mut holds,
            composed,
            lines,
            areas,
            moving,
            stuck,
            is_within,
            ..
        } = *page;
        let ground = painted.ground.map_or(0x00FF_FFFF, packed);
        let mut own_bars = own_bars;
        if let Some(OwnBars { below, thumbs, .. }) = &mut own_bars {
            let thumbs = thumbs.iter_mut().flatten().map(|of| &mut of.list);
            for list in thumbs.chain([below]) {
                *list = art.vectors.laid(&art.files, std::mem::take(list));
            }
        }
        // As in Chrome 159 no bar has the page's own background below it.
        let below = (!is_within).then(|| painted.ground.unwrap_or([255; 4]));
        let bar_pictures = own_bars.as_ref();
        let bar_pictures = bar_pictures.map(|own| own_bars::pictures(own, below, &art.album));
        let bar_pictures = Arc::new(bar_pictures.unwrap_or_default());
        let mut list = art.vectors.laid(&art.files, painted.list);
        let own = is_within.then(|| Arc::new(list.clone()));
        let transforms = list.transforms.clone();
        let faded: Vec<f32> = list.groups.iter().map(|group| group.opacity).collect();
        // What the window's filters cost is known by the picture as the page has it.
        let has_backdrop = list.groups.iter().any(|group| group.backdrop.is_some());
        let whole_one = has_backdrop
            .then(|| Picture::with_images(Arc::new(list.clone()), all(size), art.album.clone()));
        let seen = window.map(whole);
        let of = Moving {
            window,
            still: painted.still,
            areas: &areas,
            moving: &moving,
            stuck: &stuck,
        };
        let bounds = all_bounds(&list);
        let layers = layers(&mut list, of, &bounds, |_, group| {
            // The window has not what is below it by itself.
            if is_within {
                return u64::MAX;
            }
            let picture = whole_one.as_ref().expect("a group has a backdrop");
            picture.backdrop_cost(group, seen)
        });
        if let Some(still) = painted.still.filter(|_| layers.is_flat) {
            // All of it is on the page then, where the window is.
            let [x, y] = scrolled.map(|by| by as f32);
            list.transforms[still as usize].matrix = Matrix::shift(x, y);
        }
        let is_apart = |at: &usize| layers.scrollers.iter().any(|of| of.area == *at);
        let others = areas.iter().enumerate().filter(|(at, _)| !is_apart(at));
        let space = |of: &ScrollArea| transforms[of.transform as usize].parent;
        holds.extend(others.map(|(_, of)| (of.port, space(of))));
        let at_of = (layers.scrollers.iter())
            .map(|of| scrolled_at(&areas[of.area], &transforms[of.transform as usize].matrix));
        let at_of: Vec<[f32; 2]> = at_of.collect();
        let [opacities, of_groups] = opacities(&layers, &faded);
        // What is in a box that scrolls may be more than the page.
        let most = layers.scrollers.iter().map(|of| areas[of.area].size);
        let most = most.fold(size, |most, of| {
            [0, 1].map(|axis: usize| most[axis].max(of[axis] as u32))
        });
        let list = Arc::new(list);
        let picture = Picture::with_images(list.clone(), all(most), art.album.clone());
        let picture = Arc::new(picture);
        let below = Kept::of(&layers, &picture);
        let embeds = embeds(&list, &layers, scrolled);
        sticks_as_the_page(&layers, &transforms, scrolled, &at_of);
        Now {
            at,
            embeds,
            is_within,
            whole: own,
            mapped: None,
            size,
            window,
            scrolled,
            bars,
            bar_colors,
            bar_pictures,
            own_bars: own_bars.map(Arc::new),
            ground,
            wheels,
            holds,
            writes: painted.writes,
            composed,
            lines: Arc::new(lines),
            still: painted.still,
            transforms,
            areas,
            layers,
            at_of,
            opacities,
            of_groups,
            picture,
            list,
            below,
        }
    }

    /// The part of it that its window shows, as that is seen by a map, with its scroll bars: one that is drawn again as it is scrolled.
    fn mapped(&self, map: [Number; 6], album: &Arc<Album>) -> Now {
        let [a, b, c, d, e, f] = map.map(|of| of.0);
        let matrix = Matrix { a, b, c, d, e, f };
        let [wide, high] = self.window;
        let sides = [wide + self.bars[0], high + self.bars[1]];
        let window = Rect::new(0.0, 0.0, sides[0] as f32, sides[1] as f32);
        let around = matrix.bounds(window);
        let size = [around.right, around.bottom].map(|side| side.max(0.0).ceil() as u32);
        let of = |transform| Within {
            transform,
            ..Within::default()
        };
        let mut list = Items {
            transforms: vec![Transform {
                parent: None,
                matrix,
            }],
            ..Items::default()
        };
        let mut inner = Items::clone(
            self.whole
                .as_ref()
                .expect("the document of a frame has one"),
        );
        let [x, y] = self.scrolled.map(|by| by as f32);
        if let Some(still) = self.still {
            inner.transforms[still as usize].matrix = Matrix::shift(x, y);
        }
        list.lay(
            inner,
            of(Some(0)),
            Shape::Rect(window),
            Matrix::shift(-x, -y),
        );
        // Its edge is `window_picture`'s.
        list.clips[0] = Clip {
            parent: None,
            transform: None,
            shape: Shape::Rect(Rect::new(0.0, 0.0, size[0] as f32, size[1] as f32)),
        };
        let sizes = [sides, self.window, self.size, self.scrolled];
        match &self.own_bars {
            Some(own) => own_bars::put(own, sizes, &mut list, of(Some(0))),
            None => scroll_bar::of_window(sizes, self.bar_colors)
                .into_iter()
                .for_each(|item| list.put(of(Some(0)), item)),
        }
        let faded: Vec<f32> = list.groups.iter().map(|group| group.opacity).collect();
        let bounds = all_bounds(&list);
        let moving = Moving {
            window: size,
            still: Some(0),
            areas: &[],
            moving: &[],
            stuck: &[],
        };
        let layers = layers(&mut list, moving, &bounds, |_, _| u64::MAX);
        let [opacities, of_groups] = opacities(&layers, &faded);
        let list = Arc::new(list);
        let embeds = embeds(&list, &layers, [0; 2]);
        let embeds = embeds.into_iter().map(|of| {
            of.map(|of| Embed {
                is_masked: true,
                ..of
            })
        });
        let mut window_list = Items {
            transforms: list.transforms[..1].to_vec(),
            ..Items::default()
        };
        let item = Item {
            shape: Shape::Rect(window),
            paint: Paint::Color([0xFF; 4]),
            mode: Mode::SrcOver,
        };
        window_list.put(of(Some(0)), item);
        Now {
            mapped: Some(Mapped {
                map,
                back: matrix.inverse().unwrap_or(Matrix::scale(0.0, 0.0)),
                window,
                window_picture: Arc::new(Picture::new(Arc::new(window_list), all(size))),
            }),
            embeds: embeds.collect(),
            size,
            window: size,
            scrolled: [0; 2],
            bars: [0; 2],
            still: Some(0),
            transforms: Vec::new(),
            areas: Vec::new(),
            holds: Vec::new(),
            at_of: Vec::new(),
            whole: None,
            layers,
            opacities,
            of_groups,
            picture: Arc::new(Picture::with_images(list.clone(), all(size), album.clone())),
            list,
            below: None,
            lines: self.lines.clone(),
            own_bars: self.own_bars.clone(),
            // They are in the picture.
            bar_pictures: Arc::default(),
            ..*self
        }
    }

    /// The same picture with this in it.
    fn moved(&self, at: u32, further: &Further) -> Now {
        let mut moves = further.moves.clone();
        let (mut transforms, mut at_of) = (self.transforms.clone(), self.at_of.clone());
        let (mut opacities, mut of_groups) = (self.opacities.clone(), self.of_groups.clone());
        // What the window moves and fades is no other in the list.
        moves.matrices.retain(|(transform, matrix)| {
            transforms[*transform as usize].matrix = *matrix;
            let mut scrollers = self.layers.scrollers.iter();
            let own = scrollers.position(|of| of.transform == *transform);
            if let Some(at) = own {
                let area = &self.areas[self.layers.scrollers[at].area];
                at_of[at] = scrolled_at(area, matrix);
            }
            own.is_none() && self.layers.stuck.of(*transform).is_none()
        });
        moves.opacities.retain(|(group, opacity)| {
            let mut layers = self.layers.all.iter();
            let own = layers.position(|of| of.fades == Some(*group));
            if let Some(at) = own {
                opacities[at] = *opacity;
            }
            let mut groups = self.layers.groups.iter();
            let its = groups.position(|of| of.0 == *group);
            if let Some(at) = its {
                of_groups[at] = *opacity;
            }
            own.is_none() && its.is_none()
        });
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
        let embeds = embeds(&list, &self.layers, further.scrolled);
        sticks_as_the_page(&self.layers, &transforms, further.scrolled, &at_of);
        Now {
            at,
            embeds,
            scrolled: further.scrolled,
            wheels: further.wheels,
            holds: self.holds.clone(),
            transforms,
            areas: self.areas.clone(),
            layers: self.layers.clone(),
            at_of,
            opacities,
            of_groups,
            picture,
            list,
            below,
            whole: (self.whole.as_ref()).map(|whole| Arc::new(further.moves.of(whole))),
            mapped: None,
            lines: self.lines.clone(),
            own_bars: self.own_bars.clone(),
            bar_pictures: self.bar_pictures.clone(),
            ..*self
        }
    }

    /// Where a turn of the wheel may be for something else than the page. All of the page, where there are more than a frame says.
    fn holds(&self) -> Vec<Area> {
        if self.holds.len() > HOLDS {
            return vec![self.on_page([0.0, 0.0, f32::MAX, f32::MAX])];
        }
        let all = self.holds.iter();
        all.filter_map(|of| self.area_of(*of)).collect()
    }

    /// As many letters as a frame says.
    fn letters(&self) -> List<Letter, LETTERS> {
        let all = self.lines.iter().take(LINES).flat_map(|of| &of.letters);
        let all = all.take(LETTERS).map(|of| Letter {
            left: number(of.left),
            right: number(of.right),
            is_rtl: of.is_rtl,
        });
        List::new(all.collect()).expect("no more than that")
    }

    fn lines(&self) -> List<Line, LINES> {
        let all = self.lines.iter().take(LINES).map(|of| Line {
            number: of.number,
            at: self.on_page(of.at),
            letters: of.letters.len() as u32,
        });
        List::new(all.collect()).expect("no more than that")
    }

    fn writes(&self) -> Option<Writes> {
        let at = self.area_of(self.writes?)?;
        let (left, is_secret) = self.composed;
        Some(Writes {
            at,
            left,
            is_secret,
        })
    }

    /// What of these sides is on the page.
    fn on_page(&self, [left, top, right, bottom]: [f32; 4]) -> Area {
        let [width, height] = self.size;
        let side = |of: f32, most: u32| (of.max(0.0) as u32).min(most);
        Area {
            left: side(left, width),
            top: side(top, height),
            right: side(right, width),
            bottom: side(bottom, height),
        }
    }

    /// Where something in the space of a transform stands on the page as the window is.
    fn area_of(&self, (rect, space): (Rect, Option<u32>)) -> Option<Area> {
        let parent = |at: &u32| self.transforms[*at as usize].parent;
        let chain = || std::iter::successors(space, parent);
        let own = |at: u32| self.transforms[at as usize].matrix;
        let matrix = chain().fold(Matrix::IDENTITY, |all, at| own(at).after(&all));
        let rect = Path::rect(rect).mapped(&matrix).bounds()?;
        let is_still = chain().any(|at| Some(at) == self.still);
        let [x, y] = match is_still && !self.layers.is_flat {
            true => self.scrolled.map(|by| by as f32),
            false => [0.0; 2],
        };
        Some(self.on_page([rect.left + x, rect.top + y, rect.right + x, rect.bottom + y]))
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
        let before = (&*old.picture, of.group, &before.runs);
        let changes = self.picture.changes_below((own.group, &layer.runs), before);
        let Some(changes) = changes else {
            return;
        };
        let is_same = |[column, row]: &[u32; 2]| {
            let area = self.area([own.layer, *column, *row]);
            !changes.is_in(area)
        };
        let tiles = of.tiles().clone();
        own.tiles()
            .extend(tiles.into_iter().filter(|(at, _)| is_same(at)));
    }

    /// What of each tile of the picture before is another in this one, or none where nothing is.
    fn changed<'a>(&'a self, old: &'a Now) -> impl Fn(At) -> Option<Part> + 'a {
        let layers = self.layers.all.iter().zip(&old.layers.all);
        let changes: Vec<_> = layers
            .map(|(layer, before)| {
                let is_one = layer.backdrop == before.backdrop
                    && self.ground(layer) == old.ground(before)
                    && self.corner(layer) == old.corner(before);
                let before = (&*old.picture, &before.runs);
                is_one.then(|| self.picture.changes(&layer.runs, before))
            })
            .collect();
        move |at| {
            // The layer may be none of this one's.
            let changes = changes.get(at[0] as usize).and_then(Option::as_ref);
            let Some(changes) = changes else {
                return Some(EVERYWHERE);
            };
            changes.part(self.area(at))
        }
    }

    /// What moves a layer: whether it stands still, and the element whose box scrolls it.
    fn ground(&self, layer: &Layer) -> (bool, Option<Ref<Node>>) {
        let of = match *self.under(layer) {
            Ground::Window => return (true, None),
            Ground::Page | Ground::Sticky { .. } => return (false, None),
            Ground::Scroller { at } => &self.layers.scrollers[at as usize],
        };
        (false, Some(self.areas[of.area].of))
    }

    /// The ground that a layer is on, or that this one sticks to: a tile of a layer that sticks has its place there.
    fn under<'a>(&'a self, layer: &'a Layer) -> &'a Ground {
        under(&layer.on, &self.layers.stuck.all)
    }

    /// How large all is that a layer may show.
    fn size_of(&self, layer: &Layer) -> [u32; 2] {
        match *self.under(layer) {
            Ground::Window | Ground::Page | Ground::Sticky { .. } => self.size,
            Ground::Scroller { at } => {
                let of = &self.layers.scrollers[at as usize];
                self.areas[of.area].size.map(|side| side as u32)
            }
        }
    }

    /// What a box that scrolls shows of all that is in it, and what is drawn of that where the zone has not said it yet.
    fn within(&self, scroller: usize) -> [Area; 2] {
        let of = &self.layers.scrollers[scroller];
        let [x, y] = self.at_of[scroller].map(|at| at.max(0.0) as u32);
        let size = [of.port.right - of.port.left, of.port.bottom - of.port.top];
        let [wide, high] = size.map(|side| side.max(0.0).ceil() as u32);
        [0, 1].map(|more| Area {
            left: x.saturating_sub(more * wide),
            top: y.saturating_sub(more * high),
            right: x + wide + more * wide,
            bottom: y + high + more * high,
        })
    }

    /// Where something that sticks would stand of which some is seen in an area of its ground, as far as that is scrolled there.
    fn of_stuck(&self, sticky: usize, area: &Area) -> Area {
        let of = &self.layers.stuck.all[sticky];
        let port = match of.on {
            Ground::Scroller { at } => {
                let port = self.layers.scrollers[at as usize].port;
                [port.right - port.left, port.bottom - port.top]
            }
            _ => self.window.map(|side| side as f32),
        };
        let along = |held: &Held, [from, to]: [u32; 2], port: f32| {
            let last = (f64::from(to) - f64::from(port)).max(from.into());
            // It goes on as much as the ground does at the most, so that it is moved least where that begins.
            let [least, most] = [f64::from(from), last].map(|at| held.moved(at));
            [f64::from(from) - most, f64::from(to) - least].map(|at| at.max(0.0) as u32)
        };
        let [left, right] = along(&of.across, [area.left, area.right], port[0]);
        let [top, bottom] = along(&of.down, [area.top, area.bottom], port[1]);
        Area {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Where the corner of what a layer shows is in the picture.
    fn corner(&self, layer: &Layer) -> [i32; 2] {
        match self.layers.is_flat && layer.on == Ground::Window {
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
            let runs = &layer.runs;
            let is_kept = self.below.as_ref().is_some_and(|below| {
                below.layer == of_layer[0][0] && of_layer.iter().all(|at| below.has(at))
            });
            if layer.backdrop.is_some() || is_kept || !self.picture.has_backdrop(runs) {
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

    /// Whether a part of one of its tiles can be drawn by itself.
    fn has_parts(&self, layer: u32) -> bool {
        let Layer { runs, backdrop, .. } = &self.layers.all[layer as usize];
        let is_below = self.below.as_ref().is_some_and(|of| of.layer == layer);
        !is_below && backdrop.is_none() && !self.picture.has_backdrop(runs)
    }

    /// Draws a piece into the places of its tiles. `before`: of one tile, what it was.
    fn draw(&self, piece: &Piece, before: Option<Before>, memory: &Region) {
        if let (Some(Before { place: from, part }), [(at, area, place)]) = (before, &piece[..]) {
            let mut tile = Tile::new(*area);
            memory.read(from as usize * TILE_BYTES, &mut tile.pixels);
            tile.put(&self.drawn(at[0], part).part(part));
            return memory.write(*place as usize * TILE_BYTES, &tile.pixels);
        }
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
        let runs = &self.layers.all[below.layer as usize].runs;
        let known = |at: &At| below.tiles().get(&[at[1], at[2]]).cloned();
        let lacks = piece.iter().filter(|(at, ..)| known(at).is_none());
        let area = lacks.map(|(_, area, _)| *area).reduce(Part::with);
        let made = area.map(|area| {
            let ground = [if self.is_ground(below.layer) { 0xFF } else { 0 }; 4];
            self.picture.below(below.group, runs, area, ground)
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
            let drawn = self.picture.over(below.group, runs, Below::clone(&own));
            memory.write(*place as usize * TILE_BYTES, &drawn.pixels);
        }
    }

    /// Whether nothing below a layer is seen.
    fn is_ground(&self, layer: u32) -> bool {
        layer == 0 && !self.is_within
    }

    /// An area of a layer.
    fn drawn(&self, layer: u32, area: Part) -> Tile {
        let Layer { runs, backdrop, .. } = self.layers.all[layer as usize].clone();
        let mut tile = match backdrop {
            None => Tile::new(self.picture.drawn_for(&runs, area)),
            Some(_) => Tile::new(area),
        };
        if self.is_ground(layer) {
            tile.pixels.fill([0xFF; 4]);
        }
        match backdrop {
            None => self.picture.draw_runs(runs, &mut tile),
            Some(_) => self.picture.draw_cover(runs, &mut tile),
        }
        if let Some(mapped) = &self.mapped {
            mapped.cut(&mut tile);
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
            Filter::Element(_) | Filter::Plane(_) => {
                unreachable!("such a backdrop is drawn here: see `layers`")
            }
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

    /// Whether the alpha of a layer's tiles says how much of another picture is seen.
    fn has_mask(&self, layer: u32) -> bool {
        let embed = self.embeds[layer as usize].as_ref();
        embed.is_some_and(|of| of.is_masked)
    }

    /// Whether its tiles are those of the other: one that was scrolled alone.
    fn is_drawn_as(&self, other: &Now) -> bool {
        let is_alike = self.size == other.size && self.is_within == other.is_within;
        is_alike && self.layers == other.layers && self.list == other.list
    }
}

impl Mapped {
    /// Leaves nothing outside of the window.
    fn cut(&self, tile: &mut Tile) {
        let Part {
            left,
            top,
            right,
            bottom,
        } = tile.area;
        let own = Rect::new(left as f32, top as f32, right as f32, bottom as f32);
        let own = self.back.bounds(own);
        let Rect { right, bottom, .. } = self.window;
        if own.left >= 0.0 && own.top >= 0.0 && own.right <= right && own.bottom <= bottom {
            return;
        }
        let mut window = Tile::new(tile.area);
        self.window_picture.draw(&mut window);
        for (pixel, [.., part]) in tile.pixels.iter_mut().zip(&window.pixels) {
            *pixel = pixel.map(|v| ((u32::from(v) * u32::from(*part) + 127) / 255) as u8);
        }
    }
}

/// The window moves what sticks to where the page has it, but for the part of a pixel that the page may be scrolled by.
fn sticks_as_the_page(
    layers: &Layers,
    transforms: &[Transform],
    scrolled: [u32; 2],
    at_of: &[[f32; 2]],
) {
    for (transform, at) in &layers.stuck.transforms {
        let of = &layers.stuck.all[*at as usize];
        let by = match of.on {
            Ground::Scroller { at } => at_of[at as usize].map(f64::from),
            _ => scrolled.map(f64::from),
        };
        let own = &transforms[*transform as usize].matrix;
        let is = [own.e, own.f].map(f64::from);
        let moved = [of.across.moved(by[0]), of.down.moved(by[1])];
        debug_assert!(
            is.iter()
                .zip(&moved)
                .all(|(is, own)| (is - own).abs() <= 1.0),
            "what sticks is at {is:?} on the page and at {moved:?} in the window, by {of:?} scrolled {by:?}"
        );
    }
}

/// All of a picture that is so large.
fn all(size: [u32; 2]) -> Part {
    Part {
        left: 0,
        top: 0,
        right: whole(size[0]),
        bottom: whole(size[1]),
    }
}

/// How much of each layer is seen, and of each group of them, by what the groups of the list had.
fn opacities(layers: &Layers, faded: &[f32]) -> [Vec<f32>; 2] {
    let of = |group: u32| faded[group as usize];
    let own = layers.all.iter().map(|layer| layer.fades.map_or(1.0, of));
    let groups = layers.groups.iter().map(|(group, _)| of(*group));
    [own.collect(), groups.collect()]
}

/// Where the pictures of other processes are that a picture shows, by its layers: none that has no size.
fn embeds(list: &Items, layers: &Layers, scrolled: [u32; 2]) -> Vec<Option<Embed>> {
    let of = |(at, layer): (u32, &Layer)| {
        let whose = match layer.shows? {
            Elsewhere::Window(window) => Whose::Window {
                window: Navigable(window),
            },
            Elsewhere::Film(film) => Whose::Film { film: Film(film) },
        };
        let Run {
            place: around,
            part,
        } = &list.runs[layer.runs.start];
        let Shape::Rect(area) = &part[0].shape else {
            unreachable!("a frame has a box");
        };
        let corner = match layers.is_flat && layer.on == Ground::Window {
            true => scrolled.map(|by| by as f32),
            false => [0.0; 2],
        };
        let moved = |space: Option<u32>| {
            let by = list.matrix(space);
            let is_shift = [by.a, by.b, by.c, by.d] == [1.0, 0.0, 0.0, 1.0];
            is_shift.then(|| [by.e - corner[0], by.f - corner[1]])
        };
        let whole = |of: Rect, [x, y]: [f32; 2]| {
            let side = |v: f32| v.round();
            Rect::new(
                side(of.left + x),
                side(of.top + y),
                side(of.right + x),
                side(of.bottom + y),
            )
        };
        let size = |of: Rect| [of.right - of.left, of.bottom - of.top].map(|v| v.max(0.0) as u32);
        let (map, place, [width, height]) = match moved(around.transform) {
            Some(by) => {
                let place = whole(*area, by);
                (Matrix::shift(place.left, place.top), place, size(place))
            }
            None => {
                let to = list.matrix(around.transform);
                let to = Matrix::shift(-corner[0], -corner[1]).after(&to);
                // Nothing is seen of one that has no size.
                to.inverse()?;
                let around = to.bounds(*area);
                let around = Rect::new(
                    around.left.floor(),
                    around.top.floor(),
                    around.right.ceil(),
                    around.bottom.ceil(),
                );
                let map = to.after(&Matrix::shift(area.left, area.top));
                (map, around, size(whole(*area, [0.0; 2])))
            }
        };
        // What cuts it off along whole pixels the window does by itself.
        let group = around.group.map(|of| &list.groups[of as usize]);
        let (mut cut, mut is_masked) = (place, false);
        for first in [around.clip, group.and_then(|of| of.clip)] {
            let clips = std::iter::successors(first, |at| list.clips[*at as usize].parent);
            for clip in clips.map(|at| &list.clips[at as usize]) {
                let own = match (&clip.shape, moved(clip.transform)) {
                    (Shape::Rect(of) | Shape::Whole(of), Some(by)) => whole(*of, by),
                    _ => {
                        is_masked = true;
                        continue;
                    }
                };
                cut = cut.meet(own);
            }
        }
        Some(Embed {
            layer: at,
            of: whose,
            width,
            height,
            map: [map.a, map.b, map.c, map.d, map.e, map.f].map(number),
            cut: crate::layers::area(cut),
            is_masked,
        })
    };
    (0..).zip(&layers.all).map(of).collect()
}

impl Drawing {
    /// Whether another frame may be said.
    fn has_turn(&self) -> bool {
        self.last - self.shown < UNSHOWN
    }

    fn told(&mut self, new: New, at: Moment) {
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

    /// Lets go of the pictures that come late, of which the person sees the last alone: those behind it go on from that.
    fn skips(&mut self, now: Instant) {
        let is_late = |of: &Moment| of.due.is_some_and(|due| due <= now);
        let last = self.waiting.iter().rposition(|(at, new)| {
            let is_whole = matches!(new, New::Page(_));
            is_whole && is_late(at)
        });
        self.waiting.drain(..last.unwrap_or(0));
    }

    /// The next frame, where there is something new to be seen.
    fn draw(
        &mut self,
        places: &mut BTreeSet<u32>,
        memory: &Arc<Region>,
        hands: &Hands,
        art: &mut Art,
    ) -> Option<Frame> {
        let has_next = !self.waiting.is_empty() && (self.page.is_none() || !self.is_new);
        if has_next {
            self.skips(Instant::now());
        }
        let map_of = |of: &Arc<Now>| of.mapped.as_ref().map(|of| of.map);
        let map = match &self.wants {
            Some(wants) => wants.map,
            None => self.now.as_ref().and_then(map_of),
        };
        if has_next || self.now.as_ref().is_some_and(|now| map_of(now) != map) {
            let next = has_next.then(|| self.waiting.pop_front()).flatten();
            let page = match (next, self.page.take()) {
                (Some((Moment { at, .. }, New::Page(page))), _) => Now::of((at, page), art),
                (Some((Moment { at, .. }, New::Moves(moves))), Some(old)) => old.moved(at, &moves),
                (None, Some(page)) => Now::clone(&page),
                (_, None) => return None,
            };
            let old = self.now.take();
            let (mut new, page) = match map.filter(|_| page.is_within) {
                Some(map) => (page.mapped(map, &art.album), Some(page)),
                None => (page, None),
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
                        None => {
                            self.tiles.clear();
                            self.before.clear();
                        }
                        Some(old) => {
                            new.follows(old);
                            self.goes_on(&new, old);
                        }
                    }
                }
            }
            let is_as_before = |old: &Arc<Now>| old.bar_pictures == new.bar_pictures;
            if !old.as_ref().is_some_and(is_as_before) {
                self.bars = None;
            }
            let new = Arc::new(new);
            self.page = Some(page.map_or_else(|| new.clone(), Arc::new));
            self.now = Some(new);
            self.is_new = true;
        }
        let (now, page) = (self.now.clone()?, self.page.clone()?);
        let [width, height] = page.size;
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
            if layer.shows.is_some() && !now.has_mask(number) {
                continue;
            }
            let own;
            let (mut seen, mut all) = match *now.under(layer) {
                Ground::Window | Ground::Sticky { .. } => (&window, &window),
                Ground::Page => (&around(&wants.seen), &wants.all),
                Ground::Scroller { at } => {
                    let (of, at) = (now.ground(layer).1, at as usize);
                    let number = of.and_then(|of| self.numbers.get(&of));
                    let said = wants.scrollers.iter();
                    let said = said.clone().find(|said| Some(&said.scroller) == number);
                    own = match said {
                        Some(said) => [said.seen.clone(), said.all.clone()],
                        None => now.within(at),
                    };
                    (&own[0], &own[1])
                }
            };
            let of_stuck;
            if let Ground::Sticky { at } = layer.on {
                of_stuck = [seen, all].map(|area| now.of_stuck(at as usize, area));
                (seen, all) = (&of_stuck[0], &of_stuck[1]);
            }
            for [column, row] in tiles_of(all, now.size_of(layer)) {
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
        let is_missing = |at: &At| missing.iter().flatten().any(|own| own == at);
        self.before.retain(|at, _| is_missing(at));
        // What is not seen is drawn for a frame of its own, or for none where the page has another picture by then.
        let [seen, others] = missing;
        self.is_whole = seen.is_empty() && self.wants.is_some();
        let missing = if seen.is_empty() { others } else { seen };
        let is_drawn = self.draws(&now, &missing, places, memory, hands);
        let has_own = self.bars.is_some() || now.bar_pictures.parts.is_empty();
        // Without a place they are as those of any page until there is one.
        let place = (!has_own).then(|| places.pop_first()).flatten();
        if let Some(place) = place {
            memory.write(place as usize * TILE_BYTES, &now.bar_pictures.pixels);
            self.bars = Some(place);
        }
        let is_more = is_new || is_drawn || place.is_some();
        if !is_more {
            return None;
        }
        self.last += 1;
        let places = self.tiles.values().flatten().chain(&self.bars);
        let places = places.copied().collect();
        self.frames.push_back((self.last, places));
        let scrollers = (0..now.layers.scrollers.len()).map(|at| self.scroller(&now, at));
        let scrollers = scrollers.collect();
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
        let layers = now.layers.all.iter().zip(&now.opacities);
        let layers = layers.zip(&now.embeds);
        let layers = layers.map(|((layer, opacity), embed)| LayerOf {
            on: layer.on.clone(),
            // Nothing is seen of one that has no size.
            opacity: match layer.shows.is_some() && embed.is_none() {
                true => Number(0.0),
                false => number(*opacity),
            },
        });
        let embeds = now.embeds.iter().flatten().cloned().collect();
        let groups = now.layers.groups.iter().zip(&now.of_groups);
        let groups = groups.map(|((_, of), opacity)| Group {
            first: of.start as u32,
            end: of.end as u32,
            opacity: number(*opacity),
        });
        Some(Frame {
            number: self.last,
            at: now.at,
            width,
            height,
            left: page.scrolled[0],
            top: page.scrolled[1],
            wheels: page.wheels,
            map: now.mapped.as_ref().map(|of| of.map),
            across: page.bars[0],
            down: page.bars[1],
            thumb: packed(now.bar_colors.thumb),
            track: packed(now.bar_colors.track),
            bars: self.bars.map(|place| Bars {
                place,
                parts: List::new(now.bar_pictures.parts.clone()).expect("no more than that"),
            }),
            holds: List::new(page.holds()).expect("no more than that"),
            writes: page.writes(),
            lines: page.lines(),
            letters: page.letters(),
            ground: now.ground,
            scrollers: List::new(scrollers).expect("no more than that"),
            stickies: List::new(now.layers.stuck.all.clone()).expect("no more than that"),
            layers: List::new(layers.collect()).expect("no more than that"),
            groups: List::new(groups.collect()).expect("no more than there are layers"),
            tiles: List::new(tiles.collect()).expect("each has a place of its own"),
            backdrops: List::new(backdrops).expect("no more than there are layers"),
            embeds: List::new(embeds).expect("no more than there are layers"),
        })
    }

    /// The next asking that its last frame answers.
    fn answers(&mut self) -> Option<u32> {
        let at = self.now.as_ref()?.at;
        let is_there = self.is_whole && !self.is_new;
        let is_it = |(_, asked): &mut (u32, u32)| is_there && *asked <= at;
        let is_last = is_there && self.waiting.is_empty();
        let asked = self.asks.pop_front_if(|of| is_last || is_it(of));
        asked.map(|(number, _)| number)
    }

    /// Lets go of the tiles that are others in the new picture.
    fn goes_on(&mut self, new: &Now, old: &Now) {
        let changed = new.changed(old);
        self.before.retain(|at, before| {
            if let Some(more) = changed(*at) {
                before.part = before.part.with(more);
            }
            new.layers.all.len() > at[0] as usize
                && before.part.meet(new.area(*at)) != new.area(*at)
        });
        self.tiles.retain(|at, place| {
            let Some(part) = changed(*at) else {
                return true;
            };
            let has_parts = part != EVERYWHERE && new.has_parts(at[0]);
            if let Some(place) = place.filter(|_| has_parts && part != new.area(*at)) {
                self.before.insert(*at, Before { place, part });
            }
            false
        });
    }

    /// What the zone is told of a box that scrolls.
    fn scroller(&mut self, now: &Now, at: usize) -> Scroller {
        let of = &now.layers.scrollers[at];
        let own = &now.areas[of.area];
        let next = self.numbers.len() as u32;
        let number_of = *self.numbers.entry(own.of).or_insert(next);
        let side = |v: f32| v.max(0.0).round() as u32;
        let [left, top] = now.at_of[at].map(side);
        Scroller {
            number: number_of,
            on: of.on.clone(),
            port: area(of.port),
            cut: Cut {
                area: area(of.cut),
                corners: of.corners.map(number),
            },
            width: side(own.size[0]),
            height: side(own.size[1]),
            left,
            top,
        }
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
        let mut is_full = false;
        for piece in &mut pieces {
            piece.retain_mut(|(at, area, place)| {
                let runs = now.layers.all[at[0] as usize].runs.clone();
                if !now.picture.is_near(runs, *area) {
                    self.tiles.insert(*at, None);
                    return false;
                }
                // Where there is no room for more, it is asked for again, and what stands in the way is let go.
                let Some(own) = places.pop_first() else {
                    is_full = true;
                    return false;
                };
                *place = own;
                self.tiles.insert(*at, Some(own));
                true
            });
        }
        pieces.retain(|piece| !piece.is_empty());
        let count = pieces.len();
        let before = |piece: &Piece| self.before.remove(&piece[0].0).filter(|_| piece.len() == 1);
        let befores: Vec<Option<Before>> = pieces.iter().map(before).collect();
        if is_full {
            self.before.clear();
        }
        let (now, memory) = (now.clone(), memory.clone());
        hands.all(count, move |at| now.draw(&pieces[at], befores[at], &memory));
        count > 0
    }

    /// The places that a frame has which is shown or will be, or the picture that is drawn.
    fn held(&self) -> impl Iterator<Item = u32> + '_ {
        let frames = self.frames.iter().flat_map(|(_, places)| places);
        let before = self.before.values().map(|of| &of.place);
        frames
            .chain(self.tiles.values().flatten())
            .chain(&self.bars)
            .chain(before)
            .copied()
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
    // What is still on its way of these is of nothing.
    let mut gone: HashSet<Document> = HashSet::new();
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
                Told::Looks(document, ..)
                | Told::Shown(document, ..)
                | Told::Asks(document, ..)
                    if gone.contains(&document) => {}
                Told::Looks(document, at, new) => {
                    documents.entry(document).or_default().told(new, at);
                }
                Told::Shown(document, frame, wants) => {
                    let of = documents.entry(document).or_default();
                    if wants.all.right == 0 {
                        // Its tiles are free: the window shows none of these frames any more.
                        (of.shown, of.wants) = (frame, None);
                        of.frames.clear();
                        of.tiles.clear();
                        continue;
                    }
                    (of.shown, of.wants) = (frame, Some(wants));
                    of.frames.retain(|(number, _)| *number >= frame);
                }
                Told::Asks(document, number, at) => {
                    let of = documents.entry(document).or_default();
                    of.asks.push_back((number, at));
                }
                Told::Gone(document) => {
                    gone.insert(document);
                    documents.remove(&document);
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
            while let Some(number) = of.answers() {
                say(&ToHost::IsDrawn {
                    document: *document,
                    number,
                    frame: of.last,
                });
            }
            let is_full = !of.waiting.is_empty() || !of.has_turn();
            if of.is_full != is_full {
                of.is_full = is_full;
                looks(*document, !is_full);
            }
        }
    }
}
