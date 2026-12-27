//! What an `svg` in a page shows: SVG 2 §3 Rendering Model, the elements in it painted in the order of the document, as Blink's
//! SVGRootPainter and SVGShapePainter have them.
//!
//! Residual. Not covered: masks that are images. The next diff builds: one as a layer of `background`. Absence shows as: its name among the gaps, and an icon that is not there.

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
use raster::stroke::Pen;
use renderer_canvas::text::{Glyph, Set, thick};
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
    context: Option<Arc<Context>>,
    within: Within,
    clip: Option<u32>,
}

/// §13.2 "context element": the shape whose marker it is, or the nearest `use` around, with whose paint `context-fill` and `context-stroke` paint.
struct Context {
    r: Ref<Node>,
    style: Arc<Style>,
    /// Those of a shape.
    bounds: Option<Rect>,
    place: Place,
}

impl Context {
    fn of(r: Ref<Node>, style: &Arc<Style>, bounds: Option<Rect>, place: &Place) -> Arc<Context> {
        let of = ["fill", "stroke"].map(|name| style.named(name));
        let goes_on = CONTEXTS.iter().any(|word| of.iter().any(|of| is(of, word)));
        let mut place = place.clone();
        // One further out is asked for only by such a word here.
        place.context = place.context.filter(|_| goes_on);
        Arc::new(Context {
            r,
            style: style.clone(),
            bounds,
            place,
        })
    }
}

const CONTEXTS: [&str; 2] = ["context-fill", "context-stroke"];

/// What letters are drawn from.
pub type Letters<'a> = (&'a mut FaceTable, Pictures<'a>);

/// Goes through the elements in an `svg`, one with each step.
pub struct Walk {
    open: Vec<Level>,
    /// The box of the `svg`; none for what a mask shows.
    of: Option<Unit>,
    /// Whether it is a part of the page: see `parts`.
    pub is_part: bool,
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
    /// What of the shape is painted behind them.
    rest: Option<Box<Rest>>,
}

