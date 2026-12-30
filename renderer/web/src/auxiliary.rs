//! HTML §7.3.2.2 "Auxiliary browsing contexts": the windows of other tabs that a document of this renderer opened, and what a script does with them
//! and with the one that opened its own. Each is one of `others`, without a container, and begins with an `about:blank` that is here.
//!
//! Those of a path that nobody has before them are the page's own (`Thread::has_tabs`): the document that such a window goes to is asked for as that of a
//! frame, and one of the page's origin stands in the same world, one that `noopener` or an opener policy keeps apart among them (`alone`).
//!
//! Residual. Not covered: a sandbox that a window would have from its opener, so a document in one that lacks `allow-popups-to-escape-sandbox`
//! opens none; and an activation by the person, which here is one of all tabs that this
//! renderer has a document in. The next diff builds: the words of a sandbox at a tab. Absence shows as: a sandboxed advertisement whose link
//! does nothing.

use crate::frames::{self, Frame};
use crate::history;
use crate::loading;
use crate::member::{thread, web};
use crate::others::{self, Became};
use crate::rendering;
use crate::root;
use crate::storage;
use crate::tasks;
use crate::visibility;
use crate::visit::{self, Bounds, Happened};
use crate::{window, window_features};
use csp::sandbox::Flags;
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::global;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::store::Name;
use renderer_js::unknown::Question;

/// §7.2.2.1 "window open steps", step 16, for a script of the realm that runs: a window of this name, whose opener is its own. None without an act
/// of the person, which opens one: Chrome 159's PopupBlocker. `goes`: whether it is for an address.
pub fn opens(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (name, goes): (&str, bool),
    popup: Option<Bounds>,
) -> Option<Ref<Frame>> {
    let opener = frames::current(interpreter, mem);
    let may = frames::flags(interpreter, mem).may_open_free();
    if !may || !window::may_open(interpreter, mem) {
        return None;
    }
    window::spends(interpreter, mem);
    let frame = begins(interpreter, mem, (opener, name, goes), popup);
    if thread(interpreter).notes {
        let of = mem.get(frame);
        let (window, opener) = (of.number, Some(mem.get(opener).number));
        let name = frames::target_name(interpreter, mem, frame);
        let opens = Became::Opens {
            window,
            opener,
            name,
            popup,
        };
        visit::happened(interpreter, mem, || Happened::Windows(opens));
    }
    Some(frame)
}

/// The same for one of a path that has no opener and that no other finds, as `noopener` has it.
pub fn alone(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    popup: Option<Bounds>,
) -> Ref<Frame> {
    let frame = begins(interpreter, mem, (Ref::NONE, "", true), popup);
    frames::stands_apart(mem, frame);
    frame
}

/// A new window with an `about:blank`, beside that of the realm that runs. `goes`: whether it is for another address.
fn begins(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (opener, name, goes): (Ref<Frame>, &str, bool),
    popup: Option<Bounds>,
) -> Ref<Frame> {
    let name = Value::name(interpreter.store.name(name).0);
    let frame = others::opens(interpreter, mem, (opener, name));
    let above = window::window(interpreter, mem);
    let sizes = window::sizes(interpreter, mem);
    let sizes = match popup {
        Some(bounds) => window_features::stands(sizes, bounds),
        None => visit::Window {
            is_popup: false,
            ..sizes
        },
    };
    let realm = interpreter.another_realm(mem, global::WINDOW);
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        let blank = Value::name(interpreter.store.name("about:blank").0);
        window::begin(interpreter, mem, above, frame, (name, blank), loading::HTML);
        frames::shows_here(interpreter, mem, frame, goes);
        root::begin(interpreter, mem, None, Flags::NONE);
        window::begin_with(interpreter, mem, sizes);
        // By §7.3.2.1 it is the opener's address, and in Chrome 159 nothing.
        window::set_referrer(interpreter, mem, Value::name(Name::EMPTY.0));
        if !opener.is_none() {
            storage::copies(interpreter, mem, mem.get(above).root);
        }
        frames::begin_blank(interpreter, mem, frame);
    });
    frame
}

/// The tab of such a window is there: its document has this number and these sizes.
pub fn stands(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (window, number): (u32, u32),
    sizes: visit::Window,
) {
    let frame = others::find(interpreter, mem, window);
    let Some((frame, realm)) = frame.and_then(|of| Some((of, frames::realm_here(mem, of)?))) else {
        return;
    };
    debug_assert!(mem.get(frame).shown == 0, "it has a number already");
    mem.edit(frame).shown = number;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        window::resize(interpreter, mem, sizes);
        visibility::set(interpreter, mem, sizes.is_hidden);
        rendering::ask(interpreter, mem);
    });
}

