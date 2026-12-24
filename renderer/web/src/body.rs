//! Fetch §5.2 BodyInit unions, §5.3 Body mixin and §5.5 Response class.
//!
//! The bytes of a body are a text whose units are the bytes, so that what an unknown had a part in still says so.
//!
//! Residual: a body is there as a whole. `body`, a ReadableStream, `blob()` and `formData()` are absent
//! until those classes are built, and a page that reads a reply in pieces finds no `body`.
//! Residual: a reply is what came on the visit and not a source of its own: no path asks what the page does with another one.

use crate::address::{self, Resolved};
use crate::encoding;
use crate::fetch;
use crate::given::{Given, GivenText};
use crate::headers::{self, Guard, Headers};
use crate::member::{Built, NEW, does, steps, type_error, web};
use crate::platform;
use crate::request::{Filter, Reply, Request};
use crate::search_params;
use crate::tasks;
use crate::window;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_html::Decoder;
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};
use renderer_js::text;

record! {
    pub struct Response = 56 {
        /// The number of a `Filter`.
                kind: u16,
        pub status: u32,
        url: Value,
                pub status_text: Value,
        headers: Ref<Headers>,
        /// The object that stands for the headers, once a script asked for it.
        headers_object: Value,
        /// Null, or the bytes.
        pub body: Value,
        redirected: u32,
        /// 1 once its body was read.
        is_used: u32,
    }
}

const KINDS: [&str; 6] = [
    "basic",
    "cors",
    "default",
    "error",
    "opaque",
    "opaqueredirect",
];

/// "UTF-8 encode" as the bytes of a body.
pub fn encoded(store: &Store, mem: &mut Mem, v: Value) -> Value {
    let whole = text::whole(store, mem, v);
    if whole.units().all(|unit| unit < 0x80) {
        return v;
    }
    text::of_latin1(mem, whole.to_string().as_bytes())
}

pub fn bytes(store: &Store, mem: &Mem, body: Value) -> Vec<u8> {
    let units = text::whole(store, mem, body);
    let byte = |unit| u8::try_from(unit).expect("a unit of a body is a byte");
    units.units().map(byte).collect()
}

