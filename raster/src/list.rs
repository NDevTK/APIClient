//! Display lists: what is drawn, in its order, each item with its place in the trees of transforms and of clips.

use crate::clip::{Masked, Region};
use crate::fill::fill;
use crate::gradient::{Color, Gradient, Made};
use crate::image::{self, Album, Stretched};
use crate::matrix::Matrix;
use crate::path::{Area, Path, Rect, Rule};
use crate::rect;
use crate::rows::Sink;
use crate::text::Toned;
use crate::tile::{Ink, Painter, Tile, premultiplied};
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::{Arc, Mutex, PoisonError};

/// A place in a tree. A node names its parent, which stands before it.
pub type Node = Option<u32>;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct List {
    pub transforms: Vec<Transform>,
    pub clips: Vec<Clip>,
    pub groups: Vec<Group>,
    pub items: Vec<Item>,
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
#[derive(Clone, PartialEq, Debug)]
pub struct Group {
    pub parent: Node,
    pub opacity: f32,
    /// Whether its picture begins as what is below them and not as nothing, which rounds otherwise: SkCanvas's
    /// kInitWithPrevious_SaveLayerFlag.
    pub begins_below: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Shape {
    Rect(Rect),
    Path(Path, Rule),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    pub transform: Node,
    pub clip: Node,
    pub group: Node,
    pub shape: Shape,
    pub paint: Paint,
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
}

/// The picture is drawn in squares of this size, so that every coordinate in one has the bits that Skia's numbers have.
const SQUARE: i32 = 1 << 14;

/// A list with the area that it is drawn on. Any number of threads may draw tiles of it. What a pixel becomes depends on the area
/// of the picture, and not on that of a tile.
pub struct Picture<L> {
    list: L,
    area: Area,
    album: Arc<Album>,
    /// What each clip leaves of a square, by the square's origin.
    regions: Mutex<Regions>,
    /// The rectangle around each item, or none where all of the picture may be in it.
    bounds: Vec<Option<Rect>>,
}

type Regions = HashMap<([i32; 2], u32), Arc<Region>>;

impl<L: Deref<Target = List>> Picture<L> {
    /// One that names no picture.
    pub fn new(list: L, area: Area) -> Picture<L> {
        Picture::with_images(list, area, Arc::new(Album::empty()))
    }

    pub fn with_images(list: L, area: Area, album: Arc<Album>) -> Picture<L> {
        let bounds = |item: &Item| {
            let bounds = match &item.shape {
                Shape::Rect(of) => Some(*of),
                Shape::Path(path, _) => path.bounds(),
            };
            let matrix = list.matrix(item.transform);
            Path::rect(bounds?).mapped(&matrix).bounds()
        };
        Picture {
            bounds: list.items.iter().map(bounds).collect(),
            list,
            area,
            album,
            regions: Mutex::default(),
        }
    }

    pub fn draw(&self, tile: &mut Tile) {
        if self.area.width() <= SQUARE && self.area.height() <= SQUARE {
            return self.draw_square(self.area, [self.area.left, self.area.top], tile);
        }
        let seen = self.area.meet(tile.area);
        let of = |v: i32| v.div_euclid(SQUARE);
        if seen.is_empty() {
            return;
        }
        for y in of(seen.top)..=of(seen.bottom - 1) {
            for x in of(seen.left)..=of(seen.right - 1) {
                let (left, top) = (x * SQUARE, y * SQUARE);
                let square = Area {
                    left,
                    top,
                    right: left + SQUARE,
                    bottom: top + SQUARE,
                };
                self.draw_square(self.area.meet(square), [left, top], tile);
            }
        }
    }

    /// Draws a part of the picture with the origin of its coordinates here.
    fn draw_square(&self, area: Area, origin: [i32; 2], tile: &mut Tile) {
        let [x, y] = origin;
        let seen = tile.area.shifted(-x, -y);
        let shift = Matrix::shift(-x as f32, -y as f32);
        let tile_area = tile.area;
        let mut layers = Layers {
            groups: &self.list.groups,
            open: Vec::new(),
            tile,
        };
        for (item, bounds) in self.list.items.iter().zip(&self.bounds) {
            if bounds.is_some_and(|bounds| !is_near(bounds, tile_area)) {
                continue;
            }
            let region = self.region(item.clip, area.shifted(-x, -y), origin);
            if region.area.meet(seen).is_empty() {
                continue;
            }
            let matrix = shift.after(&self.list.matrix(item.transform));
            let (made, shown);
            let ink = match &item.paint {
                Paint::Color(color) => Ink::Flat(premultiplied(*color)),
                Paint::Text(color) => Ink::Glyph(premultiplied(*color)),
                Paint::Gradient(gradient, alpha) => {
                    made = gradient.made(&matrix);
                    match &made {
                        Made::Shades(shades) => Ink::Shades(shades, *alpha),
                        Made::Flat(color) => Ink::Flat(premultiplied(bytes(*color, *alpha))),
                        Made::Nothing => continue,
                    }
                }
                Paint::Image(of) => {
                    let Shape::Rect(to) = item.shape else {
                        unreachable!("a picture is stretched over a rectangle");
                    };
                    let Some(drawn) = image::Made::new(&self.album, of, to, &matrix) else {
                        continue;
                    };
                    shown = drawn;
                    Ink::Image(&shown)
                }
            };
            let tile = layers.of(item.group);
            let mut painter = Painter { tile, ink, origin };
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
        layers.close(0);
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
            if let Some(known) = regions().get(&(origin, number)) {
                break known.clone();
            }
            chain.push(number);
            at = self.list.clips[number as usize].parent;
        };
        let shift = Matrix::shift(-origin[0] as f32, -origin[1] as f32);
        for number in chain.into_iter().rev() {
            let clip = &self.list.clips[number as usize];
            let mut cut = Region::clone(&region);
            cut.cut(&clip.shape, &shift.after(&self.list.matrix(clip.transform)));
            region = Arc::new(cut);
            regions().insert((origin, number), region.clone());
        }
        region
    }
}

impl List {
    /// What a transform and those above it make of the coordinates in it.
    fn matrix(&self, mut node: Node) -> Matrix {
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

/// Whether anything within a rectangle may show in an area, for which its edges are rounded.
fn is_near(bounds: Rect, area: Area) -> bool {
    /// More than Skia moves an edge, and than the numbers of a page of a million pixels lose.
    const ROUND: f32 = 2.0;
    bounds.right >= area.left as f32 - ROUND
        && bounds.bottom >= area.top as f32 - ROUND
        && bounds.left <= area.right as f32 + ROUND
        && bounds.top <= area.bottom as f32 + ROUND
}

/// The groups that are being drawn, each on a tile of its own.
struct Layers<'l, 't> {
    groups: &'l [Group],
    open: Vec<(u32, Tile)>,
    tile: &'t mut Tile,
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
            let layer = match self.groups[*of as usize].begins_below {
                true => below.clone(),
                false => Tile::new(below.area),
            };
            self.open.push((*of, layer));
        }
        match self.open.last_mut() {
            Some((_, tile)) => tile,
            None => self.tile,
        }
    }

    /// Lays the groups on what is below them until this many are left.
    fn close(&mut self, left: usize) {
        while self.open.len() > left {
            let (of, layer) = self.open.pop().expect("there are more than those");
            let below = match self.open.last_mut() {
                Some((_, tile)) => tile,
                None => &mut *self.tile,
            };
            layer.lay_on(below, self.groups[of as usize].opacity);
        }
    }
}

/// A colour in bytes, with a part of its alpha.
fn bytes([r, g, b, a]: Color, alpha: f32) -> [u8; 4] {
    [r, g, b, a * alpha].map(|v| (v * 255.0 + 0.5) as u8)
}

fn draw_shape(shape: &Shape, matrix: &Matrix, area: Area, sums: bool, sink: &mut dyn Sink) {
    match shape {
        Shape::Rect(of) if matrix.keeps_rects() => {
            rect::fill(matrix.map_rect(*of).meet(area.into()), sink);
        }
        Shape::Rect(of) => {
            fill(
                &Path::rect(*of).mapped(matrix),
                Rule::NonZero,
                area,
                sums,
                sink,
            );
        }
        Shape::Path(path, rule) => fill(&path.mapped(matrix), *rule, area, sums, sink),
    }
}
