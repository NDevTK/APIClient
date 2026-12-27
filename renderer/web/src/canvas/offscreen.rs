//! HTML §4.12.5.3 The OffscreenCanvas interface: a canvas that is no element. Its contexts are those of an element's, over the same acts.
//!
//! Residual. Not covered: one that shows in a page, which `transferControlToOffscreen()` gives. The next diff builds: the element's picture
//! by the acts of the canvas that has its control, in the frame behind them. Absence shows as: an element without that member.

use super::{Context, bitmap, file, number_of, resized};
use crate::given::Given;
use crate::member::{self, Built, NEW, does, steps};
use crate::node::document_element;
use crate::state::States;
use crate::{exception, platform, tasks, window, worker};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Machine, Next, Step};
use renderer_js::object::{Object, ObjectValue, Row};

/// The cells of its `Row`: its size, whether it went to somewhere else, and its "inherited direction".
const WIDTH: u32 = 0;
const IS_DETACHED: u32 = 2;
const IS_RTL: u32 = 3;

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
    for at in [WIDTH, WIDTH + 1, IS_RTL] {
        let v = cell(mem, from, at);
        set(mem, to, at, v);
    }
    for (at, v) in [
        (WIDTH, Value::int(0)),
        (WIDTH + 1, Value::int(0)),
        (IS_DETACHED, Value::TRUE),
    ] {
        set(mem, from, at, v);
    }
}
