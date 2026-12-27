//! css-backgrounds-3 §3 Borders: the four sides of a box, whose widths are whole pixels.
//!
//! Residual. Not covered: a clip without smooth edges in an element that is turned or made larger, which is one of whole pixels of the
//! element here. The next diff builds: such a clip in `raster`. Absence shows as: steps at a corner of a groove that is turned.

use crate::corners::Rounded;
use crate::line::{along, pen, through};
use crate::style::{Color, Line, color, line, word};
use raster::list::Shape;
use raster::path::{Path, Point, Rect, Rule};
use renderer_css::keywords::kw;
use renderer_css::style::Style;

pub const SIDES: [[&str; 3]; 4] = [
    ["border-top-width", "border-top-style", "border-top-color"],
    [
        "border-right-width",
        "border-right-style",
        "border-right-color",
    ],
    [
        "border-bottom-width",
        "border-bottom-style",
        "border-bottom-color",
    ],
    [
        "border-left-width",
        "border-left-style",
        "border-left-color",
    ],
];

/// A side that has a width. One that is transparent has its corners all the same.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Side {
    width: f32,
    line: Line,
    color: Color,
}

fn side(style: &Style, [width, kind, ink]: [&str; 3]) -> Option<Side> {
    let line = line(style, kind);
    let (width, _) = style.named(width).number()?;
    let width = width as f32;
    let color = ink_of(style, ink, line)?;
    let is_there = line != Line::None && width > 0.0;
    is_there.then_some(Side {
        width,
        line: effective(line, width),
        color,
    })
}

/// ComputedStyleUtils::BorderSideColor: `currentcolor` is a light grey for a shaded line, but for one of a table.
fn ink_of(style: &Style, name: &str, line: Line) -> Option<Color> {
    let is_plain = style.named(name).is(kw::CURRENTCOLOR);
    match is_plain && is_shaded(line) && !word(style, "display").contains("table") {
        true => Some([238, 238, 238, 255]),
        false => color(style, name),
    }
}

/// BorderEdge::EffectiveStyle: a line that has no room for its parts is a solid one.
pub(crate) fn effective(line: Line, width: f32) -> Line {
    match line {
        Line::Double if width < 3.0 => Line::Solid,
        Line::Ridge | Line::Groove if width <= 1.0 => Line::Solid,
        line => line,
    }
}

/// How wide a side is that is seen.
pub fn wide(style: &Style, names: [&str; 3]) -> Option<f32> {
    side(style, names).map(|side| side.width)
}

/// How wide the four are, whether or not they are seen.
pub fn widths(style: &Style) -> [f32; 4] {
    SIDES.map(|[width, kind, _]| match line(style, kind) {
        Line::None => 0.0,
        _ => style
            .named(width)
            .number()
            .map_or(0.0, |(width, _)| width as f32),
    })
}

/// GraphicsContext::FillDRRect: the area between two contours, of which one is in the other. Where its width is the same everywhere and its
/// corners are parts of circles, it is a line along its middle.
fn ring(outer: Rounded, inner: Rounded) -> Shape {
    let width = inner.rect.left - outer.rect.left;
    let is_even = [
        inner.rect.top - outer.rect.top,
        outer.rect.right - inner.rect.right,
        outer.rect.bottom - inner.rect.bottom,
    ];
    // WebCoreFloatNearlyEqual.
    let is_near = |a: f32, b: f32| (a - b).abs() < f32::EPSILON * a.abs().max(b.abs()).max(1.0);
    let is_simple = |corner: usize| {
        let (outer, inner) = (outer.radius(corner), inner.radius(corner));
        [outer, inner] == [[0.0; 2]; 2]
            || is_near(outer[0], outer[1])
                && is_near(inner[0], inner[1])
                && is_near(outer[0], inner[0] + width)
    };
    if !outer.is_square() && is_even.iter().all(|by| *by == width) && (0..4).all(is_simple) {
        let middle = outer.inside([width / 2.0; 4]);
        return Shape::Line(middle.line(), pen(width, true));
    }
    let mut path = Path::new();
    outer.add_to(&mut path);
    if !inner.rect.is_empty() {
        inner.add_to(&mut path);
    }
    Shape::Path(path, Rule::EvenOdd)
}

