//! HTML §7.2.2 The Window object, and §7.2.4 The Location interface as far as it is read. What a page reads here comes from
//! outside, so the first read of each on a path asks who holds it (`Machine::ReadSource`), and the later ones find it.

use crate::address;
use crate::browser;
use crate::convert::given_back;
use crate::cookie;
use crate::custom_elements;
use crate::drag::Drag;
use crate::editing::clipboard_promise::Leave;
use crate::fonts::FaceSet;
use crate::frames::{self, Frame};
use crate::given::Given;
use crate::history::{self, Past};
use crate::loading;
use crate::member::{Act, Built, does, web};
use crate::others;
use crate::others::Posting;
use crate::permissions_policy;
use crate::picker::Picker;
use crate::platform;
use crate::rendering;
use crate::reporting::Reporting;
use crate::request::Client;
use crate::root::{self, Root};
use crate::scheme;
use crate::security_policy::Container;
use crate::service_workers;
use crate::tasks::{self, Loop};
use crate::url_record::{self, Address, Written};
use crate::visibility;
use crate::visit::{Bounds, Framing, Visit, Window as Sizes};
use crate::worker::{self, Worker};
use renderer_dom::custom::Agent;
use renderer_dom::node::{self, Changes, Node, prototype_home};
use renderer_dom::observe::Watch;
use renderer_dom::raised;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Machine, Next, OWN, Step};
use renderer_js::map::Map;
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::realm::{Intrinsic, Realm};
use renderer_js::store::Store;
use renderer_js::text;
use renderer_js::unknown::example;
use std::borrow::Cow;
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
                pub timeline_is_queued: u16,
        /// 1 once its document is no longer looked at: HTML §6.2 "visibility state".
        pub is_hidden: u16,
        /// See `sensors`: by their places those that are about to say something.
        pub senses: u32,
        /// What a script of its document stated for it: see `referrer`.
        pub policy: u32,
        /// One more than the number of its document once its frame shows another one, and 0 before.
        pub left: u32,
        /// Its "policy container", or none before a policy or a response stated something of it.
        pub container: Ref<Container>,
        /// What it has for its reports, or none before it has any: see `reporting`.
        pub reporting: Ref<Reporting>,
        /// HTML §7.3.1.1 "session history entries".
        pub past: Ref<Past>,
        /// The body element whose event handlers for the window it has.
        pub body: Ref<Node>,
        /// What the sources hold by their places in `SOURCES`, and by their places behind those what a read gave.
        held: List,
        /// The document's address as an `url_record::Address` made of what the path read of its parts, or a hole before a script
        /// asked for the whole.
        address: Value,
        pub location: Value,
        /// Of each `storage::Kind` the object that a script found the area by, or a hole.
        pub storages: [Value; 2],
        /// What it shares with the other windows of its origin, and with those of its tree.
        pub site: Ref<Site>,
        pub root: Ref<Root>,
        /// `document.fonts`, once a script asked for it.
        pub fonts: Ref<FaceSet>,
        /// Of `visit::Browser`: the user agent, the platform, and the languages with a space between two.
                pub browser: [Value; 3],
        /// Of `visit::Hints`: see `browser::hints`.
        pub hints: Value,
        /// See `refresh`: a hole, what is planned until the document is loaded, or true.
        pub refresh: Value,
        /// Its navigable.
        pub frame: Ref<Frame>,
        pub extent: Ref<Extent>,
        /// The window whose origin, base URL and cookies it has: of a document at `about:blank` or `about:srcdoc` the one around it.
        creator: Ref<Window>,
        /// The worker whose global object it stands for, whose document no script finds: it has the address of the worker. Else none.
        pub worker: Ref<Worker>,
    }
}

record! {
    /// What the windows of one origin in one agent have together. What lies in it is made when it is first asked for.
    pub struct Site = 125 {
        /// 1 behind a key that a picker took from the page: what goes up until the next one does is not the page's either.
        pub mutes: u16,
        /// HTML §6.4.1 "sticky activation": how often the person did something with it.
        pub touched: u32,
        /// When that was last.
        pub touched_at: f64,
        /// A `Partition` for each key that a tree of documents had: see `root::begin`.
        pub partitions: List<Value>,
        /// See `custom_elements`.
        pub agent: Ref<Agent>,
        /// File API §8 "blob URL store": see `blob`.
        pub blobs: Ref<Map>,
        /// HTML §4.8.4.3.3 "list of available images": see `image::listed`.
        pub images: Ref<Map>,
        /// The files that `use` elements name: see `svg_files`.
        pub drawings: Ref<Map>,
        /// The `Worker`s that run or will, by the numbers of their stacks from 1 on, and holes.
        pub workers: List<Value>,
        /// The `Frame`s whose containers are here, in the order they were made: see `frames`.
        pub frames: List<Value>,
        /// Those whose containers are in other renderers, and the outermost, each behind those before it in its document: see `others`.
        pub others: List<Value>,
        /// The window of a page of another site, for a path that such a page opened or sent something to: see `others::attackers`.
        pub attackers: Ref<Frame>,
        pub posting: Ref<Posting>,
        /// See `page_focus`.
        pub focus: Ref<Frame>,
        /// All `Request`s that were made, by their numbers from 1 on.
        pub requests: List<Value>,
        /// How many of them were told to who runs the page, and how many have no answer.
        pub told: u32,
        pub open: u32,
        /// What `touched` was when the page last kept a close request from doing what it does.
        held: u32,
        /// How many frames were made.
        pub windows: u32,
        /// How many tasks were queued.
        pub order: f64,
        /// How often something was drawn on a canvas, and how many images that a style names came.
        pub drawn: u32,
        pub pictured: u32,
        /// How many pickers were opened.
        pub picked: u32,
        /// How many dialogs were asked for: see `simple_dialog`.
        pub dialogs: u32,
        /// How many documents hear at this moment that they are left: see `unload`.
        pub leaving: u16,
        /// `ISOLATED`, see `is_isolated`, and `FREE`, see `may_open`.
        grants: u16,
        /// How many cookies its scripts set: see `cookie::sets`.
        pub baked: u32,
        /// How many files the page had the person keep: see `saving`.
        pub saved: u32,
        /// How often the person was asked for files, and the field that they are asked for now: see `file_chooser`.
        pub chosen: u32,
        pub chooses: Ref<Node>,
        /// See `clipboard_promise`.
        pub leave: Ref<Leave>,
        pub drag: Ref<Drag>,
        /// The picker that is open.
        pub picker: Ref<Picker>,
        /// What the menu of the browser was asked for last: see `context_menu`.
        pub menu: Ref<Node>,
        /// How often the page left a text that an input method had under way: see `composition::leaves`.
        pub composed: u32,
        /// How often it was given what it holds, as a page of the browser's own: see `own_page`.
        pub fills: u32,
    }
}

