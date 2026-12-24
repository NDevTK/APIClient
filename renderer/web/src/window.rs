//! HTML §7.2.2 The Window object, and §7.2.4 The Location interface as far as it is read. What a page reads here comes from
//! outside, so the first read of each on a path asks who holds it (`Machine::ReadSource`), and the later ones find it.

use crate::address;
use crate::browser;
use crate::caches::Caches;
use crate::convert::given_back;
use crate::cookie::{self, Cookies};
use crate::custom_elements;
use crate::fonts::FaceSet;
use crate::given::Given;
use crate::history::{self, Past};
use crate::indexed_db::Factory;
use crate::member::{Act, Built, does};
use crate::platform;
use crate::tasks::{self, Loop};
use crate::url_record::{self, Address, Written};
use crate::visit::Browser;
use renderer_dom::node::{self, Node, prototype_home};
use renderer_dom::observe::Watch;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Machine, Next, OWN, Step};
use renderer_js::map::Map;
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::realm::{Intrinsic, Realm};
use renderer_js::store::Store;
use renderer_js::text;
use renderer_js::unknown::example;
use url::Url;

record! {
    /// What the global object of a realm keeps.
    pub struct Window = 22 {
        /// 1 while an exception is reported: HTML §8.1.3.3 "in error reporting mode".
        pub reports: u16,
        /// How many exceptions were reported that no listener canceled.
        pub thrown: u32,
        /// Its associated Document.
        pub document: Ref<Node>,
        /// DOM §2.3 "current event".
        pub event: Value,
        /// HTML §8.1.7 "event loop", what of it is this window's.
        pub tasks: Ref<Loop>,
        /// DOM §4.3 Mutation observers, once a script made one.
        pub watch: Ref<Watch>,
        /// Performance Timeline's "list of registered performance observer objects", and whether their task is queued.
        pub timeline: List<Value>,
                pub timeline_is_queued: u32,
        /// 1 once its document is no longer looked at: HTML §6.2 "visibility state".
        pub is_hidden: u32,
        /// HTML §7.4.1 "session history entries".
        pub past: Ref<Past>,
        /// The body element whose event handlers for the window it has.
        pub body: Ref<Node>,
        /// What the sources hold by their places in `SOURCES`, and by their places behind those what a read gave.
        held: List,
        /// The document's address as an `url_record::Address` made of what the path read of its parts, or a hole before a script
        /// asked for the whole.
        address: Value,
        pub location: Value,
        /// Of each `storage::Kind`: a hole, its area, or the object that a script found it by.
        pub areas: [Value; 2],
                pub cookies: Ref<Cookies>,
        /// File API §8 "blob URL store", once a script made an address: see `blob`.
                pub blobs: Ref<Map>,
        /// `document.fonts`, once a script asked for it.
        pub fonts: Ref<FaceSet>,
        /// HTML §4.8.4.3.3 "list of available images", once one was asked for: see `image::listed`.
        pub images: Ref<Map>,
        /// See `locks`, once a script asked for one: a `Row` of the requests.
        pub locks: Ref<Row>,
        /// The channels of `broadcast` that are open.
        pub channels: List<Value>,
        /// See `caches`, once a script asked for them.
        pub caches: Ref<Caches>,
        /// See `indexed_db`, once a script asked for it.
        pub databases: Ref<Factory>,
        /// Of `visit::Browser`: the user agent, the platform, and the languages with a space between two.
                pub browser: [Value; 3],
        /// Of `visit::Hints`: see `browser::hints`.
        pub hints: Value,
        /// See `refresh`: a hole, what is planned until the document is loaded, or true.
        pub refresh: Value,
    }
}

/// What a window reads from outside, by the names the solver has for them, and what each holds in a document of no address. The
/// scheme and the host of its address are those of the visit on every path, and `location.href` is made of its parts.
const SOURCES: [(&str, &str); 11] = [
    ("window.name", ""),
    ("location.href", "about:blank"),
    ("location.protocol", "about:"),
    ("location.host", ""),
    ("location.hostname", ""),
    ("location.port", ""),
    ("location.pathname", "blank"),
    ("location.search", ""),
    ("location.hash", ""),
    ("location.origin", "null"),
    ("document.referrer", ""),
];

