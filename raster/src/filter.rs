//! What a group's picture goes through before it is laid on what is below: the pictures that a `filter` element makes of it, each of others, and
//! the functions of the `filter` property. Measured in Chrome 159 drawing in software.
//!
//! Residual. Not covered: Skia's layer space, in which a filter works along the sides of a turned picture and is turned then: here it works
//! along those of the screen. The next diff builds: a layer in the space of the filter's transform without its turn. Absence shows as: a blur of
//! two different widths, or the edge of a filter's region, that is not turned with its element. And the edges of what is moved by a part of a
//! pixel, which show as much of it there.

mod color;
mod effect;
mod plane;

pub use color::Coloring;
pub use effect::Mix;
pub use plane::Plane;

use crate::list::{Node, Shape};
use crate::matrix::Matrix;
use crate::mode::rounded;
use crate::path::{Area, Path, Point, Rect};
use crate::tile::{Pixel, Tile};
use color::Colors;
use effect::Blur;
use std::sync::Arc;

/// What is done to a picture, in the space of this transform.
#[derive(Clone, PartialEq, Debug)]
pub struct Filters {
    pub transform: Node,
    pub steps: Vec<Filter>,
}

/// filter-effects-2 §2.1 Filtering and Clipping: a group's picture begins as what is below it within a shape in the space of the filters,
/// which goes through them.
#[derive(Clone, PartialEq, Debug)]
pub struct Backdrop {
    pub filters: Filters,
    pub shape: Shape,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Filter {
    /// Four rows for red, green, blue and alpha of a colour that is not multiplied, each with what is added.
    Colors([[f32; 5]; 4]),
    /// By a standard deviation.
    Blur(f32),
    /// Of what is there, so far beside it, by a standard deviation and in a colour, below it.
    Shadow([f32; 2], f32, [u8; 4]),
    /// That of an element, whose last picture is what comes of it. None where nothing does.
    Element(Arc<[Step]>),
    /// Seen where its plane is.
    Plane(Box<Plane>),
}

impl Filter {
    /// Whether it is of a function of CSS, and not of an element.
    pub fn is_function(&self) -> bool {
        !matches!(self, Filter::Element(_) | Filter::Plane(_))
    }
}

/// filter-effects-1 §9 Filter primitives: a picture made of others.
#[derive(Clone, PartialEq, Debug)]
pub struct Step {
    pub effect: Effect,
    /// The steps before it that it is made of, and what the filter is given for none.
    pub from: Vec<Option<u32>>,
    /// §9.2 Filter primitive subregion: what of it is seen.
    pub within: Option<Rect>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Effect {
    Colors(Coloring),
    Blur([f32; 2]),
    /// The colours of this and of a flood are not multiplied, in parts of one.
    Shadow([f32; 2], [f32; 2], [f32; 4]),
    /// So far beside where it was.
    Offset([f32; 2]),
    Flood([f32; 4]),
    /// The first over the second.
    Mix(Mix),
    /// Each over the one before it.
    Merge,
    /// The most of what is so far around each pixel, or the least.
    Spread(bool, [f32; 2]),
    /// What is within a rectangle again and again.
    Tile(Rect),
}

/// The steps as they are on the screen.
pub struct Made(Vec<Drawn>);

struct Drawn {
    on: On,
    from: Vec<Option<u32>>,
    within: Option<Area>,
}

enum On {
    Colors(Coloring),
    Blur([Blur; 2]),
    Shadow([f32; 2], [Blur; 2], [f32; 4]),
    Offset([i32; 2]),
    Flood(Pixel),
    Mix(Mix),
    Merge,
    Spread(bool, [i32; 2]),
    Tile(Area),
    /// None where nothing of it is seen.
    Plane(Option<plane::Seen>),
}

/// A picture that is there where it is needed, and what its colours go through behind it.
#[derive(Clone)]
struct Value {
    tile: Tile,
    colors: Vec<Coloring>,
}

const FAR: f32 = 1e8;

/// The whole pixels around a rectangle, or those that are whole within it. What rounding makes of a whole number is none more.
fn sides(of: Rect, is_out: bool) -> Area {
    const LEAST: f32 = 1e-3;
    let (by, less) = if is_out {
        (LEAST, true)
    } else {
        (-LEAST, false)
    };
    let low = |v: f32| match less {
        true => (v + by).floor(),
        false => (v + by).ceil(),
    };
    let high = |v: f32| match less {
        true => (v - by).ceil(),
        false => (v - by).floor(),
    };
    let whole = |v: f32| v.clamp(-FAR, FAR) as i32;
    Area {
        left: whole(low(of.left)),
        top: whole(low(of.top)),
        right: whole(high(of.right)),
        bottom: whole(high(of.bottom)),
    }
}

/// The smallest area around two, either of which may be none.
fn joined(one: Option<Area>, other: Area) -> Option<Area> {
    match one {
        _ if other.is_empty() => one,
        None => Some(other),
        Some(one) => Some(one.with(other)),
    }
}

impl On {
    /// What of the pictures that it is made of is needed for an area of it.
    fn reads(&self, area: Area) -> Area {
        let around = |area: Area, [x, y]: [i32; 2]| Area {
            left: area.left.saturating_sub(x),
            top: area.top.saturating_sub(y),
            right: area.right.saturating_add(x),
            bottom: area.bottom.saturating_add(y),
        };
        let beside = |area: Area, [x, y]: [i32; 2]| Area {
            left: area.left.saturating_sub(x),
            top: area.top.saturating_sub(y),
            right: area.right.saturating_sub(x),
            bottom: area.bottom.saturating_sub(y),
        };
        let reach = |of: &[Blur; 2]| [of[0].reach(), of[1].reach()];
        match self {
            On::Colors(_) | On::Mix(_) | On::Merge => area,
            On::Flood(_) => Area::default(),
            On::Blur(of) => around(area, reach(of)),
            On::Shadow(by, of, _) => {
                let (by, rest) = effect::apart(*by);
                let own = area.with(around(beside(area, by), reach(of)));
                // Of the pixels before those as well.
                let more = rest.map(|rest| i32::from(rest > 0.0));
                around(own, more)
            }
            On::Offset(by) => beside(area, *by),
            On::Spread(_, by) => around(area, *by),
            On::Tile(of) => *of,
            On::Plane(of) => of.as_ref().map_or(Area::default(), |of| of.reads(area)),
        }
    }

