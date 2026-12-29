//! Resource Timing §4.3 The PerformanceResourceTiming Interface and Navigation Timing §4.3 The PerformanceNavigationTiming interface: when
//! the parts of a load were done and how large it was.
//!
//! Each is one `Row` of `PARTS`, a hole where a part has not come. That of the window's own document is its loop's, which the steps of the
//! load write as they come (HTML §3.1.3 "load timing info"), and the entry that a script has is of the same row.
//!
//! Residual. Not covered: when the document before was unloaded; the entry of the page's icon; the times of a frame that another renderer
//! shows, which its container has as if they were kept from it; and that a `fetch()` whose reply says `no-store` has no entry until the reply is
//! read. The next diff builds: the first with the renderer that says it. Absence shows as: a reload whose `unloadEventStart` is 0.

use crate::address;
use crate::frames;
use crate::member::{Built, does, web};
use crate::performance;
use crate::platform;
use crate::request::{self, Ahead, Request, Use};
use crate::tasks;
use crate::visit::{Load, Navigated, Routed, Sizes, Timing};
use crate::window;
use mime_sniff::MimeType;
use renderer_dom::Tree;
use renderer_dom::node::Node;
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Next, Step};
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::realm::Realm;
use renderer_js::store::Store;
use renderer_js::text;

/// The first are those of every entry, see `performance::entry`. `domLoading` is of PerformanceTiming alone, and `began` of no interface: when
/// what a page loads was asked for, by the clock that each window's own begins in.
const PARTS: [&str; 48] = [
    "name",
    "entryType",
    "startTime",
    "duration",
    "initiatorType",
    "deliveryType",
    "nextHopProtocol",
    "renderBlockingStatus",
    "contentType",
    "contentEncoding",
    "redirectStart",
    "redirectEnd",
    "workerStart",
    "fetchStart",
    "domainLookupStart",
    "domainLookupEnd",
    "connectStart",
    "secureConnectionStart",
    "connectEnd",
    "requestStart",
    "responseStart",
    "firstInterimResponseStart",
    "finalResponseHeadersStart",
    "responseEnd",
    "transferSize",
    "encodedBodySize",
    "decodedBodySize",
    "responseStatus",
    "serverTiming",
    "workerRouterEvaluationStart",
    "workerCacheLookupStart",
    "workerMatchedRouterSource",
    "workerFinalRouterSource",
    "workerMatchedSourceType",
    "workerFinalSourceType",
    "unloadEventStart",
    "unloadEventEnd",
    "domLoading",
    "domInteractive",
    "domContentLoadedEventStart",
    "domContentLoadedEventEnd",
    "domComplete",
    "loadEventStart",
    "loadEventEnd",
    "type",
    "redirectCount",
    "confidence",
    "began",
];

/// A place among `PARTS`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Part(u32);

impl Part {
    pub const NAME: Part = Part::of("name");
    pub const DURATION: Part = Part::of("duration");
    pub const RESPONSE_END: Part = Part::of("responseEnd");
    pub const INTERACTIVE: Part = Part::of("domInteractive");
    pub const LOADED: [Part; 2] = [
        Part::of("domContentLoadedEventStart"),
        Part::of("domContentLoadedEventEnd"),
    ];
    pub const COMPLETE: Part = Part::of("domComplete");
    pub const LOAD: [Part; 2] = [Part::of("loadEventStart"), Part::of("loadEventEnd")];

    const fn of(name: &str) -> Part {
        let mut place = 0;
        while place < PARTS.len() {
            if is_same(PARTS[place].as_bytes(), name.as_bytes()) {
                return Part(place as u32);
            }
            place += 1;
        }
        panic!("it is none of the parts")
    }

    /// One whose name is asked for as the page runs.
    pub fn named(name: &str) -> Option<Part> {
        let place = PARTS.iter().position(|of| *of == name);
        place.map(|place| Part(place as u32))
    }
}

