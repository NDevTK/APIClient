//! Media Source Extensions: a presentation that a page puts together from pieces, for a media element that has its `blob:` address. What a page
//! appends is cut into frames here, and what a path sees of them are their times: [`coded`] has the rules by which they come and go, `buffer`
//! the SourceBuffer, and the element's `player` the clock.
//!
//! Residual. Not covered: the bytes of the frames, which go nowhere once their times are read. The next diff builds: the process that decodes the
//! pictures of a visit, which is given them. Absence shows as: `isTypeSupported` that says no to each with pictures, by `media_types::DECODED`.
//!
//! Residual. Not covered: a MediaSource in a worker with its MediaSourceHandle. The next diff builds: the handle, whose element is in another
//! agent. Absence shows as: a worker's MediaSource without `handle`, which stays closed.

pub mod buffer;
mod coded;

use crate::exception;
use crate::given::Given;
use crate::media_types::{self, Container, Family};
use crate::member::{Built, NEW, attribute, does, thread, type_error, web};
use crate::{blob, platform, player, tasks};
use renderer_dom::node::Node;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::text;

record! {
    pub struct Source = 191 {
        /// "readyState", by its number.
        state: u16,
        gap: u32,
        /// "Live seekable range", or no numbers.
        live: [f64; 2],
        duration: f64,
        /// The media element that it is attached to.
        element: Ref<Node>,
        /// `sourceBuffers` and `activeSourceBuffers`.
        all: Ref<Object>,
        active: Ref<Object>,
    }
}

const CLOSED: u16 = 0;
const OPEN: u16 = 1;
const ENDED: u16 = 2;
const STATES: [&str; 3] = ["closed", "open", "ended"];

/// How a stream ends: "end of stream", with its error.
enum Ends<'a> {
    Whole,
    Network,
    Decode,
    /// What was appended is none that is taken: "append error".
    Append(&'a str),
}

fn of(mem: &Mem, r: Ref<Object>) -> Ref<Source> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("a MediaSource has its state")
}

/// What a MediaSource is made of, as it stands.
#[derive(Clone, Copy)]
struct Now {
    state: u16,
    duration: f64,
    element: Ref<Node>,
    all: Ref<Object>,
    active: Ref<Object>,
}

fn now(mem: &Mem, r: Ref<Source>) -> Now {
    let of = mem.get(r);
    Now {
        state: of.state,
        duration: of.duration,
        element: of.element,
        all: of.all,
        active: of.active,
    }
}

/// The SourceBuffers of a list.
fn members(mem: &Mem, list: Ref<Object>) -> Vec<Ref<Object>> {
    let all = *mem.get(Row::at(platform::state(mem, list))).cells;
    let all = all.iter(mem).map(Value::as_object);
    all.map(|of| of.expect("a SourceBuffer")).collect()
}

fn has(mem: &mut Mem, list: Ref<Object>, all: &[Ref<Object>]) {
    let all = List::default().extend(mem, all.iter().map(|of| Value::object(*of)));
    let row = Row::at(platform::state(mem, list));
    mem.edit(row).cells = all;
}

/// "Queue a task to fire an event" of the name at the object.
fn fire(interpreter: &Interpreter<'_>, mem: &mut Mem, at: Ref<Object>, kind: &str) {
    let store = interpreter.store;
    let given = [Value::object(at), Value::name(store.name(kind).0)];
    tasks::queue(interpreter, mem, web(store).fire, given);
}

/// What `createObjectURL` gave the address for, if that is a MediaSource.
pub fn at(interpreter: &Interpreter<'_>, mem: &mut Mem, address: &str) -> Option<Ref<Object>> {
    if !address.starts_with("blob:") {
        return None;
    }
    let found = blob::stands_for(interpreter, mem, address)?.as_object()?;
    platform::is_made_as(mem, found, Home::MediaSource).then_some(found)
}