    /// Where it may show something, of pictures that show nothing outside of these: none where that is anywhere.
    fn shows(&self, from: &[Option<Rect>]) -> Option<Rect> {
        let around = |of: Rect, [x, y]: [i32; 2]| {
            let [x, y] = [x, y].map(|by| by as f32);
            Rect::new(of.left - x, of.top - y, of.right + x, of.bottom + y)
        };
        let beside = |of: Rect, [x, y]: [f32; 2]| {
            Rect::new(of.left + x, of.top + y, of.right + x, of.bottom + y)
        };
        let reach = |of: &[Blur; 2]| [of[0].reach(), of[1].reach()];
        if self.fills() {
            return None;
        }
        if let On::Plane(of) = self {
            let of = of.as_ref().map(|of| of.around);
            return Some(of.map_or(Rect::NOTHING, Rect::from));
        }
        let mut all = from.iter().copied();
        let of = all.try_fold(Rect::NOTHING, |all, of| Some(all.with(of?)))?;
        Some(match self {
            On::Colors(_) | On::Mix(_) | On::Merge | On::Flood(_) | On::Plane(_) => of,
            On::Blur(by) => around(of, reach(by)),
            On::Shadow(by, blur, _) => {
                of.with(around(beside(of, *by), reach(blur).map(|by| by + 1)))
            }
            On::Offset(by) => beside(of, by.map(|by| by as f32)),
            On::Spread(_, by) => around(of, *by),
            On::Tile(_) => return None,
        })
    }

