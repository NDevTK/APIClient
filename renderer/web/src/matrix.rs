//! geometry-1 §5 The DOMPoint interfaces and §6 The DOMMatrix interfaces.

use crate::given::Given;
use crate::member::{Built, NEW, attribute, does, to_json};
use crate::state::States;
use crate::{exception, platform, sheets};
use renderer_base::Text;
use renderer_css::supports;
use renderer_css::transform::Matrix;
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::bytes::{Element, Window};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::{operate, text};

/// §6.1: a matrix, and whether it is said to be one of the plane.
#[derive(Clone, Copy)]
pub struct Whole {
    pub matrix: Matrix,
    pub is_plane: bool,
}

const SAME: Matrix = Matrix::IDENTITY;

/// Where the elements of a matrix of the plane are among those of all, from `a` to `f`.
pub const PLANE: [[usize; 2]; 6] = [[0, 0], [0, 1], [1, 0], [1, 1], [3, 0], [3, 1]];

/// The cell that says whether it is of the plane, behind the sixteen elements.
const IS_PLANE: u32 = 16;

fn cells(mem: &Mem, r: Ref<Object>) -> Cells {
    *mem.get(Row::at(platform::state(mem, r))).cells
}

fn number_at(mem: &Mem, r: Ref<Object>, at: u32) -> f64 {
    let v = cells(mem, r).get(mem, at).and_then(Value::as_number);
    v.expect("it is of numbers")
}

fn read(mem: &Mem, r: Ref<Object>) -> Whole {
    let at = |column: usize, row: usize| number_at(mem, r, (column * 4 + row) as u32);
    Whole {
        matrix: Matrix([0, 1, 2, 3].map(|column| [0, 1, 2, 3].map(|row| at(column, row)))),
        is_plane: cells(mem, r).get(mem, IS_PLANE) == Some(Value::TRUE),
    }
}