record! {
    /// How large a window is now: what shows the page, the browser's window around it and the screen, as in `visit::Window`. One in a
    /// frame has the last two from the page's own.
    pub struct Extent = 127 {
        /// The bits of `scheme`.
        scheme: u16,
        /// Of one in a frame one more than the number of changes that the document around it had when it was looked at: see
        /// `frames::measures`. 0 before.
        pub measured: u32,
        view: [u32; 2],
        outer: [u32; 2],
        at: [i32; 2],
        /// What these are but for what a script asked for since: see `is_asked`.
        stood: [u32; 2],
        stood_at: [i32; 2],
        screen: [u32; 2],
        /// How large the first was at the last frame, which told the page of it.
        framed: [u32; 2],
        /// See `Framing`, of one whose container is in another renderer: each one more, or 0.
        margins: [u32; 2],
        /// 1 while the tab that it is in is behind another, whatever its document is.
        pub is_hidden: u32,
        is_popup: u32,
        /// See `visit::Window::is_full`.
        is_full: u32,
        /// 1 while it is in a frame whose container has no box, so that nothing in it has one.
        pub is_unseen: u32,
        /// `visit::Window::zoom`, and what it was at the last frame.
        zoom: f64,
        framed_zoom: f64,
        scale: f64,
    }
}

/// The person did something with the page: HTML §6.4.2 Processing model, "activation notification".
pub fn touches(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let (now, site) = (tasks::now(interpreter, mem), site(interpreter, mem));
    let of = mem.edit(site);
    (of.touched, of.touched_at) = (of.touched.wrapping_add(1).max(1), now);
    raised::touched(mem, document(interpreter, mem));
}

/// §6.4.1 "history-action activation": the person did something since `holds` was called last.
pub fn may_hold(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let of = mem.get(site(interpreter, mem));
    of.touched != of.held
}

/// §6.4.2 "consume history-action user activation".
pub fn holds(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let site = site(interpreter, mem);
    let of = mem.edit(site);
    of.held = of.touched;
}

pub fn is_touched(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    mem.get(site(interpreter, mem)).touched != 0
}

/// §6.4.2 "consume user activation" of the transient one.
pub fn is_used(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let site = site(interpreter, mem);
    mem.edit(site).touched_at = f64::NEG_INFINITY;
}

/// The document whose realm runs, which `begin` just gave its window, is the browser's own: the outermost of a tree of its own, and none of the
/// policies of the page that it was made for is about it.
pub fn is_own_document(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    root::begin(interpreter, mem, None, root::Flags::default());
    let own = window(interpreter, mem);
    let of = mem.edit(own);
    (of.container, of.policy) = (Ref::NONE, 0);
    permissions_policy::begin(interpreter, mem, Default::default(), None);
}

/// §6.4.1 "transient activation", which Chrome 159 lets last for five seconds.
pub fn is_active(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let site = mem.get(site(interpreter, mem));
    site.touched != 0 && tasks::now(interpreter, mem) - site.touched_at < 5000.0
}

/// Whether a script opens a window now: behind an act of the person (Chrome 159's PopupBlocker), or always in a browser that was started so.
pub fn may_open(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    is_active(interpreter, mem) || mem.get(site(interpreter, mem)).grants & FREE != 0
}

/// §6.4.2 "consume user activation".
pub fn spends(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let site = site(interpreter, mem);
    mem.edit(site).touched_at = f64::NEG_INFINITY;
}

/// Bits of `Site::grants`.
const ISOLATED: u16 = 1;
const FREE: u16 = 2;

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
    does("top", |call| {
        let own = call.mem.get(window(call.interpreter, call.mem)).frame;
        if frames::is_gone(call.mem, own) {
            return Ok(Value::NULL);
        }
        let top = frames::outermost(call.interpreter, call.mem);
        Ok(frames::global(call.interpreter, call.mem, top))
    }),
    does("parent", |call| {
        let own = call.mem.get(window(call.interpreter, call.mem)).frame;
        if frames::is_gone(call.mem, own) {
            return Ok(Value::NULL);
        }
        let above = frames::parent(call.mem, own);
        Ok(frames::global(call.interpreter, call.mem, above))
    }),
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
            let (held, value) = (*call.mem.get(window).held, call.given(0));
            held.set(call.mem, SOURCES.len() as u32, value);
            others::is_named(call.interpreter, call.mem, value);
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
    let (held, place) = (*s.mem.get(window).held, (SOURCES.len() + SOURCE) as u32);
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
    let (address, held) = (s.mem.get(window).address, *s.mem.get(window).held);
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
    let held = *s.mem.get(window(s.interpreter, s.mem)).held;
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
    let held = *call.mem.get(window(call.interpreter, call.mem)).held;
    Ok(held
        .get(call.mem, SOURCE as u32)
        .expect("a text for each source"))
}

