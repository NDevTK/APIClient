//! What of a picture moves in the window together, from its own tiles, which the window puts together (docs/renderer-design.md §12). What is
//! fixed in the window (css-position-3 §2.1), what is in a box that scrolls or sticks, and an element whose transform or opacity an animation changes
//! have a layer of their own. What is painted behind something of another layer goes with its own below that, unless the two may lie over
//! each other, as in Blink's PaintArtifactCompositor. The box of a frame whose document another renderer has is a layer of its own as well.
//!
//! What takes more of the window than a frame may is drawn with fewer, and then as one picture with all below it, drawn anew at each scroll.
//!
//! A group with an opacity that has such a frame beside other things is as many layers, which the window puts together before they are seen as far as
//! that says. One that is there for the blending of something in it alone, as that around a page with `mix-blend-mode` is, is none here where it has
//! things that move apart. Another that has things of two grounds makes one picture of all, as does what blends with something of another layer.
//!
//! Residual. Not covered: a box that scrolls in a transform, in a group, or in a round box that cuts it off; one that sticks in a transform or in
//! another that does, in a group with something else, or cut off by a box that it scrolls by; and a frame of another renderer in a group with
//! filters, a mode or a backdrop, or in two groups. The next diff builds: a transform and what cuts a box off as grounds of their own. Absence
//! shows as: a header that jumps back as a page is scrolled whose scripts keep it from drawing.

use apiclient_messages::picture::{
    Area, COVERED, FILTERED, GROUP, Ground, Held, LAYERS, Number, SCROLLERS, STEPS, STICKIES,
    Sticky, TILE, covers,
};
use raster::filter::Filter;
use raster::list::{Elsewhere, List, Node, Part, Place, Run, Shape};
use raster::matrix::Matrix;
use raster::path::Rect;
use renderer_solver::{ScrollArea, Sticks};
use std::ops::Range;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Layer {
    pub on: Ground,
    /// Those of the picture's runs that it has.
    pub runs: Range<usize>,
    /// The group whose backdrop is all that they are, where there is something below it that moves by itself.
    pub backdrop: Option<u32>,
    /// The group whose opacity is the layer's, which the list has at 1.
    pub fades: Option<u32>,
    /// The picture that it shows, where that is another process's: it has one run, of a `Paint::Place`.
    pub shows: Option<Elsewhere>,
}

/// A box that scrolls with layers of its own.
#[derive(Clone, PartialEq, Debug)]
pub struct Scroller {
    /// Its place among the areas, and the transform of what is in it.
    pub area: usize,
    pub transform: u32,
    pub on: Ground,
    /// Where it shows what is in it, on its ground, and what is left of that by what cuts it off, whose corners are so far round.
    pub port: Rect,
    pub cut: Rect,
    pub corners: [f32; 4],
}

/// What sticks with layers of its own: by which each is moved, and the transforms that this moves, more than one where several boxes stick as
/// one does.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Stuck {
    pub all: Vec<Sticky>,
    pub transforms: Vec<(u32, u32)>,
}

impl Stuck {
    pub fn of(&self, transform: u32) -> Option<u32> {
        let mut all = self.transforms.iter();
        all.find(|of| of.0 == transform).map(|of| of.1)
    }
}

/// The layers of a picture, from below.
#[derive(Clone, PartialEq, Debug)]
pub struct Layers {
    pub all: Vec<Layer>,
    pub scrollers: Vec<Scroller>,
    pub stuck: Stuck,
    /// The groups that are several layers, whose opacity is the window's, which the list has at 1.
    pub groups: Vec<(u32, Range<usize>)>,
    /// The first has things of both kinds and stands still: it is the page as it is scrolled, and another where it is scrolled further.
    pub is_flat: bool,
}

/// How many animations have a layer at most, each of which may be anywhere in the window. A placeholder, measured on no real site: what is
/// beyond them is drawn with what is below it.
const ANIMATED: usize = 4;

/// How many frames show pictures of other renderers at most. A placeholder as `ANIMATED` is: those beyond them are empty.
const EMBEDS: usize = 20;

/// What a picture says of what moves in it. The numbers are those of transforms and groups.
#[derive(Clone, Copy)]
pub struct Moving<'a> {
    /// How large the window is that shows it.
    pub window: [u32; 2],
    /// The transform that all is in which does not go by.
    pub still: Node,
    pub areas: &'a [ScrollArea],
    /// Of what is animated.
    pub moving: &'a [[Node; 2]],
    pub stuck: &'a [Sticks],
}

/// Where what is in a transform may be on the page while nothing is painted.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Extent {
    /// Where it is now.
    Own,
    /// So far from there at the least and at the most.
    Slides([[f32; 2]; 2]),
    /// In the box that scrolls it.
    In(Rect),
    Anywhere,
}

/// What moves a run: its ground, and which of the animations.
type Kind = (Ground, Option<usize>);

/// What is drawn as one, with nothing of another layer between.
struct Row {
    runs: Range<usize>,
    kind: Kind,
    /// The first group around it that is several layers, if that is one, and the first in that, or of all.
    within: Node,
    root: Node,
    /// Where it may be on the page, or none for anywhere, and where it is on its ground.
    around: Option<Rect>,
    takes: Option<Rect>,
    /// It is laid on what is below it in another way than over that.
    blends: bool,
    /// See `Layer`.
    shows: Option<Elsewhere>,
}

struct Making {
    layer: Layer,
    kind: Kind,
    within: Node,
    rows: Vec<usize>,
    /// Where something of it may be, or none for anywhere.
    around: Option<Vec<Rect>>,
    takes: Option<Rect>,
}

/// So many rectangles are looked at for a layer, before it is one around all of them.
const LOOKS: usize = 64;

impl Making {
    fn has(&mut self, at: usize, row: &Row) {
        self.rows.push(at);
        self.around = match (self.around.take(), row.around) {
            (Some(mut all), Some(new)) => {
                all.push(new);
                if all.len() > LOOKS {
                    let one = all.drain(..).reduce(|one, more| one.with(more));
                    all.extend(one);
                }
                Some(all)
            }
            _ => None,
        };
        self.takes = match self.rows.len() {
            1 => row.takes,
            _ => self.takes.zip(row.takes).map(|(a, b)| a.with(b)),
        };
    }

