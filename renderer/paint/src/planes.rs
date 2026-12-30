//! css-transforms-2 §4.1.1 Transform Rendering: the list of a page with planes in space, made one of planes on the screen. What is in a plane that no
//! affine map leads to the screen is a group by itself, drawn flat and seen where the plane is (`raster::filter::Plane`). Those that share a space
//! stand in the order of their depths, in parts where they go through each other (`raster::space`), and what is behind a plane with one side, or
//! seen from its side alone, is not there.
//!
//! Residual. Not covered: a plane whose content reaches further by a filter than it is, which ends at its sides; an animation of the map of
//! something in a space, by which the page is painted again for each frame; and planes that are put in their order without a rest, however many a
//! space has. The next diff builds: the reach of a group's filters in `bounds`, the matrices of `space::Plane` in `Moves`, and `Painter` going on
//! by one step of `raster::space::Space`. Absence shows as: a shadow that is cut off in a card that is turned, a cube that turns less evenly than in
//! Chrome, and a frame that takes long on a page with thousands of planes in one space.

use crate::paint::Hole;
use raster::filter::{Filter, Filters, Plane};
use raster::list::{self, Clip, Group, List, Node, Place, Run, Shape};
use raster::matrix::Matrix;
use raster::mode::Mode;
use raster::path::{Path, Rect, Rule};
use raster::projective::Projective;
use raster::space::{Piece, Space};
use renderer_base::Work;
use renderer_css::transform::Flat;
use renderer_layout::order;
use renderer_layout::space::{self, Deep};
use std::collections::HashMap;
use std::ops::Range;

/// A transform of the page that is being painted.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Turned {
    pub(crate) of: list::Transform,
    pub(crate) deep: Option<Box<Deep>>,
}

impl Turned {
    /// One in the plane that it is in.
    pub(crate) fn flat(parent: Node, matrix: Matrix) -> Turned {
        Turned {
            of: list::Transform { parent, matrix },
            deep: None,
        }
    }

    pub(crate) fn of(of: &order::Transform) -> Turned {
        Turned {
            deep: of.deep.clone(),
            ..Turned::flat(of.parent, matrix(&of.map))
        }
    }
}

/// Of a map that makes nothing of a plane further away than another part.
fn matrix(of: &Flat) -> Matrix {
    let [x, y, shift] = of.0.map(|column| column.map(|side| side as f32));
    Matrix {
        a: x[0],
        b: x[1],
        c: y[0],
        d: y[1],
        e: shift[0],
        f: shift[1],
    }
}

fn projective(of: &Flat) -> Projective {
    Projective([0, 1, 2].map(|row: usize| of.0.map(|column| column[row])))
}

/// What the parts of a list go by whose transforms these are.
pub(crate) struct Standing<'a> {
    pub(crate) deep: &'a [Option<Box<Deep>>],
    /// The transform that each group was made in.
    pub(crate) groups: &'a [Node],
}

/// Where the parts of the list went.
#[derive(Default)]
pub(crate) struct Stood {
    /// Another group in the place of one that is in a plane.
    pub(crate) groups: HashMap<u32, u32>,
    /// The transforms in a space, which are what they were painted with no more.
    pub(crate) is_deep: Vec<bool>,
    /// Those that a box moves which is scrolled, while planes in it go by that and by their depth.
    pub(crate) scrolls: Vec<u32>,
}

/// A run, or a hole with its number.
#[derive(Clone, Copy)]
enum Entry {
    Run(usize),
    Hole(usize),
}

/// What is painted in the group of a part of a plane, or in none.
struct Scope {
    group: Node,
    /// The transform of the plane, whose groups are made again in this one, and how many planes are around that. None for what is as it was.
    plane: Option<(u32, usize)>,
    made: HashMap<u32, u32>,
    /// The scope whose clips these are: itself where the plane is drawn flat first, which has those in it alone.
    clips: usize,
    cut: HashMap<u32, u32>,
}

/// Entries, how many planes are around them, and their scope.
type Open = (Range<usize>, usize, usize);

struct Standings<'a> {
    list: &'a mut List,
    was: Vec<list::Transform>,
    of: Standing<'a>,
    /// The planes around each transform, the innermost last.
    around: Vec<Vec<space::Plane>>,
    entries: Vec<(Entry, Place)>,
    /// Where each hole is.
    holes: Vec<Rect>,
    scopes: Vec<Scope>,
    runs: Vec<Run>,
    stood: Stood,
}

