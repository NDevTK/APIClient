//! SVG 2 §4.6.3 Interface SVGGraphicsElement, §4.6.4 Interface SVGGeometryElement and §11.11 DOM interfaces of text: where the elements of a
//! drawing are and how large. The case `svg-geometry` of renderer/page/tests has what Chrome 159 says.
//!
//! Residual. Not covered: the options of getBBox(), which Chrome 159 passes over as well, and selectSubString(). The next diff builds: the
//! selection of a text. Absence shows as: a member that does nothing.

use crate::Home;
use crate::boxes::{View, content_size};
use crate::exception;
use crate::given::Given;
use crate::member::{Built, steps};
use crate::svg::fresh;
use crate::view::{asked, asked_with};
use raster::matrix::Matrix;
use raster::path::{Path, Point, Rect, Rule};
use renderer_css::transform::Flat;
use renderer_dom::node::is_outer_svg;
use renderer_dom::{Kind, Node, QName, Tree as _, attributes};
use renderer_heap::{Ref, Value};
use renderer_js::machine::{Early, Next, Step};
use renderer_js::need;
use renderer_js::store::Name;
use renderer_js::text;
use renderer_layout::lines::Faces;
use renderer_layout::style::{LEFT, TOP};
use renderer_layout::unit::LayoutUnit;
use renderer_svg::figure::Figure;
use renderer_svg::place::{Stands, bounds, scale};
use renderer_svg::stroke::{dashes, pen, rule};
use renderer_svg::text::{Laid, Letter};
use renderer_svg::tree::Tree;
use renderer_svg::view::flat;
use std::ops::Range;

/// The outermost `svg` around an element, or itself.
fn root(tree: &Tree<'_>, r: Ref<Node>) -> Option<Ref<Node>> {
    let mem = tree.laid.mem;
    let is_one = |r: &Ref<Node>| {
        let is_svg = mem.get(*r).is_a(Kind::Element) && mem.get(*r).name() == QName::svg(Name::SVG);
        is_svg && is_outer_svg(mem, *r)
    };
    tree.above(r).find(is_one)
}

/// Where an element of a drawing stands, with the box of the drawing; none where it is in none.
fn stands(view: &View<'_>, r: Ref<Node>) -> Option<Stands> {
    let tree = Tree { laid: view.laid() };
    let own = view.own(root(&tree, r)?);
    let inner = own.map_or([0.0; 2], |own| content_size(&own).map(LayoutUnit::float));
    Stands::of(&tree, r, inner)
}

/// The bounds of an element in its own coordinates, none where it draws nothing.
fn bounds_of(view: &View<'_>, r: Ref<Node>, faces: &mut dyn Faces) -> Option<Rect> {
    let tree = Tree { laid: view.laid() };
    let stands = stands(view, r)?;
    if let Some((laid, units)) = written(view, r, faces) {
        return laid.bounds_in(units);
    }
    let of = (&stands.matrix, faces);
    bounds(&tree, r, &stands.style, &stands.around, of).ok()?
}

/// The map from an element's coordinates to the window, in the pixels of its document: the box of the drawing, and the element in it.
fn onto_window(view: &View<'_>, r: Ref<Node>) -> Option<Flat> {
    let tree = Tree { laid: view.laid() };
    let (root, stands) = (root(&tree, r)?, stands(view, r)?);
    let own = view.own(root)?;
    let corner = [LEFT, TOP].map(|side| own.style.border[side] + own.fragment.padding[side]);
    let map = view.laid().map(root, view.window().at)?;
    let map = map.after(&Flat::shift(corner.map(LayoutUnit::pixels)));
    let map = map.after(&flat(&stands.matrix));
    let less = |[x, y, by]: [f64; 3]| [x / view.zoom(), y / view.zoom(), by];
    Some(Flat(map.0.map(less)))
}

/// cssom-view-1 §6 getClientRects() of an element in a drawing: the rectangle around its bounds in the window, none for one that is not shown.
pub fn client_rect(view: &View<'_>, r: Ref<Node>, faces: &mut dyn Faces) -> Option<[f64; 4]> {
    let tree = Tree { laid: view.laid() };
    let is_shown = |r: Ref<Node>| tree.is_seen(r, false) && !view.style(r).hides();
    let root = root(&tree, r)?;
    if !tree.above(r).take_while(|at| *at != root).all(is_shown) {
        return None;
    }
    let own = bounds_of(view, r, faces).unwrap_or_default();
    let map = onto_window(view, r)?;
    let [left, top, right, bottom] = [own.left, own.top, own.right, own.bottom].map(f64::from);
    let corners =
        [[left, top], [right, top], [left, bottom], [right, bottom]].map(|p| map.point(p));
    let ends = |axis: usize| {
        let all = corners.iter().map(|p| p[axis]);
        (
            all.clone().fold(f64::MAX, f64::min),
            all.fold(f64::MIN, f64::max),
        )
    };
    let ((left, right), (top, bottom)) = (ends(0), ends(1));
    Some([left, top, right - left, bottom - top])
}