pub const MEMBERS: &[Built] = &[
    does("document", |call| {
        let window = window(call.interpreter, call.mem);
        Ok(Value::object(call.mem.get(window).document))
    }),
    does("window", global),
    does("self", global),
    does("frames", global),
    does("top", global),
    does("parent", global),
    does("event", |call| {
        let window = window(call.interpreter, call.mem);
        Ok(call.mem.get(window).event)
    }),
    Built {
        name: "location",
        does: Act::Now(|call| {
            let window = window(call.interpreter, call.mem);
            Ok(call.mem.get(window).location)
        }),
        sets: Some(Act::Steps(1, |s| history::go(s, false))),
    },
    Built {
        name: "name",
        does: Act::Steps(1, read::<0>),
        sets: Some(Act::Now(|call| {
            let window = window(call.interpreter, call.mem);
            let (held, value) = (call.mem.get(window).held, call.given(0));
            held.set(call.mem, SOURCES.len() as u32, value);
            Ok(Value::UNDEFINED)
        })),
    },
];

fn global(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    Ok(Value::object(
        call.interpreter.intrinsic(call.mem, Intrinsic::Global),
    ))
}

/// Reads a source, the first time on a path by asking for it.
pub fn read<const SOURCE: usize>(s: &mut Step<'_, '_>) -> Next {
    let window = window(s.interpreter, s.mem);
    let (held, place) = (s.mem.get(window).held, (SOURCES.len() + SOURCE) as u32);
    if s.stage() == 0 {
        let read = held.get(s.mem, place).expect("a place for each source");
        if read != Value::HOLE {
            return Next::Return(given_back(s.interpreter.store, s.mem, read));
        }
        return s.run(Machine::ReadSource, source(s, SOURCE), OWN, 1);
    }
    let read = s.frame[OWN];
    held.set(s.mem, place, read);
    Next::Return(read)
}

/// What `location.href` and the document's own address give: the visit's scheme and host with the path, the query and the fragment
/// that the path of the script reads there.
pub fn href(s: &mut Step<'_, '_>) -> Next {
    let store: &Store = s.interpreter.store;
    let window = window(s.interpreter, s.mem);
    let (address, held) = (s.mem.get(window).address, s.mem.get(window).held);
    if let Some(address) = url_record::at(address) {
        return Next::Return(need!(url_record::href(s, address)));
    }
    if s.stage() > 0 {
        let read = s.frame[OWN];
        let place = SOURCES.len() + PARTS[s.stage() as usize - 1].0;
        held.set(s.mem, place as u32, read);
    }
    for (i, (place, _)) in PARTS.into_iter().enumerate() {
        let read = held.get(s.mem, (SOURCES.len() + place) as u32);
        if read.expect("a place for each source") == Value::HOLE {
            return s.run(Machine::ReadSource, source(s, place), OWN, i as i32 + 1);
        }
    }
    let visit = visited(s.interpreter, s.mem, "location.href");
    let visit = Url::parse(&visit, None).expect("a document's address is one");
    let made = url_record::of_url(s.mem, &visit);
    for (place, part) in PARTS {
        let read = held.get(s.mem, (SOURCES.len() + place) as u32);
        let read = given_back(store, s.mem, read.expect("read just now"));
        // A mark with nothing behind it is in the address and not in the part that a script reads.
        if Some(read) != held.get(s.mem, place as u32) {
            url_record::put(s.mem, made, part, read);
        }
    }
    s.mem.edit(window).address = url_record::value(made);
    Next::Return(need!(url_record::href(s, made)))
}

/// The places in `SOURCES` of the parts of an address that a path may read as unknown.
const PARTS: [(usize, Written); 3] = [
    (6, Written::Path),
    (7, Written::Query),
    (8, Written::Fragment),
];

/// What the read of a source is given: its name, and what it holds.
fn source(s: &Step<'_, '_>, place: usize) -> [Value; 2] {
    let held = s.mem.get(window(s.interpreter, s.mem)).held;
    let text = held.get(s.mem, place as u32);
    let name = s.store().name(SOURCES[place].0);
    [Value::name(name.0), text.expect("a text for each source")]
}

/// The document's address, if a script has the whole of it here.
pub fn address_with(s: &Step<'_, '_>, whole: Value) -> Option<Ref<Address>> {
    let address = s.mem.get(window(s.interpreter, s.mem)).address;
    url_record::at(address).filter(|address| url_record::is(s.mem, *address, whole))
}

