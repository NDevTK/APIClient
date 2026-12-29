//! HTML §6.6.2 "currently focused area of a top-level traversable", as far as it says which window of the page has the focus: that of a frame,
//! or one of another renderer. `focus` has what does so in one document. What Chrome 159 fires, and in which order, was measured with a click,
//! Tab and each way that a script has.

use crate::editing::composition;
use crate::event;
use crate::focus;
use crate::frames::{self, Frame};
use crate::member::web;
use crate::target::OUTSIDE;
use crate::visit::{self, Happened};
use crate::{others, picker, tasks, temporal, window};
use renderer_dom::Tree;
use renderer_dom::focus as kept;
use renderer_dom::node::{self, Node};
use renderer_dom::shadow;
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::ObjectValue;
use renderer_js::realm::{Intrinsic, realm_value};

/// The one that has it, or none where nothing of the page has. Where that is gone, none has it before the person or a script gives it to one,
/// though the keys go to the outermost: Chrome 159's FocusController::FrameDetached.
pub fn focused(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Frame>> {
    let site = mem.get(window::site(interpreter, mem));
    let is_alive = |found: &Ref<Frame>| frames::is_alive(mem, *found);
    site.focus.some().filter(is_alive)
}

/// Whether the focused area of the outermost document is an element of it: one that has the focus, or the container of a frame that has it.
pub fn is_in_page(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let outermost = frames::outermost(interpreter, mem);
    let own = frames::realm_here(mem, outermost).map(|realm| window::of_realm(mem, realm));
    focused(interpreter, mem).is_some_and(|at| at != outermost)
        || own.is_some_and(|own| kept::focused(mem, mem.get(own).document).is_some())
}

/// The one whose document hears the keys, or none where another renderer has it.
pub fn hears_keys(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Frame>> {
    let is_any = mem.get(window::site(interpreter, mem)).focus.some();
    let outermost = is_any.map(|_| frames::outermost(interpreter, mem));
    focused(interpreter, mem).or(outermost)
}

/// The windows from the one that has it on outwards.
fn way<'a>(
    interpreter: &'a Interpreter<'_>,
    mem: &'a Mem,
) -> impl Iterator<Item = Ref<Frame>> + 'a {
    std::iter::successors(focused(interpreter, mem), |at| {
        Some(frames::parent(mem, *at)).filter(|above| above != at)
    })
}

