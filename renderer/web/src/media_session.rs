//! Media Session Standard §7 The MediaSession interface, §8 The MediaMetadata interface and §9 The ChapterInformation interface.
//!
//! Residual. Not covered: the handlers of the actions, which nobody calls, and what the page says of its media, which nobody is shown. The
//! next diff builds: the keys of the keyboard for media as acts of the person and of the solver, which run the handler of theirs. Absence
//! shows as: a "next" key that does nothing.

use crate::address::{self, Resolved};
use crate::browser;
use crate::given::Given;
use crate::member::{Built, NEW, attribute, does, type_error};
use crate::platform;
use crate::window;
use renderer_heap::{List, Mem, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::text;

fn row(mem: &mut Mem, cells: impl IntoIterator<Item = Value>) -> Value {
    let cells: Vec<Value> = cells.into_iter().collect();
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

fn cells(mem: &Mem, row: Value) -> Vec<Value> {
    mem.get(Row::at(row)).cells.iter(mem).collect()
}

/// A part of what the object keeps in a row.
fn part<const AT: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let state = platform::state(call.mem, call.this_node());
    let part = call.mem.get(Row::at(state)).cells.get(call.mem, AT);
    Ok(part.expect("a row has each of its parts"))
}

fn set_part<const AT: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (state, given) = (platform::state(call.mem, call.this_node()), call.given(0));
    let cells = *call.mem.get(Row::at(state)).cells;
    cells.set(call.mem, AT, given);
    Ok(Value::UNDEFINED)
}

fn frozen(call: &mut Call<'_, '_>, all: Vec<Value>) -> Value {
    let all = List::default().extend(call.mem, all);
    let array = call.interpreter.array(call.mem, all);
    let r = array.as_object().expect("an array");
    call.interpreter.restrict(call.mem, r, true);
    array
}

pub const NAVIGATOR: &[Built] = &[does("mediaSession", |call| {
    let session = platform::same(call, "mediaSession", Home::MediaSession)?;
    let r = session.as_object().expect("an object");
    if platform::state(call.mem, r) == Value::HOLE {
        let none = Value::name(call.interpreter.store.name("none").0);
        let state = row(call.mem, [Value::NULL, none]);
        platform::set(call.mem, r, Home::MediaSession, state);
    }
    Ok(session)
})];

fn done(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let promise = call.interpreter.new_promise(call.mem);
    call.interpreter.fulfil(call.mem, promise, Value::UNDEFINED);
    Ok(promise)
}

pub const SESSION: &[Built] = &[
    attribute("metadata", part::<0>, set_part::<0>),
    attribute("playbackState", part::<1>, set_part::<1>),
    does("setActionHandler", |_| Ok(Value::UNDEFINED)),
    // `duration`, `playbackRate` and `position`.
    does("setPositionState", |call| {
        let state = [0, 1, 2].map(|i| call.given_field(0, i).as_number());
        let why = match state {
            [None, None, None] => return Ok(Value::UNDEFINED),
            [None, ..] => "The duration must be provided.",
            [Some(duration), ..] if duration.is_nan() => "The provided duration cannot be NaN.",
            [Some(duration), ..] if duration < 0.0 => {
                "The provided duration cannot be less than zero."
            }
            [.., Some(position)] if position < 0.0 => {
                "The provided position cannot be less than zero."
            }
            [Some(duration), _, Some(position)] if position > duration => {
                "The provided position cannot be greater than the duration."
            }
            [_, Some(0.0), _] => "The provided playbackRate cannot be equal to zero.",
            _ => return Ok(Value::UNDEFINED),
        };
        Err(type_error(call, why))
    }),
    does("setMicrophoneActive", done),
    does("setCameraActive", done),
];

/// "Convert artwork": the images with their addresses resolved, a row of `sizes`, `src` and `type` each.
fn images(call: &mut Call<'_, '_>, given: Value) -> Result<Value, Stop> {
    let document = window::document(call.interpreter, call.mem);
    let mut all = Vec::new();
    for image in cells(call.mem, given) {
        let mut parts = cells(call.mem, image);
        let found = address::resolve(call.interpreter, call.mem, document, parts[1]);
        let Resolved::Is(to) = found else {
            let given = text::whole(call.interpreter.store, call.mem, parts[1]);
            let why = format!("'{given}' can't be resolved to a valid URL.");
            return Err(type_error(call, &why));
        };
        parts[1] = to;
        all.push(row(call.mem, parts));
    }
    Ok(row(call.mem, all))
}

/// The images as a script gets them.
fn shown(call: &mut Call<'_, '_>, images: Value) -> Value {
    let mut shown = Vec::new();
    for image in cells(call.mem, images) {
        let parts = cells(call.mem, image);
        let named = ["sizes", "src", "type"].into_iter().zip(parts);
        let object = browser::object(call.interpreter, call.mem, named);
        let r = object.as_object().expect("just made");
        call.interpreter.restrict(call.mem, r, true);
        shown.push(object);
    }
    frozen(call, shown)
}

/// The places of what a MediaMetadata keeps, in the order of its dictionary.
const ALBUM: u32 = 0;
const ARTIST: u32 = 1;
const ARTWORK: u32 = 2;
const CHAPTERS: u32 = 3;
const TITLE: u32 = 4;

pub const METADATA: &[Built] = &[
    does(NEW, |call| {
        let mut parts = cells(call.mem, call.given(0));
        parts[ARTWORK as usize] = images(call, parts[ARTWORK as usize])?;
        let mut chapters = Vec::new();
        for chapter in cells(call.mem, parts[CHAPTERS as usize]) {
            // `artwork`, `startTime` and `title`.
            let mut parts = cells(call.mem, chapter);
            parts[0] = images(call, parts[0])?;
            let state = row(call.mem, parts);
            let home = Home::ChapterInformation;
            let chapter = platform::make(call.interpreter, call.mem, home, state);
            chapters.push(Value::object(chapter));
        }
        parts[CHAPTERS as usize] = row(call.mem, chapters);
        let state = row(call.mem, parts);
        let r = platform::make(call.interpreter, call.mem, Home::MediaMetadata, state);
        platform::made(call, r)
    }),
    attribute("title", part::<TITLE>, set_part::<TITLE>),
    attribute("artist", part::<ARTIST>, set_part::<ARTIST>),
    attribute("album", part::<ALBUM>, set_part::<ALBUM>),
    // Chrome 159 makes another array each time that one of these is asked for.
    attribute(
        "artwork",
        |call| {
            let images = part::<ARTWORK>(call)?;
            Ok(shown(call, images))
        },
        |call| {
            let images = images(call, call.given(0))?;
            let state = platform::state(call.mem, call.this_node());
            let cells = *call.mem.get(Row::at(state)).cells;
            cells.set(call.mem, ARTWORK, images);
            Ok(Value::UNDEFINED)
        },
    ),
    does("chapterInfo", |call| {
        let chapters = part::<CHAPTERS>(call)?;
        let chapters = cells(call.mem, chapters);
        Ok(frozen(call, chapters))
    }),
];

pub const CHAPTER: &[Built] = &[
    does("artwork", |call| {
        let images = part::<0>(call)?;
        Ok(shown(call, images))
    }),
    does("startTime", part::<1>),
    does("title", part::<2>),
];
