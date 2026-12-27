//! XMLHttpRequest §3 Interface XMLHttpRequest, on the one way that requests go out (`request`).
//!
//! The head, each piece of the body that is there (`coming`), and the end are a task each, whose events have their jobs behind them, as Chrome
//! 159 fires them. What the browser has itself is all of these in one. A synchronous one rests where it is until its answer is there
//! (`paused`), and no task runs.
//!
//! Residual. Not covered: the text that a page reads before the end is what came on the visit and no source, as that at the end is. The next
//! diff builds: a source of each piece, as an event stream has. Absence shows as: a page that acts on what it reads of a long reply while that
//! comes, and has no path for other data.

use crate::address::{self, Resolved};
use crate::blob;
use crate::body::{self, Response, extracted};
use crate::coming;
use crate::encoding;
use crate::event;
use crate::exception;
use crate::given::{Given, GivenText};
use crate::headers::{Guard, Headers, is_token};
use crate::member::{Built, NEW, attribute, does, steps, web};
use crate::platform;
use crate::request::{self, How, Request, Use};
use crate::target;
use crate::tasks;
use crate::window;
use crate::worker;
use ::encoding::Encoding;
use mime_sniff::MimeType;
use renderer_dom::node;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_html::encoding::Kind;
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Early, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue, tag};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use url::Url;

record! {
    pub struct Exchange = 73 {
        /// "State", by its number.
        state: u16,
        /// The bits of `flag`.
        flags: u32,
        /// How many bytes of the reply its events told of, how many the progress event tells of that waits, and how many of them `text`
        /// spells.
        loaded: u32,
        waiting: u32,
        read: u32,
        gap: u32,
        timeout: f64,
        /// When its request was sent, by the path's clock.
        begun: f64,
        /// "Upload object".
        upload: Value,
        method: Value,
        address: Value,
        /// The address as the page gave it.
        written: Value,
        headers: Ref<Headers>,
        /// "Response": null for a network error, or a `Response`.
        reply: Value,
        /// "Response type", a name.
        kind: Value,
        /// "Response object", if one is kept.
        kept: Value,
        /// "Override MIME type" as it was given, or a hole.
        mime: Value,
        /// The request that it waits for or has the answer of, or none.
        request: Ref<Request>,
        /// "Received bytes" as far as they are read as UTF-8, before the end.
        text: Value,
        /// The task before which no more progress events are fired, or a hole: the timer of Chrome's `XMLHttpRequestProgressEventThrottle`.
        timer: Value,
    }
}

mod flag {
    /// "send() invoked".
    pub const SENT: u32 = 1;
    pub const SYNCHRONOUS: u32 = 1 << 1;
    /// "Cross-origin credentials".
    pub const CREDENTIALS: u32 = 1 << 2;
    /// "Upload complete" and "upload listener".
    pub const UPLOADED: u32 = 1 << 3;
    pub const HEARD: u32 = 1 << 4;
    /// A progress event waits for the timer, and one was fired since the last `readystatechange`.
    pub const WAITS: u32 = 1 << 5;
    pub const TOLD: u32 = 1 << 6;
    /// A task is queued that tells of the bytes that came.
    pub const COMES: u32 = 1 << 7;
}

const OPENED: u16 = 1;
const HEADERS: u16 = 2;
const LOADING: u16 = 3;
const DONE: u16 = 4;

impl Exchange {
    fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    fn set(&mut self, flag: u32, to: bool) {
        self.flags = self.flags & !flag | if to { flag } else { 0 };
    }

    fn reply(&self) -> Option<Ref<Response>> {
        (self.reply != Value::NULL).then(|| body::of(self.reply))
    }

    fn is_waiting(&self) -> bool {
        self.state == OPENED && self.has(flag::SENT) || matches!(self.state, HEADERS | LOADING)
    }
}

fn of(mem: &Mem, r: Ref<Object>) -> Ref<Exchange> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("an XMLHttpRequest has its state")
}

fn this(call: &Call<'_, '_>) -> Ref<Exchange> {
    let this = call.this.as_object();
    let this = this.expect("`this` is checked before an algorithm runs");
    of(call.mem, this)
}

fn kind_of(store: &Store, mem: &Mem, r: Ref<Exchange>) -> String {
    text::whole(store, mem, mem.get(r).kind).to_string()
}

fn empty() -> Value {
    Value::name(Name::EMPTY.0)
}

