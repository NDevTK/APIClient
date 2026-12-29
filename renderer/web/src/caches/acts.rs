//! What scripts do to the caches of their storage key, one act after another as Chrome's `CacheStorageScheduler` has it. The path has what stands in them
//! in its heap and answers from that. What changes them, and the body of an entry that this path did not keep, is a request to who runs the page
//! (`Use::Kept`), who has the bodies: a change is the path's once that says what came of it.
//!
//! A path asks what stands in them as it first needs it. Where nobody keeps anything for it (`Done::Apart`), all of it is in its own world.
//!
//! Residual. Not covered: a change that is longer than a request may be (`Request::BODY` of the messages), as one of a file of 70 MB, which the path has
//! alone. The next diff builds: each entry of a put as a message of its own. Absence shows as: a gap that says so, and a page that finds nothing
//! of a large file on its next visit.

use super::does::{Change, Does, Done, Entry, Head, New, Of};
use super::{Kept, Options, given_back, kept, matching, put_in, take_out, value};
use crate::body::{self, Response};
use crate::coming;
use crate::headers::Headers;
use crate::platform;
use crate::request::{self, Ends, Filter, How, Reply, Request, Use};
use crate::{exception, root, tasks};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::Machine;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::realm::Intrinsic;
use renderer_js::store::Store;
use renderer_js::text;

record! {
    /// §2.1 "name to cache map" of the document's storage key.
    pub struct Caches = 123 {
        /// A `Known`.
        known: u16,
        /// How often they changed before the path knew what stands in them.
        news: u32,
        /// Each a `Kept`, in the order they were made.
        pub all: List<Value>,
    }
}

#[repr(u16)]
enum Known {
    Nothing = 0,
    /// Who runs the page said what stands in them.
    Is,
    /// Nobody keeps them.
    Apart,
}

