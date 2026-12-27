//! HTML §7.4.6.4 Scrolling to a fragment, and the end of §7.4.6.2 "update document for history step application", which it follows.
//!
//! Residual. Not covered: a place that the window was scrolled to in a document that a traversal loads again, and css-scroll-anchoring-1.
//! The next diffs build: the first with the scroll positions in the entry of the visit, the second in `layout`. Absence shows as: a page
//! that is at its top behind Back, and text that jumps where something above it grows.

use crate::element;
use crate::focus::{self, SCROLLS};
use crate::frames;
use crate::loading;
use crate::member::web;
use crate::rendering;
use crate::state::States;
use crate::tasks;
use crate::{details, event, history, view, window};
use renderer_content::store::Name;
use renderer_dom::fragment as kept;
use renderer_dom::node::{self, Node};
use renderer_dom::shadow::{self, Fold};
use renderer_dom::{Kind, QName, Tree, attributes};
use renderer_heap::{Ref, Value};
use renderer_idl::Home;
use renderer_js::machine::{A, B, C, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::ObjectValue;
use renderer_js::operate;
use renderer_js::realm::Intrinsic;
use renderer_js::store::Store;
use url::{Url, percent};

/// Why the document has another address, or a target for the first time.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Why {
    /// The document was read to its end.
    Loads,
    Navigates,
    /// It goes to an entry of the session history, whose place it had.
    Traverses,
    /// The same, or a fragment, where a script intercepted the navigation: nothing is scrolled yet.
    Waits,
    /// What a script made of a navigation is there, which begins at the top.
    Arrives,
}

/// How many nodes are looked at in one step.
const PIECE: usize = 256;

/// What an element may be the target by: the fragment or what it is decoded, and an `id` or, of an `a`, a `name`.
fn asked(store: &Store, fragment: &str, nth: usize) -> (Name, QName, bool) {
    let is_name = nth % 2 == 1;
    let text = match nth < 2 {
        true => fragment.to_owned(),
        false => percent::text_of(percent::decode(fragment.as_bytes(), false)),
    };
    let by = if is_name {
        Name::NAME
    } else {
        store.name("id")
    };
    (store.name(&text), QName::plain(by), is_name)
}