/// In the realm of the document that has the focus, for what goes to that. Who runs the page knows which of its renderers has it.
pub fn in_focused(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    does: impl FnOnce(&mut Interpreter<'_>, &mut Mem),
) {
    let focused = focused(interpreter, mem);
    let realm = focused.and_then(|frame| frames::realm_here(mem, frame));
    let realm = realm.unwrap_or(interpreter.realm);
    frames::within(interpreter, mem, realm, does);
}

/// §6.6.6 "has focus steps" of the document whose realm runs.
pub fn has(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let own = frames::current(interpreter, mem);
    way(interpreter, mem).any(|at| at == own)
}

/// The container in this document or shadow tree by which the focus is in a frame, as `activeElement` has it.
pub fn container(interpreter: &Interpreter<'_>, mem: &Mem, scope: Ref<Node>) -> Option<Ref<Node>> {
    let document = match mem.get(scope).owner() {
        owner if owner.is_none() => scope,
        owner => owner,
    };
    let elements = way(interpreter, mem).filter_map(|at| mem.get(at).element.some());
    let mut elements = elements.filter(|r| mem.get(*r).owner() == document);
    let found = shadow::retarget(mem, elements.next()?, Some(scope));
    (shadow::root_of(mem, found) == scope).then_some(found)
}

/// The window in `A` has the focus from now on, and the one that had it hears that first. `B`: whether what has the focus in the document of
/// that one is to have it no more: where another element gets it, and not where a window does.
pub fn attends(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    let new = frames::at(s.at(A));
    if s.stage() != 0 {
        return gets(s, new);
    }
    let old = focused(s.interpreter, s.mem);
    // The document of a picker has the focus in it while the page keeps its own.
    let is_there = old == Some(new) || picker::is_own(s.interpreter, s.mem);
    if is_there || !frames::is_alive(s.mem, new) {
        return Next::Return(Value::UNDEFINED);
    }
    let is_left = s.at(B) == Value::TRUE;
    moves(s, new, is_left);
    match old.and_then(|old| frames::realm_here(s.mem, old)) {
        Some(realm) => {
            let loses = Value::int(web(s.interpreter.store).loses_focus.number());
            let given = [realm_value(realm), loses, s.at(B)];
            s.run(Machine::InRealm, given, GOT, 1)
        }
        None => gets(s, new),
    }
}

/// Notes who has it, for the other renderers of the page too.
fn moves(s: &mut Step<'_, '_>, new: Ref<Frame>, is_left: bool) {
    let site = window::site(s.interpreter, s.mem);
    s.mem.edit(site).focus = new;
    let window = s.mem.get(new).number;
    visit::happened(s.interpreter, s.mem, || Happened::Focuses {
        window,
        is_left,
    });
}

/// What the window that gets the focus does, where it is of this renderer.
fn gets(s: &mut Step<'_, '_>, new: Ref<Frame>) -> Next {
    match frames::realm_here(s.mem, new) {
        Some(realm) => {
            let gets = Value::int(web(s.interpreter.store).gets_focus.number());
            s.run_last(Machine::InRealm, [realm_value(realm), gets])
        }
        None => Next::Return(Value::UNDEFINED),
    }
}

/// Another renderer says which window has the focus.
pub fn is_moved(interpreter: &mut Interpreter<'_>, mem: &mut Mem, window: u32, is_left: bool) {
    let Some(new) = others::find(interpreter, mem, window) else {
        return;
    };
    let old = focused(interpreter, mem);
    let site = window::site(interpreter, mem);
    mem.edit(site).focus = new;
    if old == Some(new) {
        return;
    }
    for (of, is_old) in [(old, true), (Some(new), false)] {
        let Some(realm) = of.and_then(|of| frames::realm_here(mem, of)) else {
            continue;
        };
        frames::within(interpreter, mem, realm, |interpreter, mem| {
            let web = web(interpreter.store);
            let whole = [Value::boolean(!is_old), Value::TRUE];
            match (is_left, is_old) {
                (false, _) => tasks::queue(interpreter, mem, web.shows_focus, whole),
                (_, true) => tasks::queue(interpreter, mem, web.loses_focus, [Value::TRUE]),
                (_, false) => tasks::queue(interpreter, mem, web.gets_focus, []),
            };
        });
    }
}

/// Tab comes into a window whose container is in another renderer, or goes on behind the container of this one.
pub fn tabbed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, window: u32, is_on: bool) {
    let Some(frame) = others::find(interpreter, mem, window) else {
        return;
    };
    let (realm, from) = match mem.get(frame).element.some() {
        Some(element) => {
            let around = mem.get(element).owner();
            (node::realm_of(mem, around), Value::object(element))
        }
        None => (frames::realm_here(mem, frame), Value::NULL),
    };
    if let Some(realm) = realm {
        let tabs = web(interpreter.store).tabs;
        frames::within(interpreter, mem, realm, |interpreter, mem| {
            tasks::queue(interpreter, mem, tabs, [Value::boolean(is_on), from]);
        });
    }
}

/// `focus` or `blur` at the window whose realm runs.
fn tells(s: &mut Step<'_, '_>, kind: &str) -> Next {
    let global = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
    // A plain Event in Chrome 159, where HTML §6.6.4 "fire a focus event" says a FocusEvent.
    let new = event::create(s.interpreter, s.mem, Home::Event, kind, 0, &[]);
    let given = [Value::object(new), global, Value::int(OUTSIDE)];
    s.run_last(web(s.interpreter.store).dispatch, given)
}

/// The window whose realm runs has the focus no more. `A`: as `B` of `attends`.
pub fn loses(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    if s.stage() == 0 && s.at(A) == Value::TRUE {
        let given = [Value::HOLE, Value::int(0)];
        return s.run(web(s.interpreter.store).refocus, given, GOT, 1);
    }
    tells(s, "blur")
}

/// It has it from now on.
pub fn gains(s: &mut Step<'_, '_>) -> Next {
    tells(s, "focus")
}

