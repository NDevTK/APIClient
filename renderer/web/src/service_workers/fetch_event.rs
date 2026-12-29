//! Service Workers §4.6 FetchEvent: a request of a document that the worker serves, and what its listener answers. The head of the answer is said first, and
//! its body behind that as it comes, no further ahead of who takes it than `AHEAD`. Which response is none for the request is Chrome's, with its words
//! (fetch_respond_with_observer.cc, 159.0.8154.112).

use super::does::{AHEAD, Beside, Event, Of, Says};
use super::scope::{self, Extended, Service, extended, flag, says};
use crate::body::{self, Response, Whose};
use crate::caches::of_response;
use crate::event;
use crate::exception;
use crate::given::Given;
use crate::headers::{Guard, Headers};
use crate::member::{Built, steps, web};
use crate::platform;
use crate::referrer;
use crate::request::{self, Filter, How, Request};
use crate::streams::body as stream;
use crate::tasks;
use renderer_base::Text;
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Machine, Next, Step};
use renderer_js::object::{Object, ObjectValue};
use renderer_js::store::Name;
use renderer_js::text;

/// How many bytes of a body are said at once: as many as a message holds, `visit::PIECE` of the messages.
const PIECE: u32 = 1 << 20;

/// The event of a request, and what it waits for.
pub fn comes(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: &Event,
) -> (Ref<Object>, Ref<Extended>) {
    let Event::Fetches {
        number,
        asked,
        client,
        resulting,
        beside,
    } = of
    else {
        unreachable!("who calls looked");
    };
    let store = interpreter.store;
    let named = |of: &str| Value::name(store.name(of).0);
    let address = named(&asked.address);
    let r = Request::new(interpreter, mem, address, asked.how);
    let headers = asked.headers.iter();
    let headers: Vec<(Value, Value)> = headers
        .map(|(name, value)| (named(name), text::of_str(mem, value)))
        .collect();
    let headers = Headers::of_pairs(store, mem, headers.into_iter());
    debug_assert!(
        mem.get(headers).guard() == Guard::Immutable,
        "a script changes nothing of the headers of an event's request"
    );
    let body = asked.body.as_ref().map(|body| {
        let bytes = Text::Latin1(body.clone().into());
        Value::name(store.intern(bytes).0)
    });
    let policy = referrer::given(store, mem, named(asked.policy));
    let new = mem.edit(r);
    (new.method, new.headers) = (named(&asked.method), headers);
    (new.body, new.policy) = (body.unwrap_or(Value::NULL), policy);
    (new.referrer, new.integrity) = (named(&asked.referrer), named(&asked.integrity));
    new.keepalive = asked.keepalive.into();
    new.set_destination(named(&asked.destination));
    new.set_navigation(asked.navigation);
    let ids = [client, resulting].map(|id| named(id));
    event(interpreter, mem, (r, ids), *number, *beside)
}

/// The event of this request, with the ids of its client and of what it brings.
pub fn event(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (r, [client, resulting]): (Ref<Request>, [Value; 2]),
    number: u32,
    beside: Option<Beside>,
) -> (Ref<Object>, Ref<Extended>) {
    let object = platform::make(interpreter, mem, Home::Request, request::value(r));
    let handled = interpreter.new_promise(mem);
    let preload = interpreter.new_promise(mem);
    if beside == Some(Beside::Preload) {
        // Who runs the page sends that of the event: nothing here but its number is of use for that.
        let how = How {
            redirect: How::MANUAL,
            ..mem.get(r).how()
        };
        let ahead = Request::new(interpreter, mem, mem.get(r).address, how);
        let new = mem.edit(ahead);
        (new.promise, new.referrer) = (preload, Value::name(Name::EMPTY.0));
        new.set_ahead_of(number);
        request::send(interpreter, mem, ahead, false);
    } else {
        let settled = [preload, Value::UNDEFINED, Value::FALSE];
        tasks::queue(interpreter, mem, Machine::Settle, settled);
    }
    let given = [
        ("clientId", client),
        ("handled", handled),
        ("preloadResponse", preload),
        ("request", Value::object(object)),
        ("resultingClientId", resulting),
    ];
    let (home, flags) = (Home::FetchEvent, event::flag::CANCELABLE);
    let event = event::create(interpreter, mem, home, "fetch", flags, &given);
    let extended = scope::extends(mem, event, home, number);
    let of = mem.edit(extended);
    (of.request, of.handled) = (r, handled);
    if beside == Some(Beside::Race) {
        of.flags |= flag::RACES;
    }
    (event, extended)
}

