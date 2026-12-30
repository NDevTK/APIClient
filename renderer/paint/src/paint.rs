//! A page's boxes to a picture's items, in the order that order.rs gives.
//!
//! Residual. Not covered: what `Painted::gaps` names, each of which is left out of the picture; and scrolling, so a page stands at its
//! beginning. The next diffs build: shadows and pictures behind a box. Absence shows as: a gap beside the picture, and an area that is
//! empty.

use crate::background::{self, Attached, Ground, Kind, Layer, has_mask};
use crate::bars::{self, OwnBars, Seen};
use crate::border;
use crate::columns;
use crate::control;
use crate::corners::Rounded;
use crate::decoration;
use crate::filter;
use crate::glyphs::{self, Glyphs};
use crate::image;
use crate::marks;
use crate::outline::Tracing;
use crate::parts::{self, Closes, Key, Parts, Recording};
use crate::planes::{self, Standing, Stood, Turned};
use crate::reach::Reach;
use crate::scrolls::{Area, Scrolls};
use crate::selected::{Chosen, Compared, InLines, Marks, Place, Selected};
use crate::shadow;
use crate::style::{Color, color, has, inks, unpainted, word};
use crate::svg::{self, Aside, Canvas};
use crate::swatches::Swatches;
use crate::table;
use crate::through::Through;
use raster::filter::{Backdrop, Filter, Filters};
use raster::image::{Pixels, Source};
use raster::list::{self, Elsewhere, Item, List, Moves, Paint, Shape};
use raster::matrix::Matrix;
use raster::mode::Mode;
use raster::path::Rect;
use renderer_base::Work;
use renderer_css::style::Style;
use renderer_css::transform::{self, Flat};
use renderer_dom::{Node, QName, Tree as _};
use renderer_faces::FaceTable;
use renderer_heap::Ref;
use renderer_layout::ellipsis;
use renderer_layout::fields::{Drawn, Look};
use renderer_layout::fragment;
use renderer_layout::fragment::{Fragment, Line, Piece, Point, Shows};
use renderer_layout::lines::{Faces, Units};
use renderer_layout::lists;
use renderer_layout::order::{
    Along, Clip, ClipTo, Eye, Found, Lines, Order, PieceOf, Ringed, Space, Span, Unit,
};
use renderer_layout::place::Laid;
use renderer_layout::shape::{self, Cut, Edges};
use renderer_layout::stacking::{self, is, is_visible, opacity};
use renderer_layout::stops;
use renderer_layout::style::{
    BOTTOM, ClipBox, ClipEdge, LEFT, Overflow, Part, RIGHT, TOP, TextStyle,
};
use renderer_layout::tree::{Content, Inline, Item as OfText, Natural, Pictured, Shown, ShownId};
use renderer_layout::unit::LayoutUnit;
use renderer_svg::figure::shape_of;
use renderer_svg::tree::Tree;
use renderer_svg::uses::Uses;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;
use std::task::Poll;

/// The space and the clip that an item is painted in.
pub(crate) type In = (Space, Option<u32>);

/// What says the number and the size of an image by its address.
pub type Images<'a> = &'a dyn Fn(&str, bool) -> Option<Natural>;

/// What says the number and the size in pixels of a glyph's picture, if it is one.
pub type Pictures<'a> = &'a dyn Fn(&fonts::Picture) -> Option<(u32, [u32; 2])>;

/// A page that is laid out.
#[derive(Clone, Copy)]
pub struct Page<'a> {
    pub laid: Laid<'a>,
    /// The `body`, whose background is the page's where the root has none.
    pub body: Option<Ref<Node>>,
    /// The area that the page's background fills.
    pub canvas: Rect,
    /// What of it is selected, and where the caret is, if there is any of that.
    pub selected: Option<&'a Arc<Selected>>,
    /// Whether the caret is seen just now, which blinks.
    pub is_lit: bool,
    /// The number and the size of an image that a style names, once it is there.
    pub image: Images<'a>,
    /// How many of these came: another number, other answers.
    pub pictured: u32,
    pub pictures: Pictures<'a>,
    /// What an element is drawn as, or this part of it, if it is a control.
    pub look: &'a dyn Fn(Ref<Node>, Option<Drawn>) -> Option<Look>,
    pub canvases: &'a Canvases,
    /// Of a document in a frame whether the element that shows it is of the dark scheme.
    pub around: Option<bool>,
    /// What animations change of an element, where that is no more than this says.
    pub moves: &'a dyn Fn(Ref<Node>) -> Option<Changing>,
}

/// Whether animations change the map of an element, and how much of it is seen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Changing {
    pub is_mapped: bool,
    pub is_faded: bool,
}

/// How far from the window what is painted may be, in pixels: Blink's "kPixelDistanceToExpand". A window that goes on by half of it needs
/// another picture.
pub const NEAR: f64 = 4000.0;

/// The pixels of each canvas element, none for one on which nothing was drawn.
pub type Canvases = HashMap<Ref<Node>, Option<Arc<Pixels>>>;

#[derive(Default, Debug)]
pub struct Painted {
    pub list: List,
    /// What was left out or drawn as something else, since it is not built.
    pub gaps: BTreeSet<&'static str>,
    /// The boxes that can be scrolled, each behind the one that it is in.
    pub areas: Vec<Area>,
    /// The boxes that show another document, in the order that they are painted.
    pub holes: Vec<Hole>,
    /// The boxes that `Page::moves` says something of, by which the list is the next one without another painting.
    pub moving: Vec<Moving>,
    /// The group of the caret, whose opacity is one while that is seen and nothing else.
    pub caret: Option<u32>,
    /// Where the next text goes that the person writes, in the space of this transform.
    pub writes: Option<(Rect, Option<u32>)>,
    /// The transform that all is in which stands still as the page goes by in the window, at whose corner it is.
    pub still: Option<u32>,
    pub scrolls: Scrolls,
    /// Something is not in it since it is so far from the window: see `NEAR`.
    pub is_part: bool,
    /// What is below all of the page, if that is not what is below the window.
    pub ground: Option<Color>,
}

/// A box with the transform that is its own, if one of its animations changes it, and the group that its opacity is of, likewise.
#[derive(Clone, PartialEq, Debug)]
pub struct Moving {
    pub of: Ref<Node>,
    transform: Option<u32>,
    group: Option<u32>,
    /// Its corner in the space around it, and its size.
    at: [f64; 2],
    size: [f64; 2],
    /// Whether its transform only moved it, by which its corner is at no whole pixel.
    is_shift: bool,
}

impl Moving {
    /// Its own transform and its group.
    pub fn nodes(&self) -> [list::Node; 2] {
        [self.transform, self.group]
    }

    /// Has the list with this style of its own. Whether it stays the same list but for that.
    pub fn follows(&self, style: &Style, to: &mut Moves) -> bool {
        if let Some(at) = self.transform {
            let map = transform::of(style, self.size).map_or(Flat::IDENTITY, |map| map.flat());
            let [x, y, shift] = map.at(self.at).0.map(|column| column.map(|v| v as f32));
            if map.is_shift() != self.is_shift || [x[2], y[2], shift[2]] != [0.0, 0.0, 1.0] {
                return false;
            }
            let matrix = Matrix {
                a: x[0],
                b: x[1],
                c: y[0],
                d: y[1],
                e: shift[0],
                f: shift[1],
            };
            to.matrices.push((at, matrix));
        }
        if let Some(group) = self.group {
            to.opacities.push((group, opacity(style) as f32));
        }
        true
    }
}

/// The box of an element that shows another document, as wide and as high as the window of that.
#[derive(Clone, Debug)]
pub struct Hole {
    pub of: Ref<Node>,
    /// How many runs of the list are painted before it.
    before: usize,
    place: In,
    /// Its content box.
    pub area: Rect,
}

impl Hole {
    pub(crate) fn before(&self) -> usize {
        self.before
    }

    pub(crate) fn place(&self) -> list::Place {
        place_of(self.place)
    }

    /// It is painted behind so many runs, in another place.
    pub(crate) fn stands(&mut self, before: usize, of: list::Place) {
        let space = Space {
            transform: of.transform,
            group: of.group,
        };
        (self.before, self.place) = (before, (space, of.clip));
    }

    /// The transform that its box is in.
    pub fn space(&self) -> list::Node {
        self.place.0.transform
    }

    /// The window's size, in whole pixels.
    pub fn size(&self) -> [u32; 2] {
        let Rect {
            left,
            top,
            right,
            bottom,
        } = self.area;
        [right - left, bottom - top].map(|side| side.max(0.0) as u32)
    }
}

/// What is laid into a hole.
pub enum Filled {
    /// What a document shows, and what its window shows of that: the port is from the corner of the hole.
    Here(Box<Painted>, Seen, Option<Box<OwnBars>>),
    /// The picture of another renderer, which this number names: see `Paint::Place`.
    Elsewhere(u32),
}

impl Painted {
    /// What is in planes in space stands so.
    fn stands(&mut self, stood: &Stood) {
        let is_in = |of: list::Node| of.is_some_and(|of| stood.is_deep[of as usize]);
        self.moving.retain(|of| {
            let is_made = |group: u32| stood.groups.contains_key(&group);
            !is_in(of.transform) && !of.group.is_some_and(is_made)
        });
        if let Some(caret) = &mut self.caret {
            *caret = stood.groups.get(caret).copied().unwrap_or(*caret);
        }
        self.scrolls.keeps(&stood.scrolls);
        for area in &mut self.areas {
            if stood.scrolls.contains(&area.transform) {
                area.corners = None;
                self.scrolls.is_fixed = true;
            }
        }
    }

    /// Lays what other documents show into the holes that they are of.
    pub fn fill(&mut self, mut filled: Vec<(Hole, Filled)>) {
        filled.sort_by_key(|(hole, _)| hole.before);
        let list = &mut self.list;
        let mut own = std::mem::take(&mut list.runs).into_iter();
        let mut done = 0;
        for (hole, filled) in filled {
            list.runs.extend(own.by_ref().take(hole.before - done));
            done = hole.before;
            let (mut inner, seen, bars) = match filled {
                Filled::Here(inner, seen, bars) => (*inner, seen, bars),
                Filled::Elsewhere(number) => {
                    let (space, clip) = hole.place;
                    let place = list::Place {
                        transform: space.transform,
                        clip,
                        group: space.group,
                    };
                    list.put(
                        place,
                        Item {
                            shape: Shape::Rect(hole.area),
                            paint: Paint::Place(Elsewhere::Window(number)),
                            mode: Mode::SrcOver,
                        },
                    );
                    continue;
                }
            };
            self.gaps.extend(inner.gaps);
            let Hole { place, area, .. } = hole;
            let (space, clip) = place;
            let ([start, size], at) = (seen.port, seen.at);
            let from = [0, 1].map(|axis: usize| (at[axis] + start[axis]).float());
            if let Some(still) = inner.still {
                // It stands still in this window, and not in that of the page.
                inner.list.transforms[still as usize].matrix = Matrix::shift(from[0], from[1]);
            }
            let corner = [area.left, area.top].map(LayoutUnit::of);
            let port = [0, 1].map(|axis: usize| corner[axis] + start[axis]);
            let port = pixels(port, size);
            let matrix = Matrix::shift(area.left - at[0].float(), area.top - at[1].float());
            let place = place_of((space, clip));
            // As `lay` counts them.
            let base = list.transforms.len() as u32;
            let within = |of: Option<u32>| Some(of.map_or(base, |of| base + 1 + of));
            let writes = inner.writes.map(|(at, space)| (at, within(space)));
            self.writes = self.writes.or(writes);
            list.lay(inner.list, place, Shape::Rect(port), matrix);
            for (own, [x, y]) in bars::of_window(&seen, bars.map(|own| *own)) {
                let matrix = Matrix::shift(area.left + x, area.top + y);
                list.lay(own, place, Shape::Rect(area), matrix);
            }
        }
        list.runs.extend(own);
    }
}

pub struct Painter {
    order: Order,
    drawing: Drawing,
}

#[derive(Default)]
pub(crate) struct Drawing {
    pub(crate) painted: Painted,
    pub(crate) reaches: Vec<Reach>,
    /// Whether the page's own background was painted, and whose it was.
    pub(crate) canvas: Option<Option<Ref<Node>>>,
    /// What each group of the list has.
    pub(crate) held: Vec<Held>,
    pub(crate) has_text: bool,
    pub(crate) parts: Parts,
    /// What is selected, and how that differs from what was as each part was painted.
    pub(crate) compared: Compared,
    /// The parts that are being painted, each in the one before. None for one that is not noted.
    pub(crate) recordings: Vec<Option<Recording>>,
    /// The `svg` that is being painted, the box that it met last, and those which wait for one, if there is more of them.
    walk: Option<Box<svg::Walk>>,
    foreign: Option<Unit>,
    pub(crate) waits: Vec<Option<Box<svg::Walk>>>,
    swatches: Swatches,
    /// The outline that is being painted.
    outline: Option<Box<Tracing>>,
    /// The backgrounds that are seen through texts.
    through: Through,
    /// The transforms and the clips that no box has, by which an SVG has more.
    pub(crate) transforms: Vec<Turned>,
    pub(crate) clips: Vec<list::Clip>,
    /// A part that has more than one owner takes no other item.
    sealed: Option<Arc<list::Part>>,
}