fn corners(r: Rect) -> [Point; 4] {
    [
        Point::new(r.left, r.top),
        Point::new(r.right, r.top),
        Point::new(r.right, r.bottom),
        Point::new(r.left, r.bottom),
    ]
}

/// Both parts of a line.
type Pair = [f32; 2];

fn meets([a, b]: [Point; 2], [c, d]: [Point; 2]) -> Option<Point> {
    let (one, two) = (b - a, d - c);
    let cross = one.x * two.y - one.y * two.x;
    let from = c - a;
    let by = (from.x * two.y - from.y * two.x) / cross;
    by.is_finite().then(|| a + one * by)
}

/// The rows of whole pixels whose middles lie in a polygon: a clip that is not smooth.
pub(crate) fn rough(polygon: &[Point]) -> Shape {
    let mut path = Path::new();
    let all = polygon.iter().map(|p| p.y);
    let (top, bottom) = all.fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
    let mut row = (top + 0.5).floor();
    while row + 0.5 < bottom {
        let middle = row + 0.5;
        let next = polygon.iter().cycle().skip(1);
        let sides = polygon.iter().zip(next);
        let crossed = sides.filter(|(a, b)| (a.y <= middle) != (b.y <= middle));
        let mut at: Vec<f32> = crossed
            .map(|(a, b)| a.x + (b.x - a.x) * (middle - a.y) / (b.y - a.y))
            .collect();
        at.sort_by(f32::total_cmp);
        for span in at.as_chunks::<2>().0 {
            let [from, to] = span.map(|x| (x + 0.5).floor());
            if from < to {
                path.add_rect(Rect::new(from, row, to, row + 1.0));
            }
        }
        row += 1.0;
    }
    Shape::Path(path, Rule::NonZero)
}

fn polygon(points: &[Point], is_smooth: bool) -> Shape {
    if !is_smooth {
        return rough(points);
    }
    let mut path = Path::new();
    path.move_to(points[0]);
    for p in &points[1..] {
        path.line_to(*p);
    }
    path.close();
    Shape::Path(path, Rule::NonZero)
}

/// The side's place in its border: along it as the clock goes from its first corner, and from the outer edge on into the box.
#[derive(Clone, Copy)]
struct Band {
    side: usize,
    area: Rect,
}

impl Band {
    fn length(self) -> f32 {
        match self.side % 2 {
            0 => self.area.right - self.area.left,
            _ => self.area.bottom - self.area.top,
        }
    }

    fn thickness(self) -> f32 {
        match self.side % 2 {
            0 => self.area.bottom - self.area.top,
            _ => self.area.right - self.area.left,
        }
    }

    fn at(self, along: f32, into: f32) -> Point {
        let Rect {
            left,
            top,
            right,
            bottom,
        } = self.area;
        match self.side {
            0 => Point::new(left + along, top + into),
            1 => Point::new(right - into, top + along),
            2 => Point::new(right - along, bottom - into),
            _ => Point::new(left + into, bottom - along),
        }
    }

    /// Of it what lies between two depths, without so much at each end.
    fn part(self, [from, to]: Pair, less: Pair) -> Band {
        let area = Rect::of(self.at(less[0], from), self.at(self.length() - less[1], to));
        Band { area, ..self }
    }

    /// DrawSolidBoxSide: all of it, whose inner edge is shorter by so much at each end.
    fn shape(self, mitres: Pair) -> Option<Shape> {
        let (length, thickness) = (self.length(), self.thickness());
        if length <= 0.0 || thickness <= 0.0 {
            return None;
        }
        if mitres == [0.0; 2] {
            return Some(Shape::Rect(self.area));
        }
        let points = [
            self.at(0.0, 0.0),
            self.at(mitres[0], thickness),
            self.at(length - mitres[1], thickness),
            self.at(length, 0.0),
        ];
        Some(polygon(&points, true))
    }
}

/// color_utils::GetRelativeLuminance4f.
pub(crate) fn luminance([red, green, blue, _]: Color) -> f32 {
    let parts = [red, green, blue].map(|part| f32::from(part) / 255.0);
    let linear = parts.map(|part| match part <= 0.04045 {
        true => part / 12.92,
        false => math::pow(((part + 0.055) / 1.055).into(), 2.4) as f32,
    });
    0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
}

