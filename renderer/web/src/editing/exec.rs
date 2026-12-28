//! `document.execCommand` and what is asked beside it, as Chrome 159 has them: the draft "execCommand" of the W3C, whose algorithms no browser
//! follows, by the names and the answers of Blink's EditorCommand.
//!
//! Residual. Not covered: lists, indents, the way a block is aligned, `formatBlock`, `fontSizeDelta`, `transpose`, `insertNewlineInQuotedContent`,
//! `findString`, `print` and `pasteAndMatchStyle`: a page that asks for one of those is told that it is not there. The next diffs build:
//! apply_block_element_command.cc and insert_list_command.cc. Absence shows as: an editor whose button for a list does nothing.

use crate::editing::commands::Separator;
use crate::editing::edits::{self, Kind};
use crate::editing::steps::Place;
use crate::editing::{clipboard, field_commands, frame_selection, undo};
use crate::given::{Given, GivenText};
use crate::member::{Built, does, steps, web};
use crate::state::States;
use crate::{document, markup, platform, window};
use renderer_dom::Tree;
use renderer_dom::focus;
use renderer_dom::node::Node;
use renderer_heap::{Mem, Ref, Value};
use renderer_js::builtins::Call;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Early, Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::property;
use renderer_js::store::Name;
use renderer_js::text;

/// The names of the commands that are there, in lower case, and what they do.
const COMMANDS: [(&str, Kind); 24] = [
    ("inserttext", Kind::InsertText),
    ("insertparagraph", Kind::InsertParagraph),
    ("insertlinebreak", Kind::InsertLineBreak),
    ("delete", Kind::DeleteBack),
    ("forwarddelete", Kind::DeleteOn),
    ("undo", Kind::Undo),
    ("redo", Kind::Redo),
    ("bold", Kind::Bold),
    ("italic", Kind::Italic),
    ("underline", Kind::Underline),
    ("strikethrough", Kind::StrikeThrough),
    ("subscript", Kind::Subscript),
    ("superscript", Kind::Superscript),
    ("forecolor", Kind::ForeColor),
    ("backcolor", Kind::BackColor),
    ("hilitecolor", Kind::BackColor),
    ("fontname", Kind::FontName),
    ("fontsize", Kind::FontSize),
    ("removeformat", Kind::RemoveFormat),
    ("createlink", Kind::CreateLink),
    ("unlink", Kind::Unlink),
    ("inserthtml", Kind::InsertHtml),
    ("inserthorizontalrule", Kind::InsertRule),
    ("insertimage", Kind::InsertImage),
];

const WITH_CSS: &str = "stylewithcss";
const USE_CSS: &str = "usecss";
const SEPARATOR: &str = "defaultparagraphseparator";

fn command(name: &str) -> Option<Kind> {
    let name = name.to_ascii_lowercase();
    COMMANDS.iter().find(|of| of.0 == name).map(|of| of.1)
}

/// The answers to a question about a command, which has none where that is not there.
fn asked(s: &mut Step<'_, '_>) -> Early<(bool, bool, String)> {
    let name = text::whole(s.interpreter.store, s.mem, s.given(0)).to_string();
    let is_on = match &name.to_ascii_lowercase()[..] {
        WITH_CSS => Some(edits::has_css(s.interpreter, s.mem)),
        SEPARATOR => {
            let separator = edits::separator(s.interpreter, s.mem);
            return Ok((false, false, separator.name().to_owned()));
        }
        _ => None,
    };
    if let Some(is_on) = is_on {
        return Ok((is_on, false, is_on.to_string()));
    }
    match command(&name) {
        Some(kind) => edits::asks(s, kind),
        None => Ok((false, false, String::new())),
    }
}

fn named(call: &Call<'_, '_>) -> String {
    call.text_of(0).expect("it was converted").to_string()
}

const COPY: &str = "copy";
const CUT: &str = "cut";
const SELECT_ALL: &str = "selectall";
const UNSELECT: &str = "unselect";

