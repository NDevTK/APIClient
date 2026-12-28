//! Clipboard API and events: `copy`, `cut` and `paste` for what the person does with the keys, as Blink's ClipboardCommands, and what
//! scripts have of the clipboard (§7 Asynchronous Clipboard API). The text goes to the system by who runs the page and comes from there
//! with the person's paste alone, so no path but theirs has any of it.
//!
//! Residual. Not covered: images and files, `read` and `write` of `navigator.clipboard`, and reading for a script, which Chrome asks the person
//! about. The next diffs build: ClipboardItem; and that question. Absence shows as: an image that is pasted into nothing.

use crate::data_transfer;
use crate::editing::edits::{self, Kind};
use crate::editing::frame_selection;
use crate::editing::steps::Place;
use crate::event;
use crate::exception;
use crate::given::GivenText;
use crate::inner_text::For;
use crate::member::{Built, does, web};
use crate::state::States;
use crate::target::OUTSIDE;
use crate::typing::Write;
use crate::visit::{Clip, Happened, happened};
use crate::{document, pace, page_focus, permissions_policy, platform, tasks, window};
use csp::permissions::{Feature, To};
use renderer_dom::Tree;
use renderer_dom::focus as kept;
use renderer_dom::node::Node;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Early, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::Store;
use renderer_js::text;

const PLAIN: &str = "text/plain";
const HTML: &str = "text/html";

/// The most bytes of a text that goes to the system or comes from there, and of markup: those of the messages for it.
const MOST: usize = 1 << 20;
const MOST_MARKUP: usize = 1 << 22;

/// What the events are fired at: §8.1.1 "fire a clipboard event", the element that the selection begins in, or the one with the focus.
/// By a script it is the body where nothing is selected.
fn target(s: &mut Step<'_, '_>, by_script: bool) -> Early<Ref<Node>> {
    let page = window::document(s.interpreter, s.mem);
    let state = frame_selection::of_page(s.interpreter, s.mem);
    let start = match frame_selection::places(s.interpreter, s.mem, state) {
        Some(poles) => {
            let [one, other] = frame_selection::adjusted(s, poles)?;
            let is_back = frame_selection::order(s.mem, one, other).is_gt();
            Some(if is_back { other } else { one })
        }
        None => None,
    };
    let of = match start {
        Some(Place::Field(field, _)) => Some(field),
        Some(Place::Tree((r, _))) if s.mem.get(r).is_a(renderer_dom::Kind::Text) => {
            s.mem.get(r).parent().some()
        }
        Some(Place::Tree((r, _))) => Some(r),
        None => None,
    };
    let own = || {
        let focused = kept::focused(s.mem, page).filter(|_| !by_script);
        focused.or_else(|| document::body(s.mem, page).some())
    };
    Ok(of.or_else(own).unwrap_or(page))
}

/// A ClipboardEvent with a DataTransfer, which has this. The event and the DataTransfer.
fn event(s: &mut Step<'_, '_>, kind: &str, clip: &Clip) -> [Value; 2] {
    let texts = [(PLAIN, &clip.text), (HTML, &clip.html)];
    let texts = texts.map(|(kind, text)| Some((kind, text.as_deref()?)));
    let texts: Vec<_> = texts.into_iter().flatten().collect();
    let data = Value::object(data_transfer::with(s.interpreter, s.mem, &texts));
    let flags = event::flag::BUBBLES | event::flag::CANCELABLE | event::flag::COMPOSED;
    let given = [("clipboardData", data)];
    let home = Home::ClipboardEvent;
    let new = event::create(s.interpreter, s.mem, home, kind, flags, &given);
    [Value::object(new), data]
}

/// Has the system have this. A form that is too long for it is left out.
fn puts(interpreter: &mut Interpreter<'_>, mem: &Mem, clip: Clip) {
    let clip = Clip {
        text: clip.text.filter(|text| text.len() <= MOST),
        html: clip
            .html
            .filter(|html| !html.is_empty() && html.len() <= MOST_MARKUP),
        part: None,
    };
    if clip != Clip::default() {
        happened(interpreter, mem, || Happened::Copies(clip));
    }
}

/// The field that the keys go to, if they write in it.
fn open_field(s: &Step<'_, '_>, at: Ref<Node>) -> Option<Ref<Node>> {
    let states = States {
        store: s.interpreter.store,
        mem: s.mem,
    };
    crate::typing::is_open(states, at).then_some(at)
}

