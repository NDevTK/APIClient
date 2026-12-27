//! What an `svg` in a page shows: SVG 2 §3 Rendering Model, the elements in it painted in the order of the document, as Blink's
//! SVGRootPainter and SVGShapePainter have them.
//!
//! Residual. Not covered: text, images and foreign elements, markers, patterns, masks that are images, lines that do not
//! scale, and clips of several shapes that leave a part of each other out. The next diffs build: each of them here. Absence shows as: its name among the gaps, and an icon that is not there.

use crate::background;
use crate::filter;
use crate::paint::pixels;
use crate::server;
use crate::style::{color, color_of, has};
use raster::arc::Arc as Ellipse;
use raster::filter::Filter;
use raster::list::{Paint, Shape};
use raster::matrix::Matrix;
use raster::mode::Mode;
use raster::path::{Path, Point as Spot, Rect, Rule, Step};
use raster::stroke::{Cap, Join, Pen};
use renderer_css::keywords::kw;
use renderer_css::style::{Computed, Style};
use renderer_css::svg_path::{self, Segment};
use renderer_css::transform::{self, Flat};
use renderer_css::value::Item;
use renderer_dom::node::{self, Kind, Node};
use renderer_dom::{QName, Space, Tree as _, attributes};
use renderer_heap::Ref;
use renderer_js::text;
use renderer_layout::fragment::Point;
use renderer_layout::order::Space as Within;
use renderer_layout::place::Laid;
use renderer_layout::shape::{self, Cut, Edges};
use renderer_layout::stacking::{is, is_visible, opacity};
use renderer_layout::unit::LayoutUnit;
use std::sync::Arc;

/// What takes the pieces of a drawing.
pub trait Canvas {
    /// The space within one that is turned and moved by a map.
    fn moved(&mut self, within: Within, map: Flat) -> Within;
    /// By how much a line in this place is wider than it is at the `svg`.
    fn scale(&self, within: Within) -> f32;
    /// The clip within one that leaves what a shape in this space has.
    fn clipped(&mut self, within: Within, clip: Option<u32>, shape: Shape) -> Option<u32>;
    /// The space within one that is drawn as one picture with this opacity.
    fn faded(&mut self, within: Within, clip: Option<u32>, opacity: f32) -> Within;
    /// The space within one that is drawn as one picture and laid so on what is below it. `is_light`: how light it is counts alone.
    fn grouped(&mut self, within: Within, mode: Mode, is_light: bool) -> Within;
    /// The space within one whose picture goes through these. filter-effects-1 §5: what is around it, a clip as well, cuts what they make,
    /// and not what is put into it. `is_own`: the group around it is of the same element.
    fn filtered(
        &mut self,
        place: (Within, Option<u32>),
        steps: Vec<Filter>,
        is_own: bool,
    ) -> Within;
    fn put(&mut self, within: Within, clip: Option<u32>, shape: Shape, paint: Paint);
    fn gap(&mut self, what: &'static str);
}

/// An element that a `use` stands for or that masks another, within the others that are being painted so.
struct Used {
    of: Ref<Node>,
    outer: Option<Arc<Used>>,
}

/// Where the elements of a level are painted.
#[derive(Clone)]
struct Place {
    /// In the shadow tree of a `use`, that and the style of what is around.
    used: Option<(Arc<Used>, Arc<Style>)>,
    /// The masks whose shapes these are.
    masks: Option<Arc<Used>>,
    within: Within,
    clip: Option<u32>,
    /// SVG 2 §8.2 the size of the nearest viewport, which percentages are of.
    port: [f32; 2],
}

/// Goes through the elements in an `svg`, one with each step.
pub struct Walk {
    open: Vec<Level>,
}

struct Level {
    next: Option<Ref<Node>>,
    /// Whether those behind it are of the level.
    has_others: bool,
    place: Place,
    /// The mask of an element, the shapes in which come once the element is painted.
    behind: Option<Box<Masking>>,
}

/// A `mask` for what has these bounds in this place.
struct Masking {
    of: Ref<Node>,
    bounds: Rect,
    /// Its group has what is masked.
    place: Place,
    /// How its picture is laid on the other layers of the mask.
    mode: Mode,
    /// Whether how light it is counts, and not how opaque.
    is_light: bool,
}

/// The drawing of an element as a reader has it.
#[derive(Clone, Copy)]
pub struct Tree<'a> {
    pub laid: Laid<'a>,
}

