//! `document.execCommand` and what is asked beside it, as Chrome 159 has them: the draft "execCommand" of the W3C, whose algorithms no browser
//! follows, by the names and the answers of Blink's EditorCommand.
//!
//! Residual. Not covered: lists, indents, the way a block is aligned and `formatBlock`: a page that asks for one of those is told that it is not
//! there. The next diffs build: apply_block_element_command.cc and insert_list_command.cc. Absence shows as: an editor whose button for a
//! list does nothing.

use crate::editing::commands::Separator;
use crate::editing::edits::{self, Kind};
use crate::editing::undo;
use crate::given::{Given, GivenText};
use crate::markup;
use crate::member::{Built, does, steps, web};
use renderer_heap::Value;
use renderer_js::builtins::Call;
use renderer_js::machine::{Early, Next, OWN, Step};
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

pub const DOCUMENT: &[Built] = &[
    steps("execCommand", 0, |s| {
        let store = s.interpreter.store;
        let said = |at: usize| {
            let given = s.given(at);
            text::whole(store, s.mem, given).to_string()
        };
        let (name, value) = (said(0), s.given(2));
        if name.eq_ignore_ascii_case(SEPARATOR) {
            let to = match &said(2).to_ascii_lowercase()[..] {
                "div" => Separator::Div,
                "p" => Separator::Paragraph,
                _ => return Next::Return(Value::TRUE),
            };
            edits::set_separator(s.interpreter, s.mem, to);
            return Next::Return(Value::TRUE);
        }
        if name.eq_ignore_ascii_case(WITH_CSS) || name.eq_ignore_ascii_case(USE_CSS) {
            let is_off = said(2).eq_ignore_ascii_case("false");
            let is_on = is_off == name.eq_ignore_ascii_case(USE_CSS);
            edits::set_css(s.interpreter, s.mem, is_on);
            return Next::Return(Value::TRUE);
        }
        let Some(kind) = command(&name) else {
            return Next::Return(Value::FALSE);
        };
        if let Kind::Undo | Kind::Redo = kind {
            let given = [Value::boolean(kind == Kind::Redo), Value::TRUE];
            return s.run_last(web(store).turns_back, given);
        }
        let given = match kind {
            Kind::InsertText
            | Kind::ForeColor
            | Kind::BackColor
            | Kind::FontName
            | Kind::FontSize
            | Kind::InsertRule
            | Kind::InsertImage
            | Kind::CreateLink => value,
            Kind::InsertHtml if s.stage() == 0 => return markup::for_edits(s, 2, OWN),
            Kind::InsertHtml => s.at(OWN),
            _ => Value::HOLE,
        };
        let given = [Value::int(kind as i32), given, Value::TRUE];
        s.run_last(web(store).does_edit, given)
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
        let name = named(call);
        let is_there = command(&name).is_some() || name.eq_ignore_ascii_case(SEPARATOR);
        Ok(Value::boolean(is_there))
    }),
    does("queryCommandEnabled", |call| {
        let name = named(call);
        let is_there = match command(&name) {
            Some(kind @ (Kind::Undo | Kind::Redo)) => {
                undo::has(call.interpreter, call.mem, kind == Kind::Redo)
            }
            Some(_) => edits::host(call.interpreter, call.mem).is_some(),
            None => false,
        };
        Ok(Value::boolean(
            is_there || name.eq_ignore_ascii_case(SEPARATOR),
        ))
    }),
];