pub const MEMBERS: &[Built] = &[
    does(NEW, |call| {
        let home = Home::XMLHttpRequestUpload;
        let upload = platform::make(call.interpreter, call.mem, home, Value::HOLE);
        let headers = Headers::new(call.mem, Guard::Request, List::default());
        let (r, new) = call.mem.make::<Exchange>(0);
        (new.upload, new.headers) = (Value::object(upload), headers);
        (new.method, new.address) = (Value::HOLE, Value::HOLE);
        (new.reply, new.kind) = (Value::NULL, empty());
        (new.kept, new.mime, new.written) = (Value::HOLE, Value::HOLE, Value::HOLE);
        (new.text, new.timer) = (empty(), Value::HOLE);
        let state = Value::handle::<{ tag::STATE }, _>(r);
        let r = platform::make(call.interpreter, call.mem, Home::XMLHttpRequest, state);
        platform::made(call, r)
    }),
    does("readyState", |call| {
        Ok(Value::int(call.mem.get(this(call)).state.into()))
    }),
    steps("open", 1, open),
    does("setRequestHeader", |call| {
        let r = this(call);
        let of = call.mem.get(r);
        if of.state != OPENED || of.has(flag::SENT) {
            return Err(not_opened(call));
        }
        let (store, headers) = (call.interpreter.store, of.headers);
        let (name, value) = (call.given(0), call.given(1));
        // Fetch §2.2.2 "combine".
        let known = text::whole(store, call.mem, name).to_string();
        let old = Headers::get(store, call.mem, headers, &known.to_ascii_lowercase());
        let whole = match old {
            Some(old) => {
                let comma = Value::name(store.name(", ").0);
                let whole = call.join(old, comma)?;
                call.join(whole, value)?
            }
            None => value,
        };
        if Headers::add(store, call.mem, headers, name, whole, true).is_ok() {
            return Ok(Value::UNDEFINED);
        }
        let [name, value] = [name, value].map(|v| text::whole(store, call.mem, v).to_string());
        let (said, part) = if is_token(&name) {
            (value, "value")
        } else {
            (name, "name")
        };
        let why = format!("'{said}' is not a valid HTTP header field {part}.");
        Err(exception::throw(call, "SyntaxError", &why))
    }),
    attribute(
        "timeout",
        |call| Ok(Value::number(call.mem.get(this(call)).timeout)),
        |call| {
            let r = this(call);
            if is_documents(call.interpreter, call.mem) && call.mem.get(r).has(flag::SYNCHRONOUS) {
                let why = "Timeouts cannot be set for synchronous requests made from a document.";
                return Err(exception::throw(call, "InvalidAccessError", why));
            }
            let timeout = call.given(0).as_number().expect("a number was made of it");
            call.mem.edit(r).timeout = timeout;
            if call.mem.get(r).is_waiting() {
                let me = call.this;
                time(call.interpreter, call.mem, me, r);
            }
            Ok(Value::UNDEFINED)
        },
    ),
    attribute(
        "withCredentials",
        |call| {
            let has = call.mem.get(this(call)).has(flag::CREDENTIALS);
            Ok(Value::boolean(has))
        },
        |call| {
            let r = this(call);
            let of = call.mem.get(r);
            if of.state > OPENED || of.has(flag::SENT) {
                let why = "The value may only be set if the object's state is UNSENT or OPENED.";
                return Err(exception::throw(call, "InvalidStateError", why));
            }
            let is_set = call.given(0) == Value::TRUE;
            call.mem.edit(r).set(flag::CREDENTIALS, is_set);
            Ok(Value::UNDEFINED)
        },
    ),
    does("upload", |call| Ok(call.mem.get(this(call)).upload)),
    steps("send", 3, send),
    steps("abort", 1, abort),
    does("responseURL", |call| {
        let Some(reply) = call.mem.get(this(call)).reply() else {
            return Ok(empty());
        };
        Ok(body::address(call.interpreter.store, call.mem, reply))
    }),
    steps("status", 1, |s| {
        let r = of(s.mem, s.this_node());
        Next::Return(match s.mem.get(r).reply() {
            Some(reply) => need!(body::status_of(s, reply, 1)),
            None => Value::int(0),
        })
    }),
    does("statusText", |call| {
        let reply = call.mem.get(this(call)).reply();
        Ok(reply.map_or(empty(), |reply| call.mem.get(reply).status_text))
    }),
    does("getResponseHeader", |call| {
        let Some(reply) = call.mem.get(this(call)).reply() else {
            return Ok(Value::NULL);
        };
        let name = call.text_of(0).expect("a ByteString").to_string();
        let (store, headers) = (call.interpreter.store, body::headers(call.mem, reply));
        let found = Headers::get(store, call.mem, headers, &name.to_ascii_lowercase());
        Ok(found.unwrap_or(Value::NULL))
    }),
    does("getAllResponseHeaders", |call| {
        let Some(reply) = call.mem.get(this(call)).reply() else {
            return Ok(empty());
        };
        let (store, headers) = (call.interpreter.store, body::headers(call.mem, reply));
        let mut all = Headers::all(store, call.mem, headers);
        all.sort_by_key(|header| header.0.to_ascii_uppercase());
        let line = |(name, value): (String, String)| format!("{name}: {value}\r\n");
        let all: String = all.into_iter().map(line).collect();
        Ok(text::of_str(call.mem, &all))
    }),
    does("overrideMimeType", |call| {
        let (r, given) = (this(call), call.given(0));
        if call.mem.get(r).state >= LOADING {
            let why = "MimeType cannot be overridden when the state is LOADING or DONE.";
            return Err(exception::throw(call, "InvalidStateError", why));
        }
        call.mem.edit(r).mime = given;
        Ok(Value::UNDEFINED)
    }),
    attribute(
        "responseType",
        |call| Ok(call.mem.get(this(call)).kind),
        |call| {
            let (r, given) = (this(call), call.given(0));
            if call.mem.get(r).state >= LOADING {
                let why =
                    "The response type cannot be set if the object's state is LOADING or DONE.";
                return Err(exception::throw(call, "InvalidStateError", why));
            }
            if is_documents(call.interpreter, call.mem) && call.mem.get(r).has(flag::SYNCHRONOUS) {
                let why = "The response type cannot be changed for synchronous requests made from a document.";
                return Err(exception::throw(call, "InvalidAccessError", why));
            }
            call.mem.edit(r).kind = given;
            Ok(Value::UNDEFINED)
        },
    ),
    steps("response", 1, response),
    steps("responseText", 1, |s| {
        let r = of(s.mem, s.object(B));
        if s.stage() == 0
            && let Some(why) = refusal(s.interpreter.store, s.mem, r, "text")
        {
            return exception::next(s, "InvalidStateError", &why);
        }
        if let Some(text) = need!(reads_text(s, r, 0)) {
            return Next::Return(text);
        }
        match text_response(s.interpreter.store, s.mem, r) {
            Ok(text) => Next::Return(text),
            Err(gap) => Next::Gap(gap),
        }
    }),
    steps("responseXML", 1, |s| {
        let r = of(s.mem, s.object(B));
        if let Some(why) = refusal(s.interpreter.store, s.mem, r, "document") {
            return exception::next(s, "InvalidStateError", &why);
        }
        if s.mem.get(r).state != DONE {
            return Next::Return(Value::NULL);
        }
        document(s, r)
    }),
];

/// Whether a document makes the request, and no worker.
fn is_documents(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    worker::of_realm(mem, interpreter.realm).is_none()
}