/// Where a document comes in that is not the first of its renderer.
pub struct At {
    pub frame: Ref<Frame>,
    /// What the renderer's documents share.
    pub site: Ref<Site>,
    /// The realm that runs has a window already, which is that of this document.
    pub is_kept: bool,
}

/// Makes the interpreter's realm one of a Window with a new document of a type, whose container is in another renderer if it has one. `at`: none
/// for the first.
pub fn open(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    at: Option<At>,
    visit: &Visit<'_>,
    kind: &str,
) -> Ref<Node> {
    let (sources, of, sizes) = (visit.sources, &visit.browser, visit.window);
    let document = loading::document(interpreter, mem, kind);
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
                let part = parts.find(|of| of.0 == *name);
                part.map_or(Cow::Borrowed(text), |of| of.1)
            }
            _ => Cow::Borrowed(text),
        };
        held.set(mem, i as u32, Value::name(interpreter.store.name(&text).0));
        held.set(mem, (SOURCES.len() + i) as u32, Value::HOLE);
    }
    held = held.cut(mem, SOURCES.len() as u32 * 2);
    let address = held.get(mem, 1).expect("a text for each source");
    let past = history::new(mem, address);
    let At {
        frame,
        site,
        is_kept,
    } = at.unwrap_or_else(|| {
        let (frame, _) = mem.make::<Frame>(0);
        let posting = mem.make::<Posting>(0).0;
        let agent = custom_elements::agent(interpreter, mem);
        let (site, new) = mem.make::<Site>(0);
        (new.focus, new.posting, new.agent) = (frame, posting, agent);
        new.grants =
            (u16::from(visit.is_isolated) * ISOLATED) | (u16::from(visit.opens_freely) * FREE);
        At {
            frame,
            site,
            is_kept: false,
        }
    });
    mem.edit(frame).realm = interpreter.realm;
    frames::set_kind(interpreter.store, mem, frame, kind);
    let window = if is_kept {
        let tasks = tasks::of(interpreter, mem);
        tasks::starts(interpreter, mem, tasks);
        stays_for(interpreter, mem, document, held, past)
    } else {
        let tasks = tasks::new(interpreter, mem);
        make(interpreter, mem, document, held, (tasks, past, site))
    };
    mem.edit(window).frame = frame;
    let languages = of.languages.join(" ");
    let texts = [of.user_agent, of.platform, &languages];
    let hints = browser::hints(interpreter, mem, &of.hints);
    let extent = Extent::new(mem, sizes);
    let new = mem.edit(window);
    new.is_hidden = sizes.is_hidden.into();
    new.browser = texts.map(|text| Value::name(interpreter.store.name(text).0));
    new.hints = hints;
    new.extent = extent;
    document
}

/// The same with what the window `old` of another realm has that is not of its document.
pub fn renew(interpreter: &mut Interpreter<'_>, mem: &mut Mem, old: Ref<Window>) -> Ref<Node> {
    let document = loading::document(interpreter, mem, loading::HTML);
    let of = mem.get(old);
    let (held, past, site, extent) = (*of.held, of.past, of.site, of.extent);
    let root = of.root;
    let (browser, hints, frame) = (of.browser, of.hints, of.frame);
    let container = of.container;
    let sizes = mem.get(extent).sizes();
    let tasks = tasks::new(interpreter, mem);
    let held = held.copied(mem);
    let new = make(interpreter, mem, document, held, (tasks, past, site));
    let extent = Extent::new(mem, sizes);
    let new = mem.edit(new);
    (new.browser, new.hints, new.frame) = (browser, hints, frame);
    (new.extent, new.container, new.root) = (extent, container, root);
    new.is_hidden = sizes.is_hidden.into();
    mem.edit(frame).realm = interpreter.realm;
    frames::set_kind(interpreter.store, mem, frame, loading::HTML);
    document
}

/// How large one in a frame is before its container has a box.
const FRAME: [u32; 2] = [300, 150];

/// Makes the interpreter's realm, which was just made, one of a Window in a frame of the window `above`, with a new document of a
/// type at the address. No source is asked for what it reads: that is what the page itself gave it.
pub fn begin(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    above: Ref<Window>,
    frame: Ref<Frame>,
    (name, address): (Value, Value),
    kind: &str,
) -> Ref<Node> {
    let document = loading::document(interpreter, mem, kind);
    let held = placed(interpreter, mem, above, name, address);
    let tasks = tasks::new(interpreter, mem);
    let kept = held.get(mem, 1).expect("a text for each source");
    let past = history::new(mem, kept);
    let site = mem.get(above).site;
    let new = make(interpreter, mem, document, held, (tasks, past, site));
    let of = mem.get(above);
    let (browser, hints, root) = (of.browser, of.hints, of.root);
    let creator = creator(interpreter, mem, above, address);
    // HTML §7.1.7 "clone a policy container": what is said in the creator behind this is not said here.
    let policy = creator.some().map_or(0, |creator| mem.get(creator).policy);
    let container = container_of(interpreter, mem, above, address);
    let extent = Extent::new(
        mem,
        Sizes {
            view: FRAME,
            zoom: mem.get(mem.get(above).extent).zoom,
            scale: mem.get(mem.get(above).extent).scale,
            ..Sizes::default()
        },
    );
    let of = mem.edit(new);
    (of.browser, of.hints, of.frame) = (browser, hints, frame);
    (of.creator, of.extent, of.container) = (creator, extent, container);
    (of.policy, of.root) = (policy, root);
    if text::has_parts(interpreter.store, mem, address) {
        set_address(interpreter, mem, address);
    }
    document
}

