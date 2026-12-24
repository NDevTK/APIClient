//! HTML §7.2.2 The Window object, and §7.2.4 The Location interface as far as it is read. What a page reads here comes from
//! outside, so the first read of each on a path asks who holds it (`Machine::ReadSource`), and the later ones find it.

use crate::address;
use crate::convert::given_back;
use crate::cookie::Cookies;
use crate::given::Given;
use crate::history::{self, Past};
use crate::member::{Act, Built, does};
use crate::platform;
use crate::tasks::{self, Loop};
use renderer_content::store::Name;
use renderer_dom::node::{self, Node, prototype_home};
use renderer_dom::observe::Watch;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Machine, Next, OWN, Step, operands};
use renderer_js::object::{ObjectValue, tag};
use renderer_js::realm::{Intrinsic, Realm};
use renderer_js::store::Store;
use renderer_js::text;
use renderer_js::unknown::example;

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
        pub location: Value,
        /// Of each `storage::Kind`: a hole, its area, or the object that a script found it by.
        pub areas: [Value; 2],
        pub cookies: Ref<Cookies>,
    }
}

/// What a window reads from outside, by the names the solver has for them, and what each holds in a document of no address.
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
        sets: Some(Act::Steps(0, |s| history::go(s, false))),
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
        let text = held
            .get(s.mem, SOURCE as u32)
            .expect("a text for each source");
        let name = s.store().name(SOURCES[SOURCE].0);
        return s.run(Machine::ReadSource, [Value::name(name.0), text], OWN, 1);
    }
    let read = s.frame[OWN];
    held.set(s.mem, place, read);
    Next::Return(read)
}

/// Makes the interpreter's realm, which was just made, one of a Window with a new HTML document. `sources`: what is held outside,
/// by the names of `SOURCES`.
pub fn open(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    sources: &[(&str, &str)],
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
    make(interpreter, mem, document, held, tasks, past);
    document
}

/// The same with what the window `old` of another realm has that is not of its document.
pub fn renew(interpreter: &mut Interpreter<'_>, mem: &mut Mem, old: Ref<Window>) -> Ref<Node> {
    let document = node::document(mem, Home::HTMLDocument, interpreter.realm);
    let of = mem.get(old);
    let (held, past, cookies, areas, tasks) = (of.held, of.past, of.cookies, of.areas, of.tasks);
    let tasks = tasks::renew(interpreter, mem, tasks);
    let areas = areas.map(|kept| kept.as_object().map_or(kept, |r| platform::state(mem, r)));
    let new = make(interpreter, mem, document, held, tasks, past);
    let new = mem.edit(new);
    (new.cookies, new.areas) = (cookies, areas);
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
    let location = platform::make(interpreter, mem, Home::Location, Value::HOLE);
    let names = platform::names_of_window(interpreter, mem, document);
    let prototype = Realm::home(mem, interpreter.realm, prototype_home(Home::Window));
    mem.edit(prototype).prototype = names;
    let (state, new) = mem.make::<Window>(0);
    (new.tasks, new.past) = (tasks, past);
    (new.document, new.held, new.location) = (document, held, Value::object(location));
    new.event = Value::UNDEFINED;
    new.areas = [Value::HOLE; 2];
    platform::unforgeable(interpreter, mem, document, Home::Document);
    let global = interpreter.intrinsic(mem, Intrinsic::Global);
    platform::set(
        mem,
        global,
        Home::Window,
        Value::handle::<{ tag::STATE }, _>(state),
    );
    state
}

/// What the visit has for one of `SOURCES`, whatever the path read there.
pub fn visited(interpreter: &Interpreter<'_>, mem: &Mem, name: &str) -> String {
    let text = visited_value(interpreter, mem, name);
    text::whole(interpreter.store, mem, text).to_string()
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
    match given.and_then(|given| example(mem, given)) {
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

/// The current global object's associated Document.
pub fn document(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Node> {
    mem.get(window(interpreter, mem)).document
}

/// HTML §8.4.3 document.write() and §8.4.4 document.writeln(), of the page's document: the host has its parser read the text.
pub const WRITES: &[Built] = &[
    does("write", |call| write(call, "")),
    does("writeln", |call| write(call, "\n")),
];

fn write(call: &mut Call<'_, '_>, end: &str) -> Result<Value, Stop> {
    if call.this_node() != document(call.interpreter, call.mem) {
        return Err(Stop::Gap("document.write() of a document without a parser"));
    }
    let store: &Store = call.interpreter.store;
    let mut whole = Value::name(Name::EMPTY.0);
    for i in 0..call.arguments.len() {
        whole = call.join(whole, call.given(i))?;
    }
    let whole = call.join(whole, Value::name(store.name(end).0))?;
    let given = operands([Value::name(Name::WRITE.0), whole]);
    Err(Stop::Run(Machine::Host, given))
}
