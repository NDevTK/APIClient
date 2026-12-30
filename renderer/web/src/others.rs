//! HTML §7.3.1 "Navigables", as far as their documents or their containers are in other renderers of the page: who runs the page says of each that
//! it is there, and hears of those whose containers are here. A script sees them as `remote` has them.
//!
//! §9.3 "Cross-document messaging" with them: a message leaves as the bytes of `kept`.

use crate::frames::{self, Frame};
use crate::member::{thread, web};
use crate::service_workers::does::{Client, Worker};
use crate::service_workers::{self, scope};
use crate::talk::{self, Event};
use crate::visit::{self, Bounds, Happened};
use crate::{boxes, broadcast, channel, kept, target, tasks, window, worker};
use renderer_dom::Tree;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::realm::Intrinsic;
use renderer_js::text;
use std::hash::{DefaultHasher, Hash, Hasher};

/// The numbers from here on are given by who runs the page, those before by `enters`, and 0 is the window of the first document.
const OTHERS: u32 = 1 << 31;

/// Whether who runs the page gave the window this number.
pub fn is_given(window: u32) -> bool {
    window >= OTHERS
}

/// How a frame came to be there: whether a script made it, or the parser, and then whether a request for its document follows. Said of those whose
/// containers are here alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Entered {
    Script,
    Asks,
    Rests,
}

/// What became of a window, by the numbers of windows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Became {
    /// It is there, in the document that `around` shows, behind so many others.
    Enters {
        window: u32,
        around: u32,
        place: u32,
        name: String,
        entered: Entered,
    },
    Named {
        window: u32,
        name: String,
    },
    /// It is gone, with all that is in it.
    Leaves {
        window: u32,
    },
    /// It shows a document that no answer brought, whose number is that of another. Who runs the page alone is told so.
    Local {
        window: u32,
    },
    /// It shows a document of this origin.
    Shows {
        window: u32,
        origin: String,
    },
    /// It is that of a tab, which a document opened that this window shows: see `auxiliary`.
    Opens {
        window: u32,
        opener: Option<u32>,
        name: String,
        /// It is a popup, which is to stand so. Of a window that another renderer opened nothing is said of that.
        popup: Option<Bounds>,
    },
    /// Its opener is this one from now on, or none.
    Opener {
        window: u32,
        opener: Option<u32>,
    },
}

/// Where a message goes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum To {
    /// From a window to one of another renderer. `target`: the origin that alone is to have it, or `*`.
    Window { from: u32, to: u32, target: String },
    /// To the other end of the port of this number.
    Port(u32),
    /// From a window, or a service worker, to the service worker of this number.
    Worker { from: u32, worker: u32 },
    /// From a service worker to the document of this name: `Client.id`.
    Client(String),
    /// From a window to the channels of its storage partition with this name.
    Channel { from: u32, name: String },
}

/// A message to another renderer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Post {
    pub to: To,
    pub ports: Vec<PortGoes>,
    pub value: Vec<u8>,
    /// The number of the last message from outside that had come by then, or 0.
    pub came: u32,
}

/// A port that goes along with it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PortGoes {
    /// Its own number, or with `is_new` that of its other end, which stays and had none before.
    pub number: u32,
    pub is_new: bool,
    /// How many messages it had since it came to the page.
    pub heard: u32,
}

/// What else happens to a port with a number, which is the first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Does {
    Starts(u32),
    Closes(u32),
    /// It had so many messages since it came.
    Heard(u32, u32),
}

record! {
    /// What the page has to say to other renderers.
    pub struct Posting = 158 {
        gap: u16,
        /// How many of the page's ports were given numbers.
        pub numbered: u32,
        /// The MessagePorts whose other end is in none of its documents: see `channel`.
        pub ports: List<Value>,
        /// What waits to be said, each a `Row`, and how many bytes of messages were said that were not taken yet.
        waits: List<Value>,
        said: u32,
        /// The number of the last message from outside.
        came: u32,
        /// Of each message that the page posted to another renderer, what tells it and all before it from others: see `posted_first`.
        pub posted: List<Value>,
        /// What stands between its windows and those of others: see `talk`.
        pub talks: List<Value>,
    }
}