pub const FETCH: &[Built] = &[steps("respondWith", 0, |s| {
    let event = s.this_node();
    let of = event::of(s.mem, event);
    s.mem.edit(of).flags |= event::flag::STOPPED | event::flag::STOPPED_NOW;
    let Some(r) = extended(s.mem, event) else {
        return Next::Return(Value::UNDEFINED);
    };
    let flags = s.mem.get(r).flags;
    if flags & flag::DISPATCHES == 0 {
        let why = "The event handler is already finished.";
        return exception::next(s, "InvalidStateError", why);
    }
    if flags & flag::RESPONDS != 0 {
        let why = "respondWith() was already called.";
        return exception::next(s, "InvalidStateError", why);
    }
    s.mem.edit(r).flags |= flag::RESPONDS;
    scope::waits(s.mem, r);
    let promise = s.given(0);
    scope::upon(s, promise, web(s.interpreter.store).service_answers, r);
    Next::Return(Value::UNDEFINED)
})];

/// The worker asks for `r`, made of this object and of nothing beside it: where that is the request of an event which is sent beside that, its reply is the
/// one to this, once.
pub fn asks_for(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, given: Value) {
    let Some(service) = scope::here(interpreter, mem) else {
        return;
    };
    let given = given.as_object().map(|of| platform::state(mem, of));
    let is_it = |event: &Ref<Extended>| {
        let of = mem.get(*event);
        of.flags & flag::RACES != 0 && Some(request::value(of.request)) == given
    };
    let event = {
        let mut all = mem.get(service).events.iter(mem).map(scope::extended_at);
        all.find(is_it)
    };
    if let Some(event) = event {
        let of = mem.edit(event);
        of.flags &= !flag::RACES;
        let number = of.number;
        mem.edit(r).set_ahead_of(number);
    }
}

/// No listener answers it.
pub fn passes(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Extended>,
    is_prevented: bool,
) {
    let number = mem.get(r).number;
    says(interpreter, mem, Says::Passes(number, is_prevented));
    let why = "preventDefault() was called without calling respondWith().";
    is_handled(interpreter, mem, r, is_prevented.then_some(why));
}

/// `FetchEvent.handled` is settled. `why`: what is wrong with the answer.
fn is_handled(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Extended>,
    why: Option<&str>,
) {
    let (promise, request) = (mem.get(r).handled, mem.get(r).request);
    let (with, fails) = match why {
        None => (Value::UNDEFINED, Value::FALSE),
        Some(why) => {
            let address = text::whole(interpreter.store, mem, mem.get(request).address);
            let why = format!(
                "The FetchEvent for \"{address}\" resulted in a network error response: {why}"
            );
            let error = exception::object(interpreter, mem, "NetworkError", &why);
            // Nobody has to hear of it.
            interpreter.handle(mem, promise);
            (Value::object(error), Value::TRUE)
        }
    };
    tasks::queue(interpreter, mem, Machine::Settle, [promise, with, fails]);
}

/// What is wrong with this as the answer to that request, or the response that it is.
fn judged(
    s: &Step<'_, '_>,
    asked: Ref<Request>,
    given: Value,
) -> Result<Ref<Response>, &'static str> {
    let Some(r) = body::response_of(s.interpreter, s.mem, given) else {
        return Err("an object that was not a Response was passed to respondWith().");
    };
    let how = s.mem.get(asked).how();
    let destination = s.mem.get(asked).destination();
    let destination = destination.expect("it came with one");
    let destination = text::whole(s.interpreter.store, s.mem, destination).to_string();
    let is_client =
        how.mode == How::NAVIGATE || ["worker", "sharedworker"].contains(&&destination[..]);
    let of = s.mem.get(r);
    let whose = Whose::Response(r);
    Err(match of.filter() {
        Filter::Error => "the promise was resolved with an error response object.",
        Filter::Cors if how.mode == How::SAME_ORIGIN => {
            "a \"cors\" type response was used for a request whose mode is \"same-origin\"."
        }
        Filter::Opaque if how.mode != How::NO_CORS => {
            "an \"opaque\" response was used for a request whose type is not no-cors"
        }
        Filter::Opaque if is_client => "an \"opaque\" response was used for a client request.",
        Filter::OpaqueRedirect if how.redirect != How::MANUAL => {
            "an \"opaqueredirect\" type response was used for a request whose redirect mode is not \"manual\"."
        }
        _ if of.is_redirected() && how.redirect != How::FOLLOW => {
            "a redirected response was used for a request whose redirect mode is not \"follow\"."
        }
        _ if whose.is_locked(s.mem) => {
            "a Response whose \"body\" is locked cannot be used to respond to a request."
        }
        _ if whose.is_taken(s.mem) => {
            "a Response whose \"bodyUsed\" is \"true\" cannot be used to respond to a request."
        }
        _ => return Ok(r),
    })
}