/// Whether a script may have the clipboard have something: Blink's CanWriteClipboard. The host asks the same of its own record.
fn may_write(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    window::is_active(interpreter, mem) && page_focus::has(interpreter, mem)
}

/// Whether there is something to copy, or to cut: Blink's CanCopy and CanCut.
fn has_some(s: &Step<'_, '_>, at: Ref<Node>, is_cut: bool) -> bool {
    let (interpreter, mem) = (&*s.interpreter, &*s.mem);
    let states = States {
        store: interpreter.store,
        mem,
    };
    let is_range = frame_selection::found(interpreter, mem)
        .is_some_and(|state| frame_selection::is_range(interpreter, mem, state));
    is_range
        && !states.is_input(at, &["password"])
        && (!is_cut || edits::host(interpreter, mem).is_some() || open_field(s, at).is_some())
}

/// Fires `beforecopy` or `beforecut`, or `copy` or `cut`, at an element. The DataTransfer of it.
fn tells(s: &mut Step<'_, '_>, name: &str, at: Ref<Node>, into: usize, then: i32) -> (Value, Next) {
    let [event, data] = event(s, name, &Clip::default());
    let given = [event, Value::object(at), Value::int(OUTSIDE)];
    let dispatch = web(s.interpreter.store).dispatch;
    (data, s.run(dispatch, given, into, then))
}

/// `queryCommandEnabled` of the two: a listener that takes the first event says yes, as nothing else tells that it would copy something.
pub fn asks(s: &mut Step<'_, '_>, is_cut: bool) -> Next {
    const GOT: usize = OWN;
    const AT: usize = OWN + 1;
    if s.stage() == 0 {
        if !may_write(s.interpreter, s.mem) {
            return Next::Return(Value::FALSE);
        }
        let at = need!(target(s, true));
        let states = States {
            store: s.interpreter.store,
            mem: s.mem,
        };
        if states.is_input(at, &["password"]) {
            return Next::Return(Value::FALSE);
        }
        s.set(AT, Value::object(at));
        let name = if is_cut { "beforecut" } else { "beforecopy" };
        return tells(s, name, at, GOT, 1).1;
    }
    let is_on = s.at(GOT) == Value::FALSE || has_some(s, s.object(AT), is_cut);
    Next::Return(Value::boolean(is_on))
}

