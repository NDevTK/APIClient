//! geometry-1 §3 The DOMRect interfaces and §4 The DOMRectList interface.

use crate::boxes::Rect;
use crate::given::Given;
use crate::member::{Built, NEW, attribute, does, to_json};
use crate::platform;
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Object, ObjectValue, Row};

/// A new rectangle: a DOMRect, or a DOMRectReadOnly.
pub fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    home: Home,
    [x, y, width, height]: Rect,
) -> Value {
    let cells = [x, y, width, height].map(Value::number);
    let state = List::default().extend(mem, cells);
    let state = Row::value(Row::of(mem, state));
    Value::object(platform::make(interpreter, mem, home, state))
}

pub fn list(interpreter: &mut Interpreter<'_>, mem: &mut Mem, all: &[Rect]) -> Value {
    let all: Vec<Value> = all
        .iter()
        .map(|rect| make(interpreter, mem, Home::DOMRect, *rect))
        .collect();
    let state = List::default().extend(mem, all);
    let state = Row::value(Row::of(mem, state));
    Value::object(platform::make(interpreter, mem, Home::DOMRectList, state))
}

/// What a dictionary DOMRectInit says, whose members lie in the order of their names.
pub fn of_init(call: &Call<'_, '_>, init: Value) -> Rect {
    let fields = *call.mem.get(Row::at(init)).cells;
    [2, 3, 1, 0].map(|i| {
        let side = fields.get(call.mem, i).and_then(Value::as_number);
        side.expect("each has a default")
    })
}

fn cells(mem: &Mem, r: Ref<Object>) -> Cells {
    *mem.get(Row::at(platform::state(mem, r))).cells
}

fn sides(call: &Call<'_, '_>) -> Rect {
    let cells = cells(call.mem, call.this_node());
    [0, 1, 2, 3].map(|i| {
        let side = cells.get(call.mem, i).and_then(Value::as_number);
        side.expect("a rectangle is of four numbers")
    })
}

fn side<const SIDE: usize>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    Ok(Value::number(sides(call)[SIDE]))
}

fn set_side<const SIDE: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let given = call.given(0);
    cells(call.mem, call.this_node()).set(call.mem, SIDE, given);
    Ok(Value::UNDEFINED)
}

/// The edge of a rectangle along an axis, of its two the first or the last: "NaN-safe minimum" and "NaN-safe maximum".
fn edge<const AXIS: usize, const IS_LAST: bool>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let sides = sides(call);
    let (from, to) = (sides[AXIS], sides[AXIS] + sides[AXIS + 2]);
    Ok(Value::number(match IS_LAST {
        _ if from.is_nan() || to.is_nan() => f64::NAN,
        true => from.max(to),
        false => from.min(to),
    }))
}

pub const READ_ONLY: &[Built] = &[
    does(NEW, new::<false>),
    does("fromRect", from::<false>),
    does("x", side::<0>),
    does("y", side::<1>),
    does("width", side::<2>),
    does("height", side::<3>),
    does("top", edge::<1, false>),
    does("right", edge::<0, true>),
    does("bottom", edge::<1, true>),
    does("left", edge::<0, false>),
    does("toJSON", to_json),
];

pub const RECT: &[Built] = &[
    does(NEW, new::<true>),
    does("fromRect", from::<true>),
    attribute("x", side::<0>, set_side::<0>),
    attribute("y", side::<1>, set_side::<1>),
    attribute("width", side::<2>, set_side::<2>),
    attribute("height", side::<3>, set_side::<3>),
];

const fn home(is_mutable: bool) -> Home {
    if is_mutable {
        Home::DOMRect
    } else {
        Home::DOMRectReadOnly
    }
}

fn new<const IS_MUTABLE: bool>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let given = [0, 1, 2, 3].map(|i| call.given(i));
    let state = List::default().extend(call.mem, given);
    let state = Row::value(Row::of(call.mem, state));
    let r = platform::make(call.interpreter, call.mem, home(IS_MUTABLE), state);
    platform::made(call, r)
}

fn from<const IS_MUTABLE: bool>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let rect = of_init(call, call.given(0));
    Ok(make(call.interpreter, call.mem, home(IS_MUTABLE), rect))
}

pub const LIST: &[Built] = &[
    does("length", |call| {
        let count = cells(call.mem, call.this_node()).len();
        Ok(Value::number(count.into()))
    }),
    does("item", |call| {
        let index = call.number(0) as u32;
        let found = cells(call.mem, call.this_node()).get(call.mem, index);
        Ok(found.unwrap_or(Value::NULL))
    }),
];