fn state(mem: &mut Mem, of: &Whole) -> Value {
    let cells = of.matrix.0.as_flattened().iter();
    let cells = cells.map(|v| Value::number(*v));
    let cells: Vec<Value> = cells.chain([Value::boolean(of.is_plane)]).collect();
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

pub fn make(interpreter: &mut Interpreter<'_>, mem: &mut Mem, home: Home, of: &Whole) -> Value {
    let state = state(mem, of);
    Value::object(platform::make(interpreter, mem, home, state))
}

/// "Create a 2D matrix".
pub fn of_plane(numbers: [f64; 6]) -> Whole {
    let mut matrix = SAME;
    for ([column, row], v) in PLANE.into_iter().zip(numbers) {
        matrix.0[column][row] = v;
    }
    Whole {
        matrix,
        is_plane: true,
    }
}

/// "Validate and fixup" of the members of a DOMMatrix2DInit or a DOMMatrixInit in the order in which a conversion leaves them.
pub fn fixed(given: &[Value]) -> Result<Whole, &'static str> {
    const DEEP: [[usize; 2]; 10] = [
        [0, 2],
        [0, 3],
        [1, 2],
        [1, 3],
        [2, 0],
        [2, 1],
        [2, 2],
        [2, 3],
        [3, 2],
        [3, 3],
    ];
    let number = |at: usize| given[at].as_number();
    let mut whole = of_plane([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    for (i, [column, row]) in PLANE.into_iter().enumerate() {
        let (short, long) = (number(i), number(i + 6));
        if let (Some(short), Some(long)) = (short, long)
            && short != long
            && !(short.is_nan() && long.is_nan())
        {
            return Err("Property mismatch on matrix initialization.");
        }
        if let Some(v) = short.or(long) {
            whole.matrix.0[column][row] = v;
        }
    }
    if given.len() == 12 {
        return Ok(whole);
    }
    for (i, [column, row]) in DEEP.into_iter().enumerate() {
        whole.matrix.0[column][row] = number(13 + i).expect("each has a default");
    }
    let is_deep = DEEP.iter().any(|at| {
        let [column, row] = *at;
        whole.matrix.0[column][row] != SAME.0[column][row]
    });
    match given[12] {
        Value::TRUE if is_deep => {
            let why = "The is2D member is set to true but the input matrix is a 3d matrix.";
            return Err(why);
        }
        Value::HOLE => whole.is_plane = !is_deep,
        said => whole.is_plane = said == Value::TRUE,
    }
    Ok(whole)
}

fn given(call: &mut Call<'_, '_>, i: usize) -> Result<Whole, Stop> {
    let fields = *call.mem.get(Row::at(call.given(i))).cells;
    let fields: Vec<Value> = fields.iter(call.mem).collect();
    let mut known = Vec::with_capacity(fields.len());
    for v in fields {
        known.push(if v == Value::HOLE { v } else { call.known(v)? });
    }
    fixed(&known).map_err(|why| {
        let web = crate::member::web(call.interpreter.store);
        let why = web.refusal(crate::member::context(call.data(), 0), why);
        call.type_error(&why)
    })
}

/// A number among the arguments, or this where it was not given.
fn or(call: &mut Call<'_, '_>, i: usize, else_: f64) -> Result<f64, Stop> {
    match call.given(i) {
        Value::HOLE => Ok(else_),
        v => {
            let v = call.known(v)?;
            Ok(v.as_number().expect("it was converted to a number"))
        }
    }
}

fn scale([x, y, z]: [f64; 3]) -> Matrix {
    let mut matrix = SAME;
    (matrix.0[0][0], matrix.0[1][1], matrix.0[2][2]) = (x, y, z);
    matrix
}

fn slanted([across, down]: [f64; 2]) -> Matrix {
    let mut matrix = SAME;
    (matrix.0[1][0], matrix.0[0][1]) = (across, down);
    matrix
}

fn tangent(degrees: f64) -> f64 {
    let angle = degrees.to_radians();
    math::sin(angle) / math::cos(angle)
}

/// "Inverted", or none for one that has no inverse.
fn inverse(of: &Matrix) -> Option<Matrix> {
    let m = &of.0;
    let without = |column: usize, row: usize| {
        let of = |skipped: usize| (0..4).filter(move |i| *i != skipped);
        let columns: Vec<usize> = of(column).collect();
        let rows: Vec<usize> = of(row).collect();
        let at = |c: usize, r: usize| m[columns[c]][rows[r]];
        at(0, 0) * (at(1, 1) * at(2, 2) - at(1, 2) * at(2, 1))
            - at(1, 0) * (at(0, 1) * at(2, 2) - at(0, 2) * at(2, 1))
            + at(2, 0) * (at(0, 1) * at(1, 2) - at(0, 2) * at(1, 1))
    };
    let sign = |i: usize| if i.is_multiple_of(2) { 1.0 } else { -1.0 };
    let whole: f64 = (0..4).map(|c| m[c][0] * sign(c) * without(c, 0)).sum();
    if whole == 0.0 || !whole.is_finite() {
        return None;
    }
    let of = |c: usize, r: usize| sign(c + r) * without(r, c) / whole + 0.0;
    Some(Matrix([0, 1, 2, 3].map(|c| [0, 1, 2, 3].map(|r| of(c, r)))))
}

type Changes = fn(&mut Call<'_, '_>, Whole) -> Result<Whole, Stop>;

/// `this` changed, or a new DOMMatrix with what it would be.
fn change<const IS_SELF: bool>(call: &mut Call<'_, '_>, to: Changes) -> Result<Value, Stop> {
    let this = call.this_node();
    let old = read(call.mem, this);
    let new = to(call, old)?;
    if !IS_SELF {
        return Ok(make(call.interpreter, call.mem, Home::DOMMatrix, &new));
    }
    let cells = cells(call.mem, this);
    for (i, v) in new.matrix.0.as_flattened().iter().enumerate() {
        cells.set(call.mem, i as u32, Value::number(*v));
    }
    cells.set(call.mem, IS_PLANE, Value::boolean(new.is_plane));
    Ok(call.this)
}

fn then(of: Whole, by: &Matrix, is_plane: bool) -> Whole {
    Whole {
        matrix: of.matrix.after(by),
        is_plane: of.is_plane && is_plane,
    }
}

fn translated(call: &mut Call<'_, '_>, of: Whole) -> Result<Whole, Stop> {
    let by = [or(call, 0, 0.0)?, or(call, 1, 0.0)?, or(call, 2, 0.0)?];
    Ok(then(of, &Matrix::shift(by), by[2] == 0.0))
}

fn about(of: Whole, by: [f64; 3], origin: [f64; 3]) -> Whole {
    let from = then(of, &Matrix::shift(origin), origin[2] == 0.0);
    let scaled = then(from, &scale(by), by[2] == 1.0);
    then(scaled, &Matrix::shift(origin.map(|v| -v)), true)
}

fn scaled(call: &mut Call<'_, '_>, of: Whole) -> Result<Whole, Stop> {
    let x = or(call, 0, 1.0)?;
    let by = [x, or(call, 1, x)?, or(call, 2, 1.0)?];
    let origin = [or(call, 3, 0.0)?, or(call, 4, 0.0)?, or(call, 5, 0.0)?];
    Ok(about(of, by, origin))
}

fn scaled_deep(call: &mut Call<'_, '_>, of: Whole) -> Result<Whole, Stop> {
    let by = or(call, 0, 1.0)?;
    let origin = [or(call, 1, 0.0)?, or(call, 2, 0.0)?, or(call, 3, 0.0)?];
    Ok(about(of, [by; 3], origin))
}

fn scaled_flat(call: &mut Call<'_, '_>, of: Whole) -> Result<Whole, Stop> {
    let by = [or(call, 0, 1.0)?, or(call, 1, 1.0)?, 1.0];
    Ok(about(of, by, [0.0; 3]))
}

fn rotated(call: &mut Call<'_, '_>, of: Whole) -> Result<Whole, Stop> {
    let mut by = [or(call, 0, 0.0)?, or(call, 1, 0.0)?, or(call, 2, 0.0)?];
    if call.given(1) == Value::HOLE && call.given(2) == Value::HOLE {
        by = [0.0, 0.0, by[0]];
    }
    let [x, y, z] = by;
    let turned = then(of, &Matrix::turn([0.0, 0.0, 1.0], z), true);
    let turned = then(turned, &Matrix::turn([0.0, 1.0, 0.0], y), y == 0.0);
    Ok(then(turned, &Matrix::turn([1.0, 0.0, 0.0], x), x == 0.0))
}

fn rotated_to(call: &mut Call<'_, '_>, of: Whole) -> Result<Whole, Stop> {
    let (x, y) = (or(call, 0, 0.0)?, or(call, 1, 0.0)?);
    let angle = match x == 0.0 && y == 0.0 {
        true => 0.0,
        false => math::atan2(y, x).to_degrees(),
    };
    Ok(then(of, &Matrix::turn([0.0, 0.0, 1.0], angle), true))
}

fn rotated_about(call: &mut Call<'_, '_>, of: Whole) -> Result<Whole, Stop> {
    let axis = [or(call, 0, 0.0)?, or(call, 1, 0.0)?, or(call, 2, 0.0)?];
    let angle = or(call, 3, 0.0)?;
    let is_plane = axis[0] == 0.0 && axis[1] == 0.0;
    Ok(then(of, &Matrix::turn(axis, angle), is_plane))
}

fn slants_across(call: &mut Call<'_, '_>, of: Whole) -> Result<Whole, Stop> {
    let by = tangent(or(call, 0, 0.0)?);
    Ok(then(of, &slanted([by, 0.0]), true))
}

fn slants_down(call: &mut Call<'_, '_>, of: Whole) -> Result<Whole, Stop> {
    let by = tangent(or(call, 0, 0.0)?);
    Ok(then(of, &slanted([0.0, by]), true))
}

fn multiplied(call: &mut Call<'_, '_>, of: Whole) -> Result<Whole, Stop> {
    let by = given(call, 0)?;
    Ok(then(of, &by.matrix, by.is_plane))
}

fn multiplied_before(call: &mut Call<'_, '_>, of: Whole) -> Result<Whole, Stop> {
    let by = given(call, 0)?;
    Ok(then(by, &of.matrix, of.is_plane))
}

fn inverted(_: &mut Call<'_, '_>, of: Whole) -> Result<Whole, Stop> {
    Ok(match inverse(&of.matrix) {
        Some(matrix) => Whole { matrix, ..of },
        None => Whole {
            matrix: Matrix([[f64::NAN; 4]; 4]),
            is_plane: false,
        },
    })
}

/// "Parse a string into an abstract matrix": what a transform list is that asks for no box and no font.
fn parsed(call: &mut Call<'_, '_>, v: Value) -> Result<Whole, Stop> {
    let store = call.interpreter.store;
    let v = call.known(v)?;
    let written = text::whole(store, call.mem, v).to_string();
    if written.is_empty() {
        return Ok(of_plane([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
    }
    let written = written.trim();
    let whole = Text::from(written);
    let name: Vec<u16> = "transform".encode_utf16().collect();
    let is_one = crate::style::tokenized(&whole, |text| {
        supports::declaration(store, &name, text, 0..text.end())
    });
    let is_wide = ["inherit", "initial", "unset", "revert", "revert-layer"]
        .iter()
        .any(|word| word.eq_ignore_ascii_case(written));
    if !is_one || is_wide || written.contains("var(") {
        let why = format!("Failed to parse '{written}'.");
        return Err(exception::throw(call, "SyntaxError", &why));
    }
    let low = written.to_ascii_lowercase();
    let relative = [
        "em", "rem", "ex", "rex", "cap", "rcap", "ch", "rch", "ic", "ric", "lh", "rlh", "vw", "vh",
        "vi", "vb", "vmin", "vmax", "cqw", "cqh", "cqi", "cqb", "cqmin", "cqmax", "%",
    ];
    let ends = |(at, unit): (usize, &str)| {
        let before = low[..at].ends_with(|c: char| c.is_ascii_digit() || c == '.');
        let behind = !low[at + unit.len()..].starts_with(|c: char| c.is_ascii_alphanumeric());
        before && behind
    };
    let is_counted = low.contains("sibling-index(") || low.contains("sibling-count(");
    if is_counted
        || relative
            .iter()
            .any(|unit| low.match_indices(unit).any(ends))
    {
        let why = "Values must be resolvable at parse time";
        return Err(exception::throw(call, "SyntaxError", why));
    }
    let styled = sheets::styled(call.interpreter, call.mem);
    let style = Text::from(format!("transform:{written}").as_str());
    let style = styled.within(
        States {
            store,
            mem: call.mem,
        },
        None,
        style,
    );
    let matrix = Matrix::of(style.named("transform"), [0.0; 2]).unwrap_or(SAME);
    let is_deep = ["3d(", "z(", "rotatex(", "rotatey(", "perspective("];
    Ok(Whole {
        matrix,
        is_plane: !is_deep.iter().any(|name| low.contains(name)),
    })
}

/// "Create a matrix from a sequence" of six or sixteen numbers.
fn listed(numbers: &[f64]) -> Option<Whole> {
    if let Ok(numbers) = <[f64; 6]>::try_from(numbers) {
        return Some(of_plane(numbers));
    }
    let (columns, rest) = numbers.as_chunks::<4>();
    let columns = columns.try_into().ok().filter(|_| rest.is_empty())?;
    Some(Whole {
        matrix: Matrix(columns),
        is_plane: false,
    })
}

fn uneven(call: &mut Call<'_, '_>) -> Stop {
    let why =
        "The sequence must contain 6 elements for a 2D matrix or 16 elements for a 3D matrix.";
    let web = crate::member::web(call.interpreter.store);
    let why = web.refusal(crate::member::context(call.data(), 0), why);
    call.type_error(&why)
}

fn new<const IS_MUTABLE: bool>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let given = call.given(0);
    let whole = if given == Value::HOLE {
        of_plane([1.0, 0.0, 0.0, 1.0, 0.0, 0.0])
    } else if text::is_text(given) || renderer_js::unknown::as_unknown(given).is_some() {
        parsed(call, given)?
    } else {
        let all = *call.mem.get(Row::at(given)).cells;
        let all: Vec<Value> = all.iter(call.mem).collect();
        let mut numbers = Vec::with_capacity(all.len());
        for v in all {
            let v = call.known(v)?;
            numbers.push(v.as_number().expect("a sequence of numbers"));
        }
        match listed(&numbers) {
            Some(whole) => whole,
            None => return Err(uneven(call)),
        }
    };
    let state = state(call.mem, &whole);
    let r = platform::make(call.interpreter, call.mem, home(IS_MUTABLE), state);
    platform::made(call, r)
}

const fn home(is_mutable: bool) -> Home {
    match is_mutable {
        true => Home::DOMMatrix,
        false => Home::DOMMatrixReadOnly,
    }
}

fn from_matrix<const IS_MUTABLE: bool>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let whole = given(call, 0)?;
    Ok(make(call.interpreter, call.mem, home(IS_MUTABLE), &whole))
}

fn from_array<const IS_MUTABLE: bool>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let window = Window::of(call.mem, call.given(0).as_object().expect("a typed array"));
    let count = window.now(call.mem).unwrap_or(0);
    if count != 6 && count != 16 {
        return Err(uneven(call));
    }
    let numbers: Vec<f64> = (0..count)
        .map(|i| window.read(call.mem, i).as_number().unwrap_or(f64::NAN))
        .collect();
    let whole = listed(&numbers).expect("it is of six or sixteen");
    Ok(make(call.interpreter, call.mem, home(IS_MUTABLE), &whole))
}

fn to_array(call: &mut Call<'_, '_>, element: Element) -> Result<Value, Stop> {
    let whole = read(call.mem, call.this_node());
    let r = call.interpreter.typed_array_of(call.mem, element, 16);
    let window = Window::of(call.mem, r);
    for (i, v) in whole.matrix.0.as_flattened().iter().enumerate() {
        window.write(call.mem, i as u32, Value::number(*v));
    }
    Ok(Value::object(r))
}

fn written(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let whole = read(call.mem, call.this_node());
    let numbers: Vec<f64> = match whole.is_plane {
        true => PLANE
            .iter()
            .map(|at| whole.matrix.0[at[0]][at[1]])
            .collect(),
        false => whole.matrix.0.concat(),
    };
    if numbers.iter().any(|v| !v.is_finite()) {
        let why = "DOMMatrix cannot be serialized with NaN or Infinity values.";
        return Err(exception::throw(call, "InvalidStateError", why));
    }
    let mut all = Vec::new();
    for v in numbers {
        let v = operate::to_text(call.mem, Value::number(v));
        all.push(text::whole(call.interpreter.store, call.mem, v).to_string());
    }
    let name = if whole.is_plane { "matrix" } else { "matrix3d" };
    Ok(call.text(&format!("{name}({})", all.join(", "))))
}

fn point(call: &mut Call<'_, '_>) -> Result<[f64; 4], Stop> {
    let mut point = [0.0; 4];
    for (to, field) in point.iter_mut().zip([1, 2, 3, 0]) {
        let v = call.given_field(0, field);
        *to = call.known(v)?.as_number().expect("each has a default");
    }
    Ok(point)
}

fn through(matrix: &Matrix, p: [f64; 4]) -> [f64; 4] {
    [0, 1, 2, 3].map(|row| (0..4).map(|column| matrix.0[column][row] * p[column]).sum())
}

fn element<const AT: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    Ok(Value::number(number_at(call.mem, call.this_node(), AT)))
}

/// An element that is another than that of `SAME` where the plane has none makes the matrix one of space.
fn set_element<const AT: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let v = call.given(0);
    let v = call.known(v)?;
    let this = cells(call.mem, call.this_node());
    this.set(call.mem, AT, v);
    let (column, row) = ((AT / 4) as usize, (AT % 4) as usize);
    let is_same = v.as_number() == Some(SAME.0[column][row]);
    if !PLANE.contains(&[column, row]) && !is_same {
        this.set(call.mem, IS_PLANE, Value::FALSE);
    }
    Ok(Value::UNDEFINED)
}

