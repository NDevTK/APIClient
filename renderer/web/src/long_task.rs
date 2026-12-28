//! Long Tasks: what held a page's event loop for longer than a person waits without noticing.
//!
//! Residual. Not covered: a task that computes and never asks for the time, since the clock of a path does not go by its work; the task of a
//! frame of another renderer; and one that ran scripts of several windows, which is said to be of the first. The next diff builds: the count
//! of a path's work in its clock. Absence shows as: a page whose long tasks are only those that watch the clock.

use crate::frames::{self, Frame};
use crate::member::{Built, does, to_json};
use crate::performance;
use crate::vitals::{self, Kind, OWN};
use crate::window;
use renderer_dom::{QName, Tree, attributes};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::interpret::Interpreter;
use renderer_js::object::ObjectValue;
use renderer_js::text;

/// "Long task": milliseconds.
pub const LONG: f64 = 50.0;

/// The cells of a PerformanceLongTaskTiming and of a TaskAttributionTiming.
const ATTRIBUTION: u32 = OWN;
const PARTS: [&str; 4] = [
    "containerType",
    "containerSrc",
    "containerId",
    "containerName",
];

/// "Report long tasks": one that began at this time of the page's clock and took so long, of the frame `culprit`, is told to the window of
/// `frame`, whose realm runs.
pub fn tells(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (began, took): (f64, f64),
    [culprit, frame]: [Ref<Frame>; 2],
) {
    let store = interpreter.store;
    let start = began - crate::tasks::origin(interpreter, mem);
    let start = performance::coarse(interpreter, mem, start);
    let origin = |mem: &Mem, frame: Ref<Frame>| {
        let realm = frames::realm_here(mem, frame);
        let own = realm.map(|realm| window::origin_of(mem, window::of_realm(mem, realm)));
        own.map(|own| text::whole(store, mem, own).to_string())
    };
    let is_within = |mem: &Mem, below: Ref<Frame>, above: Ref<Frame>| {
        std::iter::successors(frames::above(mem, below), |at| frames::above(mem, *at))
            .any(|at| at == above)
    };
    let own = origin(mem, frame);
    let is_same = own.as_deref().is_some_and(|of| of != "null") && own == origin(mem, culprit);
    let is_above = is_within(mem, frame, culprit);
    let is_below = is_within(mem, culprit, frame);
    let name = match (culprit == frame, is_same, is_above, is_below) {
        (true, ..) => "self",
        (_, true, true, _) => "same-origin-ancestor",
        (_, true, _, true) => "same-origin-descendant",
        (_, true, ..) => "same-origin",
        (_, _, true, _) => "cross-origin-ancestor",
        (_, _, _, true) => "cross-origin-descendant",
        _ => "cross-origin-unreachable",
    };
    let element = mem.get(culprit).element.some();
    let element = element.filter(|_| culprit != frame && !is_above);
    let empty = Value::name(store.name("").0);
    let mut parts = [Value::name(store.name("window").0), empty, empty, empty];
    if let Some(r) = element {
        parts[0] = Value::name(mem.get(r).name().local().0);
        for (part, name) in parts[1..].iter_mut().zip(["src", "id", "name"]) {
            let value = attributes::get(mem, r, QName::plain(store.name(name)));
            *part = value.unwrap_or(empty);
        }
    }
    let of = (Home::TaskAttributionTiming, "taskattribution");
    let one = vitals::entry((interpreter, mem), of, ("unknown", 0.0, 0.0), &parts);
    let all = List::default().extend(mem, [one]);
    let all = interpreter.array(mem, all);
    interpreter.restrict(mem, all.as_object().expect("an array"), true);
    let of = (Home::PerformanceLongTaskTiming, "longtask");
    let entry = vitals::entry((interpreter, mem), of, (name, start, took.round()), &[all]);
    vitals::tells(interpreter, mem, Kind::LongTask, entry);
}

fn part(call: &Call<'_, '_>, i: u32) -> Value {
    let cells = vitals::cells(call.mem, call.this);
    cells.get(call.mem, i).expect("each part of an entry")
}

pub const ENTRY: &[Built] = &[
    does("attribution", |call| Ok(part(call, ATTRIBUTION))),
    does("toJSON", to_json),
];

pub const PLACE: &[Built] = &[
    does(PARTS[0], |call| Ok(part(call, OWN))),
    does(PARTS[1], |call| Ok(part(call, OWN + 1))),
    does(PARTS[2], |call| Ok(part(call, OWN + 2))),
    does(PARTS[3], |call| Ok(part(call, OWN + 3))),
    does("toJSON", to_json),
];
