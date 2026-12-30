//! cssom-view-1 §4.2 The MediaQueryList Interface.
//!
//! A path that solves asks which colour scheme the person prefers by a source, `SCHEME`, where the answer to a query turns by that.
//!
//! Residual. Not covered: the other features as such sources, and the scheme for a document in a frame of the page's own renderer. The next diff builds:
//! a source for each feature that a query of the page turns by. Absence shows as: a page for narrow windows is met in the wide one.

use crate::given::Given;
use crate::member::{Built, does, steps};
use crate::style::tokenized;
use crate::url_record::answer;
use crate::visit::Window;
use crate::{event, frames, platform, rendering, target, window};
use renderer_base::Text;
use renderer_base::hash::Seeded;
use renderer_content::code::Compare;
use renderer_css::media::{Machine, Media};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Machine as Runs, Next, OWN, Step};
use renderer_js::map::Map;
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::store::Name;
use renderer_js::text;
use renderer_js::unknown::Question;
use std::cell::RefCell;
use std::collections::HashMap;

pub fn machine(window: Window) -> Machine {
    Machine {
        viewport: window.viewport(),
        screen: window.screen.map(f64::from),
        scale: window.zoom,
        color: 8.0,
        words: {
            let dark = window.prefers_dark;
            let dark = dark.then_some(("prefers-color-scheme", "dark"));
            let full = window.is_full.then_some(("display-mode", "fullscreen"));
            dark.into_iter().chain(full).collect()
        },
    }
}

thread_local! {
    /// Which queries match on the machine that was asked last: a frame asks all that a page listens to.
    static ANSWERS: RefCell<(Option<Machine>, HashMap<Text, bool, Seeded>)> = RefCell::default();
}

/// So many are remembered.
const MOST: usize = 256;

/// Whether a list of queries matches.
pub fn matches(interpreter: &Interpreter<'_>, mem: &Mem, text: &Text) -> bool {
    let store = interpreter.store;
    let now = Some(machine(window::sizes(interpreter, mem)));
    ANSWERS.with_borrow_mut(|(of, known)| {
        if *of != now || known.len() >= MOST {
            known.clear();
            *of = now;
        }
        let matches = || {
            let media = tokenized(text, |text| Media::read(store, text, 0..text.end()));
            media.matches(of.as_ref().expect("it was just put there"))
        };
        *known.entry(text.clone()).or_insert_with(matches)
    })
}

/// The cells of a MediaQueryList's `Row`: its text, and what its listeners know its answer to be.
const TEXT: u32 = 0;
const KNOWN: u32 = 1;

/// Whether the list matches now.
fn holds(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Object>) -> bool {
    let text = text::whole(interpreter.store, mem, kept(mem, r, TEXT));
    matches(interpreter, mem, &text)
}

/// Something listens at the object for this from now on: a list that is to say when it matches no more is looked at as the window
/// changes.
pub fn heeds(interpreter: &Interpreter<'_>, mem: &mut Mem, target: Ref<Object>, kind: Name) {
    let store = interpreter.store;
    let is_list = platform::interface_of(store, mem, target) == Some(Home::MediaQueryList);
    if !is_list || kind != store.name("change") {
        return;
    }
    let frames = rendering::of(interpreter, mem);
    let all = match mem.get(frames).queries.some() {
        Some(all) => all,
        None => {
            let new = Map::new(mem);
            mem.edit(frames).queries = new;
            new
        }
    };
    let list = Value::object(target);
    if Map::find(store, mem, all, list).is_none() {
        Map::add(store, mem, all, list, Value::HOLE, Value::HOLE);
    }
}

