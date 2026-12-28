//! Blink's UndoStack: what was done to what is edited and to the fields of a page, each step with the selection before it and behind it. What
//! the person types on is one step, until the caret is somewhere else.

use crate::editing::edits::Kind;
use crate::editing::steps::Place;
use crate::platform;
use crate::state::States;
use crate::window;
use renderer_dom::node::{self, Node};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::property;

/// What a step has: a cell each.
#[derive(Clone, Copy)]
enum Cell {
    /// The host or the field, which hears of it.
    Host,
    /// The changes, as `edits::applies` takes them.
    Changes,
    /// The ends of the selection before it and behind it, a node and an offset each.
    Before,
    Behind = 6,
    /// Whether more that is typed is of it.
    Open = 10,
    /// The command that began it, and the last.
    First,
    Last,
}

const CELLS: usize = 13;

/// UndoStack's kMaximumUndoStackDepth, of which a page has as many as Chrome gives it.
const MOST: u32 = 1000;

pub type Entry = Ref<Row>;

/// What is to be undone, and what is to be done again.
fn stacks(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<[Ref<Row>; 2]> {
    let page = window::document(interpreter, mem);
    let key = platform::own_name(interpreter.store, "undo");
    let kept = property::kept(interpreter.store, mem, page, key)?;
    let cells = *mem.get(Row::at(kept)).cells;
    let at = |i| Row::at(cells.get(mem, i).expect("there are two"));
    Some([at(0), at(1)])
}

fn made(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> [Ref<Row>; 2] {
    if let Some(found) = stacks(interpreter, mem) {
        return found;
    }
    let both = [0; 2].map(|_| Row::value(Row::of(mem, List::default())));
    let row = List::default().extend(mem, both);
    let row = Row::value(Row::of(mem, row));
    let page = window::document(interpreter, mem);
    let key = platform::own_name(interpreter.store, "undo");
    platform::keep(interpreter, mem, page, key, row);
    both.map(Row::at)
}

fn cell(mem: &Mem, entry: Entry, at: usize) -> Value {
    let cells = *mem.get(entry).cells;
    cells.get(mem, at as u32).expect("a step has each")
}

fn set(mem: &mut Mem, entry: Entry, at: usize, value: Value) {
    let cells = *mem.get(entry).cells;
    cells.set(mem, at as u32, value);
}

fn last(mem: &Mem, stack: Ref<Row>) -> Option<Entry> {
    let cells = *mem.get(stack).cells;
    let at = cells.len().checked_sub(1)?;
    cells.get(mem, at).map(Row::at)
}

fn written(ends: [Place; 2]) -> [Value; 4] {
    let [a, b] = ends.map(|end| match end {
        Place::Tree((r, at)) | Place::Field(r, at) => [Value::object(r), Value::int(at as i32)],
    });
    [a[0], a[1], b[0], b[1]]
}

/// The step that is typed on by this command where the selection is now, if there is one of this host. What is composed goes on wherever the
/// selection is in it.
pub fn open(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    (host, kind): (Ref<Node>, Kind),
    at: [Place; 2],
) -> Option<Entry> {
    let entry = last(mem, stacks(interpreter, mem)?[0])?;
    let is_open = cell(mem, entry, Cell::Open as usize) == Value::TRUE
        && cell(mem, entry, Cell::Host as usize) == Value::object(host);
    let stands =
        |(i, value): (usize, &Value)| cell(mem, entry, Cell::Behind as usize + i) == *value;
    let is_composed = kind == Kind::Compose && kinds(mem, entry)[1] == Kind::Compose;
    let is_one = is_composed || written(at).iter().enumerate().all(stands);
    (is_open && is_one).then_some(entry)
}

/// The commands that began and ended a step so far.
pub fn kinds(mem: &Mem, entry: Entry) -> [Kind; 2] {
    [Cell::First, Cell::Last].map(|of| {
        let number = cell(mem, entry, of as usize).as_int();
        Kind::of(number.expect("the number of a command"))
    })
}

/// Notes what a command did: `changes` is a list for `edits::applies`. What is typed goes on with the step that is open.
pub fn note(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (host, kind): (Ref<Node>, Kind),
    changes: Ref<Row>,
    [before, behind]: [[Place; 2]; 2],
) {
    let [undone, done] = made(interpreter, mem);
    mem.edit(done).cells = List::default();
    let number = Value::int(kind as i32);
    let on =
        open(interpreter, mem, (host, kind), before).filter(|on| kind.goes_on(kinds(mem, *on)));
    if let Some(on) = on {
        let all = Row::at(cell(mem, on, Cell::Changes as usize));
        let more = *mem.get(changes).cells;
        for at in 0..more.len() {
            let value = more.get(mem, at).expect("inside the list");
            Row::push(mem, all, value);
        }
        for (i, value) in written(behind).into_iter().enumerate() {
            set(mem, on, Cell::Behind as usize + i, value);
        }
        set(mem, on, Cell::Last as usize, number);
        return;
    }
    let mut cells = [Value::HOLE; CELLS];
    cells[Cell::Host as usize] = Value::object(host);
    cells[Cell::Changes as usize] = Row::value(changes);
    let (first, second) = (Cell::Before as usize, Cell::Behind as usize);
    cells[first..first + 4].copy_from_slice(&written(before));
    cells[second..second + 4].copy_from_slice(&written(behind));
    cells[Cell::Open as usize] = Value::boolean(kind.is_typed());
    cells[Cell::First as usize] = number;
    cells[Cell::Last as usize] = number;
    let cells = List::default().extend(mem, cells);
    let entry = Row::value(Row::of(mem, cells));
    let all = *mem.get(undone).cells;
    if all.len() == MOST {
        let kept: Vec<Value> = (1..MOST).filter_map(|at| all.get(mem, at)).collect();
        mem.edit(undone).cells = List::default().extend(mem, kept);
    }
    Row::push(mem, undone, entry);
}

/// Nothing more is typed to the last step: the person moved the caret.
pub fn closes(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    if let Some([undone, _]) = stacks(interpreter, mem)
        && let Some(entry) = last(mem, undone)
    {
        set(mem, entry, Cell::Open as usize, Value::FALSE);
    }
}

/// Whether there is something to undo, or to do again.
pub fn has(interpreter: &Interpreter<'_>, mem: &Mem, is_again: bool) -> bool {
    let stacks = stacks(interpreter, mem);
    stacks.is_some_and(|both| {
        let cells = *mem.get(both[usize::from(is_again)]).cells;
        cells
            .iter(mem)
            .any(|entry| !is_gone(interpreter, mem, Row::at(entry)))
    })
}

/// Whether a step is of a field that left the document: its editor is no more. One of a host stays.
fn is_gone(interpreter: &Interpreter<'_>, mem: &Mem, entry: Entry) -> bool {
    let states = States {
        store: interpreter.store,
        mem,
    };
    let host = host(mem, entry);
    states.is_one(host, &["input", "textarea"]) && !node::is_connected(mem, host)
}

/// Takes the step that is undone or done again next, which the other of the two has then.
pub fn takes(interpreter: &Interpreter<'_>, mem: &mut Mem, is_again: bool) -> Option<Entry> {
    let both = stacks(interpreter, mem)?;
    let (from, to) = (both[usize::from(is_again)], both[usize::from(!is_again)]);
    let mut entry;
    loop {
        entry = last(mem, from)?;
        let cells = std::mem::take(&mut mem.edit(from).cells);
        let count = cells.len() - 1;
        mem.edit(from).cells = cells.cut(mem, count);
        if !is_gone(interpreter, mem, entry) {
            break;
        }
    }
    set(mem, entry, Cell::Open as usize, Value::FALSE);
    Row::push(mem, to, Row::value(entry));
    Some(entry)
}

pub fn host(mem: &Mem, entry: Entry) -> Ref<Node> {
    node::of_value(cell(mem, entry, Cell::Host as usize))
}

pub fn changes(mem: &Mem, entry: Entry) -> Value {
    cell(mem, entry, Cell::Changes as usize)
}

/// Where the selection is once the step is undone, or done again.
pub fn ends(mem: &Mem, entry: Entry, is_again: bool) -> [(Ref<Node>, u32); 2] {
    let from = if is_again { Cell::Behind } else { Cell::Before } as usize;
    let at = |i: usize| {
        let r = cell(mem, entry, from + i).as_object();
        let offset = cell(mem, entry, from + i + 1).as_int();
        (r.expect("a node"), offset.expect("a place") as u32)
    };
    [at(0), at(2)]
}