/// Has a list be that of the screen. None where it is already.
pub(crate) fn stand(
    list: &mut List,
    holes: &mut Vec<Hole>,
    of: Standing<'_>,
    work: &mut Work,
) -> Option<Stood> {
    if of.deep.iter().all(Option::is_none) {
        return None;
    }
    let was = list.transforms.clone();
    let own = was.iter().zip(of.deep);
    let planes = space::planes(own.map(|(of, deep)| {
        let Matrix { a, b, c, d, e, f } = of.matrix;
        let columns = [[a, b, 0.0], [c, d, 0.0], [e, f, 1.0]];
        let flat = Flat(columns.map(|column| column.map(f64::from)));
        (of.parent, flat.in_space(), deep.as_deref())
    }));
    let is_deep = planes.iter().map(Option::is_some).collect();
    let around = (0..planes.len()).map(|at| {
        let own = std::iter::successors(planes[at], |of| planes[of.outer? as usize]);
        let mut own: Vec<space::Plane> = own.collect();
        own.reverse();
        own
    });
    let around: Vec<_> = around.collect();
    let mut entries = Vec::with_capacity(list.runs.len() + holes.len());
    let mut next = holes.iter().enumerate().peekable();
    for number in 0..=list.runs.len() {
        while let Some((at, hole)) = next.next_if(|(_, hole)| hole.before() == number) {
            entries.push((Entry::Hole(at), hole.place()));
        }
        if let Some(run) = list.runs.get(number) {
            entries.push((Entry::Run(number), run.place));
        }
    }
    let is_seen = |of: &Place| {
        let own = of.transform.and_then(|at| planes[at as usize]);
        own.is_none_or(|own| own.is_seen)
    };
    entries.retain(|(_, place)| is_seen(place));
    work.charge(entries.len() as u64);
    let mut all = Standings {
        was,
        of,
        around,
        entries,
        holes: holes.iter().map(|hole| hole.area).collect(),
        scopes: vec![Scope {
            group: None,
            plane: None,
            made: HashMap::new(),
            clips: 0,
            cut: HashMap::new(),
        }],
        runs: Vec::with_capacity(list.runs.len()),
        stood: Stood {
            is_deep,
            ..Stood::default()
        },
        list,
    };
    all.moves(&planes);
    let mut placed = Vec::with_capacity(holes.len());
    all.stand(&mut placed, work);
    let Standings { runs, stood, .. } = all;
    list.runs = runs.into();
    let mut own: Vec<Option<Hole>> = holes.drain(..).map(Some).collect();
    let stays = placed.into_iter().filter_map(|(at, before, place)| {
        let mut hole = own[at].take()?;
        hole.stands(before, place);
        Some(hole)
    });
    holes.extend(stays);
    Some(stood)
}