/// §3.15.1 Attaching to a media element, or false for one that has an element.
pub fn attaches(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    element: Ref<Node>,
) -> bool {
    let of = mem.edit(of(mem, r));
    if of.state != CLOSED || !of.element.is_none() {
        return false;
    }
    of.element = element;
    let given = [Value::object(r), Value::int(buffer::OPENS)];
    tasks::queue(interpreter, mem, web(interpreter.store).media_source, given);
    true
}

/// The task of that, if the element has it still.
fn opens(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) {
    let of = mem.edit(of(mem, r));
    if of.element.is_none() || of.state != CLOSED {
        return;
    }
    of.state = OPEN;
    fire(interpreter, mem, r, "sourceopen");
}

/// §3.15.2 Detaching from a media element.
pub fn detaches(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) {
    let of = mem.edit(of(mem, r));
    of.element = Ref::NONE;
    if std::mem::replace(&mut of.state, CLOSED) == CLOSED {
        return;
    }
    (of.duration, of.live) = (f64::NAN, [f64::NAN; 2]);
    let (all, active) = (of.all, of.active);
    for list in [active, all] {
        for of in members(mem, list) {
            buffer::leaves(mem, of);
        }
        has(mem, list, &[]);
        // Once for all of them, and for none too: Chrome 159.
        fire(interpreter, mem, list, "removesourcebuffer");
    }
    fire(interpreter, mem, r, "sourceclose");
}

/// §3.15.6 Duration change: false where a frame begins behind it.
fn lasts(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>, duration: f64) -> bool {
    let of = now(mem, of(mem, r));
    if of.duration == duration {
        return true;
    }
    let mut all = members(mem, of.all).into_iter();
    if all.any(|of| buffer::highest(mem, of) > duration) {
        return false;
    }
    mem.edit(self::of(mem, r)).duration = duration;
    player::lasts(interpreter, mem, of.element, duration);
    true
}

/// §3.15.7 End of stream.
fn ends(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>, how: &Ends<'_>) {
    const EARLY: &str = "DEMUXER_ERROR_COULD_NOT_OPEN: MediaSource endOfStream before demuxer initialization completes (before HAVE_METADATA) is treated as an error. This may also occur as consequence of other MediaSource errors before HAVE_METADATA.";
    /// The codes of a MediaError.
    const NETWORK: i32 = 2;
    const DECODE: i32 = 3;
    const NOT_SUPPORTED: i32 = 4;
    let of = mem.edit(of(mem, r));
    of.state = ENDED;
    let (element, all) = (of.element, of.all);
    fire(interpreter, mem, r, "sourceended");
    let is_known = player::is_known(interpreter, mem, element);
    let (code, why) = match how {
        Ends::Append(why) => (DECODE, format!("CHUNK_DEMUXER_ERROR_APPEND_FAILED: {why}")),
        _ if !is_known => (NOT_SUPPORTED, EARLY.to_owned()),
        Ends::Network => (
            NETWORK,
            "CHUNK_DEMUXER_ERROR_EOS_STATUS_NETWORK_ERROR".to_owned(),
        ),
        Ends::Decode => (
            DECODE,
            "CHUNK_DEMUXER_ERROR_EOS_STATUS_DECODE_ERROR".to_owned(),
        ),
        Ends::Whole => {
            let all = members(mem, all).into_iter();
            let ends = all.filter_map(|of| buffer::ranges(mem, of).last().map(|of| of[1]));
            let end = ends.fold(0.0, f64::max);
            lasts(interpreter, mem, r, end);
            return player::goes_on(interpreter, mem, element);
        }
    };
    let code = if is_known { code } else { NOT_SUPPORTED };
    let why = format!("PipelineStatus::{why}");
    player::breaks(interpreter, mem, element, (code, &why));
}

/// What an append, a removal or a new duration does to a stream that ended.
fn opens_again(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) {
    let of = mem.edit(of(mem, r));
    if of.state == ENDED {
        of.state = OPEN;
        fire(interpreter, mem, r, "sourceopen");
    }
}

