//! HTML §8.11 The ImageBitmap interface, `createImageBitmap()` and §4.12.5.2 The ImageBitmap rendering context: a picture that a script has.
//!
//! Residual. Not covered: a video, an image of vectors, and `premultiplyAlpha`, whose `none` is taken for what is the default. The next diff
//! builds: pixels of `raster` that are not multiplied by their alpha. Absence shows as: a pixel that nearly nothing of is seen loses its
//! colour.

use super::image_data;
use super::picture::{self, Source};
use super::state::{self, cell};
use super::{Context, acts, early, known, number_of, this};
use crate::given::Given;
use crate::member::{Built, does, thread};
use crate::{blob, body, boxes, exception, platform, tasks};
use raster::path::Rect;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Machine, Next, Step};
use renderer_js::object::{Object, ObjectValue, Row};

/// The cells of its `Row`: its picture, or a hole once it is closed, and whether a page may not read that.
const PICTURE: u32 = 0;
const IS_TAINTED: u32 = 1;

/// The words for one that has no picture any more, where it is copied or goes to somewhere else.
pub const GONE: &str = "An ImageBitmap is detached and could not be cloned.";

pub fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: Value,
    is_tainted: bool,
) -> Ref<Object> {
    let cells = List::default().extend(mem, [of, Value::boolean(is_tainted)]);
    let state = Row::value(Row::of(mem, cells));
    platform::make(interpreter, mem, Home::ImageBitmap, state)
}

fn cells(mem: &Mem, of: Ref<Object>) -> List<Value> {
    mem.get(Row::at(platform::state(mem, of))).cells
}

/// Its picture and whether a page may not read it, or none for one that is closed.
pub fn shows(mem: &Mem, of: Ref<Object>) -> Option<(Value, bool)> {
    let get = |at: u32| cells(mem, of).get(mem, at).expect("it has both");
    let picture = get(PICTURE);
    (picture != Value::HOLE).then(|| (picture, get(IS_TAINTED) == Value::TRUE))
}

/// "Serialization steps" and "deserialization steps": another with the same picture, or none of one that is closed.
pub fn same_bitmap(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: Ref<Object>,
) -> Option<Ref<Object>> {
    let (of, is_tainted) = shows(mem, of)?;
    Some(make(interpreter, mem, of, is_tainted))
}

/// "Set this's [[Detached]] internal slot value to true. Unset this's bitmap data."
fn close(mem: &mut Mem, of: Ref<Object>) {
    cells(mem, of).set(mem, PICTURE, Value::HOLE);
}

pub fn moves(mem: &mut Mem, from: Ref<Object>, to: Ref<Object>) {
    let (picture, is_tainted) = shows(mem, from).expect("it was asked whether it has one");
    let own = cells(mem, to);
    own.set(mem, PICTURE, picture);
    own.set(mem, IS_TAINTED, Value::boolean(is_tainted));
    close(mem, from);
}

fn side<const AXIS: usize>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let of = shows(call.mem, call.this_node());
    let side = of.map_or(0, |(of, _)| picture::size(call.mem, of)[AXIS]);
    Ok(Value::int(side))
}

pub const BITMAP: &[Built] = &[
    does("width", side::<0>),
    does("height", side::<1>),
    does("close", |call| {
        close(call.mem, call.this_node());
        Ok(Value::UNDEFINED)
    }),
];

/// What `createImageBitmap()` is asked for beside the image.
struct Asked {
    /// The part of the image, its sides positive.
    part: Option<[f64; 4]>,
    size: [Option<u32>; 2],
    is_turned: bool,
    is_smooth: bool,
}