/// "UTF-8 decode" of a body.
pub fn decoded(store: &Store, mem: &mut Mem, body: Value) -> Value {
    let bytes = bytes(store, mem, body);
    if bytes.is_ascii() {
        return body;
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let units = Decoder::default().decode(bytes, true);
    let units: Vec<u16> = units.iter().flat_map(|text| text.units()).collect();
    text::of_units(mem, &units)
}

/// What came over the network, as `request::answer` takes it.
pub fn reply(interpreter: &Interpreter<'_>, mem: &mut Mem, reply: &Reply) -> Value {
    let store = interpreter.store;
    let mut list = Vec::new();
    for (name, value) in &reply.headers {
        list.push(Value::name(store.name(&name.to_ascii_lowercase()).0));
        list.push(text::of_str(mem, value));
    }
    let list = List::default().extend(mem, list);
    let headers = Headers::new(mem, Guard::Immutable, list);
    let (url, status_text) = (
        text::of_str(mem, &reply.url),
        text::of_str(mem, &reply.status_text),
    );
    let body = text::of_latin1(mem, &reply.body);
    let (r, new) = mem.make::<Response>(0);
    (new.kind, new.status) = (reply.kind as u16, reply.status.into());
    (new.url, new.status_text, new.body) = (url, status_text, body);
    (new.headers, new.headers_object) = (headers, Value::HOLE);
    new.redirected = reply.redirected.into();
    value(r)
}

pub fn of(v: Value) -> Ref<Response> {
    v.as_handle::<{ tag::STATE }, _>().expect("a response")
}

/// Its URL without the fragment.
pub fn address(store: &Store, mem: &mut Mem, r: Ref<Response>) -> Value {
    let url = mem.get(r).url;
    without_fragment(store, mem, url)
}

pub fn without_fragment(store: &Store, mem: &mut Mem, url: Value) -> Value {
    let units = text::units(store, mem, url);
    let end = units.iter().position(|unit| *unit == u16::from(b'#'));
    end.map_or(url, |end| text::cut(store, mem, url, 0, end as u32))
}

pub fn headers(mem: &Mem, r: Ref<Response>) -> Ref<Headers> {
    mem.get(r).headers
}

fn value(r: Ref<Response>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

/// HTML §8.1.4.2 "fetch a classic script": the text of what came, or null where it is no script.
///
/// Residual: a script is read as UTF-8. The encoding is that of its Content-Type, of its element's `charset` or of the document,
/// once decoders for others are built; until then its texts beyond ASCII are others than in Chrome.
pub fn script_of(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Response>) -> Value {
    let of = mem.get(r);
    if !(200..300).contains(&of.status) {
        return Value::NULL;
    }
    decoded(interpreter.store, mem, of.body)
}

/// §2.2.6 "filtered response" of what a page is given.
pub fn filtered(mem: &mut Mem, r: Ref<Response>) {
    if mem.get(r).kind < Filter::Opaque as u16 {
        return;
    }
    let headers = Headers::new(mem, Guard::Immutable, List::default());
    let empty = Value::name(Name::EMPTY.0);
    let of = mem.edit(r);
    (of.status, of.status_text, of.url) = (0, empty, empty);
    (of.headers, of.body, of.redirected) = (headers, Value::NULL, 0);
}

pub fn object(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Response>) -> Ref<Object> {
    platform::make(interpreter, mem, Home::Response, value(r))
}

/// The types of bodies that no text of the page names, by the numbers that `extract` gives.
const TYPES: [&str; 2] = [
    "application/x-www-form-urlencoded;charset=UTF-8",
    "text/html;charset=UTF-8",
];

/// §5.2 "extract" a body from what a BodyInit was converted to, or from what `prepare` made of it: its bytes, and its type if it
/// has one.
///
/// Residual: a Blob, a FormData and a ReadableStream, which are built with their classes.
pub fn extracted(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    v: Value,
) -> Result<(Value, Option<&'static str>), Stop> {
    let store: &Store = interpreter.store;
    if text::is_text(v) {
        return Ok((encoded(store, mem, v), Some("text/plain;charset=UTF-8")));
    }
    if let Some(row) = v.as_handle::<{ tag::STATE }, Row>() {
        let cells = mem.get(row).cells;
        let [text, kind] = [0, 1].map(|i| cells.get(mem, i).expect("a text and its type"));
        let kind = TYPES[kind.as_int().expect("a number of a type") as usize];
        return Ok((encoded(store, mem, text), Some(kind)));
    }
    let r = v.as_object().expect("a BodyInit is a text or an object");
    if platform::interface_of(store, mem, r).is_none() {
        let bytes = encoding::bytes_of(mem, v);
        return Ok((text::of_latin1(mem, &bytes), None));
    }
    match search_params::known(store, mem, r) {
        Some(text) => Ok((encoded(store, mem, text), Some(TYPES[0]))),
        None => Err(Stop::Gap(
            "a body of a class that is not built, or that asks",
        )),
    }
}

/// Puts what `extracted` takes into the cell: a body that takes work is written by a machine first.
pub fn prepare(s: &mut Step<'_, '_>, v: Value, into: usize, then: i32) -> Next {
    let store: &Store = s.interpreter.store;
    let home = v
        .as_object()
        .and_then(|r| platform::interface_of(store, s.mem, r));
    let writes = |home: Home| home.is(Home::Document) || home == Home::URLSearchParams;
    if home.is_some_and(writes) {
        return s.run(web(store).extract, [v], into, then);
    }
    s.give(into, v, then)
}

/// The text of a URLSearchParams or a Document in `A`, in a `Row` with the number of its type.
pub fn extract(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const LISTED: i32 = 1;
    const WRITTEN: i32 = 2;
    const DOCUMENT: i32 = 3;
    let (store, given) = (s.interpreter.store, s.object(A));
    let number = match s.stage() {
        0 => {
            let home = platform::interface_of(store, s.mem, given);
            if home != Some(Home::URLSearchParams) {
                let given = [Value::HOLE, Value::object(given)];
                return s.run(web(store).serialize, given, GOT, DOCUMENT);
            }
            return match search_params::ready(store, s.mem, given) {
                Some((machine, given)) => s.run(machine, [given], GOT, LISTED),
                None => s.to(LISTED),
            };
        }
        LISTED => {
            let row = search_params::row(s.mem, given);
            return s.run(web(store).write_form, [row], GOT, WRITTEN);
        }
        WRITTEN => 0,
        _ => 1,
    };
    let made = List::default().extend(s.mem, [s.at(GOT), Value::int(number)]);
    Next::Return(Row::value(Row::of(s.mem, made)))
}

/// Whose body it is.
#[derive(Clone, Copy)]
enum Whose {
    Request(Ref<Request>),
    Response(Ref<Response>),
}

impl Whose {
    fn of(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Object>) -> Whose {
        match fetch::is_request(interpreter, mem, r) {
            Some(r) => Whose::Request(r),
            None => Whose::Response(self::of(platform::state(mem, r))),
        }
    }

    fn body(self, mem: &Mem) -> Value {
        match self {
            Whose::Request(r) => mem.get(r).body,
            Whose::Response(r) => mem.get(r).body,
        }
    }

    fn is_used(self, mem: &Mem) -> bool {
        let used = match self {
            Whose::Request(r) => mem.get(r).is_used,
            Whose::Response(r) => mem.get(r).is_used,
        };
        used != 0
    }

    fn uses(self, mem: &mut Mem) {
        match self {
            Whose::Request(r) => mem.edit(r).is_used = 1,
            Whose::Response(r) => mem.edit(r).is_used = 1,
        }
    }
}

const TEXT: i32 = 0;
const JSON: i32 = 1;
const BUFFER: i32 = 2;
const BYTES: i32 = 3;

/// §5.3 "consume body": a promise, and the task that settles it.
fn consume(call: &mut Call<'_, '_>, how: i32) -> Result<Value, Stop> {
    let whose = Whose::of(call.interpreter, call.mem, call.this_node());
    let body = whose.body(call.mem);
    if body != Value::NULL {
        if whose.is_used(call.mem) {
            return Err(type_error(call, "body stream already read"));
        }
        whose.uses(call.mem);
    }
    let promise = call.interpreter.new_promise(call.mem);
    let consumed = web(call.interpreter.store).consumed;
    let given = [promise, body, Value::int(how)];
    tasks::queue(call.interpreter, call.mem, consumed, given);
    Ok(promise)
}

/// The task behind `consume`: the promise, the body, and what it is read as.
pub fn consumed(s: &mut Step<'_, '_>) -> Next {
    const READ: i32 = 1;
    const THREW: i32 = 2;
    let (promise, what) = match s.stage() {
        0 if matches!(s.at(C).as_int(), Some(BUFFER | BYTES)) => {
            let bytes = match s.at(B) {
                Value::NULL => Vec::new(),
                body => bytes(s.interpreter.store, s.mem, body),
            };
            s.work.charge(bytes.len() as u64);
            let made = if s.at(C) == Value::int(BUFFER) {
                encoding::buffer(s.interpreter, s.mem, &bytes)
            } else {
                encoding::array(s.interpreter, s.mem, &bytes)
            };
            (s.at(A), Value::object(made))
        }
        0 => {
            let body = s.at(B);
            let text = match body {
                Value::NULL => Value::name(Name::EMPTY.0),
                body => decoded(s.interpreter.store, s.mem, body),
            };
            s.work
                .charge(text::len(s.interpreter.store, s.mem, text).into());
            if s.at(C) == Value::int(JSON) {
                if text::len(s.interpreter.store, s.mem, text) == 0 {
                    let why = "Unexpected end of input";
                    let error = s
                        .interpreter
                        .error(s.mem, Intrinsic::SyntaxErrorPrototype, why);
                    let given = [s.at(A), error, Value::TRUE, Value::TRUE];
                    return s.run_last(Machine::Settle, given);
                }
                s.catch_at(THREW);
                return s.run(Machine::ReadJson, [text], OWN, READ);
            }
            (s.at(A), text)
        }
        READ => (s.at(A), s.at(OWN)),
        _ => {
            let thrown = s.caught();
            let given = [s.at(A), thrown, Value::TRUE, Value::TRUE];
            return s.run_last(Machine::Settle, given);
        }
    };
    s.run_last(Machine::Settle, [promise, what, Value::FALSE, Value::TRUE])
}

/// The members of the mixin.
pub const BODY: &[Built] = &[
    does("bodyUsed", |call| {
        let whose = Whose::of(call.interpreter, call.mem, call.this_node());
        let is_used = whose.body(call.mem) != Value::NULL && whose.is_used(call.mem);
        Ok(Value::boolean(is_used))
    }),
    does("arrayBuffer", |call| consume(call, BUFFER)),
    does("bytes", |call| consume(call, BYTES)),
    does("text", |call| consume(call, TEXT)),
    does("json", |call| consume(call, JSON)),
];

fn this(call: &Call<'_, '_>) -> Ref<Response> {
    let this = call.this.as_object();
    let this = this.expect("`this` is checked before an algorithm runs");
    of(platform::state(call.mem, this))
}

/// §5.5 "initialize a response" with what a ResponseInit was converted to and a body with its type.
fn initialized(
    call: &mut Call<'_, '_>,
    init: Value,
    body: Option<(Value, Option<&'static str>)>,
) -> Result<Ref<Response>, Stop> {
    let field = |call: &Call<'_, '_>, i| {
        let fields = call.mem.get(Row::at(init)).cells;
        fields.get(call.mem, i).expect("a member of a ResponseInit")
    };
    let [given, status, status_text] = [0, 1, 2].map(|i| field(call, i));
    let store = call.interpreter.store;
    let status = status.as_number().expect("a number was made of it") as u32;
    if !(200..=599).contains(&status) {
        let why = format!("The status provided ({status}) is outside the range [200, 599].");
        let why = web(store).message(web(store).context_of(store, call.mem, call.callee), &why);
        return Err(call.range_error(&why));
    }
    // RFC 9112 §4 reason-phrase.
    let is_said = |unit: u16| matches!(unit, 0x09 | 0x20..=0x7E | 0x80..=0xFF);
    if !text::whole(store, call.mem, status_text)
        .units()
        .all(is_said)
    {
        return Err(type_error(call, "Invalid statusText"));
    }
    let list = Headers::new(call.mem, Guard::Response, List::default());
    if given != Value::HOLE
        && let Err(why) = Headers::fill(store, call.mem, list, given)
    {
        return Err(type_error(call, &why));
    }
    let is_null_body = matches!(status, 204 | 205 | 304);
    if is_null_body && body.is_some() {
        return Err(type_error(
            call,
            "Response with null body status cannot have body",
        ));
    }
    let bytes = body.map_or(Value::NULL, |body| body.0);
    if let Some(kind) = body.and_then(|body| body.1) {
        typed(store, call.mem, list, kind);
    }
    let (r, new) = call.mem.make::<Response>(0);
    (new.kind, new.status, new.status_text) = (Filter::Default as u16, status, status_text);
    (new.url, new.body) = (Value::name(Name::EMPTY.0), bytes);
    (new.headers, new.headers_object) = (list, Value::HOLE);
    Ok(r)
}

/// Gives a list that has no Content-Type that of the body.
pub fn typed(store: &Store, mem: &mut Mem, list: Ref<Headers>, kind: &str) {
    if Headers::get(store, mem, list, "content-type").is_none() {
        let name = Value::name(store.name("Content-Type").0);
        let kind = Value::name(store.name(kind).0);
        let added = Headers::add(store, mem, list, name, kind, false);
        debug_assert!(added.is_ok(), "a type of ours is a header's value");
    }
}

pub const RESPONSE: &[Built] = &[
    does(NEW, |call| {
        let body = match call.given(0) {
            Value::NULL => None,
            v => Some(extracted(call.interpreter, call.mem, v)?),
        };
        let r = initialized(call, call.given(1), body)?;
        let r = object(call.interpreter, call.mem, r);
        platform::made(call, r)
    }),
    does("error", |call| {
        let empty = Value::name(Name::EMPTY.0);
        let headers = Headers::new(call.mem, Guard::Immutable, List::default());
        let (r, new) = call.mem.make::<Response>(0);
        (new.kind, new.url, new.status_text) = (Filter::Error as u16, empty, empty);
        (new.headers, new.headers_object, new.body) = (headers, Value::HOLE, Value::NULL);
        Ok(Value::object(object(call.interpreter, call.mem, r)))
    }),
    does("redirect", |call| {
        let address = call.text_of(0).expect("a USVString");
        let (document, given) = (window::document(call.interpreter, call.mem), call.given(0));
        let found = address::resolve(call.interpreter, call.mem, document, given);
        let Resolved::Is(place) = found else {
            return Err(type_error(
                call,
                &format!("Failed to parse URL from {address}"),
            ));
        };
        let status = call.given(1).as_number().expect("a number was made of it") as u32;
        if !matches!(status, 301 | 302 | 303 | 307 | 308) {
            let store = call.interpreter.store;
            let of = web(store).context_of(store, call.mem, call.callee);
            let why = web(store).message(of, "Invalid status code");
            return Err(call.range_error(&why));
        }
        let store = call.interpreter.store;
        let name = Value::name(store.name("location").0);
        let list = List::default().extend(call.mem, [name, place]);
        let headers = Headers::new(call.mem, Guard::Immutable, list);
        let empty = Value::name(Name::EMPTY.0);
        let (r, new) = call.mem.make::<Response>(0);
        (new.kind, new.status) = (Filter::Default as u16, status);
        (new.url, new.status_text, new.body) = (empty, empty, Value::NULL);
        (new.headers, new.headers_object) = (headers, Value::HOLE);
        Ok(Value::object(object(call.interpreter, call.mem, r)))
    }),
    does("type", |call| {
        let kind = KINDS[usize::from(call.mem.get(this(call)).kind)];
        Ok(Value::name(call.interpreter.store.name(kind).0))
    }),
    does("url", |call| {
        let r = this(call);
        Ok(address(call.interpreter.store, call.mem, r))
    }),
    does("redirected", |call| {
        Ok(Value::boolean(call.mem.get(this(call)).redirected != 0))
    }),
    does("status", |call| {
        Ok(Value::int(call.mem.get(this(call)).status as i32))
    }),
    does("ok", |call| {
        let status = call.mem.get(this(call)).status;
        Ok(Value::boolean((200..300).contains(&status)))
    }),
    does("statusText", |call| {
        Ok(call.mem.get(this(call)).status_text)
    }),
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
    does("clone", |call| {
        let r = this(call);
        let of = call.mem.get(r);
        if of.is_used != 0 && of.body != Value::NULL {
            return Err(type_error(call, "Response body is already used"));
        }
        let (kind, status, redirected) = (of.kind, of.status, of.redirected);
        let (url, status_text, body) = (of.url, of.status_text, of.body);
        let headers = Headers::copy(call.mem, of.headers);
        let (r, new) = call.mem.make::<Response>(0);
        (new.kind, new.status, new.redirected) = (kind, status, redirected);
        (new.url, new.status_text, new.body) = (url, status_text, body);
        (new.headers, new.headers_object) = (headers, Value::HOLE);
        Ok(Value::object(object(call.interpreter, call.mem, r)))
    }),
];

/// §5.5 the static `json()`, whose value the page's code may write.
pub const MADE_OF_JSON: &[Built] = &[steps("static json", 1, |s| {
    if s.stage() == 0 {
        let json = s.interpreter.intrinsic(s.mem, Intrinsic::Json);
        let name = Key::Name(s.interpreter.store.name("stringify"));
        let stringify = s.interpreter.get_now(s.mem, json, name);
        return s.call(stringify, Value::UNDEFINED, &[s.given(0)], OWN, 1);
    }
    let written = s.at(OWN);
    if written == Value::UNDEFINED {
        return crate::member::next_type_error(s, "The data is not JSON serializable");
    }
    let given = [s.given(0), s.given(1)];
    let callee = s.object(A);
    let mut call = Call {
        interpreter: s.interpreter,
        mem: s.mem,
        this: Value::UNDEFINED,
        arguments: &given,
        new_target: Value::UNDEFINED,
        callee,
        with: Value::HOLE,
    };
    let body = encoded(call.interpreter.store, call.mem, written);
    match initialized(&mut call, given[1], Some((body, Some("application/json")))) {
        Ok(r) => Next::Return(Value::object(object(call.interpreter, call.mem, r))),
        Err(stop) => crate::member::next(stop),
    }
})];