/// Points of the window that lie on the line of a shape, which may be all that is seen of it.
pub fn along(view: &View<'_>, r: Ref<Node>) -> Vec<[f64; 2]> {
    const PARTS: [f32; 5] = [1.0 / 2.0, 1.0 / 8.0, 7.0 / 8.0, 3.0 / 8.0, 5.0 / 8.0];
    let tree = Tree { laid: view.laid() };
    let found = stands(view, r).and_then(|of| {
        let path = Figure::of(&tree, r, &of.style, of.around.port)?.path();
        Some((path, onto_window(view, r)?))
    });
    let Some((path, map)) = found else {
        return Vec::new();
    };
    let whole = path.length(1.0);
    let at = |part: &f32| path.point_at(whole * part, 1.0);
    let all = PARTS.iter().filter_map(at);
    all.map(|at| map.point([at.x, at.y].map(f64::from)))
        .collect()
}

/// A text with its letters laid out, and those of its units that are in the element; none for an element that is no part of a text.
fn written(view: &View<'_>, r: Ref<Node>, faces: &mut dyn Faces) -> Option<(Laid, Range<usize>)> {
    let tree = Tree { laid: view.laid() };
    let is_part =
        |tag: Option<String>| tag.is_some_and(|tag| matches!(&tag[..], "tspan" | "textPath" | "a"));
    let text = tree.above(r).find(|r| !is_part(tree.tag(*r)))?;
    if tree.tag(text).as_deref() != Some("text") {
        return None;
    }
    let of = stands(view, text)?;
    let faces = (scale(&of.matrix), faces);
    let laid = Laid::of(&tree, text, &of.style, &of.around, faces);
    let units = laid.units_of(r);
    Some((laid, units))
}

fn rect(s: &mut Step<'_, '_>, of: Rect) -> Next {
    let of = [of.left, of.top, of.right - of.left, of.bottom - of.top];
    Next::Return(fresh(s, Home::SVGRect, &of.map(f64::from)))
}

fn point(s: &mut Step<'_, '_>, at: Point) -> Next {
    Next::Return(fresh(s, Home::SVGPoint, &[at.x, at.y].map(f64::from)))
}

pub const GRAPHICS: &[Built] = &[
    steps("getBBox", 0, |s| {
        let r = s.this_node();
        let found = need!(asked_with(s, r, |view, faces| bounds_of(view, r, faces)));
        rect(s, found.flatten().unwrap_or_default())
    }),
    steps("getCTM", 0, |s| {
        let r = s.this_node();
        let found = need!(asked(s, r, |view| stands(view, r).map(|of| of.own)));
        let of = found.flatten().unwrap_or(Matrix::IDENTITY);
        let of = [of.a, of.b, of.c, of.d, of.e, of.f].map(f64::from);
        Next::Return(fresh(s, Home::SVGMatrix, &of))
    }),
    steps("getScreenCTM", 0, |s| {
        let r = s.this_node();
        let found = need!(asked(s, r, |view| onto_window(view, r)));
        let Flat([x, y, shift]) = found.flatten().unwrap_or(Flat::IDENTITY);
        let of = [x[0], x[1], y[0], y[1], shift[0], shift[1]];
        Next::Return(fresh(s, Home::SVGMatrix, &of))
    }),
];

/// What an element draws, and whether a document shows it: none for one that is a shape only by its style and has none.
fn path(s: &mut Step<'_, '_>) -> Early<Option<Path>> {
    let r = s.this_node();
    let found = asked(s, r, |view| {
        let tree = Tree { laid: view.laid() };
        let of = stands(view, r)?;
        let figure = Figure::of(&tree, r, &of.style, of.around.port);
        Some(figure.map_or(Path::new(), |figure| figure.path()))
    })?;
    if let Some(path) = found.flatten() {
        return Ok(Some(path));
    }
    let store = s.interpreter.store;
    let tag = store.text(s.mem.get(r).name().local()).to_string();
    let said = |name: &str| {
        let value = attributes::get(s.mem, r, QName::plain(store.name(name)))?;
        Some(text::whole(store, s.mem, value).to_string())
    };
    Ok(Figure::of_attributes(&tag, &said))
}