/// Those that `will-change` makes a backdrop root by, beside those whose group is drawn as one picture.
const ROOTS: [&str; 9] = [
    "backdrop-filter",
    "clip-path",
    "filter",
    "mask",
    "mask-image",
    "mix-blend-mode",
    "opacity",
    "-webkit-filter",
    "-webkit-mask",
];

/// The number of a transform or a clip in `Drawing` has this bit until the others are counted.
pub(crate) const OWN: u32 = 1 << 31;

/// The numbers of transforms or clips in the list of a page, by which each stands behind the one that it is in. A drawing has some of its own in
/// those of boxes, and boxes stand in drawings.
pub(crate) struct Numbers {
    /// How many are the page's, behind which the others came.
    count: usize,
    /// For each its new number.
    new: Vec<u32>,
    /// Which one comes there.
    order: Vec<usize>,
}

impl Numbers {
    fn new(count: usize, parents: Vec<list::Node>) -> Numbers {
        let mut all = Numbers {
            count,
            new: vec![u32::MAX; parents.len()],
            order: Vec::with_capacity(parents.len()),
        };
        for at in 0..parents.len() {
            let is_open = |at: &usize| all.new[*at] == u32::MAX;
            let up = |at: &usize| parents[*at].map(|of| all.place(of)).filter(is_open);
            let way: Vec<usize> = std::iter::successors(Some(at).filter(is_open), up).collect();
            for at in way.into_iter().rev() {
                all.new[at] = all.order.len() as u32;
                all.order.push(at);
            }
        }
        all
    }

    fn place(&self, of: u32) -> usize {
        match of & OWN {
            0 => of as usize,
            _ => (of & !OWN) as usize + self.count,
        }
    }

    fn of(&self, node: list::Node) -> list::Node {
        node.map(|of| self.new[self.place(of)])
    }

    fn sort<T>(&self, all: &mut Vec<T>) {
        let mut own: Vec<Option<T>> = all.drain(..).map(Some).collect();
        let next = |at: &usize| own[*at].take().expect("each comes once");
        all.extend(self.order.iter().map(next));
    }
}

/// Has these behind the transforms and the clips of a list, and each behind the one that it is in. Which numbers they have then.
pub(crate) fn numbered(
    list: &mut List,
    mut transforms: Vec<list::Transform>,
    mut clips: Vec<list::Clip>,
) -> [Numbers; 2] {
    let count = list.transforms.len();
    list.transforms.append(&mut transforms);
    let parents = list.transforms.iter().map(|of| of.parent);
    let moved = Numbers::new(count, parents.collect());
    moved.sort(&mut list.transforms);
    let count = list.clips.len();
    list.clips.append(&mut clips);
    let cut = Numbers::new(count, list.clips.iter().map(|of| of.parent).collect());
    cut.sort(&mut list.clips);
    for of in &mut list.transforms {
        of.parent = moved.of(of.parent);
    }
    for of in &mut list.clips {
        (of.parent, of.transform) = (cut.of(of.parent), moved.of(of.transform));
    }
    for group in &mut list.groups {
        group.clip = cut.of(group.clip);
        if let Some(filters) = &mut group.filters {
            filters.transform = moved.of(filters.transform);
        }
        if let Some(Backdrop { filters, .. }) = group.backdrop.as_deref_mut() {
            filters.transform = moved.of(filters.transform);
        }
    }
    for list::Run { place, .. } in &mut list.runs {
        (place.transform, place.clip) = (moved.of(place.transform), cut.of(place.clip));
    }
    [moved, cut]
}

impl Canvas for Drawing {
    fn moved(&mut self, within: Space, map: Flat) -> Space {
        let map = renderer_svg::view::matrix(&map);
        self.transforms.push(Turned::flat(within.transform, map));
        let transform = Some((self.transforms.len() as u32 - 1) | OWN);
        Space {
            transform,
            ..within
        }
    }

    fn matrix(&self, within: Space) -> Matrix {
        let is_own = |at: &u32| at & OWN != 0 && !self.swatches.is_root(*at);
        let own = |at: Option<u32>| at.filter(is_own).map(|at| (at & !OWN) as usize);
        let all = std::iter::successors(own(within.transform), |at| {
            own(self.transforms[*at].of.parent)
        });
        all.fold(Matrix::IDENTITY, |inner, at| {
            self.transforms[at].of.matrix.after(&inner)
        })
    }

    fn outer(&self, within: Space) -> Space {
        let mut at = within.transform;
        while let Some(own) = at.filter(|at| at & OWN != 0 && !self.swatches.is_root(*at)) {
            at = self.transforms[(own & !OWN) as usize].of.parent;
        }
        Space {
            transform: at,
            ..within
        }
    }

    fn clipped(&mut self, within: Space, clip: Option<u32>, shape: Shape) -> Option<u32> {
        self.clips.push(list::Clip {
            parent: clip,
            transform: within.transform,
            shape,
        });
        Some((self.clips.len() as u32 - 1) | OWN)
    }

    fn faded(&mut self, within: Space, clip: Option<u32>, opacity: f32) -> Space {
        let within = Drawing::faded(self, within, clip, opacity);
        self.isolate(within.group);
        within
    }

    fn grouped(&mut self, within: Space, mode: Mode, is_light: bool) -> Space {
        Drawing::grouped(self, within, mode, is_light)
    }

    fn filtered(&mut self, (within, clip): In, steps: Vec<Filter>, is_own: bool) -> Space {
        if let Some(group) = within.group.filter(|_| is_own) {
            self.held[group as usize].is_filtered = true;
        }
        let transform = within.transform;
        let space = Drawing::grouped(self, within, Mode::SrcOver, false);
        let group = space.group.expect("just made") as usize;
        let group = &mut self.painted.list.groups[group];
        group.filters = Some(Box::new(Filters { transform, steps }));
        group.clip = clip;
        space
    }

    fn put(&mut self, within: Space, clip: Option<u32>, shape: Shape, paint: Paint) {
        self.put_with((within, clip), shape, paint);
    }

    fn foreign(&mut self, unit: Unit) {
        debug_assert!(self.foreign.is_none(), "each is painted as it is met");
        self.part_is_not_kept();
        self.foreign = Some(unit);
    }

    fn swatch(&mut self, of: Aside) -> u32 {
        self.part_is_not_kept();
        self.swatches.number(of)
    }

    fn next_swatch(&mut self) -> Option<(Aside, Space)> {
        let next = self.swatches.next()?;
        let space = self.moved(Space::default(), next.map);
        let space = Drawing::grouped(self, space, Mode::SrcOver, false);
        let (group, transform) = (space.group, space.transform);
        self.swatches
            .begin(group.expect("just made"), transform.expect("just made"));
        Some((next, space))
    }

    fn gap(&mut self, what: &'static str) {
        self.painted.gaps.insert(what);
    }
}

/// What draws with the page's faces.
struct Hand<'a> {
    page: Page<'a>,
    drawing: &'a mut Drawing,
    faces: &'a mut FaceTable,
}

/// What a group has, and where it began.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Held {
    pub(crate) place: In,
    pub(crate) has: Has,
    /// Nothing is known by which it would be drawn otherwise than what is around it.
    pub(crate) is_open: bool,
    /// Its element has a filter, whose group is in it.
    pub(crate) is_filtered: bool,
    /// Its opacity changes without another painting: by an animation, or as the caret blinks.
    pub(crate) is_faded: bool,
    /// filter-effects-2 §3.2 Backdrop Root Triggers: nothing in it is laid on what is below by a filter of that.
    pub(crate) is_root: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Has {
    Nothing,
    /// The one of this run and this number in it.
    Item(usize, usize),
    More,
}

/// LayoutUnit::Round: the whole pixel nearest to a place.
fn snapped(v: LayoutUnit) -> f32 {
    (v + LayoutUnit::whole(1).half()).floor().float()
}

fn place_of((space, clip): In) -> list::Place {
    list::Place {
        transform: space.transform,
        clip,
        group: space.group,
    }
}

fn faded(alpha: u8, by: f32) -> u8 {
    (f32::from(alpha) * by).round() as u8
}

/// ToPixelSnappedRect: the whole pixels of a box, whose edges are rounded each.
pub fn pixels(at: Point, size: Point) -> Rect {
    let end = [at[0] + size[0], at[1] + size[1]].map(snapped);
    let at = at.map(snapped);
    Rect::new(at[0], at[1], end[0], end[1])
}

/// ToEnclosingRect: the whole pixels that a box reaches into.
fn enclosing(at: Point, size: Point) -> Rect {
    let [right, bottom] = [at[0] + size[0], at[1] + size[1]].map(|v| v.float().ceil());
    let [left, top] = at.map(|v| v.float().floor());
    Rect::new(left, top, right, bottom)
}

/// `Canvas` in the dark scheme.
const DARK: Color = [0x12, 0x12, 0x12, 255];

/// As good as without an end, in pixels.
const FAR: f32 = 1e6;

/// css-break-3 §5.4.1 `slice`: which part of an inline box a line has.
pub(crate) struct Slice {
    /// Whether it begins and ends there.
    ends: [bool; 2],
    /// How wide its parts at the left and at the right are together, which are in other lines: a picture is laid on all as if they
    /// stood beside each other.
    beside: [LayoutUnit; 2],
    /// Of a fieldset: where its border is not painted, since a legend stands there. It may be nothing.
    gap: Option<Rect>,
}

impl Default for Slice {
    fn default() -> Slice {
        Slice {
            ends: [true; 2],
            beside: [LayoutUnit::ZERO; 2],
            gap: None,
        }
    }
}

/// How wide the parts of an inline box are before one of them, and behind it.
fn widths_beside(lines: &[Line], own: &Piece) -> [LayoutUnit; 2] {
    let pieces = lines.iter().flat_map(|line| &line.pieces);
    let parts = pieces.filter(|piece| piece.item == own.item);
    let mut wide = [LayoutUnit::ZERO; 2];
    let mut is_behind = false;
    for piece in parts {
        match piece.at == own.at {
            true => is_behind = true,
            false => wide[usize::from(is_behind)] += piece.size[0],
        }
    }
    wide
}

fn background(style: &Style) -> Option<[u8; 4]> {
    color(style, "background-color").filter(|color| color[3] > 0)
}

/// Whether nothing of a box itself is painted, as it is with most.
/// By how much the page's transforms make what is in a space wider, where they do no more than that.
fn across(found: &Found, space: Space) -> Option<f32> {
    let number = |at: u32| {
        (at & OWN == 0)
            .then(|| found.transforms.get(at as usize))
            .flatten()
    };
    let all = std::iter::successors(space.transform.map(number), |of| {
        of.and_then(|of| of.parent).map(number)
    });
    let mut scale = 1.0;
    for of in all {
        let [x, y, _] = of?.map.0;
        if [x[1], x[2], y[0], y[2]] != [0.0; 4] {
            return None;
        }
        scale *= x[0].abs();
    }
    Some(scale as f32).filter(|scale| scale.is_finite() && *scale > 0.0)
}

fn is_bare(laid: Laid<'_>, unit: Unit) -> bool {
    const NONE: [&str; 4] = [
        "background-image",
        "border-image-source",
        "box-shadow",
        "appearance",
    ];
    let find = |style: &Style| {
        let mut gaps = BTreeSet::new();
        unpainted(style, &mut gaps);
        gaps.is_empty()
            && background(style).is_none()
            && border::widths(style) == [0.0; 4]
            && NONE.iter().all(|name| is(style.named(name), "none"))
    };
    let shown = unit.shown(laid);
    let style = shown.style.as_deref();
    style.is_none_or(|style| style.facts.ask(stacking::fact::BARE, || find(style)))
        && shown.drawn.is_none()
        && unit.fragment(laid).bars == [LayoutUnit::ZERO; 2]
        && unit.style(laid).columns.is_none()
}

/// What a filter of a box does.
fn filtered(
    page: Page<'_>,
    unit: Unit,
    style: &Style,
    name: &str,
) -> Result<Option<Vec<Filter>>, &'static str> {
    let area = pixels(unit.at, unit.fragment(page.laid).size);
    let subject = &mut filter::Subject {
        tree: &Tree { laid: page.laid },
        element: unit.shown(page.laid).of,
        // An empty box may have something in it that the filter is of: see `reach`.
        bounds: &mut || match area.is_empty() {
            true => Rect::new(area.left, area.top, area.left + 1.0, area.top + 1.0),
            false => area,
        },
        corner: [area.left, area.top],
        port: [area.right - area.left, area.bottom - area.top],
        is_drawn: false,
    };
    filter::steps(style, name, subject)
}

