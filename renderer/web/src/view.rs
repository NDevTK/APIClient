//! cssom-view-1 §4 to §8: what a script asks of the boxes of its document, and what scrolls them.
//!
//! Residual. Not covered: a smooth scroll, which is there with the next frame; and snapping.
//! The next diffs build: the positions between, with the animations; and the rest at `target`. Absence shows as: a carousel that ends
//! beside its slide.

use crate::boxes::{self, Port, Rect, View, client_size, corner, scroll_size};
use crate::frames;
use crate::given::Given;
use crate::member::thread;
use crate::member::{Built, attribute_of_steps, does, steps};
use crate::state::{States, is_disabled_control};
use crate::tree::{is_connected, or_null};
use crate::{
    document, geometry, node, platform, range, rendering, scroll_anchor, scroll_bar, svg_geometry,
    window,
};
use renderer_base::Work;
use renderer_css::style::Style;
use renderer_dom::Node;
use renderer_dom::node as dom;
use renderer_dom::pointed;
use renderer_dom::raised;
use renderer_dom::ranges::{Point, index};
use renderer_dom::shadow;
use renderer_dom::{Kind, QName, Space, Tree};
use renderer_heap::List;
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::machine::{A, B, Early, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::Name;
use renderer_js::text;
use renderer_layout::hit::On;
use renderer_layout::lines::{Faces, Units};
use renderer_layout::place::Advances;
use renderer_layout::stacking::stacks;
use renderer_layout::style::{Inner, TextStyle, length, word, words};
use renderer_layout::unit::LayoutUnit;
use std::collections::HashSet;

/// What the boxes of the document say of an element, once they are made: none where the document has none, or the element is not in it.
pub fn asked<R>(
    s: &mut Step<'_, '_>,
    r: Ref<Node>,
    ask: impl FnOnce(&View<'_>) -> R,
) -> Early<Option<R>> {
    let document = window::document(s.interpreter, s.mem);
    let is_of_page = r == document || s.mem.get(r).owner() == document && is_connected(s.mem, r);
    if !is_of_page {
        return Ok(None);
    }
    let styled = boxes::ready(s)?;
    let view = |view: Option<View<'_>>| view.map(|view| ask(&view));
    let found = boxes::view(s.interpreter, s.mem, &styled, view);
    // A length in a unit of a font that no style asked for is one of a font that was not measured.
    match styled.asks_fonts() {
        true => Err(Next::More),
        false => Ok(found),
    }
}

/// Whether an element is one in a drawing, which has no box but a `foreignObject`.
fn is_drawn(mem: &Mem, r: Ref<Node>) -> bool {
    let name = mem.get(r).name();
    let is_outer = name == QName::svg(Name::SVG) && dom::is_outer_svg(mem, r);
    name.space() == Space::Svg && !is_outer
}

/// cssom-view-1 §6 getClientRects() of an element, which in a drawing has one. None for one that is not shown.
pub fn rects_of(view: &View<'_>, r: Ref<Node>, faces: &mut dyn Faces) -> Option<Vec<Rect>> {
    match is_drawn(view.mem(), r) {
        true => svg_geometry::client_rect(view, r, faces).map(|rect| vec![rect]),
        false => view.is_shown(r).then(|| view.rects(r)),
    }
}

fn rects(s: &mut Step<'_, '_>, r: Ref<Node>) -> Early<Option<Vec<Rect>>> {
    if !is_drawn(s.mem, r) {
        return asked(s, r, |view| view.rects(r));
    }
    let found = asked_with(s, r, |view, faces| rects_of(view, r, faces))?;
    Ok(found.map(Option::unwrap_or_default))
}

/// The rectangle around the boxes of an element, or none for one that has none.
pub fn rect_of(s: &mut Step<'_, '_>, r: Ref<Node>) -> Early<Option<Rect>> {
    Ok(rects(s, r)?.map(|all| boxes::around(&all)))
}

/// Whether a point of the window lies in the rectangle around the boxes of an element.
pub fn is_within(s: &mut Step<'_, '_>, r: Ref<Node>, point: [f64; 2]) -> Early<bool> {
    Ok(rect_of(s, r)?.is_some_and(|[left, top, width, height]| {
        let sides = [(left, width), (top, height)];
        let mut sides = sides.iter().zip(point);
        sides.all(|((from, size), at)| (*from..=from + size).contains(&at))
    }))
}

/// The same with what texts are measured by.
pub fn asked_with<R>(
    s: &mut Step<'_, '_>,
    r: Ref<Node>,
    ask: impl FnOnce(&View<'_>, &mut dyn Faces) -> R,
) -> Early<Option<R>> {
    // The layout takes the faces too.
    asked(s, r, |_| ())?;
    let Some(mut faces) = thread(s.interpreter).faces.take() else {
        return Ok(None);
    };
    let found = asked(s, r, |view| ask(view, &mut *faces));
    thread(s.interpreter).faces = Some(faces);
    found
}

/// The same with how wide each letter of a text is, for what is asked of a place within one.
pub fn asked_with_faces<R>(
    s: &mut Step<'_, '_>,
    r: Ref<Node>,
    ask: impl FnOnce(&View<'_>, Advances<'_>) -> R,
) -> Early<Option<R>> {
    // The layout takes the faces too.
    asked(s, r, |_| ())?;
    let mut faces = thread(s.interpreter).faces.take();
    let mut advances = |style: &TextStyle, text: &[u16], units: Units| {
        let mut to = Vec::new();
        if let Some(faces) = &mut faces {
            faces.advances(style, text, units, &mut to);
        }
        to
    };
    let found = asked(s, r, |view| ask(view, &mut advances));
    thread(s.interpreter).faces = faces;
    found
}

/// A member whose value is a whole number of the element's own pixels, 0 for one without a box.
fn whole(s: &mut Step<'_, '_>, ask: impl FnOnce(&View<'_>, Ref<Node>) -> LayoutUnit) -> Next {
    let r = s.this_node();
    let found = need!(asked(s, r, |view| view.own_pixels(r, ask(view, r))));
    Next::Return(Value::number(rounded(found.unwrap_or_default())))
}

fn rounded(pixels: f64) -> f64 {
    (pixels + 0.5).floor()
}

/// Whose box scrolls for an element: the window for the root, and in quirks mode for the body, unless that scrolls by itself.
enum Scrolls {
    Window,
    Own,
    Nothing,
}

fn scrolls(view: &View<'_>, r: Ref<Node>) -> Scrolls {
    let mem = view.mem();
    let document = mem.get(r).owner();
    let is_root = node::document_element(mem, document) == r;
    let is_body = document::body(mem, document) == r;
    match view.is_quirky() {
        true if is_root => Scrolls::Nothing,
        true if is_body && !is_potentially_scrollable(view, r) => Scrolls::Window,
        false if is_root => Scrolls::Window,
        _ => Scrolls::Own,
    }
}

/// §2 "potentially scrollable", in either axis.
fn is_potentially_scrollable(view: &View<'_>, body: Ref<Node>) -> bool {
    let hides = |r: Ref<Node>| {
        let style = view.style(r);
        ["overflow-x", "overflow-y"].map(|axis| !matches!(word(&style, axis), "visible" | "clip"))
    };
    let (own, root) = (hides(body), hides(view.mem().get(body).parent()));
    view.is_shown(body) && (own[0] && root[0] || own[1] && root[1])
}

/// What an element scrolls: its own box, or the window for the document.
fn port(view: &View<'_>, r: Ref<Node>) -> Option<(Ref<Node>, Port)> {
    match scrolls(view, r) {
        Scrolls::Window => Some((view.mem().get(r).owner(), view.window())),
        Scrolls::Own => Some((r, view.scroller(r)?)),
        Scrolls::Nothing => None,
    }
}

/// §6 `clientLeft` and `clientTop`, `clientWidth` and `clientHeight`.
fn client_corner<const AXIS: usize>(s: &mut Step<'_, '_>) -> Next {
    whole(s, |view, r| {
        view.own(r)
            .map_or_else(LayoutUnit::default, |own| boxes::client_corner(&own)[AXIS])
    })
}

/// How large the window is for an element that says it by itself, where nothing in it has a box.
fn unseen<const AXIS: usize>(s: &Step<'_, '_>, r: Ref<Node>) -> f64 {
    let document = s.mem.get(r).owner();
    let of = match s.mem.get(document).has(dom::flag::QUIRKS) {
        true => document::body(s.mem, document),
        false => node::document_element(s.mem, document),
    };
    let is_shown = of == r && document == window::document(s.interpreter, s.mem);
    let sizes = is_shown.then(|| window::sizes(s.interpreter, s.mem).viewport());
    sizes.map_or(0.0, |sizes| sizes[AXIS].floor())
}

fn client<const AXIS: usize>(s: &mut Step<'_, '_>) -> Next {
    let r = s.this_node();
    let found = need!(asked(s, r, |view| {
        let Some(own) = view.own(r) else {
            return 0.0;
        };
        let mem = view.mem();
        let of = match view.is_quirky() {
            true => document::body(mem, mem.get(r).owner()),
            false => node::document_element(mem, mem.get(r).owner()),
        };
        if of == r {
            // As in Chrome 159 with the room for a scroll bar that is not there.
            let (run, size) = (view.laid().run, view.window().size[AXIS]);
            let size = size + run.bars()[AXIS] - run.shown_bars()[AXIS];
            return boxes::whole_side(size.pixels() as f32, view.zoom());
        }
        // Of a table Chrome 159 has it with the borders.
        rounded(view.own_pixels(
            r,
            match own.style.inner {
                Inner::Table => own.fragment.size[AXIS],
                _ => client_size(&own)[AXIS],
            },
        ))
    }));
    let found = found.unwrap_or_else(|| unseen::<AXIS>(s, r));
    Next::Return(Value::number(found))
}

/// §6 `scrollWidth` and `scrollHeight`.
fn scroll_side<const AXIS: usize>(s: &mut Step<'_, '_>) -> Next {
    let r = s.this_node();
    let found = need!(asked(s, r, |view| {
        if let Scrolls::Window = scrolls(view, r) {
            return boxes::whole_side(view.window().whole()[AXIS].pixels() as f32, view.zoom());
        }
        let own = view.laid().inside_of(r);
        let size = own.map(|(own, _)| scroll_size(&own)[AXIS]);
        rounded(view.own_pixels(r, size.unwrap_or_default()))
    }));
    let found = found.unwrap_or_else(|| unseen::<AXIS>(s, r));
    Next::Return(Value::number(found))
}

/// §7 `offsetWidth` and `offsetHeight`.
fn offset_side<const AXIS: usize>(s: &mut Step<'_, '_>) -> Next {
    whole(s, |view, r| {
        if let Some(own) = view.own(r) {
            return own.area[1][AXIS];
        }
        if is_break(view.mem(), r) {
            return LayoutUnit::ZERO;
        }
        LayoutUnit::of(boxes::around(&view.resting_rects(r))[AXIS + 2] as f32)
    })
}

fn is_break(mem: &Mem, r: Ref<Node>) -> bool {
    mem.get(r).name() == QName::html(Name::BR)
}

/// §7 `offsetParent`.
fn offset_parent(view: &View<'_>, r: Ref<Node>) -> Ref<Node> {
    let mem = view.mem();
    let document = mem.get(r).owner();
    let (root, body) = (
        node::document_element(mem, document),
        document::body(mem, document),
    );
    let position = |r: Ref<Node>| word(&view.style(r), "position");
    if !view.is_shown(r)
        || r == root
        || r == body
        || position(r) == "fixed" && view.container(r).is_none()
        || raised::is_on_top(mem, r)
    {
        return Ref::NONE;
    }
    let is_static = position(r) == "static";
    let mut around = view.around(r);
    let is_one = |r: &Ref<Node>| {
        if shadow::folded_as(mem, *r).is_some() {
            return false;
        }
        let name = mem.get(*r).name();
        let is_cell = [Name::TD, Name::TH, Name::TABLE]
            .map(QName::html)
            .contains(&name);
        *r == body || is_static && is_cell || view.contains_positioned(*r)
    };
    around.find(is_one).unwrap_or(Ref::NONE)
}

/// §7 `offsetLeft` and `offsetTop`.
fn offset<const AXIS: usize>(s: &mut Step<'_, '_>) -> Next {
    whole(s, |view, r| {
        let first = |r| {
            let first = view.resting_rects(r).first().copied();
            first.map(|rect: Rect| LayoutUnit::of(rect[AXIS] as f32))
        };
        let mem = view.mem();
        let body = document::body(mem, mem.get(r).owner());
        let Some(own) = first(r).filter(|_| r != body && !is_break(mem, r)) else {
            return LayoutUnit::ZERO;
        };
        let parent = offset_parent(view, r);
        // Chrome 159 counts from the corner of the page for a body that is not positioned, and from that of its border for one that is.
        if parent.is_none() || parent == body && !view.contains_positioned(body) {
            return own;
        }
        let from = first(parent).unwrap_or_default();
        // Chrome 159 counts from the padding box of a parent alone that has a box of its own.
        let border = view
            .own(parent)
            .filter(|_| parent != body)
            .map_or(LayoutUnit::ZERO, |own| corner(own.style)[AXIS]);
        own - from - border
    })
}

/// §6 `scrollLeft` and `scrollTop`, and those of the window. One that was never scrolled is at its beginning whatever its boxes are.
fn scrolled(s: &mut Step<'_, '_>, r: Ref<Node>, axis: usize) -> Next {
    let document = window::document(s.interpreter, s.mem);
    let is_moved = [r, document]
        .into_iter()
        .any(|r| boxes::is_scrolled(s.interpreter, s.mem, r));
    if !is_moved {
        return Next::Return(Value::int(0));
    }
    let found = need!(asked(s, r, |view| match r == document {
        true => Some((r, view.window())),
        false => port(view, r),
    }));
    let Some((of, port)) = found.flatten() else {
        return Next::Return(Value::int(0));
    };
    // What ended before that place has it end there from now on.
    if port.was != port.at {
        boxes::keep(s.interpreter, s.mem, of, port.at);
    }
    Next::Return(Value::number(port.at[axis].pixels() / port.own))
}

fn finite(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

/// Where a scroll goes in pixels of the screen, each axis or none for one that stays.
type Goal = [Option<f64>; 2];

/// Scrolls the window to a place, or to its beginning.
pub fn go_to(s: &mut Step<'_, '_>, to: [f64; 2], behavior: &str) -> Early<()> {
    let document = window::document(s.interpreter, s.mem);
    if to == [0.0; 2] && !boxes::is_scrolled(s.interpreter, s.mem, document) {
        return Ok(());
    }
    scroll(
        s,
        document,
        |port| to.map(|to| Some(to * port.zoom)),
        behavior,
    )?;
    Ok(())
}

/// §3.1 "perform a scroll" of what an element scrolls, or of the window for the document: whether there is somewhere to go.
pub fn scroll(
    s: &mut Step<'_, '_>,
    r: Ref<Node>,
    goal: impl FnOnce(&Port) -> Goal,
    behavior: &str,
) -> Early<Option<Value>> {
    let Some((of, to, is_smooth)) = goes_to(s, r, goal, behavior)? else {
        return Ok(None);
    };
    let promise = s.interpreter.new_promise(s.mem);
    if !is_smooth {
        boxes::keep(s.interpreter, s.mem, of, to);
        scroll_anchor::is_scrolled(s, of);
    }
    rendering::scrolled(s.interpreter, s.mem, of, to, promise);
    Ok(Some(promise))
}

/// The same for a drag that selects beyond an edge, at once. Chrome 159 tells of no end of these: no `scrollend`.
pub fn scroll_on(
    s: &mut Step<'_, '_>,
    r: Ref<Node>,
    goal: impl FnOnce(&Port) -> Goal,
) -> Early<bool> {
    let Some((of, to, _)) = goes_to(s, r, goal, "instant")? else {
        return Ok(false);
    };
    boxes::keep(s.interpreter, s.mem, of, to);
    scroll_anchor::is_scrolled(s, of);
    rendering::scrolled(s.interpreter, s.mem, of, to, Value::UNDEFINED);
    Ok(true)
}

/// What a scroll moves, where to and whether smoothly, if that is somewhere else.
fn goes_to(
    s: &mut Step<'_, '_>,
    r: Ref<Node>,
    goal: impl FnOnce(&Port) -> Goal,
    behavior: &str,
) -> Early<Option<(Ref<Node>, renderer_layout::fragment::Point, bool)>> {
    let document = window::document(s.interpreter, s.mem);
    let found = asked(s, r, |view| {
        let (of, port) = match r == document {
            true => (r, view.window()),
            false => port(view, r)?,
        };
        let goal = goal(&port);
        let to = [0, 1].map(|axis: usize| goal[axis].unwrap_or(port.at[axis].pixels()));
        let root = node::document_element(view.mem(), document);
        let by = if of == document { root } else { of };
        let is_smooth = match behavior {
            "auto" => word(&view.style(by), "scroll-behavior") == "smooth",
            behavior => behavior == "smooth",
        };
        Some((of, port.at, port.within(to), is_smooth))
    })?;
    let found = found.flatten().filter(|(_, at, to, _)| at != to);
    Ok(found.map(|(of, _, to, is_smooth)| (of, to, is_smooth)))
}

/// What a scroll gives a script: the promise of its end, or one that is kept already where nothing moves.
fn promised(s: &mut Step<'_, '_>, promise: Option<Value>) -> Next {
    if let Some(promise) = promise {
        return Next::Return(promise);
    }
    let promise = s.interpreter.new_promise(s.mem);
    let result = rendering::scroll_result(s.interpreter, s.mem);
    s.run_last(
        Machine::Settle,
        [promise, result, Value::FALSE, Value::FALSE],
    )
}

/// scroll(), scrollTo() and scrollBy() of an element, or of the window: with two numbers, or a ScrollToOptions.
fn scroll_to(s: &mut Step<'_, '_>, r: Ref<Node>, is_by: bool) -> Next {
    let (first, second) = (s.given(0), s.given(1));
    let (goal, behavior) = match second {
        Value::HOLE => {
            let number = |v: Value| v.as_number().map(finite);
            let goal = [1, 2].map(|i| number(s.given_field(0, i)));
            (goal, text_of(s, 0, 0))
        }
        _ => {
            let number = |v: Value| Some(finite(v.as_number().expect("a number")));
            ([first, second].map(number), "auto".to_owned())
        }
    };
    let document = window::document(s.interpreter, s.mem);
    let is_there = r == document && !boxes::is_scrolled(s.interpreter, s.mem, r);
    if is_there && goal.iter().all(|to| to.is_none_or(|to| to == 0.0)) {
        return promised(s, None);
    }
    let goal = |port: &Port| match is_by {
        true => {
            [0, 1].map(|axis: usize| goal[axis].map(|by| by * port.own + port.at[axis].pixels()))
        }
        false => goal.map(|to| to.map(|to| to * port.own)),
    };
    let promise = need!(scroll(s, r, goal, &behavior));
    promised(s, promise)
}

/// The keyword that a member of a dictionary holds.
fn text_of(s: &Step<'_, '_>, i: usize, field: u32) -> String {
    text::whole(s.interpreter.store, s.mem, s.given_field(i, field)).to_string()
}

fn set_scrolled<const AXIS: usize>(s: &mut Step<'_, '_>) -> Next {
    let to = s.given(0).as_number().map(finite);
    let goal = move |port: &Port| {
        let to = to.map(|to| to * port.own);
        match AXIS {
            0 => [to, None],
            _ => [None, to],
        }
    };
    let r = s.this_node();
    need!(scroll(s, r, goal, "auto"));
    Next::Return(Value::UNDEFINED)
}

/// The element whose box scrolls next around another, or the document for the window.
fn around(view: &View<'_>, r: Ref<Node>) -> Ref<Node> {
    let mem = view.mem();
    let document = mem.get(r).owner();
    let above = |r: &Ref<Node>| view.container(*r);
    let mut all = std::iter::successors(above(&r), above);
    let is_one = |r: &Ref<Node>| view.scroller(*r).is_some();
    all.find(is_one).unwrap_or(document)
}

/// The same around a text: the element that it is in may scroll it.
fn scroller_of(view: &View<'_>, text: Ref<Node>) -> Ref<Node> {
    let of = shadow::flat_parent(view.laid().store, view.mem(), text);
    match of {
        Some(of) if view.scroller(of).is_some() => of,
        Some(of) => around(view, of),
        None => view.mem().get(text).owner(),
    }
}

/// The side that a keyword names: of a text that goes from the right the beginning is at the right.
fn from_side(how: &str, is_turned: bool) -> &str {
    match how {
        "start" if is_turned => "end",
        "end" if is_turned => "start",
        how => how,
    }
}

/// §6.1 "determine the scroll-into-view position" along an axis.
fn aligned(how: &str, own: [f64; 2], seen: [f64; 2]) -> f64 {
    let [from, to] = [own[0] - seen[0], own[1] - seen[1]];
    let (size, room) = (own[1] - own[0], seen[1] - seen[0]);
    match how {
        "start" => from,
        "end" => to,
        "center" => (from + to) / 2.0,
        // What is not seen at all goes to the middle, and else as little as it takes is scrolled: what Chrome 159 does with the
        // element that gets the focus.
        "if-needed" if own[1] <= seen[0] || own[0] >= seen[1] => (from + to) / 2.0,
        _ if from < 0.0 && to > 0.0 || from >= 0.0 && to <= 0.0 => 0.0,
        _ if (from < 0.0) == (size < room) => from,
        _ => to,
    }
}

/// §6 scrollIntoView ( arg ).
fn into_view(s: &mut Step<'_, '_>) -> Next {
    let (r, given) = (s.this_node(), s.given(0));
    let (behavior, block, inline, is_nearest) = match given {
        Value::TRUE | Value::FALSE => {
            let block = if given == Value::TRUE { "start" } else { "end" };
            (
                "auto".to_owned(),
                block.to_owned(),
                "nearest".to_owned(),
                false,
            )
        }
        _ => {
            let [behavior, block, container, inline] = [0, 1, 2, 3].map(|i| text_of(s, 0, i));
            (behavior, block, inline, container == "nearest")
        }
    };
    bring(s, r, &behavior, [&inline, &block], is_nearest)
}

/// Where a pointer finds an element, or what stands in it, whose clicks come to it as well.
pub enum Struck {
    /// What is on top at this point of the window.
    On(Ref<Node>, [f64; 2]),
    /// It has a place, and no pointer comes there as it is scrolled: the window or a box around it does not show it, or something is above.
    Off(Ref<Node>),
    Nowhere,
}

/// Looks for a place of an element that a pointer hits: in the middle of what is seen of each box, and then at eight more places of it.
pub fn struck(s: &mut Step<'_, '_>, r: Ref<Node>) -> Early<Struck> {
    const PARTS: [f64; 3] = [1.0 / 2.0, 1.0 / 6.0, 5.0 / 6.0];
    /// The same of an element in a drawing, which fills less of the rectangle around it.
    const FINE: [f64; 6] = [
        5.0 / 12.0,
        7.0 / 12.0,
        3.0 / 12.0,
        9.0 / 12.0,
        1.0 / 12.0,
        11.0 / 12.0,
    ];
    let store = s.interpreter.store;
    let mut looked = Work::new(u32::MAX);
    let found = asked_with(s, r, |view, faces| {
        let mem = view.mem();
        let states = States { store, mem };
        let mut found = Struck::Nowhere;
        let mut hits = None;
        for at in states.tree(r) {
            looked.charge(1);
            if !mem.get(at).is_a(Kind::Element) {
                continue;
            }
            let is_drawn = is_drawn(mem, at);
            for place in rects_of(view, at, faces).unwrap_or_default() {
                if matches!(found, Struck::Nowhere) && place[2] > 0.0 && place[3] > 0.0 {
                    found = Struck::Off(at);
                }
                let Some([left, top, right, bottom]) = seen(view, at, place) else {
                    continue;
                };
                let points = PARTS.iter().flat_map(|y| PARTS.map(|x| [x, *y]));
                let further = FINE.iter().flat_map(|y| FINE.map(|x| [x, *y]));
                let points = points.chain(further.filter(|_| is_drawn));
                let points = points
                    .map(|[x, y]| [left + (right - left) * x, top + (bottom - top) * y])
                    .collect::<Vec<_>>();
                let on_line = match is_drawn {
                    true => svg_geometry::along(view, at),
                    false => Vec::new(),
                };
                let is_seen =
                    |[x, y]: &[f64; 2]| (left..=right).contains(x) && (top..=bottom).contains(y);
                for point in points
                    .into_iter()
                    .chain(on_line.into_iter().filter(is_seen))
                {
                    let hits = hits.get_or_insert_with(|| view.hits(&mut looked));
                    let first = view.at_point(hits, point, faces, &mut looked).next();
                    let first = first.map(|at| at.element);
                    let is_of = |first: &Ref<Node>| {
                        let around = states.ancestors(*first);
                        let mut around = std::iter::once(*first).chain(around);
                        around.any(|of| of == r) && !is_disabled_control(store, mem, *first)
                    };
                    if let Some(first) = first.filter(is_of) {
                        return Struck::On(first, point);
                    }
                }
            }
        }
        found
    })?;
    s.work.charge(looked.charged());
    Ok(found.unwrap_or(Struck::Nowhere))
}

/// What of this place of an element is in the window and in each box around it that hides what goes over its edge: its sides.
fn seen(view: &View<'_>, r: Ref<Node>, place: Rect) -> Option<Rect> {
    let of = |[left, top, width, height]: Rect| [left, top, left + width, top + height];
    let cut = |a: Rect, b: Rect| {
        [
            a[0].max(b[0]),
            a[1].max(b[1]),
            a[2].min(b[2]),
            a[3].min(b[3]),
        ]
    };
    let window = view.window();
    let [[x, y], size] = [window.start, window.size].map(|of| of.map(|side| view.pixels(side)));
    let mut left = cut(of(place), of([x, y, size[0], size[1]]));
    let mut around = std::iter::successors(view.container(r), |r| view.container(*r));
    while let Some((_, port)) = around.find_map(|r| view.port_of(r)) {
        left = cut(left, of(port));
    }
    (left[2] > left[0] && left[3] > left[1]).then_some(left)
}

/// What is seen of an element, or of a part of what a container shows: its sides from the corner of the window.
pub fn part_seen(s: &mut Step<'_, '_>, r: Ref<Node>, part: Option<Rect>) -> Early<Option<Rect>> {
    let place = match part {
        Some([left, top, right, bottom]) => {
            let corner = content_corner(s, r)?;
            corner.map(|[x, y]| [left + x, top + y, right - left, bottom - top])
        }
        None => rect_of(s, r)?,
    };
    let Some(place) = place else {
        return Ok(None);
    };
    Ok(asked(s, r, |view| seen(view, r, place))?.flatten())
}

/// How far the window is scrolled.
pub fn window_at(s: &mut Step<'_, '_>) -> Early<[f64; 2]> {
    let document = window::document(s.interpreter, s.mem);
    if !boxes::is_scrolled(s.interpreter, s.mem, document) {
        return Ok([0.0; 2]);
    }
    let found = asked(s, document, |view| {
        view.window().at.map(|side| view.pixels(side))
    })?;
    Ok(found.unwrap_or_default())
}

/// What the pointer is on.
#[derive(Clone, Copy)]
pub struct Top {
    pub element: Ref<Node>,
    /// css-ui-4 §6.1 `cursor` of the pointer there.
    pub cursor: &'static str,
    /// Which part of a control it is: `fields::Part::number`.
    pub part: u32,
    /// The scroll bar of the element or of the window that it is on.
    pub bar: Option<scroll_bar::Place>,
}

/// Whether a point is on a text of what was found there.
pub fn is_text(at: &renderer_layout::hit::At) -> bool {
    matches!(at.on, On::Text)
}

/// The element that is on top at this point of the window, or none outside of it.
pub fn on_top(s: &mut Step<'_, '_>, point: [f64; 2]) -> Early<Option<Top>> {
    let document = window::document(s.interpreter, s.mem);
    let mut looked = Work::new(u32::MAX);
    let found = asked_with(s, document, |view, faces| {
        let on_bar = |element: Ref<Node>, bar: scroll_bar::Place| Top {
            element,
            cursor: "default",
            part: bar.part,
            bar: Some(bar),
        };
        if !view.window().sees(point) {
            let root = node::document_element(view.mem(), document).some()?;
            return Some(on_bar(root, scroll_bar::of_window(view, point)?));
        }
        let hits = view.hits(&mut looked);
        let first = view.at_point(&hits, point, faces, &mut looked).next();
        if let Some(bar) = first.as_ref().and_then(|at| scroll_bar::of_box(view, at)) {
            return Some(on_bar(bar.of, bar));
        }
        let is_text = first.is_some_and(|at| matches!(at.on, On::Text));
        let part = first.map_or(0, |at| at.part);
        let first = first.map(|at| at.element);
        let r = first.or_else(|| node::document_element(view.mem(), document).some())?;
        // Its images, each before a comma, are not looked at.
        let words = words(view.style(r).named("cursor"));
        let cursor = match words.last().copied() {
            Some("auto") | None if is_text => "text",
            Some("auto") | None => "default",
            Some(word) => word.strip_prefix("-webkit-").unwrap_or(word),
        };
        Some(Top {
            element: r,
            cursor,
            part,
            bar: None,
        })
    })?;
    s.work.charge(looked.charged());
    Ok(found.flatten())
}

/// The person turned the wheel by so many pixels over this element: the nearest box around it that a person can scroll moves, if it can go
/// on that way, or else the window. What did, the document for that, or what keeps a turn that it has no use for: css-overscroll-1 §3, which
/// in Chrome 159 a box does too that has nothing to scroll. `latched`: what the turn is for, whether that can go on or not.
pub fn turn(
    s: &mut Step<'_, '_>,
    (over, latched): (Ref<Node>, Option<Ref<Node>>),
    by: [f64; 2],
) -> Early<Option<Ref<Node>>> {
    const WAYS: [&str; 2] = ["overflow-x", "overflow-y"];
    let document = window::document(s.interpreter, s.mem);
    let found = asked(s, document, |view| {
        let mem = view.mem();
        let goes = |port: &Port, by: [f64; 2]| {
            let to = [0, 1].map(|axis: usize| port.at[axis].pixels() + by[axis] * port.zoom);
            port.within(to) != port.at
        };
        let shut = |style: &Style| WAYS.map(|axis| matches!(word(style, axis), "hidden" | "clip"));
        let own = |r: Ref<Node>| {
            let style = view.style(r);
            let scrolls = WAYS.map(|axis| matches!(word(&style, axis), "scroll" | "auto"));
            [0, 1].map(|axis: usize| if scrolls[axis] { by[axis] } else { 0.0 })
        };
        let keeps = |r: Ref<Node>, by: [f64; 2]| {
            let style = view.style(r);
            let ends = ["overscroll-behavior-x", "overscroll-behavior-y"];
            let mut ends = ends.iter().zip(by);
            ends.any(|(name, by)| by != 0.0 && matches!(word(&style, name), "contain" | "none"))
        };
        let (root, body) = (
            node::document_element(mem, document),
            document::body(mem, document),
        );
        let above = |r: &Ref<Node>| view.container(*r);
        // What the window has of the root or of the body is not theirs.
        let boxes = std::iter::successors(Some(over), above).filter(|r| *r != root);
        let is_one = |r: &Ref<Node>| latched.is_none_or(|latched| *r == latched);
        // The pointer may have come to be over something else.
        let apart = latched.filter(|r| *r != document && *r != over);
        for r in apart.into_iter().chain(boxes).filter(is_one) {
            let Some(port) = view.scroller(r) else {
                continue;
            };
            let own = own(r);
            if goes(&port, own) {
                return Some((r, own));
            }
            if latched.is_some() || keeps(r, by) {
                return Some((r, [0.0; 2]));
            }
        }
        // css-overflow-3 §3.3: what the root says, or the body where that says nothing, is said of the window.
        let says = |r: Ref<Node>| r.some().map(|r| view.style(r));
        let of_root = says(root)?;
        let is_open = WAYS.iter().all(|axis| word(&of_root, axis) == "visible");
        let of_window = if is_open {
            says(body).unwrap_or(of_root)
        } else {
            of_root
        };
        let shut = shut(&of_window);
        let by = [0, 1].map(|axis: usize| if shut[axis] { 0.0 } else { by[axis] });
        let goes = goes(&view.window(), by);
        let by = if goes { by } else { [0.0; 2] };
        (goes || latched == Some(document)).then_some((document, by))
    })?;
    let Some((r, by)) = found.flatten().filter(|(_, by)| *by != [0.0; 2]) else {
        return Ok(found.flatten().map(|(r, _)| r));
    };
    let goal =
        |port: &Port| [0, 1].map(|axis: usize| Some(port.at[axis].pixels() + by[axis] * port.zoom));
    scroll(s, r, goal, "instant")?;
    let top = frames::top(s.interpreter, s.mem);
    if !s.mem.get(top).outer.is_none() {
        pointed::is_turned(s.mem, document);
    }
    Ok(Some(r))
}

/// §5 elementsFromPoint ( x, y ) of a document or a shadow root: what the point lies in, as it is seen from there, the one on top first.
fn at_point(s: &mut Step<'_, '_>) -> Early<Vec<Ref<Node>>> {
    let this = s.this_node();
    let point = [0, 1].map(|i| s.given(i).as_number().expect("a number was made of it"));
    let document = s.mem.get(this).owner();
    let document = if document.is_none() { this } else { document };
    let mut looked = Work::new(u32::MAX);
    let found = asked_with(s, document, |view, faces| {
        if !view.window().sees(point) {
            return Vec::new();
        }
        let mem = view.mem();
        let root = node::document_element(mem, document).some();
        let hits = view.hits(&mut looked);
        let all = view.at_point(&hits, point, faces, &mut looked);
        let all = all.map(|at| at.element);
        let mut found: Vec<Ref<Node>> = Vec::new();
        for r in all.chain(root) {
            let r = shadow::retarget(mem, r, Some(this));
            if !found.contains(&r) {
                found.push(r);
            }
        }
        found
    })?;
    s.work.charge(looked.charged());
    Ok(found.unwrap_or_default())
}

/// The place in the document next to the point given, as it is seen from these shadow roots, if the window shows the point.
fn caret_at(s: &mut Step<'_, '_>, roots: &[Ref<Node>]) -> Early<Option<Point>> {
    let point = [0, 1].map(|i| s.given(i).as_number().expect("a number was made of it"));
    let document = s.this_node();
    let mut looked = Work::new(u32::MAX);
    let found = asked_with_faces(s, document, |view, advances| {
        let size = view.window().size.map(|side| view.pixels(side));
        let mut axes = [0, 1].into_iter();
        if !axes.all(|axis: usize| (0.0..size[axis]).contains(&point[axis])) {
            return None;
        }
        let (mut r, mut offset) = view.caret(point, advances, &mut looked)?;
        let mem = view.mem();
        while let Some(root) = shadow::tree_of(mem, r).filter(|root| !roots.contains(root)) {
            let host = mem.get(root).host();
            (r, offset) = (mem.get(host).parent(), index(mem, host));
        }
        Some((r, offset))
    });
    s.work.charge(looked.charged());
    Ok(found?.flatten())
}

/// §5.1 Interface CaretPosition, whose state is the node and the offset in it.
pub const CARET: &[Built] = &[
    does("offsetNode", |call| Ok(caret_part(call, 0))),
    does("offset", |call| Ok(caret_part(call, 1))),
    steps("getClientRect", 0, |s| {
        let state = Row::at(platform::state(s.mem, s.object(B)));
        let part = |i| s.mem.get(state).cells.get(s.mem, i).expect("it has both");
        let place = (
            dom::of_value(part(0)),
            part(1).as_number().expect("a number") as u32,
        );
        let all = need!(range_rects(s, [place; 2]));
        let rect = boxes::around(&all);
        Next::Return(geometry::make(s.interpreter, s.mem, Home::DOMRect, rect))
    }),
];

fn caret_part(call: &Call<'_, '_>, i: u32) -> Value {
    let state = Row::at(platform::state(call.mem, call.this_node()));
    let part = call.mem.get(state).cells.get(call.mem, i);
    part.expect("it has both")
}

/// §5 caretPositionFromPoint ( x, y, options ), and what Chrome has beside it, which gives a range.
pub const CARETS: &[Built] = &[
    steps("caretPositionFromPoint", 0, |s| {
        let roots = *s.mem.get(Row::at(s.given_field(2, 0))).cells;
        let roots: Vec<Ref<Node>> = roots.iter(s.mem).map(dom::of_value).collect();
        let Some((r, offset)) = need!(caret_at(s, &roots)) else {
            return Next::Return(Value::NULL);
        };
        let place = [Value::object(r), Value::number(offset.into())];
        let state = List::default().extend(s.mem, place);
        let state = Row::value(Row::of(s.mem, state));
        let made = platform::make(s.interpreter, s.mem, Home::CaretPosition, state);
        Next::Return(Value::object(made))
    }),
    steps("caretRangeFromPoint", 0, |s| {
        match need!(caret_at(s, &[])) {
            Some(place) => Next::Return(range::make(s.interpreter, s.mem, place, place)),
            None => Next::Return(Value::NULL),
        }
    }),
];

/// The mixin DocumentOrShadowRoot.
pub const SCOPE: &[Built] = &[
    steps("elementFromPoint", 0, |s| {
        let found = need!(at_point(s));
        Next::Return(or_null(found.first().copied().unwrap_or(Ref::NONE)))
    }),
    steps("elementsFromPoint", 0, |s| {
        let found = need!(at_point(s));
        let list = List::default().extend(s.mem, found.into_iter().map(Value::object));
        Next::Return(s.array(list))
    }),
];

/// Scrolls the element in `A` into view, as one that gets the focus is, or with true in `B` as the target of a fragment is.
pub fn show(s: &mut Step<'_, '_>) -> Next {
    let r = s.object(A);
    let how = match s.at(B) == Value::TRUE {
        true => ["nearest", "start"],
        false => ["if-needed"; 2],
    };
    bring(s, r, "auto", how, false)
}

/// css-scroll-snap-1 §4.2 `scroll-padding` and §6.1 `scroll-margin`: that of each side of an element's box, a share being of `whole`.
pub fn edges(view: &View<'_>, r: Ref<Node>, name: &str, whole: [LayoutUnit; 2]) -> Rect {
    let style = view.style(r);
    let of = |(side, axis): (&str, usize)| {
        let length = length(style.named(&format!("{name}-{side}")));
        length.map_or(0.0, |length| view.pixels(length.get(whole[axis])))
    };
    [("left", 0), ("top", 1), ("right", 0), ("bottom", 1)].map(of)
}

/// §6.1 "scroll a target into view": how along each axis, and whether only the nearest box that scrolls does. The machine has two cells for it.
pub fn bring(
    s: &mut Step<'_, '_>,
    r: Ref<Node>,
    behavior: &str,
    how: [&str; 2],
    is_nearest: bool,
) -> Next {
    bring_part(s, (r, None), behavior, how, is_nearest)
}

/// The boxes of an element, or those of a part of a text.
fn boxes_of(
    view: &View<'_>,
    (r, part): (Ref<Node>, Option<[u32; 2]>),
    faces: &mut dyn Faces,
) -> Option<Vec<Rect>> {
    let Some(part) = part else {
        return rects_of(view, r, faces);
    };
    let mut advances = |style: &_, text: &[u16], units| {
        let mut to = Vec::new();
        faces.advances(style, text, units, &mut to);
        to
    };
    let corner = view.window().at;
    let all = view.laid().text_rects(r, part, corner, &mut advances);
    (!all.is_empty()).then_some(all)
}

/// The same of the units of a text from the one to before the other, where `part` has them.
pub fn bring_part(
    s: &mut Step<'_, '_>,
    (r, part): (Ref<Node>, Option<[u32; 2]>),
    behavior: &str,
    how: [&str; 2],
    is_nearest: bool,
) -> Next {
    /// The scroller whose turn it is, or null once the window had its, and the promise of the last scroll.
    const NEXT: usize = OWN;
    const PROMISE: usize = NEXT + 1;
    if s.stage() == 0 {
        let next = need!(asked_with(s, r, |view, faces| {
            boxes_of(view, (r, part), faces).map(|_| match part {
                Some(_) => scroller_of(view, r),
                None => around(view, r),
            })
        }));
        let Some(next) = next.flatten() else {
            return promised(s, None);
        };
        s.set(NEXT, Value::object(next));
        s.set(PROMISE, Value::HOLE);
        return s.to(1);
    }
    let Some(scroller) = s.at(NEXT).as_object() else {
        let promise = s.at(PROMISE);
        return promised(s, (promise != Value::HOLE).then_some(promise));
    };
    let document = window::document(s.interpreter, s.mem);
    let found = need!(asked_with(s, r, |view, faces| {
        let own = boxes::around(&boxes_of(view, (r, part), faces).unwrap_or_default());
        let r = match part {
            Some(_) => view.mem().get(r).parent(),
            None => r,
        };
        let margin = match part {
            Some(_) => [0.0; 4],
            None => edges(view, r, "scroll-margin", [LayoutUnit::ZERO; 2]),
        };
        let own = [0, 1].map(|axis: usize| {
            let from = own[axis] - margin[axis];
            [from, own[axis] + own[axis + 2] + margin[axis + 2]]
        });
        let corner = match scroller == document {
            true => view.window().start.map(|side| view.pixels(side)),
            false => {
                let (_, port) = view.port_of(scroller).expect("it scrolls");
                [port[0], port[1]]
            }
        };
        let (of, size) = match scroller == document {
            true => (
                node::document_element(view.mem(), document),
                view.window().size,
            ),
            false => (scroller, view.scroller(scroller).expect("it scrolls").size),
        };
        let is_rtl = word(&view.style(r), "direction") == "rtl";
        (own, corner, edges(view, of, "scroll-padding", size), is_rtl)
    }));
    let (own, corner, padding, is_rtl) = found.expect("it had a box");
    let goal = |port: &Port| {
        [0, 1].map(|axis: usize| {
            let (how, own) = (from_side(how[axis], axis == 0 && is_rtl), own[axis]);
            let seen = [
                corner[axis] + padding[axis],
                corner[axis] + port.size[axis].pixels() / port.zoom - padding[axis + 2],
            ];
            Some(port.at[axis].pixels() + aligned(how, own, seen) * port.zoom)
        })
    };
    if let Some(promise) = need!(scroll(s, scroller, goal, behavior)) {
        s.set(PROMISE, promise);
    }
    let next = match scroller == document || is_nearest {
        true => Some(Value::NULL),
        false => need!(asked(s, scroller, |view| Value::object(around(
            view, scroller
        )))),
    };
    s.set(NEXT, next.expect("it is of the document"));
    Next::More
}

/// §6 checkVisibility ( options ), whose members lie in the order of their names.
fn check_visibility(s: &mut Step<'_, '_>) -> Next {
    let r = s.this_node();
    let is = |s: &Step<'_, '_>, i| s.given_field(0, i) == Value::TRUE;
    let asks_opacity = is(s, 0) || is(s, 3);
    let asks_visibility = is(s, 1) || is(s, 4);
    let asks_auto = is(s, 2);
    let seen = need!(asked_with(s, r, |view, faces| {
        let mut around = std::iter::once(r).chain(view.around(r));
        let is_hidden = |of: Ref<Node>| {
            let style = view.style(of);
            let contents = word(&style, "content-visibility");
            let is_none = style
                .named("opacity")
                .number()
                .is_some_and(|(of, _)| of == 0.0);
            of != r && (contents == "hidden" || asks_auto && contents == "auto")
                || asks_opacity && is_none
        };
        let is_seen = !asks_visibility || word(&view.style(r), "visibility") == "visible";
        rects_of(view, r, faces).is_some() && is_seen && !around.any(is_hidden)
    }));
    Next::Return(Value::boolean(seen.unwrap_or(false)))
}

pub const ELEMENT: &[Built] = &[
    steps("getClientRects", 0, |s| {
        let r = s.this_node();
        let all = need!(rects(s, r));
        let all = all.unwrap_or_default();
        Next::Return(geometry::list(s.interpreter, s.mem, &all))
    }),
    steps("getBoundingClientRect", 0, |s| {
        let r = s.this_node();
        let rect = need!(rects(s, r)).map(|all| boxes::around(&all));
        let (home, rect) = (renderer_idl::Home::DOMRect, rect.unwrap_or_default());
        Next::Return(geometry::make(s.interpreter, s.mem, home, rect))
    }),
    steps("checkVisibility", 0, check_visibility),
    steps("scrollIntoView", 2, into_view),
    steps("scroll", 0, |s| scroll_to(s, s.this_node(), false)),
    steps("scrollTo", 0, |s| scroll_to(s, s.this_node(), false)),
    steps("scrollBy", 0, |s| scroll_to(s, s.this_node(), true)),
    attribute_of_steps(
        "scrollLeft",
        |s| scrolled(s, s.this_node(), 0),
        set_scrolled::<0>,
    ),
    attribute_of_steps(
        "scrollTop",
        |s| scrolled(s, s.this_node(), 1),
        set_scrolled::<1>,
    ),
    steps("scrollWidth", 0, scroll_side::<0>),
    steps("scrollHeight", 0, scroll_side::<1>),
    steps("clientLeft", 0, client_corner::<0>),
    steps("clientTop", 0, client_corner::<1>),
    steps("clientWidth", 0, client::<0>),
    steps("clientHeight", 0, client::<1>),
    steps("currentCSSZoom", 0, |s| {
        let r = s.this_node();
        let zoom = need!(asked(s, r, |view| {
            let own = |r| {
                view.style(r)
                    .named("zoom")
                    .number()
                    .map_or(1.0, |own| own.0)
            };
            let all = std::iter::once(r).chain(view.around(r));
            let is_there = view.is_shown(r) || is_drawn(view.mem(), r);
            is_there.then(|| all.map(own).product())
        }));
        Next::Return(Value::number(zoom.flatten().unwrap_or(1.0)))
    }),
];

pub const HTML: &[Built] = &[
    steps("offsetParent", 0, |s| {
        let r = s.this_node();
        let found = need!(asked(s, r, |view| offset_parent(view, r)));
        Next::Return(or_null(found.unwrap_or(Ref::NONE)))
    }),
    steps("offsetLeft", 0, offset::<0>),
    steps("offsetTop", 0, offset::<1>),
    steps("offsetWidth", 0, offset_side::<0>),
    steps("offsetHeight", 0, offset_side::<1>),
];

fn of_window<const AXIS: usize>(s: &mut Step<'_, '_>) -> Next {
    let document = window::document(s.interpreter, s.mem);
    scrolled(s, document, AXIS)
}

fn scroll_window<const IS_BY: bool>(s: &mut Step<'_, '_>) -> Next {
    let document = window::document(s.interpreter, s.mem);
    scroll_to(s, document, IS_BY)
}

pub const WINDOW: &[Built] = &[
    steps("scrollX", 0, of_window::<0>),
    steps("scrollY", 0, of_window::<1>),
    steps("pageXOffset", 0, of_window::<0>),
    steps("pageYOffset", 0, of_window::<1>),
    steps("scroll", 0, scroll_window::<false>),
    steps("scrollTo", 0, scroll_window::<false>),
    steps("scrollBy", 0, scroll_window::<true>),
];

/// A side of what the window shows, without its scroll bars: whole pixels of a frame's, as in Chrome 159.
fn seen_side<const AXIS: usize>(s: &mut Step<'_, '_>) -> Next {
    let document = window::document(s.interpreter, s.mem);
    let own = window::window(s.interpreter, s.mem);
    let own = s.mem.get(own).frame;
    let is_outer = frames::parent(s.mem, own) == own;
    let side = need!(asked(s, document, |view| {
        let side = view.window().size[AXIS];
        match is_outer {
            true => view.pixels(side),
            false => boxes::whole_side(side.pixels() as f32, view.zoom()),
        }
    }));
    let whole = window::sizes(s.interpreter, s.mem).viewport()[AXIS];
    Next::Return(Value::number(side.unwrap_or(whole)))
}

/// §11 VisualViewport of a page that nobody has pinched: it is where the window is.
pub const VIEWPORT: &[Built] = &[
    does("offsetLeft", |_| Ok(Value::int(0))),
    does("offsetTop", |_| Ok(Value::int(0))),
    steps("pageLeft", 0, of_window::<0>),
    steps("pageTop", 0, of_window::<1>),
    steps("width", 0, seen_side::<0>),
    steps("height", 0, seen_side::<1>),
    does("scale", |_| Ok(Value::int(1))),
];

pub const DOCUMENT: &[Built] = &[does("scrollingElement", |call| {
    let document = call.this_node();
    let is_quirky = call.mem.get(document).has(renderer_dom::flag::QUIRKS);
    Ok(or_null(match is_quirky {
        true => document::body(call.mem, document),
        false => node::document_element(call.mem, document),
    }))
})];

/// §8 `x` and `y` of an image, which Chrome 159 has in whole pixels of the screen at any zoom.
pub fn image_at<const AXIS: usize>(s: &mut Step<'_, '_>) -> Next {
    let r = s.this_node();
    let found = need!(asked(s, r, |view| {
        let first = view.resting_rects(r).first().copied();
        LayoutUnit::of(first.unwrap_or_default()[AXIS] as f32)
    }));
    Next::Return(Value::number(found.unwrap_or_default().floor().pixels()))
}

/// The corner of an element's content box in the window.
pub fn content_corner(s: &mut Step<'_, '_>, r: Ref<Node>) -> Early<Option<[f64; 2]>> {
    let found = asked(s, r, |view| {
        let own = view.own(r)?;
        let (at, border) = (view.rect(r), corner(own.style));
        let [top, _, _, left] = own.fragment.padding;
        let inner = [border[0] + left, border[1] + top];
        Some([0, 1].map(|axis| at[axis] + view.pixels(inner[axis])))
    })?;
    Ok(found.flatten())
}

/// Where a point of the window is in an element's content box, through what turns it.
pub fn in_content(s: &mut Step<'_, '_>, r: Ref<Node>, at: [f64; 2]) -> Early<Option<[f64; 2]>> {
    let mut looked = Work::new(u32::MAX);
    let found = asked(s, r, |view| {
        let own = view.own(r)?;
        let border = corner(own.style);
        let [top, _, _, left] = own.fragment.padding;
        let inner = [border[0] + left, border[1] + top];
        view.in_box(r, at, &mut looked)
            .map(|at| [0, 1].map(|axis: usize| at[axis] - view.pixels(inner[axis])))
    })?;
    s.work.charge(looked.charged());
    Ok(found.flatten())
}

/// The corner of an element's padding box in the window, or of the box around the line that an element without one is in.
///
/// Residual: not covered are a line beside blocks, which Chrome 159 counts from the anonymous box around it, and the border of an element in a
/// line. The diff that names anonymous boxes builds both. Absence shows as: an `offsetX` in a line that is greater than Chrome's by what is
/// between the two boxes.
pub fn padding_corner(s: &mut Step<'_, '_>, r: Ref<Node>) -> Early<Option<[f64; 2]>> {
    let found = asked(s, r, |view| {
        if !view.is_shown(r) {
            return None;
        }
        if let Some(own) = view.own(r) {
            let (at, border) = (view.rect(r), corner(own.style));
            return Some([0, 1].map(|axis| at[axis] + view.pixels(border[axis])));
        }
        let mut around = view.around(r);
        let around = around.find(|r| view.own(*r).is_some())?;
        let at = view.rect(around);
        Some([at[0], at[1]])
    })?;
    Ok(found.flatten())
}

/// cssom-view-1 §8 Extensions to the Range Interface: the boxes of the elements that are all in the range, and the places of its texts, in the
/// order of the document. An element in one of those is not told of again, and its texts are.
pub fn range_rects(s: &mut Step<'_, '_>, [start, end]: [Point; 2]) -> Early<Vec<Rect>> {
    let mut count = 0;
    let found = asked_with_faces(s, start.0, |view, advances| {
        let mem = view.mem();
        let around = |r: Ref<Node>| std::iter::successors(Some(r), |r| mem.get(*r).parent().some());
        let ends: HashSet<Ref<Node>> = around(start.0).chain(around(end.0)).collect();
        let behind = |r: Ref<Node>| around(r).find_map(|r| mem.get(r).next().some());
        let child = |(r, at): Point| match mem.get(r).has_children() {
            true => dom::children(mem, r).nth(at as usize),
            false => None,
        };
        let is_data = |r: Ref<Node>| !mem.get(r).has_children();
        let first = match child(start) {
            Some(child) => Some(child),
            None if is_data(start.0) || start.1 == 0 => Some(start.0),
            None => behind(start.0),
        };
        let last = child(end).or_else(|| behind(end.0));
        let mut whole: HashSet<Ref<Node>> = HashSet::new();
        let (mut all, corner) = (Vec::new(), view.window().at);
        let mut next = first;
        while let Some(r) = next.filter(|_| next != last) {
            let node = mem.get(r);
            let is_inner = whole.contains(&node.parent());
            if node.is_a(Kind::Element) && (is_inner || !ends.contains(&r)) {
                whole.insert(r);
                if !is_inner {
                    all.extend(view.rects(r));
                }
            } else if matches!(node.kind(), Kind::Text | Kind::CDataSection) {
                let from = if r == start.0 { start.1 } else { 0 };
                let to = if r == end.0 { end.1 } else { u32::MAX };
                let texts = view.laid().text_rects(r, [from, to], corner, advances);
                let texts = texts.into_iter();
                all.extend(texts.map(|rect| rect.map(|side| side / view.zoom())));
            }
            count += 1;
            next = dom::after(mem, Ref::NONE, r).map(|next| next.0);
        }
        all
    });
    s.work.charge(count);
    Ok(found?.unwrap_or_default())
}

/// The corner on the page of the box that `MouseEvent.layerX` of an event for this node counts from, if there is one.
pub fn layer_corner(s: &mut Step<'_, '_>, r: Ref<Node>) -> Early<Option<[f64; 2]>> {
    let is_document = s.mem.get(r).is_a(Kind::Document);
    let found = asked(s, r, |view| {
        let scrolled = view.window().at.map(|side| view.pixels(side));
        if is_document {
            return Some(scrolled);
        }
        if !view.is_shown(r) {
            return None;
        }
        let is_layer = |r: &Ref<Node>| {
            let style = view.style(*r);
            let position = word(&style, "position");
            let mut above = view.around(*r).map(|r| view.style(r));
            let above = above.find(|style| word(style, "display") != "contents");
            let is_item = above.is_some_and(|style| {
                let display = word(&style, "display");
                display.contains("flex") || display.contains("grid")
            });
            let has_level = position != "static" || is_item;
            let is_out = matches!(position, "fixed" | "sticky");
            let level = stacks(view.laid().store, &style, has_level, is_out);
            position != "static" || level.is_some()
        };
        let own = |r| std::iter::once(r).chain(view.around(r));
        let layer = own(r).filter(|r| view.is_shown(*r)).find(is_layer)?;
        // Chrome 159 counts one in a line from the box around the line.
        let at = view.rect(own(layer).find(|r| view.own(*r).is_some())?);
        Some([0, 1].map(|axis| at[axis] + scrolled[axis]))
    })?;
    Ok(found.flatten())
}

/// How wide or high what an image shows is on the page, if it has a box.
pub fn image_side(s: &mut Step<'_, '_>, axis: usize) -> Early<Option<f64>> {
    let r = s.this_node();
    let found = asked(s, r, |view| {
        view.own(r).map(|own| {
            let [top, right, bottom, left] = own.style.border;
            let around = match axis {
                0 => left + right + own.fragment.padding[1] + own.fragment.padding[3],
                _ => top + bottom + own.fragment.padding[0] + own.fragment.padding[2],
            };
            view.own_pixels(r, own.area[1][axis] - around).round()
        })
    })?;
    Ok(found.flatten())
}