/// Where both are.
fn both(one: &[[f64; 2]], other: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let meets = |[a, b]: [f64; 2], [c, d]: [f64; 2]| [a.max(c), b.min(d)];
    let pairs = one.iter().flat_map(|a| other.iter().map(move |b| (*a, *b)));
    let all = pairs.map(|(a, b)| meets(a, b));
    all.filter(|[from, to]| from < to).collect()
}

/// Whether what a media element plays of it has any sound.
pub fn has_sound(mem: &Mem, r: Ref<Object>) -> bool {
    let mut all = members(mem, mem.get(of(mem, r)).active).into_iter();
    all.any(|of| {
        buffer::tracks(mem, of)
            .iter()
            .any(|(is_video, _)| !is_video)
    })
}

/// §10 "buffered" of a media element, in seconds.
pub fn buffered(mem: &Mem, r: Ref<Object>) -> Vec<[f64; 2]> {
    let of = mem.get(of(mem, r));
    let all = members(mem, of.active).into_iter();
    let all = all.map(|of| buffer::ranges(mem, of)).collect();
    meet(all, of.state == ENDED)
}

/// Where all of them are. The last range of each lasts as long as the longest once the stream `is_ended`.
fn meet(mut all: Vec<Vec<[f64; 2]>>, is_ended: bool) -> Vec<[f64; 2]> {
    let ends = all.iter().filter_map(|of| of.last()).map(|of| of[1]);
    let Some(end) = ends.reduce(f64::max) else {
        return Vec::new();
    };
    if is_ended {
        for last in all.iter_mut().filter_map(|of| of.last_mut()) {
            last[1] = end;
        }
    }
    let whole = vec![[0.0, end]];
    all.iter().fold(whole, |left, of| both(&left, of))
}

/// §10 "seekable" of a media element.
pub fn seekable(mem: &Mem, r: Ref<Object>) -> Option<[f64; 2]> {
    let of = mem.get(of(mem, r));
    if of.duration.is_nan() {
        return None;
    }
    if of.duration.is_finite() {
        return Some([0.0, of.duration]);
    }
    let all = buffered(mem, r);
    let all = all.first().zip(all.last()).map(|(a, b)| [a[0], b[1]]);
    match (all, of.live[0].is_nan()) {
        (None, true) => None,
        (Some([_, to]), true) => Some([0.0, to]),
        (None, false) => Some(of.live),
        (Some([from, to]), false) => Some([from.min(of.live[0]), to.max(of.live[1])]),
    }
}

/// How far it can be played from there without another piece, or none where a frame of the place is missing. The ranges of sound decide where there
/// is some, as in Chrome 159, which goes on with its last picture for a while.
pub fn reaches(mem: &Mem, r: Ref<Object>, position: f64) -> Option<f64> {
    /// Chrome's `kSeekToStartFudgeRoom`: a stream that begins so soon behind its beginning is played from there.
    const ROOM: f64 = 1.0;
    let source = mem.get(of(mem, r));
    let is_ended = source.state == ENDED;
    let all = members(mem, source.active).into_iter();
    let all: Vec<_> = all.flat_map(|of| buffer::tracks(mem, of)).collect();
    let has_sound = all.iter().any(|(is_video, _)| !is_video);
    let mut far = (!all.is_empty()).then_some(f64::INFINITY)?;
    for (is_video, ranges) in all {
        let place = ranges.iter().position(|of| position < of[1]);
        let end = match place {
            // Behind the last frame there is nothing to wait for.
            None if is_ended => f64::INFINITY,
            None => return None,
            Some(i) => {
                let [from, to] = ranges[i];
                let is_soon = i == 0 && from < ROOM;
                if from > position && !is_soon {
                    return None;
                }
                let is_last = is_ended && i + 1 == ranges.len();
                if is_last { f64::INFINITY } else { to }
            }
        };
        if !is_video || !has_sound {
            far = far.min(end);
        }
    }
    Some(far)
}

