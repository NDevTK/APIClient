//! css-ui-4 §3 Outline properties: OutlinePainter. An outline is drawn around all areas that `renderer_layout::outline` finds, as one line
//! where they meet: as a border is around a single one, and else edge by edge along their contour. `auto` is a ring of three pixels in two
//! colours, whatever its width.
//!
//! Residual. Not covered: a control that has the focus from a pointer, whose own `auto` Chrome leaves out (ShouldDrawDefaultFocusRing).
//! The next diff builds: the question of `:focus-visible` to the document. Absence shows as: a ring around a button after a click on a page
//! that asks for one with `:focus`.

use crate::border::{self, Borders, Drawn, Fill, Group, darker, effective, rough};
use crate::control;
use crate::corners::Rounded;
use crate::line::{along, has_squares, pen, through};
use crate::paint::pixels;
use crate::style::{Color, Line, color, line};
use raster::list::Shape;
use raster::path::{Path, Point, Radii, Rect, Rule, Step};
use raster::region::{Region, cornered};
use renderer_base::Work;
use renderer_css::style::Style;
use renderer_layout::fields::Look;
use renderer_layout::order::Ringed;
use renderer_layout::outline::Around;
use renderer_layout::place::Laid;
use renderer_layout::stacking::is;
use renderer_layout::unit::LayoutUnit;
use std::f32::consts::FRAC_1_SQRT_2;

/// How an outline is drawn: `LayoutObject::OutlineInfo` with its style.
#[derive(Clone, Copy, Debug)]
struct Asked {
    /// None for `auto`.
    line: Option<Line>,
    width: f32,
    offset: f32,
    color: Color,
}

impl Asked {
    fn of(style: &Style) -> Option<Asked> {
        let whole = |name: &str| {
            let (value, _) = style.named(name).number()?;
            Some((value as f32).trunc())
        };
        let line = match is(style.named("outline-style"), "auto") {
            true => None,
            false => Some(line(style, "outline-style")),
        };
        let asked = Asked {
            line,
            width: whole("outline-width")?,
            offset: whole("outline-offset")?,
            color: color(style, "outline-color")?,
        };
        let is_seen = asked.width > 0.0 && (line.is_none() || asked.color[3] > 0);
        (is_seen && line != Some(Line::None)).then_some(asked)
    }
}

/// That of a box which is no element's, as a part of a scroll bar.
pub(crate) fn around(style: &Style, area: Rect) -> Option<Drawn> {
    let asked = Asked::of(style)?;
    let bordered = Rounded::of(
        style,
        area,
        [area.right - area.left, area.bottom - area.top],
    );
    Some(asked.single(asked.line?, bordered))
}

/// An outline that is on its way.
pub struct Tracing {
    pub of: Ringed,
    asked: Asked,
    around: Around,
    /// The whole pixels of each area, once all are known.
    areas: Vec<Rect>,
    regions: Vec<Region>,
}

impl Tracing {
    /// None where the style shows none.
    pub fn new(laid: Laid<'_>, of: Ringed, style: &Style, work: &mut Work) -> Option<Tracing> {
        let asked = Asked::of(style)?;
        let kind = [asked.line.is_none(), asked.offset >= 0.0];
        Some(Tracing {
            of,
            asked,
            around: Around::new(laid, of, kind, work),
            areas: Vec::new(),
            regions: Vec::new(),
        })
    }

