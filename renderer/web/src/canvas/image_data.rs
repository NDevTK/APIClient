//! HTML §4.12.5.1.16 Pixel manipulation, and the ImageData interface of §8.10.
//!
//! Residual. Not covered: `display-p3` and pixels of 16 bits, whose numbers are taken for those of sRGB in bytes. The next diff builds:
//! the conversion that `css::color_space` has. Absence shows as: an image that is a little paler than in Chrome.

use super::acts;
use super::picture;
use super::{early, known, number_of, numbers, range_error, size, this};
use crate::given::Given;
use crate::member::{Built, NEW, does};
use crate::{boxes, exception, platform};
use raster::image::Pixels;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::bytes::{Bytes, Element, Window};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, Step};
use renderer_js::object::{Object, ObjectValue, Row};

/// The cells of an ImageData: its size, the array of its bytes, and what these are.
const WIDTH: u32 = 0;
const HEIGHT: u32 = 1;
const DATA: u32 = 2;
const FORMAT: u32 = 3;
const SPACE: u32 = 4;

fn cell(mem: &Mem, of: Ref<Object>, at: u32) -> Value {
    let cells = *mem.get(Row::at(platform::state(mem, of))).cells;
    cells.get(mem, at).expect("it has each of its cells")
}

/// Of this size with the pixels in the array.
pub fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    [width, height]: [u32; 2],
    data: Value,
) -> Ref<Object> {
    let store = interpreter.store;
    let word = |text: &str| Value::name(store.name(text).0);
    let number = |v: u32| Value::number(v.into());
    let cells = [
        number(width),
        number(height),
        data,
        word("rgba-unorm8"),
        word("srgb"),
    ];
    let cells = List::default().extend(mem, cells);
    let state = Row::value(Row::of(mem, cells));
    platform::make(interpreter, mem, Home::ImageData, state)
}

pub fn image_sides(mem: &Mem, of: Ref<Object>) -> [Value; 2] {
    [WIDTH, HEIGHT].map(|at| cell(mem, of, at))
}

pub fn data_of(mem: &Mem, of: Ref<Object>) -> Ref<Object> {
    cell(mem, of, DATA)
        .as_object()
        .expect("the array of its bytes")
}

/// §4.12.5.1.16, the serialization steps and back: the same with this array.
pub fn same_data(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: Ref<Object>,
    data: Value,
) -> Ref<Object> {
    let cells = [WIDTH, HEIGHT, DATA, FORMAT, SPACE].map(|at| match at {
        DATA => data,
        at => cell(mem, of, at),
    });
    let cells = List::default().extend(mem, cells);
    let state = Row::value(Row::of(mem, cells));
    platform::make(interpreter, mem, Home::ImageData, state)
}

/// One of so many pixels that let all through.
fn blank(s: &mut Step<'_, '_>, [width, height]: [u32; 2]) -> Result<Ref<Object>, Next> {
    let length = u128::from(width) * u128::from(height) * 4;
    let length = i32::try_from(length).ok().map(i32::unsigned_abs);
    let Some(length) = length else {
        return Err(range_error(s, "Out of memory at ImageData creation"));
    };
    s.work.charge(u64::from(length / 64));
    let data = s
        .interpreter
        .typed_array_of(s.mem, Element::Uint8Clamped, length);
    let data = Value::object(data);
    Ok(make(s.interpreter, s.mem, [width, height], data))
}

fn zero(s: &mut Step<'_, '_>, which: &str) -> Next {
    let why = format!("The source {which} is zero or not a number.");
    exception::next(s, "IndexSizeError", &why)
}

/// Tells of settings that ask for other pixels than these.
fn look_at(s: &mut Step<'_, '_>, at: usize) {
    let given = s.given(at);
    if given == Value::HOLE {
        return;
    }
    let store = s.interpreter.store;
    let plain = ["srgb", "rgba-unorm8"].map(|word| Value::name(store.name(word).0));
    let mut cells = s.mem.get(Row::at(given)).cells.iter(s.mem);
    if !cells.all(|v| v == Value::HOLE || plain.contains(&v)) {
        boxes::missed(s.interpreter, "pixels of another kind than sRGB in bytes");
    }
}

