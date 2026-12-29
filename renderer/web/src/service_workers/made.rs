//! What a path has its service worker hear by itself, beside what who runs the page tells it: a message of a document of its site, a request as a link or a
//! page of the site makes one, what the site's server pushes, and what the person does with a notification. What stands in each of them are sources, so the
//! listener's code leads on from them.
//!
//! Residual. Not covered: a request with another method or a body, and an address outside of the scope. The next diff builds: both for the requests of pages.
//! Absence shows as: a listener that keeps what is posted while there is no network, whose endpoint for that has no record.

use super::does::{Client, State};
use super::scope::{self, extends};
use super::{Registered, client, container_of, fetch_event, has_active, registered, stood, value};
use crate::channel::data_of;
use crate::convert::{given_back, text_in};
use crate::event;
use crate::frames;
use crate::headers::Headers;
use crate::member::web;
use crate::notification;
use crate::push;
use crate::request::{How, Request};
use crate::target;
use crate::tasks;
use crate::url_record::{self, Written};
use crate::window;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step};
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
    /// Push API §10.1 "Receiving a push message".
    Pushed,
    /// Notifications §2.6 "activating a notification": the last one that the path shows, or one from before, and §2.7 the same of one that is closed.
    Clicked,
    Closed,
    /// Push API §10.2 "The pushsubscriptionchange event": the subscription of the registration is over.
    Changed,
}

impl Made {
    /// The type of its event.
    fn kind(self) -> &'static str {
        match self {
            Made::Message => "message",
            Made::Navigation | Made::Request => "fetch",
            Made::Pushed => "push",
            Made::Clicked => "notificationclick",
            Made::Closed => "notificationclose",
            Made::Changed => "pushsubscriptionchange",
        }
    }

    fn of(v: Value) -> Made {
        let all = |of: &Made| Value::int(*of as i32) == v;
        ALL.into_iter().find(all).expect("one of them")
    }
}

const ALL: [Made; 7] = [
    Made::Message,
    Made::Navigation,
    Made::Request,
    Made::Pushed,
    Made::Clicked,
    Made::Closed,
    Made::Changed,
];

/// What Chrome 159 has a worker read of a request that no script gave a header.
const ACCEPT_DOCUMENT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,image/jxl,image/avif,image/webp,image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7";

/// The client that each of these is of. Chrome has another name for each.
const CLIENT: &str = "5d0c3e0f-6f0a-4f7e-9c53-6b1f0a4d2e71";

/// The names of the sources that one of them, of this number, has, and what each is while the page asks for nothing else.
pub fn sources(of: Made, number: u32) -> Vec<(String, &'static str)> {
    let shown = |what: &str| format!("shown {number} {what}");
    match of {
        Made::Message => vec![(format!("posted {number}"), "\"\"")],
        Made::Navigation | Made::Request => ["path", "query"]
            .map(|part| (format!("request {number} {part}"), ""))
            .into(),
        Made::Pushed => vec![(format!("pushed {number}"), "{}")],
        Made::Clicked | Made::Closed => vec![
            (shown("action"), ""),
            (shown("title"), ""),
            (shown("body"), ""),
            (shown("tag"), ""),
            (shown("data"), "{}"),
        ],
        Made::Changed => Vec::from_iter(push::parts().map(|(name, of)| (name.to_owned(), of))),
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
        let has = |of: &Made| {
            let name = interpreter.store.name(of.kind());
            target::has(interpreter, mem, global, name)
        };
        ALL.into_iter().filter(has).collect()
    })
}

/// The worker hears one of them, by a task.
pub fn makes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: Made, number: u32) {
    let r = scope::the_one(interpreter, mem).expect("the page is there for one that hears it");
    let realm = mem.get(r).realm;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        let given = [Value::int(of as i32), Value::number(number.into())];
        tasks::queue(
            interpreter,
            mem,
            web(interpreter.store).service_makes,
            given,
        );
    });
}