    /// Goes on. Ready with what is painted.
    pub fn step(
        &mut self,
        laid: Laid<'_>,
        (style, look): (&Style, Option<Look>),
        work: &mut Work,
    ) -> Option<Drawn> {
        if self.areas.is_empty() {
            if self.around.step(laid, work) {
                return None;
            }
            let is_ring = self.asked.line.is_none();
            let all = self.around.all.iter();
            let all = all.map(|[at, size]| pixels(*at, *size));
            // One without an area has an outline and no ring.
            self.areas = all.filter(|area| !is_ring || !area.is_empty()).collect();
            work.charge(self.areas.len() as u64);
            let Some(first) = self.areas.first().copied() else {
                return Some(Drawn::default());
            };
            let whole = self
                .areas
                .iter()
                .copied()
                .reduce(united)
                .expect("there is one");
            if let Some(line) = self.asked.line.filter(|_| whole == first) {
                return Some(self.asked.single(line, self.bordered(style)));
            }
            let outsets = match self.asked.line {
                None => {
                    let offset = ring_offset(style, self.asked.offset);
                    vec![[offset + ring_width(style) / 3.0, 0.0], [offset, 0.0]]
                }
                Some(_) => vec![[self.asked.offset, self.asked.width]],
            };
            let region = |of: [f32; 2]| {
                Region::new(self.areas.iter().map(|area| outset(*area, of).outside()))
            };
            self.regions = outsets.into_iter().map(region).collect();
            return None;
        }
        for region in &mut self.regions {
            if let Some(count) = region.step() {
                work.charge(count as u64);
                return None;
            }
        }
        let mut contours = self.regions.iter().map(Region::contours);
        work.charge(self.areas.len() as u64);
        let bordered = self.bordered(style);
        Some(match self.asked.line {
            None => {
                let radii = ring_radii(style, (look, bordered), self.asked.offset);
                let [outer, inner] = [(); 2].map(|()| contours.next().expect("a ring has two"));
                let around = match style.is_dark {
                    true => [16, 16, 16, 255],
                    false => [255; 4],
                };
                let both = [(outer, around), (inner, self.asked.color)];
                let fill = |(contours, color)| Fill {
                    clips: Vec::new(),
                    shape: ring(contours, radii, ring_width(style)),
                    color,
                };
                painted(None, both.into_iter().map(fill).collect())
            }
            Some(line) => {
                let outer = contours.next().expect("an outline has one");
                let traced = Traced::new(self.asked, line, straight(outer), bordered);
                traced.map_or_else(Drawn::default, |traced| traced.painted())
            }
        })
    }

    /// The first area with the corners that the style gives it.
    fn bordered(&self, style: &Style) -> Rounded {
        let [at, size] = self.around.all[0];
        Rounded::of(style, pixels(at, size), size.map(LayoutUnit::float))
    }
}

fn painted(layer: Option<f32>, fills: Vec<Fill>) -> Drawn {
    Drawn {
        clips: Vec::new(),
        groups: vec![Group { layer, fills }],
    }
}

fn united(a: Rect, b: Rect) -> Rect {
    Rect::new(
        a.left.min(b.left),
        a.top.min(b.top),
        a.right.max(b.right),
        a.bottom.max(b.bottom),
    )
}

/// AdjustedOutlineOffset: how far around an area, across and down. One that goes into it ends in its middle.
fn adjusted(area: Rect, offset: f32) -> [f32; 2] {
    let size = [area.right - area.left, area.bottom - area.top];
    size.map(|side| offset.max(-(side / 2.0).floor()))
}

/// An area with its offset, and so much more around that.
fn outset(area: Rect, [offset, more]: [f32; 2]) -> Rect {
    let [across, down] = adjusted(area, offset).map(|by| by + more);
    Rect::new(
        area.left - across,
        area.top - down,
        area.right + across,
        area.bottom + down,
    )
}

/// FocusRingStrokeWidth: a third of it is that of its inner line which the outer one leaves.
fn ring_width(style: &Style) -> f32 {
    3.0 * style.zoom.max(1.0) as f32
}

/// FocusRingOffset: the ring has the outermost pixel of a border that has one on each side.
fn ring_offset(style: &Style, offset: f32) -> f32 {
    let has_border = border::widths(style).iter().all(|width| *width >= 1.0);
    if has_border { offset - 1.0 } else { offset }
}

/// GetFocusRingCornerRadii.
fn ring_radii(style: &Style, (look, bordered): (Option<Look>, Rounded), offset: f32) -> Radii {
    let least = ring_width(style);
    if !bordered.is_square() {
        let radii = bordered.outset([offset; 4]).radii();
        return radii.map(|radius| radius.map(|of| of.max(least)));
    }
    let own = look.and_then(|look| control::radius(look, style, bordered.rect));
    [[own.unwrap_or(least); 2]; 4]
}