/// The windows around that of the renderer's first document, the innermost first, by their numbers.
pub fn begin(interpreter: &Interpreter<'_>, mem: &mut Mem, around: &[u32]) {
    let mut all = Vec::new();
    let mut frame = Ref::NONE;
    for number in around.iter().rev() {
        frame = frames::other(mem, frame, *number);
        all.push(frames::value(frame));
    }
    let own = frames::current(interpreter, mem);
    mem.edit(own).outer = frame;
    all.push(frames::value(own));
    let site = window::site(interpreter, mem);
    let all = List::default().extend(mem, all);
    mem.edit(site).others = all;
}

pub fn all(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<Ref<Frame>> {
    let others = *mem.get(window::site(interpreter, mem)).others;
    others.iter(mem).map(frames::at).collect()
}

/// How many windows of the page that the one that runs is in are known here whose containers are not, but for the outermost, which has none.
pub fn count(interpreter: &Interpreter<'_>, mem: &Mem) -> u32 {
    let own = frames::outermost(interpreter, mem);
    let its = |of: &Ref<Frame>| *of != own && frames::outermost_of(mem, *of) == own;
    all(interpreter, mem).iter().filter(|of| its(of)).count() as u32
}

/// The window of this number, if it is there.
pub fn find(interpreter: &Interpreter<'_>, mem: &Mem, number: u32) -> Option<Ref<Frame>> {
    let mut all = all(interpreter, mem);
    // One of its own numbers may be of a window that it opened.
    if (1..OTHERS).contains(&number) {
        all.extend(frames::all(interpreter, mem));
    }
    let mut found = all
        .into_iter()
        .filter(|frame| mem.get(*frame).number == number);
    found.find(|frame| frames::is_known(mem, *frame))
}

/// Those in the document that this one shows, in their order: it is one that another renderer shows.
///
/// Residual. Not covered: that one in a shadow tree is no "document-tree child navigable". The next diff builds: a word of it in
/// `Became::Enters`. Absence shows as: `length` of another origin's window counts a frame that a component of its page made.
pub fn below(interpreter: &Interpreter<'_>, mem: &Mem, frame: Ref<Frame>) -> Vec<Ref<Frame>> {
    let mut all = all(interpreter, mem);
    all.retain(|of| mem.get(*of).outer == frame);
    all
}

/// Another renderer says this of one of its windows.
pub fn changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, what: &Became) {
    let site = window::site(interpreter, mem);
    match what {
        Became::Enters {
            window,
            around,
            place,
            name,
            entered: _,
        } => {
            // What it is in may be gone by now.
            let Some(around) = find(interpreter, mem, *around) else {
                return;
            };
            let next = below(interpreter, mem, around)
                .get(*place as usize)
                .copied();
            let frame = frames::other(mem, around, *window);
            mem.edit(frame).name = Value::name(interpreter.store.name(name).0);
            let mut all = all(interpreter, mem);
            let at = next.and_then(|next| all.iter().position(|of| *of == next));
            all.insert(at.unwrap_or(all.len()), frame);
            let all = List::default().extend(mem, all.into_iter().map(frames::value));
            mem.edit(site).others = all;
        }
        Became::Opens {
            window,
            opener,
            name,
            popup: _,
        } => {
            let opener = opener.and_then(|of| find(interpreter, mem, of));
            let frame = frames::other(mem, Ref::NONE, *window);
            mem.edit(frame).name = Value::name(interpreter.store.name(name).0);
            frames::has_opener(mem, frame, opener.unwrap_or(Ref::NONE));
            let all = std::mem::take(&mut mem.edit(site).others);
            mem.edit(site).others = all.push(mem, frames::value(frame));
        }
        Became::Opener { window, opener } => {
            let opener = opener.and_then(|of| find(interpreter, mem, of));
            if let Some(frame) = find(interpreter, mem, *window) {
                frames::has_opener(mem, frame, opener.unwrap_or(Ref::NONE));
            }
        }
        Became::Named { window, name } => {
            if let Some(frame) = find(interpreter, mem, *window) {
                mem.edit(frame).name = Value::name(interpreter.store.name(name).0);
            }
        }
        Became::Shows { window, origin } => {
            if let Some(frame) = find(interpreter, mem, *window) {
                mem.edit(frame).origin = Value::name(interpreter.store.name(origin).0);
                frames::is_shown_elsewhere(interpreter, mem, frame);
            }
        }
        Became::Local { .. } => {}
        Became::Leaves { window } => {
            if let Some(frame) = find(interpreter, mem, *window) {
                is_left(interpreter, mem, frame);
            }
        }
    }
}

