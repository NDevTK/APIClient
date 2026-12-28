//! HTML §6.2 Page visibility: a document in a tab behind another is hidden, with all that are in its frames, and says so. It has no frame until
//! it is seen again.
//!
//! Residual. Not covered: Chrome's throttling of a hidden page's timers to one a second, and to one a minute later. The next diff builds: the
//! moment of a timer rounded up while the page is hidden. Absence shows as: a tab behind another that takes as much of the machine.

use crate::event::{self, flag};
use crate::frames;
use crate::member::web;
use crate::performance;
use crate::rendering;
use crate::target::OUTSIDE;
use crate::tasks;
use crate::window;
use renderer_heap::{Mem, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Next, OWN, Step};
use renderer_js::object::ObjectValue;

pub fn is_hidden(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    mem.get(window::window(interpreter, mem)).is_hidden != 0
}

/// "Update the visibility state" of the document whose realm runs, and of those in it that this renderer has, in a task of each: one that is to
/// change it already may be waiting.
pub fn set(interpreter: &mut Interpreter<'_>, mem: &mut Mem, is_hidden: bool) {
    let machine = web(interpreter.store).visibility;
    tasks::queue(interpreter, mem, machine, [Value::boolean(is_hidden)]);
}

/// The task: `A` says whether it is hidden.
pub fn changes(s: &mut Step<'_, '_>) -> Next {
    let is_hidden = s.at(A) == Value::TRUE;
    let window = window::window(s.interpreter, s.mem);
    if s.stage() == 0 {
        let extent = s.mem.get(window).extent;
        s.mem.edit(extent).is_hidden = is_hidden.into();
        if is_hidden == self::is_hidden(s.interpreter, s.mem) {
            return Next::Return(Value::UNDEFINED);
        }
        performance::shifts(s.interpreter, s.mem, |mem| {
            mem.edit(window).is_hidden = is_hidden.into();
        });
        return tells(s, 1);
    }
    let document = s.mem.get(window).document;
    for frame in frames::below(s.interpreter, s.mem, document) {
        if let Some(realm) = frames::realm_here(s.mem, frame) {
            frames::within(s.interpreter, s.mem, realm, |interpreter, mem| {
                set(interpreter, mem, is_hidden);
            });
        }
    }
    if !is_hidden {
        rendering::ask(s.interpreter, s.mem);
    }
    Next::Return(Value::UNDEFINED)
}

/// Fires `visibilitychange` at the document whose realm runs.
pub fn tells(s: &mut Step<'_, '_>, then: i32) -> Next {
    let (kind, flags) = ("visibilitychange", flag::BUBBLES);
    let event = event::create(s.interpreter, s.mem, Home::Event, kind, flags, &[]);
    let document = Value::object(window::document(s.interpreter, s.mem));
    let given = [Value::object(event), document, Value::int(OUTSIDE)];
    s.run(web(s.interpreter.store).dispatch, given, OWN, then)
}
