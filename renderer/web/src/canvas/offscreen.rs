//! HTML §4.12.5.3 The OffscreenCanvas interface: a canvas that is no element. Its contexts are those of an element's, over the same acts.
//!
//! One that has the control of an element, its "placeholder canvas element", commits its picture to it with the frame that comes next in
//! the event loop of who draws, be it a worker's.

use super::{Context, acts, bitmap, file, number_of, resized};
use crate::element::change_of;
use crate::given::Given;
use crate::member::{self, Built, NEW, does, steps, web};
use crate::node::document_element;
use crate::state::States;
use crate::tasks::{self, FRAME};
use crate::{exception, platform, window, worker};
use renderer_dom::QName;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::realm::realm_value;
use renderer_js::text;

/// The cells of its `Row`: its size, whether it went to somewhere else, its "inherited direction", its placeholder canvas element or a hole
/// with the realm of that, and whether the task waits that commits to it.
const WIDTH: u32 = 0;
const IS_DETACHED: u32 = 2;
const IS_RTL: u32 = 3;
const PLACEHOLDER: u32 = 4;
const REALM: u32 = 5;
const IS_DRAWN: u32 = 6;

fn cell(mem: &Mem, of: Ref<Object>, at: u32) -> Value {
    let cells = mem.get(Row::at(platform::state(mem, of))).cells;
    cells.get(mem, at).expect("it has each of its cells")
}

fn set(mem: &mut Mem, of: Ref<Object>, at: u32, v: Value) {
    let cells = mem.get(Row::at(platform::state(mem, of))).cells;
    cells.set(mem, at, v);
}

fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    size: [Value; 2],
    is_rtl: Value,
) -> Ref<Object> {
    let cells = size.into_iter().chain([Value::FALSE, is_rtl]);
    let cells = cells.chain([Value::HOLE, Value::HOLE, Value::FALSE]);
    let cells = List::default().extend(mem, cells);
    let state = Row::value(Row::of(mem, cells));
    platform::make(interpreter, mem, Home::OffscreenCanvas, state)
}

/// "The new OffscreenCanvas(width, height) constructor steps".
fn new(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let mut size = [Value::HOLE; 2];
    for (at, side) in size.iter_mut().enumerate() {
        let v = call.given(at);
        *side = call.known(v)?;
    }
    let is_worker = worker::of_realm(call.mem, call.interpreter.realm).is_some();
    let document = window::document(call.interpreter, call.mem);
    let root = document_element(call.mem, document).some();
    let states = States {
        store: call.interpreter.store,
        mem: call.mem,
    };
    let is_rtl = !is_worker && root.is_some_and(|root| states.goes_left(root));
    let r = make(call.interpreter, call.mem, size, Value::boolean(is_rtl));
    platform::made(call, r)
}

/// How large it says that it is, as far as a canvas may have pixels.
pub fn sides(mem: &Mem, of: Ref<Object>) -> [i32; 2] {
    let side = |axis: u32| number_of(cell(mem, of, WIDTH + axis)).min(i32::MAX.into()) as i32;
    [side(0), side(1)]
}

pub fn is_detached(mem: &Mem, of: Ref<Object>) -> bool {
    cell(mem, of, IS_DETACHED) == Value::TRUE
}

pub fn is_rtl(mem: &Mem, of: Ref<Object>) -> bool {
    cell(mem, of, IS_RTL) == Value::TRUE
}

fn side<const AXIS: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    Ok(cell(call.mem, call.this_node(), WIDTH + AXIS))
}

fn set_side<const AXIS: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (this, v) = (call.this_node(), call.given(0));
    let v = call.known(v)?;
    set(call.mem, this, WIDTH + AXIS, v);
    let context = super::kept(call.interpreter, call.mem, this);
    if let Some(context) = context.filter(|of| super::of_plane(call.mem, *of)) {
        resized(call.interpreter, call.mem, context);
    }
    Ok(Value::UNDEFINED)
}

/// "The transferToImageBitmap() method".
fn to_bitmap(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let this = s.this_node();
    let context = super::kept(s.interpreter, s.mem, this);
    let why = match context {
        _ if is_detached(s.mem, this) => {
            "Cannot transfer an ImageBitmap from a detached OffscreenCanvas"
        }
        None => "Cannot transfer an ImageBitmap from an OffscreenCanvas with no context",
        Some(context) => return Ok(Value::object(taken(s, context)?)),
    };
    Err(exception::next(s, "InvalidStateError", why))
}

