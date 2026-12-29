//! Service Workers §5.4 Cache and §5.5 CacheStorage: replies that a page keeps by their requests. What stands in the caches is in the path's heap, and
//! what it does to them reaches who runs the page: see `acts`.

mod acts;
pub mod does;

pub use acts::{Caches, Queue, answered, changed, does_done, of_request, of_response, reply_of};

use crate::body::{self, Response, Whose};
use crate::coming::{self, Whole};
use crate::fetch;
use crate::given::Given;
use crate::headers::Headers;
use crate::member::{Built, does, steps, web};
use crate::request::{self, How, Request};
use crate::root;
use crate::streams::body as stream;
use crate::{exception, platform, tasks};
use acts::{Act, Given as Asked};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::builtins::promise::Reaction;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Machine, Next, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::store::Store;
use renderer_js::text;

record! {
    /// §2.1 "request response list" under its name.
    pub struct Kept = 122 {
        gap: u16,
        /// That which who runs the page has it by, or 0 for one that the path alone has.
        pub number: u32,
        pub name: Value,
        /// `Row`s of a request, its response and the number of the entry, which is 0 for one that the path alone has. The body of a response is a
        /// hole where who runs the page has it, and the path does not.
        entries: List<Value>,
    }
}

fn value<T: renderer_heap::Record>(r: Ref<T>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

fn kept(v: Value) -> Ref<Kept> {
    let r = v.as_handle::<{ tag::STATE }, Kept>();
    r.expect("a cache")
}

pub const WINDOW: &[Built] = &[does("caches", |call| {
    match root::refuses(call.interpreter, call.mem, "Cache storage is") {
        Some(why) => Err(exception::throw(call, "SecurityError", &why)),
        None => Ok(acts::storage(call.interpreter, call.mem)),
    }
})];

pub const STORAGE: &[Built] = &[
    steps("match", 0, |s| {
        let given = s.given(0);
        let of = match asked(s, given) {
            Ok(request) => request::value(request),
            Err(next) => return next,
        };
        let (options, name) = (Options::of(s), s.given_field(1, 3));
        let given = Asked {
            of,
            name,
            options,
            ..Asked::default()
        };
        Next::Return(acts::does(s.interpreter, s.mem, Act::Find, given, None))
    }),
    does("has", |call| named(call, Act::Has)),
    does("open", |call| named(call, Act::Open)),
    does("delete", |call| named(call, Act::Drop)),
    does("keys", |call| {
        let given = Asked::default();
        Ok(acts::does(
            call.interpreter,
            call.mem,
            Act::Names,
            given,
            None,
        ))
    }),
];

/// Does this with the cache of the name that is given.
fn named(call: &mut Call<'_, '_>, act: Act) -> Result<Value, Stop> {
    let given = Asked {
        name: call.given(0),
        ..Asked::default()
    };
    Ok(acts::does(call.interpreter, call.mem, act, given, None))
}

/// CacheQueryOptions.
#[derive(Clone, Copy)]
pub struct Options {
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

    fn packed(self) -> i32 {
        let all = [self.ignores_method, self.ignores_search, self.ignores_vary];
        all.into_iter()
            .rev()
            .fold(0, |sum, is| sum * 2 + i32::from(is))
    }

    fn of_packed(packed: i32) -> Options {
        let is = |bit| packed & bit != 0;
        Options {
            ignores_method: is(1),
            ignores_search: is(2),
            ignores_vary: is(4),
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

/// An entry of a cache.
#[derive(Clone, Copy)]
struct Entry {
    row: Value,
    request: Ref<Request>,
    response: Ref<Response>,
}

impl Entry {
    fn number(&self, mem: &Mem) -> u32 {
        number(mem, self.row)
    }
}

fn number(mem: &Mem, row: Value) -> u32 {
    let number = mem.get(Row::at(row)).cells.get(mem, 2);
    let number = number.and_then(Value::as_number);
    number.expect("each entry has its number") as u32
}

fn entries(mem: &Mem, of: Ref<Kept>) -> Vec<Entry> {
    let entry = |row| {
        let cells = *mem.get(Row::at(row)).cells;
        let cell = |i| cells.get(mem, i).expect("a request and a response");
        Entry {
            row,
            request: request::request(cell(0)),
            response: body::of(cell(1)),
        }
    };
    mem.get(of).entries.iter(mem).map(entry).collect()
}

/// §A.1 "Request Matches Cached Item" and "Query Cache": the entries that answer a request, or all.
fn matching(
    store: &Store,
    mem: &mut Mem,
    of: Ref<Kept>,
    request: Option<Ref<Request>>,
    options: Options,
) -> Vec<Entry> {
    let mut found = entries(mem, of);
    let Some(asked) = request else {
        return found;
    };
    if !options.ignores_method && !is_get(store, mem, asked) {
        return Vec::new();
    }
    let wanted = address(store, mem, asked, options);
    found.retain(|of| {
        wanted == address(store, mem, of.request, options)
            && (options.ignores_vary || !varies(store, mem, of.request, of.response, asked))
    });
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
fn given_back(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: Entry) -> Value {
    let (body, number) = (mem.get(of.response).body, of.number(mem));
    let came = (body == Value::HOLE).then(|| acts::reads(interpreter, mem, number));
    let body = came.map_or(body, coming::value);
    let copy = body::copy(mem, of.response, body);
    let new = mem.edit(copy);
    (new.by_entry, new.coming) = (number, came.unwrap_or(Ref::NONE));
    Value::object(body::object(interpreter, mem, copy))
}

fn this_cache(mem: &Mem, r: Ref<Object>) -> Value {
    platform::state(mem, r)
}

/// §5.4 "batch cache operations" of one put: what was there for the address goes, as Chrome 159 keeps one reply for each.
fn put_in(
    store: &Store,
    mem: &mut Mem,
    of: Ref<Kept>,
    (request, response): (Ref<Request>, Ref<Response>),
    number: u32,
) {
    let plain = Options {
        ignores_vary: true,
        ..Options::NONE
    };
    let old = matching(store, mem, of, Some(request), plain);
    let old: Vec<Value> = old.into_iter().map(|of| of.row).collect();
    take_out(mem, of, &old);
    adds_row(mem, of, (request, response), number);
}

fn adds_row(
    mem: &mut Mem,
    of: Ref<Kept>,
    (request, response): (Ref<Request>, Ref<Response>),
    number: u32,
) {
    let cells = [
        request::value(request),
        value(response),
        Value::number(number.into()),
    ];
    let cells = List::default().extend(mem, cells);
    let row = Row::value(Row::of(mem, cells));
    let entries = std::mem::take(&mut mem.edit(of).entries).push(mem, row);
    mem.edit(of).entries = entries;
}

fn take_out(mem: &mut Mem, of: Ref<Kept>, rows: &[Value]) {
    if rows.is_empty() {
        return;
    }
    let entries = *mem.get(of).entries;
    let rest: Vec<Value> = entries.iter(mem).filter(|v| !rows.contains(v)).collect();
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

const IS_PART: &str = "Partial response (status code 206) is unsupported";

/// Why a response is not one that a cache keeps.
fn unkept(store: &Store, mem: &mut Mem, r: Ref<Response>) -> Option<&'static str> {
    let headers = body::headers(mem, r);
    let vary = Headers::get(store, mem, headers, "vary");
    let vary = vary.map(|vary| text::whole(store, mem, vary).to_string());
    if vary.is_some_and(|vary| vary.split(',').any(|name| name.trim() == "*")) {
        return Some("Vary header contains *");
    }
    if mem.get(r).status == 206 {
        return Some(IS_PART);
    }
    let is_taken = Whose::Response(r).is_taken(mem);
    is_taken.then_some("Response body is already used")
}

const KEPT_AS: How = How {
    mode: How::NO_CORS,
    ..How::FETCH
};

/// The request as a cache keeps it, which is no longer the script's.
fn copy_of(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) -> Ref<Request> {
    let of = mem.get(r);
    let (address, headers) = (of.address, of.headers);
    let headers = Headers::copy(mem, headers);
    let new = Request::new(interpreter, mem, address, KEPT_AS);
    mem.edit(new).headers = headers;
    new
}

pub const CACHE: &[Built] = &[
    steps("match", 0, |s| looks(s, Act::Match)),
    steps("matchAll", 0, |s| looks(s, Act::MatchAll)),
    steps("keys", 0, |s| looks(s, Act::Keys)),
    steps("delete", 0, |s| looks(s, Act::TakeOut)),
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
            let pair = [request::value(request), value(response)];
            return Next::Return(commits(s, of, &pair, None));
        }
        let promise = s.interpreter.new_promise(s.mem);
        let machine = web(store).cache_put;
        let given = [promise, of, request::value(request), value(response)];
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
    let (of, response) = (s.at(B), body::of(s.at(D)));
    let body = s.mem.get(response).body;
    let came = coming::whole(store, s.mem, body);
    if let Some(r) = coming::of(s.mem, body) {
        coming::lets_go(s.mem, r);
    }
    let error = match came {
        Whole::Is(bytes) => {
            s.mem.edit(response).body = bytes;
            let pair = [s.at(C), s.at(D)];
            commits(s, of, &pair, Some(promise));
            return Next::Return(Value::UNDEFINED);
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

/// Has the cache keep these, each a request and behind it its response. The promise of that: this one, or a new one.
fn commits(s: &mut Step<'_, '_>, cache: Value, pairs: &[Value], promise: Option<Value>) -> Value {
    let pairs = List::default().extend(s.mem, pairs.iter().copied());
    let given = Asked {
        cache,
        of: Row::value(Row::of(s.mem, pairs)),
        ..Asked::default()
    };
    acts::does(s.interpreter, s.mem, Act::Put, given, promise)
}

/// Does this with the entries of the cache that the arguments choose: all where the first is not given.
fn looks(s: &mut Step<'_, '_>, act: Act) -> Next {
    let of = match s.given(0) {
        Value::HOLE => Value::HOLE,
        given => match asked(s, given) {
            Ok(request) => request::value(request),
            Err(next) => return next,
        },
    };
    let given = Asked {
        cache: this_cache(s.mem, s.this_node()),
        of,
        options: Options::of(s),
        ..Asked::default()
    };
    Next::Return(acts::does(s.interpreter, s.mem, act, given, None))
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
    let of = this_cache(s.mem, s.this_node());
    let promise = s.interpreter.new_promise(s.mem);
    if requests.is_empty() {
        let given = [promise, Value::UNDEFINED, Value::FALSE];
        tasks::queue(s.interpreter, s.mem, Machine::Settle, given);
        return Next::Return(promise);
    }
    let context = Value::int(web(store).context_of(store, s.mem, s.object(A)));
    let first = [promise, of, Value::int(requests.len() as i32)];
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
        let error = match s.at(C) == Value::TRUE {
            true => s.at(B),
            false => {
                let why = web(store).refusal(context, "Request failed");
                s.interpreter.type_error(s.mem, &why)
            }
        };
        return s.run_last(Machine::Settle, [promise, error, Value::TRUE]);
    };
    cells.set(s.mem, PAIRS + i * 2 + 1, value(response));
    let left = at(s.mem, LEFT).as_int().expect("a count") - 1;
    cells.set(s.mem, LEFT, Value::int(left));
    if left > 0 {
        return Next::Return(Value::UNDEFINED);
    }
    let of = at(s.mem, CACHE_OF);
    let pairs: Vec<Value> = (PAIRS..cells.len()).map(|i| at(s.mem, i)).collect();
    commits(s, of, &pairs, Some(promise));
    Next::Return(Value::UNDEFINED)
}
