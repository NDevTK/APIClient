//! What is inside of the elements that have others in them, and where: SVG 2 §5 Document Structure and §8.2 The initial viewport.

use crate::figure::{Figure, moves};
use crate::length::length;
use crate::text::Laid;
use crate::tree::{Tree, UNSEEN};
use crate::view::{fitted, matrix, sized, view_box};
use raster::matrix::Matrix;
use raster::path::Rect;
use renderer_css::style::Style;
use renderer_css::transform::Flat;
use renderer_dom::node::is_outer_svg;
use renderer_dom::{Node, QName, Tree as _};
use renderer_heap::Ref;
use renderer_js::store::Name;
use renderer_layout::lines::Faces;
use std::sync::Arc;

/// An element that a `use` stands for or that masks another, within the others that are being painted so.
pub struct Used {
    pub of: Ref<Node>,
    pub outer: Option<Arc<Used>>,
}

/// What elements stand in beside their coordinates.
#[derive(Clone)]
pub struct Around {
    /// In the shadow tree of a `use`, that and the style of what is around.
    pub used: Option<(Arc<Used>, Arc<Style>)>,
    /// SVG 2 §8.2 the size of the nearest viewport, which percentages are of.
    pub port: [f32; 2],
}

/// Where an element in a drawing stands, and what its own style is.
pub struct Stands {
    pub around: Around,
    pub style: Arc<Style>,
    /// From its coordinates to those of the content box of the outermost `svg`.
    pub matrix: Matrix,
    /// From there to those of the nearest viewport around it: what getCTM() gives.
    pub own: Matrix,
}

impl Stands {
    /// Of an element in an `svg` whose content box is so large, or of that itself. None where it is in none that is shown.
    pub fn of(tree: &Tree<'_>, r: Ref<Node>, inner: [f32; 2]) -> Option<Stands> {
        let mem = tree.laid.mem;
        let mut way = Vec::new();
        for at in tree.above(r) {
            tree.tag(at)?;
            way.push(at);
            if mem.get(at).name() == QName::svg(Name::SVG) && is_outer_svg(mem, at) {
                break;
            }
        }
        let root = way.pop()?;
        let mut map = Flat::IDENTITY;
        let mut port = inner;
        if let Some(view) = view_box(tree, root).filter(|view| view[2] > 0.0 && view[3] > 0.0) {
            map = fitted(tree, root, view, inner.map(f64::from));
            port = [view[2] as f32, view[3] as f32];
        }
        let around = Around { used: None, port };
        let mut stands = Stands {
            around,
            style: tree.style(root),
            matrix: matrix(&map),
            own: matrix(&map),
        };
        let mut fresh = None;
        for at in way.into_iter().rev() {
            // The viewport that this one is in is that of the element around it.
            if let Some(own) = fresh.take() {
                stands.own = own;
            }
            let (style, port) = (tree.style(at), stands.around.port);
            let figure = Figure::of(tree, at, &style, port);
            let mut map = moves(&style, port, figure.as_ref()).unwrap_or(Flat::IDENTITY);
            match tree.tag(at).as_deref() {
                Some("svg") => {
                    let size = sized(&style, port);
                    let around = stands.around.clone();
                    if let Some(inside) = viewport(tree, at, &style, (around, size), [0.0; 2]) {
                        map = map.after(&inside.map);
                        stands.around = inside.around;
                    }
                    fresh = Some(matrix(&map));
                }
                Some("symbol") => fresh = Some(Matrix::IDENTITY),
                _ => {}
            }
            let map = matrix(&map);
            stands.matrix = stands.matrix.after(&map);
            stands.own = stands.own.after(&map);
            stands.style = style;
        }
        Some(stands)
    }
}

/// SVGLayoutSupport::CalculateScreenFontSizeScalingFactor: how much larger letters are on the screen, whose heights are whole pixels there.
pub fn scale(of: &Matrix) -> f32 {
    ((of.a * of.a + of.b * of.b + of.c * of.c + of.d * of.d) / 2.0).sqrt()
}