macro_rules! elements {
    ($($name:literal $at:literal,)*) => {
        const GET: &[Built] = &[$(does($name, element::<$at>),)*];
        const SET: &[Built] = &[$(attribute($name, element::<$at>, set_element::<$at>),)*];
    };
}
elements! {
    "a" 0, "b" 1, "c" 4, "d" 5, "e" 12, "f" 13,
    "m11" 0, "m12" 1, "m13" 2, "m14" 3, "m21" 4, "m22" 5, "m23" 6, "m24" 7,
    "m31" 8, "m32" 9, "m33" 10, "m34" 11, "m41" 12, "m42" 13, "m43" 14, "m44" 15,
}

pub const MATRIX_READ_ONLY: &[&[Built]] = &[GET, READS];
pub const MATRIX: &[&[Built]] = &[SET, CHANGES];

const READS: &[Built] = &[
    does(NEW, new::<false>),
    does("fromMatrix", from_matrix::<false>),
    does("fromFloat32Array", from_array::<false>),
    does("fromFloat64Array", from_array::<false>),
    does("is2D", |call| {
        Ok(Value::boolean(read(call.mem, call.this_node()).is_plane))
    }),
    does("isIdentity", |call| {
        Ok(Value::boolean(
            read(call.mem, call.this_node()).matrix == SAME,
        ))
    }),
    does("translate", |call| change::<false>(call, translated)),
    does("scale", |call| change::<false>(call, scaled)),
    does("scaleNonUniform", |call| change::<false>(call, scaled_flat)),
    does("scale3d", |call| change::<false>(call, scaled_deep)),
    does("rotate", |call| change::<false>(call, rotated)),
    does("rotateFromVector", |call| change::<false>(call, rotated_to)),
    does("rotateAxisAngle", |call| {
        change::<false>(call, rotated_about)
    }),
    does("skewX", |call| change::<false>(call, slants_across)),
    does("skewY", |call| change::<false>(call, slants_down)),
    does("multiply", |call| change::<false>(call, multiplied)),
    does("flipX", |call| {
        change::<false>(call, |_, of| Ok(then(of, &scale([-1.0, 1.0, 1.0]), true)))
    }),
    does("flipY", |call| {
        change::<false>(call, |_, of| Ok(then(of, &scale([1.0, -1.0, 1.0]), true)))
    }),
    does("inverse", |call| change::<false>(call, inverted)),
    does("transformPoint", |call| {
        let whole = read(call.mem, call.this_node());
        let point = through(&whole.matrix, point(call)?);
        Ok(make_point(call, Home::DOMPoint, point))
    }),
    does("toFloat32Array", |call| to_array(call, Element::Float32)),
    does("toFloat64Array", |call| to_array(call, Element::Float64)),
    does("toString", written),
    does("toJSON", to_json),
];

