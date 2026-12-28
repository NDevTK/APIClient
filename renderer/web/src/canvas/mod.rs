//! HTML §4.12.5 The canvas element and its 2D rendering context.
//!
//! What a script draws is noted and not drawn (`acts`), so a path that is suspended has nothing of it but the notes, and its pixels are
//! made when a script, the page's picture or another canvas asks for them (`picture`). The pixels are those of Chrome 159 without a
//! graphics processor: `renderer-canvas` and `raster`.
//!
//! Residual. Not covered: `filter`, layers, and WebGL, whose contexts are null as where a machine has none. The next diff builds: the filters
//! that `raster` has, for a group of what an act draws. Absence shows as: `filter` is undefined.

mod acts;
mod bitmap;
mod image_data;
mod matrix;
mod offscreen;
pub(crate) mod picture;
mod print;
mod state;
mod style;
mod text;
mod track;

use crate::given::Given;
use crate::member::{self, Built, does, thread, web};
use crate::reflect::parse_integer;
use crate::state::States;
use crate::{base64, blob, boxes, exception, platform, sheets, tasks, window};
pub use acts::Act;
pub use bitmap::{BITMAP, CREATES, RENDERER, same_bitmap};
pub use offscreen::{OFFSCREEN, Stays, commits, moves, placeholder, stands_for, stays};
use raster::image::Pixels;
use raster::matrix::Matrix;
use renderer_dom::node::Node;
use renderer_dom::{QName, Tree};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::assumed::Assumed;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::object::{Class, Object, ObjectValue, Row, tag};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{PLAIN, Store};
use renderer_js::text as texts;
use renderer_js::{operate, property};
use std::collections::HashMap;
use std::sync::Arc;
use std::task::Poll;
pub use track::Track;

pub use image_data::{IMAGE_DATA, data_of, image_sides, make as image_data, same_data};
pub use picture::Canvases;
pub use style::{GRADIENT, PATTERN};
pub use text::METRICS;
pub use track::{PATH, PATH_2D};

record! {
    pub struct Context = 109 {
        /// 1 where the state it has now is that of an act or a saved one: it is copied before it changes.
        is_held: u16,
        /// 1 once something was drawn on it that the page may not read: "origin-clean" is false.
        is_tainted: u32,
        size: [u32; 2],
        /// What it is the context of: an element, an OffscreenCanvas, or none for what is drawn by itself.
        canvas: Ref<Object>,
        /// None for an element whose control went to an OffscreenCanvas: its picture is what that one committed last.
        object: Value,
        state: Ref<Row>,
        /// The print of that, once it is held.
        state_print: Value,
        saved: List<Value>,
        path: Ref<Track>,
        /// What was drawn last, or none.
        last: Ref<Act>,
        /// The members of the CanvasRenderingContext2DSettings that it was asked for with, in the order of their names, and of one that shows
        /// bitmaps the size that it has without one.
        settings: Value,
    }
}

/// A member that is a machine without cells of its own.
const fn steps(name: &'static str, run: fn(&mut Step<'_, '_>) -> Next) -> Built {
    member::steps(name, 0, run)
}

fn early(result: Result<Value, Next>) -> Next {
    match result {
        Ok(v) => Next::Return(v),
        Err(next) => next,
    }
}

/// The value, or the example of an unknown: a pixel has one colour.
fn known(s: &mut Step<'_, '_>, v: Value) -> Result<Value, Next> {
    s.assume(v, Assumed::Looked)
}

fn number_of(v: Value) -> f64 {
    print::number(v)
}

/// The numbers among the arguments from one on.
fn numbers<const N: usize>(s: &mut Step<'_, '_>, from: usize) -> Result<[f64; N], Next> {
    let mut all = [0.0; N];
    for (i, to) in all.iter_mut().enumerate() {
        let v = s.given(from + i);
        *to = number_of(known(s, v)?);
    }
    Ok(all)
}

fn truth(s: &mut Step<'_, '_>, at: usize) -> Result<bool, Next> {
    let v = s.given(at);
    s.truth(v)
}

