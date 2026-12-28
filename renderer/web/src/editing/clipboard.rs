//! Clipboard API and events: `copy`, `cut` and `paste` for what the person does with the keys, as Blink's ClipboardCommands, and the
//! text goes to the system by who runs the page. It comes from there with the person's paste, and to a script as `clipboard_promise` says, so no
//! path but theirs has any of it.
//!
//! Residual. Not covered: files. The next diff builds: those that the system's clipboard names, as the person chose them. Absence shows as: a file
//! that is copied in the system's file manager and pasted into nothing.

use crate::data_transfer::{self, Forms, Mode};
use crate::editing::clipboard_item::cell;
use crate::editing::clipboard_promise;
use crate::editing::edits::{self, Kind};
use crate::editing::frame_selection;
use crate::editing::steps::Place;
use crate::event;
use crate::inner_text::For;
use crate::member::{Built, does, web};
use crate::state::States;
use crate::target::OUTSIDE;
use crate::typing::{self, Write};
use crate::visit::{Clip, Copied, Happened, happened};
use crate::{base64, body, document, pace, page_focus, platform, tasks, window};
use renderer_dom::Tree;
use renderer_dom::focus as kept;
use renderer_dom::node::Node;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Early, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::Store;
use renderer_js::text;

const PLAIN: &str = "text/plain";
const HTML: &str = "text/html";

/// The most bytes of a text that goes to the system or comes from there, and of markup: those of the messages for it.
const MOST: usize = 1 << 20;
const MOST_MARKUP: usize = 1 << 22;
/// The most pixels of a picture that goes there.
const MOST_PIXELS: usize = 1 << 25;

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

/// A ClipboardEvent with a DataTransfer, which has these forms. The event and the DataTransfer.
fn event(s: &mut Step<'_, '_>, kind: &str, mode: Mode, forms: Forms) -> [Value; 2] {
    let data = data_transfer::with(s.interpreter, s.mem, mode, forms);
    let data = Value::object(data);
    let flags = event::flag::BUBBLES | event::flag::CANCELABLE | event::flag::COMPOSED;
    let given = [("clipboardData", data)];
    let home = Home::ClipboardEvent;
    let new = event::create(s.interpreter, s.mem, home, kind, flags, &given);
    [Value::object(new), data]
}

/// Has the system have this. A form that is too long for it is left out.
pub fn puts(interpreter: &mut Interpreter<'_>, mem: &mut Mem, clip: Copied) {
    let clip = Copied {
        text: clip.text.filter(|text| text.len() <= MOST),
        html: clip
            .html
            .filter(|html| !html.is_empty() && html.len() <= MOST_MARKUP),
        picture: (clip.picture).filter(|of| of.pixels.len() <= MOST_PIXELS),
        custom: clip.custom,
    };
    if clip != Copied::default() {
        let leave = clipboard_promise::leave(interpreter, mem);
        mem.edit(leave).writes += 1;
        happened(interpreter, mem, || Happened::Copies(clip));
    }
}

