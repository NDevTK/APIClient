//! Web Animations §4.4 Animation Frames, for who looks at a page: when it shows something else next by its animations alone. The page is told
//! nothing of it, whose clock goes on without frames: see `super`.
//!
//! Residual. Not covered: an animation that takes an element beyond both of its ends on its way, by an easing function that leaves them, and
//! one of the size or the place of a box, which counts as seen where the boxes around it leave something. The next diff builds: the box in
//! the layout of each keyframe. Absence shows as: such a one that begins to be seen late, and frames for one that nobody sees.

use super::keyframes::{Point, points};
use super::timing::Phase;
use super::{PLAYS, State, at, cell, effect, keyframes, of, rate, state, target, timing};
use crate::boxes::{self, Rect, View};
use crate::intersection::{self, Clips, Sides};
use crate::select::Answers;
use crate::sheets::Styled;
use crate::view::rects_of;
use crate::{smil, tasks, window};
use renderer_base::Text;
use renderer_css::easing::Curve;
use renderer_css::transform;
use renderer_dom::node::{self, Node};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::store::Store;
use renderer_layout::lines::Faces;
use renderer_layout::style::word;

/// The properties that change what is in the picture where it stands, without a layout.
const IN_PLACE: [&str; 5] = [
    "opacity",
    "color",
    "visibility",
    "filter",
    "backdrop-filter",
];
/// Those that map it elsewhere.
const MAPPED: [&str; 4] = ["transform", "translate", "rotate", "scale"];

fn is_in_place(name: &str) -> bool {
    let of = [
        "background-",
        "stroke",
        "fill",
        "box-shadow",
        "text-shadow",
        "outline-",
        "mask-",
    ];
    let is_color = name.ends_with("-color");
    IN_PLACE.contains(&name) || is_color || of.iter().any(|of| name.starts_with(of))
}