fn range_error(s: &mut Step<'_, '_>, why: &str) -> Next {
    let store = s.interpreter.store;
    let callee = s.object(A);
    let context = web(store).context_of(store, s.mem, callee);
    let why = web(store).refusal(context, why);
    s.range_error(&why)
}

fn type_error(s: &mut Step<'_, '_>, why: &str) -> Next {
    let store = s.interpreter.store;
    let context = web(store).context_of(store, s.mem, s.object(A));
    let why = web(store).refusal(context, why);
    s.type_error(&why)
}

fn context(mem: &Mem, r: Ref<Node>) -> Ref<Context> {
    let state = platform::state(mem, r);
    state.as_handle::<{ tag::STATE }, _>().expect("a context")
}

/// Whether `this` is a context, and not a path or a gradient.
fn is_context(s: &Step<'_, '_>) -> bool {
    let home = platform::home(s.mem, s.object(B));
    matches!(
        home,
        Some(Home::CanvasRenderingContext2D | Home::OffscreenCanvasRenderingContext2D)
    )
}

/// Whether a canvas is an OffscreenCanvas, and no element.
fn is_offscreen(mem: &Mem, canvas: Ref<Object>) -> bool {
    platform::is_made_as(mem, canvas, Home::OffscreenCanvas)
}

/// The context that `this` is.
fn this(s: &Step<'_, '_>) -> Ref<Context> {
    context(s.mem, s.object(B))
}

/// The element whose context `this` is, or none for what is of no canvas, a gradient, or of one that is no element.
fn element(s: &Step<'_, '_>) -> Option<Ref<Node>> {
    let canvas = is_context(s).then(|| s.mem.get(this(s)).canvas);
    canvas.filter(|canvas| !is_offscreen(s.mem, *canvas))
}

/// What the page shows of a context is another now.
fn drew(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Context>) {
    let canvas = mem.get(r).canvas;
    match canvas.is_none() {
        true => {}
        false if is_offscreen(mem, canvas) => offscreen::drew(interpreter, mem, canvas),
        false => window::drew(interpreter, mem),
    }
}

fn single(of: [f64; 6]) -> Matrix {
    let [a, b, c, d, e, f] = of.map(|v| v as f32);
    Matrix { a, b, c, d, e, f }
}

fn matrix_of(mem: &Mem, state: Ref<Row>) -> Matrix {
    single(matrix::of(mem, state))
}

/// How many pixels a context has.
fn size(mem: &Mem, r: Ref<Context>) -> [i32; 2] {
    mem.get(r).size.map(|side| side as i32)
}

/// How large a canvas says that it is: an element by the "rules for parsing non-negative integers" of its attributes, and the default size.
fn sides_of(store: &Store, mem: &Mem, r: Ref<Object>) -> [i32; 2] {
    if is_offscreen(mem, r) {
        return offscreen::sides(mem, r);
    }
    let side = |name: &str| {
        let given = States { store, mem }.value(r, name)?;
        let given = parse_integer(&texts::units(store, mem, given))?;
        (0.0..=2147483647.0)
            .contains(&given)
            .then_some(given as i32)
    };
    [side("width").unwrap_or(300), side("height").unwrap_or(150)]
}

/// How many pixels Chrome 159 has at most, and on a side: a larger canvas has none.
const MOST: i64 = 1 << 28;
const LONGEST: i32 = 65535;

fn drawn_size(size: [i32; 2]) -> [u32; 2] {
    let [width, height] = size;
    let is_one =
        width <= LONGEST && height <= LONGEST && i64::from(width) * i64::from(height) <= MOST;
    match is_one {
        true => size.map(|side| side as u32),
        false => [0; 2],
    }
}

/// Nothing is drawn on it any more. One without alpha is black then: §4.12.5.1.2, "the canvas settings output bitmap initialization
/// algorithm".
fn clear(store: &Store, mem: &mut Mem, r: Ref<Context>) {
    mem.edit(r).last = Ref::NONE;
    let size = size(mem, r);
    if is_opaque(mem, r) && !size.contains(&0) {
        let nothing = picture::blank(mem, size);
        let black = picture::opaque(mem, nothing);
        acts::begins(store, mem, r, black);
    }
}