    /// Whether it makes something of nothing.
    fn fills(&self) -> bool {
        match self {
            On::Flood(color) => color[3] > 0,
            On::Colors(of) => of.fills(),
            On::Mix(Mix::Sum([.., more])) => *more > 0.0,
            _ => false,
        }
    }

    /// The picture of an area, where there is any.
    fn make(&self, mut from: Vec<Option<Value>>, area: Area) -> Option<Value> {
        let plain = |tile| {
            let colors = Vec::new();
            Some(Value { tile, colors })
        };
        match self {
            On::Flood(color) => {
                let mut tile = Tile::new(area);
                tile.pixels.fill(*color);
                return plain(tile);
            }
            On::Mix(mix) => {
                let of = [0, 1].map(|at| {
                    let of = from.get(at)?.as_ref()?;
                    Some((&of.tile, Colors::new(&of.colors)))
                });
                return plain(effect::mixed(*mix, of, area));
            }
            On::Merge if from.len() > 1 => {
                let mut tile = Tile::new(area);
                for of in from.into_iter().flatten() {
                    lay(&of, &mut tile, area);
                }
                return plain(tile);
            }
            On::Colors(of) if of.fills() && from.iter().all(Option::is_none) => {
                from = vec![plain(Tile::new(area))];
            }
            _ => {}
        }
        let mut of = from.into_iter().next().flatten()?;
        match self {
            On::Colors(more) => of.colors.push(more.clone()),
            On::Blur(by) => {
                of.settle();
                effect::blur(&mut of.tile, by);
            }
            On::Shadow(by, blur, color) => {
                let colors = Colors::new(&of.colors);
                let below = effect::shadow(&of.tile, colors.clone(), *by, blur, *color);
                let mut own = colors;
                for (pixel, below) in of.tile.pixels.iter_mut().zip(below) {
                    *pixel = own.lay(*pixel, below);
                }
                of.colors.clear();
            }
            On::Offset([x, y]) => of.tile.area = of.tile.area.shifted(*x, *y),
            On::Spread(is_most, by) => {
                of.settle();
                effect::spread(&mut of.tile, *is_most, *by);
            }
            On::Tile(source) => {
                of.settle();
                of.tile = effect::repeated(&of.tile, *source, area);
            }
            On::Plane(seen) => {
                of.settle();
                of.tile = seen.as_ref()?.make(&of.tile, area);
            }
            On::Merge => {}
            On::Flood(_) | On::Mix(_) => unreachable!("it was made above"),
        }
        Some(of)
    }
}

/// Lays a picture on another in an area that both have.
fn lay(of: &Value, below: &mut Tile, area: Area) {
    let mut colors = Colors::new(&of.colors);
    for y in area.top..area.bottom {
        let own = of.tile.seen(y, area.left, area.right);
        let pixels = below.row(y, area.left, area.right);
        for (pixel, own) in pixels.iter_mut().zip(own) {
            *pixel = colors.lay(*own, *pixel);
        }
    }
}

impl Value {
    fn settle(&mut self) {
        Colors::new(&self.colors).run(&mut self.tile);
        self.colors.clear();
    }