impl Tree<'_> {
    pub fn attribute(&self, element: Ref<Node>, name: &str) -> Option<String> {
        let local = self.laid.store.name(name);
        let get = |name| attributes::get(self.laid.mem, element, name);
        // SVG 2 §16.1.5 Deprecated XLink URL reference attributes.
        let old = |name| (name == "href").then(|| get(QName::new(Space::XLink, local)));
        let value = get(QName::plain(local)).or_else(|| old(name).flatten())?;
        Some(text::whole(self.laid.store, self.laid.mem, value).to_string())
    }

    /// The local name of an element of SVG, or none of another node.
    pub fn tag(&self, r: Ref<Node>) -> Option<String> {
        let of = self.laid.mem.get(r);
        let is_svg = of.is_a(Kind::Element) && of.name().space() == Space::Svg;
        is_svg.then(|| self.laid.store.text(of.name().local()).to_string())
    }

    pub fn style(&self, element: Ref<Node>) -> Arc<Style> {
        (self.laid.style)(element)
    }

    pub fn children(&self, r: Ref<Node>) -> impl Iterator<Item = Ref<Node>> + '_ {
        node::children(self.laid.mem, r)
    }

    /// The element that a reference in the document of another one names: SVG 2 §16.1.
    pub fn named(&self, from: Ref<Node>, address: &str) -> Option<Ref<Node>> {
        let mem = self.laid.mem;
        let id = address.strip_prefix('#').filter(|id| !id.is_empty())?;
        let root = std::iter::successors(Some(from), |r| mem.get(*r).parent().some()).last()?;
        let next = |at: &Ref<Node>| node::after(mem, root, *at).map(|next| next.0);
        let mut all = std::iter::successors(Some(root), next);
        all.find(|r| {
            mem.get(*r).is_a(Kind::Element) && self.attribute(*r, "id").as_deref() == Some(id)
        })
    }
}

/// A computed length, with shares of this; none where it is a keyword.
pub fn length(style: &Style, name: &str, whole: f32) -> Option<f32> {
    let value = style.named(name);
    if matches!(value.items(), [] | [Item::Keyword(_)]) {
        return None;
    }
    let all = Computed::lengths_of(value.values(), value.items(), f64::from(whole));
    all.first().map(|v| *v as f32)
}

/// SVG 2 §8.9 Units: what percentages are of that are neither of the width nor of the height.
pub fn diagonal([width, height]: [f32; 2]) -> f32 {
    ((width * width + height * height) / 2.0).sqrt()
}

/// SVG 2 §4.1's numbers in an attribute, with a unit or a percentage of `whole`.
pub fn measured(text: &str, whole: f32) -> Option<f32> {
    const UNITS: [(&str, f32); 7] = [
        ("px", 1.0),
        ("in", 96.0),
        ("cm", 96.0 / 2.54),
        ("mm", 96.0 / 25.4),
        ("pt", 96.0 / 72.0),
        ("pc", 16.0),
        ("%", 0.01),
    ];
    let text = text.trim_ascii();
    let unit = UNITS.iter().find(|(name, _)| text.ends_with(name));
    let (number, by) = match unit {
        Some(("%", by)) => (text.trim_end_matches('%'), by * whole),
        Some((name, by)) => (text.trim_end_matches(name), *by),
        None => (text, 1.0),
    };
    let is_number = number
        .bytes()
        .all(|c| c.is_ascii_digit() || b"+-.eE".contains(&c));
    is_number
        .then(|| number.parse::<f32>().ok())
        .flatten()
        .map(|v| v * by)
}

/// §8.6 The viewBox attribute, a list of four numbers whose size is not negative.
fn view_box(tree: &Tree<'_>, element: Ref<Node>) -> Option<[f64; 4]> {
    let text = tree.attribute(element, "viewBox")?;
    let parts = text.split(|c: char| c == ',' || c.is_ascii_whitespace());
    let parts = parts.filter(|part| !part.is_empty());
    let all: Vec<f64> = parts.map(|part| part.parse().ok()).collect::<Option<_>>()?;
    let of: [f64; 4] = all.try_into().ok()?;
    (of[2] >= 0.0 && of[3] >= 0.0).then_some(of)
}

/// §8.8 The preserveAspectRatio attribute: SVGPreserveAspectRatio::ComputeTransform.
fn fitted(tree: &Tree<'_>, element: Ref<Node>, view: [f64; 4], port: [f64; 2]) -> Flat {
    let [x, y, width, height] = view;
    let text = tree.attribute(element, "preserveAspectRatio");
    let text = text.unwrap_or_default();
    let mut words = text.split_ascii_whitespace();
    let align = words.next().unwrap_or("xMidYMid");
    let scales = [port[0] / width, port[1] / height];
    if align == "none" {
        return scaled(scales).after(&Flat::shift([-x, -y]));
    }
    let is_slice = words.next() == Some("slice");
    let is_by_height = (width / height < port[0] / port[1]) != is_slice;
    let scale = scales[usize::from(is_by_height)];
    // How much of the free space is before the picture.
    let share = |min: &str, max: &str| match () {
        () if align.contains(min) => 0.0,
        () if align.contains(max) => 1.0,
        () => 0.5,
    };
    let free = match is_by_height {
        true => [
            (width - port[0] * height / port[1]) * share("xMin", "xMax"),
            0.0,
        ],
        false => [
            0.0,
            (height - port[1] * width / port[0]) * share("YMin", "YMax"),
        ],
    };
    scaled([scale; 2]).after(&Flat::shift([-x - free[0], -y - free[1]]))
}

fn scaled([x, y]: [f64; 2]) -> Flat {
    Flat([[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, 1.0]])
}

/// The figure of an element of §10 Basic Shapes, or of §9 Paths.
pub enum Figure {
    Rect(Rect),
    Path(Path),
}

