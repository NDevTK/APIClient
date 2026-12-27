//! What a dialog and a popover have together: the events `beforetoggle` and `toggle` (HTML §6.5.1 The ToggleEvent interface), where the
//! focus goes in one that is shown, and the machines of `dialog`, `popover`, `close_watcher` and `command`.

use crate::event;
use crate::focus;
use crate::member::web;
use crate::tasks;
use crate::window;
use crate::{close_watcher, command, dialog, popover};
use renderer_content::store::Name;
use renderer_dom::focus as kept;
use renderer_dom::node::{self, Node};
use renderer_dom::raised;
use renderer_dom::{QName, Tree, attributes};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::ObjectValue;

/// The numbers of the machines.
#[derive(Clone, Copy)]
pub struct Machines {
    pub open_dialog: Machine,
    pub close_dialog: Machine,
    pub request_close: Machine,
    pub show_popover: Machine,
    pub hide_popover: Machine,
    pub hide_stack: Machine,
    pub hide_until: Machine,
    /// Hides a popover whose attribute became another, and goes on with the member that made it so.
    pub undoes_popover: Machine,
    pub focuses: Machine,
    pub toggles: Machine,
    pub asks_watcher: Machine,
    pub closes_watcher: Machine,
    pub escapes: Machine,
    pub light_dismiss: Machine,
    pub command: Machine,
}

type Make<'a> = &'a mut dyn FnMut(&'static str, u8, fn(&mut Step<'_, '_>) -> Next) -> Machine;

impl Machines {
    pub fn new(make: Make<'_>) -> Machines {
        Machines {
            open_dialog: make("open_dialog", 1, dialog::open),
            close_dialog: make("close_dialog", 2, dialog::close),
            request_close: make("request_close", 1, dialog::request_close),
            show_popover: make("show_popover", 6, popover::show),
            hide_popover: make("hide_popover", 4, popover::hide),
            hide_stack: make("hide_stack", 4, popover::hide_stack),
            hide_until: make("hide_until", 2, popover::hide_until),
            undoes_popover: make("undoes_popover", 1, popover::undoes),
            focuses: make("focuses", 1, focuses),
            toggles: make("toggles", 0, toggles),
            asks_watcher: make("asks_watcher", 2, close_watcher::asks),
            closes_watcher: make("closes_watcher", 0, close_watcher::closes),
            escapes: make("escapes", 4, close_watcher::escapes),
            light_dismiss: make("light_dismiss", 1, command::light_dismiss),
            command: make("command", 1, command::command),
        }
    }
}

/// What the text of a state is.
fn state(is_open: bool) -> &'static str {
    if is_open { "open" } else { "closed" }
}

/// A ToggleEvent from a state to another, whose source is an element or null.
pub fn event(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    kind: &str,
    [was, is]: [bool; 2],
    source: Value,
) -> Value {
    let flags = match kind {
        "beforetoggle" if is => event::flag::CANCELABLE,
        _ => 0,
    };
    let store = interpreter.store;
    let text = |is_open| Value::name(store.name(state(is_open)).0);
    let given = [
        ("oldState", text(was)),
        ("newState", text(is)),
        ("source", source),
    ];
    let home = Home::ToggleEvent;
    Value::object(event::create(interpreter, mem, home, kind, flags, &given))
}

/// Fires `beforetoggle` at the element.
pub fn fires(
    s: &mut Step<'_, '_>,
    r: Ref<Node>,
    is_open: bool,
    source: Value,
    into: usize,
    then: i32,
) -> Next {
    let states = [!is_open, is_open];
    let event = event(s.interpreter, s.mem, "beforetoggle", states, source);
    let given = [event, Value::object(r), Value::int(0)];
    s.run(web(s.interpreter.store).dispatch, given, into, then)
}

/// "Queue a dialog toggle event task" or that of a popover, as `place` says: in the place of one that did not run yet, whose old state it
/// then has.
pub fn queue(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    place: usize,
    is_open: bool,
    source: Value,
) {
    let waiting = raised::edit(mem, r).toggles[place];
    let was = tasks::cancel(mem, waiting, 1).unwrap_or(Value::boolean(!is_open));
    let machine = web(interpreter.store).raised.toggles;
    let given = [
        Value::object(r),
        was,
        Value::boolean(is_open),
        source,
        Value::int(place as i32),
    ];
    let task = tasks::queue(interpreter, mem, machine, given);
    raised::edit(mem, r).toggles[place] = task;
}

/// The task: `toggle` at the element in `A`, from the state in `B` to that in `C`, with the source in `D`.
fn toggles(s: &mut Step<'_, '_>) -> Next {
    let (r, source) = (s.object(A), s.at(D));
    let place = s.at(A + 4).as_int().expect("a place") as usize;
    raised::edit(s.mem, r).toggles[place] = Value::HOLE;
    let states = [B, C].map(|cell| s.at(cell) == Value::TRUE);
    let event = event(s.interpreter, s.mem, "toggle", states, source);
    let outside = Value::int(crate::target::OUTSIDE);
    let given = [event, Value::object(r), outside];
    s.run_last(web(s.interpreter.store).dispatch, given)
}

/// The "dialog focusing steps" for the element in `A`, or with `false` in `B` the "popover focusing steps".
///
/// Chrome 159 differs from §4.11.4: a dialog with an `autofocus` of its own still has the first in it focused.
fn focuses(s: &mut Step<'_, '_>) -> Next {
    const FOUND: usize = OWN;
    let (r, is_dialog) = (s.object(A), s.at(B) == Value::TRUE);
    let page = window::document(s.interpreter, s.mem);
    if s.mem.get(r).owner() != page {
        return Next::Return(Value::UNDEFINED);
    }
    let own = attributes::get(s.mem, r, QName::plain(Name::AUTOFOCUS)).is_some();
    match s.stage() {
        0 if own && !is_dialog => s.give(FOUND, Value::object(r), 1),
        0 => {
            let how = match is_dialog {
                true => focus::BELOW,
                false => focus::BELOW_BY_ATTRIBUTE,
            };
            let given = [Value::object(r), Value::int(how)];
            s.run(web(s.interpreter.store).area, given, FOUND, 1)
        }
        _ => {
            let found = node::of_value(s.at(FOUND)).some();
            let Some(found) = found.or(is_dialog.then_some(r)) else {
                return Next::Return(Value::UNDEFINED);
            };
            let is_able = need!(focus::is_focusable(s, found));
            kept::end_candidates(s.mem, page);
            if !is_able {
                return Next::Return(Value::UNDEFINED);
            }
            let given = [
                Value::object(found),
                Value::int(focus::SCROLLS | focus::SCRIPTED),
            ];
            s.run_last(web(s.interpreter.store).refocus, given)
        }
    }
}

/// Gives the focus back to an element that had it, which is not scrolled to.
pub fn gives_back(s: &mut Step<'_, '_>, to: Ref<Node>, into: usize, then: i32) -> Next {
    if !need!(focus::is_focusable(s, to)) {
        return s.to(then);
    }
    let given = [Value::object(to), Value::int(focus::SCRIPTED)];
    s.run(web(s.interpreter.store).refocus, given, into, then)
}
