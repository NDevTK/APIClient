//! HTML §4.12.5.1.6 Building paths and §4.12.5.1.5 Path2D objects: a path as a list that only grows, so that what was drawn with it
//! says how far.

use super::print::{Print, number, print_of};
use super::{early, matrix_of, numbers};
use crate::given::Given;
use crate::member::{Act, Built, NEW};
use crate::{exception, platform};
use raster::matrix::Matrix;
use raster::path::{Path, Point, Step as Part};
use renderer_canvas::data;
use renderer_canvas::path::{self, Ellipse};
use renderer_heap::{Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::machine::{B, Next, Step};
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::text;

record! {
    /// A path that grows.
    pub struct Track = 107 {
        /// 1 behind a step that closed a contour.
        is_closed: u16,
        gap: u32,
        /// Of each step what it is, as an integer, and the numbers of its points.
        pub steps: Ref<Row>,
        /// Where the contour began, and where it is.
        from: [Value; 2],
        last: [Value; 2],
        /// The sides of the rectangle around its points.
        sides: [Value; 4],
        /// What tells it from every other: see `print`.
        pub print: Value,
    }
}

/// A path as far as it was when something was drawn with it.
#[derive(Clone, Copy)]
pub struct Told {
    pub steps: Ref<Row>,
    pub length: u32,
    pub print: Value,
    pub sides: [f32; 4],
}

const MOVE: i32 = 0;
const LINE: i32 = 1;
const QUADRATIC: i32 = 2;
const CONIC: i32 = 3;
const CUBIC: i32 = 4;
const CLOSE: i32 = 5;

fn wide(v: f32) -> Value {
    Value::number(v.into())
}

fn pair(v: [Value; 2]) -> Point {
    Point::new(number(v[0]) as f32, number(v[1]) as f32)
}

pub fn new(mem: &mut Mem) -> Ref<Track> {
    let steps = Row::of(mem, Default::default());
    let (r, track) = mem.make::<Track>(0);
    track.steps = steps;
    (track.from, track.last) = ([Value::int(0); 2], [Value::int(0); 2]);
    let (most, least) = (f64::INFINITY, f64::NEG_INFINITY);
    track.sides = [most, most, least, least].map(Value::number);
    track.print = Value::int(0);
    r
}

pub fn value(r: Ref<Track>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

pub fn at(v: Value) -> Ref<Track> {
    v.as_handle::<{ tag::STATE }, _>().expect("a path")
}

pub fn told(mem: &Mem, r: Ref<Track>) -> Told {
    let of = mem.get(r);
    Told {
        steps: of.steps,
        length: mem.get(of.steps).cells.len(),
        print: of.print,
        sides: of.sides.map(|v| number(v) as f32),
    }
}

/// The path of the steps up to a place of the list.
pub fn path(mem: &Mem, steps: Ref<Row>, length: u32) -> Path {
    let cells = *mem.get(steps).cells;
    let mut all = cells.iter(mem).take(length as usize);
    let mut path = Path::new();
    while let Some(kind) = all.next() {
        let mut next = || number(all.next().expect("a step has its numbers")) as f32;
        let mut point = || Point::new(next(), next());
        match kind.as_int().expect("a step says what it is") {
            MOVE => path.move_to(point()),
            LINE => path.line_to(point()),
            QUADRATIC => path.go(Part::Quadratic([point(), point()])),
            CONIC => {
                let points = [point(), point()];
                path.go(Part::Conic(points, next()));
            }
            CUBIC => path.go(Part::Cubic([point(), point(), point()])),
            CLOSE => path.close(),
            _ => unreachable!("no step is so"),
        }
    }
    path
}

/// Has a rectangle by its sides hold a point.
fn around(sides: &mut [f64; 4], point: [Value; 2]) {
    let [x, y] = point.map(number);
    sides[0] = sides[0].min(x);
    sides[1] = sides[1].min(y);
    sides[2] = sides[2].max(x);
    sides[3] = sides[3].max(y);
}

/// Puts steps behind those of a path.
fn put(mem: &mut Mem, r: Ref<Track>, steps: &[Part]) {
    let of = mem.get(r);
    let (row, mut from, mut last) = (of.steps, of.from, of.last);
    let mut is_closed = of.is_closed != 0;
    let mut sides = of.sides.map(number);
    let mut print = Print::from(of.print);
    let mut cells = Vec::with_capacity(steps.len() * 3);
    for step in steps {
        let (kind, points, weight): (i32, &[Point], _) = match step {
            Part::Move(to) => (MOVE, std::slice::from_ref(to), None),
            Part::Line(to) => (LINE, std::slice::from_ref(to), None),
            Part::Quadratic(points) => (QUADRATIC, points, None),
            Part::Conic(points, weight) => (CONIC, points, Some(*weight)),
            Part::Cubic(points) => (CUBIC, points, None),
            Part::Close => (CLOSE, &[], None),
        };
        print.word(kind as u64);
        cells.push(Value::int(kind));
        // A contour that has nothing yet is not in the rectangle.
        let before = (kind != MOVE).then_some(last);
        for point in points {
            let at = [wide(point.x), wide(point.y)];
            cells.extend(at);
            print.word(u64::from(point.x.to_bits()) << 32 | u64::from(point.y.to_bits()));
            last = at;
            if kind != MOVE {
                around(&mut sides, last);
            }
        }
        if let Some(before) = before {
            around(&mut sides, before);
        }
        if let Some(weight) = weight {
            cells.push(wide(weight));
            print.word(weight.to_bits().into());
        }
        match kind {
            MOVE => from = last,
            CLOSE => last = from,
            _ => {}
        }
        is_closed = kind == CLOSE;
    }
    let list = std::mem::take(&mut mem.edit(row).cells).extend(mem, cells);
    mem.edit(row).cells = list;
    let of = mem.edit(r);
    (of.from, of.last, of.is_closed) = (from, last, is_closed.into());
    of.sides = sides.map(Value::number);
    of.print = print.value();
}

/// Has a path go on by what `add` does to one that ends as it does.
fn go_on(mem: &mut Mem, r: Ref<Track>, add: impl FnOnce(&mut Path)) {
    let of = mem.get(r);
    let mut end = Path::new();
    if !mem.get(of.steps).cells.is_empty() {
        end.move_to(pair(of.from));
        match of.is_closed != 0 {
            true => end.close(),
            false if of.last != of.from => end.line_to(pair(of.last)),
            false => {}
        }
    }
    let known = end.steps().len();
    add(&mut end);
    put(mem, r, &end.steps()[known..]);
}

/// The same path in other coordinates, whose list is another.
pub fn mapped(mem: &mut Mem, r: Ref<Track>, matrix: &Matrix) {
    let told = told(mem, r);
    if told.length == 0 {
        return;
    }
    let path = path(mem, told.steps, told.length).mapped(matrix);
    let new = new(mem);
    put(mem, new, path.steps());
    become_other(mem, r, new);
}

/// Has a path be what another is, whose list it takes over.
fn become_other(mem: &mut Mem, r: Ref<Track>, other: Ref<Track>) {
    let of = mem.get(other);
    let (steps, print, is_closed) = (of.steps, of.print, of.is_closed);
    let (from, last, sides) = (of.from, of.last, of.sides);
    let of = mem.edit(r);
    (of.steps, of.print, of.is_closed) = (steps, print, is_closed);
    (of.from, of.last, of.sides) = (from, last, sides);
}

/// The path that `this` is or has, and what its points go through first: a context's while no inverse leads from its canvas.
fn this(s: &Step<'_, '_>) -> (Ref<Track>, Matrix) {
    match super::is_context(s) {
        true => {
            let of = s.mem.get(super::this(s));
            let matrix = matrix_of(s.mem, of.state);
            let through = match matrix.inverse() {
                Some(_) => Matrix::IDENTITY,
                None => matrix,
            };
            (of.path, through)
        }
        false => {
            let state = platform::state(s.mem, s.object(B));
            (at(state), Matrix::IDENTITY)
        }
    }
}

type Build<const N: usize> = fn(&mut Path, [Point; N], [f32; 4]);

/// A member that takes `N` points and then `M` numbers.
fn building<const N: usize, const M: usize>(
    s: &mut Step<'_, '_>,
    build: Build<N>,
) -> Result<Value, Next> {
    let mut points = [[0.0; 2]; N];
    for (i, to) in points.iter_mut().enumerate() {
        *to = numbers(s, 2 * i)?;
    }
    let more: [f64; M] = numbers(s, 2 * N)?;
    let mut all = points.as_flattened().iter().chain(&more);
    if !all.all(|v| v.is_finite()) {
        return Ok(Value::UNDEFINED);
    }
    let (track, through) = this(s);
    let points = points.map(|[x, y]| through.map(Point::new(x as f32, y as f32)));
    let mut rest = [0.0; 4];
    for (to, v) in rest.iter_mut().zip(more) {
        *to = v as f32;
    }
    s.work.charge(4);
    go_on(s.mem, track, |path| build(path, points, rest));
    Ok(Value::UNDEFINED)
}

macro_rules! builds {
    ($name:literal, $points:literal, $numbers:literal, $build:expr) => {
        Built {
            name: $name,
            does: Act::Steps(0, |s| early(building::<$points, $numbers>(s, $build))),
            sets: None,
        }
    };
}

fn negative(s: &mut Step<'_, '_>, which: &str, radius: f64) -> Next {
    let why = format!("The {which}radius provided ({radius}) is negative.");
    exception::next(s, "IndexSizeError", &why)
}

fn corner_to(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let given: [f64; 5] = numbers(s, 0)?;
    if given.iter().any(|v| !v.is_finite()) {
        return Ok(Value::UNDEFINED);
    }
    if given[4] < 0.0 {
        return Err(negative(s, "", given[4]));
    }
    building::<2, 1>(s, |path, points, [radius, ..]| {
        path::corner_to(path, points, radius);
    })
}

fn arc(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let [x, y, radius, from, to] = numbers(s, 0)?;
    ellipse(s, [x, y, radius, radius, 0.0, from, to], 5, "")
}

fn oval(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let given = numbers(s, 0)?;
    ellipse(s, given, 7, "major-axis ")
}

fn ellipse(s: &mut Step<'_, '_>, given: [f64; 7], way: usize, which: &str) -> Result<Value, Next> {
    if given.iter().any(|v| !v.is_finite()) {
        return Ok(Value::UNDEFINED);
    }
    if given[2] < 0.0 {
        return Err(negative(s, which, given[2]));
    }
    if given[3] < 0.0 {
        return Err(negative(s, "minor-axis ", given[3]));
    }
    let is_backwards = super::truth(s, way)?;
    let [x, y, across, down, turn, from, to] = given.map(|v| v as f32);
    let (track, through) = this(s);
    let ellipse = Ellipse {
        middle: Point::new(x, y),
        radii: [across, down],
        turn,
        from,
        to,
        is_backwards,
    };
    s.work.charge(8);
    go_on(s.mem, track, |path| {
        if through == Matrix::IDENTITY {
            return ellipse.add_to(path);
        }
        let mut own = Path::new();
        ellipse.add_to(&mut own);
        path.add(&own.mapped(&through));
    });
    Ok(Value::UNDEFINED)
}

/// `roundRect()`, whose radii are a number, a point, or up to four of either.
fn round_rect(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let sides: [f64; 4] = numbers(s, 0)?;
    let list = super::matrix::radii(s, 4)?;
    if list.is_empty() || list.len() > 4 {
        let count = list.len();
        let why = format!("{count} radii provided. Between one and four radii are necessary.");
        return Err(super::range_error(s, &why));
    }
    let mut all = sides.iter().chain(list.as_flattened());
    if !all.all(|v| v.is_finite()) {
        return Ok(Value::UNDEFINED);
    }
    for [x, y] in &list {
        let (which, radius) = match (*x < 0.0, *y < 0.0) {
            (true, _) => ("X-", x),
            (_, true) => ("Y-", y),
            _ => continue,
        };
        let why = format!("{which}radius value {radius} is negative.");
        return Err(super::range_error(s, &why));
    }
    let of = |i: usize| list[i].map(|v| v as f32);
    let radii = match list.len() {
        1 => [of(0); 4],
        2 => [of(0), of(1), of(0), of(1)],
        3 => [of(0), of(1), of(2), of(1)],
        _ => [of(0), of(1), of(2), of(3)],
    };
    let sides = sides.map(|v| v as f32);
    let (track, through) = this(s);
    s.work.charge(12);
    go_on(s.mem, track, |path| {
        let mut own = Path::new();
        path::round_rect(&mut own, sides, radii);
        path.add(&own.mapped(&through));
        let [x, y, width, height] = sides;
        let corner = Point::new(x.min(x + width), y.min(y + height));
        path.move_to(through.map(corner));
    });
    Ok(Value::UNDEFINED)
}

fn close(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let track = this(s).0;
    let of = told(s.mem, track);
    // Blink keeps a path of one line apart, and one without length is none for it.
    let is_point = of.length == 6 && of.sides[..2] == of.sides[2..];
    if is_point && s.mem.get(of.steps).cells.get(s.mem, 3) == Some(Value::int(LINE)) {
        let new = new(s.mem);
        become_other(s.mem, track, new);
        return Ok(Value::UNDEFINED);
    }
    go_on(s.mem, track, Path::close);
    Ok(Value::UNDEFINED)
}

/// CanvasPath, which a context and a Path2D have.
pub const PATH: &[Built] = &[
    super::steps("closePath", |s| early(close(s))),
    builds!("moveTo", 1, 0, |path, [to], _| path.move_to(to)),
    builds!("lineTo", 1, 0, |path, [to], _| path::line_to(path, to)),
    builds!("quadraticCurveTo", 2, 0, |path, points, _| {
        path::quadratic_to(path, points);
    }),
    builds!("bezierCurveTo", 3, 0, |path, points, _| path::cubic_to(
        path, points
    )),
    builds!("rect", 1, 2, |path, [at], [width, height, ..]| {
        path::rect(path, [at.x, at.y, width, height]);
    }),
    super::steps("arcTo", |s| early(corner_to(s))),
    super::steps("arc", |s| early(arc(s))),
    super::steps("ellipse", |s| early(oval(s))),
    super::steps("roundRect", |s| early(round_rect(s))),
];

pub const PATH_2D: &[Built] = &[
    super::steps(NEW, |s| match make(s) {
        Ok(r) => platform::made_by(s, r),
        Err(next) => next,
    }),
    super::steps("addPath", |s| early(add(s))),
];

fn make(s: &mut Step<'_, '_>) -> Result<Ref<renderer_js::object::Object>, Next> {
    let track = new(s.mem);
    let given = s.given(0);
    if let Some(other) = given.as_object() {
        let told = told(s.mem, at(platform::state(s.mem, other)));
        s.work.charge(told.length.into());
        let path = path(s.mem, told.steps, told.length);
        put(s.mem, track, path.steps());
    } else if given != Value::HOLE {
        let given = super::known(s, given)?;
        let data = text::units(s.interpreter.store, s.mem, given);
        s.work.charge(data.len() as u64);
        put(s.mem, track, data::path(&data).steps());
    }
    let state = value(track);
    Ok(platform::make(s.interpreter, s.mem, Home::Path2D, state))
}

fn add(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let other = s.given(0).as_object().expect("a Path2D");
    let other = told(s.mem, at(platform::state(s.mem, other)));
    let matrix = super::matrix::plane(s, 1)?;
    let track = this(s).0;
    s.work.charge(other.length.into());
    if matrix.iter().all(|v| v.is_finite()) {
        let path = path(s.mem, other.steps, other.length).mapped(&super::single(matrix));
        put(s.mem, track, path.steps());
    }
    Ok(Value::UNDEFINED)
}

/// What stands for a path in the print of what is drawn with it.
pub fn printed(told: &Told) -> u64 {
    print_of(told.print)
}