/// Makes the interpreter's realm, which was just made, one of the worker that a script of the window `above` began, at the address: HTML
/// §10.2.4 "run a worker".
pub fn begin_worker(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    above: Ref<Window>,
    (worker, home): (Ref<Worker>, Home),
    [name, address]: [Value; 2],
) {
    let document = node::document(mem, Home::HTMLDocument, interpreter.realm);
    let held = placed(interpreter, mem, above, name, address);
    let tasks = tasks::new(interpreter, mem);
    let shown = mem.get(mem.get(above).frame).shown;
    let frame = frames::of_worker(mem, interpreter.realm, shown);
    let (state, new) = mem.make::<Window>(0);
    (new.tasks, new.document, new.held) = (tasks, document, held);
    (new.frame, new.worker) = (frame, worker);
    (new.event, new.address) = (Value::UNDEFINED, Value::HOLE);
    (new.storages, new.refresh) = ([Value::HOLE; 2], Value::HOLE);
    let of = mem.get(above);
    let (browser, hints, site, extent) = (of.browser, of.hints, of.site, of.extent);
    let root = of.root;
    let container = container_of(interpreter, mem, above, address);
    let new = mem.edit(state);
    (new.container, new.root) = (container, root);
    (new.browser, new.hints, new.site, new.extent) = (browser, hints, site, extent);
    let global = interpreter.intrinsic(mem, Intrinsic::Global);
    let value = Value::handle::<{ tag::STATE }, _>(state);
    platform::set(mem, global, home, value);
    let location = platform::make(interpreter, mem, Home::WorkerLocation, Value::HOLE);
    mem.edit(state).location = Value::object(location);
    node::set_address(mem, document, address);
    if text::has_parts(interpreter.store, mem, address) {
        set_address(interpreter, mem, address);
    }
    // These are a window's.
    let gone = ["print", "unknown"].map(|name| interpreter.store.name(name));
    interpreter.take_names(mem, global, |name| gone.contains(&name));
    hides(interpreter, mem);
}

/// HTML §7.5.1 "create and initialize a Document object", step 2 of its window: the interpreter's window shows no more than its
/// initial `about:blank`, so it stays for the document at the address.
pub fn begin_again(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    above: Ref<Window>,
    address: Value,
    kind: &str,
) -> Ref<Node> {
    let window = window(interpreter, mem);
    let is_hidden = mem.get(above).is_hidden;
    let document = loading::document(interpreter, mem, kind);
    let name = mem.get(window).held.get(mem, SOURCES.len() as u32);
    let name = name.expect("a place for each source");
    let held = placed(interpreter, mem, above, name, address);
    let kept = held.get(mem, 1).expect("a text for each source");
    let past = history::new(mem, kept);
    stays_for(interpreter, mem, document, held, past);
    let creator = creator(interpreter, mem, above, address);
    // HTML §7.1.7 "clone a policy container": what is said in the creator behind this is not said here.
    let policy = creator.some().map_or(0, |creator| mem.get(creator).policy);
    let container = container_of(interpreter, mem, above, address);
    let of = mem.edit(window);
    (of.creator, of.container, of.policy) = (creator, container, policy);
    of.is_hidden = is_hidden;
    if text::has_parts(interpreter.store, mem, address) {
        set_address(interpreter, mem, address);
    }
    document
}

/// The window of the realm that runs is that of another document, and has nothing any more of the one before.
fn stays_for(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    held: List,
    past: Ref<Past>,
) -> Ref<Window> {
    let window = window(interpreter, mem);
    service_workers::is_left(interpreter, mem, interpreter.realm);
    let agent = mem.get(mem.get(window).site).agent;
    let address = held.get(mem, 1).expect("a text for each source");
    shows(interpreter, mem, document, address, agent);
    let of = mem.edit(window);
    (of.document, of.held, of.past) = (document, held, past);
    (of.address, of.refresh, of.body) = (Value::HOLE, Value::HOLE, Ref::NONE);
    (of.creator, of.fonts, of.container) = (Ref::NONE, Ref::NONE, Ref::NONE);
    of.policy = 0;
    let tasks = of.tasks;
    tasks::begins_again(interpreter.store, mem, tasks);
    window
}

