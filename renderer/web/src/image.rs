//! HTML §4.8.3 The img element, and §4.8.4 Images: what one asks for and has the answer of. Its pixels are a decoder's outside of the
//! renderer, whose answer is the size.

use crate::given::Given;
use crate::member::{Act, Built, FACTORY, does, steps, thread, web};
use crate::request::{self, Request, Use, request};
use crate::script::{ask, attribute_of, trimmed};
use crate::{element, exception, platform, tasks, view, window};
use renderer_dom::node::{self, Node};
use renderer_dom::{QName, Tree, attributes};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Machine, Next, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::property;
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// HTML §4.8.4.3.5 "update the image data" of an img element whose attribute `src` was set, or that was made with one.
///
/// Residual. Not covered: `srcset`, `sizes` and the sources of a picture. The next diff builds: the choice among them by the size
/// that layout gives the element. Absence shows as: an image that has no `src` asks for nothing.
pub fn update(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    if mem.get(r).owner() != window::document(interpreter, mem) {
        return;
    }
    let key = thread(interpreter).request;
    // "Abort the image request" for what the element asked before.
    let old = interpreter
        .own_name(mem, r, key)
        .map(|old| request(old.value));
    if let Some(old) = old.filter(|old| mem.get(*old).answer == Value::HOLE) {
        let (all, purpose) = (tasks::of(interpreter, mem), mem.get(old).purpose());
        request::cancel(interpreter, mem, old);
        let of = mem.edit(all);
        of.images -= u32::from(purpose == Use::Image);
    }
    let Some(src) = attribute_of(interpreter, mem, r, "src") else {
        return;
    };
    let store: &Store = interpreter.store;
    if trimmed(store, mem, src).is_empty() {
        let error = Value::name(store.name("error").0);
        let fire = web(store).fire;
        tasks::queue(interpreter, mem, fire, [Value::object(r), error]);
        return;
    }
    if let Some(old) = old {
        // Chrome leaves them pending where the attribute was removed or is empty.
        let decodes = std::mem::take(&mut mem.edit(old).decodes);
        for promise in Vec::from_iter(decodes.iter(mem)) {
            refuse(interpreter, mem, promise);
        }
    }
    let loading = attribute_of(interpreter, mem, r, "loading");
    let is_lazy = loading.is_some_and(|v| trimmed(store, mem, v) == "lazy");
    let purpose = if is_lazy { Use::LazyImage } else { Use::Image };
    if let Some(new) = ask(interpreter, mem, purpose, r, src) {
        platform::keep(interpreter, mem, r, key, request::value(new));
    }
}

/// The request that an image waits for or has the answer of, if it asked.
fn image_request(call: &mut Call<'_, '_>) -> Option<Ref<Request>> {
    let key = thread(call.interpreter).request;
    let this = call.this_node();
    let kept = call.interpreter.own_name(call.mem, this, key)?;
    Some(request(kept.value))
}

/// The width and the height of the image that came for an element. `key`: `Thread::request`.
pub fn size_of(store: &Store, mem: &Mem, r: Ref<Node>, key: Name) -> Option<[f64; 2]> {
    let answer = mem.get(request(property::kept(store, mem, r, key)?)).answer;
    let size = mem.get(answer.as_handle::<{ tag::STATE }, Row>()?).cells;
    let side = |i| size.get(mem, i).and_then(Value::as_number);
    Some([side(0)?, side(1)?])
}

/// The width or the height of the image that came, or 0.
fn natural(call: &mut Call<'_, '_>, i: usize) -> f64 {
    let key = thread(call.interpreter).request;
    let size = size_of(call.interpreter.store, call.mem, call.this_node(), key);
    size.map_or(0.0, |size| size[i])
}

/// HTML §4.8.3, the getters of `width` and `height`: those of its box, or of an image without one what the attribute says or its own.
fn side(s: &mut Step<'_, '_>, name: &str, axis: usize) -> Next {
    let r = s.this_node();
    if let Some(side) = need!(view::image_side(s, axis)) {
        return Next::Return(Value::number(side));
    }
    let given = attribute_of(s.interpreter, s.mem, r, name);
    let given = given.map(|given| trimmed(s.interpreter.store, s.mem, given));
    let digits = given.map(|given| {
        let end = given.find(|c: char| !c.is_ascii_digit());
        given[..end.unwrap_or(given.len())].to_owned()
    });
    let given = digits.and_then(|digits| digits.parse::<f64>().ok());
    let key = thread(s.interpreter).request;
    let own = || size_of(s.interpreter.store, s.mem, r, key).map_or(0.0, |size| size[axis]);
    Next::Return(Value::number(given.unwrap_or_else(own)))
}