/// LayoutHTMLCanvas::DrawsBackgroundOntoContentLayer: the colour behind what was drawn on a canvas, where that is no box's but one with it, so
/// that nothing comes between them.
fn below_canvas(page: Page<'_>, unit: Unit, style: &Style) -> Option<[u8; 4]> {
    let (own, fragment) = (unit.style(page.laid), unit.fragment(page.laid));
    let is_drawn = matches!(page.canvases.get(&unit.shown(page.laid).of), Some(Some(_)));
    let is_even = |sides: &[LayoutUnit; 4]| sides.iter().all(|side| *side == LayoutUnit::ZERO);
    let has_none = |name: &&str| is(style.named(name), "none");
    let area = pixels(unit.at, fragment.size);
    let fits = has(style, "object-fit", "fill") || has(style, "object-fit", "cover");
    let is_plain = is_even(&own.border)
        && is_even(&fragment.padding)
        && ["background-image", "box-shadow", "filter"]
            .iter()
            .all(has_none)
        && Rounded::of(style, area, fragment.size.map(LayoutUnit::float)) == Rounded::square(area);
    let color = background(style)?;
    (is_drawn && fits && is_plain).then_some(color)
}

/// What is inside of the paddings of a box, whose corners may be round.
fn content(laid: Laid<'_>, unit: Unit) -> Shape {
    let (own, fragment) = (unit.style(laid), unit.fragment(laid));
    let edge = |side: usize| own.border[side] + fragment.padding[side];
    inside(laid, unit, [0, 1, 2, 3].map(edge)).shape()
}

/// What is inside of the border of a box, with its corners, by how far it is from each edge.
fn inside(laid: Laid<'_>, of: Unit, edges: [LayoutUnit; 4]) -> Rounded {
    let size = of.fragment(laid).size;
    let style = laid.boxes.around(of.shown).style.as_deref();
    let style = style.expect("an element's own box has a style");
    let outer = Rounded::of(style, pixels(of.at, size), size.map(LayoutUnit::float));
    outer.inside(edges.map(LayoutUnit::float))
}

/// css-overflow-3 §3.2: the edge of the padding box without its scroll bars, round where the border is.
fn port(laid: Laid<'_>, of: Unit) -> Rounded {
    let (style, fragment) = (of.style(laid), of.fragment(laid));
    let ([[left, top], [wide, high]], size) = (fragment.port(style), fragment.size);
    let mut edges = [top, size[0] - left - wide, size[1] - top - high, left];
    let is_open = style.overflow.map(|own| own == Overflow::Visible);
    if is_open.contains(&true) {
        // Chrome 159 rounds no corner of what is open along an axis, and has no `overflow-clip-margin` there.
        let corner = [of.at[0] + left, of.at[1] + top];
        let mut rect = pixels(corner, [wide, high]);
        if is_open[0] {
            (rect.left, rect.right) = (-FAR, FAR);
        }
        if is_open[1] {
            (rect.top, rect.bottom) = (-FAR, FAR);
        }
        return Rounded::square(rect);
    }
    let edge = style.clip_edge;
    if edge == ClipEdge::default() {
        return inside(laid, of, edges);
    }
    for (side, inset) in edges.iter_mut().enumerate() {
        *inset += match edge.of {
            ClipBox::Border => -style.border[side],
            ClipBox::Padding => LayoutUnit::ZERO,
            ClipBox::Content => fragment.padding[side],
        } - edge.more;
    }
    let round = inside(laid, of, edges);
    if !round.is_square() {
        return round;
    }
    let [top, right, bottom, left] = edges;
    let corner = [of.at[0] + left, of.at[1] + top];
    let rect = pixels(corner, [size[0] - left - right, size[1] - top - bottom]);
    Rounded::square(rect)
}

/// The one of the picture's list that a walk found.
pub(crate) fn clip_of(laid: Laid<'_>, clip: &Clip) -> list::Clip {
    let shape = match clip.to {
        ClipTo::Port => port(laid, clip.of).shape(),
        ClipTo::Sides([left, top, right, bottom]) => {
            let [x, y] = clip.of.at;
            let sides = pixels([x + left, y + top], [right - left, bottom - top]);
            Shape::Rect(sides)
        }
    };
    list::Clip {
        parent: clip.parent,
        transform: clip.of.space.transform,
        shape,
    }
}

/// What the background of a box goes by where it is attached to something else.
fn attached(laid: Laid<'_>, found: &Found, unit: Unit, style: &Style) -> Attached {
    if is(style.named("background-attachment"), "scroll") {
        return Attached {
            texts: Some(unit.shown),
            ..Attached::default()
        };
    }
    let parent = |of: &u32| found.transforms[*of as usize].parent;
    let around = std::iter::successors(unit.space.transform, parent);
    let [corner, window] = laid.outside(laid.document()).port;
    // The window's corner in the space of the box, by which what scrolls it does not move the window.
    let (mut corner, mut is_mapped) = (corner, false);
    for at in around {
        let is_scrolled = found.scrolled.iter().any(|of| of.transform == at);
        is_mapped |= !is_scrolled && Some(at) != found.still;
        let [.., [x, y, _]] = found.transforms[at as usize].map.0;
        let by = [x, y].map(|side| LayoutUnit::of(side as f32));
        corner = [0, 1].map(|axis: usize| corner[axis] - by[axis]);
    }
    let (own, fragment) = (unit.style(laid), unit.fragment(laid));
    let scrolled = own.scrolls().then(|| {
        let ([start, _], area) = (fragment.port(own), fragment.area(own));
        let by = laid.gone(unit.shown(laid).of, own, fragment);
        let [right, bottom] = [own.border[RIGHT], own.border[BOTTOM]];
        let ends = [start[0] + right, start[1] + bottom];
        let at = |axis: usize| unit.at[axis] + area.from[axis] - start[axis] - by[axis];
        let size = |axis: usize| area.to[axis] - area.from[axis] + ends[axis];
        Ground {
            area: Rounded::square(pixels([at(0), at(1)], [size(0), size(1)])),
            border: own.border.map(LayoutUnit::float),
            padding: fragment.padding.map(LayoutUnit::float),
        }
    });
    Attached {
        canvas: None,
        window: (!is_mapped).then(|| pixels(corner, window)),
        scrolled,
        texts: Some(unit.shown),
    }
}

impl Painter {
    pub fn new(page: Page<'_>) -> Painter {
        Painter {
            order: Order::new(page.laid),
            drawing: Drawing {
                compared: Compared::new(page.selected.cloned()),
                ..Drawing::default()
            },
        }
    }

    /// Goes on. Ready with the page's list once all is painted. `parts`: those of the pictures before, and of this one.
    pub fn step(
        &mut self,
        page: Page<'_>,
        parts: &mut Parts,
        faces: &mut FaceTable,
        work: &mut Work,
    ) -> Poll<Painted> {
        parts.spans.get_or_insert_default();
        self.order.exchange(&mut parts.spans);
        std::mem::swap(&mut self.drawing.parts, parts);
        let step = self.go_on(page, faces, work);
        std::mem::swap(&mut self.drawing.parts, parts);
        self.order.exchange(&mut parts.spans);
        step
    }

    fn go_on(&mut self, page: Page<'_>, faces: &mut FaceTable, work: &mut Work) -> Poll<Painted> {
        let Painter { order, drawing } = self;
        let hand = &mut Hand {
            page,
            drawing,
            faces,
        };
        loop {
            if work.is_done() {
                return Poll::Pending;
            }
            let drawing = &mut *hand.drawing;
            // Both are large, and there is seldom one.
            if let Some(outline) = drawing.outline.take_if(|_| true) {
                drawing.trace(page, outline, work);
                continue;
            }
            if let Some(mut walk) = drawing.walk.take_if(|_| true) {
                work.charge(1);
                let letters = (&mut *hand.faces, page.pictures);
                let mut uses = Uses::default();
                let has_more = uses.of(page.laid, |laid| {
                    walk.step(&Tree { laid }, drawing, letters)
                });
                drawing.part_goes_by(|beside| beside.uses.add(&uses));
                if !has_more && walk.is_part {
                    drawing.ends_part();
                }
                let walk = has_more.then_some(walk);
                match drawing.foreign.take() {
                    Some(unit) => {
                        drawing.waits.push(walk);
                        order.begin_drawn(unit);
                    }
                    None => drawing.walk = walk,
                }
                continue;
            }
            let has_more = order.step(page.laid, hand, work);
            if !has_more && hand.drawing.walk.is_none() && hand.drawing.outline.is_none() {
                break;
            }
        }
        let drawing = &mut *hand.drawing;
        drawing.end_reaches(page);
        drawing.painted.scrolls.ends(page.laid, &mut order.found);
        drawing.fold();
        let (list, holes) = (&mut drawing.painted.list, &mut drawing.painted.holes);
        let befores = holes.iter_mut().map(|hole| &mut hole.before);
        std::mem::take(&mut drawing.through).fill(&mut list.runs, befores);
        let painted = &mut drawing.painted;
        painted.areas = (order.found.scrolled.iter())
            .map(|own| Area::of(page.laid, own, port(page.laid, own.of)))
            .collect();
        let clips = order.found.clips.iter();
        painted.list.clips = clips.map(|of| clip_of(page.laid, of)).collect();
        let transforms = order.found.transforms.iter().map(Turned::of);
        let mut transforms: Vec<Turned> = transforms.collect();
        painted.still = order.found.still;
        if let Some(still) = painted.still {
            transforms[still as usize].of.matrix = Matrix::IDENTITY;
        }
        let split = |all: Vec<Turned>| -> (Vec<_>, Vec<_>) {
            all.into_iter().map(|of| (of.of, of.deep)).unzip()
        };
        let (own, mut deep) = split(transforms);
        let (drawn, mut below) = split(std::mem::take(&mut drawing.transforms));
        deep.append(&mut below);
        let list = &mut painted.list;
        list.transforms = own;
        let [moved, cut] = numbered(list, drawn, std::mem::take(&mut drawing.clips));
        moved.sort(&mut deep);
        for Hole { place, .. } in &mut painted.holes {
            (place.0.transform, place.1) = (moved.of(place.0.transform), cut.of(place.1));
        }
        painted.still = moved.of(painted.still);
        painted.writes = painted.writes.map(|(at, space)| (at, moved.of(space)));
        painted.scrolls.numbered(|of| moved.of(of));
        for of in &mut painted.areas {
            of.transform = moved.of(Some(of.transform)).expect("it has a place");
            of.clip = cut.of(Some(of.clip)).expect("it has a place");
        }
        for of in &mut painted.moving {
            of.transform = moved.of(of.transform);
        }
        let made_in = |held: &Held| moved.of(held.place.0.transform);
        let groups: Vec<list::Node> = match deep.iter().any(Option::is_some) {
            true => drawing.held.iter().map(made_in).collect(),
            false => Vec::new(),
        };
        let standing = Standing {
            deep: &deep,
            groups: &groups,
        };
        if let Some(stood) = planes::stand(&mut painted.list, &mut painted.holes, standing, work) {
            painted.stands(&stood);
        }
        let swatches = std::mem::take(&mut drawing.swatches);
        let to = |of| moved.of(Some(of)).expect("it has a place");
        let taken = swatches.split(&mut painted.list, to);
        for Hole {
            before,
            place: (space, clip),
            ..
        } in &mut painted.holes
        {
            *clip = taken.clip(*clip);
            *before = taken.before(*before);
            (space.transform, space.group) =
                (taken.transform(space.transform), taken.group(space.group));
        }
        painted.still = taken.transform(painted.still);
        let own = painted.writes;
        painted.writes = own.map(|(at, space)| (at, taken.transform(space)));
        painted.caret = taken.group(painted.caret);
        painted.scrolls.numbered(|of| taken.transform(of));
        for of in &mut painted.areas {
            of.transform = taken.transform(Some(of.transform)).expect("it stays");
            of.clip = taken.clip(Some(of.clip)).expect("it stays");
        }
        for of in &mut painted.moving {
            (of.transform, of.group) = (taken.transform(of.transform), taken.group(of.group));
        }
        Poll::Ready(std::mem::take(&mut drawing.painted))
    }
}

impl Hand<'_> {
    fn paint_block(&mut self, found: &Found, unit: Unit) {
        let (page, drawing) = (self.page, &mut *self.drawing);
        if is_bare(page.laid, unit) {
            return;
        }
        let is_canvas = drawing.canvas == Some(Some(unit.shown(page.laid).of));
        let Some(key) = Key::block(page, unit, is_canvas) else {
            return;
        };
        if !drawing.has_part(page, (unit.space, unit.clip), key) {
            drawing.paint_block(page, found, unit);
            drawing.ends_part();
        }
    }
}

