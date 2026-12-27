//! HTML §4.12.5.1.7 Transformations, and what the members of a context read of matrices and points.

use super::state::{self, cell};
use super::{Context, early, known, number_of, numbers, single, track};
use crate::given::Given;
use crate::matrix::{self, PLANE};
use crate::member::{Built, does};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::machine::{Next, Step};
use renderer_js::object::{Row, tag};

pub const SAME: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// The map that does `first` and then `then`.
fn after(then: [f64; 6], first: [f64; 6]) -> [f64; 6] {
    let [a, b, c, d, e, f] = then;
    let across = |x: f64, y: f64| a * x + c * y;
    let down = |x: f64, y: f64| b * x + d * y;
    let [x, y, u, v, right, below] = first;
    [
        across(x, y),
        down(x, y),
        across(u, v),
        down(u, v),
        across(right, below) + e,
        down(right, below) + f,
    ]
}

fn inverse([a, b, c, d, e, f]: [f64; 6]) -> Option<[f64; 6]> {
    let by = a * d - b * c;
    if by == 0.0 || !by.is_finite() {
        return None;
    }
    let right = (c * f - d * e) / by;
    let below = (b * e - a * f) / by;
    Some([d / by, -b / by, -c / by, a / by, right, below])
}

pub fn of(mem: &Mem, state: Ref<Row>) -> [f64; 6] {
    [0, 1, 2, 3, 4, 5].map(|at| state::number(mem, state, cell::MATRIX + at))
}

/// Gives the context another transform. Its path stays where it is on the canvas, as Blink has it: while there is no way back from the
/// canvas it is left as it is.
fn set(mem: &mut Mem, r: Ref<Context>, to: [f64; 6]) {
    let from = of(mem, mem.get(r).state);
    if from == to {
        return;
    }
    for (at, v) in to.into_iter().enumerate() {
        state::set(mem, r, cell::MATRIX + at as u32, Value::number(v));
    }
    moved(mem, r, from, to);
}

/// Has the path of a context be in the coordinates of another transform.
pub fn moved(mem: &mut Mem, r: Ref<Context>, from: [f64; 6], to: [f64; 6]) {
    if from == to || inverse(from).is_none() {
        return;
    }
    if let Some(back) = inverse(to) {
        let path = mem.get(r).path;
        track::mapped(mem, path, &single(after(back, from)));
    }
}

fn change(s: &mut Step<'_, '_>, by: [f64; 6]) -> Value {
    let r = super::this(s);
    let old = of(s.mem, s.mem.get(r).state);
    if by.iter().all(|v| v.is_finite()) && inverse(old).is_some() {
        s.work
            .charge(u64::from(track::told(s.mem, s.mem.get(r).path).length));
        set(s.mem, r, after(old, by));
    }
    Value::UNDEFINED
}

fn scale(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let [x, y] = numbers(s, 0)?;
    Ok(change(s, [x, 0.0, 0.0, y, 0.0, 0.0]))
}

fn rotate(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let [angle] = numbers(s, 0)?;
    if !angle.is_finite() {
        return Ok(Value::UNDEFINED);
    }
    let (sine, cosine) = (math::sin(angle), math::cos(angle));
    Ok(change(s, [cosine, sine, -sine, cosine, 0.0, 0.0]))
}

fn translate(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let [x, y] = numbers(s, 0)?;
    Ok(change(s, [1.0, 0.0, 0.0, 1.0, x, y]))
}

fn transform(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let by = numbers(s, 0)?;
    Ok(change(s, by))
}

fn put(s: &mut Step<'_, '_>, to: [f64; 6]) -> Value {
    let r = super::this(s);
    if !to.iter().all(|v| v.is_finite()) {
        return Value::UNDEFINED;
    }
    let old = of(s.mem, s.mem.get(r).state);
    if inverse(old).is_none() {
        // The path is as it was before there was no way back, and in the coordinates of the canvas now.
        set(s.mem, r, SAME);
    }
    s.work
        .charge(u64::from(track::told(s.mem, s.mem.get(r).path).length));
    set(s.mem, r, to);
    Value::UNDEFINED
}

fn set_transform(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let is_numbers = s.given(1) != Value::HOLE;
    let to = match is_numbers {
        true => numbers(s, 0)?,
        false => plane(s, 0)?,
    };
    Ok(put(s, to))
}

fn get_transform(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let r = super::context(call.mem, call.this_node());
    let whole = matrix::of_plane(of(call.mem, call.mem.get(r).state));
    Ok(matrix::make(
        call.interpreter,
        call.mem,
        Home::DOMMatrix,
        &whole,
    ))
}

/// The argument that is a DOMMatrix2DInit.
pub fn plane(s: &mut Step<'_, '_>, at: usize) -> Result<[f64; 6], Next> {
    let fields = *s.mem.get(Row::at(s.given(at))).cells;
    let fields: Vec<Value> = fields.iter(s.mem).collect();
    let mut all = Vec::with_capacity(fields.len());
    for v in fields {
        all.push(if v == Value::HOLE { v } else { known(s, v)? });
    }
    match matrix::fixed(&all) {
        Ok(whole) => Ok(PLANE.map(|[column, row]| whole.matrix.0[column][row])),
        Err(why) => Err(super::type_error(s, why)),
    }
}

/// The argument that says the radii of corners: a number, a DOMPointInit, or a list of either.
pub fn radii(s: &mut Step<'_, '_>, at: usize) -> Result<Vec<[f64; 2]>, Next> {
    let given = s.given(at);
    let row = |v: Value| v.as_handle::<{ tag::STATE }, Row>();
    let list: Vec<Value> = match row(given) {
        Some(of) if s.mem.get(of).is_dictionary == 0 => s.mem.get(of).cells.iter(s.mem).collect(),
        _ => vec![given],
    };
    let mut all = Vec::with_capacity(list.len());
    for one in list {
        all.push(match row(one) {
            Some(of) => {
                let cells = *s.mem.get(of).cells;
                let get = |at| cells.get(s.mem, at).expect("each has a default");
                let (x, y) = (get(1), get(2));
                [number_of(known(s, x)?), number_of(known(s, y)?)]
            }
            None => [number_of(known(s, one)?); 2],
        });
    }
    Ok(all)
}

pub const MEMBERS: &[Built] = &[
    super::steps("scale", |s| early(scale(s))),
    super::steps("rotate", |s| early(rotate(s))),
    super::steps("translate", |s| early(translate(s))),
    super::steps("transform", |s| early(transform(s))),
    super::steps("setTransform", |s| early(set_transform(s))),
    super::steps("resetTransform", |s| Next::Return(put(s, SAME))),
    does("getTransform", get_transform),
];
