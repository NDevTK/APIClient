//! Clipboard API and events §7.2 ClipboardItem interface: what a script has for the clipboard, or what it read there, in each of its forms. As
//! Chrome 159 has it: what a form is given for is waited for, and is a Blob then.
//!
//! Residual. Not covered: `image/svg+xml`, and the formats of a site's own (`web a/b`). The next diffs build: that form on the system's clipboard,
//! and Chrome's map of such formats. Absence shows as: `ClipboardItem.supports("image/svg+xml")` that is false.

use crate::editing::clipboard_promise::leave;
use crate::given::{Given, GivenText};
use crate::member::{Built, NEW, does, next_type_error, steps, web};
use crate::{blob, body, exception, platform};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::builtins::promise::Reaction;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::store::Name;
use renderer_js::text;

/// The cells of one: the names of its forms, a promise for each, and of one that was read how much the document had written before.
const TYPES: u32 = 0;
const PROMISES: u32 = 1;
const READ_AT: u32 = 2;

/// The forms that the system's clipboard has here.
pub const PLAIN: &str = "text/plain";
pub const HTML: &str = "text/html";
pub const PNG: &str = "image/png";

pub fn is_supported(form: &str) -> bool {
    matches!(form, PLAIN | HTML | PNG)
}

pub fn row(mem: &mut Mem, cells: impl IntoIterator<Item = Value>) -> Value {
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

pub fn cell(mem: &Mem, row: Value, at: u32) -> Value {
    let cells = *mem.get(Row::at(row)).cells;
    cells.get(mem, at).expect("a cell of the row")
}

pub fn count(mem: &Mem, row: Value) -> u32 {
    let cells = *mem.get(Row::at(row)).cells;
    cells.len()
}

/// What the clipboard has, as an item that is over once the document writes something else there.
pub fn read(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    forms: Vec<(&str, Value)>,
) -> Ref<Object> {
    let store = interpreter.store;
    let types: Vec<_> = forms
        .iter()
        .map(|of| Value::name(store.name(of.0).0))
        .collect();
    let types = row(mem, types);
    let promises: Vec<_> = forms.into_iter().map(|of| of.1).collect();
    let promises = row(mem, promises);
    let leave = leave(interpreter, mem);
    let writes = Value::number(mem.get(leave).writes.into());
    let state = row(mem, [types, promises, writes]);
    platform::make(interpreter, mem, Home::ClipboardItem, state)
}

/// Its forms, and the promise for each.
pub fn parts(mem: &Mem, item: Value) -> Vec<(Name, Value)> {
    let state = platform::state(mem, item.as_object().expect("a ClipboardItem"));
    let [types, promises] = [TYPES, PROMISES].map(|at| cell(mem, state, at));
    let name = |at| cell(mem, types, at).as_name().expect("the name of a form");
    let all = 0..count(mem, types);
    all.map(|at| (Name(name(at)), cell(mem, promises, at)))
        .collect()
}

pub const ITEM: &[Built] = &[
    steps(NEW, 0, |s| {
        let given = s.given(0);
        let pairs = count(s.mem, given) / 2;
        if pairs == 0 {
            return next_type_error(s, "Empty dictionary argument");
        }
        let store = s.interpreter.store;
        let mut types = Vec::new();
        for at in 0..pairs {
            let form = cell(s.mem, given, 2 * at);
            let form = text::whole(store, s.mem, form).to_string();
            types.push(Value::name(store.name(&form).0));
        }
        let promises: Vec<_> = (0..pairs)
            .map(|at| cell(s.mem, given, 2 * at + 1))
            .collect();
        let types = row(s.mem, types);
        let promises = row(s.mem, promises);
        let state = row(s.mem, [types, promises, Value::HOLE]);
        let item = platform::make(s.interpreter, s.mem, Home::ClipboardItem, state);
        Next::Return(Value::object(item))
    }),
    does("types", |call: &mut Call<'_, '_>| {
        let types = cell(call.mem, platform::state(call.mem, call.this_node()), TYPES);
        let cells = *call.mem.get(Row::at(types)).cells;
        let cells = cells.copied(call.mem);
        let all = call.interpreter.array(call.mem, cells);
        let r = all.as_object().expect("an array");
        call.interpreter.restrict(call.mem, r, true);
        Ok(all)
    }),
    steps("getType", 0, |s| {
        let store = s.interpreter.store;
        let form = text::whole(store, s.mem, s.given(0)).to_string();
        let item = Value::object(s.this_node());
        let leave = leave(s.interpreter, s.mem);
        let written = s.mem.get(leave).writes;
        let read_at = cell(s.mem, platform::state(s.mem, s.this_node()), READ_AT);
        if read_at != Value::HOLE && read_at != Value::number(written.into()) {
            return exception::next(s, "InvalidStateError", "Clipboard data has changed");
        }
        let mut all = parts(s.mem, item).into_iter();
        let Some((name, promise)) = all.find(|of| store.text(of.0).to_string() == form) else {
            return exception::next(s, "NotFoundError", "The type was not found");
        };
        let result = s.interpreter.new_promise(s.mem);
        let with = row(s.mem, [result, Value::name(name.0)]);
        reacts(
            s.interpreter,
            s.mem,
            (promise, with),
            web(store).clipboard_type,
        );
        Next::Return(result)
    }),
    does("static supports", |call: &mut Call<'_, '_>| {
        let form = call.text_of(0).expect("it was converted").to_string();
        Ok(Value::boolean(is_supported(&form)))
    }),
];

/// Has the machine run once the promise is settled, with this row, what came of it, and whether that is why it failed.
pub fn reacts(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    (promise, with): (Value, Value),
    machine: renderer_js::machine::Machine,
) {
    let runs = Value::int(Reaction::Runs as i32);
    let reaction = [runs, Value::int(machine.number()), with, Value::HOLE];
    interpreter.react(mem, promise, &reaction);
}

/// UnionToBlobResolverFunction: what a form was given for is there, in `B`, or failed by that where `C` is true. `A`: the promise for the Blob and the
/// name of the form.
pub fn has_type(s: &mut Step<'_, '_>) -> Next {
    const MADE: usize = OWN;
    const THREW: i32 = 2;
    let store = s.interpreter.store;
    let [promise, name] = [0, 1].map(|at| cell(s.mem, s.at(A), at));
    if s.at(C) == Value::TRUE {
        s.interpreter.reject(s.mem, promise, s.at(B));
        return Next::Return(Value::UNDEFINED);
    }
    match s.stage() {
        0 => {
            s.catch_at(THREW);
            let to = Value::int(renderer_idl::TEXT_OR_BLOB.into());
            return s.run(web(store).convert, [s.at(B), to, Value::int(0)], MADE, 1);
        }
        THREW => {
            let why = s.caught();
            s.interpreter.reject(s.mem, promise, why);
            return Next::Return(Value::UNDEFINED);
        }
        _ => s.catch_no_more(),
    }
    let made = s.at(MADE);
    let made = match blob::of(store, s.mem, made) {
        Some(_) => made,
        None => {
            let bytes = body::encoded(store, s.mem, made);
            let kind = blob::kind_of(store, s.mem, name);
            let of = [bytes, kind, Value::HOLE];
            Value::object(blob::make(s.interpreter, s.mem, of, 0.0))
        }
    };
    s.interpreter.fulfil(s.mem, promise, made);
    Next::Return(Value::UNDEFINED)
}
