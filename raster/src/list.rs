//! Display lists: what is drawn, in its order, each item with its place in the trees of transforms and of clips.

mod below;
mod changes;
mod moves;
mod part;
mod same;

pub use below::Below;
pub use changes::Changes;
pub use moves::{Moves, all_bounds};
pub use part::{Part, Place, Run};

use crate::clip::{Masked, Region};
use crate::fill::fill;
use crate::filter::{self, Backdrop, Filters};
use crate::gradient::{Color, Gradient, Made, Shades};
use crate::hair;
use crate::image::{self, Album, Pixels, Stretched};
use crate::matrix::Matrix;
use crate::middle;
use crate::mode::Mode;
use crate::path::{Area, Path, Point, Rect, Rule};
use crate::pattern::{self, Drawn, Pattern};
use crate::rect;
use crate::repeat::Repeated;
use crate::rows::Sink;
use crate::shadow::{self, Shadow};
use crate::shared::Shared;
use crate::stroke::Pen;
use crate::text::Toned;
use crate::tile::{Ink, Painter, Pixel, Tile, premultiplied};
use crate::tiled::{self, Tiled};
use std::cell::OnceCell;
use std::collections::HashMap;
use std::ops::{Deref, Range};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// A place in a tree. A node names its parent, which stands before it.
pub type Node = Option<u32>;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct List {
    pub transforms: Vec<Transform>,
    pub clips: Vec<Clip>,
    pub groups: Vec<Group>,
    pub runs: Shared<Run>,
    /// What the patterns in it repeat, of which a later one may be in an earlier one.
    pub swatches: Shared<Swatch>,
}

/// A list that others are painted with. All in it is in its first transform.
#[derive(Clone, PartialEq, Debug)]
pub struct Swatch {
    pub transforms: Vec<Transform>,
    pub clips: Vec<Clip>,
    pub groups: Vec<Group>,
    pub runs: Shared<Run>,
}

