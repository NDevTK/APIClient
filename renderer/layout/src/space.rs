//! css-transforms-2 §4 The Transform Rendering Model: which boxes are planes in one space, where each stands in it, and which side of it is seen.
//!
//! As Chrome 159 has it (measured), `perspective` and `transform-style: preserve-3d` reach the boxes of an element's own children alone, by the flat
//! tree and through `display: contents`, whichever box holds them.
//!
//! Residual. Not covered: `-webkit-box-reflect`, which makes the used value of `transform-style` `flat` too; a `perspective` for the elements of
//! a drawing; and what is fixed in a box whose back is hidden, which is seen beside that. The next diffs build: that property, `renderer-svg`
//! asking `Scene`, and a group for each plane with something in it that others hold. Absence shows as: a box with a reflection whose children stand
//! out of it, a `rect` that is moved away and stays as large, and a turned card whose menu is still there.

use crate::place::Laid;
use crate::stacking::{self, fact, is, opacity};
use crate::style::{BoxStyle, Holds, words};
use renderer_css::style::Style;
use renderer_css::transform::{self, Matrix};
use renderer_dom::node::Node;
use renderer_dom::{Kind, Tree, shadow};
use renderer_heap::Ref;

/// What a transform has beside what it does in the plane.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Deep {
    pub matrix: Matrix,
    /// It stands in the space of the one around it, which is not made flat before.
    pub joins: bool,
    /// Those that join it are drawn by their depths: §4.1 "3D rendering context".
    pub shares: bool,
    /// §6.2: `backface-visibility: hidden`.
    pub is_one_sided: bool,
    /// The element whose children join it.
    pub of: Option<Ref<Node>>,
}

/// What an element does to the space of its children.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    pub shares: bool,
    pub perspective: Option<Matrix>,
}

/// Whether nothing of a style is about space but its transform.
fn is_plain(style: &Style) -> bool {
    style.facts.ask(fact::PLANE, || {
        is(style.named("perspective"), "none")
            && is(style.named("transform-style"), "flat")
            && is(style.named("backface-visibility"), "visible")
    })
}

/// §4.2 The transform-style property: whether its used value is `preserve-3d`, by the "grouping property values" that have it be `flat` in
/// Chrome 159: `contain: paint` is none there, and of `will-change` two names alone are.
fn shares(laid: Laid<'_>, style: &Style) -> bool {
    const GROUPS: [(&str, &str); 11] = [
        ("backdrop-filter", "none"),
        ("clip-path", "none"),
        ("filter", "none"),
        ("isolation", "auto"),
        ("mask-image", "none"),
        ("-webkit-mask-box-image-source", "none"),
        ("mix-blend-mode", "normal"),
        ("overflow-x", "visible"),
        ("overflow-y", "visible"),
        ("transform-style", "preserve-3d"),
        ("view-transition-name", "none"),
    ];
    let is_out = || {
        let position = words(style.named("position"));
        position == ["absolute"] || position == ["fixed"]
    };
    let will = |name: &str| matches!(name, "opacity" | "filter" | "-webkit-filter");
    GROUPS
        .iter()
        .all(|(name, none)| is(style.named(name), none))
        && opacity(style) >= 1.0
        && (is(style.named("clip"), "auto") || !is_out())
        && !stacking::will_change(laid.store, style, will)
}

/// None where it does nothing, as an element without a box that a transform applies to.
pub fn scene(laid: Laid<'_>, style: &Style, own: &BoxStyle, size: [f64; 2]) -> Option<Scene> {
    if is_plain(style) || own.is_anonymous || own.is_drawn || own.holds != Holds::All {
        return None;
    }
    let of = Scene {
        shares: shares(laid, style),
        perspective: transform::perspective(style, size),
    };
    (of.shares || of.perspective.is_some()).then_some(of)
}

/// css-will-change-1 §3: a box has a plane of its own as if it had a transform.
pub fn will_turn(laid: Laid<'_>, style: &Style) -> bool {
    const ALL: [&str; 5] = ["transform", "translate", "rotate", "scale", "perspective"];
    stacking::will_change(laid.store, style, |name| {
        ALL.contains(&name.strip_prefix("-webkit-").unwrap_or(name))
    })
}

pub fn is_one_sided(style: &Style) -> bool {
    !is_plain(style) && is(style.named("backface-visibility"), "hidden")
}

/// Whether the box of an element, or of one of its pseudo-elements, joins a transform that is for the children of another.
pub fn joins(laid: Laid<'_>, (r, is_pseudo): (Ref<Node>, bool), of: Ref<Node>) -> bool {
    let around = |r: Ref<Node>| shadow::around(laid.store, laid.mem, r);
    let mut next = if is_pseudo { Some(r) } else { around(r) };
    while let Some(at) = next.filter(|at| laid.mem.get(*at).is_a(Kind::Element)) {
        if at == of {
            return true;
        }
        if !is((laid.style)(at).named("display"), "contents") {
            return false;
        }
        next = around(at);
    }
    false
}

/// Where a transform in the space of others stands.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Plane {
    /// From its own coordinates to those of the transform that the whole space is in, with the depth.
    pub whole: Matrix,
    pub outer: Option<u32>,
    /// The first of those that are drawn by their depths together, itself where it is alone.
    pub space: u32,
    /// The transform whose plane it is in: itself, or one around it that it moves things within.
    pub plane: u32,
    shares: bool,
    /// Whether the side of it, and of what it is flat in, that looks this way is seen.
    pub is_seen: bool,
}

impl Plane {
    /// Whether a point of it is before the eye, and not behind that.
    pub fn is_before(&self, [x, y]: [f64; 2]) -> bool {
        let columns = &self.whole.0;
        columns[0][3] * x + columns[1][3] * y + columns[3][3] > 0.0
    }

    /// How near a point of it is to the eye, among those of its space.
    pub fn depth(&self, [x, y]: [f64; 2]) -> f64 {
        let columns = &self.whole.0;
        let of = |row: usize| columns[0][row] * x + columns[1][row] * y + columns[3][row];
        of(2) / of(3)
    }
}

/// Of each transform, given by the one around it, which stands before it, and what it does in its plane, or none for one that is in no space.
pub fn planes<'a>(
    all: impl IntoIterator<Item = (Option<u32>, Matrix, Option<&'a Deep>)>,
) -> Vec<Option<Plane>> {
    let mut planes: Vec<Option<Plane>> = Vec::new();
    for (number, (parent, own, deep)) in (0..).zip(all) {
        let around = parent.and_then(|of| planes[of as usize]);
        let Some(deep) = deep else {
            planes.push(around.map(|around| Plane {
                whole: around.whole.after(&own),
                ..around
            }));
            continue;
        };
        let joined = around.filter(|_| deep.joins);
        debug_assert!(joined.is_some() || !deep.joins, "it joins what is there");
        let whole = joined.map_or(deep.matrix, |of| of.whole.after(&deep.matrix));
        let shared = joined.filter(|of| of.shares);
        let is_around_seen = shared.is_some() || around.is_none_or(|of| of.is_seen);
        planes.push(Some(Plane {
            whole,
            outer: joined.map_or(parent, |of| of.outer),
            space: shared.map_or(number, |of| of.space),
            plane: number,
            shares: deep.shares,
            is_seen: is_around_seen
                && whole.is_invertible()
                && !(deep.is_one_sided && whole.shows_back()),
        }));
    }
    planes
}