fn flag(interpreter: &Interpreter<'_>) -> Name {
    platform::own_name(interpreter.store, "a command is at work")
}

/// Does the command whose name is in `A`, with the value in `B`, which for markup is the element that has its nodes. Whether it was there and had a place, where that is not always so.
pub fn executes(s: &mut Step<'_, '_>) -> Next {
    let store = s.interpreter.store;
    let web = web(store);
    let said = |at: usize| text::whole(store, s.mem, s.at(at)).to_string();
    let (name, value) = (said(A).to_ascii_lowercase(), s.at(B));
    match &name[..] {
        SEPARATOR => {
            let to = match &said(B).to_ascii_lowercase()[..] {
                "div" => Separator::Div,
                "p" => Separator::Paragraph,
                _ => return Next::Return(Value::TRUE),
            };
            edits::set_separator(s.interpreter, s.mem, to);
            return Next::Return(Value::TRUE);
        }
        WITH_CSS | USE_CSS => {
            let is_off = said(B).eq_ignore_ascii_case("false");
            edits::set_css(s.interpreter, s.mem, is_off == (name == USE_CSS));
            return Next::Return(Value::TRUE);
        }
        COPY | CUT => {
            let given = [Value::boolean(name == CUT), Value::TRUE];
            return s.run_last(web.copies, given);
        }
        SELECT_ALL => {
            if !may_select_all(s.interpreter, s.mem) {
                return Next::Return(Value::FALSE);
            }
            let given = [Value::object(all_of(s))];
            return s.run_last(web.selects_all, given);
        }
        UNSELECT => {
            let state = frame_selection::of_page(s.interpreter, s.mem);
            if !has_place(s.interpreter, s.mem) {
                return Next::Return(Value::FALSE);
            }
            let page = window::document(s.interpreter, s.mem);
            let field = frame_selection::field(s.interpreter, s.mem, state);
            if let Some(field) = field.filter(|of| Some(*of) == focus::focused(s.mem, page)) {
                frame_selection::choose(s.interpreter, s.mem, field, (0, 0), false);
            }
            frame_selection::clear(s.interpreter, s.mem, state);
            return Next::Return(Value::TRUE);
        }
        _ => {}
    }
    let Some(kind) = command(&name) else {
        return Next::Return(Value::FALSE);
    };
    if let Kind::Undo | Kind::Redo = kind {
        let given = [Value::boolean(kind == Kind::Redo), Value::TRUE];
        return s.run_last(web.turns_back, given);
    }
    let given = match kind {
        Kind::InsertText
        | Kind::ForeColor
        | Kind::BackColor
        | Kind::FontName
        | Kind::FontSize
        | Kind::InsertRule
        | Kind::InsertImage
        | Kind::InsertHtml
        | Kind::CreateLink => value,
        _ => Value::HOLE,
    };
    if field_commands::takes(kind) && field_commands::open_field(s.interpreter, s.mem).is_some() {
        return s.run_last(web.does_in_field, [Value::int(kind as i32), given]);
    }
    let given = [Value::int(kind as i32), given, Value::TRUE];
    s.run_last(web.does_edit, given)
}

/// Whether something is selected, or the caret is where one writes: Blink's EnabledUnselect.
fn has_place(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let Some(state) = frame_selection::found(interpreter, mem) else {
        return false;
    };
    frame_selection::is_range(interpreter, mem, state)
        || edits::host(interpreter, mem).is_some()
        || field_commands::open_field(interpreter, mem).is_some()
}

/// Blink's EnabledSelectAll: a host with nothing in it has no all.
fn may_select_all(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let host = edits::host(interpreter, mem);
    host.is_none_or(|host| !mem.get(host).first().is_none())
}