/// What `respondWith()` was given came to this, or was rejected.
pub fn answers(s: &mut Step<'_, '_>, r: Ref<Extended>, given: Value, is_rejected: bool) -> Next {
    let (number, asked) = (s.mem.get(r).number, s.mem.get(r).request);
    let judged = match is_rejected {
        true => Err("the promise was rejected."),
        false => judged(s, asked, given),
    };
    let response = match judged {
        Ok(response) => response,
        Err(why) => {
            says(s.interpreter, s.mem, Says::FailsFor(number));
            is_handled(s.interpreter, s.mem, r, Some(why));
            scope::is_done(s.interpreter, s.mem, r);
            return Next::Return(Value::UNDEFINED);
        }
    };
    let of = of_response(s.interpreter.store, s.mem, response);
    let body = s.mem.get(response).body;
    // Who runs the page has the body of an entry, and one that no script may read.
    let has_body = !matches!(of, Of::Entry(_)) && body != Value::NULL;
    says(s.interpreter, s.mem, Says::Answers(number, of, has_body));
    is_handled(s.interpreter, s.mem, r, None);
    if !has_body {
        scope::is_done(s.interpreter, s.mem, r);
        return Next::Return(Value::UNDEFINED);
    }
    let body = match body.as_object() {
        Some(_) => body,
        None => stream::of_bytes(s, body, false),
    };
    Whose::Response(response).uses(s.mem);
    stream::sends(s, body, super::value(r))
}

/// Whether nobody waits for more of it.
pub fn is_unwanted(mem: &Mem, r: Ref<Extended>) -> bool {
    mem.get(r).flags & flag::DROPPED != 0
}

/// Says these bytes, as far as they may go. How many went.
pub fn sends(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Extended>,
    bytes: Value,
) -> u32 {
    let of = mem.get(r);
    let (number, all) = (of.number, text::len(interpreter.store, mem, bytes));
    let may = all.min(AHEAD - of.ahead);
    mem.edit(r).ahead += may;
    let mut at = 0;
    while at < may {
        let count = PIECE.min(may - at);
        let part = text::cut(interpreter.store, mem, bytes, at, count);
        let part = body::bytes(interpreter.store, mem, part);
        says(interpreter, mem, Says::Body(number, part));
        at += count;
    }
    may
}

/// Nothing comes behind what was said, and whether that is all.
pub fn is_whole(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Extended>, is_good: bool) {
    let number = mem.get(r).number;
    says(interpreter, mem, Says::Whole(number, is_good));
    scope::is_done(interpreter, mem, r);
}

/// So many bytes more are taken.
pub fn is_taken(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    service: Ref<Service>,
    number: u32,
    bytes: u32,
) {
    let Some(r) = scope::event_of(mem, service, number) else {
        return;
    };
    let of = mem.edit(r);
    of.ahead = of.ahead.saturating_sub(bytes);
    goes_on(interpreter, mem, r);
}

/// The reader of its body that waited for that.
fn goes_on(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Extended>) {
    let waits = std::mem::replace(&mut mem.edit(r).waits, Value::HOLE);
    if waits != Value::HOLE {
        let machine = web(interpreter.store).service_reads;
        tasks::queue(interpreter, mem, machine, [waits]);
    }
}

/// Nobody wants the answer any more: what is left of its body goes nowhere.
pub fn is_dropped(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    service: Ref<Service>,
    number: u32,
) {
    if let Some(r) = scope::event_of(mem, service, number) {
        let of = mem.edit(r);
        of.flags |= flag::DROPPED;
        of.waits = of.reads;
        goes_on(interpreter, mem, r);
    }
}
