//! Fetch §5.4 Request class and §5.6 Fetch methods.
//!
//! `window` is read and does nothing, as in Chrome 159, where HTML has a TypeError for what is not null.
//!
//! Residual. Not covered: a `referrer` that is another address of the page's origin, and `priority`, both read and shown and sent to nobody.
//! The next diff builds: their place in the messages. Absence shows as: the document's address in a `Referer` where the page named another.

use crate::abort;
use crate::address::{self, Resolved};
use crate::body::{self, Whose, extracted};
use crate::given::Given;
use crate::headers::{self, Guard, Headers, is_token};
use crate::member::{Built, NEW, does, steps, type_error};
use crate::platform;
use crate::referrer;
use crate::request::{self, CACHES, CREDENTIALS, How, MODES, REDIRECTS, Request, SPACES, Use};
use crate::security_policy;
use crate::service_workers::fetch_event;
use crate::streams::body as stream;
use crate::window;
use csp::mixed_content::Mixed;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop, promise};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use request_headers::no_cors_safelisted;
use url::Url;

/// The members of a RequestInit by their places in what one is converted to.
#[derive(Clone, Copy)]
enum Init {
    Body = 0,
    Cache = 1,
    Credentials = 2,
    Duplex = 3,
    Headers = 4,
    Integrity = 5,
    Keepalive = 6,
    Method = 7,
    Mode = 8,
    Redirect = 11,
    Referrer = 12,
    ReferrerPolicy = 13,
    Signal = 14,
    Target = 15,
}

/// The request that an object stands for, if it is a Request.
pub fn is_request(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    r: Ref<Object>,
) -> Option<Ref<Request>> {
    let is_one = platform::implements(interpreter.store, mem, r, Home::Request);
    is_one.then(|| request::request(platform::state(mem, r)))
}

fn word(store: &Store, mem: &Mem, v: Value, words: &[&str]) -> u8 {
    let said = text::whole(store, mem, v).to_string();
    let place = words.iter().position(|word| *word == said);
    place.expect("a word of the enumeration") as u8
}