const fn is_same(a: &[u8], b: &[u8]) -> bool {
    let mut at = 0;
    while at < a.len() && at < b.len() && a[at] == b[at] {
        at += 1;
    }
    at == a.len() && at == b.len()
}

/// That of a document that no request brought and whose time begins now.
pub fn new(store: &Store, mem: &mut Mem) -> Ref<Row> {
    let times = List::default().extend(mem, [Value::HOLE; PARTS.len()]);
    let text = |name: &str| Value::name(store.name(name).0);
    let zero = Value::int(0);
    for (name, value) in [
        ("entryType", text("navigation")),
        ("startTime", zero),
        ("duration", zero),
        ("initiatorType", text("navigation")),
        ("deliveryType", text("cache")),
        ("nextHopProtocol", text("")),
        ("renderBlockingStatus", text("non-blocking")),
        ("contentType", text("")),
        ("contentEncoding", text("")),
        ("transferSize", zero),
        ("encodedBodySize", zero),
        ("decodedBodySize", zero),
        ("responseStatus", zero),
        ("serverTiming", text("")),
        ("workerMatchedRouterSource", text("")),
        ("workerFinalRouterSource", text("")),
        ("workerMatchedSourceType", text("")),
        ("workerFinalSourceType", text("")),
        ("domLoading", zero),
        ("type", text("navigate")),
        ("redirectCount", zero),
    ] {
        let part = Part::named(name).expect("one of them");
        times.set(mem, part.0, value);
    }
    let before = Part::of("fetchStart").0..=Part::of("responseEnd").0;
    let never = [
        "secureConnectionStart",
        "firstInterimResponseStart",
        "finalResponseHeadersStart",
    ];
    for place in before.filter(|place| !never.contains(&PARTS[*place as usize])) {
        times.set(mem, place, zero);
    }
    Row::of(mem, times)
}

/// What the window that runs has of the load of its document.
fn own(interpreter: &Interpreter<'_>, mem: &Mem) -> Cells<Value> {
    let row = mem.get(tasks::of(interpreter, mem)).times;
    *mem.get(row).cells
}

/// How much later than a navigation the first thing of its request is at the least: what is 0 to a page did not come.
const SOON: f64 = 0.1;

/// The document came by this navigation, which began before the page did, from this address, with a type and a status.
pub fn begins(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    by: &Navigated<'_>,
    (address, kind, status): (Option<&str>, &str, u32),
) {
    let store = interpreter.store;
    let all = tasks::of(interpreter, mem);
    tasks::leads(mem, all, by.lead);
    let times = own(interpreter, mem);
    let mut set = |name: &str, value: Value| {
        let part = Part::named(name).expect("one of them");
        times.set(mem, part.0, value);
    };
    let text = |text: &str| Value::name(store.name(text).0);
    let lead = Value::number(by.lead);
    set("name", address.map_or(Value::HOLE, text));
    set("domLoading", lead);
    set("type", text(HOW[by.how as usize]));
    let Some(of) = by.timing else {
        return;
    };
    let kind = MimeType::parse(kind).map(|kind| kind.minimized());
    set("contentType", text(&kind.unwrap_or_default()));
    set("responseStatus", Value::int(status as i32));
    says(store, mem, times, of, SOON);
    ends_by(mem, times, by.lead);
    let mut set = |name: &str, value: Value| {
        let part = Part::named(name).expect("one of them");
        times.set(mem, part.0, value);
    };
    set("responseEnd", lead);
    set(
        "transferSize",
        Value::number(if of.delivery.is_empty() { HEADERS } else { 0.0 }),
    );
    set("redirectCount", Value::int(of.redirects as i32));
    has_confidence(interpreter, mem);
}

/// Navigation Timing §4.5 The PerformanceTimingConfidence interface, as Chrome 159 has it for a browser that had begun before.
fn has_confidence(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let home = Home::PerformanceTimingConfidence;
    let confidence = platform::make(interpreter, mem, home, Value::HOLE);
    let place = Part::of("confidence").0;
    own(interpreter, mem).set(mem, place, Value::object(confidence));
}

