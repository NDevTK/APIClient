//! SVG 2 §15.6 The pointer-events property: which elements of a drawing a point lies in. The rules are those of Blink's PointerEventsHitRules, and
//! the case `svg-pointer` of renderer/page/tests has what Chrome 159 says.
//!
//! One walk lists them all with where they are, which serves for every point as long as the document stays as it is.
//!
//! Residual. Not covered: `vector-effect`. The next diff builds: the line of such a one in the coordinates of the screen. Absence shows as: a map
//! whose borders are hit beside where they are seen.

use crate::clip;
use crate::figure::{Figure, shape_of};
use crate::place::{
    Around, bounds, boxed, corner, inside, is_container, outermost, own_map, scale,
};
use crate::stroke::{dashes, pen, rule};
use crate::text::Laid;
use crate::tree::Tree;
use crate::view::matrix;
use raster::list::Shape;
use raster::matrix::Matrix;
use raster::path::{Path, Point as Spot, Rect, Rule};
use raster::stroke::Pen;
use renderer_css::keywords::kw;
use renderer_css::style::Style;
use renderer_css::transform::Flat;
use renderer_css::value::Item;
use renderer_dom::Node;
use renderer_heap::Ref;
use renderer_layout::fragment::Point;
use renderer_layout::lines::Faces;
use renderer_layout::shape::{self, Cut, Edges};
use renderer_layout::stacking::{is, is_visible};
use renderer_layout::style::word;
use std::sync::{Arc, OnceLock};

/// What a style leaves of its element to a pointer.
#[derive(Clone, Copy, Default)]
struct Takes {
    area: bool,
    line: bool,
    bounds: bool,
}

impl Takes {
    /// Whether anything of the element may take one as its style is.
    fn may(style: &Style) -> bool {
        const UNSEEN: [&str; 5] = ["painted", "fill", "stroke", "all", "bounding-box"];
        let word = word(style, "pointer-events");
        word != "none" && (UNSEEN.contains(&word) || is_visible(style))
    }

    /// `is_shape`: of a text the area and the line are one.
    fn of(tree: &Tree<'_>, r: Ref<Node>, style: &Style, is_shape: bool) -> Takes {
        if !Takes::may(style) {
            return Takes::default();
        }
        let word = word(style, "pointer-events");
        let is_painted = matches!(word, "auto" | "visiblepainted" | "painted");
        let area = !matches!(word, "visiblestroke" | "stroke" | "bounding-box");
        let line = !matches!(word, "visiblefill" | "fill" | "bounding-box");
        let has = |name| !is_painted || has_paint(tree, r, style, name);
        let (area, line) = match is_shape {
            true => (area && has("fill"), line && has("stroke")),
            false => {
                let is_there = (area || line) && (has("fill") || has("stroke"));
                (is_there, is_there)
            }
        };
        Takes {
            area,
            line,
            bounds: word == "bounding-box",
        }
    }
}

/// HasPaintServer: whether an area or a line is painted with something, be it transparent.
fn has_paint(tree: &Tree<'_>, r: Ref<Node>, style: &Style, name: &str) -> bool {
    const SERVERS: [&str; 3] = ["linearGradient", "radialGradient", "pattern"];
    match style.named(name).items() {
        [Item::Keyword(kw::NONE)] => false,
        [Item::Url(_), behind @ ..] => {
            let of = clip::named(tree, r, style, name).and_then(|of| tree.tag(of));
            of.is_some_and(|tag| SERVERS.contains(&&tag[..]))
                || !matches!(behind, [] | [Item::Keyword(kw::NONE)])
        }
        _ => true,
    }
}

struct Line {
    pen: Pen,
    dashes: Option<(Vec<f32>, f32)>,
    /// How large it is on the screen.
    scale: f32,
    /// What it covers, found once a point is near.
    made: OnceLock<Path>,
}

enum What {
    /// A shape with the rule for its area, where that takes a pointer, and its line where that does.
    Figure(Path, Option<Rule>, Option<Box<Line>>),
    /// A rectangle that takes it, and whether it is one of letters.
    Cell(Rect, bool),
    /// A `foreignObject`, whose box says what is there, with the corner of that.
    Foreign(Point),
}