/// §5.4 "new Request ( input , init )", steps 5 to 41, of what the two were converted to.
fn wanted(call: &mut Call<'_, '_>, input: Value, init: Value) -> Result<Ref<Request>, Stop> {
    let store: &Store = call.interpreter.store;
    let fields = *call.mem.get(Row::at(init)).cells;
    let of = |mem: &Mem, field: Init| {
        let v = fields.get(mem, field as u32).unwrap_or(Value::HOLE);
        (v != Value::HOLE).then_some(v)
    };
    let from = input.as_object();
    let from = from.map(|r| is_request(call.interpreter, call.mem, r).expect("a RequestInfo"));
    let (address, mut how) = match from {
        Some(from) => (call.mem.get(from).address, call.mem.get(from).how()),
        None => {
            let said = text::whole(store, call.mem, input);
            let document = window::document(call.interpreter, call.mem);
            let found = address::resolve_in_utf_8(call.interpreter, call.mem, document, input);
            let Resolved::Is(address) = found else {
                return Err(type_error(
                    call,
                    &format!("Failed to parse URL from {said}"),
                ));
            };
            let url = Url::parse(&text::whole(store, call.mem, address).to_string(), None);
            let url = url.expect("an address that was resolved");
            if !url.username().is_empty() || !url.password().is_empty() {
                let why = "Request cannot be constructed from a URL that includes credentials: ";
                return Err(type_error(call, &format!("{why}{said}")));
            }
            (address, How::FETCH)
        }
    };
    if let Some(mode) = of(call.mem, Init::Mode) {
        how.mode = word(store, call.mem, mode, &MODES);
        if how.mode == 0 {
            let why = "Cannot construct a Request with a RequestInit whose mode member is set as 'navigate'.";
            return Err(type_error(call, why));
        }
    }
    if let Some(credentials) = of(call.mem, Init::Credentials) {
        how.credentials = word(store, call.mem, credentials, &CREDENTIALS);
    }
    if let Some(cache) = of(call.mem, Init::Cache) {
        how.cache = word(store, call.mem, cache, &CACHES);
    }
    if CACHES[usize::from(how.cache)] == "only-if-cached" && how.mode != How::SAME_ORIGIN {
        let why = "'only-if-cached' can be set only with 'same-origin' mode";
        return Err(type_error(call, why));
    }
    if let Some(redirect) = of(call.mem, Init::Redirect) {
        how.redirect = word(store, call.mem, redirect, &REDIRECTS);
    }
    let r = Request::new(call.interpreter, call.mem, address, how);
    let written = match from {
        Some(from) => call.mem.get(from).written,
        None => input,
    };
    if written != Value::HOLE {
        request::keep_written(store, call.mem, r, written);
    }
    // Step 13: an init of any member makes the referrer and the policy anew, and a navigation no more of one.
    let is_empty = (0..fields.len()).all(|i| fields.get(call.mem, i) == Some(Value::HOLE));
    if how.mode == How::NAVIGATE && !is_empty {
        how.mode = How::SAME_ORIGIN;
        Request::set_how(call.mem, r, how);
    }
    if let Some(from) = from {
        let of = call.mem.get(from);
        let (method, integrity, keepalive) = (of.method, of.integrity, of.keepalive);
        let says = is_empty.then_some((of.referrer, of.policy));
        let new = call.mem.edit(r);
        (new.method, new.integrity, new.keepalive) = (method, integrity, keepalive);
        (new.referrer, new.policy) = says.unwrap_or((Value::HOLE, Value::HOLE));
    }
    if let Some(given) = of(call.mem, Init::Referrer) {
        let referrer = referrer_of(call, given)?;
        call.mem.edit(r).referrer = referrer;
    }
    if let Some(given) = of(call.mem, Init::ReferrerPolicy) {
        let policy = referrer::given(store, call.mem, given);
        call.mem.edit(r).policy = policy;
    }
    if let Some(keepalive) = of(call.mem, Init::Keepalive) {
        call.mem.edit(r).keepalive = u16::from(keepalive == Value::TRUE);
    }
    if let Some(target) = of(call.mem, Init::Target) {
        let said = text::whole(store, call.mem, target).to_string();
        let said = if said == "private" { "local" } else { &said };
        let place = SPACES.iter().position(|of| *of == said);
        let place = place.expect("a word of the enumeration") as u8;
        call.mem.edit(r).set_target(place);
    }
    if let Some(integrity) = of(call.mem, Init::Integrity) {
        call.mem.edit(r).integrity = integrity;
    }
    if let Some(method) = of(call.mem, Init::Method) {
        let said = text::whole(store, call.mem, method).to_string();
        if !is_token(&said) {
            return Err(type_error(
                call,
                &format!("'{said}' is not a valid HTTP method."),
            ));
        }
        // §2.2.1 Methods: "normalize", and "forbidden method".
        let large = said.to_ascii_uppercase();
        if matches!(&large[..], "CONNECT" | "TRACE" | "TRACK") {
            return Err(type_error(
                call,
                &format!("'{said}' HTTP method is unsupported."),
            ));
        }
        let is_known = matches!(
            &large[..],
            "DELETE" | "GET" | "HEAD" | "OPTIONS" | "POST" | "PUT"
        );
        let method = Value::name(store.name(if is_known { &large } else { &said }).0);
        call.mem.edit(r).method = method;
    }
    let method = text::whole(store, call.mem, call.mem.get(r).method).to_string();
    let guard = match how.mode {
        How::NO_CORS if !matches!(&method[..], "GET" | "HEAD" | "POST") => {
            return Err(type_error(
                call,
                &format!("'{method}' is unsupported in no-cors mode."),
            ));
        }
        How::NO_CORS => Guard::RequestNoCors,
        _ => Guard::Request,
    };
    let headers = Headers::new(call.mem, guard, List::default());
    call.mem.edit(r).headers = headers;
    match (of(call.mem, Init::Headers), from) {
        (Some(given), _) => {
            if let Err(why) = Headers::fill(store, call.mem, headers, given) {
                return Err(type_error(call, &why));
            }
        }
        (None, Some(from)) => {
            let from = call.mem.get(from).headers;
            Headers::take(store, call.mem, headers, from);
        }
        (None, None) => {}
    }
    let given = of(call.mem, Init::Body).filter(|v| *v != Value::NULL);
    let old = from.map_or(Value::NULL, |from| call.mem.get(from).body);
    if (given.is_some() || old != Value::NULL) && matches!(&method[..], "GET" | "HEAD") {
        return Err(type_error(
            call,
            "Request with GET/HEAD method cannot have body.",
        ));
    }
    if let Some(given) = given {
        let (bytes, kind) = body::given(call, given)?;
        if bytes.as_object().is_some() && of(call.mem, Init::Duplex).is_none() {
            let why = "The `duplex` member must be specified for a request with a streaming body";
            return Err(type_error(call, why));
        }
        call.mem.edit(r).body = bytes;
        if let Some(kind) = kind {
            body::typed(store, call.mem, headers, &kind);
        }
    } else if let Some(from) = from.filter(|_| old != Value::NULL) {
        if Whose::Request(from).is_taken(call.mem) {
            let why =
                "Cannot construct a Request with a Request object that has already been used.";
            return Err(type_error(call, why));
        }
        call.mem.edit(from).is_used = 1;
        call.mem.edit(r).body = old;
    }
    let old = from.map_or(Value::NULL, |from| call.mem.get(from).signal);
    let signal = of(call.mem, Init::Signal).unwrap_or(old);
    depends(call.interpreter, call.mem, r, signal);
    Ok(r)
}