/// The commands Copy and Cut: `A` says whether it is the second, and `B` whether a script asks for it, who is told whether it may.
pub fn copies(s: &mut Step<'_, '_>) -> Next {
    const AT: usize = OWN;
    const DATA: usize = OWN + 1;
    const GOT: usize = OWN + 2;
    const TOLD: i32 = 1;
    const DELETES: i32 = 2;
    const DONE: i32 = 3;
    const BEGINS: i32 = 4;
    const WROTE: i32 = 5;
    let (is_cut, by_script) = (s.at(A) == Value::TRUE, s.at(B) == Value::TRUE);
    let done = Next::Return(Value::TRUE);
    let store: &Store = s.interpreter.store;
    let dispatch = web(store).dispatch;
    match s.stage() {
        0 if by_script && !may_write(s.interpreter, s.mem) => Next::Return(Value::FALSE),
        0 => {
            let at = need!(target(s, by_script));
            // What is secret is not copied, and nobody hears of that.
            if (States { store, mem: s.mem }).is_input(at, &["password"]) {
                return done;
            }
            // What a listener says of this one tells whether the command is enabled, and it is done where it is not as well.
            let name = if is_cut { "beforecut" } else { "beforecopy" };
            tells(s, name, at, GOT, BEGINS).1
        }
        BEGINS => {
            let at = need!(target(s, by_script));
            let (data, next) = tells(s, if is_cut { "cut" } else { "copy" }, at, GOT, TOLD);
            s.set(AT, Value::object(at));
            s.set(DATA, data);
            next
        }
        // The page says itself what is copied.
        TOLD if s.at(GOT) == Value::FALSE => {
            let data = s.object(DATA);
            let has = |kind| data_transfer::text_of(store, s.mem, data, kind);
            let clip = Clip {
                text: has(PLAIN),
                html: has(HTML),
                part: None,
            };
            puts(s.interpreter, s.mem, clip);
            done
        }
        TOLD => {
            let state = frame_selection::of_page(s.interpreter, s.mem);
            let at = s.object(AT);
            if !frame_selection::is_range(s.interpreter, s.mem, state) {
                return done;
            }
            let is_host = edits::host(s.interpreter, s.mem).is_some();
            if is_cut && !is_host && open_field(s, at).is_none() {
                return done;
            }
            // A field has a text alone.
            let ends = frame_selection::in_order(s.interpreter, s.mem, state);
            let ends = ends.expect("it is a range");
            let [Place::Tree(start), Place::Tree(end)] = ends else {
                s.set(GOT, Value::NULL);
                return s.to(WROTE);
            };
            let ends = [start, end].map(|(r, at)| [Value::object(r), Value::int(at as i32)]);
            let [[start, from], [end, to]] = ends;
            s.run(web(store).styled_markup, [start, from, end, to], GOT, WROTE)
        }
        WROTE => {
            let state = frame_selection::of_page(s.interpreter, s.mem);
            let at = s.object(AT);
            let is_host = edits::host(s.interpreter, s.mem).is_some();
            let units = need!(frame_selection::text(s, state, For::Copy));
            let text = String::from_utf16_lossy(&units).replace('\u{A0}', " ");
            let html = Some(s.at(GOT)).filter(|of| text::is_text(*of));
            let html = html.map(|of| text::whole(store, s.mem, of).to_string());
            // Something that has no letters is there as markup alone.
            let html = html.filter(|html| !html.is_empty());
            let clip = Clip {
                text: (!text.is_empty()).then_some(text),
                html,
                part: None,
            };
            puts(s.interpreter, s.mem, clip);
            match is_cut {
                true if is_host => edit(s, Kind::Cut, Value::HOLE, by_script),
                // No `beforeinput` tells of what a script does.
                true if by_script => s.to(DELETES),
                true => {
                    let write = Write::cut(States { store, mem: s.mem }, at);
                    let event = write.event(s, "beforeinput", event::flag::CANCELABLE);
                    let given = [event, Value::object(at), Value::int(OUTSIDE)];
                    s.run(dispatch, given, GOT, DELETES)
                }
                false => done,
            }
        }
        DELETES if s.at(GOT) == Value::FALSE => done,
        DELETES => {
            // The listener may have made it one that is not written in.
            let Some(at) = open_field(s, s.object(AT)) else {
                return done;
            };
            let write = Write::cut(States { store, mem: s.mem }, at);
            writes(s, write, at, GOT, DONE)
        }
        _ => done,
    }
}

/// Has a command go on in the host that the selection is in.
fn edit(s: &mut Step<'_, '_>, kind: Kind, given: Value, by_script: bool) -> Next {
    let given = [Value::int(kind as i32), given, Value::boolean(by_script)];
    s.run_last(web(s.interpreter.store).does_edit, given)
}

/// Writes in a field, and tells of it.
fn writes(s: &mut Step<'_, '_>, mut write: Write, at: Ref<Node>, into: usize, then: i32) -> Next {
    write.goes_into(s.interpreter, s.mem, at);
    write.says_written();
    let event = write.event(s, "input", 0);
    let given = [event, Value::object(at), Value::int(OUTSIDE)];
    s.run(web(s.interpreter.store).dispatch, given, into, then)
}

/// The person pastes this, which the document that has the focus gets.
pub fn queue_paste(interpreter: &mut Interpreter<'_>, mem: &mut Mem, clip: &Clip) {
    let forms = [&clip.text, &clip.html].map(|form| {
        let form = form.as_deref();
        form.map_or(Value::NULL, |form| text::of_str(mem, form))
    });
    let part = clip.part.map_or([Value::HOLE; 2], |part| {
        part.map(|at| Value::number(at.into()))
    });
    let given = [forms[0], forms[1], part[0], part[1]];
    page_focus::in_focused(interpreter, mem, |interpreter, mem| {
        tasks::queue_of_person(interpreter, mem, web(interpreter.store).pastes, given);
        pace::is_awaited(interpreter, mem);
    });
}

