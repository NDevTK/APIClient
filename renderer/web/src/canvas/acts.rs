//! HTML §4.12.5.1.20 Drawing model: what was drawn, as a chain of acts back to the first. Each act goes by the state as it was, so the chain
//! says the pixels, and who asks for these has them made: see `picture`.

use super::picture;
use super::print::Print;
use super::state::{self, cell};
use super::style;
use super::text::Set;
use super::track::{self, Told};
use super::{Context, early, known, matrix_of, number_of, numbers};
use crate::given::Given;
use crate::member::Built;
use raster::matrix::Matrix;
use raster::path::{Path, Point, Rect, Rule};
use renderer_canvas::Line;
use renderer_heap::{Mem, Ref, Value, record};
use renderer_js::machine::{Next, Step};
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::store::Store;
use renderer_js::text;

record! {
    pub struct Act = 108 {
        /// A `Kind`.
        pub kind: u16,
        /// How many there are up to this one.
        pub count: u32,
        pub before: Ref<Act>,
        /// The state it was drawn with.
        pub state: Ref<Row>,
        /// What tells it and all before it from every other: see `print`.
        pub print: Value,
        pub given: [Value],
    }
}

/// What an act does, with what it is given.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum Kind {
    /// All pixels are those of the picture.
    Begins,
    /// An ink, and the steps of a path with how many of its cells: with the even-odd rule where the last says so.
    Fill,
    Stroke,
    /// An ink and a rectangle by its corner and its sides.
    FillRect,
    StrokeRect,
    /// A rectangle.
    Clear,
    /// An ink, a text, the left end of its baseline, and by how much it is made narrower.
    FillText,
    StrokeText,
    /// A picture, and of what part of it over what rectangle.
    Image,
    /// A picture, the part of it, and where that goes.
    Put,
}

const KINDS: [Kind; 10] = [
    Kind::Begins,
    Kind::Fill,
    Kind::Stroke,
    Kind::FillRect,
    Kind::StrokeRect,
    Kind::Clear,
    Kind::FillText,
    Kind::StrokeText,
    Kind::Image,
    Kind::Put,
];

impl Act {
    pub fn kind(&self) -> Kind {
        KINDS[usize::from(self.kind)]
    }
}

