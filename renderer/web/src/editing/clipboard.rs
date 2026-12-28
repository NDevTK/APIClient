//! Clipboard API and events: `copy`, `cut` and `paste` for what the person does with the keys, as Blink's ClipboardCommands, and what
//! scripts have of the clipboard (§7 Asynchronous Clipboard API). The text goes to the system by who runs the page and comes from there
//! with the person's paste alone, so no path but theirs has any of it.
//!
//! Residual. Not covered: anything but plain text, by which a copy keeps no markup and an image is none, `read` and `write` of
//! `navigator.clipboard`, and reading for a script, which Chrome asks the person about. The next diffs build: `text/html` beside the text
//! with ClipboardItem; and that question. Absence shows as: an editor into which a copied list comes as lines.

use crate::data_transfer;
use crate::editing::edits::{self, Kind};
use crate::editing::frame_selection;
use crate::editing::steps::Place;
use crate::event;
use crate::exception;
use crate::given::GivenText;
use crate::member::{Built, does, web};
use crate::state::States;
use crate::target::OUTSIDE;
use crate::typing::Write;
use crate::visit::{Happened, happened};
use crate::{document, page_focus, permissions_policy, platform, window};
use csp::permissions::{Feature, To};
use renderer_dom::Tree;
use renderer_dom::focus as kept;
use renderer_dom::node::Node;
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Early, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::ObjectValue;
use renderer_js::store::Store;
use renderer_js::text;

const PLAIN: &str = "text/plain";

/// The most bytes of a text that goes to the system or comes from there: that of the messages for it.
pub const MOST: usize = 1 << 20;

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

/// A ClipboardEvent with a DataTransfer, which has this text if there is one. The event and the DataTransfer.
fn event(s: &mut Step<'_, '_>, kind: &str, text: Option<&str>) -> [Value; 2] {
    let data = Value::object(data_transfer::with(
        s.interpreter,
        s.mem,
        text.map(|text| (PLAIN, text)),
    ));
    let flags = event::flag::BUBBLES | event::flag::CANCELABLE | event::flag::COMPOSED;
    let given = [("clipboardData", data)];
    let home = Home::ClipboardEvent;
    let new = event::create(s.interpreter, s.mem, home, kind, flags, &given);
    [Value::object(new), data]
}

/// Has the system have a text.
fn puts(interpreter: &mut Interpreter<'_>, mem: &Mem, text: String) {
    if text.len() <= MOST {
        happened(interpreter, mem, || Happened::Copies(text));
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
    let [event, data] = event(s, name, None);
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
            if let Some(text) = data_transfer::text_of(store, s.mem, data, PLAIN) {
                puts(s.interpreter, s.mem, text);
            }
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
            let units = need!(frame_selection::text(s, state));
            let text = String::from_utf16_lossy(&units).replace('\u{A0}', " ");
            puts(s.interpreter, s.mem, text);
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

/// The person pastes a text, which the document that has the focus gets.
pub fn queue_paste(interpreter: &mut Interpreter<'_>, mem: &mut Mem, text: &str) {
    let text = text::of_str(mem, text);
    page_focus::in_focused(interpreter, mem, |interpreter, mem| {
        crate::tasks::queue(interpreter, mem, web(interpreter.store).pastes, [text]);
    });
}

/// The command Paste, with the text in `A`.
pub fn pastes(s: &mut Step<'_, '_>) -> Next {
    const AT: usize = OWN;
    const GOT: usize = OWN + 1;
    const TOLD: i32 = 1;
    const WRITES: i32 = 2;
    const DONE: i32 = 3;
    let store: &Store = s.interpreter.store;
    let dispatch = web(store).dispatch;
    let done = Next::Return(Value::UNDEFINED);
    let said = text::whole(store, s.mem, s.at(A)).to_string();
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
            let [event, _] = event(s, "paste", Some(&said));
            let given = [event, Value::object(at), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, TOLD)
        }
        TOLD | WRITES if s.at(GOT) == Value::FALSE => done,
        stage @ (TOLD | WRITES) => {
            let Some((write, at)) = write(s, s.object(AT)) else {
                return match edits::host(s.interpreter, s.mem) {
                    Some(_) => edit(s, Kind::Paste, s.at(A), false),
                    None => done,
                };
            };
            if stage == WRITES {
                return writes(s, write, at, GOT, DONE);
            }
            let event = write.event(s, "beforeinput", event::flag::CANCELABLE);
            let given = [event, Value::object(at), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, WRITES)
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
            puts(call.interpreter, call.mem, said);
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