/// §3.5.7 Initialization Segment Received, for the element: once all SourceBuffers have one it knows how long the presentation is and how large its
/// pictures are.
fn begins(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>, duration: f64) {
    let source = of(mem, r);
    let of = now(mem, source);
    let all = members(mem, of.all);
    if of.duration.is_nan() {
        mem.edit(source).duration = duration;
    }
    if all.iter().any(|of| !buffer::is_begun(mem, *of)) {
        return;
    }
    let duration = mem.get(source).duration;
    let size = all.iter().find_map(|of| buffer::size(mem, *of));
    player::knows(interpreter, mem, of.element, size, duration);
}

/// Whether a SourceBuffer waits for a task of its own.
fn is_updating(mem: &Mem, r: Ref<Object>) -> bool {
    let all = members(mem, mem.get(of(mem, r)).all);
    all.iter().any(|of| buffer::is_updating(mem, *of))
}

/// What the type says that a SourceBuffer is to be given, or none for one that is not supported.
fn taken(call: &mut Call<'_, '_>, kind: &str) -> Option<(Container, Vec<Family>)> {
    let decodes = thread(call.interpreter).decodes;
    media_types::taken(kind, decodes)
}

/// The object's state, if it is open.
fn open(call: &mut Call<'_, '_>) -> Result<(Ref<Object>, Ref<Source>), Stop> {
    let r = call.this_node();
    let source = of(call.mem, r);
    if call.mem.get(source).state != OPEN {
        let why = "The MediaSource's readyState is not 'open'.";
        return Err(exception::throw(call, "InvalidStateError", why));
    }
    Ok((r, source))
}

/// The same, if none of its SourceBuffers waits.
fn still(call: &mut Call<'_, '_>) -> Result<Ref<Object>, Stop> {
    let (r, _) = open(call)?;
    if is_updating(call.mem, r) {
        let why =
            "The 'updating' attribute is true on one or more of this MediaSource's SourceBuffers.";
        return Err(exception::throw(call, "InvalidStateError", why));
    }
    Ok(r)
}

/// A number as a page writes it.
fn shown(call: &mut Call<'_, '_>, of: f64) -> String {
    let text = call.interpreter.show(call.mem, Value::number(of));
    text.to_string()
}

fn get(call: &Call<'_, '_>) -> Now {
    now(call.mem, of(call.mem, call.this_node()))
}