/// §7.2.2.2 `opener` of the window: that of the document that opened it, or null.
pub fn opener(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) -> Value {
    let opener = mem.get(frame).opener.some();
    let opener = opener.filter(|_| !frames::is_gone(mem, frame));
    match opener.filter(|opener| !frames::is_gone(mem, *opener)) {
        Some(opener) => frames::global(interpreter, mem, opener),
        None => Value::NULL,
    }
}

/// The source that says whether a page of another site opened this one and is its opener: the origin of that page, or nothing.
pub const OPENER: &str = "window.opener";

/// The machine of the same for the window of the realm that runs. A path that solves asks who opened the page, unless a page of its own did: by
/// §7.2.2.1 whoever has it opened by `window.open()` is its opener, and a link leaves none. Who posted to the page before it asks is the opener, and
/// a page that was told it has none hears nothing of one from there on.
///
/// Residual. Not covered: a page that has this one in a frame, which posts to it as well and is no opener. The next diff builds: a path on which the
/// attacker's page is around this one, as `parent`, `top` and `event.source`. Absence shows as: a page that listens only in a frame, or only without an
/// opener, of which the result says that a message had no turn.
pub fn own_opener(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    let own = frames::current(s.interpreter, s.mem);
    let word = |of: &str| Value::name(s.interpreter.store.name(of).0);
    if s.stage() == 0 {
        let of = s.mem.get(own);
        let is_told = !of.opener.is_none() || !of.outer.is_none();
        let has_told = frames::is_alone(s.mem, own) || thread(s.interpreter).has_person;
        if !is_told && !has_told && others::has_posted(s.interpreter, s.mem) {
            let by = others::attackers(s.interpreter, s.mem);
            frames::has_opener(s.mem, own, by);
        } else if !is_told && !has_told {
            let given = [word(OPENER), word("")];
            return s.run(Machine::ReadSource, given, GOT, 1);
        }
        return Next::Return(opener(s.interpreter, s.mem, own));
    }
    if need!(s.ask_whether(Question::Truth(s.at(GOT)))) {
        let by = others::attackers(s.interpreter, s.mem);
        frames::has_opener(s.mem, own, by);
    } else {
        frames::stays_alone(s.mem, own);
    }
    Next::Return(opener(s.interpreter, s.mem, own))
}

/// The same set to null: the window of the realm that runs knows its opener no more.
pub fn disowns(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let own = frames::current(interpreter, mem);
    if mem.get(own).opener.is_none() {
        return;
    }
    frames::has_opener(mem, own, Ref::NONE);
    let window = mem.get(own).number;
    let disowned = Became::Opener {
        window,
        opener: None,
    };
    visit::happened(interpreter, mem, || Happened::Windows(disowned));
}

/// §7.2.2.1 `close()` of the window by a script of the realm that runs. It is one that a script opened, or has no other entry. It is closed for
/// scripts at once, and the tab goes in a task, behind what the script still does.
pub fn closes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, frame: Ref<Frame>) {
    let is_tabs = frames::parent(mem, frame) == frame && !frames::is_closed(mem, frame);
    let blank = Value::name(interpreter.store.name("about:blank").0);
    if !is_tabs || !frames::may_go(interpreter, mem, frame, blank) {
        return;
    }
    let is_own = frame == frames::current(interpreter, mem);
    let is_only = is_own && history::is_only(interpreter, mem);
    if !frames::is_opened_by_script(mem, frame) && !is_only {
        return;
    }
    frames::closes(mem, frame);
    let given = [frames::value(frame)];
    tasks::queue(interpreter, mem, web(interpreter.store).is_closing, given);
}

/// The task behind that: "definitely close" is what who runs the page does, or the page itself where the window is its own.
pub fn is_closing(s: &mut Step<'_, '_>) -> Next {
    let frame = frames::at(s.at(A));
    if frames::is_paths(s.interpreter, s.mem, frame) {
        others::is_left(s.interpreter, s.mem, frame);
        return Next::Return(Value::UNDEFINED);
    }
    let window = s.mem.get(frame).number;
    visit::happened(s.interpreter, s.mem, || Happened::Closes(window));
    Next::Return(Value::UNDEFINED)
}
