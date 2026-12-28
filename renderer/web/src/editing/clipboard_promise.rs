//! Clipboard API and events §7 Asynchronous Clipboard API, as Blink's ClipboardPromise: what scripts write to the clipboard and read there. What is
//! on it comes to a script from who runs the page alone, who asks the person: for a document that has the focus, whose policies allow it, and
//! within the event of the person's own paste without a question. Measured in Chrome 159.
//!
//! Where nobody has the page before them the person's leave is a source of theirs, and so is the text, which no attacker sets: both answers are
//! paths, and none of them has a word of a clipboard that there is.
//!
//! Residual. Not covered: `read` and `write`, images with them. The next diff builds: ClipboardItem. Absence shows as: a page that has a button
//! to paste an image and none that works.

use crate::editing::clipboard::puts;
use crate::given::GivenText;
use crate::member::{Built, does, steps, thread, web};
use crate::url_record::answer;
use crate::visit::{Clip, Happened, Permits, Permitted, happened};
use crate::{browser, exception, frames, page_focus, permissions_policy, tasks, window};
use csp::permissions::{Feature, To};
use renderer_content::code::Compare;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::builtins::Call;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::realm::{Realm, realm_value};
use renderer_js::store::Name;
use renderer_js::unknown::Question;
use renderer_js::{need, text};

record! {
    /// What the windows of one origin in one agent may do with the clipboard.
    pub struct Leave = 169 {
        /// What the person allows the site of the page: the number of a `Permitted`.
        permits: u16,
        /// How many reads were asked for, and the promises that wait for the last one, each with its realm.
        reads: u32,
        awaits: List<Value>,
        /// The text and the markup that the person pastes, while its event is heard.
        pub pasted: Value,
        /// Each `PermissionStatus` that may change, with its realm.
        pub statuses: List<Value>,
    }
}