fn taken(s: &mut Step<'_, '_>, context: Ref<Context>) -> Result<Ref<Object>, Next> {
    if super::size(s.mem, context).contains(&0) {
        let why = "ImageBitmap construction failed";
        return Err(exception::next(s, "UnknownError", why));
    }
    let of = super::picture::of_context(s.mem, context);
    let is_tainted = s.mem.get(context).is_tainted != 0;
    super::clear(s.interpreter.store, s.mem, context);
    Ok(bitmap::make(s.interpreter, s.mem, of, is_tainted))
}

/// "The convertToBlob(options) method steps".
fn to_blob(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    const TYPE: u32 = 1;
    let this = s.this_node();
    let context = super::kept(s.interpreter, s.mem, this);
    let refused = match context {
        _ if is_detached(s.mem, this) => {
            Some(("InvalidStateError", "OffscreenCanvas object is detached."))
        }
        _ if sides(s.mem, this).contains(&0) => {
            Some(("IndexSizeError", "The size of the OffscreenCanvas is zero."))
        }
        None => Some((
            "InvalidStateError",
            "The OffscreenCanvas has no rendering context.",
        )),
        Some(context) if s.mem.get(context).is_tainted != 0 => Some((
            "SecurityError",
            "Tainted OffscreenCanvas may not be exported.",
        )),
        Some(_) => None,
    };
    if let Some((name, why)) = refused {
        return Err(exception::next(s, name, why));
    }
    let kind = s.given_field(0, TYPE);
    let promise = s.interpreter.new_promise(s.mem);
    let given = match file(s, kind)? {
        Some(file) => [promise, super::blob_of(s, &file), Value::FALSE],
        // One of more pixels than a canvas may have.
        None => {
            let why = "Encoding of the source image has failed.";
            let error = exception::object(s.interpreter, s.mem, "EncodingError", why);
            [promise, Value::object(error), Value::TRUE]
        }
    };
    tasks::queue(s.interpreter, s.mem, Machine::Settle, given);
    Ok(promise)
}

/// "The transferControlToOffscreen() method".
pub fn control(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let element = call.this_node();
    if let Some(context) = super::kept(call.interpreter, call.mem, element) {
        let why = match call.mem.get(context).object {
            Value::HOLE => "Cannot transfer control from a canvas for more than one time.",
            _ => "Cannot transfer control from a canvas that has a rendering context.",
        };
        return Err(exception::throw(call, "InvalidStateError", why));
    }
    let states = States {
        store: call.interpreter.store,
        mem: call.mem,
    };
    let is_rtl = Value::boolean(states.goes_left(element));
    let size = super::sides_of(call.interpreter.store, call.mem, element);
    super::keeps(call.interpreter, call.mem, element, super::drawn_size(size));
    let r = make(call.interpreter, call.mem, size.map(Value::int), is_rtl);
    set(call.mem, r, PLACEHOLDER, Value::object(element));
    set(call.mem, r, REALM, realm_value(call.interpreter.realm));
    Ok(Value::object(r))
}

/// Something was drawn on it.
pub fn drew(interpreter: &Interpreter<'_>, mem: &mut Mem, of: Ref<Object>) {
    if cell(mem, of, PLACEHOLDER) == Value::HOLE || cell(mem, of, IS_DRAWN) == Value::TRUE {
        return;
    }
    set(mem, of, IS_DRAWN, Value::TRUE);
    let now = tasks::now(interpreter, mem);
    // As `rendering::ask_at` has the next frame.
    let due = ((now / FRAME + 0.01).floor() + 1.0) * FRAME;
    let machine = web(interpreter.store).canvas_commits;
    tasks::queue_later(interpreter, mem, machine, [Value::object(of)], due - now);
}

