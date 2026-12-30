//! HTML §7.3 Infrastructure for sequences of documents and §4.8.5 The iframe element: the documents of the page's frames, which are of
//! its origin and so of its world. Each has a realm and an event loop's share of its own, and who runs the page goes from one to the
//! next.
//!
//! The window of a frame is made when something first asks for it: nothing of an `about:blank` that nobody looks at can be told from
//! its absence.
//!
//! A document of another origin, or one that `sandbox` gives an origin of its own, is in another renderer: who runs the page says so as it is
//! asked for, and again once it is loaded.
//!
//! Residual. Not covered: `beforeunload` of a frame that navigates and `pagehide` of one whose container goes, `frame` of a frameset,
//! `object` and `embed`. The next diff builds: the containers, by the same functions. Absence shows as: a frame whose `pagehide` listener
//! saves nothing, and an `object` that shows what stands in it.

use crate::address::{self, Resolved};
use crate::auxiliary;
use crate::blob;
use crate::body;
use crate::boxes::{self, View, content_size};
use crate::document;
use crate::element::{self, change};
use crate::given::Given;
use crate::headers::Headers;
use crate::history;
use crate::image;
use crate::javascript;
use crate::kept;
use crate::load_timing;
use crate::loading::{self, Comes, Reads};
use crate::markup::{self, Gives};
use crate::member::{Built, attribute, does, thread, web};
use crate::others;
use crate::permissions_policy;
use crate::picker;
use crate::refresh;
use crate::remote;
use crate::rendering;
use crate::reporting;
use crate::request::{self, Aim, How, Request, Use};
use crate::root;
use crate::scheme;
use crate::script;
use crate::security_policy;
use crate::service_workers;
use crate::tasks::{self, Ready};
use crate::tree::is_connected;
use crate::visit::{self, Framing, Happened};
use crate::window::{self, Framed, Window};
use crate::worker;
use csp::sandbox::Flags;
use encoding::Encoding;
use mime_sniff::MimeType;
use renderer_base::Work;
use renderer_css::hints;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::{Kind, QName, Tree, attributes, shadow};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_html::{Parser, Start};
use renderer_idl::global;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue, tag};
use renderer_js::realm::{Intrinsic, Realm, realm_value};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_xml::Parser as Xml;
use url::Url;

const INITIAL: u16 = 1;
/// HTML §7.5.1 "create and initialize a Document object", step 2: the window of the `about:blank` is that of the next document too. In Chrome 159
/// that is so where the navigable had somewhere to go as it was made; an empty one was loaded with that document, and has a window for each.
const KEPT: u16 = 2;

record! {
    /// HTML §7.3.1 "navigable".
    pub struct Frame = 126 {
        /// `INITIAL` until another document takes the place of the `about:blank` that each begins with, and `KEPT` with it: see there.
        is_initial: u16,
        /// 1 while the document around it waits for this one to be loaded.
        delays: u32,
        /// `FAR` while it shows a document that no script here sees, with `COMES` where the next one is such. Of one whose container is in another
        /// renderer `GONE` where that is there no more, and `RETIRED` from the end of its document here until what comes of it is known.
        is_far: u16,
        /// 1 once its parser got a text: see `loading`.
        pub has_text: u16,
        /// How far who runs the page is with the document: its own `Phase`.
        pub phase: u32,
        /// The number of the document that it shows (`number`), and that of the one that comes with the next task.
        pub shown: u32,
        comes: u32,
        /// Of a tab's own: `OPENED` where a script opened it, `CLOSES` once one closed it, and `ALONE` where the page was told on the path that nobody
        /// has it open.
        tab: u32,
        /// How its next document comes to be at its entry: a `Way`.
        way: u16,
        /// Of the outermost: 1 where who runs the page said that some entries of its history are of frames.
        pub is_joint: u16,
        /// `history::Steps` of the page, of the outermost, and how many entries its documents here made of which who runs the page is told.
        pub steps: [u32; 2],
        pub pushed: u32,
        /// `given` as the navigation to its next document began: §7.4.2.1 "target snapshot params".
        next_flags: u32,
        /// Its container, or none for the page's own.
        pub element: Ref<Node>,
        /// The navigable around one whose container is in another renderer, or none for the outermost.
        pub outer: Ref<Frame>,
        /// §7.3.2.2 "opener browsing context", or none.
        pub opener: Ref<Frame>,
        /// The name of such a one, or a hole.
        pub name: Value,
        /// That of its window, or none before something asked for it.
        pub realm: Ref<Realm>,
        /// Its WindowProxy, once there is one: that realm's global object, or a `remote::window`.
        proxy: Ref<Object>,
        /// The request whose answer is its next document.
        request: Ref<Request>,
        pub parser: Ref<Parser>,
        /// The one of an XML document, which has no other.
        pub xml: Ref<Xml>,
        /// The essence of the type of the document that it shows, or that comes with the next task. A hole for `text/html`.
        kind: Value,
        /// The reply that brought it, or none.
        reply: Ref<body::Response>,
        /// HTML §4.12.1.1 "pending parsing-blocking script".
        pub blocks: Ref<Request>,
        /// The script element whose end tag the parser met, while the microtasks before it run.
        pub ended: Ref<Node>,
        /// How many of the scripts for the end of the document had their turn.
        pub deferred: f64,
        /// The size of its content box that who runs the page was told last, while its document is in another renderer.
        told: [u32; 2],
        /// Its `visit::Window::zoom` then.
        told_zoom: f64,
        /// The number of its window: see `others`.
        pub number: u32,
        /// The `csp::sandbox::Flags` of the document that it shows, of one that is in this renderer.
        pub flags: u32,
        /// See `permissions_policy`: what is withheld from that document, and the header of its response, or a hole.
        pub withheld: [u32; 4],
        pub permissions: Value,
        /// `document.referrer` of the document that its navigation brings, or a hole where that is what its container says.
        referrer: Value,
        /// The "declared origin" of its container as its document was asked for, or a hole: see `permissions_policy`.
        pub declared: Value,
        /// The origin of what one of `others` shows, or a hole.
        pub origin: Value,
        /// What who runs the page keeps of the entry that its next document stands at, as a text with a unit for each byte, or a hole.
        state: Value,
    }
}

/// HTML §7.4.2.1 "history handling behavior" of the navigation that brings a frame its next document.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
enum Way {
    Replaces,
    Pushes,
    /// Who runs the page has it be at the entry already.
    Returns,
}

const OPENED: u32 = 1;
const CLOSES: u32 = 2;
const ALONE: u32 = 4;
const APART: u32 = 8;

/// How many frames a page may have. One more is an element that shows nothing: Chrome 159, which counts those of all its renderers.
const MOST: u32 = 1000;

/// The type of the document that comes, or that it shows.
pub fn kind(store: &Store, mem: &Mem, frame: Ref<Frame>) -> String {
    match mem.get(frame).kind {
        Value::HOLE => loading::HTML.to_owned(),
        kind => text::whole(store, mem, kind).to_string(),
    }
}

pub fn set_kind(store: &Store, mem: &mut Mem, frame: Ref<Frame>, kind: &str) {
    mem.edit(frame).kind = match kind {
        loading::HTML => Value::HOLE,
        kind => Value::name(store.name(kind).0),
    };
}

const COMES: u16 = 1;
const FAR: u16 = 2;
const GONE: u16 = 4;
const RETIRED: u16 = 8;
/// Its document is to hear that it goes, with a task that waits.
const RETIRES: u16 = 32;
/// With `RETIRES`: another renderer has the next one already.
const AWAY: u16 = 64;
/// With `RETIRES`: it is gone itself.
const LEAVES: u16 = 128;
/// With `FAR`: what is in there has no use for the wheel.
const FREE: u16 = 16;
/// The first of the bits of `scheme` that who runs the page was told last with the size.
const SCHEME: u16 = 1 << 8;

pub fn value(frame: Ref<Frame>) -> Value {
    Value::handle::<{ tag::STATE }, _>(frame)
}

pub fn at(v: Value) -> Ref<Frame> {
    v.as_handle::<{ tag::STATE }, _>().expect("a frame")
}