fn new(s: &mut Step<'_, '_>) -> Result<Ref<Object>, Next> {
    let first = s.given(0);
    let Some(data) = first.as_object() else {
        let [width, height] = numbers(s, 0)?;
        for (side, which) in [(width, "width"), (height, "height")] {
            if side == 0.0 {
                return Err(zero(s, which));
            }
        }
        look_at(s, 2);
        return blank(s, [width as u32, height as u32]);
    };
    let window = Window::of(s.mem, data);
    let length = window.now(s.mem).unwrap_or(0);
    let v = s.given(1);
    let width = number_of(known(s, v)?) as u32;
    if length == 0 {
        let why = "The input data has zero elements.";
        return Err(exception::next(s, "InvalidStateError", why));
    }
    if !length.is_multiple_of(4) {
        let why = "The input data length is not a multiple of 4.";
        return Err(exception::next(s, "InvalidStateError", why));
    }
    if width == 0 {
        return Err(zero(s, "width"));
    }
    if !(length / 4).is_multiple_of(width) {
        let why = "The input data length is not a multiple of (4 * width).";
        return Err(exception::next(s, "IndexSizeError", why));
    }
    let height = length / 4 / width;
    let v = s.given(2);
    if v != Value::HOLE && number_of(known(s, v)?) != f64::from(height) {
        let why = "The input data length is not equal to (4 * width * height).";
        return Err(exception::next(s, "IndexSizeError", why));
    }
    look_at(s, 3);
    if window.element != Element::Uint8Clamped {
        boxes::missed(s.interpreter, "pixels of another kind than sRGB in bytes");
    }
    Ok(make(s.interpreter, s.mem, [width, height], first))
}

fn create(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let size = match s.given(0).as_object() {
        Some(other) => [WIDTH, HEIGHT].map(|at| number_of(cell(s.mem, other, at)) as u32),
        None => {
            let sides: [f64; 2] = numbers(s, 0)?;
            for (side, which) in sides.into_iter().zip(["width", "height"]) {
                if side == 0.0 {
                    return Err(zero(s, which));
                }
            }
            look_at(s, 2);
            sides.map(|side| side.abs() as u32)
        }
    };
    Ok(Value::object(blank(s, size)?))
}

/// `getImageData()`: what is beside the canvas lets all through.
fn read(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let [x, y, width, height] = numbers(s, 0)?;
    for (side, which) in [(width, "width"), (height, "height")] {
        if side == 0.0 {
            let why = format!("The source {which} is 0.");
            return Err(exception::next(s, "IndexSizeError", &why));
        }
    }
    let canvas = s.mem.get(this(s)).canvas;
    let of = super::shown(s, canvas, "")?;
    let pixels = match picture::size(s.mem, of).contains(&0) {
        true => None,
        false => Some(picture::ready(s, of)?),
    };
    look_at(s, 4);
    let at = |from: f64, side: f64| from.min(from + side) as i64;
    let (left, top) = (at(x, width), at(y, height));
    let size = [width.abs() as u32, height.abs() as u32];
    let new = blank(s, size)?;
    let Some(pixels) = pixels else {
        return Ok(Value::object(new));
    };
    let data = cell(s.mem, new, DATA).as_object().expect("its array");
    let bytes = Bytes::at(s.mem, Window::of(s.mem, data).buffer);
    let [across, down] = pixels.size.map(i64::from);
    let [wide, high] = size.map(i64::from);
    for y in top.max(0)..(top + high).min(down) {
        for x in left.max(0)..(left + wide).min(across) {
            let pixel = pixels.pixels[(y * across + x) as usize];
            let pixel = u32::from_le_bytes(renderer_canvas::straight(pixel));
            let to = ((y - top) * wide + x - left) * 4;
            Bytes::write(s.mem, bytes, to as u32, 4, pixel.into());
        }
    }
    s.work.charge(u64::from(size[0]) * u64::from(size[1]) / 4);
    Ok(Value::object(new))
}