/// Whether the animations of an element change nothing but its map and its opacity, and which of the two.
pub fn changing(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<[bool; 2]> {
    let mut changes = [false; 2];
    for animation in super::all_of(store, mem, r) {
        for name in keyframes::names(store, mem, cell(mem, animation, of::EFFECT)) {
            match name.as_str() {
                "opacity" => changes[1] = true,
                name if MAPPED.contains(&name) => changes[0] = true,
                _ => return None,
            }
        }
    }
    (changes != [false; 2]).then_some(changes)
}

/// What moves in the picture.
#[derive(Clone, Copy, Debug)]
pub enum Moves {
    Animation(Value),
    /// The row of an animation element of a drawing.
    Drawing(Value),
}

/// Whether one of these is of this element.
pub fn has(mem: &Mem, all: &[Moves], r: Ref<Node>) -> bool {
    all.iter().any(|of| match of {
        Moves::Animation(of) => target(mem, *of) == Some(r),
        Moves::Drawing(of) => smil::animated(mem, *of).is_some_and(|[target, _]| target == r),
    })
}

/// The next moment of `next` for those that were seen, as long as nothing else changes, in milliseconds from now on.
pub fn goes_on(interpreter: &Interpreter<'_>, mem: &Mem, seen: &[Moves]) -> Option<f64> {
    let all = seen.iter().filter_map(|of| match of {
        Moves::Animation(of) => changes(interpreter, mem, *of).map(|(next, _)| next),
        Moves::Drawing(of) => smil::changes(interpreter, mem, *of),
    });
    all.min_by(f64::total_cmp)
}

/// How many milliseconds from now on the document shows something else by an animation of it that is seen, and all of these. None where
/// nothing moves, or nobody sees it. Its boxes are made.
pub fn next(
    interpreter: &mut Interpreter<'_>,
    mem: &Mem,
    styled: &Styled,
    faces: &mut dyn Faces,
) -> Option<(f64, Vec<Moves>)> {
    let store = interpreter.store;
    let document = window::document(interpreter, mem);
    let mut all = Vec::new();
    for animation in super::all_of(store, mem, document) {
        if let Some((next, target)) = changes(interpreter, mem, animation) {
            all.push((next, target, animation));
        }
    }
    let drawings = smil::rows(interpreter, mem).into_iter();
    let drawings = drawings.filter_map(|own| Some((smil::changes(interpreter, mem, own)?, own)));
    let mut drawings: Vec<(f64, Value)> = drawings.collect();
    if all.is_empty() && drawings.is_empty() {
        return None;
    }
    boxes::view(interpreter, mem, styled, |view| {
        let view = view?;
        let mut clips = Clips::default();
        all.retain(|(_, target, animation)| {
            let by = (faces as &mut dyn Faces, &mut clips);
            is_seen(store, mem, (&view, styled), (*target, *animation), by)
        });
        drawings.retain(|(_, own)| is_drawing_seen(mem, &view, *own, (faces, &mut clips)));
        let all = all.into_iter();
        let all = all.map(|(next, _, of)| (next, Moves::Animation(of)));
        let drawings = drawings.into_iter();
        let all = all.chain(drawings.map(|(next, own)| (next, Moves::Drawing(own))));
        let (next, all): (Vec<f64>, Vec<Moves>) = all.unzip();
        Some((next.into_iter().min_by(f64::total_cmp)?, all))
    })
}

/// When what an animation makes of its element is another, in milliseconds from now on, and the element. None for one that does not move.
fn changes(interpreter: &Interpreter<'_>, mem: &Mem, animation: Value) -> Option<(f64, Ref<Node>)> {
    let (store, own) = (interpreter.store, cell(mem, animation, of::EFFECT));
    let target = target(mem, animation).filter(|r| node::is_connected(mem, *r))?;
    // One that goes by what is scrolled is another where that is.
    if super::timeline::is_on_one(mem, animation) {
        return None;
    }
    if state(interpreter, mem, animation) != State::Running {
        return None;
    }
    // It has its start time by the next frame.
    if cell(mem, animation, of::PENDING) == PLAYS {
        return Some((0.0, target));
    }
    let timing = timing(store, mem, own);
    let at = at(interpreter, mem, animation, &timing);
    let (rate, progress) = (rate(mem, animation), at.directed?);
    if at.phase != Phase::Active || timing.duration <= 0.0 || rate == 0.0 {
        return None;
    }
    let easing = keyframes::curve(store, mem, cell(mem, own, effect::EASING));
    let is_forwards = timing.is_forwards(at.iteration.unwrap_or(0.0)) == (rate > 0.0);
    let mut next = f64::INFINITY;
    for (_, points) in &*points(store, mem, own) {
        next = next.min(match easing {
            Curve::Linear => stands(store, mem, points, progress, is_forwards),
            _ => 0.0,
        });
    }
    // At the end of an iteration the next one begins with what may be another.
    let ends = if is_forwards {
        1.0 - progress
    } else {
        progress
    };
    let next = next.min(ends) * timing.duration / rate.abs();
    let late = tasks::now(interpreter, mem) - super::clock(interpreter, mem);
    Some(((next - late).max(0.0), target))
}

/// How much further in its iteration an animation is where one property that has these is another. Nothing where it changes all the time.
fn stands(store: &Store, mem: &Mem, points: &[Point], progress: f64, is_forwards: bool) -> f64 {
    let ([from, to], _) = keyframes::between(store, mem, points, progress);
    let start = from.map_or(0.0, |point| point.place);
    let end = to.map_or(1.0, |point| point.place);
    let text = |point: Option<&Point>| point.and_then(|point| point.text.clone());
    let rest = if is_forwards {
        end - progress
    } else {
        progress - start
    };
    if from.is_some() && to.is_some() && text(from) == text(to) {
        return rest;
    }
    let curve = from.map_or(Curve::Linear, |point| {
        keyframes::curve(store, mem, point.easing)
    });
    let Curve::Steps(count, _) = curve else {
        return 0.0;
    };
    let (long, into) = ((end - start) / count, progress - start);
    // What a sum of times loses puts it into no step but its own.
    const ROUND: f64 = 1e-6;
    match is_forwards {
        true => ((into / long + ROUND).floor() + 1.0) * long - into,
        false => into - ((into / long - ROUND).ceil() - 1.0) * long,
    }
    .min(rest.max(0.0))
}

/// Whether the window shows something of the drawing that the element of a row animates: a gradient or a clip in it has no box.
fn is_drawing_seen(
    mem: &Mem,
    view: &View<'_>,
    own: Value,
    (faces, clips): (&mut dyn Faces, &mut Clips),
) -> bool {
    let Some([_, svg]) = smil::animated(mem, own) else {
        return false;
    };
    let left = clips.left_around(view, svg);
    let rects = rects_of(view, svg, faces).filter(|rects| !rects.is_empty());
    let (Some(left), Some(rects)) = (left, rects) else {
        return false;
    };
    is_any(intersection::common(left, grown(boxes::around(&rects))))
}

/// Whether the window shows something of what an animation changes.
fn is_seen(
    store: &Store,
    mem: &Mem,
    (view, styled): (&View<'_>, &Styled),
    (r, animation): (Ref<Node>, Value),
    (faces, clips): (&mut dyn Faces, &mut Clips),
) -> bool {
    let own = cell(mem, animation, of::EFFECT);
    let names = keyframes::names(store, mem, own);
    let is_hidden = word(&view.style(r), "visibility") != "visible";
    if is_hidden && !names.iter().any(|name| name == "visibility") {
        return false;
    }
    let Some(rects) = rects_of(view, r, faces).filter(|rects| !rects.is_empty()) else {
        return false;
    };
    // What the boxes around it leave of it, and the window.
    let left = clips.left_around(view, r);
    let Some(left) = left.filter(|left| is_any(*left)) else {
        return false;
    };
    let rect = boxes::around(&rects);
    if is_any(intersection::common(left, grown(rect))) {
        return true;
    }
    if names.iter().all(|name| is_in_place(name)) {
        return false;
    }
    let is_mapped = |name: &String| MAPPED.contains(&name.as_str()) || is_in_place(name);
    if !names.iter().all(is_mapped) {
        return true;
    }
    let Some(around) = reach(store, mem, (view, styled), (r, own)) else {
        return true;
    };
    is_any(intersection::common(left, around))
}

fn is_any([left, top, right, bottom]: Sides) -> bool {
    left < right && top < bottom
}

/// A rectangle with what a shadow or an outline of its box may add.
fn grown([left, top, width, height]: Rect) -> Sides {
    /// A placeholder: how far shadows reach was measured on no real site.
    const MORE: f64 = 64.0;
    [
        left - MORE,
        top - MORE,
        left + width + MORE,
        top + height + MORE,
    ]
}

/// Where a box may be that keyframes map elsewhere: in a circle around the origin of its transform, as far as one of them takes a corner.
/// None where that is not known.
fn reach(
    store: &Store,
    mem: &Mem,
    (view, styled): (&View<'_>, &Styled),
    (r, own): (Ref<Node>, Value),
) -> Option<Sides> {
    let area = view.own(r)?;
    let size = area.fragment.size.map(|side| side.pixels());
    let now = view.rect(r).map(|side| side * view.zoom());
    let style = view.style(r);
    let origin = |style: &renderer_css::style::Style| {
        let still = transform::origin(style, size);
        [still[0], still[1]]
    };
    let [x, y] = origin(&style);
    let mapped = |style: &renderer_css::style::Style| {
        let map = transform::of(style, size).map(|map| map.flat());
        let corners = [[0.0, 0.0], [size[0], 0.0], size, [0.0, size[1]]];
        corners.map(|corner| map.map_or(corner, |map| map.point(corner)))
    };
    let far = |corners: [[f64; 2]; 4]| {
        let all = corners.map(|[a, b]| math::hypot(a - x, b - y));
        all.into_iter().fold(0.0, f64::max)
    };
    let answers = Answers::new(store, mem);
    let mut most: f64 = 0.0;
    for text in keyframes::texts(store, mem, own, &MAPPED) {
        let style = styled.over(&answers, r, Text::from(text.as_str()))?;
        most = most.max(far(mapped(&style.laid())));
    }
    // Where its corner is without the transform, from where the box with it is now.
    let corners = mapped(&style);
    let side = |axis: usize| {
        corners
            .iter()
            .map(|at| at[axis])
            .fold(f64::INFINITY, f64::min)
    };
    let at = [now[0] - side(0) + x, now[1] - side(1) + y];
    let around = [at[0] - most, at[1] - most, 2.0 * most, 2.0 * most];
    Some(grown(around.map(|side| side / view.zoom())))
}
