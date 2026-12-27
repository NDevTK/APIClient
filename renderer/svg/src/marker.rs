//! SVG 2 §13.7 Markers: where the vertices of a shape are and which way it goes there, as Blink's SVGMarkerDataBuilder has it, and where a
//! marker stands on one.

use crate::length::{diagonal, length, measured};
use crate::tree::Tree;
use crate::view::{fitted, view_box};
use raster::path::{Path, Point as Spot, Rect, Step};
use renderer_css::style::Style;
use renderer_css::transform::Flat;
use renderer_dom::Node;
use renderer_heap::Ref;

/// A vertex, and the angle of the shape there in degrees.
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub at: Spot,
    pub angle: f64,
}

/// What a segment is to the ones beside it: which way it sets out and arrives, and where.
struct Segment {
    ways: [Spot; 2],
    to: Spot,
    is_move: bool,
    is_close: bool,
}

fn is_none(way: Spot) -> bool {
    way.x == 0.0 && way.y == 0.0
}

/// The ways of a curve from one point through its controls: where two of them are in one place the next one says it.
fn ways(from: Spot, points: &[Spot]) -> [Spot; 2] {
    let all: Vec<Spot> = std::iter::once(from)
        .chain(points.iter().copied())
        .collect();
    let mut legs = all.windows(2).map(|pair| pair[1] - pair[0]);
    let first = legs.find(|way| !is_none(*way)).unwrap_or_default();
    let mut legs = all.windows(2).rev().map(|pair| pair[1] - pair[0]);
    let last = legs.find(|way| !is_none(*way)).unwrap_or_default();
    [first, last]
}

/// The vertices of a path. `ends`: how many of its steps are behind each segment of it, as an arc has several.
pub fn vertices(path: &Path, ends: &[usize]) -> Vec<Vertex> {
    let (mut all, mut start): (Vec<Vertex>, usize) = (Vec::new(), 0);
    let (mut at, mut begin) = (Spot::default(), Spot::default());
    // The way in to the last vertex, and of the part that is open where it began and which way it set out.
    let (mut incoming, mut open): (Spot, (usize, Option<Spot>)) = (Spot::default(), (0, None));
    let mut before: Option<(bool, bool)> = None;
    for end in ends {
        let steps = &path.steps()[start..*end];
        start = *end;
        let mut own: Option<Segment> = None;
        for step in steps {
            let (points, is_move) = match step {
                Step::Move(to) => (std::slice::from_ref(to), true),
                Step::Line(to) => (std::slice::from_ref(to), false),
                Step::Quadratic(points) | Step::Conic(points, _) => (&points[..], false),
                Step::Cubic(points) => (&points[..], false),
                Step::Close => (std::slice::from_ref(&begin), false),
            };
            let [first, last] = ways(at, points);
            at = points[points.len() - 1];
            let is_close = matches!(step, Step::Close);
            let first = own.map_or(first, |own| own.ways[0]);
            own = Some(Segment {
                ways: [first, last],
                to: at,
                is_move,
                is_close,
            });
        }
        let Some(mut own) = own else {
            continue;
        };
        let was_move = before.is_some_and(|(is_move, _)| is_move);
        if own.is_close && !was_move && is_none(own.ways[0]) {
            own.ways = [open.1.unwrap_or_default(); 2];
        }
        if was_move {
            open.1 = Some(own.ways[0]);
        }
        if let Some(before) = before {
            settle(&mut all, before, [incoming, own.ways[0]], open, own.is_move);
        }
        incoming = own.ways[1];
        if own.is_move {
            begin = own.to;
            open = (all.len(), None);
        }
        before = Some((own.is_move, own.is_close));
        all.push(Vertex {
            at: own.to,
            angle: 0.0,
        });
    }
    if let Some(before) = before {
        settle(&mut all, before, [incoming, Spot::default()], open, true);
    }
    all
}