    /// How many pixels it covers in a window at most.
    fn covers(
        &self,
        list: &List,
        (scrollers, stuck): (&[Scroller], &[Sticky]),
        window: [u32; 2],
    ) -> u64 {
        if self.layer.shows.is_some() {
            return covers_as(list, &list.runs[self.layer.runs.start], window);
        }
        let all = self.takes.map(|one| {
            let tile = TILE as f32;
            let count = |from: f32, to: f32| match under(&self.layer.on, stuck) {
                Ground::Page => ((to / tile).ceil() - (from / tile).floor()).max(0.0) as usize,
                // It may lie across the edge of a tile more wherever it is.
                _ => ((to - from).max(0.0) / tile) as usize + 2,
            };
            count(one.left, one.right).saturating_mul(count(one.top, one.bottom))
        });
        let cut = match *under(&self.layer.on, stuck) {
            Ground::Window | Ground::Page | Ground::Sticky { .. } => None,
            Ground::Scroller { at } => Some(area(scrollers[at as usize].cut)),
        };
        covers(all.unwrap_or(usize::MAX), cut.as_ref(), window)
    }

    fn may_meet(&self, row: &Row) -> bool {
        match (&self.around, row.around) {
            (Some(all), Some(new)) => all.iter().any(|of| meets(*of, new)),
            _ => true,
        }
    }
}

/// What a ground is on that sticks, or itself.
pub fn under<'a>(on: &'a Ground, stuck: &'a [Sticky]) -> &'a Ground {
    match on {
        Ground::Sticky { at } => &stuck[*at as usize].on,
        on => on,
    }
}

/// How many pixels the picture in the box of a frame covers in a window at most.
fn covers_as(list: &List, run: &Run, window: [u32; 2]) -> u64 {
    let Shape::Rect(of) = &run.part[0].shape else {
        return u64::MAX;
    };
    let of = list.matrix(run.place.transform).bounds(*of);
    let sides = [of.right - of.left, of.bottom - of.top];
    let sides = [0, 1].map(|axis: usize| u64::from(window[axis]).min(sides[axis].max(0.0) as u64));
    sides[0] * sides[1]
}

/// A rectangle as the window has it.
pub fn area(of: Rect) -> Area {
    let side = |v: f32| v.max(0.0).round() as u32;
    Area {
        left: side(of.left),
        top: side(of.top),
        right: side(of.right),
        bottom: side(of.bottom),
    }
}

fn meets(a: Rect, b: Rect) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

/// The groups in no other that say nothing of all that is in them, but that it blends with nothing below, and that have things which move apart.
fn open(list: &List, of: Moving<'_>) -> Vec<bool> {
    let is_mover = |at: &u32| {
        let is = |own: Node| own == Some(*at);
        is(of.still)
            || of.areas.iter().any(|of| of.transform == *at)
            || of.stuck.iter().any(|of| of.transform == *at)
            || of.moving.iter().any(|[own, _]| is(*own))
    };
    let mut by: Vec<Node> = Vec::with_capacity(list.transforms.len());
    for (number, own) in (0..).zip(&list.transforms) {
        let around = own.parent.and_then(|parent| by[parent as usize]);
        by.push(is_mover(&number).then_some(number).or(around));
    }
    let none = vec![false; list.groups.len()];
    let whole = roots(list, &none);
    let mut first: Vec<Option<Node>> = vec![None; list.groups.len()];
    let mut open = none;
    for Run { place, .. } in list.runs.iter() {
        let Some(root) = root(&whole, *place) else {
            continue;
        };
        let by = seen_in(list, *place).and_then(|at| by[at as usize]);
        open[root as usize] |= *first[root as usize].get_or_insert(by) != by;
    }
    let fades = |group: u32| of.moving.iter().any(|[_, own]| *own == Some(group));
    for (group, open) in (0..).zip(&mut open) {
        let own = &list.groups[group as usize];
        *open &= is_plain(list, group) && own.opacity == 1.0 && own.clip.is_none();
        *open &= !fades(group);
    }
    open
}

/// The first group around each, but for those that are `open`.
fn roots(list: &List, open: &[bool]) -> Vec<Node> {
    let mut roots: Vec<Node> = Vec::with_capacity(list.groups.len());
    for (number, of) in list.groups.iter().enumerate() {
        let around = of.parent.and_then(|parent| roots[parent as usize]);
        roots.push(around.or((!open[number]).then_some(number as u32)));
    }
    roots
}

fn root(roots: &[Node], of: Place) -> Node {
    roots[of.group? as usize]
}

/// The transforms from one to the first that it is in.
fn chain(list: &List, from: Node) -> impl Iterator<Item = u32> + '_ {
    std::iter::successors(from, |at| list.transforms[*at as usize].parent)
}

/// The transform that moves what is in a place: that around the outermost plane that is drawn flat first, for what is in one.
fn seen_in(list: &List, of: Place) -> Node {
    let groups = std::iter::successors(of.group, |at| list.groups[*at as usize].parent);
    let planes = groups.filter_map(|at| {
        let filters = list.groups[at as usize].filters.as_ref()?;
        let is_plane = |step: &Filter| matches!(step, Filter::Plane(_));
        filters
            .steps
            .iter()
            .any(is_plane)
            .then_some(filters.transform)
    });
    planes.last().unwrap_or(of.transform)
}

/// Those of the page's transforms by which the window moves layers, as they are found: each behind the one that it is in.
struct Grounds<'a> {
    list: &'a List,
    of: Moving<'a>,
    roots: &'a [Node],
    scrollers: Vec<Scroller>,
    stuck: Stuck,
}

/// The boxes that scroll whose layers the window can move and cut, and of those that stick so many of the first.
fn grounds(list: &List, of: Moving<'_>, roots: &[Node], sticks: usize) -> (Vec<Scroller>, Stuck) {
    let mut grounds = Grounds {
        list,
        of,
        roots,
        scrollers: Vec::new(),
        stuck: Stuck::default(),
    };
    let areas = of.areas.iter().enumerate();
    let areas = areas.map(|(at, area)| (area.transform, Ok(at)));
    let mut all: Vec<(u32, Result<usize, &Sticks>)> = areas.collect();
    let stuck = of.stuck.iter().take(sticks);
    all.extend(stuck.map(|of| (of.transform, Err(of))));
    all.sort_by_key(|(transform, _)| *transform);
    for (_, own) in all {
        match own {
            Ok(area) => grounds.scrolls(area),
            Err(own) => grounds.sticks(own),
        }
    }
    (grounds.scrollers, grounds.stuck)
}