/// A part that the visit's address says on every path: its place in `SOURCES`.
pub fn fixed<const SOURCE: usize>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let held = call.mem.get(window(call.interpreter, call.mem)).held;
    Ok(held
        .get(call.mem, SOURCE as u32)
        .expect("a text for each source"))
}

/// Makes the interpreter's realm, which was just made, one of a Window with a new HTML document. `sources`: what is held outside,
/// by the names of `SOURCES`.
pub fn open(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    sources: &[(&str, &str)],
    of: &Browser<'_>,
) -> Ref<Node> {
    let document = node::document(mem, Home::HTMLDocument, interpreter.realm);
    for (name, _) in sources {
        assert!(
            SOURCES.iter().any(|of| of.0 == *name),
            "a window reads no {name}"
        );
    }
    let address = sources.iter().find(|of| of.0 == "location.href");
    let mut held = List::of_defaults(mem, SOURCES.len() as u32 * 2);
    for (i, (name, otherwise)) in SOURCES.iter().enumerate() {
        let given = sources.iter().find(|of| of.0 == *name);
        let text = given.map_or(*otherwise, |given| given.1);
        let text = match (given, address) {
            (None, Some(address)) => {
                let mut parts = address::parts(address.1).into_iter();
                parts.find(|of| of.0 == *name).map_or(text, |of| of.1)
            }
            _ => text,
        };
        held.set(mem, i as u32, Value::name(interpreter.store.name(text).0));
        held.set(mem, (SOURCES.len() + i) as u32, Value::HOLE);
    }
    held = held.cut(mem, SOURCES.len() as u32 * 2);
    let address = held.get(mem, 1).expect("a text for each source");
    let (tasks, past) = (tasks::new(interpreter, mem), history::new(mem, address));
    let window = make(interpreter, mem, document, held, tasks, past);
    let languages = of.languages.join(" ");
    let texts = [of.user_agent, of.platform, &languages];
    let hints = browser::hints(interpreter, mem, &of.hints);
    let new = mem.edit(window);
    new.browser = texts.map(|text| Value::name(interpreter.store.name(text).0));
    new.hints = hints;
    document
}

/// The same with what the window `old` of another realm has that is not of its document.
pub fn renew(interpreter: &mut Interpreter<'_>, mem: &mut Mem, old: Ref<Window>) -> Ref<Node> {
    let document = node::document(mem, Home::HTMLDocument, interpreter.realm);
    let of = mem.get(old);
    let (held, past, cookies, areas, tasks) = (of.held, of.past, of.cookies, of.areas, of.tasks);
    let (browser, hints) = (of.browser, of.hints);
    let tasks = tasks::renew(interpreter, mem, tasks);
    let areas = areas.map(|kept| kept.as_object().map_or(kept, |r| platform::state(mem, r)));
    let new = make(interpreter, mem, document, held, tasks, past);
    let new = mem.edit(new);
    (new.cookies, new.areas) = (cookies, areas);
    (new.browser, new.hints) = (browser, hints);
    document
}

fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    held: List,
    tasks: Ref<Loop>,
    past: Ref<Past>,
) -> Ref<Window> {
    let address = held.get(mem, 1).expect("a text for each source");
    node::set_address(mem, document, address);
    custom_elements::begin(interpreter, mem, document);
    let location = platform::make(interpreter, mem, Home::Location, Value::HOLE);
    let names = platform::names_of_window(interpreter, mem, document);
    let prototype = Realm::home(mem, interpreter.realm, prototype_home(Home::Window));
    mem.edit(prototype).prototype = names;
    let (state, new) = mem.make::<Window>(0);
    (new.tasks, new.past) = (tasks, past);
    (new.document, new.held, new.location) = (document, held, Value::object(location));
    (new.event, new.address) = (Value::UNDEFINED, Value::HOLE);
    (new.areas, new.refresh) = ([Value::HOLE; 2], Value::HOLE);
    (new.browser, new.hints) = ([Value::HOLE; 3], Value::HOLE);
    platform::unforgeable(interpreter, mem, document, Home::Document);
    let global = interpreter.intrinsic(mem, Intrinsic::Global);
    platform::set(
        mem,
        global,
        Home::Window,
        Value::handle::<{ tag::STATE }, _>(state),
    );
    if !is_secure(interpreter, mem) {
        crate::member::hide_secure(interpreter, mem);
    }
    state
}