fn set_side(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    let (this, given) = (call.this_node(), call.given(0));
    let given = given.as_number().filter(|given| *given <= 2147483647.0);
    let text = renderer_js::operate::to_text(call.mem, Value::number(given.unwrap_or(0.0)));
    let name = QName::plain(call.store().name(name));
    element::change(call, this, name, Some(text));
    Ok(Value::UNDEFINED)
}

/// The microtask of decode() for the promise in `A`: `B` is the request that the image had when it was asked, or a hole. An image whose
/// `src` is set behind the call has a request of its own only from then on, and Chrome refuses the promise too. `C` is true for the
/// task that tells of the answer.
///
/// An image of vectors and one of pixels are both decoded where their answer came, so what is left is to tell of it.
pub fn decode(s: &mut Step<'_, '_>) -> Next {
    let promise = s.at(A);
    let asked = (s.at(B) != Value::HOLE).then(|| request(s.at(B)));
    match asked.map(|asked| (asked, s.mem.get(asked).answer)) {
        Some((asked, Value::HOLE)) => {
            let decodes = s.mem.get(asked).decodes.push(s.mem, promise);
            s.mem.edit(asked).decodes = decodes;
            Next::Return(Value::UNDEFINED)
        }
        None | Some((_, Value::NULL | Value::FALSE)) => {
            let error = undecoded(s.interpreter, s.mem);
            s.run_last(Machine::Settle, [promise, error, Value::TRUE])
        }
        Some(_) if s.at(C) == Value::TRUE => {
            s.run_last(Machine::Settle, [promise, Value::UNDEFINED, Value::FALSE])
        }
        Some((asked, _)) => {
            let given = [promise, request::value(asked), Value::TRUE];
            tasks::queue(s.interpreter, s.mem, web(s.interpreter.store).decode, given);
            Next::Return(Value::UNDEFINED)
        }
    }
}

fn undecoded(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Value {
    let message = "The source image cannot be decoded.";
    Value::object(exception::object(
        interpreter,
        mem,
        "EncodingError",
        message,
    ))
}

fn refuse(interpreter: &mut Interpreter<'_>, mem: &mut Mem, promise: Value) {
    let error = undecoded(interpreter, mem);
    interpreter.queue_machine(mem, Machine::Settle, [promise, error, Value::TRUE]);
}

/// The request was answered: its promises are settled ahead of the event, as Chrome has it.
pub fn answered(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let decodes = std::mem::take(&mut mem.edit(r).decodes);
    for promise in Vec::from_iter(decodes.iter(mem)) {
        let given = [promise, request::value(r), Value::TRUE];
        tasks::queue(interpreter, mem, web(interpreter.store).decode, given);
    }
}

/// The members of an img element that do not reflect, and `Image`.
pub const MEMBERS: &[Built] = &[
    does(FACTORY, |call| {
        let (store, document) = (
            call.interpreter.store,
            window::document(call.interpreter, call.mem),
        );
        let name = QName::html(Name::IMG);
        let r = node::element(store, call.mem, document, name, Ref::NONE, 0);
        for (i, name) in ["width", "height"].into_iter().enumerate() {
            if call.given(i) != Value::HOLE {
                let text = renderer_js::operate::to_text(call.mem, call.given(i));
                let name = QName::plain(call.store().name(name));
                attributes::set(store, call.mem, r, name, text);
            }
        }
        platform::made(call, r)
    }),
    Built {
        name: "width",
        does: Act::Steps(0, |s| side(s, "width", 0)),
        sets: Some(Act::Now(|call| set_side(call, "width"))),
    },
    Built {
        name: "height",
        does: Act::Steps(0, |s| side(s, "height", 1)),
        sets: Some(Act::Now(|call| set_side(call, "height"))),
    },
    steps("x", 0, view::image_at::<0>),
    steps("y", 0, view::image_at::<1>),
    does("naturalWidth", |call| Ok(Value::number(natural(call, 0)))),
    does("naturalHeight", |call| Ok(Value::number(natural(call, 1)))),
    does("decode", |call| {
        let promise = call.interpreter.new_promise(call.mem);
        let asked = image_request(call).map_or(Value::HOLE, request::value);
        let decode = web(call.interpreter.store).decode;
        (call.interpreter).queue_machine(call.mem, decode, [promise, asked]);
        Ok(promise)
    }),
    does("complete", |call| {
        let this = call.this_node();
        let src = attribute_of(call.interpreter, call.mem, this, "src");
        let is_empty = src.is_none_or(|src| text::len(call.interpreter.store, call.mem, src) == 0);
        let asked = image_request(call);
        let is_there = asked.is_some_and(|asked| call.mem.get(asked).answer != Value::HOLE);
        Ok(Value::boolean(is_empty || is_there))
    }),
];