fn not_opened(call: &mut Call<'_, '_>) -> Stop {
    let why = "The object's state must be OPENED.";
    exception::throw(call, "InvalidStateError", why)
}

/// Why the response is not read in this way: its type is neither that nor the empty text.
fn refusal(store: &Store, mem: &Mem, r: Ref<Exchange>, way: &str) -> Option<String> {
    let kind = kind_of(store, mem, r);
    (!kind.is_empty() && kind != way).then(|| {
        format!(
            "The value is only accessible if the object's 'responseType' is '' or '{way}' (was '{kind}')."
        )
    })
}

/// §3.5.1 The open() method.
fn open(s: &mut Step<'_, '_>) -> Next {
    if s.stage() != 0 {
        return Next::Return(Value::UNDEFINED);
    }
    let (store, r) = (s.interpreter.store, of(s.mem, s.object(B)));
    let said = text::whole(store, s.mem, s.given(0)).to_string();
    if !is_token(&said) {
        let why = format!("'{said}' is not a valid HTTP method.");
        return exception::next(s, "SyntaxError", &why);
    }
    // Fetch §2.2.1 Methods: "normalize", and "forbidden method".
    let large = said.to_ascii_uppercase();
    if matches!(&large[..], "CONNECT" | "TRACE" | "TRACK") {
        let why = format!("'{said}' HTTP method is unsupported.");
        return exception::next(s, "SecurityError", &why);
    }
    let is_known = matches!(
        &large[..],
        "DELETE" | "GET" | "HEAD" | "OPTIONS" | "POST" | "PUT"
    );
    let method = Value::name(store.name(if is_known { &large } else { &said }).0);
    let (document, given) = (window::document(s.interpreter, s.mem), s.given(1));
    let Resolved::Is(mut address) = address::resolve(s.interpreter, s.mem, document, given) else {
        return exception::next(s, "SyntaxError", "Invalid URL");
    };
    let [user, password] = [3, 4].map(|i| match s.given(i) {
        Value::HOLE | Value::NULL => None,
        v => Some(text::whole(store, s.mem, v).to_string()),
    });
    if user.is_some() || password.is_some() {
        let url = Url::parse(&text::whole(store, s.mem, address).to_string(), None);
        let mut url = url.expect("an address that was resolved");
        user.iter().for_each(|user| url.set_username(user));
        password.iter().for_each(|word| url.set_password(word));
        address = Value::name(store.name(url.as_str()).0);
    }
    let is_synchronous = !matches!(s.given(2), Value::HOLE | Value::TRUE);
    let is_refused = is_synchronous && is_documents(s.interpreter, s.mem);
    let of = s.mem.get(r);
    if is_refused && of.timeout != 0.0 {
        let why = "Synchronous requests from a document must not set a timeout.";
        return exception::next(s, "InvalidAccessError", why);
    }
    if is_refused && of.kind != empty() {
        let why = "Synchronous requests from a document must not set a response type.";
        return exception::next(s, "InvalidAccessError", why);
    }
    cancel(s.interpreter, s.mem, r);
    let headers = Headers::new(s.mem, Guard::Request, List::default());
    let of = s.mem.edit(r);
    (of.method, of.address, of.headers) = (method, address, headers);
    of.written = given;
    (of.reply, of.kept) = (Value::NULL, Value::HOLE);
    (of.loaded, of.read, of.text) = (0, 0, empty());
    of.set(flag::SENT | flag::HEARD, false);
    of.set(flag::COMES, false);
    of.set(flag::SYNCHRONOUS, is_synchronous);
    if of.state == OPENED {
        return Next::Return(Value::UNDEFINED);
    }
    of.state = OPENED;
    let me = s.at(B);
    changed(s, me, 0, OWN, 1)
}

/// "Terminate this's fetch controller".
fn cancel(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Exchange>) {
    if let Some(old) = std::mem::take(&mut mem.edit(r).request).some() {
        request::cancel(interpreter, mem, old);
    }
    is_hushed(mem, r);
}

/// No progress event waits any more. Whether one did.
fn is_hushed(mem: &mut Mem, r: Ref<Exchange>) -> bool {
    let of = mem.edit(r);
    let timer = std::mem::replace(&mut of.timer, Value::HOLE);
    let waited = of.has(flag::WAITS);
    of.set(flag::WAITS | flag::TOLD, false);
    tasks::cancel(mem, timer, 0);
    waited
}

/// Fires `readystatechange`. `outside`: that of `target`, for a task.
fn changed(s: &mut Step<'_, '_>, me: Value, outside: i32, into: usize, then: i32) -> Next {
    let kind = "readystatechange";
    let new = event::create(s.interpreter, s.mem, Home::Event, kind, 0, &[]);
    let dispatch = web(s.interpreter.store).dispatch;
    s.run(
        dispatch,
        [Value::object(new), me, Value::int(outside)],
        into,
        then,
    )
}

/// §5.1 "fire a progress event".
fn progress(
    s: &mut Step<'_, '_>,
    target: Value,
    kind: &str,
    [loaded, total]: [f64; 2],
    outside: i32,
    into: usize,
    then: i32,
) -> Next {
    let given = [
        ("lengthComputable", Value::boolean(total != 0.0)),
        ("loaded", Value::number(loaded)),
        ("total", Value::number(total)),
    ];
    let new = event::create(s.interpreter, s.mem, Home::ProgressEvent, kind, 0, &given);
    let dispatch = web(s.interpreter.store).dispatch;
    let given = [Value::object(new), target, Value::int(outside)];
    s.run(dispatch, given, into, then)
}

/// How many bytes came, and how many the reply says there are, or 0 where Chrome does not count by that: more came.
fn came(store: &Store, mem: &mut Mem, r: Ref<Exchange>, loaded: u32) -> [f64; 2] {
    let Some(reply) = mem.get(r).reply() else {
        return [0.0; 2];
    };
    let headers = body::headers(mem, reply);
    // Fetch §2.2.2 "extract a length".
    let total = Headers::get(store, mem, headers, "content-length");
    let total = total.map(|total| text::whole(store, mem, total).to_string());
    let total = total.and_then(|total| total.parse::<u64>().ok());
    let total = total.filter(|total| u64::from(loaded) <= *total);
    [f64::from(loaded), total.unwrap_or(0) as f64]
}