impl Grounds<'_> {
    /// The ground whose space a transform makes, the clip that is all of it, and where it begins in the space of what is on it.
    fn made_by(&self, transform: Node) -> Option<(Ground, Node, [f32; 2])> {
        let Some(own) = transform else {
            return Some((Ground::Page, None, [0.0; 2]));
        };
        if transform == self.of.still {
            return Some((Ground::Window, None, [0.0; 2]));
        }
        if let Some(at) = self.stuck.of(own) {
            let whole = match self.stuck.all[at as usize].on {
                Ground::Scroller { at } => {
                    self.made_by(Some(self.scrollers[at as usize].transform))
                }
                _ => self.made_by(None),
            };
            let (_, whole, origin) = whole.expect("it is on one");
            return Some((Ground::Sticky { at }, whole, origin));
        }
        let at = self.scrollers.iter().position(|of| of.transform == own)?;
        let of = &self.of.areas[self.scrollers[at].area];
        Some((
            Ground::Scroller { at: at as u32 },
            Some(of.clip),
            origin(of),
        ))
    }

    /// Whether what is in the transform is in no group with something that is not.
    fn is_whole(&self, transform: u32) -> bool {
        let is_in = |of: Place| chain(self.list, seen_in(self.list, of)).any(|at| at == transform);
        let own = self.list.runs.iter().map(|run| run.place);
        let own = own.filter(|of| is_in(*of));
        let mut groups: Vec<u32> = own.filter_map(|of| root(self.roots, of)).collect();
        groups.sort_unstable();
        groups.dedup();
        let is_of =
            |of: Place| root(self.roots, of).is_some_and(|of| groups.binary_search(&of).is_ok());
        let mut all = self.list.runs.iter().map(|run| run.place);
        groups.is_empty() || all.all(|of| !is_of(of) || is_in(of))
    }

    /// Whether nothing cuts off what is in the transform that is not in it as well, but for the clip `whole`.
    fn is_uncut(&self, transform: u32, whole: Node) -> bool {
        let is_in = |of: Node| chain(self.list, of).any(|at| at == transform);
        let mut known = vec![None; self.list.clips.len()];
        let mut is_free = |from: Node| {
            let clips = std::iter::successors(from, |at| self.list.clips[*at as usize].parent);
            let mut first = clips.skip_while(|at| {
                let own = known[*at as usize]
                    .get_or_insert_with(|| is_in(self.list.clips[*at as usize].transform));
                *own
            });
            first.next() == whole
        };
        let mut last = None;
        self.list.runs.iter().all(|run| {
            let of = run.place;
            if last.replace(of) == Some(of) || !is_in(seen_in(self.list, of)) {
                return true;
            }
            // What cuts things in a plane that is drawn flat is in that.
            let own = (seen_in(self.list, of) == of.transform).then_some(of.clip);
            let groups =
                std::iter::successors(of.group, |at| self.list.groups[*at as usize].parent);
            let mut cuts = groups.filter_map(|at| self.list.groups[at as usize].clip);
            own.is_none_or(&mut is_free) && cuts.all(|of| is_free(Some(of)))
        })
    }

    fn sticks(&mut self, own: &Sticks) {
        let parent = self.list.transforms[own.transform as usize].parent;
        let Some((on, whole, _)) = self.made_by(parent) else {
            return;
        };
        let is_by = match on {
            Ground::Page => own.by.is_none(),
            Ground::Scroller { .. } => own.by == parent,
            Ground::Window | Ground::Sticky { .. } => false,
        };
        if !is_by || !self.is_whole(own.transform) || !self.is_uncut(own.transform, whole) {
            return;
        }
        // What scrolls it says how far from where all that is in it begins.
        let from = match on {
            Ground::Scroller { at } => self.of.areas[self.scrollers[at as usize].area].first,
            _ => [0.0; 2],
        };
        let [across, down] = [0, 1].map(|axis: usize| {
            let further = |[over, room]: [f64; 2]| {
                [over + f64::from(from[axis]), room].map(|at| Number(at as f32))
            };
            let [end, start] = own.held[axis].map(|of| of.map(further));
            Held { end, start }
        });
        let new = Sticky { on, across, down };
        let at = self.stuck.all.iter().position(|of| *of == new);
        if at.is_none() && self.stuck.all.len() == STICKIES {
            return;
        }
        let at = at.unwrap_or_else(|| {
            self.stuck.all.push(new);
            self.stuck.all.len() - 1
        });
        self.stuck.transforms.push((own.transform, at as u32));
    }

    fn scrolls(&mut self, number: usize) {
        let (list, area) = (self.list, &self.of.areas[number]);
        let parent = list.transforms[area.transform as usize].parent;
        let Some((on, whole, [x, y])) = self.made_by(parent) else {
            return;
        };
        let Some(corners) = area.corners.filter(|_| self.scrollers.len() < SCROLLERS) else {
            return;
        };
        // What cuts the box off on its ground, each of it a rectangle.
        let (mut cut, mut is_cut) = (area.port, false);
        let mut next = list.clips[area.clip as usize].parent;
        while next != whole
            && let Some(at) = next
        {
            let clip = &list.clips[at as usize];
            let Shape::Rect(shape) = &clip.shape else {
                break;
            };
            if clip.transform != parent {
                break;
            }
            let less = cut.meet(*shape);
            is_cut |= less != cut;
            (cut, next) = (less, clip.parent);
        }
        let is_square = corners == [0.0; 4];
        let moved = |of: Rect| Rect::new(of.left - x, of.top - y, of.right - x, of.bottom - y);
        let port = moved(area.port);
        // One that begins before its ground is seen in part, and few are.
        let is_ahead = port.left < 0.0 || port.top < 0.0;
        if next != whole || is_cut && !is_square || is_ahead || cut.is_empty() {
            return;
        }
        if !self.is_whole(area.transform) {
            return;
        }
        self.scrollers.push(Scroller {
            area: number,
            transform: area.transform,
            on,
            port,
            cut: moved(cut),
            corners,
        });
    }
}

/// Where all that is in a box that scrolls begins, in the space of the box.
pub fn origin(of: &ScrollArea) -> [f32; 2] {
    [of.port.left + of.first[0], of.port.top + of.first[1]]
}

/// What moves what is in each transform, and where it may be.
fn kinds(
    list: &List,
    of: Moving<'_>,
    (scrollers, stuck): (&[Scroller], &Stuck),
) -> Vec<(Kind, Extent)> {
    let mut all: Vec<(Kind, Extent)> = Vec::with_capacity(list.transforms.len());
    for (number, own) in (0..).zip(&list.transforms) {
        let ((on, moves), around) = match own.parent {
            Some(parent) => all[parent as usize].clone(),
            None => ((Ground::Page, None), Extent::Own),
        };
        let area = of.areas.iter().find(|area| area.transform == number);
        let scroller = scrollers.iter().position(|of| of.transform == number);
        let is_moving = of.moving.iter().position(|[own, _]| *own == Some(number));
        let sticky = stuck.of(number);
        let on = match scroller {
            Some(at) => Ground::Scroller { at: at as u32 },
            None if sticky.is_some() => Ground::Sticky {
                at: sticky.expect("it has a place"),
            },
            None if of.still == Some(number) => Ground::Window,
            None => on,
        };
        let around = match around {
            _ if on == Ground::Window || is_moving.is_some() => Extent::Anywhere,
            Extent::Own if let Some(at) = sticky => {
                let own = &stuck.all[at as usize];
                let is = [own_shift(list, number, 0), own_shift(list, number, 1)];
                let reach = [own.across.reach(), own.down.reach()];
                Extent::Slides(
                    [0, 1].map(|end| [0, 1].map(|axis: usize| reach[axis][end] as f32 - is[axis])),
                )
            }
            around if sticky.is_none() && of.stuck.iter().any(|of| of.transform == number) => {
                match around {
                    Extent::In(port) => Extent::In(port),
                    _ => Extent::Anywhere,
                }
            }
            Extent::Own | Extent::Slides(_) if let Some(area) = area => {
                let port = raster::path::Path::rect(area.port).mapped(&list.matrix(own.parent));
                let port = port.bounds().map(|port| slid(port, &around));
                port.map_or(Extent::Anywhere, Extent::In)
            }
            around => around,
        };
        all.push(((on, moves.or(is_moving)), around));
    }
    all
}