impl Figure {
    fn filled(&self, rule: Rule) -> Shape {
        match self {
            Figure::Rect(of) => Shape::Rect(*of),
            Figure::Path(path) => Shape::Path(path.clone(), rule),
        }
    }

    fn lined(&self, pen: Pen) -> Shape {
        match self {
            Figure::Rect(of) => Shape::Frame(*of, pen),
            Figure::Path(path) => Shape::Line(path.clone(), pen),
        }
    }

    /// §8.10 Object bounding box units: the least rectangle around it.
    pub fn bounds(&self) -> Rect {
        match self {
            Figure::Rect(of) => *of,
            Figure::Path(path) => path.tight_bounds().unwrap_or_default(),
        }
    }
}

/// §9.5: a path that goes through the segments of its data.
fn path_of(segments: &[Segment]) -> Path {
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
    }
    path
}

fn oval(x: f32, y: f32, [across, down]: [f32; 2]) -> Figure {
    let mut path = Path::new();
    path.add_oval(Rect::new(x - across, y - down, x + across, y + down));
    Figure::Path(path)
}

/// The figure that an element draws; none for one that is no shape or has no area to go along.
pub fn figure(tree: &Tree<'_>, r: Ref<Node>, style: &Style, port: [f32; 2]) -> Option<Figure> {
    let whole = |name: &str| match name {
        "x" | "cx" | "width" | "rx" => port[0],
        "y" | "cy" | "height" | "ry" => port[1],
        _ => diagonal(port),
    };
    let of = |name: &str| length(style, name, whole(name));
    let or_zero = |name: &str| of(name).unwrap_or(0.0);
    let given = |name: &str, whole: f32| {
        let text = tree.attribute(r, name);
        text.and_then(|text| measured(&text, whole)).unwrap_or(0.0)
    };
    // One that is not said is the other one.
    let radii = || match [of("rx"), of("ry")].map(|v| v.filter(|v| *v >= 0.0)) {
        [Some(x), Some(y)] => [x, y],
        [one, other] => [one.or(other).unwrap_or(0.0); 2],
    };
    let points = |closes: bool| {
        let text = tree.attribute(r, "points")?;
        let units: Vec<u16> = format!("M{text}").encode_utf16().collect();
        let mut path = path_of(&svg_path::begun(&units).0);
        if closes {
            path.close();
        }
        Some(path)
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
        "line" => {
            let mut path = Path::new();
            path.move_to(Spot::new(given("x1", port[0]), given("y1", port[1])));
            path.line_to(Spot::new(given("x2", port[0]), given("y2", port[1])));
            path
        }
        "polyline" => points(false)?,
        "polygon" => points(true)?,
        "path" => {
            let of = style.named("d");
            let text = of.items().iter().find_map(|item| match item {
                Item::String(at) => Some(&of.values().texts[*at as usize]),
                _ => None,
            })?;
            let units: Vec<u16> = text.units().collect();
            path_of(&svg_path::parse(&units)?)
        }
        _ => return None,
    };
    (!path.steps().is_empty()).then_some(Figure::Path(path))
}

pub fn rule(style: &Style, name: &str) -> Rule {
    match has(style, name, "evenodd") {
        true => Rule::EvenOdd,
        false => Rule::NonZero,
    }
}

/// §13.7.6 Dashing strokes: the lengths, and from where on they go. None for a line without dashes.
fn dashes(
    tree: &Tree<'_>,
    r: Ref<Node>,
    style: &Style,
    (path, port): (&Path, [f32; 2]),
) -> Option<(Vec<f32>, f32)> {
    let whole = diagonal(port);
    let value = style.named("stroke-dasharray");
    if value.is(kw::NONE) {
        return None;
    }
    let all = value.items().split(|item| *item == Item::Comma);
    let all = all.map(|item| Computed::length_of(value.values(), item, f64::from(whole)));
    // §9.6.1 The pathLength attribute.
    let said = tree.attribute(r, "pathLength");
    let said = said.and_then(|text| text.trim_ascii().parse::<f32>().ok());
    let by = said.filter(|said| *said >= 0.0).map_or(1.0, |said| {
        let length = path.length();
        match length > 0.0 {
            true => (length / said).min(f32::MAX),
            false => 0.0,
        }
    });
    let mut all: Vec<f32> = all.map(|v| v as f32 * by).collect();
    if all.len() % 2 == 1 {
        all.extend_from_within(..);
    }
    let shift = length(style, "stroke-dashoffset", whole).unwrap_or(0.0) * by;
    Some((all, shift))
}

/// §13.7 Stroke properties.
fn pen(style: &Style, port: [f32; 2]) -> Option<Pen> {
    let width = length(style, "stroke-width", diagonal(port)).unwrap_or(1.0);
    let limit = style.named("stroke-miterlimit").number();
    let pen = Pen {
        width,
        cap: match () {
            () if has(style, "stroke-linecap", "round") => Cap::Round,
            () if has(style, "stroke-linecap", "square") => Cap::Square,
            () => Cap::Butt,
        },
        join: match () {
            () if has(style, "stroke-linejoin", "round") => Join::Round,
            () if has(style, "stroke-linejoin", "bevel") => Join::Bevel,
            () => Join::Miter,
        },
        limit: limit.map_or(4.0, |(limit, _)| limit as f32),
    };
    (width > 0.0).then_some(pen)
}