    /// Leaves nothing of it outside of `within`, and has it cover all of `own`.
    fn cut(&mut self, within: Area, own: Area) {
        let area = self.tile.area;
        if within.meet(area) == area && own.meet(area) == own {
            return;
        }
        if self.colors.iter().any(Coloring::fills) {
            self.settle();
        }
        if own.meet(area) != own {
            let mut tile = Tile::new(own);
            let both = own.meet(area).meet(within);
            for y in both.top..both.bottom {
                let from = self.tile.seen(y, both.left, both.right);
                tile.row(y, both.left, both.right).copy_from_slice(from);
            }
            self.tile = tile;
            return;
        }
        let width = area.width().max(1) as usize;
        for (y, row) in (area.top..).zip(self.tile.pixels.chunks_exact_mut(width)) {
            let is_in = (within.top..within.bottom).contains(&y);
            let place = |x: i32| x.clamp(area.left, area.right).abs_diff(area.left) as usize;
            let (left, right) = match is_in && within.left < within.right {
                true => (place(within.left), place(within.right)),
                false => (width, width),
            };
            row[..left].fill([0; 4]);
            row[right..].fill([0; 4]);
        }
    }
}

impl Made {
    /// `matrix` leads to the screen. None of the steps is a plane.
    pub fn new(steps: &[Filter], matrix: &Matrix) -> Made {
        Made::of(steps, matrix, Area::default())
    }

    /// The same of any steps, for a picture of this area.
    pub(crate) fn of(steps: &[Filter], matrix: &Matrix, picture: Area) -> Made {
        let zero = matrix.map(Point::default());
        let along = |x: f32, y: f32| matrix.map(Point::new(x, y)) - zero;
        let long = |by: Point| (by.x * by.x + by.y * by.y).sqrt();
        let scale = [long(along(1.0, 0.0)), long(along(0.0, 1.0))];
        let blur = |sigma: [f32; 2]| [0, 1].map(|axis| Blur::new(sigma[axis] * scale[axis]));
        // No picture is so large that one further away would be another.
        let far = |v: f32| v.clamp(-FAR, FAR) as i32;
        let shadow = |[x, y]: [f32; 2], sigma, color| {
            let by = along(x, y);
            On::Shadow([by.x, by.y].map(|v| v.clamp(-FAR, FAR)), blur(sigma), color)
        };
        let seen = |of: Rect, is_out: bool| {
            let of = Path::rect(of).mapped(matrix).bounds();
            of.map_or(Area::default(), |of| sides(of, is_out))
        };
        let effect = |of: &Effect| match of {
            Effect::Colors(of) => On::Colors(of.clone()),
            Effect::Blur(sigma) => On::Blur(blur(*sigma)),
            Effect::Shadow(by, sigma, color) => shadow(*by, *sigma, *color),
            Effect::Offset([x, y]) => {
                let by = along(*x, *y);
                // Each pixel is the one that its middle was in.
                On::Offset([by.x, by.y].map(|v| far(-(0.5 - v).floor())))
            }
            Effect::Flood([r, g, b, a]) => On::Flood([r * a, g * a, b * a, *a].map(rounded)),
            Effect::Mix(mix) => On::Mix(*mix),
            Effect::Merge => On::Merge,
            Effect::Spread(is_most, by) => {
                // SkMorphologyImageFilter.cpp, kMaxRadii.
                let by = [0, 1].map(|axis| (by[axis] * scale[axis]).round().clamp(0.0, 256.0));
                On::Spread(*is_most, by.map(|by| by as i32))
            }
            Effect::Tile(of) => On::Tile(seen(*of, false)),
        };
        let mut all: Vec<Drawn> = Vec::with_capacity(steps.len());
        for step in steps {
            let first = all.len() as u32;
            let last = first.checked_sub(1);
            let mut put = |on| {
                all.push(Drawn {
                    on,
                    from: vec![last],
                    within: None,
                });
            };
            match step {
                Filter::Colors(rows) => put(On::Colors(Coloring::Matrix(*rows))),
                Filter::Blur(sigma) => put(On::Blur(blur([*sigma; 2]))),
                Filter::Shadow(by, sigma, color) => {
                    let color = color.map(|v| f32::from(v) / 255.0);
                    put(shadow(*by, [*sigma; 2], color));
                }
                Filter::Plane(of) => put(On::Plane(plane::Seen::new(of, matrix, picture))),
                Filter::Element(own) => all.extend(own.iter().map(|step| {
                    Drawn {
                        on: effect(&step.effect),
                        from: step
                            .from
                            .iter()
                            .map(|of| of.map_or(last, |of| Some(first + of)))
                            .collect(),
                        within: step.within.map(|of| seen(of, true)),
                    }
                })),
            }
        }
        Made(all)
    }

