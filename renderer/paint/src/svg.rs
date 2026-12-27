//! What an `svg` in a page shows: SVG 2 §3 Rendering Model, the elements in it painted in the order of the document, as Blink's
//! SVGRootPainter and SVGShapePainter have them.
//!
//! Residual. Not covered: masks that are images, and lines that do not scale. The next diffs build: each of them here. Absence shows as: its name among the gaps, and an icon that is not there.

use crate::background;
use crate::filter;
use crate::glyphs;
use crate::image::is_smooth;
use crate::paint::{Pictures, pixels};
use crate::server;
use crate::style::{color, color_of, has};
use raster::filter::Filter;
use raster::image::{Source, Stretched};
use raster::list::{Paint, Shape, pen_scale};
use raster::matrix::Matrix;
use raster::mode::Mode;
use raster::path::{Path, Rect, Rule};
use raster::pattern::Pattern;
use renderer_canvas::text::{Glyph, Set};
use renderer_css::keywords::kw;
use renderer_css::style::Style;
use renderer_css::transform::Flat;
use renderer_css::value::Item;
use renderer_dom::{Node, Tree as _};
use renderer_faces::FaceTable;
use renderer_heap::Ref;
use renderer_layout::fragment::Point;
use renderer_layout::lines::Faces;
use renderer_layout::order::{Space as Within, Unit, drawn};
use renderer_layout::shape::{self, Cut, Edges};
use renderer_layout::stacking::{is, is_visible, opacity};
use renderer_layout::tree::Pictured;
use renderer_layout::unit::LayoutUnit;
use renderer_svg::clip;
use renderer_svg::figure::{Figure, moves, shape_of, vertices};
use renderer_svg::marker;
use renderer_svg::place::{self, Around, Used, inside, is_container, scale};
use renderer_svg::stroke::{dashes, pen, rule};
use renderer_svg::text::Laid;
use renderer_svg::tree::Tree;
use renderer_svg::view::{fitted, onto, view_box};
use std::sync::Arc;

/// What takes the pieces of a drawing.
pub trait Canvas {
    /// The space within one that is turned and moved by a map.
    fn moved(&mut self, within: Within, map: Flat) -> Within;
    /// The map from this place to that of the `svg`, and the space of that in the same group.
    fn matrix(&self, within: Within) -> Matrix;
    fn outer(&self, within: Within) -> Within;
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
    /// Paints the box of a `foreignObject` with all that is in it, before anything else of the drawing.
    fn foreign(&mut self, unit: Unit);
    /// The number of what a pattern repeats, whose elements are painted behind the others of the drawing.
    fn swatch(&mut self, of: Aside) -> u32;
    /// The next one that waits to be painted, and its space.
    fn next_swatch(&mut self) -> Option<(Aside, Within)>;
    fn gap(&mut self, what: &'static str);
}

/// What a pattern repeats.
pub struct Aside {
    /// The element whose children are painted.
    pub of: Ref<Node>,
    /// The masks, the markers and the patterns that it is in, with itself.
    pub within: Option<Arc<Used>>,
    /// From the coordinates of those to one that is repeated.
    pub map: Flat,
    pub port: [f32; 2],
    /// Of one that is repeated.
    pub size: [f32; 2],
}

/// Where the elements of a level are painted.
#[derive(Clone)]
struct Place {
    around: Around,
    /// The masks, the markers and the patterns whose shapes these are.
    masks: Option<Arc<Used>>,
    context: Context,
    within: Within,
    clip: Option<u32>,
}

/// §13.2 "context paint": what the area and the line of the shape are painted with whose marker it is, but for how much is seen through.
type Context = Option<Arc<[Option<Paint>; 2]>>;

/// What letters are drawn from.
pub type Letters<'a> = (&'a mut FaceTable, Pictures<'a>);

/// Goes through the elements in an `svg`, one with each step.
pub struct Walk {
    open: Vec<Level>,
    /// The box of the `svg`; none for what a mask shows.
    of: Option<Unit>,
}

struct Level {
    next: Option<Ref<Node>>,
    /// Whether those behind it are of the level.
    has_others: bool,
    place: Place,
    /// The mask of an element, the shapes in which come once the element is painted.
    behind: Option<Box<Masking>>,
    /// The markers of a shape, which come before that, the first one last.
    markers: Vec<Level>,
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

impl Walk {
    /// Of the `svg` of this box, whose content box is `inner` in it. None where nothing of it is rendered:
    /// SVGRootPainter::TransformToPixelSnappedBorderBox.
    pub fn new(
        tree: &Tree<'_>,
        element: Ref<Node>,
        (of, clip): (Unit, Option<u32>),
        [corner, inner]: [Point; 2],
        canvas: &mut dyn Canvas,
    ) -> Option<Walk> {
        let snapped = pixels(of.at, of.fragment(tree.laid).size);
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
        let within = canvas.moved(of.space, map);
        let first = tree.children(element).next();
        let place = Place {
            around: Around { used: None, port },
            masks: None,
            context: None,
            within,
            clip,
        };
        let open = vec![Level {
            next: first,
            has_others: true,
            place,
            behind: None,
            markers: Vec::new(),
        }];
        let of = Some(of);
        Some(Walk { open, of })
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
            around: Around {
                used: None,
                port: size,
            },
            masks: None,
            context: None,
            within: canvas.moved(within, Flat::shift(corner)),
            clip: None,
        };
        let mask = Masking {
            of,
            bounds: Rect::new(0.0, 0.0, size[0], size[1]),
            place,
            mode: by.mode,
            is_light: by.is_light || by.is_own && is_light(tree, of),
        };
        let open = vec![mask.shapes(tree, canvas)];
        Some(Walk { open, of: None })
    }