/// The navigable of the outermost document of this renderer that is around the one whose realm runs, or is that.
pub fn top(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Frame> {
    let window = window::window(interpreter, mem);
    mem.get(mem.get(window).root).frame
}

/// The one whose realm runs.
pub fn current(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Frame> {
    mem.get(window::window(interpreter, mem)).frame
}

/// Whether the window whose realm runs is the outermost of all.
pub fn is_outermost(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    current(interpreter, mem) == outermost(interpreter, mem)
}

/// The number of the document whose realm runs: that which who runs the page gave with the answer that it came with, or of the document
/// that made it for one that no answer brought, and 0 for the page's own. A script of a document that its frame has left keeps its own.
pub fn number(interpreter: &Interpreter<'_>, mem: &Mem) -> u32 {
    let window = mem.get(window::window(interpreter, mem));
    match window.left {
        0 => mem.get(window.frame).shown,
        own => own - 1,
    }
}

/// The document that the frame shows makes place for another one.
fn is_left(mem: &mut Mem, frame: Ref<Frame>) {
    let of = mem.get(frame);
    let shown = of.shown;
    if let Some(realm) = of.realm.some() {
        let window = window::of_realm(mem, realm);
        mem.edit(window).left = shown + 1;
    }
}

pub fn is_top(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    mem.get(current(interpreter, mem)).element.is_none()
}

/// What stands for the navigable of a worker's window, which has none: its realm, and the number of the document that asked for it.
pub fn of_worker(mem: &mut Mem, realm: Ref<Realm>, shown: u32) -> Ref<Frame> {
    let (r, new) = mem.make::<Frame>(0);
    (new.realm, new.shown) = (realm, shown);
    r
}

/// HTML §15.3.2 "The page", the attribute `scrolling`: whether the window of the realm that runs may have bars.
pub fn has_bars(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    match mem.get(current(interpreter, mem)).element.some() {
        Some(element) => gives_bars(interpreter, mem, element),
        None => window::sizes(interpreter, mem).owner.has_bars,
    }
}

fn gives_bars(interpreter: &Interpreter<'_>, mem: &Mem, element: Ref<Node>) -> bool {
    let said = attribute_of(interpreter, mem, element, "scrolling");
    said.is_none_or(|said| {
        let said = text::whole(interpreter.store, mem, said).to_string();
        let words = ["no", "off", "noscroll"];
        !words.iter().any(|word| said.eq_ignore_ascii_case(word))
    })
}

/// The attributes `marginwidth` and `marginheight` of a container.
fn gives_margins(interpreter: &Interpreter<'_>, mem: &Mem, element: Ref<Node>) -> [Option<u32>; 2] {
    ["marginwidth", "marginheight"].map(|name| {
        let said = attribute_of(interpreter, mem, element, name)?;
        hints::integer(&text::whole(interpreter.store, mem, said).to_string())
    })
}

/// The margins of a container for the body that the document of the realm that runs has.
fn gives_body(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let document = window::document(interpreter, mem);
    if let Some(body) = document::body(mem, document).some() {
        has_body(interpreter, mem, body);
    }
}

/// HTML §15.3.2 "The page": a `body` came into the document whose realm runs. As in Chrome 159 it has the margins that the container gives it
/// as attributes from then on (Blink's HTMLBodyElement::DidNotifySubtreeInsertionsToDocument).
///
/// Residual. Not covered: a margin that the container has another of later, where another renderer has the document. The next diff builds: the
/// margins of each word on its size given to the body here. Absence shows as: an embedded page that keeps its edge as a script takes that away.
pub fn has_body(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let is_its = mem.get(r).owner() == window::document(interpreter, mem);
    if mem.get(r).name() != QName::html(Name::BODY) || !is_its {
        return;
    }
    let margins = match mem.get(current(interpreter, mem)).element.some() {
        Some(element) => gives_margins(interpreter, mem, element),
        None => window::sizes(interpreter, mem).owner.margins,
    };
    for (name, margin) in ["marginwidth", "marginheight"].into_iter().zip(margins) {
        if let Some(margin) = margin {
            let store = interpreter.store;
            let value = Value::name(store.name(&margin.to_string()).0);
            let name = QName::plain(store.name(name));
            element::change_of(interpreter, mem, r, name, Some(value));
        }
    }
}

/// What stands for a navigable whose container is in another renderer, in the document that `around` shows.
pub fn other(mem: &mut Mem, around: Ref<Frame>, number: u32) -> Ref<Frame> {
    let (r, new) = mem.make::<Frame>(0);
    (new.is_far, new.outer, new.number) = (FAR, around, number);
    new.name = Value::name(Name::EMPTY.0);
    r
}

/// The container of such a one is gone. Whether it is so now: not before its document heard that it goes.
pub fn leaves(mem: &mut Mem, frame: Ref<Frame>) -> bool {
    let of = mem.edit(frame);
    let is_now = of.is_far & RETIRES == 0;
    of.is_far |= if is_now { GONE } else { LEAVES };
    is_now
}

/// A window that is a tab's own has this opener, or none any more.
pub fn has_opener(mem: &mut Mem, frame: Ref<Frame>, opener: Ref<Frame>) {
    let of = mem.edit(frame);
    of.opener = opener;
    of.tab |= u32::from(!opener.is_none()) * OPENED;
}

/// No page of another site has the window open on this path: see `auxiliary::own_opener`.
pub fn stays_alone(mem: &mut Mem, frame: Ref<Frame>) {
    mem.edit(frame).tab |= ALONE;
}

pub fn is_alone(mem: &Mem, frame: Ref<Frame>) -> bool {
    mem.get(frame).tab & ALONE != 0
}

/// No other finds this window of a tab, and it is known to no script but its own: see `auxiliary::alone`.
pub fn stands_apart(mem: &mut Mem, frame: Ref<Frame>) {
    mem.edit(frame).tab |= ALONE | APART;
}

pub fn is_opened_by_script(mem: &Mem, frame: Ref<Frame>) -> bool {
    mem.get(frame).tab & OPENED != 0
}

/// A script closes the window of a tab: §7.2.2.1 "is closing".
pub fn closes(mem: &mut Mem, frame: Ref<Frame>) {
    mem.edit(frame).tab |= CLOSES;
}

/// §7.2.2.1 `closed`: so is one that a script closes, before it goes.
pub fn is_closed(mem: &Mem, frame: Ref<Frame>) -> bool {
    mem.get(frame).tab & CLOSES != 0 || is_gone(mem, frame)
}

/// Whether no window is around this document any more: that of a tab is there while its document goes from one renderer to another.
pub fn is_gone(mem: &Mem, frame: Ref<Frame>) -> bool {
    let of = mem.get(frame);
    match of.element.is_none() && of.outer.is_none() {
        true => of.is_far & GONE != 0,
        false => !is_alive(mem, frame),
    }
}

/// §7.3.1 "parent" of a navigable, or itself for the outermost, whichever renderer has it.
pub fn parent(mem: &Mem, frame: Ref<Frame>) -> Ref<Frame> {
    let outer = || mem.get(frame).outer.some();
    above(mem, frame).or_else(outer).unwrap_or(frame)
}

/// §7.3.1.2 "top-level traversable", whichever renderer has it.
pub fn outermost(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Frame> {
    outermost_of(mem, top(interpreter, mem))
}

/// The same of this one.
pub fn outermost_of(mem: &Mem, mut at: Ref<Frame>) -> Ref<Frame> {
    loop {
        match parent(mem, at) {
            next if next == at => return at,
            next => at = next,
        }
    }
}

/// §7.2.4 "ancestor origins list" of what this frame shows, the innermost first.
pub fn ancestors(interpreter: &Interpreter<'_>, mem: &Mem, of: Ref<Frame>) -> Vec<Value> {
    let near = std::iter::successors(around(mem, of), |window| {
        around(mem, mem.get(*window).frame)
    });
    let near = near.map(|window| window::origin_of(mem, window));
    near.chain(root::origins(interpreter, mem)).collect()
}

/// Whether each document around the one whose realm runs is of its origin.
pub fn has_own_around(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let text = |of: Value| text::whole(interpreter.store, mem, of).to_string();
    let own = text(window::origin(interpreter, mem));
    let mut all = ancestors(interpreter, mem, current(interpreter, mem)).into_iter();
    all.all(|of| own != "null" && text(of) == own)
}

/// The window around a frame, which its own navigable shows still.
fn around(mem: &Mem, frame: Ref<Frame>) -> Option<Ref<Window>> {
    let element = mem.get(frame).element.some()?;
    let around = window::showing(mem, mem.get(element).owner())?;
    let realm = realm_here(mem, mem.get(around).frame)?;
    (window::of_realm(mem, realm) == around).then_some(around)
}

/// The window whose document has the next one of the frame come: the one around it, or for a window that a script opened, the opener's, whose origin the
/// documents have that come there: see `auxiliary`.
fn beside(interpreter: &Interpreter<'_>, mem: &Mem, frame: Ref<Frame>) -> Ref<Window> {
    if !mem.get(frame).element.is_none() {
        return around(mem, frame).expect("a frame that is alive has a window around it");
    }
    let opener = mem.get(frame).opener.some();
    let realm = opener.and_then(|opener| realm_here(mem, opener));
    match realm {
        Some(realm) => window::of_realm(mem, realm),
        None => window::window(interpreter, mem),
    }
}

/// The navigable of the document that its container is in.
pub fn above(mem: &Mem, frame: Ref<Frame>) -> Option<Ref<Frame>> {
    around(mem, frame).map(|window| mem.get(window).frame)
}

/// Whether its container is still where a frame shows something: the way up ends at the page's own document.
pub fn is_alive(mem: &Mem, frame: Ref<Frame>) -> bool {
    let mut way = vec![frame];
    while let Some(at) = way.last().copied() {
        let of = mem.get(at);
        if of.is_far & (GONE | RETIRED) != 0 {
            return false;
        }
        let Some(element) = of.element.some() else {
            match of.outer.some() {
                Some(outer) => way.push(outer),
                None => return true,
            }
            continue;
        };
        // A script may put a container into the document that it shows.
        let above = above(mem, at).filter(|above| !way.contains(above));
        match above.filter(|_| is_connected(mem, element)) {
            Some(above) => way.push(above),
            None => return false,
        }
    }
    true
}

/// All frames of the page, but for its own, in the order they were made.
pub fn all(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<Ref<Frame>> {
    let frames = *mem.get(window::site(interpreter, mem)).frames;
    frames.iter(mem).map(at).collect()
}

/// The frames of a document, those in its shadow trees among them. HTML has them in tree order, and Chrome 159 in that in which they came.
pub fn below(interpreter: &Interpreter<'_>, mem: &Mem, document: Ref<Node>) -> Vec<Ref<Frame>> {
    let is_one = |frame: &Ref<Frame>| {
        let element = mem.get(*frame).element;
        mem.get(element).owner() == document && is_connected(mem, element)
    };
    let mut found = all(interpreter, mem);
    found.retain(is_one);
    found
}

/// The frame of a container that shows one.
pub fn of_element(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> Option<Ref<Frame>> {
    let frames = *mem.get(window::site(interpreter, mem)).frames;
    let found = frames.iter(mem).map(at);
    let mut found = found.filter(|frame| mem.get(*frame).element == r);
    found.next().filter(|frame| is_alive(mem, *frame))
}

/// The same for one that the parser made: the frame that says `load` before the parser goes on.
pub fn made(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Option<Ref<Frame>> {
    let says = enters(interpreter, mem, r, true);
    let frame = of_element(interpreter, mem, r).filter(|_| says)?;
    delays(mem, frame);
    Some(frame)
}

/// A script opened its document, which is its own from now on.
pub fn is_opened(mem: &mut Mem, frame: Ref<Frame>) {
    mem.edit(frame).is_initial = 0;
}

/// The frame whose realm runs goes on with the document that it has, where the script of an address gave it no other. Its container says
/// `load` all the same if that is the `about:blank` that it began with.
pub fn stays(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let frame = current(interpreter, mem);
    let Some(around) = around(mem, frame) else {
        return;
    };
    let realm = node::realm_of(mem, mem.get(around).document).expect("a window has one");
    within(interpreter, mem, realm, |interpreter, mem| {
        if mem.get(frame).is_initial == 0 {
            return is_there(interpreter, mem, frame);
        }
        let machine = web(interpreter.store).frame_loads;
        tasks::queue(interpreter, mem, machine, [value(frame)]);
    });
}

/// Whether the element is one that shows a document.
pub fn is_container(mem: &Mem, r: Ref<Node>) -> bool {
    let name = mem.get(r).name();
    name == QName::html(Name::IFRAME) || name == QName::html(Name::FRAME)
}

/// Its attribute's text.
fn attribute_of(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    r: Ref<Node>,
    name: &str,
) -> Option<Value> {
    attributes::get(mem, r, QName::plain(interpreter.store.name(name)))
}

/// Runs this in another realm.
pub fn within<R>(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    realm: Ref<Realm>,
    run: impl FnOnce(&mut Interpreter<'_>, &mut Mem) -> R,
) -> R {
    let home = interpreter.realm;
    interpreter.enter_realm(mem, realm);
    let result = run(interpreter, mem);
    interpreter.enter_realm(mem, home);
    result
}

/// The realm of what the frame shows, where that is in this renderer and something asked for it.
pub fn realm_here(mem: &Mem, frame: Ref<Frame>) -> Option<Ref<Realm>> {
    let of = mem.get(frame);
    of.realm.some().filter(|_| of.is_far & FAR == 0)
}

/// Those that show a document of this renderer: that of the page's own first, and then the frames and the windows that its scripts opened.
pub fn shown_here(interpreter: &Interpreter<'_>, mem: &Mem, own: Ref<Frame>) -> Vec<Ref<Frame>> {
    let mut all = all(interpreter, mem);
    all.extend(others::all(interpreter, mem));
    all.retain(|frame| *frame != own && realm_here(mem, *frame).is_some() && is_alive(mem, *frame));
    all.insert(0, own);
    all
}

/// Whether what the frame shows is in another renderer.
pub fn is_far(mem: &Mem, frame: Ref<Frame>) -> bool {
    mem.get(frame).is_far & FAR != 0
}

/// Those that show a document of this renderer: that of the page's own first, and then the frames and the windows that its scripts opened.
pub fn shown_here(interpreter: &Interpreter<'_>, mem: &Mem, own: Ref<Frame>) -> Vec<Ref<Frame>> {
    let mut all = all(interpreter, mem);
    all.extend(others::all(interpreter, mem));
    all.retain(|frame| *frame != own && realm_here(mem, *frame).is_some() && is_alive(mem, *frame));
    all.insert(0, own);
    all
}

/// Runs this in the realm of the document that the frame shows.
pub fn inside<R>(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    frame: Ref<Frame>,
    run: impl FnOnce(&mut Interpreter<'_>, &mut Mem) -> R,
) -> R {
    let realm = mem.get(frame).realm.some().unwrap_or(interpreter.realm);
    within(interpreter, mem, realm, run)
}

/// Runs this in the realm of the window that shows the document, or in the one that runs where none does.
pub fn within_that_of<R>(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    run: impl FnOnce(&mut Interpreter<'_>, &mut Mem) -> R,
) -> R {
    let shown = window::showing(mem, document).and_then(|_| node::realm_of(mem, document));
    let realm = shown.unwrap_or(interpreter.realm);
    within(interpreter, mem, realm, run)
}

/// The same for a part of a machine's step.
pub fn step_in<R>(
    s: &mut Step<'_, '_>,
    document: Ref<Node>,
    run: impl FnOnce(&mut Step<'_, '_>) -> R,
) -> R {
    let home = s.interpreter.realm;
    let shown = window::showing(s.mem, document).and_then(|_| node::realm_of(s.mem, document));
    s.interpreter.enter_realm(s.mem, shown.unwrap_or(home));
    let result = run(s);
    s.interpreter.enter_realm(s.mem, home);
    result
}

/// The WindowProxy of a frame.
pub fn global(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) -> Value {
    if mem.get(frame).proxy.is_none() && mem.get(frame).is_far & FAR != 0 {
        let proxy = remote::window(interpreter, mem, frame, None);
        mem.edit(frame).proxy = proxy;
    }
    if let Some(proxy) = mem.get(frame).proxy.some() {
        return Value::object(proxy);
    }
    let realm = realm(interpreter, mem, frame);
    Value::object(Realm::get(mem, realm, Intrinsic::Global))
}

/// The realm of its window, which is made now if nobody asked for it before: §7.3.2.1 "create a new browsing context and document".
fn realm(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) -> Ref<Realm> {
    if let Some(realm) = mem.get(frame).realm.some() {
        return realm;
    }
    let blank = Value::name(interpreter.store.name("about:blank").0);
    begin(interpreter, mem, frame, blank, loading::HTML);
    let realm = mem.get(frame).realm;
    within(interpreter, mem, realm, |interpreter, mem| {
        begin_blank(interpreter, mem, frame);
    });
    realm
}

/// The document whose realm runs, which was just made, is the "initial about:blank" of the frame: nothing but the three elements that every
/// document has.
pub fn begin_blank(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    let document = window::document(interpreter, mem);
    let start = start(mem, document);
    let parser = Parser::new(mem, start);
    Parser::close(mem, parser);
    let store = interpreter.store;
    let html = markup::html(interpreter);
    let rest = html.parse(store, mem, parser, &mut Work::new(1 << 10));
    debug_assert_eq!(rest, renderer_html::Rest::Done, "it has no text");
    Parser::take_made(mem, parser);
    gives_body(interpreter, mem);
    mem.edit(frame).parser = Ref::NONE;
    let all = tasks::of(interpreter, mem);
    mem.edit(all).ready = Ready::Complete as u16;
}

/// The realm that runs is that of the window that the frame, which shows nothing yet, has from now on. `goes`: whether it goes somewhere at once.
pub fn shows_here(interpreter: &Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>, goes: bool) {
    let realm = interpreter.realm;
    let proxy = mem.get(realm).global;
    let of = mem.edit(frame);
    (of.realm, of.proxy) = (realm, proxy);
    of.is_far = 0;
    of.is_initial = if goes { INITIAL | KEPT } else { INITIAL };
}

fn start(mem: &Mem, document: Ref<Node>) -> Start {
    Start {
        document,
        scripting: node::runs_scripts(mem, document),
        keeps_mode: false,
        shadow_roots: true,
        is_inert: false,
    }
}

/// Gives the frame a window whose document is at the address. The object that stood for its window before stands for this one, and what
/// was in that is where only its own functions find it.
fn begin(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    frame: Ref<Frame>,
    address: Value,
    kind: &str,
) {
    let around = beside(interpreter, mem, frame);
    let old = mem.get(frame).realm.some();
    let sizes = old.filter(|_| mem.get(frame).element.is_none());
    let sizes = sizes.map(|old| mem.get(mem.get(window::of_realm(mem, old)).extent).sizes());
    let name = match old {
        Some(old) => within(interpreter, mem, old, |interpreter, mem| {
            window::target_name(interpreter, mem)
        }),
        None => target_name(interpreter, mem, frame),
    };
    let name = Value::name(interpreter.store.name(&name).0);
    let realm = interpreter.another_realm(mem, global::WINDOW);
    if let Some(proxy) = mem.get(frame).proxy.some() {
        let new = mem.get(realm).global;
        interpreter.exchange_globals(mem, proxy, old, (new, Some(realm)));
    }
    if let Some(old) = old {
        worker::is_left(interpreter, mem, old);
    }
    within(interpreter, mem, realm, |interpreter, mem| {
        window::begin(interpreter, mem, around, frame, (name, address), kind);
        let is_hidden = mem.get(mem.get(around).extent).is_hidden;
        let own = window::window(interpreter, mem);
        mem.edit(own).is_hidden = (is_hidden != 0).into();
        let extent = mem.get(own).extent;
        mem.edit(extent).is_hidden = is_hidden;
        if let Some(sizes) = sizes {
            // It is that of a tab, whatever is around the one that opened it.
            root::begin(interpreter, mem, None, Flags::NONE);
            window::begin_with(interpreter, mem, sizes);
        }
        sandboxes(interpreter, mem, frame);
    });
    let proxy = mem.get(realm).global;
    let of = mem.edit(frame);
    (of.realm, of.proxy) = (realm, proxy);
}

/// The document that the frame shows now has what its container and that one's document give it.
fn sandboxes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    let of = mem.get(frame);
    let flags = match of.element.is_none() {
        true => given(interpreter, mem, frame),
        false => Flags::held(of.next_flags),
    };
    keeps(interpreter, mem, flags);
    permissions_policy::of_frame(interpreter, mem, frame, None);
}

/// §7.1.5 "determining the creation sandboxing flags" of a document of the frame: by its container, and by what is around that.
fn given(interpreter: &Interpreter<'_>, mem: &Mem, frame: Ref<Frame>) -> Flags {
    let element = mem.get(frame).element;
    if element.is_none() {
        // A sandbox that lacks `allow-popups-to-escape-sandbox` opens no window here: see `auxiliary`.
        return Flags::NONE;
    }
    let words = attribute_of(interpreter, mem, element, "sandbox");
    let words = words.map(|words| text::whole(interpreter.store, mem, words).to_string());
    let around = around(mem, frame).map_or(0, |around| mem.get(mem.get(around).frame).flags);
    Flags::of(words.as_deref()).with(Flags::held(around))
}

/// The frame begins to go to another document: true where that has an origin of its own whatever its address.
fn begins(interpreter: &Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) -> bool {
    let flags = given(interpreter, mem, frame);
    begins_with(mem, frame, flags)
}

fn begins_with(mem: &mut Mem, frame: Ref<Frame>, flags: Flags) -> bool {
    mem.edit(frame).next_flags = flags.into();
    flags.is_alone()
}

/// What a sandbox forbids the document that the frame goes to.
pub fn next_flags(mem: &Mem, frame: Ref<Frame>) -> Flags {
    Flags::held(mem.get(frame).next_flags)
}

/// What a sandbox forbids the document whose realm runs.
pub fn flags(interpreter: &Interpreter<'_>, mem: &Mem) -> Flags {
    Flags::held(mem.get(current(interpreter, mem)).flags)
}

/// The document whose realm runs has these.
pub fn keeps(interpreter: &Interpreter<'_>, mem: &mut Mem, flags: Flags) {
    let frame = current(interpreter, mem);
    mem.edit(frame).flags = flags.into();
    if !flags.runs_scripts() {
        let document = window::document(interpreter, mem);
        mem.edit(document).raise(node::flag::NO_SCRIPTS);
    }
}

/// The name that its container gives it.
fn own_name(interpreter: &Interpreter<'_>, mem: &Mem, frame: Ref<Frame>) -> String {
    let name = attribute_of(interpreter, mem, mem.get(frame).element, "name");
    name.map_or(String::new(), |name| {
        text::whole(interpreter.store, mem, name).to_string()
    })
}

/// §7.3.1 "target name", as it is now.
pub fn target_name(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) -> String {
    match mem.get(frame).realm.some() {
        Some(realm) => within(interpreter, mem, realm, |interpreter, mem| {
            window::target_name(interpreter, mem)
        }),
        None => match mem.get(frame).name {
            // That of the document that another renderer has, or whose container one has.
            Value::HOLE => own_name(interpreter, mem, frame),
            name => text::whole(interpreter.store, mem, name).to_string(),
        },
    }
}

/// Nobody waits any more for what a realm asked for.
pub(crate) fn drop_requests(interpreter: &mut Interpreter<'_>, mem: &mut Mem, realm: Ref<Realm>) {
    let requests = *mem.get(window::site(interpreter, mem)).requests;
    for r in Vec::from_iter(requests.iter(mem)) {
        let r = request::request(r);
        // What it did to its databases and locks is for the other documents that have them too.
        let is_shared = [Use::Databases, Use::Locks].contains(&mem.get(r).purpose());
        if mem.get(r).realm == realm && !is_shared {
            request::orphans(interpreter, mem, r);
        }
    }
}

/// Lets go the frames whose container is gone: §7.3.1.6 "destroy a child navigable". Who runs the page calls it before it looks which is
/// next.
pub fn sweep(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let site = window::site(interpreter, mem);
    if mem.get(site).frames.is_empty() {
        return;
    }
    let all = all(interpreter, mem);
    let (alive, gone): (Vec<_>, Vec<_>) = all.into_iter().partition(|frame| is_alive(mem, *frame));
    if gone.is_empty() {
        return;
    }
    let alive = alive.into_iter().map(value);
    let alive = List::default().extend(mem, Vec::from_iter(alive));
    mem.edit(site).frames = alive;
    for frame in gone {
        forget(interpreter, mem, frame);
    }
}

/// What the frame waited for is for nobody any more, and nobody waits for the frame.
fn forget(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    cancel(interpreter, mem, frame);
    if let Some(realm) = mem.get(frame).realm.some() {
        inside(interpreter, mem, frame, reporting::leaves);
        worker::is_left(interpreter, mem, realm);
    }
    // First that the window is gone: who hears that nothing is shown any more takes it for one that waits for its next document.
    others::leaves(interpreter, mem, frame);
    leaves_far(interpreter, mem, frame);
    is_there(interpreter, mem, frame);
}

/// What the frame showed from another renderer is for nobody any more.
fn leaves_far(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    let of = mem.edit(frame);
    if of.is_far & FAR != 0 && of.shown != 0 {
        let shown = std::mem::take(&mut of.shown);
        visit::happened(interpreter, mem, || Happened::FrameGone(shown));
    }
}

/// Its navigation that is under way ends.
fn cancel(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    if let Some(r) = std::mem::take(&mut mem.edit(frame).request).some() {
        request::cancel(interpreter, mem, r);
    }
}

/// The document around it no longer waits for it.
pub fn is_there(interpreter: &Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    let of = mem.edit(frame);
    if std::mem::take(&mut of.delays) == 0 {
        return;
    }
    let owner = mem.get(mem.get(frame).element).owner();
    let window = window::showing(mem, owner);
    let window = window.unwrap_or_else(|| window::window(interpreter, mem));
    let all = mem.get(window).tasks;
    let open = &mut mem.edit(all).frames_open;
    *open = open.saturating_sub(1);
}

/// The document around it waits for it, and so does that one's load event.
fn delays(mem: &mut Mem, frame: Ref<Frame>) {
    // Nobody waits for the window of a tab.
    let Some(around) = around(mem, frame) else {
        debug_assert!(
            mem.get(frame).element.is_none(),
            "one that is alive has a window around it"
        );
        return;
    };
    let all = mem.get(around).tasks;
    if std::mem::replace(&mut mem.edit(frame).delays, 1) == 0 {
        mem.edit(all).frames_open += 1;
    }
}

/// §4.8.5 "The iframe HTML element insertion steps", for one that came into the document whose realm runs. Whether it says `load` now,
/// before the script goes on.
pub fn enters(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    is_parsed: bool,
) -> bool {
    // One that a script moves begins anew.
    sweep(interpreter, mem);
    let site = window::site(interpreter, mem);
    let old = all(interpreter, mem).into_iter();
    if let Some(old) = old.into_iter().find(|frame| mem.get(*frame).element == r) {
        let others = mem.get(site).frames.iter(mem).filter(|v| at(*v) != old);
        let others = Vec::from_iter(others);
        let others = List::default().extend(mem, others);
        mem.edit(site).frames = others;
        forget(interpreter, mem, old);
    }
    if mem.get(site).frames.len() + others::count(interpreter, mem) >= MOST {
        return false;
    }
    let shown = number(interpreter, mem);
    let (frame, new) = mem.make::<Frame>(0);
    (new.element, new.is_initial, new.shown) = (r, INITIAL, shown);
    new.state = Value::HOLE;
    let frames = std::mem::take(&mut mem.edit(site).frames).push(mem, value(frame));
    mem.edit(site).frames = frames;
    if begins(interpreter, mem, frame) {
        // No script sees into the `about:blank` that it begins with.
        let of = mem.edit(frame);
        (of.is_far, of.shown) = (FAR, 0);
    }
    let goal = goal(interpreter, mem, r);
    let entered = match &goal {
        _ if !is_parsed => others::Entered::Script,
        Some(Goal::Address(to)) if !is_local(interpreter, mem, *to) => others::Entered::Asks,
        _ => others::Entered::Rests,
    };
    others::enters(interpreter, mem, frame, entered);
    match goal {
        None => true,
        Some(goal) => {
            mem.edit(frame).is_initial |= KEPT;
            process(interpreter, mem, frame, goal);
            false
        }
    }
}

/// Where the attributes of a container send its frame.
enum Goal {
    /// The document whose text its `srcdoc` is.
    Text(Value),
    Address(Value),
}

/// Whether nobody is asked for a document at this address.
fn is_local(interpreter: &Interpreter<'_>, mem: &Mem, address: Value) -> bool {
    let whole = text::whole(interpreter.store, mem, address).to_string();
    whole.starts_with("about:") || whole.starts_with("javascript:")
}

/// §4.8.5 "shared attribute processing steps for iframe and frame elements", or none for an `about:blank`.
fn goal(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Option<Goal> {
    if let Some(text) = attribute_of(interpreter, mem, r, "srcdoc") {
        // Chrome 159 lets a frame element have the attribute too, whose document then has no text.
        let text = match mem.get(r).name() == QName::html(Name::FRAME) {
            true => Value::name(Name::EMPTY.0),
            false => text,
        };
        return Some(Goal::Text(text));
    }
    let src = attribute_of(interpreter, mem, r, "src")?;
    if text::len(interpreter.store, mem, src) == 0 {
        return None;
    }
    let document = mem.get(r).owner();
    let Resolved::Is(to) = address::resolve(interpreter, mem, document, src) else {
        return None;
    };
    let whole = text::whole(interpreter.store, mem, to).to_string();
    let is_blank = whole.split(['?', '#']).next() == Some("about:blank");
    (!is_blank).then_some(Goal::Address(to))
}

/// §4.8.5 "process the iframe attributes" with an attribute that changed.
pub fn changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, name: QName) {
    let is = |of| name == QName::plain(interpreter.store.name(of));
    if !is_container(mem, r) {
        return;
    }
    let is_margin = is("marginwidth") || is("marginheight");
    if is_margin || is("scrolling") {
        let frame = of_element(interpreter, mem, r);
        let Some(realm) = frame.and_then(|frame| realm_here(mem, frame)) else {
            return;
        };
        return within(
            interpreter,
            mem,
            realm,
            |interpreter, mem| match is_margin {
                true => gives_body(interpreter, mem),
                false => window::is_resized(interpreter, mem),
            },
        );
    }
    if !is("src") && !is("srcdoc") && !is("loading") {
        return;
    }
    if is("loading") {
        let waits = of_element(interpreter, mem, r).map(|frame| mem.get(frame).request);
        let waits = waits
            .and_then(Ref::some)
            .filter(|r| request::is_waited_for(mem, *r));
        if let Some(waits) = waits.filter(|_| !image::is_lazy(interpreter, mem, r)) {
            comes_near(interpreter, mem, waits);
        }
        return;
    }
    let hides = is("src") && attribute_of(interpreter, mem, r, "srcdoc").is_some();
    if hides {
        return;
    }
    let Some(frame) = of_element(interpreter, mem, r) else {
        return;
    };
    let blank = || Value::name(interpreter.store.name("about:blank").0);
    let goal = match goal(interpreter, mem, r) {
        Some(goal) => goal,
        None if is("src") && attribute_of(interpreter, mem, r, "src").is_none() => return,
        None => Goal::Address(blank()),
    };
    process(interpreter, mem, frame, goal);
}

/// HTML §4.8.5 "an iframe srcdoc document": whether the document of the realm that runs is one.
pub fn is_srcdoc(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let address = window::visited_value(interpreter, mem, "location.href");
    text::whole(interpreter.store, mem, address).to_string() == "about:srcdoc"
}

fn about_srcdoc(interpreter: &Interpreter<'_>) -> Value {
    Value::name(interpreter.store.name("about:srcdoc").0)
}

fn process(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>, goal: Goal) {
    let is_new = is_new(mem, frame);
    delays(mem, frame);
    mem.edit(frame).referrer = Value::HOLE;
    let element = mem.get(frame).element;
    match goal {
        Goal::Text(text) => {
            cancel(interpreter, mem, frame);
            mem.edit(frame).way = way(is_new) as u16;
            let address = about_srcdoc(interpreter);
            if begins(interpreter, mem, frame) {
                let aim = aim_of(interpreter, mem, element, is_new);
                let r = history::request(interpreter, mem, address, &aim);
                let text = body::encoded(interpreter.store, mem, text);
                mem.edit(r).body = text;
                return asks(interpreter, mem, frame, r);
            }
            let number = number(interpreter, mem);
            show(
                interpreter,
                mem,
                frame,
                (address, text, Encoding::UTF_8),
                number,
            );
        }
        Goal::Address(to) => {
            let aim = aim_of(interpreter, mem, element, is_new);
            let r = history::request(interpreter, mem, to, &aim);
            if image::is_lazy(interpreter, mem, element) {
                // What its container says by now is what it is asked for with, whenever that is.
                let policy = script::policy_attribute(interpreter, mem, element);
                let of = mem.edit(r);
                (of.element, of.policy) = (element, policy);
                is_there(interpreter, mem, frame);
                cancel(interpreter, mem, frame);
                mem.edit(frame).request = r;
                return rendering::waits_near(interpreter, mem, r);
            }
            let aim = Aim {
                sandbox: Some(given(interpreter, mem, frame)),
                ..aim
            };
            aim.give(interpreter.store, mem, r);
            let src = attribute_of(interpreter, mem, element, "src");
            if let Some(src) = src.filter(|src| text::has_parts(interpreter.store, mem, *src)) {
                let task = [value(frame), request::value(r), src];
                tasks::queue(interpreter, mem, web(interpreter.store).frame_told, task);
                return;
            }
            departs(interpreter, mem, frame, r);
        }
    }
}

/// §4.8.5 "navigate an iframe or frame" and §7.4.2.2 "navigate" have the entry of a frame replaced while its document is not loaded, or is the
/// `about:blank` that it began with.
pub fn is_new(mem: &Mem, frame: Ref<Frame>) -> bool {
    let of = mem.get(frame);
    of.delays != 0 || is_first(mem, frame)
}

/// §7.5.1 "is initial about:blank".
pub fn is_first(mem: &Mem, frame: Ref<Frame>) -> bool {
    mem.get(frame).is_initial & INITIAL != 0
}

fn way(replaces: bool) -> Way {
    if replaces { Way::Replaces } else { Way::Pushes }
}

/// What its container says of the document that the attributes of it lead to.
fn aim_of(interpreter: &Interpreter<'_>, mem: &Mem, element: Ref<Node>, replaces: bool) -> Aim {
    let policy = attribute_of(interpreter, mem, element, "referrerpolicy");
    let policy = policy.map(|of| text::whole(interpreter.store, mem, of).to_string());
    Aim {
        replaces,
        policy: policy.unwrap_or_default(),
        ..Aim::default()
    }
}

/// A container whose document is asked for where it comes near did, with this request.
pub fn comes_near(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let element = mem.get(r).element;
    let frame = of_element(interpreter, mem, element);
    let Some(frame) = frame.filter(|frame| mem.get(*frame).request == r) else {
        return;
    };
    mem.edit(frame).request = Ref::NONE;
    departs(interpreter, mem, frame, r);
}

/// The frame goes where the request says, by what its window does for that if it has one: to a fragment, or by a script.
fn departs(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>, r: Ref<Request>) {
    match mem.get(frame).realm.some() {
        Some(realm) => within(interpreter, mem, realm, |interpreter, mem| {
            let depart = web(interpreter.store).depart;
            let given = history::departure(mem, r, [Value::NULL; 2]);
            tasks::queue(interpreter, mem, depart, given);
        }),
        None => navigate(interpreter, mem, frame, r),
    }
}

/// The host sees an address that holds something unknown, the text in `C`, before the frame in `A` goes to it by the request in `B`.
pub fn told(s: &mut Step<'_, '_>) -> Next {
    let (frame, r) = (at(s.at(A)), request::request(s.at(B)));
    if s.stage() == 0 {
        let src = s.at(C);
        return history::tell_host(s, "src", src, OWN, 1);
    }
    if is_alive(s.mem, frame) {
        departs(s.interpreter, s.mem, frame, r);
    }
    Next::Return(Value::UNDEFINED)
}

/// The task that shows another document in the frame in `A`, at the address in `B` and with the text in `C`, whose bytes were in the
/// encoding of the number in `D`, or one that is not in this renderer: the one that is there hears of it first. The host is told of a
/// text that a script made for `srcdoc`.
pub fn shows(s: &mut Step<'_, '_>) -> Next {
    let (frame, address, text) = (at(s.at(A)), s.at(B), s.at(C));
    let of = s.mem.get(frame);
    // Another one may have been chosen meanwhile.
    let is_meant = (address == Value::HOLE) == (of.is_far & COMES != 0);
    if !is_meant || !is_alive(s.mem, frame) {
        return Next::Return(Value::UNDEFINED);
    }
    if let Some(realm) = of.realm.some().filter(|_| s.stage() == 0) {
        let hide = Value::int(web(s.interpreter.store).hide.number());
        return s.run(Machine::InRealm, [realm_value(realm), hide], OWN, 1);
    }
    if address != Value::HOLE {
        if s.stage() < 2 {
            let number = s.at(D).as_int().expect("its number");
            let encoding = Encoding::of_number(number as u8);
            others::stands(s.interpreter, s.mem, frame, (address, text));
            comes_in(s.interpreter, s.mem, frame, (address, encoding));
            let is_srcdoc = address == about_srcdoc(s.interpreter);
            if !is_srcdoc || !text::has_parts(s.interpreter.store, s.mem, text) {
                loading::takes(s.interpreter, s.mem, frame, text);
                return Next::Return(Value::UNDEFINED);
            }
            let parser = s.mem.get(frame).parser;
            return markup::tell_host(s, Gives::Srcdoc, Reads::Html(parser), text, OWN, 2);
        }
        loading::takes(s.interpreter, s.mem, frame, text);
        return Next::Return(Value::UNDEFINED);
    }
    let is_there = s.mem.get(frame).comes != 0;
    let size = if is_there {
        need!(far_size(s, frame))
    } else {
        (([0; 2], window::sizes(s.interpreter, s.mem).zoom), 0)
    };
    goes_far(s.interpreter, s.mem, frame);
    // The page has another picture.
    let frames = rendering::of(s.interpreter, s.mem);
    s.mem.edit(frames).pictured += 1;
    let number = s.mem.get(frame).shown;
    if s.mem.get(frame).element.is_none() {
        // No container is to hear that it is loaded.
        return Next::Return(Value::UNDEFINED);
    }
    if number == 0 {
        // Nothing came, and no one says when that is loaded.
        return s.run_last(web(s.interpreter.store).frame_loads, [value(frame)]);
    }
    let how = request::How {
        mode: request::How::NAVIGATE,
        ..request::How::FETCH
    };
    let empty = Value::name(Name::EMPTY.0);
    let r = Request::new(s.interpreter, s.mem, empty, how);
    let element = s.mem.get(frame).element;
    let of = s.mem.edit(r);
    of.set_purpose(Use::FrameLoads);
    (of.element, of.number) = (element, number);
    s.mem.edit(frame).request = r;
    request::ask(s.interpreter, s.mem, r);
    tells_size(s, frame, size);
    Next::Return(Value::UNDEFINED)
}

/// How large the content box of the frame's container is and what zoom that has, which is in the document whose realm runs, with the bits of `scheme` for what it
/// shows: nothing where it has no box.
fn far_size(s: &mut Step<'_, '_>, frame: Ref<Frame>) -> Result<(Framed, u16), Next> {
    let element = s.mem.get(frame).element;
    let styled = boxes::ready_as_is(s)?;
    let bare = u16::from(!gives_bars(s.interpreter, s.mem, element)) * scheme::BARE;
    let size = |view: Option<View<'_>>| {
        let view = view?;
        let shows = scheme::within(&view.style(element), styled.schemes) | bare;
        let own = view.own(element).map(|own| content_size(&own))?;
        let size = own.map(|side| side.round().pixels().max(0.0) as u32);
        Some(((size, view.style(element).zoom), shows))
    };
    let size = boxes::view(s.interpreter, s.mem, &styled, size);
    let zoom = window::sizes(s.interpreter, s.mem).zoom;
    Ok(size.unwrap_or((([0; 2], zoom), 0)))
}

fn tells_size(s: &mut Step<'_, '_>, frame: Ref<Frame>, (size, shows): (Framed, u16)) {
    let of = s.mem.edit(frame);
    (of.told, of.told_zoom) = size;
    of.is_far = (of.is_far & (SCHEME - 1)) | (shows * SCHEME);
    let number = of.shown;
    let element = of.element;
    let framing = Framing {
        is_dark: shows & scheme::AROUND != 0,
        has_bars: shows & scheme::BARE == 0,
        margins: gives_margins(s.interpreter, s.mem, element),
    };
    let asks_dark = shows & scheme::ASKED != 0;
    visit::happened(s.interpreter, s.mem, || {
        Happened::FrameSized(number, size, (framing, asks_dark))
    });
}

/// The frames of the document whose realm runs that show one of another renderer.
fn far(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<Ref<Frame>> {
    let document = window::document(interpreter, mem);
    let is_one = |frame: &Ref<Frame>| {
        let of = mem.get(*frame);
        let is_far = of.is_far & FAR != 0 && of.shown != 0;
        is_far && mem.get(of.element).owner() == document && is_alive(mem, *frame)
    };
    all(interpreter, mem).into_iter().filter(is_one).collect()
}

/// Whether `tells_sizes` has anybody to tell.
pub fn has_told(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> bool {
    !far(interpreter, mem).is_empty() || !heeding(interpreter, mem).is_empty()
}

/// The documents in the frames of the one whose realm runs that this renderer has too, where something in them is to hear that its window is another.
/// What only shows is measured as it is drawn.
fn heeding(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Vec<Ref<Node>> {
    let document = window::document(interpreter, mem);
    let mut all = all(interpreter, mem);
    all.retain(|frame| {
        let element = mem.get(*frame).element.some();
        let is_its = element.is_some_and(|element| mem.get(element).owner() == document);
        is_its && realm_here(mem, *frame).is_some() && is_alive(mem, *frame)
    });
    let heeds = |frame: Ref<Frame>| {
        inside(interpreter, mem, frame, |interpreter, mem| {
            rendering::heeds_size(interpreter, mem).then(|| window::document(interpreter, mem))
        })
    };
    all.into_iter().filter_map(heeds).collect()
}

/// Tells who runs the page of those whose content box has another size now, or another scheme, and the windows of this renderer the same.
pub fn tells_sizes(s: &mut Step<'_, '_>) -> Result<(), Next> {
    for document in heeding(s.interpreter, s.mem) {
        step_in(s, document, |s| {
            if measures(s)? {
                rendering::is_laid_with(s.interpreter, s.mem);
            }
            Ok(())
        })?;
    }
    let mut changed = Vec::new();
    for frame in far(s.interpreter, s.mem) {
        let size = far_size(s, frame)?;
        let of = s.mem.get(frame);
        if size != ((of.told, of.told_zoom), of.is_far / SCHEME) {
            changed.push((frame, size));
        }
    }
    for (frame, size) in changed {
        tells_size(s, frame, size);
    }
    Ok(())
}

/// Queues that task among those of the window that runs, for a document of this renderer that has this number.
fn show(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    frame: Ref<Frame>,
    (address, text, encoding): (Value, Value, Encoding),
    number: u32,
) {
    let of = mem.edit(frame);
    (of.comes, of.is_far) = (number, of.is_far & !COMES);
    (of.kind, of.reply) = (Value::HOLE, Ref::NONE);
    let machine = web(interpreter.store).frame_shows;
    let encoding = Value::int(encoding.number().into());
    tasks::queue(
        interpreter,
        mem,
        machine,
        [value(frame), address, text, encoding],
    );
}

/// The frame that this request is to bring a document, if it did not go elsewhere meanwhile.
pub fn asking(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> Option<Ref<Frame>> {
    let of = match mem.get(r).element.some() {
        Some(element) => of_element(interpreter, mem, element),
        None => {
            let mut all = others::all(interpreter, mem).into_iter();
            all.find(|frame| mem.get(*frame).request == r && is_alive(mem, *frame))
        }
    };
    of.filter(|frame| mem.get(*frame).request == r)
}

/// The document that another renderer has is loaded, as the container is to say.
pub fn is_loaded(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    if let Some(frame) = asking(interpreter, mem, r) {
        mem.edit(frame).request = Ref::NONE;
        let machine = web(interpreter.store).frame_loads;
        tasks::queue(interpreter, mem, machine, [value(frame)]);
    }
}

/// §7.3.1.7 "choose a navigable": the frame of this name that is there, as the window that runs sees it. None is a new one.
pub fn chosen(interpreter: &mut Interpreter<'_>, mem: &mut Mem, name: &str) -> Option<Ref<Frame>> {
    let own = current(interpreter, mem);
    match &name.to_ascii_lowercase()[..] {
        "" | "_self" => return Some(own),
        "_parent" => return Some(parent(mem, own)),
        "_top" => return Some(outermost(interpreter, mem)),
        "_blank" => return None,
        _ => {}
    }
    sweep(interpreter, mem);
    let near = all(interpreter, mem);
    let near = [own, top(interpreter, mem)].into_iter().chain(near);
    let mut others = others::all(interpreter, mem);
    others.retain(|frame| mem.get(*frame).tab & APART == 0);
    let mut all = near.chain(others);
    all.find(|frame| target_name(interpreter, mem, *frame) == name)
}

/// §7.4.2.4 "allowed by sandboxing to navigate" and what Chrome 159 asks besides: whether the document whose realm runs may have this window go to
/// the address. It may where the window or one around it is of its origin. The outermost window it may send to an address of that one's own
/// site, or anywhere once the person did something in this document. That of another tab it may where it opened that one, or a document of its origin
/// or one within such did, or where that one opened it (LocalFrame::CanNavigate). In a sandbox the words decide for each window that is not in it.
pub fn may_go(interpreter: &Interpreter<'_>, mem: &Mem, frame: Ref<Frame>, to: Value) -> bool {
    let store: &Store = interpreter.store;
    let own = current(interpreter, mem);
    let way = std::iter::successors(Some(frame), |at| {
        Some(parent(mem, *at)).filter(|above| above != at)
    });
    let way: Vec<Ref<Frame>> = way.collect();
    if way.contains(&own) {
        return true;
    }
    let opener = mem.get(frame).opener;
    let is_top = way.len() == 1;
    let is_own_top = is_top && frame == outermost(interpreter, mem);
    let flags = flags(interpreter, mem);
    if !flags.may_go_outside() {
        if is_own_top {
            return flags.may_go_top(window::is_active(interpreter, mem));
        }
        if !is_top || !flags.may_go_beside(opener == own) {
            return false;
        }
    }
    let text = |v| text::whole(store, mem, v).to_string();
    let origin = text(window::origin(interpreter, mem));
    let is_own = |at: &Ref<Frame>| {
        let of = mem.get(*at);
        // One that nobody else has is no other renderer's.
        let is_same = || of.origin != Value::HOLE && text(of.origin) == origin;
        of.is_far & FAR == 0 || origin != "null" && is_same()
    };
    let is_openers = || {
        let above = std::iter::successors(opener.some(), |at| {
            Some(parent(mem, *at)).filter(|above| above != at)
        });
        mem.get(own).opener == frame || above.into_iter().any(|at| is_own(&at))
    };
    way.iter().any(is_own)
        || is_top && is_openers()
        || is_own_top
            && (window::is_touched(interpreter, mem)
                || root::is_of_site(interpreter, mem, &text(to)))
}

/// §7.4.2.2 "navigate" a frame by a request that was not sent: to another document than it shows. Of one whose container is not here who runs
/// the page is asked for that, but for the window of a tab that is a path's alone (`Thread::has_tabs`): there the document comes as in a frame.
pub fn navigate(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    frame: Ref<Frame>,
    r: Ref<Request>,
) {
    if mem.get(frame).element.is_none() && !is_paths(interpreter, mem, frame) {
        let to = mem.get(r).address;
        let realm = realm_here(mem, frame).filter(|_| javascript::is_one(interpreter, mem, to));
        if let Some(realm) = realm {
            if !security_policy::blocks_navigation(interpreter, mem, Ref::NONE, to) {
                within(interpreter, mem, realm, |interpreter, mem| {
                    javascript::queue(interpreter, mem, to);
                });
            }
            return;
        }
        let aim = Aim {
            window: String::new(),
            other: mem.get(frame).number,
            ..Aim::of(interpreter.store, mem, r)
        };
        aim.give(interpreter.store, mem, r);
        return request::ask(interpreter, mem, r);
    }
    let source = window::of_realm(mem, mem.get(r).realm);
    let policy = Aim::of(interpreter.store, mem, r).policy;
    let to = text::whole(interpreter.store, mem, mem.get(r).address).to_string();
    let referrer = window::referrer_by(interpreter, mem, source, (&to, &policy));
    mem.edit(frame).referrer = referrer;
    cancel(interpreter, mem, frame);
    let mut aim = Aim::of(interpreter.store, mem, r);
    aim.replaces |= is_first(mem, frame);
    aim.give(interpreter.store, mem, r);
    mem.edit(frame).way = way(aim.replaces) as u16;
    delays(mem, frame);
    let around = beside(interpreter, mem, frame);
    let realm = node::realm_of(mem, mem.get(around).document).expect("a window has one");
    let to = mem.get(r).address;
    within(interpreter, mem, realm, |interpreter, mem| {
        let store: &Store = interpreter.store;
        let whole = text::whole(store, mem, to).to_string();
        if whole.starts_with("about:") {
            let sandbox = aim.sandbox;
            let sandbox = sandbox.unwrap_or_else(|| given(interpreter, mem, frame));
            begins_with(mem, frame, sandbox);
            let (empty, number) = (Value::name(Name::EMPTY.0), number(interpreter, mem));
            return show(
                interpreter,
                mem,
                frame,
                (to, empty, Encoding::UTF_8),
                number,
            );
        }
        if whole.starts_with("javascript:") {
            let element = mem.get(frame).element;
            if security_policy::blocks_navigation(interpreter, mem, element, to) {
                return;
            }
            // It runs in the window that it goes to, which this makes.
            let realm = self::realm(interpreter, mem, frame);
            within(interpreter, mem, realm, |interpreter, mem| {
                javascript::queue(interpreter, mem, to);
            });
            return;
        }
        asks(interpreter, mem, frame, r);
    });
}

/// Whether it is a window that a script of the page opened on a path whose tabs nobody else has.
pub fn is_paths(interpreter: &mut Interpreter<'_>, mem: &Mem, frame: Ref<Frame>) -> bool {
    let of = mem.get(frame);
    thread(interpreter).has_tabs && of.outer.is_none() && of.tab & (OPENED | APART) != 0
}

/// The frame of this number that who runs the page has go somewhere. With `is_first` it stood there before the page was left, and is not to go where
/// it went somewhere by itself since it came.
fn led(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    (window, is_first): (u32, bool),
) -> Option<Ref<Frame>> {
    let mut all = all(interpreter, mem).into_iter();
    let frame = all.find(|frame| mem.get(*frame).number == window)?;
    let went = !self::is_first(mem, frame) || !mem.get(frame).request.is_none();
    (is_alive(mem, frame) && !(is_first && went)).then_some(frame)
}

/// A document of another renderer has the window of this number go somewhere. Who runs the page has the address and tells it to nobody but the
/// server, and asks for it as this one says that its frame does: it is that frame's navigation as any other, but the document around it waits
/// neither for this one nor any more for the one that ends (Chrome 159, nav-cancelation-2 of WPT).
/// `to`: see `led`.
pub fn goes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, to: (u32, bool), number: u32) {
    let Some(frame) = led(interpreter, mem, to) else {
        return;
    };
    let around = around(mem, frame).expect("a frame that is alive has a window around it");
    let realm = node::realm_of(mem, mem.get(around).document).expect("a window has one");
    let replaces = is_new(mem, frame);
    cancel(interpreter, mem, frame);
    is_there(interpreter, mem, frame);
    mem.edit(frame).way = Way::Returns as u16;
    within(interpreter, mem, realm, |interpreter, mem| {
        let nowhere = Value::name(Name::EMPTY.0);
        let aim = Aim {
            other: number,
            replaces,
            ..Aim::default()
        };
        let r = history::request(interpreter, mem, nowhere, &aim);
        asks(interpreter, mem, frame, r);
    });
}

/// The document at a `blob:` address is of another renderer where the sandbox gives it an origin of its own. This one alone has the bytes, which go
/// with the request as the text of an `srcdoc` does.
fn brings_blob(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let store: &Store = interpreter.store;
    let of = mem.get(r);
    let is_get = text::whole(store, mem, of.method).to_string() == "GET";
    let address = text::whole(store, mem, of.address).to_string();
    let is_its = address.starts_with("blob:") && is_get && of.body == Value::NULL;
    if is_its && let Some((bytes, kind)) = blob::found(interpreter, mem, &address) {
        let name = Value::name(store.name("content-type").0);
        let headers = Headers::of_pairs(store, mem, [(name, kind)].into_iter());
        let of = mem.edit(r);
        (of.body, of.headers) = (bytes, headers);
    }
}

/// Asks for the next document of the frame, whose container is in the window that runs. Who runs the page says whether it is one of this
/// renderer.
fn asks(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>, r: Ref<Request>) {
    let store: &Store = interpreter.store;
    let mut aim = Aim::of(store, mem, r);
    let sandbox = aim.sandbox;
    let sandbox = sandbox.unwrap_or_else(|| given(interpreter, mem, frame));
    if begins_with(mem, frame, sandbox) {
        brings_blob(interpreter, mem, r);
    }
    aim.window = target_name(interpreter, mem, frame);
    aim.give(store, mem, r);
    let (own, element) = (interpreter.realm, mem.get(frame).element);
    let declared = element
        .some()
        .and_then(|element| permissions_policy::Stated::of(interpreter, mem, element).declared);
    mem.edit(frame).declared = declared.map_or(Value::HOLE, |declared| {
        let origin = declared.origin().to_string();
        Value::name(interpreter.store.name(&origin).0)
    });
    let of = mem.edit(r);
    (of.element, of.realm) = (element, own);
    of.set_purpose(Use::Frame);
    let how = request::How {
        mode: request::How::NAVIGATE,
        credentials: 2,
        cache: mem.get(r).how().cache,
        redirect: 0,
    };
    Request::set_how(mem, r, how);
    mem.edit(frame).request = r;
    request::ask(interpreter, mem, r);
}

/// Those whose containers are in other renderers, or that have none, and whose documents are here: that of a picker last.
pub fn roots(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<Ref<Frame>> {
    let mut all = others::all(interpreter, mem);
    all.extend(picker::frame(interpreter, mem));
    all.retain(|frame| realm_here(mem, *frame).is_some() && is_alive(mem, *frame));
    all
}

/// The navigable of a document that no script finds, before it has one: see `picker`.
pub fn apart(mem: &mut Mem) -> Ref<Frame> {
    let (r, new) = mem.make::<Frame>(0);
    (new.shown, new.number) = (u32::MAX, u32::MAX);
    (new.name, new.kind) = (Value::name(Name::EMPTY.0), Value::HOLE);
    (new.origin, new.referrer) = (Value::HOLE, Value::HOLE);
    r
}

/// The realm that runs is that of such a one from now on.
pub fn has_realm(interpreter: &Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    mem.edit(frame).realm = interpreter.realm;
}

/// Such a one is gone for good.
pub fn goes_for_good(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    let of = mem.edit(frame);
    of.is_far |= GONE;
    let realm = of.realm;
    worker::is_left(interpreter, mem, realm);
}

/// The realm for a document of this number that comes into the navigable, whose container is in another renderer, and whether it has a window that
/// stays. Else the object that stood for the window before stands for the one of this realm.
pub fn is_joined(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (frame, number): (Ref<Frame>, u32),
) -> (Ref<Realm>, bool) {
    debug_assert!(
        mem.get(frame).element.is_none(),
        "one whose container is here shows what that asks for"
    );
    let of = mem.get(frame);
    let kept = realm_here(mem, frame).filter(|_| of.is_initial & KEPT != 0);
    if let Some(realm) = kept {
        joined(mem, frame, number);
        return (realm, true);
    }
    if realm_here(mem, frame).is_some() {
        goes_far(interpreter, mem, frame);
    }
    let realm = interpreter.another_realm(mem, global::WINDOW);
    if let Some(proxy) = mem.get(frame).proxy.some() {
        let new = mem.get(realm).global;
        interpreter.exchange_globals(mem, proxy, None, (new, Some(realm)));
    }
    let proxy = mem.get(realm).global;
    let of = mem.edit(frame);
    (of.realm, of.proxy) = (realm, proxy);
    joined(mem, frame, number);
    (realm, false)
}

fn joined(mem: &mut Mem, frame: Ref<Frame>, number: u32) {
    let of = mem.edit(frame);
    (of.is_far, of.is_initial, of.shown) = (0, 0, number);
    (of.blocks, of.ended) = (Ref::NONE, Ref::NONE);
    (of.deferred, of.phase) = (0.0, 0);
}

/// Whether what stands for a navigable of another renderer's container is still for one.
pub fn is_known(mem: &Mem, frame: Ref<Frame>) -> bool {
    let of = mem.get(frame);
    let is_retired = of.is_far & (GONE | RETIRED) == RETIRED;
    is_alive(mem, frame) || is_retired && of.outer.some().is_none_or(|of| is_alive(mem, of))
}

/// Another renderer has the document of a navigable, whose window no script here sees into from now on.
pub fn is_shown_elsewhere(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    if mem.get(frame).is_far & RETIRED != 0 {
        goes_far(interpreter, mem, frame);
    } else if mem.get(frame).is_far & RETIRES != 0 {
        mem.edit(frame).is_far |= AWAY;
    }
}

/// Whether the document that the frame shows has yet to hear that it goes.
pub fn is_retiring(mem: &Mem, frame: Ref<Frame>) -> bool {
    mem.get(frame).is_far & RETIRES != 0
}

/// The document whose realm runs is to go: see `retires`.
pub fn is_to_retire(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let own = current(interpreter, mem);
    mem.edit(own).is_far |= RETIRES;
    let given = [value(own), Value::int(mem.get(own).shown as i32)];
    tasks::queue(interpreter, mem, web(interpreter.store).retires, given);
}

/// The document of the number in `B`, whose realm runs, is none of the navigable in `A` any more, whose next one another renderer has, or nobody, or
/// this one, which may have shown that by now: it hears that it goes. The window is one that is closed until `is_shown_elsewhere`, and stays that
/// where the container is gone.
///
/// Residual. Not covered: the `about:blank` that a window begins with goes without a word. The next diff builds: a next document that waits until
/// the one before it has heard. Absence shows as: no `pagehide` at a window that a script opened and that goes somewhere, as Chrome 159 has one.
pub fn retires(s: &mut Step<'_, '_>) -> Next {
    let (frame, realm) = (at(s.at(A)), s.interpreter.realm);
    let of = s.mem.get(frame);
    let is_there = realm_here(s.mem, frame) == Some(realm);
    if is_there && Value::int(of.shown as i32) != s.at(B) {
        // Its window is that of the next one.
        return Next::Return(Value::UNDEFINED);
    }
    let is_blank = window::visited(s.interpreter, s.mem, "location.href") == "about:blank";
    let is_initial = is_blank && (!is_there || of.is_initial != 0);
    if s.stage() == 0 && !is_initial {
        return s.run(web(s.interpreter.store).hide, [], OWN, 1);
    }
    if !is_there {
        return Next::Return(Value::UNDEFINED);
    }
    let of = s.mem.edit(frame);
    let was = of.is_far;
    of.is_far = was & !(RETIRES | AWAY | LEAVES) | RETIRED;
    worker::is_left(s.interpreter, s.mem, realm);
    if was & AWAY != 0 {
        goes_far(s.interpreter, s.mem, frame);
    }
    if was & LEAVES != 0 {
        others::is_left(s.interpreter, s.mem, frame);
    }
    Next::Return(Value::UNDEFINED)
}

/// What the frame showed is gone, and its window is one that no script here sees into.
fn goes_far(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    if mem.get(frame).element.is_none() {
        // Its window had the name until now, and no container is here that has it.
        let name = target_name(interpreter, mem, frame);
        mem.edit(frame).name = Value::name(interpreter.store.name(&name).0);
    }
    is_left(mem, frame);
    leaves_far(interpreter, mem, frame);
    let of = mem.edit(frame);
    (of.is_far, of.is_initial) = (FAR, 0);
    (of.parser, of.xml) = (Ref::NONE, Ref::NONE);
    (of.blocks, of.ended) = (Ref::NONE, Ref::NONE);
    of.shown = of.comes;
    let old = std::mem::take(&mut of.realm).some();
    if let Some(proxy) = mem.get(frame).proxy.some() {
        let new = remote::window(interpreter, mem, frame, Some(proxy));
        interpreter.exchange_globals(mem, proxy, old, (new, None));
    }
    if let Some(old) = old {
        worker::is_left(interpreter, mem, old);
    }
}

/// The frame is to show the document of this number, which another renderer has, or with 0 none at all.
fn is_elsewhere(interpreter: &Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>, number: u32) {
    let of = mem.edit(frame);
    (of.comes, of.is_far) = (number, of.is_far | COMES);
    let given = [value(frame), Value::HOLE, Value::HOLE];
    tasks::queue(interpreter, mem, web(interpreter.store).frame_shows, given);
}

/// Whether the document that came may not be shown in this frame, by its response, whose reports are sent.
fn refuses(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    frame: Ref<Frame>,
    r: Ref<body::Response>,
) -> bool {
    let store: &Store = interpreter.store;
    let headers = body::headers(mem, r);
    let mut get = |name| {
        let value = Headers::get(store, mem, headers, name)?;
        Some(text::whole(store, mem, value).to_string())
    };
    let [enforced, reported] = security_policy::HEADERS.map(|(name, _)| get(name));
    let [enforced, reported, options] =
        [enforced, reported, get("x-frame-options")].map(Option::unwrap_or_default);
    let endpoints = get(reporting::HEADER).unwrap_or_default();
    let around = ancestors(interpreter, mem, frame);
    let origin = |of: Value| Url::parse(&text::whole(store, mem, of).to_string(), None);
    let around: Vec<Option<Url>> = around.into_iter().map(origin).collect();
    let (own, status, _) = body::parts(mem, r);
    let own = Url::parse(&text::whole(store, mem, own).to_string(), None);
    let stated = csp::Stated {
        enforced: &enforced,
        reported: &reported,
        options: &options,
    };
    let framing = stated.framed(own.as_ref(), &around);
    if let Some(own) = &own {
        for violated in &framing.violated {
            security_policy::reports_frame(interpreter, mem, violated, (own, &endpoints), status);
        }
    }
    framing.refuses
}

/// §7.4.5 "load a document" of what came, in the realm around the frame.
///
/// Residual. Not covered: pictures, sound and video, which leave an empty document here. The next diff builds: the documents that §7.5.6
/// makes for them. Absence shows as: a frame with a picture as its address that is empty.
pub fn answered(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let answer = mem.get(r).answer;
    let Some(mut frame) = asking(interpreter, mem, r) else {
        return;
    };
    let is_tabs = mem.get(frame).element.is_none();
    let is_apart = is_tabs && Aim::of(interpreter.store, mem, r).is_alone;
    if is_apart && mem.get(frame).tab & APART == 0 {
        // HTML §7.1.3.2 "enforce a response's opener policy": the document goes on in another group, and the window that was opened is closed.
        others::is_left(interpreter, mem, frame);
        frame = auxiliary::alone(interpreter, mem, None);
    }
    mem.edit(frame).request = Ref::NONE;
    let (store, number): (&Store, _) = (interpreter.store, mem.get(r).number);
    if mem.get(r).referrer != Value::HOLE {
        mem.edit(frame).referrer = mem.get(r).referrer;
    }
    if answer == Value::TRUE {
        return is_elsewhere(interpreter, mem, frame, number);
    }
    // HTML §7.4.2.2 has the check of `X-Frame-Options` and of `frame-ancestors` for what is in a frame.
    let is_refused = |interpreter: &mut Interpreter<'_>, mem: &mut Mem| {
        !is_tabs && refuses(interpreter, mem, frame, body::of(answer))
    };
    if answer == Value::NULL || is_refused(interpreter, mem) {
        return is_elsewhere(interpreter, mem, frame, 0);
    }
    let reply = body::of(answer);
    // §7.4.2.2: nothing comes of these.
    if matches!(mem.get(reply).status, 204 | 205) {
        return is_there(interpreter, mem, frame);
    }
    let kind = body::kind(store, mem, reply).and_then(|kind| MimeType::parse(&kind));
    let kind = kind.map_or(loading::HTML.to_owned(), |kind| kind.essence());
    let is_media = ["image/", "audio/", "video/"]
        .iter()
        .any(|of| kind.starts_with(of));
    // A document of the same origin goes by the encoding of the one around it: Chrome 159.
    let around = window::document(interpreter, mem);
    let url = body::address(store, mem, reply);
    let url = text::whole(store, mem, url).to_string();
    let origin = text::whole(store, mem, window::origin(interpreter, mem)).to_string();
    let around = address::is_of_origin(&url, &origin).then(|| node::encoding(mem, around));
    let (kind, (text, encoding)) = match Comes::of(&kind) {
        Some(Comes::Picture) => (&kind[..], (answer, Encoding::UTF_8)),
        Some(of) => (
            &kind[..],
            body::text_of(store, mem, reply, of.into(), around),
        ),
        None if is_media || kind == "application/pdf" => {
            let empty = Value::name(Name::EMPTY.0);
            (loading::HTML, (empty, Encoding::UTF_8))
        }
        // It is saved, and what is there stays.
        None => return is_there(interpreter, mem, frame),
    };
    // Where a redirect led is where the document is; what the page asked for is told as it wrote it.
    let to = body::shown_address(store, mem, reply, mem.get(r).address);
    show(interpreter, mem, frame, (to, text, encoding), number);
    set_kind(store, mem, frame, kind);
    mem.edit(frame).reply = reply;
}

/// Another document takes the place of the one that the frame shows, with this text for its parser.
pub fn commit(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    frame: Ref<Frame>,
    address: Value,
    text: Value,
) {
    let of = mem.edit(frame);
    (of.kind, of.reply) = (Value::HOLE, Ref::NONE);
    comes_in(interpreter, mem, frame, (address, Encoding::UTF_8));
    loading::takes(interpreter, mem, frame, text);
}

/// The new document of the frame, and its parser before it was given a text.
fn comes_in(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    frame: Ref<Frame>,
    (address, encoding): (Value, Encoding),
) {
    let is_kept = mem.get(frame).is_initial & KEPT != 0;
    if !is_kept {
        is_left(mem, frame);
        let of = mem.get(frame);
        if of.reply.is_none() && of.element.some().is_some() {
            others::is_local(interpreter, mem, frame);
        }
    }
    leaves_far(interpreter, mem, frame);
    let of = mem.edit(frame);
    of.shown = of.comes;
    let kind = kind(interpreter.store, mem, frame);
    match mem.get(frame).realm.some() {
        Some(realm) if is_kept => {
            let around = beside(interpreter, mem, frame);
            within(interpreter, mem, realm, |interpreter, mem| {
                window::begin_again(interpreter, mem, around, address, &kind);
            });
        }
        _ => begin(interpreter, mem, frame, address, &kind),
    }
    let realm = mem.get(frame).realm;
    within(interpreter, mem, realm, |interpreter, mem| {
        let document = window::document(interpreter, mem);
        node::set_encoding(mem, document, encoding);
        let referrer = mem.get(frame).referrer;
        if referrer != Value::HOLE {
            window::set_referrer(interpreter, mem, referrer);
        }
        sandboxes(interpreter, mem, frame);
        if let Some(reply) = mem.get(frame).reply.some() {
            if let Some(load) = mem.get(reply).load.some() {
                load_timing::follows(interpreter, mem, load);
            }
            let served = mem.get(reply).served;
            if served != Value::HOLE {
                service_workers::acts::is_served_by(interpreter, mem, served);
            }
            security_policy::of_reply(interpreter, mem, reply);
            reporting::of_reply(interpreter, mem, reply);
            let stated = security_policy::sandbox(interpreter, mem);
            let flags = flags(interpreter, mem).with(stated);
            keeps(interpreter, mem, flags);
            permissions_policy::of_frame(interpreter, mem, frame, Some(reply));
            refresh::of_reply(interpreter, mem, reply);
        }
        loading::begin(interpreter, mem, frame);
        entered(interpreter, mem, frame);
        let of = mem.edit(frame);
        (of.blocks, of.ended) = (Ref::NONE, Ref::NONE);
        (of.deferred, of.phase) = (0.0, 0);
        (of.is_initial, of.is_far) = (0, 0);
    });
}

/// The new document of a frame, whose realm runs, stands at its entry.
fn entered(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    let of = mem.edit(frame);
    let (state, way) = (std::mem::replace(&mut of.state, Value::HOLE), of.way);
    if state != Value::HOLE {
        let units = text::whole(interpreter.store, mem, state);
        let bytes: Vec<u8> = units.units().map(|unit| unit as u8).collect();
        let [state, given] = [(); 2].map(|()| {
            let state = kept::read(interpreter, mem, &bytes);
            state.unwrap_or(Value::NULL)
        });
        history::stands(interpreter, mem, [state, given]);
    }
    if way == Way::Pushes as u16 && !thread(interpreter).notes {
        let steps = history::used(interpreter, mem).pushed();
        history::set_used(interpreter, mem, steps);
    }
}

/// Whether nobody was told how the document comes to its entry, which who runs the page does not know of itself: whether it replaces the one
/// before.
pub fn replaces(mem: &Mem, frame: Ref<Frame>) -> Option<bool> {
    let way = mem.get(frame).way;
    (way != Way::Returns as u16).then_some(way == Way::Replaces as u16)
}

/// The next document of the frame of this number stands at an entry with these states and names.
pub fn is_kept(interpreter: &mut Interpreter<'_>, mem: &mut Mem, window: u32, state: &[u8]) {
    let mut all = all(interpreter, mem).into_iter();
    if let Some(frame) = all.find(|frame| mem.get(*frame).number == window) {
        mem.edit(frame).state = text::of_latin1(mem, state);
    }
}

/// Who runs the page has the frame of this number go to an `about:` address, whose document has this markup.
pub fn goes_blank(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    to: (u32, bool),
    (address, markup): (&str, &[u8]),
) {
    let Some(frame) = led(interpreter, mem, to) else {
        return;
    };
    cancel(interpreter, mem, frame);
    let around = around(mem, frame).expect("a frame that is alive has a window around it");
    let realm = node::realm_of(mem, mem.get(around).document).expect("a window has one");
    let address = Value::name(interpreter.store.name(address).0);
    let markup = text::of_str(mem, &String::from_utf8_lossy(markup));
    mem.edit(frame).way = Way::Returns as u16;
    within(interpreter, mem, realm, |interpreter, mem| {
        begins(interpreter, mem, frame);
        let number = number(interpreter, mem);
        let shown = (address, markup, Encoding::UTF_8);
        show(interpreter, mem, frame, shown, number);
    });
}

/// `location.reload()` of the frame whose realm runs.
pub fn reload(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let frame = current(interpreter, mem);
    let element = mem.get(frame).element;
    let address = window::visited_value(interpreter, mem, "location.href");
    if is_srcdoc(interpreter, mem)
        && let Some(text) = attribute_of(interpreter, mem, element, "srcdoc")
    {
        process(interpreter, mem, frame, Goal::Text(text));
        mem.edit(frame).way = Way::Replaces as u16;
        return;
    }
    let aim = Aim {
        replaces: true,
        ..Aim::default()
    };
    let r = history::request(interpreter, mem, address, &aim);
    // §7.4.5 Populating a session history entry has Fetch's "reload-navigation flag" set, of which Chrome 159 makes this mode.
    let how = How {
        cache: How::NO_CACHE,
        ..mem.get(r).how()
    };
    Request::set_how(mem, r, how);
    navigate(interpreter, mem, frame, r);
}

/// The operands of `Machine::InRealm` that have the container of the frame whose realm runs say that its document is loaded, or none for the
/// page's own: §7.5.8 "completely finish loading", step 2.
pub fn container(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<[Value; 3]> {
    let frame = current(interpreter, mem);
    let realm = node::realm_of(mem, mem.get(around(mem, frame)?).document)?;
    let machine = Value::int(web(interpreter.store).frame_loads.number());
    Some([realm_value(realm), machine, value(frame)])
}

/// Has the window of the frame whose realm runs the size of the box that its container has now, or what the machine is to do before it asks
/// again: to go on with the boxes of the documents around it. Whether it is another than it was.
pub fn measures(s: &mut Step<'_, '_>) -> Result<bool, Next> {
    let up = |frame: &Ref<Frame>| above(s.mem, *frame);
    let own = current(s.interpreter, s.mem);
    if !is_alive(s.mem, own) {
        return Ok(false);
    }
    let mut is_other = false;
    let mut all: Vec<Ref<Frame>> = std::iter::successors(Some(own), up).collect();
    // The outermost first, since its size is what the boxes in it go by.
    while let Some(frame) = all.pop() {
        let Some(around) = around(s.mem, frame) else {
            continue;
        };
        let document = s.mem.get(around).document;
        let count = Changes::count(s.mem, document).wrapping_add(1).max(1);
        let window = window::of_realm(s.mem, s.mem.get(frame).realm);
        let extent = s.mem.get(window).extent;
        if s.mem.get(extent).measured == count {
            continue;
        }
        let realm = node::realm_of(s.mem, document).expect("a window has one");
        let home = s.interpreter.realm;
        s.interpreter.enter_realm(s.mem, realm);
        let element = s.mem.get(frame).element;
        let found = boxes::ready_as_is(s).map(|styled| {
            let size = |view: Option<View<'_>>| {
                let shows = view.as_ref().map_or(0, |view| {
                    scheme::within(&view.style(element), styled.schemes)
                });
                let framed = view.and_then(|view| {
                    let size = view.own(element).map(|own| content_size(&own))?;
                    let size = size.map(|side| side.round().pixels().max(0.0) as u32);
                    Some((size, view.style(element).zoom))
                });
                (framed, shows)
            };
            boxes::view(s.interpreter, s.mem, &styled, size)
        });
        s.interpreter.enter_realm(s.mem, home);
        let (size, shows) = found?;
        if s.mem.edit(extent).measure(size, shows, count) {
            let realm = s.mem.get(frame).realm;
            within(s.interpreter, s.mem, realm, window::is_resized);
            is_other |= frame == own;
        }
    }
    Ok(is_other)
}

/// HTML §7.3.1.1: the document of the frame whose realm runs is the "initial about:blank" that it began with.
pub fn is_initial(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    mem.get(current(interpreter, mem)).is_initial != 0
}

/// The documents of the frames in the one whose realm runs that this renderer has, each with how often something in it was scrolled, how
/// often something was drawn on a canvas, and how many images of its styles came.
pub fn documents(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<(Ref<Node>, [u32; 3])> {
    let shown = |frame: Ref<Frame>| {
        let Frame { realm, is_far, .. } = *mem.get(frame);
        let is_in = || {
            let root = mem.get(window::of_realm(mem, realm)).root;
            mem.get(root).frame == top(interpreter, mem)
        };
        let is_one = !realm.is_none() && is_far & FAR == 0 && is_alive(mem, frame) && is_in();
        is_one.then(|| {
            let window = mem.get(window::of_realm(mem, realm));
            let frames = mem.get(mem.get(window.tasks).frames);
            let drawn = mem.get(window.site).drawn;
            let counts = [frames.scrolled, drawn, image::pictures(mem, window)];
            (window.document, counts)
        })
    };
    all(interpreter, mem)
        .into_iter()
        .filter_map(shown)
        .collect()
}

/// The document that another renderer has in this window may have a use for the wheel, or has none.
pub fn holds(interpreter: &mut Interpreter<'_>, mem: &mut Mem, window: u32, is_held: bool) {
    let Some(frame) = others::find(interpreter, mem, window) else {
        return;
    };
    let of = mem.get(frame);
    let container = of.element.some().filter(|_| of.is_far & FAR != 0);
    let Some(container) = container.filter(|_| is_held == (of.is_far & FREE != 0)) else {
        return;
    };
    mem.edit(frame).is_far ^= FREE;
    // The window hears where it may turn by itself with the next picture.
    within_that_of(
        interpreter,
        mem,
        mem.get(container).owner(),
        |interpreter, mem| {
            let frames = rendering::of(interpreter, mem);
            mem.edit(frames).pictured += 1;
        },
    );
}

/// Whether the wheel is for what is around this container and for nothing in it, where another renderer has what it shows.
pub fn is_free(interpreter: &Interpreter<'_>, mem: &Mem, element: Ref<Node>) -> bool {
    let frame = of_element(interpreter, mem, element);
    frame.is_some_and(|frame| mem.get(frame).is_far & (FAR | FREE) == FAR | FREE)
}

/// The number of the window of a container whose document another renderer has.
pub fn far_at(interpreter: &Interpreter<'_>, mem: &Mem, element: Ref<Node>) -> Option<u32> {
    let frame = of_element(interpreter, mem, element)?;
    let of = mem.get(frame);
    (of.is_far & FAR != 0 && of.shown != 0).then_some(of.number)
}

/// The document that a container shows in its box of this size and zoom, with these bits of `scheme`, for a picture of it in a world of its own.
/// None for one of another renderer.
pub fn pictured(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    element: Ref<Node>,
    size: Framed,
    shows: u16,
) -> Option<Ref<Node>> {
    let frame = of_element(interpreter, mem, element)?;
    let Frame { realm, is_far, .. } = *mem.get(frame);
    if realm.is_none() || is_far & FAR != 0 {
        return None;
    }
    let window = window::of_realm(mem, realm);
    let extent = mem.get(window).extent;
    let count = mem.get(extent).measured;
    mem.edit(extent).measure(Some(size), shows, count);
    Some(mem.get(window).document)
}

/// §4.8.5 "iframe load event steps" for the frame in `A`, a task of the document around it.
pub fn loads(s: &mut Step<'_, '_>) -> Next {
    let frame = at(s.at(A));
    if s.stage() == 0 && is_alive(s.mem, frame) {
        let element = Value::object(s.mem.get(frame).element);
        let kind = Value::name(s.interpreter.store.name("load").0);
        return s.run(web(s.interpreter.store).fire, [element, kind], OWN, 1);
    }
    is_there(s.interpreter, s.mem, frame);
    Next::Return(Value::UNDEFINED)
}

/// §7.3.1.5 "document-tree child navigables" of a document: a frame in a shadow tree is none.
fn in_its_tree(interpreter: &Interpreter<'_>, mem: &Mem, document: Ref<Node>) -> Vec<Ref<Frame>> {
    let mut all = below(interpreter, mem, document);
    all.retain(|frame| shadow::root_of(mem, mem.get(*frame).element) == document);
    all
}

/// §7.2.2.3 and Web IDL's indexed properties of a window: the window of the frame at this place among those of its document.
pub fn by_index(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    index: u32,
) -> Option<Value> {
    sweep(interpreter, mem);
    let frame = in_its_tree(interpreter, mem, document)
        .get(index as usize)
        .copied()?;
    Some(global(interpreter, mem, frame))
}

/// §7.2.2.3 "document-tree child navigable target name property set": the window of the first frame of this name.
pub fn by_name(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    name: Name,
) -> Option<Value> {
    if mem.get(window::site(interpreter, mem)).frames.is_empty() {
        return None;
    }
    sweep(interpreter, mem);
    let name = interpreter.store.text(name).to_string();
    let mut found = in_its_tree(interpreter, mem, document).into_iter();
    let frame = found.find(|frame| target_name(interpreter, mem, *frame) == name)?;
    Some(global(interpreter, mem, frame))
}

pub fn count(interpreter: &mut Interpreter<'_>, mem: &mut Mem, document: Ref<Node>) -> u32 {
    sweep(interpreter, mem);
    in_its_tree(interpreter, mem, document).len() as u32
}

pub const WINDOW: &[Built] = &[
    does("length", |call| {
        let document = window::document(call.interpreter, call.mem);
        let count = count(call.interpreter, call.mem, document);
        Ok(Value::int(count as i32))
    }),
    does("closed", |call| {
        let own = current(call.interpreter, call.mem);
        Ok(Value::boolean(is_closed(call.mem, own)))
    }),
    does("frameElement", |call| {
        let own = current(call.interpreter, call.mem);
        let element = call.mem.get(own).element.some();
        let element = element.filter(|_| is_alive(call.mem, own));
        Ok(element.map_or(Value::NULL, Value::object))
    }),
];

/// HTML §4.8.5 The iframe element.
pub const CONTAINER: &[Built] = &[
    attribute(
        "srcdoc",
        |call| {
            let text = attribute_of(call.interpreter, call.mem, call.this_node(), "srcdoc");
            Ok(text.unwrap_or(Value::name(Name::EMPTY.0)))
        },
        |call| {
            let name = QName::plain(call.interpreter.store.name("srcdoc"));
            let (this, given) = (call.this_node(), call.given(0));
            change(call, this, name, Some(given));
            Ok(Value::UNDEFINED)
        },
    ),
    does("getSVGDocument", document),
];

/// What an iframe and a frame element have both.
pub const CONTENT: &[Built] = &[
    does("contentWindow", |call| {
        let r = call.this_node();
        let Some(frame) = of_element(call.interpreter, call.mem, r) else {
            return Ok(Value::NULL);
        };
        Ok(global(call.interpreter, call.mem, frame))
    }),
    does("contentDocument", document),
];

fn document(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let r = call.this_node();
    let frame = of_element(call.interpreter, call.mem, r);
    let Some(frame) = frame.filter(|frame| call.mem.get(*frame).is_far & FAR == 0) else {
        return Ok(Value::NULL);
    };
    let realm = realm(call.interpreter, call.mem, frame);
    let window = window::of_realm(call.mem, realm);
    let document = call.mem.get(window).document;
    debug_assert!(
        call.mem.get(document).is_a(Kind::Document),
        "a window shows one"
    );
    Ok(Value::object(document))
}