/// CalculateInsetOutsetColor: that of a side of an inset or an outset line.
fn shaded(side: usize, line: Line, color: Color) -> Color {
    let is_first = side == 0 || side == 3;
    let is_dark = is_first == (line == Line::Inset);
    let light = luminance(color);
    // Those of rgb(32 32 32) and of rgb(235 235 235).
    match (light <= 0.014_443_844, is_dark) {
        (true, true) => lighter(color),
        (true, false) => lighter(lighter(color)),
        (false, true) => darker(color),
        (false, false) if light > 0.83077 => color,
        (false, false) => lighter(color),
    }
}

/// Color::Light and Color::Dark, each part times what `of` makes of the greatest.
fn scaled([red, green, blue, alpha]: Color, of: impl Fn(f32) -> f32) -> Color {
    let greatest = f32::from(red.max(green).max(blue)) / 255.0;
    let by = of(greatest) / greatest;
    // Color's QuantizeTo8Bit.
    let part = |part: u8| (f32::from(part) / 255.0 * by * 256.0_f32.next_down()) as u8;
    [part(red), part(green), part(blue), alpha]
}

fn lighter(color: Color) -> Color {
    match color[..3] == [0; 3] {
        true => [84, 84, 84, color[3]],
        false => scaled(color, |greatest| (greatest + 0.33).min(1.0)),
    }
}

pub(crate) fn darker(color: Color) -> Color {
    scaled(color, |greatest| (greatest - 0.33).max(0.0))
}

/// How the end of a side is cut where the next one meets it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mitre {
    None,
    /// With a smooth edge.
    Soft,
    /// Without, so that nothing shows between two parts of one colour.
    Hard,
}

/// A shape in one colour, and what it is cut to.
pub struct Fill {
    pub clips: Vec<Shape>,
    pub shape: Shape,
    pub color: Color,
}

/// Sides of one alpha.
pub struct Group {
    /// That of the picture which they are in with all that is painted before them, if they are in one.
    pub layer: Option<f32>,
    pub fills: Vec<Fill>,
}

/// What is painted of the borders, from below, and what all of it is cut to.
#[derive(Default)]
pub struct Drawn {
    pub clips: Vec<Shape>,
    pub groups: Vec<Group>,
}

impl Drawn {
    /// Those of one side that stands alone, which nothing cuts.
    pub fn alone(self) -> impl Iterator<Item = (Shape, Color)> {
        debug_assert!(self.clips.is_empty(), "a side alone has no round corners");
        self.groups.into_iter().flat_map(|group| {
            debug_assert!(group.layer.is_none(), "no other is beside it");
            group.fills.into_iter().map(|fill| {
                debug_assert!(
                    fill.clips.is_empty(),
                    "nothing meets a side that stands alone"
                );
                (fill.shape, fill.color)
            })
        })
    }
}

/// The borders of a box, from the top one on as the clock goes.
#[derive(Default)]
pub struct Borders([Option<Side>; 4]);

/// kSidePriority: those that do not touch come first, so that the others are painted over their ends.
const ORDER: [u8; 4] = [0, 2, 1, 3];

/// kStylePriority: what does not fill its side comes before what does.
fn order(line: Line) -> u8 {
    match line {
        Line::None => 0,
        Line::Dotted | Line::Dashed | Line::Double => 1,
        Line::Inset | Line::Groove | Line::Outset | Line::Ridge => 2,
        Line::Solid => 3,
    }
}

fn is_dashed(line: Line) -> bool {
    matches!(line, Line::Dotted | Line::Dashed)
}

fn is_shaded(line: Line) -> bool {
    matches!(
        line,
        Line::Inset | Line::Groove | Line::Outset | Line::Ridge
    )
}

fn has_detail(line: Line) -> bool {
    matches!(line, Line::Groove | Line::Ridge | Line::Double)
}

/// A shape that leaves out what another holds, as large as `area`.
pub fn without(area: Rect, hole: Rounded) -> Shape {
    let mut path = Path::rect(area);
    hole.add_to(&mut path);
    Shape::Path(path, Rule::EvenOdd)
}

impl Borders {
    /// Without the left or the right one where the box goes on in another line.
    pub fn of(style: &Style, ends: [bool; 2]) -> Borders {
        let mut sides = SIDES.map(|names| side(style, names));
        if !ends[0] {
            sides[3] = None;
        }
        if !ends[1] {
            sides[1] = None;
        }
        Borders(sides)
    }