/// PaintSingleFocusRing.
fn ring(contours: Vec<Vec<Point>>, radii: Radii, width: f32) -> Shape {
    let is_uniform = radii.as_flattened().iter().all(|of| *of == radii[0][0]);
    let path = match &contours[..] {
        [contour] if contour.len() == 4 => {
            let rect = Rect::of(contour[0], contour[2]);
            Rounded::with_radii(rect, radii).line()
        }
        all if is_uniform => {
            let mut path = Path::new();
            for contour in all {
                path.add(&cornered(contour, radii[0][0]));
            }
            path
        }
        _ => path(&bent(&straight(contours), [radii; 2])),
    };
    Shape::Line(path, pen(width / 3.0 * 2.0, true))
}

impl Asked {
    /// PaintSingleRectOutline.
    fn single(self, line: Line, bordered: Rounded) -> Drawn {
        let [across, down] = adjusted(bordered.rect, self.offset).map(|by| by + self.width);
        let outer = bordered.outset([down, across, down, across]);
        Borders::alike(line, self.width, self.color).shapes(outer)
    }
}

/// IterateRightAnglePath: the corners of each contour, at each of which a line across meets one down. One that has no area is left out.
fn straight(contours: Vec<Vec<Point>>) -> Vec<Vec<Point>> {
    let is_line =
        |a: Point, b: Point, c: Point| a.x == b.x && b.x == c.x || a.y == b.y && b.y == c.y;
    let corners = |contour: Vec<Point>| {
        let mut lines: Vec<[Point; 2]> = Vec::with_capacity(contour.len());
        let behind = contour.iter().cycle().skip(1);
        for (from, to) in contour.iter().zip(behind).filter(|(from, to)| from != to) {
            match lines.last_mut() {
                Some(last) if is_line(last[0], *from, *to) => last[1] = *to,
                _ => lines.push([*from, *to]),
            }
        }
        if let [first, .., last] = &mut lines[..]
            && is_line(last[0], last[1], first[1])
        {
            first[0] = last[0];
            lines.pop();
        }
        lines.into_iter().map(|[from, _]| from).collect::<Vec<_>>()
    };
    let all = contours.into_iter().map(corners);
    all.filter(|contour| contour.len() >= 4).collect()
}

/// The corner of a contour with those before and behind it.
fn corners(contour: &[Point]) -> impl Iterator<Item = [Point; 3]> + '_ {
    let count = contour.len();
    (0..count).map(move |at| {
        let of = |by: usize| contour[(at + by) % count];
        [of(count - 1), of(0), of(1)]
    })
}

/// ShrinkRightAnglePath: the contours so far inside of these.
fn shrunk(contours: &[Vec<Point>], by: f32) -> Vec<Vec<Point>> {
    let corner = |[before, at, behind]: [Point; 3]| {
        // Inside is at the right of each line.
        let inside = |a: Point, b: Point| {
            let along = b - a;
            Point::new(-along.y.signum() * f32::from(along.y != 0.0), 0.0)
                + Point::new(0.0, along.x.signum() * f32::from(along.x != 0.0))
        };
        at + (inside(before, at) + inside(at, behind)) * by
    };
    let of = |contour: &Vec<Point>| corners(contour).map(corner).collect();
    straight(contours.iter().map(of).collect())
}

/// A contour with round corners: AddCornerRadiiToPath.
struct Bent {
    corners: Vec<Point>,
    /// Behind each corner the line that is left of it.
    lines: Vec<[Point; 2]>,
}

/// GetRadiiCorner: the radius of a corner, across and down, of those of corners that stick out or that go in.
fn radius([before, at, behind]: [Point; 3], [out, into]: [Radii; 2]) -> [f32; 2] {
    let (came, goes) = (at - before, behind - at);
    match came.x == 0.0 {
        true => match (came.y > 0.0, goes.x > 0.0) {
            (true, true) => into[3],
            (true, false) => out[2],
            (false, true) => out[0],
            (false, false) => into[1],
        },
        false => match (came.x > 0.0, goes.y > 0.0) {
            (true, true) => out[1],
            (true, false) => into[2],
            (false, true) => into[0],
            (false, false) => out[3],
        },
    }
}

