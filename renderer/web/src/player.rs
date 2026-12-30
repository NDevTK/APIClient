//! HTML §4.8.11 Media elements: what a video or a sound element asks for, how far it is loaded, and where it plays, by the clock of its
//! path. Nothing is decoded and nothing is heard: what a file says of itself is read outside of the renderer, whose answer is the size
//! and the length.
//!
//! Chrome 159 has the whole of a small file at once, so an element goes from no data to all of it in one step here. Of a MediaSource it has what the
//! page appended, and stands still at the end of that ([`goes_on`]).
//!
//! Residual. Not covered: the sound of a file whose pictures nobody decodes, which Chrome plays alone; here such a file fails. The next diff builds:
//! the codec of each track in what a file says of itself. Absence shows as: `error` where Chrome has a video of no size that plays.
//!
//! Residual. Not covered: `srcObject`, text tracks, the pictures of a video, and a file at a `blob:` address, which is one
//! that fails; and a server that gives no ranges, whose file Chrome cannot seek in. The next diff builds: the text tracks. Absence shows
//! as: a player that asks for `textTracks` ends there.

use std::sync::Arc;

use crate::address::{self, Resolved};
use crate::exception;
use crate::frames;
use crate::given::Given;
use crate::image;
use crate::media_source;
use crate::media_types::can_play;
use crate::member::{Built, FACTORY, attribute, does, thread, web};
use crate::platform;
use crate::rendering;
use crate::request::{self, How, Request, Use};
use crate::script::{attribute_of, trimmed};
use crate::tasks;
use crate::tree::is_connected;
use crate::visit::{self, Happened};
use crate::window;
use media::Facts;
use media::track::Codec;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::{QName, Tree, attributes};
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Machine, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::property;
use renderer_js::store::{Name, Store};
use renderer_js::text;

record! {
    /// What a media element keeps of itself.
    pub struct Player = 128 {
        /// §4.8.11.4 "networkState".
        network: u16,
        /// §4.8.11.7 "readyState".
        ready: u32,
        /// Of `flag`.
        flags: u32,
        /// The number of its last load: a task of one before that does nothing.
        turn: u32,
        /// The number of the last time that its clock was set, for the same.
        beat: u32,
        /// The number of the film that its pictures are, which is that of the request in `content`, or 0: see `films`.
        film: u32,
        /// The request for its file.
        content: Ref<Request>,
        /// The source element whose turn it is, or none where `src` says the address.
        source: Ref<Node>,
        /// The MediaSource that its address stands for, and how far that reaches from the position: without an end for a file.
        stream: Ref<Object>,
        limit: f64,
        /// "currentSrc", a text.
        address: Value,
        /// A MediaError, or null.
        error: Value,
        duration: f64,
        /// Where it was at the time `since`, in seconds and in milliseconds.
        position: f64,
        since: f64,
        /// "Default playback start position".
        start: f64,
        rate: f64,
        default_rate: f64,
        volume: f64,
        /// "List of pending play promises".
        promises: List<Value>,
        /// The ranges that were played, a number for the start and one for the end of each.
        played: List<Value>,
        /// What was told of its clock last: where that has the film at the time 0, how fast it goes, and where it stops.
        first: f64,
        pace: f64,
        stops: f64,
        /// How loud it was said to be, and 2 more where it is higher as it is faster.
        told: f64,
        /// The time in microseconds whose picture a canvas waits for, or less than 0.
        asked: f64,
    }
}

mod flag {
    /// The attribute `paused` is false.
    pub const PLAYS: u32 = 1;
    pub const SEEKS: u32 = 2;
    pub const MUTED: u32 = 4;
    /// "Can autoplay flag".
    pub const AUTOPLAYS: u32 = 8;
    /// "Delaying-the-load-event flag".
    pub const DELAYS: u32 = 16;
    /// `preload` says none, and nothing asked for the file yet.
    pub const WAITS: u32 = 32;
    /// The events of its first data were fired.
    pub const LOADED: u32 = 64;
    /// It was in a document since it began to play.
    pub const SHOWN: u32 = 128;
    /// `preservesPitch` is false.
    pub const SHIFTS: u32 = 256;
    /// "Show poster flag".
    pub const POSTER: u32 = 512;
    /// It played or had another place since it loaded.
    pub const MOVED: u32 = 2048;
    /// Its film broke, by which it stands still until it loads again.
    pub const BROKEN: u32 = 1024;
}

/// The `code` of a MediaError for a file that ends in something else than pictures or sound.
const DECODE: i32 = 3;
/// The `code` of a MediaError for a file that is none, or whose codecs nobody has.
const NOT_SUPPORTED: i32 = 4;

const EMPTY: u16 = 0;
const IDLE: u16 = 1;
const LOADING: u16 = 2;
const NO_SOURCE: u16 = 3;

const NOTHING: u32 = 0;
const METADATA: u32 = 1;
const CURRENT: u32 = 2;
const ENOUGH: u32 = 4;

/// How many milliseconds after it begins to go on, or has another place, one with a sound does so, by which time its first sample can be heard. Chrome 159 waits for the device
/// too: `currentTime` stands for 75 to 100 of them there, at the beginning of each turn of a `loop` as well.
const LEAD: f64 = 80.0;

/// Milliseconds between two events `timeupdate`.
const BEAT: f64 = 250.0;

const BY_LOAD: &str =
    "The play() request was interrupted by a new load request. https://goo.gl/LdLk22";
const BY_PAUSE: &str =
    "The play() request was interrupted by a call to pause(). https://goo.gl/LdLk22";
const BY_REMOVAL: &str = "The play() request was interrupted because the media was removed from the document. https://goo.gl/LdLk22";
const NOT_ALLOWED: &str =
    "play() failed because the user didn't interact with the document first. https://goo.gl/xX8pDD";

impl Player {
    fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    fn set(&mut self, flag: u32, on: bool) {
        self.flags = self.flags & !flag | if on { flag } else { 0 };
    }

    /// §4.8.11.8 "potentially playing".
    fn moves(&self) -> bool {
        let is_held = self.has(flag::SEEKS) || self.has(flag::BROKEN);
        self.has(flag::PLAYS) && self.ready > CURRENT && !is_held
    }

    /// "Official playback position", at this time.
    fn position(&self, now: f64) -> f64 {
        let gone = match self.moves() {
            true => (now - self.since).max(0.0) / 1000.0 * self.rate,
            false => 0.0,
        };
        (self.position + gone).min(self.end())
    }

    /// Where it comes to a stand by itself.
    fn end(&self) -> f64 {
        self.duration.min(self.limit)
    }

    /// "Ended playback", but for `loop`.
    fn is_at_end(&self, now: f64) -> bool {
        self.ready >= METADATA && self.position(now) >= self.duration
    }
}

/// What a video does with its film, for who shows the page.
#[derive(Clone, PartialEq, Debug)]
pub enum Does {
    /// It is new, and its file is what this request was answered with.
    File(u32),
    /// It is new, and its pictures are in what follows.
    Opens,
    /// This is all of its file.
    Whole(Arc<[u8]>),
    /// By what the samples of the pieces that name this are decoded: of the pictures, or of the sound, which have pieces of their own.
    Head {
        head: u32,
        codec: Codec,
    },
    /// Samples of either that a page appended, with their bytes.
    Piece {
        is_sound: bool,
        piece: u32,
        head: u32,
        shots: Vec<Shot>,
        bytes: Vec<u8>,
    },
    /// Which of either it has from now on, in the order in which they are decoded: of a piece, from one up to another.
    Line {
        is_sound: bool,
        stretches: Vec<[u32; 3]>,
    },
    /// At this time, in milliseconds since the page began, it is at this place, and goes on so fast up to another. Places are in seconds.
    Goes {
        /// From 0 to 1, and whether it is as much higher as it is faster.
        loud: f64,
        is_shifted: bool,
        since: f64,
        at: f64,
        rate: f64,
        end: f64,
    },
    Ends,
}

