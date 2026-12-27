//! Notifications API §2 Notifications and §3 API.
//!
//! Residual. Not covered: the person's permission, so that no notification is shown. The next diff builds: the messages that ask for it
//! and that show one. Absence shows as: `error` at each notification that a page makes.

use crate::clone;
use crate::given::Given;
use crate::member::{Built, NEW, does, next_type_error, steps, web};
use crate::{event, platform, tasks};
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::machine::{A, B, C, Machine, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::store::Name;
use renderer_js::text;

/// The cells of a notification: the members of NotificationOptions in the order of their names, then its title.
const ACTIONS: u32 = 0;
const DATA: u32 = 3;
const RENOTIFY: u32 = 9;
const SILENT: u32 = 11;
const TAG: u32 = 12;
const TIMESTAMP: u32 = 13;
const VIBRATE: u32 = 14;
const TITLE: u32 = 15;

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

pub const MEMBERS: &[Built] = &[
    steps(NEW, 1, construct),
    does("permission", |call| {
        Ok(Value::name(call.interpreter.store.name("default").0))
    }),
    does("maxActions", |_| Ok(Value::int(2))),
    // §3.3: a person who is not asked has said nothing.
    steps("requestPermission", 1, |s| {
        const PROMISE: usize = OWN;
        let said = Value::name(s.interpreter.store.name("default").0);
        if s.stage() == 0 {
            let promise = s.interpreter.new_promise(s.mem);
            let asked = web(s.interpreter.store).permission_asked;
            tasks::queue(s.interpreter, s.mem, asked, [promise, s.given(0), said]);
            s.set(PROMISE, promise);
        }
        Next::Return(s.at(PROMISE))
    }),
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
    does("close", |_| Ok(Value::UNDEFINED)),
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

/// §3.1: "create a notification", with the texts of Chrome 159.
fn construct(s: &mut Step<'_, '_>) -> Next {
    const COPY: usize = OWN;
    let options = *s.mem.get(Row::at(s.given(1))).cells;
    let of = |s: &Step<'_, '_>, i| options.get(s.mem, i).expect("each member of the options");
    if s.stage() == 0 {
        let row = |s: &Step<'_, '_>, v: Value| {
            let row = v.as_handle::<{ tag::STATE }, Row>()?;
            Some(s.mem.get(row).cells.len())
        };
        let why = if of(s, SILENT) == Value::TRUE && of(s, VIBRATE) != Value::HOLE {
            "Silent notifications must not specify vibration patterns."
        } else if of(s, RENOTIFY) == Value::TRUE
            && text::whole(s.interpreter.store, s.mem, of(s, TAG)).is_empty()
        {
            "Notifications which set the renotify flag must specify a non-empty tag."
        } else if row(s, of(s, ACTIONS)).is_some_and(|count| count > 0) {
            "Actions are only supported for persistent notifications shown using ServiceWorkerRegistration.showNotification()."
        } else {
            let data = of(s, DATA);
            let seen = clone::standing(s, &[]);
            return clone::run(s, data, seen, COPY, 1);
        };
        return next_type_error(s, why);
    }
    let mut cells: Vec<Value> = options.iter(s.mem).collect();
    cells[DATA as usize] = s.at(COPY);
    if cells[TIMESTAMP as usize] == Value::HOLE {
        cells[TIMESTAMP as usize] = Value::number(s.interpreter.now(s.mem).floor());
    }
    let vibrate = cells[VIBRATE as usize];
    if vibrate.as_number().is_some() {
        let one = List::default().push(s.mem, vibrate);
        cells[VIBRATE as usize] = Row::value(Row::of(s.mem, one));
    }
    cells.push(s.given(0));
    debug_assert_eq!(cells.len(), TITLE as usize + 1, "the members and the title");
    let cells = List::default().extend(s.mem, cells);
    let state = Row::value(Row::of(s.mem, cells));
    let r = platform::make(s.interpreter, s.mem, Home::Notification, state);
    // §2.5 "show": without the permission it fires `error`.
    let error = event::create(s.interpreter, s.mem, Home::Event, "error", 0, &[]);
    let given = [Value::object(error), Value::object(r), Value::int(0)];
    tasks::queue(
        s.interpreter,
        s.mem,
        web(s.interpreter.store).dispatch,
        given,
    );
    platform::made_by(s, r)
}