/// That task: `A` has which it is, and `B` its number. It reads its sources into its cells one by one, and makes the event of them.
pub fn made(s: &mut Step<'_, '_>) -> Next {
    /// Where the data of a notification comes to.
    const DATA: usize = OWN + 4;
    const HAS_ALL: i32 = 10;
    const IS_READ: i32 = 11;
    let store = s.interpreter.store;
    let of = Made::of(s.at(A));
    if s.stage() < HAS_ALL {
        let number = s.at(B).as_number().expect("its number") as u32;
        let place = s.stage() as usize;
        let all = sources(of, number);
        let is_shown = place == 1 && matches!(of, Made::Clicked | Made::Closed) && shows(s);
        return match all.get(place).filter(|_| !is_shown) {
            Some((name, example)) => {
                let given = [name, *example].map(|text| Value::name(store.name(text).0));
                s.run(Machine::ReadSource, given, OWN + place, place as i32 + 1)
            }
            None => s.to(if is_shown { IS_READ } else { HAS_ALL }),
        };
    }
    is_active(s);
    let event = match (of, s.stage()) {
        (Made::Message, HAS_ALL) => return s.run(Machine::ReadJson, [s.at(OWN)], OWN, IS_READ),
        (Made::Message, _) => message(s, OWN),
        (Made::Navigation | Made::Request, HAS_ALL) => return text_in(s, OWN, IS_READ),
        (Made::Navigation | Made::Request, IS_READ) => {
            let scope = scope_of(s.interpreter, s.mem);
            let scope = Url::parse(&scope, None).expect("a scope is an address");
            let address = url_record::of_url(s.mem, &scope);
            let below = text::of_str(s.mem, scope.path());
            let path = match text::join(store, s.mem, below, s.at(OWN)) {
                Ok(path) => path,
                Err(_) => return Next::Gap("a request whose path is longer than a text"),
            };
            let path = given_back(store, s.mem, path);
            url_record::put(s.mem, address, Written::Path, path);
            url_record::put(s.mem, address, Written::Query, s.at(OWN + 1));
            let address = need!(url_record::href(s, address));
            s.set(OWN, address);
            return text_in(s, OWN, IS_READ + 1);
        }
        (Made::Navigation | Made::Request, _) => {
            request_event(s, s.at(OWN), of == Made::Navigation)
        }
        (Made::Pushed, _) => {
            // None comes where the person does not allow what it shows.
            notification::is_granted(s.interpreter, s.mem);
            let data = push::data(s.interpreter, s.mem, s.at(OWN));
            event_of(s, Home::PushEvent, of, &[("data", data)])
        }
        (Made::Clicked | Made::Closed, HAS_ALL) => {
            return s.run(Machine::ReadJson, [s.at(DATA)], DATA, IS_READ);
        }
        (Made::Clicked | Made::Closed, _) => {
            notification::is_granted(s.interpreter, s.mem);
            let made_up = [1, 2, 3, 4].map(|i| s.at(OWN + i));
            let registered = value(own_registration(s.interpreter, s.mem));
            let last = notification::last(s.interpreter, s.mem, registered, made_up);
            let mut given = vec![("notification", Value::object(last))];
            if of == Made::Clicked {
                given.push(("action", s.at(OWN)));
                let service = scope::here(s.interpreter, s.mem);
                scope::is_clicked(s.mem, service.expect("a service worker's realm"));
            }
            event_of(s, Home::NotificationEvent, of, &given)
        }
        (Made::Changed, _) => {
            notification::is_granted(s.interpreter, s.mem);
            let parts = [0, 1, 2].map(|i| s.at(OWN + i));
            let old = push::made_up(s.interpreter, s.mem, parts);
            let r = own_registration(s.interpreter, s.mem);
            s.mem.edit(r).push = Value::NULL;
            let given = [("oldSubscription", old)];
            event_of(s, Home::PushSubscriptionChangeEvent, of, &given)
        }
    };
    s.run_last(web(store).service_event, [event])
}

/// These come to an active worker alone, so the one that runs is that from here on, where the visit did not come to it before.
fn is_active(s: &mut Step<'_, '_>) {
    let r = own_registration(s.interpreter, s.mem);
    if has_active(s.mem, r) {
        return;
    }
    let service = scope::here(s.interpreter, s.mem).expect("a service worker's realm");
    let number = s.mem.get(service).number;
    let container = container_of(s.interpreter, s.mem);
    let own = stood(s.mem, container, number).expect("the worker began with it");
    s.mem.edit(own).state = State::Activated as u16;
    s.mem.edit(r).workers = [Ref::NONE, Ref::NONE, own];
}

/// Whether the registration has a notification of the path.
fn shows(s: &mut Step<'_, '_>) -> bool {
    let r = own_registration(s.interpreter, s.mem);
    !s.mem.get(r).notifications.is_empty()
}

fn event_of(s: &mut Step<'_, '_>, home: Home, of: Made, given: &[(&str, Value)]) -> Value {
    let event = event::create(s.interpreter, s.mem, home, of.kind(), 0, given);
    let extended = extends(s.mem, event, home, 0);
    waits(s, extended);
    Value::object(event)
}

/// That of the worker whose realm runs.
fn own_registration(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Registered> {
    let service = scope::here(interpreter, mem).expect("a service worker's realm");
    let number = mem.get(service).registration;
    let container = container_of(interpreter, mem);
    registered(mem, container, number).expect("the worker began with it")
}

/// §2.2 "scope url" of the worker whose realm runs.
fn scope_of(interpreter: &Interpreter<'_>, mem: &mut Mem) -> String {
    let of = own_registration(interpreter, mem);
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