/// §4.2 "evaluate media queries and report changes": the event for the first list from the position `from` on whose answer is another
/// than its listeners know, and the position behind it. One that nothing listens at any more is let go of.
pub fn turned(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    from: u32,
) -> Option<(u32, Ref<Object>, Ref<Object>)> {
    let store = interpreter.store;
    let all = mem.get(rendering::of(interpreter, mem)).queries.some()?;
    let change = store.name("change");
    for at in from..mem.get(all).end() {
        let Some(entry) = Map::entry(mem, all, at) else {
            continue;
        };
        let list = entry.key.as_object().expect("it was put there");
        if !target::has(interpreter, mem, list, change) {
            Map::remove(store, mem, all, at);
            continue;
        }
        let now = Value::boolean(holds(interpreter, mem, list));
        if kept(mem, list, KNOWN) == now {
            continue;
        }
        let state = Row::at(platform::state(mem, list));
        mem.get(state).cells.set(mem, KNOWN, now);
        let given = [("media", kept(mem, list, TEXT)), ("matches", now)];
        let home = Home::MediaQueryListEvent;
        let event = event::create(interpreter, mem, home, "change", 0, &given);
        return Some((at + 1, event, list));
    }
    None
}

/// The source of what the person prefers, and what it holds.
pub const SCHEME: &str = "colour scheme that the person prefers";
const SCHEMES: [&str; 2] = ["light", "dark"];

/// Whether the answer turns by that in a document that says it itself.
fn turns(s: &mut Step<'_, '_>, media: &Media) -> bool {
    let sizes = window::sizes(s.interpreter, s.mem);
    let answer = |prefers_dark| {
        media.matches(&machine(Window {
            prefers_dark,
            ..sizes
        }))
    };
    let solves = !crate::member::thread(s.interpreter).has_person;
    solves && frames::is_top(s.interpreter, s.mem) && answer(true) != answer(false)
}

/// A frame is as large as its container is now.
pub const WINDOW: &[Built] = &[steps("matchMedia", 0, |s| {
    const SAID: usize = OWN;
    const ASKED: i32 = 1;
    const MAKES: i32 = 2;
    if s.stage() == ASKED {
        let dark = Value::name(s.interpreter.store.name(SCHEMES[1]).0);
        let is_dark = Question::Compare(Compare::StrictEqual, s.at(SAID), dark);
        let is_dark = need!(answer(s, is_dark));
        window::prefers(s.interpreter, s.mem, is_dark);
        return s.to(MAKES);
    }
    need!(frames::measures(s));
    let store = s.interpreter.store;
    let text = text::whole(store, s.mem, s.given(0));
    let media = tokenized(&text, |text| Media::read(store, text, 0..text.end()));
    if s.stage() == 0 && turns(s, &media) {
        let prefers_dark = window::sizes(s.interpreter, s.mem).prefers_dark;
        let given = [SCHEME, SCHEMES[usize::from(prefers_dark)]];
        let given = given.map(|of| Value::name(store.name(of).0));
        return s.run(Runs::ReadSource, given, SAID, ASKED);
    }
    let (text, matches) = (
        media.text(),
        media.matches(&machine(window::sizes(s.interpreter, s.mem))),
    );
    let text = text::of_str(s.mem, &text);
    let state = List::default().extend(s.mem, [text, Value::boolean(matches)]);
    let state = Row::value(Row::of(s.mem, state));
    let r = platform::make(s.interpreter, s.mem, Home::MediaQueryList, state);
    Next::Return(Value::object(r))
})];

pub const LIST: &[Built] = &[
    does("media", |call| Ok(kept(call.mem, call.this_node(), TEXT))),
    steps("matches", 0, |s| {
        need!(frames::measures(s));
        let holds = holds(s.interpreter, s.mem, s.this_node());
        Next::Return(Value::boolean(holds))
    }),
    does("addListener", |call| {
        let (this, change) = (call.this_node(), call.store().name("change"));
        heeds(call.interpreter, call.mem, this, change);
        target::listen(call.interpreter, call.mem, this, change, call.arguments[0]);
        Ok(Value::UNDEFINED)
    }),
    does("removeListener", |call| {
        let (this, change) = (call.this_node(), call.store().name("change"));
        target::unlisten(call.interpreter, call.mem, this, change, call.arguments[0]);
        Ok(Value::UNDEFINED)
    }),
];

fn kept(mem: &Mem, r: Ref<Object>, cell: u32) -> Value {
    let state = Row::at(platform::state(mem, r));
    let cells = *mem.get(state).cells;
    cells.get(mem, cell).expect("a text and an answer")
}