    /// Of which area each step is needed, and the picture, for one of this area of the last.
    fn wanted(&self, area: Area) -> (Vec<Option<Area>>, Option<Area>) {
        let mut all = vec![None; self.0.len()];
        let mut picture = None;
        match all.last_mut() {
            Some(last) => *last = Some(area),
            None => picture = Some(area),
        }
        for (at, step) in self.0.iter().enumerate().rev() {
            let own = all[at].map(|own: Area| step.within.map_or(own, |within| own.meet(within)));
            let Some(own) = own.filter(|own| !own.is_empty()) else {
                continue;
            };
            let reads = step.on.reads(own);
            for from in &step.from {
                debug_assert!(
                    from.is_none_or(|from| (from as usize) < at),
                    "it is made before"
                );
                let to = from.map_or(&mut picture, |from| &mut all[from as usize]);
                *to = joined(*to, reads);
            }
        }
        (all, picture)
    }

    /// Of which area the picture is needed, for one of this area.
    pub(crate) fn needs(&self, area: Area) -> Area {
        let nothing = Area {
            right: area.left,
            bottom: area.top,
            ..area
        };
        self.wanted(area).1.unwrap_or(nothing)
    }

    /// Where something of it may be, for a picture that has nothing outside of a rectangle: none where that is anywhere.
    pub(crate) fn shows(&self, of: Rect) -> Option<Rect> {
        let mut all: Vec<Option<Rect>> = Vec::with_capacity(self.0.len());
        for step in &self.0 {
            let from = step.from.iter();
            let from = from.map(|from| from.map_or(Some(of), |from| all[from as usize]));
            let own = step.on.shows(&from.collect::<Vec<_>>());
            all.push(match (own, step.within.map(Rect::from)) {
                (Some(own), Some(within)) => Some(own.meet(within)),
                (own, within) => own.or(within),
            });
        }
        all.pop().unwrap_or(Some(of))
    }

    /// Whether something of it is in an area, whatever its picture is.
    pub(crate) fn fills(&self, area: Area) -> bool {
        let within = self.0.last().and_then(|last| last.within);
        self.0.iter().any(|step| step.on.fills())
            && within.is_none_or(|within| !within.meet(area).is_empty())
    }

    /// What becomes of a picture that has what `needs` says of this area.
    fn run(&self, tile: Tile, area: Area) -> Option<Value> {
        let (wanted, _) = self.wanted(area);
        let mut picture = Some(Value {
            tile,
            colors: Vec::new(),
        });
        // How often each is asked for still, the picture behind them.
        let count = self.0.len();
        let place = |of: Option<u32>| of.map_or(count, |of| of as usize);
        let mut left = vec![0; count + 1];
        let used = self.0.iter().zip(&wanted).filter(|(_, own)| own.is_some());
        for of in used.flat_map(|(step, _)| &step.from) {
            left[place(*of)] += 1;
        }
        let mut all: Vec<Option<Value>> = vec![None; count];
        for (at, step) in self.0.iter().enumerate() {
            let Some(own) = wanted[at] else {
                continue;
            };
            let mut take = |of: &Option<u32>| {
                left[place(*of)] -= 1;
                let is_last = left[place(*of)] == 0;
                let from = of.map_or(&mut picture, |of| &mut all[of as usize]);
                if is_last { from.take() } else { from.clone() }
            };
            let from = step.from.iter().map(&mut take).collect();
            let seen = step.within.map_or(own, |within| own.meet(within));
            if seen.is_empty() {
                continue;
            }
            let mut made = step.on.make(from, seen);
            if let (Some(made), Some(within)) = (&mut made, step.within) {
                made.cut(within, own);
            }
            all[at] = made;
        }
        match all.pop() {
            Some(last) => last,
            None => picture,
        }
    }