fn bent(contours: &[Vec<Point>], radii: [Radii; 2]) -> Vec<Bent> {
    let of = |contour: &Vec<Point>| {
        let all: Vec<[f32; 2]> = corners(contour).map(|of| radius(of, radii)).collect();
        // AdjustLineBetweenCorners.
        let line = |at: usize| {
            let next = (at + 1) % contour.len();
            let (from, to) = (contour[at], contour[next]);
            let along = to - from;
            let axis = usize::from(along.x == 0.0);
            let length = (along.x + along.y).abs();
            let mut less = [all[at][axis], all[next][axis]];
            let sum = less[0] + less[1];
            if sum > length {
                less = less.map(|of| (of * (length / sum)).floor());
            }
            let one = along * (1.0 / length);
            [from + one * less[0], to - one * less[1]]
        };
        Bent {
            corners: contour.clone(),
            lines: (0..contour.len()).map(line).collect(),
        }
    };
    contours.iter().map(of).collect()
}

fn path(all: &[Bent]) -> Path {
    let mut path = Path::new();
    for Bent { corners, lines } in all {
        let [_, last] = lines.last().expect("a contour has lines");
        path.move_to(*last);
        for (corner, [from, to]) in corners.iter().zip(lines) {
            path.go(Step::Conic([*corner, *from], FRAC_1_SQRT_2));
            path.line_to(*to);
        }
        path.close();
    }
    path
}

fn angular(contours: &[Vec<Point>]) -> Path {
    let mut path = Path::new();
    for contour in contours {
        path.move_to(contour[0]);
        contour[1..].iter().for_each(|corner| path.line_to(*corner));
        path.close();
    }
    path
}

/// ComplexOutlinePainter: an outline around more than one area.
struct Traced {
    line: Line,
    width: f32,
    offset: f32,
    color: Color,
    /// The outer edge, whose corners are not round yet, and what is around it.
    outer: Vec<Vec<Point>>,
    bounds: Rect,
    /// The first area, if it has round corners.
    round: Option<Rounded>,
}

impl Traced {
    fn new(asked: Asked, line: Line, outer: Vec<Vec<Point>>, first: Rounded) -> Option<Traced> {
        let Asked {
            width,
            offset,
            color,
            ..
        } = asked;
        let own = effective(line, width);
        let is_mixed = own == Line::Solid && matches!(line, Line::Groove | Line::Ridge);
        let color = match is_mixed {
            true => {
                let dark = darker(color);
                let half =
                    |at: usize| (u16::from(color[at]) + u16::from(dark[at])).div_ceil(2) as u8;
                [half(0), half(1), half(2), color[3]]
            }
            false => color,
        };
        let bounds = angular(&outer).bounds()?;
        Some(Traced {
            line: own,
            width,
            offset,
            color,
            outer,
            bounds,
            round: Some(first).filter(|first| !first.is_square()),
        })
    }

    /// ComputeRadii: so far outside of the inner edge.
    fn radii(&self, by: f32) -> Option<Radii> {
        let first = self.round?;
        Some(first.outset([self.offset + by; 4]).radii())
    }

    /// The contour that is so far outside of the inner edge, and with that the one on the other side of the middle, whose radii the corners
    /// have that go in.
    fn edge(&self, by: f32) -> Path {
        let contours = shrunk(&self.outer, self.width - by);
        match (self.radii(by), self.radii(self.width - by)) {
            (Some(out), Some(into)) => path(&bent(&contours, [out, into])),
            _ => angular(&contours),
        }
    }

    /// MakeClipOutPath: what is not in it, but for what lies in an edge that crossed itself.
    fn beside(&self, edge: Path) -> Shape {
        let Rect {
            left,
            top,
            right,
            bottom,
        } = self.bounds;
        let mut path = edge;
        let back = [(left, top), (left, bottom), (right, bottom), (right, top)];
        let mut back = back.into_iter().map(|(x, y)| Point::new(x, y));
        path.move_to(back.next().expect("it has corners"));
        back.for_each(|corner| path.line_to(corner));
        path.close();
        Shape::Path(path, Rule::NonZero)
    }