struct Drawn {
    /// The element that is hit: the `use` for what that stands for, as a script sees no more of it.
    of: Ref<Node>,
    /// From the content box of the drawing to its coordinates. None for one that has no area.
    into: Option<Matrix>,
    what: What,
    clip: Option<u32>,
}

/// What clips leave, within that of another one.
struct Clip {
    into: Option<Matrix>,
    all: Vec<(Path, Rule)>,
    around: Option<u32>,
}

/// The elements of an `svg` that take a pointer, in the order in which they are painted.
#[derive(Default)]
pub struct Drawing {
    all: Vec<Drawn>,
    clips: Vec<Clip>,
    /// What the walk cost.
    pub work: u64,
}

/// An element that a point lies in.
pub struct Hit {
    pub of: Ref<Node>,
    pub on: On,
}

pub enum On {
    Figure,
    Letters,
    /// The box of a `foreignObject` whose corner is there, and the point in the space of that.
    Foreign(Point, [f64; 2]),
}

/// An element that is to be looked at, with what is around it.
struct Open {
    r: Ref<Node>,
    is_named: bool,
    around: Around,
    map: Matrix,
    clip: Option<u32>,
    /// The `use` that it is in.
    target: Option<Ref<Node>>,
}

impl Drawing {
    /// Of an outermost `svg` whose content box is so large.
    pub fn new(
        tree: &Tree<'_>,
        root: Ref<Node>,
        inner: [f32; 2],
        faces: &mut dyn Faces,
    ) -> Drawing {
        let mut drawing = Drawing::default();
        let style = tree.style(root);
        let Some(first) = outermost(tree, root, &style, inner) else {
            return drawing;
        };
        let (map, around) = (first.zoom.after(&first.map), first.around);
        let mut clip = None;
        if !style.has("overflow-x", "visible") {
            let port = Path::rect(Rect::new(0.0, 0.0, inner[0], inner[1]));
            clip = drawing.clipped(&Matrix::IDENTITY, vec![(port, Rule::NonZero)], None);
        }
        let mut open: Vec<Open> = Vec::new();
        let put = |open: &mut Vec<Open>, all: Vec<Ref<Node>>, of: &dyn Fn(Ref<Node>) -> Open| {
            open.extend(all.into_iter().rev().map(of));
        };
        put(&mut open, tree.children(root).collect(), &|r| Open {
            r,
            is_named: false,
            around: around.clone(),
            map,
            clip,
            target: None,
        });
        while let Some(at) = open.pop() {
            drawing.work += 1;
            let Some(tag) = tree.tag(at.r).filter(|_| tree.is_seen(at.r, at.is_named)) else {
                continue;
            };
            let style = at.around.style(tree, at.r);
            if style.hides() {
                continue;
            }
            let Some((map, clip)) = drawing.place(tree, &at, &style, faces) else {
                continue;
            };
            if !is_container(&tag) {
                drawing.leaf(tree, (&at, &tag, &style), (map, clip), faces);
                continue;
            }
            let of = at.target.unwrap_or(at.r);
            if Takes::of(tree, at.r, &style, false).bounds
                && let Ok(Some(bounds)) =
                    bounds(tree, at.r, &style, &at.around, (&map, &mut *faces))
            {
                drawing.put(of, &map, What::Cell(bounds, false), clip);
            }
            let Ok(Some(inside)) = inside(tree, (at.r, &tag), &style, at.around) else {
                continue;
            };
            let shifted = map.after(&matrix(&Flat::shift(inside.shift)));
            let clip = match inside.area {
                Some(area) => {
                    drawing.clipped(&shifted, vec![(Path::rect(area), Rule::NonZero)], clip)
                }
                None => clip,
            };
            let map = shifted.after(&matrix(&inside.map));
            let next = |r: &Ref<Node>| tree.next(*r).filter(|_| inside.has_others);
            let all = std::iter::successors(inside.first, next).collect();
            put(&mut open, all, &|r| Open {
                r,
                is_named: !inside.has_others,
                around: inside.around.clone(),
                map,
                clip,
                target: at.target.or((tag == "use").then_some(at.r)),
            });
        }
        drawing
    }