/// What the window of a frame holds by the places in `SOURCES`, all of it read already.
fn placed(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    above: Ref<Window>,
    name: Value,
    address: Value,
) -> List {
    let store: &Store = interpreter.store;
    let whole = text::whole(store, mem, address);
    let plain = Value::name(store.intern(whole.clone()).0);
    let whole = whole.to_string();
    // The document that a frame begins with is told of the whole address whatever policy there is, and `srcdoc` of the origin alone.
    let around = principal(mem, above);
    let referrer = match whole.starts_with("about:srcdoc") {
        false => held_by(mem, around, "location.href"),
        true => {
            let origin = text::whole(store, mem, held_by(mem, around, "location.origin"));
            Value::name(store.name(&format!("{origin}/")).0)
        }
    };
    let texts = SOURCES.map(|(of, _)| match of {
        "window.name" => name,
        "location.href" => plain,
        "document.referrer" => referrer,
        of => {
            let mut parts = address::parts(&whole).into_iter();
            let part = parts
                .find(|part| part.0 == of)
                .expect("a part of an address");
            Value::name(store.name(&part.1).0)
        }
    });
    List::default().extend(mem, texts.into_iter().chain(texts))
}

/// HTML §7.3.2.1 "determine the origin": whose origin the document at the address in a frame of `above` has, or none where the address
/// says it.
fn creator(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    above: Ref<Window>,
    address: Value,
) -> Ref<Window> {
    let address = text::whole(interpreter.store, mem, address).to_string();
    if address.starts_with("about:") {
        above
    } else {
        Ref::NONE
    }
}

/// HTML §7.1.7 "determine navigation params policy container", and §7.1.7 "initialize a worker global scope's policy container": that of a
/// document or a worker at an address, as far as it has it from the window around it.
fn container_of(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    above: Ref<Window>,
    address: Value,
) -> Ref<Container> {
    let address = text::whole(interpreter.store, mem, address).to_string();
    let is_local = ["about:", "blob:", "data:"]
        .iter()
        .any(|scheme| address.starts_with(scheme));
    match mem.get(above).container.some().filter(|_| is_local) {
        Some(container) => Container::copy(mem, container),
        None => Ref::NONE,
    }
}

fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    held: List,
    (tasks, past, site): (Ref<Loop>, Ref<Past>, Ref<Site>),
) -> Ref<Window> {
    let address = held.get(mem, 1).expect("a text for each source");
    let agent = mem.get(site).agent;
    shows(interpreter, mem, document, address, agent);
    let location = platform::make(interpreter, mem, Home::Location, Value::HOLE);
    let (state, new) = mem.make::<Window>(0);
    (new.tasks, new.past, new.site) = (tasks, past, site);
    (new.document, new.held, new.location) = (document, held, Value::object(location));
    (new.event, new.address) = (Value::UNDEFINED, Value::HOLE);
    (new.storages, new.refresh) = ([Value::HOLE; 2], Value::HOLE);
    (new.browser, new.hints) = ([Value::HOLE; 3], Value::HOLE);
    let global = interpreter.intrinsic(mem, Intrinsic::Global);
    platform::set(
        mem,
        global,
        Home::Window,
        Value::handle::<{ tag::STATE }, _>(state),
    );
    hides(interpreter, mem);
    state
}

/// The document gets what the interpreter's realm has for the one that its window shows.
fn shows(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    address: Value,
    agent: Ref<Agent>,
) {
    node::set_address(mem, document, address);
    custom_elements::begin(mem, document, agent);
    let names = platform::names_of_window(interpreter, mem, document);
    let prototype = Realm::home(mem, interpreter.realm, prototype_home(Home::Window));
    mem.edit(prototype).prototype = names;
    platform::unforgeable(interpreter, mem, document, Home::Document);
}

/// What a window has of its origin and its cookies, for one whose own address says it no more.
fn stands_for(mem: &mut Mem, window: Ref<Window>) -> Ref<Window> {
    let of = mem.get(window);
    let (document, creator, site, root) = (of.document, of.creator, of.site, of.root);
    let held: Vec<Value> = of.held.iter(mem).collect();
    let held = List::default().extend(mem, held);
    let (r, new) = mem.make::<Window>(0);
    (new.document, new.creator, new.held) = (document, creator, held);
    (new.site, new.root) = (site, root);
    r
}

/// The interpreter's window has its document at the address of this other one from now on, whose scripts gave it another text: HTML
/// §8.4.1 "document open steps", step 13. It keeps its origin, which it may be that the other one has from it.
pub fn takes_address(interpreter: &Interpreter<'_>, mem: &mut Mem, by: Ref<Realm>) {
    let address = held_by(mem, of_realm(mem, by), "location.href");
    let own = window(interpreter, mem);
    let [first, before] = [of_realm(mem, by), own].map(|of| creator_of(mem, of));
    let mut all = std::iter::successors(first, |window| creator_of(mem, *window));
    let is_from_own = all.any(|of| of == own);
    let creator = match is_from_own {
        // One that was opened before has its origin from elsewhere already.
        true => before.unwrap_or_else(|| stands_for(mem, own)),
        false => first.unwrap_or(Ref::NONE),
    };
    mem.edit(own).creator = creator;
    let parts = text::whole(interpreter.store, mem, address).to_string();
    let held = *mem.get(own).held;
    for (name, part) in address::parts(&parts) {
        let place = SOURCES
            .iter()
            .position(|of| of.0 == name)
            .expect("a source");
        let part = Value::name(interpreter.store.name(&part).0);
        held.set(mem, place as u32, part);
        held.set(mem, (SOURCES.len() + place) as u32, part);
    }
    let document = mem.get(own).document;
    node::set_address(mem, document, address);
    mem.edit(own).address = Value::HOLE;
}

/// The document that the window of this global object shows, or none before it was made one.
pub fn showing_in(mem: &Mem, global: Ref<Object>) -> Option<Ref<Node>> {
    let state = platform::state(mem, global).as_handle::<{ tag::STATE }, Window>()?;
    Some(mem.get(state).document)
}

