//! HTML §4.10.13 The progress element and §4.10.14 The meter element: their numbers as they bound one another.

use crate::forms;
use crate::given::Given;
use crate::member::{Built, does};
use crate::reflect::parse_float;
use crate::state::States;
use renderer_heap::Value;
use renderer_js::builtins::{Call, Stop};
use renderer_js::text;

/// The number that an attribute of the element has, if it has a valid one.
fn read(call: &Call<'_, '_>, name: &str) -> Option<f64> {
    let states = States {
        store: call.interpreter.store,
        mem: call.mem,
    };
    let value = states.value(call.this_node(), name)?;
    parse_float(&text::units(states.store, states.mem, value))
}

/// The progress element's "current value", if it is determinate, and its "maximum value".
fn progress(call: &Call<'_, '_>) -> (Option<f64>, f64) {
    let states = States {
        store: call.interpreter.store,
        mem: call.mem,
    };
    let most = read(call, "max").filter(|most| *most > 0.0).unwrap_or(1.0);
    let is_determinate = states.has(call.this_node(), "value");
    let value = read(call, "value").unwrap_or(0.0).max(0.0).min(most);
    (is_determinate.then_some(value), most)
}

pub const PROGRESS: &[Built] = &[
    does("value", |call| {
        Ok(Value::number(progress(call).0.unwrap_or(0.0)))
    }),
    does("position", |call| {
        let (value, most) = progress(call);
        Ok(Value::number(value.map_or(-1.0, |value| value / most)))
    }),
    forms::LABELS,
];

struct Meter {
    value: f64,
    min: f64,
    max: f64,
    low: f64,
    high: f64,
    optimum: f64,
}

/// §4.10.14: the "actual value" and the boundaries, each held by those before it.
fn meter(call: &Call<'_, '_>) -> Meter {
    let min = read(call, "min").unwrap_or(0.0);
    let max = read(call, "max").unwrap_or(1.0).max(min);
    let within = |v: f64, least: f64| v.max(least).min(max);
    let low = within(read(call, "low").unwrap_or(min), min);
    Meter {
        value: within(read(call, "value").unwrap_or(0.0), min),
        min,
        max,
        low,
        high: within(read(call, "high").unwrap_or(max), low),
        optimum: within(read(call, "optimum").unwrap_or((min + max) / 2.0), min),
    }
}

fn of(call: &Call<'_, '_>, part: fn(Meter) -> f64) -> Result<Value, Stop> {
    Ok(Value::number(part(meter(call))))
}

pub const METER: &[Built] = &[
    does("value", |call| of(call, |meter| meter.value)),
    does("min", |call| of(call, |meter| meter.min)),
    does("max", |call| of(call, |meter| meter.max)),
    does("low", |call| of(call, |meter| meter.low)),
    does("high", |call| of(call, |meter| meter.high)),
    does("optimum", |call| of(call, |meter| meter.optimum)),
    forms::LABELS,
];
