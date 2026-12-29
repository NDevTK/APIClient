//! What a path has its service worker hear by itself, beside what who runs the page tells it: a message of a document of its site, and a request, as a link
//! or a page of the site makes one. What the message is and where the request goes are sources, so the listener's code leads on from them.
//!
//! Residual. Not covered: a request with another method or a body, and an address outside of the scope. The next diff builds: both for the requests of pages.
//! Absence shows as: a listener that keeps what is posted while there is no network, whose endpoint for that has no record.

use super::does::Client;
use super::scope::{self, extends};
use super::{client, container_of, fetch_event, registered};
use crate::channel::data_of;
use crate::convert::{given_back, text_in};
use crate::event;
use crate::frames;
use crate::headers::Headers;
use crate::member::web;
use crate::request::{How, Request};
use crate::target;
use crate::tasks;
use crate::url_record::{self, Written};
use crate::window;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::text;
use url::Url;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
#[repr(i32)]
pub enum Made {
    /// §3.1.5 postMessage() of a document of the site.
    Message = 0,
    /// A navigation below the scope.
    Navigation,
    /// What a script of such a page asks for by its address alone.
    Request,
}

/// What Chrome 159 has a worker read of a request that no script gave a header.
const ACCEPT_DOCUMENT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,image/jxl,image/avif,image/webp,image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7";

/// The client that each of these is of. Chrome has another name for each.
const CLIENT: &str = "5d0c3e0f-6f0a-4f7e-9c53-6b1f0a4d2e71";

/// The names of the sources that one of them, of this number, has.
pub fn sources(of: Made, number: u32) -> [String; 2] {
    match of {
        Made::Message => [format!("posted {number}"), String::new()],
        _ => [
            format!("request {number} path"),
            format!("request {number} query"),
        ],
    }
}

/// Which of them the worker that the page is there for has a listener for.
pub fn heard(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Vec<Made> {
    let Some(r) = scope::the_one(interpreter, mem) else {
        return Vec::new();
    };
    let realm = mem.get(r).realm;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        let global = interpreter.intrinsic(mem, renderer_js::realm::Intrinsic::Global);
        let mut has = |name: &str| {
            let name = interpreter.store.name(name);
            target::has(interpreter, mem, global, name)
        };
        let mut all = Vec::new();
        if has("message") {
            all.push(Made::Message);
        }
        if has("fetch") {
            all.extend([Made::Navigation, Made::Request]);
        }
        all
    })
}

/// The worker hears one of them, by a task.
pub fn makes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: Made, number: u32) {
    let r = scope::the_one(interpreter, mem).expect("the page is there for one that hears it");
    let realm = mem.get(r).realm;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        let store = interpreter.store;
        let [first, second] = sources(of, number).map(|name| Value::name(store.name(&name).0));
        let given = [Value::int(of as i32), first, second];
        tasks::queue(interpreter, mem, web(store).service_makes, given);
    });
}