    /// One side of a style and no other, so wide, as if it were the one above or the one at the left: css-tables-3 §5.3.4 has other names
    /// for two of the lines.
    pub fn alone(style: &Style, names: [&str; 3], is_down: bool, width: f32) -> Borders {
        let own = side(style, names).map(|side| {
            let line = match line(style, names[1]) {
                Line::Inset => Line::Ridge,
                Line::Outset => Line::Groove,
                line => line,
            };
            Side {
                width,
                line: effective(line, width),
                ..side
            }
        });
        let mut sides = [None; 4];
        sides[if is_down { 3 } else { 0 }] = own;
        Borders(sides)
    }

    /// Four of one kind, as an outline has them.
    pub fn alike(line: Line, width: f32, color: Color) -> Borders {
        let side = Side {
            width,
            line: effective(line, width),
            color,
        };
        Borders([Some(side); 4])
    }

    /// Each side's width, or so much of it.
    fn widths(&self, part: impl Fn(&Side) -> f32) -> [f32; 4] {
        self.0.map(|side| side.map_or(0.0, |side| part(&side)))
    }

    /// The area of the background: BackgroundBleedAvoidance keeps its colour from the round edge of a border that covers it.
    pub fn around(&self, area: Rounded) -> Rounded {
        let covers = |side: &Option<Side>| {
            side.is_some_and(|side| side.color[3] == 255 && !is_dashed(side.line))
        };
        if area.is_square() || !self.0.iter().all(covers) {
            return area;
        }
        area.inside(self.widths(|side| match side.line {
            Line::Double => side.width / 6.0,
            _ => side.width / 2.0,
        }))
    }

    /// ComputedStyle::BorderObscuresBackground, of one without a picture.
    pub fn hides(&self) -> bool {
        let is_one = |side: &Side| {
            side.color[3] == 255 && !is_dashed(side.line) && !matches!(side.line, Line::Double)
        };
        self.0.iter().all(|side| side.as_ref().is_some_and(is_one))
    }

    /// BoxBorderPainter::Paint.
    pub fn shapes(&self, area: Rounded) -> Drawn {
        let seen = |at: &usize| self.0[*at].filter(|side| side.color[3] > 0);
        let mut order: Vec<usize> = (0..4).filter(|at| seen(at).is_some()).collect();
        let Some(first) = order.first().and_then(seen) else {
            return Drawn::default();
        };
        let inner = area.inside(self.widths(|side| side.width));
        let fits = inner.is_renderable();
        let is_one = |side: &Side| side.color == first.color && side.line == first.line;
        if fits && self.0.iter().flatten().all(is_one) {
            let rings = match first.line {
                Line::Solid if order.len() == 4 || area.is_square() => vec![ring(area, inner)],
                Line::Double if order.len() == 4 => self.stripes(area, inner),
                _ => Vec::new(),
            };
            if !rings.is_empty() {
                let fill = |shape| Fill {
                    clips: Vec::new(),
                    shape,
                    color: first.color,
                };
                let fills = rings.into_iter().map(fill).collect();
                return Drawn {
                    clips: Vec::new(),
                    groups: vec![Group { layer: None, fills }],
                };
            }
        }
        let mut clips = Vec::new();
        if !area.is_square() {
            clips.push(area.shape());
            if fits && !inner.rect.is_empty() {
                clips.push(without(area.rect, inner));
            }
        }
        order.sort_by_key(|at| {
            let side = seen(at).expect("it is seen");
            (side.color[3], self::order(side.line), ORDER[*at])
        });
        let whole = Whole {
            borders: self,
            area,
            inner,
        };
        let groups = whole.groups(&order);
        Drawn { clips, groups }
    }

    /// DrawDoubleBorder.
    fn stripes(&self, area: Rounded, inner: Rounded) -> Vec<Shape> {
        let [near, far] = [1.0, 2.0].map(|part| self.widths(|side| third(side.width, part)));
        vec![ring(area, area.inside(near)), ring(area.inside(far), inner)]
    }
}

/// BorderEdge::GetDoubleBorderStripeWidth: how far one of the two lines of a double border ends or the other begins.
fn third(width: f32, part: f32) -> f32 {
    (width * part / 3.0).round()
}

/// The borders that are painted side by side.
struct Whole<'a> {
    borders: &'a Borders,
    area: Rounded,
    inner: Rounded,
}

