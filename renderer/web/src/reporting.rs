//! Reporting API: the endpoints that a document's response names, the reports about it, who observes them, and their way to an endpoint. A
//! document sends its reports itself, as the page's own act, so what a path does that nobody took is sent for nobody.
//!
//! When they go is Chrome 159's: one at once, and those of the next minute together at its end, or as the document leaves. Chrome keeps a page that
//! is left for a way back, and has its reports go at the end of the minute; here no page is kept, so they go with it.
//!
//! Residual. Not covered: the answer of an endpoint, which with a 410 is one no more and is asked again after a failure (§3.5.1), and the groups of
//! the older header `Report-To`, which are of an origin and outlive its documents. The next diff builds: a request of `Use::Report` that hears its
//! answer, and the zone's record of the groups by origin. Absence shows as: a report that an endpoint which was down for a moment never has, and
//! none for a page that states its endpoints by `Report-To` alone.
//!
//! Residual. Not covered: a `deprecation` or an `intervention` report, of which Chrome 159 makes one for each feature of its lists that a page uses.
//! The next diff builds: a `DeprecationReportBody` made where the first of those features that we have is called. Absence shows as: an observer
//! that hears nothing of `webkitRequestAnimationFrame()`, for which the pages of WPT /reporting/ wait.

use crate::body::{self, Response};
use crate::given::Given;
use crate::headers::Headers;
use crate::member::{Built, NEW, does, web};
use crate::platform;
use crate::request::{self, How, Request, Use};
use crate::security_policy;
use crate::tasks;
use crate::window;
use csp::structured::{self, Item, Member};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Next, OWN, Step};
use renderer_js::object::{Class, ObjectValue, Row};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::store::PLAIN;
use renderer_js::text;
use url::Url;

record! {
    /// What a window has for its reports: §3.1 and §4.
    pub struct Reporting = 176 {
        /// Whether a `delivers` waits for the end of the minute.
        is_planned: u16,
        gap: u32,
        /// "Endpoints": the name and the address of each, one after the other.
        endpoints: List<Value>,
        /// "Registered reporting observer list".
        observers: List<Value>,
        /// "Report buffer", of `Row`s: see `KIND`.
        seen: List<Value>,
        /// "Reports", as far as they have an endpoint: the `Row` of each, the address, and the time.
        waits: List<Value>,
        /// When the last was sent, or a hole.
        sent: Value,
    }
}

pub const HEADER: &str = "reporting-endpoints";

/// How long after one that was sent the next are: net::ReportingPolicy::delivery_interval.
const INTERVAL: f64 = 60_000.0;

/// How many reports of a type the buffer has.
const KEPT: usize = 100;

/// The cells of a report: its type, its address, the `Row` of its body with the interface of that, its object once a script had it, and the `Row` of
/// the place of what it is about until its body has that: see `body`.
const KIND: u32 = 0;
const ADDRESS: u32 = 1;
const BODY: u32 = 2;
const HOME: u32 = 3;
const OBJECT: u32 = 4;
const PLACE: u32 = 5;

/// The cells of an observer: its callback, the types it wants, a `Row` of names, whether it wants those from before, and its "report queue".
const CALLBACK: u32 = 0;
const TYPES: u32 = 1;
const BUFFERED: u32 = 2;
const QUEUE: u32 = 3;

/// What a violation of a Content Security Policy says, in the order in which Chrome 159 writes it. The first three are its place: see `body`.
pub const VIOLATION: [&str; 11] = [
    "sourceFile",
    "lineNumber",
    "columnNumber",
    "documentURL",
    "referrer",
    "blockedURL",
    "effectiveDirective",
    "originalPolicy",
    "sample",
    "disposition",
    "statusCode",
];

/// The names of what the body of this interface says.
fn members(home: Home) -> &'static [&'static str] {
    match home {
        Home::CSPViolationReportBody => &VIOLATION,
        home => unreachable!("no report has the body {home:?}"),
    }
}