/// How far the transform of what sticks has moved it.
fn own_shift(list: &List, transform: u32, axis: usize) -> f32 {
    let own = &list.transforms[transform as usize].matrix;
    [own.e, own.f][axis]
}

/// All that something that is there now may be in.
fn slid(of: Rect, extent: &Extent) -> Rect {
    let Extent::Slides([[left, top], [right, bottom]]) = extent else {
        return of;
    };
    Rect::new(
        of.left + left,
        of.top + top,
        of.right + right,
        of.bottom + bottom,
    )
}

/// `bounds`: where a run is on the page now, or none for one that may be anywhere. `cost`: what the backdrop of a group costs the window.
pub fn layers(
    list: &mut List,
    of: Moving<'_>,
    bounds: &[Option<Rect>],
    cost: impl Fn(&List, u32) -> u64,
) -> Layers {
    let roots = roots(list, &open(list, of));
    let of = Moving {
        moving: &of.moving[..of.moving.len().min(ANIMATED)],
        ..of
    };
    let nothing = Moving {
        areas: &[],
        moving: &[],
        ..of
    };
    // With what moves by itself and with what sticks, then with fewer of each: a page's head is the first of the latter as a rule.
    const FEW: usize = 3;
    let (moves, sticks) = (!of.moving.is_empty(), of.stuck.len());
    let few = sticks.min(FEW);
    let tries = [
        (moves, sticks),
        (moves, few),
        (false, sticks),
        (false, few),
        (moves, 0),
        (false, 0),
    ];
    let count = if moves || sticks > 0 || !of.areas.is_empty() {
        tries.len()
    } else {
        0
    };
    let is_first = |at: &usize| !tries[..*at].contains(&tries[*at]);
    let made = (0..count).filter(is_first).find_map(|at| {
        let (moves, sticks) = tries[at];
        let of = if moves {
            of
        } else {
            Moving { moving: &[], ..of }
        };
        let grounds = grounds(list, of, &roots, sticks);
        let made = layered(list, of, grounds, (&roots, bounds), &cost);
        (!made.0.is_flat).then_some(made)
    });
    let none = || (Vec::new(), Stuck::default());
    let (made, order) =
        made.unwrap_or_else(|| layered(list, nothing, none(), (&roots, bounds), &cost));
    if let Some(order) = order {
        let next = |at: usize| list.runs[at].clone();
        list.runs = order.into_iter().map(next).collect();
    }
    for scroller in &made.scrollers {
        let area = &of.areas[scroller.area];
        let [x, y] = origin(area);
        let own = &mut list.transforms[scroller.transform as usize];
        (own.parent, own.matrix) = (None, Matrix::shift(-x, -y));
        // The window cuts it.
        const FAR: f32 = 1e7;
        let own = &mut list.clips[area.clip as usize];
        (own.parent, own.transform) = (None, None);
        own.shape = Shape::Rect(Rect::new(-FAR, -FAR, FAR, FAR));
    }
    for (transform, _) in &made.stuck.transforms {
        list.transforms[*transform as usize].matrix = Matrix::IDENTITY;
    }
    let faded = made.all.iter().filter_map(|layer| layer.fades);
    for group in faded.chain(made.groups.iter().map(|of| of.0)) {
        list.groups[group as usize].opacity = 1.0;
    }
    for layer in made.all.iter().filter(|layer| layer.shows.is_none()) {
        // Nothing is seen of a picture that has no layer.
        for run in &mut list.runs[layer.runs.clone()] {
            if run.part.shows().is_some() {
                run.part = Part::default().into();
            }
        }
    }
    made
}

/// Whether nothing but an opacity makes a group of it, which the window can have.
fn is_plain(list: &List, group: u32) -> bool {
    let own = &list.groups[group as usize];
    own.filters.is_none()
        && own.backdrop.is_none()
        && !own.is_light
        && !own.begins_below
        && own.mode == raster::mode::Mode::SrcOver
}

/// The groups that are in no other and have the picture of another renderer beside something else.
fn shared(list: &List, roots: &[Node]) -> Vec<bool> {
    let (mut has, mut count) = (vec![false; list.groups.len()], vec![0; list.groups.len()]);
    for Run { place, part } in list.runs.iter() {
        let Some(root) = root(roots, *place) else {
            continue;
        };
        count[root as usize] += part.len();
        let is_there = part.shows().is_some() && place.group == Some(root);
        has[root as usize] |= is_there && is_plain(list, root);
    }
    let all = has.into_iter().zip(count);
    all.map(|(has, count)| has && count > 1).collect()
}

/// The layers, and the order of the runs by which each has a row of them, where that is another.
fn layered(
    list: &List,
    of: Moving<'_>,
    grounds: (Vec<Scroller>, Stuck),
    known: (&[Node], &[Option<Rect>]),
    cost: impl Fn(&List, u32) -> u64,
) -> (Layers, Option<Vec<usize>>) {
    let mut shared = shared(list, known.0);
    let made = layered_by(list, of, grounds.clone(), known, &cost, &shared);
    if !made.0.is_flat || !shared.contains(&true) {
        return made;
    }
    // What is one picture has all of a group.
    shared.fill(false);
    layered_by(list, of, grounds, known, &cost, &shared)
}