    /// Paints the next element. Whether there is another.
    pub fn step(&mut self, tree: &Tree<'_>, canvas: &mut dyn Canvas, letters: Letters<'_>) -> bool {
        let Some(level) = self.open.last_mut() else {
            // Shapes are painted before what their patterns show, which is of no box.
            self.of = None;
            let next = canvas.next_swatch();
            self.open.extend(next.map(|(of, within)| Level {
                next: tree.children(of.of).next(),
                has_others: true,
                place: Place {
                    around: Around {
                        used: None,
                        port: of.port,
                    },
                    masks: of.within,
                    context: None,
                    within,
                    clip: None,
                },
                behind: None,
                markers: Vec::new(),
            }));
            return !self.open.is_empty();
        };
        let Some(r) = level.next else {
            if let Some(marker) = level.markers.pop() {
                self.open.push(marker);
                return true;
            }
            let done = self.open.pop().expect("it was the last");
            let mask = done.behind.map(|mask| mask.begin(tree, canvas));
            self.open.extend(mask);
            return true;
        };
        let place = level.place.clone();
        let behind = tree.laid.mem.get(r).next().some();
        level.next = behind.filter(|_| level.has_others);
        if let Some(tag) = tree.tag(r)
            && tree.is_seen(r, !level.has_others)
        {
            let style = place.around.style(tree, r);
            if !style.hides() {
                let inside = self.element((tree, letters), r, &tag, &style, place, canvas);
                self.open.extend(inside);
            }
        }
        true
    }

