//! HTML §4.10.5.4 "show the picker, if applicable" for the File Upload state: who runs the page shows the person their files, and the page has
//! those that they choose and nothing of the others. The events are those of Blink's FileInputType, measured in Chrome 159.
//!
//! Residual. Not covered: the files of a directory, which `webkitdirectory` asks for, and a file that is read as the page asks for it: each comes
//! with all of its bytes. The next diff builds: a Blob whose bytes who runs the page has. Absence shows as: a choice of a large file that takes long,
//! and a directory of which one file is chosen.

use crate::member::web;
use crate::state::States;
use crate::target::OUTSIDE;
use crate::visit::{File, Happened, happened};
use crate::{blob, event, frames, tasks, window};
use renderer_dom::Tree;
use renderer_dom::control::flag;
use renderer_dom::node::{self, Changes, Node};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::text;

/// Whether a field opens the person's files.
pub fn has(states: States<'_>, field: Ref<Node>) -> bool {
    states.is_input(field, &["file"]) && !states.is_disabled(field)
}

/// Asks who runs the page for files for the field, if the person is not choosing some for the page already.
pub fn opens(interpreter: &mut Interpreter<'_>, mem: &mut Mem, field: Ref<Node>) {
    let site = window::site(interpreter, mem);
    if mem.get(site).chooses.some().is_some() {
        return;
    }
    let of = mem.edit(site);
    of.chosen += 1;
    of.chooses = field;
    let number = of.chosen;
    node::control_mut(mem, field).set(flag::OPEN, true);
    Changes::note(mem, field);
    let states = States {
        store: interpreter.store,
        mem,
    };
    let accept = states.text(field, "accept").unwrap_or_default();
    let is_several = states.has(field, "multiple");
    happened(interpreter, mem, || Happened::Chooses {
        number,
        accept,
        is_several,
    });
}

/// The person chose these files, or left without any, where the page asked under this number.
pub fn chosen(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    number: u32,
    files: Option<&[File]>,
) {
    let site = window::site(interpreter, mem);
    let own = mem.get(site);
    let Some(field) = own.chooses.some().filter(|_| own.chosen == number) else {
        return;
    };
    mem.edit(site).chooses = Ref::NONE;
    let document = mem.get(field).owner();
    frames::within_that_of(interpreter, mem, document, |interpreter, mem| {
        let all = files.map(|files| {
            let made: Vec<Value> = files.iter().map(|of| file(interpreter, mem, of)).collect();
            blob::list(interpreter, mem, &made)
        });
        let given = [Value::object(field), all.unwrap_or(Value::NULL)];
        tasks::queue(interpreter, mem, web(interpreter.store).files_chosen, given);
    });
}

/// The object of a file that who runs the page gave.
pub fn file(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: &File) -> Value {
    let bytes = text::of_latin1(mem, &of.bytes);
    let kind = Value::name(interpreter.store.name(&of.kind).0);
    let name = text::of_str(mem, &of.name);
    Value::object(blob::make(
        interpreter,
        mem,
        [bytes, kind, name],
        of.modified,
    ))
}

/// FileInputType::SetFilesAndDispatchEvents: the field in `A` has the FileList in `B`, and the page hears of it by `input` and `change`, be they
/// others than before or not, or by `cancel` for null.
pub fn has_chosen(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const TOLD: i32 = 1;
    const DONE: i32 = 2;
    let field = s.object(A);
    let flags = event::flag::BUBBLES;
    let (kind, flags, then) = match s.stage() {
        0 => {
            let new = s.at(B);
            let held = node::control_mut(s.mem, field);
            held.set(flag::OPEN, false);
            let is_left = new == Value::NULL;
            if !is_left {
                held.value = new;
            }
            Changes::note(s.mem, field);
            match is_left {
                true => ("cancel", flags, DONE),
                false => ("input", flags | event::flag::COMPOSED, TOLD),
            }
        }
        TOLD => ("change", flags, DONE),
        _ => return Next::Return(Value::UNDEFINED),
    };
    let event = event::create(s.interpreter, s.mem, Home::Event, kind, flags, &[]);
    let given = [
        Value::object(event),
        Value::object(field),
        Value::int(OUTSIDE),
    ];
    s.run(web(s.interpreter.store).dispatch, given, GOT, then)
}