/// Has no time of the row before the end of its response be later than this one.
fn ends_by(mem: &mut Mem, row: Cells<Value>, end: f64) {
    for place in Part::of("redirectStart").0..Part::RESPONSE_END.0 {
        let time = row.get(mem, place).and_then(Value::as_number);
        if time.is_some_and(|time| time > end) {
            row.set(mem, place, Value::number(end));
        }
    }
}

/// Has the row have the times of a request that began so late in the time of its window.
fn says(store: &Store, mem: &mut Mem, row: Cells<Value>, of: &Timing, start: f64) {
    let mut set = |name: &str, value: Value| {
        let part = Part::named(name).expect("one of them");
        row.set(mem, part.0, value);
    };
    let times = [
        ("fetchStart", of.fetch),
        ("domainLookupStart", of.lookup[0]),
        ("domainLookupEnd", of.lookup[1]),
        ("connectStart", of.connect[0]),
        ("connectEnd", of.connect[1]),
        ("requestStart", of.request),
        ("responseStart", of.response),
    ];
    for (name, time) in times {
        set(name, Value::number(start + time));
    }
    if of.redirects != 0 {
        set("redirectStart", Value::number(start + of.redirect[0]));
        set("redirectEnd", Value::number(start + of.redirect[1]));
    }
    let maybe = [
        ("workerStart", of.worker),
        ("workerRouterEvaluationStart", of.routed.evaluated),
        ("workerCacheLookupStart", of.routed.looked),
        ("secureConnectionStart", of.secure),
        ("firstInterimResponseStart", of.interim),
        ("finalResponseHeadersStart", of.head),
    ];
    for (name, time) in maybe.into_iter().filter(|(_, time)| *time != 0.0) {
        set(name, Value::number(start + time));
    }
    if of.delivery == "cache" {
        // As Chrome 159 has it.
        set(
            "firstInterimResponseStart",
            Value::number(start + of.response),
        );
    }
    let text = |text: &str| Value::name(store.name(text).0);
    set("nextHopProtocol", text(&of.protocol));
    set("contentEncoding", text(&of.encoding));
    set("serverTiming", text(&of.server));
    set("deliveryType", text(of.delivery));
    is_routed(store, mem, row, &of.routed);
}

/// Service Workers §2.2 "service worker timing info", what a page has of it that may know no time.
fn is_routed(store: &Store, mem: &mut Mem, row: Cells<Value>, of: &Routed) {
    for (part, source) in [
        (Part::of("workerMatchedRouterSource"), of.matched),
        (Part::of("workerFinalRouterSource"), of.by),
        // As Chrome 159 had them before.
        (Part::of("workerMatchedSourceType"), of.matched),
        (Part::of("workerFinalSourceType"), of.by),
    ] {
        row.set(mem, part.0, Value::name(store.name(source).0));
    }
}

