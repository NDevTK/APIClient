//! SVG 2 §10 Basic Shapes and §9 Paths: what the shapes draw.

use crate::length::{diagonal, length, measured};
use crate::marker::{self, Vertex};
use crate::tree::Tree;
use raster::arc::Arc as Ellipse;
use raster::list::Shape;
use raster::matrix::Matrix;
use raster::path::{Path, Point as Spot, Rect, Rule, Step};
use raster::stroke::Pen;
use renderer_css::style::Style;
use renderer_css::svg_path::{self, Segment};
use renderer_css::transform::{self, Flat};
use renderer_css::value::Item;
use renderer_dom::Node;
use renderer_heap::Ref;
use renderer_layout::shape;

/// The figure of an element of §10 Basic Shapes, or of §9 Paths.
pub enum Figure {
    Rect(Rect),
    Path(Path),
}

impl Figure {
    pub fn filled(&self, rule: Rule) -> Shape {
        match self {
            Figure::Rect(of) => Shape::Rect(*of),
            Figure::Path(path) => Shape::Path(path.clone(), rule),
        }
    }

    pub fn lined(&self, pen: Pen) -> Shape {
        match self {
            Figure::Rect(of) => Shape::Frame(*of, pen),
            Figure::Path(path) => Shape::Line(path.clone(), pen),
        }
    }

    pub fn path(&self) -> Path {
        match self {
            Figure::Rect(of) => Path::rect(*of),
            Figure::Path(path) => path.clone(),
        }
    }

    /// The path of an element that no document shows, by its attributes alone. None for one whose style says what it is.
    pub fn of_attributes(tag: &str, said: &dyn Fn(&str) -> Option<String>) -> Option<Path> {
        match tag {
            "path" => {
                let units: Vec<u16> = said("d").unwrap_or_default().encode_utf16().collect();
                Some(path_of(&svg_path::begun(&units).0))
            }
            "line" | "polyline" | "polygon" => {
                Some(Figure::of_points(tag, said, [0.0; 2]).unwrap_or_default())
            }
            _ => None,
        }
    }

    /// §10.5 to §10.7: a line, and those through several points.
    fn of_points(tag: &str, said: &dyn Fn(&str) -> Option<String>, port: [f32; 2]) -> Option<Path> {
        if tag == "line" {
            let given = |name: &str, whole: f32| {
                said(name)
                    .and_then(|text| measured(&text, whole))
                    .unwrap_or(0.0)
            };
            let mut path = Path::new();
            path.move_to(Spot::new(given("x1", port[0]), given("y1", port[1])));
            path.line_to(Spot::new(given("x2", port[0]), given("y2", port[1])));
            return Some(path);
        }
        let units: Vec<u16> = format!("M{}", said("points")?).encode_utf16().collect();
        let mut path = path_of(&svg_path::begun(&units).0);
        if tag == "polygon" {
            path.close();
        }
        Some(path)
    }

    /// §8.10 Object bounding box units: the least rectangle around it.
    pub fn bounds(&self) -> Rect {
        match self {
            Figure::Rect(of) => *of,
            Figure::Path(path) => path.tight_bounds().unwrap_or_default(),
        }
    }
}

/// The path of data that this codebase wrote.
pub fn by_data(data: &str) -> Path {
    let units: Vec<u16> = data.encode_utf16().collect();
    path_of(&svg_path::parse(&units).expect("the data of a path"))
}

/// §9.5: a path that goes through the segments of its data.
fn path_of(segments: &[Segment]) -> Path {
    path_with_ends(segments).0
}

/// The same, and how many steps it has behind each segment.
fn path_with_ends(segments: &[Segment]) -> (Path, Vec<usize>) {
    let mut ends = Vec::with_capacity(segments.len());
    let (mut path, mut begin, mut at) = (Path::new(), Spot::default(), Spot::default());
    // The control point that a smooth curve behind it mirrors, and the kind of the curve it is of.
    let mut last = (b'M', Spot::default());
    for segment in svg_path::absolute(segments) {
        let a = segment.arguments;
        let spot = |i: usize| Spot::new(a[i], a[i + 1]);
        let mirrored = |kind: u8| match last.0 == kind {
            true => at + (at - last.1),
            false => at,
        };
        let (kind, control, to) = match segment.command {
            b'M' => {
                begin = spot(0);
                path.move_to(begin);
                (b'M', begin, begin)
            }
            b'Z' => {
                path.close();
                (b'Z', begin, begin)
            }
            b'H' => (b'L', at, Spot::new(a[0], at.y)),
            b'V' => (b'L', at, Spot::new(at.x, a[0])),
            b'L' => (b'L', at, spot(0)),
            b'C' => {
                path.go(Step::Cubic([spot(0), spot(2), spot(4)]));
                (b'C', spot(2), spot(4))
            }
            b'S' => {
                path.go(Step::Cubic([mirrored(b'C'), spot(0), spot(2)]));
                (b'C', spot(0), spot(2))
            }
            b'Q' => {
                path.go(Step::Quadratic([spot(0), spot(2)]));
                (b'Q', spot(0), spot(2))
            }
            b'T' => {
                let control = mirrored(b'Q');
                path.go(Step::Quadratic([control, spot(0)]));
                (b'Q', control, spot(0))
            }
            _ => {
                let arc = Ellipse {
                    radii: [a[0], a[1]],
                    angle: a[2],
                    is_large: a[3] != 0.0,
                    is_clockwise: a[4] != 0.0,
                };
                path.arc_to(&arc, spot(5));
                (b'A', at, spot(5))
            }
        };
        if kind == b'L' {
            path.line_to(to);
        }
        (last, at) = ((kind, control), to);
        ends.push(path.steps().len());
    }
    (path, ends)
}

