//! Notifications API §2 Notifications and §3 API: what a page and a service worker have shown, and whether they may, with the texts of Chrome 159.
//!
//! Where nobody has the page before them the person's answer is a source of theirs, and all that they may say is a path. There what is shown stands in
//! the path's world alone: a registration has its notifications (`service_workers`), and one that a page makes tells of itself.
//!
//! Residual. Not covered: a person who allows it, so who has the page before them is asked nothing and sees none. The next diff builds: `Permission` of
//! the zone for it, and the message that shows one. Absence shows as: `requestPermission()` that is answered `default` at once.

use crate::clone;
use crate::editing::clipboard_promise::leave;
use crate::given::Given;
use crate::member::{Built, NEW, does, next_type_error, steps, thread, web};
use crate::service_workers::{self, registered_at};
use crate::url_record::answer;
use crate::{event, frames, platform, tasks, window, worker};
use renderer_content::code::Compare;
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::store::{Name, Store};
use renderer_js::unknown::Question;
use renderer_js::{need, text};

/// The cells of a notification: the members of NotificationOptions in the order of their names, its title, and the registration that it is of (§2 "service
/// worker registration"), or a hole.
const ACTIONS: u32 = 0;
const DATA: u32 = 3;
const RENOTIFY: u32 = 9;
const SILENT: u32 = 11;
const TAG: u32 = 12;
const TIMESTAMP: u32 = 13;
const VIBRATE: u32 = 14;
const TITLE: u32 = 15;
const OF: u32 = 16;

/// §2 "maximum number of actions".
const MAX_ACTIONS: u32 = 2;

/// The sources of a path: whether the person allows it, and what they say once they are asked.
pub const PERMISSION: &str = "permission to show notifications";
pub const ANSWER: &str = "answer to the question for notifications";

const DEFAULT: &str = "default";
pub const GRANTED: &str = "granted";
const DENIED: &str = "denied";

fn cells(mem: &Mem, r: Ref<Object>) -> Cells {
    *mem.get(Row::at(platform::state(mem, r))).cells
}

/// A cell, where an address that nobody gave is no text.
fn cell(call: &Call<'_, '_>, i: u32) -> Value {
    let cell = cells(call.mem, call.this_node()).get(call.mem, i);
    match cell.expect("each member") {
        Value::HOLE => Value::name(Name::EMPTY.0),
        v => v,
    }
}

/// An [SameObject] list: a frozen array from when it is first asked for.
fn frozen(call: &mut Call<'_, '_>, i: u32) -> Value {
    let cells = cells(call.mem, call.this_node());
    let kept = cells.get(call.mem, i).expect("each member");
    if kept.as_object().is_some() {
        return kept;
    }
    let list = kept.as_handle::<{ tag::STATE }, Row>();
    let list = list.map_or(Cells::default(), |list| *call.mem.get(list).cells);
    let list = list.copied(call.mem);
    let array = call.interpreter.array(call.mem, list);
    let r = array.as_object().expect("an array");
    call.interpreter.restrict(call.mem, r, true);
    cells.set(call.mem, i, array);
    array
}

fn word(store: &Store, of: &str) -> Value {
    Value::name(store.name(of).0)
}

/// Whether the document may have the leave at all: Chrome 159 has none of an insecure one, nor of a frame in a page of another origin.
fn may_ask(interpreter: &Interpreter<'_>, mem: &mut Mem) -> bool {
    if !window::is_secure(interpreter, mem) {
        return false;
    }
    let own = window::origin(interpreter, mem);
    let own = text::whole(interpreter.store, mem, own);
    let frame = frames::current(interpreter, mem);
    let all = frames::ancestors(interpreter, mem, frame);
    let is_own = |of: Value| text::whole(interpreter.store, mem, of) == own;
    all.into_iter().all(is_own)
}

/// The path is one on which the person allowed it.
pub fn is_granted(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let leave = leave(interpreter, mem);
    mem.edit(leave).notifies = word(interpreter.store, GRANTED);
}