/// §13.9 The paint-order property: whether the lines are painted before the area.
fn is_line_first(style: &Style) -> bool {
    let order = style.named("paint-order");
    let names = &renderer_css::grammar::Grammar::get().keywords;
    let first = order.items().iter().find_map(|item| match item {
        Item::Keyword(word) => Some(names.name(*word)).filter(|name| *name != "markers"),
        _ => None,
    });
    first == Some("stroke")
}

/// css-transforms-1 §4 and css-transforms-2 §3.1, whose reference box is the viewport where the style does not say another.
fn moves(style: &Style, port: [f32; 2], figure: Option<&Figure>) -> Option<Flat> {
    let is_own = ["fill-box", "content-box", "stroke-box", "border-box"]
        .iter()
        .any(|word| has(style, "transform-box", word));
    let own = figure.filter(|_| is_own).map(Figure::bounds);
    let Some(own) = own else {
        return transform::of(style, port.map(f64::from)).map(|map| map.flat());
    };
    let size = [own.right - own.left, own.bottom - own.top].map(f64::from);
    let map = transform::of(style, size)?.flat();
    Some(map.at([f64::from(own.left), f64::from(own.top)]))
}

/// Elements that are painted where something names them and not where they are.
const UNSEEN: [&str; 18] = [
    "clipPath",
    "defs",
    "desc",
    "filter",
    "linearGradient",
    "marker",
    "mask",
    "metadata",
    "pattern",
    "radialGradient",
    "script",
    "stop",
    "style",
    "symbol",
    "title",
    "view",
    "animate",
    "set",
];

impl Walk {
    /// Of an `svg` whose border box is `snapped` in whole pixels and `size` large, with its content box `inner` in it. None where nothing
    /// of it is rendered: SVGRootPainter::TransformToPixelSnappedBorderBox.
    pub fn new(
        tree: &Tree<'_>,
        element: Ref<Node>,
        (within, clip): (Within, Option<u32>),
        [at, size]: [Point; 2],
        [corner, inner]: [Point; 2],
        canvas: &mut dyn Canvas,
    ) -> Option<Walk> {
        let snapped = pixels(at, size);
        if snapped.is_empty() || inner.iter().any(|side| *side <= LayoutUnit::ZERO) {
            return None;
        }
        let mut map = Flat::shift([snapped.left, snapped.top].map(f64::from));
        map = map.after(&Flat::shift(corner.map(|side| f64::from(side.float()))));
        let inner = inner.map(LayoutUnit::float);
        let mut port = inner;
        if let Some(view) = view_box(tree, element) {
            if view[2] == 0.0 || view[3] == 0.0 {
                return None;
            }
            map = map.after(&fitted(tree, element, view, inner.map(f64::from)));
            port = [view[2] as f32, view[3] as f32];
        }
        let within = canvas.moved(within, map);
        let first = tree.children(element).next();
        let place = Place {
            used: None,
            masks: None,
            within,
            clip,
            port,
        };
        let open = vec![Level {
            next: first,
            has_others: true,
            place,
            behind: None,
        }];
        Some(Walk { open })
    }

    /// Of the element that masks the box of another one, in the group of that mask.
    pub fn masks(
        tree: &Tree<'_>,
        element: Ref<Node>,
        by: &background::Element,
        within: Within,
        canvas: &mut dyn Canvas,
    ) -> Option<Walk> {
        let of = masked_by(tree, element, &by.address, None)?;
        let size = [by.area.right - by.area.left, by.area.bottom - by.area.top];
        let corner = [by.area.left, by.area.top].map(f64::from);
        let place = Place {
            used: None,
            masks: None,
            within: canvas.moved(within, Flat::shift(corner)),
            clip: None,
            port: size,
        };
        let mask = Masking {
            of,
            bounds: Rect::new(0.0, 0.0, size[0], size[1]),
            place,
            mode: by.mode,
            is_light: by.is_light || by.is_own && is_light(tree, of),
        };
        let open = vec![mask.shapes(tree, canvas)];
        Some(Walk { open })
    }

    /// Paints the next element. Whether there is another.
    pub fn step(&mut self, tree: &Tree<'_>, canvas: &mut dyn Canvas) -> bool {
        let Some(level) = self.open.last_mut() else {
            return false;
        };
        let Some(r) = level.next else {
            let done = self.open.pop().expect("it was the last");
            let mask = done.behind.map(|mask| mask.begin(tree, canvas));
            self.open.extend(mask);
            return !self.open.is_empty();
        };
        let place = level.place.clone();
        let behind = tree.laid.mem.get(r).next().some();
        level.next = behind.filter(|_| level.has_others);
        if let Some(tag) = tree.tag(r)
            && !UNSEEN.contains(&tag.as_str())
        {
            let style = match &place.used {
                Some((_, around)) => (tree.laid.style_in)(r, around),
                None => tree.style(r),
            };
            if !style.hides() {
                let inside = self.element(tree, r, &tag, &style, place, canvas);
                self.open.extend(inside);
            }
        }
        true
    }