/// Whether its "alpha" is false.
fn is_opaque(mem: &Mem, r: Ref<Context>) -> bool {
    let settings = mem.get(r).settings;
    settings != Value::HOLE && mem.get(Row::at(settings)).cells.get(mem, 0) == Some(Value::FALSE)
}

/// Something is drawn on `this` that is of another origin.
fn taint(s: &mut Step<'_, '_>) {
    if is_context(s) {
        let context = this(s);
        s.mem.edit(context).is_tainted = 1;
    }
}

/// The context that a canvas has, if it has one.
fn kept(interpreter: &mut Interpreter<'_>, mem: &Mem, r: Ref<Object>) -> Option<Ref<Context>> {
    let key = thread(interpreter).canvas;
    let kept = property::kept(interpreter.store, mem, r, key)?;
    kept.as_handle::<{ tag::STATE }, _>()
}

/// "Reset the rendering context to its default state": also what `reset()` does.
fn reset(store: &Store, mem: &mut Mem, r: Ref<Context>) {
    let (state, path) = (state::new(store, mem), track::new(mem));
    let of = mem.edit(r);
    (of.state, of.path, of.is_held) = (state, path, 0);
    (of.saved, of.is_tainted) = (List::default(), 0);
    clear(store, mem, r);
}

/// An attribute of an element changed: §4.12.5 "when the user agent is to set bitmap dimensions".
pub fn changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, name: QName) {
    let store: &Store = interpreter.store;
    let sides = ["width", "height"].map(|of| QName::plain(store.name(of)));
    if !sides.contains(&name) || mem.get(r).name() != QName::html(store.name("canvas")) {
        return;
    }
    let Some(context) = kept(interpreter, mem, r) else {
        return;
    };
    if of_plane(mem, context) {
        resized(interpreter, mem, context);
    }
}

/// Whether a context is one of the plane, and shows no bitmaps.
fn of_plane(mem: &Mem, r: Ref<Context>) -> bool {
    let object = mem.get(r).object.as_object();
    object.is_some_and(|of| !platform::is_made_as(mem, of, Home::ImageBitmapRenderingContext))
}

/// The canvas has the size that it says, and nothing on it.
fn resized(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Context>) {
    let size = drawn_size(sides_of(interpreter.store, mem, mem.get(r).canvas));
    mem.edit(r).size = size;
    reset(interpreter.store, mem, r);
    drew(interpreter, mem, r);
}

/// `getContext()`: a context of the plane or one that shows bitmaps, null for any other, and for one of another kind than the canvas has.
fn get_context(s: &mut Step<'_, '_>) -> Next {
    const SETTINGS: usize = OWN;
    let v = s.given(0);
    let v = match known(s, v) {
        Ok(v) => v,
        Err(next) => return next,
    };
    let store = s.interpreter.store;
    let kind = texts::whole(store, s.mem, v).to_string();
    let canvas = s.this_node();
    let is_offscreen = is_offscreen(s.mem, canvas);
    if is_offscreen && offscreen::is_detached(s.mem, canvas) {
        let why = "OffscreenCanvas object is detached";
        return exception::next(s, "InvalidStateError", why);
    }
    let home = match kind.as_str() {
        "2d" if is_offscreen => Home::OffscreenCanvasRenderingContext2D,
        "2d" => Home::CanvasRenderingContext2D,
        "bitmaprenderer" => Home::ImageBitmapRenderingContext,
        "webgl" | "webgl2" | "experimental-webgl" | "webgpu" => {
            boxes::missed(s.interpreter, "a canvas's context of WebGL");
            return Next::Return(Value::NULL);
        }
        _ => return Next::Return(Value::NULL),
    };
    if let Some(context) = kept(s.interpreter, s.mem, canvas) {
        let object = s.mem.get(context).object;
        let Some(own) = object.as_object() else {
            let why =
                "Cannot get context from a canvas that has transferred its control to offscreen.";
            return exception::next(s, "InvalidStateError", why);
        };
        let own = platform::home(s.mem, own);
        return Next::Return(if own == Some(home) {
            object
        } else {
            Value::NULL
        });
    }
    let size = drawn_size(sides_of(store, s.mem, canvas));
    if home == Home::ImageBitmapRenderingContext {
        let size = List::default().extend(s.mem, size.map(|side| Value::int(side as i32)));
        let settings = Row::value(Row::of(s.mem, size));
        return Next::Return(begun(s, home, canvas, settings));
    }
    if s.stage() == 0 {
        let given = match s.given(1) {
            v if v.as_object().is_some() => v,
            _ => Value::UNDEFINED,
        };
        let context = web(store).context_of(store, s.mem, s.object(A));
        let to = renderer_idl::CANVAS_SETTINGS;
        let given = [given, Value::int(to.into()), Value::int(context)];
        return s.run(web(store).convert, given, SETTINGS, 1);
    }
    let settings = s.at(SETTINGS);
    Next::Return(begun(s, home, canvas, settings))
}