/// The answer to the request of this number came, or its head, with this said of it. What a page has of that is told behind the last of it, by
/// `is_over`. None of what is no request of a page's to a server.
pub fn answers(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    id: u32,
    load: &Load,
) -> Option<Ref<Row>> {
    let r = request::by_number(interpreter, mem, id);
    let (store, of) = (interpreter.store, mem.get(r));
    let (address, began) = (text::whole(store, mem, of.address).to_string(), of.asked);
    let initiator = initiator(store, mem, r)?;
    if of.answer != Value::HOLE || !address.starts_with("http") {
        return None;
    }
    let is_blocking = matches!(of.purpose(), Use::Blocks | Use::RenderBlockingStyle)
        || matches!(
            request::ahead_for(mem, r),
            Some(Ahead::BlockingLink | Ahead::BlockingScript)
        );
    let of_worker = of.purpose() == Use::Worker;
    let is_reload = of.how().cache == request::How::NO_CACHE;
    let row = new(store, mem);
    let cells = *mem.get(row).cells;
    let realm = mem.get(r).realm;
    let [start, told] = frames::within(interpreter, mem, realm, |interpreter, mem| {
        let start = began - tasks::origin(interpreter, mem);
        [start, performance::coarse(interpreter, mem, start)]
    });
    let text = |text: &str| Value::name(store.name(text).0);
    for (name, value) in [
        ("name", text(&address)),
        ("entryType", text("resource")),
        ("initiatorType", text(&initiator)),
        ("deliveryType", text("")),
        ("contentType", text(&load.kind)),
        ("responseStatus", Value::int(load.status as i32)),
        ("startTime", Value::number(told)),
        ("fetchStart", Value::number(start)),
        ("began", Value::number(began)),
        ("type", text(HOW[usize::from(is_reload)])),
    ] {
        let part = Part::named(name).expect("one of them");
        cells.set(mem, part.0, value);
    }
    if is_blocking {
        let part = Part::of("renderBlockingStatus");
        cells.set(mem, part.0, text("blocking"));
    }
    if load.worker != 0.0 {
        let time = Value::number(start + load.worker);
        cells.set(mem, Part::of("workerStart").0, time);
        if !["cache", "network"].contains(&load.routed.by) {
            cells.set(mem, Part::of("fetchStart").0, time);
        }
    }
    is_routed(store, mem, cells, &load.routed);
    if let Some(timing) = &load.timing {
        says(store, mem, cells, timing, start);
        if of_worker {
            // As in Chrome 159.
            let part = Part::of("finalResponseHeadersStart");
            cells.set(mem, part.0, Value::HOLE);
        }
        let part = Part::of("redirectCount");
        cells.set(mem, part.0, Value::int(timing.redirects as i32));
    }
    Some(row)
}

/// The head of an answer that comes in pieces came: the row waits for its end at the request.
pub fn heads(interpreter: &mut Interpreter<'_>, mem: &mut Mem, id: u32, load: &Load) {
    if let Some(row) = answers(interpreter, mem, id, load) {
        let r = request::by_number(interpreter, mem, id);
        debug_assert!(mem.get(r).module == Value::HOLE, "no script waits for it");
        mem.edit(r).module = Row::value(row);
    }
}

/// The end of one whose head came, with how long it was, or of one that ended without. What came before is for tasks that wait, and so is this.
pub fn ends_answer(interpreter: &mut Interpreter<'_>, mem: &mut Mem, id: u32, load: &Load) {
    if let Some(row) = ended(interpreter, mem, id, load) {
        is_over_later(interpreter, mem, (id, row), load.sizes);
    }
}

fn ended(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    id: u32,
    load: &Load,
) -> Option<Ref<Row>> {
    let r = request::by_number(interpreter, mem, id);
    if mem.get(r).answer != Value::HOLE {
        return None;
    }
    let was = std::mem::replace(&mut mem.edit(r).module, Value::HOLE);
    match was {
        Value::HOLE => answers(interpreter, mem, id, load),
        row => Some(Row::at(row)),
    }
}

/// The page wants no more of the answer to its request.
pub fn gives_up(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let id = mem.get(r).id;
    if mem.get(r).purpose() == Use::Events {
        // What came of a stream is no answer, and Chrome 159 tells neither its status nor its type.
        if let Some(row) = mem.get(r).module.as_handle::<{ tag::STATE }, Row>() {
            let cells = *mem.get(row).cells;
            let empty = Value::name(interpreter.store.name("").0);
            cells.set(mem, Part::of("contentType").0, empty);
            cells.set(mem, Part::of("responseStatus").0, Value::int(0));
        }
    }
    let load = Load::default();
    if let Some(row) = ended(interpreter, mem, id, &load) {
        is_over(interpreter, mem, (id, row), load.sizes);
    }
}

/// The last of what `answers` made the row for came, of so many bytes: Fetch §4.12 "report timing".
pub fn is_over(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: (u32, Ref<Row>),
    sizes: Sizes,
) {
    let (realm, entry) = entry_of(interpreter, mem, of, sizes);
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        performance::loads(interpreter, mem, entry);
    });
}