    /// Paints an element; what is in it, if that is to be painted.
    fn element(
        &self,
        tree: &Tree<'_>,
        r: Ref<Node>,
        tag: &str,
        style: &Arc<Style>,
        mut place: Place,
        canvas: &mut dyn Canvas,
    ) -> Option<Level> {
        let (within, port) = (place.within, place.port);
        let figure = figure(tree, r, style, port);
        let is_container = matches!(tag, "g" | "a" | "svg" | "switch" | "use");
        if figure.is_none() && !is_container {
            canvas.gap(match tag {
                "text" => "text in an SVG",
                "image" => "`image` in an SVG",
                "foreignObject" => "`foreignObject`",
                _ => return None,
            });
            return None;
        }
        // As in Chrome 159 an element whose one mask is none is painted without it.
        let mask = match style.named("mask-image").items() {
            [Item::Keyword(kw::NONE)] => None,
            [Item::Url(at)] => {
                let address = style.named("mask-image").values().texts[*at as usize].to_string();
                if !address.starts_with('#') {
                    canvas.gap("a mask in an SVG that is an image");
                    return None;
                }
                masked_by(tree, r, &address, place.masks.as_ref())
            }
            _ => {
                canvas.gap("a mask in an SVG that is an image");
                return None;
            }
        };
        let opacity = opacity(style) as f32;
        if opacity <= 0.0 {
            return None;
        }
        if let Some(map) = moves(style, port, figure.as_ref()) {
            place.within = canvas.moved(within, map);
        }
        let named = |name: &str| match style.named(name).items() {
            [Item::Url(at), ..] => {
                let address = &style.named(name).values().texts[*at as usize];
                tree.named(r, &address.to_string())
            }
            _ => None,
        };
        if let Some(of) = named("clip-path") {
            let is_by_size =
                tree.attribute(of, "clipPathUnits").as_deref() == Some("objectBoundingBox");
            let bounds = figure.as_ref().map(Figure::bounds);
            let bounds = bounds
                .or_else(|| is_by_size.then(|| group_bounds(tree, r, style, &place, canvas))?);
            place.clip = clip_of(tree, of, bounds, &place, canvas)?;
        } else if !is(style.named("clip-path"), "none") {
            let bounds = match has(style, "clip-path", "view-box") {
                true => Rect::new(0.0, 0.0, port[0], port[1]),
                false => figure
                    .as_ref()
                    .map(Figure::bounds)
                    .or_else(|| group_bounds(tree, r, style, &place, canvas))?,
            };
            let edges = [bounds.left, bounds.top, bounds.right, bounds.bottom];
            if let Some(Cut::Shape(of) | Cut::Box(of)) = shape::cut(style, || Edges::plain(edges)) {
                place.clip = canvas.clipped(place.within, place.clip, shape_of(&of));
            }
        }
        let has_group = opacity < 1.0 || mask.is_some();
        if has_group {
            place.within = canvas.faded(place.within, place.clip, opacity);
        }
        let mask = mask.map(|of| {
            let bounds = figure.as_ref().map(Figure::bounds);
            let is_by_size = units(tree, of).contains(&true);
            let bounds = bounds
                .or_else(|| is_by_size.then(|| group_bounds(tree, r, style, &place, canvas))?);
            let is_own = has(style, "mask-mode", "match-source");
            Masking {
                of,
                bounds: bounds.unwrap_or_default(),
                place: Place {
                    used: None,
                    ..place.clone()
                },
                mode: Mode::SrcOver,
                is_light: has(style, "mask-mode", "luminance") || is_own && is_light(tree, of),
            }
        });
        let current = color(style, "color").unwrap_or([0, 0, 0, 255]);
        match filter::steps(style, "filter", current) {
            Ok(None) => {}
            Ok(Some(steps)) => {
                let place_in = (place.within, place.clip.take());
                place.within = canvas.filtered(place_in, steps, has_group);
            }
            Err(gap) => canvas.gap(gap),
        }
        let level = self.content(tree, (r, tag), style, figure, place, canvas);
        let Some(mask) = mask else {
            return level;
        };
        Some(match level {
            Some(level) => {
                debug_assert!(level.behind.is_none(), "an element has one mask");
                Level {
                    behind: Some(Box::new(mask)),
                    ..level
                }
            }
            None => mask.begin(tree, canvas),
        })
    }

    /// Paints the shape of an element; what is in it, if that is to be painted.
    fn content(
        &self,
        tree: &Tree<'_>,
        (r, tag): (Ref<Node>, &str),
        style: &Arc<Style>,
        figure: Option<Figure>,
        mut place: Place,
        canvas: &mut dyn Canvas,
    ) -> Option<Level> {
        let port = place.port;
        let Some(figure) = figure else {
            if tag == "use" {
                return used(tree, r, style, place, canvas);
            }
            if let Some((_, around)) = &mut place.used {
                *around = style.clone();
            }
            if tag == "svg" {
                let size = sized(style, port);
                place = inner(tree, r, style, (place, size), canvas)?;
            }
            return Some(Level {
                next: tree.children(r).next(),
                has_others: true,
                place,
                behind: None,
            });
        };
        if is_visible(style) {
            paint(tree, r, style, &figure, &place, canvas);
        }
        None
    }
}