/// A context for a canvas that has none.
fn begun(s: &mut Step<'_, '_>, home: Home, canvas: Ref<Object>, settings: Value) -> Value {
    let store = s.interpreter.store;
    let size = drawn_size(sides_of(store, s.mem, canvas));
    let r = keeps(s.interpreter, s.mem, canvas, size);
    let handle = Value::handle::<{ tag::STATE }, _>(r);
    let object = Value::object(platform::make(s.interpreter, s.mem, home, handle));
    let of = s.mem.edit(r);
    (of.object, of.settings) = (object, settings);
    clear(store, s.mem, r);
    object
}

/// Has a canvas keep a new context, which has no object yet.
fn keeps(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    canvas: Ref<Object>,
    size: [u32; 2],
) -> Ref<Context> {
    let r = on(interpreter.store, mem, canvas, size);
    let key = thread(interpreter).canvas;
    let handle = Value::handle::<{ tag::STATE }, _>(r);
    platform::keep(interpreter, mem, canvas, key, handle);
    r
}

/// What acts on so many pixels are noted in, in the default state.
fn on(store: &Store, mem: &mut Mem, canvas: Ref<Object>, size: [u32; 2]) -> Ref<Context> {
    let (state, path) = (state::new(store, mem), track::new(mem));
    let (r, new) = mem.make::<Context>(0);
    (new.size, new.canvas) = (size, canvas);
    (new.state, new.path, new.state_print) = (state, path, Value::int(0));
    (new.object, new.settings) = (Value::HOLE, Value::HOLE);
    r
}

/// What a canvas shows, and an error where it may not be read.
fn shown(s: &mut Step<'_, '_>, canvas: Ref<Object>, what: &str) -> Result<Value, Next> {
    match kept(s.interpreter, s.mem, canvas) {
        Some(context) if s.mem.get(context).is_tainted != 0 => {
            let why = match what {
                "" => "The canvas has been tainted by cross-origin data.".to_owned(),
                _ => format!("Tainted canvases may not be {what}."),
            };
            Err(exception::next(s, "SecurityError", &why))
        }
        Some(context) => Ok(picture::of_context(s.mem, context)),
        None => {
            let size = sides_of(s.interpreter.store, s.mem, canvas);
            let size = drawn_size(size).map(|side| side as i32);
            Ok(picture::blank(s.mem, size))
        }
    }
}

/// The file of what `this` shows, of the kind that is asked for if it is built, or none for one that has no pixels.
fn file(s: &mut Step<'_, '_>, kind: Value) -> Result<Option<Vec<u8>>, Next> {
    let canvas = s.this_node();
    let of = shown(s, canvas, "exported")?;
    let size = picture::size(s.mem, of);
    if size.contains(&0) {
        return Ok(None);
    }
    let kind = known(s, kind)?;
    let kind = texts::whole(s.interpreter.store, s.mem, kind).to_string();
    if ["image/jpeg", "image/webp"].contains(&kind.to_ascii_lowercase().as_str()) {
        boxes::missed(s.interpreter, "a canvas as a file of JPEG or WebP");
    }
    let pixels = picture::ready(s, of)?;
    s.work.charge(pixels.pixels.len() as u64 / 2);
    Ok(Some(raster::png::encoded(size, &pixels.pixels, false)))
}