    fn put(&mut self, of: Ref<Node>, map: &Matrix, what: What, clip: Option<u32>) {
        let into = map.inverse();
        self.all.push(Drawn {
            of,
            into,
            what,
            clip,
        });
    }

    fn clipped(
        &mut self,
        map: &Matrix,
        all: Vec<(Path, Rule)>,
        around: Option<u32>,
    ) -> Option<u32> {
        self.clips.push(Clip {
            into: map.inverse(),
            all,
            around,
        });
        Some(self.clips.len() as u32 - 1)
    }

    /// The map to an element's coordinates, and the clip with its own. None where that leaves nothing.
    fn place(
        &mut self,
        tree: &Tree<'_>,
        at: &Open,
        style: &Arc<Style>,
        faces: &mut dyn Faces,
    ) -> Option<(Matrix, Option<u32>)> {
        let port = at.around.port;
        let map = match own_map(tree, at.r, style, port) {
            Some(own) => at.map.after(&matrix(&own)),
            None => at.map,
        };
        if is(style.named("clip-path"), "none") {
            return Some((map, at.clip));
        }
        let own = bounds(tree, at.r, style, &at.around, (&map, faces));
        let own = own.ok().flatten();
        if let Some(of) = clip::named(tree, at.r, style, "clip-path") {
            let all = clip::of(tree, of, (own, port), &mut |_| {})?;
            return Some((map, self.clipped(&map, all, at.clip)));
        }
        let own = match style.has("clip-path", "view-box") {
            true => Rect::new(0.0, 0.0, port[0], port[1]),
            false => own.unwrap_or_default(),
        };
        let edges = [own.left, own.top, own.right, own.bottom];
        let Some(Cut::Shape(of) | Cut::Box(of)) = shape::cut(style, || Edges::plain(edges)) else {
            return Some((map, at.clip));
        };
        let all = match shape_of(&of) {
            Shape::Path(path, rule) => vec![(path, rule)],
            Shape::Rect(rect) => vec![(Path::rect(rect), Rule::NonZero)],
            _ => unreachable!("a basic shape is an area"),
        };
        Some((map, self.clipped(&map, all, at.clip)))
    }

    /// Notes an element that has no others in it.
    fn leaf(
        &mut self,
        tree: &Tree<'_>,
        (at, tag, style): (&Open, &str, &Arc<Style>),
        (map, clip): (Matrix, Option<u32>),
        faces: &mut dyn Faces,
    ) {
        let (of, port) = (at.target.unwrap_or(at.r), at.around.port);
        match tag {
            "foreignObject" => {
                // A `use` shows none.
                if at.target.is_none() {
                    let own = boxed(tree, at.r, style, port);
                    self.put(of, &map, What::Foreign(corner(own)), clip);
                }
            }
            "image" => {
                // Whatever it would be painted with.
                if Takes::may(style) {
                    let own = boxed(tree, at.r, style, port);
                    self.put(of, &map, What::Cell(own, false), clip);
                }
            }
            "text" => self.text(tree, (at, style), (map, clip), faces),
            _ => {
                let Some(figure) = Figure::of(tree, at.r, style, port) else {
                    return;
                };
                let takes = Takes::of(tree, at.r, style, true);
                if takes.bounds {
                    self.put(of, &map, What::Cell(figure.bounds(), false), clip);
                    return;
                }
                // §13.10 Vector effects: the line is one of the space around the outermost `svg`.
                let is_apart = style.has("vector-effect", "non-scaling-stroke");
                let (path, onto) = match is_apart {
                    true => (figure.path().mapped(&map), Matrix::IDENTITY),
                    false => (figure.path(), map),
                };
                let pen = pen(style, port).filter(|_| takes.line);
                let line = pen.map(|pen| {
                    Box::new(Line {
                        pen,
                        dashes: dashes(tree, at.r, style, (&path, port)),
                        scale: scale(&onto),
                        made: OnceLock::new(),
                    })
                });
                let area = takes.area.then(|| rule(style, "fill-rule"));
                if is_apart && area.is_some() {
                    self.put(of, &map, What::Figure(figure.path(), area, None), clip);
                }
                let area = area.filter(|_| !is_apart);
                if area.is_some() || line.is_some() {
                    self.put(of, &onto, What::Figure(path, area, line), clip);
                }
            }
        }
    }