pub fn leave(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Leave> {
    let site = window::site(interpreter, mem);
    if let Some(of) = mem.get(site).leave.some() {
        return of;
    }
    let of = mem.make::<Leave>(0).0;
    mem.edit(site).leave = of;
    of
}

fn permitted(interpreter: &Interpreter<'_>, mem: &Mem) -> Permitted {
    let of = mem.get(window::site(interpreter, mem)).leave.some();
    of.map_or(Permitted::Asks, |of| Permitted::of(mem.get(of).permits))
}

const UNFOCUSED: &str = "Document is not focused.";
const DENIED: &str = "Read permission denied.";

/// ClipboardPromise::ValidatePreconditions: why what is for this feature is refused at once, if it is. As in Chrome 159 the focus comes before
/// the policy.
fn why_not(interpreter: &Interpreter<'_>, mem: &Mem, feature: &str) -> Option<&'static str> {
    if !page_focus::has(interpreter, mem) {
        return Some(UNFOCUSED);
    }
    let feature = Feature::named(feature).expect("Chrome has it");
    let is_blocked = !permissions_policy::own(interpreter, mem).allows(feature, To::Own);
    is_blocked.then_some(
        "The Clipboard API has been blocked because of a permissions policy applied to the current document. See https://crbug.com/414348233 for more details.",
    )
}

fn refuses(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    promise: Value,
    (member, why): (&str, &str),
) {
    let said = format!("Failed to execute '{member}' on 'Clipboard': {why}");
    let error = exception::object(interpreter, mem, "NotAllowedError", &said);
    interpreter.reject(mem, promise, Value::object(error));
}

pub const CLIPBOARD: &[Built] = &[
    does("writeText", |call: &mut Call<'_, '_>| {
        let promise = call.interpreter.new_promise(call.mem);
        let said = call.text_of(0).expect("it was converted").to_string();
        let is_active = window::is_active(call.interpreter, call.mem);
        let denied = (!is_active).then_some("Write permission denied.");
        if let Some(why) = why_not(call.interpreter, call.mem, "clipboard-write").or(denied) {
            refuses(call.interpreter, call.mem, promise, ("writeText", why));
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
    steps("readText", 2, reads),
];

/// readText()
fn reads(s: &mut Step<'_, '_>) -> Next {
    const PROMISE: usize = OWN;
    const GOT: usize = OWN + 1;
    const ANSWERED: i32 = 1;
    const READ: i32 = 2;
    let store = s.interpreter.store;
    let source = |of: &str, number: u32| {
        let of = format!("{of} {number}");
        Value::name(store.name(&of).0)
    };
    let leave = leave(s.interpreter, s.mem);
    match s.stage() {
        0 => {
            let promise = s.interpreter.new_promise(s.mem);
            let state = permitted(s.interpreter, s.mem);
            let refused = why_not(s.interpreter, s.mem, "clipboard-read");
            let denied = || (state == Permitted::Blocked).then_some(DENIED);
            let pasted = s.mem.get(leave).pasted.as_handle::<{ tag::STATE }, Row>();
            if let (None, Some(pasted)) = (refused, pasted) {
                let said = s.mem.get(pasted).cells.get(s.mem, 0).expect("its text");
                let given = [promise, said];
                tasks::queue(s.interpreter, s.mem, web(store).clipboard_settles, given);
                return Next::Return(promise);
            }
            if let Some(why) = refused.or_else(denied) {
                refuses(s.interpreter, s.mem, promise, ("readText", why));
                return Next::Return(promise);
            }
            if thread(s.interpreter).has_person {
                asks(s.interpreter, s.mem, promise);
                return Next::Return(promise);
            }
            s.set(PROMISE, promise);
            let of = s.mem.edit(leave);
            of.reads += 1;
            let number = of.reads;
            let given = [
                source("answer to a read of the clipboard", number),
                Value::name(store.name("false").0),
            ];
            s.run(Machine::ReadSource, given, GOT, ANSWERED)
        }
        ANSWERED => {
            let yes = Value::name(store.name("true").0);
            let is_ok = Question::Compare(Compare::StrictEqual, s.at(GOT), yes);
            if !need!(answer(s, is_ok)) {
                let promise = s.at(PROMISE);
                refuses(s.interpreter, s.mem, promise, ("readText", DENIED));
                return Next::Return(promise);
            }
            let number = s.mem.get(leave).reads;
            let given = [
                source("text of the clipboard at read", number),
                Value::name(Name::EMPTY.0),
            ];
            s.run(Machine::ReadSource, given, GOT, READ)
        }
        _ => {
            let given = [s.at(PROMISE), s.at(GOT)];
            tasks::queue(s.interpreter, s.mem, web(store).clipboard_settles, given);
            Next::Return(s.at(PROMISE))
        }
    }
}

/// Has who runs the page answer a read, once for all that wait at the same time.
fn asks(interpreter: &mut Interpreter<'_>, mem: &mut Mem, promise: Value) {
    let leave = leave(interpreter, mem);
    let waits = List::default().extend(mem, [promise, realm_value(interpreter.realm)]);
    let waits = Row::value(Row::of(mem, waits));
    let all = std::mem::take(&mut mem.edit(leave).awaits);
    let is_first = all.is_empty();
    let all = all.push(mem, waits);
    let of = mem.edit(leave);
    of.awaits = all;
    if is_first {
        of.reads += 1;
        let number = of.reads;
        happened(interpreter, mem, || Happened::ReadsClipboard(number));
    }
}

/// The answer to the read of this number: what is on the clipboard, or nothing where the person did not allow it.
pub fn answered(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    number: u32,
    clip: Option<&Clip>,
) {
    let leave = leave(interpreter, mem);
    if mem.get(leave).reads != number {
        return;
    }
    let said = clip.map(|clip| clip.text.as_deref().unwrap_or_default());
    let said = said.map_or(Value::NULL, |said| text::of_str(mem, said));
    let all = std::mem::take(&mut mem.edit(leave).awaits);
    for at in 0..all.len() {
        let waits = Row::at(all.get(mem, at).expect("one of them"));
        let waits = *mem.get(waits).cells;
        let [promise, realm] = [0, 1].map(|at| waits.get(mem, at).expect("a promise and a realm"));
        let realm = realm.as_handle::<{ tag::STATE }, Realm>();
        let realm = realm.expect("`asks` gave it");
        frames::within(interpreter, mem, realm, |interpreter, mem| {
            let machine = web(interpreter.store).clipboard_settles;
            tasks::queue(interpreter, mem, machine, [promise, said]);
        });
    }
}

/// The promise in `A` has the text in `B`, or is refused where that is null.
pub fn settles(s: &mut Step<'_, '_>) -> Next {
    let (promise, said) = (s.at(A), s.at(B));
    let is_unfocused = !page_focus::has(s.interpreter, s.mem);
    let why = match said {
        Value::NULL => Some(DENIED),
        _ => is_unfocused.then_some(UNFOCUSED),
    };
    match why {
        Some(why) => refuses(s.interpreter, s.mem, promise, ("readText", why)),
        None => s.interpreter.fulfil(s.mem, promise, said),
    }
    Next::Return(Value::UNDEFINED)
}

/// Permissions §6 "permission state" of `clipboard-read` for the document whose realm runs.
pub fn state(interpreter: &Interpreter<'_>, mem: &Mem) -> &'static str {
    let feature = Feature::named("clipboard-read").expect("Chrome has it");
    let is_blocked = !permissions_policy::own(interpreter, mem).allows(feature, To::Own);
    match permitted(interpreter, mem) {
        _ if is_blocked => "denied",
        Permitted::Asks => "prompt",
        Permitted::Allowed => "granted",
        Permitted::Blocked => "denied",
    }
}

/// What the person allows the site of the page is this from now on, of which each PermissionStatus hears.
pub fn permits(interpreter: &mut Interpreter<'_>, mem: &mut Mem, now: Permits) {
    let leave = leave(interpreter, mem);
    mem.edit(leave).permits = now.clipboard_read as u16;
    browser::permission_changed(interpreter, mem);
}