fn to_address(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let kind = s.given(0);
    let address = match file(s, kind)? {
        Some(file) => format!("data:image/png;base64,{}", base64::encoded(&file)),
        None => "data:,".to_owned(),
    };
    Ok(texts::of_str(s.mem, &address))
}

/// The Blob of a file that `file` made.
fn blob_of(s: &mut Step<'_, '_>, file: &[u8]) -> Value {
    let bytes = texts::of_latin1(s.mem, file);
    let kind = Value::name(s.interpreter.store.name("image/png").0);
    let given = [bytes, kind, Value::HOLE];
    Value::object(blob::make(s.interpreter, s.mem, given, 0.0))
}

fn to_blob(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let kind = s.given(1);
    let of = match file(s, kind)? {
        Some(file) => blob_of(s, &file),
        None => Value::NULL,
    };
    let given = List::default().extend(s.mem, [of]);
    let given = Row::value(Row::of(s.mem, given));
    let machine = web(s.interpreter.store).calls_back;
    let callback = s.given(0);
    tasks::queue(s.interpreter, s.mem, machine, [callback, given]);
    Ok(Value::UNDEFINED)
}

fn side<const AXIS: usize>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let size = sides_of(call.interpreter.store, call.mem, call.this_node());
    Ok(Value::int(size[AXIS]))
}