impl Eye for Hand<'_> {
    fn context(&mut self, _: Laid<'_>, found: &mut Found, unit: Unit) -> Option<u32> {
        self.drawing.has_context((self.page, found), unit)
    }

    fn context_ends(&mut self, laid: Laid<'_>, found: &mut Found) {
        self.drawing.ends_context(laid, found);
    }

    fn enter(&mut self, laid: Laid<'_>, found: &mut Found, unit: Unit) -> Option<Unit> {
        if self.drawing.canvas.is_none() {
            self.drawing.paint_ground(self.page, unit.shown(laid));
        }
        let unit = self.drawing.enter(self.page, unit);
        // The first is the root, and what is done to that is done to the canvas behind it, but for its transform.
        if self.drawing.canvas.is_none() {
            let paint = |unit: Unit| {
                let still = || found.still(laid);
                self.drawing
                    .paint_canvas(self.page, (unit.space.group, still))
            };
            self.drawing.canvas = Some(unit.and_then(paint));
        }
        unit
    }

    fn block(&mut self, laid: Laid<'_>, found: &Found, unit: Unit) {
        self.drawing.meets(self.page, found, unit);
        self.paint_block(found, unit);
        // What stands beside a box or in one with no lines.
        let shown = unit.shown(laid);
        let has_lines =
            matches!(&unit.fragment(laid).parts, fragment::Parts::Lines(all) if !all.is_empty());
        if shown.style.is_some() && !has_lines {
            let marks = Marks::element(shown.of);
            self.drawing.part_goes_by(|beside| beside.marks.add(marks));
            let place = Place::Box(shown.of);
            self.drawing.paint_caret(self.page, found, unit, place);
        }
    }

    fn whole(&mut self, _: Laid<'_>, found: &Found, unit: Unit) {
        self.drawing.meets(self.page, found, unit);
        self.drawing.paint_whole(self.page, unit);
        let place = Place::Box(unit.shown(self.page.laid).of);
        self.drawing.paint_caret(self.page, found, unit, place);
    }

    fn rules(&mut self, laid: Laid<'_>, unit: Unit) {
        let place_in = (unit.space, unit.clip);
        for (shape, color) in table::rules(laid, unit) {
            self.drawing.put(place_in, shape, color);
        }
    }

    fn leave(&mut self, _: Laid<'_>, unit: Unit) {
        self.drawing.mask(self.page, unit, unit.space);
        self.drawing.leaves(unit);
    }

    fn back(&mut self) {
        debug_assert!(self.drawing.walk.is_none(), "what is in it is painted");
        let walk = self.drawing.waits.pop();
        self.drawing.walk = walk.expect("the one that met it waits");
    }

    fn text(&mut self, _: Laid<'_>, found: &Found, own: &Lines, from: [usize; 2]) -> bool {
        let key = Key::text(self.page, found, own, from);
        let place = (own.unit.space, own.unit.clip);
        let is_there = self.drawing.has_part(self.page, place, key);
        let marks = Marks::lines(own.unit.inline(self.page.laid));
        self.drawing.part_goes_by(|beside| beside.marks.add(marks));
        let around = own.unit.decoration.map(|of| found.decorations[of]);
        if around.is_some_and(|of| of.has_ground) {
            debug_assert!(!is_there, "a background asks what this covers");
            self.drawing.part_is_not_kept();
        }
        is_there
    }

    fn span(&mut self, laid: Laid<'_>, found: &Found, span: &Rc<Span>, is_contents: bool) -> bool {
        // Its space is that of the page, and no other part or filter has it.
        let is_alone = span.unit.space.transform.is_none() && self.drawing.is_in_contexts();
        let window = parts::window(laid);
        if is_alone
            && !self.drawing.is_reached()
            && !self.drawing.is_known_whole()
            && span.is_beyond(window, LayoutUnit::of(NEAR as f32))
        {
            self.drawing.painted.is_part = true;
            self.drawing
                .part_goes_by(|beside| beside.window = Some(window));
            return true;
        }
        let canvas = self.drawing.canvas.flatten();
        let key = Key::span(laid, found, (span, is_contents), canvas);
        let place = (span.unit.space, span.unit.clip);
        self.drawing.has_part(self.page, place, key)
    }

    fn span_ends(&mut self) {
        self.drawing.ends_part();
    }

    fn text_ends(&mut self) {
        self.drawing.ends_part();
    }

    fn lines_end(&mut self, laid: Laid<'_>, found: &Found, unit: Unit) {
        let inline = unit.inline(laid);
        let marks = Marks::lines(inline);
        self.drawing.part_goes_by(|beside| beside.marks.add(marks));
        let fragment::Parts::Lines(lines) = &unit.fragment(laid).parts else {
            unreachable!("they were gone through");
        };
        let shown = unit.shown(laid);
        let own = shown.style.is_some().then_some(Place::Box(shown.of));
        let marks = Marks::element(shown.of);
        self.drawing.part_goes_by(|beside| beside.marks.add(marks));
        for place in Place::lines(inline, lines).into_iter().chain(own) {
            self.drawing.paint_caret(self.page, found, unit, place);
        }
    }

    fn piece(&mut self, _: Laid<'_>, found: &Found, of: PieceOf<'_>, work: &mut Work) {
        self.drawing
            .paint_piece(self.page, found, of, self.faces, work);
    }

    fn ellipsis(&mut self, _: Laid<'_>, found: &Found, own: &Lines, line: &Line) {
        self.drawing
            .paint_ellipsis(self.page, found, own, line, self.faces);
    }

    fn outline(&mut self, laid: Laid<'_>, of: Ringed, work: &mut Work) {
        debug_assert!(self.drawing.outline.is_none(), "one is painted at a time");
        let style = laid.boxes.shown(of.shown(laid)).style.as_deref();
        let style = style.expect("what has an outline has a style");
        // LayoutTheme::ShouldDrawDefaultFocusRing.
        let shown = laid.boxes.shown(of.shown(laid));
        let look = (self.page.look)(shown.of, shown.drawn);
        let asked = (shown.of, shown.drawn, look);
        self.drawing.part_goes_by(|beside| beside.looks.push(asked));
        let is_open = look.is_some_and(|look| look.is_open);
        let is_ring = is(style.named("outline-style"), "auto");
        if is_visible(style) && !(is_open && is_ring) {
            self.drawing.outline = Tracing::new(laid, of, style, work).map(Box::new);
        }
    }
}

impl Drawing {
    /// css-ui-4 §5.2 "insertion caret", if it is there: above what the box that it is in has painted by itself. It is as wide on the screen
    /// whatever the scale is: AdjustBarCaretRectForTransform.
    fn paint_caret(&mut self, page: Page<'_>, found: &Found, unit: Unit, place: Place) {
        let writes = page.selected.and_then(|selected| selected.writes);
        if let Some(writes) = writes.filter(|writes| writes.place == place) {
            let [at, size] = writes.area;
            let at = [unit.at[0] + at[0], unit.at[1] + at[1]];
            self.painted.writes = Some((pixels(at, size), unit.space.transform));
            self.part_is_not_kept();
        }
        let caret = page.selected.and_then(|selected| selected.caret);
        let Some(caret) = caret.filter(|caret| caret.place == place) else {
            return;
        };
        let style = page.laid.boxes.around(unit.shown).style.as_deref();
        if !style.is_some_and(is_visible) {
            return;
        }
        let [at, size] = caret.area;
        let at = [unit.at[0] + at[0], unit.at[1] + at[1]];
        let scale = across(found, unit.space);
        let rect = match scale {
            Some(scale) if scale != 1.0 => {
                let width = LayoutUnit::of(size[0].float() / scale);
                let left = at[0] + (size[0] - width).half();
                let [left, top] = [left, at[1]].map(LayoutUnit::float);
                Rect::new(left, top, left + width.float(), top + size[1].float())
            }
            _ => pixels(at, size),
        };
        self.part_is_not_kept();
        let opacity = if page.is_lit { 1.0 } else { 0.0 };
        let space = self.faded(unit.space, unit.clip, opacity);
        self.isolate(space.group);
        self.held[space.group.expect("just made") as usize].is_faded = true;
        self.painted.caret = space.group;
        self.put((space, unit.clip), Shape::Rect(rect), caret.color);
    }

    /// What the browser draws for a control or a part of one, where the page leaves it its look.
    fn look(&mut self, page: Page<'_>, shown: &Shown, style: &Style) -> Option<Look> {
        // Chrome has the signs of these as images, which `appearance` does not take away.
        let is_sign = matches!(shown.drawn, Some(Drawn::Calendar | Drawn::Clock));
        if !is_sign && is(style.named("appearance"), "none") {
            return None;
        }
        let look = (page.look)(shown.of, shown.drawn);
        self.part_goes_by(|beside| beside.looks.push((shown.of, shown.drawn, look)));
        look
    }

    /// The space that a stacking context is painted in: css-transforms-2 §3, and css-color-4 §12 Transparency. None for one that shows
    /// nothing.
    fn enter(&mut self, page: Page<'_>, unit: Unit) -> Option<Unit> {
        let laid = page.laid;
        let shown = unit.own_shown(laid).style.as_deref();
        let style = shown.expect("a box that makes a context has a style");
        let is_masked = has_mask(style);
        if is_masked && unit.part.is_some() {
            self.painted.gaps.insert("a mask of an inline box");
            return None;
        }
        // Without its mask a box would be seen where Chrome shows a part of it or nothing.
        if let Some(gap) = background::unmasked(style).filter(|_| is_masked) {
            self.painted.gaps.insert(gap);
            return None;
        }
        let (mut space, mut clip) = (unit.space, unit.clip);
        let opacity = opacity(style) as f32;
        let changing = (page.moves)(unit.shown(laid).of).filter(|_| unit.part.is_none());
        if opacity <= 0.0 && !changing.is_some_and(|of| of.is_faded) {
            return None;
        }
        let size = unit.fragment(laid).size.map(LayoutUnit::pixels);
        let own = transform::of(style, size).filter(|_| unit.part.is_none());
        // css-transforms-1 §3: what no way leads back from is not displayed.
        let is_lost = own.is_some_and(|own| !own.is_invertible());
        if is_lost && !changing.is_some_and(|of| of.is_mapped) {
            return None;
        }
        // compositing-1 §3.4.3 `mix-blend-mode`.
        let mode = Mode::named(word(style, "mix-blend-mode")).unwrap_or(Mode::SrcOver);
        if mode != Mode::SrcOver {
            self.closes(space.group, Closes::Own);
        }
        let has_backdrop = self.canvas.is_some() && !is(style.named("backdrop-filter"), "none");
        if has_backdrop {
            self.backdrop(page, unit, style, opacity);
        }
        space = self.faded(space, clip, opacity);
        let group = space.group.expect("just made") as usize;
        self.painted.list.groups[group].mode = mode;
        let will = |name: &str| ROOTS.contains(&name);
        self.held[group].is_root = !is(style.named("clip-path"), "none")
            || !is(style.named("filter"), "none")
            || stacking::will_change(laid.store, style, will);
        let changing = changing.filter(|_| !has_backdrop);
        let is_faded = changing.is_some_and(|of| of.is_faded);
        let is_one =
            opacity < 1.0 || is_masked || mode != Mode::SrcOver || has_backdrop || is_faded;
        if is_one {
            self.isolate(space.group);
        }
        self.held[group].is_faded = is_faded;
        if let Some(of) = changing {
            self.part_is_not_kept();
            let own = own.filter(|_| of.is_mapped);
            self.painted.moving.push(Moving {
                of: unit.shown(laid).of,
                transform: own.and(space.transform),
                group: is_faded.then_some(group as u32),
                at: unit.at.map(LayoutUnit::pixels),
                size,
                is_shift: own.is_some_and(|own| own.flat().is_shift()),
            });
            // One that has no map now would have to have one in its place.
            if of.is_mapped && own.is_none() {
                self.painted.moving.pop();
            }
        }
        // css-masking-1 §5.1: what is one picture is cut as that, and else each thing in it, as Blink's tree of clips has it.
        match is_one {
            true => {
                let cut = self.cut(laid, unit, style, (space, None))?;
                self.painted.list.groups[group].clip = cut;
            }
            false => clip = self.cut(laid, unit, style, (space, clip))?,
        }
        if is_masked {
            // What is in it ends where its box does, as MaskClip has it, and the mask itself does not.
            let area = enclosing(unit.at, unit.fragment(laid).size);
            clip = self.clipped(space, clip, Shape::Rect(area));
        }
        match self::filtered(page, unit, style, "filter") {
            Ok(None) => {}
            Ok(Some(steps)) => {
                let has_element = steps.iter().any(|step| !step.is_function());
                space = self.filtered((space, clip.take()), steps, true);
                if has_element {
                    self.part_is_not_kept();
                    self.begins_reach(Unit {
                        space,
                        clip,
                        ..unit
                    });
                }
            }
            Err(gap) => {
                self.painted.gaps.insert(gap);
            }
        }
        Some(Unit {
            space,
            clip,
            ..unit
        })
    }