pub fn value(r: Ref<Act>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

pub fn at(v: Value) -> Ref<Act> {
    v.as_handle::<{ tag::STATE }, _>().expect("an act")
}

/// The cells of a clip's `Row`: its print, the clip that it is within or a hole, the steps of its path and how many cells of them, whether
/// it is of the even-odd rule, and from there on the transform.
pub mod clip {
    pub const OUTER: u32 = 1;
    pub const STEPS: u32 = 2;
    pub const LENGTH: u32 = 3;
    pub const IS_EVEN: u32 = 4;
    pub const MATRIX: u32 = 5;
}

/// How many acts a chain has at most before its pixels are made, so that it does not grow with all that was ever drawn.
const LONGEST: u32 = 2048;
/// So many pixels are drawn for one unit of work.
const EACH: f32 = 16.0;

/// Notes an act. `sides`: a rectangle around what it changes, on the canvas, by which it is charged. `Err` where the pixels of those before
/// it are made first: it is asked for anew behind that.
fn act(
    s: &mut Step<'_, '_>,
    r: Ref<Context>,
    kind: Kind,
    given: &[Value],
    more: u64,
    sides: Option<Rect>,
) -> Result<(), Next> {
    let last = s.mem.get(r).last;
    if last
        .some()
        .is_some_and(|last| s.mem.get(last).count >= LONGEST)
    {
        let of = picture::of_context(s.mem, r);
        let pixels = picture::ready(s, of)?;
        let made = picture::of_pixels(s, &pixels);
        begins(s.interpreter.store, s.mem, r, made);
    }
    let [width, height] = super::size(s.mem, r).map(|side| side as f32);
    let canvas = Rect::new(0.0, 0.0, width, height);
    let seen = sides.map_or(canvas, |sides| sides.meet(canvas));
    let seen = (seen.right - seen.left).max(0.0) * (seen.bottom - seen.top).max(0.0);
    s.work.charge(4 + (seen / EACH) as u64);
    if seen == 0.0 {
        return Ok(());
    }
    note(s.interpreter.store, s.mem, r, kind, given, more);
    super::drew(s.interpreter, s.mem, r);
    Ok(())
}

fn note(store: &Store, mem: &mut Mem, r: Ref<Context>, kind: Kind, given: &[Value], more: u64) {
    let (state, state_print) = state::held(store, mem, r);
    let last = mem.get(r).last;
    let (count, mut print) = match last.some() {
        Some(last) => (mem.get(last).count, Print::from(mem.get(last).print)),
        None => (0, Print::default()),
    };
    print.word(kind as u64);
    print.word(number_of(state_print).to_bits());
    print.word(more);
    for v in given.iter().filter_map(|v| v.as_number()) {
        print.word(v.to_bits());
    }
    let (act, new) = mem.make::<Act>(given.len());
    (new.kind, new.count) = (kind as u16, count + 1);
    (new.before, new.state, new.print) = (last, state, print.value());
    new.given.copy_from_slice(given);
    mem.edit(r).last = act;
}

/// Whether nothing is drawn: there is no way back from the canvas, or it has no pixels.
fn is_flat(s: &Step<'_, '_>, r: Ref<Context>) -> bool {
    matrix_of(s.mem, s.mem.get(r).state).inverse().is_none()
}

/// The least rectangle on the canvas around one of the coordinates of a state, with room for its shadow. None where the act may change
/// all of the canvas.
fn around(s: &Step<'_, '_>, r: Ref<Context>, of: Rect, wider: f32) -> Option<Rect> {
    let state = s.mem.get(r).state;
    let mode = state::text_of(s.interpreter.store, s.mem, state, cell::MODE);
    let mode = raster::mode::Mode::named(&mode);
    if mode.is_none_or(raster::mode::Mode::reaches_outside) {
        return None;
    }
    let of = Rect::new(
        of.left - wider,
        of.top - wider,
        of.right + wider,
        of.bottom + wider,
    );
    let on = Path::rect(of).mapped(&matrix_of(s.mem, state)).bounds()?;
    let number = |at: u32| state::number(s.mem, state, at) as f32;
    let blur = number(cell::BLUR) * 1.5;
    let (x, y) = (number(cell::SHADOW_X), number(cell::SHADOW_Y));
    Some(Rect::new(
        on.left + (x - blur).min(0.0),
        on.top + (y - blur).min(0.0),
        on.right + (x + blur).max(0.0),
        on.bottom + (y + blur).max(0.0),
    ))
}

/// How far a line is drawn beside its path at most.
fn reach(s: &Step<'_, '_>, r: Ref<Context>) -> f32 {
    let state = s.mem.get(r).state;
    let number = |at: u32| state::number(s.mem, state, at) as f32;
    let is_miter = state::is_word(s.mem, state, cell::JOIN, s.interpreter.store, "miter");
    let limit = if is_miter { number(cell::LIMIT) } else { 1.0 };
    number(cell::WIDTH) / 2.0 * limit.max(std::f32::consts::SQRT_2)
}

/// The path that is given in this place, or that of the context, and where the arguments go on.
fn path_given(s: &Step<'_, '_>, r: Ref<Context>) -> (Told, usize) {
    match s.given(0).as_object() {
        Some(of) => {
            let state = crate::platform::state(s.mem, of);
            (track::told(s.mem, track::at(state)), 1)
        }
        None => (track::told(s.mem, s.mem.get(r).path), 0),
    }
}

fn is_even(s: &Step<'_, '_>, at: usize) -> bool {
    let word = s.interpreter.store.name("evenodd");
    s.given(at) == Value::name(word.0)
}

fn drawn(s: &mut Step<'_, '_>, kind: Kind) -> Result<Value, Next> {
    let r = super::this(s);
    let (path, next) = path_given(s, r);
    if path.length == 0 || is_flat(s, r) {
        return Ok(Value::UNDEFINED);
    }
    let is_even = kind == Kind::Fill && is_even(s, next);
    let (ink_at, wider) = match kind {
        Kind::Fill => (cell::FILL, 0.0),
        _ => (cell::STROKE, reach(s, r)),
    };
    let state = s.mem.get(r).state;
    let (ink, print) = style::ink(s.mem, state, ink_at);
    let mut more = Print::default();
    more.word(print);
    more.word(track::printed(&path));
    let [left, top, right, bottom] = path.sides;
    let mode = state::text_of(s.interpreter.store, s.mem, s.mem.get(r).state, cell::MODE);
    let is_wide = raster::mode::Mode::named(&mode).is_none_or(raster::mode::Mode::reaches_outside);
    if !is_wide && (left > right || left == right && top == bottom) {
        // Skia draws nothing of a path that is one point.
        return Ok(Value::UNDEFINED);
    }
    let sides = around(s, r, Rect::new(left, top, right, bottom), wider);
    s.work.charge(path.length.into());
    let given = [
        ink,
        Row::value(path.steps),
        Value::number(path.length.into()),
        Value::boolean(is_even),
    ];
    more.word(is_even.into());
    act(s, r, kind, &given, number_of(more.value()) as u64, sides)?;
    Ok(Value::UNDEFINED)
}

fn clip(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let r = super::this(s);
    let (path, next) = path_given(s, r);
    let is_even = is_even(s, next);
    let state = s.mem.get(r).state;
    let outer = state::get(s.mem, state, cell::CLIP);
    let mut print = Print::default();
    print.word(track::printed(&path));
    if outer != Value::HOLE {
        print.word(style::print_at(s.mem, outer));
    }
    let matrix = super::matrix::of(s.mem, state).map(Value::number);
    let cells = [
        outer,
        Row::value(path.steps),
        Value::number(path.length.into()),
        Value::boolean(is_even),
    ];
    let cells = cells.into_iter().chain(matrix).collect();
    let clip = style::printed(s.mem, print, cells);
    state::set(s.mem, r, cell::CLIP, clip);
    Ok(Value::UNDEFINED)
}

/// `clearRect()`, `fillRect()` and `strokeRect()`.
fn rect(s: &mut Step<'_, '_>, kind: Kind) -> Result<Value, Next> {
    let given: [f64; 4] = numbers(s, 0)?;
    let r = super::this(s);
    if given.iter().any(|v| !v.is_finite()) || is_flat(s, r) {
        return Ok(Value::UNDEFINED);
    }
    let [mut x, mut y, mut width, mut height] = given.map(|v| f64::from(v as f32));
    if width < 0.0 {
        (x, width) = (x + width, -width);
    }
    if height < 0.0 {
        (y, height) = (y + height, -height);
    }
    let is_none = match kind {
        Kind::StrokeRect => width == 0.0 && height == 0.0,
        _ => width == 0.0 || height == 0.0,
    };
    if is_none {
        return Ok(Value::UNDEFINED);
    }
    let of = [x, y, x + width, y + height].map(|v| v as f32);
    let of = Rect::new(of[0], of[1], of[2], of[3]);
    let numbers = [x, y, width, height].map(Value::number);
    let state = s.mem.get(r).state;
    if kind == Kind::Clear {
        let sides = on_canvas(s, r, of);
        let [width, height] = super::size(s.mem, r).map(|side| side as f32);
        let has_clip = state::get(s.mem, state, cell::CLIP) != Value::HOLE;
        let is_straight = matrix_of(s.mem, state).keeps_rects();
        let covers =
            sides.left <= 0.0 && sides.top <= 0.0 && sides.right >= width && sides.bottom >= height;
        if covers && is_straight && !has_clip {
            // Nothing is left of what was drawn.
            s.work.charge(4);
            super::clear(s.interpreter.store, s.mem, r);
            super::drew(s.interpreter, s.mem, r);
            return Ok(Value::UNDEFINED);
        }
        act(s, r, kind, &numbers, 0, Some(sides))?;
        return Ok(Value::UNDEFINED);
    }
    let (ink_at, wider) = match kind {
        Kind::FillRect => (cell::FILL, 0.0),
        _ => (cell::STROKE, reach(s, r)),
    };
    let (ink, print) = style::ink(s.mem, state, ink_at);
    let sides = around(s, r, of, wider);
    let [x, y, width, height] = numbers;
    act(s, r, kind, &[ink, x, y, width, height], print, sides)?;
    Ok(Value::UNDEFINED)
}

fn on_canvas(s: &Step<'_, '_>, r: Ref<Context>, of: Rect) -> Rect {
    let matrix = matrix_of(s.mem, s.mem.get(r).state);
    let on = Path::rect(of).mapped(&matrix).bounds();
    on.unwrap_or(Rect::new(0.0, 0.0, f32::MAX, f32::MAX))
}

fn text(s: &mut Step<'_, '_>, kind: Kind) -> Result<Value, Next> {
    let [x, y] = numbers(s, 1)?;
    let most = match s.given(3) {
        Value::HOLE => None,
        v => Some(number_of(known(s, v)?)),
    };
    let r = super::this(s);
    let is_finite = x.is_finite() && y.is_finite() && most.is_none_or(f64::is_finite);
    if !is_finite || most.is_some_and(|most| most <= 0.0) {
        return Ok(Value::UNDEFINED);
    }
    let set = Set::given(s, r)?;
    if set.units.is_empty() || is_flat(s, r) {
        return Ok(Value::UNDEFINED);
    }
    let width = set.width();
    let by = most.map_or(1.0, |most| (most as f32 / width).min(1.0));
    let left = x as f32 - set.before(width * by);
    let baseline = y as f32 + set.baseline;
    let ink_at = match kind {
        Kind::FillText => cell::FILL,
        _ => cell::STROKE,
    };
    let (ink, print) = style::ink(s.mem, s.mem.get(r).state, ink_at);
    let mut more = Print::default();
    more.word(print);
    more.text(&set.units);
    let written = text::of_units(s.mem, &set.units);
    let high = set.style.font.size.get() * 1.5;
    let across = Rect::new(
        left - high,
        baseline - high,
        left + width * by + high,
        baseline + high,
    );
    let wider = if kind == Kind::StrokeText {
        reach(s, r)
    } else {
        0.0
    };
    let sides = around(s, r, across, wider);
    let style = Value::name(s.interpreter.store.name(&set.written).0);
    more.text(&set.written.encode_utf16().collect::<Vec<u16>>());
    s.work.charge(4 * set.units.len() as u64);
    let given = [
        ink,
        written,
        Value::number(left.into()),
        Value::number(baseline.into()),
        Value::number(by.into()),
        style,
    ];
    act(s, r, kind, &given, number_of(more.value()) as u64, sides)?;
    Ok(Value::UNDEFINED)
}

/// `drawImage()`, of whose arguments the second to the last are where all of the picture goes, with or without a size, or a part of it and
/// where that goes.
fn image(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let count = (1..9).take_while(|i| s.given(*i) != Value::HOLE).count();
    let mut given = [0.0; 8];
    for (i, to) in given[..count].iter_mut().enumerate() {
        let v = s.given(i + 1);
        *to = number_of(known(s, v)?);
    }
    let of = match picture::given(s, 0)? {
        picture::Given::Picture(of) => of,
        picture::Given::Nothing => return Ok(Value::UNDEFINED),
    };
    if given.iter().any(|v| !v.is_finite()) {
        return Ok(Value::UNDEFINED);
    }
    let own = picture::shown_size(s, 0, of);
    let [sx, sy, sw, sh, dx, dy, dw, dh] = match count {
        2 => [0.0, 0.0, own[0], own[1], given[0], given[1], own[0], own[1]],
        4 => [
            0.0, 0.0, own[0], own[1], given[0], given[1], given[2], given[3],
        ],
        _ => given,
    };
    let sorted = |at: f64, side: f64| match side < 0.0 {
        true => [(at + side) as f32, at as f32],
        false => [at as f32, (at + side) as f32],
    };
    let ([left, right], [top, bottom]) = (sorted(sx, sw), sorted(sy, sh));
    let from = Rect::new(left, top, right, bottom);
    let ([left, right], [top, bottom]) = (sorted(dx, dw), sorted(dy, dh));
    let to = Rect::new(left, top, right, bottom);
    let r = super::this(s);
    show(s, r, (of, own), [from, to])?;
    Ok(Value::UNDEFINED)
}

/// Draws a part of a picture, which counts as so large, somewhere.
pub fn show(
    s: &mut Step<'_, '_>,
    r: Ref<Context>,
    (of, own): (Value, [f64; 2]),
    [from, to]: [Rect; 2],
) -> Result<(), Next> {
    // "Clip the source rectangle to the image", and the other in proportion.
    let whole = own.map(|side| side as f32);
    let seen = from.meet(Rect::new(0.0, 0.0, whole[0], whole[1]));
    if from.is_empty() || to.is_empty() || seen.is_empty() || is_flat(s, r) {
        return Ok(());
    }
    let by = [
        (to.right - to.left) / (from.right - from.left),
        (to.bottom - to.top) / (from.bottom - from.top),
    ];
    let to = match seen == from {
        true => to,
        false => Rect::new(
            to.left + (seen.left - from.left) * by[0],
            to.top + (seen.top - from.top) * by[1],
            to.left + (seen.right - from.left) * by[0],
            to.top + (seen.bottom - from.top) * by[1],
        ),
    };
    let pixels = picture::size(s.mem, of).map(|side| side as f32);
    let own = [pixels[0] / whole[0], pixels[1] / whole[1]];
    let of_pixels = [
        seen.left * own[0],
        seen.top * own[1],
        seen.right * own[0],
        seen.bottom * own[1],
    ];
    let sides = around(s, r, to, 0.0);
    let to = [to.left, to.top, to.right, to.bottom];
    if picture::is_solid(s.mem, of) && covers(s, r, to) {
        // Nothing is seen of what was drawn before.
        s.mem.edit(r).last = Ref::NONE;
    }
    let print = style::print_at(s.mem, of);
    let numbers = of_pixels.into_iter().chain(to);
    let numbers = numbers.map(|v| Value::number(v.into()));
    let given: Vec<Value> = [of].into_iter().chain(numbers).collect();
    act(s, r, Kind::Image, &given, print, sides)
}

/// Whether nothing of the canvas shows through something solid that is drawn there: it lies upright over all of it, and is not cut, mixed or let through.
fn covers(s: &Step<'_, '_>, r: Ref<Context>, [left, top, right, bottom]: [f32; 4]) -> bool {
    let state = s.mem.get(r).state;
    let matrix = matrix_of(s.mem, state);
    let is_upright =
        [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]].map(|[x, y]| matrix.map(Point::new(x, y)));
    let [corner, across, down] = is_upright;
    let is_upright = across.y == corner.y && down.x == corner.x;
    let ends = [
        matrix.map(Point::new(left, top)),
        matrix.map(Point::new(right, bottom)),
    ];
    let [width, height] = super::size(s.mem, r).map(|side| side as f32);
    let is_over = ends[0].x.min(ends[1].x) <= 0.0
        && ends[0].y.min(ends[1].y) <= 0.0
        && ends[0].x.max(ends[1].x) >= width
        && ends[0].y.max(ends[1].y) >= height;
    let mode = state::text_of(s.interpreter.store, s.mem, state, cell::MODE);
    is_upright
        && is_over
        && mode == "source-over"
        && state::number(s.mem, state, cell::ALPHA) == 1.0
        && state::get(s.mem, state, cell::CLIP) == Value::HOLE
}