/// The parts of a shape that are still to be painted.
struct Rest {
    r: Ref<Node>,
    style: Arc<Style>,
    figure: Figure,
    parts: Vec<&'static str>,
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

/// §13.9 The paint-order property: what is painted first, second and last. Those that it does not name come behind the others.
fn order(style: &Style) -> [&'static str; 3] {
    let order = style.named("paint-order");
    let names = &renderer_css::grammar::Grammar::get().keywords;
    let said = |name: &&str| {
        let is_one =
            |item: &Item| matches!(item, Item::Keyword(word) if names.name(*word) == *name);
        order.items().iter().position(is_one).unwrap_or(usize::MAX)
    };
    let mut all = ["fill", "stroke", "markers"];
    all.sort_by_key(said);
    all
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
            rest: None,
        }];
        let of = Some(of);
        Some(Walk {
            open,
            of,
            is_part: true,
        })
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
        Some(Walk {
            open,
            of: None,
            is_part: false,
        })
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
                rest: None,
            }));
            return !self.open.is_empty();
        };
        let Some(r) = level.next else {
            if let Some(marker) = level.markers.pop() {
                self.open.push(marker);
                return true;
            }
            if let Some(rest) = level.rest.take() {
                let Rest {
                    r,
                    style,
                    figure,
                    parts,
                } = *rest;
                let place = level.place.clone();
                paint(
                    tree,
                    (r, &style),
                    (&figure, &parts),
                    &place,
                    canvas,
                    letters.0,
                );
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
            "image" => {
                let own = place::boxed(tree, r, style, port);
                (!own.is_empty()).then_some(Figure::Rect(own))
            }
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
            corner: [0.0; 2],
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
            _ => self.content((tree, faces), (r, tag), style, figure, place, canvas),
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
        (tree, faces): (&Tree<'_>, &mut dyn Faces),
        (r, tag): (Ref<Node>, &str),
        style: &Arc<Style>,
        figure: Option<Figure>,
        mut place: Place,
        canvas: &mut dyn Canvas,
    ) -> Option<Level> {
        let Some(figure) = figure else {
            let inside = match inside(tree, (r, tag), style, place.around.clone()) {
                Ok(inside) => inside?,
                Err(gap) => {
                    canvas.gap(gap);
                    return None;
                }
            };
            if tag == "use" {
                place.context = Some(Context::of(r, style, None, &place));
            }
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
                rest: None,
            });
        };
        match tag {
            _ if !is_visible(style) => {}
            "image" => show(tree, (r, style), figure.bounds(), &place, canvas),
            _ => {
                let all = order(style);
                let markers = markers(tree, (r, style), &figure, &place, canvas);
                let at = all.iter().position(|name| *name == "markers");
                let (first, last) = match at.filter(|_| !markers.is_empty()) {
                    Some(at) => (&all[..at], &all[at + 1..]),
                    None => (&all[..], &all[..0]),
                };
                paint(tree, (r, style), (&figure, first), &place, canvas, faces);
                let rest = (!last.is_empty()).then(|| {
                    Box::new(Rest {
                        r,
                        style: style.clone(),
                        parts: last.to_vec(),
                        figure,
                    })
                });
                return (!markers.is_empty()).then_some(Level {
                    next: None,
                    has_others: false,
                    place,
                    behind: None,
                    markers,
                    rest,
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
            rest: None,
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
fn markers(
    tree: &Tree<'_>,
    (r, style): (Ref<Node>, &Arc<Style>),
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
    let context = Some(Context::of(r, style, Some(figure.bounds()), place));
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
        let shape = (&**style, place.around.port);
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
            rest: None,
        });
    }
    levels.reverse();
    levels
}

/// §13 Painting: of the area and the lines of a shape those of these names.
fn paint(
    tree: &Tree<'_>,
    (r, style): (Ref<Node>, &Arc<Style>),
    (figure, parts): (&Figure, &[&'static str]),
    place: &Place,
    canvas: &mut dyn Canvas,
    faces: &mut dyn Faces,
) {
    let is_sharp = ["crispedges", "optimizespeed"]
        .iter()
        .any(|word| has(style, "shape-rendering", word));
    let own = || match figure {
        Figure::Rect(of) => Path::rect(*of),
        Figure::Path(path) => path.clone(),
    };
    let mut part = |name: &'static str, canvas: &mut dyn Canvas| {
        let share = share(style, name);
        let of = (r, style, Some(figure.bounds()));
        let Some(paint) = ink(tree, of, (name, share), place, canvas, faces) else {
            return;
        };
        if name == "fill" {
            let rule = rule(style, "fill-rule");
            let shape = match is_sharp {
                true => Shape::Sharp(own(), rule),
                false => figure.filled(rule),
            };
            canvas.put(place.within, place.clip, shape, paint);
            return;
        }
        let Some(pen) = pen(style, place.around.port) else {
            return;
        };
        let onto = canvas.matrix(place.within);
        // §13.10 Vector effects: the line is one of the space around the outermost `svg`.
        let is_apart = has(style, "vector-effect", "non-scaling-stroke");
        let (within, scale, paint) = match is_apart {
            true => (canvas.outer(place.within), 1.0, moved(paint, &onto)),
            false => (place.within, pen_scale(&onto), paint),
        };
        let path = if is_apart { own().mapped(&onto) } else { own() };
        let dashes = dashes(tree, r, style, (&path, place.around.port));
        let shape = match dashes {
            Some((lengths, shift)) => Shape::Line(path.dashed(&lengths, shift, scale), pen),
            None if is_apart => Shape::Line(path, pen),
            None => figure.lined(pen),
        };
        let shape = match shape {
            Shape::Line(path, pen) if is_sharp => {
                Shape::Sharp(path.stroked(&pen, scale), Rule::NonZero)
            }
            Shape::Frame(of, pen) if is_sharp => {
                Shape::Sharp(Path::rect(of).stroked(&pen, scale), Rule::NonZero)
            }
            shape => shape,
        };
        canvas.put(within, place.clip, shape, paint);
    };
    for name in parts.iter().filter(|name| **name != "markers") {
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
fn ink(
    tree: &Tree<'_>,
    (r, style, bounds): (Ref<Node>, &Arc<Style>, Option<Rect>),
    (name, share): (&'static str, f32),
    place: &Place,
    canvas: &mut dyn Canvas,
    faces: &mut dyn Faces,
) -> Option<Paint> {
    let (mut r, mut style, mut bounds, mut name) = (r, style, bounds, name);
    let mut own = place;
    while let Some(at) = CONTEXTS.iter().position(|word| style.has(name, word)) {
        let of = own.context.as_ref()?;
        (r, style, bounds, own) = (of.r, &of.style, of.bounds, &of.place);
        name = ["fill", "stroke"][at];
    }
    let port = own.around.port;
    let is_line = name == "stroke";
    let value = style.named(name);
    if value.is(kw::NONE) {
        return None;
    }
    let served = match value.items() {
        [Item::Url(at), behind @ ..] => {
            let address = value.values().texts[*at as usize].to_string();
            let of = tree.named(r, &address);
            let seen = (share, &place.masks);
            let paint = of.map(|of| {
                let mut around = |canvas| bounds_of(tree, r, style, (own, faces), canvas);
                let bounds = bounds.or_else(|| around(&mut *canvas)).unwrap_or_default();
                server::paint(tree, of, bounds, port, seen, canvas)
            });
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
    if std::ptr::eq(own, place) {
        return Some(paint);
    }
    // Its place is that of the other element.
    let inner = canvas.matrix(place.within).inverse()?;
    Some(moved(paint, &inner.after(&canvas.matrix(own.within))))
}

/// A paint of one space in another, to which the map leads.
fn moved(paint: Paint, map: &Matrix) -> Paint {
    match paint {
        Paint::Gradient(mut of, share) => {
            of.matrix = map.after(&of.matrix);
            Paint::Gradient(of, share)
        }
        Paint::Pattern(mut of) => {
            of.matrix = map.after(&of.matrix);
            Paint::Pattern(of)
        }
        other => other,
    }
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
        for name in order(style).into_iter().filter(|name| *name != "markers") {
            let of = (part.of, style, Some(bounds));
            let seen = (name, share(style, name));
            let Some(paint) = ink(tree, of, seen, place, canvas, faces) else {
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
                    let more = own.more(&glyph.face);
                    let outline = own.lined(&glyph.face, glyph.glyph, glyph.at, |path| {
                        match pen.is_none() && more > 0.0 {
                            true => thick(&path, more),
                            false => path,
                        }
                    });
                    let pen = pen.map(|pen| Pen {
                        width: pen.width + more,
                        ..pen
                    });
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