/// That task: `A` has which it is, and `B` and `C` the names of its sources.
pub fn made(s: &mut Step<'_, '_>) -> Next {
    const FIRST: usize = OWN;
    const SECOND: usize = OWN + 1;
    const READ: i32 = 1;
    const IS_READ: i32 = 2;
    const IS_TEXT: i32 = 3;
    const HAS_ADDRESS: i32 = 4;
    let store = s.interpreter.store;
    let is_message = s.at(A) == Value::int(Made::Message as i32);
    let empty = |text: &str| Value::name(store.name(text).0);
    let event = match (s.stage(), is_message) {
        (0, true) => return s.run(Machine::ReadSource, [s.at(B), empty("\"\"")], FIRST, READ),
        (0, false) => return s.run(Machine::ReadSource, [s.at(B), empty("")], FIRST, READ),
        (READ, true) => return s.run(Machine::ReadJson, [s.at(FIRST)], FIRST, IS_READ),
        (READ, false) => {
            return s.run(Machine::ReadSource, [s.at(C), empty("")], SECOND, IS_READ);
        }
        (_, true) => message(s, FIRST),
        (IS_READ, false) => return text_in(s, FIRST, IS_TEXT),
        (HAS_ADDRESS, false) => {
            let is_navigation = s.at(A) == Value::int(Made::Navigation as i32);
            request_event(s, s.at(FIRST), is_navigation)
        }
        (_, false) => {
            let scope = scope_of(s.interpreter, s.mem);
            let scope = Url::parse(&scope, None).expect("a scope is an address");
            let address = url_record::of_url(s.mem, &scope);
            let below = text::of_str(s.mem, scope.path());
            let path = match text::join(store, s.mem, below, s.at(FIRST)) {
                Ok(path) => path,
                Err(_) => return Next::Gap("a request whose path is longer than a text"),
            };
            let path = given_back(store, s.mem, path);
            url_record::put(s.mem, address, Written::Path, path);
            url_record::put(s.mem, address, Written::Query, s.at(SECOND));
            let address = need!(url_record::href(s, address));
            s.set(FIRST, address);
            return text_in(s, FIRST, HAS_ADDRESS);
        }
    };
    s.run_last(web(store).service_event, [event])
}

/// §2.2 "scope url" of the worker whose realm runs.
fn scope_of(interpreter: &Interpreter<'_>, mem: &mut Mem) -> String {
    let service = scope::here(interpreter, mem).expect("a service worker's realm");
    let number = mem.get(service).registration;
    let container = container_of(interpreter, mem);
    let of = registered(mem, container, number).expect("the worker began with it");
    text::whole(interpreter.store, mem, mem.get(of).scope).to_string()
}

fn message(s: &mut Step<'_, '_>, data: usize) -> Value {
    let of = Client {
        id: CLIENT.to_owned(),
        address: scope_of(s.interpreter, s.mem),
        kind: 0,
        is_nested: false,
        is_hidden: false,
        is_focused: true,
    };
    let source = client::of(s.interpreter, s.mem, &of);
    let (data, kind) = data_of(s.at(data));
    let given = [
        ("data", data),
        ("origin", window::origin(s.interpreter, s.mem)),
        ("ports", Row::value(Row::of(s.mem, List::default()))),
        ("source", source),
    ];
    let home = Home::ExtendableMessageEvent;
    let event = event::create(s.interpreter, s.mem, home, kind, 0, &given);
    let extended = extends(s.mem, event, home, 0);
    waits(s, extended);
    Value::object(event)
}

fn request_event(s: &mut Step<'_, '_>, address: Value, is_navigation: bool) -> Value {
    let store = s.interpreter.store;
    let named = |of: &str| Value::name(store.name(of).0);
    let (how, accept, destination) = match is_navigation {
        true => {
            let how = How {
                mode: How::NAVIGATE,
                credentials: How::INCLUDE,
                redirect: How::MANUAL,
                ..How::FETCH
            };
            (how, ACCEPT_DOCUMENT, "document")
        }
        false => (How::FETCH, "*/*", ""),
    };
    let r = Request::new(s.interpreter, s.mem, address, how);
    let headers = [(named("accept"), named(accept))].into_iter();
    let headers = Headers::of_pairs(store, s.mem, headers);
    s.mem.edit(r).headers = headers;
    s.mem.edit(r).set_destination(named(destination));
    let ids = match is_navigation {
        true => ["", CLIENT],
        false => [CLIENT, ""],
    };
    let of = (r, ids.map(named));
    let (event, extended) = fetch_event::event(s.interpreter, s.mem, of, 0, None);
    waits(s, extended);
    Value::object(event)
}

/// The event is one of those that the worker did not end, as those that who runs the page tells of.
fn waits(s: &mut Step<'_, '_>, extended: Ref<scope::Extended>) {
    let service = scope::here(s.interpreter, s.mem).expect("a service worker's realm");
    scope::is_open(s.mem, service, extended);
}