/// What the visit has for one of `SOURCES`, whatever the path read there.
pub fn visited(interpreter: &Interpreter<'_>, mem: &Mem, name: &str) -> String {
    let text = visited_value(interpreter, mem, name);
    text::whole(interpreter.store, mem, text).to_string()
}

/// The document's address as the stack of an error says it.
pub fn shown(s: &mut Step<'_, '_>) -> Value {
    let address = visited(s.interpreter, s.mem, "location.href");
    let whole = address.split('#').next().expect("one part at least");
    text::of_str(s.mem, whole)
}

/// The same as the value that it is.
pub fn visited_value(interpreter: &Interpreter<'_>, mem: &Mem, name: &str) -> Value {
    let place = SOURCES.iter().position(|of| of.0 == name);
    let held = mem.get(window(interpreter, mem)).held;
    let place = place.expect("one of the sources") as u32;
    held.get(mem, place).expect("a text for each source")
}

/// HTML §7.3.1 a navigable's "target name" as it is now, whoever gave it.
pub fn target_name(interpreter: &Interpreter<'_>, mem: &Mem) -> String {
    let held = mem.get(window(interpreter, mem)).held;
    let given = held.get(mem, SOURCES.len() as u32);
    let given = given.and_then(|given| example(mem, given));
    match given.filter(|given| text::is_text(*given)) {
        Some(given) => text::whole(interpreter.store, mem, given).to_string(),
        None => visited(interpreter, mem, "window.name"),
    }
}

/// DOM §4.5 "set the URL" of the page's document, to one of the same origin: what `location` reads is of the new one. A part that
/// says what it did, and nothing else is known of, stays what the visit brought.
pub fn set_address(interpreter: &Interpreter<'_>, mem: &mut Mem, address: Value) {
    let store: &Store = interpreter.store;
    let window = window(interpreter, mem);
    let (document, held) = (mem.get(window).document, mem.get(window).held);
    node::set_address(mem, document, address);
    mem.edit(window).address = Value::HOLE;
    let whole = text::whole(store, mem, address).to_string();
    for (name, part) in address::parts(&whole) {
        if ![
            "location.href",
            "location.pathname",
            "location.search",
            "location.hash",
        ]
        .contains(&name)
        {
            continue;
        }
        let start = if part.is_empty() {
            0
        } else {
            part.as_ptr() as usize - whole.as_ptr() as usize
        };
        let new = text::cut(store, mem, address, start as u32, part.len() as u32);
        if visited(interpreter, mem, name) == part && !text::has_parts(store, mem, new) {
            continue;
        }
        let place = SOURCES.iter().position(|of| of.0 == name);
        let place = place.expect("one of the sources") as u32;
        let read = given_back(store, mem, new);
        held.set(mem, place, new);
        held.set(mem, SOURCES.len() as u32 + place, read);
    }
}

/// The state of the global object.
pub fn window(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Window> {
    of_realm(mem, interpreter.realm)
}

pub fn of_realm(mem: &Mem, realm: Ref<Realm>) -> Ref<Window> {
    let global = Realm::home(mem, realm, Intrinsic::Global as u16);
    let state = platform::state(mem, global).as_handle::<{ tag::STATE }, _>();
    state.expect("the global object is a Window")
}

/// The origin as the page's address says it, whoever holds that.
pub fn origin(interpreter: &Interpreter<'_>, mem: &Mem) -> Value {
    let held = mem.get(window(interpreter, mem)).held;
    let place = SOURCES.iter().position(|of| of.0 == "location.origin");
    let place = place.expect("a source of the table") as u32;
    held.get(mem, place).expect("a text for each source")
}

/// HTML §8.1.3.5 "secure context": whether the page came by a way that nobody else reads or writes.
pub fn is_secure(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let of = |name| visited(interpreter, mem, name);
    match &of("location.protocol")[..] {
        // A page of no address is one of the engine's own.
        "https:" | "file:" | "about:" => true,
        _ => cookie::is_local(&of("location.hostname")),
    }
}

/// The current global object's associated Document.
pub fn document(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Node> {
    mem.get(window(interpreter, mem)).document
}