    /// filter-effects-2 §2.1 Filtering and Clipping: what is below the border box of a box, filtered. As in Chrome 159 it is a picture by itself
    /// below that of the box, with the same opacity, mask, clips and filter, and is blended with nothing.
    ///
    /// Residual. Not covered: an inline box, and a mask that is an element. The next diff builds: the area of each part of an inline box, and
    /// two drawings that are under way at once. Absence shows as: what is below such a one is seen as it is.
    fn backdrop(&mut self, page: Page<'_>, unit: Unit, style: &Style, opacity: f32) {
        let is_element = has_mask(style) && background::has_element(style);
        if unit.part.is_some() || is_element {
            let gap = "`backdrop-filter` of an inline box or with a mask that is an element";
            self.painted.gaps.insert(gap);
            return;
        }
        let mut all = Vec::new();
        for name in ["backdrop-filter", "filter"] {
            match self::filtered(page, unit, style, name) {
                Ok(steps) => all.extend(steps.unwrap_or_default()),
                Err(gap) => {
                    self.painted.gaps.insert(gap);
                }
            }
        }
        // The nearest group around it that is a root is drawn as one, and it is of that.
        self.closes(unit.space.group, Closes::Roots);
        let space = self.grouped(unit.space, Mode::SrcOver, false);
        let Some(cut) = self.cut(page.laid, unit, style, (space, unit.clip)) else {
            return;
        };
        let size = unit.fragment(page.laid).size;
        let area = Rounded::of(style, pixels(unit.at, size), size.map(LayoutUnit::float));
        let group = space.group.expect("just made") as usize;
        let group = &mut self.painted.list.groups[group];
        (group.opacity, group.clip) = (opacity, cut);
        group.backdrop = Some(Box::new(Backdrop {
            filters: Filters {
                transform: space.transform,
                steps: all,
            },
            shape: area.shape(),
        }));
        // An item by which it is met.
        self.put((space, None), area.shape(), [0; 4]);
        self.mask(page, unit, space);
    }

    /// Goes on with an outline, and paints it once all that it is around is known.
    fn trace(&mut self, page: Page<'_>, mut outline: Box<Tracing>, work: &mut Work) {
        let laid = page.laid;
        let shown = laid.boxes.shown(outline.of.shown(laid));
        let style = shown.style.as_deref();
        let style = style.expect("what has an outline has a style");
        let look = self.look(page, shown, style);
        match outline.step(laid, (style, look), work) {
            Some(drawn) => {
                let unit = outline.of.unit;
                self.put_drawn((unit.space, unit.clip), drawn);
            }
            None => self.outline = Some(outline),
        }
    }

    /// What `clip-path` leaves within a clip. None where that is nothing.
    ///
    /// Residual. Not covered: an inline box, and in a box that is no group by itself what is out of the flow and held by one further out.
    /// The next diff builds: the lines of an inline box as its reference box, and a clip that such a one takes along. Absence shows as: a
    /// menu that is seen beside the shape that it is in.
    fn cut(
        &mut self,
        laid: Laid<'_>,
        unit: Unit,
        style: &Style,
        (space, clip): In,
    ) -> Option<Option<u32>> {
        if unit.part.is_some() {
            if !is(style.named("clip-path"), "none") {
                self.painted.gaps.insert("`clip-path` of an inline box");
            }
            return Some(clip);
        }
        Some(match shape::cut(style, || Edges::of(laid, unit)) {
            None => clip,
            Some(Cut::Shape(of) | Cut::Box(of)) => self.clipped(space, clip, shape_of(&of)),
            Some(Cut::Named(address)) => {
                let of = (unit.shown(laid).of, &*address);
                let size = unit.fragment(laid).size;
                let area = [unit.at, size].map(|at| at.map(LayoutUnit::float));
                svg::clip_box(&Tree { laid }, of, area, (space, clip), self)?
            }
        })
    }

    /// css-masking-1 §3 Masks: what is in the group of a box stays as far as the layers of its mask are there.
    fn mask(&mut self, page: Page<'_>, unit: Unit, mut space: Space) {
        let laid = page.laid;
        let style = unit.own_shown(laid).style.as_deref();
        let style = style.expect("a box that makes a context has a style");
        if !has_mask(style) {
            return;
        }
        let images = self.images(page, style);
        let group = &self.painted.list.groups[space.group.expect("a context has one") as usize];
        if group.filters.is_some() {
            // §5: first the filter, then the mask.
            space.group = group.parent;
        }
        let space = self.grouped(space, Mode::DstIn, false);
        let fragment = unit.fragment(laid);
        let [at, size] = match (fragment.gap, fragment.frame) {
            (Some(_), Some([at, size])) => [[unit.at[0] + at[0], unit.at[1] + at[1]], size],
            _ => [unit.at, fragment.size],
        };
        let area = pixels(at, size);
        let ground = Ground {
            area: Rounded::of(style, area, size.map(LayoutUnit::float)),
            border: border::widths(style),
            padding: fragment.padding.map(LayoutUnit::float),
        };
        // §3.1: an image that is not there, for good or not yet, is transparent, and so nothing of the box is seen.
        self.put_with((space, None), Shape::Rect(area), Paint::Color([0; 4]));
        if background::waits(style, images) {
            return;
        }
        let current = color(style, "color").unwrap_or([0, 0, 0, 255]);
        let gaps = &mut self.painted.gaps;
        let of = (style, images, Kind::Mask);
        let layers = background::layers(of, ground, Attached::default(), current, gaps);
        self.lay((space, None), layers, None);
        if let Some(of) = background::element(style, ground) {
            debug_assert!(self.walk.is_none(), "one drawing is painted at a time");
            let tree = &Tree { laid };
            let walk = svg::Walk::masks(tree, unit.shown(laid).of, &of, space, self);
            self.walk = walk.map(Box::new);
        }
    }

    /// The group that a stacking context has is drawn as one picture: compositing-1 §2.1 Isolated Groups, of which nobody sees anything
    /// where nothing in it is blended with what is below.
    pub(crate) fn isolate(&mut self, group: list::Node) {
        let Some(group) = group else {
            return;
        };
        if std::mem::replace(&mut self.held[group as usize].is_open, false) {
            self.holds(self.painted.list.groups[group as usize].parent, Has::More);
        }
    }

    /// The groups that nobody sees leave what is in them to those around.
    fn dissolve(&mut self) {
        let list = &mut self.painted.list;
        // Each is behind the one around it.
        let mut settled: Vec<list::Node> = Vec::with_capacity(list.groups.len());
        for (at, held) in self.held.iter().enumerate() {
            let parent = list.groups[at].parent;
            let parent = parent.and_then(|parent| settled[parent as usize]);
            list.groups[at].parent = parent;
            settled.push(if held.is_open {
                parent
            } else {
                Some(at as u32)
            });
        }
        let settled = |group: list::Node| group.and_then(|group| settled[group as usize]);
        for run in &mut list.runs {
            run.place.group = settled(run.place.group);
        }
        for hole in &mut self.painted.holes {
            let (space, _) = &mut hole.place;
            space.group = settled(space.group);
        }
    }

    /// `texts`: whose those are that some of the layers are seen through.
    fn lay(&mut self, (space, clip): In, layers: Vec<Layer>, texts: Option<ShownId>) {
        let mut layers = layers.into_iter().peekable();
        // The group of a layer that is seen through texts, with the colour below it, and what of it there is.
        let mut open: Option<(Space, Rect)> = None;
        while let Some(layer) = layers.next() {
            let on_text = layer.on_text;
            let space = match layer.is_light {
                true => self.grouped(space, layer.mode, true),
                false if on_text.is_some() => {
                    let area = layer.shape.bounds().unwrap_or_default();
                    let (own, seen) = open.take().unwrap_or_else(|| {
                        let own = self.grouped(space, Mode::SrcOver, false);
                        (own, area)
                    });
                    open = Some((own, seen.with(area)));
                    own
                }
                false => space,
            };
            let mode = match layer.is_light {
                true => Mode::SrcOver,
                false => layer.mode,
            };
            let Layer { shape, paint, .. } = layer;
            self.put_item((space, clip), Item { shape, paint, mode });
            let goes_on = layers.peek().is_some_and(|next| next.on_text == on_text);
            if let (Some((own, area)), Some(texts)) = (open.filter(|_| !goes_on), texts) {
                open = None;
                self.see_through(texts, (own, clip), area);
            }
        }
    }

    /// Leaves of the group what the texts in that box cover, which are painted later.
    fn see_through(&mut self, texts: ShownId, (space, clip): In, area: Rect) {
        let within = self.grouped(space, Mode::DstIn, false);
        // Where there is no text it leaves nothing.
        self.put((within, clip), Shape::Rect(area), [0; 4]);
        self.seal();
        // The texts in it have to say what they cover.
        self.part_is_not_kept();
        let before = self.painted.list.runs.len();
        self.through.begins(texts, (within, clip), area, before);
    }

    /// The space of a group that is laid so on what is below it, whatever is in it.
    fn grouped(&mut self, within: Space, mode: Mode, is_light: bool) -> Space {
        let space = self.faded(within, None, 1.0);
        self.isolate(space.group);
        let group = space.group.expect("just made") as usize;
        let of = &mut self.painted.list.groups[group];
        (of.mode, of.is_light) = (mode, is_light);
        self.held[group].has = Has::More;
        space
    }

    /// The space of a group that is drawn as one picture once it is told so by `isolate`.
    fn faded(&mut self, mut space: Space, clip: Option<u32>, opacity: f32) -> Space {
        let parent = space.group;
        let list = &mut self.painted.list;
        list.groups.push(list::Group {
            parent,
            opacity,
            begins_below: false,
            mode: Mode::SrcOver,
            clip: None,
            is_light: false,
            filters: None,
            backdrop: None,
        });
        space.group = Some(list.groups.len() as u32 - 1);
        let (place, has) = ((space, clip), Has::Nothing);
        self.held.push(Held {
            place,
            has,
            is_open: true,
            is_filtered: false,
            is_faded: false,
            is_root: false,
        });
        space
    }

    pub(crate) fn put(&mut self, place: In, shape: Shape, color: [u8; 4]) {
        self.put_with(place, shape, Paint::Color(color));
    }

    pub(crate) fn put_with(&mut self, place: In, shape: Shape, paint: Paint) {
        let mode = Mode::SrcOver;
        self.put_item(place, Item { shape, paint, mode });
    }

    fn put_item(&mut self, (space, clip): In, item: Item) {
        let list = &mut self.painted.list;
        list.put(place_of((space, clip)), item);
        let run = list.runs.len() - 1;
        let item = Has::Item(run, list.runs[run].part.len() - 1);
        let around = self.drawn(space.group);
        if let Some(group) = around {
            let own = Space {
                group: around,
                ..space
            };
            let has = match (own, clip) == self.held[group as usize].place {
                true => item,
                false => Has::More,
            };
            self.holds(around, has);
        }
    }

    /// What is put next is in no run with what is there.
    pub(crate) fn seal(&mut self) {
        let last = self.painted.list.runs.last();
        self.sealed = last.map(|run| run.part.clone());
    }

    /// The nearest group from this one out that is drawn as one picture.
    pub(crate) fn drawn(&self, group: list::Node) -> list::Node {
        let mut group = group;
        while let Some(at) = group.filter(|at| self.held[*at as usize].is_open) {
            group = self.painted.list.groups[at as usize].parent;
        }
        group
    }

    /// Something is put into a group.
    fn holds(&mut self, group: list::Node, what: Has) {
        let Some(group) = self.drawn(group) else {
            return;
        };
        let has = &mut self.held[group as usize].has;
        *has = match has {
            Has::Nothing => what,
            _ => Has::More,
        };
    }