/// How many bytes of the body are there.
fn there(store: &Store, mem: &Mem, r: Ref<Exchange>) -> u32 {
    let reply = mem.get(r).reply();
    let body = reply.map_or(Value::NULL, |reply| mem.get(reply).body);
    match coming::of(mem, body) {
        Some(coming) => mem.get(coming).length,
        None if body == Value::NULL => 0,
        None => text::len(store, mem, body),
    }
}

fn sent(store: &Store, mem: &Mem, r: Ref<Exchange>) -> f64 {
    let body = mem.get(r).request.some().map(|of| mem.get(of).body);
    match body {
        None | Some(Value::NULL) => 0.0,
        Some(body) => f64::from(text::len(store, mem, body)),
    }
}

/// Has the timeout end the request that waits: a task, that looks whether it is still the one.
fn time(interpreter: &Interpreter<'_>, mem: &mut Mem, me: Value, r: Ref<Exchange>) {
    let of = mem.get(r);
    let (timeout, begun, request) = (of.timeout, of.begun, of.request);
    if timeout != 0.0 && !request.is_none() {
        let passed = mem.get(interpreter.path).time - begun;
        let machine = web(interpreter.store).exchange;
        let given = [me, request::value(request), Value::int(TIMED_OUT)];
        let delay = (timeout - passed).max(0.0);
        tasks::queue_later(interpreter, mem, machine, given, delay);
    }
}