/// The size that `width` and `height` say, all of the viewport where they are `auto`.
fn sized(style: &Style, port: [f32; 2]) -> [f32; 2] {
    let of = |name: &str, whole: f32| length(style, name, whole).unwrap_or(whole);
    [of("width", port[0]), of("height", port[1])]
}

/// §5.6 The use element: what is in its shadow tree, a copy of the element that it names with its styles made anew in this one.
fn used(
    tree: &Tree<'_>,
    r: Ref<Node>,
    style: &Arc<Style>,
    mut place: Place,
    canvas: &mut dyn Canvas,
) -> Option<Level> {
    let address = tree.attribute(r, "href")?;
    if !address.starts_with('#') {
        canvas.gap("a `use` of another document");
        return None;
    }
    let of = tree.named(r, &address)?;
    let tag = tree.tag(of)?;
    let outer = place.used.take().map(|(used, _)| used);
    let mut all = std::iter::successors(outer.as_deref(), |used| used.outer.as_deref());
    let parent = |r: &Ref<Node>| tree.laid.mem.get(*r).parent().some();
    // One that has itself in it has none.
    if all.any(|used| used.of == of) || std::iter::successors(Some(r), parent).any(|r| r == of) {
        return None;
    }
    let port = place.port;
    let at = |name: &str, whole: f32| f64::from(length(style, name, whole).unwrap_or(0.0));
    let at = [at("x", port[0]), at("y", port[1])];
    if at != [0.0; 2] {
        place.within = canvas.moved(place.within, Flat::shift(at));
    }
    let used = Arc::new(Used { of, outer });
    if !matches!(tag.as_str(), "symbol" | "svg") {
        place.used = Some((used, style.clone()));
        return Some(Level {
            next: Some(of),
            has_others: false,
            place,
            behind: None,
        });
    }
    let own = (tree.laid.style_in)(of, style);
    if own.hides() && tag != "symbol" {
        return None;
    }
    // Its size is that of the `use` where that says one.
    let mut size = sized(&own, port);
    for (axis, name) in ["width", "height"].into_iter().enumerate() {
        if tag == "symbol" {
            size[axis] = port[axis];
        }
        if let Some(said) = length(style, name, port[axis]) {
            size[axis] = said;
        }
    }
    let mut place = inner(tree, of, &own, (place, size), canvas)?;
    place.used = Some((used, own));
    Some(Level {
        next: tree.children(of).next(),
        has_others: true,
        place,
        behind: None,
    })
}

/// The `mask` that an address names; none for another element, and for one whose shapes `within` has this one among.
fn masked_by(
    tree: &Tree<'_>,
    r: Ref<Node>,
    address: &str,
    within: Option<&Arc<Used>>,
) -> Option<Ref<Node>> {
    let of = tree.named(r, address)?;
    let mut all = std::iter::successors(within, |used| used.outer.as_ref());
    let is_one = tree.tag(of).as_deref() == Some("mask") && !all.any(|used| used.of == of);
    is_one.then_some(of)
}

/// css-masking-1 §5.1 `mask-type`: whether how light its shapes are counts, and not how opaque.
fn is_light(tree: &Tree<'_>, mask: Ref<Node>) -> bool {
    !has(&tree.style(mask), "mask-type", "alpha")
}

/// css-masking-1 §4 `maskUnits` and `maskContentUnits`: whether each goes by the size of what is masked.
fn units(tree: &Tree<'_>, mask: Ref<Node>) -> [bool; 2] {
    let of = |name: &str| tree.attribute(mask, name);
    [
        of("maskUnits").as_deref() != Some("userSpaceOnUse"),
        of("maskContentUnits").as_deref() == Some("objectBoundingBox"),
    ]
}

impl Masking {
    /// The group of the mask, once what it masks is painted.
    fn begin(mut self, tree: &Tree<'_>, canvas: &mut dyn Canvas) -> Level {
        self.place.within = canvas.grouped(self.place.within, Mode::DstIn, false);
        // A picture of nothing leaves nothing of the element.
        let (nothing, nowhere) = (Paint::Color([0; 4]), Shape::Rect(Rect::default()));
        canvas.put(self.place.within, None, nowhere, nothing);
        self.shapes(tree, canvas)
    }