fn asked(s: &mut Step<'_, '_>) -> Result<Asked, Next> {
    /// The members of ImageBitmapOptions, in the order of their names.
    const ORIENTATION: u32 = 1;
    const HEIGHT: u32 = 3;
    const QUALITY: u32 = 4;
    const WIDTH: u32 = 5;
    let has_part = s.given(4) != Value::HOLE;
    let options = if has_part { 5 } else { 1 };
    let word = |s: &Step<'_, '_>, text: &str| Value::name(s.interpreter.store.name(text).0);
    let (turned, pixelated) = (word(s, "flipY"), word(s, "pixelated"));
    let mut size = [None; 2];
    for (at, side) in [WIDTH, HEIGHT].into_iter().zip(&mut size) {
        let v = s.given_field(options, at);
        if v != Value::HOLE {
            *side = Some(number_of(known(s, v)?) as u32);
        }
    }
    let [orientation, quality] = [ORIENTATION, QUALITY].map(|at| s.given_field(options, at));
    let (orientation, quality) = (known(s, orientation)?, known(s, quality)?);
    let mut part = None;
    if has_part {
        let mut given = [0.0; 4];
        for (at, to) in given.iter_mut().enumerate() {
            let v = s.given(at + 1);
            *to = number_of(known(s, v)?);
        }
        let [x, y, width, height] = given;
        for (side, which) in [(width, "width"), (height, "height")] {
            if side == 0.0 {
                let why = format!("The crop rect {which} is 0.");
                return Err(super::range_error(s, &why));
            }
        }
        let from = [x.min(x + width), y.min(y + height)];
        part = Some([from[0], from[1], width.abs(), height.abs()]);
    }
    Ok(Asked {
        part,
        size,
        is_turned: orientation == turned,
        is_smooth: quality != pixelated,
    })
}

/// "Crop bitmap data to the source rectangle with formatting", from its third step on: of a whole one the picture itself.
fn formed(s: &mut Step<'_, '_>, of: Value, asked: &Asked) -> Result<Value, Next> {
    let own = picture::size(s.mem, of).map(f64::from);
    let [x, y, width, height] = asked.part.unwrap_or([0.0, 0.0, own[0], own[1]]);
    let by = |side: f64, given: u32, other: f64| (side * f64::from(given) / other).ceil();
    let size = match asked.size {
        [Some(across), Some(down)] => [across.into(), down.into()],
        [Some(across), None] => [across.into(), by(height, across, width)],
        [None, Some(down)] => [by(width, down, height), down.into()],
        [None, None] => [width, height],
    };
    if [x, y] == [0.0; 2] && [width, height] == own && size == own && !asked.is_turned {
        return Ok(of);
    }
    let size = size.map(|side| side.min(i32::MAX.into()) as i32);
    let pixels = super::drawn_size(size);
    if pixels.contains(&0) {
        let why = "The ImageBitmap could not be allocated.";
        return Err(exception::next(s, "InvalidStateError", why));
    }
    let to = super::on(s.interpreter.store, s.mem, Ref::NONE, pixels);
    let [across, down] = size.map(|side| side as f32);
    if asked.is_turned {
        for (at, v) in [(3, -1.0), (5, f64::from(down))] {
            state::set(s.mem, to, cell::MATRIX + at, Value::number(v));
        }
    }
    state::set(s.mem, to, cell::IS_SMOOTH, Value::boolean(asked.is_smooth));
    let [left, top] = [x, y].map(|at| at as f32);
    let from = Rect::new(left, top, (x + width) as f32, (y + height) as f32);
    let onto = Rect::new(0.0, 0.0, across, down);
    acts::show(s, to, (of, own), [from, onto])?;
    Ok(picture::of_context(s.mem, to))
}

/// What the image of a file is, or none for one that is no image of pixels.
fn read(s: &mut Step<'_, '_>, bytes: Value) -> Option<Value> {
    let bytes = body::bytes(s.interpreter.store, s.mem, bytes);
    s.work.charge(bytes.len() as u64 / 4);
    let images = thread(s.interpreter).images.as_ref()?;
    let file = images.read(bytes, None).filter(|of| of.sides.is_none())?;
    let size = file.size.map(|side| side as i32);
    (!size.contains(&0)).then(|| picture::of_file(s.mem, size, file.name))
}