impl Whole<'_> {
    fn side(&self, at: usize) -> Side {
        self.borders.0[at].expect("a side that is seen")
    }

    /// PaintOpacityGroup: the sides of one alpha together, those that let the most through first, in layers of what the others leave them.
    fn groups(&self, order: &[usize]) -> Vec<Group> {
        let alpha = |at: &usize| self.side(*at).color[3];
        let groups: Vec<&[usize]> = order.chunk_by(|a, b| alpha(a) == alpha(b)).collect();
        let mut around = 1.0;
        let mut layers = vec![None; groups.len()];
        let mut paints = vec![255; groups.len()];
        for (at, group) in groups.iter().enumerate().rev() {
            let own = f32::from(alpha(&group[0])) / 255.0;
            let touches = [0, 1]
                .iter()
                .all(|way| group.iter().any(|at| at % 2 == *way));
            if own < 1.0 && (touches || at > 0) {
                layers[at] = Some(own / around);
                around = own;
            } else {
                paints[at] = (own / around * 255.0).round() as u8;
            }
        }
        let mut done: [bool; 4] = std::array::from_fn(|at| !order.contains(&at));
        let mut all = Vec::new();
        for (at, group) in groups.into_iter().enumerate() {
            let mut fills = Vec::new();
            for side in group {
                fills.extend(self.painted(*side, paints[at], done));
                done[*side] = true;
            }
            let layer = layers[at];
            all.push(Group { layer, fills });
        }
        all
    }

    /// ColorsMatchAtCorner.
    fn is_alike(&self, side: usize, other: usize) -> bool {
        let own = self.side(side);
        let next = self.borders.0[other].filter(|next| next.color[3] > 0);
        // An inset line is of one colour above and at the left, and of another at the right and below.
        let is_turned = matches!([side.min(other), side.max(other)], [0, 1] | [2, 3]);
        next.is_some_and(|next| next.color == own.color) && !(is_shaded(own.line) && is_turned)
    }

    /// ComputeMiter.
    fn mitre(&self, side: usize, other: usize, done: [bool; 4]) -> Mitre {
        let Some(next) = self.borders.0[other] else {
            return Mitre::None;
        };
        let fills = !matches!(next.line, Line::Dotted | Line::Dashed | Line::Double);
        if !done[other] && fills {
            return Mitre::None;
        }
        if !self.is_alike(side, other) {
            return Mitre::Soft;
        }
        let own = self.side(side).line;
        let is_other = own != next.line || has_detail(next.line) || own == Line::Double;
        if is_other { Mitre::Hard } else { Mitre::None }
    }

    /// PaintSide and PaintOneBorderSide.
    fn painted(&self, at: usize, alpha: u8, done: [bool; 4]) -> Vec<Fill> {
        let side = self.side(at);
        let [red, green, blue, _] = side.color;
        let color = [red, green, blue, alpha];
        let (before, behind) = ((at + 3) % 4, (at + 1) % 4);
        let is_round = |corner: usize| self.inner.radius(corner) != [0.0; 2];
        let is_curved =
            !self.area.is_square() && (has_detail(side.line) || is_round(at) || is_round(behind));
        let mut clips = Vec::new();
        let drawn = if is_curved {
            let mitres = [before, behind].map(|other| match self.is_alike(at, other) {
                true => Mitre::Hard,
                false => Mitre::Soft,
            });
            clips.extend(self.cut(at, mitres));
            if !self.inner.is_renderable() {
                let inner = self.inner.of_side(at);
                if !inner.rect.is_empty() {
                    clips.push(without(self.area.rect, inner));
                }
            }
            self.curved(at, color)
        } else {
            let mut mitres = [before, behind].map(|other| self.mitre(at, other, done));
            let is_mitred = mitres != [Mitre::None; 2];
            if mitres.contains(&Mitre::Hard) || is_mitred && is_dashed(side.line) {
                clips.extend(self.cut(at, mitres));
                mitres = [Mitre::None; 2];
            }
            let widths =
                [before, behind].map(|other| self.borders.0[other].map_or(0.0, |of| of.width));
            let widths = std::array::from_fn(|end| match mitres[end] {
                Mitre::None => 0.0,
                _ => widths[end],
            });
            let whole = Band {
                side: at,
                area: self.area.rect,
            };
            let band = whole.part([0.0, side.width], [0.0; 2]);
            let all = straight(band, side.line, color, widths).into_iter();
            all.map(|(shape, color)| (None, shape, color)).collect()
        };
        let part = |(clip, shape, color): (Option<Shape>, Shape, Color)| Fill {
            clips: clips.iter().cloned().chain(clip).collect(),
            shape,
            color,
        };
        drawn.into_iter().map(part).collect()
    }

    /// DrawCurvedBoxSide: more than the side has, each with what it is cut to beside the side itself.
    fn curved(&self, at: usize, color: Color) -> Vec<(Option<Shape>, Shape, Color)> {
        let side = self.side(at);
        let whole = Shape::Rect(self.area.rect);
        let middle = || {
            let half = self.borders.widths(|side| (side.width / 2.0).floor());
            self.area.inside(half)
        };
        match side.line {
            Line::Dotted | Line::Dashed => {
                let path = middle().line();
                let width = match side.line == Line::Dotted && side.width > 3.0 {
                    true => side.width,
                    // So wide that the edges of what it is cut to are those that show.
                    false => {
                        let beside = [(at + 3) % 4, (at + 1) % 4];
                        let beside = beside.map(|at| self.borders.0[at].map_or(0.0, |of| of.width));
                        side.width.max(beside[0]).max(beside[1]) * 2.2
                    }
                };
                let line = along(&path, side.line, [width, side.width], true);
                vec![(None, line, color)]
            }
            Line::Double => {
                let [near, far] = [1.0, 2.0].map(|part| {
                    let widths = self.borders.widths(|side| third(side.width, part));
                    self.area.inside(widths)
                });
                vec![
                    (Some(far.shape()), whole.clone(), color),
                    (Some(without(self.area.rect, near)), whole, color),
                ]
            }
            Line::Groove | Line::Ridge => {
                let [outer, inner] = halves(side.line).map(|line| shaded(at, line, color));
                vec![
                    (None, whole.clone(), outer),
                    (Some(middle().shape()), whole, inner),
                ]
            }
            Line::Inset | Line::Outset => vec![(None, whole, shaded(at, side.line, color))],
            Line::Solid | Line::None => vec![(None, whole, color)],
        }
    }

    /// ClipBorderSidePolygon: the area of a side, further into the box than its corners where these are round, so that all of the curve
    /// is in it. An end without a mitre is not cut.
    fn cut(&self, at: usize, mitres: [Mitre; 2]) -> Vec<Shape> {
        let next = (at + 1) % 4;
        // As if the side were the one above: along it, and into the box.
        let turned = |p: Point| match at {
            0 => p,
            1 => Point::new(p.y, -p.x),
            2 => Point::new(-p.x, -p.y),
            _ => Point::new(-p.y, p.x),
        };
        let back = |p: Point| match at {
            0 => p,
            1 => Point::new(-p.y, p.x),
            2 => Point::new(-p.x, -p.y),
            _ => Point::new(p.y, -p.x),
        };
        let from_side = |of: Rect| {
            let all = corners(of);
            [0, 1, 2, 3].map(|corner| turned(all[(at + corner) % 4]))
        };
        let (outer, inner) = (from_side(self.area.rect), from_side(self.inner.rect));
        let mut quad = [outer[0], inner[0], inner[1], outer[1]];
        let mut bound = inner[0].y;
        let mut pentagon = None;
        // The end that is above or at the left comes first.
        for end in if at < 2 { [0, 1] } else { [1, 0] } {
            let radius = self.inner.radius([at, next][end]);
            if radius == [0.0; 2] {
                continue;
            }
            let (along, into) = (radius[at % 2], radius[1 - at % 2]);
            let along = if end == 0 { along } else { -along };
            let (mitre, edge) = ([0, 3][end], [1, 2][end]);
            let from = quad[edge];
            let mut goes_to = |line: [Point; 2]| {
                quad[edge] = meets([quad[mitre], quad[edge]], line).unwrap_or(quad[edge]);
                quad[edge]
            };
            let mut to = goes_to([
                Point::new(from.x + along, from.y),
                Point::new(from.x, from.y + into),
            ]);
            bound = bound.max(to.y);
            // No further than to the opposite side, and to the one at the other end.
            if to.y > inner[2].y {
                to = goes_to([inner[3], inner[2]]);
            }
            let is_beyond = match end {
                0 => to.x > inner[2].x,
                _ => to.x < inner[3].x,
            };
            if is_beyond {
                goes_to(if end == 0 {
                    [inner[1], inner[2]]
                } else {
                    [inner[0], inner[3]]
                });
            }
            let [_, a, b, _] = quad;
            let between = match end {
                0 => Point::new(b.x, a.y),
                _ => Point::new(a.x, b.y),
            };
            let is_deeper = if end == 0 { a.y > b.y } else { b.y > a.y };
            if is_deeper && b.x > a.x {
                pentagon = Some([quad[0], a, between, b, quad[3]]);
            }
        }
        let shape = |points: &[Point], mitre: Mitre| {
            let points: Vec<Point> = points.iter().copied().map(back).collect();
            polygon(&points, mitre == Mitre::Soft)
        };
        if mitres[0] == mitres[1] {
            let pentagon = pentagon.filter(|_| !self.inner.is_renderable());
            return vec![match pentagon {
                Some(points) => shape(&points, mitres[0]),
                None => shape(&quad, mitres[0]),
            }];
        }
        // One clip for each end, which leaves the other one whole and goes a little beyond its own.
        let bounds = [quad[0], quad[3]].map(|p| Point::new(p.x, bound));
        let beyond = Point::new(0.1, 0.0);
        let mut all = Vec::new();
        if mitres[0] != Mitre::None {
            let to = meets([quad[0], quad[1]], bounds).unwrap_or_default();
            let points = [quad[0] - beyond, to - beyond, bounds[1], quad[3]];
            all.push(shape(&points, mitres[0]));
        }
        if mitres[1] != Mitre::None {
            let to = meets([quad[2], quad[3]], bounds).unwrap_or_default();
            let points = [quad[0], bounds[0], to + beyond, quad[3] + beyond];
            all.push(shape(&points, mitres[1]));
        }
        all
    }
}