/// The window that a document is shown in, or none for one that no window shows.
pub fn showing(mem: &Mem, document: Ref<Node>) -> Option<Ref<Window>> {
    let window = of_realm(mem, node::realm_of(mem, document)?);
    (mem.get(window).document == document).then_some(window)
}

/// The window whose address says the origin of this one.
pub fn principal(mem: &Mem, window: Ref<Window>) -> Ref<Window> {
    let creator = |window: &Ref<Window>| mem.get(*window).creator.some();
    let all = std::iter::successors(Some(window), creator);
    all.last().expect("the window itself")
}

pub fn creator_of(mem: &Mem, window: Ref<Window>) -> Option<Ref<Window>> {
    mem.get(window).creator.some()
}

/// The documents that a window has its origin from, each from the next, with their addresses.
pub fn creators(mem: &Mem, window: Ref<Window>) -> Vec<(Ref<Node>, Value)> {
    let creator = |window: Ref<Window>| mem.get(window).creator.some();
    let all = std::iter::successors(creator(window), |window| creator(*window));
    let has = |window: Ref<Window>| {
        (
            mem.get(window).document,
            held_by(mem, window, "location.href"),
        )
    };
    all.map(has).collect()
}

/// What the visit has for one of `SOURCES`, whatever the path read there.
pub fn visited(interpreter: &Interpreter<'_>, mem: &Mem, name: &str) -> String {
    let text = visited_value(interpreter, mem, name);
    text::whole(interpreter.store, mem, text).to_string()
}

