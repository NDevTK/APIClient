//! Service Workers §5.4 Cache and §5.5 CacheStorage: replies that a page keeps by their requests, in the path's heap.
//!
//! Residual. Not covered: a visit finds no cache and what it wrote reaches nobody. The next diff builds: the messages by which the
//! zone keeps them, with those of the databases. Absence shows as: a page that kept a reply on one visit asks for it again on the
//! next.

use crate::body::{self, Response, Whose};
use crate::coming::{self, Whole};
use crate::fetch;
use crate::given::Given;
use crate::headers::Headers;
use crate::member::{Built, does, steps, web};
use crate::request::{self, How, Request};
use crate::streams::body as stream;
use crate::{exception, platform, root, tasks};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::promise::Reaction;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Machine, Next, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::store::Store;
use renderer_js::text;

record! {
    /// §2.1 "request response list" under its name.
    pub struct Kept = 122 {
        gap: u16,
        gap2: u32,
        name: Value,
        /// `Row`s of a request and its response.
        entries: List<Value>,
    }
}

record! {
    /// §2.1 "name to cache map" of the document's storage key.
    pub struct Caches = 123 {
        gap: u16,
        gap2: u32,
        /// Each a `Kept`, in the order they were made.
        all: List<Value>,
    }
}

fn value<T: renderer_heap::Record>(r: Ref<T>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

fn kept(v: Value) -> Ref<Kept> {
    let r = v.as_handle::<{ tag::STATE }, Kept>();
    r.expect("a cache")
}

fn caches(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Caches> {
    let of = root::partition(interpreter, mem);
    if let Some(known) = mem.get(of).caches.some() {
        return known;
    }
    let (new, _) = mem.make::<Caches>(0);
    mem.edit(of).caches = new;
    new
}

fn named(interpreter: &Interpreter<'_>, mem: &mut Mem, name: Value) -> Option<Ref<Kept>> {
    let all = caches(interpreter, mem);
    let name = text::whole(interpreter.store, mem, name);
    let is_it = |r: &Ref<Kept>| text::whole(interpreter.store, mem, mem.get(*r).name) == name;
    mem.get(all).all.iter(mem).map(kept).find(is_it)
}

/// A promise that a task fulfills with this.
fn promised(interpreter: &Interpreter<'_>, mem: &mut Mem, v: Value) -> Value {
    let promise = interpreter.new_promise(mem);
    tasks::queue(
        interpreter,
        mem,
        Machine::Settle,
        [promise, v, Value::FALSE],
    );
    promise
}

pub const WINDOW: &[Built] = &[does("caches", |call| {
    platform::same(call, "caches", Home::CacheStorage)
})];

pub const STORAGE: &[Built] = &[
    steps("match", 0, |s| {
        let given = s.given(0);
        let request = match asked(s, given) {
            Ok(request) => request,
            Err(next) => return next,
        };
        let (options, name) = (Options::of(s), s.given_field(1, 3));
        let all = caches(s.interpreter, s.mem);
        let all: Vec<Ref<Kept>> = match name {
            Value::HOLE => s.mem.get(all).all.iter(s.mem).map(kept).collect(),
            name => named(s.interpreter, s.mem, name).into_iter().collect(),
        };
        let store = s.interpreter.store;
        let found = all.into_iter().find_map(|of| {
            let found = matching(store, s.mem, of, Some(request), options);
            found.first().map(|(_, entry)| entry.1)
        });
        let found = found.map_or(Value::UNDEFINED, |r| given_back(s.interpreter, s.mem, r));
        Next::Return(promised(s.interpreter, s.mem, found))
    }),
    does("has", |call| {
        let has = named(call.interpreter, call.mem, call.given(0)).is_some();
        Ok(promised(call.interpreter, call.mem, Value::boolean(has)))
    }),
    does("open", |call| {
        let name = call.given(0);
        let known = named(call.interpreter, call.mem, name);
        let r = known.unwrap_or_else(|| {
            let (new, of) = call.mem.make::<Kept>(0);
            of.name = name;
            let all = caches(call.interpreter, call.mem);
            let list = std::mem::take(&mut call.mem.edit(all).all).push(call.mem, value(new));
            call.mem.edit(all).all = list;
            new
        });
        let made = platform::make(call.interpreter, call.mem, Home::Cache, value(r));
        Ok(promised(call.interpreter, call.mem, Value::object(made)))
    }),
    does("delete", |call| {
        let known = named(call.interpreter, call.mem, call.given(0));
        if let Some(known) = known {
            let all = caches(call.interpreter, call.mem);
            let list = std::mem::take(&mut call.mem.edit(all).all);
            let list = without(call.mem, list, |v| v == value(known));
            call.mem.edit(all).all = list;
        }
        let was_there = Value::boolean(known.is_some());
        Ok(promised(call.interpreter, call.mem, was_there))
    }),
    does("keys", |call| {
        let all = caches(call.interpreter, call.mem);
        let all = call.mem.get(all).all.iter(call.mem);
        let names: Vec<Value> = all.map(|v| call.mem.get(kept(v)).name).collect();
        let names = List::default().extend(call.mem, names);
        let names = call.interpreter.array(call.mem, names);
        Ok(promised(call.interpreter, call.mem, names))
    }),
];

fn without(mem: &mut Mem, list: List<Value>, is_out: impl Fn(Value) -> bool) -> List<Value> {
    let rest: Vec<Value> = list.iter(mem).filter(|v| !is_out(*v)).collect();
    let list = list.cut(mem, 0);
    list.extend(mem, rest)
}

/// CacheQueryOptions.
#[derive(Clone, Copy)]
struct Options {
    ignores_method: bool,
    ignores_search: bool,
    ignores_vary: bool,
}

impl Options {
    const NONE: Options = Options {
        ignores_method: false,
        ignores_search: false,
        ignores_vary: false,
    };

    /// Those of the second argument.
    fn of(s: &Step<'_, '_>) -> Options {
        let is = |field| s.given_field(1, field) == Value::TRUE;
        Options {
            ignores_method: is(0),
            ignores_search: is(1),
            ignores_vary: is(2),
        }
    }
}

/// The request that a RequestInfo stands for.
fn asked(s: &mut Step<'_, '_>, given: Value) -> Result<Ref<Request>, Next> {
    let known = given.as_object();
    let known = known.and_then(|r| fetch::is_request(s.interpreter, s.mem, r));
    match known {
        Some(known) => Ok(known),
        None => fetch::named_by(s, given),
    }
}

/// The address of a request without its fragment, and without its query if that says nothing.
fn address(store: &Store, mem: &Mem, r: Ref<Request>, options: Options) -> String {
    let address = text::whole(store, mem, mem.get(r).address).to_string();
    let end = |sign: char| address.find(sign).unwrap_or(address.len());
    let end = if options.ignores_search {
        end('#').min(end('?'))
    } else {
        end('#')
    };
    address[..end].to_owned()
}

fn is_get(store: &Store, mem: &Mem, r: Ref<Request>) -> bool {
    text::whole(store, mem, mem.get(r).method).to_string() == "GET"
}

/// An entry of a cache behind its place.
type Entry = (u32, (Ref<Request>, Ref<Response>));

/// §A.1 "Request Matches Cached Item" and "Query Cache": the entries that answer a request, or all, each with its place.
fn matching(
    store: &Store,
    mem: &mut Mem,
    of: Ref<Kept>,
    request: Option<Ref<Request>>,
    options: Options,
) -> Vec<Entry> {
    let entries: Vec<Value> = mem.get(of).entries.iter(mem).collect();
    let mut found = Vec::new();
    for (i, entry) in (0..).zip(entries) {
        let cells = *mem.get(Row::at(entry)).cells;
        let cell = |mem: &Mem, i| cells.get(mem, i).expect("a request and a response");
        let (kept, response) = (request::request(cell(mem, 0)), body::of(cell(mem, 1)));
        if let Some(asked) = request {
            let is_method = options.ignores_method || is_get(store, mem, asked);
            let address = |r| address(store, mem, r, options);
            if !is_method || address(asked) != address(kept) {
                continue;
            }
            if !options.ignores_vary && varies(store, mem, kept, response, asked) {
                continue;
            }
        }
        found.push((i, (kept, response)));
    }
    found
}

/// Whether a header that the response's `Vary` names has another value in this request than in the one it answered.
fn varies(
    store: &Store,
    mem: &mut Mem,
    kept: Ref<Request>,
    response: Ref<Response>,
    asked: Ref<Request>,
) -> bool {
    let headers = body::headers(mem, response);
    let Some(vary) = Headers::get(store, mem, headers, "vary") else {
        return false;
    };
    let vary = text::whole(store, mem, vary).to_string();
    let (kept, asked) = (mem.get(kept).headers, mem.get(asked).headers);
    vary.split(',').any(|name| {
        let name = name.trim().to_ascii_lowercase();
        let of = |mem: &mut Mem, list| {
            let value = Headers::get(store, mem, list, &name);
            value.map(|value| text::whole(store, mem, value))
        };
        of(mem, kept) != of(mem, asked)
    })
}

/// A new Response for a script of what is kept.
fn given_back(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Response>) -> Value {
    let body = mem.get(r).body;
    let copy = body::copy(mem, r, body);
    Value::object(body::object(interpreter, mem, copy))
}

fn this_cache(mem: &Mem, r: Ref<Object>) -> Ref<Kept> {
    kept(platform::state(mem, r))
}

/// §5.4 "batch cache operations" of one put: what was there for the address goes, as Chrome 159 keeps one reply for each.
fn put_in(store: &Store, mem: &mut Mem, of: Ref<Kept>, request: Ref<Request>, r: Ref<Response>) {
    let plain = Options {
        ignores_vary: true,
        ..Options::NONE
    };
    let old: Vec<u32> = matching(store, mem, of, Some(request), plain)
        .into_iter()
        .map(|(i, _)| i)
        .collect();
    take_out(mem, of, &old);
    let entry = List::default().extend(mem, [request::value(request), value(r)]);
    let entry = Row::value(Row::of(mem, entry));
    let entries = std::mem::take(&mut mem.edit(of).entries).push(mem, entry);
    mem.edit(of).entries = entries;
}

fn take_out(mem: &mut Mem, of: Ref<Kept>, places: &[u32]) {
    let entries = *mem.get(of).entries;
    let rest = (0..)
        .zip(entries.iter(mem))
        .filter(|(i, _)| !places.contains(i));
    let rest: Vec<Value> = rest.map(|(_, v)| v).collect();
    let entries = std::mem::take(&mut mem.edit(of).entries).cut(mem, 0);
    let entries = entries.extend(mem, rest);
    mem.edit(of).entries = entries;
}

/// Why a request is not one that a cache keeps an answer of.
fn unfit(store: &Store, mem: &Mem, r: Ref<Request>) -> Option<String> {
    let address = text::whole(store, mem, mem.get(r).address).to_string();
    let scheme = address.split(':').next().unwrap_or_default();
    if !matches!(scheme, "http" | "https") {
        return Some(format!("Request scheme '{scheme}' is unsupported"));
    }
    let method = text::whole(store, mem, mem.get(r).method).to_string();
    (method != "GET").then(|| format!("Request method '{method}' is unsupported"))
}

/// Why a response is not one that a cache keeps.
fn unkept(store: &Store, mem: &mut Mem, r: Ref<Response>) -> Option<&'static str> {
    let headers = body::headers(mem, r);
    let vary = Headers::get(store, mem, headers, "vary");
    let vary = vary.map(|vary| text::whole(store, mem, vary).to_string());
    if vary.is_some_and(|vary| vary.split(',').any(|name| name.trim() == "*")) {
        return Some("Vary header contains *");
    }
    if mem.get(r).status == 206 {
        return Some("Partial response (status code 206) is unsupported");
    }
    let is_taken = Whose::Response(r).is_taken(mem);
    is_taken.then_some("Response body is already used")
}

/// The request as a cache keeps it, which is no longer the script's.
fn copy_of(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) -> Ref<Request> {
    let of = mem.get(r);
    let (address, headers) = (of.address, of.headers);
    let headers = Headers::copy(mem, headers);
    let how = How {
        mode: How::NO_CORS,
        ..How::FETCH
    };
    let new = Request::new(interpreter, mem, address, how);
    mem.edit(new).headers = headers;
    new
}

pub const CACHE: &[Built] = &[
    steps("match", 0, |s| {
        let given = s.given(0);
        let request = match asked(s, given) {
            Ok(request) => request,
            Err(next) => return next,
        };
        let (of, options) = (this_cache(s.mem, s.this_node()), Options::of(s));
        let found = matching(s.interpreter.store, s.mem, of, Some(request), options);
        let found = found.first().map(|(_, entry)| entry.1);
        let found = found.map_or(Value::UNDEFINED, |r| given_back(s.interpreter, s.mem, r));
        Next::Return(promised(s.interpreter, s.mem, found))
    }),
    steps("matchAll", 0, |s| {
        let found = match selected(s) {
            Ok(found) => found,
            Err(next) => return next,
        };
        let found = found.into_iter();
        let found: Vec<Value> = found
            .map(|(_, (_, r))| given_back(s.interpreter, s.mem, r))
            .collect();
        let found = List::default().extend(s.mem, found);
        let found = s.array(found);
        Next::Return(promised(s.interpreter, s.mem, found))
    }),
    steps("keys", 0, |s| {
        let found = match selected(s) {
            Ok(found) => found,
            Err(next) => return next,
        };
        let mut keys = List::default();
        for (_, (request, _)) in found {
            let copy = copy_of(s.interpreter, s.mem, request);
            let copy = request::value(copy);
            let key = platform::make(s.interpreter, s.mem, Home::Request, copy);
            keys = keys.push(s.mem, Value::object(key));
        }
        let keys = s.array(keys);
        Next::Return(promised(s.interpreter, s.mem, keys))
    }),
    steps("delete", 0, |s| {
        let given = s.given(0);
        let request = match asked(s, given) {
            Ok(request) => request,
            Err(next) => return next,
        };
        let (of, options) = (this_cache(s.mem, s.this_node()), Options::of(s));
        let found = matching(s.interpreter.store, s.mem, of, Some(request), options);
        let places: Vec<u32> = found.iter().map(|(i, _)| *i).collect();
        take_out(s.mem, of, &places);
        let did = Value::boolean(!places.is_empty());
        Next::Return(promised(s.interpreter, s.mem, did))
    }),
    steps("put", 0, |s| {
        let given = s.given(0);
        let request = match asked(s, given) {
            Ok(request) => request,
            Err(next) => return next,
        };
        let store = s.interpreter.store;
        let object = s.given(1).as_object().expect("a Response");
        let response = body::response(s.mem, object);
        let why = unfit(store, s.mem, request);
        let why = why.or_else(|| unkept(store, s.mem, response).map(str::to_owned));
        if let Some(why) = why {
            return crate::member::next_type_error(s, &why);
        }
        let mut bytes = s.mem.get(response).body;
        if bytes.as_object().is_some() {
            match stream::take(s, bytes) {
                Some(taken) => bytes = taken,
                None => return Next::Gap("Cache.put() of a response whose stream goes on"),
            }
        } else if bytes != Value::NULL {
            Whose::Response(response).uses(s.mem);
        }
        let of = this_cache(s.mem, s.this_node());
        let request = copy_of(s.interpreter, s.mem, request);
        let response = body::copy(s.mem, response, bytes);
        if coming::of(s.mem, bytes).is_none() {
            put_in(store, s.mem, of, request, response);
            return Next::Return(promised(s.interpreter, s.mem, Value::UNDEFINED));
        }
        let promise = s.interpreter.new_promise(s.mem);
        let machine = web(store).cache_put;
        let given = [promise, value(of), request::value(request), value(response)];
        coming::then(s.interpreter, s.mem, bytes, machine, given);
        Next::Return(promise)
    }),
    steps("add", 0, |s| {
        let given = s.given(0);
        add(s, vec![given])
    }),
    steps("addAll", 0, |s| {
        let given = s.mem.get(Row::at(s.given(0))).cells.iter(s.mem).collect();
        add(s, given)
    }),
];

/// The body of a response came that put() keeps: the promise, the cache, the request and the response.
pub fn puts(s: &mut Step<'_, '_>) -> Next {
    let (store, promise) = (s.interpreter.store, s.at(A));
    let (of, request, response) = (kept(s.at(B)), request::request(s.at(C)), body::of(s.at(D)));
    let body = s.mem.get(response).body;
    let came = coming::whole(store, s.mem, body);
    if let Some(r) = coming::of(s.mem, body) {
        coming::lets_go(s.mem, r);
    }
    let error = match came {
        Whole::Is(bytes) => {
            s.mem.edit(response).body = bytes;
            put_in(store, s.mem, of, request, response);
            let given = [promise, Value::UNDEFINED, Value::FALSE, Value::TRUE];
            return s.run_last(Machine::Settle, given);
        }
        Whole::Failed => {
            let why = "Failed to execute 'put' on 'Cache': Cache.put() encountered a network error";
            let error = exception::object(s.interpreter, s.mem, "NetworkError", why);
            Value::object(error)
        }
        Whole::Aborted(reason) => reason,
    };
    s.run_last(Machine::Settle, [promise, error, Value::TRUE, Value::TRUE])
}

/// What the arguments of matchAll() and keys() choose.
#[allow(clippy::type_complexity)]
fn selected(s: &mut Step<'_, '_>) -> Result<Vec<Entry>, Next> {
    let given = s.given(0);
    let request = match given {
        Value::HOLE => None,
        given => Some(asked(s, given)?),
    };
    let (of, options) = (this_cache(s.mem, s.this_node()), Options::of(s));
    Ok(matching(s.interpreter.store, s.mem, of, request, options))
}

/// What addAll() waits for: its promise, the cache, how many replies are not there yet, and behind them each request with the reply.
const PROMISE: u32 = 0;
const CACHE_OF: u32 = 1;
const LEFT: u32 = 2;
const PAIRS: u32 = 3;

/// §5.4 addAll ( requests ).
fn add(s: &mut Step<'_, '_>, given: Vec<Value>) -> Next {
    let store = s.interpreter.store;
    let mut requests: Vec<Ref<Request>> = Vec::new();
    for given in given {
        let request = match asked(s, given) {
            Ok(request) => request,
            Err(next) => return next,
        };
        if let Some(why) = unfit(store, s.mem, request) {
            return crate::member::next_type_error(s, &why);
        }
        requests.push(request);
    }
    let addresses: Vec<String> = requests
        .iter()
        .map(|r| address(store, s.mem, *r, Options::NONE))
        .collect();
    let twice = (1..addresses.len()).find(|i| addresses[..*i].contains(&addresses[*i]));
    if let Some(twice) = twice {
        let why = format!("Cache.addAll(): duplicate requests ({})", addresses[twice]);
        return exception::next(s, "InvalidStateError", &why);
    }
    if requests.is_empty() {
        return Next::Return(promised(s.interpreter, s.mem, Value::UNDEFINED));
    }
    let promise = s.interpreter.new_promise(s.mem);
    let of = this_cache(s.mem, s.this_node());
    let context = Value::int(web(store).context_of(store, s.mem, s.object(A)));
    let first = [promise, value(of), Value::int(requests.len() as i32)];
    let state = List::default().extend(s.mem, first);
    let state = Row::of(s.mem, state);
    for (i, request) in requests.into_iter().enumerate() {
        let kept = copy_of(s.interpreter, s.mem, request);
        Row::push(s.mem, state, request::value(kept));
        Row::push(s.mem, state, Value::HOLE);
        let of = s.mem.get(request);
        let (address, how, headers) = (of.address, of.how(), of.headers);
        let sent = Request::new(s.interpreter, s.mem, address, how);
        let headers = Headers::copy(s.mem, headers);
        let came = s.interpreter.new_promise(s.mem);
        let new = s.mem.edit(sent);
        (new.headers, new.promise) = (headers, came);
        request::ask(s.interpreter, s.mem, sent);
        let which = [Row::value(state), Value::int(i as i32), context];
        let which = List::default().extend(s.mem, which);
        let which = Row::value(Row::of(s.mem, which));
        let machine = Value::int(web(store).cache_came.number());
        let reaction = [
            Value::int(Reaction::Runs as i32),
            machine,
            which,
            Value::HOLE,
        ];
        s.interpreter.react(s.mem, came, &reaction);
    }
    Next::Return(promise)
}

/// A reply that add() or addAll() asked for: `A` says which, `B` is the Response, or if `C` is true why there is none.
pub fn came(s: &mut Step<'_, '_>) -> Next {
    let which = *s.mem.get(s.row(A)).cells;
    let cell = |mem: &Mem, i| which.get(mem, i).expect("each part of it");
    let (state, i) = (Row::at(cell(s.mem, 0)), cell(s.mem, 1));
    let i = i.as_int().expect("which request") as u32;
    let cells = *s.mem.get(state).cells;
    let at = |mem: &Mem, i| cells.get(mem, i).expect("each part of the state");
    let promise = at(s.mem, PROMISE);
    if promise == Value::HOLE {
        return Next::Return(Value::UNDEFINED);
    }
    let store = s.interpreter.store;
    let object = s.at(B).as_object().filter(|_| s.at(C) != Value::TRUE);
    let response = object.map(|r| body::response(s.mem, r));
    let is_good = |mem: &mut Mem, r| body::is_ok(mem, r) && unkept(store, mem, r).is_none();
    let mut response = response.filter(|r| is_good(s.mem, *r));
    if let Some(r) = response {
        let body = s.mem.get(r).body;
        if let Some(coming) = coming::of(s.mem, body) {
            if !coming::is_over(s.mem, coming) {
                let machine = web(store).cache_came;
                let given = [s.at(A), s.at(B), s.at(C), Value::HOLE];
                coming::then(s.interpreter, s.mem, body, machine, given);
                return Next::Return(Value::UNDEFINED);
            }
            coming::lets_go(s.mem, coming);
            match coming::whole(store, s.mem, body) {
                Whole::Is(bytes) => s.mem.edit(r).body = bytes,
                Whole::Failed | Whole::Aborted(_) => response = None,
            }
        }
    }
    let Some(response) = response else {
        cells.set(s.mem, PROMISE, Value::HOLE);
        let context = cell(s.mem, 2).as_int().expect("the member's context");
        let why = web(store).refusal(context, "Request failed");
        let error = s.interpreter.type_error(s.mem, &why);
        return s.run_last(Machine::Settle, [promise, error, Value::TRUE]);
    };
    cells.set(s.mem, PAIRS + i * 2 + 1, value(response));
    let left = at(s.mem, LEFT).as_int().expect("a count") - 1;
    cells.set(s.mem, LEFT, Value::int(left));
    if left > 0 {
        return Next::Return(Value::UNDEFINED);
    }
    let of = kept(at(s.mem, CACHE_OF));
    for i in (PAIRS..cells.len()).step_by(2) {
        let (request, response) = (at(s.mem, i), at(s.mem, i + 1));
        put_in(
            store,
            s.mem,
            of,
            request::request(request),
            body::of(response),
        );
    }
    s.run_last(Machine::Settle, [promise, Value::UNDEFINED, Value::FALSE])
}