/// The same in a task of its own, behind those that bring the page what came before, as in Chrome 159: who has the head of a reply goes on by
/// that. What a script reads of the body is there behind this.
pub fn is_over_later(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: (u32, Ref<Row>),
    sizes: Sizes,
) {
    let (realm, entry) = entry_of(interpreter, mem, of, sizes);
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        let machine = web(interpreter.store).load_ends;
        tasks::queue(interpreter, mem, machine, [entry]);
    });
}

/// The task behind it: `A` has the entry.
pub fn load_ends(s: &mut Step<'_, '_>) -> Next {
    performance::loads(s.interpreter, s.mem, s.at(A));
    Next::Return(Value::UNDEFINED)
}

/// The entry of a load that is over now, and the realm that hears of it.
fn entry_of(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (id, row): (u32, Ref<Row>),
    sizes: Sizes,
) -> (Ref<Realm>, Value) {
    let r = request::by_number(interpreter, mem, id);
    let realm = mem.get(r).realm;
    let entry = frames::within(interpreter, mem, realm, |interpreter, mem| {
        let cells = *mem.get(row).cells;
        let now = tasks::now(interpreter, mem);
        // The page's clock is behind that of the times by less than a millisecond, since it is told that in whole ones how long an answer took.
        ends_by(mem, cells, now);
        let start = cells.get(mem, Part::of("startTime").0);
        let start = start.and_then(Value::as_number).expect("it was just set");
        cells.set(mem, Part::RESPONSE_END.0, Value::number(now));
        let took = performance::coarse(interpreter, mem, now) - start;
        cells.set(mem, Part::DURATION.0, Value::number(took));
        // Without its times nobody is told how large it is.
        let request = cells.get(mem, Part::of("requestStart").0);
        if request != Some(Value::int(0)) {
            has_sizes(interpreter, mem, cells, sizes);
        }
        let home = Home::PerformanceResourceTiming;
        platform::make(interpreter, mem, home, Row::value(row))
    });
    (realm, Value::object(entry))
}

/// The document whose realm runs is what the request of this row brought: its time begins with that.
pub fn follows(interpreter: &mut Interpreter<'_>, mem: &mut Mem, row: Ref<Row>) {
    let from = *mem.get(row).cells;
    let number = |mem: &Mem, name: &str| {
        let part = Part::named(name).expect("one of them");
        from.get(mem, part.0).and_then(Value::as_number)
    };
    let began = number(mem, "began").expect("a row of a request");
    let start = number(mem, "startTime").expect("a row of a request");
    let all = tasks::of(interpreter, mem);
    let lead = tasks::origin(interpreter, mem) - began;
    tasks::leads(mem, all, lead);
    let to = own(interpreter, mem);
    let last = Part::of("redirectCount").0;
    let times = Part::of("redirectStart").0..=Part::RESPONSE_END.0;
    let loads = Part::of("unloadEventStart").0..Part::of("type").0;
    for place in (Part::of("deliveryType").0..=last).filter(|place| !loads.contains(place)) {
        let value = from.get(mem, place).expect("each part of it");
        let value = match value.as_number().filter(|_| times.contains(&place)) {
            Some(time) => Value::number((time - start).max(0.0)),
            None => value,
        };
        to.set(mem, place, value);
    }
    to.set(
        mem,
        Part::of("renderBlockingStatus").0,
        Value::name(interpreter.store.name("non-blocking").0),
    );
    to.set(mem, Part::of("domLoading").0, Value::number(lead));
    has_confidence(interpreter, mem);
}