/// Step 14: what an init's `referrer` comes to, as `Request::referrer` has it.
fn referrer_of(call: &mut Call<'_, '_>, given: Value) -> Result<Value, Stop> {
    let store: &Store = call.interpreter.store;
    if text::len(store, call.mem, given) == 0 {
        return Ok(Value::name(Name::EMPTY.0));
    }
    let document = window::document(call.interpreter, call.mem);
    let found = address::resolve(call.interpreter, call.mem, document, given);
    let Resolved::Is(address) = found else {
        let said = text::whole(store, call.mem, given);
        let why = format!("Referrer '{said}' is not a valid URL.");
        return Err(type_error(call, &why));
    };
    let whole = text::whole(store, call.mem, address).to_string();
    let own = window::origin(call.interpreter, call.mem);
    let own = text::whole(store, call.mem, own).to_string();
    let url = Url::parse(&whole, None).expect("an address that was resolved");
    let is_client = whole == "about:client" || url.origin().to_string() != own;
    Ok(if is_client { Value::HOLE } else { address })
}

/// Gives the request a signal that depends on this one. Of none it stays without, until a script asks for one that nothing aborts.
fn depends(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, signal: Value) {
    if signal != Value::NULL {
        mem.edit(r).signal = abort::dependent(interpreter, mem, &[signal]);
    }
}

/// The request that a RequestInfo stands for, for a member that takes no init.
pub fn named_by(s: &mut Step<'_, '_>, input: Value) -> Result<Ref<Request>, Next> {
    let init = Row::value(Row::of(s.mem, List::default()));
    let (this, callee) = (s.at(B), s.object(A));
    let mut call = Call {
        interpreter: s.interpreter,
        mem: s.mem,
        this,
        arguments: &[],
        new_target: Value::UNDEFINED,
        callee,
        with: Value::HOLE,
    };
    wanted(&mut call, input, init).map_err(crate::member::next)
}

fn this(call: &Call<'_, '_>) -> Ref<Request> {
    let this = call.this.as_object();
    let this = this.expect("`this` is checked before an algorithm runs");
    request::request(platform::state(call.mem, this))
}

fn named(call: &Call<'_, '_>, word: &str) -> Result<Value, Stop> {
    Ok(Value::name(call.interpreter.store.name(word).0))
}

