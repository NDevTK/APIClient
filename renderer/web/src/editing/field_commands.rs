//! What a command of a script writes in the field that the selection is in, as Blink's TypingCommand in the editor of a text control: no
//! `beforeinput` tells of it, and the field takes the focus.

use crate::editing::edits::Kind;
use crate::editing::frame_selection;
use crate::focus;
use crate::member::web;
use crate::state::States;
use crate::target::OUTSIDE;
use crate::typing::{self, Write};
use crate::window;
use renderer_dom::Tree;
use renderer_dom::node::{self, Node};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// The field that the selection is in, if the person could write there.
pub fn open_field(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Node>> {
    let state = frame_selection::found(interpreter, mem)?;
    let field = frame_selection::field(interpreter, mem, state)?;
    let states = States {
        store: interpreter.store,
        mem,
    };
    typing::is_open(states, field).then_some(field)
}

/// Whether the command does something in a field.
pub fn takes(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::InsertText
            | Kind::InsertHtml
            | Kind::InsertParagraph
            | Kind::InsertLineBreak
            | Kind::DeleteBack
            | Kind::DeleteOn
    )
}

/// What the markup says in a field, where nothing of it but the text is kept.
fn said(store: &Store, mem: &Mem, root: Ref<Node>) -> String {
    let mut all = String::new();
    let mut at = root;
    while let Some((r, _)) = node::after(mem, root, at) {
        if mem.get(r).is_a(renderer_dom::Kind::Text) {
            all.push_str(&text::whole(store, mem, mem.get(r).data()).to_string());
        } else if mem.get(r).name() == renderer_dom::QName::html(Name::BR) {
            all.push('\n');
        }
        at = r;
    }
    all
}

/// Does the command whose number is in `A` in `open_field`, with the text in `B`, or the element that has the nodes of the markup.
pub fn does(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const PART: usize = OWN + 1;
    const FIELD: usize = OWN + 2;
    const EVENT: usize = OWN + 3;
    const WRITES: i32 = 1;
    const TELLS: i32 = 2;
    const ON: i32 = 3;
    let store: &Store = s.interpreter.store;
    let web = web(store);
    let done = Next::Return(Value::TRUE);
    let kind = Kind::of(s.at(A).as_int().expect("a command"));
    let given = match (s.at(B), kind) {
        (Value::HOLE, _) => String::new(),
        (of, Kind::InsertHtml) => said(store, s.mem, node::of_value(of)),
        (of, _) => text::whole(store, s.mem, of).to_string(),
    };
    match s.stage() {
        0 => s.give(PART, Value::int(0), WRITES),
        WRITES => {
            // A listener may have it be another by now.
            let Some(field) = open_field(s.interpreter, s.mem) else {
                return done;
            };
            let states = States { store, mem: s.mem };
            let has_lines = states.is_one(field, &["textarea"]);
            // Each line of a text is told of, and what parts it from the next.
            let part = s.at(PART).as_int().expect("a number") as usize;
            let mut lines = match has_lines && kind == Kind::InsertText {
                true => given
                    .split_inclusive('\n')
                    .flat_map(|line| {
                        let (line, end) =
                            line.strip_suffix('\n').map_or((line, ""), |of| (of, "\n"));
                        [line, end].into_iter().filter(|part| !part.is_empty())
                    })
                    .collect(),
                false => vec![&given[..]],
            };
            if lines.is_empty() {
                lines.push("");
            }
            let Some(line) = lines.get(part).copied() else {
                return done;
            };
            let is_line = matches!(kind, Kind::InsertParagraph | Kind::InsertLineBreak);
            if is_line && !has_lines {
                return done;
            }
            let write = Write::by_command(states, field, kind, line);
            if !write.goes_into(s.interpreter, s.mem, field) {
                return s.to(ON);
            }
            s.set(FIELD, Value::object(field));
            let event = write.event(s, "input", 0);
            s.set(EVENT, event);
            let page = window::document(s.interpreter, s.mem);
            if renderer_dom::focus::focused(s.mem, page) == Some(field) {
                return s.to(TELLS);
            }
            let given = [
                Value::object(field),
                Value::int(focus::SCRIPTED | focus::PRESSED),
            ];
            s.run(web.refocus, given, GOT, TELLS)
        }
        TELLS => {
            let given = [s.at(EVENT), s.at(FIELD), Value::int(OUTSIDE)];
            s.run(web.dispatch, given, GOT, ON)
        }
        _ => {
            let part = s.at(PART).as_int().expect("a number");
            s.give(PART, Value::int(part + 1), WRITES)
        }
    }
}