impl Around {
    pub fn style(&self, tree: &Tree<'_>, r: Ref<Node>) -> Arc<Style> {
        match &self.used {
            Some((_, around)) => (tree.laid.style_in)(r, around),
            None => tree.style(r),
        }
    }
}

/// The elements in another one.
pub struct Inside {
    /// How far their viewport is moved, what of it is seen where not all is, and the map from there to them.
    pub shift: [f64; 2],
    pub area: Option<Rect>,
    pub map: Flat,
    pub around: Around,
    pub first: Option<Ref<Node>>,
    /// Whether those behind the first are there too.
    pub has_others: bool,
}

/// What is in a `g`, an `a`, a `switch`, an `svg` or a `use` that has this style, none where nothing of it is there.
pub fn inside(
    tree: &Tree<'_>,
    (r, tag): (Ref<Node>, &str),
    style: &Arc<Style>,
    mut around: Around,
) -> Result<Option<Inside>, &'static str> {
    if tag == "use" {
        return used(tree, r, style, around);
    }
    if let Some((_, of)) = &mut around.used {
        *of = style.clone();
    }
    if tag == "svg" {
        let size = sized(style, around.port);
        return Ok(viewport(tree, r, style, (around, size), [0.0; 2]));
    }
    Ok(Some(Inside {
        shift: [0.0; 2],
        area: None,
        map: Flat::IDENTITY,
        around,
        first: tree.children(r).next(),
        has_others: true,
    }))
}

/// §5.6 The use element: what is in its shadow tree, a copy of the element that it names with its styles made anew in this one.
fn used(
    tree: &Tree<'_>,
    r: Ref<Node>,
    style: &Arc<Style>,
    mut around: Around,
) -> Result<Option<Inside>, &'static str> {
    let Some(address) = tree.attribute(r, "href") else {
        return Ok(None);
    };
    if !address.starts_with('#') {
        return Err("a `use` of another document");
    }
    let Some((of, tag)) = tree
        .named(r, &address)
        .and_then(|of| Some((of, tree.tag(of)?)))
    else {
        return Ok(None);
    };
    let outer = around.used.take().map(|(used, _)| used);
    let mut all = std::iter::successors(outer.as_deref(), |used| used.outer.as_deref());
    // One that has itself in it has none.
    if all.any(|used| used.of == of) || tree.above(r).any(|r| r == of) {
        return Ok(None);
    }
    let port = around.port;
    let at = |name: &str, whole: f32| f64::from(length(style, name, whole).unwrap_or(0.0));
    let shift = [at("x", port[0]), at("y", port[1])];
    let used = Arc::new(Used { of, outer });
    if !matches!(tag.as_str(), "symbol" | "svg") {
        around.used = Some((used, style.clone()));
        return Ok(Some(Inside {
            shift,
            area: None,
            map: Flat::IDENTITY,
            around,
            first: Some(of),
            has_others: false,
        }));
    }
    let own = (tree.laid.style_in)(of, style);
    if own.hides() && tag != "symbol" {
        return Ok(None);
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
    around.used = Some((used, own.clone()));
    Ok(viewport(tree, of, &own, (around, size), shift))
}

/// §8.2: an `svg` in another one makes a viewport of its own, of this size.
fn viewport(
    tree: &Tree<'_>,
    r: Ref<Node>,
    style: &Style,
    (mut around, size): (Around, [f32; 2]),
    shift: [f64; 2],
) -> Option<Inside> {
    let of = |name: &str, whole: f32| length(style, name, whole).unwrap_or(0.0);
    let (x, y) = (of("x", around.port[0]), of("y", around.port[1]));
    if size[0] <= 0.0 || size[1] <= 0.0 {
        return None;
    }
    let area = Rect::new(x, y, x + size[0], y + size[1]);
    let mut map = Flat::shift([x, y].map(f64::from));
    around.port = size;
    if let Some(view) = view_box(tree, r) {
        if view[2] == 0.0 || view[3] == 0.0 {
            return None;
        }
        map = map.after(&fitted(tree, r, view, size.map(f64::from)));
        around.port = [view[2] as f32, view[3] as f32];
    }
    Some(Inside {
        shift,
        area: (!style.has("overflow-x", "visible")).then_some(area),
        map,
        around,
        first: tree.children(r).next(),
        has_others: true,
    })
}