/// Whether the point that is given lies in what `area` makes of the path of `this`.
fn holds(
    s: &mut Step<'_, '_>,
    area: impl FnOnce(&Tree<'_>, &Stands, Ref<Node>, Path) -> Option<(Path, Rule)>,
) -> Next {
    let r = s.this_node();
    let [x, y] = [1, 2].map(|field| s.given_field(0, field).as_number().unwrap_or(0.0) as f32);
    let found = need!(asked(s, r, |view| {
        let tree = Tree { laid: view.laid() };
        let of = stands(view, r)?;
        let path = Figure::of(&tree, r, &of.style, of.around.port)?.path();
        let (path, rule) = area(&tree, &of, r, path)?;
        Some(path.holds(Point::new(x, y), rule))
    }));
    s.return_boolean(found.flatten().unwrap_or(false))
}

/// How far a curve is taken apart for its length. Chrome 159 adds up small lines of a `path`, and what Skia says of the other shapes.
fn fine(s: &Step<'_, '_>) -> f32 {
    const SMALL: f32 = 1000.0;
    let is_path = s.mem.get(s.this_node()).name() == QName::svg(s.interpreter.store.name("path"));
    if is_path { SMALL } else { 1.0 }
}

pub const GEOMETRY: &[Built] = &[
    steps("getTotalLength", 0, |s| match need!(path(s)) {
        Some(path) => Next::Return(Value::number(path.length(fine(s)).into())),
        None => exception::next(
            s,
            "InvalidStateError",
            "This element is non-rendered element.",
        ),
    }),
    steps("getPointAtLength", 0, |s| {
        let distance = s.given(0).as_number().expect("a number") as f32;
        let Some(path) = need!(path(s)) else {
            let why = "The element is in an inactive document.";
            return exception::next(s, "InvalidStateError", why);
        };
        match path.point_at(distance, fine(s)) {
            Some(at) => point(s, at),
            None => exception::next(s, "InvalidStateError", "The element's path is empty."),
        }
    }),
    steps("isPointInFill", 0, |s| {
        holds(s, |_, of, _, path| {
            Some((path, rule(&of.style, "fill-rule")))
        })
    }),
    steps("isPointInStroke", 0, |s| {
        holds(s, |tree, of, r, path| {
            let port = of.around.port;
            let pen = pen(&of.style, port)?;
            let path = match dashes(tree, r, &of.style, (&path, port)) {
                Some((lengths, shift)) => path.dashed(&lengths, shift, 1.0),
                None => path,
            };
            Some((path.stroked(&pen, 1.0), Rule::NonZero))
        })
    }),
];

/// Asks the letters of `this`.
fn letters<R>(
    s: &mut Step<'_, '_>,
    ask: impl FnOnce(&Laid, Range<usize>) -> R,
) -> Early<Option<R>> {
    let r = s.this_node();
    let found = asked_with(s, r, |view, faces| {
        written(view, r, faces).map(|(laid, units)| ask(&laid, units))
    });
    Ok(found?.flatten())
}

/// The one whose number is given.
fn letter(s: &mut Step<'_, '_>, tell: impl FnOnce(&mut Step<'_, '_>, Letter) -> Next) -> Next {
    let at = s.given(0).as_number().expect("a number") as usize;
    let found = need!(letters(s, |laid, units| {
        let count = units.len();
        let letter = (at < count).then(|| laid.letter(units.start + at));
        (count, letter)
    }));
    match found.unwrap_or((0, None)) {
        (_, Some(letter)) => tell(s, letter),
        (count, None) => {
            let why = format!(
                "The charnum provided ({at}) is greater than or equal to the maximum bound ({count})."
            );
            exception::next(s, "IndexSizeError", &why)
        }
    }
}

pub const TEXT: &[Built] = &[
    steps("getNumberOfChars", 0, |s| {
        let count = need!(letters(s, |_, units| units.len()));
        Next::Return(Value::int(count.unwrap_or(0) as i32))
    }),
    steps("getComputedTextLength", 0, |s| {
        let length = need!(letters(s, |laid, units| laid.length(units)));
        Next::Return(Value::number(length.unwrap_or(0.0).into()))
    }),
    steps("getSubStringLength", 0, |s| {
        let [at, count] = [0, 1].map(|i| s.given(i).as_number().expect("a number") as usize);
        let found = need!(letters(s, |laid, units| {
            let all = units.len();
            let end = at.saturating_add(count).min(all);
            let own = (at <= all).then(|| laid.length(units.start + at..units.start + end));
            (all, own)
        }));
        match found.unwrap_or((0, None)) {
            (_, Some(length)) => Next::Return(Value::number(length.into())),
            (all, None) => {
                let why = format!(
                    "The charnum provided ({at}) is greater than the maximum bound ({all})."
                );
                exception::next(s, "IndexSizeError", &why)
            }
        }
    }),
    steps("getStartPositionOfChar", 0, |s| {
        letter(s, |s, of| {
            let from = if of.is_rtl { of.width } else { 0.0 };
            point(s, of.along(from))
        })
    }),
    steps("getEndPositionOfChar", 0, |s| {
        letter(s, |s, of| {
            let to = if of.is_rtl { 0.0 } else { of.width };
            point(s, of.along(to))
        })
    }),
    steps("getExtentOfChar", 0, |s| {
        letter(s, |s, of| rect(s, of.bounds()))
    }),
    steps("getRotationOfChar", 0, |s| {
        letter(s, |_, of| Next::Return(Value::number(of.angle.into())))
    }),
    steps("getCharNumAtPosition", 0, |s| {
        let [x, y] = [1, 2].map(|field| s.given_field(0, field).as_number().unwrap_or(0.0) as f32);
        let found = need!(letters(s, |laid, units| {
            let has = |at: &usize| {
                let of = laid.letter(*at).bounds();
                (of.left..=of.right).contains(&x) && (of.top..=of.bottom).contains(&y)
            };
            units.clone().find(has).map(|at| at - units.start)
        }));
        let at = found.flatten().map_or(-1, |at| at as i32);
        Next::Return(Value::int(at))
    }),
];