const CHANGES: &[Built] = &[
    does(NEW, new::<true>),
    does("fromMatrix", from_matrix::<true>),
    does("fromFloat32Array", from_array::<true>),
    does("fromFloat64Array", from_array::<true>),
    does("multiplySelf", |call| change::<true>(call, multiplied)),
    does("preMultiplySelf", |call| {
        change::<true>(call, multiplied_before)
    }),
    does("translateSelf", |call| change::<true>(call, translated)),
    does("scaleSelf", |call| change::<true>(call, scaled)),
    does("scale3dSelf", |call| change::<true>(call, scaled_deep)),
    does("rotateSelf", |call| change::<true>(call, rotated)),
    does("rotateFromVectorSelf", |call| {
        change::<true>(call, rotated_to)
    }),
    does("rotateAxisAngleSelf", |call| {
        change::<true>(call, rotated_about)
    }),
    does("skewXSelf", |call| change::<true>(call, slants_across)),
    does("skewYSelf", |call| change::<true>(call, slants_down)),
    does("invertSelf", |call| change::<true>(call, inverted)),
    does("setMatrixValue", |call| {
        change::<true>(call, |call, _| {
            let v = call.given(0);
            parsed(call, v)
        })
    }),
];

fn make_point(call: &mut Call<'_, '_>, home: Home, point: [f64; 4]) -> Value {
    let cells = List::default().extend(call.mem, point.map(Value::number));
    let state = Row::value(Row::of(call.mem, cells));
    Value::object(platform::make(call.interpreter, call.mem, home, state))
}