fn put(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let of = s.given(0).as_object().expect("an ImageData");
    let at: [f64; 2] = numbers(s, 1)?;
    let own = [WIDTH, HEIGHT].map(|at| number_of(cell(s.mem, of, at)));
    let dirty = match s.given(3) {
        Value::HOLE => [0.0, 0.0, own[0], own[1]],
        _ => numbers(s, 3)?,
    };
    if is_detached(s.mem, of) {
        let why = "The source data has been detached.";
        return Err(exception::next(s, "InvalidStateError", why));
    }
    let sorted = |from: f64, side: f64, most: f64| {
        let (from, to) = (from.min(from + side), from.max(from + side));
        [from.max(0.0), to.min(most)]
    };
    let [left, right] = sorted(dirty[0], dirty[2], own[0]);
    let [top, bottom] = sorted(dirty[1], dirty[3], own[1]);
    let r = this(s);
    if left >= right || top >= bottom || size(s.mem, r).contains(&0) {
        return Ok(Value::UNDEFINED);
    }
    let sides = [left, right, top, bottom].map(|v| v as u32);
    let part = [(sides[1] - sides[0]) as i32, (sides[3] - sides[2]) as i32];
    let picture = picture_of(s, of, sides);
    let all = [0.0, 0.0, f64::from(part[0]), f64::from(part[1])];
    acts::put(s, r, picture, all, [at[0] + left, at[1] + top])?;
    Ok(Value::UNDEFINED)
}

/// How large an ImageData is.
pub fn sides(mem: &Mem, of: Ref<Object>) -> [u32; 2] {
    [WIDTH, HEIGHT].map(|at| number_of(cell(mem, of, at)) as u32)
}

/// Whether the bytes of an ImageData went somewhere else.
pub fn is_detached(mem: &Mem, of: Ref<Object>) -> bool {
    let [width, height] = sides(mem, of).map(|side| side as usize);
    let data = cell(mem, of, DATA).as_object().expect("its array");
    let now = Window::of(mem, data).now(mem);
    now.is_none_or(|now| now as usize != width * height * 4)
}

/// The pixels of an ImageData from the left to before the right and from the top to before the bottom, as a picture.
pub fn picture_of(s: &mut Step<'_, '_>, of: Ref<Object>, sides: [u32; 4]) -> Value {
    let width = number_of(cell(s.mem, of, WIDTH)) as u32;
    let data = cell(s.mem, of, DATA).as_object().expect("its array");
    let window = Window::of(s.mem, data);
    let bytes = Bytes::at(s.mem, window.buffer);
    let part = [(sides[1] - sides[0]) as i32, (sides[3] - sides[2]) as i32];
    let mut pixels = Vec::with_capacity(part[0] as usize * part[1] as usize);
    for y in sides[2]..sides[3] {
        for x in sides[0]..sides[1] {
            let from = window.offset + (y * width + x) * 4;
            let pixel = Bytes::read(s.mem, bytes, from, 4) as u32;
            pixels.push(pixel.to_le_bytes());
        }
    }
    s.work.charge(pixels.len() as u64 / 2);
    picture::of_pixels(s, &Pixels::of(part, pixels))
}

pub const CONTEXT: &[Built] = &[
    super::steps("createImageData", |s| early(create(s))),
    super::steps("getImageData", |s| early(read(s))),
    super::steps("putImageData", |s| early(put(s))),
];

fn get<const AT: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let this = call.this.as_object().expect("an ImageData");
    Ok(cell(call.mem, this, AT))
}

pub const IMAGE_DATA: &[Built] = &[
    super::steps(NEW, |s| match new(s) {
        Ok(r) => platform::made_by(s, r),
        Err(next) => next,
    }),
    does("width", get::<WIDTH>),
    does("height", get::<HEIGHT>),
    does("data", get::<DATA>),
    does("pixelFormat", get::<FORMAT>),
    does("colorSpace", get::<SPACE>),
];