/// SVG 2 §12.1 "Overview of embedded content": the box of an `image` or a `foreignObject`.
pub fn boxed(style: &Style, port: [f32; 2]) -> Result<Rect, &'static str> {
    let of = |name: &str, whole: f32| length(style, name, whole);
    let (x, y) = (
        of("x", port[0]).unwrap_or(0.0),
        of("y", port[1]).unwrap_or(0.0),
    );
    let (Some(width), Some(height)) = (of("width", port[0]), of("height", port[1])) else {
        return Err("an `image` in an SVG that does not say its size");
    };
    Ok(Rect::new(x, y, x + width.max(0.0), y + height.max(0.0)))
}

/// The elements that others are in.
pub fn is_container(tag: &str) -> bool {
    matches!(tag, "g" | "a" | "svg" | "switch" | "use")
}

/// SVG 2 §8.10 Object bounding box units: the least rectangle around what an element draws, in its coordinates. None where it draws nothing,
/// and an error where something in it is not measured yet. `around`: for an `svg` what its children stand in.
pub fn bounds(
    tree: &Tree<'_>,
    of: Ref<Node>,
    style: &Arc<Style>,
    around: &Around,
    (outer, faces): (&Matrix, &mut dyn Faces),
) -> Result<Option<Rect>, &'static str> {
    let mut whole: Option<Rect> = None;
    let mut open = vec![(of, style.clone(), around.clone(), Matrix::IDENTITY)];
    while let Some((r, style, around, map)) = open.pop() {
        let Some(tag) = tree.tag(r) else {
            continue;
        };
        let own = match &tag[..] {
            "text" => {
                let scale = scale(&outer.after(&map));
                Laid::of(tree, r, &style, &around, (scale, faces)).bounds()
            }
            "image" | "foreignObject" => Some(boxed(&style, around.port)?),
            _ => Figure::of(tree, r, &style, around.port).map(|own| own.bounds()),
        };
        if let Some(own) = own {
            let own = map.map_rect(own);
            whole = Some(whole.map_or(own, |whole| {
                Rect::new(
                    whole.left.min(own.left),
                    whole.top.min(own.top),
                    whole.right.max(own.right),
                    whole.bottom.max(own.bottom),
                )
            }));
            continue;
        }
        let is_itself = r == of && matches!(&tag[..], "svg" | "symbol");
        if !is_container(&tag) && !is_itself {
            continue;
        }
        let tag = if is_itself { "g" } else { &tag };
        let Some(inside) = inside(tree, (r, tag), &style, around)? else {
            continue;
        };
        let map = map.after(&matrix(&Flat::shift(inside.shift).after(&inside.map)));
        let next = |at: &Ref<Node>| tree.next(*at).filter(|_| inside.has_others);
        for child in std::iter::successors(inside.first, next) {
            let is_seen = tree
                .tag(child)
                .is_some_and(|tag| !UNSEEN.contains(&&tag[..]));
            if !is_seen {
                continue;
            }
            let style = inside.around.style(tree, child);
            if style.hides() {
                continue;
            }
            let port = inside.around.port;
            let own = moves(&style, port, Figure::of(tree, child, &style, port).as_ref());
            let map = own.map_or(map, |own| map.after(&matrix(&own)));
            open.push((child, style, inside.around.clone(), map));
        }
    }
    Ok(whole)
}