/// The machine of §3.4 "get the notifications permission state", which gives a NotificationPermission. A path has one answer for all its reads.
pub fn state(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    let store = s.interpreter.store;
    let leave = leave(s.interpreter, s.mem);
    if s.stage() != 0 {
        let got = s.at(GOT);
        s.mem.edit(leave).notifies = got;
        return Next::Return(got);
    }
    let known = s.mem.get(leave).notifies;
    if !may_ask(s.interpreter, s.mem) {
        return Next::Return(word(store, DENIED));
    }
    if known != Value::HOLE {
        return Next::Return(known);
    }
    if thread(s.interpreter).has_person {
        return Next::Return(word(store, DEFAULT));
    }
    let given = [word(store, PERMISSION), word(store, DEFAULT)];
    s.run(Machine::ReadSource, given, GOT, 1)
}

/// Puts that into the cell.
pub fn reads_state(s: &mut Step<'_, '_>, into: usize, then: i32) -> Next {
    s.run(web(s.interpreter.store).notification_state, [], into, then)
}

/// Whether the state in the cell is this one.
fn is_state(s: &Step<'_, '_>, cell: usize, of: &str) -> Result<bool, Next> {
    let of = word(s.interpreter.store, of);
    answer(s, Question::Compare(Compare::StrictEqual, s.at(cell), of))
}

pub fn is_allowed(s: &Step<'_, '_>, cell: usize) -> Result<bool, Next> {
    is_state(s, cell, GRANTED)
}

pub fn is_open(s: &Step<'_, '_>, cell: usize) -> Result<bool, Next> {
    is_state(s, cell, DEFAULT)
}

/// Asks the person where the state in the cell says that nobody did, and leaves there what holds from then on: the stages from `first` on to `then`,
/// two of them.
pub fn asks(s: &mut Step<'_, '_>, cell: usize, first: i32, then: i32) -> Next {
    let store = s.interpreter.store;
    if s.stage() == first {
        if thread(s.interpreter).has_person || !need!(is_open(s, cell)) {
            return s.to(then);
        }
        let given = [word(store, ANSWER), word(store, DEFAULT)];
        return s.run(Machine::ReadSource, given, cell, first + 1);
    }
    let leave = leave(s.interpreter, s.mem);
    let said = s.at(cell);
    s.mem.edit(leave).notifies = said;
    s.to(then)
}

/// §3.3 requestPermission()
fn requests(s: &mut Step<'_, '_>) -> Next {
    const PROMISE: usize = OWN;
    const STATE: usize = OWN + 1;
    const HAS: i32 = 1;
    const SAID: i32 = 3;
    match s.stage() {
        0 => {
            let promise = s.interpreter.new_promise(s.mem);
            s.set(PROMISE, promise);
            reads_state(s, STATE, HAS)
        }
        SAID => {
            let given = [s.at(PROMISE), s.given(0), s.at(STATE)];
            let asked = web(s.interpreter.store).permission_asked;
            tasks::queue(s.interpreter, s.mem, asked, given);
            Next::Return(s.at(PROMISE))
        }
        _ => asks(s, STATE, HAS, SAID),
    }
}

pub const MEMBERS: &[Built] = &[
    steps(NEW, 2, construct),
    steps("permission", 1, |s| match s.stage() {
        0 => reads_state(s, OWN, 1),
        // Chrome 159 has this for a worker, where nobody can be asked.
        _ if worker::of_realm(s.mem, s.interpreter.realm).is_some() && need!(is_open(s, OWN)) => {
            Next::Return(word(s.interpreter.store, DENIED))
        }
        _ => Next::Return(s.at(OWN)),
    }),
    does("maxActions", |_| Ok(Value::int(MAX_ACTIONS as i32))),
    steps("requestPermission", 2, requests),
    does("title", |call| Ok(cell(call, TITLE))),
    does("badge", |call| Ok(cell(call, 1))),
    does("body", |call| Ok(cell(call, 2))),
    does("data", |call| Ok(cell(call, DATA))),
    does("dir", |call| Ok(cell(call, 4))),
    does("icon", |call| Ok(cell(call, 5))),
    does("image", |call| Ok(cell(call, 6))),
    does("lang", |call| Ok(cell(call, 7))),
    does("renotify", |call| Ok(cell(call, RENOTIFY))),
    does("requireInteraction", |call| Ok(cell(call, 10))),
    // Chrome 159 has false for one that says nothing.
    does("silent", |call| {
        Ok(Value::boolean(cell(call, SILENT) == Value::TRUE))
    }),
    does("tag", |call| Ok(cell(call, TAG))),
    does("timestamp", |call| Ok(cell(call, TIMESTAMP))),
    does("vibrate", |call| Ok(frozen(call, VIBRATE))),
    does("actions", |call| Ok(frozen(call, ACTIONS))),
    does("close", |call| {
        closes(call);
        Ok(Value::UNDEFINED)
    }),
];