/// Resource Timing §4.3 "initiatorType", as Chrome 159 has it. None of what is no resource of a page.
fn initiator(store: &Store, mem: &Mem, r: Ref<Request>) -> Option<String> {
    let of = mem.get(r);
    let named = |r: Ref<Node>| store.text(mem.get(r).name().local()).to_string();
    let element = of.element.some().map(named);
    let is_links = matches!(
        request::ahead_for(mem, r),
        Some(Ahead::Link | Ahead::BlockingLink)
    );
    let word = match of.purpose() {
        Use::Import | Use::Backdrop => "css",
        _ if is_links || element.as_deref() == Some("link") => "link",
        Use::Navigation | Use::Window | Use::FrameLoads | Use::Shown => return None,
        Use::Says
        | Use::Socket
        | Use::Kept
        | Use::Serves
        | Use::Databases
        | Use::Locks
        | Use::Weighs => {
            return None;
        }
        Use::Blocks | Use::Deferred | Use::Async | Use::Ordered => "script",
        Use::Module | Use::JsonModule | Use::TextModule | Use::StyleModule => "script",
        Use::Style | Use::BlockingStyle | Use::RenderBlockingStyle | Use::Prefetch => "link",
        Use::Font => "css",
        // Service Workers §3.6: it stands for the navigation.
        Use::Fetch if of.ahead_of().is_some() => "navigation",
        Use::Fetch => "fetch",
        Use::Exchange | Use::Pauses => "xmlhttprequest",
        Use::Beacon => "beacon",
        Use::Report | Use::Events | Use::Worker | Use::Imported => "other",
        Use::Image | Use::LazyImage => return element.or_else(|| Some("img".to_owned())),
        Use::Frame | Use::Media | Use::Track | Use::Drawing => return element,
    };
    Some(word.to_owned())
}

/// Resource Timing §4.3 "transferSize": what the headers count for.
const HEADERS: f64 = 300.0;

/// The last of the document's bytes came now, of which there were so many.
pub fn ends(interpreter: &Interpreter<'_>, mem: &mut Mem, sizes: Sizes) {
    came(interpreter, mem, Part::RESPONSE_END);
    let times = own(interpreter, mem);
    has_sizes(interpreter, mem, times, sizes);
}

fn has_sizes(interpreter: &Interpreter<'_>, mem: &mut Mem, times: Cells<Value>, sizes: Sizes) {
    let of_server = Value::name(interpreter.store.name("").0);
    let transfer = match times.get(mem, Part::of("deliveryType").0) == Some(of_server) {
        true => sizes.encoded as f64 + HEADERS,
        false => 0.0,
    };
    for (name, size) in [
        ("transferSize", transfer),
        ("encodedBodySize", sizes.encoded as f64),
        // Who may not know the one is not told the other.
        (
            "decodedBodySize",
            if sizes.encoded == 0 {
                0.0
            } else {
                sizes.decoded as f64
            },
        ),
    ] {
        let part = Part::named(name).expect("one of them");
        times.set(mem, part.0, Value::number(size));
    }
}

/// This step of the load is now.
pub fn came(interpreter: &Interpreter<'_>, mem: &mut Mem, part: Part) {
    let now = tasks::now(interpreter, mem);
    let times = own(interpreter, mem);
    times.set(mem, part.0, Value::number(now));
    if part == Part::LOAD[1] {
        let took = performance::coarse(interpreter, mem, now);
        times.set(mem, Part::DURATION.0, Value::number(took));
    }
}

/// When it came, in milliseconds since the window's time began.
pub fn time(interpreter: &Interpreter<'_>, mem: &Mem, part: Part) -> Option<f64> {
    own(interpreter, mem).get(mem, part.0)?.as_number()
}

/// Navigation Timing §4.6 Obsolete, The PerformanceNavigation interface: `type` and `redirectCount`.
pub fn navigation(interpreter: &Interpreter<'_>, mem: &Mem) -> [Value; 2] {
    let times = own(interpreter, mem);
    let [how, count] = ["type", "redirectCount"].map(|name| {
        let part = Part::named(name).expect("one of them");
        times.get(mem, part.0).expect("each part of it")
    });
    let place = HOW
        .iter()
        .position(|name| how == Value::name(interpreter.store.name(name).0));
    [Value::int(place.expect("one of them") as i32), count]
}