pub const REQUEST: &[Built] = &[
    does(NEW, |call| {
        let r = wanted(call, call.given(0), call.given(1))?;
        let r = platform::make(call.interpreter, call.mem, Home::Request, request::value(r));
        platform::made(call, r)
    }),
    does("method", |call| Ok(call.mem.get(this(call)).method)),
    does("url", |call| Ok(call.mem.get(this(call)).address)),
    does("headers", |call| {
        let r = this(call);
        let of = call.mem.get(r);
        if of.headers_object != Value::HOLE {
            return Ok(of.headers_object);
        }
        let made = headers::object(call.interpreter, call.mem, of.headers);
        call.mem.edit(r).headers_object = made;
        Ok(made)
    }),
    does("destination", |call| {
        match call.mem.get(this(call)).destination() {
            None => named(call, ""),
            Some(word) => Ok(word),
        }
    }),
    does("mode", |call| {
        let how = call.mem.get(this(call)).how();
        named(call, MODES[usize::from(how.mode)])
    }),
    does("credentials", |call| {
        let how = call.mem.get(this(call)).how();
        named(call, CREDENTIALS[usize::from(how.credentials)])
    }),
    does("cache", |call| {
        let how = call.mem.get(this(call)).how();
        named(call, CACHES[usize::from(how.cache)])
    }),
    does("redirect", |call| {
        let how = call.mem.get(this(call)).how();
        named(call, REDIRECTS[usize::from(how.redirect)])
    }),
    does("referrer", |call| match call.mem.get(this(call)).referrer {
        Value::HOLE => named(call, "about:client"),
        given => Ok(given),
    }),
    does("referrerPolicy", |call| {
        Ok(referrer::shown(call.mem, this(call)))
    }),
    does("integrity", |call| Ok(call.mem.get(this(call)).integrity)),
    does("keepalive", |call| {
        Ok(Value::boolean(call.mem.get(this(call)).keepalive != 0))
    }),
    does("targetAddressSpace", |call| {
        let target = call.mem.get(this(call)).target();
        named(call, SPACES[usize::from(target)])
    }),
    does("isReloadNavigation", |call| {
        let of = call.mem.get(this(call));
        Ok(Value::boolean(of.navigation() == 1))
    }),
    does("isHistoryNavigation", |call| {
        let of = call.mem.get(this(call));
        Ok(Value::boolean(of.navigation() == 2))
    }),
    does("signal", |call| {
        let r = this(call);
        let mut signal = call.mem.get(r).signal;
        if signal == Value::NULL {
            signal = abort::dependent(call.interpreter, call.mem, &[]);
            call.mem.edit(r).signal = signal;
        }
        Ok(signal)
    }),
    steps("clone", 0, |s| {
        let r = request::request(platform::state(s.mem, s.this_node()));
        if Whose::Request(r).is_taken(s.mem) {
            return crate::member::next_type_error(s, "Request body is already used");
        }
        let [body, old] = body::cloned(s, s.mem.get(r).body);
        s.mem.edit(r).body = old;
        let of = s.mem.get(r);
        let (address, how, method) = (of.address, of.how(), of.method);
        let (integrity, signal, keepalive) = (of.integrity, of.signal, of.keepalive);
        let written = of.written;
        let (referrer, policy, destination) = (of.referrer, of.policy, of.destination());
        let (navigation, target) = (of.navigation(), of.target());
        let headers = Headers::copy(s.mem, of.headers);
        let r = Request::new(s.interpreter, s.mem, address, how);
        let new = s.mem.edit(r);
        (new.method, new.headers, new.body) = (method, headers, body);
        (new.integrity, new.keepalive, new.written) = (integrity, keepalive, written);
        (new.referrer, new.policy) = (referrer, policy);
        if let Some(word) = destination {
            new.set_destination(word);
        }
        new.set_navigation(navigation);
        new.set_target(target);
        depends(s.interpreter, s.mem, r, signal);
        let r = platform::make(s.interpreter, s.mem, Home::Request, request::value(r));
        Next::Return(Value::object(r))
    }),
];

pub const WINDOW: &[Built] = &[steps("fetch", 1, |s| {
    let given = [s.given(0), s.given(1)];
    let fields = *s.mem.get(Row::at(given[1])).cells;
    if s.stage() == 0 {
        let given = fields.get(s.mem, Init::Body as u32).unwrap_or(Value::HOLE);
        return body::prepare(s, given, OWN, 1);
    }
    fields.set(s.mem, Init::Body as u32, s.at(OWN));
    let (this, callee) = (s.at(B), s.object(A));
    let mut call = Call {
        interpreter: s.interpreter,
        mem: s.mem,
        this,
        arguments: &given,
        new_target: Value::UNDEFINED,
        callee,
        with: Value::HOLE,
    };
    let r = match wanted(&mut call, given[0], given[1]) {
        Ok(r) => r,
        Err(stop) => return crate::member::next(stop),
    };
    if let Some(reason) = abort::reason_of(s.mem, s.mem.get(r).signal) {
        return Next::Throw(reason);
    }
    if (fields.iter(s.mem)).all(|v| v == Value::HOLE) {
        fetch_event::asks_for(s.interpreter, s.mem, r, given[0]);
    }
    let promise = s.interpreter.new_promise(s.mem);
    s.mem.edit(r).promise = promise;
    let signal = s.mem.get(r).signal;
    abort::ends(s.mem, signal, r);
    let body = s.mem.get(r).body;
    if body.as_object().is_some() {
        match stream::take_whole(s, body) {
            Some(bytes) => s.mem.edit(r).body = bytes,
            // The request leaves once its stream is at its end.
            None => return stream::asks(s, body, r, promise),
        }
    }
    request::ask(s.interpreter, s.mem, r);
    if s.mem.get(r).answer == Value::NULL {
        let error = s.interpreter.type_error(s.mem, "Failed to fetch");
        s.interpreter.reject(s.mem, promise, error);
    }
    Next::Return(promise)
})];