/// The command Paste, with the text in `A` and the markup in `B`, or null for what there is none of. `C` and `D`: which part of the markup is
/// meant, or holes for all of it.
pub fn pastes(s: &mut Step<'_, '_>) -> Next {
    const AT: usize = OWN;
    const GOT: usize = OWN + 1;
    const TOLD: i32 = 1;
    const WRITES: i32 = 2;
    const DONE: i32 = 3;
    const CLEANED: i32 = 4;
    let store: &Store = s.interpreter.store;
    let dispatch = web(store).dispatch;
    let done = Next::Return(Value::UNDEFINED);
    let form = |s: &Step<'_, '_>, cell| {
        let of = Some(s.at(cell)).filter(|of| text::is_text(*of))?;
        Some(text::whole(store, s.mem, of).to_string())
    };
    let clip = Clip {
        text: form(s, A),
        html: form(s, B),
        part: None,
    };
    let said = clip.text.clone().unwrap_or_default();
    let write = |s: &Step<'_, '_>, at: Ref<Node>| {
        let at = open_field(s, at)?;
        let states = States {
            store: s.interpreter.store,
            mem: s.mem,
        };
        Some((Write::pasted(states, at, &said), at))
    };
    match s.stage() {
        0 => {
            window::touches(s.interpreter, s.mem);
            let at = need!(target(s, false));
            s.set(AT, Value::object(at));
            let [event, _] = event(s, "paste", &clip);
            let given = [event, Value::object(at), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, TOLD)
        }
        TOLD | WRITES if s.at(GOT) == Value::FALSE => done,
        stage @ (TOLD | WRITES) => {
            let Some((write, at)) = write(s, s.object(AT)) else {
                let Some(host) = edits::host(s.interpreter, s.mem) else {
                    return done;
                };
                // A host of texts alone has the text.
                let is_plain = edits::is_plain(States { store, mem: s.mem }, host);
                if is_plain || clip.html.is_none() {
                    s.set(GOT, Value::NULL);
                    return s.to(CLEANED);
                }
                let given = [s.at(B), s.at(C), s.at(D)];
                return s.run(web(store).sanitizes, given, GOT, CLEANED);
            };
            if stage == WRITES {
                return writes(s, write, at, GOT, DONE);
            }
            let event = write.event(s, "beforeinput", event::flag::CANCELABLE);
            let given = [event, Value::object(at), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, WRITES)
        }
        // What the page hears of is as it came, and what goes into it is what is left of that.
        CLEANED => {
            let given = [s.at(A), s.at(B), s.at(GOT)];
            let given = List::default().extend(s.mem, given);
            let given = Row::value(Row::of(s.mem, given));
            edit(s, Kind::Paste, given, false)
        }
        _ => done,
    }
}

pub const NAVIGATOR: &[Built] = &[does("clipboard", |call| {
    platform::same(call, "clipboard", Home::Clipboard)
})];

/// Clipboard API and events §9.1 "check clipboard read permission" and "check clipboard write permission": why this member of `Clipboard`, which is
/// for this feature, is refused at once, if it is. As in Chrome 159 the focus comes before the policy.
fn why_not(call: &Call<'_, '_>, feature: &str) -> Option<&'static str> {
    if !page_focus::has(call.interpreter, call.mem) {
        return Some("Document is not focused.");
    }
    let feature = Feature::named(feature).expect("Chrome has it");
    let is_blocked = !permissions_policy::own(call.interpreter, call.mem).allows(feature, To::Own);
    is_blocked.then_some(
        "The Clipboard API has been blocked because of a permissions policy applied to the current document. See https://crbug.com/414348233 for more details.",
    )
}

fn refused(call: &mut Call<'_, '_>, promise: Value, (member, why): (&str, &str)) {
    let said = format!("Failed to execute '{member}' on 'Clipboard': {why}");
    let error = exception::object(call.interpreter, call.mem, "NotAllowedError", &said);
    call.interpreter
        .reject(call.mem, promise, Value::object(error));
}

pub const CLIPBOARD: &[Built] = &[
    does("writeText", |call| {
        let promise = call.interpreter.new_promise(call.mem);
        let said = call.text_of(0).expect("it was converted").to_string();
        let is_active = window::is_active(call.interpreter, call.mem);
        let denied = (!is_active).then_some("Write permission denied.");
        if let Some(why) = why_not(call, "clipboard-write").or(denied) {
            refused(call, promise, ("writeText", why));
        } else {
            let clip = Clip {
                text: Some(said),
                html: None,
                part: None,
            };
            puts(call.interpreter, call.mem, clip);
            call.interpreter.fulfil(call.mem, promise, Value::UNDEFINED);
        }
        Ok(promise)
    }),
    // Nobody is asked, and nobody said yes.
    does("readText", |call| -> Result<Value, Stop> {
        let promise = call.interpreter.new_promise(call.mem);
        let why = why_not(call, "clipboard-read").unwrap_or("Read permission denied.");
        refused(call, promise, ("readText", why));
        Ok(promise)
    }),
];