/// Whether the control of an element went to an OffscreenCanvas.
fn is_placeholder(interpreter: &mut Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> bool {
    kept(interpreter, mem, r).is_some_and(|of| mem.get(of).object == Value::HOLE)
}

fn set_side(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    if is_placeholder(call.interpreter, call.mem, call.this_node()) {
        let why = "Cannot resize canvas after call to transferControlToOffscreen().";
        return Err(exception::throw(call, "InvalidStateError", why));
    }
    let v = call.given(0);
    let given = Some(number_of(call.known(v)?)).filter(|given| *given <= 2147483647.0);
    let default = if name == "width" { 300.0 } else { 150.0 };
    let text = operate::to_text(call.mem, Value::number(given.unwrap_or(default)));
    let (this, name) = (call.this_node(), QName::plain(call.store().name(name)));
    crate::element::change(call, this, name, Some(text));
    Ok(Value::UNDEFINED)
}

pub const ELEMENT: &[Built] = &[
    member::steps("getContext", 1, get_context),
    steps("toDataURL", |s| early(to_address(s))),
    steps("toBlob", |s| early(to_blob(s))),
    does("transferControlToOffscreen", offscreen::control),
    member::attribute("width", side::<0>, |call| set_side(call, "width")),
    member::attribute("height", side::<1>, |call| set_side(call, "height")),
];

fn save(s: &mut Step<'_, '_>) -> Next {
    let r = this(s);
    let (state, _) = state::held(s.interpreter.store, s.mem, r);
    let saved = std::mem::take(&mut s.mem.edit(r).saved).push(s.mem, Row::value(state));
    s.mem.edit(r).saved = saved;
    s.work.charge(4);
    Next::Return(Value::UNDEFINED)
}

fn restore(s: &mut Step<'_, '_>) -> Next {
    let r = this(s);
    let of = s.mem.get(r);
    let (saved, now) = (*of.saved, of.state);
    let count = saved.len();
    let last = count.checked_sub(1).and_then(|at| saved.get(s.mem, at));
    let Some(last) = last else {
        return Next::Return(Value::UNDEFINED);
    };
    let saved = std::mem::take(&mut s.mem.edit(r).saved).cut(s.mem, count - 1);
    let (from, to) = (matrix::of(s.mem, now), matrix::of(s.mem, Row::at(last)));
    // What an act may have as well is copied, and its print made anew where something is drawn with it.
    let state = state::copied(s.mem, Row::at(last));
    let of = s.mem.edit(r);
    (of.state, of.saved, of.is_held) = (state, saved, 0);
    matrix::moved(s.mem, r, from, to);
    s.work.charge(4);
    Next::Return(Value::UNDEFINED)
}

fn begin(s: &mut Step<'_, '_>) -> Next {
    let r = this(s);
    let path = track::new(s.mem);
    s.mem.edit(r).path = path;
    Next::Return(Value::UNDEFINED)
}

/// `getContextAttributes()`, of the names in their order.
fn settings(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    const NAMES: [&str; 5] = [
        "alpha",
        "colorSpace",
        "colorType",
        "desynchronized",
        "willReadFrequently",
    ];
    let settings = call.mem.get(context(call.mem, call.this_node())).settings;
    let cells = *call.mem.get(Row::at(settings)).cells;
    let above = call
        .interpreter
        .intrinsic(call.mem, Intrinsic::ObjectPrototype);
    let made = call
        .interpreter
        .object_of(call.mem, Class::Ordinary, above, &[]);
    for (name, at) in NAMES.into_iter().zip(0..) {
        let v = cells.get(call.mem, at).expect("each has a default");
        let store = call.interpreter.store;
        let key = Key::of(store, store.name(name));
        if name == "willReadFrequently" {
            // Chrome 159 says how a canvas of high dynamic range is shown, which this is none of.
            let tone = call
                .interpreter
                .object_of(call.mem, Class::Ordinary, above, &[]);
            let word = Value::name(store.name("standard").0);
            let mode = Key::of(store, store.name("mode"));
            call.interpreter
                .define_own(call.mem, tone, mode, word, PLAIN);
            let tones = Key::of(store, store.name("toneMapping"));
            let tone = Value::object(tone);
            call.interpreter
                .define_own(call.mem, made, tones, tone, PLAIN);
        }
        call.interpreter.define_own(call.mem, made, key, v, PLAIN);
    }
    Ok(Value::object(made))
}

const MEMBERS: &[Built] = &[
    does("canvas", |call| {
        let of = context(call.mem, call.this_node());
        Ok(Value::object(call.mem.get(of).canvas))
    }),
    does("getContextAttributes", settings),
    does("isContextLost", |_| Ok(Value::FALSE)),
    steps("save", save),
    steps("restore", restore),
    steps("reset", |s| {
        let r = this(s);
        reset(s.interpreter.store, s.mem, r);
        drew(s.interpreter, s.mem, r);
        Next::Return(Value::UNDEFINED)
    }),
    steps("beginPath", begin),
];

pub const CONTEXT: &[&[Built]] = &[
    MEMBERS,
    state::MEMBERS,
    matrix::MEMBERS,
    style::MEMBERS,
    acts::MEMBERS,
    text::MEMBERS,
    image_data::CONTEXT,
    track::PATH,
];

/// The pixels of the canvases that a document shows, for its picture: none of one on which nothing was drawn.
pub type Shown = HashMap<Ref<Node>, Option<Arc<Pixels>>>;

/// Whether something was drawn on the canvas.
pub fn is_drawn(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> bool {
    let context = kept(interpreter, mem, r);
    context.is_some_and(|of| mem.get(of).last.some().is_some())
}

/// Goes on with those until all are there. Ready with false where a font comes first.
pub fn for_picture(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    shown: &mut Shown,
    work: &mut renderer_base::Work,
) -> Poll<bool> {
    let styled = sheets::styled(interpreter, mem);
    let all = styled.canvases(interpreter.store, mem).to_vec();
    for r in all {
        if shown.contains_key(&r) {
            continue;
        }
        let context = kept(interpreter, mem, r);
        let context = context.filter(|of| mem.get(*of).last.some().is_some());
        let Some(context) = context.filter(|of| !size(mem, *of).contains(&0)) else {
            shown.insert(r, None);
            continue;
        };
        let of = picture::of_context(mem, context);
        match picture::go_on(interpreter, mem, of, work) {
            picture::Goes::Ready(pixels) => {
                shown.insert(r, Some(pixels));
            }
            picture::Goes::More => return Poll::Pending,
            picture::Goes::Comes => return Poll::Ready(false),
        }
    }
    Poll::Ready(true)
}
