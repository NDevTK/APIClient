//! What the documents of two renderers say to each other on the paths of their solvers. Each window that a page speaks with has a line of what was
//! said and heard there, which parts where paths do. An event is known by how many messages its page had posted with it and by what all of these
//! were (`others::posted_first`), so what two paths said alike is one event, and those of a path that the visit takes are the visit's.
//!
//! docs/renderer-design.md section 12 "What the solver does with them" says to which path an event goes.

use crate::member::{thread, web};
use crate::others::{self, posting};
use crate::{frames, kept, tasks};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::bytes::Bytes;
use renderer_js::interpret::Interpreter;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::realm::Intrinsic;

/// A message to a window of another renderer: how many its page had posted with it, wherever they went, and what tells these from any others. One of the visit
/// has no digest, and how many went from the one window to the other with it. The place 0 is that of none.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Event {
    pub place: u32,
    pub digest: Option<u32>,
}

/// A message to a window of another renderer that a path posted which is not the visit's.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Said {
    /// The number of the window that posts, and of that which is to have it.
    pub windows: [u32; 2],
    /// The origin that alone is to have it, or `*`.
    pub target: String,
    pub value: Vec<u8>,
    pub is: Event,
    /// How many this window had said to that one before, the last of them, and the last that it had heard from there.
    pub count: u32,
    pub before: Event,
    pub heard: Event,
}

/// The cells of a `Row` of `Posting::talks`: the two windows, how many were said there and how many the page had posted with the last of them, and the place and
/// the digest of the last that was heard, with a hole for one of the visit.
const CELLS: usize = 6;
const COUNT: u32 = 2;
const SAID: u32 = 3;
const HEARD: u32 = 4;

fn talk(interpreter: &Interpreter<'_>, mem: &Mem, windows: [u32; 2]) -> Option<Ref<Row>> {
    let all = mem.get(posting(interpreter, mem)).talks.iter(mem);
    all.map(Row::at).find(|row| {
        let cells = *mem.get(*row).cells;
        let of = [0, 1].map(|i| cells.get(mem, i).and_then(Value::as_number));
        of == windows.map(|number| Some(f64::from(number)))
    })
}

fn begun(interpreter: &Interpreter<'_>, mem: &mut Mem, windows: [u32; 2]) -> Ref<Row> {
    if let Some(row) = talk(interpreter, mem, windows) {
        return row;
    }
    let [own, other] = windows.map(|number| Value::number(number.into()));
    let none = Value::int(0);
    let cells: [Value; CELLS] = [own, other, none, none, none, Value::HOLE];
    let cells = List::default().extend(mem, cells);
    let row = Row::of(mem, cells);
    let of = posting(interpreter, mem);
    let all = std::mem::take(&mut mem.edit(of).talks);
    let all = all.push(mem, Row::value(row));
    mem.edit(of).talks = all;
    row
}

fn number(mem: &Mem, row: Ref<Row>, at: u32) -> Option<u32> {
    let cell = mem
        .get(row)
        .cells
        .get(mem, at)
        .expect("each cell of a talk");
    Some(cell.as_number()? as u32)
}

fn last_heard(mem: &Mem, row: Ref<Row>) -> Event {
    Event {
        place: number(mem, row, HEARD).expect("a place"),
        digest: number(mem, row, HEARD + 1),
    }
}

/// Where a window stands with one of another renderer.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Talk {
    /// Its number and that of the other.
    pub windows: [u32; 2],
    /// How many messages it posted to that one, and the last that it heard from there.
    pub count: u32,
    pub heard: Event,
}

/// All that are, in the order in which they began.
pub fn all(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<Talk> {
    let of = |row| Talk {
        windows: [0, 1].map(|at| number(mem, row, at).expect("a window")),
        count: number(mem, row, COUNT).expect("a count"),
        heard: last_heard(mem, row),
    };
    let all = mem.get(posting(interpreter, mem)).talks.iter(mem);
    all.map(|row| of(Row::at(row))).collect()
}

/// The window hears this one from the other.
pub fn hears(interpreter: &Interpreter<'_>, mem: &mut Mem, windows: [u32; 2], is: Event) {
    let row = begun(interpreter, mem, windows);
    let digest = is.digest.map_or(Value::HOLE, |of| Value::number(of.into()));
    let cells = *mem.get(row).cells;
    cells.set(mem, HEARD, Value::number(is.place.into()));
    cells.set(mem, HEARD + 1, digest);
}

/// The window posts the last of the messages that the page has posted, with `value` as `kept::write` has it. `is_told`: it is to be said as [`Said`].
pub fn says(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (windows, target): ([u32; 2], String),
    value: Ref<Row>,
    is_told: bool,
) {
    let row = begun(interpreter, mem, windows);
    let all = mem.get(posting(interpreter, mem)).posted.len();
    let event = |interpreter: &Interpreter<'_>, mem: &Mem, place| Event {
        place,
        digest: (place > 0).then(|| {
            let digest = others::posted_first(interpreter, mem, place);
            digest.expect("it was posted")
        }),
    };
    let [count, before] = [COUNT, SAID].map(|at| number(mem, row, at).expect("a count"));
    let cells = *mem.get(row).cells;
    cells.set(mem, COUNT, Value::number((count + 1).into()));
    cells.set(mem, SAID, Value::number(all.into()));
    if !is_told {
        return;
    }
    let said = Said {
        windows,
        target,
        value: kept::bytes(interpreter, mem, value),
        is: event(interpreter, mem, all),
        count,
        before: event(interpreter, mem, before),
        heard: last_heard(mem, row),
    };
    thread(interpreter).said.push(said);
}

/// A window of this renderer is to hear this from the other: `value` as `kept::bytes` gave it, from a document of `origin`. `name`: how the sources begin that
/// stand for its unknown texts. Whether it is there.
pub fn arrives(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (windows, is): ([u32; 2], Event),
    (origin, value, name): (&str, &[u8], &str),
) -> bool {
    let [to, from] = windows.map(|number| others::find(interpreter, mem, number));
    let (Some(to), Some(from)) = (to, from) else {
        return false;
    };
    hears(interpreter, mem, windows, is);
    let source = frames::global(interpreter, mem, from);
    let origin = Value::name(interpreter.store.name(origin).0);
    // Its window is made if nobody asked for it.
    frames::global(interpreter, mem, to);
    let Some(realm) = frames::realm_here(mem, to) else {
        return false;
    };
    let texts = kept::sought(mem, value);
    let name = |i: usize| interpreter.store.name(&format!("{name}, text {}", i + 1)).0;
    let texts: Vec<_> = (0..)
        .zip(texts)
        .flat_map(|(i, held)| [Value::name(name(i)), held])
        .collect();
    let texts = List::default().extend(mem, texts);
    let texts = Row::value(Row::of(mem, texts));
    let bytes = Bytes::of(mem, value.len() as u32, None);
    Bytes::set_row(mem, bytes, 0, value);
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        let global = Value::object(interpreter.intrinsic(mem, Intrinsic::Global));
        let bytes = Value::handle::<{ tag::STATE }, _>(bytes);
        let given = [texts, bytes, global, source, origin];
        let deliver = web(interpreter.store).deliver_said;
        tasks::queue(interpreter, mem, deliver, given);
    });
    true
}