/// The document's address as the stack of an error says it.
pub fn shown(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Value {
    let address = visited(interpreter, mem, "location.href");
    let whole = address.split('#').next().expect("one part at least");
    text::of_str(mem, whole)
}

/// The same as the value that it is.
pub fn visited_value(interpreter: &Interpreter<'_>, mem: &Mem, name: &str) -> Value {
    held_by(mem, window(interpreter, mem), name)
}

/// The same of the window that says the origin of the interpreter's: see `principal`.
pub fn principal_part(interpreter: &Interpreter<'_>, mem: &Mem, name: &str) -> String {
    let window = principal(mem, window(interpreter, mem));
    text::whole(interpreter.store, mem, held_by(mem, window, name)).to_string()
}

/// Whether the window of this realm has its origin by a `blob:` address, which is no referrer.
pub fn is_of_blob(interpreter: &Interpreter<'_>, mem: &Mem, realm: Ref<Realm>) -> bool {
    let window = principal(mem, of_realm(mem, realm));
    let protocol = held_by(mem, window, "location.protocol");
    text::whole(interpreter.store, mem, protocol).to_string() == "blob:"
}

/// The host of its origin, by the address that says it.
pub fn host(interpreter: &Interpreter<'_>, mem: &Mem) -> String {
    let origin = principal_part(interpreter, mem, "location.origin");
    address::parts(&origin)[3].1.to_string()
}

/// What the window has for one of `SOURCES`.
pub fn held_by(mem: &Mem, window: Ref<Window>, name: &str) -> Value {
    let place = SOURCES.iter().position(|of| of.0 == name);
    let held = *mem.get(window).held;
    let place = place.expect("one of the sources") as u32;
    held.get(mem, place).expect("a text for each source")
}

/// `document.referrer` of a document that this window has another one go to, or that comes to the window that runs: its address without the
/// fragment, where that is one that a server has. A `blob:` address is of the origin of the one within it.
pub fn referrer_by(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    window: Ref<Window>,
    (to, policy): (&str, &str),
) -> Value {
    let store = interpreter.store;
    let held =
        |name| text::whole(store, mem, held_by(mem, principal(mem, window), name)).to_string();
    let address = held("location.href");
    let whole = address
        .split('#')
        .next()
        .filter(|of| of.starts_with("http"));
    let to = to.strip_prefix("blob:").unwrap_or(to);
    let whole = whole.unwrap_or_default();
    let origin = match whole {
        "" => String::new(),
        _ => format!("{}/", held("location.origin")),
    };
    // One of no server is of no origin to this.
    let is_near = !origin.is_empty() && to.starts_with(&origin);
    let found = match policy {
        "no-referrer" => "",
        "same-origin" if !is_near => "",
        "origin" | "strict-origin" => &origin,
        "no-referrer-when-downgrade" | "unsafe-url" | "same-origin" => whole,
        _ if is_near => whole,
        _ => &origin,
    };
    Value::name(store.name(found).0)
}

pub fn set_referrer(interpreter: &Interpreter<'_>, mem: &mut Mem, referrer: Value) {
    let place = SOURCES.iter().position(|of| of.0 == "document.referrer");
    let place = place.expect("one of the sources");
    let held = *mem.get(window(interpreter, mem)).held;
    for at in [place, SOURCES.len() + place] {
        held.set(mem, at as u32, referrer);
    }
}

/// HTML §7.3.1 a navigable's "target name" as it is now, whoever gave it.
pub fn target_name(interpreter: &Interpreter<'_>, mem: &Mem) -> String {
    let held = *mem.get(window(interpreter, mem)).held;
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
    let (document, held) = (mem.get(window).document, *mem.get(window).held);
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

/// How large what a container shows is in pixels of the screen, and its `visit::Window::zoom`.
pub type Framed = ([u32; 2], f64);

impl Extent {
    fn new(mem: &mut Mem, sizes: Sizes) -> Ref<Extent> {
        let (r, new) = mem.make::<Extent>(0);
        new.set(sizes);
        new.is_framed();
        r
    }

    pub fn sizes(&self) -> Sizes {
        Sizes {
            view: self.view,
            zoom: self.zoom,
            scale: self.scale,
            bounds: Bounds {
                at: self.at,
                size: self.outer,
            },
            screen: self.screen,
            prefers_dark: self.scheme & scheme::ASKED != 0,
            owner: Framing {
                is_dark: self.scheme & scheme::AROUND != 0,
                has_bars: self.scheme & scheme::BARE == 0,
                margins: self.margins.map(|margin| margin.checked_sub(1)),
            },
            is_hidden: self.is_hidden != 0,
            is_popup: self.is_popup != 0,
            is_full: self.is_full != 0,
        }
    }

    fn set(&mut self, of: Sizes) {
        self.is_hidden = of.is_hidden.into();
        (self.zoom, self.scale) = (of.zoom, of.scale);
        self.is_popup = of.is_popup.into();
        self.is_full = of.is_full.into();
        (self.view, self.screen) = (of.view, of.screen);
        (self.at, self.outer) = (of.bounds.at, of.bounds.size);
        (self.stood_at, self.stood) = (self.at, self.outer);
        self.scheme = u16::from(of.prefers_dark) * scheme::ASKED;
        self.scheme |= u16::from(of.owner.is_dark) * scheme::AROUND;
        self.scheme |= u16::from(!of.owner.has_bars) * scheme::BARE;
        let one_more = |margin: Option<u32>| margin.map_or(0, |of| of.saturating_add(1));
        self.margins = of.owner.margins.map(one_more);
    }

    /// The window of a frame, whose container was looked at with this count, is so large inside, and its document is of an element of this
    /// scheme. Whether that is another than before, which a frame of its own tells it. One without a box keeps the size that it had, and has none
    /// where it had no box yet.
    pub fn measure(&mut self, view: Option<Framed>, scheme: u16, count: u32) -> bool {
        let (is_first, was) = (self.measured == 0, (self.view, self.zoom));
        let is_unseen = u32::from(view.is_none());
        let has_turned = std::mem::replace(&mut self.is_unseen, is_unseen) != is_unseen;
        let is_other = self.scheme != scheme;
        match view {
            Some((view, zoom)) => (self.view, self.zoom) = (view, zoom),
            None if is_first => self.view = [0; 2],
            None => {}
        }
        self.measured = count;
        self.scheme = scheme;
        if is_first {
            self.is_framed();
        }
        has_turned || !is_first && ((self.view, self.zoom) != was || is_other)
    }

    /// Whether it is another than at the last frame. It is not from now on.
    pub fn is_framed(&mut self) -> bool {
        let (now, was) = ((self.view, self.zoom), (self.framed, self.framed_zoom));
        (self.framed, self.framed_zoom) = now;
        now != was
    }
}

/// The person of this path prefers the dark scheme, or the light one.
pub fn prefers(interpreter: &mut Interpreter<'_>, mem: &mut Mem, is_dark: bool) {
    let extent = mem.get(window(interpreter, mem)).extent;
    let scheme = mem.get(extent).scheme;
    let new = (scheme & !scheme::ASKED) | (u16::from(is_dark) * scheme::ASKED);
    if new != scheme {
        mem.edit(extent).scheme = new;
        is_resized(interpreter, mem);
    }
}

/// Whether the window of the realm that runs is in a frame whose container has no box.
pub fn is_unseen(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let extent = mem.get(window(interpreter, mem)).extent;
    mem.get(extent).is_unseen != 0
}

/// How large the window of the realm that runs is.
pub fn sizes(interpreter: &Interpreter<'_>, mem: &Mem) -> Sizes {
    let own = mem.get(window(interpreter, mem));
    let sizes = mem.get(own.extent).sizes();
    let top = mem.get(mem.get(own.root).frame);
    match top.realm == interpreter.realm {
        true => sizes,
        false => Sizes {
            view: sizes.view,
            zoom: sizes.zoom,
            prefers_dark: sizes.prefers_dark,
            owner: sizes.owner,
            ..mem.get(mem.get(of_realm(mem, top.realm)).extent).sizes()
        },
    }
}

/// What the document of the realm that runs has from the element that shows it: the bits of `scheme`.
pub fn scheme(interpreter: &Interpreter<'_>, mem: &Mem) -> u16 {
    mem.get(mem.get(window(interpreter, mem)).extent).scheme
}

/// The task of a window that has other sizes from now on, which stand in `A` as numbers. The styles and the boxes are made again where
/// they go by it, and the next frame tells the page (`rendering::frame`).
pub fn resizes(s: &mut Step<'_, '_>) -> Next {
    let cells = *s.mem.get(s.row(A)).cells;
    let side = |i| cells.get(s.mem, i).and_then(Value::as_number);
    let number = |i| side(i).expect("a number for each side");
    let pair = |i| [i, i + 1].map(|i| number(i) as u32);
    let extent = s.mem.get(window(s.interpreter, s.mem)).extent;
    let was = s.mem.get(extent).sizes();
    let new = Sizes {
        view: pair(0),
        zoom: side(14).expect("a number"),
        scale: side(15).expect("a number"),
        bounds: Bounds {
            at: [2, 3].map(|i| number(i) as i32),
            size: pair(4),
        },
        screen: pair(6),
        prefers_dark: side(8) == Some(1.0),
        owner: Framing {
            is_dark: side(9) == Some(1.0),
            has_bars: side(10) == Some(1.0),
            ..was.owner
        },
        is_hidden: side(11) == Some(1.0),
        is_popup: side(12) == Some(1.0),
        is_full: side(13) == Some(1.0),
    };
    visibility::set(s.interpreter, s.mem, new.is_hidden);
    s.mem.edit(extent).set(new);
    if was.zoom != new.zoom {
        let document = document(s.interpreter, s.mem);
        rendering::zoomed(s.interpreter, s.mem, document);
    }
    let look = |of: &Sizes| {
        let page = (of.prefers_dark, of.owner, of.is_full);
        (of.view, of.zoom, of.screen, page)
    };
    if look(&was) != look(&new) {
        is_resized(s.interpreter, s.mem);
    }
    Next::Return(Value::UNDEFINED)
}

/// The window has this size from the beginning on: nothing was made that goes by it.
pub fn begin_with(interpreter: &Interpreter<'_>, mem: &mut Mem, to: Sizes) {
    let own = window(interpreter, mem);
    mem.edit(own).is_hidden = to.is_hidden.into();
    let extent = mem.get(own).extent;
    mem.edit(extent).set(to);
}

/// What goes by the window's size is made again, and a frame comes that tells of it.
pub fn is_resized(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let document = document(interpreter, mem);
    Changes::note(mem, document);
    rendering::ask(interpreter, mem);
}

/// Has the page's window take these sizes, in a task of its own.
pub fn resize(interpreter: &Interpreter<'_>, mem: &mut Mem, to: Sizes) {
    let schemes = [
        to.prefers_dark,
        to.owner.is_dark,
        to.owner.has_bars,
        to.is_hidden,
        to.is_popup,
        to.is_full,
    ];
    let sizes = [to.bounds.size, to.screen].into_iter().flatten();
    let sides = to.view.into_iter().map(f64::from);
    let sides = sides.chain(to.bounds.at.map(f64::from));
    let sides = sides.chain(sizes.map(f64::from));
    let sides = sides.chain(schemes.map(|is| f64::from(u8::from(is))));
    let sides = sides.chain([to.zoom, to.scale]).map(Value::number);
    let sides = List::default().extend(mem, sides);
    let given = Row::value(Row::of(mem, sides));
    tasks::queue(interpreter, mem, web(interpreter.store).resizes, [given]);
}

/// A script reads that the window stands so, before that is said of it. How it stands until then.
pub fn is_asked(interpreter: &Interpreter<'_>, mem: &mut Mem, bounds: Bounds) -> Bounds {
    let extent = mem.get(window(interpreter, mem)).extent;
    let of = mem.edit(extent);
    (of.at, of.outer) = (bounds.at, bounds.size);
    Bounds {
        at: of.stood_at,
        size: of.stood,
    }
}

/// Something was drawn on a canvas, which changes what the page shows and no box of it.
pub fn drew(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let site = site(interpreter, mem);
    let of = mem.edit(site);
    of.drawn = of.drawn.wrapping_add(1);
}

/// The origin as the page's address says it, whoever holds that.
pub fn origin(interpreter: &Interpreter<'_>, mem: &Mem) -> Value {
    origin_of(mem, window(interpreter, mem))
}

pub fn origin_of(mem: &Mem, window: Ref<Window>) -> Value {
    let alone = root::origin(mem, mem.get(window).root);
    alone.unwrap_or_else(|| held_by(mem, principal(mem, window), "location.origin"))
}

/// Whether the page's origin is one of `https:`: Mixed Content §4.3 "Does settings prohibit mixed security contexts?".
pub fn is_of_https(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    principal_part(interpreter, mem, "location.origin").starts_with("https:")
}

/// HTML §8.1.3.5 "secure context": whether the page came by a way that nobody else reads or writes. A worker whose address holds its script
/// is as its owner.
pub fn is_secure(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let mut window = window(interpreter, mem);
    while let Some(worker) = mem.get(window).worker.some()
        && worker::client(interpreter.store, mem, worker) != Client::Itself
    {
        window = of_realm(mem, worker::owner(mem, worker));
    }
    let window = principal(mem, window);
    let of = |name| text::whole(interpreter.store, mem, held_by(mem, window, name)).to_string();
    match &of("location.protocol")[..] {
        // A page of no address is one of the engine's own.
        "https:" | "file:" | "about:" => true,
        "blob:" => {
            let origin = of("location.origin");
            origin.starts_with("https:") || cookie::is_local(&address::parts(&origin)[3].1)
        }
        _ => cookie::is_local(&of("location.hostname")),
    }
}

/// HTML §8.1.3.5 "cross-origin isolated capability": whether the scripts of its origin may share memory.
pub fn is_isolated(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    mem.get(site(interpreter, mem)).grants & ISOLATED != 0
}

/// Takes from the global object that is made what only a secure context has, and what only an isolated one: Chrome 159 has there no
/// SharedArrayBuffer without that, though the memories of WebAssembly are over them.
fn hides(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    if !is_secure(interpreter, mem) {
        crate::member::hide_secure(interpreter, mem);
    }
    if !is_isolated(interpreter, mem) {
        let global = interpreter.intrinsic(mem, Intrinsic::Global);
        let name = interpreter.store.name("SharedArrayBuffer");
        interpreter.take_names(mem, global, |of| of == name);
    }
}

/// What the current window shares with those of its origin.
pub fn site(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Site> {
    mem.get(window(interpreter, mem)).site
}

/// The current global object's associated Document.
pub fn document(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Node> {
    mem.get(window(interpreter, mem)).document
}
