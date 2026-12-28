//! Pointer Events 4 §9 Pointer capture: an element that a script has the pointer sent to, wherever that is, until its buttons are up.
//!
//! A document in a frame whose container another renderer has says that it has all that the pointer does, and the zone gives it that: Chrome 159's
//! `RenderWidgetHostInputEventRouter::SetMouseCaptureTarget`.

use crate::exception;
use crate::frames;
use crate::given::Given;
use crate::member::{Built, does};
use crate::visit::{Happened, happened};
use renderer_dom::Tree;
use renderer_dom::node::{self, Node};
use renderer_dom::pointed;
use renderer_heap::{Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::machine::Step;

/// The number of the mouse, which is the one pointer that there is.
pub const MOUSE: i32 = 1;

fn is_there(call: &mut Call<'_, '_>) -> Result<Ref<Node>, Stop> {
    match call.given(0).as_number() == Some(MOUSE.into()) {
        true => Ok(call.this_node()),
        false => {
            let why = "No active pointer with the given id is found.";
            Err(exception::throw(call, "NotFoundError", why))
        }
    }
}

pub const ELEMENT: &[Built] = &[
    does("setPointerCapture", |call| {
        let r = is_there(call)?;
        if !node::is_connected(call.mem, r) {
            // Chrome 159 says no more of it.
            let why = "InvalidStateError";
            return Err(exception::throw(call, "InvalidStateError", why));
        }
        let document = call.mem.get(r).owner();
        // §9.1: without a button down nothing comes of it.
        if pointed::of(call.mem, document).is_some_and(|of| of.buttons != 0) {
            pointed::edit(call.mem, document).asks = r;
        }
        Ok(Value::UNDEFINED)
    }),
    does("releasePointerCapture", |call| {
        let r = is_there(call)?;
        if has(call.mem, r) {
            let document = call.mem.get(r).owner();
            pointed::edit(call.mem, document).asks = Ref::NONE;
        }
        Ok(Value::UNDEFINED)
    }),
    does("hasPointerCapture", |call| {
        let is_it = call.given(0).as_number() == Some(MOUSE.into());
        Ok(Value::boolean(is_it && has(call.mem, call.this_node())))
    }),
];

/// §9.3, which goes by the "pending pointer capture target override".
fn has(mem: &Mem, r: Ref<Node>) -> bool {
    let of = pointed::of(mem, mem.get(r).owner());
    of.is_some_and(|of| of.asks == r)
}

/// What §9.4 "Process pending pointer capture" does before an event of the pointer: who loses it, who gets it, and who has it from now on.
#[derive(Clone, Copy, Default)]
pub struct Passes {
    pub loses: Option<Ref<Node>>,
    pub gets: Option<Ref<Node>>,
    pub has: Option<Ref<Node>>,
}

/// `is_down`: whether a button is down, or goes up with this event.
pub fn passes(mem: &Mem, document: Ref<Node>, is_down: bool) -> Passes {
    let Some(of) = pointed::of(mem, document) else {
        return Passes::default();
    };
    let stands = |r: &Ref<Node>| node::is_connected(mem, *r) && mem.get(*r).owner() == document;
    let had = of.holds.some();
    let has = of.asks.some().filter(stands).filter(|_| is_down);
    let is_other = had != has;
    Passes {
        // One that left the document cannot hear of it.
        loses: (had.filter(|_| is_other)).map(|had| if stands(&had) { had } else { document }),
        gets: has.filter(|_| is_other),
        has,
    }
}

/// The document hears of an act with these buttons, of which the pointer is sent there.
pub fn takes(mem: &mut Mem, document: Ref<Node>, passes: Passes, buttons: u32) {
    let of = pointed::edit(mem, document);
    let own = passes.has.unwrap_or(Ref::NONE);
    (of.asks, of.holds, of.buttons) = (own, own, buttons);
}

/// Whether the document has all that the pointer does until its last button is up. Who runs the page hears of it where that is said anew.
pub fn all(s: &mut Step<'_, '_>, document: Ref<Node>, is: bool) {
    let of = pointed::edit(s.mem, document);
    let was = std::mem::replace(&mut of.has_all, is.into());
    if is_framed(s) && was != u32::from(is) {
        happened(s.interpreter, s.mem, || Happened::Captures(is));
    }
}

/// A button went down in the document, which the page leaves to the browser. The one of a tab gets nothing by that: Chrome 159's
/// `EventHandler::HandleMousePressEvent`.
pub fn presses(s: &mut Step<'_, '_>, document: Ref<Node>) {
    if is_framed(s) {
        all(s, document, true);
    }
}

fn is_framed(s: &Step<'_, '_>) -> bool {
    let own = s.mem.get(frames::current(s.interpreter, s.mem));
    !own.element.is_none() || !own.outer.is_none()
}

/// §9.5 "Implicit release of pointer capture": its last button went up.
pub fn ends(mem: &mut Mem, document: Ref<Node>) {
    let of = pointed::edit(mem, document);
    (of.asks, of.holds) = (Ref::NONE, Ref::NONE);
}