    /// Paints an element; what is in it, if that is to be painted.
    fn element(
        &self,
        (tree, letters): (&Tree<'_>, Letters<'_>),
        r: Ref<Node>,
        tag: &str,
        style: &Arc<Style>,
        mut place: Place,
        canvas: &mut dyn Canvas,
    ) -> Option<Level> {
        if tag == "foreignObject" {
            // What its own style does to it is done as to any box.
            self.foreign(tree, (r, style), &place, canvas);
            return None;
        }
        let (faces, pictures) = letters;
        let (within, port) = (place.within, place.around.port);
        let figure = match tag {
            "image" => Some(Figure::Rect(place::boxed(tree, r, style, port))),
            _ => Figure::of(tree, r, style, port),
        };
        if figure.is_none() && !is_container(tag) && tag != "text" {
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
        if let Some(of) = clip::named(tree, r, style, "clip-path") {
            let is_by_size =
                tree.attribute(of, "clipPathUnits").as_deref() == Some("objectBoundingBox");
            let bounds = figure.as_ref().map(Figure::bounds);
            let bounds = bounds.or_else(|| {
                is_by_size.then(|| bounds_of(tree, r, style, (&place, &mut *faces), canvas))?
            });
            place.clip = clip_of(tree, of, bounds, &place, canvas)?;
        } else if !is(style.named("clip-path"), "none") {
            let bounds = match has(style, "clip-path", "view-box") {
                true => Rect::new(0.0, 0.0, port[0], port[1]),
                false => figure
                    .as_ref()
                    .map(Figure::bounds)
                    .or_else(|| bounds_of(tree, r, style, (&place, &mut *faces), canvas))?,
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
            let bounds = bounds.or_else(|| {
                is_by_size.then(|| bounds_of(tree, r, style, (&place, &mut *faces), canvas))?
            });
            let is_own = has(style, "mask-mode", "match-source");
            Masking {
                of,
                bounds: bounds.unwrap_or_default(),
                place: Place {
                    around: Around { used: None, port },
                    ..place.clone()
                },
                mode: Mode::SrcOver,
                is_light: has(style, "mask-mode", "luminance") || is_own && is_light(tree, of),
            }
        });
        let of_place = place.clone();
        let mut around = || {
            let bounds = figure.as_ref().map(Figure::bounds);
            let of = || bounds_of(tree, r, style, (&of_place, &mut *faces), canvas);
            bounds.or_else(of).unwrap_or_default()
        };
        let subject = &mut filter::Subject {
            tree,
            element: r,
            bounds: &mut around,
            port,
            is_drawn: true,
        };
        match filter::steps(style, "filter", subject) {
            Ok(None) => {}
            Ok(Some(steps)) => {
                let has_element = steps.iter().any(|step| !step.is_function());
                let place_in = (place.within, place.clip.take());
                place.within = canvas.filtered(place_in, steps, has_group);
                if has_element {
                    // It may show something where the element shows nothing.
                    let (nothing, nowhere) = (Paint::Color([0; 4]), Shape::Rect(Rect::default()));
                    canvas.put(place.within, None, nowhere, nothing);
                }
            }
            Err(gap) => canvas.gap(gap),
        }
        let level = match tag {
            "text" => {
                write(tree, (r, style), &place, canvas, (faces, pictures));
                None
            }
            _ => self.content(tree, (r, tag), style, figure, place, canvas),
        };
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

    /// Has the box of a `foreignObject` painted, unless a `use` or a mask has it, where it is not rendered: SVGUseElement.
    fn foreign(
        &self,
        tree: &Tree<'_>,
        (r, style): (Ref<Node>, &Style),
        place: &Place,
        canvas: &mut dyn Canvas,
    ) {
        let port = place.around.port;
        let Some(of) = self.of.filter(|_| place.around.used.is_none()) else {
            return;
        };
        let own = place::boxed(tree, r, style, port);
        let map = place::own_map(tree, r, style, port);
        let within = map.map_or(place.within, |map| canvas.moved(place.within, map));
        let at = (place::corner(own), within, place.clip);
        if let Some(unit) = drawn(tree.laid, of, r, at) {
            canvas.foreign(unit);
        }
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
        let Some(figure) = figure else {
            let inside = match inside(tree, (r, tag), style, place.around) {
                Ok(inside) => inside?,
                Err(gap) => {
                    canvas.gap(gap);
                    return None;
                }
            };
            place.around = inside.around;
            if inside.shift != [0.0; 2] {
                place.within = canvas.moved(place.within, Flat::shift(inside.shift));
            }
            if let Some(area) = inside.area {
                place.clip = canvas.clipped(place.within, place.clip, Shape::Rect(area));
            }
            if inside.map != Flat::IDENTITY {
                place.within = canvas.moved(place.within, inside.map);
            }
            return Some(Level {
                next: inside.first,
                has_others: inside.has_others,
                place,
                behind: None,
                markers: Vec::new(),
            });
        };
        match tag {
            _ if !is_visible(style) => {}
            "image" => show(tree, (r, style), figure.bounds(), &place, canvas),
            _ => {
                paint(tree, r, style, &figure, &place, canvas);
                let markers = markers(tree, (r, style), &figure, &place, canvas);
                return (!markers.is_empty()).then_some(Level {
                    next: None,
                    has_others: false,
                    place,
                    behind: None,
                    markers,
                });
            }
        }
        None
    }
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
        let say = |name: &str| tree.attribute(of, name);
        let others = [-0.1, -0.1, 1.2, 1.2];
        let ([left, top], size) = {
            let port = place.around.port;
            let [corner, size] = server::area(&say, (is_by_size, bounds), port, others);
            (corner, size.map(|side| side.max(0.0)))
        };
        let area = Rect::new(left, top, left + size[0], top + size[1]);
        place.clip = canvas.clipped(place.within, None, Shape::Rect(area));
        if is_light || mode != Mode::SrcOver {
            place.within = canvas.grouped(place.within, mode, is_light);
        }
        if has_own_units {
            place.within = canvas.moved(place.within, onto(bounds));
            place.around.port = [1.0; 2];
        }
        let outer = place.masks.take();
        place.masks = Some(Arc::new(Used { of, outer }));
        Level {
            next: tree.children(of).next(),
            has_others: true,
            place,
            behind: None,
            markers: Vec::new(),
        }
    }
}

/// SVG 2 §8.10: the bounds of an element that is no shape.
fn bounds_of(
    tree: &Tree<'_>,
    r: Ref<Node>,
    style: &Arc<Style>,
    (place, faces): (&Place, &mut dyn Faces),
    canvas: &mut dyn Canvas,
) -> Option<Rect> {
    let outer = canvas.matrix(place.within);
    match place::bounds(tree, r, style, &place.around, (&outer, faces)) {
        Ok(bounds) => bounds,
        Err(gap) => {
            canvas.gap(gap);
            None
        }
    }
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
        around: Around {
            used: None,
            port: size,
        },
        masks: None,
        context: None,
        within: canvas.moved(within, Flat::shift(corner.map(f64::from))),
        clip,
    };
    let bounds = Rect::new(0.0, 0.0, size[0], size[1]);
    clip_of(tree, of, Some(bounds), &place, canvas)
}

/// Clips by the shapes of an element that a property names. None where nothing is left.
fn clip_of(
    tree: &Tree<'_>,
    of: Ref<Node>,
    bounds: Option<Rect>,
    place: &Place,
    canvas: &mut dyn Canvas,
) -> Option<Option<u32>> {
    let port = place.around.port;
    let all = clip::of(tree, of, (bounds, port), &mut |gap| canvas.gap(gap))?;
    Some(all.into_iter().fold(place.clip, |clip, (path, rule)| {
        canvas.clipped(place.within, clip, Shape::Path(path, rule))
    }))
}

/// §12.3 The image element, as SVGImagePainter::PaintForeground has it.
fn show(
    tree: &Tree<'_>,
    (r, style): (Ref<Node>, &Style),
    to: Rect,
    place: &Place,
    canvas: &mut dyn Canvas,
) {
    let Some(natural) = (tree.laid.natural)(r).filter(|_| !to.is_empty()) else {
        return;
    };
    let room = [to.right - to.left, to.bottom - to.top];
    let (image, size) = match natural.shows {
        Pictured::Image(image) => {
            let size = natural.concrete(room).unwrap_or(room);
            (Source::Named(image), size)
        }
        Pictured::Broken => {
            let size = crate::broken::SIZE.map(|side| side as f32);
            (Source::Own(crate::broken::sign()), size)
        }
        Pictured::Nothing | Pictured::Document => return,
    };
    if size.iter().any(|side| *side <= 0.0) {
        return;
    }
    let [to, from] = place::stretched(tree, r, to, size);
    let picture = Stretched {
        image,
        size,
        from,
        is_smooth: is_smooth(style),
        alpha: 255,
    };
    let paint = Paint::Image(Box::new(picture));
    canvas.put(place.within, place.clip, Shape::Rect(to), paint);
}

/// §13.7.4 Rendering markers: SVGShapePainter::PaintMarkers. What is in each of them, the first one last.
///
/// Residual. Not covered: markers that `paint-order` has before the area or the line. The next diff builds: the parts of a shape as steps of the
/// walk. Absence shows as: an arrow's head above the line that it was put below.
fn markers(
    tree: &Tree<'_>,
    (r, style): (Ref<Node>, &Style),
    figure: &Figure,
    place: &Place,
    canvas: &mut dyn Canvas,
) -> Vec<Level> {
    let of = ["marker-start", "marker-mid", "marker-end"].map(|name| {
        let of = clip::named(tree, r, style, name)?;
        let mut all = std::iter::successors(place.masks.as_deref(), |used| used.outer.as_deref());
        // One that has itself in it is none.
        let is_one = tree.tag(of).as_deref() == Some("marker") && !all.any(|used| used.of == of);
        is_one.then_some(of)
    });
    if of == [None; 3] {
        return Vec::new();
    }
    let all = vertices(tree, r, style, figure);
    let context = ["fill", "stroke"].map(|name| {
        ink(
            tree,
            (r, style),
            (name, 1.0),
            || figure.bounds(),
            place,
            canvas,
        )
    });
    let context = Some(Arc::new(context));
    let mut levels = Vec::new();
    for (at, vertex) in all.iter().copied().enumerate() {
        let which = match at {
            0 => 0,
            at if at + 1 == all.len() => 2,
            _ => 1,
        };
        let Some(marker) = of[which] else {
            continue;
        };
        let shape = (style, place.around.port);
        let Some(stands) = marker::Stands::of(tree, marker, vertex, which == 0, shape) else {
            continue;
        };
        let mut place = place.clone();
        place.within = canvas.moved(place.within, stands.map);
        if let Some(area) = stands.area {
            // As in Chrome 159 its edges cut whole pixels.
            place.clip = canvas.clipped(place.within, place.clip, Shape::Whole(area));
        }
        if stands.inner != Flat::IDENTITY {
            place.within = canvas.moved(place.within, stands.inner);
        }
        place.around = Around {
            used: None,
            port: stands.port,
        };
        let outer = place.masks.take();
        place.masks = Some(Arc::new(Used { of: marker, outer }));
        place.context = context.clone();
        levels.push(Level {
            next: tree.children(marker).next(),
            has_others: true,
            place,
            behind: None,
            markers: Vec::new(),
        });
    }
    levels.reverse();
    levels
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
    if has(style, "shape-rendering", "crispEdges") || has(style, "shape-rendering", "optimizeSpeed")
    {
        canvas.gap("`shape-rendering`");
    }
    let part = |name: &'static str, canvas: &mut dyn Canvas| {
        let share = share(style, name);
        let bounds = || figure.bounds();
        let Some(paint) = ink(tree, (r, style), (name, share), bounds, place, canvas) else {
            return;
        };
        if name == "fill" {
            let shape = figure.filled(rule(style, "fill-rule"));
            canvas.put(place.within, place.clip, shape, paint);
            return;
        }
        if has(style, "vector-effect", "non-scaling-stroke") {
            canvas.gap("`vector-effect`");
        }
        if let Some(pen) = pen(style, place.around.port) {
            let path = match figure {
                Figure::Rect(of) => &Path::rect(*of),
                Figure::Path(path) => path,
            };
            let shape = match dashes(tree, r, style, (path, place.around.port)) {
                Some((lengths, shift)) => {
                    let scale = pen_scale(&canvas.matrix(place.within));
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

/// §13.4.3 `fill-opacity` and §13.5.3 `stroke-opacity`.
fn share(style: &Style, name: &str) -> f32 {
    let share = style.named(match name {
        "stroke" => "stroke-opacity",
        _ => "fill-opacity",
    });
    share.number().map_or(1.0, |(share, _)| share as f32)
}

/// What the area or the line of an element is painted with that has these bounds, seen by this share, or none.
///
/// Residual. Not covered: a gradient or a pattern as the context of a marker, whose place is that of the shape. The next diff builds: the map between them.
/// Absence shows as: an arrow's head of one colour of the gradient that its line has.
fn ink(
    tree: &Tree<'_>,
    (r, style): (Ref<Node>, &Style),
    (name, share): (&'static str, f32),
    bounds: impl Fn() -> Rect,
    place: &Place,
    canvas: &mut dyn Canvas,
) -> Option<Paint> {
    let port = place.around.port;
    let is_line = name == "stroke";
    let words = ["context-fill", "context-stroke"];
    if let Some(at) = words.iter().position(|word| style.has(name, word)) {
        return Some(match place.context.as_ref()?[at].clone()? {
            Paint::Color(color) => Paint::Color(shared(color, share)),
            Paint::Gradient(gradient, _) => Paint::Gradient(gradient, share),
            Paint::Pattern(of) => Paint::Pattern(Box::new(Pattern {
                alpha: server::rounded(share),
                ..*of
            })),
            other => other,
        });
    }
    let value = style.named(name);
    if value.is(kw::NONE) {
        return None;
    }
    let served = match value.items() {
        [Item::Url(at), behind @ ..] => {
            let address = value.values().texts[*at as usize].to_string();
            let of = tree.named(r, &address);
            let seen = (share, &place.masks);
            let paint = of.map(|of| server::paint(tree, of, bounds(), port, seen, canvas));
            match paint {
                Some(server::Served::Paint(paint)) => Some(paint),
                Some(server::Served::Nothing) => return None,
                // §13.3: what stands behind the address is for one that is not there.
                None | Some(server::Served::Unknown) => {
                    let own = color(style, "color");
                    {
                        let color = color_of(behind, value.values(), own)?;
                        Some(Paint::Color(shared(color, share)))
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
        return None;
    };
    Some(paint)
}

/// §11 Text: the letters of a `text` element, each run of them in the colours of the element that it is in.
///
/// Residual. Not covered: `text-decoration`, and the shadow of a text. The next diff builds: the lines of `decoration` along each run.
/// Absence shows as: a link in a drawing that is not underlined.
fn write(
    tree: &Tree<'_>,
    (r, style): (Ref<Node>, &Arc<Style>),
    place: &Place,
    canvas: &mut dyn Canvas,
    (faces, pictures): Letters<'_>,
) {
    let (port, onto) = (place.around.port, canvas.matrix(place.within));
    let laid = Laid::of(tree, r, style, &place.around, (scale(&onto), &mut *faces));
    let bounds = laid.bounds().unwrap_or_default();
    let outer = canvas.outer(place.within);
    for run in &laid.runs {
        let part = &laid.texts.parts[run.part];
        let style = &part.style;
        if !is_visible(style) {
            continue;
        }
        let glyphs = faces.glyphs(&part.text, &laid.texts.units, run.units.clone());
        let size = part.text.font.size.get();
        let own = Set::new(size, &run.map());
        let shown = Set::new(size, &onto.after(&run.map()));
        let order = match is_line_first(style) {
            true => ["stroke", "fill"],
            false => ["fill", "stroke"],
        };
        for name in order {
            let of = (part.of, &**style);
            let seen = (name, share(style, name));
            let Some(paint) = ink(tree, of, seen, || bounds, place, canvas) else {
                continue;
            };
            let pen = pen(style, port).filter(|_| name == "stroke");
            if name == "stroke" && pen.is_none() {
                continue;
            }
            for glyph in &glyphs {
                let color = match paint {
                    Paint::Color(color) if pen.is_none() => Some(color),
                    _ => None,
                };
                let Some(color) = color else {
                    let outline = own.lined(&glyph.face, glyph.glyph, glyph.at, |path| path);
                    let Some(path) = outline else {
                        continue;
                    };
                    let shape = match pen {
                        Some(pen) => Shape::Line(path, pen),
                        None => Shape::Path(path, Rule::NonZero),
                    };
                    canvas.put(place.within, place.clip, shape, paint.clone());
                    continue;
                };
                match shown.glyph(&glyph.face, glyph.glyph, glyph.at) {
                    None => {}
                    Some(Glyph::Outline(path)) => {
                        let paint = match shown.is_masked {
                            true => Paint::Text(color),
                            false => Paint::Color(color),
                        };
                        canvas.put(outer, place.clip, Shape::Path(path, Rule::NonZero), paint);
                    }
                    Some(Glyph::Picture(picture, map)) => {
                        if let Some((to, picture)) =
                            glyphs::picture(&picture, &map, pictures, color[3])
                        {
                            let picture = Paint::Image(Box::new(picture));
                            canvas.put(outer, place.clip, Shape::Whole(to), picture);
                        }
                    }
                }
            }
        }
    }
}

fn shared([r, g, b, a]: [u8; 4], share: f32) -> [u8; 4] {
    [r, g, b, (f32::from(a) * share + 0.5) as u8]
}