fn layered_by(
    list: &List,
    of: Moving<'_>,
    (scrollers, stuck): (Vec<Scroller>, Stuck),
    (roots, bounds): (&[Node], &[Option<Rect>]),
    cost: impl Fn(&List, u32) -> u64,
    shared: &[bool],
) -> (Layers, Option<Vec<usize>>) {
    let kinds = kinds(list, of, (&scrollers, &stuck));
    let kind = |of: Place| match seen_in(list, of) {
        Some(at) => kinds[at as usize].clone(),
        None => ((Ground::Page, None), Extent::Own),
    };
    let (mut rows, mut is_mixed): (Vec<Row>, bool) = (Vec::new(), false);
    for (number, Run { place, part }) in list.runs.iter().enumerate() {
        let (mut kind, extent) = kind(*place);
        let root = root(roots, *place);
        if let Some(root) = root {
            let is_it = |[_, group]: &[Node; 2]| *group == Some(root);
            kind.1 = kind.1.or(of.moving.iter().position(is_it));
        }
        let within = root.filter(|root| shared[*root as usize]);
        let parent = |at: &u32| list.groups[*at as usize].parent;
        let root = match within {
            Some(_) => std::iter::successors(place.group, parent).find(|at| parent(at) == within),
            None => root,
        };
        // What is blurred reaches further than it is.
        let mut groups = std::iter::successors(place.group, |at| list.groups[*at as usize].parent);
        let is_wider = groups.any(|at| {
            let own = &list.groups[at as usize];
            own.filters.is_some() || own.backdrop.is_some()
        });
        let around = match extent {
            _ if kind.1.is_some() || is_wider => None,
            Extent::Own => bounds[number],
            Extent::Slides(_) => bounds[number].map(|of| slid(of, &extent)),
            Extent::In(port) => Some(port),
            Extent::Anywhere => None,
        };
        let takes = match (&kind.0, around) {
            (Ground::Sticky { at }, Some(_)) if extent != Extent::Own => {
                let by = stuck.transforms.iter().find(|of| of.1 == *at);
                let by = by.map(|of| list.transforms[of.0 as usize].matrix);
                let [x, y] = by.map_or([0.0; 2], |by| [by.e, by.f]);
                bounds[number]
                    .map(|of| Rect::new(of.left - x, of.top - y, of.right - x, of.bottom - y))
            }
            _ => around,
        };
        match rows.last_mut() {
            // All of a group goes with what is first in it.
            Some(last) if root.is_some() && last.root == root && last.within == within => {
                is_mixed |= last.kind.0 != kind.0;
                last.runs.end = number + 1;
                last.shows = None;
                last.around = last.around.zip(around).map(|(a, b)| a.with(b));
                last.takes = last.takes.zip(takes).map(|(a, b)| a.with(b));
            }
            _ => rows.push(Row {
                runs: number..number + 1,
                kind,
                within,
                root,
                around,
                takes,
                blends: match root {
                    Some(root) => {
                        let own = &list.groups[root as usize];
                        own.parent.is_some() && own.mode != raster::mode::Mode::SrcOver
                    }
                    None => part
                        .iter()
                        .any(|item| item.mode != raster::mode::Mode::SrcOver),
                },
                shows: part.shows(),
            }),
        }
    }
    let has_backdrop = |group: &u32| list.groups[*group as usize].backdrop.is_some();
    let fits = |group: u32| {
        let own = list.groups[group as usize].backdrop.as_ref();
        own.is_some_and(|own| {
            let steps = &own.filters.steps;
            steps.len() <= STEPS && steps.iter().all(Filter::is_function)
        })
    };
    let is_plain = |group: &u32| is_plain(list, *group);
    let fades = |row: &Row| {
        let [_, group] = of.moving[row.kind.1?];
        group.filter(|_| group == row.root).filter(is_plain)
    };
    // The picture of another renderer is in no group, or alone in one that the window fades.
    let mut left = EMBEDS;
    for row in rows.iter_mut().filter(|row| row.shows.is_some()) {
        let group = list.runs[row.runs.start].place.group;
        let is_alone = row
            .root
            .is_none_or(|root| is_plain(&root) && group == Some(root));
        if !is_alone || left == 0 {
            row.shows = None;
            continue;
        }
        left -= 1;
    }
    let making = |kind: &Kind, within: Node, backdrop: Option<u32>, fades: Option<u32>| Making {
        within,
        layer: Layer {
            on: kind.0.clone(),
            runs: 0..0,
            backdrop,
            fades,
            shows: None,
        },
        kind: kind.clone(),
        rows: Vec::new(),
        around: Some(Vec::new()),
        takes: Some(Rect::default()),
    };
    let window = u64::from(of.window[0]) * u64::from(of.window[1]);
    let covered = |all: &[Making]| {
        let own = all.iter();
        let own = own.map(|layer| layer.covers(list, (&scrollers, &stuck.all), of.window));
        let mut groups: Vec<u32> = all.iter().filter_map(|of| of.within).collect();
        groups.dedup();
        own.sum::<u64>() + groups.len() as u64 * window * GROUP
    };
    let (mut is_flat, mut spent) = (false, 0);
    let mut all = vec![making(&(Ground::Page, None), None, None, None)];
    for (number, row) in rows.iter().enumerate() {
        // What is below it is in the same picture where there is one layer that moves with it.
        let is_apart = all.len() > 1 || row.kind != all[0].kind;
        let backdrop = row.root.filter(|group| is_apart && has_backdrop(group));
        if backdrop.is_none() && row.shows.is_none() {
            // The last one that it may lie over is below it, and one of its own kind above that has it.
            let mut place = None;
            for (at, of) in all.iter().enumerate().rev() {
                let is_open = of.layer.backdrop.is_none() && of.layer.shows.is_none();
                if of.kind == row.kind && of.within == row.within && is_open {
                    place = Some(at);
                    break;
                }
                if of.may_meet(row) {
                    break;
                }
            }
            let is_alone = |at: usize| !all[..at].iter().any(|of| of.may_meet(row));
            let place = place.filter(|at| !is_mixed && (!row.blends || is_alone(*at)));
            if let Some(at) = place {
                all[at].has(number, row);
                if covered(&all) <= window * COVERED {
                    continue;
                }
            }
        }
        // What it blends with is of another layer.
        let is_apart = row.blends && all.iter().any(|of| of.may_meet(row));
        let more = backdrop.map_or(0, |group| cost(list, group));
        let mut new = making(&row.kind, row.within, backdrop, fades(row));
        new.has(number, row);
        if row.shows.is_some() {
            new.layer.shows = row.shows;
            new.layer.runs = row.runs.clone();
            new.layer.fades = row.root;
        }
        // Those that are there may each cover the window by what comes to them, but the first, which is the page.
        let more_covered = covered(&all) + new.covers(list, (&scrollers, &stuck.all), of.window);
        if is_mixed
            || is_apart
            || all.len() == LAYERS as usize
            || more_covered > window * COVERED
            || backdrop.is_some_and(|of| !fits(of) || spent + more > FILTERED)
        {
            (is_flat, spent) = (true, 0);
            let mut one = making(&(Ground::Window, None), None, None, None);
            (0..=number).for_each(|at| one.rows.push(at));
            (one.around, one.takes) = (None, None);
            all = vec![one];
            continue;
        }
        spent += more;
        all.push(new);
    }
    let mut order = Vec::with_capacity(list.runs.len());
    let mut done = Vec::with_capacity(all.len());
    let mut groups: Vec<(u32, Range<usize>)> = Vec::new();
    for mut of in all {
        if let Some(group) = of.within {
            let at = done.len();
            match groups.last_mut() {
                Some((last, range)) if *last == group => range.end = at + 1,
                _ => groups.push((group, at..at + 1)),
            }
        }
        let start = order.len();
        order.extend(of.rows.iter().flat_map(|row| rows[*row].runs.clone()));
        of.layer.runs = start..order.len();
        done.push(of.layer);
    }
    let is_sorted = order.is_sorted();
    let layers = Layers {
        all: done,
        scrollers,
        stuck,
        groups,
        is_flat,
    };
    (layers, (!is_sorted).then_some(order))
}