    fn painted(self) -> Drawn {
        let within = |path: Path| Shape::Path(path, Rule::NonZero);
        let clips = vec![within(self.edge(self.width)), self.beside(self.edge(0.0))];
        let whole = Shape::Rect(self.bounds);
        let [red, green, blue, alpha] = self.color;
        let is_layer = alpha < 255 && !matches!(self.line, Line::Solid | Line::Double);
        let color = if is_layer {
            [red, green, blue, 255]
        } else {
            self.color
        };
        let fill = |clips: Vec<Shape>, shape: Shape| Fill {
            clips,
            shape,
            color,
        };
        let fills = match self.line {
            Line::None => Vec::new(),
            Line::Solid => vec![fill(Vec::new(), whole)],
            Line::Double => {
                let stripe = (self.width / 3.0).round();
                let [inner, outer] = [stripe, self.width - stripe].map(|by| self.edge(by));
                vec![
                    fill(Vec::new(), within(inner)),
                    fill(vec![self.beside(outer)], whole),
                ]
            }
            Line::Dotted | Line::Dashed => {
                let all = self.dashed().into_iter();
                all.map(|shape| fill(Vec::new(), shape)).collect()
            }
            Line::Inset | Line::Outset => self.shaded(color, self.line == Line::Inset),
            Line::Groove | Line::Ridge => {
                let is_groove = self.line == Line::Groove;
                let mut fills = self.shaded(color, is_groove);
                // The inner half the other way around, of whose lighter part a pixel less is there where the width is odd.
                let middle = within(self.middle(false));
                fills.extend(self.sides(!is_groove, darker(color), std::slice::from_ref(&middle)));
                let mut clips = vec![middle];
                if self.width % 2.0 != 0.0 {
                    clips.push(within(self.middle(true)));
                }
                fills.extend(self.sides(is_groove, color, &clips));
                fills
            }
        };
        let layer = is_layer.then_some(f32::from(alpha) / 255.0);
        Drawn {
            clips,
            groups: vec![Group { layer, fills }],
        }
    }

    /// How far the middle is outside of the inner edge, in whole pixels.
    fn half(&self) -> f32 {
        (self.width / 2.0).ceil()
    }

    fn centre(&self, by: f32) -> Vec<Vec<Point>> {
        shrunk(&self.outer, self.width - by)
    }

    /// CenterPath. `is_wide`: the outer half has the pixel in the middle of an odd width.
    fn middle(&self, is_wide: bool) -> Path {
        let by = if is_wide {
            (self.width / 2.0).floor()
        } else {
            self.half()
        };
        let centre = self.centre(by);
        match self.radii(by) {
            Some(radii) => path(&bent(&centre, [radii; 2])),
            None => angular(&centre),
        }
    }

    /// PaintStraightEdge: the area of a line that covers the corners at both of its ends, so thick.
    fn band(&self, [from, to]: [Point; 2], thick: f32) -> (Rect, bool) {
        let Rect {
            left,
            top,
            right,
            bottom,
        } = Rect::of(from, to);
        let (more, before) = (self.half(), (thick / 2.0).floor());
        match from.x == to.x {
            true => {
                let left = left - before;
                let area = Rect::new(left, top - more, left + thick, bottom + more);
                (area, true)
            }
            false => {
                let top = top - before;
                let area = Rect::new(left - more, top, right + more, top + thick);
                (area, false)
            }
        }
    }

    /// PaintDottedOrDashedOutline.
    fn dashed(&self) -> Vec<Shape> {
        let is_wider = self.width % 2.0 != 0.0 && has_squares(self.line, self.width);
        let thick = if is_wider {
            self.width + 2.0
        } else {
            self.width
        };
        if self.round.is_some() {
            return vec![along(
                &self.middle(false),
                self.line,
                [thick, self.width],
                true,
            )];
        }
        let mut all = Vec::new();
        for contour in self.centre(self.half()) {
            for [_, from, to] in corners(&contour) {
                let (area, is_down) = self.band([from, to], thick);
                all.extend(through(area, is_down, self.line));
            }
        }
        all
    }

    /// PaintInsetOrOutsetOutline.
    fn shaded(&self, color: Color, is_inset: bool) -> Vec<Fill> {
        let mut all = self.sides(!is_inset, color, &[]);
        all.extend(self.sides(is_inset, darker(color), &[]));
        all
    }