    /// css-masking-1 §4 The mask element: SVGMaskPainter::PaintSVGMaskLayer.
    fn shapes(self, tree: &Tree<'_>, canvas: &mut dyn Canvas) -> Level {
        let Masking {
            of,
            bounds,
            mut place,
            mode,
            is_light,
        } = self;
        let [is_by_size, has_own_units] = units(tree, of);
        let size = [bounds.right - bounds.left, bounds.bottom - bounds.top];
        let (corner, whole) = match is_by_size {
            true => ([bounds.left, bounds.top], [1.0; 2]),
            false => ([0.0; 2], place.port),
        };
        let side = |name: &str, axis: usize, other: f32| {
            let text = tree.attribute(of, name);
            let said = text.and_then(|text| measured(&text, whole[axis]));
            let said = said.unwrap_or(other * whole[axis]);
            if is_by_size { said * size[axis] } else { said }
        };
        let (left, top) = (
            corner[0] + side("x", 0, -0.1),
            corner[1] + side("y", 1, -0.1),
        );
        let (width, height) = (
            side("width", 0, 1.2).max(0.0),
            side("height", 1, 1.2).max(0.0),
        );
        let area = Rect::new(left, top, left + width, top + height);
        place.clip = canvas.clipped(place.within, None, Shape::Rect(area));
        if is_light || mode != Mode::SrcOver {
            place.within = canvas.grouped(place.within, mode, is_light);
        }
        if has_own_units {
            place.within = canvas.moved(place.within, server::onto(bounds));
            place.port = [1.0; 2];
        }
        let outer = place.masks.take();
        place.masks = Some(Arc::new(Used { of, outer }));
        Level {
            next: tree.children(of).next(),
            has_others: true,
            place,
            behind: None,
        }
    }
}

/// SVG 2 §8.10 Object bounding box units: the least rectangle around the shapes in an element that has none itself, in its coordinates.
fn group_bounds(
    tree: &Tree<'_>,
    r: Ref<Node>,
    style: &Arc<Style>,
    place: &Place,
    canvas: &mut dyn Canvas,
) -> Option<Rect> {
    let mut whole: Option<Rect> = None;
    let mut open = vec![(r, style.clone(), Matrix::IDENTITY)];
    while let Some((r, around, map)) = open.pop() {
        if matches!(
            tree.tag(r).as_deref(),
            Some("use" | "svg" | "text" | "image" | "foreignObject")
        ) {
            canvas.gap("the size of a group with `use`, `svg` or text in it");
            continue;
        }
        for child in tree.children(r) {
            let Some(tag) = tree
                .tag(child)
                .filter(|tag| !UNSEEN.contains(&tag.as_str()))
            else {
                continue;
            };
            let style = match place.used {
                Some(_) => (tree.laid.style_in)(child, &around),
                None => tree.style(child),
            };
            if style.hides() {
                continue;
            }
            let figure = figure(tree, child, &style, place.port);
            let own = moves(&style, place.port, figure.as_ref());
            let map = own.map_or(map, |own| map.after(&server::matrix(&own)));
            let Some(figure) = figure else {
                if matches!(
                    tag.as_str(),
                    "g" | "a" | "switch" | "use" | "svg" | "text" | "image" | "foreignObject"
                ) {
                    open.push((child, style, map));
                }
                continue;
            };
            let own = map.map_rect(figure.bounds());
            whole = Some(whole.map_or(own, |whole| {
                Rect::new(
                    whole.left.min(own.left),
                    whole.top.min(own.top),
                    whole.right.max(own.right),
                    whole.bottom.max(own.bottom),
                )
            }));
        }
    }
    whole
}