impl List {
    /// Lays another list behind what is there, in the transform, the clip and the group of an item, and seen through its shape alone. The matrix
    /// leads from its space to that of the item.
    pub fn lay(
        &mut self,
        mut inner: List,
        Place {
            transform,
            clip,
            group,
        }: Place,
        shape: Shape,
        matrix: Matrix,
    ) {
        let [transforms, clips] = [self.transforms.len(), self.clips.len()].map(|n| n as u32);
        let groups = self.groups.len() as u32;
        self.adopt(std::mem::take(&mut inner.swatches), &mut inner.runs);
        self.transforms.push(Transform {
            parent: transform,
            matrix,
        });
        self.clips.push(Clip {
            parent: clip,
            transform,
            shape,
        });
        // Behind the one that stands for the whole of it.
        let within = |of: Node, base: u32| Some(of.map_or(base, |of| base + 1 + of));
        let grouped = |of: Node| of.map(|of| groups + of).or(group);
        let all = inner.transforms.into_iter().map(|of| Transform {
            parent: within(of.parent, transforms),
            ..of
        });
        self.transforms.extend(all);
        let all = inner.clips.into_iter().map(|of| Clip {
            parent: within(of.parent, clips),
            transform: within(of.transform, transforms),
            ..of
        });
        self.clips.extend(all);
        let filtered = |own: Filters| Filters {
            transform: within(own.transform, transforms),
            ..own
        };
        let all = inner.groups.into_iter().map(|of| Group {
            parent: grouped(of.parent),
            // What a filter makes goes on where the items end.
            clip: match (of.clip, &of.filters) {
                (None, None) => None,
                (clip, _) => within(clip, clips),
            },
            filters: of.filters.map(|own| Box::new(filtered(*own))),
            backdrop: of.backdrop.map(|own| {
                Box::new(Backdrop {
                    filters: filtered(own.filters),
                    ..*own
                })
            }),
            ..of
        });
        self.groups.extend(all);
        let all = inner.runs.into_iter().map(|of| Run {
            place: Place {
                transform: within(of.place.transform, transforms),
                clip: within(of.place.clip, clips),
                group: grouped(of.place.group),
            },
            ..of
        });
        self.runs.extend(all);
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Transform {
    pub parent: Node,
    pub matrix: Matrix,
}

/// Leaves of what is in it only what the shape holds as well.
#[derive(Clone, PartialEq, Debug)]
pub struct Clip {
    pub parent: Node,
    /// That of the shape.
    pub transform: Node,
    pub shape: Shape,
}

/// Items one behind the other that are drawn as one picture, which is then laid on what is below them with this alpha.
///
/// Residual. Not covered: Skia counts in a layer from the layer's own corner, by which a curve at its left edge is rounded another way. The
/// next diff builds: the corner of what a group shows as the origin of its items. Absence shows as: two pixels of a round corner in a group
/// that are off by up to 13 of 255.
#[derive(Clone, PartialEq, Debug)]
pub struct Group {
    pub parent: Node,
    pub opacity: f32,
    /// Whether its picture begins as what is below them and not as nothing, which rounds otherwise: SkCanvas's
    /// kInitWithPrevious_SaveLayerFlag.
    pub begins_below: bool,
    /// How it is laid on that.
    pub mode: Mode,
    /// What it is cut to as a whole.
    pub clip: Node,
    /// Whether only how light it is counts, as its alpha: SkLumaColorFilter.
    pub is_light: bool,
    /// What its picture goes through first.
    pub filters: Option<Box<Filters>>,
    /// What its picture begins as, where that is not nothing.
    pub backdrop: Option<Box<Backdrop>>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Shape {
    Rect(Rect),
    /// All of each pixel whose middle is in the rectangle.
    Whole(Rect),
    Path(Path, Rule),
    /// The same, where all of each pixel whose middle is in it is.
    Sharp(Path, Rule),
    /// A line along a path.
    Line(Path, Pen),
    /// A line around a rectangle.
    Frame(Rect, Pen),
}

impl Shape {
    /// The area on the screen.
    pub(crate) fn on_screen(&self, matrix: &Matrix) -> (Path, Rule) {
        match self {
            Shape::Rect(of) | Shape::Whole(of) => (Path::rect(*of).mapped(matrix), Rule::NonZero),
            Shape::Path(path, rule) | Shape::Sharp(path, rule) => (path.mapped(matrix), *rule),
            Shape::Line(path, pen) => {
                let outline = path.stroked(pen, pen_scale(matrix));
                (outline.mapped(matrix), Rule::NonZero)
            }
            Shape::Frame(of, pen) => {
                let outline = Path::rect(*of).stroked(pen, pen_scale(matrix));
                (outline.mapped(matrix), Rule::NonZero)
            }
        }
    }

    /// A rectangle around it.
    pub fn bounds(&self) -> Option<Rect> {
        let (of, pen) = match self {
            Shape::Rect(of) | Shape::Whole(of) => return Some(*of),
            Shape::Path(path, _) | Shape::Sharp(path, _) => return path.bounds(),
            Shape::Line(path, pen) => (path.bounds()?, pen),
            Shape::Frame(of, pen) => (*of, pen),
        };
        let by = pen.width / 2.0 * pen.limit.max(std::f32::consts::SQRT_2);
        Some(Rect::new(
            of.left - by,
            of.top - by,
            of.right + by,
            of.bottom + by,
        ))
    }
}

/// SkMatrixPriv::ComputeResScaleForStroking: by how much the map makes the longer of its two directions longer.
pub fn pen_scale(matrix: &Matrix) -> f32 {
    let long = |x: f32, y: f32| (x * x + y * y).sqrt();
    let scale = long(matrix.a, matrix.b).max(long(matrix.c, matrix.d));
    match scale > 0.0 && scale.is_finite() {
        true => scale,
        false => 1.0,
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    pub shape: Shape,
    pub paint: Paint,
    pub mode: Mode,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Paint {
    /// Red, green, blue and alpha, not multiplied.
    Color([u8; 4]),
    /// The same, for the shape of a glyph.
    Text([u8; 4]),
    /// With an alpha for all of it.
    Gradient(Box<Gradient>, f32),
    /// Over the rectangle that is the shape.
    Image(Box<Stretched>),
    /// Over the shape, and nowhere more than once.
    Repeated(Box<Repeated>),
    /// Over the shape, by its own pixels.
    Tiled(Box<Tiled>),
    /// Over the shape, by one of the list's swatches.
    Pattern(Box<Pattern>),
    /// So much of it as the item's shape leaves.
    Shadow(Box<Shadow>),
    /// White, where another picture is to be seen: by the alpha that comes of it.
    Place(Elsewhere),
}

/// A picture that somebody else draws, by its number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Elsewhere {
    /// Of the document that a window shows.
    Window(u32),
    Film(u32),
}

/// A paint that needs no picture made ahead.
#[derive(Clone, Copy)]
pub(crate) enum Plain<'a> {
    Color([u8; 4]),
    Text([u8; 4]),
    Gradient(&'a Gradient, f32),
    Image(&'a Stretched),
    Tiled(&'a Tiled),
    /// With an alpha for all of it.
    Pattern(&'a Tiled, f32),
}

/// The picture is drawn in squares of this size, so that every coordinate in one has the bits that Skia's numbers have.
pub(crate) const SQUARE: i32 = 1 << 14;

/// A list with the area that it is drawn on. Any number of threads may draw tiles of it. What a pixel becomes depends on the area
/// of the picture, and not on that of a tile.
pub struct Picture<L> {
    list: L,
    area: Area,
    album: Arc<Album>,
    /// What each clip leaves of a square, by the square's origin.
    regions: Mutex<Regions>,
    made: Mutex<Items>,
    is_swatch: bool,
    /// Those of the list's swatches that were drawn.
    drawn: Drawn,
    /// The rectangle around each run, or none where all of the picture may be in it.
    bounds: Vec<Option<Rect>>,
    /// That around what each group shows at most, by which it is none of a tile beside that.
    extents: Vec<Option<Rect>>,
    /// What each group's picture goes through on the screen, if any does so.
    filters: Vec<Option<filter::Made>>,
    /// What each group's picture begins as, likewise.
    backdrops: Vec<Option<Behind>>,
}

/// The backdrop of a group on the screen.
struct Behind {
    made: filter::Made,
    matrix: Matrix,
    /// The whole pixels around its shape that are in the picture.
    bounds: Area,
    /// The first run of the group.
    first: usize,
}

/// What is made once for an item and the scale it is drawn in.
#[derive(Clone)]
enum Again {
    Pixels([i32; 2], Arc<Pixels>),
    Shadow([f32; 6], Arc<shadow::Made>),
}

/// What is made once for an item, by its run and its place there.
type Items = HashMap<[usize; 2], Arc<Mutex<Option<Again>>>>;

/// Each is made by the first thread that asks for it, and the others wait.
type Regions = HashMap<([i32; 2], u32), Arc<OnceLock<Arc<Region>>>>;

impl<L: Deref<Target = List>> Picture<L> {
    /// One that names no picture.
    pub fn new(list: L, area: Area) -> Picture<L> {
        Picture::with_images(list, area, Arc::new(Album::empty()))
    }

    pub fn with_images(list: L, area: Area, album: Arc<Album>) -> Picture<L> {
        let own = Picture::of_swatch(list, area, album, Drawn::default());
        Picture {
            is_swatch: false,
            ..own
        }
    }

    /// One whose patterns were drawn before.
    pub(crate) fn of_swatch(list: L, area: Area, album: Arc<Album>, drawn: Drawn) -> Picture<L> {
        let bounds = moves::all_bounds(&list);
        let filters = Self::filters_of(&list, area);
        let backdrops = Self::behind_all(&list, area);
        Picture {
            extents: list.extents(&bounds, &filters, &backdrops),
            filters,
            backdrops,
            bounds,
            list,
            area,
            album,
            drawn,
            is_swatch: true,
            regions: Mutex::default(),
            made: Mutex::default(),
        }
    }

    /// What each group's picture goes through, or nothing where none has a filter.
    fn filters_of(list: &List, area: Area) -> Vec<Option<filter::Made>> {
        let made = |group: &Group| {
            let own = group.filters.as_ref()?;
            Some(filter::Made::of(
                &own.steps,
                &list.matrix(own.transform),
                area,
            ))
        };
        match list.groups.iter().any(|group| group.filters.is_some()) {
            true => list.groups.iter().map(made).collect(),
            false => Vec::new(),
        }
    }

    /// What each group's picture begins as, or nothing where no group has a backdrop.
    fn behind_all(list: &List, area: Area) -> Vec<Option<Behind>> {
        let first = list.first_runs();
        let made = |(number, group): (usize, &Group)| {
            let own = group.backdrop.as_ref()?;
            let matrix = list.matrix(own.filters.transform);
            let (path, _) = own.shape.on_screen(&matrix);
            Some(Behind {
                made: filter::Made::of(&own.filters.steps, &matrix, area),
                matrix,
                bounds: path.bounds()?.outside().meet(area),
                first: first[number]?,
            })
        };
        match list.groups.iter().any(|group| group.backdrop.is_some()) {
            true => list.groups.iter().enumerate().map(made).collect(),
            false => Vec::new(),
        }
    }

    pub fn draw(&self, tile: &mut Tile) {
        self.draw_runs(0..self.bounds.len(), tile);
    }

    /// Draws no runs but these, on a tile that has the area of `drawn_for`.
    pub fn draw_runs(&self, runs: Range<usize>, tile: &mut Tile) {
        self.draw_parts(runs, tile, false);
    }

    /// Draws how much of its backdrop a group shows, by its alpha.
    pub fn draw_cover(&self, runs: Range<usize>, tile: &mut Tile) {
        self.draw_parts(runs, tile, true);
    }

    /// Whether something below is seen through filters among these runs.
    pub fn has_backdrop(&self, runs: &Range<usize>) -> bool {
        let mut all = self.backdrops.iter().flatten();
        all.any(|of| runs.contains(&of.first))
    }

    /// The whole pixels around the backdrop of a group.
    pub fn backdrop_bounds(&self, group: u32) -> Option<Area> {
        Some(self.behind(group)?.bounds)
    }

    /// `filter::Made::cost` of as much of the backdrop of a group as a window of this size has at once.
    pub fn backdrop_cost(&self, group: u32, [width, height]: [i32; 2]) -> u64 {
        let cost = |of: &Behind| {
            let Area { left, top, .. } = of.bounds;
            let window = Area {
                left,
                top,
                right: left.saturating_add(width),
                bottom: top.saturating_add(height),
            };
            of.made.cost(of.bounds.meet(window))
        };
        self.behind(group).map_or(0, cost)
    }

    fn behind(&self, group: u32) -> Option<&Behind> {
        self.backdrops.get(group as usize)?.as_ref()
    }

    /// Which area has to be drawn for a part of the picture to be right, since a backdrop among the runs has something of what is beside
    /// that in it.
    pub fn drawn_for(&self, runs: &Range<usize>, area: Area) -> Area {
        let all = self.backdrops.iter().enumerate().rev();
        let all = all.filter_map(|(at, of)| Some((at, of.as_ref()?)));
        let all = all.filter(|(_, of)| runs.contains(&of.first));
        all.fold(area, |area, (at, of)| {
            let own = self.needed(Some(at as u32), area);
            match of.made.needs_below(own, of.bounds) {
                more if more.is_empty() => area,
                more => area.with(more),
            }
        })
    }

    /// Residual. Not covered: a backdrop on both sides of a line between two squares, each of which is drawn by itself. The next diff builds:
    /// the squares of an area drawn item by item. Absence shows as: an edge in what is blurred each 16384 pixels.
    fn draw_parts(&self, runs: Range<usize>, tile: &mut Tile, is_cover: bool) {
        for square in squares(self.area, tile.area) {
            self.draw_square(runs.clone(), square, tile, (is_cover, Vec::new()));
        }
    }

    /// Whether any of these runs may show in the area.
    pub fn is_near(&self, runs: Range<usize>, area: Area) -> bool {
        let is_in = |at: usize| {
            let Run { place, part } = &self.list.runs[at];
            let own = OnceCell::new();
            let is_near =
                |bounds| is_near(bounds, *own.get_or_init(|| self.needed(place.group, area)));
            let matrix = OnceCell::new();
            let bounds = |item| {
                part.bounds(
                    item,
                    matrix.get_or_init(|| self.list.matrix(place.transform)),
                )
            };
            self.bounds[at].is_none_or(is_near)
                && (0..part.len()).any(|item| bounds(item).is_none_or(is_near))
                || self.fills(place.group, area)
        };
        runs.into_iter().any(is_in)
    }

    /// Whether a group, or one that it is in, shows nothing in an area and changes nothing there.
    fn is_beside(&self, group: Node, area: Area) -> bool {
        let is_far =
            |at: u32, area| self.extents[at as usize].is_some_and(|own| !is_near(own, area));
        if self.filters.is_empty() {
            return self.list.chain(group).any(|at| is_far(at, area));
        }
        // What is in a group with a filter is somewhere else before that.
        let chain: Vec<u32> = self.list.chain(group).collect();
        let mut area = area;
        chain.into_iter().rev().any(|at| {
            let is_beside = is_far(at, area);
            if let Some(made) = &self.filters[at as usize] {
                area = made.needs(area);
            }
            is_beside
        })
    }

    /// Of which area the items of a group are needed for this area of the picture.
    fn needed(&self, group: Node, area: Area) -> Area {
        if self.filters.is_empty() {
            return area;
        }
        let chain: Vec<u32> = self.list.chain(group).collect();
        let made = chain
            .iter()
            .rev()
            .filter_map(|at| self.filters[*at as usize].as_ref());
        made.fold(area, |area, made| made.needs(area))
    }

    /// Whether a group shows something in an area where none of its items is.
    fn fills(&self, group: Node, area: Area) -> bool {
        let mut all = self.list.chain(group);
        !self.filters.is_empty()
            && all.any(|at| {
                let made = self.filters[at as usize].as_ref();
                let around = || self.needed(self.list.groups[at as usize].parent, area);
                made.is_some_and(|made| made.fills(around()))
            })
    }

    /// Draws a part of the picture with the origin of its coordinates here. `open`: the groups that are begun.
    fn draw_square(
        &self,
        numbers: Range<usize>,
        (area, origin): (Area, [i32; 2]),
        tile: &mut Tile,
        (is_cover, open): (bool, Vec<(u32, Tile)>),
    ) {
        let [x, y] = origin;
        let shift = Matrix::shift(-x as f32, -y as f32);
        let tile_area = tile.area;
        // What is beside the picture shows in it by a filter.
        let area = (0..self.filters.len() as u32)
            .fold(area, |all, group| all.with(self.needed(Some(group), area)));
        let region = |node: Node| self.region(node, area.shifted(-x, -y), origin);
        let mut near = (None, tile_area);
        let mut layers = Layers {
            groups: &self.list.groups,
            extents: &self.extents,
            filters: &self.filters,
            backdrops: &self.backdrops,
            is_cover,
            open,
            tile,
            region: &region,
            origin,
        };
        let mut beside = (None, false);
        for number in numbers {
            let Run { place, part } = &self.list.runs[number];
            let Place {
                transform,
                clip,
                group,
            } = *place;
            if beside.0 != group {
                beside = (group, self.is_beside(group, tile_area));
            }
            if beside.1 {
                continue;
            }
            if self.list.reaches_outside(group) || self.fills(group, tile_area) {
                layers.of(group);
            }
            if near.0 != group {
                near = (group, self.needed(group, tile_area));
            }
            if self.bounds[number].is_some_and(|bounds| !is_near(bounds, near.1)) {
                continue;
            }
            let mut region = region(clip);
            if let (None, Some(clip)) = (clip, self.list.clip_of(group)) {
                // A layer is as large as what its clip leaves, and shapes on it are cut to that.
                let area = self.region(Some(clip), area.shifted(-x, -y), origin).area;
                region = Arc::new(Region { area, mask: None });
            }
            if region.area.meet(near.1.shifted(-x, -y)).is_empty() {
                continue;
            }
            let on_page = self.list.matrix(transform);
            let matrix = shift.after(&on_page);
            for (at, item) in part.iter().enumerate() {
                if part
                    .bounds(at, &on_page)
                    .is_some_and(|own| !is_near(own, near.1))
                {
                    continue;
                }
                let (again, cast, pattern);
                let mut held = Held::default();
                let ink = match &item.paint {
                    Paint::Repeated(of) => {
                        let (size, by) = of.scale(&matrix);
                        let pixels = self.repeated([number, at], of, size, by);
                        let Some(drawn) = of.made(&matrix, pixels, by) else {
                            continue;
                        };
                        again = drawn;
                        Some(Ink::Repeated(&again))
                    }
                    Paint::Shadow(of) => {
                        cast = self.shadow([number, at], of, &matrix, area.shifted(-x, -y));
                        Some(Ink::Shadow(&cast))
                    }
                    Paint::Color(color) => {
                        held.ink((&item.shape, Plain::Color(*color)), &matrix, &self.album)
                    }
                    Paint::Place(_) => {
                        held.ink((&item.shape, Plain::Color([255; 4])), &matrix, &self.album)
                    }
                    Paint::Text(color) => {
                        held.ink((&item.shape, Plain::Text(*color)), &matrix, &self.album)
                    }
                    Paint::Gradient(of, alpha) => held.ink(
                        (&item.shape, Plain::Gradient(of, *alpha)),
                        &matrix,
                        &self.album,
                    ),
                    Paint::Image(of) => {
                        held.ink((&item.shape, Plain::Image(of)), &matrix, &self.album)
                    }
                    Paint::Tiled(of) => {
                        held.ink((&item.shape, Plain::Tiled(of)), &matrix, &self.album)
                    }
                    Paint::Pattern(of) => {
                        let (alpha, ready) = (of.alpha, (&self.drawn, &self.album));
                        let Some(of) = pattern::tiled(of, &matrix, &self.list, ready) else {
                            continue;
                        };
                        pattern = of;
                        let ink = Plain::Pattern(&pattern, alpha);
                        held.ink((&item.shape, ink), &matrix, &self.album)
                    }
                };
                let Some(ink) = ink else {
                    continue;
                };
                let tile = layers.of(group);
                let exact = match item.paint {
                    Paint::Color([r, g, b, a]) => {
                        let [r, g, b, a] =
                            [r, g, b, faint(&item.shape, &matrix, a)].map(|v| f32::from(v) / 255.0);
                        [r * a, g * a, b * a, a]
                    }
                    Paint::Place(_) => [1.0; 4],
                    _ => [0.0; 4],
                };
                let mut painter = Painter {
                    tile,
                    ink,
                    origin,
                    mode: item.mode,
                    exact,
                    has_stages: self.is_swatch,
                };
                let mut masked;
                let sink: &mut dyn Sink = match &region.mask {
                    None => &mut painter,
                    Some(mask) => {
                        let sink = &mut painter;
                        masked = Masked { mask, sink };
                        &mut masked
                    }
                };
                match item.paint {
                    // A glyph is a mask by itself, before it is cut.
                    Paint::Text(color) => {
                        let sink = &mut Toned::new(color, sink);
                        draw_shape(&item.shape, &matrix, region.area, false, sink);
                    }
                    _ => {
                        let sums = region.mask.is_some();
                        draw_shape(&item.shape, &matrix, region.area, sums, sink);
                    }
                }
            }
        }
        layers.close(0);
    }

    /// What was made for an item, if it was, for one thread at a time.
    fn again<T>(&self, item: [usize; 2], with: impl FnOnce(&mut Option<Again>) -> T) -> T {
        let mut made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        let own = made.entry(item).or_default().clone();
        drop(made);
        let mut own = own.lock().unwrap_or_else(PoisonError::into_inner);
        with(&mut own)
    }

    fn shadow(
        &self,
        item: [usize; 2],
        of: &Shadow,
        matrix: &Matrix,
        seen: Area,
    ) -> Arc<shadow::Made> {
        let place = [matrix.a, matrix.b, matrix.c, matrix.d, matrix.e, matrix.f];
        self.again(item, |own| {
            if let Some(Again::Shadow(known, made)) = own
                && *known == place
            {
                return made.clone();
            }
            let made = Arc::new(of.made(matrix, seen));
            *own = Some(Again::Shadow(place, made.clone()));
            made
        })
    }

    /// The pixels of one of a picture that is repeated.
    fn repeated(
        &self,
        item: [usize; 2],
        of: &Repeated,
        size: [i32; 2],
        by: [f32; 2],
    ) -> Arc<Pixels> {
        self.again(item, |own| {
            if let Some(Again::Pixels(known, pixels)) = own
                && *known == size
            {
                return pixels.clone();
            }
            let shift = Matrix::shift(-of.tile.left, -of.tile.top);
            let matrix = Matrix::scale(by[0], by[1]).after(&shift);
            let mut tile = Tile::new(Area {
                left: 0,
                top: 0,
                right: size[0],
                bottom: size[1],
            });
            let shape = Shape::Rect(of.tile);
            draw_alone((&shape, of.motif.plain()), &matrix, &self.album, &mut tile);
            let pixels = Arc::new(Pixels::multiplied(size, tile.take()));
            *own = Some(Again::Pixels(size, pixels.clone()));
            pixels
        })
    }

    /// What a clip and those above it leave of an area.
    fn region(&self, node: Node, area: Area, origin: [i32; 2]) -> Arc<Region> {
        let regions = || self.regions.lock().unwrap_or_else(PoisonError::into_inner);
        let mut chain = Vec::new();
        let mut at = node;
        let mut region = loop {
            let Some(number) = at else {
                break Arc::new(Region { area, mask: None });
            };
            let known = regions().get(&(origin, number)).cloned();
            if let Some(known) = known.as_deref().and_then(OnceLock::get) {
                break known.clone();
            }
            chain.push(number);
            at = self.list.clips[number as usize].parent;
        };
        let shift = Matrix::shift(-origin[0] as f32, -origin[1] as f32);
        for number in chain.into_iter().rev() {
            let own = regions().entry((origin, number)).or_default().clone();
            let made = own.get_or_init(|| {
                let clip = &self.list.clips[number as usize];
                let mut cut = Region::clone(&region);
                cut.cut(&clip.shape, &shift.after(&self.list.matrix(clip.transform)));
                Arc::new(cut)
            });
            region = made.clone();
        }
        region
    }
}

impl List {
    /// A group and those around it.
    fn chain(&self, group: Node) -> impl Iterator<Item = u32> + '_ {
        std::iter::successors(group, |at| self.groups[*at as usize].parent)
    }

    /// The first run of each group, or of one in it.
    fn first_runs(&self) -> Vec<Option<usize>> {
        let mut first = vec![None; self.groups.len()];
        for (number, run) in self.runs.iter().enumerate() {
            let mut group = run.place.group;
            while let Some(at) = group.filter(|at| first[*at as usize].is_none()) {
                first[at as usize] = Some(number);
                group = self.groups[at as usize].parent;
            }
        }
        first
    }

    /// The rectangle around what each group shows, by those around its runs. None where it is not known, or changes what is beside it. A
    /// group in it that is a mask only takes from it.
    fn extents(
        &self,
        bounds: &[Option<Rect>],
        filters: &[Option<filter::Made>],
        backdrops: &[Option<Behind>],
    ) -> Vec<Option<Rect>> {
        let with = |one: Option<Rect>, other: Option<Rect>| Some(one?.with(other?));
        let mut all = vec![Some(Rect::NOTHING); self.groups.len()];
        for (run, bounds) in self.runs.iter().zip(bounds) {
            if let Some(group) = run.place.group {
                all[group as usize] = with(all[group as usize], *bounds);
            }
        }
        // Each is behind the one around it.
        for (at, group) in self.groups.iter().enumerate().rev() {
            if group.mode.reaches_outside() {
                all[at] = None;
                continue;
            }
            if let Some(Some(behind)) = backdrops.get(at) {
                all[at] = with(all[at], Some(behind.bounds.into()));
            }
            if let Some(Some(filter)) = filters.get(at) {
                all[at] = all[at].and_then(|own| filter.shows(own));
            }
            if let Some(parent) = group.parent {
                all[parent as usize] = with(all[parent as usize], all[at]);
            }
        }
        for own in all.iter_mut().flatten() {
            if own.left > own.right || own.top > own.bottom {
                *own = Rect::default();
            }
        }
        all
    }

    /// Whether what a group is laid on changes where nothing of the group is.
    fn reaches_outside(&self, group: Node) -> bool {
        self.chain(group)
            .any(|at| self.groups[at as usize].mode.reaches_outside())
    }

    /// What a group as a whole is cut to.
    fn clip_of(&self, group: Node) -> Node {
        let group = &self.groups[group? as usize];
        group.clip.filter(|_| group.filters.is_none())
    }

    /// What a transform and those above it make of the coordinates in it.
    pub fn matrix(&self, mut node: Node) -> Matrix {
        let mut chain = Vec::new();
        while let Some(at) = node {
            let of = &self.transforms[at as usize];
            debug_assert!(of.parent.is_none_or(|parent| parent < at), "a parent first");
            chain.push(&of.matrix);
            node = of.parent;
        }
        let all = chain.iter().rev();
        all.fold(Matrix::IDENTITY, |all, matrix| all.after(matrix))
    }
}

/// More than Skia moves an edge, and than the numbers of a page of a million pixels lose.
const ROUND: f32 = 2.0;

/// The pixels that something within a rectangle may show in, for which its edges are rounded.
fn near_to(bounds: Rect) -> Area {
    let of = Rect::new(
        bounds.left - ROUND,
        bounds.top - ROUND,
        bounds.right + ROUND,
        bounds.bottom + ROUND,
    );
    of.outside()
}

/// Whether anything within a rectangle may show in an area.
fn is_near(bounds: Rect, area: Area) -> bool {
    bounds.right >= area.left as f32 - ROUND
        && bounds.bottom >= area.top as f32 - ROUND
        && bounds.left <= area.right as f32 + ROUND
        && bounds.top <= area.bottom as f32 + ROUND
}

/// The groups that are being drawn, each on a tile of its own.
struct Layers<'l, 't> {
    groups: &'l [Group],
    extents: &'l [Option<Rect>],
    filters: &'l [Option<filter::Made>],
    backdrops: &'l [Option<Behind>],
    /// A backdrop is white, whatever is below it.
    is_cover: bool,
    open: Vec<(u32, Tile)>,
    tile: &'t mut Tile,
    /// What a clip leaves of the picture.
    region: &'l dyn Fn(Node) -> Arc<Region>,
    origin: [i32; 2],
}

impl Behind {
    /// Puts what a group begins as on its layer.
    fn lay(&self, shape: &Shape, below: Option<&Tile>, layer: &mut Tile, origin: [i32; 2]) {
        let area = layer.area.meet(self.bounds);
        if area.is_empty() {
            return;
        }
        let mut picture = match below {
            Some(below) => self.made.behind(below, area, self.bounds),
            None => {
                let mut white = Tile::new(area);
                white.pixels.fill([255; 4]);
                white
            }
        };
        let [x, y] = origin;
        let matrix = Matrix::shift(-x as f32, -y as f32).after(&self.matrix);
        let draw = |shape: &Shape, from: &Tile, to: &mut Tile| {
            let mut painter = Painter {
                tile: to,
                ink: Ink::Layer(from, 255),
                origin,
                mode: Mode::SrcOver,
                exact: [0.0; 4],
                has_stages: false,
            };
            draw_shape(shape, &matrix, area.shifted(-x, -y), false, &mut painter);
        };
        // As in Chrome 159 a pixel at a slanted edge has nothing of it where its middle is outside.
        if let Some(whole) = shape.bounds().filter(|_| !matrix.keeps_rects()) {
            let mut within = Tile::new(area);
            draw(&Shape::Whole(whole), &picture, &mut within);
            picture = within;
        }
        draw(shape, &picture, layer);
    }
}

impl Layers<'_, '_> {
    /// The tile that the items of a group are drawn on. The groups that it is not in are done.
    fn of(&mut self, group: Node) -> &mut Tile {
        let chain = std::iter::successors(group, |at| self.groups[*at as usize].parent);
        let mut chain: Vec<u32> = chain.collect();
        chain.reverse();
        let same = self.open.iter().zip(&chain);
        let same = same.take_while(|((open, _), of)| open == *of).count();
        self.close(same);
        for of in &chain[same..] {
            let below = self.open.last().map_or(&*self.tile, |(_, tile)| tile);
            let filter = self.filters.get(*of as usize).and_then(Option::as_ref);
            let own = self.shown(*of, below.area);
            let mut layer = match (filter, self.groups[*of as usize].begins_below) {
                (Some(filter), _) => Tile::new(filter.needs(own)),
                (None, true) if own == below.area => below.clone(),
                (None, true) => below.piece(own),
                (None, false) => Tile::new(own),
            };
            let behind = self.backdrops.get(*of as usize).and_then(Option::as_ref);
            if let (Some(behind), Some(own)) = (behind, &self.groups[*of as usize].backdrop) {
                let below = (!self.is_cover).then_some(below);
                behind.lay(&own.shape, below, &mut layer, self.origin);
            }
            self.open.push((*of, layer));
        }
        match self.open.last_mut() {
            Some((_, tile)) => tile,
            None => self.tile,
        }
    }

    /// The part of an area that has all of what a group shows there.
    fn shown(&self, group: u32, area: Area) -> Area {
        let own = self.extents[group as usize].map(|own| near_to(own).meet(area));
        own.unwrap_or(area)
    }

    /// Lays the groups on what is below them until this many are left.
    fn close(&mut self, left: usize) {
        while self.open.len() > left {
            let (of, mut layer) = self.open.pop().expect("there are more than those");
            let around = self.open.last().map_or(&*self.tile, |(_, tile)| tile).area;
            let own = self.shown(of, around);
            let below = match self.open.last_mut() {
                Some((_, tile)) => tile,
                None => &mut *self.tile,
            };
            let group = &self.groups[of as usize];
            let is_plain = group.mode == Mode::SrcOver && group.clip.is_none();
            let region = (self.region)(group.clip);
            if let Some(Some(filter)) = self.filters.get(of as usize) {
                if group.mode == Mode::SrcOver && group.opacity >= 1.0 && region.mask.is_none() {
                    let [x, y] = self.origin;
                    filter.lay(layer, own, below, region.area.shifted(x, y));
                    continue;
                }
                layer = filter.part(layer, own);
            }
            if group.is_light {
                layer
                    .pixels
                    .iter_mut()
                    .for_each(|pixel| *pixel = light(*pixel));
            }
            if is_plain {
                layer.lay_on(below, group.opacity);
                continue;
            }
            let alpha = (group.opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let mut painter = Painter {
                tile: below,
                ink: Ink::Layer(&layer, alpha),
                origin: self.origin,
                mode: group.mode,
                exact: [0.0; 4],
                has_stages: false,
            };
            let [x, y] = self.origin;
            let area = region.area.meet(layer.area.shifted(-x, -y));
            match &region.mask {
                None => painter.block(area, 255),
                Some(mask) => {
                    let sink = &mut painter;
                    Masked { mask, sink }.block(area, 255);
                }
            }
        }
    }
}

/// SkRasterPipeline_opts.h's bt709_luminance_or_luma_to_alpha.
fn light([r, g, b, _]: Pixel) -> Pixel {
    let [r, g, b] = [r, g, b].map(f32::from);
    [0, 0, 0, (r * 0.2126 + g * 0.7152 + b * 0.0722 + 0.5) as u8]
}

/// A colour in bytes, with a part of its alpha.
fn bytes([r, g, b, a]: Color, alpha: f32) -> [u8; 4] {
    [r, g, b, a * alpha].map(|v| (v * 255.0 + 0.5) as u8)
}

/// Whether a line around a rectangle is the area between two others.
fn is_framed(of: &Rect, pen: &Pen, matrix: &Matrix) -> bool {
    matrix.keeps_rects() && !of.is_empty() && pen.has_corners()
}

/// The squares of a picture that a tile has a part in, each with the origin of its coordinates. A small picture is one by itself.
fn squares(area: Area, tile: Area) -> Vec<(Area, [i32; 2])> {
    if area.width() <= SQUARE && area.height() <= SQUARE {
        return vec![(area, [area.left, area.top])];
    }
    let seen = area.meet(tile);
    if seen.is_empty() {
        return Vec::new();
    }
    let of = |v: i32| v.div_euclid(SQUARE);
    let all = (of(seen.top)..=of(seen.bottom - 1))
        .flat_map(|y| (of(seen.left)..=of(seen.right - 1)).map(move |x| (x * SQUARE, y * SQUARE)));
    let square = |(left, top)| Area {
        left,
        top,
        right: left + SQUARE,
        bottom: top + SQUARE,
    };
    all.map(|at| (area.meet(square(at)), [at.0, at.1]))
        .collect()
}

/// What the ink of an item refers to while it is drawn.
#[derive(Default)]
struct Held<'p> {
    shades: Option<Shades>,
    image: Option<image::Made>,
    tiled: Option<tiled::Made<'p>>,
}

/// An alpha as a shape has it: a line thinner than a pixel is drawn as one of a pixel that is fainter.
fn faint(shape: &Shape, matrix: &Matrix, alpha: u8) -> u8 {
    let cover = match shape {
        Shape::Frame(of, pen) if is_framed(of, pen, matrix) => None,
        Shape::Line(_, pen) | Shape::Frame(_, pen) => hair::cover(pen, matrix),
        _ => None,
    };
    let by = (cover.unwrap_or(1.0) * 256.0) as u32;
    ((u32::from(alpha) * by) >> 8) as u8
}

impl<'p> Held<'p> {
    /// The ink of a shape. None where nothing of it shows.
    fn ink(
        &mut self,
        (shape, paint): (&Shape, Plain<'p>),
        matrix: &Matrix,
        album: &Album,
    ) -> Option<Ink<'_>> {
        let faint = |alpha: u8| faint(shape, matrix, alpha);
        Some(match paint {
            Plain::Color([r, g, b, a]) => Ink::Flat(premultiplied([r, g, b, faint(a)])),
            Plain::Text(color) => Ink::Glyph(premultiplied(color)),
            Plain::Gradient(gradient, alpha) => {
                let alpha = match faint(255) {
                    255 => alpha,
                    _ => f32::from(faint((alpha * 255.0 + 0.5) as u8)) / 255.0,
                };
                match gradient.made(matrix) {
                    Made::Shades(shades) => Ink::Shades(self.shades.insert(shades), alpha),
                    Made::Flat(color) => Ink::Flat(premultiplied(bytes(color, alpha))),
                    Made::Nothing => return None,
                }
            }
            Plain::Image(of) => {
                let (Shape::Rect(to) | Shape::Whole(to)) = *shape else {
                    unreachable!("a picture is stretched over a rectangle");
                };
                let made = image::Made::new(album, of, to, matrix)?;
                Ink::Image(self.image.insert(made))
            }
            Plain::Tiled(of) => Ink::Tiled(self.tiled.insert(of.made(matrix)?)),
            Plain::Pattern(of, alpha) => Ink::Pattern(self.tiled.insert(of.made(matrix)?), alpha),
        })
    }
}

/// Draws one shape by itself on all of a tile: the picture that is repeated, or what is blurred.
pub(crate) fn draw_alone(
    (shape, paint): (&Shape, Plain<'_>),
    matrix: &Matrix,
    album: &Album,
    tile: &mut Tile,
) {
    for (area, origin) in squares(tile.area, tile.area) {
        let [x, y] = origin;
        let matrix = Matrix::shift(-x as f32, -y as f32).after(matrix);
        let mut held = Held::default();
        let Some(ink) = held.ink((shape, paint), &matrix, album) else {
            return;
        };
        let mut painter = Painter {
            tile,
            ink,
            origin,
            mode: Mode::SrcOver,
            exact: [0.0; 4],
            has_stages: false,
        };
        draw_shape(shape, &matrix, area.shifted(-x, -y), false, &mut painter);
    }
}

pub(crate) fn draw_shape(
    shape: &Shape,
    matrix: &Matrix,
    area: Area,
    sums: bool,
    sink: &mut dyn Sink,
) {
    match shape {
        Shape::Whole(of) => {
            middle::fill(of.corners(matrix), area, sink);
        }
        Shape::Sharp(path, rule) => {
            middle::fill_path(&path.mapped(matrix), *rule, area, sink);
        }
        Shape::Rect(of) if matrix.keeps_rects() => {
            rect::fill(matrix.map_rect(*of).meet(area.into()), sink);
        }
        Shape::Frame(of, pen) if is_framed(of, pen, matrix) => {
            let of_pen =
                matrix.map(Point::new(pen.width, pen.width)) - matrix.map(Point::default());
            rect::frame(matrix.map_rect(*of), of_pen, area, sink);
        }
        Shape::Line(path, pen) if hair::cover(pen, matrix).is_some() => {
            hair::draw(&path.mapped(matrix), pen.cap, area, sink);
        }
        Shape::Frame(of, pen) if hair::cover(pen, matrix).is_some() => {
            hair::draw(&Path::rect(*of).mapped(matrix), pen.cap, area, sink);
        }
        Shape::Rect(_) | Shape::Path(..) | Shape::Line(..) | Shape::Frame(..) => {
            let (path, rule) = shape.on_screen(matrix);
            fill(&path, rule, area, sums, sink);
        }
    }
}