pub const MEDIA_SOURCE: &[Built] = &[
    does(NEW, |call| {
        let mut list = || {
            let row = Row::value(Row::of(call.mem, List::default()));
            platform::make(call.interpreter, call.mem, Home::SourceBufferList, row)
        };
        let (all, active) = (list(), list());
        let (r, new) = call.mem.make::<Source>(0);
        (new.all, new.active) = (all, active);
        (new.duration, new.live) = (f64::NAN, [f64::NAN; 2]);
        let state = Value::handle::<{ tag::STATE }, _>(r);
        let me = platform::make(call.interpreter, call.mem, Home::MediaSource, state);
        platform::made(call, me)
    }),
    does("static isTypeSupported", |call| {
        let kind = text::whole(call.store(), call.mem, call.given(0)).to_string();
        Ok(Value::boolean(taken(call, &kind).is_some()))
    }),
    does("sourceBuffers", |call| Ok(Value::object(get(call).all))),
    does("activeSourceBuffers", |call| {
        Ok(Value::object(get(call).active))
    }),
    does("readyState", |call| {
        let state = STATES[usize::from(get(call).state)];
        Ok(Value::name(call.store().name(state).0))
    }),
    attribute(
        "duration",
        |call| Ok(Value::number(get(call).duration)),
        |call| {
            let duration = call.given(0).as_number().expect("a double");
            if duration.is_nan() {
                return Err(type_error(call, "The duration is not a number."));
            }
            if duration < 0.0 {
                let duration = shown(call, duration);
                let why = format!(
                    "The duration provided ({duration}) is less than the minimum bound (0)."
                );
                return Err(type_error(call, &why));
            }
            let r = still(call)?;
            if !lasts(call.interpreter, call.mem, r, duration) {
                let why = "Setting duration below highest presentation timestamp of any buffered coded frames is disallowed. Instead, first do asynchronous remove(newDuration, oldDuration) on all sourceBuffers, where newDuration < oldDuration.";
                return Err(exception::throw(call, "InvalidStateError", why));
            }
            Ok(Value::UNDEFINED)
        },
    ),
    does("addSourceBuffer", |call| {
        let given = text::whole(call.store(), call.mem, call.given(0)).to_string();
        if given.is_empty() {
            return Err(type_error(call, "The type provided is empty"));
        }
        let Some(kinds) = taken(call, &given) else {
            let why = format!("The type provided ('{given}') is unsupported.");
            return Err(exception::throw(call, "NotSupportedError", &why));
        };
        let (r, source) = open(call)?;
        let source = now(call.mem, source);
        if player::is_known(call.interpreter, call.mem, source.element) {
            let why = "This MediaSource has reached the limit of SourceBuffer objects it can handle. No additional SourceBuffer objects may be added.";
            return Err(exception::throw(call, "QuotaExceededError", why));
        }
        let new = buffer::make(call.interpreter, call.mem, r, (kinds.0, &kinds.1));
        let mut all = members(call.mem, source.all);
        all.push(new);
        has(call.mem, source.all, &all);
        fire(call.interpreter, call.mem, source.all, "addsourcebuffer");
        Ok(Value::object(new))
    }),
    does("removeSourceBuffer", |call| {
        let (r, gone) = (call.this_node(), call.given_node(0));
        let source = now(call.mem, of(call.mem, r));
        if !members(call.mem, source.all).contains(&gone) {
            let why = "The SourceBuffer provided is not contained in this MediaSource.";
            return Err(exception::throw(call, "NotFoundError", why));
        }
        buffer::stops(call.interpreter, call.mem, gone);
        for list in [source.active, source.all] {
            let mut all = members(call.mem, list);
            if let Some(place) = all.iter().position(|of| *of == gone) {
                all.remove(place);
                has(call.mem, list, &all);
                fire(call.interpreter, call.mem, list, "removesourcebuffer");
            }
        }
        buffer::leaves(call.mem, gone);
        player::goes_on(call.interpreter, call.mem, source.element);
        Ok(Value::UNDEFINED)
    }),
    does("endOfStream", |call| {
        let r = still(call)?;
        let how = match call.given(0) {
            Value::HOLE => Ends::Whole,
            how if how == Value::name(call.store().name("network").0) => Ends::Network,
            _ => Ends::Decode,
        };
        ends(call.interpreter, call.mem, r, &how);
        Ok(Value::UNDEFINED)
    }),
    does("setLiveSeekableRange", |call| {
        let (_, source) = open(call)?;
        let [from, to] = [0, 1].map(|i| call.given(i).as_number().expect("a double"));
        if from < 0.0 || from > to {
            let [from, to] = [from, to].map(|at| shown(call, at));
            let why = format!("The start value provided ({from}) is outside the range [0, {to}].");
            return Err(type_error(call, &why));
        }
        call.mem.edit(source).live = [from, to];
        Ok(Value::UNDEFINED)
    }),
    does("clearLiveSeekableRange", |call| {
        let (_, source) = open(call)?;
        call.mem.edit(source).live = [f64::NAN; 2];
        Ok(Value::UNDEFINED)
    }),
];

pub const LIST: &[Built] = &[does("length", |call| {
    let count = blob::count(call.mem, call.this_node());
    Ok(Value::number(count.into()))
})];