    /// PlaybackFoldingIterator: a group of one item that is no text becomes that item with its colour's alpha. And as
    /// PaintOpBuffer::Playback has it, the others begin with what is below them where the page has any text.
    pub(crate) fn fold(&mut self) {
        self.dissolve();
        let list = &mut self.painted.list;
        for (group, held) in list.groups.iter_mut().zip(&self.held) {
            // A mask is nothing where none of its layers is.
            group.begins_below = self.has_text
                && group.mode == Mode::SrcOver
                && !group.is_light
                && group.filters.is_none()
                && group.backdrop.is_none()
                && !held.is_filtered;
        }
        // What is blended in a group is blended with that alone.
        for at in 0..list.groups.len() {
            let own = &list.groups[at];
            let is_blended =
                !matches!(own.mode, Mode::SrcOver | Mode::DstIn) || own.backdrop.is_some();
            if let Some(parent) = own.parent.filter(|_| is_blended && !self.held[at].is_open) {
                list.groups[parent as usize].begins_below = false;
            }
        }
        for (held, group) in self.held.iter().zip(&list.groups) {
            let Has::Item(run, item) = held.has else {
                continue;
            };
            if held.is_faded {
                continue;
            }
            if group.mode != Mode::SrcOver || group.filters.is_some() || group.clip.is_some() {
                continue;
            }
            let run = &mut list.runs[run];
            let mut own = run.part[item].clone();
            match &mut own.paint {
                Paint::Pattern(of) => of.alpha *= group.opacity,
                Paint::Color([.., alpha]) => *alpha = faded(*alpha, group.opacity),
                Paint::Image(picture) => picture.alpha = faded(picture.alpha, group.opacity),
                _ => continue,
            }
            debug_assert_eq!(run.part.len(), 1, "it is all that the group has");
            run.part = Arc::new(list::Part::from_iter([own]));
            run.place.group = group.parent;
        }
    }

    /// css-color-adjust-1 §2.3 "Effects of the used color scheme": the page's own ground is that of its root's scheme, and in a frame there
    /// is one where the element around it has the other scheme. LocalFrameView::ShouldPaintBaseBackgroundColor.
    fn paint_ground(&mut self, page: Page<'_>, root: &Shown) {
        let is_dark = root.style.as_deref().is_some_and(|style| style.is_dark);
        if is_dark == page.around.unwrap_or(false) {
            return;
        }
        let color = if is_dark { DARK } else { [255; 4] };
        self.painted.ground = Some(color);
        self.put((Space::default(), None), Shape::Rect(page.canvas), color);
    }

    /// css-backgrounds-3 §2.11 The Canvas Background and the Root Element: the root's own, or the body's. Whose it was is answered, since
    /// that one has none any more.
    /// `still`: has the transform be there of what stands still in the window.
    fn paint_canvas(
        &mut self,
        page: Page<'_>,
        (group, still): (list::Node, impl FnOnce() -> u32),
    ) -> Option<Ref<Node>> {
        let boxes = page.laid.boxes;
        let own = &page.laid.contents.get(boxes.root?).style;
        let root = boxes.shown(boxes.first_shown);
        let body = root.kids.iter().flatten().map(|kid| boxes.shown(*kid));
        let body = body
            .into_iter()
            .find(|kid| Some(kid.of) == page.body && kid.style.is_some());
        let (of, style, ground) = [Some(root), body].into_iter().flatten().find_map(|shown| {
            let style = shown.style.as_deref()?;
            let color = background(style);
            let has_layers = !is(style.named("background-image"), "none");
            (has_layers || color.is_some()).then_some(())?;
            Some((shown.of, style, color))
        })?;
        let space = Space {
            group,
            ..Space::default()
        };
        let place_in = (space, None);
        if let Some(color) = ground {
            self.put(place_in, Shape::Rect(page.canvas), color);
        }
        let laid = page.laid;
        let fragment = laid.layouter.get(laid.run.fragment());
        let corner = laid.run.corner(laid.contents, fragment);
        let corner = [0, 1].map(|axis: usize| laid.base[axis] + corner[axis]);
        // The box is the root's, whosever background it is.
        let ground = Ground {
            area: Rounded::square(pixels(corner, fragment.size)),
            border: own.border.map(LayoutUnit::float),
            padding: fragment.padding.map(LayoutUnit::float),
        };
        let current = color(style, "color").unwrap_or([0, 0, 0, 255]);
        let images = self.images(page, style);
        let gaps = &mut self.painted.gaps;
        let said = (style, images, Kind::Background);
        let [_, window] = laid.outside(laid.document()).port;
        let attached = Attached {
            canvas: Some(page.canvas),
            window: Some(pixels(Point::default(), window)),
            scrolled: None,
            texts: None,
        };
        let layers = background::layers(said, ground, attached, current, gaps);
        let is_still = layers.iter().any(|layer| layer.is_fixed);
        let still = is_still.then(still);
        for layer in layers {
            let transform = still.filter(|_| layer.is_fixed);
            self.lay((Space { transform, ..space }, None), vec![layer], None);
        }
        Some(of)
    }

    fn paint_block(&mut self, page: Page<'_>, found: &Found, unit: Unit) {
        let laid = page.laid;
        let shown = unit.shown(laid);
        let fragment = unit.fragment(laid);
        let Some(style) = shown.style.as_deref() else {
            let around = laid.boxes.around(unit.shown).style.as_deref();
            if let Some(style) = around.filter(|style| is_visible(style)) {
                self.paint_parts(page, unit, style, (unit.space, unit.clip));
            }
            return;
        };
        if !is_visible(style) {
            return;
        }
        let is_canvas = self.canvas == Some(Some(shown.of));
        let place_in = (unit.space, unit.clip);
        if page.canvases.contains_key(&shown.of) {
            self.part_is_not_kept();
        }
        if below_canvas(page, unit, style).is_some() {
            return;
        }
        let own = unit.style(laid);
        if own.part().is_some_and(table::is_track) {
            let attached = self.attached(laid, found, unit, style);
            return self.paint_track((style, page), unit, fragment, attached);
        }
        let is_collapsed = own.table.as_ref().is_some_and(|table| table.is_collapsed);
        let has_rules = is_collapsed && own.part() != Some(Part::Caption);
        if !has_rules && table::is_hidden(style, own, fragment) {
            return;
        }
        // css-tables-3 §5.3.1: the box of a table is painted without its captions. HTML §15.3.12: the border of a fieldset goes through the
        // middle of its legend.
        let area = match fragment.frame {
            Some([at, size]) => [[unit.at[0] + at[0], unit.at[1] + at[1]], size],
            None => [unit.at, fragment.size],
        };
        // css-break-3 §5.4.1 `slice`: a part of a box shows what is in it of the box as a whole, and at an end of that what is around it.
        let (area, place_in) = match fragment.cut {
            Some(cut) => {
                let ([[x, y], [width, _]], height) = (area, fragment.size[1]);
                let area = match fragment.frame {
                    Some(_) => area,
                    None => [[x, y - cut.above], [width, cut.whole]],
                };
                let part = pixels(unit.at, fragment.size);
                let top = if cut.above > LayoutUnit::ZERO {
                    part.top
                } else {
                    -FAR
                };
                let bottom = if cut.above + height < cut.whole {
                    part.bottom
                } else {
                    FAR
                };
                let shape = Shape::Rect(Rect::new(-FAR, top, FAR, bottom));
                let clip = self.clipped(unit.space, unit.clip, shape);
                (area, (unit.space, clip))
            }
            None => (area, place_in),
        };
        let look = self.look(page, shown, style);
        let drawn = look.map(|look| {
            let inset = |side: usize| own.border[side] + fragment.padding[side];
            let [left, top] = [inset(LEFT), inset(TOP)];
            let [width, height] = fragment.size;
            let corner = [unit.at[0] + left, unit.at[1] + top];
            let end = [
                unit.at[0] + width - inset(RIGHT),
                unit.at[1] + height - inset(BOTTOM),
            ];
            let [[left, top], [right, bottom]] = [corner, end].map(|at| at.map(LayoutUnit::float));
            let inner = Rect::new(left, top, right, bottom);
            control::shapes(look, style, [pixels(unit.at, fragment.size), inner])
        });
        let (is_whole, shapes) = drawn.unwrap_or_default();
        if !is_whole {
            let padding = fragment.padding.map(LayoutUnit::float);
            let border = has_rules.then(|| own.border.map(LayoutUnit::float));
            let sizes = (area, padding, border);
            let of = (style, page);
            let attached = self.attached(laid, found, unit, style);
            let gap = fragment.gap.map(|[at, size]| {
                let at = [0, 1].map(|axis: usize| unit.at[axis] + at[axis]);
                pixels(at, size)
            });
            let slice = Slice {
                gap,
                ..Slice::default()
            };
            let told = (slice, is_canvas);
            self.paint_box(of, sizes, place_in, told, attached);
        }
        for border::Fill {
            clips,
            shape,
            color,
        } in shapes
        {
            let (space, within) = place_in;
            let within = self.cut_to(space, within, clips);
            self.put((space, within), shape, color);
        }
        self.paint_parts(page, unit, style, place_in);
    }

    fn attached(&mut self, laid: Laid<'_>, found: &Found, of: Unit, style: &Style) -> Attached {
        let attached = attached(laid, found, of, style);
        let is_fixed = attached.window.is_some() || attached.scrolled.is_some();
        self.painted.scrolls.is_fixed |= is_fixed;
        // Whether it is so goes by the transforms around the box, which no part says.
        if !is(style.named("background-attachment"), "scroll") {
            self.part_is_not_kept();
        }
        attached
    }

    /// The rules between the columns of a box, and its scroll bars.
    fn paint_parts(&mut self, page: Page<'_>, unit: Unit, style: &Style, place_in: In) {
        let laid = page.laid;
        let (own, fragment) = (unit.style(laid), unit.fragment(laid));
        if own.columns.is_some() {
            for (shape, color) in columns::rules(laid, unit, style) {
                self.put(place_in, shape, color);
            }
        }
        if fragment.bars != [LayoutUnit::ZERO; 2] {
            // They go with what is scrolled.
            self.part_is_not_kept();
            let of = unit.shown(laid).of;
            let scrolled = laid.gone(of, own, fragment);
            let seen = bars::seen(own, fragment, unit.at, scrolled, bars::colors(style));
            self.paint_bars(page, of, &seen, place_in);
        }
    }

    /// The clip that keeps a picture inside of the round corners of its box, or that of the box where it has none.
    fn image_clip(&mut self, style: &Style, laid: Laid<'_>, unit: Unit) -> Option<u32> {
        let size = unit.fragment(laid).size;
        let shape = Rounded::of(style, pixels(unit.at, size), size.map(LayoutUnit::float));
        match shape.is_square() {
            true => unit.clip,
            false => self.clipped(unit.space, unit.clip, content(laid, unit)),
        }
    }

    /// What a replaced element shows. The elements of a drawing say themselves whether they are visible.
    fn paint_whole(&mut self, page: Page<'_>, unit: Unit) {
        let (laid, shown) = (page.laid, unit.shown(page.laid));
        let Content::Replaced(natural, _) = &laid.contents.get(unit.of).content else {
            unreachable!("only a replaced element is shown as a whole");
        };
        let Some(style) = shown.style.as_deref() else {
            return;
        };
        let marks = Marks::element(shown.of);
        self.part_goes_by(|beside| beside.marks.add(marks));
        let tree = Tree { laid };
        let is_drawing = tree.tag(shown.of).as_deref() == Some("svg");
        if !is_drawing && !is_visible(style) {
            return;
        }
        let clip = self.image_clip(style, laid, unit);
        match is_drawing {
            true => self.begin_svg(page, &tree, (unit, clip), shown.of),
            false => self.paint_image(page, (unit, clip), style, natural),
        }
    }

    /// Has the elements of an `svg` painted next.
    fn begin_svg(
        &mut self,
        page: Page<'_>,
        tree: &Tree<'_>,
        (unit, clip): (Unit, Option<u32>),
        element: Ref<Node>,
    ) {
        let (border, fragment) = (unit.style(tree.laid).border, unit.fragment(tree.laid));
        let edge = |side: usize| border[side] + fragment.padding[side];
        let corner = [edge(LEFT), edge(TOP)];
        let less = [edge(LEFT) + edge(RIGHT), edge(TOP) + edge(BOTTOM)];
        let inner = [0, 1].map(|axis| fragment.size[axis] - less[axis]);
        let is_open = has(&tree.style(element), "overflow-x", "visible");
        let clip = match clip == unit.clip && !is_open {
            true => self.clipped(unit.space, clip, content(tree.laid, unit)),
            false => clip,
        };
        let key = Key::drawing(tree.laid, (unit, clip));
        if !self.has_part(page, (unit.space, clip), key) {
            let walk = svg::Walk::new(tree, element, (unit, clip), [corner, inner], self);
            self.walk = walk.map(Box::new);
            if self.walk.is_none() {
                self.ends_part();
            }
        }
    }