const fn home_of_point(is_mutable: bool) -> Home {
    match is_mutable {
        true => Home::DOMPoint,
        false => Home::DOMPointReadOnly,
    }
}

fn new_point<const IS_MUTABLE: bool>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let given = [0, 1, 2, 3].map(|i| call.given(i));
    let state = List::default().extend(call.mem, given);
    let state = Row::value(Row::of(call.mem, state));
    let home = home_of_point(IS_MUTABLE);
    let r = platform::make(call.interpreter, call.mem, home, state);
    platform::made(call, r)
}

fn from_point<const IS_MUTABLE: bool>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let given = [1, 2, 3, 0].map(|field| call.given_field(0, field));
    let state = List::default().extend(call.mem, given);
    let state = Row::value(Row::of(call.mem, state));
    let home = home_of_point(IS_MUTABLE);
    Ok(Value::object(platform::make(
        call.interpreter,
        call.mem,
        home,
        state,
    )))
}

fn coordinate<const AT: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let v = cells(call.mem, call.this_node()).get(call.mem, AT);
    Ok(v.expect("a point has four"))
}

fn set_coordinate<const AT: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let given = call.given(0);
    cells(call.mem, call.this_node()).set(call.mem, AT, given);
    Ok(Value::UNDEFINED)
}

pub const POINT_READ_ONLY: &[Built] = &[
    does(NEW, new_point::<false>),
    does("fromPoint", from_point::<false>),
    does("x", coordinate::<0>),
    does("y", coordinate::<1>),
    does("z", coordinate::<2>),
    does("w", coordinate::<3>),
    does("matrixTransform", |call| {
        let whole = given(call, 0)?;
        let this = cells(call.mem, call.this_node());
        let mut point = [0.0; 4];
        for (i, to) in point.iter_mut().enumerate() {
            let v = this.get(call.mem, i as u32).expect("a point has four");
            *to = call.known(v)?.as_number().expect("a number");
        }
        let point = through(&whole.matrix, point);
        Ok(make_point(call, Home::DOMPoint, point))
    }),
    does("toJSON", to_json),
];

pub const POINT: &[Built] = &[
    does(NEW, new_point::<true>),
    does("fromPoint", from_point::<true>),
    attribute("x", coordinate::<0>, set_coordinate::<0>),
    attribute("y", coordinate::<1>, set_coordinate::<1>),
    attribute("z", coordinate::<2>, set_coordinate::<2>),
    attribute("w", coordinate::<3>, set_coordinate::<3>),
];