impl Standings<'_> {
    /// Each plane is where its whole map leads from the space that it shares, or nowhere where it is drawn flat first.
    fn moves(&mut self, planes: &[Option<space::Plane>]) {
        let is_still = |of: Node| {
            let own = of.and_then(|at| planes[at as usize].filter(|of| of.plane == at));
            own.is_some_and(|of| of.whole.flat() == Flat::IDENTITY)
        };
        for (number, plane) in (0..).zip(planes) {
            let Some(plane) = plane else {
                continue;
            };
            let at = number as usize;
            let parent = self.was[at].parent;
            if plane.plane != number {
                // What is in a plane that is the one around it needs none between.
                let mut parent = parent;
                while is_still(parent) {
                    parent = parent.and_then(|at| planes[at as usize]?.outer);
                }
                self.list.transforms[at].parent = parent;
                continue;
            }
            if self.of.deep[at].as_ref().is_some_and(|deep| deep.joins) {
                let up = |at: &u32| self.was[*at as usize].parent;
                let is_plain = |at: &u32| self.of.deep[*at as usize].is_none();
                let own = std::iter::successors(parent, up).take_while(is_plain);
                self.stood.scrolls.extend(own);
            }
            let flat = plane.whole.flat();
            self.list.transforms[at] = match flat.is_even() {
                true => list::Transform {
                    parent: plane.outer,
                    matrix: matrix(&flat),
                },
                false => list::Transform {
                    parent: None,
                    matrix: Matrix::IDENTITY,
                },
            };
        }
    }

    /// The plane of a transform with so many around it.
    fn plane(&self, of: Node, level: usize) -> Option<&space::Plane> {
        self.around[of? as usize].get(level)
    }

    /// Whether something in a transform is in the plane of another with so many around that.
    fn is_in(&self, of: Node, (plane, level): (u32, usize)) -> bool {
        self.plane(of, level).is_some_and(|of| of.plane == plane)
    }

    fn stand(&mut self, holes: &mut Vec<(usize, usize, Place)>, work: &mut Work) {
        // What is to be laid next is the last: entries, how many planes are around them, and their scope.
        let mut open: Vec<Open> = vec![(0..self.entries.len(), 0, 0)];
        while let Some((range, level, scope)) = open.pop() {
            let space = |at: usize| {
                let own = self.plane(self.entries[at].1.transform, level);
                own.map(|of| of.space)
            };
            let Some(first) = range.clone().next() else {
                continue;
            };
            let own = space(first);
            let end = range.clone().find(|at| space(*at) != own);
            let end = end.unwrap_or(range.end);
            if end < range.end {
                open.push((end..range.end, level, scope));
            }
            match own {
                None => (first..end).for_each(|at| self.lay(at, scope, holes)),
                Some(_) => self.space(first..end, (level, scope), &mut open, work),
            }
        }
    }

    /// Opens the parts of the planes of one space in the order in which they are seen.
    fn space(
        &mut self,
        range: Range<usize>,
        (level, scope): (usize, usize),
        open: &mut Vec<Open>,
        work: &mut Work,
    ) {
        let plane = |at: usize| {
            let own = self.plane(self.entries[at].1.transform, level);
            *own.expect("all are in the space")
        };
        let mut rows = Vec::new();
        let mut from = range.start;
        while from < range.end {
            let own = plane(from);
            let end = (from..range.end).find(|at| plane(*at).plane != own.plane);
            let row = from..end.unwrap_or(range.end);
            from = row.end;
            if own.whole.flat().inverse().is_some()
                && let Some(area) = self.area(row.clone(), (own.plane, level))
            {
                rows.push((row, own, area));
            }
        }
        work.charge(range.len() as u64);
        let one = Piece {
            plane: 0,
            within: None,
        };
        let pieces = match rows.len() {
            0 => Vec::new(),
            1 => vec![one],
            _ => {
                let mut space = Space::new(rows.iter().map(|(_, of, area)| (&of.whole.0, *area)));
                while let Some(count) = space.step() {
                    work.charge(count as u64 + 1);
                }
                space.pieces
            }
        };
        for Piece { plane, within } in pieces.into_iter().rev() {
            let (row, own, area) = &rows[plane];
            let scope = self.scope(row.start, (own, level), (*area, within), scope);
            open.push((row.clone(), level + 1, scope));
        }
    }

    /// What a part of a plane is painted in, which begins with an entry.
    fn scope(
        &mut self,
        first: usize,
        (own, level): (&space::Plane, usize),
        (area, cut): (Rect, Option<Path>),
        scope: usize,
    ) -> usize {
        let flat = own.whole.flat();
        if flat.is_even() && cut.is_none() {
            return scope;
        }
        let plane = (own.plane, level);
        let Place {
            mut group,
            mut clip,
            ..
        } = self.entries[first].1;
        while let Some(at) = group.filter(|at| self.is_in(self.of.groups[*at as usize], plane)) {
            group = self.list.groups[at as usize].parent;
        }
        while let Some(at) = clip.filter(|at| {
            let of = &self.list.clips[*at as usize];
            self.is_in(of.transform, plane)
        }) {
            clip = self.list.clips[at as usize].parent;
        }
        let parent = self.group(group, scope);
        let mut clip = self.clip(clip, scope);
        let number = self.scopes.len();
        let mut clips = number;
        let filters = match flat.is_even() {
            true => {
                self.list.clips.push(Clip {
                    parent: clip,
                    transform: own.outer,
                    // The parts of a plane meet in whole pixels.
                    shape: Shape::Sharp(cut.expect("it was seen"), Rule::NonZero),
                });
                clip = Some(self.list.clips.len() as u32 - 1);
                clips = self.scopes[scope].clips;
                None
            }
            false => {
                let plane = Plane {
                    matrix: projective(&flat),
                    within: area,
                    cut,
                };
                Some(Box::new(Filters {
                    transform: own.outer,
                    steps: vec![Filter::Plane(Box::new(plane))],
                }))
            }
        };
        self.list.groups.push(Group {
            parent,
            opacity: 1.0,
            begins_below: false,
            mode: Mode::SrcOver,
            clip,
            is_light: false,
            filters,
            backdrop: None,
        });
        self.scopes.push(Scope {
            group: Some(self.list.groups.len() as u32 - 1),
            plane: Some(plane),
            made: HashMap::new(),
            clips,
            cut: HashMap::new(),
        });
        number
    }

    /// The group in a scope that is there for one of the list as it was.
    fn group(&mut self, of: Node, scope: usize) -> Node {
        let own = &self.scopes[scope];
        let Some(plane) = own.plane else {
            return of;
        };
        let (mut next, mut way) = (of, Vec::new());
        let mut last = loop {
            match next {
                Some(at) if own.made.contains_key(&at) => break Some(own.made[&at]),
                Some(at) if self.is_in(self.of.groups[at as usize], plane) => {
                    way.push(at);
                    next = self.list.groups[at as usize].parent;
                }
                _ => break own.group,
            }
        };
        for at in way.into_iter().rev() {
            let mut group = self.list.groups[at as usize].clone();
            group.parent = last;
            group.clip = self.clip(group.clip, scope);
            self.list.groups.push(group);
            let new = self.list.groups.len() as u32 - 1;
            self.scopes[scope].made.insert(at, new);
            self.stood.groups.insert(at, new);
            last = Some(new);
        }
        last
    }

    /// The same of a clip.
    fn clip(&mut self, of: Node, scope: usize) -> Node {
        let scope = self.scopes[scope].clips;
        let own = &self.scopes[scope];
        let Some(plane) = own.plane else {
            return of;
        };
        let (mut next, mut way) = (of, Vec::new());
        let mut last = loop {
            let Some(at) = next else {
                break None;
            };
            if let Some(new) = own.cut.get(&at) {
                break Some(*new);
            }
            let clip = &self.list.clips[at as usize];
            if !self.is_in(clip.transform, plane) {
                break None;
            }
            way.push(at);
            next = clip.parent;
        };
        for at in way.into_iter().rev() {
            let clip = Clip {
                parent: last,
                ..self.list.clips[at as usize].clone()
            };
            self.list.clips.push(clip);
            let new = self.list.clips.len() as u32 - 1;
            self.scopes[scope].cut.insert(at, new);
            last = Some(new);
        }
        last
    }

    fn lay(&mut self, at: usize, scope: usize, holes: &mut Vec<(usize, usize, Place)>) {
        let (entry, place) = self.entries[at];
        let place = Place {
            transform: place.transform,
            clip: self.clip(place.clip, scope),
            group: self.group(place.group, scope),
        };
        match entry {
            Entry::Run(at) => self.runs.push(Run {
                place,
                part: self.list.runs[at].part.clone(),
            }),
            Entry::Hole(at) => holes.push((at, self.runs.len(), place)),
        }
    }

    /// The rectangle around some entries in the plane that they are in. None where they show nothing.
    fn area(&self, range: Range<usize>, plane: (u32, usize)) -> Option<Rect> {
        let mut cuts: HashMap<u32, Option<Rect>> = HashMap::new();
        let mut all: Option<Rect> = None;
        for (entry, place) in &self.entries[range] {
            let own = match entry {
                Entry::Run(at) => {
                    let items = self.list.runs[*at].part.iter();
                    let all = items.filter_map(|item| item.shape.bounds());
                    all.reduce(|all, own| all.with(own))
                }
                Entry::Hole(at) => self.holes.get(*at).copied(),
            };
            let Some(mut own) = own.and_then(|own| self.around(own, place.transform, plane.0))
            else {
                continue;
            };
            let mut next = place.clip;
            while let Some(at) = next {
                let clip = &self.list.clips[at as usize];
                if !self.is_in(clip.transform, plane) {
                    break;
                }
                let cut = cuts.entry(at).or_insert_with(|| {
                    let own = clip.shape.bounds()?;
                    self.around(own, clip.transform, plane.0)
                });
                own = own.meet(cut.unwrap_or_default());
                next = clip.parent;
            }
            if !own.is_empty() {
                all = Some(all.map_or(own, |all| all.with(own)));
            }
        }
        all
    }

    /// The one around where a rectangle is in a plane that it is in.
    fn around(&self, mut of: Rect, transform: Node, plane: u32) -> Option<Rect> {
        let mut at = transform?;
        loop {
            let own = self.around[at as usize].last()?;
            while at != own.plane {
                let was = &self.was[at as usize];
                (of, at) = (was.matrix.bounds(of), was.parent?);
            }
            if at == plane {
                return Some(of);
            }
            (of, at) = (projective(&own.whole.flat()).seen(of).bounds()?, own.outer?);
        }
    }
}