    /// css-tables-3 §5.3.2 Drawing cell backgrounds: that of a row, a column or a group of them is seen in the cells that begin there.
    ///
    /// Residual. Not covered: a picture, which is laid on the spaces between the cells too. The next diff builds: a clip by the cells.
    /// Absence shows as: a striped row whose stripes go on between its cells.
    fn paint_track(
        &mut self,
        (style, page): (&Style, Page<'_>),
        unit: Unit,
        fragment: &Fragment,
        attached: Attached,
    ) {
        let images = self.images(page, style);
        let place_in = (unit.space, unit.clip);
        if let Some(color) = background(style) {
            for [at, size] in &fragment.seen {
                let at = [unit.at[0] + at[0], unit.at[1] + at[1]];
                self.put(place_in, Shape::Rect(pixels(at, *size)), color);
            }
        }
        let area = pixels(unit.at, fragment.size);
        if area.is_empty() || fragment.seen.is_empty() {
            return;
        }
        let whole = Ground {
            area: Rounded::square(area),
            border: [0.0; 4],
            padding: [0.0; 4],
        };
        let current = color(style, "color").unwrap_or([0, 0, 0, 255]);
        let gaps = &mut self.painted.gaps;
        let of = (style, images, Kind::Background);
        let layers = background::layers(of, whole, attached, current, gaps);
        self.lay(place_in, layers, attached.texts);
    }

    /// What a replaced element shows, in its content box.
    fn paint_image(
        &mut self,
        page: Page<'_>,
        (unit, clip): (Unit, Option<u32>),
        style: &Style,
        natural: &Natural,
    ) {
        let laid = page.laid;
        let (border, fragment) = (unit.style(laid).border, unit.fragment(laid));
        let edge = |side: usize| border[side] + fragment.padding[side];
        let at = [unit.at[0] + edge(LEFT), unit.at[1] + edge(TOP)];
        let less = [edge(LEFT) + edge(RIGHT), edge(TOP) + edge(BOTTOM)];
        let size = [0, 1].map(|axis| fragment.size[axis] - less[axis]);
        let own = page.canvases.get(&unit.shown(laid).of);
        let poster;
        let mut natural = natural;
        let name = laid.mem.get(unit.shown(laid).of).name();
        if own.is_some() || name == QName::html(laid.store.name("canvas")) {
            // It is drawn on without a change of the page.
            self.part_is_not_kept();
        }
        let image = match (own, natural.shows) {
            (Some(None), _) => return,
            (Some(Some(own)), _) => Source::Own(own.clone()),
            (None, Pictured::Image(image)) => Source::Named(image),
            (None, Pictured::Poster(image, size)) => {
                let own = size.map(|side| Some(LayoutUnit::of(side as f32)));
                poster = Natural::of(own);
                natural = &poster;
                Source::Named(image)
            }
            (None, Pictured::Film(film)) => {
                let Some([whole, seen]) = image::of_film(style, natural, [at, size]) else {
                    return;
                };
                self.holds(unit.space.group, Has::More);
                self.seal();
                self.part_is_not_kept();
                let place = Paint::Place(Elsewhere::Film(film));
                let clip = match whole == seen {
                    true => clip,
                    false => self.clipped(unit.space, clip, Shape::Rect(seen)),
                };
                self.put_with((unit.space, clip), Shape::Rect(whole), place);
                return;
            }
            (None, Pictured::Broken) => Source::Own(crate::broken::sign()),
            (None, Pictured::Nothing) => return,
            (None, Pictured::Unbuilt(what)) => {
                // Its box is all that a check box shows.
                let shown = unit.shown(laid);
                let look = (page.look)(shown.of, shown.drawn);
                if !look.is_some_and(|look| control::is_own(look.kind, style)) {
                    self.painted.gaps.insert(what);
                }
                return;
            }
            (None, Pictured::Document) => {
                self.holds(unit.space.group, Has::More);
                self.seal();
                self.part_is_not_kept();
                // As large as its window is told, wherever it begins.
                let [left, top] = at.map(snapped);
                let [width, height] = size.map(snapped);
                self.painted.holes.push(Hole {
                    of: unit.shown(laid).of,
                    before: self.painted.list.runs.len(),
                    place: (unit.space, clip),
                    area: Rect::new(left, top, left + width, top + height),
                });
                return;
            }
        };
        let Some((to, picture)) = image::placed(style, natural, image, [at, size]) else {
            return;
        };
        let picture = Paint::Image(Box::new(picture));
        if let Some(color) = below_canvas(page, unit, style) {
            let area = Shape::Rect(pixels(at, size));
            self.put((unit.space, clip), area, color);
        }
        self.put_with((unit.space, clip), Shape::Rect(to), picture);
        // Of a canvas Chrome 159 shows nothing of it.
        let is_image = own.is_none() && matches!(natural.shows, Pictured::Image(_));
        let of = unit.shown(laid).of;
        let selected = page.selected.filter(|_| is_image);
        let selected = selected.and_then(|all| all.of_element(of));
        if let Some(color) = selected.and_then(|of| of.ground) {
            // LayoutReplaced::LocalSelectionVisualRect: as high as its line.
            let own = laid.own(of).map(|own| own.area[0][1]);
            let line = laid.line_of(of).zip(own);
            let (from, high) = match line {
                Some(([top, bottom], own)) => (top - own, bottom - top),
                None => (LayoutUnit::ZERO, fragment.size[1]),
            };
            let corner = [unit.at[0], unit.at[1] + from];
            let area = pixels(corner, [fragment.size[0], high]);
            self.put((unit.space, unit.clip), Shape::Rect(area), color);
        }
    }

    /// The images for what is painted with this style: the part goes by those that it names, so nothing else asks the page for them.
    fn images<'p>(&mut self, page: Page<'p>, style: &Style) -> Images<'p> {
        let names = ["background-image", "border-image-source", "mask-image"];
        if names.iter().any(|name| !is(style.named(name), "none")) {
            self.part_goes_by(|beside| beside.pictured = Some(page.pictured));
        }
        page.image
    }

    /// A box with its background and borders, but for the left or right ones where it goes on in another line.
    pub(crate) fn paint_box(
        &mut self,
        (style, page): (&Style, Page<'_>),
        ([at, size], padding, border): ([Point; 2], [f32; 4], Option<[f32; 4]>),
        clip: In,
        (slice, is_canvas): (Slice, bool),
        attached: Attached,
    ) {
        let images = self.images(page, style);
        let ends = slice.ends;
        unpainted(style, &mut self.painted.gaps);
        let area = pixels(at, size);
        let mut area = Rounded::of(style, area, size.map(LayoutUnit::float));
        area.cut(ends);
        // Collapsed ones are the table's to paint.
        let borders = match border {
            Some(_) => border::Borders::default(),
            None => border::Borders::of(style, ends),
        };
        let ground = background(style).filter(|_| !is_canvas && !area.rect.is_empty());
        let whole = Ground {
            area,
            border: border.unwrap_or_else(|| border::widths(style)),
            padding,
        };
        let current = color(style, "color").unwrap_or([0, 0, 0, 255]);
        let on_text = ground.and_then(|color| background::color_on_text(style, whole, color));
        let ground = ground.filter(|_| on_text.is_none());
        let covers = ground.is_some_and(|color| color[3] == 255);
        for (shape, paint) in shadow::shadows(style, area, [false, covers], current) {
            self.put_with(clip, shape, paint);
        }
        if let Some(color) = ground {
            let filled = background::of_color(style, whole);
            let filled = filled.unwrap_or_else(|| match slice.gap {
                Some(_) => area,
                None => borders.around(area),
            });
            self.put(clip, filled.shape(), color);
        }
        if !is_canvas && !area.rect.is_empty() {
            let of = (style, images, Kind::Background);
            let beside = slice.beside.map(LayoutUnit::float);
            let mut all = area;
            all.rect.left -= beside[0];
            all.rect.right += beside[1];
            let is_plain = is(style.named("border-image-source"), "none");
            let seen = match slice.gap {
                // As in Chrome 159 a border that a legend parts has no picture below it, if that would be hidden anywhere else.
                Some(_) if borders.hides() && is_plain => area.inside(whole.border),
                Some(_) => area,
                // BackgroundBleedAvoidance: no more of a picture than of the colour is below a round border.
                None => borders.around(area),
            };
            let within = match seen == all {
                true => clip.1,
                false => self.clipped(clip.0, clip.1, seen.shape()),
            };
            let (whole, clip) = (Ground { area: all, ..whole }, (clip.0, within));
            let gaps = &mut self.painted.gaps;
            let layers = background::layers(of, whole, attached, current, gaps);
            let layers = on_text.into_iter().chain(layers).collect();
            self.lay(clip, layers, attached.texts);
        }
        for (shape, paint) in
            shadow::shadows(style, area.inside(whole.border), [true, covers], current)
        {
            self.put_with(clip, shape, paint);
        }
        let gap = slice.gap.filter(|gap| !gap.is_empty());
        let within = gap.map(|gap| border::without(area.rect, Rounded::square(gap)));
        let within = self.cut_to(clip.0, clip.1, within.into_iter().collect());
        self.put_drawn((clip.0, within), borders.shapes(area));
    }

    /// The sides of a border or of an outline.
    pub(crate) fn put_drawn(&mut self, (space, within): In, drawn: border::Drawn) {
        let within = self.cut_to(space, within, drawn.clips);
        // The layer of a group is around those of the groups before it.
        let mut spaces = vec![space; drawn.groups.len()];
        let mut around = space;
        for (at, group) in drawn.groups.iter().enumerate().rev() {
            if let Some(opacity) = group.layer {
                around = self.faded(around, within, opacity);
                self.isolate(around.group);
            }
            spaces[at] = around;
        }
        for (space, group) in spaces.into_iter().zip(drawn.groups) {
            for fill in group.fills {
                let within = self.cut_to(space, within, fill.clips);
                self.put((space, within), fill.shape, fill.color);
            }
        }
    }

    /// The clip that is all of these in the one that is there.
    fn cut_to(&mut self, space: Space, within: Option<u32>, clips: Vec<Shape>) -> Option<u32> {
        let all = clips.into_iter();
        all.fold(within, |within, shape| self.clipped(space, within, shape))
    }

    /// The glyphs of a text, with its shadows and the lines of all decorations that it is in. `along`: its corner, how wide it is, and how
    /// far down its baseline.
    fn paint_glyphs(
        &mut self,
        (laid, found): (Laid<'_>, &Found),
        own: &Lines,
        (style, mut decoration): (&Style, Option<u32>),
        glyphs: Glyphs,
        (at, width, ascent): (Point, LayoutUnit, LayoutUnit),
        (ink, has_shadow): (Option<Color>, bool),
    ) {
        let place_in = (own.unit.space, own.unit.clip);
        let current = color(style, "color").unwrap_or([0, 0, 0, 255]);
        let (fill, line, around) = inks(style);
        let fill = ink.or(fill);
        let (mut under, mut over) = (Vec::new(), Vec::new());
        let (mut grounds, mut has_lines) = (Vec::new(), true);
        while let Some(of) = decoration {
            let of = found.decorations[of];
            decoration = of.parent.filter(|_| has_lines || of.has_ground);
            match of.kind {
                Along::Lines if has_lines => {}
                Along::Lines => continue,
                Along::Ground => {
                    grounds.push(of.shown);
                    continue;
                }
                Along::Ends => {
                    has_lines = false;
                    continue;
                }
            }
            let own = laid.boxes.shown(of.shown).style.as_deref();
            let own = own.expect("a box with a decoration has a style");
            let along = decoration::Along {
                at: [at[0].float(), at[1].float()],
                width: width.float(),
                ascent: ascent.float(),
                glyphs: &glyphs.outlines,
            };
            let [mut below, mut above] = along.lines(own, &mut self.painted.gaps);
            if let Some(ink) = ink {
                let all = below.iter_mut().chain(&mut above);
                all.for_each(|(_, color)| *color = ink);
            }
            // Those of the boxes around come first.
            under.splice(0..0, below);
            over.splice(0..0, above);
        }
        let is_line_first = word(style, "paint-order") == "stroke";
        if !grounds.is_empty() {
            // As in Chrome 159 all of it is black there, without its shadows, and one that is turned beside the box is not.
            const BLACK: Color = [0, 0, 0, 255];
            let mut all: Vec<(Shape, Paint)> = Vec::new();
            let black = |(shape, _)| (shape, Paint::Color(BLACK));
            all.extend(under.iter().cloned().map(black));
            all.extend(glyphs.clone().shapes(
                Some(BLACK),
                around.map(|width| (BLACK, width)),
                false,
            ));
            all.extend(over.iter().cloned().map(black));
            // As in Chrome 159 it is there as if nothing between it and the box were scrolled.
            let mut within = own.unit.space.transform;
            while let Some(scrolled) = found
                .scrolled
                .iter()
                .find(|of| Some(of.transform) == within)
            {
                within = scrolled.of.space.transform;
            }
            self.has_text |= self.through.takes(&grounds, within, &all);
        }
        if has_shadow {
            for (shape, paint) in shadow::of_text(style, &glyphs.outlines, current) {
                self.put_with(place_in, shape, paint);
            }
            if !is(style.named("text-shadow"), "none") {
                if !glyphs.pictures.is_empty() {
                    self.painted.gaps.insert("the shadow of a glyph in colours");
                }
                if line.is_some() {
                    self.painted
                        .gaps
                        .insert("the shadow of a line around a text");
                }
            }
        }
        let seen = |(_, color): &(Shape, Color)| color[3] > 0;
        for (line, color) in under.into_iter().filter(seen) {
            self.put(place_in, line, color);
        }
        let is_empty = glyphs.outlines.is_empty() && glyphs.pictures.is_empty();
        if fill.is_some() || line.is_some() {
            // A text with an alpha for itself would have it where glyphs overlap as well.
            self.holds(own.unit.space.group, Has::More);
            self.has_text |= !is_empty;
            for (shape, paint) in glyphs.shapes(fill, line, is_line_first) {
                self.put_with(place_in, shape, paint);
            }
        }
        for (line, color) in over.into_iter().filter(seen) {
            self.put(place_in, line, color);
        }
    }

    /// The sign at the end of a line that is cut has the style of the box whose line it is.
    fn paint_ellipsis(
        &mut self,
        page: Page<'_>,
        found: &Found,
        own: &Lines,
        line: &Line,
        faces: &mut FaceTable,
    ) {
        let (laid, unit) = (page.laid, own.unit);
        let Some(ellipsis) = &line.ellipsis else {
            return;
        };
        // An anonymous box is of the element around it.
        let shown = unit.shown(laid);
        let around = || {
            laid.boxes.shown(ShownId {
                of: shown.of,
                part: 0,
            })
        };
        let style = shown.style.as_deref().or_else(|| around().style.as_deref());
        let Some(style) = style.filter(|style| is_visible(style)) else {
            return;
        };
        let text = &laid.contents.get(unit.of).text;
        let current = color(style, "color").unwrap_or([0, 0, 0, 255]);
        let ascent = faces.metrics(text).ascent;
        let at = [
            unit.at[0] + ellipsis.left,
            unit.at[1] + line.baseline - ascent,
        ];
        let from = [at[0].float(), (at[1] + ascent).float()];
        let (drawn, _) = ellipsis::sign(faces, text, &ellipsis.text, line.is_rtl);
        let glyphs = glyphs::placed(drawn, text, page.pictures, from, current[3]);
        let along = (at, ellipsis.width, ascent);
        let of = (style, unit.decoration);
        self.paint_glyphs((laid, found), own, of, glyphs, along, (None, true));
    }

    fn paint_piece(
        &mut self,
        page: Page<'_>,
        found: &Found,
        of: PieceOf<'_>,
        faces: &mut FaceTable,
        work: &mut Work,
    ) {
        let laid = page.laid;
        let PieceOf {
            own,
            lines,
            line,
            piece,
        } = of;
        let unit = own.unit;
        let at = [unit.at[0] + piece.at[0], unit.at[1] + piece.at[1]];
        self.reaches(found, unit, pixels(at, piece.size), None);
        let place_in = (unit.space, unit.clip);
        let kids = &unit.shown(laid).kids;
        let shown = kids[piece.item as usize].expect("what is seen says how");
        let Some(style) = laid.boxes.shown(shown).style.as_deref() else {
            return;
        };
        if !is_visible(style) {
            return;
        }
        let at = [unit.at[0] + piece.at[0], unit.at[1] + piece.at[1]];
        let inline = unit.inline(laid);
        match (piece.shows, &inline.items[piece.item as usize]) {
            (Shows::Text(from, to), OfText::Text(.., text)) => {
                work.charge(u64::from(to - from));
                let ascent = faces.metrics(text).ascent;
                let place = [at[0].float(), (at[1] + ascent).float()];
                let current = color(style, "color").unwrap_or([0, 0, 0, 255]);
                let spread = lines[line].spread.as_deref();
                let drawn = |faces: &mut FaceTable, alpha: u8, part: [u32; 2]| {
                    let of = (faces, page.pictures);
                    let how = (alpha, spread, part);
                    glyphs::drawn(of, text, &inline.units, piece.units(), place, how)
                };
                let of = (style, own.decoration(piece.item));
                let glyphs = drawn(&mut *faces, current[3], [from, to]);
                let chosen = chosen_in(page, inline, (from, to));
                if chosen.is_empty() {
                    let along = (at, piece.size[0], ascent);
                    self.paint_glyphs((laid, found), own, of, glyphs, along, (None, true));
                    return;
                }
                for (shape, paint) in shadow::of_text(style, &glyphs.outlines, current) {
                    self.put_with(place_in, shape, paint);
                }
                let mut widths = Vec::new();
                faces.advances(text, &inline.units, piece.units(), &mut widths);
                if let Some(spread) = spread {
                    spread.widen(from, &mut widths);
                }
                // From the left end of the piece to a unit.
                let across = |unit: u32| {
                    let before = &widths[..(unit - from) as usize];
                    let before = LayoutUnit::of(before.iter().sum::<f32>());
                    match (unit == to, piece.is_rtl()) {
                        (true, false) => piece.size[0],
                        (true, true) => LayoutUnit::ZERO,
                        (false, false) => before,
                        (false, true) => piece.size[0] - before,
                    }
                };
                let sides = |part: [u32; 2]| {
                    let [one, other] = part.map(across);
                    [one.min(other), one.max(other)]
                };
                let ends_line = lines[line].pieces.iter().all(|of| {
                    matches!(of.shows, Shows::Inline(_) | Shows::Away)
                        || matches!(inline.items[of.item as usize], OfText::Aside(_))
                        || of.item_and_unit() <= piece.item_and_unit()
                });
                let part_of =
                    |chosen: &Chosen| [chosen.units[0].max(from), chosen.units[1].min(to)];
                for chosen in &chosen {
                    let goes_on = chosen.units[1] > to || chosen.units[1] == to && chosen.goes_on;
                    let [mut left, mut right] = sides(part_of(chosen));
                    // Where a text goes against its paragraph Chrome 159 shows no end of the line.
                    if ends_line && goes_on && piece.is_rtl() == lines[line].is_rtl {
                        let space = space_width(faces, text);
                        match lines[line].is_rtl {
                            true => left -= space,
                            false => right += space,
                        }
                    }
                    if let Some(ground) = chosen.highlight.ground {
                        let rect = match chosen.highlight.is_low {
                            true => pixels([at[0] + left, at[1]], [right - left, piece.size[1]]),
                            false => line_high(&lines[line], piece, unit.at, [left, right]),
                        };
                        self.put(place_in, Shape::Rect(rect), ground);
                    }
                }
                // Each letter has the ink of the last that has it, from one end of any to the next.
                let mut ends: Vec<u32> =
                    chosen.iter().flat_map(part_of).chain([from, to]).collect();
                ends.sort_unstable();
                ends.dedup();
                for ends in ends.windows(2) {
                    let part = [ends[0], ends[1]];
                    let has =
                        |chosen: &&Chosen| chosen.units[0] <= part[0] && part[1] <= chosen.units[1];
                    let ink = chosen.iter().rev().find(has);
                    let ink = ink.and_then(|chosen| chosen.highlight.ink);
                    let alpha = ink.unwrap_or(current)[3];
                    let glyphs = drawn(&mut *faces, alpha, part);
                    let [left, right] = sides(part);
                    let along = ([at[0] + left, at[1]], right - left, ascent);
                    self.paint_glyphs((laid, found), own, of, glyphs, along, (ink, false));
                }
                // StyleableMarkerPainter::PaintUnderline: a pixel less at each end, so that two parts are seen as two.
                for chosen in chosen.iter().filter(|of| of.highlight.line != 0) {
                    let [left, right] = sides(part_of(chosen)).map(LayoutUnit::float);
                    let metrics = faces.metrics(text);
                    let zoom = laid.contents.get(unit.of).style.zoom.get();
                    let thin = zoom.trunc().max(1.0);
                    let thick = (f32::from(chosen.highlight.line) * zoom).trunc();
                    let is_room = metrics.descent.float() >= thick;
                    let high = if is_room { thick.max(thin) } else { thin };
                    let below = (metrics.ascent + metrics.descent).float().trunc();
                    let below = at[1].float() + below;
                    let ends = [left + 1.0, right - 1.0].map(|side| at[0].float() + side);
                    let rect = Rect::new(ends[0], below - high, ends[1], below);
                    if rect.right > rect.left {
                        self.put(place_in, Shape::Rect(rect), current);
                    }
                }
            }
            (Shows::Hyphen(_), OfText::Text(.., text)) => {
                let ascent = faces.metrics(text).ascent;
                let from = [at[0].float(), (at[1] + ascent).float()];
                let current = color(style, "color").unwrap_or([0, 0, 0, 255]);
                let said = stops::hyphen(text, faces);
                let (drawn, _) = faces.line(text, &said);
                let glyphs = glyphs::placed(drawn, text, page.pictures, from, current[3]);
                let along = (at, piece.size[0], ascent);
                let of = (style, own.decoration(piece.item));
                self.paint_glyphs((laid, found), own, of, glyphs, along, (None, true));
            }
            // The part of a line that ends there.
            (Shows::Text(from, to), OfText::Break(_)) => {
                let chosen = chosen_in(page, inline, (from, to.max(from + 1)));
                if let Some(ground) = chosen.last().and_then(|chosen| chosen.highlight.ground) {
                    let space = space_width(faces, &laid.contents.get(unit.of).text);
                    let sides = match lines[line].is_rtl {
                        true => [LayoutUnit::ZERO - space, LayoutUnit::ZERO],
                        false => [LayoutUnit::ZERO, space],
                    };
                    let rect = line_high(&lines[line], piece, unit.at, sides);
                    self.put(place_in, Shape::Rect(rect), ground);
                }
            }
            (Shows::Text(..), OfText::Mark(mark, text)) => {
                let of = lists::place(*mark, faces.metrics(text), text.font.size.get());
                // PhysicalBoxRect: a line of text begins at a whole pixel of the screen.
                let place = [at[0] + of[0][0], at[1].round() + of[0][1]];
                if let Some(color) = color(style, "color") {
                    let shape = marks::shape(*mark, place, of[1], text.is_rtl);
                    self.put(place_in, shape, color);
                }
            }
            (Shows::Inline(ends), _) => {
                // CSS 2 §9.2.1.1: a block breaks the inline boxes around it, which have no part beside it.
                let mut beside = lines[line]
                    .pieces
                    .iter()
                    .map(|of| &inline.items[of.item as usize]);
                if beside.any(|item| matches!(item, OfText::Block(_))) {
                    return;
                }
                let padding = ["top", "right", "bottom", "left"].map(|side| {
                    let of = style.named(&format!("padding-{side}")).number();
                    of.map_or(0.0, |(width, _)| width as f32)
                });
                let of = (style, page);
                let has_image = !is(style.named("background-image"), "none");
                let beside = match has_image && ends != [true; 2] {
                    true => widths_beside(lines, piece),
                    false => [LayoutUnit::ZERO; 2],
                };
                let beside = match has(style, "direction", "rtl") {
                    true => [beside[1], beside[0]],
                    false => beside,
                };
                let slice = Slice {
                    ends,
                    beside,
                    gap: None,
                };
                self.through.goes_on(shown);
                let attached = Attached {
                    scrolled: None,
                    texts: Some(shown),
                    ..self.attached(laid, found, unit, style)
                };
                self.paint_box(
                    of,
                    ([at, piece.size], padding, None),
                    place_in,
                    (slice, false),
                    attached,
                );
            }
            _ => unreachable!("a text is of an item that is one"),
        }
    }
}

/// What is found of these units of some lines, and then what is selected.
fn chosen_in(page: Page<'_>, inline: &Inline, (from, to): (u32, u32)) -> Vec<Chosen> {
    let all = page.selected.map(|selected| selected.of_lines(inline));
    let of = |all: InLines| {
        // They stand in order, and none in another.
        let first = all.partition_point(|of| of.units[1] <= from);
        let all = all[first..].iter().take_while(|of| of.units[0] < to);
        all.copied().collect::<Vec<Chosen>>()
    };
    all.into_iter().flatten().flatten().flat_map(of).collect()
}

/// How wide the end of a line is that is selected.
fn space_width(faces: &mut FaceTable, style: &TextStyle) -> LayoutUnit {
    let mut width = Vec::new();
    faces.advances(style, &[0x20], Units::is_from_left(0..1), &mut width);
    LayoutUnit::of(width.iter().sum())
}

/// The ground of what is selected in a piece, from one place in it to the other: as high as the line, and as the piece where that is more.
fn line_high(line: &Line, piece: &Piece, at: Point, [left, right]: [LayoutUnit; 2]) -> Rect {
    let top = line.top.min(piece.at[1]);
    let bottom = (line.top + line.height).max(piece.at[1] + piece.size[1]);
    let corner = [at[0] + piece.at[0] + left, at[1] + top];
    pixels(corner, [right - left, bottom - top])
}