/// The task of requestPermission(), on its promise, the callback or a hole, and what is said.
pub fn permission_asked(s: &mut Step<'_, '_>) -> Next {
    let (promise, callback, said) = (s.at(A), s.at(B), s.at(C));
    match s.stage() {
        0 => s.run(Machine::Settle, [promise, said, Value::FALSE], OWN, 1),
        1 if callback != Value::HOLE => {
            s.catch_at(3);
            s.call(callback, Value::UNDEFINED, &[said], OWN, 2)
        }
        3 => {
            let error = s.caught();
            s.run_last(web(s.interpreter.store).report, [error])
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// Why what `showNotification()` or the constructor was given is none, with the options of the argument 1, as Chrome 159 judges it.
fn refused(s: &Step<'_, '_>, is_persistent: bool) -> Option<&'static str> {
    let of = |i| s.given_field(1, i);
    let row = |v: Value| {
        let row = v.as_handle::<{ tag::STATE }, Row>()?;
        Some(s.mem.get(row).cells.len())
    };
    let has_no_tag = || text::whole(s.interpreter.store, s.mem, of(TAG)).is_empty();
    if of(SILENT) == Value::TRUE && of(VIBRATE) != Value::HOLE {
        return Some("Silent notifications must not specify vibration patterns.");
    }
    if of(RENOTIFY) == Value::TRUE && has_no_tag() {
        return Some("Notifications which set the renotify flag must specify a non-empty tag.");
    }
    let has_actions = !is_persistent && row(of(ACTIONS)).is_some_and(|count| count > 0);
    has_actions.then_some(
        "Actions are only supported for persistent notifications shown using ServiceWorkerRegistration.showNotification().",
    )
}

/// §3.1 "create a notification": its row, of the arguments of the member that runs, with this copy of its data.
fn row_of(s: &mut Step<'_, '_>, data: Value, of: Value) -> Value {
    let options = *s.mem.get(Row::at(s.given(1))).cells;
    let mut cells: Vec<Value> = options.iter(s.mem).collect();
    cells[DATA as usize] = data;
    if cells[TIMESTAMP as usize] == Value::HOLE {
        cells[TIMESTAMP as usize] = Value::number(s.interpreter.now(s.mem).floor());
    }
    let vibrate = cells[VIBRATE as usize];
    if vibrate.as_number().is_some() {
        let one = List::default().push(s.mem, vibrate);
        cells[VIBRATE as usize] = Row::value(Row::of(s.mem, one));
    }
    if let Some(row) = cells[ACTIONS as usize].as_handle::<{ tag::STATE }, Row>() {
        let first = s.mem.get(row).cells.iter(s.mem);
        let first = Vec::from_iter(first.take(MAX_ACTIONS as usize));
        let first = List::default().extend(s.mem, first);
        cells[ACTIONS as usize] = Row::value(Row::of(s.mem, first));
    }
    cells.extend([s.given(0), of]);
    debug_assert_eq!(cells.len(), OF as usize + 1, "each cell");
    let cells = List::default().extend(s.mem, cells);
    Row::value(Row::of(s.mem, cells))
}

fn copies(s: &mut Step<'_, '_>, data: Value, into: usize, then: i32) -> Next {
    let seen = clone::standing(s, &[]);
    clone::run(s, data, seen, into, then)
}

/// §3.1 new Notification()
fn construct(s: &mut Step<'_, '_>) -> Next {
    const COPY: usize = OWN;
    const STATE: usize = OWN + 1;
    const COPIED: i32 = 1;
    const MAY: i32 = 2;
    match s.stage() {
        0 if service_workers::scope::here(s.interpreter, s.mem).is_some() => {
            next_type_error(s, "Illegal constructor.")
        }
        0 => {
            if let Some(why) = refused(s, false) {
                return next_type_error(s, why);
            }
            let data = s.given_field(1, DATA);
            copies(s, data, COPY, COPIED)
        }
        COPIED => reads_state(s, STATE, MAY),
        _ => {
            let kind = match need!(is_allowed(s, STATE)) {
                true => "show",
                false => "error",
            };
            let row = row_of(s, s.at(COPY), Value::HOLE);
            let r = platform::make(s.interpreter, s.mem, Home::Notification, row);
            // §2.5 "show": without the permission it fires `error`.
            let event = event::create(s.interpreter, s.mem, Home::Event, kind, 0, &[]);
            let given = [Value::object(event), Value::object(r), Value::int(0)];
            let dispatch = web(s.interpreter.store).dispatch;
            tasks::queue(s.interpreter, s.mem, dispatch, given);
            platform::made_by(s, r)
        }
    }
}

/// §3.7 showNotification(), of the registration behind `this`.
pub fn shows(s: &mut Step<'_, '_>) -> Next {
    const COPY: usize = OWN;
    const MAY: i32 = 1;
    const COPIED: i32 = 2;
    let of = platform::state(s.mem, s.this_node());
    match s.stage() {
        0 if !service_workers::has_active(s.mem, registered_at(of)) => {
            let why = "No active registration available on the ServiceWorkerRegistration.";
            next_type_error(s, why)
        }
        0 => reads_state(s, COPY, MAY),
        MAY => {
            if !need!(is_allowed(s, COPY)) {
                let why = "No notification permission has been granted for this origin.";
                return next_type_error(s, why);
            }
            if let Some(why) = refused(s, true) {
                return next_type_error(s, why);
            }
            let data = s.given_field(1, DATA);
            copies(s, data, COPY, COPIED)
        }
        _ => {
            let row = row_of(s, s.at(COPY), of);
            is_shown(s.interpreter.store, s.mem, row);
            let promise = s.interpreter.new_promise(s.mem);
            let given = [promise, Value::UNDEFINED, Value::FALSE, promise];
            s.run_last(web(s.interpreter.store).settled, given)
        }
    }
}

/// §2.5 "show": in the list of its registration, in place of one of the same tag.
fn is_shown(store: &Store, mem: &mut Mem, row: Value) {
    let of = |mem: &Mem, row: Value, i| {
        let cells = &mem.get(Row::at(row)).cells;
        cells.get(mem, i).expect("each cell of a notification")
    };
    let tag = |mem: &Mem, row| text::whole(store, mem, of(mem, row, TAG));
    let (own, r) = (tag(mem, row), registered_at(of(mem, row, OF)));
    let all = Vec::from_iter(mem.get(r).notifications.iter(mem));
    let is_other = |shown: &Value| own.is_empty() || tag(mem, *shown) != own;
    let mut all = Vec::from_iter(all.into_iter().filter(is_other));
    all.push(row);
    let all = List::default().extend(mem, all);
    mem.edit(r).notifications = all;
}

/// §3.8 getNotifications(): each is another object every time, with data of its own.
pub fn gets(s: &mut Step<'_, '_>) -> Next {
    const LEFT: usize = OWN;
    const MADE: usize = OWN + 1;
    const COPY: usize = OWN + 2;
    const NEXT: i32 = 1;
    const COPIED: i32 = 2;
    let store = s.interpreter.store;
    if s.stage() == 0 {
        let tag = text::whole(store, s.mem, s.given_field(0, 0));
        let r = registered_at(platform::state(s.mem, s.this_node()));
        let all = Vec::from_iter(s.mem.get(r).notifications.iter(s.mem));
        let is_asked = |row: &Value| {
            let own = s.mem.get(Row::at(*row)).cells.get(s.mem, TAG);
            tag.is_empty() || text::whole(store, s.mem, own.expect("its tag")) == tag
        };
        let all = Vec::from_iter(all.into_iter().filter(is_asked));
        let all = List::default().extend(s.mem, all);
        let left = Row::value(Row::of(s.mem, all));
        s.set(LEFT, left);
        let made = Row::value(Row::of(s.mem, List::default()));
        s.set(MADE, made);
        return s.to(NEXT);
    }
    let (left, made) = (s.row(LEFT), s.row(MADE));
    let place = s.mem.get(made).cells.len();
    let row = s.mem.get(left).cells.get(s.mem, place);
    let Some(row) = row else {
        let all = *s.mem.get(made).cells;
        let all = all.copied(s.mem);
        let all = s.interpreter.array(s.mem, all);
        let promise = s.interpreter.new_promise(s.mem);
        let given = [promise, all, Value::FALSE, promise];
        return s.run_last(web(store).settled, given);
    };
    if s.stage() == NEXT {
        let data = s.mem.get(Row::at(row)).cells.get(s.mem, DATA);
        return copies(s, data.expect("its data"), COPY, COPIED);
    }
    let object = object_of(s.interpreter, s.mem, row, s.at(COPY));
    let all = std::mem::take(&mut s.mem.edit(made).cells);
    let all = all.push(s.mem, Value::object(object));
    s.mem.edit(made).cells = all;
    s.to(NEXT)
}

/// An object of what is shown, with this copy of its data. Behind its cells it has the row that the registration has, for `closes`.
fn object_of(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    row: Value,
    data: Value,
) -> Ref<Object> {
    let mut cells: Vec<Value> = mem.get(Row::at(row)).cells.iter(mem).collect();
    cells[DATA as usize] = data;
    cells.push(row);
    let cells = List::default().extend(mem, cells);
    let state = Row::value(Row::of(mem, cells));
    platform::make(interpreter, mem, Home::Notification, state)
}

/// §3.6 close(): it is in no list any more.
fn closes(call: &mut Call<'_, '_>) {
    let cells = cells(call.mem, call.this_node());
    let (Some(row), Some(of)) = (cells.get(call.mem, OF + 1), cells.get(call.mem, OF)) else {
        return;
    };
    let r = registered_at(of);
    let all = call.mem.get(r).notifications.iter(call.mem);
    let all = Vec::from_iter(all.filter(|shown| *shown != row));
    let all = List::default().extend(call.mem, all);
    call.mem.edit(r).notifications = all;
}

/// The last one that the registration shows, or one that is made up of these where it shows none: its title, its text, its tag and its data.
pub fn last(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: Value,
    made_up: [Value; 4],
) -> Ref<Object> {
    let shown = mem.get(registered_at(of)).notifications.iter(mem).last();
    let row = shown.unwrap_or_else(|| {
        let [title, body, tag, data] = made_up;
        let (store, empty) = (interpreter.store, Value::name(Name::EMPTY.0));
        let mut cells = vec![Value::HOLE; OF as usize + 1];
        for i in [2, 7] {
            cells[i] = empty;
        }
        cells[4] = word(store, "auto");
        cells[ACTIONS as usize] = Row::value(Row::of(mem, List::default()));
        (cells[RENOTIFY as usize], cells[10]) = (Value::FALSE, Value::FALSE);
        cells[SILENT as usize] = Value::NULL;
        cells[TIMESTAMP as usize] = Value::number(interpreter.now(mem).floor());
        (cells[2], cells[TAG as usize], cells[DATA as usize]) = (body, tag, data);
        (cells[TITLE as usize], cells[OF as usize]) = (title, of);
        let cells = List::default().extend(mem, cells);
        Row::value(Row::of(mem, cells))
    });
    let data = mem.get(Row::at(row)).cells.get(mem, DATA);
    object_of(interpreter, mem, row, data.expect("its data"))
}