record! {
    /// The acts of one realm.
    pub struct Queue = 174 {
        /// 1 while it is asked what stands in the caches.
        asks: u16,
        /// How many changes nobody said anything of as yet.
        changes: u32,
        /// Rows of the cells below, of which so many are begun.
        acts: List<Value>,
        begun: u32,
        /// `Caches::news` as it asked.
        news: u32,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum Act {
    /// Those of a CacheStorage: open(), delete(), has(), keys() and match().
    Open = 0,
    Drop,
    Has,
    Names,
    Find,
    /// Those of a Cache.
    Match,
    MatchAll,
    Keys,
    TakeOut,
    /// Of put(), add() and addAll().
    Put,
}

const ACTS: [Act; 10] = [
    Act::Open,
    Act::Drop,
    Act::Has,
    Act::Names,
    Act::Find,
    Act::Match,
    Act::MatchAll,
    Act::Keys,
    Act::TakeOut,
    Act::Put,
];

/// The cells of an act: which it is, its promise, its cache or a hole, the request that it looks for or a hole, or for a change the `Row` of the
/// entries, a name, and its `Options`.
const ACT: u32 = 0;
const PROMISE: u32 = 1;
const CACHE: u32 = 2;
const OF: u32 = 3;
const NAME: u32 = 4;
const OPTIONS: u32 = 5;

/// What an act is given. What it has not is a hole.
#[derive(Clone, Copy)]
pub struct Given {
    pub cache: Value,
    pub of: Value,
    pub name: Value,
    pub options: Options,
}

impl Default for Given {
    fn default() -> Given {
        Given {
            cache: Value::HOLE,
            of: Value::HOLE,
            name: Value::HOLE,
            options: Options::NONE,
        }
    }
}

fn queue_of(v: Value) -> Ref<Queue> {
    let r = v.as_handle::<{ tag::STATE }, Queue>();
    r.expect("the acts of a realm")
}

/// The object `caches` of the realm that runs, whose state is the queue of its acts.
pub fn storage(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Value {
    let global = mem.get(interpreter.realm).global;
    let object = platform::same_of(interpreter, mem, global, "caches", Home::CacheStorage);
    let r = object.as_object().expect("just made");
    if platform::state(mem, r) == Value::HOLE {
        let (new, _) = mem.make::<Queue>(0);
        let new = Value::handle::<{ tag::STATE }, _>(new);
        platform::set(mem, r, Home::CacheStorage, new);
    }
    object
}

pub fn caches(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Caches> {
    let of = root::partition(interpreter, mem);
    if let Some(known) = mem.get(of).caches.some() {
        return known;
    }
    let (new, _) = mem.make::<Caches>(0);
    mem.edit(of).caches = new;
    new
}

/// Does this behind what the realm did before. The promise of what comes of it: that which is given, or a new one.
pub fn does(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    act: Act,
    given: Given,
    promise: Option<Value>,
) -> Value {
    let storage = storage(interpreter, mem).as_object().expect("an object");
    let queue = queue_of(platform::state(mem, storage));
    let promise = promise.unwrap_or_else(|| interpreter.new_promise(mem));
    let cells = [
        Value::int(act as i32),
        promise,
        given.cache,
        given.of,
        given.name,
        Value::int(given.options.packed()),
    ];
    let cells = List::default().extend(mem, cells);
    let row = Row::value(Row::of(mem, cells));
    let acts = std::mem::take(&mut mem.edit(queue).acts).push(mem, row);
    mem.edit(queue).acts = acts;
    goes_on(interpreter, mem, queue);
    promise
}

/// Begins each act that waits for none before it: what reads the caches waits for all changes.
fn goes_on(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Queue>) {
    loop {
        let queue = mem.get(r);
        let Some(row) = queue.acts.get(mem, queue.begun) else {
            let queue = mem.edit(r);
            (queue.acts, queue.begun) = (List::default(), 0);
            return;
        };
        let (asks, changes) = (queue.asks != 0, queue.changes);
        let caches = caches(interpreter, mem);
        if mem.get(caches).known == Known::Nothing as u16 {
            if !asks {
                let news = mem.get(caches).news;
                let queue = mem.edit(r);
                (queue.asks, queue.news) = (1, news);
                asks_for(interpreter, mem, Value::HOLE, r);
            }
            return;
        }
        if changes > 0 && act_of(mem, row) != Act::Put {
            return;
        }
        mem.edit(r).begun += 1;
        begins(interpreter, mem, row, r);
    }
}

fn cell(mem: &Mem, row: Value, i: u32) -> Value {
    let cells = &mem.get(Row::at(row)).cells;
    cells.get(mem, i).expect("each part of an act")
}

fn act_of(mem: &Mem, row: Value) -> Act {
    let act = cell(mem, row, ACT).as_int().expect("which act it is");
    ACTS[act as usize]
}

/// Has who runs the page do the change that this act is, or say what stands in the caches where it is none.
fn asks_for(interpreter: &mut Interpreter<'_>, mem: &mut Mem, row: Value, queue: Ref<Queue>) {
    let r = kept_request(interpreter, mem, row);
    mem.edit(r).promise = Value::handle::<{ tag::STATE }, _>(queue);
    request::send(interpreter, mem, r, false);
}

fn kept_request(interpreter: &Interpreter<'_>, mem: &mut Mem, of: Value) -> Ref<Request> {
    let address = Value::name(interpreter.store.name("about:caches").0);
    let how = How {
        mode: How::SAME_ORIGIN,
        ..How::FETCH
    };
    let r = Request::new(interpreter, mem, address, how);
    let new = mem.edit(r);
    new.set_purpose(Use::Kept);
    new.module = of;
    r
}

fn settles(interpreter: &Interpreter<'_>, mem: &mut Mem, row: Value, with: Value, fails: bool) {
    let promise = cell(mem, row, PROMISE);
    let given = [promise, with, Value::boolean(fails), Value::TRUE];
    tasks::queue(interpreter, mem, Machine::Settle, given);
}

fn named(store: &Store, mem: &Mem, all: Ref<Caches>, name: Value) -> Option<Ref<Kept>> {
    let name = text::whole(store, mem, name);
    let is_it = |r: &Ref<Kept>| text::whole(store, mem, mem.get(*r).name) == name;
    mem.get(all).all.iter(mem).map(kept).find(is_it)
}

fn begins(interpreter: &mut Interpreter<'_>, mem: &mut Mem, row: Value, queue: Ref<Queue>) {
    let (store, all) = (interpreter.store, caches(interpreter, mem));
    let is_apart = mem.get(all).known == Known::Apart as u16;
    let [cache, of, name] = [CACHE, OF, NAME].map(|i| cell(mem, row, i));
    let options = cell(mem, row, OPTIONS).as_int().expect("its options");
    let options = Options::of_packed(options);
    let asked = (of != Value::HOLE).then_some(of);
    let act = act_of(mem, row);
    // What a change is kept under, or 0 where nobody but the path has it.
    let mut number = match cache {
        Value::HOLE => 0,
        cache => mem.get(kept(cache)).number,
    };
    let found = match act {
        Act::Open => match named(store, mem, all, name) {
            Some(known) => Value::object(object(interpreter, mem, known)),
            None if is_apart => return did(interpreter, mem, row, &Done::Apart),
            None => return changes(interpreter, mem, row, queue),
        },
        Act::Drop => match named(store, mem, all, name) {
            Some(known) => {
                number = mem.get(known).number;
                mem.get(Row::at(row)).cells.set(mem, CACHE, value(known));
                return match number {
                    0 => did(interpreter, mem, row, &Done::Apart),
                    _ => changes(interpreter, mem, row, queue),
                };
            }
            None => Value::FALSE,
        },
        Act::Has => Value::boolean(named(store, mem, all, name).is_some()),
        Act::Names => {
            let all: Vec<Value> = mem.get(all).all.iter(mem).collect();
            let names: Vec<Value> = all.iter().map(|v| mem.get(kept(*v)).name).collect();
            let names = List::default().extend(mem, names);
            interpreter.array(mem, names)
        }
        Act::Find => {
            let all: Vec<Ref<Kept>> = match name {
                Value::HOLE => mem.get(all).all.iter(mem).map(kept).collect(),
                name => named(store, mem, all, name).into_iter().collect(),
            };
            let asked = asked.map(request::request);
            let mut found = all.into_iter().filter_map(|of| {
                let found = matching(store, mem, of, asked, options);
                found.into_iter().next()
            });
            let found = found.next();
            found.map_or(Value::UNDEFINED, |of| given_back(interpreter, mem, of))
        }
        Act::Match | Act::MatchAll | Act::Keys | Act::TakeOut => {
            let (of, asked) = (kept(cache), asked.map(request::request));
            let found = matching(store, mem, of, asked, options);
            match act {
                Act::Match => {
                    let found = found.into_iter().next();
                    found.map_or(Value::UNDEFINED, |of| given_back(interpreter, mem, of))
                }
                Act::MatchAll => {
                    let found: Vec<Value> = found
                        .into_iter()
                        .map(|of| given_back(interpreter, mem, of))
                        .collect();
                    let found = List::default().extend(mem, found);
                    interpreter.array(mem, found)
                }
                Act::Keys => {
                    let mut keys = List::default();
                    for of in found {
                        let copy = super::copy_of(interpreter, mem, of.request);
                        let copy = request::value(copy);
                        let key = platform::make(interpreter, mem, Home::Request, copy);
                        keys = keys.push(mem, Value::object(key));
                    }
                    interpreter.array(mem, keys)
                }
                _ if found.is_empty() => Value::FALSE,
                _ => {
                    let is_apart = number == 0 || found.iter().all(|of| of.number(mem) == 0);
                    let rows = List::default().extend(mem, found.iter().map(|of| of.row));
                    let rows = Row::value(Row::of(mem, rows));
                    mem.get(Row::at(row)).cells.set(mem, OF, rows);
                    return match is_apart {
                        true => did(interpreter, mem, row, &Done::Apart),
                        false => changes(interpreter, mem, row, queue),
                    };
                }
            }
        }
        Act::Put if number == 0 => return did(interpreter, mem, row, &Done::Apart),
        Act::Put => return changes(interpreter, mem, row, queue),
    };
    settles(interpreter, mem, row, found, false);
}

fn changes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, row: Value, queue: Ref<Queue>) {
    mem.edit(queue).changes += 1;
    asks_for(interpreter, mem, row, queue);
}

/// A Cache of the realm that runs.
fn object(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: Ref<Kept>,
) -> Ref<renderer_js::object::Object> {
    platform::make(interpreter, mem, Home::Cache, value(of))
}

/// This came of a change. The path has it now.
fn did(interpreter: &mut Interpreter<'_>, mem: &mut Mem, row: Value, done: &Done) {
    let (store, all) = (interpreter.store, caches(interpreter, mem));
    if *done == Done::TooMuch {
        let error = exception::object(interpreter, mem, "QuotaExceededError", "Quota exceeded.");
        return settles(interpreter, mem, row, Value::object(error), true);
    }
    if *done == Done::IsPart {
        let why = format!("Failed to execute 'put' on 'Cache': {}", super::IS_PART);
        let error = interpreter.error(mem, Intrinsic::TypeErrorPrototype, &why);
        return settles(interpreter, mem, row, error, true);
    }
    let [cache, of, name] = [CACHE, OF, NAME].map(|i| cell(mem, row, i));
    let result = match act_of(mem, row) {
        Act::Open => {
            let number = match done {
                Done::Changed(Change::Opens { cache, .. }) => *cache,
                _ => 0,
            };
            let known = named(store, mem, all, name);
            let r = known.unwrap_or_else(|| adds(mem, all, number, name));
            Value::object(object(interpreter, mem, r))
        }
        Act::Drop => {
            drops(mem, all, kept(cache));
            Value::TRUE
        }
        Act::TakeOut => {
            let rows: Vec<Value> = mem.get(Row::at(of)).cells.iter(mem).collect();
            take_out(mem, kept(cache), &rows);
            Value::TRUE
        }
        Act::Put => {
            let pairs: Vec<Value> = mem.get(Row::at(of)).cells.iter(mem).collect();
            let entries = match done {
                Done::Changed(Change::Puts { entries, .. }) => &entries[..],
                _ => &[],
            };
            for (i, pair) in pairs.as_chunks::<2>().0.iter().enumerate() {
                let number = entries.get(i).map_or(0, |of| of.number);
                let pair = (request::request(pair[0]), body::of(pair[1]));
                put_in(store, mem, kept(cache), pair, number);
            }
            Value::UNDEFINED
        }
        act => unreachable!("{act:?} changes nothing"),
    };
    settles(interpreter, mem, row, result, false);
}

fn adds(mem: &mut Mem, all: Ref<Caches>, number: u32, name: Value) -> Ref<Kept> {
    let (new, of) = mem.make::<Kept>(0);
    (of.name, of.number) = (name, number);
    let list = std::mem::take(&mut mem.edit(all).all).push(mem, value(new));
    mem.edit(all).all = list;
    new
}

fn drops(mem: &mut Mem, all: Ref<Caches>, of: Ref<Kept>) {
    let list = std::mem::take(&mut mem.edit(all).all);
    let rest: Vec<Value> = list.iter(mem).filter(|v| *v != value(of)).collect();
    let list = list.cut(mem, 0).extend(mem, rest);
    mem.edit(all).all = list;
}

/// An entry that who runs the page has, of which the path has no body.
fn adds_entry(interpreter: &Interpreter<'_>, mem: &mut Mem, to: Ref<Kept>, of: &Entry) {
    let address = text::of_str(mem, &of.address);
    let request = Request::new(interpreter, mem, address, super::KEPT_AS);
    let store = interpreter.store;
    let headers = of.headers.iter();
    let headers: Vec<(Value, Value)> = headers
        .map(|(name, value)| (Value::name(store.name(name).0), text::of_str(mem, value)))
        .collect();
    mem.edit(request).headers = Headers::of_pairs(store, mem, headers.into_iter());
    let made = body::reply(interpreter, mem, &of.head);
    let response = body::of(made);
    body::filtered(mem, response);
    let is_opaque = matches!(of.head.kind, Filter::Opaque | Filter::OpaqueRedirect);
    mem.edit(response).body = match of.has_body && !is_opaque {
        true => Value::HOLE,
        false => Value::NULL,
    };
    super::adds_row(mem, to, (request, response), of.number);
}

/// What the request `r` is asked for came, or null where that who runs the page has nothing to say of it.
pub fn answered(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, answer: Value) {
    if let Some(body) = mem.get(r).coming.some() {
        let ends = match answer {
            Value::NULL => Ends::Failed,
            answer => {
                let bytes = mem.get(body::of(answer)).body;
                let bytes = body::bytes(interpreter.store, mem, bytes);
                coming::goes_on(interpreter, mem, body, &bytes);
                Ends::Whole
            }
        };
        return coming::ends(interpreter, mem, body, ends);
    }
    if answer == Value::NULL {
        does_done(interpreter, mem, r, &Done::Apart);
    }
}

/// The same of a request that asks for a change, or for what stands in them.
pub fn does_done(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, done: &Done) {
    let of = mem.edit(r);
    let (row, queue) = (std::mem::replace(&mut of.module, Value::HOLE), of.promise);
    let queue = queue_of(queue);
    if row == Value::HOLE {
        finds(interpreter, mem, queue, done);
    } else {
        let queue = mem.edit(queue);
        queue.changes = (queue.changes.checked_sub(1)).expect("each change is answered once");
        did(interpreter, mem, row, done);
    }
    goes_on(interpreter, mem, queue);
}

/// What stands in the caches is known, unless they changed on the way.
fn finds(interpreter: &Interpreter<'_>, mem: &mut Mem, queue: Ref<Queue>, done: &Done) {
    let all = caches(interpreter, mem);
    let asked = mem.edit(queue);
    asked.asks = 0;
    let news = asked.news;
    if mem.get(all).known != Known::Nothing as u16 || mem.get(all).news != news {
        return;
    }
    let Done::Found(caches) = done else {
        mem.edit(all).known = Known::Apart as u16;
        return;
    };
    mem.edit(all).known = Known::Is as u16;
    for cache in caches {
        let name = text::of_str(mem, &cache.name);
        let new = adds(mem, all, cache.number, name);
        for entry in &cache.entries {
            adds_entry(interpreter, mem, new, entry);
        }
    }
}

/// Another document, or the person, changed the caches of the document whose realm runs.
pub fn changed(interpreter: &Interpreter<'_>, mem: &mut Mem, change: &Change) {
    let all = caches(interpreter, mem);
    if mem.get(all).known != Known::Is as u16 {
        mem.edit(all).news += 1;
        return;
    }
    let by_number = |mem: &Mem, number| {
        let mut caches = mem.get(all).all.iter(mem).map(kept);
        caches.find(|of| mem.get(*of).number == number)
    };
    let cache = match change {
        Change::Opens { cache, .. }
        | Change::Deletes { cache }
        | Change::Puts { cache, .. }
        | Change::TakesOut { cache, .. } => by_number(mem, *cache),
        Change::Ends => None,
    };
    let takes = |mem: &mut Mem, of: Ref<Kept>, gone: &[u32]| {
        let all = super::entries(mem, of).into_iter();
        let all = all.filter(|of| gone.contains(&of.number(mem)));
        let rows: Vec<Value> = all.map(|of| of.row).collect();
        take_out(mem, of, &rows);
    };
    match (change, cache) {
        (Change::Opens { cache, name }, None) => {
            let name = text::of_str(mem, name);
            if named(interpreter.store, mem, all, name).is_none() {
                adds(mem, all, *cache, name);
            }
        }
        (Change::Deletes { .. }, Some(of)) => drops(mem, all, of),
        (Change::Puts { gone, entries, .. }, Some(of)) => {
            takes(mem, of, gone);
            for entry in entries {
                adds_entry(interpreter, mem, of, entry);
            }
        }
        (Change::TakesOut { entries, .. }, Some(of)) => takes(mem, of, entries),
        (Change::Ends, _) => mem.edit(all).all = List::default(),
        // The path has no such cache any more, or has it as it is.
        (_, _) => {}
    }
}

/// The bytes of an entry that this path did not keep, as they come.
pub fn reads(interpreter: &mut Interpreter<'_>, mem: &mut Mem, entry: u32) -> Ref<coming::Coming> {
    let r = kept_request(interpreter, mem, Value::number(entry.into()));
    let body = coming::begin(interpreter, mem, r, true);
    mem.edit(r).coming = body;
    request::send(interpreter, mem, r, false);
    body
}

/// What this request asks for.
pub fn of_request(store: &Store, mem: &Mem, r: Ref<Request>) -> Option<Does> {
    let of = mem.get(r);
    if of.purpose() != Use::Kept {
        return None;
    }
    let row = of.module;
    if row == Value::HOLE {
        return Some(Does::Finds);
    }
    if let Some(entry) = row.as_number() {
        return Some(Does::Reads(entry as u32));
    }
    let cache = |i| mem.get(kept(cell(mem, row, i))).number;
    let rows = || -> Vec<Value> {
        let rows = *mem.get(Row::at(cell(mem, row, OF))).cells;
        rows.iter(mem).collect()
    };
    Some(match act_of(mem, row) {
        Act::Open => Does::Opens(text::whole(store, mem, cell(mem, row, NAME)).to_string()),
        Act::Drop => Does::Deletes(cache(CACHE)),
        Act::TakeOut => {
            let numbers = rows().into_iter().map(|row| super::number(mem, row));
            Does::TakesOut(cache(CACHE), numbers.filter(|of| *of != 0).collect())
        }
        Act::Put => {
            let pairs = rows();
            let pairs = pairs.as_chunks::<2>().0.iter();
            let pairs = pairs.map(|of| new(store, mem, request::request(of[0]), body::of(of[1])));
            Does::Puts(cache(CACHE), pairs.collect())
        }
        act => unreachable!("{act:?} changes nothing"),
    })
}

/// What a response is to who runs the page.
pub fn of_response(store: &Store, mem: &Mem, r: Ref<Response>) -> Of {
    let of = mem.get(r);
    match (of.by_request, of.by_entry) {
        (0, 0) => Of::Made(body::head(store, mem, r)),
        (0, entry) => Of::Entry(entry),
        (request, _) => Of::Reply(request),
    }
}

fn new(store: &Store, mem: &Mem, request: Ref<Request>, response: Ref<Response>) -> New {
    let text = |v| text::whole(store, mem, v).to_string();
    let of = mem.get(request);
    let (address, headers) = (text(of.address), Headers::all(store, mem, of.headers));
    let of = mem.get(response);
    New {
        address,
        headers,
        of: of_response(store, mem, response),
        body: (of.body != Value::NULL).then(|| body::bytes(store, mem, of.body)),
    }
}

/// The head of a reply that who runs the page has.
pub fn reply_of(head: Head) -> Reply {
    Reply {
        url: head.address,
        status: head.status,
        status_text: head.status_text,
        headers: head.headers,
        redirected: head.redirected,
        kind: head.kind,
        ..Reply::default()
    }
}