/// The two halves of a groove or a ridge, the outer one first.
fn halves(line: Line) -> [Line; 2] {
    match line {
        Line::Groove => [Line::Inset, Line::Outset],
        _ => [Line::Outset, Line::Inset],
    }
}

/// DrawLineForBoxSide: a side without round corners, whose ends are cut by so much for the sides beside it.
fn straight(band: Band, line: Line, color: Color, mitres: Pair) -> Vec<(Shape, Color)> {
    let (length, thickness) = (band.length(), band.thickness());
    if length <= 0.0 || thickness <= 0.0 {
        return Vec::new();
    }
    let solid =
        |band: Band, color: Color, mitres: Pair| band.shape(mitres).map(|shape| (shape, color));
    // Whole pixels, of nothing where the end is not cut.
    let share = |of: &dyn Fn(f32) -> f32| {
        mitres.map(|width| if width > 0.0 { of(width).floor() } else { 0.0 })
    };
    match line {
        Line::Dotted | Line::Dashed => {
            let all = through(band.area, band.side % 2 == 1, line);
            all.into_iter().map(|shape| (shape, color)).collect()
        }
        Line::Double => {
            let third = ((thickness + 1.0) / 3.0).floor();
            let ends = share(&|width| (width + 1.0) / 3.0);
            let less = share(&|width| (width * 2.0 + 1.0) / 3.0);
            let near = band.part([0.0, third], [0.0; 2]);
            let far = band.part([thickness - third, thickness], less);
            [near, far]
                .into_iter()
                .filter_map(|part| solid(part, color, ends))
                .collect()
        }
        Line::Groove | Line::Ridge => {
            // The half that is above or at the left has the pixel in the middle.
            let is_first = band.side == 0 || band.side == 3;
            let more = |of: f32| ((of + 1.0) / 2.0).floor();
            let less = |of: f32| (of / 2.0).floor();
            let (big, small) = (share(&more), share(&less));
            let (half, [near, cut, far]) = match is_first {
                true => (more(thickness), [big, big, small]),
                false => (less(thickness), [small, small, big]),
            };
            let [outer, inner] = halves(line).map(|line| shaded(band.side, line, color));
            let near = solid(band.part([0.0, half], [0.0; 2]), outer, near);
            let far = solid(band.part([half, thickness], cut), inner, far);
            near.into_iter().chain(far).collect()
        }
        Line::Inset | Line::Outset => solid(band, shaded(band.side, line, color), mitres)
            .into_iter()
            .collect(),
        Line::Solid | Line::None => solid(band, color, mitres).into_iter().collect(),
    }
}