    /// Lays what becomes of a picture in an area on another, in a part of that.
    pub(crate) fn lay(&self, tile: Tile, own: Area, below: &mut Tile, within: Area) {
        let area = own.meet(below.area).meet(within);
        if let Some(of) = self.run(tile, own)
            && !area.is_empty()
        {
            lay(&of, below, area);
        }
    }

    /// How much work `behind` is for an area: its pixels with those that a blur or a shadow reaches, once for each step. A long blur is slower,
    /// since its sums are, and a shadow is one with a picture more.
    pub fn cost(&self, area: Area) -> u64 {
        let all = self.needs(area);
        let side = |from: i32, to: i32| u64::try_from(i64::from(to) - i64::from(from)).unwrap_or(0);
        let pixels = side(all.left, all.right).saturating_mul(side(all.top, all.bottom));
        let long = |of: &[Blur; 2]| if of.iter().any(Blur::is_long) { 3 } else { 1 };
        let steps = self.0.iter().map(|step| match &step.on {
            On::Blur(of) => long(of),
            On::Shadow(_, of, _) => 1 + long(of),
            _ => 1,
        });
        pixels.saturating_mul(steps.sum::<u64>().max(1))
    }

    /// Which part of what is below is needed for what a backdrop shows in an area: the bounds of its shape are a mirror to each side.
    pub fn needs_below(&self, area: Area, bounds: Area) -> Area {
        match area.meet(bounds) {
            area if area.is_empty() => area,
            area => self.needs(area).meet(bounds),
        }
    }

    /// How far a pixel below shows from its place at the most, the sides at which it is mirrored included.
    pub fn reach(&self) -> i32 {
        let one = self.needs(Area {
            left: 0,
            top: 0,
            right: 1,
            bottom: 1,
        });
        let ends = [
            one.left.saturating_neg(),
            one.top.saturating_neg(),
            one.right - 1,
            one.bottom - 1,
        ];
        ends.into_iter().fold(0, i32::max)
    }

    /// What becomes of what is below in an area within the bounds of a backdrop, at whose sides it is mirrored.
    pub fn behind(&self, below: &Tile, area: Area, bounds: Area) -> Tile {
        let mut own = Tile::new(self.needs(area));
        if own.area.is_empty() {
            // It goes by nothing that is below, as a flood does.
            return self.part(own, area);
        }
        let mirrored = |at: i32, from: i32, to: i32| {
            let size = to - from;
            let within = (at - from).rem_euclid(2 * size);
            from + within.min(2 * size - 1 - within)
        };
        let from = below.area;
        let width = own.area.width() as usize;
        let columns: Vec<Option<usize>> = (own.area.left..own.area.right)
            .map(|x| mirrored(x, bounds.left, bounds.right))
            .map(|x| {
                (from.left..from.right)
                    .contains(&x)
                    .then(|| (x - from.left) as usize)
            })
            .collect();
        for (y, row) in (own.area.top..).zip(own.pixels.chunks_exact_mut(width)) {
            let y = mirrored(y, bounds.top, bounds.bottom);
            if !(from.top..from.bottom).contains(&y) {
                continue;
            }
            let below = &below.pixels[(y - from.top) as usize * from.width() as usize..];
            for (pixel, x) in row.iter_mut().zip(&columns) {
                *pixel = x.map_or([0; 4], |x| below[x]);
            }
        }
        self.part(own, area)
    }

    /// What becomes of a picture in a part of its area.
    pub(crate) fn part(&self, tile: Tile, area: Area) -> Tile {
        match self.run(tile, area) {
            Some(mut of) => {
                of.settle();
                of.tile.part(area)
            }
            None => Tile::new(area),
        }
    }
}