/// The task of a document that was read, or what stands behind a change of its address. `A`: the `popstate` that is told of first, or a
/// hole. `B`: the bits of `target` for the events. `C`: a `Why`.
///
/// Chrome 159 gives the focus before it scrolls, and keeps it where a fragment names nothing or the top.
pub fn applied(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    /// The node that was looked at last, and which way of `asked` it is; then the target.
    const AT: usize = OWN + 1;
    const WAY: usize = OWN + 2;
    /// What of the target and those around it was revealed last.
    const REVEALED: usize = OWN + 3;
    const BEGINS: i32 = 1;
    const LOOKS: i32 = 2;
    const REVEALS: i32 = 3;
    const MATCHED: i32 = 4;
    const FOCUSES: i32 = 5;
    const SCROLLS_TO: i32 = 6;
    const ENDS: i32 = 7;
    const RESTORES: i32 = 8;
    let store: &Store = s.interpreter.store;
    let document = window::document(s.interpreter, s.mem);
    let why = s.at(C).as_int().expect("a reason");
    let ends = Next::Return(Value::UNDEFINED);
    match s.stage() {
        0 => {
            let (event, outside) = (s.at(A), s.at(B));
            if event == Value::HOLE {
                return s.to(BEGINS);
            }
            let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
            let given = [event, Value::object(global), outside];
            s.run(web(store).dispatch, given, GOT, BEGINS)
        }
        BEGINS if why == Why::Waits as i32 => ends,
        BEGINS => {
            s.set(AT, Value::object(document));
            s.set_number(WAY, 0.0);
            s.to(LOOKS)
        }
        LOOKS => {
            let address = window::visited(s.interpreter, s.mem, "location.href");
            let url = Url::parse(&address, None).expect("a document's address is one");
            let way = s.number(WAY) as usize;
            let fragment = url.fragment().unwrap_or_default();
            let found = |s: &mut Step<'_, '_>, target: Option<Ref<Node>>| {
                kept::set(s.mem, document, target);
                s.set(AT, target.map_or(Value::HOLE, Value::object));
                s.set(REVEALED, s.at(AT));
                let behind = if target.is_some() {
                    REVEALS
                } else {
                    SCROLLS_TO
                };
                s.to(match why == Why::Traverses as i32 {
                    true => RESTORES,
                    false => behind,
                })
            };
            if fragment.is_empty() {
                // One without a fragment names nothing, and an empty one the top.
                return match url.fragment() {
                    None if why == Why::Loads as i32 || why == Why::Navigates as i32 => {
                        kept::set(s.mem, document, None);
                        ends
                    }
                    _ => found(s, None),
                };
            }
            if way == 4 {
                let is_top = percent::text_of(percent::decode(fragment.as_bytes(), false));
                if !is_top.eq_ignore_ascii_case("top") && why != Why::Traverses as i32 {
                    kept::set(s.mem, document, None);
                    return ends;
                }
                return found(s, None);
            }
            let (text, by, is_name) = asked(store, fragment, way);
            let mut at = s.object(AT);
            if text != Name::EMPTY && node::has_name(store, s.mem, document, text) {
                for _ in 0..PIECE {
                    let Some((next, _)) = node::after(s.mem, document, at) else {
                        s.set_number(WAY, (way + 1) as f64);
                        s.set(AT, Value::object(document));
                        return Next::More;
                    };
                    at = next;
                    let states = States { store, mem: s.mem };
                    if !s.mem.get(at).is_a(Kind::Element) || is_name && !states.is_one(at, &["a"]) {
                        continue;
                    }
                    let of = attributes::get(s.mem, at, by);
                    let is_it = |of| operate::strictly_equal(store, s.mem, of, Value::name(text.0));
                    if of.is_some_and(is_it) {
                        return found(s, Some(at));
                    }
                }
                s.work.charge(PIECE as u64);
                s.set(AT, Value::object(at));
                return Next::More;
            }
            s.set_number(WAY, (way + 1) as f64);
            Next::More
        }
        RESTORES => {
            let place = history::place(s.interpreter, s.mem);
            let Some(place) = place else {
                return ends;
            };
            need!(view::go_to(s, place, "instant"));
            // Chrome 159 goes to the fragment as well the first time that a document has a place given back.
            if history::has_restored(s.interpreter, s.mem) || kept::of(s.mem, document).is_none() {
                return ends;
            }
            s.to(REVEALS)
        }
        // §6.1 "ancestor revealing algorithm", from the target outwards. What a listener has changed ends it, and not the rest.
        stage @ (REVEALS | MATCHED) => {
            let r = s.object(REVEALED);
            let states = States { store, mem: s.mem };
            if !node::is_connected(s.mem, r) {
                return s.to(FOCUSES);
            }
            let is_hidden = states.keyword(r, "hidden") == "until-found";
            if stage == REVEALS && is_hidden {
                let flags = event::flag::BUBBLES;
                let new =
                    event::create(s.interpreter, s.mem, Home::Event, "beforematch", flags, &[]);
                let given = [Value::object(new), Value::object(r), s.at(B)];
                return s.run(web(store).dispatch, given, GOT, MATCHED);
            }
            if stage == MATCHED && !is_hidden {
                return s.to(FOCUSES);
            }
            if is_hidden {
                let name = QName::plain(store.name("hidden"));
                element::change_of(s.interpreter, s.mem, r, name, None);
            }
            let Some(above) = shadow::flat_parent(store, s.mem, r) else {
                return s.to(FOCUSES);
            };
            let states = States { store, mem: s.mem };
            // The slot that shows what the element folds.
            let is_folded = shadow::folded_as(s.mem, r) == Some(Fold::Content);
            if is_folded && !states.has(above, "open") {
                details::set_open(s.interpreter, s.mem, above, true);
            }
            if !s.mem.get(above).is_a(Kind::Element) {
                return s.to(FOCUSES);
            }
            s.work.charge(1);
            s.set(REVEALED, Value::object(above));
            s.to(REVEALS)
        }
        FOCUSES => {
            let target = s.object(AT);
            let is_able = need!(focus::is_focusable(s, target));
            let to = if is_able { s.at(AT) } else { Value::HOLE };
            let given = [to, Value::int(SCROLLS)];
            s.run(web(store).refocus, given, GOT, SCROLLS_TO)
        }
        // Chrome 159 scrolls no SVG document in a frame.
        SCROLLS_TO
            if !frames::is_top(s.interpreter, s.mem)
                && loading::is_svg(s.interpreter, s.mem, document) =>
        {
            ends
        }
        SCROLLS_TO => {
            if s.at(AT) == Value::HOLE {
                need!(view::go_to(s, [0.0; 2], "auto"));
                return ends;
            }
            let target = s.object(AT);
            if !node::is_connected(s.mem, target) {
                return ends;
            }
            kept::set_start(s.mem, document, target);
            let given = [s.at(AT), Value::TRUE];
            s.run(web(store).show, given, GOT, ENDS)
        }
        _ => {
            if why == Why::Loads as i32 && !tasks::is_loaded(s.interpreter, s.mem) {
                rendering::set_anchored(s.interpreter, s.mem, true);
            }
            ends
        }
    }
}