#[cfg(test)]
mod tests {
    use super::*;
    use raster::filter::{Backdrop, Filters};
    use raster::list::{Elsewhere, Group, Item, Paint, Transform};
    use raster::matrix::Matrix;
    use raster::mode::Mode;
    use std::sync::Arc;

    fn item(transform: Option<u32>, group: Option<u32>) -> Run {
        let place = Place {
            transform,
            clip: None,
            group,
        };
        run(place, Rect::new(0.0, 0.0, 1.0, 1.0))
    }

    fn run(place: Place, at: Rect) -> Run {
        let item = Item {
            shape: Shape::Rect(at),
            paint: Paint::Color([0; 4]),
            mode: Mode::SrcOver,
        };
        let part = Arc::new(Part::from_iter([item]));
        Run { place, part }
    }

    /// Those of a list where each item may be anywhere and nothing moves but the page, against its first transform.
    fn still(list: &List, cost: u64) -> Layers {
        let of = Moving {
            window: [1000, 1000],
            still: Some(0),
            areas: &[],
            moving: &[],
            stuck: &[],
        };
        let bounds = vec![None; list.runs.len()];
        layers(&mut list.clone(), of, &bounds, |_, _| cost)
    }

    /// A page with text, a box that scrolls, one in that, text beside it, a sign that turns over the box, and text over the box.
    #[test]
    fn what_scrolls_and_what_turns_have_layers_of_their_own() {
        let shift = |parent, x, y| Transform {
            parent,
            matrix: Matrix::shift(x, y),
        };
        let clip = |parent, transform, [left, top, right, bottom]: [f32; 4]| raster::list::Clip {
            parent,
            transform,
            shape: Shape::Rect(Rect::new(left, top, right, bottom)),
        };
        let at = |transform, clip, [left, top]: [f32; 2]| {
            let place = Place {
                transform,
                clip,
                group: None,
            };
            run(place, Rect::new(left, top, left + 10.0, top + 10.0))
        };
        let mut list = List {
            transforms: vec![
                shift(None, 0.0, -30.0),
                shift(Some(0), 0.0, 0.0),
                shift(None, 0.0, 0.0),
            ],
            clips: vec![
                clip(None, None, [0.0, 0.0, 100.0, 90.0]),
                clip(Some(0), None, [10.0, 10.0, 60.0, 110.0]),
                clip(Some(1), Some(0), [10.0, 40.0, 40.0, 60.0]),
            ],
            runs: vec![
                at(None, None, [0.0, 0.0]),
                at(Some(0), Some(1), [10.0, 10.0]),
                at(Some(1), Some(2), [10.0, 40.0]),
                at(None, None, [200.0, 0.0]),
                at(Some(2), None, [30.0, 30.0]),
                at(None, None, [20.0, 20.0]),
            ]
            .into(),
            ..List::default()
        };
        let area = |transform, clip, [left, top, right, bottom]: [f32; 4]| ScrollArea {
            of: renderer_heap::Ref::of_number(u64::from(transform) + 1),
            transform,
            clip,
            port: Rect::new(left, top, right, bottom),
            corners: Some([0.0; 4]),
            first: [0.0; 2],
            size: [50.0, 500.0],
        };
        let areas = [
            area(0, 1, [10.0, 10.0, 60.0, 110.0]),
            area(1, 2, [10.0, 40.0, 40.0, 60.0]),
        ];
        let of = Moving {
            window: [1000, 1000],
            still: None,
            areas: &areas,
            moving: &[[Some(2), None]],
            stuck: &[],
        };
        let bounds = raster::list::all_bounds(&list);
        let own = layers(&mut list, of, &bounds, |_, _| 0);
        let layer = |on: Ground, runs| Layer {
            on,
            runs,
            backdrop: None,
            fades: None,
            shows: None,
        };
        let on = |at| Ground::Scroller { at };
        assert_eq!(
            own.all,
            [
                // The text beside the box is with that below it.
                layer(Ground::Page, 0..2),
                layer(on(0), 2..3),
                layer(on(1), 3..4),
                layer(Ground::Page, 4..5),
                layer(Ground::Page, 5..6),
            ]
        );
        // The first is cut by the box around it, and the other stands in the first as that is not scrolled.
        let seen = own
            .scrollers
            .iter()
            .map(|of| (of.on.clone(), of.port, of.cut));
        let rect = |[left, top, right, bottom]: [f32; 4]| Rect::new(left, top, right, bottom);
        assert_eq!(
            seen.collect::<Vec<_>>(),
            [
                (
                    Ground::Page,
                    rect([10.0, 10.0, 60.0, 110.0]),
                    rect([10.0, 10.0, 60.0, 90.0])
                ),
                (
                    on(0),
                    rect([0.0, 30.0, 30.0, 50.0]),
                    rect([0.0, 30.0, 30.0, 50.0])
                ),
            ]
        );
        assert_eq!(list.matrix(Some(0)), Matrix::shift(-10.0, -10.0));
        assert_eq!(list.matrix(Some(1)), Matrix::shift(-10.0, -40.0));
    }