    /// PaintTopLeftOrBottomRight: those edges with what is outlined below them or at their right, or the others.
    fn sides(&self, is_first: bool, color: Color, clips: &[Shape]) -> Vec<Fill> {
        let is_odd = self.width % 2.0 != 0.0;
        let thick = if is_odd { self.width + 2.0 } else { self.width };
        let centre = self.centre(self.half());
        let bent = self
            .radii(self.half())
            .map(|radii| bent(&centre, [radii; 2]));
        let round = self.radii(self.width).unwrap_or_default();
        let far = round
            .as_flattened()
            .iter()
            .fold(thick, |far, of| far.max(*of))
            + thick;
        // Those of the outer edge are the ones that meet at the corners where they are round.
        let contours = if bent.is_some() { &self.outer } else { &centre };
        let mut all = Vec::new();
        for (number, contour) in contours.iter().enumerate() {
            let count = contour.len();
            for (at, [before, from, to]) in corners(contour).enumerate() {
                let is_own = from.x < to.x || from.y > to.y;
                if is_own != is_first {
                    continue;
                }
                let behind = contour[(at + 2) % count];
                let shape = match &bent {
                    Some(bent) => {
                        let edge = bent.get(number).and_then(|bent| bent.edge(at, self.half()));
                        let Some(edge) = edge else {
                            continue;
                        };
                        Shape::Line(edge, pen(thick, true))
                    }
                    None => Shape::Rect(self.band([from, to], thick).0),
                };
                let mitre = mitre([before, from, to, behind], far);
                all.push(Fill {
                    clips: clips.iter().cloned().chain([mitre]).collect(),
                    shape,
                    color,
                });
            }
        }
        all
    }
}

impl Bent {
    /// GenerateEdgeStrokePath: a line with the curves at its ends, and a little more, so that it fills its mitres.
    fn edge(&self, at: usize, more: f32) -> Option<Path> {
        let count = self.lines.len();
        let [from, to] = *self.lines.get(at)?;
        let (before, next) = ((at + count - 1) % count, (at + 1) % count);
        let (start, end) = (self.lines[before][1], self.lines[next][0]);
        // ExtendLineAtEndpoint.
        let further = |point: Point, other: Point| {
            let by = point - other;
            let one = match point.x == other.x {
                true => Point::new(0.0, if by.y < 0.0 { -more } else { more }),
                false => Point::new(if by.x < 0.0 { -more } else { more }, 0.0),
            };
            point + one
        };
        let mut path = Path::new();
        if start == from {
            path.move_to(further(from, self.corners[next]));
        } else {
            path.move_to(further(start, self.corners[at]));
            path.line_to(start);
            path.go(Step::Conic([self.corners[at], from], FRAC_1_SQRT_2));
        }
        if to == end {
            path.line_to(further(to, self.corners[at]));
        } else {
            path.line_to(to);
            path.go(Step::Conic([self.corners[next], end], FRAC_1_SQRT_2));
            path.line_to(further(end, self.corners[next]));
        }
        Some(path)
    }
}

/// MiterClipPath: what is on the side of the edge between the middle two of these corners, where the ones at its ends are cut through their
/// middle. As much of that as is so far from the edge.
fn mitre([before, from, to, behind]: [Point; 4], far: f32) -> Shape {
    let Rect {
        left,
        top,
        right,
        bottom,
    } = Rect::of(from, to);
    let near = Rect::new(left - far, top - far, right + far, bottom + far);
    // MiterSlope.
    let slope = |a: Point, b: Point, c: Point| {
        let is_down = match a.x == b.x {
            true => (c.x > b.x) == (b.y > a.y),
            false => (c.y > b.y) == (b.x > a.x),
        };
        if is_down { 1.0 } else { -1.0 }
    };
    let (start, end) = (slope(before, from, to), slope(from, to, behind));
    let on = |of: Point, slope: f32, row: f32| Point::new(of.x + slope * (of.y - row), row);
    let polygon = rough(&[
        on(from, start, near.top),
        on(to, end, near.top),
        on(to, end, near.bottom),
        on(from, start, near.bottom),
    ]);
    match polygon {
        // The two halves of it are above and below an edge that goes down.
        Shape::Path(path, _) if start != end && from.x == to.x => {
            let mut all = Path::rect(near);
            all.add(&path);
            Shape::Path(all, Rule::EvenOdd)
        }
        polygon => polygon,
    }
}