/// Has a canvas show a picture from its corner, and nothing of what was drawn before.
pub fn begins(store: &Store, mem: &mut Mem, r: Ref<Context>, of: Value) {
    mem.edit(r).last = Ref::NONE;
    let print = style::print_at(mem, of);
    note(store, mem, r, Kind::Begins, &[of], print);
}

/// Puts a part of a picture on the canvas as it is: `putImageData()`.
pub fn put(
    s: &mut Step<'_, '_>,
    r: Ref<Context>,
    of: Value,
    [left, top, right, bottom]: [f64; 4],
    [x, y]: [f64; 2],
) -> Result<(), Next> {
    let to = [x + left, y + top, x + right, y + bottom].map(|v| v as f32);
    let to = Rect::new(to[0], to[1], to[2], to[3]);
    let numbers = [left, top, right, bottom, x + left, y + top].map(Value::number);
    let given: Vec<Value> = [of].into_iter().chain(numbers).collect();
    let print = style::print_at(s.mem, of);
    act(s, r, Kind::Put, &given, print, Some(to))
}

/// The line that a state says.
pub fn line(store: &Store, mem: &Mem, state: Ref<Row>) -> Line {
    use raster::stroke::{Cap, Join, Pen};
    let number = |at: u32| state::number(mem, state, at) as f32;
    let word = |at: u32| state::text_of(store, mem, state, at);
    let dashes = match state::get(mem, state, cell::DASH) {
        Value::HOLE => Vec::new(),
        of => {
            let cells = *mem.get(Row::at(of)).cells;
            cells.iter(mem).map(|v| number_of(v) as f32).collect()
        }
    };
    // A line of dashes that come to nothing is a whole one.
    let is_whole = dashes.iter().all(|v: &f32| *v == 0.0);
    Line {
        pen: Pen {
            width: number(cell::WIDTH),
            cap: match word(cell::CAP).as_str() {
                "round" => Cap::Round,
                "square" => Cap::Square,
                _ => Cap::Butt,
            },
            join: match word(cell::JOIN).as_str() {
                "round" => Join::Round,
                "bevel" => Join::Bevel,
                _ => Join::Miter,
            },
            limit: number(cell::LIMIT),
        },
        dashes: if is_whole { Vec::new() } else { dashes },
        shift: number(cell::DASH_SHIFT),
    }
}