/// That of the window, which is made if it has none.
fn own(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Reporting> {
    let window = window::window(interpreter, mem);
    mem.get(window).reporting.some().unwrap_or_else(|| {
        let (r, new) = mem.make::<Reporting>(0);
        new.sent = Value::HOLE;
        mem.edit(window).reporting = r;
        r
    })
}

/// §3.3 "Process reporting endpoints for response", of the values of the header `Reporting-Endpoints` and the address of the response. Chrome 159
/// takes none of a header with a value that is no string, and none from or at what is no HTTPS.
fn endpoints(header: &str, address: &str) -> Vec<(String, String)> {
    let is_secure = |url: &Url| url.scheme() == "https";
    let base = Url::parse(address, None).filter(is_secure);
    let (Some(base), Some(all)) = (base, structured::dictionary(header)) else {
        return Vec::new();
    };
    let all = all.into_iter().map(|(name, member)| match member {
        Member::Item(Item::Text(address)) => Some((name, address)),
        _ => None,
    });
    let all: Option<Vec<_>> = all.collect();
    let all = all.unwrap_or_default().into_iter();
    let resolved = all.filter_map(|(name, address)| {
        let url = Url::parse(&address, Some(&base)).filter(is_secure)?;
        Some((name, url.to_string()))
    });
    resolved.collect()
}

/// "Initialize a global's endpoint list" of the window, whose response had this header.
pub fn begin(interpreter: &Interpreter<'_>, mem: &mut Mem, header: &str) {
    let address = window::visited(interpreter, mem, "location.href");
    let all = endpoints(header, &address);
    if all.is_empty() {
        return;
    }
    let name = |of: &str| Value::name(interpreter.store.name(of).0);
    let cells: Vec<Value> = all
        .iter()
        .flat_map(|of| [name(&of.0), name(&of.1)])
        .collect();
    let r = own(interpreter, mem);
    let cells = List::default().extend(mem, cells);
    mem.edit(r).endpoints = cells;
}

/// The same of the response that brought the window's document or worker.
pub fn of_reply(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Response>) {
    let headers = body::headers(mem, r);
    if let Some(value) = Headers::get(interpreter.store, mem, headers, HEADER) {
        let value = text::whole(interpreter.store, mem, value).to_string();
        begin(interpreter, mem, &value);
    }
}

/// §3.4.1 "Generate and queue a report" about the window's document. `body`: a value for each of `members`, a name, a number or null. `place`: the
/// `Row` of its first three, which `Interpreter::place_of_step` fills behind this step.
pub fn generate(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    (kind, destination): (&str, &str),
    (home, body, place): (Home, &[Value], Ref<Row>),
) {
    let address = window::visited(interpreter, mem, "location.href");
    let address = match Url::parse(&address, None) {
        Some(url) if matches!(url.scheme(), "http" | "https") => {
            security_policy::stripped(&address)
        }
        _ => address,
    };
    let report = made(interpreter, mem, (kind, &address), (home, body));
    set(mem, report, PLACE, Row::value(place));
    notify(interpreter, mem, report);
    queue(interpreter, mem, report, destination);
}

/// The same about a document that is not shown, which came from `own` with this header: nobody observes it, and it goes at once. It says no more
/// of that address than its origin.
pub fn generate_for_none(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (own, header): (&Url, &str),
    (kind, destination): (&str, &str),
    body: (Home, &[Value]),
) {
    let all = endpoints(header, &own.to_string());
    let Some((_, to)) = all.into_iter().find(|(name, _)| name == destination) else {
        return;
    };
    let address = format!("{}/", own.origin());
    let report = made(interpreter, mem, (kind, &address), body);
    let report = serialized(interpreter, mem, report, 0.0);
    let to = Value::name(interpreter.store.name(&to).0);
    deliver(interpreter, mem, to, &format!("[{report}]"));
}

/// The `Row` of a report of this type about what has this address.
fn made(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    (kind, address): (&str, &str),
    (home, body): (Home, &[Value]),
) -> Ref<Row> {
    debug_assert_eq!(body.len(), members(home).len(), "a value for each");
    let name = |text: &str| Value::name(interpreter.store.name(text).0);
    let body = List::default().extend(mem, body.iter().copied());
    let body = Row::value(Row::of(mem, body));
    let home = Value::int(home as i32);
    let cells = [
        name(kind),
        name(address),
        body,
        home,
        Value::HOLE,
        Value::HOLE,
    ];
    let cells = List::default().extend(mem, cells);
    Row::of(mem, cells)
}

fn cell(mem: &Mem, r: Ref<Row>, i: u32) -> Value {
    mem.get(r).cells.get(mem, i).expect("each of its cells")
}

fn set(mem: &mut Mem, r: Ref<Row>, i: u32, v: Value) {
    let cells = *mem.get(r).cells;
    cells.set(mem, i, v);
}

/// The `Row` of its body, with the place of what it is about.
fn body(interpreter: &Interpreter<'_>, mem: &mut Mem, report: Ref<Row>) -> Ref<Row> {
    let body = Row::at(cell(mem, report, BODY));
    let place = cell(mem, report, PLACE);
    if place != Value::HOLE {
        set(mem, report, PLACE, Value::HOLE);
        let place: Vec<Value> = mem.get(Row::at(place)).cells.iter(mem).collect();
        if let [address, line, column] = place[..] {
            let address = text::whole(interpreter.store, mem, address).to_string();
            let file = interpreter
                .store
                .name(&security_policy::source_file(address));
            for (i, of) in [Value::name(file.0), line, column].into_iter().enumerate() {
                set(mem, body, i as u32, of);
            }
        }
    }
    body
}

fn state(mem: &Mem, observer: Value) -> Ref<Row> {
    let observer = observer.as_object().expect("an observer is an object");
    Row::at(platform::state(mem, observer))
}

/// §4.2 "Notify reporting observers on scope with report".
fn notify(interpreter: &Interpreter<'_>, mem: &mut Mem, report: Ref<Row>) {
    let r = own(interpreter, mem);
    let observers: Vec<Value> = mem.get(r).observers.iter(mem).collect();
    for observer in observers {
        add(interpreter, mem, observer, report);
    }
    let kind = cell(mem, report, KIND);
    let mut seen: Vec<Value> = mem.get(r).seen.iter(mem).collect();
    seen.push(Row::value(report));
    let is_its = |of: &&Value| cell(mem, Row::at(**of), KIND) == kind;
    if seen.iter().filter(is_its).count() > KEPT {
        let first = seen.iter().position(|of| is_its(&of));
        seen.remove(first.expect("just counted"));
    }
    let seen = List::default().extend(mem, seen);
    mem.edit(r).seen = seen;
}

/// §4.3 "Add report to observer".
fn add(interpreter: &Interpreter<'_>, mem: &mut Mem, observer: Value, report: Ref<Row>) {
    let own = state(mem, observer);
    let wants = *mem.get(Row::at(cell(mem, own, TYPES))).cells;
    let kind = cell(mem, report, KIND);
    if !wants.is_empty() && !wants.iter(mem).any(|of| of == kind) {
        return;
    }
    let queue = Row::at(cell(mem, own, QUEUE));
    Row::push(mem, queue, Row::value(report));
    if mem.get(queue).cells.len() == 1 {
        let machine = web(interpreter.store).tells_reports;
        tasks::queue(interpreter, mem, machine, [observer]);
    }
}

/// What the observer's queue has, as objects, which it has no more.
fn take(interpreter: &mut Interpreter<'_>, mem: &mut Mem, observer: Value) -> Value {
    let queue = Row::at(cell(mem, state(mem, observer), QUEUE));
    let reports = std::mem::take(&mut mem.edit(queue).cells);
    let reports: Vec<Value> = reports.iter(mem).collect();
    let made = reports.into_iter().map(|of| {
        let report = Row::at(of);
        let known = cell(mem, report, OBJECT);
        if known != Value::HOLE {
            return known;
        }
        let home = cell(mem, report, HOME).as_int().expect("a number");
        let home = Home::number(home as usize);
        let body = Row::value(body(interpreter, mem, report));
        let body = Value::object(platform::make(interpreter, mem, home, body));
        let cells = [cell(mem, report, KIND), cell(mem, report, ADDRESS), body];
        let cells = List::default().extend(mem, cells);
        let state = Row::value(Row::of(mem, cells));
        let made = Value::object(platform::make(interpreter, mem, Home::Report, state));
        set(mem, report, OBJECT, made);
        made
    });
    let made: Vec<Value> = made.collect();
    let made = List::default().extend(mem, made);
    interpreter.array(mem, made)
}

pub const OBSERVER: &[Built] = &[
    does(NEW, |call| {
        // The members of the options lie in the order of their names.
        let [buffered, types] = [0, 1].map(|i| call.given_field(1, i));
        let types: Vec<Value> = match types {
            Value::HOLE => Vec::new(),
            types => call.mem.get(Row::at(types)).cells.iter(call.mem).collect(),
        };
        let store = call.interpreter.store;
        let name = |v| Value::name(store.intern(text::whole(store, call.mem, v)).0);
        let types: Vec<Value> = types.into_iter().map(name).collect();
        let [types, queue] = [types, Vec::new()].map(|cells| {
            let cells = List::default().extend(call.mem, cells);
            Row::value(Row::of(call.mem, cells))
        });
        let cells = [call.given(0), types, buffered, queue];
        let cells = List::default().extend(call.mem, cells);
        let state = Row::value(Row::of(call.mem, cells));
        let r = platform::make(call.interpreter, call.mem, Home::ReportingObserver, state);
        platform::made(call, r)
    }),
    does("observe", |call| {
        let (r, this) = (own(call.interpreter, call.mem), call.this);
        if !call
            .mem
            .get(r)
            .observers
            .iter(call.mem)
            .any(|of| of == this)
        {
            let all = std::mem::take(&mut call.mem.edit(r).observers).push(call.mem, this);
            call.mem.edit(r).observers = all;
        }
        let state = state(call.mem, this);
        if cell(call.mem, state, BUFFERED) == Value::TRUE {
            set(call.mem, state, BUFFERED, Value::FALSE);
            let seen: Vec<Value> = call.mem.get(r).seen.iter(call.mem).collect();
            for report in seen {
                add(call.interpreter, call.mem, this, Row::at(report));
            }
        }
        Ok(Value::UNDEFINED)
    }),
    does("disconnect", |call| {
        let (r, this) = (own(call.interpreter, call.mem), call.this);
        let mut left: Vec<Value> = call.mem.get(r).observers.iter(call.mem).collect();
        left.retain(|of| *of != this);
        let left = List::default().extend(call.mem, left);
        call.mem.edit(r).observers = left;
        Ok(Value::UNDEFINED)
    }),
    does("takeRecords", |call| {
        let this = call.this;
        Ok(take(call.interpreter, call.mem, this))
    }),
];

/// §4.4 "Invoke reporting observers with notify list", of the observer in `A` alone: Chrome 159 has a task for each, and calls one whose reports
/// were taken meanwhile with none.
pub fn tells(s: &mut Step<'_, '_>) -> Next {
    const THREW: i32 = 1;
    const RETURNED: i32 = 2;
    match s.stage() {
        0 => {
            let observer = s.at(A);
            let reports = take(s.interpreter, s.mem, observer);
            let callback = cell(s.mem, state(s.mem, observer), CALLBACK);
            s.catch_at(THREW);
            s.call(callback, observer, &[reports, observer], OWN, RETURNED)
        }
        THREW => {
            let thrown = s.caught();
            s.run(web(s.interpreter.store).report, [thrown], OWN, RETURNED)
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

fn part(call: &mut Call<'_, '_>, i: u32) -> Result<Value, Stop> {
    let this = call.this.as_object().expect("checked by who calls");
    let row = Row::at(platform::state(call.mem, this));
    Ok(cell(call.mem, row, i))
}

/// A new object with these members, which are read by their places.
fn plain(
    call: &mut Call<'_, '_>,
    names: &[&str],
    mut value: impl FnMut(&mut Call<'_, '_>, usize) -> Result<Value, Stop>,
) -> Result<Value, Stop> {
    let above = call
        .interpreter
        .intrinsic(call.mem, Intrinsic::ObjectPrototype);
    let made = call
        .interpreter
        .object_of(call.mem, Class::Ordinary, above, &[]);
    for (i, name) in names.iter().enumerate() {
        let value = value(call, i)?;
        let key = Key::Name(call.interpreter.store.name(name));
        call.interpreter
            .define_own(call.mem, made, key, value, PLAIN);
    }
    Ok(Value::object(made))
}

pub const REPORT: &[Built] = &[
    does("type", |call| part(call, 0)),
    does("url", |call| part(call, 1)),
    does("body", |call| part(call, 2)),
    does("toJSON", |call| {
        plain(call, &["type", "url", "body"], |call, i| {
            let own = part(call, i as u32)?;
            match own.as_object() {
                Some(body) => said(call, body),
                None => Ok(own),
            }
        })
    }),
];

/// What this body says, as an object of the script's own.
fn said(call: &mut Call<'_, '_>, body: Ref<renderer_js::object::Object>) -> Result<Value, Stop> {
    let home = platform::home(call.mem, body).expect("a body is the web's");
    let row = Row::at(platform::state(call.mem, body));
    plain(call, members(home), |call, i| {
        Ok(cell(call.mem, row, i as u32))
    })
}

fn to_json(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let this = call.this.as_object().expect("checked by who calls");
    said(call, this)
}

pub const REPORT_BODY: &[Built] = &[does("toJSON", to_json)];

macro_rules! parts {
    ($all:ident: $($name:literal,)*) => {
        &[$(does($name, |call| {
            let mut all = $all.iter();
            part(call, all.position(|of| *of == $name).expect("one of them") as u32)
        }),)* does("toJSON", to_json)]
    };
}

pub const VIOLATION_BODY: &[Built] = parts![VIOLATION:
    "documentURL",
    "referrer",
    "blockedURL",
    "effectiveDirective",
    "originalPolicy",
    "sourceFile",
    "sample",
    "disposition",
    "statusCode",
    "lineNumber",
    "columnNumber",
];

/// Has the report go to the endpoint of this name, where the document has one.
fn queue(interpreter: &Interpreter<'_>, mem: &mut Mem, report: Ref<Row>, destination: &str) {
    let r = own(interpreter, mem);
    let cells: Vec<Value> = mem.get(r).endpoints.iter(mem).collect();
    let name = Value::name(interpreter.store.name(destination).0);
    let Some(to) = cells.chunks(2).find(|of| of[0] == name) else {
        return;
    };
    let now = mem.get(interpreter.path).time;
    let waits = std::mem::take(&mut mem.edit(r).waits);
    let waits = waits.extend(mem, [Row::value(report), to[1], Value::number(now)]);
    mem.edit(r).waits = waits;
    if mem.get(r).is_planned != 0 {
        return;
    }
    let last = mem.get(r).sent.as_number();
    let due = last.map_or(now, |last| last + INTERVAL);
    let delay = (due - now).max(0.0);
    match delay > 0.0 {
        true => mem.edit(r).is_planned = 1,
        false => mem.edit(r).sent = Value::number(now),
    }
    let machine = web(interpreter.store).delivers;
    tasks::queue_later(
        interpreter,
        mem,
        machine,
        [Value::boolean(delay > 0.0)],
        delay,
    );
}

/// The first of the window's reports that wait goes to its endpoint, or with `A` all of them.
pub fn delivers(s: &mut Step<'_, '_>) -> Next {
    let is_all = s.at(A) == Value::TRUE;
    let r = own(s.interpreter, s.mem);
    if is_all {
        let now = s.mem.get(s.interpreter.path).time;
        let of = s.mem.edit(r);
        (of.is_planned, of.sent) = (0, Value::number(now));
    }
    send(s.interpreter, s.mem, is_all);
    Next::Return(Value::UNDEFINED)
}

/// The document of the window leaves, with which its reports go.
pub fn leaves(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let window = window::window(interpreter, mem);
    if !mem.get(window).reporting.is_none() {
        send(interpreter, mem, true);
    }
}

/// §3.5.1 "Send reports", which are all about one document.
fn send(interpreter: &mut Interpreter<'_>, mem: &mut Mem, is_all: bool) {
    let r = own(interpreter, mem);
    let mut cells: Vec<Value> = mem.get(r).waits.iter(mem).collect();
    let rest = match is_all {
        true => Vec::new(),
        false => cells.split_off(cells.len().min(3)),
    };
    let rest = List::default().extend(mem, rest);
    mem.edit(r).waits = rest;
    let now = mem.get(interpreter.path).time;
    let mut to: Vec<(Value, String)> = Vec::new();
    for of in cells.chunks(3) {
        let since = of[2].as_number().expect("a time");
        let one = serialized(interpreter, mem, Row::at(of[0]), (now - since).max(0.0));
        match to.iter_mut().find(|(address, _)| *address == of[1]) {
            Some((_, all)) => {
                all.push(',');
                *all += &one;
            }
            None => to.push((of[1], one)),
        }
    }
    for (address, all) in to {
        deliver(interpreter, mem, address, &format!("[{all}]"));
    }
}

/// §2.4 "Serialize a list of reports to JSON", of one, as Chrome 159 writes it: the names in the order of the alphabet, without those of nothing.
fn serialized(interpreter: &Interpreter<'_>, mem: &mut Mem, report: Ref<Row>, age: f64) -> String {
    let store = interpreter.store;
    let body = body(interpreter, mem, report);
    let mem = &*mem;
    let said = |v: Value| security_policy::quoted(&text::whole(store, mem, v));
    let home = cell(mem, report, HOME).as_int().expect("a number");
    let names = members(Home::number(home as usize)).iter();
    let body = *mem.get(body).cells;
    let mut all: Vec<(&str, Value)> = names.copied().zip(body.iter(mem)).collect();
    all.retain(|(_, value)| *value != Value::NULL);
    all.sort_unstable_by_key(|(name, _)| *name);
    let all = all
        .into_iter()
        .map(|(name, value)| match value.as_number() {
            Some(number) => format!("\"{name}\":{number}"),
            None => format!("\"{name}\":{}", said(value)),
        });
    let body = all.collect::<Vec<String>>().join(",");
    let agent = mem.get(window::window(interpreter, mem)).browser[0];
    format!(
        "{{\"age\":{},\"body\":{{{body}}},\"type\":{},\"url\":{},\"user_agent\":{}}}",
        age.floor(),
        said(cell(mem, report, KIND)),
        said(cell(mem, report, ADDRESS)),
        said(agent),
    )
}

/// §3.5.2 "Attempt to deliver reports to endpoint".
fn deliver(interpreter: &mut Interpreter<'_>, mem: &mut Mem, address: Value, reports: &str) {
    let store = interpreter.store;
    let r = Request::new(interpreter, mem, address, How::FETCH);
    let headers = mem.get(r).headers;
    body::typed(store, mem, headers, "application/reports+json");
    let bytes: Vec<u16> = reports.bytes().map(u16::from).collect();
    let bytes = text::of_units(mem, &bytes);
    let new = mem.edit(r);
    (new.method, new.body) = (Value::name(store.name("POST").0), bytes);
    new.keepalive = 1;
    new.policy = Value::name(store.name("no-referrer").0);
    new.set_purpose(Use::Report);
    request::ask(interpreter, mem, r);
}