    /// Notes the letters of a `text`, each run of them for the element that it is in.
    fn text(
        &mut self,
        tree: &Tree<'_>,
        (at, style): (&Open, &Arc<Style>),
        (map, clip): (Matrix, Option<u32>),
        faces: &mut dyn Faces,
    ) {
        let laid = Laid::of(tree, at.r, style, &at.around, (scale(&map), faces));
        self.work += laid.runs.len() as u64;
        if Takes::of(tree, at.r, style, false).bounds
            && let Some(bounds) = laid.bounds()
        {
            let of = at.target.unwrap_or(at.r);
            self.put(of, &map, What::Cell(bounds, false), clip);
        }
        for run in &laid.runs {
            let part = &laid.texts.parts[run.part];
            let takes = Takes::of(tree, part.of, &part.style, false);
            if takes.area || takes.bounds {
                let of = at.target.unwrap_or(part.of);
                let map = map.after(&run.map());
                self.put(of, &map, What::Cell(run.cell(), true), clip);
            }
        }
    }

    /// The elements that a point of the content box lies in, the one on top first.
    pub fn at(&self, point: [f64; 2]) -> impl Iterator<Item = Hit> + '_ {
        let point = Spot::new(point[0] as f32, point[1] as f32);
        self.all.iter().rev().filter_map(move |drawn| {
            let into = drawn.into.as_ref()?;
            let on = drawn.what.on(into, point)?;
            let around = |of: &u32| self.clips[*of as usize].around;
            let mut clips = std::iter::successors(drawn.clip, around);
            let is_left = clips.all(|of| {
                let Clip { into, all, .. } = &self.clips[of as usize];
                let own = into.as_ref().map(|into| into.map(point));
                own.is_some_and(|own| all.iter().all(|(path, rule)| path.holds(own, *rule)))
            });
            is_left.then_some(Hit { of: drawn.of, on })
        })
    }
}

impl What {
    fn on(&self, into: &Matrix, point: Spot) -> Option<On> {
        let own = into.map(point);
        match self {
            What::Foreign(corner) => {
                let at = [own.x, own.y].map(f64::from);
                Some(On::Foreign(*corner, at))
            }
            What::Cell(cell, is_text) => {
                // As in Chrome 159 a point is a square of a pixel with its corner there.
                let pixel = Rect::new(point.x, point.y, point.x + 1.0, point.y + 1.0);
                let is_met = !cell.meet(into.map_rect(pixel)).is_empty();
                is_met.then_some(if *is_text { On::Letters } else { On::Figure })
            }
            What::Figure(path, area, line) => {
                let bounds = path.bounds()?;
                let is_near = |by: f32| {
                    (bounds.left - by..=bounds.right + by).contains(&own.x)
                        && (bounds.top - by..=bounds.bottom + by).contains(&own.y)
                };
                let is_in = area.is_some_and(|rule| is_near(0.0) && path.holds(own, rule));
                let is_on = || {
                    line.as_ref().is_some_and(|line| {
                        let far =
                            line.pen.width / 2.0 * line.pen.limit.max(std::f32::consts::SQRT_2);
                        is_near(far) && line.covers(path).holds(own, Rule::NonZero)
                    })
                };
                (is_in || is_on()).then_some(On::Figure)
            }
        }
    }
}

impl Line {
    fn covers(&self, path: &Path) -> &Path {
        self.made.get_or_init(|| match &self.dashes {
            Some((lengths, shift)) => {
                let dashed = path.dashed(lengths, *shift, self.scale);
                dashed.stroked(&self.pen, self.scale)
            }
            None => path.stroked(&self.pen, self.scale),
        })
    }
}