/// `isPointInPath()` and `isPointInStroke()`: the point is one of the canvas, and the path is in the coordinates of now.
fn holds(s: &mut Step<'_, '_>, is_line: bool) -> Result<Value, Next> {
    let r = super::this(s);
    let (path, next) = path_given(s, r);
    let [x, y] = numbers(s, next)?;
    let state = s.mem.get(r).state;
    let matrix = matrix_of(s.mem, state);
    let back = matrix.inverse();
    let (true, Some(back), true) = (path.length > 0, back, x.is_finite() && y.is_finite()) else {
        return Ok(Value::FALSE);
    };
    s.work.charge(path.length.into());
    let rule = match is_even(s, next + 2) {
        true => Rule::EvenOdd,
        false => Rule::NonZero,
    };
    let point = back.map(Point::new(x as f32, y as f32));
    let of = track::path(s.mem, path.steps, path.length);
    let of = match is_line {
        false => of,
        true => line(s.interpreter.store, s.mem, state).outline(of, &Matrix::IDENTITY),
    };
    Ok(Value::boolean(of.holds(point, rule)))
}

pub const MEMBERS: &[Built] = &[
    super::steps("fill", |s| early(drawn(s, Kind::Fill))),
    super::steps("stroke", |s| early(drawn(s, Kind::Stroke))),
    super::steps("clip", |s| early(clip(s))),
    super::steps("isPointInPath", |s| early(holds(s, false))),
    super::steps("isPointInStroke", |s| early(holds(s, true))),
    super::steps("clearRect", |s| early(rect(s, Kind::Clear))),
    super::steps("fillRect", |s| early(rect(s, Kind::FillRect))),
    super::steps("strokeRect", |s| early(rect(s, Kind::StrokeRect))),
    super::steps("fillText", |s| early(text(s, Kind::FillText))),
    super::steps("strokeText", |s| early(text(s, Kind::StrokeText))),
    super::steps("drawImage", |s| early(image(s))),
];

/// A list of the numbers of an act from one on.
pub fn given<const N: usize>(mem: &Mem, r: Ref<Act>, from: usize) -> [f32; N] {
    let all = &mem.get(r).given;
    std::array::from_fn(|i| number_of(all[from + i]) as f32)
}