/// The navigable is gone, and with it those that were in it.
pub fn is_left(interpreter: &Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    if !frames::leaves(mem, frame) {
        return;
    }
    let mut all = all(interpreter, mem);
    all.retain(|of| frames::is_known(mem, *of));
    let all = List::default().extend(mem, all.into_iter().map(frames::value));
    let site = window::site(interpreter, mem);
    mem.edit(site).others = all;
}

/// The next number for a window that this renderer has the container of, or opens.
fn next(interpreter: &Interpreter<'_>, mem: &mut Mem) -> u32 {
    let site = window::site(interpreter, mem);
    let of = mem.edit(site);
    of.windows += 1;
    debug_assert!(of.windows < OTHERS, "there is no room for so many windows");
    of.windows
}

/// Whether this is the number of a window that is there or was, as far as the page gives the numbers itself.
pub fn had(interpreter: &Interpreter<'_>, mem: &Mem, number: u32) -> bool {
    number >= OTHERS || number <= mem.get(window::site(interpreter, mem)).windows
}

/// The window of a new tab, of this opener and this name. Nothing is in it yet.
pub fn opens(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    (opener, name): (Ref<Frame>, Value),
) -> Ref<Frame> {
    let number = next(interpreter, mem);
    let frame = frames::other(mem, Ref::NONE, number);
    mem.edit(frame).name = name;
    frames::has_opener(mem, frame, opener);
    let site = window::site(interpreter, mem);
    let all = std::mem::take(&mut mem.edit(site).others);
    mem.edit(site).others = all.push(mem, frames::value(frame));
    frame
}