/// A picture of a film, or some of its sound: when it is shown and for how long, in microseconds, how many bytes it has and whether it needs no other.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shot {
    pub shown: i64,
    pub duration: i64,
    pub length: u32,
    pub is_sync: bool,
}

/// A picture of which a decoder makes none, and whether its bytes are not all there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Break {
    pub shot: Shot,
    pub is_cut: bool,
}

/// What a task of a player does, the number in its second operand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
enum Then {
    /// "Resource selection algorithm", from where it awaits a stable state.
    Selects = 0,
    /// Fires the event whose name is in the fourth operand.
    Fires,
    /// Fires `playing`, and settles the promises in the row that the fourth names; or refuses them, by the error that is the row's first.
    Settles,
    /// The first data is there.
    Begins,
    /// A seek ends.
    Seeks,
    /// The clock says so.
    Beats,
}
const DOES: [Then; 6] = [
    Then::Selects,
    Then::Fires,
    Then::Settles,
    Then::Begins,
    Then::Seeks,
    Then::Beats,
];

/// Whether the element plays media.
pub fn is_one(mem: &Mem, r: Ref<Node>) -> bool {
    let name = mem.get(r).name();
    name == QName::html(Name::VIDEO) || name == QName::html(Name::AUDIO)
}

pub fn is_video(mem: &Mem, r: Ref<Node>) -> bool {
    mem.get(r).name() == QName::html(Name::VIDEO)
}