    #[test]
    fn what_stands_still_is_a_layer_of_its_own() {
        let transform = |parent| Transform {
            parent,
            matrix: Matrix::IDENTITY,
        };
        let group = |parent| Group {
            parent,
            opacity: 0.5,
            begins_below: false,
            is_light: false,
            filters: None,
            backdrop: None,
            mode: Mode::SrcOver,
            clip: None,
        };
        let list = List {
            transforms: vec![transform(None), transform(Some(0)), transform(None)],
            groups: vec![group(None), group(Some(0))],
            runs: vec![
                item(Some(0), None),
                item(Some(1), None),
                item(None, None),
                item(Some(2), None),
                item(Some(1), Some(1)),
                item(Some(0), Some(0)),
            ]
            .into(),
            ..List::default()
        };
        let all = still(&list, 1);
        let seen = |of: Layers| -> Vec<_> {
            let all = of.all.into_iter();
            all.map(|of| {
                (
                    of.on == Ground::Window,
                    of.runs.start,
                    of.runs.end,
                    of.backdrop,
                )
            })
            .collect()
        };
        let wanted = [
            (false, 0, 0, None),
            (true, 0, 2, None),
            (false, 2, 4, None),
            (true, 4, 6, None),
        ];
        assert_eq!(seen(all), wanted);
        // A filter of what is below is one where that is not of one layer.
        let mut list = list;
        list.groups[0].backdrop = Some(Box::new(Backdrop {
            filters: Filters {
                transform: None,
                steps: vec![Filter::Blur(1.0)],
            },
            shape: Shape::Rect(Rect::new(0.0, 0.0, 1.0, 1.0)),
        }));
        list.runs.push(item(Some(1), None));
        let all = still(&list, 1);
        let wanted = [
            (false, 0, 0, None),
            (true, 0, 2, None),
            (false, 2, 4, None),
            (true, 4, 6, Some(0)),
            (true, 6, 7, None),
        ];
        assert_eq!(seen(all), wanted);
        list.runs.drain(..4);
        for run in &mut list.runs[..2] {
            run.place.transform = None;
        }
        let all = still(&list, 1);
        assert_eq!(seen(all), [(false, 0, 2, None), (true, 2, 3, None)]);
    }

    /// The box of a frame of another renderer has a layer, in a group that only fades too, and else nothing is seen of it.
    #[test]
    fn a_frame_of_another_renderer_is_a_layer_of_its_own() {
        let group = |filters| Group {
            parent: None,
            opacity: 0.5,
            begins_below: false,
            is_light: false,
            filters,
            backdrop: None,
            mode: Mode::SrcOver,
            clip: None,
        };
        let blurred = Filters {
            transform: None,
            steps: vec![Filter::Blur(1.0)],
        };
        let item = |paint, group| Run {
            place: Place {
                group,
                ..Place::default()
            },
            part: Arc::new(Part::from_iter([Item {
                shape: Shape::Rect(Rect::new(0.0, 0.0, 1.0, 1.0)),
                paint,
                mode: Mode::SrcOver,
            }])),
        };
        let own = |group| item(Paint::Color([0, 0, 0, 255]), group);
        let frame = |number, group| item(Paint::Place(Elsewhere::Window(number)), group);
        let mut list = List {
            groups: vec![group(None), group(None), group(Some(Box::new(blurred)))],
            runs: vec![
                own(None),
                frame(5, None),
                own(None),
                frame(6, Some(0)),
                frame(7, Some(1)),
                own(Some(1)),
                frame(8, Some(2)),
            ]
            .into(),
            ..List::default()
        };
        let of = Moving {
            window: [1000, 1000],
            still: None,
            areas: &[],
            moving: &[],
            stuck: &[],
        };
        let bounds = vec![None; list.runs.len()];
        let all = layers(&mut list, of, &bounds, |_, _| 0);
        let seen = all
            .all
            .iter()
            .map(|of| (of.runs.clone(), of.shows, of.fades));
        let wanted = [
            (0..1, None, None),
            (1..2, Some(Elsewhere::Window(5)), None),
            (2..3, None, None),
            (3..4, Some(Elsewhere::Window(6)), Some(0)),
            (4..5, Some(Elsewhere::Window(7)), None),
            (5..6, None, None),
            (6..7, None, None),
        ];
        assert_eq!(seen.collect::<Vec<_>>(), wanted);
        assert_eq!(all.groups, [(1, 4..6)]);
        assert_eq!([0, 1, 2].map(|of| list.groups[of].opacity), [1.0, 1.0, 0.5]);
        assert!(list.runs[6].part.is_empty());
    }

    /// Where the window would filter too much, what is below is one picture with it.
    #[test]
    fn what_is_too_much_for_the_window_is_drawn_into_one_picture() {
        let transform = Transform {
            parent: None,
            matrix: Matrix::IDENTITY,
        };
        let backdrop = Backdrop {
            filters: Filters {
                transform: None,
                steps: vec![Filter::Blur(1.0)],
            },
            shape: Shape::Rect(Rect::new(0.0, 0.0, 1.0, 1.0)),
        };
        let group = Group {
            parent: None,
            opacity: 1.0,
            begins_below: false,
            is_light: false,
            filters: None,
            backdrop: Some(Box::new(backdrop)),
            mode: Mode::SrcOver,
            clip: None,
        };
        // Each has two items, as one with a mask does.
        let items = (0..5).flat_map(|of| [of, of]);
        let mut items: Vec<_> = items
            .map(|of| item((of % 2 == 0).then_some(0), Some(of)))
            .collect();
        items.insert(0, item(None, None));
        let list = List {
            transforms: vec![transform],
            groups: vec![group; 5],
            runs: items.into(),
            ..List::default()
        };
        let seen = |cost: u64| {
            let of = still(&list, cost);
            let spent = of.all.iter().filter(|of| of.backdrop.is_some()).count() as u64 * cost;
            assert!(spent <= FILTERED);
            let of_layer = |of: Layer| (of.on == Ground::Window, of.runs, of.backdrop);
            (
                of.is_flat,
                of.all.into_iter().map(of_layer).collect::<Vec<_>>(),
            )
        };
        let (is_flat, all) = seen(FILTERED / 5);
        assert!(!is_flat && all.len() == 6);
        let wanted = vec![
            (true, 0..7, None),
            (false, 7..9, Some(3)),
            (true, 9..11, Some(4)),
        ];
        assert_eq!(seen(FILTERED / 2), (true, wanted));
        // The third stands still and goes with all that is below it, and then the last does.
        assert_eq!(seen(FILTERED + 1), (true, vec![(true, 0..11, None)]));
    }