/// The window of a page of another site that has a hold on this one: who opened the page, and who a message from outside is of. A path has one, which
/// stands in none of the lists, and what is posted there nobody hears.
pub fn attackers(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Frame> {
    let site = window::site(interpreter, mem);
    if let Some(frame) = mem.get(site).attackers.some() {
        return frame;
    }
    let number = next(interpreter, mem);
    let frame = frames::other(mem, Ref::NONE, number);
    mem.edit(site).attackers = frame;
    frame
}

/// Whether such a page posted to this one on the path.
pub fn has_posted(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    !mem.get(window::site(interpreter, mem)).attackers.is_none()
}

/// A frame came into the document whose realm runs.
pub fn enters(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    frame: Ref<Frame>,
    entered: Entered,
) {
    let window = next(interpreter, mem);
    mem.edit(frame).number = window;
    if !thread(interpreter).notes {
        return;
    }
    let element = mem.get(frame).element;
    let beside = frames::below(interpreter, mem, mem.get(element).owner());
    let place = beside.iter().filter(|of| **of != frame).count() as u32;
    let around = frames::current(interpreter, mem);
    let around = mem.get(around).number;
    let name = frames::target_name(interpreter, mem, frame);
    let became = Became::Enters {
        window,
        around,
        place,
        name,
        entered,
    };
    visit::happened(interpreter, mem, || Happened::Windows(became));
}

/// The frame shows a document at an `about:` address from now on, with this markup, of which who runs the page was not asked.
pub fn stands(
    interpreter: &mut Interpreter<'_>,
    mem: &Mem,
    frame: Ref<Frame>,
    (address, markup): (Value, Value),
) {
    let store = interpreter.store;
    let address = text::whole(store, mem, address).to_string();
    let replaces = frames::replaces(mem, frame).filter(|_| address.starts_with("about:"));
    let Some(replaces) = replaces.filter(|_| thread(interpreter).notes) else {
        return;
    };
    let stands = Happened::FrameStands {
        window: mem.get(frame).number,
        markup: text::whole(store, mem, markup).to_string().into_bytes(),
        address,
        replaces,
    };
    visit::happened(interpreter, mem, || stands);
}

pub fn leaves(interpreter: &mut Interpreter<'_>, mem: &Mem, frame: Ref<Frame>) {
    let window = mem.get(frame).number;
    visit::happened(interpreter, mem, || {
        Happened::Windows(Became::Leaves { window })
    });
}

/// The document that this frame shows now was brought by no answer: the one before it is gone, which the zone hears of no answer.
pub fn is_local(interpreter: &mut Interpreter<'_>, mem: &Mem, frame: Ref<Frame>) {
    let window = mem.get(frame).number;
    visit::happened(interpreter, mem, || {
        Happened::Windows(Became::Local { window })
    });
}

/// The window of the realm that runs has another name.
pub fn is_named(interpreter: &mut Interpreter<'_>, mem: &Mem, name: Value) {
    let store = interpreter.store;
    let window = mem.get(frames::current(interpreter, mem)).number;
    let named = || Became::Named {
        window,
        name: text::whole(store, mem, name).to_string(),
    };
    visit::happened(interpreter, mem, || Happened::Windows(named()));
}

/// How much of messages may be with who runs the page, beside a first one of any length. Who runs it counts too, and ends a page that says more.
///
/// Residual. Not covered: a room for each receiver. The next diff builds: what waits by who is to have it. Absence shows as: a page that posts
/// more than 16 MB to a port that is not started, and whose messages to every other window wait until it is.
const ROOM: u32 = 1 << 20;

/// What a message counts for, by its bytes and its ports: apiclient_messages has the same.
fn weight(post: &Post) -> u32 {
    let name = match &post.to {
        To::Channel { name, .. } => name.len(),
        _ => 0,
    };
    (name + post.value.len() + post.ports.len() * 512 + 256) as u32
}

/// How many ports a message to another renderer takes along.
const PORTS: u32 = 1000;

/// A script posts a message: `kept` is what `kept::write` laid out, `to` the number of the port that says it, or the `Row` of a message to a
/// window (`channel::send`), and `ports` has three `Row`s: what is said of the ports that go along, and the numbers of those that start and that
/// close once it is said.
///
/// Residual. Not covered: of a path that is not the visit, a message with a port, one by a port and one to a channel, which go nowhere. The next diff builds:
/// a line for each end of a port. Absence shows as: a page that hands its frame a port behind a click, with nothing of what comes back by it.
pub fn posts(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    to: Value,
    kept: Ref<Row>,
    ports: Ref<Row>,
) {
    is_posted(interpreter, mem, to, kept);
    let [said, starts, closes] = cells(mem, ports);
    let notes = thread(interpreter).notes;
    if to.as_number().is_none()
        && let [kind, other, own, target] = channel::goes_to(mem, Row::at(to))
        && kind == Value::int(channel::Kind::Far as i32)
    {
        let windows = [own, other].map(number);
        let target = text::whole(interpreter.store, mem, target).to_string();
        let is_told = !notes && mem.get(Row::at(said)).cells.is_empty();
        talk::says(interpreter, mem, (windows, target), kept, is_told);
    }
    if !notes {
        return;
    }
    if mem.get(Row::at(said)).cells.len() / 3 > PORTS {
        return boxes::missed(interpreter, "a message with more than 1000 ports");
    }
    let to = match to.as_number() {
        Some(_) => [Value::HOLE, to, Value::HOLE, Value::HOLE],
        None => channel::goes_to(mem, Row::at(to)),
    };
    let came = Value::number(mem.get(posting(interpreter, mem)).came.into());
    waits(
        interpreter,
        mem,
        to.into_iter().chain([Row::value(kept), said, came]),
    );
    let numbers = |mem: &Mem, of: Value| {
        let of = *mem.get(Row::at(of)).cells;
        Vec::from_iter(of.iter(mem).map(number))
    };
    for of in numbers(mem, starts) {
        port_does(interpreter, mem, Does::Starts(of));
    }
    for of in numbers(mem, closes) {
        port_does(interpreter, mem, Does::Closes(of));
    }
}

/// Notes that the page posts this, whoever hears of it.
fn is_posted(interpreter: &Interpreter<'_>, mem: &mut Mem, to: Value, kept: Ref<Row>) {
    let posting = posting(interpreter, mem);
    let all = &mem.get(posting).posted;
    let mut digest = DefaultHasher::new();
    all.len()
        .checked_sub(1)
        .map(|last| all.get(mem, last).map(number))
        .hash(&mut digest);
    let to = match to.as_number() {
        Some(_) => vec![to],
        None => channel::goes_to(mem, Row::at(to)).to_vec(),
    };
    for of in to {
        match of.as_number() {
            Some(number) => number.to_bits().hash(&mut digest),
            None if text::is_text(of) => text::whole(interpreter.store, mem, of)
                .to_string()
                .hash(&mut digest),
            None => (),
        }
    }
    kept::bytes(interpreter, mem, kept).hash(&mut digest);
    let digest = Value::number(f64::from(digest.finish() as u32));
    let all = std::mem::take(&mut mem.edit(posting).posted).push(mem, digest);
    mem.edit(posting).posted = all;
}

/// What tells the first so many messages that the page posted to other renderers from any others, by where they went and what they said. `None` if it did not
/// post so many yet.
pub fn posted_first(interpreter: &Interpreter<'_>, mem: &Mem, count: u32) -> Option<u32> {
    let all = &mem.get(posting(interpreter, mem)).posted;
    match count.checked_sub(1) {
        None => Some(0),
        Some(last) => all.get(mem, last).map(number),
    }
}

/// Whether the page has a window whose document is in another renderer, or a port whose other end is there.
pub fn has_others(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let is_far = |of: &Ref<Frame>| frames::is_far(mem, *of);
    mem.get(posting(interpreter, mem)).numbered > 0
        || all(interpreter, mem).iter().any(is_far)
        || frames::all(interpreter, mem).iter().any(is_far)
}

/// Whether a script of the page hears of what another renderer does: it has a port whose other end is there, a channel, or a listener for a message or for an item of
/// the storage.
pub fn listens(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> bool {
    if mem.get(posting(interpreter, mem)).numbered > 0 {
        return true;
    }
    let own = frames::current(interpreter, mem);
    let kinds = ["message", "storage"].map(|of| interpreter.store.name(of));
    frames::shown_here(interpreter, mem, own)
        .into_iter()
        .any(|frame| {
            let realm = frames::realm_here(mem, frame).expect("its document is here");
            frames::within(interpreter, mem, realm, |interpreter, mem| {
                let global = interpreter.intrinsic(mem, Intrinsic::Global);
                let mut kinds = kinds.into_iter();
                kinds.any(|kind| target::has(interpreter, mem, global, kind))
                    || broadcast::is_there(interpreter, mem)
                    || service_workers::listens(interpreter, mem)
            })
        })
}

/// Something of a port is said, behind the messages that wait.
pub fn port_does(interpreter: &mut Interpreter<'_>, mem: &mut Mem, does: Does) {
    if !thread(interpreter).notes {
        return;
    }
    let (kind, of, count) = match does {
        Does::Starts(of) => (0, of, 0),
        Does::Closes(of) => (1, of, 0),
        Does::Heard(of, count) => (2, of, count),
    };
    let parts = [
        Value::int(kind),
        Value::number(of.into()),
        Value::number(count.into()),
    ];
    waits(interpreter, mem, parts);
}

/// The number of the window whose document runs, or made the worker that runs.
pub fn own_number(interpreter: &Interpreter<'_>, mem: &Mem) -> u32 {
    let mut realm = interpreter.realm;
    while let Some(r) = worker::of_realm(mem, realm) {
        realm = worker::owner(mem, r);
    }
    let own = window::of_realm(mem, realm);
    mem.get(mem.get(own).frame).number
}

pub fn posting(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Posting> {
    mem.get(window::site(interpreter, mem)).posting
}

fn waits(interpreter: &mut Interpreter<'_>, mem: &mut Mem, parts: impl IntoIterator<Item = Value>) {
    let parts = List::default().extend(mem, parts);
    let parts = Row::value(Row::of(mem, parts));
    let posting = posting(interpreter, mem);
    let waits = std::mem::take(&mut mem.edit(posting).waits).push(mem, parts);
    mem.edit(posting).waits = waits;
    goes_on(interpreter, mem);
}

fn cells<const N: usize>(mem: &Mem, row: Ref<Row>) -> [Value; N] {
    let cells = *mem.get(row).cells;
    std::array::from_fn(|i| cells.get(mem, i as u32).expect("each part"))
}

fn number(v: Value) -> u32 {
    v.as_number().expect("a number that is held") as u32
}

/// So much of them went on.
pub fn taken(interpreter: &mut Interpreter<'_>, mem: &mut Mem, weight: u32) {
    let of = posting(interpreter, mem);
    let of = mem.edit(of);
    of.said = of.said.saturating_sub(weight);
    goes_on(interpreter, mem);
}

/// Says those that there is room for.
fn goes_on(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let posting = posting(interpreter, mem);
    let all = *mem.get(posting).waits;
    let mut said = 0;
    while mem.get(posting).said < ROOM
        && let Some(post) = all.get(mem, said)
    {
        said += 1;
        if mem.get(Row::at(post)).cells.len() == 3 {
            let [kind, of, count] = cells(mem, Row::at(post));
            let (of, count) = (number(of), number(count));
            let does = match number(kind) {
                0 => Does::Starts(of),
                1 => Does::Closes(of),
                _ => Does::Heard(of, count),
            };
            visit::happened(interpreter, mem, || Happened::Port(does));
            continue;
        }
        let [kind, to, from, target, kept, ports, came] = cells(mem, Row::at(post));
        let text = |of| text::whole(interpreter.store, mem, of).to_string();
        let is = |of: channel::Kind| kind == Value::int(of as i32);
        let to = match kind {
            Value::HOLE => To::Port(number(to)),
            _ if is(channel::Kind::Served) => To::Worker {
                from: number(from),
                worker: number(to),
            },
            _ if is(channel::Kind::Client) => To::Client(text(to)),
            _ if is(channel::Kind::Channel) => To::Channel {
                from: number(from),
                name: text(to),
            },
            _ => To::Window {
                from: number(from),
                to: number(to),
                target: text(target),
            },
        };
        let ports = Vec::from_iter(mem.get(Row::at(ports)).cells.iter(mem));
        let ports = ports.as_chunks::<3>().0.iter();
        let ports = ports.map(|[of, is_new, heard]| PortGoes {
            number: number(*of),
            is_new: *is_new == Value::TRUE,
            heard: number(*heard),
        });
        let post = Post {
            to,
            ports: ports.collect(),
            value: kept::bytes(interpreter, mem, Row::at(kept)),
            came: number(came),
        };
        mem.edit(posting).said += weight(&post);
        visit::happened(interpreter, mem, || Happened::Posts(post));
    }
    if said > 0 {
        let rest = Vec::from_iter(all.iter(mem).skip(said as usize));
        let rest = List::default().extend(mem, rest);
        mem.edit(posting).waits = rest;
    }
}

/// Where a message came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum From<'a> {
    /// From the first of these windows to the second, from a document of this origin.
    Window([u32; 2], &'a str),
    /// To the port of this number.
    Port(u32),
    /// To the service worker that the page is there for, as its event of this number.
    Client(u32, &'a Client),
    Fellow(u32, &'a Worker),
    /// To the ServiceWorkerContainer of the document in this window.
    Worker(u32, &'a Worker),
    /// To the channels of this name in the storage partition of the document in this window.
    Channel(u32, &'a str),
}

/// The message of this number, and at this place of its line (`talk::Event`), comes, with ports that have these: §9.3.3 step 8, the task, or §9.4.4 step 7.
pub fn posted(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (from, [number, place]): (From<'_>, [u32; 2]),
    (value, ports): (&[u8], &[u32]),
) {
    let of = posting(interpreter, mem);
    mem.edit(of).came = number;
    let ([from, to], origin) = match from {
        From::Port(number) => return channel::hears(interpreter, mem, number, (value, ports)),
        From::Window(windows, origin) => (windows, origin),
        From::Client(number, from) => {
            let source = scope::Source::Client(from);
            return scope::has_message(interpreter, mem, (number, source), (value, ports));
        }
        From::Fellow(number, from) => {
            let source = scope::Source::Worker(from);
            return scope::has_message(interpreter, mem, (number, source), (value, ports));
        }
        From::Worker(to, _) | From::Channel(to, _) => {
            let to = find(interpreter, mem, to);
            let Some(realm) = to.and_then(|to| frames::realm_here(mem, to)) else {
                return;
            };
            return frames::within(interpreter, mem, realm, |interpreter, mem| match from {
                From::Worker(_, by) => {
                    service_workers::has_message(interpreter, mem, by, (value, ports));
                }
                From::Channel(_, name) => broadcast::has_message(interpreter, mem, name, value),
                _ => unreachable!("just seen"),
            });
        }
    };
    let is = Event {
        place,
        digest: None,
    };
    talk::hears(interpreter, mem, [to, from], is);
    let Some(to) = find(interpreter, mem, to) else {
        return;
    };
    let from = find(interpreter, mem, from);
    let source = from.map_or(Value::NULL, |from| frames::global(interpreter, mem, from));
    let origin = Value::name(interpreter.store.name(origin).0);
    // Its window is made if nobody asked for it. The document that hears went to another renderer meanwhile where there is none.
    frames::global(interpreter, mem, to);
    let Some(realm) = frames::realm_here(mem, to) else {
        return;
    };
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        // One that says no value is an event of its own.
        let (data, ports) = channel::read(interpreter, mem, value, ports);
        let global = Value::object(interpreter.intrinsic(mem, Intrinsic::Global));
        let deliver = web(interpreter.store).deliver;
        let given = [global, data, ports, source, origin];
        tasks::queue(interpreter, mem, deliver, given);
    });
}