/// §3.5.6 The send() method.
fn send(s: &mut Step<'_, '_>) -> Next {
    /// The body as `extracted` takes it, and then where the machines put what nobody reads.
    const BODY: usize = OWN;
    const REQUEST: usize = OWN + 1;
    const GOT: usize = OWN + 2;
    const READ: i32 = 1;
    const HEARD: i32 = 2;
    const GOES: i32 = 3;
    const CAME: i32 = 4;
    const ENDED: i32 = 5;
    let (store, me) = (s.interpreter.store, s.at(B));
    let r = of(s.mem, s.object(B));
    let is_mine = |s: &Step<'_, '_>| {
        let of = s.mem.get(r);
        let is_one = request::value(of.request) == s.at(REQUEST);
        is_one && of.state == OPENED && of.has(flag::SENT)
    };
    match s.stage() {
        0 => {
            let of = s.mem.get(r);
            if of.state != OPENED || of.has(flag::SENT) {
                let why = "The object's state must be OPENED.";
                return exception::next(s, "InvalidStateError", why);
            }
            let method = text::whole(store, s.mem, of.method).to_string();
            let given = match s.given(0) {
                Value::HOLE => Value::NULL,
                _ if matches!(&method[..], "GET" | "HEAD") => Value::NULL,
                given => given,
            };
            body::prepare(s, given, BODY, READ)
        }
        READ => {
            let given = s.at(BODY);
            let bytes = match need(s, given, r) {
                Ok(bytes) => bytes,
                Err(stop) => return crate::member::next(stop),
            };
            let of = s.mem.get(r);
            let how = How {
                credentials: if of.has(flag::CREDENTIALS) { 2 } else { 1 },
                ..How::FETCH
            };
            let is_synchronous = of.has(flag::SYNCHRONOUS);
            let (method, address, headers, upload) = (of.method, of.address, of.headers, of.upload);
            let written = of.written;
            let new = Request::new(s.interpreter, s.mem, address, how);
            request::keep_written(store, s.mem, new, written);
            let purpose = if is_synchronous {
                Use::Pauses
            } else {
                Use::Exchange
            };
            let of = s.mem.edit(new);
            of.set_purpose(purpose);
            (of.method, of.headers, of.body, of.promise) = (method, headers, bytes, me);
            let upload = upload.as_object().expect("the upload object");
            let hears = !is_synchronous && target::hears(s.interpreter, s.mem, upload);
            let begun = s.mem.get(s.interpreter.path).time;
            let of = s.mem.edit(r);
            (of.request, of.begun) = (new, begun);
            of.set(flag::SENT, true);
            of.set(flag::HEARD, hears && bytes != Value::NULL);
            of.set(flag::UPLOADED, bytes == Value::NULL);
            s.set(REQUEST, request::value(new));
            if is_synchronous {
                request::ask(s.interpreter, s.mem, new);
                let given = pauses(store, new);
                return s.run(Machine::Host, given, GOT, CAME);
            }
            progress(s, me, "loadstart", [0.0; 2], 0, GOT, HEARD)
        }
        HEARD => {
            if is_mine(s) && s.mem.get(r).has(flag::HEARD) {
                let (upload, total) = (s.mem.get(r).upload, sent(store, s.mem, r));
                return progress(s, upload, "loadstart", [0.0, total], 0, GOT, GOES);
            }
            s.to(GOES)
        }
        GOES => {
            if is_mine(s) {
                let new = s.mem.get(r).request;
                request::ask(s.interpreter, s.mem, new);
                time(s.interpreter, s.mem, me, r);
            }
            Next::Return(Value::UNDEFINED)
        }
        CAME => {
            let answer = s.mem.get(s.mem.get(r).request).answer;
            let address = s.mem.get(r).address;
            let of = s.mem.edit(r);
            of.reply = answer;
            if answer == Value::NULL {
                of.state = DONE;
                of.set(flag::SENT, false);
                let said = body::without_fragment(store, s.mem, address);
                let said = text::whole(store, s.mem, said);
                return exception::next(s, "NetworkError", &format!("Failed to load '{said}'."));
            }
            let given = [me, s.at(REQUEST), Value::int(PAUSED)];
            s.run(web(store).exchange, given, GOT, ENDED)
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// The name under which the host is told of a request that a script stands still for.
const PAUSES: &str = "XMLHttpRequest";

/// What tells the host so.
pub fn pauses(store: &Store, r: Ref<Request>) -> [Value; 2] {
    [Value::name(store.name(PAUSES).0), request::value(r)]
}

/// The request that a `Rest::Host` of this name and value waits for, if it is of one.
pub fn paused(store: &Store, call: Name, value: Value) -> Option<Ref<Request>> {
    (call == store.name(PAUSES)).then(|| request::request(value))
}

/// The body as bytes, after the author's Content-Type is what the body makes of it.
fn need(s: &mut Step<'_, '_>, given: Value, r: Ref<Exchange>) -> Result<Value, Stop> {
    let store: &Store = s.interpreter.store;
    if given == Value::NULL {
        return Ok(Value::NULL);
    }
    let (bytes, kind) = extracted(s.interpreter, s.mem, given)?;
    let headers = s.mem.get(r).headers;
    match (Headers::get(store, s.mem, headers, "content-type"), kind) {
        (Some(own), Some(_)) => {
            let own = text::whole(store, s.mem, own).to_string();
            let new = in_utf8(&own);
            if new != own {
                let name = Value::name(store.name("content-type").0);
                let new = text::of_str(s.mem, &new);
                let set = Headers::add(store, s.mem, headers, name, new, true);
                debug_assert!(set.is_ok(), "a type of ours is a header's value");
            }
        }
        (None, Some(kind)) => {
            // Chrome 159 writes the parameter of a text's type as `fetch()` does.
            body::typed(store, s.mem, headers, &kind);
        }
        (_, None) => {}
    }
    Ok(bytes)
}

/// A Content-Type of a body that is a text. The standard parses it, changes another `charset` than UTF-8 and writes it again; Chrome
/// 159 leaves all as it is but the value behind each `charset=`, up to a space, a quote or a `;`, and changes any.
fn in_utf8(kind: &str) -> String {
    let (mut out, mut rest) = (String::new(), kind);
    let is_space = |c: char| c <= ' ';
    while let Some(at) = rest.to_ascii_lowercase().find("charset") {
        let begins = |c: char| is_space(c) || c == ';';
        let is_first = out.is_empty() && at == 0;
        let is_name = !is_first && rest[..at].ends_with(begins);
        let (before, behind) = rest.split_at(at + "charset".len());
        out.push_str(before);
        rest = behind;
        let value = rest.trim_start_matches(is_space).strip_prefix('=');
        let Some(value) = value.filter(|_| is_name) else {
            continue;
        };
        let value = value.trim_start_matches(|c| is_space(c) || c == '"' || c == '\'');
        out.push_str(&rest[..rest.len() - value.len()]);
        out.push_str("UTF-8");
        let end = value.find(|c| is_space(c) || matches!(c, '"' | '\'' | ';'));
        rest = &value[end.unwrap_or(value.len())..];
    }
    out + rest
}

/// §3.5.7 The abort() method.
fn abort(s: &mut Step<'_, '_>) -> Next {
    let r = of(s.mem, s.object(B));
    if s.stage() == 0 && s.mem.get(r).is_waiting() {
        let given = [
            s.at(B),
            request::value(s.mem.get(r).request),
            Value::int(ABORTED),
        ];
        return s.run(web(s.interpreter.store).exchange, given, OWN, 1);
    }
    let of = s.mem.edit(r);
    if of.state == DONE {
        (of.state, of.reply) = (0, Value::NULL);
    }
    Next::Return(Value::UNDEFINED)
}

/// What the machine `proceed` tells of: a whole answer, or a failure.
const ANSWERED: i32 = 0;
const TIMED_OUT: i32 = 1;
const ABORTED: i32 = 2;
/// A synchronous one goes on.
const PAUSED: i32 = 3;

/// The head of a reply, what came behind it, its end, and the timer of the progress events.
const BEGINS: i32 = 4;
const COMES: i32 = 5;
const ENDS: i32 = 6;
const BEATS: i32 = 7;

/// How many milliseconds are between two progress events at least: `kMinimumProgressEventDispatchingInterval`.
const BEAT: f64 = 50.0;

/// The request of this object was answered: the task that tells its listeners.
pub fn answered(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    queue(interpreter, mem, r, ANSWERED, Value::HOLE);
}

/// It is ended by the browser: the same with the event `abort`.
pub fn is_canceled(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    queue(interpreter, mem, r, ABORTED, Value::HOLE);
}

fn queue(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, what: i32, with: Value) {
    let given = [
        mem.get(r).promise,
        request::value(r),
        Value::int(what),
        with,
    ];
    tasks::queue(interpreter, mem, web(interpreter.store).exchange, given);
}

/// The head of its reply came, a `Response` whose body comes.
pub fn begins(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, reply: Value) {
    queue(interpreter, mem, r, BEGINS, reply);
}

/// More bytes came, of which one task tells however many did until it runs.
pub fn goes_on(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let me = mem.get(r).promise.as_object();
    let of = of(mem, me.expect("the XMLHttpRequest that sent it"));
    if mem.get(of).request == r && !mem.get(of).has(flag::COMES) {
        mem.edit(of).set(flag::COMES, true);
        queue(interpreter, mem, r, COMES, Value::HOLE);
    }
}

/// All of it came.
pub fn ends(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    queue(interpreter, mem, r, ENDS, Value::HOLE);
}

/// §3.5.6 "processResponse", "handle response end-of-body" and "request error steps", for the object in `A` and what became of its
/// request in `B`, by the number in `C`, with the head's response in `D`.
///
/// Its progress events and each `readystatechange` before them are those of Chrome's `XMLHttpRequestProgressEventThrottle`, where the
/// standard has a task for each 50 ms.
pub fn proceed(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const UPLOADS: i32 = 1;
    const UPLOADED: i32 = 2;
    const UPLOAD_ENDS: i32 = 3;
    const HEAD: i32 = 4;
    const LOADS: i32 = 5;
    const PROGRESSES: i32 = 6;
    const TELLS: i32 = 7;
    const BEHIND: i32 = 8;
    const DONES: i32 = 9;
    const FLUSHED: i32 = 10;
    const LOADED: i32 = 11;
    const LAST: i32 = 12;
    const FAILED: i32 = 13;
    const UPLOAD_LAST: i32 = 14;
    const FAILS: i32 = 15;
    const OVER: i32 = 16;
    let (store, me, what) = (s.interpreter.store, s.at(A), s.at(C));
    let r = of(s.mem, s.object(A));
    let what = what.as_int().expect("what became of it");
    let outside = match what {
        ABORTED | PAUSED => 0,
        _ => target::OUTSIDE,
    };
    let is_mine = |s: &Step<'_, '_>, state: u16| {
        let of = s.mem.get(r);
        request::value(of.request) == s.at(B) && of.state == state
    };
    let failure = match what {
        TIMED_OUT => "timeout",
        ABORTED => "abort",
        _ => "error",
    };
    match s.stage() {
        0 => {
            let of = s.mem.get(r);
            if request::value(of.request) != s.at(B) {
                return Next::Return(Value::UNDEFINED);
            }
            let request = of.request;
            match what {
                TIMED_OUT => {
                    let passed = s.mem.get(s.interpreter.path).time - of.begun;
                    if !of.is_waiting() || of.timeout == 0.0 || passed < of.timeout {
                        return Next::Return(Value::UNDEFINED);
                    }
                }
                ABORTED => {}
                BEGINS => {
                    let reply = s.at(D);
                    s.mem.edit(r).reply = reply;
                    return s.to(UPLOADS);
                }
                COMES => {
                    s.mem.edit(r).set(flag::COMES, false);
                    return s.to(LOADS);
                }
                ENDS => return s.to(DONES),
                BEATS => {
                    let of = s.mem.edit(r);
                    of.timer = Value::HOLE;
                    let waits = of.has(flag::WAITS);
                    return s.to(if waits { PROGRESSES } else { OVER });
                }
                _ => {
                    let answer = s.mem.get(request).answer;
                    if answer != Value::NULL {
                        s.mem.edit(r).reply = answer;
                        return s.to(if what == PAUSED { DONES } else { UPLOADS });
                    }
                }
            }
            request::cancel(s.interpreter, s.mem, request);
            let of = s.mem.edit(r);
            (of.state, of.reply, of.loaded) = (DONE, Value::NULL, 0);
            of.set(flag::SENT, false);
            is_hushed(s.mem, r);
            changed(s, me, outside, GOT, FAILED)
        }
        UPLOADS | UPLOADED | UPLOAD_ENDS => {
            let of = s.mem.get(r);
            let hears = !of.has(flag::UPLOADED) && of.has(flag::HEARD) && is_mine(s, OPENED);
            let kind = ["progress", "load", "loadend"][(s.stage() - UPLOADS) as usize];
            if !hears {
                return s.to(HEAD);
            }
            let (upload, count, then) = (of.upload, sent(store, s.mem, r), s.stage() + 1);
            progress(s, upload, kind, [count; 2], outside, GOT, then)
        }
        HEAD => {
            if !is_mine(s, OPENED) {
                return Next::Return(Value::UNDEFINED);
            }
            let of = s.mem.edit(r);
            of.set(flag::UPLOADED, true);
            of.state = HEADERS;
            let then = if what == ANSWERED { LOADS } else { OVER };
            changed(s, me, outside, GOT, then)
        }
        LOADS => {
            if !is_mine(s, HEADERS) && !is_mine(s, LOADING) {
                return Next::Return(Value::UNDEFINED);
            }
            let there = there(store, s.mem, r);
            let of = s.mem.edit(r);
            if there == of.loaded {
                return s.to(BEHIND);
            }
            let is_timed = of.timer != Value::HOLE;
            (of.loaded, of.waiting) = (there, there);
            of.set(flag::WAITS, true);
            if of.state == LOADING {
                return s.to(if is_timed { BEHIND } else { PROGRESSES });
            }
            of.state = LOADING;
            of.set(flag::TOLD, false);
            changed(s, me, outside, GOT, PROGRESSES)
        }
        // A progress event that waits is fired, behind a `readystatechange` where it is not the first since one.
        PROGRESSES => {
            if !is_mine(s, LOADING) {
                return Next::Return(Value::UNDEFINED);
            }
            if s.mem.get(r).timer != Value::HOLE {
                return s.to(BEHIND);
            }
            if s.mem.get(r).has(flag::TOLD) {
                return changed(s, me, outside, GOT, TELLS);
            }
            s.to(TELLS)
        }
        TELLS => {
            if !is_mine(s, LOADING) {
                return Next::Return(Value::UNDEFINED);
            }
            let machine = web(store).exchange;
            let given = [me, s.at(B), Value::int(BEATS)];
            let timer = tasks::queue_later(s.interpreter, s.mem, machine, given, BEAT);
            let of = s.mem.edit(r);
            of.timer = timer;
            of.set(flag::TOLD, true);
            of.set(flag::WAITS, false);
            let waiting = of.waiting;
            let came = came(store, s.mem, r, waiting);
            progress(s, me, "progress", came, outside, GOT, BEHIND)
        }
        // What stands behind the bytes of a whole answer is its end.
        BEHIND => match what {
            ANSWERED => s.to(DONES),
            _ => Next::Return(Value::UNDEFINED),
        },
        DONES => {
            let is_waiting = [OPENED, HEADERS, LOADING].map(|state| is_mine(s, state));
            if is_waiting == [false; 3] {
                return Next::Return(Value::UNDEFINED);
            }
            let there = there(store, s.mem, r);
            if let Some(reply) = s.mem.get(r).reply() {
                let bytes = body::bytes_of(store, s.mem, reply);
                s.mem.edit(reply).body = bytes;
            }
            let of = s.mem.edit(r);
            (of.state, of.loaded) = (DONE, there);
            let waiting = of.waiting;
            of.set(flag::SENT, false);
            if is_hushed(s.mem, r) {
                let came = came(store, s.mem, r, waiting);
                return progress(s, me, "progress", came, outside, GOT, FLUSHED);
            }
            s.to(FLUSHED)
        }
        FLUSHED => {
            if !is_mine(s, DONE) {
                return Next::Return(Value::UNDEFINED);
            }
            changed(s, me, outside, GOT, LOADED)
        }
        LOADED => {
            if !is_mine(s, DONE) {
                return Next::Return(Value::UNDEFINED);
            }
            let loaded = s.mem.get(r).loaded;
            let came = came(store, s.mem, r, loaded);
            progress(s, me, "load", came, outside, GOT, LAST)
        }
        // What a listener of `load` did to the object does not take this one away: Chrome 159 says what is so now.
        LAST => {
            let loaded = s.mem.get(r).loaded;
            let came = came(store, s.mem, r, loaded);
            progress(s, me, "loadend", came, outside, GOT, OVER)
        }
        FAILED | UPLOAD_LAST => {
            let of = s.mem.get(r);
            let hears = !of.has(flag::UPLOADED) && of.has(flag::HEARD);
            let upload = of.upload;
            if !hears {
                return s.to(FAILS);
            }
            if s.stage() == FAILED {
                return progress(s, upload, failure, [0.0; 2], outside, GOT, UPLOAD_LAST);
            }
            s.mem.edit(r).set(flag::UPLOADED, true);
            progress(s, upload, "loadend", [0.0; 2], outside, GOT, FAILS)
        }
        FAILS => progress(s, me, failure, [0.0; 2], outside, GOT, LAST),
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// §3.6.6 "get a response MIME type" and "get a final MIME type", whose override is given first.
fn mimes(store: &Store, mem: &mut Mem, r: Ref<Exchange>) -> [Option<MimeType>; 2] {
    let of = mem.get(r);
    let (given, reply) = (of.mime, of.reply());
    let read = |mem: &Mem, v: Value| MimeType::parse(&text::whole(store, mem, v).to_string());
    let given = (given != Value::HOLE).then(|| {
        let otherwise = || MimeType::parse("application/octet-stream").expect("a type");
        read(mem, given).unwrap_or_else(otherwise)
    });
    let headers = reply.map(|reply| body::headers(mem, reply));
    let own = headers.and_then(|headers| Headers::get(store, mem, headers, "content-type"));
    [given, own.and_then(|own| read(mem, own))]
}

/// The text of the reply as a source, if it is one: it is read first, and the machine goes on at the stage `then`.
fn reads_text(s: &mut Step<'_, '_>, r: Ref<Exchange>, then: i32) -> Early<Option<Value>> {
    const READ: i32 = 1 << 4;
    let of = s.mem.get(r);
    let Some(reply) = of.reply().filter(|_| of.state == DONE) else {
        return Ok(None);
    };
    if s.stage() == READ {
        let text = s.at(OWN);
        body::was_read(s.mem, reply, text);
        return Err(s.to(then));
    }
    let of = s.mem.get(reply).body;
    match body::asks(s, reply, of, OWN, READ) {
        Some(next) => Err(next),
        None => Ok(body::read_text(s.mem, reply)),
    }
}

/// "Get a text response", or what of it is not built.
fn text_response(store: &Store, mem: &mut Mem, r: Ref<Exchange>) -> Result<Value, &'static str> {
    let of = mem.get(r);
    let Some(reply) = of.reply().filter(|_| of.state >= LOADING) else {
        return Ok(empty());
    };
    let mimes = mimes(store, mem, r);
    let said = |mime: &Option<MimeType>| Some(mime.as_ref()?.parameter("charset")?.to_owned());
    let label = mimes.iter().find_map(said);
    let given = label.and_then(|label| Encoding::of_label(&label));
    let is_utf_8 = given.is_none_or(|of| of == Encoding::UTF_8);
    let of = mem.get(r);
    let body = if of.state == DONE {
        body::bytes_of(store, mem, reply)
    } else if is_utf_8 {
        return so_far(store, mem, r).ok_or("a reply of more units than a text has");
    } else {
        let (body, loaded) = (mem.get(reply).body, of.loaded);
        let coming = coming::of(mem, body);
        coming.map_or(body, |coming| coming::cut(store, mem, coming, 0, loaded))
    };
    if body == Value::NULL {
        return Ok(empty());
    }
    let given = given.unwrap_or(Encoding::UTF_8);
    Ok(body::decoded_as(store, mem, body, given))
}

/// The text that a document is made of: what no charset says the bytes say themselves, and else they are UTF-8.
fn document_text(
    store: &Store,
    mem: &mut Mem,
    r: Ref<Exchange>,
    kind: Kind,
) -> Result<(Value, Encoding), &'static str> {
    let named = |mime: &Option<MimeType>| {
        let label = mime.as_ref()?.parameter("charset")?;
        Encoding::of_label(label)
    };
    let mimes = mimes(store, mem, r);
    if let Some(of) = mimes.iter().find_map(named) {
        return Ok((text_response(store, mem, r)?, of));
    }
    let reply = mem
        .get(r)
        .reply()
        .expect("a document is asked for behind the reply");
    Ok(body::text_of(
        store,
        mem,
        reply,
        kind,
        Some(Encoding::UTF_8),
    ))
}

/// The text of the bytes that came, of which those are read that were not before, up to a character that is not there whole. None for more
/// than a text holds.
fn so_far(store: &Store, mem: &mut Mem, r: Ref<Exchange>) -> Option<Value> {
    let of = mem.get(r);
    let (loaded, read, before) = (of.loaded, of.read, of.text);
    let body = mem.get(of.reply()?).body;
    let new = match coming::of(mem, body) {
        Some(coming) => coming::cut(store, mem, coming, read, loaded),
        None => text::cut(store, mem, body, read, loaded - read),
    };
    let count = loaded - read - cut_off(&body::bytes(store, mem, new));
    // Chrome 159 reads nothing before it has as many bytes as a byte order mark.
    if count == 0 || loaded < 3 {
        return Some(before);
    }
    let new = text::cut(store, mem, new, 0, count);
    let new = match read {
        0 => body::decoded(store, mem, new),
        _ => body::spelled(store, mem, new),
    };
    let whole = text::join(store, mem, before, new).ok()?;
    let of = mem.edit(r);
    (of.text, of.read) = (whole, read + count);
    Some(whole)
}

/// How many bytes at the end begin a character of UTF-8 that wants more: Encoding §8.1.1 UTF-8 decoder, "UTF-8 bytes needed".
fn cut_off(bytes: &[u8]) -> u32 {
    let is_lead = |byte: &u8| byte & 0xC0 != 0x80;
    let Some(back) = bytes.iter().rev().take(3).position(is_lead) else {
        return 0;
    };
    let needed = match bytes[bytes.len() - 1 - back] {
        0xC2..=0xDF => 1,
        0xE0..=0xEF => 2,
        0xF0..=0xF4 => 3,
        _ => 0,
    };
    if back < needed { back as u32 + 1 } else { 0 }
}

/// "Set a document response", and what is there then.
fn document(s: &mut Step<'_, '_>, r: Ref<Exchange>) -> Next {
    if s.stage() != 0 {
        let made = s.at(OWN);
        s.mem.edit(r).kept = made;
        if let (Some(document), Some(number)) = (made.as_object(), s.at(D).as_int()) {
            node::set_encoding(s.mem, document, Encoding::of_number(number as u8));
        }
    }
    if s.mem.get(r).kept != Value::HOLE {
        return Next::Return(s.mem.get(r).kept);
    }
    let store: &Store = s.interpreter.store;
    let Some(reply) = s.mem.get(r).reply() else {
        return Next::Return(Value::NULL);
    };
    let [given, own] = mimes(store, s.mem, r);
    let is_plain = s.mem.get(r).kind == empty();
    let mime = given.or(own);
    if body::bytes_of(store, s.mem, reply) == Value::NULL {
        return Next::Return(Value::NULL);
    }
    match mime {
        Some(mime) if mime.is_html() && !is_plain => {
            let (text, encoding) = match document_text(store, s.mem, r, Kind::Html) {
                Ok(found) => found,
                Err(gap) => return Next::Gap(gap),
            };
            s.set(D, Value::int(encoding.number().into()));
            let address = body::address(store, s.mem, reply);
            s.run(web(store).parse_document, [text, address], OWN, 1)
        }
        Some(mime) if !mime.is_xml() => Next::Return(Value::NULL),
        _ if s.mem.get(r).loaded == 0 => Next::Return(Value::NULL),
        // One that says nothing of its type is `text/xml`: §3.6.6 Response MIME type.
        mime => {
            // Chrome 159 says UTF-8 of such a document whatever its bytes were in.
            let text = match document_text(store, s.mem, r, Kind::Xml) {
                Ok((text, _)) => text,
                Err(gap) => return Next::Gap(gap),
            };
            let kind = mime.map_or("text/xml".to_owned(), |mime| mime.essence());
            let kind = Value::name(store.name(&kind).0);
            let address = body::address(store, s.mem, reply);
            let given = [text, address, kind, Value::TRUE];
            s.run(web(store).parse_xml, given, OWN, 1)
        }
    }
}

/// §3.6.9 The response getter.
fn response(s: &mut Step<'_, '_>) -> Next {
    const READ: i32 = 1;
    const THREW: i32 = 2;
    let (store, r) = (s.interpreter.store, of(s.mem, s.object(B)));
    let kind = kind_of(store, s.mem, r);
    let read = match &kind[..] {
        "" | "text" | "json" if s.stage() == 0 || s.stage() > THREW => {
            need!(reads_text(s, r, 0))
        }
        _ => None,
    };
    if let Some(text) = read.filter(|_| kind != "json") {
        return Next::Return(text);
    }
    if kind.is_empty() || kind == "text" {
        return match text_response(store, s.mem, r) {
            Ok(text) => Next::Return(text),
            Err(gap) => Next::Gap(gap),
        };
    }
    let of = s.mem.get(r);
    let Some(reply) = of.reply().filter(|_| of.state == DONE) else {
        return Next::Return(Value::NULL);
    };
    let body = body::bytes_of(store, s.mem, reply);
    match (&kind[..], s.stage()) {
        ("document", _) => document(s, r),
        // The standard keeps the value; Chrome 159 reads the text again for each who asks.
        ("json", 0) if body == Value::NULL => Next::Return(Value::NULL),
        ("json", 0) => {
            let text = read.unwrap_or_else(|| body::decoded(store, s.mem, body));
            s.catch_at(THREW);
            s.run(Machine::ReadJson, [text], OWN, READ)
        }
        ("json", READ) => Next::Return(s.at(OWN)),
        ("json", _) => {
            s.caught();
            Next::Return(Value::NULL)
        }
        ("arraybuffer", _) => {
            if s.mem.get(r).kept == Value::HOLE {
                let bytes = match body {
                    Value::NULL => Vec::new(),
                    body => body::bytes(store, s.mem, body),
                };
                let made = encoding::buffer(s.interpreter, s.mem, &bytes);
                s.mem.edit(r).kept = Value::object(made);
            }
            Next::Return(s.mem.get(r).kept)
        }
        _ => {
            if s.mem.get(r).kept == Value::HOLE {
                let headers = body::headers(s.mem, reply);
                let kind = match s.mem.get(r).mime {
                    Value::HOLE => Headers::get(store, s.mem, headers, "content-type"),
                    kind => Some(kind),
                };
                let kind = kind.unwrap_or(empty());
                let kind = blob::kind_of(store, s.mem, kind);
                let bytes = match body {
                    Value::NULL => empty(),
                    body => body,
                };
                let made = blob::make(s.interpreter, s.mem, [bytes, kind, Value::HOLE], 0.0);
                s.mem.edit(r).kept = Value::object(made);
            }
            Next::Return(s.mem.get(r).kept)
        }
    }
}