/// Says the angle at the last vertex, once what is behind it is known.
fn settle(
    all: &mut [Vertex],
    (is_move, is_close): (bool, bool),
    [incoming, mut outgoing]: [Spot; 2],
    (first, way): (usize, Option<Spot>),
    ends: bool,
) {
    let angle = |way: Spot| math::atan2(way.y.into(), way.x.into()).to_degrees();
    if is_close {
        outgoing = way.unwrap_or_default();
    }
    let [before, behind] = [incoming, outgoing].map(angle);
    let angle = match () {
        () if ends && !is_close => before,
        () if is_move => behind,
        () => {
            let difference = before - behind;
            let turn = match difference > 180.0 || difference <= -180.0 {
                true => 360.0,
                false => 0.0,
            };
            (before + turn + behind) / 2.0
        }
    };
    let last = all.len() - 1;
    all[last].angle = angle;
    if is_close {
        all[first].angle = angle;
    }
}

/// §13.7.4 Rendering markers: where a marker stands on a vertex of a shape with this style, the area that it shows, and the viewport that is in
/// it. None for one that shows nothing.
pub struct Stands {
    pub map: Flat,
    /// None where nothing of it is cut.
    pub area: Option<Rect>,
    /// From its viewport to what is in it.
    pub inner: Flat,
    pub port: [f32; 2],
}

impl Stands {
    pub fn of(
        tree: &Tree<'_>,
        marker: Ref<Node>,
        vertex: Vertex,
        is_first: bool,
        (style, port): (&Style, [f32; 2]),
    ) -> Option<Stands> {
        let of = |name: &str, whole: f32, other: f32| {
            let text = tree.attribute(marker, name);
            text.and_then(|text| measured(&text, whole))
                .unwrap_or(other)
        };
        let size = [
            of("markerWidth", port[0], 3.0),
            of("markerHeight", port[1], 3.0),
        ];
        let (mut inner, mut own) = (Flat::IDENTITY, size);
        if let Some(view) = view_box(tree, marker) {
            if view[2] == 0.0 || view[3] == 0.0 {
                return None;
            }
            inner = fitted(tree, marker, view, size.map(f64::from));
            own = [view[2] as f32, view[3] as f32];
        }
        let angle = match tree.attribute(marker, "orient").as_deref().map(str::trim) {
            Some("auto") => vertex.angle,
            Some("auto-start-reverse") if is_first => vertex.angle + 180.0,
            Some("auto-start-reverse") => vertex.angle,
            said => said.and_then(degrees).unwrap_or(0.0),
        };
        let by_line = tree.attribute(marker, "markerUnits").as_deref() != Some("userSpaceOnUse");
        let line = || length(style, "stroke-width", diagonal(port)).unwrap_or(1.0);
        let scale = if by_line { f64::from(line()) } else { 1.0 };
        // Chrome 159 knows none of the words that SVG 2 has for them.
        let spot = [of("refX", port[0], 0.0), of("refY", port[1], 0.0)].map(f64::from);
        let (sin, cos) = (
            math::sin(angle.to_radians()) * scale,
            math::cos(angle.to_radians()) * scale,
        );
        let turned = Flat([
            [cos, sin, 0.0],
            [-sin, cos, 0.0],
            [vertex.at.x.into(), vertex.at.y.into(), 1.0],
        ]);
        let back = inner.point(spot).map(|side| -side);
        let is_open = tree.style(marker).has("overflow-x", "visible");
        Some(Stands {
            map: turned.after(&Flat::shift(back)),
            area: (!is_open).then(|| Rect::new(0.0, 0.0, size[0], size[1])),
            inner,
            port: own,
        })
    }
}

/// §13.7.1 `orient`: an angle, which without a unit is one of degrees.
fn degrees(text: &str) -> Option<f64> {
    let end = text.find(|c: char| c.is_ascii_alphabetic() && c != 'e' && c != 'E');
    let (number, unit) = text.split_at(end.unwrap_or(text.len()));
    let number: f64 = number.parse().ok()?;
    match unit {
        "" | "deg" => Some(number),
        "rad" => Some(number.to_degrees()),
        "grad" => Some(number * 0.9),
        "turn" => Some(number * 360.0),
        _ => None,
    }
}