    /// A card that fades, with a frame between its ground and a sign that lies over it.
    /// A page with text, a head that sticks with a list in it, text that goes below the head, and a list in the page with two cells that stick
    /// alike and one that sticks to nothing the window knows.
    #[test]
    fn what_sticks_has_a_layer_with_what_scrolls_in_it() {
        let shift = |parent, x, y| Transform {
            parent,
            matrix: Matrix::shift(x, y),
        };
        let clip = |transform, [left, top, right, bottom]: [f32; 4]| raster::list::Clip {
            parent: None,
            transform,
            shape: Shape::Rect(Rect::new(left, top, right, bottom)),
        };
        let at = |transform, clip, [left, top]: [f32; 2]| {
            let place = Place {
                transform,
                clip,
                group: None,
            };
            run(place, Rect::new(left, top, left + 10.0, top + 10.0))
        };
        let mut list = List {
            transforms: vec![
                shift(None, 0.0, 70.0),
                shift(Some(0), 0.0, -5.0),
                shift(None, 0.0, -20.0),
                shift(Some(2), 0.0, 20.0),
                shift(Some(2), 0.0, 20.0),
                shift(Some(3), 0.0, 1.0),
            ],
            clips: vec![
                clip(Some(0), [10.0, 30.0, 60.0, 50.0]),
                clip(None, [100.0, 200.0, 300.0, 300.0]),
            ],
            runs: vec![
                at(None, None, [0.0, 0.0]),
                at(Some(0), None, [0.0, 100.0]),
                at(Some(1), Some(0), [10.0, 100.0]),
                at(None, None, [0.0, 600.0]),
                at(None, None, [0.0, 170.0]),
                at(Some(3), Some(1), [100.0, 220.0]),
                at(Some(4), Some(1), [120.0, 220.0]),
                at(Some(5), Some(1), [130.0, 220.0]),
            ]
            .into(),
            ..List::default()
        };
        let area = |transform, clip, [left, top, right, bottom]: [f32; 4]| ScrollArea {
            of: renderer_heap::Ref::of_number(u64::from(transform) + 1),
            transform,
            clip,
            port: Rect::new(left, top, right, bottom),
            corners: Some([0.0; 4]),
            first: [0.0; 2],
            size: [50.0, 500.0],
        };
        let areas = [
            area(1, 0, [10.0, 30.0, 60.0, 50.0]),
            area(2, 1, [100.0, 200.0, 300.0, 300.0]),
        ];
        let sticks = |transform, by, over, room| Sticks {
            transform,
            by,
            held: [[None; 2], [None, Some([over, room])]],
        };
        let stuck = [
            sticks(0, None, -30.0, 300.0),
            sticks(3, Some(2), 0.0, 100.0),
            sticks(4, Some(2), 0.0, 100.0),
            sticks(5, Some(2), 0.0, 100.0),
        ];
        let of = Moving {
            window: [1000, 1000],
            still: None,
            areas: &areas,
            moving: &[],
            stuck: &stuck,
        };
        let bounds = raster::list::all_bounds(&list);
        let own = layers(&mut list, of, &bounds, |_, _| 0);
        let all = own.all.iter().map(|of| (of.on.clone(), of.runs.clone()));
        assert_eq!(
            all.collect::<Vec<_>>(),
            [
                // The text that is far from the head goes with that below it.
                (Ground::Page, 0..2),
                (Ground::Sticky { at: 0 }, 2..3),
                (Ground::Scroller { at: 0 }, 3..4),
                (Ground::Page, 4..5),
                (Ground::Sticky { at: 1 }, 5..8),
            ]
        );
        assert_eq!(own.scrollers[0].on, Ground::Sticky { at: 0 });
        assert_eq!(own.stuck.all[1].on, Ground::Scroller { at: 1 });
        assert_eq!(own.stuck.transforms, [(0, 0), (3, 1), (4, 1)]);
        // In its layer each stands as if it did not stick.
        assert_eq!(list.matrix(Some(0)), Matrix::IDENTITY);
        assert_eq!(list.matrix(Some(3)), list.matrix(Some(2)));
    }

    /// A page in a group for something in it that blends, with a bar that stands still: the bar has a layer of its own as long as what blends has all
    /// that it blends with in its own, and a group that is more than that is one picture.
    #[test]
    fn a_group_for_blending_is_parted() {
        let group = |parent, opacity, mode| Group {
            parent,
            opacity,
            begins_below: false,
            is_light: false,
            filters: None,
            backdrop: None,
            mode,
            clip: None,
        };
        let layers_of = |opacity, transforms: [Option<u32>; 4]| {
            let [page, below, blends, above] = transforms;
            let list = List {
                transforms: vec![Transform {
                    parent: None,
                    matrix: Matrix::IDENTITY,
                }],
                groups: vec![
                    group(None, opacity, Mode::SrcOver),
                    group(Some(0), 1.0, Mode::Multiply),
                ],
                runs: vec![
                    item(page, Some(0)),
                    item(below, Some(0)),
                    item(blends, Some(1)),
                    item(above, Some(0)),
                ]
                .into(),
                ..List::default()
            };
            let all = still(&list, 1);
            let runs = all.all.iter().map(|of| (of.on.clone(), of.runs.clone()));
            runs.collect::<Vec<_>>()
        };
        let (page, bar) = (None, Some(0));
        assert_eq!(
            layers_of(1.0, [page, page, page, bar]),
            [(Ground::Page, 0..3), (Ground::Window, 3..4)]
        );
        // What is above that goes with its own ground again.
        assert_eq!(
            layers_of(1.0, [page, bar, page, page]),
            [(Ground::Window, 0..3), (Ground::Page, 3..4)]
        );
        let one = [(Ground::Window, 0..4)];
        assert_eq!(layers_of(0.5, [page, page, page, bar]), one);
        assert_eq!(layers_of(0.5, [page; 4]), [(Ground::Page, 0..4)]);
    }

    #[test]
    fn a_group_with_a_frame_is_as_many_layers() {
        let group = |opacity| Group {
            parent: None,
            opacity,
            begins_below: false,
            mode: Mode::SrcOver,
            clip: None,
            is_light: false,
            filters: None,
            backdrop: None,
        };
        let painted = |group, paint| {
            let item = Item {
                shape: Shape::Rect(Rect::new(0.0, 0.0, 50.0, 50.0)),
                paint,
                mode: Mode::SrcOver,
            };
            Run {
                part: Arc::new(Part::from_iter([item])),
                ..super::tests::item(None, group)
            }
        };
        let card = |group| painted(group, Paint::Color([0; 4]));
        let place = |group| painted(group, Paint::Place(Elsewhere::Window(4)));
        let mut list = List {
            groups: vec![group(0.5)],
            runs: vec![
                card(None),
                card(Some(0)),
                place(Some(0)),
                card(Some(0)),
                card(None),
            ]
            .into(),
            ..List::default()
        };
        let of = Moving {
            window: [1000, 1000],
            still: None,
            areas: &[],
            moving: &[],
            stuck: &[],
        };
        let bounds = raster::list::all_bounds(&list);
        let own = layers(&mut list, of, &bounds, |_, _| 0);
        let runs: Vec<_> = own.all.iter().map(|of| of.runs.clone()).collect();
        assert_eq!(runs, [0..1, 1..2, 2..3, 3..4, 4..5]);
        assert_eq!(own.groups, [(0, 1..4)]);
        assert_eq!(own.all[2].shows, Some(Elsewhere::Window(4)));
        assert_eq!(list.groups[0].opacity, 1.0);
        // One in a group that is not the window's is empty.
        let mut list = List {
            groups: vec![Group {
                mode: Mode::Multiply,
                ..group(0.5)
            }],
            runs: vec![card(None), place(Some(0)), card(Some(0))].into(),
            ..List::default()
        };
        let own = layers(&mut list, of, &bounds, |_, _| 0);
        assert!(own.groups.is_empty() && own.all.iter().all(|of| of.shows.is_none()));
    }
}