/// Navigation Timing §4.4 "NavigationTimingType", by the numbers of the older interface.
const HOW: [&str; 3] = ["navigate", "reload", "back_forward"];

/// The entry of the document that the window which runs has.
pub fn entry(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Value {
    let times = own(interpreter, mem);
    if times.get(mem, Part::NAME.0) == Some(Value::HOLE) {
        let document = window::document(interpreter, mem);
        let address = address::of_document(interpreter.store, mem, document);
        let address = Value::name(interpreter.store.intern(address).0);
        times.set(mem, Part::NAME.0, address);
    }
    let state = Row::value(mem.get(tasks::of(interpreter, mem)).times);
    let home = Home::PerformanceNavigationTiming;
    Value::object(platform::make(interpreter, mem, home, state))
}

/// What an entry has of this name: a time as coarse as the page has it, and 0 for one that has not come.
fn part(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    let part = Part::named(name).expect("an attribute of the interfaces");
    let this = call.this.as_object().expect("checked by who calls");
    let row = Row::at(platform::state(call.mem, this));
    let value = call.mem.get(row).cells.get(call.mem, part.0);
    Ok(match value.expect("each part of an entry") {
        Value::HOLE => Value::int(0),
        value => value.as_number().map_or(value, |time| {
            Value::number(performance::coarse(call.interpreter, call.mem, time))
        }),
    })
}

macro_rules! parts {
    ($($name:literal,)*) => { &[$(does($name, |call| part(call, $name)),)*] };
}

pub const RESOURCE: &[Built] = parts![
    "initiatorType",
    "deliveryType",
    "nextHopProtocol",
    "renderBlockingStatus",
    "contentType",
    "contentEncoding",
    "redirectStart",
    "redirectEnd",
    "fetchStart",
    "domainLookupStart",
    "domainLookupEnd",
    "connectStart",
    "secureConnectionStart",
    "connectEnd",
    "requestStart",
    "responseStart",
    "firstInterimResponseStart",
    "finalResponseHeadersStart",
    "responseEnd",
    "transferSize",
    "encodedBodySize",
    "decodedBodySize",
    "responseStatus",
    "workerStart",
    "workerRouterEvaluationStart",
    "workerCacheLookupStart",
    "workerMatchedRouterSource",
    "workerFinalRouterSource",
    "workerMatchedSourceType",
    "workerFinalSourceType",
];

pub const RESOURCE_TOO: &[Built] = &[
    does("serverTiming", server),
    does("toJSON", crate::member::to_json),
];

pub const NAVIGATION: &[Built] = parts![
    "unloadEventStart",
    "unloadEventEnd",
    "domInteractive",
    "domContentLoadedEventStart",
    "domContentLoadedEventEnd",
    "domComplete",
    "loadEventStart",
    "loadEventEnd",
    "type",
    "redirectCount",
];

pub const NAVIGATION_TOO: &[Built] = &[
    does("activationStart", |_| Ok(Value::int(0))),
    does("criticalCHRestart", |_| Ok(Value::int(0))),
    // Why a page came not out of the back/forward cache, of which there is none here: null as in Chrome of one that was never in it.
    does("notRestoredReasons", |_| Ok(Value::NULL)),
    does("confidence", |call| {
        let given = part(call, "confidence")?;
        Ok(match given.as_object() {
            Some(_) => given,
            None => Value::NULL,
        })
    }),
    does("toJSON", crate::member::to_json),
];

/// See `has_confidence`.
pub const CONFIDENCE: &[Built] = &[
    does("randomizedTriggerRate", |_| Ok(Value::number(0.499_479_8))),
    does("value", |call| {
        Ok(Value::name(call.interpreter.store.name("high").0))
    }),
    does("toJSON", crate::member::to_json),
];

/// A metric of `Server-Timing` is a `Row` of these.
const SERVER: [&str; 3] = ["name", "duration", "description"];

fn metric(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    let place = SERVER.iter().position(|of| *of == name);
    let this = call.this.as_object().expect("checked by who calls");
    let row = Row::at(platform::state(call.mem, this));
    let value = call
        .mem
        .get(row)
        .cells
        .get(call.mem, place.expect("one of them") as u32);
    Ok(value.expect("each part of a metric"))
}

pub const METRIC: &[Built] = &[
    does("name", |call| metric(call, "name")),
    does("duration", |call| metric(call, "duration")),
    does("description", |call| metric(call, "description")),
    does("toJSON", crate::member::to_json),
];

/// `serverTiming`, which is another array each time in Chrome 159.
fn server(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let header = part(call, "serverTiming")?;
    let header = text::whole(call.interpreter.store, call.mem, header).to_string();
    let mut all = Vec::new();
    for (name, duration, description) in metrics(&header) {
        let text = |text: &str| Value::name(call.interpreter.store.name(text).0);
        let of = [text(&name), Value::number(duration), text(&description)];
        let of = List::default().extend(call.mem, of);
        let state = Row::value(Row::of(call.mem, of));
        let home = Home::PerformanceServerTiming;
        let made = platform::make(call.interpreter, call.mem, home, state);
        all.push(Value::object(made));
    }
    let all = List::default().extend(call.mem, all);
    let array = call.interpreter.array(call.mem, all);
    let of = array.as_object().expect("an array");
    call.interpreter.restrict(call.mem, of, true);
    Ok(array)
}

/// Server Timing §4 "parse a server-timing header field", as Blink's ServerTimingHeader does it: the name, `dur` and `desc` of each metric.
/// The first of two parameters of a name is its value, and nothing is read behind what is no metric.
fn metrics(header: &str) -> Vec<(String, f64, String)> {
    let mut all = Vec::new();
    let mut rest = header.trim_start_matches([' ', '\t']);
    let skips = |rest: &mut &str| {
        let end = rest.find([',', ';']).unwrap_or(rest.len());
        *rest = &rest[end..];
    };
    loop {
        let name = token(&mut rest);
        if name.is_empty() {
            return all;
        }
        skips(&mut rest);
        let (mut duration, mut description) = (None, None);
        while next(&mut rest, ';') {
            let name = token(&mut rest).to_ascii_lowercase();
            if name.is_empty() {
                break;
            }
            let mut given = String::new();
            if next(&mut rest, '=') {
                given = value(&mut rest);
                skips(&mut rest);
            }
            match &name[..] {
                "dur" => _ = duration.get_or_insert(given),
                "desc" => _ = description.get_or_insert(given),
                _ => {}
            }
        }
        let duration = duration.and_then(|of| of.parse::<f64>().ok());
        let duration = duration.filter(|of| of.is_finite()).unwrap_or(0.0);
        all.push((name.to_owned(), duration, description.unwrap_or_default()));
        if !next(&mut rest, ',') {
            return all;
        }
    }
}

/// Whether that comes next, which is read then with the spaces around it.
fn next(rest: &mut &str, what: char) -> bool {
    let found = rest.trim_start_matches([' ', '\t']).strip_prefix(what);
    if let Some(found) = found {
        *rest = found.trim_start_matches([' ', '\t']);
    }
    found.is_some()
}

/// RFC 9110 §5.6.2 Tokens.
fn token<'a>(rest: &mut &'a str) -> &'a str {
    let is_of = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c);
    let end = rest.find(|c| !is_of(c)).unwrap_or(rest.len());
    let (token, behind) = rest.split_at(end);
    *rest = behind;
    token
}

/// A token, or RFC 9110 §5.6.4 a quoted string without its quotes.
fn value(rest: &mut &str) -> String {
    let Some(inside) = rest.strip_prefix('"') else {
        return token(rest).to_owned();
    };
    let mut text = String::new();
    let mut all = inside.char_indices();
    while let Some((at, c)) = all.next() {
        match c {
            '"' => {
                *rest = &inside[at + 1..];
                return text;
            }
            '\\' => text.extend(all.next().map(|(_, c)| c)),
            c => text.push(c),
        }
    }
    *rest = "";
    text
}