/// The field that the keys go to, if they write in it.
fn open_field(s: &Step<'_, '_>, at: Ref<Node>) -> Option<Ref<Node>> {
    let states = States {
        store: s.interpreter.store,
        mem: s.mem,
    };
    typing::is_open(states, at).then_some(at)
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
    let [event, data] = event(s, name, Mode::Writes, Forms::NONE);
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
            let clip = Copied {
                text: has(PLAIN),
                html: has(HTML),
                picture: None,
                custom: data_transfer::custom(store, s.mem, data),
            };
            data_transfer::closes(s.mem, data);
            puts(s.interpreter, s.mem, clip);
            done
        }
        TOLD => {
            let data = s.object(DATA);
            data_transfer::closes(s.mem, data);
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
            let clip = Copied {
                text: (!text.is_empty()).then_some(text),
                html,
                ..Copied::default()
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
    let came = clipboard_promise::came(interpreter.store, mem, clip);
    page_focus::in_focused(interpreter, mem, |interpreter, mem| {
        tasks::queue_of_person(interpreter, mem, web(interpreter.store).pastes, [came]);
        pace::is_awaited(interpreter, mem);
    });
}

/// The command Paste, with what `came` has in `A`.
pub fn pastes(s: &mut Step<'_, '_>) -> Next {
    const AT: usize = OWN;
    const GOT: usize = OWN + 1;
    const DATA: usize = OWN + 2;
    const TOLD: i32 = 1;
    const WRITES: i32 = 2;
    const DONE: i32 = 3;
    const CLEANED: i32 = 4;
    const HEARS: i32 = 5;
    let store: &Store = s.interpreter.store;
    let dispatch = web(store).dispatch;
    let done = Next::Return(Value::UNDEFINED);
    let came = [0, 1, 2, 3, 4, 5].map(|at| cell(s.mem, s.at(A), at));
    let [plain, html, from, to, picture, custom] = came;
    let said = match plain {
        Value::NULL => String::new(),
        plain => text::whole(store, s.mem, plain).to_string(),
    };
    let write = |s: &Step<'_, '_>, at: Ref<Node>| {
        let at = open_field(s, at)?;
        let states = States {
            store: s.interpreter.store,
            mem: s.mem,
        };
        Some((Write::pasted(states, at, &said), at))
    };
    if s.stage() == TOLD {
        let leave = clipboard_promise::leave(s.interpreter, s.mem);
        s.mem.edit(leave).pasted = Value::HOLE;
        let data = s.object(DATA);
        data_transfer::closes(s.mem, data);
    }
    match s.stage() {
        0 => {
            window::touches(s.interpreter, s.mem);
            let at = need!(target(s, false));
            s.set(AT, Value::object(at));
            let [event, data] = {
                let forms = Forms {
                    text: plain,
                    html,
                    picture,
                    custom,
                };
                event(s, "paste", Mode::Reads, forms)
            };
            s.set(DATA, data);
            // The person's paste is their leave for scripts too, for as long as they hear of it.
            let leave = clipboard_promise::leave(s.interpreter, s.mem);
            s.mem.edit(leave).pasted = s.at(A);
            let given = [event, Value::object(at), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, TOLD)
        }
        TOLD | HEARS | WRITES if s.at(GOT) == Value::FALSE => done,
        stage @ (TOLD | HEARS | WRITES) => {
            let Some((write, at)) = write(s, s.object(AT)) else {
                let Some(host) = edits::host(s.interpreter, s.mem) else {
                    return done;
                };
                // A host of texts alone has the text.
                let is_plain = edits::is_plain(States { store, mem: s.mem }, host);
                let given = match (html, picture) {
                    _ if is_plain => None,
                    (Value::NULL, Value::NULL) => None,
                    (Value::NULL, picture) => {
                        let markup = markup_of(&body::bytes(store, s.mem, picture));
                        s.work.charge(markup.len() as u64 / 8);
                        Some([text::of_str(s.mem, &markup), Value::HOLE, Value::HOLE])
                    }
                    (html, _) => Some([html, from, to]),
                };
                let Some(given) = given else {
                    s.set(GOT, Value::NULL);
                    return s.to(CLEANED);
                };
                return s.run(web(store).sanitizes, given, GOT, CLEANED);
            };
            if stage == WRITES {
                return writes(s, write, at, GOT, DONE);
            }
            let (event, then) = match stage {
                TOLD => {
                    let flags = event::flag::CANCELABLE;
                    (write.event(s, "beforeinput", flags), HEARS)
                }
                _ => {
                    let said = text::of_str(s.mem, &said);
                    (typing::text_event(s, said), WRITES)
                }
            };
            let given = [event, Value::object(at), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, then)
        }
        // What the page hears of is as it came, and what goes into it is what is left of that.
        CLEANED => {
            let given = [plain, html, s.at(GOT), picture, custom];
            let given = List::default().extend(s.mem, given);
            let given = Row::value(Row::of(s.mem, given));
            edit(s, Kind::Paste, given, false)
        }
        _ => done,
    }
}

/// PNGToImageMarkup: what a picture is in a host of markup that comes without any.
fn markup_of(png: &[u8]) -> String {
    format!(
        "<img src=\"data:image/png;base64,{}\" alt=\"\">",
        base64::encoded(png)
    )
}

pub const NAVIGATOR: &[Built] = &[does("clipboard", |call| {
    platform::same(call, "clipboard", Home::Clipboard)
})];