/// What all of is selected in by a script: the field or the host of the selection, or of the focus where nothing is selected, or the body.
fn all_of(s: &Step<'_, '_>) -> Ref<Node> {
    let (interpreter, mem) = (&*s.interpreter, &*s.mem);
    let state = frame_selection::found(interpreter, mem);
    let of = state.and_then(|state| {
        let field = frame_selection::field(interpreter, mem, state);
        field.or_else(|| edits::host(interpreter, mem))
    });
    let is_none =
        state.is_none_or(|state| frame_selection::places(interpreter, mem, state).is_none());
    let states = States {
        store: interpreter.store,
        mem,
    };
    let page = window::document(interpreter, mem);
    let focused = focus::focused(mem, page).filter(|_| is_none);
    let of = of.or(focused.filter(|r| edits::host_of(states, Place::Tree((*r, 0))).is_some()));
    of.unwrap_or_else(|| document::body(mem, page).some().unwrap_or(page))
}

pub const DOCUMENT: &[Built] = &[
    steps("execCommand", 0, |s| {
        const GOT: usize = OWN;
        const VALUE: usize = OWN + 1;
        let page = window::document(s.interpreter, s.mem);
        let key = flag(s.interpreter);
        match s.stage() {
            0 => {
                // Blink's Document::execCommand: a listener that hears of a command does none.
                if property::kept(s.interpreter.store, s.mem, page, key) == Some(Value::TRUE) {
                    return Next::Return(Value::FALSE);
                }
                platform::keep(s.interpreter, s.mem, page, key, Value::TRUE);
                let name = text::whole(s.interpreter.store, s.mem, s.given(0)).to_string();
                if command(&name) == Some(Kind::InsertHtml) {
                    return markup::for_edits(s, 2, VALUE);
                }
                s.give(VALUE, s.given(2), 1)
            }
            1 => {
                let given = [s.given(0), s.at(VALUE)];
                s.run(web(s.interpreter.store).executes, given, GOT, 2)
            }
            _ => {
                platform::keep(s.interpreter, s.mem, page, key, Value::FALSE);
                // One that says nothing was done.
                Next::Return(Value::boolean(s.at(GOT) != Value::FALSE))
            }
        }
    }),
    steps("queryCommandState", 0, |s| match asked(s) {
        Ok(found) => Next::Return(Value::boolean(found.0)),
        Err(next) => next,
    }),
    steps("queryCommandIndeterm", 0, |s| match asked(s) {
        Ok(found) => Next::Return(Value::boolean(found.1)),
        Err(next) => next,
    }),
    steps("queryCommandValue", 0, |s| match asked(s) {
        Ok(found) => Next::Return(text::of_str(s.mem, &found.2)),
        Err(next) => next,
    }),
    does("queryCommandSupported", |call| {
        const OWN: [&str; 7] = [
            SEPARATOR, WITH_CSS, USE_CSS, COPY, CUT, SELECT_ALL, UNSELECT,
        ];
        let name = named(call).to_ascii_lowercase();
        let is_there = command(&name).is_some() || OWN.contains(&&name[..]);
        Ok(Value::boolean(is_there))
    }),
    steps("queryCommandEnabled", 0, |s| {
        let name = text::whole(s.interpreter.store, s.mem, s.given(0)).to_string();
        let name = name.to_ascii_lowercase();
        let (interpreter, mem) = (&*s.interpreter, &*s.mem);
        let is_on = match &name[..] {
            COPY | CUT => return clipboard::asks(s, name == CUT),
            SELECT_ALL => may_select_all(interpreter, mem),
            UNSELECT => has_place(interpreter, mem),
            SEPARATOR | WITH_CSS | USE_CSS => true,
            _ => match command(&name) {
                Some(kind @ (Kind::Undo | Kind::Redo)) => {
                    undo::has(interpreter, mem, kind == Kind::Redo)
                }
                Some(kind) => {
                    let is_in_field = field_commands::takes(kind)
                        && field_commands::open_field(interpreter, mem).is_some();
                    is_in_field || edits::host(interpreter, mem).is_some()
                }
                None => false,
            },
        };
        Next::Return(Value::boolean(is_on))
    }),
];