/// The most bytes that the beacons under way have together: the "inflight keepalive bytes" of Fetch §4.6.
///
/// Residual: each beacon is counted alone. Who sends them knows which are under way; until it says so a page may have more than one
/// of this size at once.
const MOST: u32 = 64 * 1024;

/// Beacon §3.1 The sendBeacon() method.
pub const BEACON: &[Built] = &[steps("sendBeacon", 1, |s| {
    let (address, data) = (s.given(0), s.given(1));
    if s.stage() == 0 {
        return body::prepare(s, data, OWN, 1);
    }
    let (store, data) = (s.interpreter.store, s.at(OWN));
    let document = window::document(s.interpreter, s.mem);
    let Resolved::Is(to) = address::resolve(s.interpreter, s.mem, document, address) else {
        let why = "The URL argument is ill-formed or unsupported.";
        return crate::member::next_type_error(s, why);
    };
    let whole = text::whole(store, s.mem, to).to_string();
    if !whole.starts_with("http:") && !whole.starts_with("https:") {
        let why = "Beacons are only supported over HTTP(S).";
        return crate::member::next_type_error(s, why);
    }
    if security_policy::becomes(s.interpreter, s.mem, to, false) == Mixed::Blocked {
        return Next::Return(Value::FALSE);
    }
    let (bytes, kind) = match data {
        Value::NULL => (Value::NULL, None),
        data => match extracted(s.interpreter, s.mem, data) {
            Ok((stream, _)) if stream.as_object().is_some() => {
                let why = "sendBeacon cannot have a ReadableStream body.";
                return crate::member::next_type_error(s, why);
            }
            Ok(extracted) => extracted,
            Err(stop) => return crate::member::next(stop),
        },
    };
    if bytes != Value::NULL && text::len(store, s.mem, bytes) > MOST {
        return Next::Return(Value::FALSE);
    }
    // Any other type asks the server first.
    let is_free = |kind: &String| no_cors_safelisted(b"content-type", kind.as_bytes());
    let is_free = kind.as_ref().is_none_or(is_free);
    let how = How {
        mode: if is_free { How::NO_CORS } else { How::CORS },
        credentials: 2,
        ..How::FETCH
    };
    let r = Request::new(s.interpreter, s.mem, to, how);
    request::keep_written(store, s.mem, r, address);
    let headers = s.mem.get(r).headers;
    if let Some(kind) = kind {
        body::typed(store, s.mem, headers, &kind);
    }
    let new = s.mem.edit(r);
    (new.method, new.body) = (Value::name(store.name("POST").0), bytes);
    new.keepalive = 1;
    new.set_purpose(Use::Beacon);
    request::ask(s.interpreter, s.mem, r);
    Next::Return(Value::TRUE)
})];

/// The task of a request of `fetch()` that was answered, with the answer: a response, whose body may come behind it, or null.
pub fn fetched(s: &mut Step<'_, '_>) -> Next {
    let (r, answer) = (request::request(s.at(A)), s.at(B));
    let promise = s.mem.get(r).promise;
    if !promise::is_pending(s.mem, promise) {
        return Next::Return(Value::UNDEFINED);
    }
    if s.mem.get(r).coming.is_none() {
        abort::is_answered(s.mem, r);
    }
    let (what, throws) = if answer == Value::NULL {
        let error = s.interpreter.type_error(s.mem, "Failed to fetch");
        (error, Value::TRUE)
    } else {
        let response = body::of(answer);
        body::filtered(s.mem, response);
        let response = body::object(s.interpreter, s.mem, response);
        (Value::object(response), Value::FALSE)
    };
    s.run_last(Machine::Settle, [promise, what, throws, Value::TRUE])
}