/// §8.2: an `svg` in another one makes a viewport of its own, of this size.
fn inner(
    tree: &Tree<'_>,
    r: Ref<Node>,
    style: &Style,
    (mut place, size): (Place, [f32; 2]),
    canvas: &mut dyn Canvas,
) -> Option<Place> {
    let of = |name: &str, whole: f32| length(style, name, whole);
    let (x, y) = (
        of("x", place.port[0]).unwrap_or(0.0),
        of("y", place.port[1]).unwrap_or(0.0),
    );
    if size[0] <= 0.0 || size[1] <= 0.0 {
        return None;
    }
    if !has(style, "overflow-x", "visible") {
        let area = Shape::Rect(Rect::new(x, y, x + size[0], y + size[1]));
        place.clip = canvas.clipped(place.within, place.clip, area);
    }
    let mut map = Flat::shift([x, y].map(f64::from));
    place.port = size;
    if let Some(view) = view_box(tree, r) {
        if view[2] == 0.0 || view[3] == 0.0 {
            return None;
        }
        map = map.after(&fitted(tree, r, view, size.map(f64::from)));
        place.port = [view[2] as f32, view[3] as f32];
    }
    place.within = canvas.moved(place.within, map);
    Some(place)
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

/// css-masking-1 §5.1: what the element of SVG that an address names leaves of another element's box, from whose corner its coordinates are.
/// None where nothing is left.
pub fn clip_box(
    tree: &Tree<'_>,
    (element, address): (Ref<Node>, &str),
    [corner, size]: [[f32; 2]; 2],
    (within, clip): (Within, Option<u32>),
    canvas: &mut dyn Canvas,
) -> Option<Option<u32>> {
    let Some(of) = tree.named(element, address) else {
        return Some(clip);
    };
    let place = Place {
        used: None,
        masks: None,
        within: canvas.moved(within, Flat::shift(corner.map(f64::from))),
        clip,
        port: size,
    };
    let bounds = Rect::new(0.0, 0.0, size[0], size[1]);
    clip_of(tree, of, Some(bounds), &place, canvas)
}

/// css-masking-1 §3.5 The clipPath element, as ClipPathClipper::PathBasedClip has it: the shapes in it as one. None where nothing is left.
fn clip_of(
    tree: &Tree<'_>,
    of: Ref<Node>,
    bounds: Option<Rect>,
    place: &Place,
    canvas: &mut dyn Canvas,
) -> Option<Option<u32>> {
    if tree.tag(of).as_deref() != Some("clipPath") {
        // One that names no clip is as if it were not there.
        return Some(place.clip);
    }
    let own = tree.style(of);
    let mut port = place.port;
    let mut map = moves(&own, port, None).unwrap_or(Flat::IDENTITY);
    if tree.attribute(of, "clipPathUnits").as_deref() == Some("objectBoundingBox") {
        let bounds = bounds?;
        port = [1.0; 2];
        map = server::onto(bounds).after(&map);
    }
    let (mut whole, mut own_rule, mut count) = (Path::new(), Rule::NonZero, 0);
    for child in tree.children(of) {
        if tree.tag(child).is_none() {
            continue;
        }
        let style = tree.style(child);
        if style.hides() || !is_visible(&style) {
            continue;
        }
        let Some(figure) = figure(tree, child, &style, port) else {
            if matches!(tree.tag(child).as_deref(), Some("use" | "text")) {
                canvas.gap("`use` or text in a `clipPath`");
            }
            continue;
        };
        let map = moves(&style, port, Some(&figure)).unwrap_or(Flat::IDENTITY);
        let path = match figure {
            Figure::Rect(rect) => Path::rect(rect),
            Figure::Path(path) => path,
        };
        whole.add(&path.mapped(&server::matrix(&map)));
        (own_rule, count) = (rule(&style, "clip-rule"), count + 1);
    }
    if count > 1 {
        own_rule = Rule::NonZero;
    }
    let shape = Shape::Path(whole.mapped(&server::matrix(&map)), own_rule);
    let mut clip = canvas.clipped(place.within, place.clip, shape);
    if let [Item::Url(at)] = own.named("clip-path").items()
        && let Some(next) = tree.named(
            of,
            &own.named("clip-path").values().texts[*at as usize].to_string(),
        )
        && next != of
    {
        canvas.gap("a `clipPath` that is clipped itself");
        clip = place.clip;
    }
    (count > 0).then_some(clip)
}

/// §13 Painting: the area and the lines of a shape.
fn paint(
    tree: &Tree<'_>,
    r: Ref<Node>,
    style: &Style,
    figure: &Figure,
    place: &Place,
    canvas: &mut dyn Canvas,
) {
    for name in ["marker-start", "marker-mid", "marker-end"] {
        if !is(style.named(name), "none") {
            canvas.gap("markers in an SVG");
        }
    }
    if has(style, "shape-rendering", "crispEdges") || has(style, "shape-rendering", "optimizeSpeed")
    {
        canvas.gap("`shape-rendering`");
    }
    let part = |name: &'static str, canvas: &mut dyn Canvas| {
        let is_line = name == "stroke";
        let share = style.named(if is_line {
            "stroke-opacity"
        } else {
            "fill-opacity"
        });
        let share = share.number().map_or(1.0, |(share, _)| share as f32);
        let value = style.named(name);
        if value.is(kw::NONE) {
            return;
        }
        let served = match value.items() {
            [Item::Url(at), behind @ ..] => {
                let address = value.values().texts[*at as usize].to_string();
                let of = tree.named(r, &address);
                let paint = of.map(|of| {
                    let bounds = figure.bounds();
                    server::gradient(tree, of, bounds, place.port, share, canvas)
                });
                match paint {
                    Some(server::Served::Paint(paint)) => Some(paint),
                    Some(server::Served::Nothing) => return,
                    // §13.3: what stands behind the address is for one that is not there.
                    None | Some(server::Served::Unknown) => {
                        let own = color(style, "color");
                        match color_of(behind, value.values(), own) {
                            Some(color) => Some(Paint::Color(shared(color, share))),
                            None => return,
                        }
                    }
                }
            }
            _ => color(style, name).map(|color| Paint::Color(shared(color, share))),
        };
        let Some(paint) = served else {
            canvas.gap(if is_line {
                "the colour of `stroke`"
            } else {
                "the colour of `fill`"
            });
            return;
        };
        if !is_line {
            let shape = figure.filled(rule(style, "fill-rule"));
            canvas.put(place.within, place.clip, shape, paint);
            return;
        }
        if has(style, "vector-effect", "non-scaling-stroke") {
            canvas.gap("`vector-effect`");
        }
        if let Some(pen) = pen(style, place.port) {
            let path = match figure {
                Figure::Rect(of) => &Path::rect(*of),
                Figure::Path(path) => path,
            };
            let shape = match dashes(tree, r, style, (path, place.port)) {
                Some((lengths, shift)) => {
                    let scale = canvas.scale(place.within);
                    Shape::Line(path.dashed(&lengths, shift, scale), pen)
                }
                None => figure.lined(pen),
            };
            canvas.put(place.within, place.clip, shape, paint);
        }
    };
    let order = match is_line_first(style) {
        true => ["stroke", "fill"],
        false => ["fill", "stroke"],
    };
    for name in order {
        part(name, canvas);
    }
}

fn shared([r, g, b, a]: [u8; 4], share: f32) -> [u8; 4] {
    [r, g, b, (f32::from(a) * share + 0.5) as u8]
}