fn oval(x: f32, y: f32, [across, down]: [f32; 2]) -> Figure {
    let mut path = Path::new();
    path.add_oval(Rect::new(x - across, y - down, x + across, y + down));
    Figure::Path(path)
}

impl Figure {
    /// The figure that an element draws; none for one that is no shape or has no area to go along.
    pub fn of(tree: &Tree<'_>, r: Ref<Node>, style: &Style, port: [f32; 2]) -> Option<Figure> {
        let whole = |name: &str| match name {
            "x" | "cx" | "width" | "rx" => port[0],
            "y" | "cy" | "height" | "ry" => port[1],
            _ => diagonal(port),
        };
        let of = |name: &str| length(style, name, whole(name));
        let or_zero = |name: &str| of(name).unwrap_or(0.0);
        // One that is not said is the other one.
        let radii = || match [of("rx"), of("ry")].map(|v| v.filter(|v| *v >= 0.0)) {
            [Some(x), Some(y)] => [x, y],
            [one, other] => [one.or(other).unwrap_or(0.0); 2],
        };
        let path = match tree.tag(r)?.as_str() {
            "rect" => {
                let (width, height) = (or_zero("width"), or_zero("height"));
                if width < 0.0 || height < 0.0 || width == 0.0 && height == 0.0 {
                    return None;
                }
                let (x, y) = (or_zero("x"), or_zero("y"));
                let rect = Rect::new(x, y, x + width, y + height);
                let [across, down] = radii();
                if across <= 0.0 && down <= 0.0 {
                    return (width > 0.0 && height > 0.0).then_some(Figure::Rect(rect));
                }
                let radii = [across.min(width / 2.0), down.min(height / 2.0)];
                Path::rounded(rect, [radii; 4])
            }
            "circle" => {
                let radius = or_zero("r");
                let is_seen = radius > 0.0;
                return is_seen.then(|| oval(or_zero("cx"), or_zero("cy"), [radius; 2]));
            }
            "ellipse" => {
                let radii = radii();
                let is_seen = radii[0] > 0.0 && radii[1] > 0.0;
                return is_seen.then(|| oval(or_zero("cx"), or_zero("cy"), radii));
            }
            tag @ ("line" | "polyline" | "polygon") => {
                Figure::of_points(tag, &|name| tree.attribute(r, name), port)?
            }
            "path" => path_of(&data(style)?),
            _ => return None,
        };
        (!path.steps().is_empty()).then_some(Figure::Path(path))
    }
}

/// The segments that `d` says.
fn data(style: &Style) -> Option<Vec<Segment>> {
    let of = style.named("d");
    let text = of.items().iter().find_map(|item| match item {
        Item::String(at) => Some(&of.values().texts[*at as usize]),
        _ => None,
    })?;
    let units: Vec<u16> = text.units().collect();
    svg_path::parse(&units)
}

/// §13.7: the vertices of an element whose figure this is, none for one that has no markers.
pub fn vertices(tree: &Tree<'_>, r: Ref<Node>, style: &Style, figure: &Figure) -> Vec<Vertex> {
    let Figure::Path(path) = figure else {
        return Vec::new();
    };
    match tree.tag(r).as_deref() {
        Some("path") => {
            let (path, ends) = path_with_ends(&data(style).unwrap_or_default());
            marker::vertices(&path, &ends)
        }
        Some("line" | "polyline" | "polygon") => {
            let ends: Vec<usize> = (1..=path.steps().len()).collect();
            marker::vertices(path, &ends)
        }
        _ => Vec::new(),
    }
}

/// css-transforms-1 §4 and css-transforms-2 §3.1, whose reference box is the viewport where the style does not say another.
pub fn moves(style: &Style, port: [f32; 2], figure: Option<&Figure>) -> Option<Flat> {
    let is_own = ["fill-box", "content-box", "stroke-box", "border-box"]
        .iter()
        .any(|word| style.has("transform-box", word));
    let own = figure.filter(|_| is_own).map(Figure::bounds);
    let Some(own) = own else {
        return transform::of(style, port.map(f64::from)).map(|map| map.flat());
    };
    let size = [own.right - own.left, own.bottom - own.top].map(f64::from);
    let map = transform::of(style, size)?.flat();
    Some(map.at([f64::from(own.left), f64::from(own.top)]))
}

/// A basic shape as a figure.
pub fn shape_of(shape: &shape::Shape) -> Shape {
    let rect = |[left, top, right, bottom]: shape::Rect| Rect::new(left, top, right, bottom);
    let mut path = Path::new();
    let mut rule = Rule::NonZero;
    match shape {
        shape::Shape::Rounded(of, radii) if *radii == [[0.0; 2]; 4] => {
            return Shape::Rect(rect(*of));
        }
        shape::Shape::Rounded(of, radii) => path.add_rounded(rect(*of), *radii),
        shape::Shape::Oval(of) => path.add_oval(rect(*of)),
        shape::Shape::Path {
            corner,
            segments,
            is_even_odd,
        } => {
            path = path_of(segments).mapped(&Matrix::shift(corner[0], corner[1]));
            if *is_even_odd {
                rule = Rule::EvenOdd;
            }
        }
    }
    Shape::Path(path, rule)
}