/// §8.1.7.3 "update the rendering": "for each OffscreenCanvas object that has a placeholder canvas element, commit".
pub fn commits(s: &mut Step<'_, '_>) -> Next {
    let of = s.object(A);
    if s.stage() != 0 {
        return Next::Return(Value::UNDEFINED);
    }
    set(s.mem, of, IS_DRAWN, Value::FALSE);
    let (element, realm) = (cell(s.mem, of, PLACEHOLDER), cell(s.mem, of, REALM));
    let context = super::kept(s.interpreter, s.mem, of).expect("something was drawn on it");
    let shown = super::picture::of_context(s.mem, context);
    let is_tainted = Value::boolean(s.mem.get(context).is_tainted != 0);
    let cells = List::default().extend(s.mem, [shown, is_tainted]);
    let shown = Row::value(Row::of(s.mem, cells));
    let machine = Value::int(web(s.interpreter.store).placeholder.number());
    s.run(Machine::InRealm, [realm, machine, element, shown], OWN, 1)
}

/// Has an element show what was committed, in its own realm: as in Chrome 159 its attributes say how large that is.
pub fn placeholder(s: &mut Step<'_, '_>) -> Next {
    let element = s.object(A);
    let cells = s.mem.get(s.row(B)).cells;
    let get = |mem: &Mem, at: u32| cells.get(mem, at).expect("it has both");
    let (shown, is_tainted) = (get(s.mem, 0), get(s.mem, 1));
    let size = super::picture::size(s.mem, shown);
    let store = s.interpreter.store;
    if super::sides_of(store, s.mem, element) != size {
        for (name, side) in ["width", "height"].into_iter().zip(size) {
            let (name, text) = (
                QName::plain(store.name(name)),
                text::of_str(s.mem, &side.to_string()),
            );
            change_of(s.interpreter, s.mem, element, name, Some(text));
        }
    }
    let r = super::kept(s.interpreter, s.mem, element).expect("it is one");
    let of = s.mem.edit(r);
    of.size = size.map(|side| side as u32);
    of.is_tainted = (is_tainted == Value::TRUE).into();
    acts::begins(store, s.mem, r, shown);
    window::drew(s.interpreter, s.mem);
    Next::Return(Value::UNDEFINED)
}

pub const OFFSCREEN: &[Built] = &[
    does(NEW, new),
    member::attribute("width", side::<0>, set_side::<0>),
    member::attribute("height", side::<1>, set_side::<1>),
    steps("getContext", 1, super::get_context),
    super::steps("transferToImageBitmap", |s| super::early(to_bitmap(s))),
    super::steps("convertToBlob", |s| super::early(to_blob(s))),
];

/// Of an OffscreenCanvas and an ImageBitmap, which are transferable objects: why it cannot go, by the name of the error and its words.
pub fn stays(
    interpreter: &mut Interpreter<'_>,
    mem: &Mem,
    of: Ref<Object>,
) -> Option<(&'static str, &'static str)> {
    if platform::is_made_as(mem, of, Home::ImageBitmap) {
        return bitmap::shows(mem, of)
            .is_none()
            .then_some(("DataCloneError", bitmap::GONE));
    }
    if is_detached(mem, of) {
        let why = "An OffscreenCanvas could not be transferred because it was detached.";
        return Some(("DataCloneError", why));
    }
    super::kept(interpreter, mem, of).map(|_| {
        let why = "An OffscreenCanvas could not be transferred because it had a rendering context.";
        ("InvalidStateError", why)
    })
}

/// One of the same interface that has nothing yet, in the realm that runs.
pub fn stands_for(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: Ref<Object>,
) -> Ref<Object> {
    match platform::home(mem, of) {
        Some(Home::ImageBitmap) => bitmap::make(interpreter, mem, Value::HOLE, false),
        _ => make(interpreter, mem, [Value::int(0); 2], Value::FALSE),
    }
}

/// "Transfer steps" and "transfer-receiving steps": what one has is the other's, and it has nothing any more.
pub fn moves(mem: &mut Mem, from: Ref<Object>, to: Ref<Object>) {
    if platform::is_made_as(mem, from, Home::ImageBitmap) {
        bitmap::moves(mem, from, to);
        return;
    }
    for at in [WIDTH, WIDTH + 1, IS_RTL, PLACEHOLDER, REALM] {
        let v = cell(mem, from, at);
        set(mem, to, at, v);
    }
    for (at, v) in [
        (WIDTH, Value::int(0)),
        (WIDTH + 1, Value::int(0)),
        (IS_DETACHED, Value::TRUE),
        (PLACEHOLDER, Value::HOLE),
        (REALM, Value::HOLE),
    ] {
        set(mem, from, at, v);
    }
}