/// What has the focus in the document whose realm runs hears that its window gets it, with true in `A`, or loses it. With true in `B` the window
/// hears it behind that.
pub fn shows(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    let page = window::document(s.interpreter, s.mem);
    let is_got = s.at(A) == Value::TRUE;
    let kinds = if is_got {
        ["focus", "focusin"]
    } else {
        ["blur", "focusout"]
    };
    match (s.stage(), kept::focused(s.mem, page)) {
        (0, Some(has)) => focus::tell(s, has, kinds[0], Ref::NONE, GOT, 1),
        (1, Some(has)) => focus::tell(s, has, kinds[1], Ref::NONE, GOT, 2),
        // What is under way is written where the window has the keys no more.
        (2, Some(has)) if !is_got && let Some(over) = composition::leaves(s) => {
            let given = [over, Value::object(has), Value::int(0)];
            s.run(web(s.interpreter.store).dispatch, given, GOT, 3)
        }
        _ if s.at(B) == Value::TRUE => tells(s, kinds[0]),
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// §6.6.6 `window.focus()` of the window in `A`: what has the focus in the document that loses it hears that first, then what has it in
/// this one, and then the windows. `B`: the window whose script asked.
pub fn views(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    let web = web(s.interpreter.store);
    let new = frames::at(s.at(A));
    let shows = Value::int(web.shows_focus.number());
    match s.stage() {
        0 => {
            let old = focused(s.interpreter, s.mem);
            let is_tabs = |of| frames::outermost_of(s.mem, of);
            let is_beside = is_tabs(new) != is_tabs(frames::at(s.at(B)));
            let may = s.mem.get(new).opener == frames::at(s.at(B))
                || window::is_active(s.interpreter, s.mem);
            if old == Some(new) || is_beside && !may {
                return Next::Return(Value::UNDEFINED);
            }
            let Some(realm) = old.and_then(|old| frames::realm_here(s.mem, old)) else {
                return s.to(1);
            };
            let given = [realm_value(realm), shows, Value::FALSE, Value::FALSE];
            s.run(Machine::InRealm, given, GOT, 1)
        }
        1 => match frames::realm_here(s.mem, new) {
            Some(realm) => {
                let given = [realm_value(realm), shows, Value::TRUE, Value::FALSE];
                s.run(Machine::InRealm, given, GOT, 2)
            }
            None => s.to(2),
        },
        // The one that asked says it, since the tab of another comes to the front by that.
        2 => {
            let by = frames::realm_here(s.mem, frames::at(s.at(B)));
            let by = realm_value(by.expect("a script of it asked"));
            let attends = Value::int(web.attends.number());
            let given = [by, attends, s.at(A), Value::FALSE];
            s.run(Machine::InRealm, given, GOT, 3)
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// §6.6.5 "sequential focus navigation" from one document into another. The focus goes on in the document whose realm runs, from the element
/// in `B`, or from its first or its last for null, or from where it is for a hole. `A`: whether it goes on, and not back.
///
/// A frame without a stop has the focus itself, and in Chrome 159 Tab goes past one of another origin (testing/frame_acts_native.mjs).
pub fn tabs(s: &mut Step<'_, '_>) -> Next {
    /// The container whose document was looked at.
    const INSIDE: usize = OWN;
    const GOT: usize = OWN + 1;
    let is_on = s.at(A) == Value::TRUE;
    let web = web(s.interpreter.store);
    if s.stage() != 0 {
        return Next::Return(Value::UNDEFINED);
    }
    let next = need!(focus::next_stop(s, is_on, s.at(B)));
    let own = frames::current(s.interpreter, s.mem);
    if let Some(next) = next {
        let frame = frames::of_element(s.interpreter, s.mem, next);
        let Some(frame) = frame else {
            temporal::enters(s.interpreter.store, s.mem, next, is_on);
            return s.run_last(
                web.refocus,
                [
                    Value::object(next),
                    Value::int(focus::SCROLLS | focus::TABBED),
                ],
            );
        };
        s.set(INSIDE, Value::object(next));
        let tabs = Value::int(web.tabs.number());
        if let Some(realm) = frames::realm_here(s.mem, frame) {
            let given = [realm_value(realm), tabs, s.at(A), Value::NULL];
            return s.run(Machine::InRealm, given, GOT, 1);
        }
        let window = s.mem.get(frame).number;
        visit::happened(s.interpreter, s.mem, || Happened::Tabs { window, is_on });
        return Next::Return(Value::UNDEFINED);
    }
    let element = s.mem.get(own).element.some();
    if s.at(B) == Value::NULL && element.is_some() {
        // Nothing in it can be one.
        return s.run_last(web.attends, [frames::value(own), Value::TRUE]);
    }
    if let Some(element) = element {
        let around = s.mem.get(element).owner();
        let realm = node::realm_of(s.mem, around).expect("a frame is in a window");
        let tabs = Value::int(web.tabs.number());
        let given = [realm_value(realm), tabs, s.at(A), Value::object(element)];
        return s.run_last(Machine::InRealm, given);
    }
    if !frames::is_outermost(s.interpreter, s.mem) {
        let window = s.mem.get(own).number;
        visit::happened(s.interpreter, s.mem, || Happened::Tabs { window, is_on });
        return Next::Return(Value::UNDEFINED);
    }
    s.run_last(web.refocus, [Value::HOLE, Value::int(0)])
}