fn kept(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Option<Ref<Player>> {
    let key = thread(interpreter).player;
    let kept = interpreter.own_name(mem, r, key)?;
    kept.value.as_handle::<{ tag::STATE }, _>()
}

fn player(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Ref<Player> {
    if let Some(kept) = kept(interpreter, mem, r) {
        return kept;
    }
    let (new, of) = mem.make::<Player>(0);
    of.flags = flag::AUTOPLAYS | flag::POSTER;
    (of.address, of.error) = (Value::name(Name::EMPTY.0), Value::NULL);
    (of.duration, of.limit) = (f64::NAN, f64::INFINITY);
    (of.rate, of.default_rate, of.volume, of.asked) = (1.0, 1.0, 1.0, -1.0);
    let key = thread(interpreter).player;
    platform::keep(
        interpreter,
        mem,
        r,
        key,
        Value::handle::<{ tag::STATE }, _>(new),
    );
    new
}

fn has(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>, name: &str) -> bool {
    attribute_of(interpreter, mem, r, name).is_some()
}

/// Whether the document of the element is the one whose realm runs: one that nobody shows loads nothing.
fn is_shown(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> bool {
    mem.get(r).owner() == window::document(interpreter, mem)
}

/// "Queue a media element task" for the last load of the element.
fn queue(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    does: Then,
    with: Value,
    delay: f64,
) {
    let of = player(interpreter, mem, r);
    let turn = mem.get(of).turn;
    let given = [
        Value::object(r),
        Value::int(does as i32),
        Value::number(turn.into()),
        with,
    ];
    let machine = web(interpreter.store).player;
    tasks::queue_later(interpreter, mem, machine, given, delay);
}

fn fire(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, kind: &str) {
    let kind = Value::name(interpreter.store.name(kind).0);
    queue(interpreter, mem, r, Then::Fires, kind, 0.0);
}

/// "Take pending play promises", to settle them in a task: refused with an error of the name and the text, if there is one, and else behind
/// the event `playing`.
fn settle(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    why: Option<(&str, &str)>,
) {
    let of = player(interpreter, mem, r);
    let promises = std::mem::take(&mut mem.edit(of).promises);
    if promises.is_empty() && why.is_some() {
        return;
    }
    let error = why.map(|(name, text)| exception::object(interpreter, mem, name, text));
    let first = error.map_or(Value::HOLE, Value::object);
    let all: Vec<Value> = std::iter::once(first).chain(promises.iter(mem)).collect();
    let all = List::default().extend(mem, all);
    let all = Row::value(Row::of(mem, all));
    queue(interpreter, mem, r, Then::Settles, all, 0.0);
}

/// Whether the document's load event waits for the element.
fn delays(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, on: bool) {
    let of = player(interpreter, mem, r);
    if mem.get(of).has(flag::DELAYS) != on {
        mem.edit(of).set(flag::DELAYS, on);
        let all = tasks::of(interpreter, mem);
        let all = mem.edit(all);
        all.images = if on {
            all.images + 1
        } else {
            all.images.saturating_sub(1)
        };
    }
}

/// The parser or a clone made the element with its attributes: it is muted where they say so, and loads what they name.
pub fn made(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    if has(interpreter, mem, r, "muted") {
        let of = player(interpreter, mem, r);
        mem.edit(of).set(flag::MUTED, true);
    }
    if has(interpreter, mem, r, "src") && is_shown(interpreter, mem, r) {
        load(interpreter, mem, r);
    }
}

/// An attribute of the element was set, or taken away.
pub fn changed(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    name: QName,
    is_set: bool,
) {
    if !is_one(mem, r) || !is_shown(interpreter, mem, r) {
        return;
    }
    let is = |of| name == QName::plain(interpreter.store.name(of));
    if is("src") && is_set {
        load(interpreter, mem, r);
    } else if is("preload") {
        let waits = kept(interpreter, mem, r).is_some_and(|of| mem.get(of).has(flag::WAITS));
        if waits && !holds_back(interpreter, mem, r) {
            sends(interpreter, mem, r);
        }
    } else if is("autoplay") && is_set {
        autoplays(interpreter, mem, r);
    }
}

/// §4.8.2: a source element went into its parent.
pub fn inserted(interpreter: &mut Interpreter<'_>, mem: &mut Mem, parent: Ref<Node>, r: Ref<Node>) {
    let is_source = mem.get(r).name() == QName::html(Name::SOURCE);
    if !is_source || parent.is_none() || !is_one(mem, parent) || !is_shown(interpreter, mem, r) {
        return;
    }
    let of = player(interpreter, mem, parent);
    let of = mem.get(of);
    let is_next = of.network == NO_SOURCE && !of.source.is_none() && of.error == Value::NULL;
    if of.network == EMPTY && !has(interpreter, mem, parent, "src") {
        select(interpreter, mem, parent);
    } else if is_next && mem.get(r).parent() == parent {
        delays(interpreter, mem, parent, true);
        tries(interpreter, mem, parent, r);
    }
}

/// §4.8.11.5 "media element load algorithm".
fn load(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let of = player(interpreter, mem, r);
    stands(interpreter, mem, of);
    // What an event was queued for by the load before is not told of any more.
    mem.edit(of).turn += 1;
    let network = mem.get(of).network;
    settle(interpreter, mem, r, Some(("AbortError", BY_LOAD)));
    if matches!(network, LOADING | IDLE) {
        fire(interpreter, mem, r, "abort");
    }
    if let Some(old) = std::mem::take(&mut mem.edit(of).content).some() {
        request::cancel(interpreter, mem, old);
    }
    if let Some(old) = std::mem::take(&mut mem.edit(of).stream).some() {
        media_source::detaches(interpreter, mem, old);
    }
    let film = std::mem::take(&mut mem.edit(of).film);
    if film != 0 {
        visit::happened(interpreter, mem, || Happened::Film(film, Does::Ends));
        Changes::note(mem, r);
    }
    if network != EMPTY {
        fire(interpreter, mem, r, "emptied");
        let of = mem.edit(of);
        of.ready = NOTHING;
        of.set(
            flag::PLAYS | flag::SEEKS | flag::LOADED | flag::WAITS | flag::BROKEN | flag::MOVED,
            false,
        );
        (of.duration, of.limit) = (f64::NAN, f64::INFINITY);
        of.played = List::default();
        if std::mem::take(&mut of.position) != 0.0 {
            fire(interpreter, mem, r, "timeupdate");
        }
    }
    let of = mem.edit(of);
    let is_other = of.rate != of.default_rate;
    of.rate = of.default_rate;
    of.error = Value::NULL;
    of.set(flag::AUTOPLAYS | flag::POSTER, true);
    if is_other {
        fire(interpreter, mem, r, "ratechange");
    }
    select(interpreter, mem, r);
}

/// "Resource selection algorithm", up to where it awaits a stable state.
fn select(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let of = player(interpreter, mem, r);
    let of = mem.edit(of);
    (of.network, of.source) = (NO_SOURCE, Ref::NONE);
    delays(interpreter, mem, r, true);
    queue(interpreter, mem, r, Then::Selects, Value::HOLE, 0.0);
}

/// The first source element from there on among the children of a media element.
fn source_from(mem: &Mem, first: Ref<Node>) -> Option<Ref<Node>> {
    let is_source = |r: &Ref<Node>| mem.get(*r).name() == QName::html(Name::SOURCE);
    let mut all = std::iter::successors(first.some(), |r| mem.get(*r).next().some());
    all.find(is_source)
}

fn selects(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let of = player(interpreter, mem, r);
    let src = attribute_of(interpreter, mem, r, "src");
    let source = source_from(mem, mem.get(r).first());
    if src.is_none() && source.is_none() {
        mem.edit(of).network = EMPTY;
        return delays(interpreter, mem, r, false);
    }
    mem.edit(of).network = LOADING;
    fire(interpreter, mem, r, "loadstart");
    let Some(src) = src else {
        return tries(interpreter, mem, r, source.expect("one of both"));
    };
    if trimmed(interpreter.store, mem, src).is_empty() {
        return fails(
            interpreter,
            mem,
            r,
            "MEDIA_ELEMENT_ERROR: Empty src attribute",
        );
    }
    match address::resolve(interpreter, mem, mem.get(r).owner(), src) {
        Resolved::Is(to) => fetches(interpreter, mem, r, to),
        _ => {
            let why = "MEDIA_ELEMENT_ERROR: Media load rejected by URL safety check";
            fails(interpreter, mem, r, why);
        }
    }
}

/// The address that a source element names, and whether by that and its type it may play.
fn candidate(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    source: Ref<Node>,
) -> (Option<Value>, bool) {
    let src = attribute_of(interpreter, mem, source, "src");
    let src = src.filter(|src| !trimmed(interpreter.store, mem, *src).is_empty());
    let to = src.map(|src| address::resolve(interpreter, mem, mem.get(source).owner(), src));
    let Some(Resolved::Is(to)) = to else {
        return (None, false);
    };
    let kind = attribute_of(interpreter, mem, source, "type");
    let kind = kind.map(|kind| trimmed(interpreter.store, mem, kind));
    let decodes = thread(interpreter).decodes;
    let plays = |kind: String| !can_play(&kind, decodes).is_empty();
    let may_play = kind.is_none_or(|kind| kind.is_empty() || plays(kind));
    (Some(to), may_play)
}

/// The source elements from this one on have their turn, until one names a file that may play.
fn tries(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, first: Ref<Node>) {
    let of = player(interpreter, mem, r);
    mem.edit(of).network = LOADING;
    let mut next = Some(first);
    while let Some(source) = next {
        mem.edit(of).source = source;
        if let (Some(to), may_play) = candidate(interpreter, mem, source) {
            mem.edit(of).address = to;
            if may_play {
                return fetches(interpreter, mem, r, to);
            }
        }
        let task = [
            Value::object(source),
            Value::name(interpreter.store.name("error").0),
        ];
        tasks::queue(interpreter, mem, web(interpreter.store).fire, task);
        next = source_from(mem, mem.get(source).next());
    }
    mem.edit(of).network = NO_SOURCE;
    delays(interpreter, mem, r, false);
}

/// Whether nothing is asked for before something plays it.
fn holds_back(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> bool {
    let preload = attribute_of(interpreter, mem, r, "preload");
    let is_none =
        preload.is_some_and(|v| trimmed(interpreter.store, mem, v).eq_ignore_ascii_case("none"));
    is_none && !has(interpreter, mem, r, "autoplay")
}

/// §4.8.11.5 "resource fetch algorithm".
fn fetches(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, to: Value) {
    let address = text::whole(interpreter.store, mem, to).to_string();
    if let Some(stream) = media_source::at(interpreter, mem, &address)
        && media_source::attaches(interpreter, mem, stream, r)
    {
        let of = player(interpreter, mem, r);
        let of = mem.edit(of);
        (of.address, of.stream) = (to, stream);
        return;
    }
    let crossorigin = attribute_of(interpreter, mem, r, "crossorigin");
    let crossorigin = crossorigin.map(|v| trimmed(interpreter.store, mem, v));
    let how = How::of_element(crossorigin.as_deref());
    let new = request::of_element(interpreter, mem, Use::Media, r, to, how);
    let new = new.expect("an address that was resolved");
    let of = player(interpreter, mem, r);
    let of = mem.edit(of);
    (of.address, of.content) = (to, new);
    if !of.has(flag::PLAYS) && holds_back(interpreter, mem, r) {
        let of = player(interpreter, mem, r);
        let of = mem.edit(of);
        of.network = IDLE;
        of.set(flag::WAITS, true);
        fire(interpreter, mem, r, "suspend");
        return delays(interpreter, mem, r, false);
    }
    request::ask(interpreter, mem, new);
    gives(interpreter, mem, r, new);
}

/// What `preload` held back is asked for.
fn sends(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let of = player(interpreter, mem, r);
    let of = mem.edit(of);
    of.network = LOADING;
    of.set(flag::WAITS, false);
    let content = of.content;
    request::ask(interpreter, mem, content);
    gives(interpreter, mem, r, content);
}

/// It has an error of this code from now on, and hears of it.
fn errs(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, (code, why): (i32, &str)) {
    let why = text::of_str(mem, why);
    let state = List::default().extend(mem, [Value::int(code), why]);
    let state = Row::value(Row::of(mem, state));
    let error = Value::object(platform::make(interpreter, mem, Home::MediaError, state));
    let of = player(interpreter, mem, r);
    mem.edit(of).error = error;
    fire(interpreter, mem, r, "error");
}

/// "Dedicated media source failure steps".
fn fails(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, why: &str) {
    errs(interpreter, mem, r, (NOT_SUPPORTED, why));
    let of = player(interpreter, mem, r);
    mem.edit(of).network = NO_SOURCE;
    let why = "Failed to load because no supported source was found.";
    settle(interpreter, mem, r, Some(("NotSupportedError", why)));
    if mem.get(of).has(flag::PLAYS) {
        // As in Chrome 159.
        mem.edit(of).set(flag::PLAYS, false);
        fire(interpreter, mem, r, "pause");
    }
    delays(interpreter, mem, r, false);
}

/// The request of a media element was answered: with what the file says of itself, an empty row for a file that says nothing, or null.
pub fn answered(interpreter: &mut Interpreter<'_>, mem: &mut Mem, asked: Ref<Request>) {
    let of = mem.get(asked);
    let (r, answer) = (of.element, of.answer);
    let of = player(interpreter, mem, r);
    if mem.get(of).content != asked {
        return;
    }
    let facts = answer.as_handle::<{ tag::STATE }, Row>();
    let said = |i| facts.and_then(|facts| mem.get(facts).cells.get(mem, i));
    let (width, sound) = (said(0), said(request::SOUND));
    // Of a video whose pictures nobody decodes the sound alone would play, behind a picture that never comes.
    let decodes = thread(interpreter).decodes;
    let is_seen = is_video(mem, r) && width != Some(Value::int(0));
    let is_file = match is_seen {
        true => {
            let pictures = facts.and_then(|facts| request::pictures(mem, facts));
            pictures.is_some_and(|of| decodes.contains(&of.into()))
        }
        false => sound == Some(Value::TRUE),
    };
    let is_here = request::is_here(mem, asked);
    if facts.is_some() {
        mem.edit(of).network = IDLE;
        if !is_here {
            fire(interpreter, mem, r, "progress");
            fire(interpreter, mem, r, "suspend");
        }
    }
    if is_file {
        return queue(interpreter, mem, r, Then::Begins, Value::HOLE, 0.0);
    }
    let source = mem.get(of).source;
    if source.is_none() {
        let why = match facts {
            Some(_) if width.is_some() => {
                "PipelineStatus::DEMUXER_ERROR_NO_SUPPORTED_STREAMS: FFmpegDemuxer: no supported streams"
            }
            Some(_) => {
                "PipelineStatus::DEMUXER_ERROR_COULD_NOT_OPEN: FFmpegDemuxer: open context failed"
            }
            None => "MEDIA_ELEMENT_ERROR: Format error",
        };
        return fails(interpreter, mem, r, why);
    }
    let task = [
        Value::object(source),
        Value::name(interpreter.store.name("error").0),
    ];
    tasks::queue(interpreter, mem, web(interpreter.store).fire, task);
    // Those that are left are tried where one of them may play: Chrome's `HavePotentialSourceChild`.
    let next = source_from(mem, mem.get(source).next());
    let left = std::iter::successors(next, |of| source_from(mem, mem.get(*of).next()));
    let left: Vec<_> = left.collect();
    let may_play = left.iter().any(|of| candidate(interpreter, mem, *of).1);
    match next.filter(|_| may_play) {
        Some(next) => tries(interpreter, mem, r, next),
        None => {
            mem.edit(of).network = NO_SOURCE;
            delays(interpreter, mem, r, false);
        }
    }
}

/// "Once enough of the media data has been fetched to determine the duration of the media resource and its dimensions": `content` has them.
fn is_measured(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, duration: f64) {
    let of = player(interpreter, mem, r);
    let new = mem.edit(of);
    (new.duration, new.ready) = (duration, METADATA);
    let content = new.content;
    fire(interpreter, mem, r, "durationchange");
    if is_video(mem, r) {
        let facts = Row::at(mem.get(content).answer);
        if mem.get(facts).cells.get(mem, 0) != Some(Value::int(0)) {
            image::shows(interpreter, mem, r, content);
        }
        fire(interpreter, mem, r, "resize");
    }
    films(interpreter, mem, r, content);
    fire(interpreter, mem, r, "loadedmetadata");
}

/// It has a new film, which does this first.
fn opens(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: Ref<Player>,
    (film, does): (u32, Does),
) {
    let new = mem.edit(of);
    (new.film, new.pace, new.stops) = (film, f64::NAN, f64::NAN);
    visit::happened(interpreter, mem, || Happened::Film(film, does));
}

/// Who shows the page has not the file of a video that is in its address, or that the page made.
fn gives(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, content: Ref<Request>) {
    if !thread(interpreter).notes {
        return;
    }
    if let Some(file) = request::file_here(interpreter, mem, content) {
        let (of, film) = (player(interpreter, mem, r), mem.get(content).id);
        opens(interpreter, mem, of, (film, Does::Opens));
        visit::happened(interpreter, mem, || Happened::Film(film, Does::Whole(file)));
    }
}

/// Its pictures and its sound are a film from now on, where who shows the page has the file.
fn films(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, content: Ref<Request>) {
    let (film, request) = (mem.get(content).id, mem.get(content).number);
    let of = player(interpreter, mem, r);
    if request != 0 {
        opens(interpreter, mem, of, (film, Does::File(request)));
    }
    tells(interpreter, mem, of);
}

/// The film of this number is broken. As in Chrome 159 the element hears of that at once, as far ahead of its position as the decoder is; it has what it had, plays by
/// its own word and stays where it is, and a seek has no end.
///
/// Residual. Not covered: the paths of the solver, in whose renderer no film is decoded. The next diff builds: the visit's word to them, as they have its replies.
/// Absence shows as: a request that a page makes as a video breaks, and that is no record.
///
/// Residual. Not covered: a seek ends, and a file is loaded, before a picture of there is made, so an error of just that comes after `seeked` and not in its place.
/// The next diff builds: the picture at a place as an answer of the film process that the path waits for, which a canvas needs too. Absence shows as: `seeked` before
/// `error` of a video whose bytes are broken there.
pub fn film_breaks(interpreter: &mut Interpreter<'_>, mem: &mut Mem, film: u32, at: Break) {
    let Some(content) = request::by_number(interpreter, mem, film).some() else {
        return;
    };
    let (r, realm) = (mem.get(content).element, mem.get(content).realm);
    let home = interpreter.realm;
    interpreter.enter_realm(mem, realm);
    let of = r.some().map(|r| player(interpreter, mem, r));
    if let Some(of) = of.filter(|of| mem.get(*of).film == film) {
        stands(interpreter, mem, of);
        let Shot {
            shown,
            duration,
            length,
            is_sync,
        } = at.shot;
        let what = match at.is_cut {
            true => "video decode error!".to_owned(),
            false => format!(
                "Failed to send video packet for decoding: {{timestamp={shown} duration={duration} size={length} is_key_frame={} encrypted=0}}",
                u8::from(is_sync)
            ),
        };
        let what = format!("PipelineStatus::PIPELINE_ERROR_DECODE: {what}");
        errs(interpreter, mem, r, (DECODE, &what));
        let new = mem.edit(of);
        new.network = IDLE;
        new.set(flag::BROKEN, true);
        if new.has(flag::PLAYS) {
            new.set(flag::PLAYS, false);
            fire(interpreter, mem, r, "pause");
        }
    }
    interpreter.enter_realm(mem, home);
}

/// What came to the pictures of its MediaSource, in its order.
pub fn appended(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, all: Vec<Does>) {
    if all.is_empty() || r.is_none() {
        return;
    }
    let of = player(interpreter, mem, r);
    if mem.get(of).film == 0 {
        // Its number is that of a request that nobody is asked for.
        let (address, answer) = (mem.get(of).address, request::media(mem, None));
        let content = request::noted(interpreter, mem, (Use::Media, r), address, answer);
        mem.edit(of).content = content;
        let film = mem.get(content).id;
        opens(interpreter, mem, of, (film, Does::Opens));
    }
    let film = mem.get(of).film;
    for does in all {
        visit::happened(interpreter, mem, || Happened::Film(film, does));
    }
}

/// Says where the film is and how it goes on, where that is not what was said last.
fn tells(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: Ref<Player>) {
    let now = tasks::now(interpreter, mem);
    let was = mem.get(of);
    if was.film == 0 {
        return;
    }
    let (at, end) = (was.position(now), was.end());
    let rate = if was.moves() { was.rate } else { 0.0 };
    // It may start in a while.
    let waits = if rate == 0.0 {
        0.0
    } else {
        (was.since - now).max(0.0)
    };
    let first = at - (now + waits) / 1000.0 * rate;
    let loud = if was.has(flag::MUTED) {
        0.0
    } else {
        was.volume
    };
    let is_shifted = was.has(flag::SHIFTS);
    let told = loud + if is_shifted { 2.0 } else { 0.0 };
    let is_same = (rate, end, told) == (was.pace, was.stops, was.told);
    if is_same && (first - was.first).abs() < 1e-3 {
        return;
    }
    let film = was.film;
    let new = mem.edit(of);
    (new.first, new.pace, new.stops, new.told) = (first, rate, end, told);
    let does = Does::Goes {
        loud,
        is_shifted,
        since: tasks::time(interpreter, mem) - interpreter.start + waits,
        at,
        rate,
        end,
    };
    visit::happened(interpreter, mem, || Happened::Film(film, does));
}

/// Its poster is seen no more.
fn unveils(mem: &mut Mem, r: Ref<Node>, of: Ref<Player>) {
    if mem.get(of).has(flag::POSTER) {
        mem.edit(of).set(flag::POSTER, false);
        Changes::note(mem, r);
    }
}

/// The film that a video shows, or none, and whether its poster stands before it. `key`: `Thread::player`.
pub fn film(store: &Store, mem: &Mem, r: Ref<Node>, key: Name) -> Option<(u32, bool)> {
    let kept = property::kept(store, mem, r, key)?;
    let kept: Ref<Player> = kept.as_handle::<{ tag::STATE }, _>()?;
    let of = mem.get(kept);
    (of.film != 0).then(|| (of.film, of.has(flag::POSTER)))
}

/// What a video shows, for a canvas.
pub enum Shows {
    Film {
        film: u32,
        /// In microseconds.
        at: u64,
        size: [i32; 2],
        /// It plays now.
        goes_on: bool,
    },
    /// It has no picture yet, or none at all.
    Nothing,
}

/// Chrome 159 reads no more of a file than what it says of itself where `preload` asks for no more, a server gives ranges, and nobody saw, played or moved the
/// video. `loadeddata` comes all the same, and a canvas gets nothing.
///
/// Residual. Not covered: a server that gives no ranges, of whose files Chrome has the first picture. The next diff builds: whether the answer of a media
/// element was of a server with ranges, among what its file says. Absence shows as: a canvas that has a picture in Chrome alone.
pub fn shows(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Shows {
    let now = tasks::now(interpreter, mem);
    let of = player(interpreter, mem, r);
    let (preload, poster) = ["preload", "poster"]
        .map(|of| attribute_of(interpreter, mem, r, of))
        .into();
    let is_auto = preload.is_some_and(|v| {
        let v = trimmed(interpreter.store, mem, v);
        v.is_empty() || v.eq_ignore_ascii_case("auto")
    });
    let is_seen = is_connected(mem, r) && poster.is_none();
    let was = mem.get(of);
    let is_read = is_auto || is_seen || was.has(flag::MOVED) || !was.stream.is_none();
    let (own, has_one) = (was.film, was.ready >= CURRENT && is_read);
    // Where the path waits for one, it is that.
    let at = match mem.get(of).asked {
        asked if asked >= 0.0 => asked,
        _ => (mem.get(of).position(now) * 1e6).round(),
    };
    let size = sides(mem, of);
    match has_one && own != 0 && !size.contains(&0) {
        true => Shows::Film {
            film: own,
            at: at as u64,
            size,
            goes_on: was.moves() && !was.is_at_end(now),
        },
        false => Shows::Nothing,
    }
}

/// The path waits for what the video shows at this time, or no more.
pub fn waits(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, at: Option<u64>) {
    let of = player(interpreter, mem, r);
    mem.edit(of).asked = at.map_or(-1.0, |at| at as f64);
}

/// Whether what it shows may not be read back: it was asked for without CORS, and of another origin.
pub fn is_foreign(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> bool {
    let of = player(interpreter, mem, r);
    let content = mem.get(of).content;
    !content.is_none() && request::is_foreign(interpreter, mem, content)
}

/// All SourceBuffers of its MediaSource have begun, by which it knows how long that is and how large its pictures are.
pub fn knows(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    size: Option<[u32; 2]>,
    duration: f64,
) {
    let of = player(interpreter, mem, r);
    if mem.get(of).ready != NOTHING {
        return;
    }
    let stream = mem.get(of).stream;
    let has_sound = !stream.is_none() && media_source::has_sound(mem, stream);
    // Its size is asked of it as that of a file is.
    let facts = Facts {
        duration,
        size,
        pictures: None,
        has_sound,
    };
    let (address, answer) = (mem.get(of).address, request::media(mem, Some(facts)));
    // Pictures that came already have one.
    let content = match mem.get(of).film {
        0 => request::noted(interpreter, mem, (Use::Media, r), address, answer),
        _ => mem.get(of).content,
    };
    mem.edit(content).answer = answer;
    let new = mem.edit(of);
    (new.content, new.limit) = (content, 0.0);
    let (start, stream) = (std::mem::take(&mut new.start), new.stream);
    is_measured(interpreter, mem, r, duration);
    if start > 0.0 && media_source::seekable(mem, stream).is_some() {
        seek(interpreter, mem, r, start);
    }
    Changes::note(mem, r);
    goes_on(interpreter, mem, r);
}

/// What there is of its MediaSource is other than before.
pub fn goes_on(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    if r.is_none() {
        return;
    }
    let of = player(interpreter, mem, r);
    let now = tasks::now(interpreter, mem);
    let was = mem.get(of);
    if was.stream.is_none() || was.ready == NOTHING {
        return;
    }
    let (position, ready, beat) = (was.position(now), was.ready, was.beat);
    let reaches = media_source::reaches(mem, was.stream, position);
    if was.has(flag::SEEKS) {
        if reaches.is_some() {
            let beat = Value::number(beat.into());
            queue(interpreter, mem, r, Then::Seeks, beat, 0.0);
        }
        return;
    }
    stands(interpreter, mem, of);
    mem.edit(of).limit = reaches.unwrap_or(position);
    if ready > CURRENT {
        return beats(interpreter, mem, r);
    }
    if reaches.is_some() {
        mem.edit(of).ready = ENOUGH;
        can_go_on(interpreter, mem, r);
        delays(interpreter, mem, r, false);
    }
}

/// Its MediaSource lasts so long from now on.
pub fn lasts(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, duration: f64) {
    let of = player(interpreter, mem, r);
    stands(interpreter, mem, of);
    let new = mem.edit(of);
    new.duration = duration;
    let (is_behind, is_known) = (new.position > duration, new.ready != NOTHING);
    fire(interpreter, mem, r, "durationchange");
    if is_behind && is_known {
        seek(interpreter, mem, r, duration);
    } else {
        beats(interpreter, mem, r);
    }
}

/// Its MediaSource ends with an error of this code.
pub fn breaks(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, why: (i32, &str)) {
    let of = player(interpreter, mem, r);
    if mem.get(of).ready != NOTHING {
        mem.edit(of).network = IDLE;
        return errs(interpreter, mem, r, why);
    }
    fails(interpreter, mem, r, why.1);
    let stream = std::mem::take(&mut mem.edit(of).stream);
    media_source::detaches(interpreter, mem, stream);
}

/// Whether it has its metadata.
pub fn is_known(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> bool {
    let of = player(interpreter, mem, r);
    mem.get(of).ready != NOTHING
}

pub fn is_broken(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> bool {
    let of = player(interpreter, mem, r);
    mem.get(of).error != Value::NULL
}

/// Where it plays, in seconds.
pub fn position(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> f64 {
    let now = tasks::now(interpreter, mem);
    let of = player(interpreter, mem, r);
    mem.get(of).position(now)
}

/// All of the file is there: its size and length are known, and it can play through.
fn begins(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let of = player(interpreter, mem, r);
    let content = mem.get(of).content;
    let facts = *mem.get(Row::at(mem.get(content).answer)).cells;
    let duration = facts.get(mem, request::LENGTH).and_then(Value::as_number);
    let start = std::mem::take(&mut mem.edit(of).start);
    is_measured(interpreter, mem, r, duration.expect("how long a file is"));
    let now = tasks::now(interpreter, mem);
    let of = mem.edit(of);
    (of.ready, of.since) = (ENOUGH, now);
    if request::is_here(mem, content) {
        // Chrome 159 says so of what the page itself has only once it was read.
        fire(interpreter, mem, r, "progress");
        fire(interpreter, mem, r, "suspend");
    }
    match start > 0.0 {
        true => seek(interpreter, mem, r, start),
        false => can_go_on(interpreter, mem, r),
    }
    delays(interpreter, mem, r, false);
    Changes::note(mem, r);
}

/// The readiness became `HAVE_ENOUGH_DATA`.
fn can_go_on(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let of = player(interpreter, mem, r);
    let was_loaded = mem.get(of).has(flag::LOADED);
    if !was_loaded {
        mem.edit(of).set(flag::LOADED, true);
        fire(interpreter, mem, r, "loadeddata");
    }
    fire(interpreter, mem, r, "canplay");
    if mem.get(of).has(flag::PLAYS) {
        settle(interpreter, mem, r, None);
        starts(interpreter, mem, r);
    }
    fire(interpreter, mem, r, "canplaythrough");
    if !was_loaded {
        autoplays(interpreter, mem, r);
    }
}

/// §4.8.11.8 "eligible for autoplay", and as Chrome 159 has it: a muted video, once it comes into view, or anything on a page that the
/// person did something with.
fn autoplays(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let of = player(interpreter, mem, r);
    let of = mem.get(of);
    let (is_muted, to) = (of.has(flag::MUTED), of.address);
    let is_eligible = of.ready == ENOUGH
        && of.has(flag::AUTOPLAYS)
        && !of.has(flag::PLAYS)
        && frames::flags(interpreter, mem).acts_alone();
    if !is_eligible || !has(interpreter, mem, r, "autoplay") || !may_play(interpreter, mem, r) {
        return;
    }
    if is_muted && is_video(mem, r) {
        let waits = request::of_element(interpreter, mem, Use::Shown, r, to, How::of_element(None));
        if let Some(waits) = waits {
            rendering::waits_near(interpreter, mem, waits);
        }
        return;
    }
    plays(interpreter, mem, r);
}

/// A video that plays by itself came into view.
pub fn comes_near(interpreter: &mut Interpreter<'_>, mem: &mut Mem, asked: Ref<Request>) {
    let r = mem.get(asked).element;
    mem.edit(asked).answer = Value::FALSE;
    let of = player(interpreter, mem, r);
    let of = mem.get(of);
    if of.ready == ENOUGH && of.has(flag::AUTOPLAYS) && !of.has(flag::PLAYS) {
        plays(interpreter, mem, r);
    }
}

/// Chrome's autoplay policy: a video without a sound, or anything once the person did something with the page.
fn may_play(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> bool {
    let of = player(interpreter, mem, r);
    let of = mem.get(of);
    let is_still = is_video(mem, r) && (of.has(flag::MUTED) || of.volume == 0.0);
    is_still || window::is_touched(interpreter, mem)
}

/// It is to be heard, or no more, and what is said of that is another. As in Chrome 159 one that plays without the person's doing stops where it becomes loud.
fn sounds(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let of = player(interpreter, mem, r);
    fire(interpreter, mem, r, "volumechange");
    if mem.get(of).has(flag::PLAYS) && !may_play(interpreter, mem, r) {
        pauses(interpreter, mem, r, BY_PAUSE);
    }
    tells(interpreter, mem, of);
}

/// "Internal play steps".
fn plays(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let of = player(interpreter, mem, r);
    if mem.get(of).network == EMPTY {
        select(interpreter, mem, r);
    }
    if mem.get(of).has(flag::WAITS) {
        sends(interpreter, mem, r);
    }
    let now = tasks::now(interpreter, mem);
    if mem.get(of).is_at_end(now) && mem.get(of).rate >= 0.0 {
        seek(interpreter, mem, r, 0.0);
    }
    let is_ready = mem.get(of).ready > CURRENT;
    unveils(mem, r, of);
    if !mem.get(of).has(flag::PLAYS) {
        let is_in = is_connected(mem, r);
        let new = mem.edit(of);
        new.set(flag::PLAYS, true);
        new.set(flag::SHOWN, is_in);
        new.since = now;
        fire(interpreter, mem, r, "play");
        match is_ready {
            true => {
                settle(interpreter, mem, r, None);
                starts(interpreter, mem, r);
            }
            false => fire(interpreter, mem, r, "waiting"),
        }
    } else if is_ready {
        settle(interpreter, mem, r, None);
    }
    mem.edit(of).set(flag::AUTOPLAYS, false);
    tells(interpreter, mem, of);
}

/// "Internal pause steps". `why`: what refuses the promises.
fn pauses(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, why: &str) {
    let of = player(interpreter, mem, r);
    mem.edit(of).set(flag::AUTOPLAYS, false);
    if mem.get(of).has(flag::PLAYS) {
        stands(interpreter, mem, of);
        mem.edit(of).set(flag::PLAYS, false);
        fire(interpreter, mem, r, "timeupdate");
        fire(interpreter, mem, r, "pause");
        settle(interpreter, mem, r, Some(("AbortError", why)));
        tells(interpreter, mem, of);
    }
}

/// Its position becomes the one that its clock says, and what was played until now is noted.
fn stands(interpreter: &Interpreter<'_>, mem: &mut Mem, of: Ref<Player>) {
    let now = tasks::now(interpreter, mem);
    let was = mem.get(of);
    let (from, to, moves) = (was.position, was.position(now), was.moves());
    let since = was.since;
    let new = mem.edit(of);
    // One that is to start yet still is.
    (new.position, new.since) = (to, if moves { since.max(now) } else { now });
    new.beat += 1;
    if moves {
        let played = *mem.get(of).played;
        let played = joined(played.iter(mem).filter_map(Value::as_number), from, to);
        let played = List::default().extend(mem, played.into_iter().map(Value::number));
        mem.edit(of).played = played;
    }
}

/// Ranges with one more, as "normalized TimeRanges": in order, and none that touches another.
fn joined(all: impl Iterator<Item = f64>, mut from: f64, mut to: f64) -> Vec<f64> {
    let all: Vec<f64> = all.collect();
    let (mut before, mut behind): (Vec<f64>, Vec<f64>) = Default::default();
    for range in all.as_chunks::<2>().0 {
        if range[1] < from {
            before.extend(range);
        } else if range[0] > to {
            behind.extend(range);
        } else {
            (from, to) = (from.min(range[0]), to.max(range[1]));
        }
    }
    before.extend([from, to]);
    before.extend(behind);
    before
}

/// It goes on from where it stood, once its sound can.
fn starts(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let now = tasks::now(interpreter, mem);
    let of = player(interpreter, mem, r);
    let content = mem.get(of).content;
    let facts = *mem.get(Row::at(mem.get(content).answer)).cells;
    let has_sound = facts.get(mem, request::SOUND) == Some(Value::TRUE);
    mem.edit(of).since = now + if has_sound { LEAD } else { 0.0 };
    mem.edit(of).set(flag::MOVED, true);
    beats(interpreter, mem, r);
}

/// The next time that the clock is looked at.
fn beats(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let of = player(interpreter, mem, r);
    stands(interpreter, mem, of);
    tells(interpreter, mem, of);
    let now = mem.get(of);
    if !now.moves() || now.rate == 0.0 {
        return;
    }
    let waits = (now.since - tasks::now(interpreter, mem)).max(0.0);
    let left = waits + ((now.end() - now.position) / now.rate * 1000.0).max(0.0);
    let beat = Value::number(now.beat.into());
    queue(interpreter, mem, r, Then::Beats, beat, left.min(BEAT));
}

fn beat(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let of = player(interpreter, mem, r);
    let is_in = is_connected(mem, r);
    if mem.get(of).has(flag::SHOWN) && !is_in {
        return pauses(interpreter, mem, r, BY_REMOVAL);
    }
    mem.edit(of).set(flag::SHOWN, is_in);
    let now = tasks::now(interpreter, mem);
    // The clock's own steps may be finer than its times.
    let was = mem.get(of);
    let position = was.position(now) + 1e-6;
    let (is_before, is_there) = (position < was.duration, position < was.limit);
    if is_before {
        fire(interpreter, mem, r, "timeupdate");
        if is_there {
            return beats(interpreter, mem, r);
        }
        // What the page appended so far was played.
        stands(interpreter, mem, of);
        mem.edit(of).ready = CURRENT;
        return fire(interpreter, mem, r, "waiting");
    }
    stands(interpreter, mem, of);
    if has(interpreter, mem, r, "loop") {
        return seek(interpreter, mem, r, 0.0);
    }
    let new = mem.edit(of);
    new.position = new.duration;
    new.set(flag::PLAYS, false);
    for kind in ["timeupdate", "pause", "ended"] {
        fire(interpreter, mem, r, kind);
    }
}

/// §4.8.11.9 Seeking.
fn seek(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, to: f64) {
    let of = player(interpreter, mem, r);
    let stream = mem.get(of).stream;
    if !stream.is_none() && media_source::seekable(mem, stream).is_none() {
        return;
    }
    stands(interpreter, mem, of);
    unveils(mem, r, of);
    let new = mem.edit(of);
    new.position = to.clamp(0.0, new.duration.max(0.0));
    // What is there from its new place on is looked at once the seek ends.
    (new.ready, new.limit) = (METADATA, f64::INFINITY);
    new.set(flag::SEEKS, true);
    let beat = Value::number(new.beat.into());
    let plays = new.has(flag::PLAYS);
    fire(interpreter, mem, r, "seeking");
    if plays {
        fire(interpreter, mem, r, "waiting");
    }
    queue(interpreter, mem, r, Then::Seeks, beat, 0.0);
    tells(interpreter, mem, of);
}

fn sought(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let of = player(interpreter, mem, r);
    let now = tasks::now(interpreter, mem);
    let was = mem.get(of);
    if !was.has(flag::SEEKS) || was.has(flag::BROKEN) {
        return;
    }
    if !was.stream.is_none() {
        // It waits for a piece that has the place.
        let Some(limit) = media_source::reaches(mem, was.stream, was.position) else {
            return;
        };
        mem.edit(of).limit = limit;
    }
    let new = mem.edit(of);
    (new.ready, new.since) = (ENOUGH, now);
    new.set(flag::SEEKS, false);
    new.set(flag::MOVED, true);
    fire(interpreter, mem, r, "timeupdate");
    fire(interpreter, mem, r, "seeked");
    can_go_on(interpreter, mem, r);
}

/// The machine of `Then`: the element in `A`, what in `B`, the number of its load in `C`, and what goes with that in `D`.
pub fn run(s: &mut Step<'_, '_>) -> Next {
    /// Which of the promises is settled.
    const AT: usize = OWN;
    const GOT: usize = OWN + 1;
    let r = s.object(A);
    let does = DOES[s.at(B).as_int().expect("one of them") as usize];
    let of = player(s.interpreter, s.mem, r);
    let is_last = s.number(C) as u32 == s.mem.get(of).turn;
    let is_beat = s.at(D) == Value::number(s.mem.get(of).beat.into());
    match does {
        Then::Fires if is_last => {
            let given = [s.at(A), s.at(D)];
            return s.run_last(web(s.interpreter.store).fire, given);
        }
        Then::Settles => {
            let all = *s.mem.get(s.row(D)).cells;
            let error = all.get(s.mem, 0).expect("an error or none");
            if s.stage() == 0 {
                s.set(AT, Value::int(1));
                s.enter(1);
                if error == Value::HOLE && is_last {
                    let kind = Value::name(s.interpreter.store.name("playing").0);
                    let given = [s.at(A), kind];
                    return s.run(web(s.interpreter.store).fire, given, GOT, 1);
                }
            }
            let at = s.at(AT).as_int().expect("a place");
            let Some(promise) = all.get(s.mem, at as u32) else {
                return Next::Return(Value::UNDEFINED);
            };
            s.set(AT, Value::int(at + 1));
            let given = match error {
                Value::HOLE => [promise, Value::UNDEFINED, Value::FALSE],
                error => [promise, error, Value::TRUE],
            };
            return s.run(Machine::Settle, given, GOT, 1);
        }
        _ if !is_last => {}
        Then::Selects => selects(s.interpreter, s.mem, r),
        Then::Begins => begins(s.interpreter, s.mem, r),
        Then::Seeks if is_beat => sought(s.interpreter, s.mem, r),
        Then::Beats if is_beat => beat(s.interpreter, s.mem, r),
        _ => {}
    }
    tells(s.interpreter, s.mem, of);
    Next::Return(Value::UNDEFINED)
}

/// A TimeRanges of these.
fn ranges(call: &mut Call<'_, '_>, all: Vec<Value>) -> Value {
    let all = List::default().extend(call.mem, all);
    let state = Row::value(Row::of(call.mem, all));
    Value::object(platform::make(
        call.interpreter,
        call.mem,
        Home::TimeRanges,
        state,
    ))
}

fn this(call: &mut Call<'_, '_>) -> Ref<Player> {
    let r = call.this_node();
    player(call.interpreter, call.mem, r)
}

/// A TimeRanges of these, in seconds.
pub fn ranges_of(call: &mut Call<'_, '_>, all: &[[f64; 2]]) -> Value {
    let all = all.iter().flatten().map(|at| Value::number(*at));
    ranges(call, all.collect())
}

/// All of the file, once it is there, or for a MediaSource what `of_stream` says.
fn whole(
    call: &mut Call<'_, '_>,
    of_stream: impl FnOnce(&Mem, Ref<Object>) -> Vec<[f64; 2]>,
) -> Result<Value, Stop> {
    let of = this(call);
    let of = call.mem.get(of);
    if !of.stream.is_none() {
        let all = of_stream(call.mem, of.stream);
        return Ok(ranges_of(call, &all));
    }
    let all = match of.ready {
        NOTHING => Vec::new(),
        _ => vec![Value::number(0.0), Value::number(of.duration)],
    };
    Ok(ranges(call, all))
}

fn at_now(call: &mut Call<'_, '_>) -> f64 {
    let of = this(call);
    let now = tasks::now(call.interpreter, call.mem);
    let of = call.mem.get(of);
    match of.ready {
        NOTHING => of.start,
        _ => of.position(now),
    }
}

fn given_number(call: &Call<'_, '_>) -> f64 {
    call.given(0).as_number().expect("a double")
}

/// The rates that Chrome plays with.
fn is_rate(rate: f64) -> bool {
    rate == 0.0 || (0.0625..=16.0).contains(&rate)
}

fn set_rate(call: &mut Call<'_, '_>, is_default: bool) -> Result<Value, Stop> {
    let (r, of, rate) = (call.this_node(), this(call), given_number(call));
    if !is_default && !is_rate(rate) {
        let rate = call.interpreter.show(call.mem, Value::number(rate));
        let why =
            format!("The provided playback rate ({rate}) is not in the supported playback range.");
        return Err(exception::throw(call, "NotSupportedError", &why));
    }
    stands(call.interpreter, call.mem, of);
    let new = call.mem.edit(of);
    let place = if is_default {
        &mut new.default_rate
    } else {
        &mut new.rate
    };
    if std::mem::replace(place, rate) != rate {
        fire(call.interpreter, call.mem, r, "ratechange");
        beats(call.interpreter, call.mem, r);
    }
    Ok(Value::UNDEFINED)
}

fn number(call: &mut Call<'_, '_>, of: fn(&Player) -> f64) -> Result<Value, Stop> {
    let r = this(call);
    Ok(Value::number(of(call.mem.get(r))))
}

fn truth(call: &mut Call<'_, '_>, of: fn(&Player) -> bool) -> Result<Value, Stop> {
    let r = this(call);
    Ok(Value::boolean(of(call.mem.get(r))))
}

pub const MEMBERS: &[Built] = &[
    does("error", |call| {
        let of = this(call);
        Ok(call.mem.get(of).error)
    }),
    does("currentSrc", |call| {
        let of = this(call);
        Ok(call.mem.get(of).address)
    }),
    does("networkState", |call| number(call, |of| of.network.into())),
    does("readyState", |call| number(call, |of| of.ready.into())),
    does("duration", |call| number(call, |of| of.duration)),
    does("paused", |call| truth(call, |of| !of.has(flag::PLAYS))),
    does("seeking", |call| truth(call, |of| of.has(flag::SEEKS))),
    does("ended", |call| {
        let (r, of) = (call.this_node(), this(call));
        let now = tasks::now(call.interpreter, call.mem);
        let is_end = call.mem.get(of).is_at_end(now) && !has(call.interpreter, call.mem, r, "loop");
        Ok(Value::boolean(is_end))
    }),
    does("buffered", |call| whole(call, media_source::buffered)),
    does("seekable", |call| {
        whole(call, |mem, of| {
            let all = media_source::seekable(mem, of);
            all.into_iter().collect()
        })
    }),
    does("played", |call| {
        let of = this(call);
        if call.mem.get(of).moves() {
            let r = call.this_node();
            beats(call.interpreter, call.mem, r);
        }
        let all = call.mem.get(of).played.iter(call.mem).collect();
        Ok(ranges(call, all))
    }),
    attribute(
        "currentTime",
        |call| Ok(Value::number(at_now(call))),
        |call| {
            let (r, of, to) = (call.this_node(), this(call), given_number(call));
            match call.mem.get(of).ready {
                NOTHING => call.mem.edit(of).start = to.max(0.0),
                _ => seek(call.interpreter, call.mem, r, to),
            }
            Ok(Value::UNDEFINED)
        },
    ),
    attribute(
        "playbackRate",
        |call| number(call, |of| of.rate),
        |call| set_rate(call, false),
    ),
    attribute(
        "defaultPlaybackRate",
        |call| number(call, |of| of.default_rate),
        |call| set_rate(call, true),
    ),
    attribute(
        "preservesPitch",
        |call| truth(call, |of| !of.has(flag::SHIFTS)),
        |call| {
            let (of, shifts) = (this(call), call.given(0) == Value::FALSE);
            call.mem.edit(of).set(flag::SHIFTS, shifts);
            tells(call.interpreter, call.mem, of);
            Ok(Value::UNDEFINED)
        },
    ),
    attribute(
        "volume",
        |call| number(call, |of| of.volume),
        |call| {
            let (r, of, volume) = (call.this_node(), this(call), given_number(call));
            if !(0.0..=1.0).contains(&volume) {
                let volume = call.interpreter.show(call.mem, Value::number(volume));
                let why = format!("The volume provided ({volume}) is outside the range [0, 1].");
                return Err(exception::throw(call, "IndexSizeError", &why));
            }
            if std::mem::replace(&mut call.mem.edit(of).volume, volume) != volume {
                sounds(call.interpreter, call.mem, r);
            }
            Ok(Value::UNDEFINED)
        },
    ),
    attribute(
        "muted",
        |call| truth(call, |of| of.has(flag::MUTED)),
        |call| {
            let (r, of) = (call.this_node(), this(call));
            let is_muted = call.given(0) == Value::TRUE;
            if call.mem.get(of).has(flag::MUTED) != is_muted {
                call.mem.edit(of).set(flag::MUTED, is_muted);
                sounds(call.interpreter, call.mem, r);
                autoplays(call.interpreter, call.mem, r);
            }
            Ok(Value::UNDEFINED)
        },
    ),
    does("canPlayType", |call| {
        let kind = text::whole(call.store(), call.mem, call.given(0)).to_string();
        let says = can_play(&kind, thread(call.interpreter).decodes);
        Ok(Value::name(call.store().name(says).0))
    }),
    does("load", |call| {
        let r = call.this_node();
        load(call.interpreter, call.mem, r);
        Ok(Value::UNDEFINED)
    }),
    does("play", |call| {
        let (r, of) = (call.this_node(), this(call));
        if !may_play(call.interpreter, call.mem, r) {
            return Err(refuse(call, "NotAllowedError", NOT_ALLOWED));
        }
        // One whose film broke plays, though nothing of it goes on.
        let has_none = call.mem.get(of).error != Value::NULL && !call.mem.get(of).has(flag::BROKEN);
        if has_none {
            let why = "The element has no supported sources.";
            return Err(refuse(call, "NotSupportedError", why));
        }
        let promise = call.interpreter.new_promise(call.mem);
        let promises = std::mem::take(&mut call.mem.edit(of).promises).push(call.mem, promise);
        call.mem.edit(of).promises = promises;
        plays(call.interpreter, call.mem, r);
        Ok(promise)
    }),
    does("pause", |call| {
        let (r, of) = (call.this_node(), this(call));
        if call.mem.get(of).network == EMPTY {
            select(call.interpreter, call.mem, r);
        }
        pauses(call.interpreter, call.mem, r, BY_PAUSE);
        Ok(Value::UNDEFINED)
    }),
];

/// An error whose message does not name the method, which the promise of that is refused with.
fn refuse(call: &mut Call<'_, '_>, name: &str, why: &str) -> Stop {
    let error = exception::object(call.interpreter, call.mem, name, why);
    Stop::Throw(Value::object(error))
}

/// The width or the height of the pictures, or 0.
fn side(call: &mut Call<'_, '_>, axis: usize) -> Result<Value, Stop> {
    let of = this(call);
    Ok(Value::int(sides(call.mem, of)[axis]))
}

/// The size at which its pictures are shown, once it is known, or none of either side.
fn sides(mem: &Mem, of: Ref<Player>) -> [i32; 2] {
    let of = mem.get(of);
    let facts = of.content.some().filter(|_| of.ready >= METADATA);
    let facts = facts.map(|content| Row::at(mem.get(content).answer));
    let side = |axis: u32| facts.and_then(|facts| mem.get(facts).cells.get(mem, axis)?.as_int());
    [0, 1].map(|axis| side(axis).unwrap_or(0))
}

/// §4.8.9 The audio element: `Audio`.
pub const AUDIO: &[Built] = &[does(FACTORY, |call| {
    let store = call.interpreter.store;
    let document = window::document(call.interpreter, call.mem);
    let r = node::element(
        store,
        call.mem,
        document,
        QName::html(Name::AUDIO),
        Ref::NONE,
        0,
    );
    let auto = Value::name(store.name("auto").0);
    attributes::set(
        store,
        call.mem,
        r,
        QName::plain(store.name("preload")),
        auto,
    );
    if call.given(0) != Value::HOLE {
        let src = call.given(0);
        attributes::set(store, call.mem, r, QName::plain(Name::SRC), src);
        load(call.interpreter, call.mem, r);
    }
    platform::made(call, r)
})];

/// §4.8.8 The video element.
pub const VIDEO: &[Built] = &[
    does("videoWidth", |call| side(call, 0)),
    does("videoHeight", |call| side(call, 1)),
    does("getVideoPlaybackQuality", |call| {
        let now = Value::number(tasks::now(call.interpreter, call.mem));
        let quality = Home::VideoPlaybackQuality;
        let made = platform::make(call.interpreter, call.mem, quality, now);
        Ok(Value::object(made))
    }),
];

/// Media Playback Quality §3 VideoPlaybackQuality. No picture of a video is shown, so none is counted.
pub const QUALITY: &[Built] = &[
    does("creationTime", |call| {
        Ok(platform::state(call.mem, call.this_node()))
    }),
    does("totalVideoFrames", |_| Ok(Value::int(0))),
    does("droppedVideoFrames", |_| Ok(Value::int(0))),
    does("corruptedVideoFrames", |_| Ok(Value::int(0))),
];

/// Picture-in-Picture §4.4 Extensions to Document.
pub const DOCUMENT: &[Built] = &[
    does("pictureInPictureEnabled", |_| Ok(Value::TRUE)),
    does("pictureInPictureElement", |_| Ok(Value::NULL)),
];

fn state(call: &Call<'_, '_>) -> Cells<Value> {
    let state = platform::state(call.mem, call.this_node());
    *call.mem.get(Row::at(state)).cells
}

/// §4.8.11.1 Error codes.
pub const ERROR: &[Built] = &[
    does("code", |call| {
        Ok(state(call).get(call.mem, 0).expect("a code"))
    }),
    does("message", |call| {
        Ok(state(call).get(call.mem, 1).expect("a text"))
    }),
];

/// One end of the range that the argument names.
fn end(call: &mut Call<'_, '_>, side: u32) -> Result<Value, Stop> {
    let (all, i) = (state(call), given_number(call) as u32);
    let count = all.len() / 2;
    if i >= count {
        let is_more = if i > count {
            "greater than"
        } else {
            "greater than or equal to"
        };
        let why = format!("The index provided ({i}) is {is_more} the maximum bound ({count}).");
        return Err(exception::throw(call, "IndexSizeError", &why));
    }
    Ok(all.get(call.mem, i * 2 + side).expect("an end of a range"))
}

/// §4.8.11.14 Time ranges.
pub const RANGES: &[Built] = &[
    does("length", |call| {
        Ok(Value::int((state(call).len() / 2) as i32))
    }),
    does("start", |call| end(call, 0)),
    does("end", |call| end(call, 1)),
];