/// "The createImageBitmap(image, options) method".
fn create(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let asked = asked(s)?;
    if asked.size.contains(&Some(0)) {
        let why = "The options's resizeWidth or resizeHeight is 0.";
        return Err(exception::next(s, "InvalidStateError", why));
    }
    let of = s.given_node(0);
    let fails = |s: &mut Step<'_, '_>, why: &str| exception::next(s, "InvalidStateError", why);
    let (of, is_tainted) = if let Some(file) = blob::of(s.interpreter.store, s.mem, s.given(0)) {
        let bytes = s.mem.get(file).bytes;
        let bytes = known(s, bytes)?;
        (read(s, bytes), false)
    } else if platform::is_made_as(s.mem, of, Home::ImageData) {
        if image_data::is_detached(s.mem, of) {
            return Err(fails(s, "The source data has been detached."));
        }
        let [width, height] = image_data::sides(s.mem, of);
        let of = image_data::picture_of(s, of, [0, width, 0, height]);
        (Some(of), false)
    } else {
        match picture::source(s, of) {
            Source::Picture(of, is_tainted) => (Some(of), is_tainted),
            Source::Empty(_, [width, _]) => {
                let which = if width == 0 { "width" } else { "height" };
                return Err(fails(s, &format!("The image source's {which} is 0.")));
            }
            Source::Comes | Source::Broken | Source::Detached => {
                return Err(fails(s, "The image source is not usable."));
            }
            Source::Unbuilt => {
                boxes::missed(s.interpreter, picture::UNBUILT);
                return Err(fails(s, "The image source is not usable."));
            }
        }
    };
    let promise = s.interpreter.new_promise(s.mem);
    let given = match of {
        Some(of) => {
            let of = formed(s, of, &asked)?;
            let of = make(s.interpreter, s.mem, of, is_tainted);
            [promise, Value::object(of), Value::FALSE]
        }
        None => {
            let why = "The source image could not be decoded.";
            let error = exception::object(s.interpreter, s.mem, "InvalidStateError", why);
            [promise, Value::object(error), Value::TRUE]
        }
    };
    tasks::queue(s.interpreter, s.mem, Machine::Settle, given);
    Ok(promise)
}

pub const CREATES: &[Built] = &[super::steps("createImageBitmap", |s| early(create(s)))];

/// "The transferFromImageBitmap(bitmap) method". As in Chrome 159 an element is as large as the bitmap that it was given, and an
/// OffscreenCanvas has of it what is within its own size.
fn given(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let r: Ref<Context> = this(s);
    let is_offscreen = super::is_offscreen(s.mem, s.mem.get(r).canvas);
    let Some(of) = s.given(0).as_object() else {
        let own = s.mem.get(Row::at(s.mem.get(r).settings)).cells;
        let side = |at: u32| number_of(own.get(s.mem, at).expect("two sides")) as u32;
        let size = [side(0), side(1)];
        super::clear(s.interpreter.store, s.mem, r);
        (s.mem.edit(r).size, s.mem.edit(r).is_tainted) = (size, 0);
        super::drew(s.interpreter, s.mem, r);
        return Ok(Value::UNDEFINED);
    };
    let Some((shown, is_tainted)) = shows(s.mem, of) else {
        let why = "The input ImageBitmap has been detached";
        return Err(exception::next(s, "InvalidStateError", why));
    };
    if !is_offscreen {
        s.mem.edit(r).size = picture::size(s.mem, shown).map(|side| side as u32);
    }
    s.mem.edit(r).is_tainted = is_tainted.into();
    acts::begins(s.interpreter.store, s.mem, r, shown);
    super::drew(s.interpreter, s.mem, r);
    close(s.mem, of);
    Ok(Value::UNDEFINED)
}

pub const RENDERER: &[Built] = &[
    does("canvas", |call| {
        let of = super::context(call.mem, call.this_node());
        Ok(Value::object(call.mem.get(of).canvas))
    }),
    super::steps("transferFromImageBitmap", |s| early(given(s))),
];
